// SPDX-License-Identifier: GPL-3.0-or-later
//! Cats and dogs: small brains that react to the player and can give the
//! player away.
//!
//! Same pattern as the guard brain ([`crate::ai`]): the game gathers an
//! [`AnimalPerception`] for each animal, calls [`tick`], applies the returned
//! [`AnimalOutput`], and writes the animal's new `pos` and `facing` back.
//!
//! * Positions are ground positions. Every distance rule uses horizontal
//!   distance, so the player's eye height does not matter. Meat is the one
//!   exception: a dog smells, reaches and chews only meat on its own floor
//!   ([`same_floor`]), so it never eats through a ceiling.
//! * A hiss, scream, growl or bark comes out as a [`NoiseEvent`] of kind
//!   [`NoiseKind::Animal`]. The game delivers it to guards like any other
//!   sound (see [`crate::stealth::perceive`]).
//! * Animals ignore animal sounds, so two dogs never bark at each other
//!   forever and a barking dog cannot set off a cat.
//!
//! The rules and numbers are explained in `docs/design/animals.md`.

pub mod cat;
pub mod dog;
mod emote;

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

pub use self::cat::CatState;
pub use self::dog::DogState;
pub use self::emote::AnimalEmote;
use crate::light::Occlusion;
use crate::math::{V3, clamp01};
use crate::rng::SplitMix64;
use crate::stealth::{MotionState, NoiseEvent, NoiseKind, Stance};

/// Horizontal distance at which an animal counts as arrived.
pub const ARRIVE_RADIUS: f32 = 0.3;
/// Factor applied to a scent that has to pass a wall or closed door.
pub const SMELL_WALL_FACTOR: f32 = 0.5;
/// Height above the ground at which scent is tested against walls, so the
/// floor itself never counts as a wall.
pub const SCENT_HEIGHT: f32 = 0.3;
/// Seconds of chewing in one piece of meat.
pub const MEAT_CHEW_TIME: f32 = 6.0;
/// A dog chews a piece of meat within this horizontal distance.
pub const EAT_REACH: f32 = 0.6;
/// Meat positions closer than this are the same piece.
pub const MEAT_MATCH_RADIUS: f32 = 0.5;
/// Two points less than this far apart in height are on the same floor (m).
pub const FLOOR_GAP: f32 = 1.0;
/// The player notices an animal (for the first-encounter hint) within this
/// horizontal distance, with line of sight.
pub const ENCOUNTER_DISTANCE: f32 = 8.0;

/// Mentor explanation shown the first time the player meets a cat.
pub const CAT_EXPLANATION: &str = "A cat: it owns this house, and the merchant only pays the rent. \
     Stand still and it calms down, but run past it and it will scream your name to every guard in earshot.";
/// Mentor explanation shown the first time the player meets a dog. The
/// game fills in `{throw_meat}` with the player's throw key.
pub const DOG_EXPLANATION: &str = "A guard dog: a nose with legs and a grudge. \
     It smells you even in the dark, but its loyalty costs exactly one piece of meat, so throw some with {throw_meat} and it forgets you exist.";

/// Stable identifier of an animal in a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AnimalId(pub u32);

/// Which kind of animal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimalKind {
    /// Strolls, naps, judges, and screams when annoyed.
    Cat,
    /// Guards a post, smells everything, and can be bought with meat.
    Dog,
}

/// The sound inside a [`NoiseKind::Animal`] event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimalSound {
    /// A cat's warning. Quiet.
    Hiss,
    /// A cat's scream. Loud enough to bring guards.
    Scream,
    /// A dog's growl. Quiet.
    Growl,
    /// A dog's bark. Loud enough to bring guards.
    Bark,
}

impl AnimalSound {
    /// Loudness at the source, on the same scale as [`NoiseKind::default_loudness`].
    pub fn loudness(self) -> f32 {
        match self {
            Self::Hiss => 0.4,
            Self::Scream => 1.8,
            Self::Growl => 0.3,
            Self::Bark => 1.5,
        }
    }
}

/// What an animal is doing. The kind is part of the state, so a cat can
/// never be in a dog state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimalState {
    /// A cat and its mood.
    Cat(CatState),
    /// A dog and its mood.
    Dog(DogState),
}

impl AnimalState {
    /// The kind of animal in this state.
    pub fn kind(self) -> AnimalKind {
        match self {
            Self::Cat(_) => AnimalKind::Cat,
            Self::Dog(_) => AnimalKind::Dog,
        }
    }
}

