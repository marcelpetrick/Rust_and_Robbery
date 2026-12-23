// SPDX-License-Identifier: GPL-3.0-or-later
//! Arrows in flight: gravity, a swept segment against the level, guards,
//! the dummy and the straw targets, and what each arrow kind does on impact.
//!
//! Broadheads stick where they land. Blunt arrows thud loudly and drop.
//! Water arrows burst and put out flames within [`DOUSE_RADIUS`] of the
//! splash, both the rendered light and the gameplay light field (which is
//! rebuilt from the same [`GameLight`] entities).

use crate::bridge::v3;
use crate::collision::Aabb;
use crate::guards::{Carried, GuardBrain};
use crate::interact::{Dummy, Mission, StrawTarget, YardState};
use crate::level::{GameLight, StaticWorld};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::Noise;
use bevy::prelude::*;
use rr_core::ai::{HitOutcome, hit_by_arrow};
use rr_core::inventory::ArrowKind;
use rr_core::stealth::{NoiseEvent, NoiseKind};

/// Gravity in m/s².
pub const GRAVITY: f32 = 9.81;
/// Water splash reach in metres.
pub const DOUSE_RADIUS: f32 = 1.0;
/// Hit radius of a straw target's painted face.
pub const TARGET_RADIUS: f32 = 0.5;
/// Seconds before a stuck arrow is cleared away.
pub const STUCK_LIFETIME: f32 = 60.0;
/// Loudness of a blunt arrow's impact.
pub const BLUNT_LOUDNESS: f32 = 1.1;

/// An arrow, flying or stuck.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// Velocity in m/s.
    pub vel: Vec3,
    /// What kind.
    pub kind: ArrowKind,
    /// Stuck in something.
    pub stuck: bool,
    /// Seconds since it was loosed.
    pub age: f32,
}

/// Something an arrow hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitThing {
    /// A level box.
    World,
    /// A guard.
    Guard(Entity),
    /// The training dummy.
    Dummy(Entity),
}

/// A hit along a swept segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Fraction along the segment, `0..=1`.
    pub t: f32,
    /// What was hit.
    pub thing: HitThing,
}

