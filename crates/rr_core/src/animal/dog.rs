// SPDX-License-Identifier: GPL-3.0-or-later
//! Dog rules: guard a post, smell everything, bark, and sell out for meat.
//!
//! Suspicion (`Animal::agitation`) rises with the player's scent (works in
//! the dark, halved through walls), with sight (uses the player's
//! visibility, so darkness helps) and with noises. It decays when nothing
//! is sensed. The suspicion level picks the dog's state on a ladder:
//! Patrolling, Sniffing, Suspicious (growl), Barking, Chasing. Climbing the
//! ladder makes a sound; climbing down is silent. Barking and Chasing share
//! one bark every [`BARK_INTERVAL`], so switching between them adds no bark.
//!
//! Priorities, highest first: eating, meat, a new body, friendliness, the
//! player. A dog never bites in this version.

use serde::{Deserialize, Serialize};

use super::{
    ARRIVE_RADIUS, Animal, AnimalEmote, AnimalOutput, AnimalPerception, AnimalSound, AnimalState,
    EAT_REACH, MEAT_CHEW_TIME, MEAT_MATCH_RADIUS, at_height, emote, enter, flat_distance, loudest,
    roam_point, same_floor, same_piece, smell_strength, sound,
};
use crate::ai::BODY_MATCH_RADIUS;
use crate::math::{V3, clamp01};
use crate::stealth::NoiseKind;

/// A dog smells the player within this distance (m).
pub const SMELL_RANGE: f32 = 8.0;
/// A dog smells meat within this distance (m).
pub const MEAT_SMELL_RANGE: f32 = 10.0;
/// Farthest sighting distance (m). Dogs see the half-space in front of them.
pub const VIEW_DISTANCE: f32 = 12.0;
/// Suspicion per second at full scent.
pub const SMELL_RISE: f32 = 0.3;
/// Suspicion per second at full sighting strength.
pub const SIGHT_RISE: f32 = 0.9;
/// Quietest perceived noise a dog reacts to.
pub const HEARING_THRESHOLD: f32 = 0.1;
/// Suspicion per unit of perceived loudness of a heard noise.
pub const NOISE_GAIN: f32 = 0.25;
/// Suspicion lost per second when nothing is sensed.
pub const DECAY: f32 = 0.12;

/// Suspicion at which a dog starts sniffing towards the clue.
pub const SNIFF_AT: f32 = 0.2;
/// Suspicion at which a dog stops and growls.
pub const GROWL_AT: f32 = 0.45;
/// Suspicion at which a dog barks.
pub const BARK_AT: f32 = 0.7;
/// Suspicion at which a dog that senses the player chases it.
pub const CHASE_AT: f32 = 0.95;
/// Seconds between barks.
pub const BARK_INTERVAL: f32 = 2.0;

/// Patrol speed (m/s).
pub const WALK_SPEED: f32 = 1.2;
/// Sniffing speed (m/s).
pub const SNIFF_SPEED: f32 = 0.8;
/// Chase speed and speed towards meat (m/s).
pub const RUN_SPEED: f32 = 4.0;
/// Nearest patrol point from the post (m).
pub const POST_MIN: f32 = 0.5;
/// Farthest patrol point from the post (m).
pub const POST_RADIUS: f32 = 3.0;
/// Seconds at each patrol point.
pub const PATROL_WAIT: f32 = 3.0;
/// A chasing dog stops this close to the player and barks (m).
pub const STANDOFF: f32 = 1.5;
/// A chasing dog never goes farther than this from its post (m).
pub const LEASH: f32 = 12.0;

/// Longest walk to a piece of meat before the dog gives up on it (s).
pub const SEEK_MAX: f32 = 15.0;
/// Longest meal (s), in case the game never finishes the piece.
pub const MAX_EAT_TIME: f32 = 2.0 * MEAT_CHEW_TIME;
/// Seconds a fed dog stays friendly.
pub const FRIENDLY_TIME: f32 = 45.0;
/// Most bodies a dog remembers; the oldest is forgotten first.
pub const MAX_KNOWN_BODIES: usize = 32;

