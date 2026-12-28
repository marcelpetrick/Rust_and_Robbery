// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's block with the sword and the stamina of sword fighting
//! (combat design 4.5 and 7), as pure rules.
//!
//! The block itself is the saved [`Block`] (D20). The game feeds in what
//! the hands do each step and applies the results: [`step_block`] raises
//! and lowers it, [`tick_stamina`] drains or regains stamina,
//! [`judge_contact`] and [`take_contact`] meet a guard's blow, and
//! [`try_sword_blow`] pays for a cut. Times are whole microseconds, as the
//! guard's phases are, so a block's age compares with the time since his
//! strike began (study S4).

use crate::ai::fight::micros_to_secs;
use crate::ai::{Block, Micros};
use crate::health::Health;
use crate::inventory::Equip;
use crate::math::V3;

/// Stamina one sword blow costs (design 4.5).
pub const SWORD_BLOW_COST: f32 = 0.15;
/// Least stamina with which a block rises; below it at contact a raised
/// block breaks.
pub const BLOCK_MIN: f32 = 0.25;
/// Stamina one blocked blow costs.
pub const BLOCK_COST: f32 = 0.25;
/// Stamina a raised block costs per second.
pub const BLOCK_DRAIN: f32 = 0.05;
/// Time after a blocked or broken blow in which stamina does not come back.
pub const BLOCK_NO_REGEN: Micros = 1_500_000;
/// Half the arc in front of the view in which a block stops a blow, in
/// degrees.
pub const BLOCK_HALF_ARC_DEG: f32 = 60.0;
/// Share of a blow's damage that passes a broken block.
pub const BROKEN_SHARE: f32 = 0.5;
/// Walking speed while the block is up, times the normal speed.
pub const BLOCK_WALK: f32 = 0.5;

/// Line when a block is pressed with too little stamina.
pub const ARM_SAYS_NO: &str = "Your arm says no.";
/// Line when a sword blow is pressed with too little stamina.
pub const ARM_COMPLAINS: &str = "Your arm files a complaint.";
/// Line when the block button is pressed with the blackjack in hand.
pub const NO_PARRY: &str = "A blackjack parries nothing. It knows its place.";

/// What the `Cancel` button does with what is in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelUse {
    /// The sword: raise the block.
    Block,
    /// The bow: ease the draw.
    EaseBow,
    /// The blackjack: nothing, with a line ([`NO_PARRY`]).
    NoParry,
    /// Empty hands: nothing.
    Nothing,
}

/// What the `Cancel` button does with `equip` in hand.
pub fn cancel_use(equip: Option<Equip>) -> CancelUse {
    match equip {
        Some(Equip::Sword) => CancelUse::Block,
        Some(Equip::Bow) => CancelUse::EaseBow,
        Some(Equip::Blackjack) => CancelUse::NoParry,
        None => CancelUse::Nothing,
    }
}

/// The block button in one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    /// Not down.
    #[default]
    Up,
    /// It went down in this step.
    Pressed,
    /// Down since an earlier step.
    Held,
}

impl Button {
    /// The button is down, pressed in this step or before.
    pub fn down(self) -> bool {
        self != Self::Up
    }
}

/// What the hands do in one step, for [`step_block`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BlockInput {
    /// The block button.
    pub button: Button,
    /// The sword is in hand.
    pub sword: bool,
    /// A sword blow of the player is under way.
    pub blow: bool,
    /// Stamina now.
    pub stamina: f32,
    /// How long before the end of the step the block could first rise:
    /// since the press, or since the player's blow ended, whichever is
    /// later. The game's time stamps of the press give it (study S4); it is
    /// cut to the step.
    pub ready_for: Micros,
}

/// The block after one step, and whether a press was refused for want of
/// stamina (show [`ARM_SAYS_NO`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockStep {
    /// The block at the end of the step.
    pub block: Block,
    /// A press found too little stamina to raise the block.
    pub refused: bool,
}

/// The block after a step of `dt`. It is up while the button is held
/// with the sword in hand; it rises only with [`BLOCK_MIN`] stamina or
/// more, not while a sword blow of the player is under way (it rises when
/// the blow ends), and not after it broke until the button is pressed
/// again: a fresh press or a release lifts that latch. The time without
/// regeneration runs down.
pub fn step_block(block: Block, input: &BlockInput, dt: Micros) -> BlockStep {
    let mut next = Block {
        broken: block.broken && input.button == Button::Held,
        no_regen: block.no_regen.saturating_sub(dt),
        ..block
    };
    let mut refused = false;
    if !(input.button.down() && input.sword) {
        next.raised = false;
        next.age = 0;
    } else if block.raised {
        next.age = block.age.saturating_add(dt);
    } else if next.broken || input.blow {
        // Down: the latch holds, or it rises when the blow ends.
    } else if input.stamina >= BLOCK_MIN {
        next.raised = true;
        next.age = input.ready_for.min(dt);
    } else {
        refused = input.button == Button::Pressed;
    }
    BlockStep {
        block: next,
        refused,
    }
}

