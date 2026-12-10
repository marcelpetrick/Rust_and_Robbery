// SPDX-License-Identifier: GPL-3.0-or-later
//! Cat rules: stroll, nap, judge, hiss, scream, and sometimes love you.
//!
//! Annoyance (`Animal::agitation`) rises when the player runs nearby, walks
//! upright right next to the cat, bumps into it, or when something crashes
//! close by. It falls on its own, and faster while the player stands still
//! or crouches nearby. Waiting is the way to calm a cat.

use serde::{Deserialize, Serialize};

use super::{
    ARRIVE_RADIUS, Animal, AnimalEmote, AnimalOutput, AnimalPerception, AnimalSound, AnimalState,
    at_height, emote, enter, flat_distance, loudest, roam_point, sound,
};
use crate::math::{V3, clamp01};
use crate::stealth::{MotionState, NoiseKind, Stance};

/// A running player in line of sight annoys a cat within this distance (m).
pub const NOTICE_RADIUS: f32 = 5.0;
/// An upright, moving player annoys a cat within this distance (m), seen or not.
pub const PERSONAL_SPACE: f32 = 1.5;
/// Annoyance per second from a running player in [`NOTICE_RADIUS`].
pub const RUN_ANNOYANCE: f32 = 0.35;
/// Annoyance per second from an upright, moving player in [`PERSONAL_SPACE`].
pub const CLOSE_ANNOYANCE: f32 = 0.25;
/// Annoyance from one bump.
pub const BUMP_ANNOYANCE: f32 = 0.5;
/// Annoyance per unit of perceived loudness of a startling noise.
pub const STARTLE_GAIN: f32 = 0.5;
/// Quietest perceived noise that startles a cat.
pub const HEARING_THRESHOLD: f32 = 0.15;
/// Annoyance lost per second without a reason to be annoyed.
pub const DECAY: f32 = 0.05;
/// Annoyance lost per second while the player waits (still, or crouched and
/// not running) within [`NOTICE_RADIUS`].
pub const SOOTHE_DECAY: f32 = 0.2;

/// A calm cat becomes wary at this annoyance.
pub const WARY_AT: f32 = 0.3;
/// A wary cat hisses at this annoyance.
pub const HISS_AT: f32 = 0.6;
/// A hissing cat screams at this annoyance.
pub const SCREAM_AT: f32 = 1.0;
/// A wary cat relaxes below this annoyance. Leg rubs need less than this, too.
pub const CALM_AT: f32 = 0.15;
/// Annoyance right after a scream. Screaming is cathartic.
pub const AFTER_SCREAM: f32 = 0.5;
/// Seconds between hisses.
pub const HISS_REPEAT: f32 = 2.5;
/// Longest flight home after a scream (s), in case home cannot be reached.
pub const FLEE_MAX: f32 = 8.0;

/// Strolling speed (m/s).
pub const STROLL_SPEED: f32 = 0.6;
/// Fleeing speed (m/s).
pub const FLEE_SPEED: f32 = 3.5;
/// Speed when walking up to the player for a rub (m/s).
pub const APPROACH_SPEED: f32 = 0.4;
/// Nearest stroll point from home (m).
pub const ROAM_MIN: f32 = 1.0;
/// Farthest stroll point from home (m).
pub const ROAM_MAX: f32 = 4.0;
/// A cat strolls over to a still player within this distance (m).
pub const CURIOUS_RADIUS: f32 = 4.0;
/// How far from the player a curious cat stops (m).
pub const CURIOUS_GAP: f32 = 1.0;
/// Chance to nap when a stroll ends.
pub const NAP_CHANCE: f32 = 0.2;
/// Chance to groom when a stroll ends.
pub const GROOM_CHANCE: f32 = 0.3;
/// Shortest nap (s).
pub const NAP_MIN: f32 = 15.0;
/// Longest nap (s).
pub const NAP_MAX: f32 = 30.0;
/// Shortest grooming (s).
pub const GROOM_MIN: f32 = 4.0;
/// Longest grooming (s).
pub const GROOM_MAX: f32 = 8.0;

/// The player must stand still within this distance (m) for a leg rub.
pub const RUB_RADIUS: f32 = 1.5;
/// Seconds of stillness before the cat considers a rub.
pub const RUB_WAIT: f32 = 3.0;
/// Chance of a rub each time [`RUB_WAIT`] passes.
pub const RUB_CHANCE: f32 = 0.4;
/// The cat starts rubbing at this distance (m).
pub const RUB_DISTANCE: f32 = 0.4;
/// An approaching cat gives up beyond this distance (m).
pub const APPROACH_GIVE_UP: f32 = 3.0;
/// Seconds of leg rubbing.
pub const RUB_TIME: f32 = 4.0;

/// What a cat is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CatState {
    /// Wandering between spots near home.
    #[default]
    Strolling,
    /// Asleep.
    Napping,
    /// Licking itself, ignoring the world.
    Grooming,
    /// Watching the player with suspicion.
    Wary,
    /// Warning the player off (quiet noise).
    Hissing,
    /// Screamed (loud noise) and is running home.
    Screaming,
    /// Walking up to a still player.
    Approaching,
    /// Rubbing the player's legs.
    RubbingLegs,
}