/// What a dog is doing. The first five form the suspicion ladder, in order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum DogState {
    /// Walking between points around its post.
    #[default]
    Patrolling,
    /// Nose down, walking towards a clue.
    Sniffing,
    /// Standing and growling (quiet noise).
    Suspicious,
    /// Barking (loud noise, repeated).
    Barking,
    /// Running at the player and barking. Never bites.
    Chasing,
    /// Heading for meat it smells.
    SeekingMeat,
    /// Chewing. Ignores the player.
    Eating,
    /// Fed and happy. Ignores the player for [`FRIENDLY_TIME`].
    Friendly,
}

/// The ladder state for suspicion `level`. Chasing also needs the dog to
/// sense the player right now.
pub fn ladder(level: f32, senses_player: bool) -> DogState {
    if level >= CHASE_AT && senses_player {
        DogState::Chasing
    } else if level >= BARK_AT {
        DogState::Barking
    } else if level >= GROWL_AT {
        DogState::Suspicious
    } else if level >= SNIFF_AT {
        DogState::Sniffing
    } else {
        DogState::Patrolling
    }
}

/// Sighting strength `0.0..=1.0` of the player for a dog at `pos` looking
/// along `facing`: zero without line of sight, beyond [`VIEW_DISTANCE`] or
/// behind the dog; otherwise grows with visibility and closeness.
pub fn sight(pos: V3, facing: V3, p: &AnimalPerception) -> f32 {
    if !p.line_of_sight {
        return 0.0;
    }
    let to_player = (p.player_pos - pos).horizontal();
    if facing.horizontal().normalize().dot(to_player.normalize()) < 0.0 {
        return 0.0;
    }
    // Beyond VIEW_DISTANCE the closeness term is negative and clamps to zero.
    clamp01(2.0 * clamp01(p.player_visibility) * (1.0 - to_player.len() / VIEW_DISTANCE))
}

/// Dogs hear every sound except animal sounds.
pub fn hears(kind: NoiseKind) -> bool {
    !matches!(kind, NoiseKind::Animal(_))
}

/// Where a chasing dog runs: the player's spot, but at most [`LEASH`] from
/// the post.
pub fn leashed(home: V3, goal: V3) -> V3 {
    let offset = (goal - home).horizontal();
    if offset.len() <= LEASH {
        at_height(goal, home.y)
    } else {
        home + offset.normalize().scale(LEASH)
    }
}

const fn dog(s: DogState) -> AnimalState {
    AnimalState::Dog(s)
}

pub(super) fn think(a: &mut Animal, s: DogState, p: &AnimalPerception, dt: f32) -> AnimalOutput {
    if s == DogState::Eating {
        return eating(a, p);
    }
    if let Some(meat) = nearest_meat(a, p) {
        return seek_meat(a, s, meat);
    }
    if s == DogState::SeekingMeat {
        enter(a, dog(DogState::Patrolling));
        return AnimalOutput::default();
    }
    let new_body = notice_body(a, p);
    let current = if new_body {
        // A new body always starts a fresh round of barking.
        DogState::Patrolling
    } else if s == DogState::Friendly {
        return friendly(a);
    } else {
        s
    };
    let senses_player = sense(a, p, dt);
    if new_body {
        // The decay of this tick must not take the bark back.
        a.agitation = a.agitation.max(BARK_AT);
    }
    let next = ladder(a.agitation, senses_player);
    let escalated = next > current && !is_loud(current);
    if next != current {
        // Barking and chasing share one bark rhythm, so a dog that switches
        // between them does not bark extra.
        let bark_timer = a.wait_timer;
        enter(a, dog(next));
        if is_loud(current) && is_loud(next) {
            a.wait_timer = bark_timer;
        }
    }
    let (emote, noise) = voice(a, next, escalated, dt);
    AnimalOutput {
        noise,
        emote,
        ..movement(a, next, p, dt)
    }
}

