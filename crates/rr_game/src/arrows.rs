// SPDX-License-Identifier: GPL-3.0-or-later
//! Arrows in flight: gravity, a swept segment against the level, guards,
//! the dummy and the straw targets, and what each arrow kind does on impact.
//!
//! Each guard has a body and a head sphere, at heights that scale with his
//! own ([`guard_spheres`]). An arrow carries the draw power it left the bow
//! with to the hit rule, and a wound that leaves the guard standing sends
//! [`Wounded`], so he flinches as from a sword (combat design, section 8).
//!
//! A broadhead sticks where the level keeps it: in wood, earth, straw and
//! the other materials of [`Stuff::keeps`], and stays there, as does an
//! arrow that comes to lie; at most 60 stay, and one in a guard stays in
//! him ([`stay`]). From stone, plaster, metal and
//! the rest it drops at once and lies on the highest box below the face
//! ([`stuff::drop_point`]), or is gone when nothing below catches it; one
//! in four of those that met something hard breaks ([`stuff::breaks`],
//! seeded by the level's name and the [`ShotCount`]); the level's edge and
//! the railings (`Air`) never break one, and a fire arrow never breaks. A
//! dropped arrow lies along the face it fell from ([`lying`]); a broken one
//! snaps and throws a few splinters ([`splinters`], Q85). Blunt arrows thud loudly and never stick: they
//! drop from every material, and off a guard at his feet. So does a
//! broadhead that glances off a guard; neither breaks there. The drop makes
//! no second noise: the impact's noise has already sounded at the hit.
//! A poison arrow is used up at impact, like a water arrow.
//! Water arrows burst and put out flames within [`DOUSE_RADIUS`] of the
//! splash, both the rendered light and the gameplay light field (which is
//! rebuilt from the same [`GameLight`] entities).
//!
//! A fire arrow burns in flight and for [`FIRE_BURN_AFTER_STICKING`] seconds
//! after it sticks or comes to lie; a water splash within [`DOUSE_RADIUS`]
//! puts it out at once ([`Doused`]). Then it is used up and gone. While it burns it adds its own light to the light
//! field ([`arrow_light`], handed over in [`BurningArrows`]), so guards
//! see a thief standing near it.

use crate::bridge::v3;
use crate::collision::Aabb;
use crate::flinch::Wounded;
use crate::guards::{Carried, GuardBrain, GuardInfo, LastSight};
use crate::interact::{Dummy, Mission, StrawTarget, YardState};
use crate::level::blueprint::{LightKind, Stuff};
use crate::level::stuff::{self, DROP_OUT};
use crate::level::{GameLight, LevelBlueprint, StaticWorld};
use crate::mission_level::wear::seed_of;
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{BurningArrows, Noise};
use bevy::prelude::*;
use rr_core::ai::{HitOutcome, HitZone, hit_by_arrow};
use rr_core::inventory::ArrowKind;
use rr_core::stealth::{FIRE_ARROW_LIGHT, NoiseEvent, NoiseKind};

pub mod lying;
pub mod splinters;
pub mod stay;

/// Gravity in m/s².
pub const GRAVITY: f32 = 9.81;
/// Water splash reach in metres.
pub const DOUSE_RADIUS: f32 = 1.0;
/// Hit radius of a straw target's painted face.
pub const TARGET_RADIUS: f32 = 0.5;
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

/// The count of arrows that have hit something since the mission started
/// or was loaded (D10 of plan v0.10.0). It numbers each impact, so the
/// impact of number `n` seeds whether an arrow that drops there breaks
/// ([`stuff::breaks`]). Not saved: a start and a load set it to 0.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShotCount(pub u32);

/// Where an arrow comes to rest after its impact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rest {
    /// It stays stuck where it hit.
    Stuck,
    /// It lies at this point.
    Lies(Vec3),
    /// It stays in this guard.
    InGuard(Entity),
    /// It broke on something hard and is gone: it snaps and splinters
    /// ([`splinters`]).
    Broken,
    /// It is gone, unbroken: used up, or nothing caught it.
    Gone,
}

/// Where an arrow of `kind` that hit the level and met `met` there comes
/// to rest: a poison arrow is used up; any other sticks where the
/// material keeps it, unless it is blunt (a box
/// without a material keeps, as every box did before D10); else at `lies`,
/// the drop point, unless nothing caught it there (gone) or it breaks. It
/// breaks when `roll` says so ([`stuff::breaks`]) and what it met is hard: a
/// material that does not keep, other than `Air` (the level's edge, a
/// railing) and `Water`. A fire arrow never breaks: it burns on where it
/// lies.
pub fn rest_in_level(kind: ArrowKind, met: Option<Stuff>, lies: Option<Vec3>, roll: bool) -> Rest {
    let keeps = met.is_none_or(Stuff::keeps);
    let hard = met.is_some_and(|m| !m.keeps() && !matches!(m, Stuff::Air | Stuff::Water));
    match lies {
        _ if kind == ArrowKind::Poison => Rest::Gone,
        _ if keeps && kind != ArrowKind::Blunt => Rest::Stuck,
        Some(at) if !(hard && roll) || kind == ArrowKind::Fire => Rest::Lies(at),
        Some(_) => Rest::Broken,
        None => Rest::Gone,
    }
}

