// SPDX-License-Identifier: GPL-3.0-or-later
//! A guard's blow (combat design, sections 6.2 and 6.3): approach,
//! stand-off, wind-up, strike, recovery and stagger, with set times.
//!
//! The fight of one guard is a [`Fight`] on [`super::Guard`], saved with
//! him. It counts game time in whole microseconds ([`Micros`]), so a phase
//! ends at the same moment of game time whatever the length of the step
//! (study S3): a step that crosses a boundary carries the rest of its time
//! into the next phase, and each boundary is reported with its time inside
//! the step ([`FightCues`]). One or two guards who fight the player share
//! one attack token, three or more two ([`token_count`]): a guard begins a
//! wind-up only in the step in which [`share_tokens`] gives him one, and
//! holds it until his strike ends. Two or more guards stand round the player
//! on their [`places`] and wind up only there.

use serde::{Deserialize, Serialize};

pub mod openings;

use self::openings::Hurt;
use super::{Guard, GuardId, GuardOutput, Perception, flat_distance, pursue};
use crate::body::{EDGE_TOLERANCE, GUARD_BLOW, GUARD_STAND_OFF};
use crate::bow::BowState;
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
/// In a fight the player within [`FIGHT_LEAVE`] counts as seen this long
/// after the guard last saw him, whatever his facing (design 6.3, "Sight
/// in a fight").
pub const SIGHT_MEMORY: Micros = 2_000_000;
/// A drawn bow this close to a fighting guard, on the ground, makes him run
/// in and cuts his pause to nothing (design 6.2, plan D14), in metres.
pub const BOW_THREAT_RANGE: f32 = 4.0;
/// Fastest turn of a guard in his wind-up and his strike, in radians per
/// second (design 6.3, "Side step").
pub const FIGHT_TURN_RATE: f32 = 1.5;
/// How much farther than the stand-off, beyond the player's own step in
/// that tick, a guard may stand from a player who backs away and still
/// count as arrived at the stand-off, in metres: the slack of a body rule
/// and a path.
pub const STAND_OFF_SLACK: f32 = 0.01;
/// Half the arc in front of a guard in which his strike lands, in degrees.
pub const STRIKE_HALF_ARC_DEG: f32 = 60.0;
/// From this many guards in a fight on there are two attack tokens, else
/// one (design 6.3, N1).
pub const SECOND_TOKEN_FROM: usize = 3;
/// A second token's wind-up begins at least this long after the first's
/// (design 6.3, N1).
pub const SECOND_TOKEN_LAG: Micros = 300_000;
/// Radius of the circle of places round the player, in metres (design 6.3).
pub const PLACE_RADIUS: f32 = 1.0;
/// A guard winds up only this close to his place, on the ground, in metres.
pub const PLACE_TOLERANCE: f32 = 0.3;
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

    /// The fastest a guard turns in this phase, in radians per second;
    /// none where his body turns as it always does.
    pub fn turn_limit(self) -> Option<f32> {
        self.holds_token().then_some(FIGHT_TURN_RATE)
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
    /// Time since he last saw the player, carried from phase to phase.
    pub unseen: Micros,
    /// What his wounds do to his fight (design 6.3, "Openings"), carried
    /// from phase to phase.
    pub hurt: Hurt,
}

impl Fight {
    /// A fight in `phase` that has just begun, with no pause.
    pub fn new(phase: FightPhase) -> Self {
        Self {
            phase,
            elapsed: 0,
            pause: 0,
            out_of_reach: 0,
            unseen: 0,
            hurt: Hurt::default(),
        }
    }

