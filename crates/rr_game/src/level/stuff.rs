// SPDX-License-Identifier: GPL-3.0-or-later
//! What an arrow meets where it hits the level, and where one that does
//! not stay there lies (D10 of plan v0.10.0, study T2).
//!
//! Every [`super::Collider`] carries a [`Stuff`]. At a hit the material
//! is read in this order: on a top face, the floor zone that holds the
//! point when the top lies near the zone's floor side ([`floor_zone`]),
//! else the box's own; on any other face, the outermost drawn box
//! over it that does not block (wainscot, half-timber beams, rugs,
//! tapestries, frames: the [`Covering`]s built with the level), else the
//! box's own. An `Air` box stays `Air` on every face, also where a drawn
//! rail lies on a railing's box: an arrow there drops too.
//!
//! An arrow that does not stay lies at once on the top of the highest box
//! below a point [`DROP_OUT`] in front of the face it hit; on a top face it
//! lies where it hit. `Air` boxes are never landed on: with nothing else
//! below, the arrow is gone. One dropped arrow in four breaks
//! ([`breaks`]).

use super::blueprint::{Stuff, ZoneSpec};
use crate::collision::Aabb;
use crate::mission_level::scene::SceneBox;
use bevy::prelude::*;
use rr_core::rng::SplitMix64;

/// A drawn box over a collider face that does not block: a wainscot, a
/// half-timber beam, a rug, a tapestry or a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Covering {
    /// The drawn box.
    pub aabb: Aabb,
    /// What it is made of.
    pub stuff: Stuff,
}

/// The coverings of one level, built with it (see [`coverings`]).
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Coverings(pub Vec<Covering>);

/// How far (m) a covering may lie from a face and still be on it.
pub const ON_FACE: f32 = 0.011;
/// How far (m) a covering must stand out of a face to cover it.
pub const PROUD: f32 = 0.004;
/// How far (m) in front of the face a dropped arrow comes down.
pub const DROP_OUT: f32 = 0.1;
/// Two hits closer than this (m) along the flight are at the same distance.
pub const TIE: f32 = 1e-4;
/// How far (m) above a zone's floor side a top may lie and still read the
/// zone: floors do (their zones start 0.1 to 0.2 m below them), a chair
/// seat or a table does not.
pub const ZONE_FLOOR: f32 = 0.2;

/// The boxes among `boxes` that cover a collider: drawn, unrotated, not
/// blocking, made of something, and lying on a face of a box that blocks.
pub fn coverings(boxes: &[SceneBox]) -> Vec<Covering> {
    let colliders: Vec<Aabb> = boxes
        .iter()
        .filter(|b| b.collide)
        .map(SceneBox::aabb)
        .collect();
    boxes
        .iter()
        .filter(|b| {
            !b.collide && b.look.is_some() && b.rotation == Quat::IDENTITY && b.stuff != Stuff::Air
        })
        .map(|b| Covering {
            aabb: b.aabb(),
            stuff: b.stuff,
        })
        .filter(|c| colliders.iter().any(|k| lies_on(&c.aabb, k)))
        .collect()
}

/// True when `c` lies on a face of `k`: within [`ON_FACE`] of it on every
/// axis, and standing out of it by more than [`PROUD`] on one.
fn lies_on(c: &Aabb, k: &Aabb) -> bool {
    let near = (0..3).all(|i| c.min[i] <= k.max[i] + ON_FACE && c.max[i] >= k.min[i] - ON_FACE);
    let out = (0..3).any(|i| c.max[i] > k.max[i] + PROUD || c.min[i] < k.min[i] - PROUD);
    near && out
}

/// How far `c` stands out along `normal` of the face through `point`.
fn proud(c: &Aabb, point: Vec3, normal: Vec3) -> f32 {
    (c.max - point).dot(normal).max((c.min - point).dot(normal))
}

/// What covers the face with outward normal `normal` at `point`: the
/// covering that stands out of it furthest, if any.
pub fn covering_at(coverings: &[Covering], point: Vec3, normal: Vec3) -> Option<Stuff> {
    let grow = Vec3::splat(ON_FACE);
    coverings
        .iter()
        .filter(|c| {
            Aabb {
                min: c.aabb.min - grow,
                max: c.aabb.max + grow,
            }
            .contains(point)
        })
        .map(|c| (proud(&c.aabb, point, normal), c.stuff))
        .filter(|(out, _)| *out > PROUD)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, stuff)| stuff)
}

/// The floor zone a top face at `point` reads, for a box whose top is
/// `top`: the last zone that holds the point and whose floor side lies
/// at most [`ZONE_FLOOR`] below that top (with 1 mm for rounding).
pub fn floor_zone(zones: &[ZoneSpec], top: f32, point: Vec3) -> Option<&ZoneSpec> {
    zones
        .iter()
        .rev()
        .find(|z| z.bounds.contains(point) && top <= z.bounds.min.y + ZONE_FLOOR + 1e-3)
}

