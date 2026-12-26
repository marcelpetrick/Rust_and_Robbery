// SPDX-License-Identifier: GPL-3.0-or-later
//! The view steps forward with a blow, so the weapon's far end is seen to
//! reach as far as the blow lands (study S3 of plan v0.9.0).
//!
//! The rules measure a blow's reach on level ground, centre to centre,
//! from the eye ([`rr_core::arc::Strike::reach`]). What the player sees
//! reach is the far end of the weapon at its contact pose: the sword's
//! point or the end of the blackjack's sap, measured the same way with a
//! level view ([`tip_reach`]). The contact poses stretch the arm as far
//! as the shoulder model of [`super::hands`] allows; what is still
//! missing, the view makes up with a short step forward ([`step_length`]).
//! The step grows from the end of the wind-up (from the start of a cosh)
//! to the contact and eases back over the recovery. It moves only what
//! the camera shows: the eye the rules use stays where it is.
//!
//! The view steps only when there is something to hit: when the step
//! starts, a standing guard, a sleeper or a dummy must lie in the blow's
//! arc within its reach, by the arc's own rule ([`aimed_at`]), with heights
//! from the last ground contact. A blow into the air never moves the
//! camera. The step keeps the level direction it starts in, and eases back
//! once its target leaves the blow's arc ([`Aim`]), judged as the rule
//! judges it: a body counts while any part of it lies in the arc
//! ([`in_arc`]). The body the blow has already landed on counts as standing
//! for the step, so a cut that fells it as the step begins still steps.
//!
//! Comfort: the camera itself never moves faster than [`STEP_TOP_SPEED`],
//! the player's walking speed and the speed at which the eye drops into a
//! crouch, both camera moves the game already makes on a key press. The
//! step is kept as a place in the world ([`ViewStep`]), so turning the
//! view does not swing it round, and a step that must shrink eases back.
//! Only when the camera would otherwise come nearer than
//! [`STEP_CLEARANCE`] across to a collision box, a swinging door leaf or a
//! standing body does it move back faster ([`next_offset`]). A longer
//! step would need a faster lurch, so a cosh keeps a small gap (question
//! Q70 of plan v0.9.0).

use super::ViewModelPin;
use super::blow::{Blow, SLASH_WIND_UP, Stroke};
use super::shapes::{SAP_END, SWORD_POINT};
use super::swing::{blackjack_key, ease, sword_key};
use crate::arrows::segment_aabb;
use crate::bridge::{core_aabb, v3, vec3};
use crate::collision::Aabb;
use crate::equipment::Hands;
use crate::guards::model::EYES;
use crate::guards::{Carried, GuardBrain, GuardInfo, PlayerFooting, eye_of};
use crate::interact::{Door, Dummy};
use crate::level::StaticWorld;
use crate::player::{PlayerCamera, PlayerState, aim_eye};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rr_core::arc::{Attacker, Kind, State, Strike, Target, first_hit};
use rr_core::body::BODY_RADIUS;
use rr_core::light::{AabbOccluders, Occlusion};
use rr_core::math::V3;

/// Fastest the camera moves during a step, in metres per second.
pub const STEP_TOP_SPEED: f32 = 3.0;
/// Longest step the plan allows (study S3).
pub const MOST_STEP: f32 = 0.6;
/// The camera keeps this far from a box or a body ahead.
pub const STEP_CLEARANCE: f32 = 0.2;
/// The camera keeps this far above or below a box it passes.
pub const STEP_HEADROOM: f32 = 0.1;
/// The eased curve of a step is fastest in its middle, at this many times
/// its mean speed.
pub const EASE_PEAK: f32 = 1.5;
/// How far ahead the step looks for room: more than any step.
const LOOK_AHEAD: f32 = 2.0;
/// Height of a guard's or a dummy's chest above the feet, where a blow
/// may land.
const CHEST: f32 = 1.2;

/// The rules' kind of blow for a stroke.
pub fn strike(stroke: Stroke) -> Strike {
    match stroke {
        Stroke::Slash { from_right } => Strike::Slash { from_right },
        Stroke::Thrust { .. } => Strike::Thrust,
        Stroke::Cosh => Strike::Cosh,
    }
}

/// The reach the rules give a blow on level ground.
pub fn reach(stroke: Stroke) -> f32 {
    strike(stroke).reach()
}

