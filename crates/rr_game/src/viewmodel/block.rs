// SPDX-License-Identifier: GPL-3.0-or-later
//! The sword held up in a block (combat design 7), as pure functions.
//!
//! The block lifts the sword in two moves: first the blade stands up on
//! the right, then it tips over to lie across the upper part of the view,
//! the point to the left. So it never sweeps through the middle of the
//! picture, where the crosshair and the guard are. Both moves are eased,
//! up and down. A caught blow jolts the raised blade, and the jolt dies
//! away fast; a block held long trembles a little more, as tired arms do.
//! What drives it is one plain [`BlockView`], made from the saved block
//! (`vitals::PlayerBlock`) and the eased lift ([`block_lift`]). All
//! positions are in viewmodel camera space (see [`super::pose`]).

use super::blow::SLASH_WIND_UP;
use super::pose::tremor;
use super::swing::{Key, ease, mix};
use bevy::prelude::*;
use rr_core::ai::Block;
use rr_core::ai::fight::micros_to_secs;
use std::f32::consts::TAU;

/// Half-way up: the hand raised on the right, the blade standing up and
/// leaning a little forward, clear of the middle.
pub const BLOCK_UP: Key = Key::new(Vec3::new(0.3, 0.0, -0.42), -0.6, -0.1);
/// The block: the hand high on the right and close in, within the arm's
/// reach, the blade across the upper third of the view, its point to the
/// left and further away, rolled so that its flat side faces the eye.
pub const BLOCK_KEY: Key = Key::new(Vec3::new(0.22, 0.14, -0.35), -1.25, 1.15).turned(-0.3, 1.0);
/// Seconds for the block to come fully up.
pub const BLOCK_RAISE: f32 = 0.15;
/// Seconds for the block to go fully down: as long as a cut's wind-up,
/// so a cut straight out of a block has left it before its fast part,
/// where the trail shows.
pub const BLOCK_LOWER: f32 = SLASH_WIND_UP;
/// Largest jolt of a caught blow, in metres.
pub const JOLT: f32 = 0.015;
/// Lean of the blade per metre of jolt (radians per metre).
pub const JOLT_TILT: f32 = 4.0;
/// Seconds for the jolt to die to a third.
pub const JOLT_FADE: f32 = 0.08;
/// How fast the jolted blade shakes, in hertz.
pub const JOLT_HZ: f32 = 18.0;
/// Seconds held until a block trembles as hard as a tired bow arm.
pub const FULL_TREMBLE: f32 = 4.0;
/// Which way a caught blow pushes the hand: back towards the shoulder and
/// a little down and out, never towards the middle of the picture.
pub const JOLT_DIR: Vec3 = Vec3::new(0.2, -0.3, 0.932_738);

/// What the block does, for posing the sword.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BlockView {
    /// How far the sword is up, `0..=1`, eased in and out by
    /// [`block_lift`].
    pub raised: f32,
    /// Seconds since the block was raised.
    pub age: f32,
    /// Seconds since the last blow it caught, while that still shows.
    pub since_caught: Option<f32>,
}

impl BlockView {
    /// The view of the saved `block` with the sword `raised` this far.
    pub fn from_block(block: &Block, raised: f32) -> Self {
        Self {
            raised,
            age: micros_to_secs(block.age),
            since_caught: rr_core::block::since_caught(block).map(micros_to_secs),
        }
    }

    /// The view `overstep` seconds after the last fixed step, so the
    /// shake of a caught blow runs on smoothly between fixed steps
    /// (`Time<Fixed>::overstep`).
    #[must_use]
    pub fn later(self, overstep: f32) -> Self {
        Self {
            since_caught: self.since_caught.map(|t| t + overstep),
            ..self
        }
    }
}

/// The lift after `dt` seconds, rising towards 1 over [`BLOCK_RAISE`]
/// while the block is `up` and falling towards 0 over [`BLOCK_LOWER`]
/// while it is down.
pub fn block_lift(lift: f32, up: bool, dt: f32) -> f32 {
    if up {
        (lift + dt / BLOCK_RAISE).min(1.0)
    } else {
        (lift - dt / BLOCK_LOWER).max(0.0)
    }
}

/// The sword's key `from` lifted into the block by `raised`: the first
/// half of the lift eases it up to [`BLOCK_UP`], the second over to
/// [`BLOCK_KEY`].
pub fn raised_key(from: Key, raised: f32) -> Key {
    let r = raised.clamp(0.0, 1.0);
    if r < 0.5 {
        mix(from, BLOCK_UP, ease(r, 0.5))
    } else {
        mix(BLOCK_UP, BLOCK_KEY, ease(r - 0.5, 0.5))
    }
}

/// The jolt of a blow caught `since` seconds ago, in metres: a fast
/// shake that dies away; none before a catch.
pub fn jolt(since: Option<f32>) -> f32 {
    since.map_or(0.0, |t| {
        JOLT * (-t / JOLT_FADE).exp() * (TAU * JOLT_HZ * t).sin()
    })
}

/// The sword's key `from` with the block: lifted, jolted by a caught blow
/// and trembling with the block's age at `secs`, all in proportion to the
/// lift. A lowered block leaves `from` as it is.
pub fn held_up(from: Key, view: &BlockView, secs: f32) -> Key {
    if view.raised <= 0.0 {
        return from;
    }
    let share = ease(view.raised, 1.0);
    let push = jolt(view.since_caught) * share;
    let tired = (view.age / FULL_TREMBLE).clamp(0.0, 1.0) * share;
    let mut key = raised_key(from, view.raised);
    key.pos += JOLT_DIR * push + tremor(secs) * tired;
    key.tilt += JOLT_TILT * push;
    key
}

// The cuts out of a block are shared with the arm tests in `hands`.
#[cfg(test)]
pub(super) mod tests;
