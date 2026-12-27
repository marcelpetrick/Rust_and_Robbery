// SPDX-License-Identifier: GPL-3.0-or-later
//! Shot arrows that stay where they hit (WISH-073; plan v0.10.0, D10 and
//! D11).
//!
//! An arrow at rest has no lifetime. At most [`MAX_STUCK_ARROWS`] lie in a
//! mission: each one that comes to rest gets the next number of
//! [`RestCount`] ([`Rested`]), and when one more comes to rest
//! [`keep_the_newest`] removes the oldest.
//!
//! An arrow in a guard stays a top-level entity. It holds the guard and its
//! place and direction in the frame of his body at rest ([`HeldBy`]): the
//! frame of his [`GuardBody`] before the pose bends his parts. Which part
//! of him it sits in ([`part_of`]) follows from that place, so a save
//! needs nothing more. Each frame [`follow_guards`] moves it with that
//! part as the pose draws it (the chest joint, the head, an upper arm, a
//! forearm, a thigh or a shin), so it walks, turns, slumps, is carried and
//! put down with him. When it hits him, [`GuardPose::seat`] pulls it in
//! along the line of its flight so its tip lies on the axis of the nearest
//! drawn part: the hit spheres are wider than the body drawn in them.
//!
//! A leaf that moves or hides (a door, a chest's lid) drops the arrows in
//! it beside it, back the way they came ([`off_leaf`]). Saves keep the
//! arrows as records of `rr_core::save` ([`records`], [`restore`]).

use super::{Arrow, FULL_DRAW, arrow_rotation, lying_rotation};
use crate::bridge::{v3, vec3};
use crate::collision::Aabb;
use crate::guards::model::body::{Joint, Segment};
use crate::guards::model::rig::GuardJoint;
use crate::guards::model::{ELBOW, EYES, HIP, KNEE, Limb, Look, NECK, SHOULDER, Side, WAIST};
use crate::guards::model::{pivot, scale};
use crate::guards::{Carried, GuardBody, GuardBrain, GuardInfo, LimbPivot};
use crate::level::StaticWorld;
use crate::level::stuff::{DROP_OUT, rest_below};
use bevy::ecs::system::{RunSystemOnce, SystemParam};
use bevy::math::Affine3A;
use bevy::prelude::*;
use rr_core::inventory::ArrowKind;
use rr_core::save::{ArrowHolder, MAX_STUCK_ARROWS, StuckArrow};

pub mod slip;

/// From an arrow's origin to its tip, in metres: its shaft reaches 0.33 m
/// ahead and its head 0.075 m more (`viewmodel::shapes`).
pub const TIP_REACH: f32 = 0.405;
/// How far past where an arrow met a guard's hit sphere its flight is
/// searched for the drawn part it sits in, in metres: twice the body
/// sphere and a little.
pub const FLIGHT_REACH: f32 = 0.7;
/// How far round a leaf's box an arrow still counts as stuck in it: an
/// arrow stops where its origin meets the box.
pub const LEAF_REACH: f32 = 0.05;
/// What each axis of [`cores`] stops short of a joint, so that no two
/// axes meet and a place belongs to one part only.
pub const CORE_GAP: f32 = 0.01;

/// The order in which an arrow came to rest: the oldest has the lowest
/// number.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rested(pub u64);

/// The count of arrows that have come to rest since the mission started
/// or was loaded: the next [`Rested`] number.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RestCount(pub u64);

/// An arrow that stays in a guard.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct HeldBy {
    /// The guard.
    pub guard: Entity,
    /// Where its origin is, in the frame of his body at rest.
    pub place: Vec3,
    /// Where it points, in the same frame: a unit vector.
    pub dir: Vec3,
}

/// Whether an arrow of `kind` stays for good once at rest: broadheads
/// and blunt arrows do; water and poison are used up at impact and a fire
/// arrow when it has burnt out or is put out.
pub fn stays(kind: ArrowKind) -> bool {
    matches!(kind, ArrowKind::Broadhead | ArrowKind::Blunt)
}

