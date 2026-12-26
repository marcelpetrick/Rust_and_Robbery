// SPDX-License-Identifier: GPL-3.0-or-later
//! Arrows in flight: gravity, a swept segment against the level, guards,
//! the dummy and the straw targets, and what each arrow kind does on impact.
//!
//! Each guard has a body and a head sphere, at heights that scale with his
//! own ([`guard_spheres`]). An arrow carries the draw power it left the bow
//! with to the hit rule, and a wound that leaves the guard standing sends
//! [`Wounded`], so he flinches as from a sword (combat design, section 8).
//!
//! Broadheads stick where they land. Blunt arrows thud loudly and drop.
//! Water arrows burst and put out flames within [`DOUSE_RADIUS`] of the
//! splash, both the rendered light and the gameplay light field (which is
//! rebuilt from the same [`GameLight`] entities).
//!
//! A fire arrow burns in flight and for [`FIRE_BURN_AFTER_STICKING`] seconds
//! after it sticks; a water splash within [`DOUSE_RADIUS`] puts it out at
//! once ([`Doused`]). While it burns it adds its own light to the light
//! field ([`arrow_light`], handed over in [`BurningArrows`]), so guards
//! see a thief standing near it.

use crate::bridge::v3;
use crate::collision::Aabb;
use crate::flinch::Wounded;
use crate::guards::{Carried, GuardBrain, GuardInfo, Sighting};
use crate::interact::{Dummy, Mission, StrawTarget, YardState};
use crate::level::blueprint::LightKind;
use crate::level::{GameLight, StaticWorld};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{BurningArrows, Noise};
use bevy::prelude::*;
use rr_core::ai::{HitOutcome, HitZone, hit_by_arrow};
use rr_core::inventory::ArrowKind;
use rr_core::stealth::{FIRE_ARROW_LIGHT, NoiseEvent, NoiseKind};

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
/// Seconds a fire arrow keeps burning after it has stuck.
pub const FIRE_BURN_AFTER_STICKING: f32 = 8.0;
/// Gameplay reach of a burning arrow's light in metres; like a level light,
/// its rendered light reaches twice as far.
pub const FIRE_ARROW_REACH: f32 = 2.0;
/// First light-field id of a burning arrow; level lights stay far below.
pub const ARROW_LIGHT_IDS: u32 = 0x4000_0000;
/// Draw power of a bow at full draw.
pub const FULL_DRAW: f32 = 1.0;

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
    /// Draw power the bow loosed it at, from
    /// [`rr_core::bow::MIN_RELEASE_POWER`] to [`FULL_DRAW`]: below
    /// [`rr_core::ai::WOUNDING_DRAW`] a broadhead or fire arrow glances off a
    /// guard who is not unaware (combat design, section 8).
    pub power: f32,
}

/// Marks a fire arrow that water has put out.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Doused;

/// Whether an arrow burns: a fire arrow does in flight and for
/// [`FIRE_BURN_AFTER_STICKING`] seconds after it sticks, unless water has
/// put it out.
pub fn arrow_burns(arrow: &Arrow, doused: bool) -> bool {
    arrow.kind == ArrowKind::Fire
        && !doused
        && (!arrow.stuck || arrow.age < FIRE_BURN_AFTER_STICKING)
}

/// The gameplay light of arrow number `index` while it burns: as bright
/// as a fire arrow on the string ([`FIRE_ARROW_LIGHT`]), reaching
/// [`FIRE_ARROW_REACH`].
pub fn arrow_light(index: u32, arrow: &Arrow, doused: bool) -> Option<GameLight> {
    arrow_burns(arrow, doused).then_some(GameLight {
        id: ARROW_LIGHT_IDS + index,
        kind: LightKind::Candle,
        radius: FIRE_ARROW_REACH,
        intensity: FIRE_ARROW_LIGHT,
        lit: true,
    })
}

