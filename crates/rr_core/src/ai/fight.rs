// SPDX-License-Identifier: GPL-3.0-or-later
//! A guard's blow (combat design, sections 6.2 and 6.3): approach,
//! stand-off, wind-up, strike, recovery and stagger, with set times.
//!
//! The fight of one guard is a [`Fight`] on [`super::Guard`], saved with
//! him. It counts game time in whole microseconds ([`Micros`]), so a phase
//! ends at the same moment of game time whatever the length of the step
//! (study S3): a step that crosses a boundary carries the rest of its time
//! into the next phase, and each boundary is reported with its time inside
//! the step ([`FightCues`]). One attack token serves all guards together:
//! a guard begins a wind-up only in the step in which [`share_tokens`] gives
//! it to him, and holds it until his strike ends.

use serde::{Deserialize, Serialize};

use super::{Guard, GuardId, GuardOutput, Perception, flat_distance, pursue};
use crate::body::GUARD_BLOW;
use crate::health::DamageCause;
use crate::math::V3;
use crate::rng::SplitMix64;

/// Game time in whole microseconds.
pub type Micros = u32;

/// Microseconds in a second.
pub const MICROS_PER_SECOND: f32 = 1_000_000.0;

/// Length of a wind-up: the weapon goes back, the player can see it coming.
pub const WIND_UP: Micros = 600_000;
/// Length of a strike; the contact comes at its end.
pub const STRIKE: Micros = 150_000;
/// Length of a recovery: rooted, weapon low, open.
pub const RECOVERY: Micros = 800_000;
/// Length of a stagger after a wound (from F3 on).
pub const STAGGER: Micros = 250_000;
/// Shortest pause in the stand-off before a guard is ready.
pub const PAUSE_MIN: Micros = 400_000;
/// Longest pause in the stand-off before a guard is ready.
pub const PAUSE_MAX: Micros = 800_000;
/// Time out of reach after which a guard in the stand-off approaches again.
pub const OUT_OF_REACH_LIMIT: Micros = 1_000_000;
/// A pursuing guard begins a fight this close to the player, on the
/// ground, in metres.
pub const FIGHT_RANGE: f32 = 2.0;
/// A guard leaves the fight for the pursuit when the player is farther
/// than this on the ground, in metres.
pub const FIGHT_LEAVE: f32 = 2.5;
/// Half the arc in front of a guard in which his strike lands, in degrees.
pub const STRIKE_HALF_ARC_DEG: f32 = 60.0;
/// Attack tokens that serve all guards together until F2.
pub const TOKENS: usize = 1;
/// Damage of a guard's sword at contact.
pub const SWORD_DAMAGE: f32 = 50.0;
/// Damage of Gerald's wooden practice sword at contact.
pub const PRACTICE_SWORD_DAMAGE: f32 = 34.0;
/// Damage of a watchman's club at contact.
pub const CLUB_DAMAGE: f32 = 34.0;

/// What a guard fights with. The game reads it from the guard's look and
/// hands it to the brain each step; it is not saved, as the tier is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Weapon {
    /// No weapon: a servant or a sleeper. He never strikes.
    #[default]
    Unarmed,
    /// A sword: sentries and patrols.
    Sword,
    /// A wooden practice sword: Gerald in the yard.
    PracticeSword,
    /// A club: a watchman.
    Club,
}

/// What a blow of one weapon does at contact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponBlow {
    /// Hit points the player loses.
    pub damage: f32,
    /// What hurt him.
    pub cause: DamageCause,
}

impl Weapon {
    /// Every weapon, the unarmed row first.
    pub const ALL: [Self; 4] = [Self::Unarmed, Self::Sword, Self::PracticeSword, Self::Club];

    /// The damage and its cause at contact; none without a weapon.
    pub fn blow(self) -> Option<WeaponBlow> {
        let (damage, cause) = match self {
            Self::Unarmed => return None,
            Self::Sword => (SWORD_DAMAGE, DamageCause::Blade),
            Self::PracticeSword => (PRACTICE_SWORD_DAMAGE, DamageCause::Blunt),
            Self::Club => (CLUB_DAMAGE, DamageCause::Blunt),
        };
        Some(WeaponBlow { damage, cause })
    }

