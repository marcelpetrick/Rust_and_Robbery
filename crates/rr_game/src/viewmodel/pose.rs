// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the weapons sit in front of the eye, as pure functions.
//!
//! All positions are in the space of the viewmodel camera (metres, -Z ahead,
//! +Y up). Each weapon's pose is one transform of its root, whose origin is
//! the hand (see [`super::shapes`]), so a blow turns the whole weapon about
//! the hand and no part can come loose. The checks [`in_view`] and
//! [`screen_point`] use the viewmodel camera's own field of view, which
//! does not change with the world camera's.

use super::shapes::{ARROW_HALF, BRACE};
use bevy::prelude::*;
use rr_core::inventory::Equip;
use std::f32::consts::PI;

/// Vertical field of view of the viewmodel camera in degrees.
pub const VIEW_FOV_DEGREES: f32 = 60.0;
/// Near plane of the viewmodel camera in metres.
pub const VIEW_NEAR: f32 = 0.01;
/// Far plane of the viewmodel camera: nothing in hand is further away.
pub const VIEW_FAR: f32 = 10.0;
/// Width over height of the picture (1600 x 900).
pub const VIEW_ASPECT: f32 = 16.0 / 9.0;
/// Where the bow grip sits: left of centre, at arm's length.
pub const BOW_REST: Vec3 = Vec3::new(-0.13, -0.06, -0.62);
/// Where the blackjack's handle sits: low on the right.
pub const BLACKJACK_REST: Vec3 = Vec3::new(0.24, -0.26, -0.44);
/// Where the sword's grip sits: low on the right, the blade rising across.
pub const SWORD_REST: Vec3 = Vec3::new(0.28, -0.3, -0.52);
/// How far the nock moves back at full draw.
pub const DRAW_LENGTH: f32 = 0.32;
/// The nocked arrow lies against the left side of the grip.
pub const ARROW_SIDE: f32 = 0.014;
/// The bow leans its top towards the middle of the view (radians).
pub const BOW_CANT: f32 = -0.28;
/// Swing value that pins a blow at the middle of its arc.
pub const MID_SWING: f32 = 0.5;
/// Light of the fill lamp in complete darkness (lumens).
pub const FILL_FLOOR: f32 = 3.0;
/// Extra fill light per unit of light on the player (lumens).
pub const FILL_GAIN: f32 = 60.0;

/// Position of the nock relative to the grip at a draw power.
pub fn nock(power: f32) -> Vec3 {
    Vec3::new(0.0, 0.0, BRACE + DRAW_LENGTH * power.clamp(0.0, 1.0))
}

/// Centre of the nocked arrow relative to the grip: its nock on the string,
/// its shaft along the left of the grip.
pub fn arrow_seat(power: f32) -> Vec3 {
    nock(power) + Vec3::new(-ARROW_SIDE, 0.0, -ARROW_HALF)
}

/// Transform of a thin bar (unit length along +Y) spanning `a` to `b`.
pub fn bar_between(a: Vec3, b: Vec3) -> Transform {
    let d = b - a;
    let len = d.length().max(1e-4);
    Transform {
        translation: (a + b) * 0.5,
        rotation: Quat::from_rotation_arc(Vec3::Y, d / len),
        scale: Vec3::new(1.0, len, 1.0),
    }
}

/// How far into its arc a blow is: `t` runs from 1 (start) to 0 (done);
/// the weapon is out furthest at the middle and back at rest at both ends.
pub fn swing_curve(t: f32) -> f32 {
    (t.clamp(0.0, 1.0) * PI).sin()
}

/// The sword at rest leans its blade forward and across to the left.
pub fn sword_rest_rotation() -> Quat {
    Quat::from_rotation_x(-0.6) * Quat::from_rotation_z(0.35)
}

/// The sword during a blow (`t` from 1 to 0): a diagonal cut from the
/// upper right down to the lower left, the hand pushing forward.
pub fn sword_pose(t: f32) -> Transform {
    let k = swing_curve(t);
    Transform {
        translation: SWORD_REST + Vec3::new(-0.12, 0.05, -0.14) * k,
        rotation: Quat::from_rotation_y(0.6 * k)
            * Quat::from_rotation_x(-1.3 * k)
            * sword_rest_rotation(),
        scale: Vec3::ONE,
    }
}

/// The blackjack at rest points up and forward, leaning slightly inwards.
pub fn blackjack_rest_rotation() -> Quat {
    Quat::from_rotation_x(-0.85) * Quat::from_rotation_z(0.3)
}

/// The blackjack during a blow (`t` from 1 to 0): a short chop forward
/// and down onto the back of a head.
pub fn blackjack_pose(t: f32) -> Transform {
    let k = swing_curve(t);
    Transform {
        translation: BLACKJACK_REST + Vec3::new(-0.06, 0.08, -0.12) * k,
        rotation: Quat::from_rotation_x(-k) * blackjack_rest_rotation(),
        scale: Vec3::ONE,
    }
}

/// Sway offset of the bow at time `secs` for a sway amount.
pub fn sway_offset(secs: f32, sway: f32) -> Vec3 {
    Vec3::new((secs * 1.7).sin(), (secs * 2.3).cos(), 0.0) * sway * 0.04
}

/// The bow, canted, swaying more as fatigue sets in.
pub fn bow_pose(secs: f32, sway: f32) -> Transform {
    Transform::from_translation(BOW_REST + sway_offset(secs, sway))
        .with_rotation(Quat::from_rotation_z(BOW_CANT))
}

/// Pose of a weapon's root: `swing` is the blow in progress (1 to 0),
/// `secs` and `sway` move the bow.
pub fn held_pose(equip: Equip, swing: f32, secs: f32, sway: f32) -> Transform {
    match equip {
        Equip::Bow => bow_pose(secs, sway),
        Equip::Blackjack => blackjack_pose(swing),
        Equip::Sword => sword_pose(swing),
    }
}

/// Brightness of the fill lamp for the light on the player (`0..=1`): a
/// little in the dark so the weapon stays readable, more where the player
/// stands in light.
pub fn fill_lumens(illumination: f32) -> f32 {
    FILL_FLOOR + FILL_GAIN * illumination.clamp(0.0, 1.0)
}

/// Where a point lands on the picture: `-1..=1` from the left to the right
/// edge and from the bottom to the top edge. Points behind the eye give
/// `None`.
pub fn screen_point(p: Vec3) -> Option<Vec2> {
    let depth = -p.z;
    let half_height = (VIEW_FOV_DEGREES.to_radians() * 0.5).tan() * depth;
    (depth > 0.0).then(|| Vec2::new(p.x / (half_height * VIEW_ASPECT), p.y / half_height))
}

/// True when a point is beyond the near plane and inside the picture.
pub fn in_view(p: Vec3) -> bool {
    -p.z > VIEW_NEAR && screen_point(p).is_some_and(|s| s.abs().max_element() <= 1.0)
}

#[cfg(test)]
mod tests;