/// One animal's body, mood and memory. All of it is saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animal {
    /// Stable identifier.
    pub id: AnimalId,
    /// Name for the debug overlay and future dialogue ("Sir Pounce").
    pub name: String,
    /// Ground position, written back by the game after moving.
    pub pos: V3,
    /// Direction the animal looks, written back by the game.
    pub facing: V3,
    /// A cat's favourite spot or a dog's post. Cats flee here; dogs patrol
    /// around it and never chase farther than [`dog::LEASH`] from it.
    pub home: V3,
    /// Current state (and with it the kind of animal).
    pub state: AnimalState,
    /// Annoyance for a cat, suspicion for a dog, `0.0..=1.0`.
    pub agitation: f32,
    /// Current walking target (stroll point, patrol point or meat).
    pub target: Option<V3>,
    /// Seconds in the current state.
    pub state_timer: f32,
    /// Countdown or wait timer used by the current state.
    pub wait_timer: f32,
    /// Cat: seconds the player has stood still close by.
    pub still_timer: f32,
    /// Dog: where it last smelled, saw or heard something.
    pub last_known: Option<V3>,
    /// Dog: meat it could not reach and has given up on.
    pub ignored_meat: Vec<V3>,
    /// Dog: where it last saw the bodies it has already barked about, at
    /// most [`crate::ai::MAX_KNOWN_BODIES`], the newest last.
    pub known_bodies: Vec<V3>,
    /// Seeded generator for wandering, moods and subtitles.
    pub rng: SplitMix64,
}

impl Animal {
    /// A calm cat at `home`, facing [`V3::FORWARD`].
    pub fn cat(id: AnimalId, name: impl Into<String>, home: V3, seed: u64) -> Self {
        Self::new(
            id,
            name.into(),
            home,
            seed,
            AnimalState::Cat(CatState::Strolling),
        )
    }

    /// A calm dog at its post `home`, facing [`V3::FORWARD`].
    pub fn dog(id: AnimalId, name: impl Into<String>, home: V3, seed: u64) -> Self {
        Self::new(
            id,
            name.into(),
            home,
            seed,
            AnimalState::Dog(DogState::Patrolling),
        )
    }

    fn new(id: AnimalId, name: String, home: V3, seed: u64, state: AnimalState) -> Self {
        Self {
            id,
            name,
            pos: home,
            facing: V3::FORWARD,
            home,
            state,
            agitation: 0.0,
            target: None,
            state_timer: 0.0,
            wait_timer: 0.0,
            still_timer: 0.0,
            last_known: None,
            ignored_meat: Vec::new(),
            known_bodies: Vec::new(),
            rng: SplitMix64::new(seed),
        }
    }

    /// Cat or dog.
    pub fn kind(&self) -> AnimalKind {
        self.state.kind()
    }
}

/// What one animal can sense this tick. The game builds this per animal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AnimalPerception {
    /// Player position (any height; only the horizontal part is used).
    pub player_pos: V3,
    /// Player visibility from [`crate::stealth::player_visibility`].
    pub player_visibility: f32,
    /// How fast the player moves.
    pub player_motion: MotionState,
    /// Standing or crouched.
    pub player_stance: Stance,
    /// True when nothing solid lies between the animal and the player.
    /// Dogs also use it as "no wall in between" for the player's scent.
    pub line_of_sight: bool,
    /// The player bumped into this animal this tick.
    pub bumped: bool,
    /// Sounds this tick, each carrying its loudness as perceived at this
    /// animal (see [`crate::stealth::perceive`]).
    pub noises: Vec<NoiseEvent>,
    /// Meat this dog can smell (see [`meat_scent`]). Cats ignore meat.
    pub meat: Vec<V3>,
    /// Unconscious or dead people this dog can see or smell. Cats ignore them.
    pub bodies: Vec<V3>,
}

/// What the animal wants to do this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AnimalOutput {
    /// Point to walk or run to, if any.
    pub desired_move: Option<V3>,
    /// Movement speed (m/s).
    pub speed: f32,
    /// Point to look at, if any (otherwise look where you walk).
    pub face: Option<V3>,
    /// Sound to deliver to guards, if any.
    pub noise: Option<NoiseEvent>,
    /// Sound and subtitle to play, if any.
    pub emote: Option<AnimalEmote>,
    /// The dog is chewing the meat at this position: call [`chew_meat`].
    pub chewing: Option<V3>,
}

/// Advances the animal by `dt` seconds (negative `dt` counts as zero).
pub fn tick(animal: &mut Animal, perception: &AnimalPerception, dt: f32) -> AnimalOutput {
    let dt = dt.max(0.0);
    animal.state_timer += dt;
    match animal.state {
        AnimalState::Cat(state) => cat::think(animal, state, perception, dt),
        AnimalState::Dog(state) => dog::think(animal, state, perception, dt),
    }
}

/// True when the player at `player_pos` notices `animal`: in line of sight
/// and within [`ENCOUNTER_DISTANCE`]. Use it to trigger [`FirstEncounters::notice`].
pub fn noticed_by_player(animal: &Animal, player_pos: V3, line_of_sight: bool) -> bool {
    line_of_sight && flat_distance(animal.pos, player_pos) <= ENCOUNTER_DISTANCE
}

/// Scent strength `0.0..=1.0` at `distance` for a nose with `range`.
///
/// Falls off linearly to zero at `range`; a wall in between multiplies it by
/// [`SMELL_WALL_FACTOR`]. Light plays no part, so smell works in the dark.
pub fn smell_strength(distance: f32, through_wall: bool, range: f32) -> f32 {
    let open = clamp01(1.0 - distance / range);
    if through_wall {
        open * SMELL_WALL_FACTOR
    } else {
        open
    }
}