/// Fraction along `a`→`b` where the segment enters `b`ox, if it does.
pub fn segment_aabb(a: Vec3, b: Vec3, aabb: &Aabb) -> Option<f32> {
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for axis in 0..3 {
        let (o, dir, lo, hi) = (a[axis], d[axis], aabb.min[axis], aabb.max[axis]);
        if dir.abs() < 1e-9 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (mut near, mut far) = ((lo - o) / dir, (hi - o) / dir);
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// Fraction along `a`→`b` where the segment enters a sphere, if it does.
pub fn segment_sphere(a: Vec3, b: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let d = b - a;
    let len = d.length();
    if len < 1e-9 {
        return (a.distance(center) <= radius).then_some(0.0);
    }
    crate::interact::ray_sphere(a, d / len, center, radius)
        .map(|dist| dist / len)
        .filter(|t| *t <= 1.0)
}

/// First hit along the segment among level boxes and sphere targets.
pub fn first_hit(
    a: Vec3,
    b: Vec3,
    boxes: &[Aabb],
    spheres: &[(HitThing, Vec3, f32)],
) -> Option<Hit> {
    let walls = boxes.iter().filter_map(|bx| {
        segment_aabb(a, b, bx).map(|t| Hit {
            t,
            thing: HitThing::World,
        })
    });
    let bodies = spheres
        .iter()
        .filter_map(|(thing, c, r)| segment_sphere(a, b, *c, *r).map(|t| Hit { t, thing: *thing }));
    walls.chain(bodies).min_by(|x, y| x.t.total_cmp(&y.t))
}

/// Index of the straw target whose face is hit at `point`.
pub fn target_at(point: Vec3, targets: &[StrawTarget]) -> Option<usize> {
    targets
        .iter()
        .find(|t| {
            let d = point - t.center;
            d.x.hypot(d.y) <= TARGET_RADIUS && d.z.abs() <= 0.2
        })
        .map(|t| t.index)
}

/// Ids of burning flames within [`DOUSE_RADIUS`] of a splash.
pub fn doused_by_splash<'a>(
    splash: Vec3,
    lights: impl IntoIterator<Item = (Vec3, &'a GameLight)>,
) -> Vec<u32> {
    lights
        .into_iter()
        .filter(|(p, l)| l.lit && p.distance(splash) <= DOUSE_RADIUS)
        .map(|(_, l)| l.id)
        .collect()
}

/// Rotation that points an arrow mesh (along -Z) along `vel`.
pub fn arrow_rotation(vel: Vec3) -> Quat {
    if vel.length_squared() < 1e-9 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(Vec3::NEG_Z, vel.normalize())
}

/// Flies arrows and resolves their impacts.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Arrows touch many things.
pub fn fly_arrows(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<StaticWorld>,
    mut arrows: Query<(Entity, &mut Arrow, &mut Transform)>,
    mut guards: Query<(Entity, &mut GuardBrain, &Transform), (Without<Arrow>, Without<Carried>)>,
    mut dummies: Query<(Entity, &mut Dummy, &Transform), (Without<Arrow>, Without<GuardBrain>)>,
    targets: Query<&StrawTarget>,
    mut lights: Query<
        (&Transform, &mut GameLight),
        (Without<Arrow>, Without<GuardBrain>, Without<Dummy>),
    >,
    mut yard: ResMut<YardState>,
    mut mission: ResMut<Mission>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut spheres: Vec<(HitThing, Vec3, f32)> = Vec::new();
    for (e, brain, t) in &guards {
        let lying = brain.0.state.is_incapacitated();
        let (chest, head) = if lying {
            (Vec3::Y * 0.25, Vec3::Y * 0.25)
        } else {
            (Vec3::Y * 1.15, Vec3::Y * 1.65)
        };
        spheres.push((HitThing::Guard(e), t.translation + chest, 0.32));
        spheres.push((HitThing::Guard(e), t.translation + head, 0.16));
    }
    for (e, d, t) in &dummies {
        if !d.down {
            spheres.push((HitThing::Dummy(e), t.translation + Vec3::Y * 1.2, 0.3));
        }
    }
    let target_list: Vec<StrawTarget> = targets.iter().copied().collect();
    for (e, mut arrow, mut t) in &mut arrows {
        arrow.age += dt;
        if arrow.stuck {
            if arrow.age > STUCK_LIFETIME {
                commands.entity(e).despawn();
            }
            continue;
        }
        let from = t.translation;
        let vel = arrow.vel - Vec3::Y * GRAVITY * dt;
        let to = from + vel * dt;
        arrow.vel = vel;
        let Some(hit) = first_hit(from, to, &world.collision.boxes, &spheres) else {
            t.translation = to;
            t.rotation = arrow_rotation(vel);
            if to.y < -5.0 {
                commands.entity(e).despawn();
            }
            continue;
        };
        let point = from.lerp(to, hit.t);
        t.translation = point;
        match hit.thing {
            HitThing::Guard(g) => {
                if let Ok((_, mut brain, _)) = guards.get_mut(g) {
                    let shooter = point - vel.normalize_or_zero() * 10.0;
                    match hit_by_arrow(&mut brain.0, arrow.kind, v3(shooter)) {
                        HitOutcome::Killed => mission.0.record_kill(),
                        HitOutcome::KnockedOut => mission.0.record_knockout(),
                        _ => {}
                    }
                }
            }
            HitThing::Dummy(d) => {
                if let Ok((_, mut dummy, _)) = dummies.get_mut(d) {
                    dummy.wobble = 0.6;
                }
            }
            HitThing::World => {
                if let Some(i) = target_at(point, &target_list) {
                    yard.targets_hit.insert(i);
                }
            }
        }
        match arrow.kind {
            ArrowKind::Water => {
                let out = doused_by_splash(point, lights.iter().map(|(lt, l)| (lt.translation, l)));
                for (_, mut light) in &mut lights {
                    if out.contains(&light.id) {
                        light.lit = false;
                        yard.doused_by_player = true;
                    }
                }
                sfx.write(Sfx::at(SoundId::Hiss, point));
                commands.entity(e).despawn();
            }
            ArrowKind::Blunt => {
                noise.write(Noise(NoiseEvent {
                    pos: v3(point),
                    loudness: BLUNT_LOUDNESS,
                    kind: NoiseKind::ArrowImpact,
                }));
                sfx.write(Sfx::at(SoundId::ArrowImpact, point));
                commands.entity(e).despawn();
            }
            _ => {
                noise.write(Noise(NoiseEvent::new(NoiseKind::ArrowImpact, v3(point))));
                sfx.write(Sfx::at(SoundId::ArrowImpact, point));
                arrow.stuck = true;
                arrow.age = 0.0;
                if matches!(hit.thing, HitThing::Guard(_) | HitThing::Dummy(_)) {
                    commands.entity(e).despawn();
                }
            }
        }
    }
}

/// Arrow flight.
#[derive(Debug, Default)]
pub struct ArrowsPlugin;

impl Plugin for ArrowsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            fly_arrows
                .after(crate::player::simulate_player)
                .before(crate::stealth::StealthUpdate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::blueprint::LightKind;
    use crate::testing::{game_app, run};
    use rr_core::ai::AwarenessState;

    /// Every noise heard, for the loudness of an impact.
    #[derive(Resource, Default)]
    struct Heard(Vec<NoiseEvent>);

    fn listening_app() -> App {
        let mut app = game_app();
        app.init_resource::<Heard>().add_systems(
            Last,
            |mut n: MessageReader<Noise>, mut h: ResMut<Heard>| {
                h.0.extend(n.read().map(|n| n.0));
            },
        );
        app
    }

    fn loose(app: &mut App, kind: ArrowKind, at: Vec3, vel: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                Arrow {
                    vel,
                    kind,
                    stuck: false,
                    age: 0.0,
                },
                Transform::from_translation(at),
            ))
            .id()
    }

    fn gerald(app: &mut App) -> (Entity, Vec3) {
        app.world_mut()
            .query::<(Entity, &GuardBrain, &Transform)>()
            .iter(app.world())
            .map(|(e, _, t)| (e, t.translation))
            .next()
            .unwrap()
    }

    /// Looses an arrow of `kind` from 0.6 m east of Gerald's chest
    /// straight at him and lets it land.
    fn shoot_gerald(app: &mut App, kind: ArrowKind) -> (Entity, Entity) {
        let (g, at) = gerald(app);
        let chest = at + Vec3::Y * 1.15;
        let arrow = loose(app, kind, chest + Vec3::X * 0.6, Vec3::NEG_X * 30.0);
        run(app, 4);
        (g, arrow)
    }

    fn state(app: &App, g: Entity) -> AwarenessState {
        app.world().get::<GuardBrain>(g).unwrap().0.state
    }

    #[test]
    fn a_broadhead_kills_an_unaware_guard_and_goes_down_with_him() {
        let mut app = game_app();
        let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead);
        assert_eq!(state(&app, g), AwarenessState::Dead);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (1, 0));
        // An arrow in a body is not left stuck in the air.
        assert!(app.world().get_entity(arrow).is_err());
    }

    #[test]
    fn a_blunt_arrow_knocks_out_an_unaware_guard_with_a_loud_thud() {
        let mut app = listening_app();
        let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Blunt);
        assert_eq!(state(&app, g), AwarenessState::Unconscious);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (0, 1));
        assert!(app.world().get_entity(arrow).is_err());
        let thuds: Vec<f32> = app
            .world()
            .resource::<Heard>()
            .0
            .iter()
            .filter(|n| n.kind == NoiseKind::ArrowImpact)
            .map(|n| n.loudness)
            .collect();
        assert_eq!(thuds, vec![BLUNT_LOUDNESS]);
    }

    #[test]
    fn a_water_arrow_only_startles_a_guard() {
        let mut app = game_app();
        let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Water);
        assert_eq!(state(&app, g), AwarenessState::Investigating);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (0, 0));
        assert!(app.world().get_entity(arrow).is_err());
    }

    #[test]
    fn a_broadhead_in_the_dummy_wobbles_it_and_is_gone() {
        let mut app = game_app();
        let dummy = app
            .world_mut()
            .query_filtered::<(Entity, &Transform), With<Dummy>>()
            .single(app.world())
            .map(|(e, t)| (e, t.translation))
            .unwrap();
        let chest = dummy.1 + Vec3::Y * 1.2;
        let arrow = loose(
            &mut app,
            ArrowKind::Broadhead,
            chest + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
        );
        run(&mut app, 4);
        let d = *app.world().get::<Dummy>(dummy.0).unwrap();
        assert!(d.wobble > 0.5 && d.wobble <= 0.6, "{d:?}");
        assert!(!d.down);
        assert!(app.world().get_entity(arrow).is_err());
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (0, 0));
    }

    #[test]
    fn stuck_arrows_are_cleared_after_their_lifetime() {
        let mut app = game_app();
        let mut stuck = |age: f32| {
            app.world_mut()
                .spawn((
                    Arrow {
                        vel: Vec3::ZERO,
                        kind: ArrowKind::Broadhead,
                        stuck: true,
                        age,
                    },
                    Transform::from_xyz(0.0, 1.0, 0.0),
                ))
                .id()
        };
        let old = stuck(STUCK_LIFETIME - 0.01);
        let fresh = stuck(0.0);
        run(&mut app, 4);
        assert!(app.world().get_entity(old).is_err());
        let age = app.world().get::<Arrow>(fresh).unwrap().age;
        assert!(age > 0.0 && age < 0.1, "{age}");
    }

    #[test]
    fn an_arrow_that_falls_out_of_the_world_is_dropped() {
        let mut app = game_app();
        // Far beyond the level, where nothing stops it.
        let lost = loose(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(900.0, -4.99, 900.0),
            Vec3::NEG_Y,
        );
        let high = loose(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(900.0, 50.0, 900.0),
            Vec3::NEG_Y,
        );
        run(&mut app, 4);
        assert!(app.world().get_entity(lost).is_err());
        let still = app.world().get::<Transform>(high).unwrap().translation;
        assert!(still.y < 50.0 && still.y > 49.0, "{still}");
    }

    #[test]
    fn a_frame_without_time_leaves_arrows_alone() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = game_app();
        let arrow = loose(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(900.0, 2.0, 900.0),
            Vec3::X * 30.0,
        );
        app.world_mut().insert_resource(Time::<()>::default());
        app.world_mut().run_system_once(fly_arrows).unwrap();
        let a = *app.world().get::<Arrow>(arrow).unwrap();
        let t = *app.world().get::<Transform>(arrow).unwrap();
        assert_eq!(a.age, 0.0);
        assert_eq!(a.vel, Vec3::X * 30.0);
        // Not even turned along its flight.
        assert_eq!(t.rotation, Quat::IDENTITY);
    }

    fn unit_box() -> Aabb {
        Aabb {
            min: Vec3::new(-0.5, -0.5, -0.5),
            max: Vec3::new(0.5, 0.5, 0.5),
        }
    }

    #[test]
    fn segments_enter_boxes_at_the_right_fraction() {
        let b = unit_box();
        let t = segment_aabb(Vec3::new(-2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), &b).unwrap();
        assert!((t - 0.375).abs() < 1e-6);
        assert_eq!(
            segment_aabb(Vec3::new(-2.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 0.0), &b),
            None
        );
        assert_eq!(
            segment_aabb(Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), &b),
            None
        );
        // Parallel to an axis, inside and outside the slab.
        assert_eq!(
            segment_aabb(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, 0.0, 2.0), &b),
            Some(0.375)
        );
        assert_eq!(
            segment_aabb(Vec3::new(0.7, 0.0, -2.0), Vec3::new(0.7, 0.0, 2.0), &b),
            None
        );
        // Starting inside counts as a hit at once.
        assert_eq!(segment_aabb(Vec3::ZERO, Vec3::X, &b), Some(0.0));
    }

    #[test]
    fn segments_enter_spheres_and_stop_at_their_end() {
        let t = segment_sphere(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -4.0),
            Vec3::new(0.0, 0.0, -2.0),
            0.5,
        )
        .unwrap();
        assert!((t - 0.375).abs() < 1e-6);
        assert_eq!(
            segment_sphere(
                Vec3::ZERO,
                Vec3::new(0.0, 0.0, -1.0),
                Vec3::new(0.0, 0.0, -2.0),
                0.5
            ),
            None
        );
        assert_eq!(
            segment_sphere(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.5),
            Some(0.0)
        );
        assert_eq!(segment_sphere(Vec3::ZERO, Vec3::ZERO, Vec3::X, 0.5), None);
    }

    #[test]
    fn the_nearest_hit_wins() {
        let wall = Aabb {
            min: Vec3::new(-1.0, -1.0, -5.0),
            max: Vec3::new(1.0, 1.0, -4.0),
        };
        let e = Entity::from_raw_u32(3).unwrap();
        let near = [(HitThing::Guard(e), Vec3::new(0.0, 0.0, -2.0), 0.3)];
        let a = Vec3::ZERO;
        let b = Vec3::new(0.0, 0.0, -6.0);
        assert_eq!(
            first_hit(a, b, &[wall], &near).unwrap().thing,
            HitThing::Guard(e)
        );
        let far = [(HitThing::Dummy(e), Vec3::new(0.0, 0.0, -5.8), 0.3)];
        let hit = first_hit(a, b, &[wall], &far).unwrap();
        assert_eq!(hit.thing, HitThing::World);
        assert!((hit.t - 4.0 / 6.0).abs() < 1e-6);
        assert_eq!(first_hit(a, Vec3::new(0.0, 0.0, -1.0), &[wall], &far), None);
    }

    #[test]
    fn target_faces_and_splashes() {
        let targets = [
            StrawTarget {
                index: 0,
                center: Vec3::new(0.0, 1.0, 0.0),
            },
            StrawTarget {
                index: 1,
                center: Vec3::new(3.0, 1.0, 0.0),
            },
        ];
        assert_eq!(target_at(Vec3::new(3.3, 1.2, -0.05), &targets), Some(1));
        assert_eq!(target_at(Vec3::new(0.0, 1.6, 0.0), &targets), None);
        assert_eq!(target_at(Vec3::new(0.0, 1.0, -0.5), &targets), None);
        let lit = GameLight {
            id: 4,
            kind: LightKind::Torch,
            radius: 6.0,
            intensity: 0.7,
            lit: true,
        };
        let out = GameLight {
            lit: false,
            id: 5,
            ..lit
        };
        let far = GameLight { id: 6, ..lit };
        let ids = doused_by_splash(
            Vec3::ZERO,
            [
                (Vec3::new(0.5, 0.5, 0.0), &lit),
                (Vec3::ZERO, &out),
                (Vec3::new(2.0, 0.0, 0.0), &far),
            ],
        );
        assert_eq!(ids, vec![4]);
    }

    #[test]
    fn arrows_point_along_their_flight() {
        let v = Vec3::new(1.0, 0.0, 0.0);
        assert!((arrow_rotation(v) * Vec3::NEG_Z).abs_diff_eq(Vec3::X, 1e-5));
        assert_eq!(arrow_rotation(Vec3::ZERO), Quat::IDENTITY);
    }
}
