// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the weapons sit in front of the eye, as pure functions.
//!
//! All positions are in the space of the viewmodel camera (metres, -Z ahead,
//! +Y up). Each weapon's pose is one transform of its root, whose origin is
//! the hand (see [`super::shapes`]), so a blow turns the whole weapon about
//! the hand and no part can come loose. The viewmodel camera has its own
//! field of view, which does not change with the world camera's.

use super::block::{self, BlockView};
use super::blow::Blow;
use super::shapes::{ARROW_HALF, ARROW_RISE, ARROW_SIDE, BRACE, FLEX_BACK};
use super::swing;
use bevy::prelude::*;
use rr_core::inventory::Equip;
use std::f32::consts::{FRAC_PI_2, TAU};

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
/// Where the sword's grip sits: low on the right, the blade reaching
/// forward and keeping clear of the middle of the view.
pub const SWORD_REST: Vec3 = Vec3::new(0.4, -0.26, -0.5);
/// How far the nock moves back at full draw.
pub const DRAW_LENGTH: f32 = 0.32;
/// The bow leans its top towards the middle of the view (radians).
pub const BOW_CANT: f32 = -0.28;
/// Where the bow grip goes at full draw: in towards the line of sight and
/// lower, but far enough left to leave the crosshair and the target free.
/// The string comes back beside the cheek, the nock just below the lower
/// left corner of the picture, and the arrow lies left of the eye, in line
/// with the shot.
pub const BOW_DRAWN: Vec3 = Vec3::new(-0.128, -0.188, -0.6);
/// Cant of the bow at full draw: more upright for the aim.
pub const DRAWN_CANT: f32 = -0.16;
/// Largest tremble of tired arms, in metres.
pub const TREMOR: f32 = 0.0035;
/// Seconds held past the fatigue onset until the tremble is at its worst.
pub const FULL_SHAKE: f32 = 3.0;
/// Frequency of the limbs ringing after a release, in hertz.
pub const RING_HZ: f32 = 16.0;
/// Seconds for the ringing to die to a third.
pub const RING_FADE: f32 = 0.12;
/// Largest extra bend while the limbs ring.
pub const RING_DEPTH: f32 = 0.3;
/// How far the nock swings per unit of ring, in metres: as far as the limb
/// tips, so a string without an arrow stays straight while it rings.
pub const RING_STRING: f32 = FLEX_BACK;
/// How far the bow jumps forward on release, in metres.
pub const SNAP: f32 = 0.025;
/// Seconds until the jump is at its furthest.
pub const SNAP_TIME: f32 = 0.03;
/// Radians the bow tips forward per metre of jump.
pub const SNAP_TILT: f32 = 4.0;
/// Light of the fill lamp in complete darkness (lumens).
pub const FILL_FLOOR: f32 = 3.0;
/// Extra fill light per unit of light on the player (lumens).
pub const FILL_GAIN: f32 = 60.0;

/// Position of the nock relative to the grip at a draw power. The nocking
/// point sits just above the arrow shelf.
pub fn nock(power: f32) -> Vec3 {
    Vec3::new(0.0, ARROW_RISE, BRACE + DRAW_LENGTH * power.clamp(0.0, 1.0))
}

/// Pose of the nocked arrow relative to the grip at a draw power: its nock
/// in the middle of the string, its shaft across the arrow shelf beside
/// the grip. So it points a little outwards, most at rest, when the
/// string is closest to the grip. It stays upright, so the glow of a fire
/// arrow rises upwards.
pub fn nocked_arrow(power: f32) -> Transform {
    let notch = nock(power);
    let crossing = Vec3::new(-ARROW_SIDE, ARROW_RISE, 0.0);
    let ahead = (crossing - notch).normalize();
    let rotation = Quat::from_rotation_arc(Vec3::NEG_Z, ahead);
    Transform {
        translation: notch - rotation * (Vec3::Z * ARROW_HALF),
        rotation,
        scale: Vec3::ONE,
    }
}

/// Turn of the nocked arrow's vanes about its shaft: the odd vane points
/// away from the bow, and the other two pass the bow freely.
pub fn nocked_vanes() -> Transform {
    Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2))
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