/// True when `a` and `b` are on the same floor: less than [`FLOOR_GAP`]
/// apart in height.
pub fn same_floor(a: V3, b: V3) -> bool {
    (a.y - b.y).abs() < FLOOR_GAP
}

/// True when meat at `a` and at `b` is the same piece: within
/// [`MEAT_MATCH_RADIUS`] on the ground and on the same floor.
pub fn same_piece(a: V3, b: V3) -> bool {
    flat_distance(a, b) <= MEAT_MATCH_RADIUS && same_floor(a, b)
}

/// How strongly the dog at `dog` smells meat at `meat`. The game puts meat
/// with a positive scent into [`AnimalPerception::meat`]. Meat on another
/// floor has no scent: the dog could not reach it anyway.
pub fn meat_scent(dog: V3, meat: V3, occ: &dyn Occlusion) -> f32 {
    if !same_floor(dog, meat) {
        return 0.0;
    }
    let lift = V3::new(0.0, SCENT_HEIGHT, 0.0);
    let blocked = occ.blocked(dog + lift, meat + lift);
    smell_strength(flat_distance(dog, meat), blocked, dog::MEAT_SMELL_RANGE)
}

/// A piece of meat on the floor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeatPiece {
    /// Where it lies.
    pub pos: V3,
    /// Seconds of chewing left.
    pub remaining: f32,
}

impl MeatPiece {
    /// A fresh piece with [`MEAT_CHEW_TIME`] of chewing in it.
    pub fn new(pos: V3) -> Self {
        Self {
            pos,
            remaining: MEAT_CHEW_TIME,
        }
    }

    /// Chews for `dt` seconds. Returns true when the piece is gone.
    pub fn chew(&mut self, dt: f32) -> bool {
        self.remaining = (self.remaining - dt.max(0.0)).max(0.0);
        self.remaining <= 0.0
    }
}

/// Chews the piece lying at `at` (from [`AnimalOutput::chewing`]) for `dt`
/// seconds and removes it when it is gone. Returns true when a piece was
/// finished. Two dogs on one piece finish it twice as fast.
pub fn chew_meat(pieces: &mut Vec<MeatPiece>, at: V3, dt: f32) -> bool {
    let Some(i) = pieces.iter().position(|m| same_piece(m.pos, at)) else {
        return false;
    };
    let finished = pieces[i].chew(dt);
    if finished {
        pieces.remove(i);
    }
    finished
}

/// Which animal kinds the player has met. Saved with the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FirstEncounters {
    /// The cat explanation was shown.
    pub met_cat: bool,
    /// The dog explanation was shown.
    pub met_dog: bool,
}

impl FirstEncounters {
    /// Records that the player met an animal of `kind`. Returns the mentor's
    /// explanation the first time per kind, and `None` after that.
    pub fn notice(&mut self, kind: AnimalKind) -> Option<&'static str> {
        let met = match kind {
            AnimalKind::Cat => &mut self.met_cat,
            AnimalKind::Dog => &mut self.met_dog,
        };
        (!std::mem::replace(met, true)).then(|| explanation(kind))
    }

    /// True once the player has met an animal of `kind`.
    pub fn has_met(self, kind: AnimalKind) -> bool {
        match kind {
            AnimalKind::Cat => self.met_cat,
            AnimalKind::Dog => self.met_dog,
        }
    }
}

/// The mentor's explanation for `kind`.
pub fn explanation(kind: AnimalKind) -> &'static str {
    match kind {
        AnimalKind::Cat => CAT_EXPLANATION,
        AnimalKind::Dog => DOG_EXPLANATION,
    }
}

fn flat_distance(a: V3, b: V3) -> f32 {
    (a - b).horizontal().len()
}

/// `v` moved to height `y`.
fn at_height(v: V3, y: f32) -> V3 {
    V3::new(v.x, y, v.z)
}

fn enter(a: &mut Animal, state: AnimalState) {
    a.state = state;
    a.state_timer = 0.0;
    a.wait_timer = 0.0;
    a.target = None;
}

fn sound(a: &Animal, s: AnimalSound) -> NoiseEvent {
    NoiseEvent::new(NoiseKind::Animal(s), a.pos)
}

fn emote(a: &mut Animal, kind: fn(u8) -> AnimalEmote) -> AnimalEmote {
    AnimalEmote::pick(kind, &mut a.rng)
}

/// Loudest noise at or above `threshold` whose kind passes `hears`.
fn loudest(
    p: &AnimalPerception,
    threshold: f32,
    hears: fn(NoiseKind) -> bool,
) -> Option<NoiseEvent> {
    p.noises
        .iter()
        .copied()
        .filter(|n| hears(n.kind) && n.loudness >= threshold)
        .max_by(|a, b| a.loudness.total_cmp(&b.loudness))
}

/// Seeded random point between `min` and `max` metres around `center`.
fn roam_point(center: V3, min: f32, max: f32, rng: &mut SplitMix64) -> V3 {
    let angle = rng.range_f32(0.0, TAU);
    let r = rng.range_f32(min, max);
    center + V3::new(angle.cos() * r, 0.0, angle.sin() * r)
}

#[cfg(test)]
mod tests;
