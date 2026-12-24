// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the weapons sit in front of the eye, as pure functions.
//!
//! All positions are in the space of the viewmodel camera (metres, -Z ahead,
//! +Y up). Each weapon's pose is one transform of its root, whose origin is
//! the hand (see [`super::shapes`]), so a blow turns the whole weapon about
//! the hand and no part can come loose. The viewmodel camera has its own
//! field of view, which does not change with the world camera's.

use super::blow::Blow;
use super::shapes::{ARROW_HALF, BRACE};
use super::swing;
use bevy::prelude::*;
use rr_core::inventory::Equip;

/// Vertical field of view of the viewmodel camera in degrees.
pub const VIEW_FOV_DEGREES: f32 = 60.0;
/// Near plane of the viewmodel camera in metres.
pub const VIEW_NEAR: f32 = 0.01;
/// Far plane of the viewmodel camera: nothing in hand is further away.
pub const VIEW_FAR: f32 = 10.0;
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

/// Sway offset of the bow at time `secs` for a sway amount.
pub fn sway_offset(secs: f32, sway: f32) -> Vec3 {
    Vec3::new((secs * 1.7).sin(), (secs * 2.3).cos(), 0.0) * sway * 0.04
}

/// What the hands are doing, for posing the weapon in them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeldView {
    /// The blow in progress, if any.
    pub blow: Option<Blow>,
    /// Seconds since start, for slow movements.
    pub secs: f32,
    /// Aim sway of the bow.
    pub sway: f32,
    /// Draw power `0..=1`.
    pub power: f32,
}

/// The bow, canted, swaying more as fatigue sets in.
pub fn bow_pose(view: &HeldView) -> Transform {
    Transform::from_translation(BOW_REST + sway_offset(view.secs, view.sway))
        .with_rotation(Quat::from_rotation_z(BOW_CANT))
}

/// Pose of a weapon's root for what the hands are doing.
pub fn held_pose(equip: Equip, view: &HeldView) -> Transform {
    let mut pose = match equip {
        Equip::Bow => return bow_pose(view),
        Equip::Blackjack => swing::blackjack_pose(view.blow.as_ref()),
        Equip::Sword => swing::sword_pose(view.blow.as_ref()),
    };
    pose.translation += swing::idle_sway(view.secs);
    pose
}

/// Brightness of the fill lamp for the light on the player (`0..=1`): a
/// little in the dark so the weapon stays readable, more where the player
/// stands in light.
pub fn fill_lumens(illumination: f32) -> f32 {
    FILL_FLOOR + FILL_GAIN * illumination.clamp(0.0, 1.0)
}

// The view checks of the tests are shared with the blow tests in `swing`.
#[cfg(test)]
pub(super) mod tests;