    /// Carries a weapon he strikes with.
    pub fn armed(self) -> bool {
        self != Self::Unarmed
    }
}

/// The phases of a guard's fight (combat design 6.2). A guard in any of
/// them is in a fight state; his awareness stays Pursuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FightPhase {
    /// Walks up to the player, weapon up, until the stand-off.
    Approach,
    /// Holds the stand-off and waits for his pause; ready after it.
    StandOff,
    /// The weapon goes back; he holds the token.
    WindUp,
    /// The swing; the contact comes at its end.
    Strike,
    /// Rooted and open after the contact.
    Recovery,
    /// Thrown back by a wound (from F3 on).
    Stagger,
}

impl FightPhase {
    /// Every phase, in the order of a blow.
    pub const ALL: [Self; 6] = [
        Self::Approach,
        Self::StandOff,
        Self::WindUp,
        Self::Strike,
        Self::Recovery,
        Self::Stagger,
    ];

    /// The set length of the phase; none for the approach and the
    /// stand-off, which end by distance and by the token.
    pub fn duration(self) -> Option<Micros> {
        match self {
            Self::Approach | Self::StandOff => None,
            Self::WindUp => Some(WIND_UP),
            Self::Strike => Some(STRIKE),
            Self::Recovery => Some(RECOVERY),
            Self::Stagger => Some(STAGGER),
        }
    }

    /// Part of a blow under way, which holds the token: the wind-up and the
    /// strike.
    pub fn holds_token(self) -> bool {
        matches!(self, Self::WindUp | Self::Strike)
    }
}

/// One guard's fight, saved with him (study S3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    /// Current phase.
    pub phase: FightPhase,
    /// Time spent in the phase.
    pub elapsed: Micros,
    /// The pause of the current stand-off, drawn from the guard's seeded
    /// generator when it began, from [`PAUSE_MIN`] to [`PAUSE_MAX`].
    pub pause: Micros,
    /// Time in a row the player has been out of his reach in the stand-off.
    pub out_of_reach: Micros,
}

impl Fight {
    /// A fight in `phase` that has just begun, with no pause.
    pub fn new(phase: FightPhase) -> Self {
        Self {
            phase,
            elapsed: 0,
            pause: 0,
            out_of_reach: 0,
        }
    }

    /// How far the phase has run, from 0 to 1: of its set length, and in
    /// the stand-off of its pause. The approach has none and reads 0.
    pub fn progress(&self) -> f32 {
        let length = match self.phase {
            FightPhase::Approach => return 0.0,
            FightPhase::StandOff => self.pause,
            phase => phase.duration().unwrap_or(0),
        };
        if length == 0 {
            return 1.0;
        }
        (micros_to_secs(self.elapsed) / micros_to_secs(length)).min(1.0)
    }

    /// How long he has been ready: the time in the stand-off past his
    /// pause. None in another phase or before the pause has run out.
    pub fn ready_wait(&self) -> Option<Micros> {
        (self.phase == FightPhase::StandOff && self.elapsed >= self.pause)
            .then(|| self.elapsed - self.pause)
    }
}

/// The moments of one step at which a blow reached a boundary, each in
/// microseconds from the start of the step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FightCues {
    /// A wind-up began.
    pub wind_up: Option<Micros>,
    /// A strike began.
    pub strike: Option<Micros>,
    /// A strike reached its contact.
    pub contact: Option<Contact>,
}

/// A contact of a guard's blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contact {
    /// Microseconds from the start of the step.
    pub at: Micros,
    /// The blow met the player: within reach, within
    /// [`STRIKE_HALF_ARC_DEG`] of his facing, with a free line.
    pub hit: bool,
}

/// What the game hands the brain about a guard's arms each step: his
/// weapon, from his look, and the moment of this step at which
/// [`share_tokens`] gave him an attack token, if it did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Arms {
    /// The weapon he carries.
    pub weapon: Weapon,
    /// Microseconds from the start of the step at which he begins a
    /// wind-up with the token he was given in this step.
    pub grant: Option<Micros>,
}