/// Height in metres of the guard the hit spheres are measured on; each
/// guard's sphere heights scale with his own height.
pub const STANDARD_HEIGHT: f32 = 1.80;
/// Height of the body sphere's centre above the feet of a guard of
/// [`STANDARD_HEIGHT`].
pub const BODY_CENTRE: f32 = 1.15;
/// Radius of the body sphere, the same for every guard.
pub const BODY_RADIUS: f32 = 0.32;
/// Height of the head sphere's centre above the feet of a guard of
/// [`STANDARD_HEIGHT`].
pub const HEAD_CENTRE: f32 = 1.65;
/// Radius of the head sphere, the same for every guard.
pub const HEAD_RADIUS: f32 = 0.16;
/// Height of both spheres' centres above the ground under a guard who lies
/// knocked out or dead.
pub const LYING_CENTRE: f32 = 0.25;

/// Something an arrow hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitThing {
    /// A level box.
    World,
    /// A guard, in the head or the body.
    Guard(Entity, HitZone),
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

/// First hit along the segment among level boxes and sphere targets. A
/// guard whose body the segment meets first counts as hit in the head when
/// the same segment meets his head too (combat design, section 8); the
/// hit stays where the flight met him first.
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
    let first = walls.chain(bodies).min_by(|x, y| x.t.total_cmp(&y.t))?;
    let HitThing::Guard(guard, HitZone::Body) = first.thing else {
        return Some(first);
    };
    let head = HitThing::Guard(guard, HitZone::Head);
    let both = spheres
        .iter()
        .any(|(thing, c, r)| *thing == head && segment_sphere(a, b, *c, *r).is_some());
    Some(if both {
        Hit {
            thing: head,
            ..first
        }
    } else {
        first
    })
}