/// Drains or regains stamina over a step of `dt` after [`step_block`]: a
/// raised block costs [`BLOCK_DRAIN`] per second; stamina comes back only
/// with the block down, no sword blow under way and the time without
/// regeneration run out.
pub fn tick_stamina(health: &mut Health, block: &Block, blow: bool, dt: Micros) {
    let secs = micros_to_secs(dt);
    if block.raised {
        health.stamina = (health.stamina - BLOCK_DRAIN * secs).max(0.0);
    } else if block.no_regen == 0 && !blow {
        health.regen_stamina(secs);
    }
}

/// Whether a guard in direction `to_guard` from the player stands within
/// [`BLOCK_HALF_ARC_DEG`] of the view `view`, on the ground. The edge
/// counts.
pub fn in_block_arc(view: V3, to_guard: V3) -> bool {
    let ahead = view.horizontal().normalize();
    let to = to_guard.horizontal().normalize();
    ahead.dot(to) >= BLOCK_HALF_ARC_DEG.to_radians().cos()
}

/// How a guard's blow meets the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guarded {
    /// No block in the way: the whole blow lands.
    Hit,
    /// The block stops it.
    Blocked,
    /// The block breaks: half the blow passes.
    Broken,
}

/// How a guard's blow meets the player at contact, `strike` after his
/// strike began. A block counts when it is up, was raised before the
/// strike began (at the exact start it is late, study S4) and the guard
/// stands in the arc (`from_front`, see [`in_block_arc`]). With less than
/// [`BLOCK_MIN`] stamina it breaks.
pub fn judge_contact(block: &Block, strike: Micros, from_front: bool, stamina: f32) -> Guarded {
    if !(block.raised && from_front && block.age > strike) {
        Guarded::Hit
    } else if stamina >= BLOCK_MIN {
        Guarded::Blocked
    } else {
        Guarded::Broken
    }
}

/// Applies a blow judged by [`judge_contact`] to the block and the
/// stamina, and returns the damage of `damage` that reaches the player.
/// A blocked blow costs [`BLOCK_COST`]; a broken block empties stamina,
/// goes down and stays down until pressed again; both stop regeneration for
/// [`BLOCK_NO_REGEN`].
pub fn take_contact(guarded: Guarded, block: &mut Block, health: &mut Health, damage: f32) -> f32 {
    match guarded {
        Guarded::Hit => damage,
        Guarded::Blocked => {
            health.stamina = (health.stamina - BLOCK_COST).max(0.0);
            block.no_regen = BLOCK_NO_REGEN;
            0.0
        }
        Guarded::Broken => {
            health.stamina = 0.0;
            *block = Block {
                raised: false,
                age: 0,
                broken: true,
                no_regen: BLOCK_NO_REGEN,
            };
            damage * BROKEN_SHARE
        }
    }
}

/// Whether a sword blow may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlowStart {
    /// It starts; its stamina is paid.
    Go,
    /// Not while the block is up.
    Blocking,
    /// Too little stamina (show [`ARM_COMPLAINS`]).
    Tired,
}

/// Starts a sword blow if it may and pays [`SWORD_BLOW_COST`] for it.
pub fn try_sword_blow(health: &mut Health, block: &Block) -> BlowStart {
    if block.raised {
        BlowStart::Blocking
    } else if health.stamina < SWORD_BLOW_COST {
        BlowStart::Tired
    } else {
        health.stamina = (health.stamina - SWORD_BLOW_COST).max(0.0);
        BlowStart::Go
    }
}

/// Walking speed with this block, times the normal speed.
pub fn walk_factor(block: &Block) -> f32 {
    if block.raised { BLOCK_WALK } else { 1.0 }
}

/// Time since the last blocked or broken blow, while its time without
/// regeneration runs; none after that. The first-person sword shakes by it.
pub fn since_caught(block: &Block) -> Option<Micros> {
    (block.no_regen > 0).then(|| BLOCK_NO_REGEN.saturating_sub(block.no_regen))
}

#[cfg(test)]
mod tests;
