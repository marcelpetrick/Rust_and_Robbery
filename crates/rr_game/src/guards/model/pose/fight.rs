// SPDX-License-Identifier: GPL-3.0-or-later
//! What the guard model reads of the fight, in one place: the weapon of a
//! look and the phase of a guard's blow.
//!
//! The fight rules give each look a weapon (a sword, a practice sword, a
//! club or none), keep a guard's fight phase and its timer on his brain,
//! and keep the time since his last parry beside his walk. The types here
//! stand for those until they join: [`Weapon`] and [`FightPhase`] have
//! the same rows, and [`weapon_of`] and [`fight_now`] are the only two
//! functions that read them. Joining changes this file and the one test
//! helper that sets a phase.

use super::super::Look;
use bevy::prelude::*;

/// What a guard carries to fight with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Weapon {
    /// Nothing: servants and sleepers.
    #[default]
    None,
    /// An iron sword in a scabbard on the left hip.
    Sword,
    /// Gerald's wooden practice sword, in a leather frog on the left hip.
    PracticeSword,
    /// An oak cudgel hanging from a thong on the right hip.
    Club,
}

/// The phases of a guard's fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FightPhase {
    /// Walking up to the player, weapon ready.
    Approach,
    /// Waiting his turn just out of reach, weapon ready.
    StandOff,
    /// Drawing the weapon back for a blow.
    WindUp,
    /// The blow itself, ending at the contact.
    Strike,
    /// Coming back from the blow.
    Recovery,
    /// Knocked back by a blow of the player.
    Stagger,
}

/// Seconds a parry pose lasts.
pub const PARRY_TIME: f32 = 0.35;

/// The fight as the model sees it, until the fight rules keep it on the
/// guard: only tests set it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct FightStandIn {
    /// The phase of his fight and how far through it he is, 0 to 1.
    pub phase: Option<(FightPhase, f32)>,
    /// Seconds since his last parry, if he has parried.
    pub since_parry: Option<f32>,
}

/// The weapon a guard of `look` carries: a sword for the tiers that wear
/// one, a club for the others.
pub fn weapon_of(look: &Look) -> Weapon {
    if look.tier.sword() {
        Weapon::Sword
    } else {
        Weapon::Club
    }
}

/// The phase of a guard's fight with its progress, and the share of a
/// parry pose left (see [`parry_left`]).
pub fn fight_now(fight: Option<&FightStandIn>) -> (Option<(FightPhase, f32)>, f32) {
    let f = fight.copied().unwrap_or_default();
    (f.phase, f.since_parry.map_or(0.0, parry_left))
}

/// The share of a parry pose left `since` seconds after the parry: 1 at
/// once, 0 after [`PARRY_TIME`].
pub fn parry_left(since: f32) -> f32 {
    (1.0 - since / PARRY_TIME).clamp(0.0, 1.0)
}