/// Barking or Chasing: the states that bark.
fn is_loud(s: DogState) -> bool {
    matches!(s, DogState::Barking | DogState::Chasing)
}

/// Updates suspicion and the last known clue. True when the dog smells or
/// sees the player right now.
fn sense(a: &mut Animal, p: &AnimalPerception, dt: f32) -> bool {
    let distance = flat_distance(a.pos, p.player_pos);
    let smell = smell_strength(distance, !p.line_of_sight, SMELL_RANGE);
    let seen = sight(a.pos, a.facing, p);
    let heard = loudest(p, HEARING_THRESHOLD, hears);
    let mut level = a.agitation + (smell * SMELL_RISE + seen * SIGHT_RISE) * dt;
    if let Some(n) = heard {
        level += NOISE_GAIN * n.loudness;
        a.last_known = Some(n.pos);
    }
    let senses_player = smell > 0.0 || seen > 0.0;
    if senses_player {
        a.last_known = Some(at_height(p.player_pos, a.pos.y));
    } else if heard.is_none() {
        level -= DECAY * dt;
    }
    a.agitation = clamp01(level);
    senses_player
}

fn voice(
    a: &mut Animal,
    state: DogState,
    escalated: bool,
    dt: f32,
) -> (Option<AnimalEmote>, Option<super::NoiseEvent>) {
    match state {
        DogState::Suspicious if escalated => (
            Some(emote(a, AnimalEmote::Growl)),
            Some(sound(a, AnimalSound::Growl)),
        ),
        DogState::Barking | DogState::Chasing => {
            a.wait_timer -= dt;
            if escalated || a.wait_timer <= 0.0 {
                a.wait_timer = BARK_INTERVAL;
                (
                    Some(emote(a, AnimalEmote::Bark)),
                    Some(sound(a, AnimalSound::Bark)),
                )
            } else {
                (None, None)
            }
        }
        _ => (None, None),
    }
}

fn movement(a: &mut Animal, state: DogState, p: &AnimalPerception, dt: f32) -> AnimalOutput {
    match state {
        DogState::Patrolling => patrol(a, dt),
        DogState::Sniffing => AnimalOutput {
            desired_move: a.last_known,
            speed: SNIFF_SPEED,
            ..AnimalOutput::default()
        },
        DogState::Chasing => chase(a, p),
        _ => AnimalOutput {
            face: a.last_known,
            ..AnimalOutput::default()
        },
    }
}

fn patrol(a: &mut Animal, dt: f32) -> AnimalOutput {
    let target = *a
        .target
        .get_or_insert_with(|| roam_point(a.home, POST_MIN, POST_RADIUS, &mut a.rng));
    if flat_distance(a.pos, target) > ARRIVE_RADIUS {
        return AnimalOutput {
            desired_move: Some(target),
            speed: WALK_SPEED,
            ..AnimalOutput::default()
        };
    }
    a.wait_timer += dt;
    if a.wait_timer >= PATROL_WAIT {
        a.target = None;
        a.wait_timer = 0.0;
    }
    AnimalOutput::default()
}

fn chase(a: &Animal, p: &AnimalPerception) -> AnimalOutput {
    let face = Some(p.player_pos);
    if flat_distance(a.pos, p.player_pos) <= STANDOFF {
        return AnimalOutput {
            face,
            ..AnimalOutput::default()
        };
    }
    AnimalOutput {
        desired_move: Some(leashed(a.home, p.player_pos)),
        speed: RUN_SPEED,
        face,
        ..AnimalOutput::default()
    }
}

fn nearest_meat(a: &Animal, p: &AnimalPerception) -> Option<V3> {
    p.meat
        .iter()
        .copied()
        .filter(|m| {
            !a.ignored_meat
                .iter()
                .any(|i| flat_distance(*i, *m) <= MEAT_MATCH_RADIUS)
        })
        .min_by(|x, y| flat_distance(a.pos, *x).total_cmp(&flat_distance(a.pos, *y)))
}

