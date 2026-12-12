// SPDX-License-Identifier: GPL-3.0-or-later
//! Peg legs (WISH-030): which guards of a mission walk on a wooden leg,
//! on which side, and how much slower they are for it.
//!
//! Each guard's dice follow a base seed mixed with the guard's name, and
//! nothing else, so a reloaded mission has the same peg legs. The game uses
//! one base seed for every mission: two guards with the same name always
//! roll the same. About one guard in [`PEG_LEG_ODDS`] gets one; if no guard
//! who walks a route rolls one, the first of them gets one anyway, so every
//! mission with a patrol has a limping guard to hear coming.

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

/// The peg legs of a mission's guards, given as `(name, walks)` pairs in
/// list order, where `walks` is true for a guard with a route to walk.
/// Each guard rolls with `base_seed` mixed with its name ([`name_seed`]).
/// When no walking guard rolls one, the first walking guard gets one; when
/// nobody walks and nobody rolls one, the first guard gets it. Either way
/// the side is the one that guard's seed would have given.
pub fn peg_legs(guards: &[(&str, bool)], base_seed: u64) -> Vec<Option<PegSide>> {
    let seed = |i: usize| base_seed ^ name_seed(guards[i].0);
    let mut legs: Vec<Option<PegSide>> = (0..guards.len()).map(|i| roll_peg_leg(seed(i))).collect();
    let walks = |i: &usize| guards[*i].1;
    if !(0..guards.len()).filter(walks).any(|i| legs[i].is_some()) {
        let nobody = legs.iter().all(Option::is_none);
        let first = (0..guards.len())
            .find(walks)
            .or_else(|| nobody.then_some(0));
        if let Some(i) = first.filter(|i| *i < guards.len()) {
            legs[i] = Some(side_of(SplitMix64::new(seed(i)).next_u64()));
        }
    }
    legs
}

#[cfg(test)]
mod tests;