    /// The next `phase` of this fight, just begun, with what his wounds
    /// do to it carried over.
    #[must_use]
    pub fn next(&self, phase: FightPhase) -> Self {
        Self {
            hurt: self.hurt,
            ..Self::new(phase)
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

    /// How long ago the wind-up of the blow under way began: in the wind-up
    /// and the strike; none in another phase.
    pub fn blow_age(&self) -> Option<Micros> {
        match self.phase {
            FightPhase::WindUp => Some(self.elapsed),
            FightPhase::Strike => Some(WIND_UP + self.elapsed),
            _ => None,
        }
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
    /// For a guard in a blow: how long ago his wind-up began, at the start
    /// of the step.
    pub blow_age: Option<Micros>,
}

/// The attack tokens while `fighters` guards fight the player: one for
/// one or two, two from [`SECOND_TOKEN_FROM`] on (design 6.3).
pub fn token_count(fighters: usize) -> usize {
    if fighters >= SECOND_TOKEN_FROM { 2 } else { 1 }
}

/// The bearing of `at` round `centre` on the ground, in radians.
fn bearing(centre: V3, at: V3) -> f32 {
    let d = at - centre;
    d.z.atan2(d.x)
}

/// The point on the circle of `radius` round `player` at `bearing`, at the
/// height `y`.
fn on_circle(player: V3, bearing: f32, radius: f32, y: f32) -> V3 {
    V3::new(
        player.x + radius * bearing.cos(),
        y,
        player.z + radius * bearing.sin(),
    )
}

/// The places on the circle of [`PLACE_RADIUS`] round `player` that the
/// guards who fight him make for (design 6.3), each at the height of his
/// own position in `fighters`. The guard with the lowest id keeps his
/// bearing; the others follow round the circle in the order of their
/// bearings from his, evenly spaced: a second guard opposite the first, a
/// third into the gap on his side, three a third of a circle apart. The
/// places are worked out afresh each step from where the guards stand, so
/// nothing of them is saved (design 14).
pub fn places(player: V3, fighters: &[(GuardId, V3)]) -> Vec<(GuardId, V3)> {
    let Some(anchor) = fighters.iter().map(|(id, _)| *id).min() else {
        return Vec::new();
    };
    places_from(player, anchor, fighters)
}

/// The places of [`places`] with the guard `anchor` of `fighters` keeping
/// his bearing in place of the lowest id: the game takes for him a guard
/// who reaches the player (combat design 6.3, review of F2). With no such
/// guard among `fighters`, none.
pub fn places_from(player: V3, anchor: GuardId, fighters: &[(GuardId, V3)]) -> Vec<(GuardId, V3)> {
    let Some(&(anchor, anchor_at)) = fighters.iter().find(|(id, _)| *id == anchor) else {
        return Vec::new();
    };
    let first = bearing(player, anchor_at);
    let round = |at: V3| (bearing(player, at) - first).rem_euclid(std::f32::consts::TAU);
    let mut rest: Vec<&(GuardId, V3)> = fighters.iter().filter(|(id, _)| *id != anchor).collect();
    rest.sort_by(|a, b| round(a.1).total_cmp(&round(b.1)).then(a.0.cmp(&b.0)));
    #[allow(clippy::cast_precision_loss, reason = "a handful of guards")]
    let step = std::f32::consts::TAU / fighters.len() as f32;
    std::iter::once((anchor, on_circle(player, first, PLACE_RADIUS, anchor_at.y)))
        .chain(rest.into_iter().zip(1u16..).map(|(&(id, at), k)| {
            let b = first + f32::from(k) * step;
            (id, on_circle(player, b, PLACE_RADIUS, at.y))
        }))
        .collect()
}

/// Most a guard's walk round the player to his place leads him, in
/// radians: a quarter of the circle, so the straight line to the point he
/// makes for passes no closer to the player than his body rules hold him.
pub const PLACE_LEAD: f32 = std::f32::consts::FRAC_PI_2;

/// How far beyond the stand-off a guard who stands too close steps out
/// before he walks round, in metres: so his walk ends where his body may
/// slide round the player, not just inside it.
pub const STEP_OUT: f32 = 0.05;

/// Where a guard at `guard` walks to reach his `place` round `player`:
/// from within the stand-off, where his body may only step away from the
/// player, straight out to the circle; else straight to the place when it
/// lies within [`PLACE_LEAD`] round the circle from his bearing, else to the
/// point of the circle [`PLACE_LEAD`] round from him on the short way, so
/// he walks round the player and not into him.
pub fn toward_place(guard: V3, player: V3, place: V3) -> V3 {
    let from = bearing(player, guard);
    if flat_distance(guard, player) < GUARD_STAND_OFF - EDGE_TOLERANCE {
        return on_circle(player, from, GUARD_STAND_OFF + STEP_OUT, place.y);
    }
    let turn = (bearing(player, place) - from + std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    if turn.abs() <= PLACE_LEAD {
        place
    } else {
        on_circle(
            player,
            from + PLACE_LEAD.copysign(turn),
            PLACE_RADIUS,
            place.y,
        )
    }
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
/// frees (D7 c, e). There are as many tokens as [`token_count`] gives for
/// the guards who fight; when that falls, a blow under way still runs to
/// its end. A free token goes to the guard who has been ready longest, of
/// equal waits to the lower id, and his wind-up begins when he is ready,
/// the token is free and every other holder's blow is at least
/// [`SECOND_TOKEN_LAG`] old. At most one token is given per step; one whose
/// start would fall after the step waits for a later step.
pub fn share_tokens(
    holders: &mut Vec<GuardId>,
    contenders: &[Contender],
    dt: Micros,
) -> Option<Grant> {
    let tokens = token_count(contenders.iter().filter(|c| c.phase.is_some()).count());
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
    if holders.len() >= tokens {
        return None;
    }
    let free = if before < tokens {
        0
    } else {
        freed.into_iter().min().unwrap_or(0)
    };
    // A second blow begins no sooner than the lag after the first's wind-up.
    let behind = contenders
        .iter()
        .filter(|c| holders.contains(&c.id))
        .map(|c| SECOND_TOKEN_LAG.saturating_sub(c.blow_age.unwrap_or(0)))
        .max()
        .unwrap_or(0);
    let (wait, id) = contenders
        .iter()
        .filter(|c| !holders.contains(&c.id))
        .filter_map(|c| c.ready.map(|wait| (wait, c.id)))
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))?;
    let at = free.max(dt.saturating_sub(wait)).max(behind);
    if at > dt {
        return None;
    }
    holders.push(id);
    Some(Grant { id, at })
}

/// Whether the player holds a drawn bow within [`BOW_THREAT_RANGE`] of
/// the guard, on the ground.
pub(super) fn bow_threat(g: &Guard, p: &Perception) -> bool {
    p.player_bow != BowState::Idle && flat_distance(g.pos, p.player_pos) <= BOW_THREAT_RANGE
}

/// The player has left play (dead, or gone from the level): the guard's
/// memory of him in a fight runs out at once, so he counts as seen only
/// while the guard really sees him (design 6.3, "Sight in a fight").
pub fn forget_player(g: &mut Guard) {
    if let Some(f) = g.fight.as_mut() {
        f.unseen = f.unseen.max(SIGHT_MEMORY);
    }
}

/// Whether the guard counts the player as seen in a step of `dt`: he sees
/// him (`sight` above 0), or he fights him, the player is within
/// [`FIGHT_LEAVE`] and the guard will have seen him less than
/// [`SIGHT_MEMORY`] ago at the end of the step. The tick and
/// [`super::contender`] ask the same.
pub(super) fn in_view(g: &Guard, p: &Perception, sight: f32, dt: Micros) -> bool {
    sight > 0.0
        || g.fight.is_some_and(|f| {
            f.unseen.saturating_add(dt) < SIGHT_MEMORY
                && flat_distance(g.pos, p.player_pos) <= FIGHT_LEAVE
        })
}

/// How fast the player backs away from the guard, on the ground, in m/s;
/// negative when he comes closer.
fn retreat(g: &Guard, p: &Perception) -> f32 {
    let away = (p.player_pos - g.pos).horizontal().normalize();
    p.player_velocity.horizontal().dot(away)
}

/// Whether an approaching guard with the player within his reach has
/// arrived: at once when the player does not back away (a body or a wall
/// may hold the guard farther off), else at the stand-off, plus the
/// player's step of a tick of `secs` and [`STAND_OFF_SLACK`].
fn arrived(ground: f32, backing: f32, secs: f32) -> bool {
    backing <= 0.0 || ground <= GUARD_STAND_OFF + backing * secs + STAND_OFF_SLACK
}

/// The speed of an approach: his run at a drawn bow, else his walk plus
/// the speed at which the player backs away, at most his run (design 6.2).
fn approach_speed(g: &Guard, p: &Perception, backing: f32) -> f32 {
    let run = g.params.run_speed;
    if bow_threat(g, p) {
        run
    } else {
        (g.params.walk_speed + backing.max(0.0)).min(run)
    }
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

/// A stand-off that begins now after `from`, with its pause drawn from
/// `rng`.
fn stand_off(from: &Fight, rng: &mut SplitMix64) -> Fight {
    Fight {
        pause: draw_pause(rng),
        ..from.next(FightPhase::StandOff)
    }
}

/// A pursuing guard who counts the player as seen ([`in_view`]; he sees
/// `sight` of him), for a step of `dt` seconds: he fights him at close
/// quarters with the weapon of `arms`, else pursues him. A fight begins
/// within [`FIGHT_RANGE`] for an armed guard who could reach the player
/// there and ends beyond [`FIGHT_LEAVE`]. The approach becomes the
/// stand-off once he has [`arrived`] with the player within his reach,
/// and the stand-off goes back to the approach after
/// [`OUT_OF_REACH_LIMIT`] out of it. The first stand-off of a guard who
/// has not shouted in this hunt calls for help (D21). He walks up in the
/// approach ([`approach_speed`]), holds the stand-off at his run, steps
/// after the player at his walk in the wind-up and the strike, is rooted in
/// the recovery and while he flinches, and slides
/// [`openings::STAGGER_SLIDE`] straight back from the player over a
/// stagger.
pub(super) fn engage(
    g: &mut Guard,
    p: &Perception,
    sight: f32,
    arms: Arms,
    dt: f32,
) -> GuardOutput {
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
    // He fights on towards the player he counts as seen, but his last known
    // point is where he really saw him, so a search starts there.
    if sight > 0.0 {
        g.last_known = Some(p.player_pos);
    }
    let mut out = GuardOutput {
        face: Some(p.player_pos),
        ..GuardOutput::default()
    };
    let secs = dt;
    let dt = secs_to_micros(dt);
    let unseen = if sight > 0.0 {
        0
    } else {
        fight.unseen.saturating_add(dt)
    };
    let backing = retreat(g, p);
    if fight.phase == FightPhase::Approach && in_reach && arrived(ground, backing, secs) {
        fight = stand_off(&fight, &mut g.rng);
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
            fight = fight.next(FightPhase::Approach);
        }
    }
    let hit = in_reach && in_arc(g, p.player_pos) && p.line_of_sight;
    // A flinch roots him for the steps it runs in (design 6.3).
    let flinching = fight.hurt.flinch > 0;
    let before = fight;
    out.fight = advance(&mut fight, &mut g.rng, arms.grant, dt, hit);
    fight.unseen = unseen;
    g.fight = Some(fight);
    let staggered = match (before.phase, fight.phase) {
        (FightPhase::Stagger, FightPhase::Stagger) => fight.elapsed - before.elapsed,
        (FightPhase::Stagger, _) => STAGGER - before.elapsed,
        (_, FightPhase::Stagger) => fight.elapsed,
        _ => 0,
    };
    if staggered > 0 {
        // Thrown straight back from the player: each step slides him its
        // share of the stagger's slide, so it adds up at every frame rate.
        // A wounded guard who has left his stagger is slowed by
        // `tick_armed`; his slide is not.
        let pace = if fight.phase == FightPhase::Stagger {
            1.0
        } else {
            super::pace(g)
        };
        let away = (g.pos - p.player_pos).horizontal().normalize();
        out.desired_move = Some(g.pos + away);
        out.speed = openings::STAGGER_SLIDE * micros_to_secs(staggered)
            / micros_to_secs(STAGGER)
            / secs
            / pace;
        return out;
    }
    let speed = match fight.phase {
        _ if flinching => None,
        FightPhase::Approach => Some(approach_speed(g, p, backing)),
        FightPhase::StandOff => Some(g.params.run_speed),
        FightPhase::WindUp | FightPhase::Strike => Some(g.params.walk_speed),
        FightPhase::Recovery | FightPhase::Stagger => None,
    };
    if let Some(speed) = speed {
        // In the stand-off he walks round to his place (design 6.3).
        let to_place = p
            .place
            .filter(|_| fight.phase == FightPhase::StandOff)
            .map(|place| toward_place(g.pos, p.player_pos, place));
        out.desired_move = Some(to_place.unwrap_or(p.player_pos));
        out.speed = speed;
    }
    out
}

/// Runs `f` on by `dt`: a flinch holds the phase while it runs, a wind-up
/// begins at the moment `grant` of the step when he holds the stand-off,
/// and each phase that runs out hands the rest of the step to the next one.
/// A strike that begins moves the lock of his wounds on, and a contact with
/// a stagger owed leads into the stagger instead of the recovery
/// ([`openings`]). Returns the boundaries reached, each at its moment of
/// the step; a contact meets the player when `hit`.
fn advance(
    f: &mut Fight,
    rng: &mut SplitMix64,
    grant: Option<Micros>,
    dt: Micros,
    hit: bool,
) -> FightCues {
    let mut cues = FightCues::default();
    let mut now = f.hurt.flinch.min(dt);
    f.hurt.flinch -= now;
    if let Some(at) = grant.filter(|_| f.phase == FightPhase::StandOff) {
        now = now.max(at.min(dt));
        *f = f.next(FightPhase::WindUp);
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
                let mut strike = f.next(FightPhase::Strike);
                strike.hurt.lock = strike.hurt.lock.after_strike();
                strike
            }
            FightPhase::Strike => {
                cues.contact = Some(Contact { at: now, hit });
                if f.hurt.stagger_owed {
                    let mut stagger = f.next(FightPhase::Stagger);
                    stagger.hurt.stagger_owed = false;
                    stagger
                } else {
                    f.next(FightPhase::Recovery)
                }
            }
            FightPhase::Recovery => stand_off(f, rng),
            _ => f.next(FightPhase::Approach),
        };
    }
}

#[cfg(test)]
mod tests;