fn seek_meat(a: &mut Animal, s: DogState, meat: V3) -> AnimalOutput {
    if s != DogState::SeekingMeat {
        enter(a, dog(DogState::SeekingMeat));
        a.agitation = 0.0;
    } else if a.target.is_some_and(|t| !same_piece(t, meat)) {
        // Another piece took over: it gets its own [`SEEK_MAX`].
        a.state_timer = 0.0;
    }
    a.target = Some(meat);
    if flat_distance(a.pos, meat) <= EAT_REACH && same_floor(a.pos, meat) {
        enter(a, dog(DogState::Eating));
        a.target = Some(meat);
        return AnimalOutput {
            face: Some(meat),
            emote: Some(emote(a, AnimalEmote::Chew)),
            chewing: Some(meat),
            ..AnimalOutput::default()
        };
    }
    if a.state_timer >= SEEK_MAX {
        a.ignored_meat.push(meat);
        enter(a, dog(DogState::Patrolling));
        return AnimalOutput {
            emote: Some(emote(a, AnimalEmote::Whine)),
            ..AnimalOutput::default()
        };
    }
    AnimalOutput {
        desired_move: Some(meat),
        speed: RUN_SPEED,
        ..AnimalOutput::default()
    }
}

/// Chews while the meat is there; becomes friendly when it is gone, or after
/// [`MAX_EAT_TIME`] (then it also stops wanting that piece).
fn eating(a: &mut Animal, p: &AnimalPerception) -> AnimalOutput {
    let meat = a.target.unwrap_or(a.pos);
    if a.state_timer >= MAX_EAT_TIME {
        a.ignored_meat.push(meat);
        return befriend(a);
    }
    if p.meat
        .iter()
        .any(|m| flat_distance(*m, meat) <= MEAT_MATCH_RADIUS)
    {
        return AnimalOutput {
            face: Some(meat),
            chewing: Some(meat),
            ..AnimalOutput::default()
        };
    }
    befriend(a)
}

fn befriend(a: &mut Animal) -> AnimalOutput {
    enter(a, dog(DogState::Friendly));
    a.agitation = 0.0;
    a.last_known = None;
    AnimalOutput::default()
}

fn friendly(a: &mut Animal) -> AnimalOutput {
    if a.state_timer >= FRIENDLY_TIME {
        enter(a, dog(DogState::Patrolling));
    }
    AnimalOutput::default()
}

/// Remembers every body in view, at most [`MAX_KNOWN_BODIES`], and raises
/// suspicion to at least [`BARK_AT`] for the first new one. A known body
/// that moves while the dog watches (somebody carries it) takes its entry
/// along, so it stays the same body. True when there was a new body.
fn notice_body(a: &mut Animal, p: &AnimalPerception) -> bool {
    // Matched against where the bodies lay before this look, so an entry
    // that just moved cannot swallow a new body next to it.
    let before = a.known_bodies.clone();
    let mut new = None;
    for &body in &p.bodies {
        let known = before
            .iter()
            .enumerate()
            .min_by(|(_, x), (_, y)| x.distance(body).total_cmp(&y.distance(body)))
            .filter(|(_, k)| k.distance(body) <= BODY_MATCH_RADIUS);
        let Some((i, k)) = known else {
            a.known_bodies.push(body);
            new = new.or(Some(body));
            continue;
        };
        // A body carried past one on the floor does not take its place.
        let distance = k.distance(body);
        if p.bodies.iter().all(|b| k.distance(*b) >= distance) {
            a.known_bodies[i] = body;
        }
    }
    let excess = a.known_bodies.len().saturating_sub(MAX_KNOWN_BODIES);
    a.known_bodies.drain(..excess);
    let Some(body) = new else {
        return false;
    };
    a.agitation = a.agitation.max(BARK_AT);
    a.last_known = Some(body);
    true
}

#[cfg(test)]
mod tests;