/// The far end of the weapon at a blow's contact, in viewmodel camera
/// space: the sword's point or the end of the sap.
pub fn tip(stroke: Stroke) -> Vec3 {
    let t = stroke.contact();
    match stroke {
        Stroke::Cosh => blackjack_key(t)
            .transform()
            .transform_point(Vec3::Y * SAP_END),
        _ => sword_key(stroke, t)
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT),
    }
}

/// How far the far end reaches at contact on level ground, from the eye
/// with a level view, without a step.
pub fn tip_reach(stroke: Stroke) -> f32 {
    let p = tip(stroke);
    Vec2::new(p.x, p.z).length()
}

/// When a blow's step starts growing, when it is longest (the contact)
/// and when it is gone again (the end of the blow). A sword blow steps
/// only after its wind-up, so a cut that turns into a thrust never jumps.
pub fn step_times(stroke: Stroke) -> (f32, f32, f32) {
    let start = match stroke {
        Stroke::Slash { .. } | Stroke::Thrust { .. } => SLASH_WIND_UP,
        Stroke::Cosh => 0.0,
    };
    (start, stroke.contact(), stroke.length())
}

/// The longest step that keeps to [`STEP_TOP_SPEED`] on the way out and
/// on the way back.
pub fn longest_step(stroke: Stroke) -> f32 {
    let (start, contact, end) = step_times(stroke);
    STEP_TOP_SPEED * (contact - start).min(end - contact) / EASE_PEAK
}

/// How far the view steps forward at a blow's contact: what the far end
/// lacks of the reach, as far as comfort allows.
pub fn step_length(stroke: Stroke) -> f32 {
    (reach(stroke) - tip_reach(stroke))
        .clamp(0.0, longest_step(stroke))
        .min(MOST_STEP)
}

/// The reach a player sees at contact: the far end plus the step.
pub fn seen_reach(stroke: Stroke) -> f32 {
    tip_reach(stroke) + step_length(stroke)
}

/// How far the view steps forward `t` seconds into a blow that has
/// something to hit.
pub fn view_step(stroke: Stroke, t: f32) -> f32 {
    let (start, contact, end) = step_times(stroke);
    let length = step_length(stroke);
    if t <= start || t >= end {
        0.0
    } else if t < contact {
        length * ease(t - start, contact - start)
    } else {
        length * (1.0 - ease(t - contact, end - contact))
    }
}

/// Moves `now` towards `target` by at most `most`.
pub fn approach(now: f32, target: f32, most: f32) -> f32 {
    now + (target - now).clamp(-most, most)
}

/// Where a ray from `from` along the unit direction `dir` first enters
/// `block` within the 2 m it looks ahead, or 0 when it starts inside; `None`
/// when it misses.
pub fn enters_box(from: Vec3, dir: Vec3, block: &Aabb) -> Option<f32> {
    segment_aabb(from, from + dir * LOOK_AHEAD, block).map(|share| share * LOOK_AHEAD)
}

/// `block` grown by [`STEP_CLEARANCE`] across (x and z) and by
/// [`STEP_HEADROOM`] in height, so that the view keeps clear of a crate
/// top just below the eye or a beam just above it.
pub fn widened(block: &Aabb) -> Aabb {
    let grow = Vec3::new(STEP_CLEARANCE, STEP_HEADROOM, STEP_CLEARANCE);
    Aabb {
        min: block.min - grow,
        max: block.max + grow,
    }
}

/// Where a level ray from `from` along `dir` first comes within
/// [`STEP_CLEARANCE`] of a standing body at `feet`, or 0 when it starts
/// that near; `None` when it passes further away.
pub fn enters_body(from: Vec3, dir: Vec3, feet: Vec3) -> Option<f32> {
    let flat = Vec2::new(dir.x, dir.z).normalize_or_zero();
    let to = Vec2::new(feet.x - from.x, feet.z - from.z);
    let along = to.dot(flat);
    let side2 = to.length_squared() - along * along;
    let reach = BODY_RADIUS + STEP_CLEARANCE;
    let r2 = reach * reach;
    if to.length_squared() <= r2 {
        return Some(0.0);
    }
    if side2 > r2 || along < 0.0 {
        return None;
    }
    Some(along - (r2 - side2).sqrt())
}