/// What an arrow meets at `point` on the face with outward normal
/// `normal` of a box made of `own` whose top is `top` (see the module
/// text for the order).
pub fn material_at(
    zones: &[ZoneSpec],
    coverings: &[Covering],
    own: Stuff,
    top: f32,
    point: Vec3,
    normal: Vec3,
) -> Stuff {
    if own == Stuff::Air {
        Stuff::Air
    } else if normal.y > 0.5 {
        floor_zone(zones, top, point).map_or(own, |z| z.surface.stuff())
    } else {
        covering_at(coverings, point, normal).unwrap_or(own)
    }
}

/// Where a segment meets a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Index of the box.
    pub index: usize,
    /// Fraction along the segment.
    pub t: f32,
    /// The point on the face.
    pub point: Vec3,
    /// Outward normal of the face entered.
    pub normal: Vec3,
}

/// Fraction along `from`→`to` where the segment enters `aabb`, with the
/// outward normal of the face it comes in by. A segment that starts inside
/// enters at once, against its own direction.
pub fn face_hit(from: Vec3, to: Vec3, aabb: &Aabb) -> Option<(f32, Vec3)> {
    let span = to - from;
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    let mut normal = None;
    for axis in 0..3 {
        let (start, step) = (from[axis], span[axis]);
        let (lo, hi) = (aabb.min[axis], aabb.max[axis]);
        if step.abs() < 1e-9 {
            if start < lo || start > hi {
                return None;
            }
            continue;
        }
        let (at_lo, at_hi) = ((lo - start) / step, (hi - start) / step);
        let (near, far) = (at_lo.min(at_hi), at_lo.max(at_hi));
        if near > enter {
            enter = near;
            let mut n = Vec3::ZERO;
            n[axis] = -step.signum();
            normal = Some(n);
        }
        leave = leave.min(far);
        if enter > leave {
            return None;
        }
    }
    Some((enter, normal.unwrap_or_else(|| -span.normalize_or_zero())))
}

/// The first of `boxes` along `a`→`b`. Of boxes hit at the same distance
/// (within [`TIE`]) one that is not `Air` by `stuff` (same index) wins:
/// the street fronts lie in the plane of the level's edge.
pub fn first_hit(a: Vec3, b: Vec3, boxes: &[Aabb], stuff: &[Stuff]) -> Option<Hit> {
    let hits: Vec<(usize, f32, Vec3)> = boxes
        .iter()
        .enumerate()
        .filter_map(|(i, bx)| face_hit(a, b, bx).map(|(t, n)| (i, t, n)))
        .collect();
    let nearest = hits.iter().map(|h| h.1).reduce(f32::min)?;
    let window = TIE / (b - a).length().max(TIE);
    hits.into_iter()
        .filter(|h| h.1 <= nearest + window)
        .min_by_key(|h| is_air(stuff, h.0))
        .map(|(index, t, normal)| Hit {
            index,
            t,
            point: a.lerp(b, t),
            normal,
        })
}

/// True when box `index` is known to be `Air`.
fn is_air(stuff: &[Stuff], index: usize) -> bool {
    stuff.get(index) == Some(&Stuff::Air)
}

/// Where an arrow that drops from `hit` lies, or `None` when nothing
/// below catches it (see the module text).
pub fn drop_point(boxes: &[Aabb], stuff: &[Stuff], hit: &Hit) -> Option<Vec3> {
    if hit.normal.y > 0.5 && !is_air(stuff, hit.index) {
        return Some(hit.point);
    }
    rest_below(boxes, stuff, hit.point + hit.normal * DROP_OUT)
}

/// Where something dropped at `p` lies: on the top of the highest box
/// below it that is not `Air`, or `None` when there is none.
pub fn rest_below(boxes: &[Aabb], stuff: &[Stuff], p: Vec3) -> Option<Vec3> {
    boxes
        .iter()
        .enumerate()
        .filter(|(i, b)| !is_air(stuff, *i) && b.contains_xz(p) && b.max.y <= p.y + 1e-3)
        .map(|(_, b)| b.max.y)
        .reduce(f32::max)
        .map(|top| Vec3::new(p.x, top, p.z))
}

/// Whether dropped arrow number `count` of a level with `seed` breaks: one
/// time in four, by `SplitMix64((seed << 32) | count)`.
pub fn breaks(seed: u32, count: u32) -> bool {
    SplitMix64::new((u64::from(seed) << 32) | u64::from(count)).below(4) == 0
}

#[cfg(test)]
mod tests;
