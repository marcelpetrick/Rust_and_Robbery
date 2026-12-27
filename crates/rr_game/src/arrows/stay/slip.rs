// SPDX-License-Identifier: GPL-3.0-or-later
//! An arrow that slips out of a guard who lies down on it (Q86; plan
//! v0.10.0, D10).
//!
//! A guard falls onto his back: his body turns about his feet until it lies
//! along his root's +Z, 0.2 m up (`guards::animate_guards`). An arrow in
//! his back, his seat or the backs of his legs would then reach below the
//! floor he lies on. It slips out in the first frame in which
//! [`super::follow_guards`] would draw its nock or any part of its shaft
//! below that floor ([`below_floor`]). In a fall that is the frame in which
//! its nock reaches the floor, part way down: it is never drawn under the
//! floor. It then lies on that floor beside him ([`beside`]), flat,
//! unbroken and without a sound, an arrow of the world like any other.
//!
//! The check runs in every frame for every guard who is down and not
//! carried, so the same holds after a load, when a body is put down (in the
//! frame it is put down) and for a guard shot while he lies (in the frame
//! it hits him). An arrow that stays above the floor stays in him.

use super::{HeldBy, TIP_REACH};
use crate::arrows::arrow_rotation;
use crate::arrows::lying::{self, LIFT, NOCK};
use crate::collision::Aabb;
use crate::guards::model::body::{Segment, segment};
use crate::guards::model::{Look, pivot};
use crate::level::blueprint::Stuff;
use crate::level::stuff::rest_below;
use bevy::prelude::*;

/// How far (m) the front end of an arrow's shaft, where its head starts,
/// lies ahead of its centre (`viewmodel::shapes`).
pub const SHAFT_AHEAD: f32 = 0.33;
/// How far (m) a limp guard's arms lie out from his sides: `limp * 0.5`
/// of `guards::model::pose`.
pub const LIMP_ARMS_OUT: f32 = 0.5;
/// Room (m) between the widest point of his lying body and an arrow
/// beside him.
pub const CLEAR: f32 = 0.05;
/// How far (m) the floor beside him may lie above or below his own and
/// still count as his floor.
pub const LEDGE: f32 = 0.1;

/// Whether an arrow drawn at `t` reaches below the height `floor` with
/// its nock or any part of its shaft.
pub fn below_floor(t: &Transform, floor: f32) -> bool {
    let along = t.rotation * Vec3::NEG_Z;
    let nock = t.translation - along * NOCK;
    let shaft_end = t.translation + along * SHAFT_AHEAD;
    nock.y.min(shaft_end.y) < floor
}

/// Half the width (m) of a guard of `look` as he lies: the farthest any
/// point of his drawn parts lies from his middle, sideways, with his arms
/// out by [`LIMP_ARMS_OUT`].
pub fn half_width(look: &Look) -> f32 {
    let out = [-LIMP_ARMS_OUT, LIMP_ARMS_OUT].map(Quat::from_rotation_z);
    Segment::ALL
        .into_iter()
        .flat_map(|seg| {
            let joint = pivot(look, seg.limb());
            let rest = joint + seg.joint().map_or(Vec3::ZERO, |j| j.rest(look));
            let arm = matches!(seg, Segment::UpperArm(_) | Segment::Forearm(_));
            segment(look, seg)
                .pieces
                .into_iter()
                .flat_map(move |(_, d)| {
                    d.positions.into_iter().map(move |q| {
                        let p = Vec3::from_array(q) + rest;
                        if arm {
                            // Turned out about the shoulder, either way.
                            out.map(|r| (joint + r * (p - joint)).x.abs())
                                .into_iter()
                                .fold(0.0, f32::max)
                        } else {
                            p.x.abs()
                        }
                    })
                })
        })
        .fold(0.0, f32::max)
}

/// Where an arrow held as `held` lies once it has slipped out of a guard
/// whose root is `root` (his feet, on his floor) and who lies `width`
/// wide on each side of his middle.
///
/// He lies along his root's +Z. The arrow lies flat, along him, on his
/// floor beside him: [`CLEAR`] beyond `width`, on the side its tip sat
/// (his right, +X, when it sat in his middle), level with the place it
/// sat, pointing towards his head when it rose as it flew in and towards
/// his feet otherwise. Where that side is no floor of his (a wall stands
/// there, or the floor beside him lies more than [`LEDGE`] off his own),
/// it lies on his other side; where both are, beyond his feet, its nock
/// [`CLEAR`] from them, pointing away from him; where that is too, at his
/// feet, where he stood, so never in a wall and always in reach. Along its line it keeps
/// clear of the walls at either end ([`lying::fit`]).
pub fn beside(
    boxes: &[Aabb],
    stuff: &[Stuff],
    root: &Transform,
    width: f32,
    held: &HeldBy,
) -> Transform {
    let tip = held.place + held.dir * TIP_REACH;
    let first = if tip.x < 0.0 { -1.0 } else { 1.0 };
    let along = root.rotation
        * if held.dir.y > 0.0 {
            Vec3::Z
        } else {
            Vec3::NEG_Z
        };
    let side = |s: f32| root.transform_point(Vec3::new(s * (width + CLEAR), 0.0, tip.y));
    let feet = root.transform_point(Vec3::NEG_Z * (NOCK + CLEAR));
    let floor = root.translation.y;
    let (at, dir) = [
        (side(first), along),
        (side(-first), along),
        (feet, root.rotation * Vec3::NEG_Z),
    ]
    .into_iter()
    .find_map(|(p, d)| floor_at(boxes, stuff, p, floor).map(|top| (top, d)))
    .unwrap_or((root.translation, along));
    Transform::from_translation(lying::fit(boxes, stuff, at, dir))
        .with_rotation(arrow_rotation(dir))
}

/// The floor at `p` (seen from above) that counts as the floor at height
/// `floor`: the highest top below [`LEDGE`] above it, if that lies no more
/// than [`LEDGE`] below it and no box that is not `Air` stands on it there.
fn floor_at(boxes: &[Aabb], stuff: &[Stuff], p: Vec3, floor: f32) -> Option<Vec3> {
    let top = rest_below(boxes, stuff, p.with_y(floor + LEDGE))?;
    let walled = boxes
        .iter()
        .enumerate()
        .any(|(i, b)| stuff.get(i) != Some(&Stuff::Air) && b.contains(top + Vec3::Y * LIFT));
    (top.y >= floor - LEDGE && !walled).then_some(top)
}

#[cfg(test)]
mod tests;