/// A door leaf where it stands now: a box turned about the upright.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leaf {
    /// Centre of the leaf.
    pub center: Vec3,
    /// Its turn about the upright.
    pub rotation: Quat,
    /// Half its width, height and thickness.
    pub half: Vec3,
}

impl Leaf {
    /// The leaf of `door` at its swing now.
    pub fn of(door: &Door) -> Self {
        let spec = &door.spec;
        Self {
            center: spec.center(door.t),
            rotation: spec.rotation(door.t),
            half: Vec3::new(spec.width, spec.height, spec.thickness) * 0.5,
        }
    }

    /// Where a level ray from `from` along `dir` first comes within the
    /// clearance of the leaf: the box test of [`enters_box`] in the leaf's
    /// own frame. A turn about the upright keeps distances across.
    pub fn enters(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        let back = self.rotation.inverse();
        let block = Aabb {
            min: -self.half,
            max: self.half,
        };
        enters_box(back * (from - self.center), back * dir, &widened(&block))
    }

    /// True when the leaf cuts the line from `from` to `to`, judged as a
    /// box cuts a line of sight (`rr_core::light::Aabb::blocks_segment`),
    /// in the leaf's own frame.
    pub fn blocks(&self, from: V3, to: V3) -> bool {
        let back = self.rotation.inverse();
        let local = |p: V3| v3(back * (vec3(p) - self.center));
        let half = v3(self.half);
        rr_core::light::Aabb::new(-half, half).blocks_segment(local(from), local(to))
    }
}

/// True when `a` and `b` are the same box, up to rounding.
fn same_box(a: &Aabb, b: &Aabb) -> bool {
    (a.min - b.min)
        .abs()
        .max((a.max - b.max).abs())
        .max_element()
        < 1e-4
}

/// What cuts the line of a blow, the same for the rule
/// (`crate::equipment`) and for the step: the level's collision boxes,
/// with each door where it is seen. A door that is open or opening blocks
/// with its leaf where it is drawn ([`Leaf`]), as its collider jumps to
/// the open end at once (`crate::interact::swing_doors`). A door that is
/// shut, or told to shut, blocks with its shut box at once, so a door shut
/// during the wind-up stops the blow.
#[derive(Debug, Clone, Default)]
pub struct BlowLine {
    /// The boxes that block as they are.
    solid: AabbOccluders,
    /// The leaves of the open and opening doors.
    leaves: Vec<Leaf>,
}

impl BlowLine {
    /// The line test of a level with the collision `boxes` and the
    /// swinging `doors`, whose own boxes are among `boxes`.
    pub fn new(boxes: &[Aabb], doors: &[&Door]) -> Self {
        let ends: Vec<Aabb> = (doors.iter())
            .flat_map(|d| [d.spec.bounds(0.0), d.spec.bounds(1.0)])
            .collect();
        let door_box = |b: &Aabb| ends.iter().any(|e| same_box(e, b));
        let shut = doors.iter().filter(|d| !d.open).map(|d| d.spec.bounds(0.0));
        let solid = boxes.iter().filter(|b| !door_box(b)).copied().chain(shut);
        Self {
            solid: AabbOccluders(solid.map(|b| core_aabb(&b)).collect()),
            leaves: doors
                .iter()
                .filter(|d| d.open)
                .map(|d| Leaf::of(d))
                .collect(),
        }
    }

    /// True when nothing solid cuts the line from `from` to `to`.
    pub fn free(&self, from: V3, to: V3) -> bool {
        !self.solid.blocked(from, to) && !self.leaves.iter().any(|l| l.blocks(from, to))
    }
}

/// What a step must keep clear of.
#[derive(Debug, Clone, Copy, Default)]
pub struct Room<'a> {
    /// Collision boxes.
    pub boxes: &'a [Aabb],
    /// Door leaves where they stand now.
    pub leaves: &'a [Leaf],
    /// The feet of standing bodies.
    pub bodies: &'a [Vec3],
}

impl Room<'_> {
    /// How far the view may step from `eye` along the level direction
    /// `ahead`: as far as it stays [`STEP_CLEARANCE`] across from every
    /// box, leaf and standing body, also those beside the ray.
    pub fn along(&self, eye: Vec3, ahead: Vec3) -> f32 {
        self.boxes
            .iter()
            .filter_map(|b| enters_box(eye, ahead, &widened(b)))
            .chain(self.leaves.iter().filter_map(|l| l.enters(eye, ahead)))
            .chain(
                self.bodies
                    .iter()
                    .filter_map(|f| enters_body(eye, ahead, *f)),
            )
            .fold(f32::MAX, f32::min)
    }
}

