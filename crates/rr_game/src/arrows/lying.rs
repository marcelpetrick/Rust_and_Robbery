// SPDX-License-Identifier: GPL-3.0-or-later
//! How a dropped arrow lies (D10 of plan v0.10.0; finding #3 of the review
//! of B3a): flat, and along the face it dropped from, so that neither its
//! head nor the flame of a fire arrow sits inside the wall.
//!
//! Off a side face it points along the face, the way its flight went
//! along it; after a square hit it points along the face to the left of
//! the face's outward normal, seen from above. Off a top or a bottom face,
//! and at a guard's feet, it points where it flew, flat
//! ([`super::lying_rotation`]). Then it slides along its own line until its
//! whole length keeps [`GAP`] from every box that is not `Air`, so in a
//! corner it does not reach into the other wall.
//!
//! Off a side face, where one end would then be more than [`SAG`] above
//! what is under it (on stairs against a wall, or at a ledge), it lies
//! across the face instead: its nock out, its point to the face.

use super::{arrow_rotation, lying_rotation};
use crate::collision::Aabb;
use crate::level::blueprint::Stuff;
use crate::level::stuff::{face_hit, rest_below};
use bevy::prelude::*;

/// How far (m) the point of an arrow lies in front of its centre: the
/// shaft up to its head and the head (`viewmodel::shapes`).
pub const TIP: f32 = 0.405;
/// How far (m) the nock of an arrow lies behind its centre.
pub const NOCK: f32 = 0.38;
/// Room (m) a lying arrow keeps from the boxes at either end.
pub const GAP: f32 = 0.01;
/// Height (m) above the top it lies on at which its room is measured.
pub const LIFT: f32 = 0.01;
/// Below this share of its speed along the face, a hit counts as square.
pub const SQUARE: f32 = 1e-3;
/// Height (m) an end of an arrow that lies along a face may be above what
/// is under it.
pub const SAG: f32 = 0.05;
/// Slack (m) in that height, as `rest_below` reads tops: a step of just
/// [`SAG`] stays within it at any height, where f32 reads 4.05 − 4.0 as a
/// little more than 0.05.
pub const SLACK: f32 = 1e-3;

/// The normal of the side face among `normal`: `None` for a top, a bottom
/// or no face.
fn side(normal: Option<Vec3>) -> Option<Vec3> {
    normal.filter(|n| n.y.abs() < 0.5)
}

/// The direction a dropped arrow lies in, after a flight with velocity
/// `vel` that met a face with outward normal `normal` (`None`: no face, as
/// at a guard's feet).
pub fn direction(vel: Vec3, normal: Option<Vec3>) -> Vec3 {
    match side(normal) {
        Some(n) => {
            let along = Vec3::Y.cross(n).normalize_or_zero();
            let speed = vel.dot(along);
            if speed.abs() <= SQUARE * vel.length() {
                along
            } else {
                along * speed.signum()
            }
        }
        None => lying_rotation(vel) * Vec3::NEG_Z,
    }
}

/// The free length along `dir` from `from`, up to an arrow's length and
/// both gaps, past every box that is not `Air` and does not hold `from`.
pub fn room(boxes: &[Aabb], stuff: &[Stuff], from: Vec3, dir: Vec3) -> f32 {
    let reach = TIP + NOCK + 2.0 * GAP;
    boxes
        .iter()
        .enumerate()
        .filter(|(i, b)| stuff.get(*i) != Some(&Stuff::Air) && !b.contains(from))
        .filter_map(|(_, b)| face_hit(from, from + dir * reach, b))
        .map(|(t, _)| t * reach)
        .fold(reach, f32::min)
}

/// Where the centre of an arrow that lies at `at` along `dir` goes: as
/// near `at` as its line allows with [`TIP`] and [`NOCK`] clear of the
/// boxes by [`GAP`], or in the middle of the room where it cannot be.
pub fn fit(boxes: &[Aabb], stuff: &[Stuff], at: Vec3, dir: Vec3) -> Vec3 {
    let line = at + Vec3::Y * LIFT;
    let ahead = room(boxes, stuff, line, dir);
    let behind = room(boxes, stuff, line, -dir);
    let (lo, hi) = (NOCK + GAP - behind, ahead - TIP - GAP);
    let shift = if lo <= hi {
        0.0_f32.clamp(lo, hi)
    } else {
        f32::midpoint(lo, hi)
    };
    at + dir * shift
}

/// Whether an end of an arrow that lies at `at` along `dir` is more than
/// [`SAG`] (and [`SLACK`]) above what is under it. An end with nothing at
/// all below it does not count.
pub fn overhangs(boxes: &[Aabb], stuff: &[Stuff], at: Vec3, dir: Vec3) -> bool {
    [at + dir * TIP, at - dir * NOCK]
        .into_iter()
        .any(|end| rest_below(boxes, stuff, end).is_some_and(|under| end.y - under.y > SAG + SLACK))
}

/// Where and how an arrow lies that came to rest at `at` after a flight
/// with velocity `vel` that met a face with outward normal `normal`.
pub fn pose(
    boxes: &[Aabb],
    stuff: &[Stuff],
    at: Vec3,
    vel: Vec3,
    normal: Option<Vec3>,
) -> (Vec3, Quat) {
    let along = direction(vel, normal);
    let centre = fit(boxes, stuff, at, along);
    match side(normal) {
        Some(n) if overhangs(boxes, stuff, centre, along) => {
            let across = -n.with_y(0.0).normalize_or_zero();
            (fit(boxes, stuff, at, across), arrow_rotation(across))
        }
        _ => (centre, arrow_rotation(along)),
    }
}

#[cfg(test)]
mod tests;