/// A quick, small tremble of tired arms at time `secs`, before scaling.
pub fn tremor(secs: f32) -> Vec3 {
    Vec3::new(
        0.6 * (secs * 53.0).sin() + 0.4 * (secs * 31.0).sin(),
        0.7 * (secs * 47.0 + 1.0).sin() + 0.3 * (secs * 23.0).sin(),
        0.0,
    ) * TREMOR
}

/// How much the arms tremble (`0..=1`) after `fatigue` seconds held past
/// the fatigue onset of a full draw.
pub fn shake(fatigue: f32) -> f32 {
    (fatigue / FULL_SHAKE).clamp(0.0, 1.0)
}

/// Extra bend of the limbs `since` seconds after the string was let go:
/// a fast ring that dies away. Zero before a release.
pub fn limb_ring(since: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    RING_DEPTH * (-since / RING_FADE).exp() * (TAU * RING_HZ * since).sin()
}

/// How far the bow jumps forward out of the hand `since` seconds after
/// the string was let go: up to [`SNAP`] at [`SNAP_TIME`], then back.
pub fn release_snap(since: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    let x = since / SNAP_TIME;
    SNAP * x * (1.0 - x).exp()
}

/// Where the nock sits when the string rings after a release: around the
/// brace point, swinging with the limbs.
pub fn string_nock(power: f32, ring: f32) -> Vec3 {
    nock(power) + Vec3::Z * RING_STRING * ring
}

/// What the hands are doing, for posing the weapon in them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeldView {
    /// The blow in progress, if any.
    pub blow: Option<Blow>,
    /// The drawn blow this one eases in from, and the seconds since it
    /// began (see [`super::blow::Shown`]).
    pub from: Option<(Blow, f32)>,
    /// Seconds since start, for slow movements.
    pub secs: f32,
    /// Aim sway of the bow.
    pub sway: f32,
    /// Draw power `0..=1`.
    pub power: f32,
    /// Tremble of tired arms `0..=1`.
    pub shake: f32,
    /// Seconds since the string was let go (negative: not yet).
    pub since_release: f32,
    /// The block with the sword.
    pub block: BlockView,
}

/// The bow: canted, swaying more as fatigue sets in, coming in as the
/// string is drawn to the cheek, trembling when held too long, and
/// jumping forward when the string is let go.
pub fn bow_pose(view: &HeldView) -> Transform {
    let p = view.power.clamp(0.0, 1.0);
    let lift = p * p * (3.0 - 2.0 * p);
    let snap = release_snap(view.since_release);
    let at = BOW_REST.lerp(BOW_DRAWN, lift)
        + sway_offset(view.secs, view.sway)
        + tremor(view.secs) * view.shake
        + Vec3::NEG_Z * snap;
    let cant = BOW_CANT + (DRAWN_CANT - BOW_CANT) * lift;
    Transform::from_translation(at).with_rotation(
        Quat::IDENTITY.slerp(aim_turn(), lift)
            * Quat::from_rotation_z(cant)
            * Quat::from_rotation_x(-snap * SNAP_TILT),
    )
}

/// The turn of the fully drawn bow that points the arrow on the string
/// where the shot goes: straight ahead, although the shaft passes the grip
/// on its left.
fn aim_turn() -> Quat {
    let along = Quat::from_rotation_z(DRAWN_CANT) * nocked_arrow(1.0).rotation * Vec3::NEG_Z;
    Quat::from_rotation_arc(along, Vec3::NEG_Z)
}

/// Pose of a weapon's root for what the hands are doing: a blow eases in
/// from where the last one stood, and the sword rises into the block.
pub fn held_pose(equip: Equip, view: &HeldView) -> Transform {
    let at = match equip {
        Equip::Bow => return bow_pose(view),
        Equip::Blackjack => swing::blackjack_at,
        Equip::Sword => swing::sword_at,
    };
    let from = view.from.map(|(old, age)| (at(Some(&old)), age));
    let mut key = swing::eased_in(at(view.blow.as_ref()), from);
    if equip == Equip::Sword {
        key = block::held_up(key, &view.block, view.secs);
    }
    let mut pose = key.transform();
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