/// How far the view may step from `eye` along `ahead` past `boxes`
/// and the bodies standing at `bodies`.
pub fn step_room(eye: Vec3, ahead: Vec3, boxes: &[Aabb], bodies: &[Vec3]) -> f32 {
    Room {
        boxes,
        leaves: &[],
        bodies,
    }
    .along(eye, ahead)
}

/// The feet of the bodies a step must keep clear of: the targets that
/// stand.
pub fn standing_bodies(targets: &[Target]) -> Vec<Vec3> {
    targets
        .iter()
        .filter(|t| t.state == State::Up)
        .map(|t| crate::bridge::vec3(t.feet))
        .collect()
}

/// The level direction a camera looks, or none when it looks straight
/// up or down.
pub fn level_ahead(rotation: Quat) -> Option<Vec3> {
    let f = rotation * Vec3::NEG_Z;
    let flat = Vec3::new(f.x, 0.0, f.z);
    (flat.length() > 1e-3).then(|| flat.normalize())
}

/// A body a blow may land on, for the arc's rule: a guard or a dummy,
/// lying down or not, with its feet at `feet`. A guard has the eyes of
/// the 1.8 m reference body ([`EYES`]); the step gives each guard his own.
pub fn target(kind: Kind, down: bool, feet: Vec3) -> Target {
    let eye = if kind == Kind::Guard { EYES } else { CHEST };
    Target {
        feet_before: v3(feet),
        feet: v3(feet),
        eye,
        chest: CHEST,
        kind,
        state: if down { State::Down } else { State::Up },
    }
}

/// What `stroke`, struck now from `eye` along `facing` with the last
/// ground contact at height `feet`, would hit: the index of one of
/// `targets` in its arc within its reach, with a free line, or `None`.
/// [`first_hit`] judges it, asked about the whole blow in one frame
/// that starts before the blow and ends after it.
pub fn aimed_at(
    stroke: Stroke,
    eye: Vec3,
    feet: f32,
    facing: Vec3,
    targets: &[Target],
    free: &dyn Fn(rr_core::math::V3, rr_core::math::V3) -> bool,
) -> Option<usize> {
    let attacker = Attacker {
        eye_before: v3(eye),
        eye: v3(eye),
        feet,
        facing: v3(facing),
        turn: 0.0,
    };
    first_hit(strike(stroke), -1.0, 2.0, &attacker, targets, free)
}

/// What the step knows of its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Aim {
    /// The step has not begun yet.
    Undecided,
    /// Nothing to hit when the step began: the view stays.
    Nothing,
    /// The view steps towards `target` along `ahead`, the level view
    /// direction when the step began.
    At {
        /// The guard or dummy the blow would hit.
        target: Entity,
        /// The level direction of the step, fixed when it began.
        ahead: Vec3,
    },
    /// The target left the blow's arc: the step eases back and does not
    /// return within this blow.
    Lost,
}

/// Decides what the step aims at as it begins: the target the blow would
/// hit (see [`aimed_at`]), along the level view of `rotation`. Looking
/// straight up or down, the view has no level direction to step along.
pub fn decide(
    stroke: Stroke,
    eye: Vec3,
    feet: f32,
    rotation: Quat,
    targets: &[(Entity, Target)],
    free: &dyn Fn(rr_core::math::V3, rr_core::math::V3) -> bool,
) -> Aim {
    let Some(ahead) = level_ahead(rotation) else {
        return Aim::Nothing;
    };
    let bodies: Vec<Target> = targets.iter().map(|(_, t)| *t).collect();
    aimed_at(stroke, eye, feet, rotation * Vec3::NEG_Z, &bodies, free).map_or(Aim::Nothing, |i| {
        Aim::At {
            target: targets[i].0,
            ahead,
        }
    })
}