/// Where an arrow of `kind` that hit `guard` with `outcome` comes to
/// rest: a blunt arrow, and a broadhead that glanced off him, lie at
/// `below`, the point under the hit, unbroken; a broadhead that did not
/// glance off stays in him; every other arrow is gone (fire, water and
/// poison are used up).
pub fn rest_on_guard(
    kind: ArrowKind,
    outcome: HitOutcome,
    below: Option<Vec3>,
    guard: Entity,
) -> Rest {
    match (kind, outcome, below) {
        (ArrowKind::Blunt, _, Some(at))
        | (ArrowKind::Broadhead, HitOutcome::Startled, Some(at)) => Rest::Lies(at),
        (ArrowKind::Broadhead, o, _) if o != HitOutcome::Startled => Rest::InGuard(guard),
        _ => Rest::Gone,
    }
}

/// What an arrow meets at `hit` on the level ([`stuff::material_at`]), or
/// `None` on a box without a material, which only a world built by hand
/// in a test has.
pub fn met_at(world: &StaticWorld, hit: &stuff::Hit) -> Option<Stuff> {
    world.stuff.get(hit.index).map(|own| {
        let top = world.collision.boxes[hit.index].max.y;
        stuff::material_at(
            &world.zones,
            &world.coverings,
            *own,
            top,
            hit.point,
            hit.normal,
        )
    })
}