/// The axis of each drawn part of a guard of `look`, in the frame of his
/// body at rest, each [`CORE_GAP`] short of the joints at its ends.
pub fn cores(look: &Look) -> [(Segment, Vec3, Vec3); 11] {
    let s = scale(look);
    let g = Vec3::Y * CORE_GAP;
    let y = |h: f32| Vec3::Y * h * s;
    let arm = |side: Side| pivot(look, limb_of_arm(side)).with_y(0.0);
    let leg = |side: Side| pivot(look, limb_of_leg(side)).with_y(0.0);
    let wrist = ELBOW - 0.25;
    let ankle = 0.1;
    let head_top = EYES + 0.05;
    let limbs = |side: Side| {
        [
            (
                Segment::UpperArm(side),
                arm(side) + y(SHOULDER) - g,
                arm(side) + y(ELBOW) + g,
            ),
            (
                Segment::Forearm(side),
                arm(side) + y(ELBOW) - g,
                arm(side) + y(wrist),
            ),
            (
                Segment::Thigh(side),
                leg(side) + y(HIP) - g,
                leg(side) + y(KNEE) + g,
            ),
            (
                Segment::Shin(side),
                leg(side) + y(KNEE) - g,
                leg(side) + y(ankle),
            ),
        ]
    };
    let [
        [arm_l, forearm_l, thigh_l, shin_l],
        [arm_r, forearm_r, thigh_r, shin_r],
    ] = Side::BOTH.map(limbs);
    [
        (Segment::Hips, y(HIP) + g, y(WAIST) - g),
        (Segment::Chest, y(WAIST) + g, y(SHOULDER) - g),
        (Segment::Head, y(NECK) + g, y(head_top)),
        arm_l,
        forearm_l,
        thigh_l,
        shin_l,
        arm_r,
        forearm_r,
        thigh_r,
        shin_r,
    ]
}

fn limb_of_arm(side: Side) -> Limb {
    match side {
        Side::Left => Limb::LeftArm,
        Side::Right => Limb::RightArm,
    }
}

fn limb_of_leg(side: Side) -> Limb {
    match side {
        Side::Left => Limb::LeftLeg,
        Side::Right => Limb::RightLeg,
    }
}

/// The point of segment `a0`→`a1` nearest to `p`.
pub fn nearest_on(a0: Vec3, a1: Vec3, p: Vec3) -> Vec3 {
    let d = a1 - a0;
    let len2 = d.length_squared();
    if len2 < 1e-12 {
        return a0;
    }
    a0 + d * ((p - a0).dot(d) / len2).clamp(0.0, 1.0)
}