impl CatState {
    /// Every state, for tables and tests.
    pub const ALL: [Self; 8] = [
        Self::Strolling,
        Self::Napping,
        Self::Grooming,
        Self::Wary,
        Self::Hissing,
        Self::Screaming,
        Self::Approaching,
        Self::RubbingLegs,
    ];

    /// Not bothered by the player (yet).
    pub fn is_calm(self) -> bool {
        matches!(
            self,
            Self::Strolling
                | Self::Napping
                | Self::Grooming
                | Self::Approaching
                | Self::RubbingLegs
        )
    }
}

/// Change of annoyance per second caused by the player.
///
/// Positive while the player runs in sight within [`NOTICE_RADIUS`] or
/// moves upright within [`PERSONAL_SPACE`] (both add up). Otherwise
/// negative: [`SOOTHE_DECAY`] while the player waits nearby, else [`DECAY`].
pub fn annoyance_rate(
    distance: f32,
    motion: MotionState,
    stance: Stance,
    line_of_sight: bool,
) -> f32 {
    let mut rate = 0.0;
    if motion == MotionState::Running && line_of_sight && distance <= NOTICE_RADIUS {
        rate += RUN_ANNOYANCE;
    }
    if motion != MotionState::Still && stance == Stance::Standing && distance <= PERSONAL_SPACE {
        rate += CLOSE_ANNOYANCE;
    }
    if rate > 0.0 {
        return rate;
    }
    let waiting = motion == MotionState::Still
        || (stance == Stance::Crouched && motion != MotionState::Running);
    if waiting && distance <= NOTICE_RADIUS {
        -SOOTHE_DECAY
    } else {
        -DECAY
    }
}

/// Sounds that startle a cat. Footsteps are covered by [`annoyance_rate`];
/// doors are normal household noise; animal sounds are ignored.
pub fn startles(kind: NoiseKind) -> bool {
    matches!(
        kind,
        NoiseKind::ArrowImpact
            | NoiseKind::Thrown
            | NoiseKind::BodyDrop
            | NoiseKind::Shout
            | NoiseKind::Landing(_)
    )
}

const fn cat(s: CatState) -> AnimalState {
    AnimalState::Cat(s)
}

pub(super) fn think(a: &mut Animal, s: CatState, p: &AnimalPerception, dt: f32) -> AnimalOutput {
    let d = flat_distance(a.pos, p.player_pos);
    let mut level =
        a.agitation + annoyance_rate(d, p.player_motion, p.player_stance, p.line_of_sight) * dt;
    if p.bumped {
        level += BUMP_ANNOYANCE;
    }
    if let Some(n) = loudest(p, HEARING_THRESHOLD, startles) {
        level += STARTLE_GAIN * n.loudness;
    }
    a.agitation = clamp01(level);
    if s.is_calm() && a.agitation >= WARY_AT {
        enter(a, cat(CatState::Wary));
        return AnimalOutput {
            face: Some(p.player_pos),
            emote: Some(emote(a, AnimalEmote::Meow)),
            ..AnimalOutput::default()
        };
    }
    match s {
        CatState::Strolling | CatState::Napping | CatState::Grooming if rub_roll(a, p, d, dt) => {
            enter(a, cat(CatState::Approaching));
            approaching(a, p, d)
        }
        CatState::Strolling => strolling(a, p, d),
        CatState::Napping | CatState::Grooming => resting(a, dt),
        CatState::Approaching => approaching(a, p, d),
        CatState::RubbingLegs => rubbing(a, p, dt),
        CatState::Wary => wary(a, p),
        CatState::Hissing => hissing(a, p, dt),
        CatState::Screaming => screaming(a),
    }
}

/// Counts the player's stillness close by; every [`RUB_WAIT`] seconds of it
/// rolls [`RUB_CHANCE`]. True when the cat decides to come for a rub.
fn rub_roll(a: &mut Animal, p: &AnimalPerception, d: f32, dt: f32) -> bool {
    if p.player_motion != MotionState::Still || d > RUB_RADIUS || a.agitation >= CALM_AT {
        a.still_timer = 0.0;
        return false;
    }
    a.still_timer += dt;
    if a.still_timer < RUB_WAIT {
        return false;
    }
    a.still_timer = 0.0;
    a.rng.next_f32() < RUB_CHANCE
}

fn strolling(a: &mut Animal, p: &AnimalPerception, d: f32) -> AnimalOutput {
    let arrived = a
        .target
        .is_none_or(|t| flat_distance(a.pos, t) <= ARRIVE_RADIUS);
    if arrived {
        let roll = a.rng.next_f32();
        if roll < NAP_CHANCE {
            enter(a, cat(CatState::Napping));
            a.wait_timer = a.rng.range_f32(NAP_MIN, NAP_MAX);
            return AnimalOutput::default();
        }
        if roll < NAP_CHANCE + GROOM_CHANCE {
            enter(a, cat(CatState::Grooming));
            a.wait_timer = a.rng.range_f32(GROOM_MIN, GROOM_MAX);
            return AnimalOutput::default();
        }
        a.target = Some(next_stroll_point(a, p, d));
    }
    AnimalOutput {
        desired_move: a.target,
        speed: STROLL_SPEED,
        ..AnimalOutput::default()
    }
}

