// SPDX-License-Identifier: GPL-3.0-or-later
//! The view steps forward with a blow, so the weapon's far end is seen to
//! reach as far as the blow lands (study S3 of plan v0.9.0).
//!
//! The rules measure a blow's reach on level ground, centre to centre,
//! from the eye: 1.6 m for a slash, 1.75 m for a thrust and 1.5 m for a
//! cosh ([`SLASH_REACH`], [`THRUST_REACH`], [`COSH_REACH`]). What the player
//! sees reach is the far end of the weapon at its contact pose: the
//! sword's point or the end of the blackjack's sap, measured the same way
//! with a level view ([`tip_reach`]). The contact poses stretch the arm as
//! far as the shoulder model of [`super::hands`] allows; what is still
//! missing, the view makes up with a short step forward ([`step_length`]).
//! The step grows from the end of the wind-up (from the start of a cosh)
//! to the contact and eases back over the recovery. It moves only what
//! the camera shows: the eye the rules use stays where it is.
//!
//! Comfort: the step never moves faster than [`STEP_TOP_SPEED`], the
//! player's walking speed and the speed at which the eye drops into a
//! crouch, both camera moves the game already makes on a key press. A
//! longer step would need a faster lurch, so a cosh keeps a small gap
//! (question Q70 of plan v0.9.0). A step never brings the camera nearer
//! than [`STEP_CLEARANCE`] across to a collision box or a standing body,
//! ahead or beside its path ([`step_room`]), and a blow that is dropped
//! eases the view back at the same speed ([`approach`]).

use super::ViewModelPin;
use super::blow::{Blow, SLASH_WIND_UP, Stroke};
use super::shapes::{SAP_END, SWORD_POINT};
use super::swing::{blackjack_key, sword_key};
use crate::collision::Aabb;
use crate::equipment::Hands;
use crate::guards::{Carried, GuardBrain};
use crate::interact::Dummy;
use crate::level::StaticWorld;
use crate::player::PlayerCamera;
use bevy::prelude::*;
use rr_core::body::BODY_RADIUS;

/// Reach of a slash on level ground, centre to centre, in metres.
pub const SLASH_REACH: f32 = 1.6;
/// Reach of a thrust on level ground: the lunge adds 15 cm.
pub const THRUST_REACH: f32 = 1.75;
/// Reach of a cosh at every height.
pub const COSH_REACH: f32 = 1.5;
/// Fastest the view moves during a step, in metres per second.
pub const STEP_TOP_SPEED: f32 = 3.0;
/// Longest step the plan allows (study S3).
pub const MOST_STEP: f32 = 0.6;
/// The camera keeps this far from a box or a body ahead.
pub const STEP_CLEARANCE: f32 = 0.2;
/// The eased curve of a step is fastest in its middle, at this many times
/// its mean speed.
pub const EASE_PEAK: f32 = 1.5;