/// A token given in one step: to whom, and the moment of the step at which
/// his wind-up begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    /// The guard who takes the token.
    pub id: GuardId,
    /// Microseconds from the start of the step.
    pub at: Micros,
}

/// One guard as [`share_tokens`] sees him at the start of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contender {
    /// The guard.
    pub id: GuardId,
    /// His fight phase: none when he is not in a fight, or down, or
    /// carried.
    pub phase: Option<FightPhase>,
    /// How long he will have been ready to begin a wind-up by the end of
    /// this step (see [`super::contender`]); none when he is not ready in
    /// it. A wait shorter than the step means he becomes ready inside it.
    pub ready: Option<Micros>,
    /// For a guard whose strike reaches its contact in this step: how far
    /// into the step, which is when his token frees.
    pub done: Option<Micros>,
}

/// The player's block (combat design 7), saved so that a load in the
/// middle of a guard's blow ends as it would without the load (D20). F1a
/// saves it at rest; the block itself comes with F5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    /// The block is up.
    pub raised: bool,
    /// Time since it was raised.
    pub age: Micros,
    /// It broke and stays down until the button is pressed again.
    pub broken: bool,
    /// Time left in which stamina does not come back.
    pub no_regen: Micros,
}

/// Seconds as whole microseconds, rounded; negative or not-a-number
/// seconds are 0, and very long ones stop at the largest count.
pub fn secs_to_micros(secs: f32) -> Micros {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the range of the count first"
    )]
    let micros = (secs * MICROS_PER_SECOND)
        .round()
        .clamp(0.0, Micros::MAX as f32) as Micros;
    micros
}

/// Whole microseconds as seconds.
#[allow(
    clippy::cast_precision_loss,
    reason = "the counts of a fight stay far below 2^24 s"
)]
pub fn micros_to_secs(micros: Micros) -> f32 {
    micros as f32 / MICROS_PER_SECOND
}

/// Shares the attack tokens among the guards at the start of a step of
/// `dt` and returns the token given in it, if any. A holder keeps his
/// token while his blow is under way (wind-up or strike, D7 a) and gives it
/// up at the contact of his strike; one who is not in a blow, or is not
/// among `contenders` (down, carried or gone from the level), gives it up
/// at the start of the step, so this is also where a token held in a save
/// frees (D7 c, e). A free token goes to the guard who has been ready
/// longest, of equal waits to the lower id, and his wind-up begins when
/// both he is ready and the token is free.
pub fn share_tokens(
    holders: &mut Vec<GuardId>,
    contenders: &[Contender],
    dt: Micros,
) -> Option<Grant> {
    let before = holders.len();
    let mut freed = Vec::new();
    holders.retain(|id| match contenders.iter().find(|c| c.id == *id) {
        Some(c) if c.phase.is_some_and(FightPhase::holds_token) => c.done.is_none_or(|at| {
            freed.push(at);
            false
        }),
        _ => {
            freed.push(0);
            false
        }
    });
    if holders.len() >= TOKENS {
        return None;
    }
    let free = if before < TOKENS {
        0
    } else {
        freed.into_iter().min().unwrap_or(0)
    };
    let (wait, id) = contenders
        .iter()
        .filter(|c| !holders.contains(&c.id))
        .filter_map(|c| c.ready.map(|wait| (wait, c.id)))
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))?;
    holders.push(id);
    Some(Grant {
        id,
        at: free.max(dt.saturating_sub(wait)),
    })
}

/// Whether `target` lies within [`STRIKE_HALF_ARC_DEG`] of the guard's
/// facing, on the ground.
fn in_arc(g: &Guard, target: V3) -> bool {
    let to = (target - g.pos).horizontal().normalize();
    g.facing.horizontal().normalize().dot(to) >= STRIKE_HALF_ARC_DEG.to_radians().cos()
}

/// A pause for a new stand-off, drawn from `rng`.
fn draw_pause(rng: &mut SplitMix64) -> Micros {
    let span = u64::from(PAUSE_MAX - PAUSE_MIN) + 1;
    PAUSE_MIN + u32::try_from(rng.next_u64() % span).expect("the span fits a count")
}

