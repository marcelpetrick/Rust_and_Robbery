// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's block on the fixed clock (combat design 7, study S4, D20).
//!
//! The guards' step writes a [`GuardBlow`] at each contact on the player in
//! play. [`meet_blows`] runs after it and before the damage is applied: it
//! takes the stamped presses and releases of `Cancel`
//! ([`BlockButton`]), the contacts and the starts and ends of the player's
//! sword blows in the step as moments, and runs
//! [`rr_core::block::run_step`] once, so each blow meets the block as it
//! stands at its own moment. A blow that meets the block clangs and makes
//! a clash other guards hear (D8, D12); the damage that passes goes on as
//! [`DamagePlayer`], with a [`GuardEvent::Hit`] for its thud.
//!
//! The sword cuts of the step are decided here too, before `melee` moves
//! them (it runs after the damage, study S4): a press of attack starts a
//! cut where `melee` would start one ([`sword_cuts`]), judged against the
//! block as it stood at the start of the step. So a block raised in the
//! same step gives way to the cut, and a block held up from an earlier
//! step refuses it. A cut pays [`rr_core::block::SWORD_BLOW_COST`] (design
//! 4.5); a paid press goes to [`SwordGate`], and `melee` starts a sword
//! blow on no other.

use crate::bridge::v3;
use crate::equipment::{AttackButton, BlockButton, Edge, Hands, SWING_TIME, SwordGate};
use crate::guards::GuardEvent;
use crate::interact::{Notify, PlayerInventory, view_forward};
use crate::player::{Phase, PlayerState};
use crate::sfx::{Sfx, steel_clang};
use crate::stealth::Noise;
use crate::viewmodel::blow::Blow;
use crate::vitals::{DamagePlayer, PlayerBlock, PlayerHealth};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rr_core::ai::Micros;
use rr_core::ai::fight::{STRIKE, micros_to_secs, secs_to_micros};
use rr_core::block::{
    ARM_COMPLAINS, ARM_SAYS_NO, BlowStart, Cut, Guarded, Incoming, Moment, StepStart, in_block_arc,
    run_step, try_sword_blow,
};
use rr_core::health::DamageCause;
use rr_core::inventory::Equip;
use rr_core::stealth::{NoiseEvent, NoiseKind};
use std::time::Duration;

/// A guard's blow that reached its contact on the player in play.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct GuardBlow {
    /// The guard.
    pub guard: Entity,
    /// Microseconds from the start of the fixed step.
    pub at: Micros,
    /// Where his feet stand.
    pub feet: Vec3,
    /// The damage of the whole blow.
    pub damage: f32,
    /// What hurts.
    pub cause: DamageCause,
}

/// The player's sword at the start of a step, for [`sword_cuts`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sword {
    /// The sword is in hand and the game in play, so cuts may start.
    pub ready: bool,
    /// The sword blow under way.
    pub blow: Option<Blow>,
    /// Seconds until the gate between blows opens ([`SWING_TIME`]).
    pub swing: f32,
    /// The attack button is down, as the last step left it.
    pub held: bool,
}

/// The sword cuts of one step.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cuts {
    /// The start and the end of each blow in the step, in time order.
    pub moments: Vec<Moment>,
    /// The game times of the presses whose cut was paid.
    pub paid: Vec<Duration>,
}

/// The starts and ends of the player's sword blows in a step of `step`
/// microseconds, as `melee` runs them, with the attack `edges` of the step
/// (each at its moment, in time order): a blow moves on piece by piece
/// between the edges and ends when it is back at rest; a press starts a new
/// one where the gate between blows is open, if `pay` lets it (it pays for
/// the cut). Each press `pay` paid for is listed. Without the sword ready
/// nothing starts and a blow under way is dropped, as `melee` drops it.
pub fn sword_cuts(
    sword: Sword,
    edges: &[(Micros, Edge)],
    step: Micros,
    mut pay: impl FnMut() -> bool,
) -> Cuts {
    let mut cuts = Cuts::default();
    let mut blow = sword.blow.filter(|_| sword.ready);
    let (mut swing, mut held, mut from) = (sword.swing, sword.held, 0);
    for i in 0..=edges.len() {
        let edge = edges.get(i);
        let to = edge.map_or(step, |e| e.0.min(step)).max(from);
        let secs = micros_to_secs(to - from);
        swing = (swing - secs).max(0.0);
        if let Some(mut b) = blow {
            b.advance(secs, held);
            blow = (!b.done()).then_some(b);
            if blow.is_none() {
                let over = secs_to_micros(b.t - b.stroke.length());
                cuts.moments.push(Moment {
                    at: to.saturating_sub(over).max(from),
                    cut: Cut::BlowEnds,
                });
            }
        }
        from = to;
        let Some(&(_, e)) = edge else { break };
        held = e.down;
        if !(e.down && sword.ready && swing <= 0.0) {
            continue;
        }
        if pay() {
            swing = SWING_TIME;
            blow = Blow::start(Equip::Sword, true);
            cuts.paid.push(e.at);
            cuts.moments.push(Moment {
                at: to,
                cut: Cut::BlowStarts,
            });
        }
    }
    cuts
}