/// The reach the rules give a blow on level ground.
pub fn reach(stroke: Stroke) -> f32 {
    match stroke {
        Stroke::Slash { .. } => SLASH_REACH,
        Stroke::Thrust { .. } => THRUST_REACH,
        Stroke::Cosh => COSH_REACH,
    }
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

/// Eased progress through a phase: slow, fast in the middle, slow.
fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// How far the view has stepped forward `t` seconds into a blow.
pub fn view_step(stroke: Stroke, t: f32) -> f32 {
    let (start, contact, end) = step_times(stroke);
    let length = step_length(stroke);
    if t <= start || t >= end {
        0.0
    } else if t < contact {
        length * ease((t - start) / (contact - start))
    } else {
        length * (1.0 - ease((t - contact) / (end - contact)))
    }
}

/// Moves `now` towards `target` by at most `most`.
pub fn approach(now: f32, target: f32, most: f32) -> f32 {
    now + (target - now).clamp(-most, most)
}

/// Where a ray from `from` along `dir` first enters `block`, or 0 when it
/// starts inside; `None` when it misses.
pub fn enters_box(from: Vec3, dir: Vec3, block: &Aabb) -> Option<f32> {
    let (mut near, mut far) = (0.0_f32, f32::MAX);
    for axis in 0..3 {
        let (start, step) = (from[axis], dir[axis]);
        let (lo, hi) = (block.min[axis], block.max[axis]);
        if step.abs() < 1e-9 {
            if start < lo || start > hi {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((lo - start) / step, (hi - start) / step);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    (near <= far).then_some(near)
}

/// `block` grown by [`STEP_CLEARANCE`] across (x and z). A level step
/// never brings the eye nearer to a floor or a ceiling, so the height
/// stays as it is.
pub fn widened(block: &Aabb) -> Aabb {
    let grow = Vec3::new(STEP_CLEARANCE, 0.0, STEP_CLEARANCE);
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

/// How far the view may step from `eye` along the level direction
/// `ahead`: as far as it stays [`STEP_CLEARANCE`] across from every
/// collision box and every standing body, also those beside the ray.
pub fn step_room(eye: Vec3, ahead: Vec3, boxes: &[Aabb], bodies: &[Vec3]) -> f32 {
    boxes
        .iter()
        .filter_map(|b| enters_box(eye, ahead, &widened(b)))
        .chain(bodies.iter().filter_map(|f| enters_body(eye, ahead, *f)))
        .fold(f32::MAX, f32::min)
}

/// The feet of the bodies a step must keep clear of, from guards and
/// dummies given as (lying down, feet): only those that stand.
pub fn standing_bodies(bodies: impl IntoIterator<Item = (bool, Vec3)>) -> Vec<Vec3> {
    bodies
        .into_iter()
        .filter(|(down, _)| !down)
        .map(|(_, feet)| feet)
        .collect()
}

/// The level direction a camera looks, or none when it looks straight
/// up or down.
pub fn level_ahead(rotation: Quat) -> Option<Vec3> {
    let f = rotation * Vec3::NEG_Z;
    let flat = Vec3::new(f.x, 0.0, f.z);
    (flat.length() > 1e-3).then(|| flat.normalize())
}

/// How far the view stands stepped forward now.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewStep(pub f32);

/// The step a blow asks for now (none without one).
pub fn wanted_step(blow: Option<&Blow>) -> f32 {
    blow.map_or(0.0, |b| view_step(b.stroke, b.t))
}

/// Steps the view forward with the blow in hand, never faster than
/// [`STEP_TOP_SPEED`] and never nearer than [`STEP_CLEARANCE`] to a box or
/// a standing body ahead. It only moves what the camera shows this frame.
#[allow(clippy::type_complexity)] // Guards, dummies and the camera.
pub fn step_view(
    time: Res<Time>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    world: Res<StaticWorld>,
    guards: Query<(&GuardBrain, &Transform), Without<Carried>>,
    dummies: Query<(&Dummy, &Transform), Without<GuardBrain>>,
    mut step: ResMut<ViewStep>,
    mut cameras: Query<&mut Transform, (With<PlayerCamera>, Without<GuardBrain>, Without<Dummy>)>,
) {
    let wanted = wanted_step(pin.blow(hands.blow).as_ref());
    let moved = approach(step.0, wanted, STEP_TOP_SPEED * time.delta_secs());
    let bodies = standing_bodies(
        guards
            .iter()
            .map(|(brain, t)| (brain.0.state.is_incapacitated(), t.translation))
            .chain(dummies.iter().map(|(d, t)| (d.down, t.translation))),
    );
    let mut applied = 0.0;
    for mut t in &mut cameras {
        let Some(ahead) = level_ahead(t.rotation) else {
            continue;
        };
        let room = step_room(t.translation, ahead, &world.collision.boxes, &bodies);
        applied = moved.min(room);
        t.translation += ahead * applied;
    }
    step.0 = applied;
}

#[cfg(test)]
mod tests;