/// Next to a still player within [`CURIOUS_RADIUS`], otherwise a random spot
/// near home.
fn next_stroll_point(a: &mut Animal, p: &AnimalPerception, d: f32) -> V3 {
    if p.player_motion == MotionState::Still && d <= CURIOUS_RADIUS {
        let away = (a.pos - p.player_pos).horizontal().normalize();
        return at_height(p.player_pos + away.scale(CURIOUS_GAP), a.pos.y);
    }
    roam_point(a.home, ROAM_MIN, ROAM_MAX, &mut a.rng)
}

fn resting(a: &mut Animal, dt: f32) -> AnimalOutput {
    a.wait_timer -= dt;
    if a.wait_timer <= 0.0 {
        enter(a, cat(CatState::Strolling));
    }
    AnimalOutput::default()
}

fn approaching(a: &mut Animal, p: &AnimalPerception, d: f32) -> AnimalOutput {
    if p.player_motion != MotionState::Still || d > APPROACH_GIVE_UP {
        enter(a, cat(CatState::Strolling));
        return AnimalOutput::default();
    }
    if d <= RUB_DISTANCE {
        enter(a, cat(CatState::RubbingLegs));
        a.wait_timer = RUB_TIME;
        return AnimalOutput {
            face: Some(p.player_pos),
            emote: Some(emote(a, AnimalEmote::RubLegs)),
            ..AnimalOutput::default()
        };
    }
    AnimalOutput {
        desired_move: Some(at_height(p.player_pos, a.pos.y)),
        speed: APPROACH_SPEED,
        ..AnimalOutput::default()
    }
}

fn rubbing(a: &mut Animal, p: &AnimalPerception, dt: f32) -> AnimalOutput {
    if p.player_motion != MotionState::Still {
        enter(a, cat(CatState::Strolling));
        return AnimalOutput::default();
    }
    a.wait_timer -= dt;
    if a.wait_timer <= 0.0 {
        enter(a, cat(CatState::Strolling));
        return AnimalOutput {
            emote: Some(emote(a, AnimalEmote::Purr)),
            ..AnimalOutput::default()
        };
    }
    AnimalOutput {
        face: Some(p.player_pos),
        ..AnimalOutput::default()
    }
}

fn wary(a: &mut Animal, p: &AnimalPerception) -> AnimalOutput {
    if a.agitation >= HISS_AT {
        return hiss(a, p);
    }
    if a.agitation < CALM_AT {
        enter(a, cat(CatState::Strolling));
        return AnimalOutput::default();
    }
    AnimalOutput {
        face: Some(p.player_pos),
        ..AnimalOutput::default()
    }
}

fn hiss(a: &mut Animal, p: &AnimalPerception) -> AnimalOutput {
    enter(a, cat(CatState::Hissing));
    a.wait_timer = HISS_REPEAT;
    AnimalOutput {
        face: Some(p.player_pos),
        noise: Some(sound(a, AnimalSound::Hiss)),
        emote: Some(emote(a, AnimalEmote::Hiss)),
        ..AnimalOutput::default()
    }
}

fn hissing(a: &mut Animal, p: &AnimalPerception, dt: f32) -> AnimalOutput {
    if a.agitation >= SCREAM_AT {
        return scream(a);
    }
    if a.agitation < WARY_AT {
        enter(a, cat(CatState::Wary));
        return AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        };
    }
    a.wait_timer -= dt;
    if a.wait_timer <= 0.0 {
        return hiss(a, p);
    }
    AnimalOutput {
        face: Some(p.player_pos),
        ..AnimalOutput::default()
    }
}

fn scream(a: &mut Animal) -> AnimalOutput {
    enter(a, cat(CatState::Screaming));
    a.agitation = AFTER_SCREAM;
    AnimalOutput {
        desired_move: Some(a.home),
        speed: FLEE_SPEED,
        noise: Some(sound(a, AnimalSound::Scream)),
        emote: Some(emote(a, AnimalEmote::Scream)),
        ..AnimalOutput::default()
    }
}

/// Runs home; becomes wary on arrival or after [`FLEE_MAX`] (cornered).
fn screaming(a: &mut Animal) -> AnimalOutput {
    if flat_distance(a.pos, a.home) <= ARRIVE_RADIUS || a.state_timer >= FLEE_MAX {
        enter(a, cat(CatState::Wary));
        return AnimalOutput::default();
    }
    AnimalOutput {
        desired_move: Some(a.home),
        speed: FLEE_SPEED,
        ..AnimalOutput::default()
    }
}

#[cfg(test)]
mod tests;