/// What the block's step reads of the hands besides the block and the
/// stamina. Each is optional, so an app without equipment meets every
/// blow as a hit.
#[derive(SystemParam)]
#[allow(missing_debug_implementations)] // Borrowed world access.
pub struct HandsNow<'w> {
    inventory: Option<Res<'w, PlayerInventory>>,
    hands: Option<Res<'w, Hands>>,
    attack: Option<Res<'w, AttackButton>>,
    button: Option<ResMut<'w, BlockButton>>,
    gate: Option<ResMut<'w, SwordGate>>,
}

/// What the block's step tells the rest of the game.
#[derive(SystemParam)]
#[allow(missing_debug_implementations)] // Borrowed world access.
pub struct BlockNews<'w> {
    damage: MessageWriter<'w, DamagePlayer>,
    events: MessageWriter<'w, GuardEvent>,
    sfx: MessageWriter<'w, Sfx>,
    noises: MessageWriter<'w, Noise>,
    notify: MessageWriter<'w, Notify>,
}

/// Runs the block and the stamina through one fixed step (see the module
/// documentation). With the bow in hand the bow keeps the stamina
/// (`crate::equipment::use_bow`); the block's timers still run.
#[allow(clippy::needless_pass_by_value)] // A system's parameters are its inputs.
pub fn meet_blows(
    time: Res<Time>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    mut blows: MessageReader<GuardBlow>,
    mut hands: HandsNow,
    mut block: ResMut<PlayerBlock>,
    mut health: ResMut<PlayerHealth>,
    mut news: BlockNews,
) {
    let step = secs_to_micros(time.delta_secs());
    let end = time.elapsed();
    let begin = end.saturating_sub(time.delta());
    let moment = |t: Duration| secs_to_micros(t.saturating_sub(begin).as_secs_f32()).min(step);
    let me = state.position();
    let view = v3(view_forward(state.yaw, state.pitch));
    let blows: Vec<GuardBlow> = blows.read().copied().collect();
    // The contacts come first, so a met blow's place is its blow's.
    let mut moments: Vec<Moment> = blows
        .iter()
        .map(|b| Moment {
            at: b.at,
            cut: Cut::Contact(Incoming {
                strike: STRIKE,
                from_front: in_block_arc(view, v3(b.feet - me)),
                damage: b.damage,
            }),
        })
        .collect();
    let mut down = false;
    if let Some(button) = hands.button.as_mut() {
        down = button.held;
        while let Some(e) = button.edges.front().copied().filter(|e| e.at <= end) {
            button.edges.pop_front();
            button.held = e.down;
            let cut = if e.down { Cut::Press } else { Cut::Release };
            moments.push(Moment {
                at: moment(e.at),
                cut,
            });
        }
    }
    let selected = hands.inventory.as_ref().and_then(|i| i.0.selected);
    let in_hand = selected == Some(Equip::Sword);
    let sword = Sword {
        ready: in_hand && phase.is_playing(),
        blow: hands
            .hands
            .as_ref()
            .and_then(|h| h.blow)
            .filter(|b| b.stroke.weapon() == Equip::Sword),
        swing: hands.hands.as_ref().map_or(0.0, |h| h.swing),
        held: hands.attack.as_ref().is_some_and(|a| a.held),
    };
    let edges: Vec<(Micros, Edge)> = hands.attack.as_ref().map_or_else(Vec::new, |a| {
        a.edges
            .iter()
            .filter(|e| e.at <= end)
            .map(|e| (moment(e.at), *e))
            .collect()
    });
    // A cut is judged against the block as it stood at the step's start.
    let before = block.0;
    let mut tired = false;
    let cuts = sword_cuts(sword, &edges, step, || {
        match try_sword_blow(&mut health.0, &before) {
            BlowStart::Go => true,
            BlowStart::Tired => {
                tired = true;
                false
            }
            BlowStart::Blocking => false,
        }
    });
    if tired {
        news.notify.write(Notify(ARM_COMPLAINS.to_string()));
    }
    if let Some(gate) = hands.gate.as_mut() {
        gate.paid = cuts.paid;
    }
    moments.extend(cuts.moments);
    let start = StepStart {
        down,
        sword: in_hand,
        blow: sword.ready && sword.blow.is_some(),
    };
    let mut kept = health.0.clone();
    let done = run_step(&mut block.0, &mut kept, start, &moments, step);
    if selected != Some(Equip::Bow) {
        health.0.stamina = kept.stamina;
    }
    if done.refused {
        news.notify.write(Notify(ARM_SAYS_NO.to_string()));
    }
    for met in done.met {
        let blow = blows[met.moment];
        if met.guarded != Guarded::Hit {
            let clang = steel_clang(blow.feet, me);
            let at = clang.at.unwrap_or(me);
            news.noises
                .write(Noise(NoiseEvent::new(NoiseKind::Clash, v3(at))));
            news.sfx.write(clang);
        }
        if met.damage > 0.0 {
            news.events.write(GuardEvent::Hit(blow.guard));
            news.damage.write(DamagePlayer {
                amount: met.damage,
                cause: blow.cause,
            });
        }
    }
}

#[cfg(test)]
mod tests;