/// The rotation of an arrow that lies after a flight with velocity `vel`:
/// flat, pointing where it flew.
pub fn lying_rotation(vel: Vec3) -> Quat {
    arrow_rotation(vel.with_y(0.0))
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
    /// A level box, where and how the flight met it.
    World(stuff::Hit),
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
    crate::level::stuff::face_hit(a, b, aabb).map(|(t, _)| t)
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

/// First hit along the segment among level boxes, made of `stuff` (same
/// index; of boxes met at the same distance one that is not `Air` wins,
/// [`stuff::first_hit`]), and sphere targets. A
/// guard whose body the segment meets first counts as hit in the head when
/// the same segment meets his head too (combat design, section 8); the
/// hit stays where the flight met him first.
pub fn first_hit(
    a: Vec3,
    b: Vec3,
    boxes: &[Aabb],
    stuff: &[Stuff],
    spheres: &[(HitThing, Vec3, f32)],
) -> Option<Hit> {
    let walls = stuff::first_hit(a, b, boxes, stuff).map(|h| Hit {
        t: h.t,
        thing: HitThing::World(h),
    });
    let bodies = spheres
        .iter()
        .filter_map(|(thing, c, r)| segment_sphere(a, b, *c, *r).map(|t| Hit { t, thing: *thing }));
    let first = walls
        .into_iter()
        .chain(bodies)
        .min_by(|x, y| x.t.total_cmp(&y.t))?;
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
            &LastSight,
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
    level: Res<LevelBlueprint>,
    mut shots: ResMut<ShotCount>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
    mut wounded: MessageWriter<Wounded>,
    frames: stay::GuardFrames,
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
    for (e, mut arrow, mut t, doused) in &mut arrows {
        arrow.age += dt;
        if arrow.stuck {
            // At rest it stays, but a fire arrow is used up once it has
            // burnt out or is put out.
            if arrow.kind == ArrowKind::Fire && !arrow_burns(&arrow, doused) {
                commands.entity(e).despawn();
            }
            continue;
        }
        let from = t.translation;
        let vel = arrow.vel - Vec3::Y * GRAVITY * dt;
        let to = from + vel * dt;
        arrow.vel = vel;
        let Some(hit) = first_hit(from, to, &world.collision.boxes, &world.stuff, &spheres) else {
            t.translation = to;
            t.rotation = arrow_rotation(vel);
            if to.y < -5.0 {
                commands.entity(e).despawn();
            }
            continue;
        };
        let point = from.lerp(to, hit.t);
        t.translation = point;
        let number = shots.0;
        shots.0 += 1;
        // The face of a level box it met, and where an arrow off it lies.
        let mut face = None;
        let rest = match hit.thing {
            HitThing::Guard(g, zone) => {
                let (mut outcome, mut below) = (HitOutcome::NoEffect, None);
                if let Ok((_, mut brain, feet, sighting, _)) = guards.get_mut(g) {
                    let shooter = point - vel.normalize_or_zero() * 10.0;
                    // The draw power came with the arrow from the bow; what
                    // he saw of the player on his last tick decides whether
                    // he is unaware.
                    outcome = hit_by_arrow(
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
                    below = below_guard(&world, feet.translation, point);
                }
                rest_on_guard(arrow.kind, outcome, below, g)
            }
            HitThing::Dummy(d) => {
                if let Ok((_, mut dummy, _)) = dummies.get_mut(d) {
                    dummy.wobble = 0.6;
                }
                Rest::Gone
            }
            HitThing::World(h) => {
                if let Some(i) = target_at(point, &target_list) {
                    yard.targets_hit.insert(i);
                }
                let met = met_at(&world, &h);
                let lies = stuff::drop_point(&world.collision.boxes, &world.stuff, &h);
                face = Some((h.normal, lies));
                let roll = stuff::breaks(seed_of(&level.0.layout.name), number);
                rest_in_level(arrow.kind, met, lies, roll)
            }
        };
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
                continue;
            }
            ArrowKind::Blunt => {
                noise.write(Noise(NoiseEvent {
                    pos: v3(point),
                    loudness: BLUNT_LOUDNESS,
                    kind: NoiseKind::ArrowImpact,
                }));
                sfx.write(Sfx::at(SoundId::ArrowImpact, point));
            }
            _ => {
                noise.write(Noise(NoiseEvent::new(NoiseKind::ArrowImpact, v3(point))));
                sfx.write(Sfx::at(SoundId::ArrowImpact, point));
            }
        }
        // Only an arrow that broke snaps.
        if let (Rest::Broken, Some((normal, Some(below)))) = (rest, face) {
            splinters::snap(&mut commands, &mut sfx, point, normal, below.y, number);
        }
        // The noise has sounded at the hit; where it comes to rest is silent.
        match rest {
            Rest::Stuck => {}
            Rest::Lies(at) => {
                let normal = face.map(|(n, _)| n);
                (t.translation, t.rotation) =
                    lying::pose(&world.collision.boxes, &world.stuff, at, vel, normal);
            }
            Rest::InGuard(g) => {
                let Some(pose) = frames.pose(g) else {
                    commands.entity(e).despawn();
                    continue;
                };
                let held = pose.seat(g, point, vel);
                *t = pose.place(&held);
                commands.entity(e).insert(held);
            }
            Rest::Broken | Rest::Gone => {
                commands.entity(e).despawn();
                continue;
            }
        }
        arrow.stuck = true;
        arrow.age = 0.0;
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

/// The point under a hit on a guard who stands on `feet`: on the highest
/// box below a point [`DROP_OUT`] out from his middle, past `point`.
pub fn below_guard(world: &StaticWorld, feet: Vec3, point: Vec3) -> Option<Vec3> {
    let out = (point - feet).with_y(0.0).normalize_or_zero();
    stuff::rest_below(&world.collision.boxes, &world.stuff, point + out * DROP_OUT)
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
        app.init_resource::<BurningArrows>()
            .init_resource::<ShotCount>()
            .init_resource::<stay::RestCount>()
            .add_systems(
                FixedUpdate,
                (fly_arrows, stay::keep_the_newest, publish_arrow_lights)
                    .chain()
                    .after(crate::player::simulate_player)
                    // A yard door that starts to swing in this tick has
                    // dropped its arrows and moved its box first.
                    .after(crate::level::sync_static_world)
                    .before(crate::stealth::StealthUpdate),
            )
            .add_systems(
                Update,
                (splinters::spring_splinters, splinters::fly_splinters).chain(),
            )
            // After everything in `Update` that poses or moves a guard (a
            // body put down included), before the frame is drawn.
            .add_systems(
                PostUpdate,
                (stay::follow_guards, lying::raise_lying_arrows)
                    .chain()
                    .before(bevy::transform::TransformSystems::Propagate),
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
        // The arrow stays in him and goes down with him.
        let held = app.world().get::<stay::HeldBy>(arrow).map(|h| h.guard);
        assert_eq!(held, Some(g));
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
        let held = app.world().get::<stay::HeldBy>(arrow).map(|h| h.guard);
        assert_eq!(held, Some(g), "it stays in him");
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
        let hit = first_hit(a, b, &[], &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Head));
        // Its point stays where the flight met him first: in the body.
        let body = segment_sphere(a, b, spheres[0].1, spheres[0].2).unwrap();
        assert!((hit.t - body).abs() < 1e-6, "{} vs {body}", hit.t);
        // A step that ends in his chest is a body hit.
        let short = a.lerp(b, body + 0.05);
        let hit = first_hit(a, short, &[], &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Body));
        // Another guard's head in the same step does not count.
        let far = (Vec3::new(0.0, 1.15, -1.0), Vec3::new(0.0, 1.0, -7.0));
        let hit = first_hit(far.0, far.1, &[], &[], &spheres).unwrap();
        assert_eq!(hit.thing, HitThing::Guard(e, HitZone::Body));
    }

    #[test]
    fn a_blunt_arrow_knocks_out_an_unaware_guard_with_a_loud_thud() {
        let mut app = listening_app();
        let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Blunt);
        assert_eq!(state(&app, g), AwarenessState::Unconscious);
        let m = &app.world().resource::<Mission>().0;
        assert_eq!((m.kills, m.knockouts), (0, 1));
        // A blunt arrow never sticks: it lies at his feet.
        let a = *app.world().get::<Arrow>(arrow).expect("it lies");
        let p = app.world().get::<Transform>(arrow).unwrap().translation;
        let (_, feet) = gerald(&mut app);
        assert!(a.stuck && (p.y - feet.y).abs() < 1e-3, "{p} vs {feet}");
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
    fn an_arrow_in_wood_stays() {
        use rr_core::campaign::MissionId;
        // Shot into the wainscot, then an hour on: it is still there.
        let mut app = mission(MissionId::Mansion);
        let arrow = shoot(&mut app, ArrowKind::Broadhead, WAINSCOT, Vec3::Z);
        let (a, t) = rest_of(&app, arrow).expect("it stuck");
        assert!(a.stuck);
        app.world_mut().get_mut::<Arrow>(arrow).unwrap().age = 3600.0;
        run(&mut app, 4);
        let (_, later) = rest_of(&app, arrow).expect("it stays");
        assert_eq!(later.translation, t.translation);
    }

    #[test]
    fn a_fire_arrow_is_used_up_when_it_burns_out_or_is_put_out() {
        let mut app = game_app();
        let burning = put(
            &mut app,
            fire(true, FIRE_BURN_AFTER_STICKING - 0.5),
            Vec3::Y,
        );
        let burnt = put(
            &mut app,
            fire(true, FIRE_BURN_AFTER_STICKING + 0.01),
            Vec3::Y,
        );
        let doused = put(&mut app, fire(true, 0.0), Vec3::Y);
        app.world_mut().entity_mut(doused).insert(Doused);
        run(&mut app, 2);
        assert!(app.world().get_entity(burning).is_ok(), "it still burns");
        assert!(app.world().get_entity(burnt).is_err(), "burnt out");
        assert!(app.world().get_entity(doused).is_err(), "put out");
        run(&mut app, 40);
        assert!(
            app.world().get_entity(burning).is_err(),
            "burnt out at last"
        );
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
        // Put out, the near one is used up (D10 of plan v0.10.0).
        assert!(app.world().get_entity(near).is_err(), "put out and used up");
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
            first_hit(a, b, &[wall], &[], &near).unwrap().thing,
            HitThing::Guard(e, HitZone::Body)
        );
        let far = [(HitThing::Dummy(e), Vec3::new(0.0, 0.0, -5.8), 0.3)];
        let hit = first_hit(a, b, &[wall], &[], &far).unwrap();
        let HitThing::World(h) = hit.thing else {
            panic!("{hit:?}");
        };
        assert_eq!((h.index, h.normal), (0, Vec3::Z));
        assert!((hit.t - 4.0 / 6.0).abs() < 1e-6);
        // Of two boxes met in one plane the one that is not Air counts, in
        // either order: the edge of a level and a house front.
        let edge = Aabb {
            max: Vec3::new(2.0, 2.0, -4.0),
            ..wall
        };
        for (boxes, stuff, want) in [
            ([edge, wall], [Stuff::Air, Stuff::Stone], 1),
            ([wall, edge], [Stuff::Stone, Stuff::Air], 0),
        ] {
            let hit = first_hit(a, b, &boxes, &stuff, &[]).unwrap();
            let HitThing::World(h) = hit.thing else {
                panic!("{hit:?}");
            };
            assert_eq!(h.index, want);
        }
        assert_eq!(
            first_hit(a, Vec3::new(0.0, 0.0, -1.0), &[wall], &[], &far),
            None
        );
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
        // One that lies points flat where it flew, and along -Z when it
        // came straight down.
        let lying = lying_rotation(Vec3::new(3.0, -4.0, 0.0)) * Vec3::NEG_Z;
        assert!(lying.abs_diff_eq(Vec3::X, 1e-5), "{lying}");
        assert_eq!(lying_rotation(Vec3::NEG_Y), Quat::IDENTITY);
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

    // ---- where an arrow comes to rest (D10 of plan v0.10.0, B3a) ----

    /// A mission level as the game builds it.
    fn mission(id: rr_core::campaign::MissionId) -> App {
        let mut app = game_app();
        crate::flow::start_mission(app.world_mut(), id);
        run(&mut app, 3);
        app
    }

    /// Impact numbers whose drop off stone breaks, and one whose drop does
    /// not, by the seed of each level's name: in the mansion impacts 0, 3,
    /// 6, 10 and 15 of the first 16 break; in the yard 4, 11 and 12 (T2).
    const MANSION_BREAKS: u32 = 0;
    const MANSION_WHOLE: u32 = 1;
    const YARD_BREAKS: u32 = 4;

    fn set_count(app: &mut App, n: u32) {
        app.world_mut().resource_mut::<ShotCount>().0 = n;
    }

    fn count(app: &App) -> u32 {
        app.world().resource::<ShotCount>().0
    }

    /// Looses an arrow of `kind` from `from` at 30 m/s along `dir` and
    /// lets it land.
    fn shoot(app: &mut App, kind: ArrowKind, from: Vec3, dir: Vec3) -> Entity {
        let arrow = loose(app, kind, from, dir * 30.0);
        run(app, 12);
        arrow
    }

    /// The arrow and where it is, if it is still there.
    fn rest_of(app: &App, arrow: Entity) -> Option<(Arrow, Transform)> {
        let a = *app.world().get::<Arrow>(arrow)?;
        Some((a, *app.world().get::<Transform>(arrow)?))
    }

    /// In the mansion's guest room upstairs: the oak wainscot on the
    /// outer wall, 4.0 m up, and the plaster above its rail.
    const WAINSCOT: Vec3 = Vec3::new(-7.0, 4.0, 5.0);
    const PLASTER: Vec3 = Vec3::new(-7.0, 5.2, 5.0);
    /// Where an arrow that drops from that wall lies: on the upper floor,
    /// 0.1 m in front of the wall.
    const ON_THE_FLOOR: Vec3 = Vec3::new(-7.0, 3.5, 7.4);

    #[test]
    fn a_blunt_arrow_drops_from_wood() {
        use rr_core::campaign::MissionId;
        // Even at an impact number whose drop would break off stone.
        let mut app = mission(MissionId::Mansion);
        set_count(&mut app, MANSION_BREAKS);
        let blunt = shoot(&mut app, ArrowKind::Blunt, WAINSCOT, Vec3::Z);
        let (a, t) = rest_of(&app, blunt).expect("it lies, unbroken");
        assert!(a.stuck);
        assert!(
            t.translation.abs_diff_eq(ON_THE_FLOOR, 1e-3),
            "{}",
            t.translation
        );
        // Flat, along the wall: after a square hit, to the left of the
        // face's normal seen from above (`lying::direction`).
        let along = t.rotation * Vec3::NEG_Z;
        assert!(along.abs_diff_eq(Vec3::NEG_X, 1e-3), "{along}");
        // A broadhead stays in the wainscot where it hit.
        let broadhead = shoot(&mut app, ArrowKind::Broadhead, WAINSCOT, Vec3::Z);
        let (a, t) = rest_of(&app, broadhead).expect("it stays");
        assert!(a.stuck);
        let p = t.translation;
        assert!((p.z - 7.5).abs() < 1e-3 && p.y > 3.9 && p.y < 4.0, "{p}");
    }

    #[test]
    fn a_fire_arrow_that_drops_from_stone_burns_where_it_lies() {
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        set_count(&mut app, MANSION_WHOLE);
        let fire = shoot(&mut app, ArrowKind::Fire, PLASTER, Vec3::Z);
        let (a, t) = rest_of(&app, fire).expect("it lies");
        assert!(a.stuck && a.age < 0.15, "{a:?}");
        assert!(
            t.translation.abs_diff_eq(ON_THE_FLOOR, 1e-3),
            "{}",
            t.translation
        );
        // Its light lies with it, and burns out after 8 s.
        let lights = |app: &App| app.world().resource::<BurningArrows>().0.clone();
        let burning = lights(&app);
        assert_eq!(burning.len(), 1);
        assert!(
            burning[0].0.abs_diff_eq(ON_THE_FLOOR, 1e-3),
            "{:?}",
            burning[0]
        );
        run(&mut app, 430);
        assert_eq!(lights(&app).len(), 1, "it burns on");
        run(&mut app, 70);
        assert!(lights(&app).is_empty(), "burnt out");
        assert!(rest_of(&app, fire).is_none(), "burnt out, it is used up");
    }

    #[test]
    fn a_fire_arrow_never_breaks_off_stone() {
        // At an impact number whose drop breaks a broadhead off the
        // plaster, a fire arrow lies on the floor and burns (finding #1 of
        // the review of B3a).
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        set_count(&mut app, MANSION_BREAKS);
        let fire = shoot(&mut app, ArrowKind::Fire, PLASTER, Vec3::Z);
        let (a, t) = rest_of(&app, fire).expect("it lies, unbroken");
        assert!(a.stuck && a.age < 0.15, "{a:?}");
        assert!(
            t.translation.abs_diff_eq(ON_THE_FLOOR, 1e-3),
            "{}",
            t.translation
        );
        let burning = app.world().resource::<BurningArrows>().0.clone();
        assert_eq!(burning.len(), 1, "it burns");
        assert_eq!(count(&app), MANSION_BREAKS + 1);
    }

    #[test]
    fn a_dropped_arrow_lies_along_the_wall_out_of_it() {
        // Off the plaster a fire arrow lies along the wall, its point and
        // its flame 0.1 m in front of it (finding #3 of the review of B3a).
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        set_count(&mut app, MANSION_WHOLE);
        let fire = shoot(&mut app, ArrowKind::Fire, PLASTER, Vec3::Z);
        let (_, t) = rest_of(&app, fire).expect("it lies");
        let along = t.rotation * Vec3::NEG_Z;
        assert!(along.abs_diff_eq(Vec3::NEG_X, 1e-3), "{along}");
        let flame = t.translation + t.rotation * crate::viewmodel::fire::FIRE_TIP;
        let tip = t.translation + t.rotation * (Vec3::NEG_Z * lying::TIP);
        for p in [flame, tip] {
            assert!((p.z - ON_THE_FLOOR.z).abs() < 1e-3, "{p}");
        }
        // Shot at a slant, it lies the way it flew along the wall.
        set_count(&mut app, MANSION_WHOLE);
        let slant = Vec3::new(0.28, 0.0, 0.96);
        let arrow = shoot(&mut app, ArrowKind::Broadhead, PLASTER, slant);
        let (_, t) = rest_of(&app, arrow).expect("it lies");
        let along = t.rotation * Vec3::NEG_Z;
        assert!(along.abs_diff_eq(Vec3::X, 1e-3), "{along}");
        assert!((t.translation.z - ON_THE_FLOOR.z).abs() < 1e-3, "{t:?}");
    }

    /// Every sound asked for.
    #[derive(Resource, Default)]
    struct Played(Vec<Sfx>);

    /// The mansion as the game builds it, with every noise and sound
    /// recorded, at impact number `n`.
    fn mansion_heard(n: u32) -> App {
        let mut app = listening_app();
        app.init_resource::<Played>().add_systems(
            Last,
            |mut s: MessageReader<Sfx>, mut p: ResMut<Played>| {
                p.0.extend(s.read().copied());
            },
        );
        crate::flow::start_mission(app.world_mut(), rr_core::campaign::MissionId::Mansion);
        run(&mut app, 3);
        set_count(&mut app, n);
        app.world_mut().resource_mut::<Heard>().0.clear();
        app.world_mut().resource_mut::<Played>().0.clear();
        app
    }

    fn snaps(app: &App) -> Vec<Vec3> {
        app.world()
            .resource::<Played>()
            .0
            .iter()
            .filter(|s| s.sound == SoundId::ArrowSnap)
            .filter_map(|s| s.at)
            .collect()
    }

    /// The breaks that show splinters, by seed, and the splinters' places.
    fn splinters_seen(app: &mut App) -> (Vec<u32>, Vec<Vec3>) {
        let world = app.world_mut();
        let mut seeds: Vec<u32> = world
            .query::<&splinters::Splinters>()
            .iter(world)
            .map(|s| s.seed)
            .collect();
        seeds.sort_unstable();
        let places = world
            .query_filtered::<&GlobalTransform, With<splinters::Splinter>>()
            .iter(world)
            .map(GlobalTransform::translation)
            .collect();
        (seeds, places)
    }

    #[test]
    fn a_broken_arrow_snaps_and_splinters() {
        // Q85: a broadhead that breaks off the plaster snaps, once, where it
        // hit, and four to six splinters spring off the wall and fall to
        // the floor; half a second later they are gone. The guards hear the
        // impact only.
        let mut app = mansion_heard(MANSION_BREAKS);
        let arrow = shoot(&mut app, ArrowKind::Broadhead, PLASTER, Vec3::Z);
        assert!(rest_of(&app, arrow).is_none(), "it broke");
        let at = snaps(&app);
        assert_eq!(at.len(), 1, "{at:?}");
        assert!((at[0].z - 7.5).abs() < 1e-3 && at[0].y > 5.0, "{at:?}");
        let impacts = app.world().resource::<Played>().0.iter();
        assert_eq!(
            impacts.filter(|s| s.sound == SoundId::ArrowImpact).count(),
            1
        );
        assert_eq!(app.world().resource::<Heard>().0.len(), 1, "one noise");
        let (seeds, places) = splinters_seen(&mut app);
        assert_eq!(seeds, vec![MANSION_BREAKS]);
        assert!((4..=6).contains(&places.len()), "{places:?}");
        for p in &places {
            assert!(p.z < 7.5 && p.y >= ON_THE_FLOOR.y - 1e-4, "{p}");
            assert!(p.distance(at[0]) < 1.0, "{p}");
        }
        assert!(
            app.world().resource::<BurningArrows>().0.is_empty(),
            "no light"
        );
        run(&mut app, 30);
        let (seeds, places) = splinters_seen(&mut app);
        assert!(
            seeds.is_empty() && places.is_empty(),
            "{seeds:?} {places:?}"
        );
        assert_eq!(snaps(&app).len(), 1);
    }

    #[test]
    fn only_a_broken_arrow_snaps() {
        // Whole off the plaster, at the level's edge, into the railing, a
        // fire, a water and a poison arrow at an impact number that breaks,
        // and a poison arrow in the wainscot: no snap and no splinters.
        let none = |app: &mut App, what: &str| {
            assert_eq!(snaps(app), Vec::<Vec3>::new(), "{what}");
            assert_eq!(splinters_seen(app).0, Vec::<u32>::new(), "{what}");
        };
        let mut app = mansion_heard(MANSION_WHOLE);
        shoot(&mut app, ArrowKind::Broadhead, PLASTER, Vec3::Z);
        none(&mut app, "whole");
        for kind in [ArrowKind::Fire, ArrowKind::Water, ArrowKind::Poison] {
            let mut app = mansion_heard(MANSION_BREAKS);
            shoot(&mut app, kind, PLASTER, Vec3::Z);
            none(&mut app, &format!("{kind:?}"));
        }
        let mut app = mansion_heard(MANSION_WHOLE);
        shoot(&mut app, ArrowKind::Poison, WAINSCOT, Vec3::Z);
        none(&mut app, "poison in the wainscot");
        let mut app = mansion_heard(MANSION_BREAKS);
        shoot(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(1.0, 4.0, -6.0),
            Vec3::Z,
        );
        none(&mut app, "railing");
        let mut app = mansion_heard(MANSION_BREAKS);
        loose(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(20.0, 5.0, 0.0),
            Vec3::X * 30.0,
        );
        run(&mut app, 60);
        assert_eq!(count(&app), MANSION_BREAKS + 1, "it hit the edge");
        none(&mut app, "edge");
    }

    #[test]
    fn at_most_two_breaks_show_their_splinters() {
        // Three arrows break off the plaster within a third of a second
        // (impacts 0, 3 and 6 break in the mansion): the oldest splinters
        // go when the third break comes.
        let mut app = mansion_heard(0);
        for n in [0, 3, 6] {
            set_count(&mut app, n);
            loose(&mut app, ArrowKind::Broadhead, PLASTER, Vec3::Z * 30.0);
            run(&mut app, 7);
        }
        assert_eq!(snaps(&app).len(), 3);
        let (seeds, places) = splinters_seen(&mut app);
        assert_eq!(seeds, vec![3, 6]);
        assert!(
            places.len() <= 2 * splinters::MOST as usize,
            "{}",
            places.len()
        );
    }

    /// Counts every `falls::Impact`.
    #[derive(Resource, Default)]
    struct Fell(usize);

    #[test]
    fn a_poison_arrow_is_used_up_at_impact() {
        use rr_core::campaign::MissionId;
        // In the wainscot, which keeps a broadhead: it is gone, with the
        // noise of any arrow at the hit.
        let mut app = mission(MissionId::Mansion);
        app.init_resource::<Heard>().add_systems(
            Last,
            |mut n: MessageReader<Noise>, mut h: ResMut<Heard>| {
                h.0.extend(n.read().map(|n| n.0));
            },
        );
        let arrow = shoot(&mut app, ArrowKind::Poison, WAINSCOT, Vec3::Z);
        assert!(rest_of(&app, arrow).is_none());
        let heard = &app.world().resource::<Heard>().0;
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0].kind, NoiseKind::ArrowImpact);
        // In a guard it is gone too.
        let mut app = game_app();
        let (_, arrow) = shoot_gerald(&mut app, ArrowKind::Poison);
        assert!(app.world().get_entity(arrow).is_err());
    }

    #[test]
    fn a_dropped_arrow_makes_no_second_noise() {
        use rr_core::campaign::MissionId;
        for (kind, loudness) in [
            (
                ArrowKind::Broadhead,
                NoiseEvent::new(NoiseKind::ArrowImpact, rr_core::math::V3::ZERO).loudness,
            ),
            (ArrowKind::Blunt, BLUNT_LOUDNESS),
        ] {
            let mut app = listening_app();
            app.init_resource::<Fell>().add_systems(
                Last,
                |mut i: MessageReader<crate::falls::Impact>, mut f: ResMut<Fell>| {
                    f.0 += i.read().count();
                },
            );
            crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
            run(&mut app, 3);
            set_count(&mut app, MANSION_WHOLE);
            app.world_mut().resource_mut::<Heard>().0.clear();
            let arrow = shoot(&mut app, kind, PLASTER, Vec3::Z);
            let (_, t) = rest_of(&app, arrow).expect("it lies");
            assert!(t.translation.abs_diff_eq(ON_THE_FLOOR, 1e-3), "{kind:?}");
            // One noise, at the hit on the wall, none where it lies.
            let heard: Vec<(Vec3, f32)> = app
                .world()
                .resource::<Heard>()
                .0
                .iter()
                .filter(|n| n.kind == NoiseKind::ArrowImpact)
                .map(|n| (crate::bridge::vec3(n.pos), n.loudness))
                .collect();
            assert_eq!(heard.len(), 1, "{kind:?}: {heard:?}");
            let (at, loud) = heard[0];
            assert!((at.z - 7.5).abs() < 1e-3 && at.y > 5.0, "{kind:?}: {at}");
            assert!((loud - loudness).abs() < 1e-6, "{kind:?}: {loud}");
            assert_eq!(app.world().resource::<Fell>().0, 0, "{kind:?}");
        }
    }

    #[test]
    fn a_glancing_arrow_drops_at_his_feet_unbroken() {
        // A quick broadhead glances off an alert Gerald and lies on the
        // ground 0.1 m out from where it met him, even at an impact number
        // whose drop would break off stone.
        let mut app = game_app();
        set_count(&mut app, YARD_BREAKS);
        let (g, at) = gerald(&mut app);
        app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Alerted;
        let arrow = loose_drawn(
            &mut app,
            ArrowKind::Broadhead,
            chest_of(at) + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
            rr_core::bow::MIN_RELEASE_POWER,
        );
        run(&mut app, 4);
        assert_eq!(app.world().get::<GuardBrain>(g).unwrap().0.points, 0);
        let (a, t) = rest_of(&app, arrow).expect("it lies at his feet");
        assert!(a.stuck);
        let now = app.world().get::<Transform>(g).unwrap().translation;
        let p = t.translation;
        assert!((p.y - at.y).abs() < 1e-3, "{p} vs {at}");
        let out = (p - now).xz().length();
        assert!(
            out > BODY_RADIUS && out < BODY_RADIUS + DROP_OUT + 0.05,
            "{p} vs {now}"
        );
        // A quick fire arrow glancing off him is used up.
        let fire = loose_drawn(
            &mut app,
            ArrowKind::Fire,
            chest_of(now) + Vec3::X * 0.6,
            Vec3::NEG_X * 30.0,
            rr_core::bow::MIN_RELEASE_POWER,
        );
        run(&mut app, 4);
        assert_eq!(app.world().get::<GuardBrain>(g).unwrap().0.points, 0);
        assert!(rest_of(&app, fire).is_none());
    }

    #[test]
    fn one_dropped_arrow_in_four_breaks_by_the_count() {
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        set_count(&mut app, MANSION_BREAKS);
        let gone = shoot(&mut app, ArrowKind::Broadhead, PLASTER, Vec3::Z);
        assert!(rest_of(&app, gone).is_none(), "it broke");
        assert_eq!(count(&app), MANSION_BREAKS + 1);
        set_count(&mut app, MANSION_WHOLE);
        let kept = shoot(&mut app, ArrowKind::Broadhead, PLASTER, Vec3::Z);
        let (_, t) = rest_of(&app, kept).expect("it lies");
        assert!(
            t.translation.abs_diff_eq(ON_THE_FLOOR, 1e-3),
            "{}",
            t.translation
        );
        assert_eq!(count(&app), MANSION_WHOLE + 1);
        // At the same impact number an arrow into the gallery's railing
        // (Air) lies on the landing at its foot, unbroken: only hard
        // materials break an arrow.
        set_count(&mut app, MANSION_BREAKS);
        let railing = shoot(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(1.0, 4.0, -6.0),
            Vec3::Z,
        );
        let (_, t) = rest_of(&app, railing).expect("it lies at the railing's foot");
        assert!(
            t.translation.abs_diff_eq(Vec3::new(1.0, 3.5, -4.69), 1e-3),
            "{}",
            t.translation
        );
    }

    #[test]
    fn the_count_of_arrows_starts_at_0_at_a_mission_start_and_a_load() {
        use crate::player::GameCommand;
        use crate::testing::command;
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        assert_eq!(count(&app), 0);
        // Every impact counts: in wood and off plaster.
        shoot(&mut app, ArrowKind::Broadhead, WAINSCOT, Vec3::Z);
        shoot(&mut app, ArrowKind::Blunt, PLASTER, Vec3::Z);
        assert_eq!(count(&app), 2);
        command(&mut app, GameCommand::QuickSave);
        run(&mut app, 1);
        shoot(&mut app, ArrowKind::Broadhead, WAINSCOT, Vec3::Z);
        assert_eq!(count(&app), 3);
        command(&mut app, GameCommand::QuickLoad);
        run(&mut app, 3);
        assert_eq!(count(&app), 0, "a load");
        set_count(&mut app, 5);
        crate::flow::start_mission(app.world_mut(), MissionId::Warehouse);
        assert_eq!(count(&app), 0, "a start");
    }

    #[test]
    fn an_arrow_at_the_edge_of_the_level_is_gone_at_once() {
        // Over the mansion's east wall the level's edge stops it, and nothing
        // below catches it: gone at the edge, long before it would have
        // fallen out of the world.
        use rr_core::campaign::MissionId;
        let mut app = mission(MissionId::Mansion);
        let arrow = loose(
            &mut app,
            ArrowKind::Broadhead,
            Vec3::new(20.0, 5.0, 0.0),
            Vec3::X * 30.0,
        );
        run(&mut app, 60);
        assert!(rest_of(&app, arrow).is_none());
        assert_eq!(count(&app), 1, "it hit the edge");
    }

    #[test]
    fn where_an_arrow_comes_to_rest() {
        use ArrowKind::{Blunt, Broadhead, Fire, Poison, Water};
        let p = Vec3::new(1.0, 2.0, 3.0);
        // In the level: what keeps it holds it, unless it is blunt; a box
        // without a material keeps.
        let (wood, stone) = (Some(Stuff::Wood), Some(Stuff::Stone));
        assert_eq!(rest_in_level(Broadhead, wood, Some(p), false), Rest::Stuck);
        assert_eq!(rest_in_level(Fire, None, None, true), Rest::Stuck);
        assert_eq!(rest_in_level(Blunt, wood, Some(p), true), Rest::Lies(p));
        assert_eq!(rest_in_level(Blunt, None, None, false), Rest::Gone);
        // A poison arrow is used up at impact, like a water arrow.
        for met in [wood, stone, None] {
            assert_eq!(rest_in_level(Poison, met, Some(p), false), Rest::Gone);
        }
        // Off what does not keep it lies at the drop point, unless nothing
        // catches it or the roll breaks it on something hard.
        assert_eq!(
            rest_in_level(Broadhead, stone, Some(p), false),
            Rest::Lies(p)
        );
        assert_eq!(rest_in_level(Blunt, stone, Some(p), true), Rest::Broken);
        assert_eq!(rest_in_level(Broadhead, stone, Some(p), true), Rest::Broken);
        assert_eq!(rest_in_level(Fire, stone, None, false), Rest::Gone);
        // A fire arrow never breaks: it burns on where it lies (D10).
        assert_eq!(rest_in_level(Fire, stone, Some(p), true), Rest::Lies(p));
        // The edge, a railing and water never break it.
        for soft in [Stuff::Air, Stuff::Water] {
            assert_eq!(
                rest_in_level(Broadhead, Some(soft), Some(p), true),
                Rest::Lies(p),
                "{soft:?}"
            );
        }
        assert_eq!(
            rest_in_level(Broadhead, Some(Stuff::Air), None, true),
            Rest::Gone
        );
        // On a guard: a blunt arrow and a broadhead that glances off lie
        // below; a broadhead that does not glance stays in him; every other
        // arrow is gone.
        let g = Entity::from_raw_u32(7).unwrap();
        assert_eq!(
            rest_on_guard(Blunt, HitOutcome::KnockedOut, Some(p), g),
            Rest::Lies(p)
        );
        assert_eq!(
            rest_on_guard(Blunt, HitOutcome::Startled, None, g),
            Rest::Gone
        );
        assert_eq!(
            rest_on_guard(Broadhead, HitOutcome::Startled, Some(p), g),
            Rest::Lies(p)
        );
        for outcome in [
            HitOutcome::Wounded,
            HitOutcome::Killed,
            HitOutcome::NoEffect,
        ] {
            assert_eq!(
                rest_on_guard(Broadhead, outcome, None, g),
                Rest::InGuard(g),
                "{outcome:?}"
            );
        }
        assert_eq!(
            rest_on_guard(Fire, HitOutcome::Startled, Some(p), g),
            Rest::Gone
        );
        assert_eq!(
            rest_on_guard(Fire, HitOutcome::Killed, Some(p), g),
            Rest::Gone
        );
        assert_eq!(
            rest_on_guard(Poison, HitOutcome::Poisoned, Some(p), g),
            Rest::Gone
        );
        assert_eq!(
            rest_on_guard(Water, HitOutcome::Startled, Some(p), g),
            Rest::Gone
        );
    }

    #[test]
    fn the_material_at_the_hit_decides_and_a_box_without_one_keeps() {
        let wall = Aabb {
            min: Vec3::new(-1.0, 0.0, -1.0),
            max: Vec3::new(1.0, 3.0, 0.0),
        };
        let ground = Aabb {
            min: Vec3::new(-5.0, -1.0, -5.0),
            max: Vec3::new(5.0, 0.0, 5.0),
        };
        let mut world = StaticWorld {
            collision: crate::collision::CollisionWorld {
                boxes: vec![wall, ground],
            },
            ..StaticWorld::default()
        };
        let face = |y: f32| stuff::Hit {
            index: 0,
            t: 0.5,
            point: Vec3::new(0.0, y, 0.0),
            normal: Vec3::Z,
        };
        // Built by hand, without materials: none, which keeps, as before D10.
        assert_eq!(met_at(&world, &face(1.0)), None);
        world.stuff = vec![Stuff::Stone, Stuff::Earth];
        assert_eq!(met_at(&world, &face(1.0)), Some(Stuff::Stone));
        // An oak board on the stone counts where it covers.
        world.coverings = vec![stuff::Covering {
            aabb: Aabb {
                min: Vec3::new(-1.0, 0.0, 0.0),
                max: Vec3::new(1.0, 1.2, 0.02),
            },
            stuff: Stuff::Wood,
        }];
        assert_eq!(met_at(&world, &face(1.0)), Some(Stuff::Wood));
        assert_eq!(met_at(&world, &face(2.0)), Some(Stuff::Stone));
        // Under a hit on a guard who stands on the ground at the origin:
        // 0.1 m out from where it met him, on the ground.
        let feet = Vec3::ZERO;
        let met = Vec3::new(0.32, 1.15, 0.0);
        let below = below_guard(&world, feet, met).expect("on the ground");
        assert!(
            below.abs_diff_eq(Vec3::new(0.42, 0.0, 0.0), 1e-5),
            "{below}"
        );
        // Straight above his middle it lies at his feet.
        let top = below_guard(&world, feet, Vec3::Y * 1.81).expect("at his feet");
        assert!(top.abs_diff_eq(Vec3::ZERO, 1e-5), "{top}");
        // With nothing below, it is gone.
        assert_eq!(
            below_guard(&world, Vec3::X * 9.0, Vec3::new(9.3, 1.0, 0.0)),
            None
        );
    }
}