/// True while any part of the body standing at `feet` lies in the arc of
/// `stroke` for a view of `rotation` from `eye`, measured on the ground,
/// by the arc's own rule with the body's margin
/// ([`Strike::body_in_arc`]); never for a view straight up or down. Feet
/// right under the eye count as ahead, as in the arc's rule.
pub fn in_arc(stroke: Stroke, eye: Vec3, rotation: Quat, feet: Vec3) -> bool {
    let Some(ahead) = level_ahead(rotation) else {
        return false;
    };
    let to = Vec3::new(feet.x - eye.x, 0.0, feet.z - eye.z);
    let bearing = ahead.cross(to).length().atan2(ahead.dot(to));
    strike(stroke).body_in_arc(bearing, to.length())
}

/// What the step knows of the blow in hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// Seconds into the blow, the last frame.
    pub t: f32,
    /// What the step aims at.
    pub aim: Aim,
}

/// Follows the blow in hand from the last frame's `before`: a blow whose
/// time ran back is a new one. Once its step begins, `decide` decides
/// once what it aims at. From then on the step keeps its target only
/// while `keeps` finds it in the blow's arc; once lost, it stays lost to
/// the end of the blow.
pub fn follow_blow(
    before: Option<Seen>,
    blow: Option<&Blow>,
    decide: impl FnOnce(Stroke) -> Aim,
    keeps: impl FnOnce(Stroke, Entity) -> bool,
) -> Option<Seen> {
    let blow = blow?;
    let known = before
        .filter(|s| s.t <= blow.t)
        .map_or(Aim::Undecided, |s| s.aim);
    let begun = blow.t > step_times(blow.stroke).0;
    let aim = match known {
        Aim::Undecided if begun => decide(blow.stroke),
        Aim::At { target, .. } if !keeps(blow.stroke, target) => Aim::Lost,
        other => other,
    };
    Some(Seen { t: blow.t, aim })
}

/// The step a blow asks for now (none without one), when it has something
/// to hit.
pub fn wanted_step(blow: Option<&Blow>) -> f32 {
    blow.map_or(0.0, |b| view_step(b.stroke, b.t))
}

/// Moves the step from `now` towards `target` by at most `most`, then
/// shortens it to the `room` along its own direction. Only that keeps the
/// clearance faster than `most`.
pub fn next_offset(now: Vec3, target: Vec3, most: f32, room: impl Fn(Vec3) -> f32) -> Vec3 {
    let moved = now + (target - now).clamp_length_max(most);
    match moved.try_normalize() {
        Some(dir) => dir * moved.length().min(room(dir)),
        None => Vec3::ZERO,
    }
}

/// How the view stands stepped now.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewStep {
    /// From the eye to the camera, in the world.
    pub offset: Vec3,
    /// The blow in hand as the step saw it last.
    pub seen: Option<Seen>,
}

/// The collision boxes a step keeps clear of: all but the boxes of the
/// `doors` still swinging. Such a door's box jumps to the end of its swing
/// at once (see `crate::interact::swing_doors`), so its leaf counts
/// instead ([`Leaf`]).
pub fn settled_boxes(boxes: &[Aabb], doors: &[&Door]) -> Vec<Aabb> {
    let swinging: Vec<Aabb> = doors
        .iter()
        .filter(|d| d.t > 0.0 && d.t < 1.0)
        .map(|d| d.spec.bounds(if d.open { 1.0 } else { 0.0 }))
        .collect();
    boxes
        .iter()
        .filter(|b| !swinging.iter().any(|s| same_box(s, b)))
        .copied()
        .collect()
}

/// What the step looks at round the player.
#[derive(SystemParam)]
// Borrowed world access with nothing worth printing.
#[allow(clippy::type_complexity, missing_debug_implementations)]
pub struct StepScene<'w, 's> {
    world: Res<'w, StaticWorld>,
    state: Res<'w, PlayerState>,
    footing: Res<'w, PlayerFooting>,
    guards: Query<
        'w,
        's,
        (
            Entity,
            &'static GuardBrain,
            &'static GuardInfo,
            &'static Transform,
        ),
        Without<Carried>,
    >,
    dummies: Query<'w, 's, (Entity, &'static Dummy, &'static Transform), Without<GuardBrain>>,
    doors: Query<'w, 's, &'static Door>,
}

