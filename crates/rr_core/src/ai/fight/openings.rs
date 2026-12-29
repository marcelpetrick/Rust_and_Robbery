// SPDX-License-Identifier: GPL-3.0-or-later
//! Openings (combat design 6.3): when a guard parries a melee blow, and
//! what a wound does to his fight.
//!
//! From the front, within [`STRIKE_HALF_ARC_DEG`](super::STRIKE_HALF_ARC_DEG)
//! of his facing, he parries a melee blow in his approach, his stand-off
//! and his wind-up; he is open in his strike, his recovery and a stagger.
//! From the side and from behind he is open in every phase. After a melee
//! wound he parries every melee blow, from any side, until the strike of
//! the next blow he begins ([`Lock`], one wound per blow). A wound in the
//! approach or the stand-off makes him flinch and starts a new pause, one in
//! the wind-up or the strike staggers him at the contact of that blow, and
//! one in the recovery staggers him at once; no wound stops a wind-up or a
//! strike. Arrows are never parried and start no lock. A melee blow is
//! judged at its own moment of the step ([`cut`], study S4), so the outcome
//! does not depend on the frame rate.

use serde::{Deserialize, Serialize};

use super::{Fight, FightPhase, Micros, advance, draw_pause, in_arc};
use crate::ai::{Guard, HitOutcome, Sight, SwordBlow, Tier, hit_by_sword};
use crate::math::V3;
use crate::rng::SplitMix64;

/// Length of a flinch after a wound in the approach or the stand-off: he
/// stands rooted, and the pause of his stand-off starts after it.
pub const FLINCH: Micros = 250_000;
/// How far a stagger throws a guard back over its length, in metres
/// (design 6.2).
pub const STAGGER_SLIDE: f32 = 0.5;

/// One wound per blow (design 6.3): which strike of his ends the parry
/// that a melee wound starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lock {
    /// No melee wound since his last strike began: he is open where his
    /// phase is open.
    #[default]
    Open,
    /// He parries every melee blow until his next strike begins.
    NextStrike,
    /// Wounded in a wind-up: the strike of that blow does not count, so he
    /// parries until the strike of the blow after it.
    StrikeAfterNext,
}

impl Lock {
    /// The lock once one of his strikes begins.
    #[must_use]
    pub fn after_strike(self) -> Self {
        match self {
            Self::StrikeAfterNext => Self::NextStrike,
            Self::NextStrike | Self::Open => Self::Open,
        }
    }
}

/// What his wounds do to his fight, saved with it (study S3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hurt {
    /// Time left of a flinch.
    pub flinch: Micros,
    /// A stagger comes at the contact of the blow under way.
    pub stagger_owed: bool,
    /// One wound per blow.
    pub lock: Lock,
}

/// Whether a guard in `fight` parries a melee blow; `front`: it comes
/// from within ±60° of his facing.
pub fn parries(fight: &Fight, front: bool) -> bool {
    let ready = matches!(
        fight.phase,
        FightPhase::Approach | FightPhase::StandOff | FightPhase::WindUp
    );
    fight.hurt.lock != Lock::Open || (front && ready)
}

/// Whether a melee blow from `from` meets a guard who parries it.
pub(crate) fn parried(g: &Guard, from: V3) -> bool {
    g.fight.is_some_and(|f| parries(&f, in_arc(g, from)))
}

/// What a wound does to `fight` at the moment it lands. A `melee` wound
/// also starts the lock; `rng` draws the new pause of a stand-off.
pub fn wound(fight: &mut Fight, melee: bool, rng: &mut SplitMix64) {
    let phase = fight.phase;
    match phase {
        FightPhase::Approach => fight.hurt.flinch = FLINCH,
        FightPhase::StandOff => {
            fight.hurt.flinch = FLINCH;
            fight.elapsed = 0;
            fight.pause = draw_pause(rng);
        }
        FightPhase::WindUp | FightPhase::Strike => fight.hurt.stagger_owed = true,
        FightPhase::Recovery => *fight = fight.next(FightPhase::Stagger),
        FightPhase::Stagger => {}
    }
    if melee {
        fight.hurt.lock = if phase == FightPhase::WindUp {
            Lock::StrikeAfterNext
        } else {
            Lock::NextStrike
        };
    }
}

/// When in a fixed step a melee blow meets a guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutMoment {
    /// His fight at the start of the step; none when it had not begun.
    pub start: Option<Fight>,
    /// The moment of the step at which he took an attack token and began a
    /// wind-up, if he did ([`super::Arms::grant`]).
    pub grant: Option<Micros>,
    /// The moment of the contact, from the start of the step.
    pub at: Micros,
    /// The length of the step.
    pub step: Micros,
}

/// His fight `at` into a step that began in `start`, as the boundaries of
/// his blow run, with the wind-up he began at `grant` of the step when that
/// lies at or before `at` (at the same moment his step comes first); `rng`
/// is not drawn from.
pub fn project(start: &Fight, rng: &SplitMix64, grant: Option<Micros>, at: Micros) -> Fight {
    let mut fight = *start;
    let grant = grant.filter(|g| *g <= at);
    advance(&mut fight, &mut rng.clone(), grant, at, false);
    fight
}

/// A sword `blow` from `from` meets the guard at `moment` of a step whose
/// end his brain already holds (see [`hit_by_sword`] for the rest). It is
/// judged on his fight as it stood at that moment ([`project`]), and a
/// wound changes his fight from that moment on, so the outcome is the same
/// whatever the frame rate (study S4). Without a fight at the start of the
/// step (none, or one begun in the step) the cut is judged on the guard as
/// he stands. His contact inside the same step has already been judged:
/// within one step the guard's blow comes first. A guard given a token in
/// the step ([`CutMoment::grant`]) is in the wind-up it began from that
/// moment on; a wound before it makes him flinch in his stand-off, and the
/// rest of the step runs without the grant. A parry leaves his fight as it
/// is; a guard who left his fight later in the step keeps none.
pub fn cut(
    guard: &mut Guard,
    blow: SwordBlow,
    tier: Tier,
    from: V3,
    sight: Sight,
    moment: CutMoment,
) -> HitOutcome {
    let now = guard.fight;
    let start = moment.start.filter(|_| !guard.state.is_incapacitated());
    let Some(start) = start else {
        return hit_by_sword(guard, blow, tier, from, sight);
    };
    let at = moment.at.min(moment.step);
    guard.fight = Some(project(&start, &guard.rng, moment.grant, at));
    let outcome = hit_by_sword(guard, blow, tier, from, sight);
    guard.fight = match (outcome, guard.fight, now) {
        (HitOutcome::Parried, ..) => now,
        (_, Some(mut hurt), Some(end)) => {
            advance(&mut hurt, &mut guard.rng, None, moment.step - at, false);
            hurt.unseen = end.unseen;
            if hurt.phase == end.phase {
                hurt.out_of_reach = end.out_of_reach;
            }
            Some(hurt)
        }
        _ => None,
    };
    outcome
}

#[cfg(test)]
mod tests;