/// The nearest points of segments `a0`→`a1` and `b0`→`b1`: one on
/// each, in that order.
pub fn nearest_between(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> (Vec3, Vec3) {
    let (da, db, r) = (a1 - a0, b1 - b0, a0 - b0);
    let (aa, bb, ab) = (da.length_squared(), db.length_squared(), da.dot(db));
    let (ar, br) = (da.dot(r), db.dot(r));
    let denom = aa * bb - ab * ab;
    // Parallel (or a point): start anywhere on a, then go both ways once.
    let s = if denom > 1e-12 {
        ((ab * br - bb * ar) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let on_b = nearest_on(b0, b1, a0 + da * s);
    let on_a = nearest_on(a0, a1, on_b);
    (on_a, nearest_on(b0, b1, on_a))
}

/// The part of a guard of `look` that an arrow with its origin at
/// `place`, pointing `dir`, sits in (both in the frame of his body at
/// rest): the part whose axis lies nearest its tip.
pub fn part_of(look: &Look, place: Vec3, dir: Vec3) -> Segment {
    let tip = place + dir * TIP_REACH;
    cores(look)
        .into_iter()
        .map(|(seg, a, b)| (seg, nearest_on(a, b, tip).distance_squared(tip)))
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map_or(Segment::Chest, |(seg, _)| seg)
}

/// A guard's body as it is drawn this frame: the frame of his
/// [`GuardBody`] in the world, and where the pose has put each limb pivot
/// and joint below it.
#[derive(Debug, Clone, PartialEq)]
pub struct GuardPose {
    /// His look, which sets the axes of his parts.
    pub look: Look,
    /// From his body's frame to the world.
    pub body: Affine3A,
    /// Each limb pivot: its rest place and its pose, in the body's frame.
    pub limbs: Vec<(Limb, Vec3, Affine3A)>,
    /// Each joint: its rest place and its pose, in its pivot's frame.
    pub joints: Vec<(Joint, Vec3, Affine3A)>,
}

impl GuardPose {
    /// From the frame of his body at rest to the frame of his body as
    /// drawn, for the points of part `seg`.
    pub fn bend(&self, seg: Segment) -> Affine3A {
        let mut rest = Vec3::ZERO;
        let mut posed = Affine3A::IDENTITY;
        if let Some((_, r, t)) = self.limbs.iter().find(|(l, ..)| *l == seg.limb()) {
            rest += *r;
            posed = *t;
        }
        if let Some((_, r, t)) = seg
            .joint()
            .and_then(|j| self.joints.iter().find(|(k, ..)| *k == j))
        {
            rest += *r;
            posed *= *t;
        }
        posed * Affine3A::from_translation(-rest)
    }

    /// Where an arrow held as `held` is drawn in the world.
    pub fn place(&self, held: &HeldBy) -> Transform {
        let m = self.body * self.bend(part_of(&self.look, held.place, held.dir));
        Transform::from_translation(m.transform_point3(held.place))
            .with_rotation(arrow_rotation(m.transform_vector3(held.dir)))
    }

    /// How an arrow that met this guard at `point` flying along `dir`
    /// (both in the world) stays in `guard`: pulled along its flight so
    /// that its tip lies on the axis of the drawn part nearest the line of
    /// its flight.
    pub fn seat(&self, guard: Entity, point: Vec3, dir: Vec3) -> HeldBy {
        let to_body = self.body.inverse();
        let q = to_body.transform_point3(point);
        let d = to_body.transform_vector3(dir).normalize_or(Vec3::NEG_Z);
        let far = q + d * FLIGHT_REACH;
        let (seg, tip) = cores(&self.look)
            .into_iter()
            .map(|(seg, a, b)| {
                let m = self.bend(seg);
                let (on_flight, on_core) =
                    nearest_between(q, far, m.transform_point3(a), m.transform_point3(b));
                (seg, on_core, on_flight.distance_squared(on_core))
            })
            .min_by(|x, y| x.2.total_cmp(&y.2))
            .map_or((Segment::Chest, q), |(seg, tip, _)| (seg, tip));
        let centre = tip - d * TIP_REACH;
        let back = self.bend(seg).inverse();
        HeldBy {
            guard,
            place: back.transform_point3(centre),
            dir: back.transform_vector3(d).normalize_or(Vec3::NEG_Z),
        }
    }
}

/// What a guard's pose is read from.
#[derive(SystemParam, Debug)]
pub struct GuardFrames<'w, 's> {
    roots: Query<
        'w,
        's,
        (&'static Transform, &'static GuardInfo, &'static Children),
        (With<GuardBrain>, Without<Arrow>),
    >,
    bodies:
        Query<'w, 's, (&'static Transform, &'static Children), (With<GuardBody>, Without<Arrow>)>,
    pivots: Query<
        'w,
        's,
        (
            &'static LimbPivot,
            &'static Transform,
            Option<&'static Children>,
        ),
        Without<Arrow>,
    >,
    joints: Query<'w, 's, (&'static GuardJoint, &'static Transform), Without<Arrow>>,
}

impl GuardFrames<'_, '_> {
    /// The pose of `guard` as it is drawn now, or `None` for an entity
    /// that is not a guard with a drawn body.
    pub fn pose(&self, guard: Entity) -> Option<GuardPose> {
        let (root, info, children) = self.roots.get(guard).ok()?;
        let (body_t, parts) = children.iter().find_map(|c| self.bodies.get(c).ok())?;
        let mut pose = GuardPose {
            look: info.look(),
            body: root.compute_affine() * body_t.compute_affine(),
            limbs: Vec::new(),
            joints: Vec::new(),
        };
        for (p, t, below) in parts.iter().filter_map(|c| self.pivots.get(c).ok()) {
            pose.limbs.push((p.limb, p.rest, t.compute_affine()));
            for (j, jt) in below
                .iter()
                .flat_map(|b| b.iter())
                .filter_map(|c| self.joints.get(c).ok())
            {
                pose.joints.push((j.joint, j.rest, jt.compute_affine()));
            }
        }
        Some(pose)
    }
}

/// Puts every arrow held by a guard where his body is drawn this frame;
/// an arrow whose guard is gone goes with him. One that would be drawn
/// below the floor of a guard who lies there slips out and lies beside him
/// ([`slip`], Q86).
#[allow(clippy::type_complexity)] // Guards and arrows, kept apart.
pub fn follow_guards(
    mut commands: Commands,
    frames: GuardFrames,
    world: Res<StaticWorld>,
    down: Query<(&GuardBrain, &Transform, Has<Carried>), Without<Arrow>>,
    mut arrows: Query<(Entity, &HeldBy, &mut Transform), With<Arrow>>,
) {
    let mut poses: Vec<(Entity, Option<GuardPose>)> = Vec::new();
    for (e, held, mut t) in &mut arrows {
        let i = poses
            .iter()
            .position(|(g, _)| *g == held.guard)
            .unwrap_or_else(|| {
                poses.push((held.guard, frames.pose(held.guard)));
                poses.len() - 1
            });
        let Some(pose) = &poses[i].1 else {
            commands.entity(e).despawn();
            continue;
        };
        let drawn = pose.place(held);
        let lies = down
            .get(held.guard)
            .ok()
            .filter(|(brain, _, carried)| brain.0.state.is_incapacitated() && !carried);
        match lies {
            Some((_, root, _)) if slip::below_floor(&drawn, root.translation.y) => {
                let width = slip::half_width(&pose.look);
                let boxes = &world.collision.boxes;
                *t = slip::beside(boxes, &world.stuff, root, width, held);
                commands.entity(e).remove::<HeldBy>();
            }
            _ => *t = drawn,
        }
    }
}

/// Numbers each arrow that has just come to rest and removes the oldest
/// while more than [`MAX_STUCK_ARROWS`] lie in the mission.
pub fn keep_the_newest(
    mut commands: Commands,
    mut count: ResMut<RestCount>,
    fresh: Query<(Entity, &Arrow), Without<Rested>>,
    rested: Query<(Entity, &Rested)>,
) {
    let fresh: Vec<Entity> = fresh
        .iter()
        .filter(|(_, a)| a.stuck)
        .map(|(e, _)| e)
        .collect();
    for e in &fresh {
        commands.entity(*e).insert(Rested(count.0));
        count.0 += 1;
    }
    let extra = (rested.iter().len() + fresh.len()).saturating_sub(MAX_STUCK_ARROWS);
    if extra == 0 {
        return;
    }
    let mut old: Vec<(Entity, Rested)> = rested.iter().map(|(e, r)| (e, *r)).collect();
    old.sort_by_key(|(_, r)| *r);
    for (e, _) in old.into_iter().take(extra) {
        commands.entity(e).despawn();
    }
}

/// The arrows that stay, as a save holds them: the oldest first, each
/// made by [`StuckArrow::new`], never a fire, water or poison arrow, and
/// held by the world or by a guard of the save.
pub fn records(world: &mut World) -> Vec<StuckArrow> {
    let mut found: Vec<(Option<Rested>, ArrowKind, Transform, Option<HeldBy>)> = world
        .query::<(&Arrow, &Transform, Option<&Rested>, Option<&HeldBy>)>()
        .iter(world)
        .filter(|(a, ..)| a.stuck && stays(a.kind))
        .map(|(a, t, r, h)| (r.copied(), a.kind, *t, h.copied()))
        .collect();
    // An arrow with no number yet is the newest: last.
    found.sort_by_key(|(r, ..)| (r.is_none(), *r));
    found
        .into_iter()
        .filter_map(|(_, kind, t, held)| {
            let (pos, dir, holder) = match held {
                None => (t.translation, t.rotation * Vec3::NEG_Z, ArrowHolder::World),
                Some(h) => {
                    let id = world.get::<GuardBrain>(h.guard)?.0.id;
                    (h.place, h.dir, ArrowHolder::Guard(id))
                }
            };
            Some(StuckArrow::new(kind, v3(pos), v3(dir), holder))
        })
        .collect()
}

/// Puts the arrows of a save back, the oldest first, each with `look`
/// (the marker that gives it its mesh), and the arrows held by a guard on
/// his body at once.
pub fn restore(world: &mut World, saved: &[StuckArrow], look: impl Bundle + Clone) {
    let guards: Vec<_> = world
        .query::<(Entity, &GuardBrain)>()
        .iter(world)
        .map(|(e, b)| (e, b.0.id))
        .collect();
    let mut count = 0;
    for r in saved {
        let (pos, dir) = (vec3(r.pos), vec3(r.dir));
        let held = match r.holder {
            ArrowHolder::World => None,
            ArrowHolder::Guard(id) => match guards.iter().find(|(_, g)| *g == id) {
                Some((guard, _)) => Some(HeldBy {
                    guard: *guard,
                    place: pos,
                    dir,
                }),
                // Not in this level: `rr_core::save` drops such a record.
                None => continue,
            },
        };
        let arrow = Arrow {
            vel: Vec3::ZERO,
            kind: r.kind,
            stuck: true,
            age: 0.0,
            power: FULL_DRAW,
        };
        let placed = Transform::from_translation(pos).with_rotation(arrow_rotation(dir));
        let mut e = world.spawn((arrow, placed, look.clone(), Rested(count)));
        if let Some(h) = held {
            e.insert(h);
        }
        count += 1;
    }
    world.insert_resource(RestCount(count));
    // Onto the bodies before anything is drawn.
    let _ = world.run_system_once(follow_guards);
}

/// Whether an arrow at `at` sits in the leaf whose box is `leaf`: within
/// [`LEAF_REACH`] of it.
pub fn in_leaf(leaf: &Aabb, at: Vec3) -> bool {
    let grown = Aabb {
        min: leaf.min - Vec3::splat(LEAF_REACH),
        max: leaf.max + Vec3::splat(LEAF_REACH),
    };
    grown.contains(at)
}

/// Where an arrow at `at`, pointing `dir`, lies when the leaf `leaf` it
/// sits in moves or hides: back the way it came (seen from above) to the
/// edge of the leaf and [`DROP_OUT`] beyond, on the highest box below; or
/// `None` when nothing below catches it.
pub fn off_leaf(world: &StaticWorld, leaf: &Aabb, at: Vec3, dir: Vec3) -> Option<Vec3> {
    let back = (-dir).with_y(0.0).normalize_or_zero();
    let back = if back == Vec3::ZERO {
        (at - leaf.center()).with_y(0.0).normalize_or(Vec3::X)
    } else {
        back
    };
    let edge = if leaf.contains_xz(at) {
        exit_xz(leaf, at, back)
    } else {
        0.0
    };
    rest_below(
        &world.collision.boxes,
        &world.stuff,
        at + back * (edge + DROP_OUT),
    )
}

/// How far from `at`, inside `leaf` seen from above, the way `u` (flat)
/// leaves it.
fn exit_xz(leaf: &Aabb, at: Vec3, u: Vec3) -> f32 {
    [0, 2]
        .into_iter()
        .filter(|i| u[*i].abs() > 1e-9)
        .map(|i| {
            let bound = if u[i] > 0.0 { leaf.max[i] } else { leaf.min[i] };
            (bound - at[i]) / u[i]
        })
        .fold(f32::INFINITY, f32::min)
        .max(0.0)
}

/// Lays an arrow down at `at`, flat along where it pointed, or removes it
/// when there is nowhere to lie.
pub fn drop_off(commands: &mut Commands, arrow: Entity, t: &mut Transform, at: Option<Vec3>) {
    match at {
        Some(p) => {
            let dir = t.rotation * Vec3::NEG_Z;
            t.translation = p;
            t.rotation = lying_rotation(dir);
        }
        None => commands.entity(arrow).despawn(),
    }
}

#[cfg(test)]
mod tests;