impl StepScene<'_, '_> {
    /// The guards (sleepers too) and dummies that are not carried, each
    /// guard with his own eyes, as the blow sees him. The body the blow in
    /// hand has `struck` counts as standing: it stood when the blow met it,
    /// also when the blow felled it in the frame the step decides.
    fn targets(&self, struck: Option<Entity>) -> Vec<(Entity, Target)> {
        let down = |e: Entity, down: bool| down && struck != Some(e);
        let guards = self.guards.iter().map(|(e, brain, info, t)| {
            let down = down(e, brain.0.state.is_incapacitated());
            let eye = eye_of(Vec3::ZERO, info).y;
            let body = target(Kind::Guard, down, t.translation);
            (e, Target { eye, ..body })
        });
        let dummies = (self.dummies.iter())
            .map(|(e, d, t)| (e, target(Kind::Dummy, down(e, d.down), t.translation)));
        guards.chain(dummies).collect()
    }

    /// The eye the rules strike from.
    fn eye(&self) -> Vec3 {
        aim_eye(&self.state, &self.world.collision)
    }

    /// What `stroke`, struck now with the view turned by `rotation`, aims
    /// at, along the line the blow itself is judged by ([`BlowLine`]).
    /// Heights count from the last ground contact.
    fn decide(&self, stroke: Stroke, rotation: Quat, targets: &[(Entity, Target)]) -> Aim {
        let doors: Vec<&Door> = self.doors.iter().collect();
        let line = BlowLine::new(&self.world.collision.boxes, &doors);
        let feet = self.footing.contact.y;
        decide(stroke, self.eye(), feet, rotation, targets, &|a, b| {
            line.free(a, b)
        })
    }

    /// Whether `target` still stands in the arc of `stroke`.
    fn keeps(
        &self,
        stroke: Stroke,
        rotation: Quat,
        targets: &[(Entity, Target)],
        target: Entity,
    ) -> bool {
        let eye = self.eye();
        targets
            .iter()
            .find(|(e, _)| *e == target)
            .is_some_and(|(_, t)| in_arc(stroke, eye, rotation, crate::bridge::vec3(t.feet)))
    }
}

/// Steps the view forward with a blow in hand that has something to hit,
/// the camera never faster than [`STEP_TOP_SPEED`] and never nearer than
/// [`STEP_CLEARANCE`] to a box, a door leaf or a standing body. The step
/// keeps the level direction it began in, and eases back once its target
/// leaves the blow's arc. It only moves what the camera shows this frame.
/// A pinned pose has no start, so it decides anew every frame.
#[allow(clippy::type_complexity)] // Guards, dummies and the camera.
pub fn step_view(
    time: Res<Time>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    scene: StepScene,
    mut step: ResMut<ViewStep>,
    mut cameras: Query<&mut Transform, (With<PlayerCamera>, Without<GuardBrain>, Without<Dummy>)>,
) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };
    let blow = pin.blow(hands.blow);
    let targets = scene.targets(hands.blow.and(hands.struck));
    let rotation = camera.rotation;
    let before = step.seen.filter(|_| pin.pose.is_none());
    step.seen = follow_blow(
        before,
        blow.as_ref(),
        |stroke| scene.decide(stroke, rotation, &targets),
        |stroke, target| scene.keeps(stroke, rotation, &targets, target),
    );
    let ahead = match step.seen.map(|s| s.aim) {
        Some(Aim::At { ahead, .. }) => Some(ahead),
        _ => None,
    };
    let wanted = ahead.map_or(0.0, |_| wanted_step(blow.as_ref()));
    if wanted == 0.0 && step.offset == Vec3::ZERO {
        return;
    }
    let doors: Vec<&Door> = scene.doors.iter().collect();
    let leaves: Vec<Leaf> = doors.iter().map(|d| Leaf::of(d)).collect();
    let boxes = settled_boxes(&scene.world.collision.boxes, &doors);
    let bodies: Vec<Vec3> = standing_bodies(&targets.iter().map(|(_, t)| *t).collect::<Vec<_>>());
    let room = Room {
        boxes: &boxes,
        leaves: &leaves,
        bodies: &bodies,
    };
    let eye = camera.translation;
    let target = ahead.map_or(Vec3::ZERO, |a| a * wanted.min(room.along(eye, a)));
    let most = STEP_TOP_SPEED * time.delta_secs();
    step.offset = next_offset(step.offset, target, most, |dir| room.along(eye, dir));
    camera.translation += step.offset;
}

#[cfg(test)]
mod tests;
