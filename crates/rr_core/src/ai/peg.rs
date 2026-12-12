// SPDX-License-Identifier: GPL-3.0-or-later
//! Peg legs (WISH-030): which guards of a mission walk on a wooden leg,
//! on which side, and how much slower they are for it.
//!
//! The choice depends only on the level's guard list (each guard's name)
//! and a fixed seed, so a reloaded mission has the same peg legs and two
//! missions do not repeat each other. About one guard in [`PEG_LEG_ODDS`]
//! gets one; if the dice give none, the first guard who walks a route gets
//! one anyway, so every mission has a limping guard to hear coming.

use crate::campaign::layout::GuardDef;
use crate::rng::SplitMix64;

/// One guard in this many has a peg leg (on average).
pub const PEG_LEG_ODDS: u64 = 4;
/// Walking and running speed of a peg-legged guard, as a share of the
/// normal speed: about 15 % slower.
pub const PEG_LEG_PACE: f32 = 0.85;

/// Which leg is made of wood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PegSide {
    /// The guard's left leg.
    Left,
    /// The guard's right leg.
    Right,
}

/// Speed of a guard who wanted to move at `speed`.
pub fn peg_leg_pace(speed: f32, peg: Option<PegSide>) -> f32 {
    match peg {
        Some(_) => speed * PEG_LEG_PACE,
        None => speed,
    }
}

/// What the dice say for the guard with this seed: a peg leg (and its
/// side) about one time in [`PEG_LEG_ODDS`].
pub fn roll_peg_leg(seed: u64) -> Option<PegSide> {
    let roll = SplitMix64::new(seed).next_u64();
    if !roll.is_multiple_of(PEG_LEG_ODDS) {
        return None;
    }
    Some(side_of(roll))
}

/// The side a raw roll gives: one bit of its upper half.
fn side_of(roll: u64) -> PegSide {
    if (roll >> 32) & 1 == 1 {
        PegSide::Left
    } else {
        PegSide::Right
    }
}

/// A number from a name (64-bit FNV-1a over its UTF-8 bytes): the same
/// name always gives the same number.
pub fn name_seed(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
    })
}

/// The peg legs of a mission's guards, in list order. Each guard rolls
/// with `base_seed` mixed with its name ([`name_seed`]). When nobody rolls
/// one, the first guard whose route has more than one point (or else the
/// first guard) gets one, on the side its seed would have given.
pub fn peg_legs(guards: &[GuardDef], base_seed: u64) -> Vec<Option<PegSide>> {
    let seed = |i: usize| base_seed ^ name_seed(guards[i].name);
    let mut legs: Vec<Option<PegSide>> = (0..guards.len()).map(|i| roll_peg_leg(seed(i))).collect();
    if legs.iter().all(Option::is_none) {
        let walker = guards.iter().position(|g| g.route.len() > 1);
        if let Some(i) = walker.or_else(|| (!guards.is_empty()).then_some(0)) {
            legs[i] = Some(side_of(SplitMix64::new(seed(i)).next_u64()));
        }
    }
    legs
}

#[cfg(test)]
mod tests;