/// A stand-off that begins now, with its pause drawn from `rng`.
fn stand_off(rng: &mut SplitMix64) -> Fight {
    Fight {
        pause: draw_pause(rng),
        ..Fight::new(FightPhase::StandOff)
    }
}

/// A pursuing guard who sees the player, for a step of `dt` seconds: he
/// fights him at close quarters with the weapon of `arms`, else pursues
/// him. A fight begins within [`FIGHT_RANGE`] for an armed guard who could
/// reach the player there and ends beyond [`FIGHT_LEAVE`]. The approach
/// becomes the stand-off once the player is within his reach, and the
/// stand-off goes back to the approach after [`OUT_OF_REACH_LIMIT`] out of
/// it. The first stand-off of a guard who has not shouted in this hunt
/// calls for help (D21).
pub(super) fn engage(g: &mut Guard, p: &Perception, arms: Arms, dt: f32) -> GuardOutput {
    let ground = flat_distance(g.pos, p.player_pos);
    let in_reach = GUARD_BLOW.reaches(ground, p.player_rise);
    let can_reach = GUARD_BLOW.on_ground(p.player_rise).is_some();
    let fight = match g.fight {
        Some(_) if ground > FIGHT_LEAVE => None,
        None if arms.weapon.armed() && can_reach && ground <= FIGHT_RANGE => {
            Some(Fight::new(FightPhase::Approach))
        }
        kept => kept,
    };
    let Some(mut fight) = fight else {
        g.fight = None;
        return pursue(g, p);
    };
    g.last_known = Some(p.player_pos);
    let mut out = GuardOutput {
        face: Some(p.player_pos),
        ..GuardOutput::default()
    };
    let dt = secs_to_micros(dt);
    if fight.phase == FightPhase::Approach && in_reach {
        fight = stand_off(&mut g.rng);
        out.shout_alert = !g.shouted;
        g.shouted = true;
    }
    if fight.phase == FightPhase::StandOff {
        fight.out_of_reach = if in_reach {
            0
        } else {
            fight.out_of_reach.saturating_add(dt)
        };
        if fight.out_of_reach >= OUT_OF_REACH_LIMIT {
            fight = Fight::new(FightPhase::Approach);
        }
    }
    let hit = in_reach && in_arc(g, p.player_pos) && p.line_of_sight;
    out.fight = advance(&mut fight, &mut g.rng, arms.grant, dt, hit);
    g.fight = Some(fight);
    let speed = match fight.phase {
        FightPhase::Approach => Some(g.params.walk_speed),
        FightPhase::StandOff => Some(g.params.run_speed),
        _ => None,
    };
    if let Some(speed) = speed {
        out.desired_move = Some(p.player_pos);
        out.speed = speed;
    }
    out
}

/// Runs `f` on by `dt`: a wind-up begins at the moment `grant` of the
/// step when he holds the stand-off, and each phase that runs out hands the
/// rest of the step to the next one. Returns the boundaries reached, each
/// at its moment of the step; a contact meets the player when `hit`.
fn advance(
    f: &mut Fight,
    rng: &mut SplitMix64,
    grant: Option<Micros>,
    dt: Micros,
    hit: bool,
) -> FightCues {
    let mut cues = FightCues::default();
    let mut now = 0;
    if let Some(at) = grant.filter(|_| f.phase == FightPhase::StandOff) {
        now = at.min(dt);
        *f = Fight::new(FightPhase::WindUp);
        cues.wind_up = Some(now);
    }
    loop {
        let left = dt - now;
        let Some(length) = f.phase.duration() else {
            f.elapsed = f.elapsed.saturating_add(left);
            return cues;
        };
        let rest = length.saturating_sub(f.elapsed);
        if left < rest {
            f.elapsed += left;
            return cues;
        }
        now += rest;
        *f = match f.phase {
            FightPhase::WindUp => {
                cues.strike = Some(now);
                Fight::new(FightPhase::Strike)
            }
            FightPhase::Strike => {
                cues.contact = Some(Contact { at: now, hit });
                Fight::new(FightPhase::Recovery)
            }
            FightPhase::Recovery => stand_off(rng),
            _ => Fight::new(FightPhase::Approach),
        };
    }
}

#[cfg(test)]
mod tests;