/// The body and the head sphere of `guard`, who stands on `feet` and is
/// `height` tall, or lies there when `lying` (combat design, section 8).
pub fn guard_spheres(
    guard: Entity,
    feet: Vec3,
    height: f32,
    lying: bool,
) -> [(HitThing, Vec3, f32); 2] {
    let scale = height / STANDARD_HEIGHT;
    let (body, head) = if lying {
        (LYING_CENTRE, LYING_CENTRE)
    } else {
        (BODY_CENTRE * scale, HEAD_CENTRE * scale)
    };
    [
        (
            HitThing::Guard(guard, HitZone::Body),
            feet + Vec3::Y * body,
            BODY_RADIUS,
        ),
        (
            HitThing::Guard(guard, HitZone::Head),
            feet + Vec3::Y * head,
            HEAD_RADIUS,
        ),
    ]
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
    mut arrows: Query<(Entity, &mut Arrow, &mut Transform, Has<Doused>)>,
    mut guards: Query<
        (
            Entity,
            &mut GuardBrain,
            &Transform,
            &Sighting,
            Option<&GuardInfo>,
        ),
        (Without<Arrow>, Without<Carried>),
    >,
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
    mut wounded: MessageWriter<Wounded>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut spheres: Vec<(HitThing, Vec3, f32)> = Vec::new();
    for (e, brain, t, _, info) in &guards {
        let height = info.map_or(STANDARD_HEIGHT, |i| i.body.height);
        let lying = brain.0.state.is_incapacitated();
        spheres.extend(guard_spheres(e, t.translation, height, lying));
    }
    for (e, d, t) in &dummies {
        if !d.down {
            spheres.push((HitThing::Dummy(e), t.translation + Vec3::Y * 1.2, 0.3));
        }
    }
    let target_list: Vec<StrawTarget> = targets.iter().copied().collect();
    let mut splashes: Vec<Vec3> = Vec::new();
    for (e, mut arrow, mut t, _) in &mut arrows {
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
            HitThing::Guard(g, zone) => {
                if let Ok((_, mut brain, _, sighting, _)) = guards.get_mut(g) {
                    let shooter = point - vel.normalize_or_zero() * 10.0;
                    // The draw power came with the arrow from the bow; what
                    // he saw of the player on his last tick decides whether
                    // he is unaware.
                    let outcome = hit_by_arrow(
                        &mut brain.0,
                        arrow.kind,
                        zone,
                        arrow.power,
                        v3(shooter),
                        sighting.0,
                    );
                    match outcome {
                        HitOutcome::Killed => mission.0.record_kill(),
                        HitOutcome::KnockedOut => mission.0.record_knockout(),
                        HitOutcome::Wounded => {
                            wounded.write(Wounded(g));
                        }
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
                splashes.push(point);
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
                if matches!(hit.thing, HitThing::Guard(..) | HitThing::Dummy(_)) {
                    commands.entity(e).despawn();
                }
            }
        }
    }
    for (e, arrow, t, doused) in &arrows {
        if arrow_burns(arrow, doused)
            && splashes
                .iter()
                .any(|s| s.distance(t.translation) <= DOUSE_RADIUS)
        {
            // The arrow may have hit a guard this tick and be on its way out.
            commands.entity(e).try_insert(Doused);
        }
    }
}

/// Hands the light of every burning arrow to the light field, where the
/// arrow is after this tick's flight.
pub fn publish_arrow_lights(
    arrows: Query<(Entity, &Transform, &Arrow, Has<Doused>)>,
    mut burning: ResMut<BurningArrows>,
) {
    burning.0 = arrows
        .iter()
        .filter_map(|(e, t, a, doused)| {
            arrow_light(e.index_u32(), a, doused).map(|l| (t.translation, l))
        })
        .collect();
}

/// Arrow flight.
#[derive(Debug, Default)]
pub struct ArrowsPlugin;

impl Plugin for ArrowsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BurningArrows>().add_systems(
            FixedUpdate,
            (fly_arrows, publish_arrow_lights)
                .chain()
                .after(crate::player::simulate_player)
                .before(crate::stealth::StealthUpdate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::blueprint::LightKind;
    use crate::player::PlayerState;
    use crate::stealth::{LightFieldRes, PlayerExposure};
    use crate::testing::{game_app, run};
    use rr_core::ai::AwarenessState;
    use rr_core::light::{LightId, falloff};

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
        loose_drawn(app, kind, at, vel, FULL_DRAW)
    }

    /// An arrow of `kind` flying from `at` with `vel`, loosed at `power`.
    fn loose_drawn(app: &mut App, kind: ArrowKind, at: Vec3, vel: Vec3, power: f32) -> Entity {
        app.world_mut()
            .spawn((
                Arrow {
                    vel,
                    kind,
                    stuck: false,
                    age: 0.0,
                    power,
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
        shoot_gerald_at(app, kind, 1.15)
    }

    /// Looses an arrow of `kind` from 0.6 m east of Gerald, `height` above
    /// his feet, straight at him and lets it land.
    fn shoot_gerald_at(app: &mut App, kind: ArrowKind, height: f32) -> (Entity, Entity) {
        let (g, at) = gerald(app);
        let aim = at + Vec3::Y * height;
        let arrow = loose(app, kind, aim + Vec3::X * 0.6, Vec3::NEG_X * 30.0);
        run(app, 4);
        (g, arrow)
    }

    fn state(app: &App, g: Entity) -> AwarenessState {
        app.world().get::<GuardBrain>(g).unwrap().0.state
    }

    #[test]
    fn a_broadhead_kills_an_unaware_guard_and_goes_down_with_him() {
        // In the head (1.65 m above his feet): a head hit kills.
        let mut app = game_app();
        let (g, arrow) = shoot_gerald_at(&mut app, ArrowKind::Broadhead, 1.65);
        assert_eq!(state(&app, g), AwarenessState::Dead);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (1, 0));
        // An arrow in a body is not left stuck in the air.
        assert!(app.world().get_entity(arrow).is_err());
    }

    #[test]
    fn a_broadhead_in_the_body_wounds_an_unaware_guard() {
        let mut app = game_app();
        let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead);
        let brain = &app.world().get::<GuardBrain>(g).unwrap().0;
        assert_eq!(brain.state, AwarenessState::Alerted);
        assert_eq!(brain.points, rr_core::ai::BODY_ARROW_POINTS);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (0, 0));
        assert!(app.world().get_entity(arrow).is_err());
    }

    #[test]
    fn an_arrow_that_meets_body_and_head_in_one_step_takes_the_head() {
        let e = Entity::from_raw_u32(3).unwrap();
        let other = Entity::from_raw_u32(4).unwrap();
        let feet = Vec3::new(0.0, 0.0, -2.0);
        let spheres = [
            (
                HitThing::Guard(e, HitZone::Body),
                feet + Vec3::Y * 1.15,
                0.32,
            ),
            (
                HitThing::Guard(e, HitZone::Head),
                feet + Vec3::Y * 1.65,
                0.16,
            ),
            (
                HitThing::Guard(other, HitZone::Head),
                Vec3::new(0.0, 1.0, -6.0),
                0.16,
            ),
        ];
        // Rising steeply through his chest into his head in one step.
        let (a, b) = (Vec3::new(0.0, 0.7, -1.6), Vec3::new(0.0, 1.8, -2.0));
        let hit = first_hit(a, b, &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Head));
        // Its point stays where the flight met him first: in the body.
        let body = segment_sphere(a, b, spheres[0].1, spheres[0].2).unwrap();
        assert!((hit.t - body).abs() < 1e-6, "{} vs {body}", hit.t);
        // A step that ends in his chest is a body hit.
        let short = a.lerp(b, body + 0.05);
        let hit = first_hit(a, short, &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Body));
        // Another guard's head in the same step does not count.
        let far = (Vec3::new(0.0, 1.15, -1.0), Vec3::new(0.0, 1.0, -7.0));
        let hit = first_hit(far.0, far.1, &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Body));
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
                        power: FULL_DRAW,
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

    fn fire(stuck: bool, age: f32) -> Arrow {
        Arrow {
            vel: Vec3::ZERO,
            kind: ArrowKind::Fire,
            stuck,
            age,
            power: FULL_DRAW,
        }
    }

    fn put(app: &mut App, arrow: Arrow, at: Vec3) -> Entity {
        app.world_mut()
            .spawn((arrow, Transform::from_translation(at)))
            .id()
    }

    fn lit_arrow_ids(app: &App) -> Vec<u32> {
        let field = &app.world().resource::<LightFieldRes>().0;
        let mut ids: Vec<u32> = field
            .sources
            .iter()
            .filter(|s| s.id.0 >= ARROW_LIGHT_IDS && s.lit)
            .map(|s| s.id.0)
            .collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn fire_arrows_burn_in_flight_and_a_while_after_sticking() {
        assert!(
            arrow_burns(&fire(false, 30.0), false),
            "in flight, however long"
        );
        assert!(arrow_burns(&fire(true, 0.0), false));
        assert!(arrow_burns(
            &fire(true, FIRE_BURN_AFTER_STICKING - 0.01),
            false
        ));
        assert!(!arrow_burns(&fire(true, FIRE_BURN_AFTER_STICKING), false));
        assert!(!arrow_burns(&fire(false, 0.0), true), "water, at once");
        assert!(!arrow_burns(&fire(true, 0.0), true));
        for kind in ArrowKind::ALL {
            let arrow = Arrow {
                kind,
                ..fire(false, 0.0)
            };
            assert_eq!(arrow_burns(&arrow, false), kind == ArrowKind::Fire);
        }
        assert!((FIRE_BURN_AFTER_STICKING - 8.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_burning_fire_arrows_light_is_the_light_on_the_string() {
        let light = arrow_light(7, &fire(false, 0.0), false).unwrap();
        assert_eq!(
            light,
            GameLight {
                id: ARROW_LIGHT_IDS + 7,
                kind: LightKind::Candle,
                radius: 2.0,
                intensity: FIRE_ARROW_LIGHT,
                lit: true,
            }
        );
        assert_eq!(
            arrow_light(7, &fire(true, FIRE_BURN_AFTER_STICKING), false),
            None
        );
        assert_eq!(arrow_light(7, &fire(false, 0.0), true), None);
        let plain = Arrow {
            kind: ArrowKind::Broadhead,
            ..fire(false, 0.0)
        };
        assert_eq!(arrow_light(7, &plain, false), None);
    }

    #[test]
    fn fire_arrows_light_the_field_and_the_thief_until_they_burn_down() {
        let mut app = game_app();
        run(&mut app, 3);
        let before = app.world().resource::<PlayerExposure>().illumination;
        let feet = app.world().resource::<PlayerState>().position();
        let flying = put(&mut app, fire(false, 0.0), feet + Vec3::Y * 30.0);
        let stuck = put(&mut app, fire(true, 0.0), feet + Vec3::X * 0.5);
        let plain = Arrow {
            kind: ArrowKind::Broadhead,
            ..fire(false, 0.0)
        };
        put(&mut app, plain, feet + Vec3::new(0.0, 30.0, 3.0));
        run(&mut app, 3);
        let id = |e: Entity| ARROW_LIGHT_IDS + e.index_u32();
        let mut both = vec![id(flying), id(stuck)];
        both.sort_unstable();
        assert_eq!(lit_arrow_ids(&app), both, "no light for a plain arrow");
        // The light moves with the arrow in flight.
        let field = &app.world().resource::<LightFieldRes>().0;
        let source = field.get(LightId(id(flying))).unwrap().clone();
        let at = app.world().get::<Transform>(flying).unwrap().translation;
        assert_eq!(source.pos, crate::bridge::v3(at));
        assert!(at.y < feet.y + 30.0, "it falls");
        assert_eq!(source.kind, rr_core::light::LightKind::Candle);
        assert!((source.radius - FIRE_ARROW_REACH).abs() < f32::EPSILON);
        assert!((source.intensity - FIRE_ARROW_LIGHT).abs() < f32::EPSILON);
        // The arrow stuck in the ground beside the thief lights them, wall
        // and floor boxes included.
        let chest = crate::stealth::chest(app.world().resource::<PlayerState>());
        let reach = chest.distance(feet + Vec3::X * 0.5) / FIRE_ARROW_REACH;
        let added = FIRE_ARROW_LIGHT * falloff(reach);
        assert!(added > 0.01, "{added}");
        let lit = app.world().resource::<PlayerExposure>().illumination;
        assert!(
            (lit - (before + added).min(1.0)).abs() < 1e-4,
            "{before} -> {lit}"
        );
        // It burns down after a while; water puts the other out at once.
        app.world_mut().get_mut::<Arrow>(stuck).unwrap().age = FIRE_BURN_AFTER_STICKING;
        app.world_mut().entity_mut(flying).insert(Doused);
        run(&mut app, 3);
        assert_eq!(lit_arrow_ids(&app), Vec::<u32>::new());
        let dark = app.world().resource::<PlayerExposure>().illumination;
        assert!((dark - before).abs() < 1e-4, "{before} -> {dark}");
    }

    #[test]
    fn a_water_splash_puts_out_fire_arrows_near_it_only() {
        let mut app = game_app();
        let feet = app.world().resource::<PlayerState>().position();
        let spot = feet + Vec3::X;
        let near = put(&mut app, fire(true, 0.0), spot + Vec3::Z * 0.5);
        let far = put(&mut app, fire(true, 0.0), spot + Vec3::Z * 3.0);
        let water = Arrow {
            vel: Vec3::Y * -20.0,
            kind: ArrowKind::Water,
            stuck: false,
            age: 0.0,
            power: FULL_DRAW,
        };
        let splash = put(&mut app, water, spot + Vec3::Y * 0.5);
        run(&mut app, 6);
        assert!(app.world().get_entity(splash).is_err(), "it burst");
        assert!(app.world().get::<Doused>(near).is_some());
        assert!(app.world().get::<Doused>(far).is_none());
        assert_eq!(lit_arrow_ids(&app), vec![ARROW_LIGHT_IDS + far.index_u32()]);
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
        let near = [(
            HitThing::Guard(e, HitZone::Body),
            Vec3::new(0.0, 0.0, -2.0),
            0.3,
        )];
        let a = Vec3::ZERO;
        let b = Vec3::new(0.0, 0.0, -6.0);
        assert_eq!(
            first_hit(a, b, &[wall], &near).unwrap().thing,
            HitThing::Guard(e, HitZone::Body)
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

    fn close(got: f32, want: f32) -> bool {
        (got - want).abs() < 1e-5
    }

    /// Frames out of the next `frames` in which guard `g` flinches, and how
    /// far back he was jolted at most.
    fn flinching(app: &mut App, g: Entity, frames: usize) -> (usize, f32) {
        let (mut count, mut most) = (0, 0.0_f32);
        for _ in 0..frames {
            run(app, 1);
            if let Some(f) = app.world().get::<crate::flinch::Flinch>(g) {
                count += 1;
                most = most.max(f.weight());
            }
        }
        (count, most)
    }

    #[test]
    fn the_head_sphere_scales_with_the_guards_height() {
        let e = Entity::from_raw_u32(3).unwrap();
        let feet = Vec3::new(1.0, 0.5, -2.0);
        let at = |sphere: (HitThing, Vec3, f32)| sphere.1.y - feet.y;
        // A guard of 1.80 m: the body 1.15 m up, the head 1.65 m.
        let [body, head] = guard_spheres(e, feet, STANDARD_HEIGHT, false);
        assert_eq!(body.0, HitThing::Guard(e, HitZone::Body));
        assert_eq!(head.0, HitThing::Guard(e, HitZone::Head));
        assert!(body.1.xz() == feet.xz() && head.1.xz() == feet.xz());
        assert!(close(at(body), 1.15) && close(at(head), 1.65));
        assert!(close(body.2, 0.32) && close(head.2, 0.16));
        // Ottokar, 1.68 m: his head point at 1.54 m; the radii stay.
        let [body, head] = guard_spheres(e, feet, 1.68, false);
        assert!(close(at(head), 1.54), "{}", at(head));
        assert!(close(at(body), 1.15 * 1.68 / 1.8), "{}", at(body));
        assert!(close(body.2, 0.32) && close(head.2, 0.16));
        // Gerald, 1.84 m.
        let [body, head] = guard_spheres(e, feet, 1.84, false);
        assert!(close(at(head), 1.65 * 1.84 / 1.8) && close(at(body), 1.15 * 1.84 / 1.8));
        // Lying, both at 0.25 m whatever his height.
        for height in [1.68, 1.84] {
            let [body, head] = guard_spheres(e, feet, height, true);
            assert!(close(at(body), 0.25) && close(at(head), 0.25), "{height}");
            assert!(close(body.2, 0.32) && close(head.2, 0.16));
        }
        // In the yard, Gerald in Ottokar's body: an arrow at 1.42 m meets
        // his head (1.38 to 1.70 m) above his body (up to 1.39 m) and kills
        // him; one at 1.78 m flies over him.
        let ottokar = |app: &mut App| {
            let (g, _) = gerald(app);
            app.world_mut()
                .get_mut::<crate::guards::GuardInfo>(g)
                .unwrap()
                .body = crate::guards::model::OTTOKAR;
        };
        let mut app = game_app();
        ottokar(&mut app);
        let (g, _) = shoot_gerald_at(&mut app, ArrowKind::Broadhead, 1.42);
        assert_eq!(state(&app, g), AwarenessState::Dead);
        let mut app = game_app();
        ottokar(&mut app);
        let (g, arrow) = shoot_gerald_at(&mut app, ArrowKind::Broadhead, 1.78);
        let brain = &app.world().get::<GuardBrain>(g).unwrap().0;
        assert_eq!(brain.points, 0);
        assert!(!brain.state.is_incapacitated());
        assert!(app.world().get_entity(arrow).is_ok(), "it flew on");
        // A guard without a look (only test scenes spawn one) counts as
        // 1.80 m tall: the same arrow at 1.78 m meets his head.
        let mut app = game_app();
        let (g, _) = gerald(&mut app);
        app.world_mut()
            .entity_mut(g)
            .remove::<crate::guards::GuardInfo>();
        let (g, _) = shoot_gerald_at(&mut app, ArrowKind::Broadhead, 1.78);
        assert_eq!(state(&app, g), AwarenessState::Dead);
    }

    #[test]
    fn an_arrow_at_the_knees_flies_on() {
        // Nothing below the body sphere is hit: 0.5 m up, the arrow passes
        // Gerald (1.84 m, body sphere from 0.86 m up) and flies on.
        let mut app = game_app();
        let (_, at) = gerald(&mut app);
        let (g, arrow) = shoot_gerald_at(&mut app, ArrowKind::Broadhead, 0.5);
        let brain = &app.world().get::<GuardBrain>(g).unwrap().0;
        assert_eq!(brain.points, 0);
        assert!(!brain.state.is_incapacitated());
        let past = app.world().get::<Transform>(arrow).unwrap().translation;
        assert!(past.x < at.x - BODY_RADIUS, "{past} vs {at}");
        assert_eq!((app.world().resource::<Mission>().0.kills), 0);
    }

    #[test]
    fn an_arrow_from_the_north_turns_the_guard_north() {
        // Gerald walks his round east and west. A broadhead from the north
        // in his body wounds him, and he turns to where it came from.
        let mut app = game_app();
        let (g, at) = gerald(&mut app);
        let facing = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.facing;
        assert!(facing(&app).z.abs() < 0.5, "{:?}", facing(&app));
        let chest = at + Vec3::Y * 1.15;
        loose(
            &mut app,
            ArrowKind::Broadhead,
            chest + Vec3::NEG_Z * 0.6,
            Vec3::Z * 30.0,
        );
        run(&mut app, 4);
        let brain = app.world().get::<GuardBrain>(g).unwrap().0.clone();
        assert_eq!(brain.points, rr_core::ai::BODY_ARROW_POINTS);
        assert_eq!(brain.state, AwarenessState::Alerted);
        let known = brain.last_known.expect("he knows where it came from");
        assert!(known.z < at.z - 5.0, "{known:?}");
        run(&mut app, 60);
        let f = facing(&app);
        assert!(f.z < -0.9, "he faces north: {f:?}");
        let body = app.world().get::<Transform>(g).unwrap().rotation;
        let north = Quat::from_rotation_y(crate::guards::yaw_towards(Vec3::NEG_Z));
        assert!(body.angle_between(north) < 0.3, "{body:?}");
    }

    #[test]
    fn an_arrow_wound_plays_a_flinch() {
        // A body hit that leaves him standing plays the sword's flinch of
        // 0.25 s: the frame of the wound and fourteen more.
        let mut app = game_app();
        let (g, at) = gerald(&mut app);
        let chest = at + Vec3::Y * 1.15;
        loose(
            &mut app,
            ArrowKind::Broadhead,
            chest + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
        );
        let (frames, most) = flinching(&mut app, g, 60);
        let brain = &app.world().get::<GuardBrain>(g).unwrap().0;
        assert_eq!(brain.points, rr_core::ai::BODY_ARROW_POINTS);
        assert!(!brain.state.is_incapacitated(), "{:?}", brain.state);
        assert_eq!(frames, 15);
        assert!((most - 1.0).abs() < 0.05, "{most}");
        // A head hit that kills plays the fall, not a flinch.
        let mut app = game_app();
        let (g, at) = gerald(&mut app);
        let head = at + Vec3::Y * 1.65;
        loose(
            &mut app,
            ArrowKind::Broadhead,
            head + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
        );
        assert_eq!(flinching(&mut app, g, 60).0, 0);
        assert_eq!(state(&app, g), AwarenessState::Dead);
        // A quick arrow that glances off an alert guard only startles him.
        let mut app = game_app();
        let (g, at) = gerald(&mut app);
        app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Alerted;
        loose_drawn(
            &mut app,
            ArrowKind::Broadhead,
            chest_of(at) + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
            rr_core::bow::MIN_RELEASE_POWER,
        );
        assert_eq!(flinching(&mut app, g, 60).0, 0);
        assert_eq!(app.world().get::<GuardBrain>(g).unwrap().0.points, 0);
    }

    fn chest_of(feet: Vec3) -> Vec3 {
        feet + Vec3::Y * 1.15
    }
}
