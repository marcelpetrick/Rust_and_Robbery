// SPDX-License-Identifier: GPL-3.0-or-later
//! What the guard model reads of the fight, in one place: the weapon of a
//! look and the phase of a guard's blow.
//!
//! The fight rules (`rr_core::ai::fight`) give each look a weapon (a
//! sword, a practice sword, a club or none), keep a guard's fight phase and
//! its timer on his brain, and keep the time since his last parry beside
//! his walk (`GuardWalk::parry`). [`weapon_of`] and [`fight_now`] are the
//! only two functions of the model that read them.

use super::super::Look;
pub use rr_core::ai::fight::{Fight, FightPhase, Weapon};

/// Seconds a parry pose lasts.
pub const PARRY_TIME: f32 = 0.35;

/// The weapon a guard of `look` carries: the one his look names.
pub fn weapon_of(look: &Look) -> Weapon {
    look.weapon
}

/// The phase of a guard's `fight` with its progress, and the share of a
/// parry pose left `since_parry` seconds after his last parry (see
/// [`parry_left`]).
pub fn fight_now(
    fight: Option<&Fight>,
    since_parry: Option<f32>,
) -> (Option<(FightPhase, f32)>, f32) {
    (
        fight.map(|f| (f.phase, f.progress())),
        since_parry.map_or(0.0, parry_left),
    )
}

/// The share of a parry pose left `since` seconds after the parry: 1 at
/// once, 0 after [`PARRY_TIME`].
pub fn parry_left(since: f32) -> f32 {
    (1.0 - since / PARRY_TIME).clamp(0.0, 1.0)
}
