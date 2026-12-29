// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard brain: perception, suspicion, memory and a state machine.
//!
//! The brain is pure. The game gathers a [`Perception`] for each guard, calls
//! [`tick`], and applies the returned [`GuardOutput`] (movement, facing, voice
//! line, alarm shout). The game also writes the guard's new `pos` and
//! `facing` back after moving it.
//!
//! The guard never reads the player's position unless it has line of sight,
//! with one exception: in a fight the player within reach of the fight
//! counts as seen for a moment after the guard lost sight of him
//! ([`fight::SIGHT_MEMORY`]). Pursuit and search steer from remembered
//! positions only. Bodies count
//! too: a guard who bumps into the player feels him ([`Perception::bumped`]),
//! and one held up by another guard's body takes his goal as reached
//! sooner ([`Perception::held_for`]).

mod bark;
pub mod fight;
pub mod keep_away;
pub mod peg;

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

pub use self::bark::Bark;
pub use self::fight::{
    Arms, Block, Contact, Contender, Fight, FightCues, FightPhase, Grant, Micros, Weapon,
    WeaponBlow, share_tokens,
};
pub use self::keep_away::KeepAway;
use crate::body::GUARD_BLOW;
use crate::bow::BowState;
use crate::inventory::ArrowKind;
use crate::math::{V3, clamp01};
use crate::rng::SplitMix64;
use crate::stealth::NoiseEvent;

/// Suspicion at which a guard stops and looks.
pub const SUSPICIOUS_AT: f32 = 0.3;
/// Suspicion at which a guard walks over to check.
pub const INVESTIGATE_AT: f32 = 0.6;
/// Suspicion at which the threat counts as confirmed.
pub const CONFIRMED_AT: f32 = 1.0;
/// A suspicious guard calms down below this suspicion.
pub const CALM_AT: f32 = 0.1;
/// Most suspicion that noises alone can cause. Noise never confirms a threat.
pub const NOISE_SUSPICION_CAP: f32 = 0.9;
/// Suspicion added by a noise exactly at the hearing threshold.
pub const NOISE_GAIN: f32 = 0.35;
/// Largest error (metres) in where a barely audible noise seems to come from.
pub const NOISE_POSITION_ERROR: f32 = 1.5;
/// Horizontal distance at which a guard counts as arrived.
pub const ARRIVE_RADIUS: f32 = 0.5;
/// A guard held up by another guard's body counts as arrived this close:
/// his point may lie under the body that holds him.
pub const HELD_ARRIVE_RADIUS: f32 = ARRIVE_RADIUS + crate::body::BODY_CONTACT;
/// Seconds a guard held up by another guard's body waits before he counts
/// as arrived wherever he stands.
pub const HELD_WAIT: f32 = 3.0;
/// Seconds an investigating guard looks around at the spot before giving up.
pub const INVESTIGATE_LOOK_TIME: f32 = 4.0;
/// Seconds a searching guard pauses at each search point.
pub const SEARCH_PAUSE: f32 = 1.5;
/// Number of search points, including the last known position.
pub const SEARCH_POINT_COUNT: usize = 4;
/// Nearest distance of a random search point from the last known position.
pub const SEARCH_RADIUS_MIN: f32 = 2.0;
/// Farthest distance of a random search point from the last known position.
pub const SEARCH_RADIUS_MAX: f32 = 6.0;
/// Sighting strength needed to resume a chase during a search.
pub const REACQUIRE_SIGHT: f32 = 0.2;
/// Seconds a guard stays on guard before returning to routine.
pub const GUARDED_DURATION: f32 = 15.0;
/// Suspicion level while on guard after a search.
pub const GUARDED_SUSPICION: f32 = 0.5;
/// Seconds from a poison hit until the guard collapses.
pub const POISON_DELAY: f32 = 5.0;
/// An alert guard resists the blackjack when facing this much towards the threat
/// (cosine of the angle).
pub const KNOCKOUT_FACING_DOT: f32 = 0.3;
/// A body seen within this flat (x, z) distance of a known body, on the
/// same storey ([`BODY_MATCH_HEIGHT`]), is the same body.
pub const BODY_MATCH_RADIUS: f32 = 1.0;
/// Largest height difference (m) between a body seen and a known one that
/// still counts as the same body: less than one storey. A body on the
/// shoulder and the same body put down differ by 0.95 m.
pub const BODY_MATCH_HEIGHT: f32 = 1.5;
/// Most bodies a guard or a dog remembers; the oldest is forgotten first.
pub const MAX_KNOWN_BODIES: usize = 32;
/// Wound points at which a guard who is not unaware falls (combat design,
/// section 8).
pub const LETHAL_POINTS: u8 = 6;
/// Wound points of a sword slash.
pub const SLASH_POINTS: u8 = 3;
/// Wound points of a sword slash against mail ([`Tier::armoured`]).
pub const MAIL_SLASH_POINTS: u8 = 2;
/// Wound points of a sword thrust; mail does not turn it.
pub const THRUST_POINTS: u8 = 3;
/// Wound points of a broadhead or fire arrow in the body.
pub const BODY_ARROW_POINTS: u8 = 2;
/// Least draw power at which a broadhead or fire arrow wounds or kills a
/// guard who is not unaware; a weaker one glances off.
pub const WOUNDING_DRAW: f32 = 0.75;
/// Speed factor of a guard with wound points: he walks, runs and
/// approaches at three quarters of his speed.
pub const WOUNDED_PACE: f32 = 0.75;
/// Farthest flat distance (metres) a calm sentry walks from his nearest post
/// to look at something (Q74): a spot farther off sends him this far
/// towards it (see [`tethered`]).
pub const LURE_LEASH: f32 = 8.0;
/// Largest height difference (metres) between the floor under a lure (see
/// [`Perception::lure_floor`]) and the sentry's post nearest to it that
/// still counts as his floor: less than a storey.
pub const LURE_RISE: f32 = 2.0;
/// How far a sleeping guard sees, in metres: with his eyes shut he only
/// feels what is at his face ([`Guard::asleep`]).
pub const SLEEPER_VIEW: f32 = 1.0;
/// A blow comes from behind a guard when the direction to the attacker,
/// on the ground, meets his facing at a dot product below this (more than
/// about 102° from where he looks).
pub const BEHIND_DOT: f32 = -0.2;

/// What a guard currently believes and does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AwarenessState {
    /// Patrolling.
    #[default]
    Routine,
    /// Noticed something odd; standing and looking.
    Suspicious,
    /// Walking to the odd spot.
    Investigating,
    /// Threat confirmed; reacting.
    Alerted,
    /// Chasing a visible intruder.
    Pursuit,
    /// Lost the intruder; checking nearby spots.
    Searching,
    /// Standing watch after a search.
    Guarded,
    /// Knocked out.
    Unconscious,
    /// Dead.
    Dead,
}

impl AwarenessState {
    /// Unconscious or dead.
    pub fn is_incapacitated(self) -> bool {
        matches!(self, Self::Unconscious | Self::Dead)
    }

    /// Actively hunting an intruder (alerted, pursuing or searching).
    pub fn is_alert(self) -> bool {
        matches!(self, Self::Alerted | Self::Pursuit | Self::Searching)
    }
}

/// Tunable senses and reactions of one guard. Difficulty changes these, never
/// what the guard is allowed to know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardParams {
    /// Farthest sighting distance (metres).
    pub view_distance: f32,
    /// Full width of the view cone (degrees).
    pub fov_deg: f32,
    /// Quietest perceived loudness the guard reacts to.
    pub hearing_threshold: f32,
    /// Suspicion gained per second at full sighting strength.
    pub suspicion_rise: f32,
    /// Suspicion lost per second without stimulus.
    pub suspicion_decay: f32,
    /// Seconds between confirming a threat and acting on it.
    pub reaction_delay: f32,
    /// Longest search (seconds).
    pub search_duration: f32,
    /// Distance (metres) at which this guard hears a colleague's alarm call.
    pub alert_call_radius: f32,
    /// Patrol and investigation speed (m/s).
    pub walk_speed: f32,
    /// Chase speed (m/s).
    pub run_speed: f32,
    /// Seconds spent at each patrol point.
    pub patrol_wait: f32,
}

impl Default for GuardParams {
    fn default() -> Self {
        Self {
            view_distance: 18.0,
            fov_deg: 110.0,
            hearing_threshold: 0.12,
            suspicion_rise: 1.2,
            suspicion_decay: 0.08,
            reaction_delay: 0.6,
            search_duration: 25.0,
            alert_call_radius: 15.0,
            walk_speed: 1.4,
            run_speed: 3.8,
            patrol_wait: 2.0,
        }
    }
}

/// How well an employer pays, which decides a guard's gear. The game
/// reads it from the guard's look and hands it to [`hit_by_sword`]; it is
/// not part of [`Guard`] and not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    /// A peasant watchman: shirt, wool vest, a club and a lantern.
    Watchman,
    /// Town militia: quilted gambeson, gloves, boots and a sword.
    Militia,
    /// A professional guard: gambeson, surcoat, mail, plates and a sword.
    Professional,
}

impl Tier {
    /// Every tier, poorest first.
    pub const ALL: [Self; 3] = [Self::Watchman, Self::Militia, Self::Professional];

    /// Wears a quilted gambeson (otherwise a linen shirt and a wool vest).
    pub fn gambeson(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears leather gloves.
    pub fn gloves(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Carries a sword in a scabbard (otherwise a club).
    pub fn sword(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears knee boots with cuffs (otherwise shoes and leg wraps).
    pub fn boots(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears a surcoat over the gambeson, mail and iron plates. Mail turns
    /// part of a slash ([`MAIL_SLASH_POINTS`]).
    pub fn armoured(self) -> bool {
        matches!(self, Self::Professional)
    }
}

/// The two sword blows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwordBlow {
    /// A cut across.
    Slash,
    /// A stab with the point.
    Thrust,
}

/// Where an arrow meets a guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitZone {
    /// The head sphere.
    Head,
    /// The body sphere.
    Body,
}

/// What a guard saw of the player at the moment of a hit: the sighting
/// strength of [`sees_player`] and whether a bump gave it. The game keeps
/// it from the guard's last tick; it is not saved, and a load starts it
/// unseen (the default).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sight {
    /// Sighting strength, `0.0..=1.0`.
    pub strength: f32,
    /// The strength came with a bump ([`Perception::bumped`]).
    pub bumped: bool,
}

/// Stable identifier of a guard in a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GuardId(pub u32);

/// One guard's body state, memory and brain. All of it is saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Guard {
    /// Stable identifier.
    pub id: GuardId,
    /// Position of the guard's eyes, written back by the game after moving.
    /// Must use the same height reference as [`Perception::player_pos`]
    /// (eye height for both): the view cone is 3D; the catch is measured on
    /// the ground (see [`Perception::player_rise`]).
    pub pos: V3,
    /// Direction the guard looks, written back by the game.
    pub facing: V3,
    /// Current state.
    pub state: AwarenessState,
    /// Confidence that something is wrong, `0.0..=1.0`.
    pub suspicion: f32,
    /// Where the guard last perceived the threat (seen, heard or told).
    pub last_known: Option<V3>,
    /// Patrol points, visited in order and looping.
    pub patrol: Vec<V3>,
    /// Index of the current patrol point.
    pub patrol_index: usize,
    /// Seconds waited at the current patrol, investigation or search point.
    pub wait_timer: f32,
    /// Seconds spent in the current state.
    pub state_timer: f32,
    /// Points to check while searching.
    pub search_points: Vec<V3>,
    /// Index of the current search point.
    pub search_index: usize,
    /// Seconds until poison takes effect, if poisoned.
    pub poison_timer: Option<f32>,
    /// Wound points taken; he falls at [`LETHAL_POINTS`], and above 0 he
    /// moves at [`WOUNDED_PACE`].
    pub points: u8,
    /// Where this guard last saw the bodies he has already reacted to, at
    /// most [`MAX_KNOWN_BODIES`], the newest last.
    pub known_bodies: Vec<V3>,
    /// Voice line to say on the next tick (after being hit).
    pub pending_bark: Option<Bark>,
    /// Shout an alarm on the next tick.
    pub pending_shout: bool,
    /// Senses and reactions.
    pub params: GuardParams,
    /// Seeded generator for voice lines, search points, hearing error and
    /// the pauses of a fight.
    pub rng: SplitMix64,
    /// His fight with the player, while he hunts him at close quarters
    /// (combat design 6.2); his state stays [`AwarenessState::Pursuit`].
    pub fight: Option<Fight>,
    /// He has shouted the alarm in this hunt (D21): a hunt runs from his
    /// alert until he is back on his round, and gives one shout.
    pub shouted: bool,
    /// His keep away, the clock of his hunt and his give-up mark (combat
    /// design 6.4, plan D10; see [`keep_away`]).
    pub away: KeepAway,
}

impl Guard {
    /// A calm guard with default parameters, facing [`V3::FORWARD`].
    pub fn new(id: GuardId, pos: V3, patrol: Vec<V3>, seed: u64) -> Self {
        Self {
            id,
            pos,
            facing: V3::FORWARD,
            state: AwarenessState::Routine,
            suspicion: 0.0,
            last_known: None,
            patrol,
            patrol_index: 0,
            wait_timer: 0.0,
            state_timer: 0.0,
            search_points: Vec::new(),
            search_index: 0,
            poison_timer: None,
            points: 0,
            known_bodies: Vec::new(),
            pending_bark: None,
            pending_shout: false,
            params: GuardParams::default(),
            rng: SplitMix64::new(seed),
            fight: None,
            shouted: false,
            away: KeepAway::default(),
        }
    }

    /// Sleeps: his eyes reach only [`SLEEPER_VIEW`]. The view is saved,
    /// so a load keeps it.
    pub fn asleep(&self) -> bool {
        (self.params.view_distance - SLEEPER_VIEW).abs() < f32::EPSILON
    }
}

/// What one guard can sense this tick. The game builds this per guard.
// Independent yes-or-no senses (line of sight, bump, sentry, floor cut off),
// not the states of one machine, so an enum would not fit.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Perception {
    /// Player position at eye height (same reference as [`Guard::pos`]).
    /// Only used when `line_of_sight` is true, or in a fight while the
    /// player still counts as seen ([`fight::SIGHT_MEMORY`]).
    pub player_pos: V3,
    /// Player visibility from [`crate::stealth::player_visibility`].
    pub player_visibility: f32,
    /// True when nothing solid lies between the guard's eyes and the player.
    pub line_of_sight: bool,
    /// Sounds this tick, each carrying its loudness *as perceived at this
    /// guard* (see [`crate::stealth::perceive`]). The guard ignores those
    /// below its own hearing threshold.
    pub noises: Vec<NoiseEvent>,
    /// Positions of colleagues shouting an alarm this tick.
    pub allies_calling: Vec<V3>,
    /// Positions of unconscious or dead people this guard can see.
    pub bodies_seen: Vec<V3>,
    /// Height of the player's feet above the guard's (negative: below),
    /// the player's taken where he last stood on the ground. With the
    /// distance on the ground it decides whether a blow reaches (see
    /// [`crate::body::Reach`]).
    pub player_rise: f32,
    /// The player's body cut a step of the guard short a moment ago: the
    /// guard sees him at full strength while he has a line of sight, in any
    /// light, at any distance and in any direction.
    pub bumped: bool,
    /// Seconds in a row another guard's body has cut this guard's steps
    /// short (0 when free). A held guard counts as arrived within
    /// [`HELD_ARRIVE_RADIUS`], and anywhere after [`HELD_WAIT`].
    pub held_for: f32,
    /// The guard is a sentry (Q74): on his round he walks over to look at
    /// a [`Perception::lure`], and while calm he looks no farther than
    /// [`LURE_LEASH`] from his posts.
    pub sentry: bool,
    /// Where the loudest lure that the guard heard in the open landed this
    /// tick: a noise of a kind that lures
    /// ([`crate::stealth::NoiseKind::is_lure`]), at or above his hearing
    /// threshold, with nothing solid between. Only a sentry acts on it.
    pub lure: Option<V3>,
    /// Height of the floor under [`Perception::lure`], when the level knows
    /// one there: a lure on a wall counts on the floor beside the wall. With
    /// none, the lure's own height counts.
    pub lure_floor: Option<f32>,
    /// The player's velocity in m/s. A fighting guard reads how fast the
    /// player backs away from him.
    pub player_velocity: V3,
    /// The player's bow: drawing it or holding it at full draw counts as
    /// drawn (design 4.6); idle when it is slack or not in hand.
    pub player_bow: BowState,
    /// The place round the player that the guard makes for in his
    /// stand-off, from the game (design 6.3; [`fight::places`]): he winds up
    /// only within [`fight::PLACE_TOLERANCE`] of it. None where the game
    /// gives no place: he holds the stand-off in front of the player.
    pub place: Option<V3>,
    /// No free cell of the guard's floor, joined to his own, reaches the
    /// player (the floor query of keep away, plan D10): the game asks it for
    /// an armed guard who hunts or holds the give-up mark, and leaves it
    /// false otherwise and where it has no grid. The height band of his blow
    /// is the brain's own check ([`keep_away::can_fight`]).
    pub cut_off: bool,
}

/// What the guard wants to do this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GuardOutput {
    /// Point to walk or run to, if any.
    pub desired_move: Option<V3>,
    /// Movement speed (m/s).
    pub speed: f32,
    /// Point to look at, if any (otherwise look where you walk).
    pub face: Option<V3>,
    /// Voice line to play and subtitle.
    pub bark: Option<Bark>,
    /// The guard shouts an alarm; deliver its position to nearby guards'
    /// `allies_calling` next tick.
    pub shout_alert: bool,
    /// The boundaries his blow reached in this step.
    pub fight: FightCues,
    /// He began to keep away in this step: the game may move his keep-away
    /// point to a hiding place ([`keep_away::hide_at`]).
    pub hide: bool,
}

/// Result of hitting a guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HitOutcome {
    /// The guard died.
    Killed,
    /// The guard was knocked unconscious.
    KnockedOut,
    /// The guard is hurt and now alerted.
    Wounded,
    /// The guard will collapse after [`POISON_DELAY`].
    Poisoned,
    /// The guard is startled and looks for the source.
    Startled,
    /// Nothing happened (already down).
    NoEffect,
    /// The guard parried a melee blow (combat design 6.3, "Openings").
    Parried,
}

/// Sighting strength `0.0..=1.0`.
///
/// Zero without line of sight, beyond view distance or outside the view cone.
/// Otherwise grows with player visibility and closeness: a lit player close
/// by gives 1.0, a dark player far away gives almost nothing.
pub fn sees_player(guard: &Guard, perception: &Perception) -> f32 {
    if !perception.line_of_sight {
        return 0.0;
    }
    if perception.bumped {
        return 1.0;
    }
    let to_player = perception.player_pos - guard.pos;
    let distance = to_player.len();
    if distance > guard.params.view_distance {
        return 0.0;
    }
    let cos_half_fov = (guard.params.fov_deg.to_radians() * 0.5).cos();
    if guard.facing.normalize().dot(to_player.normalize()) < cos_half_fov {
        return 0.0;
    }
    let proximity = 1.0 - distance / guard.params.view_distance;
    clamp01(2.0 * clamp01(perception.player_visibility) * proximity)
}

/// Speed factor of the guard's wounds: [`WOUNDED_PACE`] once he has
/// taken points, else 1.
pub fn pace(guard: &Guard) -> f32 {
    if guard.points > 0 { WOUNDED_PACE } else { 1.0 }
}

/// Advances an unarmed guard who holds no token by `dt` seconds (see
/// [`tick_armed`]).
pub fn tick(guard: &mut Guard, perception: &Perception, dt: f32) -> GuardOutput {
    tick_armed(guard, perception, Arms::default(), dt)
}

/// The guard as [`share_tokens`] sees him at the start of a step of `dt`
/// seconds, judged from what he senses in it: his fight phase while he is
/// on his feet; how long he will have been ready by the end of the step
/// when he is ready in it (armed, in his stand-off past his pause, which a
/// drawn bow within [`fight::BOW_THREAT_RANGE`] cuts to nothing, with the
/// player within his reach and counted as seen, as the tick counts him);
/// and when his strike reaches its contact in it.
pub fn contender(guard: &Guard, perception: &Perception, weapon: Weapon, dt: f32) -> Contender {
    let fight = guard.fight.filter(|_| !guard.state.is_incapacitated());
    let dt = fight::secs_to_micros(dt);
    let in_reach = GUARD_BLOW.reaches(
        flat_distance(guard.pos, perception.player_pos),
        perception.player_rise,
    );
    let seen = fight::in_view(guard, perception, sees_player(guard, perception), dt);
    let at_place = perception
        .place
        .is_none_or(|place| flat_distance(guard.pos, place) <= fight::PLACE_TOLERANCE);
    let able = weapon.armed() && in_reach && seen && at_place;
    let pause = |f: &Fight| {
        if fight::bow_threat(guard, perception) {
            0
        } else {
            f.pause
        }
    };
    // His pause waits while he flinches, and he is not ready before the
    // flinch has ended, also with no pause at a drawn bow (design 6.3).
    let ready = fight
        .filter(|f| able && f.phase == FightPhase::StandOff)
        .and_then(|f| {
            let runs = dt.checked_sub(f.hurt.flinch)?;
            f.elapsed.saturating_add(runs).checked_sub(pause(&f))
        });
    let done = fight
        .filter(|f| f.phase == FightPhase::Strike)
        .map(|f| fight::STRIKE.saturating_sub(f.elapsed))
        .filter(|rest| *rest <= dt);
    Contender {
        id: guard.id,
        phase: fight.map(|f| f.phase),
        ready,
        done,
        blow_age: fight.and_then(|f| f.blow_age()),
    }
}

/// Advances the guard by `dt` seconds, with the weapon and the token of
/// `arms` (see [`fight`]). His wounds slow him ([`pace`]), except in
/// his stand-off and in his step after the player in a wind-up or a
/// strike (design 6.2).
pub fn tick_armed(guard: &mut Guard, perception: &Perception, arms: Arms, dt: f32) -> GuardOutput {
    let mut out = think(guard, perception, arms, dt);
    let unhurried = |f: Fight| {
        f.phase.holds_token() || matches!(f.phase, FightPhase::StandOff | FightPhase::Stagger)
    };
    if !guard.fight.is_some_and(unhurried) {
        out.speed *= pace(guard);
    }
    out.bark = out.bark.or_else(|| guard.pending_bark.take());
    out.shout_alert |= std::mem::take(&mut guard.pending_shout);
    out
}

fn think(g: &mut Guard, p: &Perception, arms: Arms, dt: f32) -> GuardOutput {
    if g.state.is_incapacitated() || poison_takes_effect(g, dt) {
        return GuardOutput::default();
    }
    g.state_timer += dt;
    let step = fight::secs_to_micros(dt);
    keep_away::tick_clock(g, step);
    // The give-up mark hides a player he cannot fight (D10 e).
    let sight = keep_away::masked_sight(g, p, arms.weapon, sees_player(g, p), step);
    let heard = loudest_heard(g, p);
    let call = nearest_call(g, p);
    // A guard who is already raising the alarm or giving chase only
    // remembers the body: a second alarm would hold up the chase.
    if let Some(body) = notice_bodies(g, p)
        && !matches!(g.state, AwarenessState::Alerted | AwarenessState::Pursuit)
    {
        return found_body(g, body);
    }
    match g.state {
        AwarenessState::Alerted => alerted(g, p, sight),
        AwarenessState::Pursuit => pursuit(g, p, sight, arms, dt),
        AwarenessState::Searching => searching(g, p, sight, heard, arms.weapon, dt),
        _ => calm(g, p, sight, heard, call, dt),
    }
}

/// Moves the guard into `state`; whatever fight he had ends.
fn enter(g: &mut Guard, state: AwarenessState) {
    g.state = state;
    g.fight = None;
    g.state_timer = 0.0;
    g.wait_timer = 0.0;
}

fn incapacitate(g: &mut Guard, state: AwarenessState) {
    enter(g, state);
    g.away = KeepAway::default();
    g.suspicion = 0.0;
    g.poison_timer = None;
    g.pending_bark = None;
    g.pending_shout = false;
}

fn say(g: &mut Guard, kind: fn(u8) -> Bark) -> Bark {
    Bark::pick(kind, &mut g.rng)
}

fn flat_distance(a: V3, b: V3) -> f32 {
    (a - b).horizontal().len()
}

fn poison_takes_effect(g: &mut Guard, dt: f32) -> bool {
    let Some(left) = g.poison_timer else {
        return false;
    };
    let left = left - dt;
    if left > 0.0 {
        g.poison_timer = Some(left);
        return false;
    }
    incapacitate(g, AwarenessState::Dead);
    true
}

/// Loudest audible noise, with a seeded position error that shrinks as the
/// noise gets louder.
fn loudest_heard(g: &mut Guard, p: &Perception) -> Option<(V3, f32)> {
    let threshold = g.params.hearing_threshold;
    let noise = p
        .noises
        .iter()
        .filter(|n| n.loudness >= threshold)
        .max_by(|a, b| a.loudness.total_cmp(&b.loudness))?;
    let error = NOISE_POSITION_ERROR * (1.0 - clamp01(noise.loudness));
    let angle = g.rng.range_f32(0.0, TAU);
    let r = g.rng.next_f32() * error;
    let offset = V3::new(angle.cos() * r, 0.0, angle.sin() * r);
    Some((noise.pos + offset, noise.loudness))
}

fn nearest_call(g: &Guard, p: &Perception) -> Option<V3> {
    p.allies_calling
        .iter()
        .copied()
        .filter(|c| c.distance(g.pos) <= g.params.alert_call_radius)
        .min_by(|a, b| a.distance(g.pos).total_cmp(&b.distance(g.pos)))
}

/// Remembers every body in view and returns the first new one.
fn notice_bodies(g: &mut Guard, p: &Perception) -> Option<V3> {
    remember_bodies(&mut g.known_bodies, &p.bodies_seen)
}

/// True when a body seen at `seen` can be the known body at `known`.
pub fn same_body(known: V3, seen: V3) -> bool {
    flat_distance(known, seen) <= BODY_MATCH_RADIUS && (known.y - seen.y).abs() <= BODY_MATCH_HEIGHT
}

/// Index of the known body nearest to `seen` that can be the same body.
fn matching_body(known: &[V3], seen: V3) -> Option<usize> {
    known
        .iter()
        .enumerate()
        .filter(|(_, k)| same_body(**k, seen))
        .min_by(|(_, a), (_, b)| a.distance(seen).total_cmp(&b.distance(seen)))
        .map(|(i, _)| i)
}

/// Moves the known body that `from` matches, if there is one, to `to`: for a
/// body somebody watched being moved further than [`BODY_MATCH_RADIUS`] at
/// once, for example lifted at arm's length.
pub fn move_known_body(known: &mut [V3], from: V3, to: V3) {
    if let Some(i) = matching_body(known, from) {
        known[i] = to;
    }
}

/// Adds the bodies in view (`seen`) to the memory `known` of a guard or a
/// dog, at most [`MAX_KNOWN_BODIES`], and returns the first new one.
///
/// Each body is matched against the memory as it was before this look, so
/// the order of `seen` does not matter. A known body that moves while
/// somebody watches (the player carries it) takes its entry along, so it
/// stays the same body.
pub fn remember_bodies(known: &mut Vec<V3>, seen: &[V3]) -> Option<V3> {
    let before = known.clone();
    let mut new = None;
    for &body in seen {
        let Some(i) = matching_body(&before, body) else {
            known.push(body);
            new = new.or(Some(body));
            continue;
        };
        // A body carried past one on the floor does not take its place.
        let distance = before[i].distance(body);
        if seen.iter().all(|b| before[i].distance(*b) >= distance) {
            known[i] = body;
        }
    }
    let excess = known.len().saturating_sub(MAX_KNOWN_BODIES);
    known.drain(..excess);
    new
}

/// A guard who finds a body is alerted and shouts, inside a hunt too: only
/// the calls of a first stand-off and of keep away are held back by an
/// earlier shout (D21).
fn found_body(g: &mut Guard, body: V3) -> GuardOutput {
    if !g.state.is_alert() {
        keep_away::begin_hunt(g);
    }
    g.shouted = true;
    g.last_known = Some(body);
    g.suspicion = 1.0;
    enter(g, AwarenessState::Alerted);
    GuardOutput {
        face: Some(body),
        bark: Some(say(g, Bark::BodyFound)),
        shout_alert: true,
        ..GuardOutput::default()
    }
}

fn update_suspicion(g: &mut Guard, p: &Perception, sight: f32, heard: Option<(V3, f32)>, dt: f32) {
    let mut s = g.suspicion;
    if let Some((pos, loudness)) = heard {
        let bumped =
            (s + NOISE_GAIN * loudness / g.params.hearing_threshold).min(NOISE_SUSPICION_CAP);
        s = s.max(bumped);
        g.last_known = Some(pos);
    }
    if sight > 0.0 {
        s += sight * g.params.suspicion_rise * dt;
        g.last_known = Some(p.player_pos);
    } else if heard.is_none() {
        s -= g.params.suspicion_decay * dt;
    }
    g.suspicion = clamp01(s);
}

/// An investigating guard whose last known point a glimpse moved away
/// from where he stands (`looked_for` before it) walks there and starts
/// his look around afresh; a glimpse within reach of where he stands lets
/// his look run on. Other states keep their wait (a patrol post's).
fn follow_glimpse(g: &mut Guard, looked_for: Option<V3>) {
    let moved =
        g.last_known != looked_for && g.last_known.is_some_and(|lk| !arrived(g.pos, lk, 0.0));
    if moved && g.state == AwarenessState::Investigating {
        g.wait_timer = 0.0;
    }
}

/// Routine, Suspicious, Investigating and Guarded.
fn calm(
    g: &mut Guard,
    p: &Perception,
    sight: f32,
    heard: Option<(V3, f32)>,
    call: Option<V3>,
    dt: f32,
) -> GuardOutput {
    if let Some(caller) = call {
        // Called by a colleague, he begins a hunt without a shout of his own.
        // One who had given up already called for this thief: he does not
        // call again, or guards in earshot would wake each other for ever.
        g.shouted = g.away.mark.is_some();
        keep_away::begin_hunt(g);
        g.last_known = Some(caller);
        g.suspicion = 1.0;
        enter(g, AwarenessState::Alerted);
        return GuardOutput {
            face: Some(caller),
            bark: Some(say(g, Bark::AllyCall)),
            ..GuardOutput::default()
        };
    }
    let looked_for = g.last_known;
    update_suspicion(g, p, sight, heard, dt);
    follow_glimpse(g, looked_for);
    if g.suspicion >= CONFIRMED_AT {
        keep_away::begin_hunt(g);
        g.shouted = true;
        enter(g, AwarenessState::Alerted);
        return GuardOutput {
            face: g.last_known,
            bark: Some(say(g, Bark::Alerted)),
            shout_alert: true,
            ..GuardOutput::default()
        };
    }
    match g.state {
        AwarenessState::Routine => routine(g, p, dt),
        AwarenessState::Suspicious => suspicious(g, p),
        AwarenessState::Investigating => investigating(g, p, heard.is_some(), dt),
        _ => guarded(g),
    }
}

fn routine(g: &mut Guard, p: &Perception, dt: f32) -> GuardOutput {
    if g.suspicion >= INVESTIGATE_AT {
        return begin_investigating(g, p.sentry);
    }
    if let Some(out) = follow_lure(g, p) {
        return out;
    }
    if g.suspicion >= SUSPICIOUS_AT {
        enter(g, AwarenessState::Suspicious);
        return GuardOutput {
            face: g.last_known,
            bark: Some(say(g, Bark::Suspicious)),
            ..GuardOutput::default()
        };
    }
    patrol(g, p.held_for, dt)
}

/// The post of `posts` nearest to `spot` on the ground.
fn nearest_post(posts: &[V3], spot: V3) -> Option<V3> {
    posts
        .iter()
        .copied()
        .min_by(|a, b| flat_distance(*a, spot).total_cmp(&flat_distance(*b, spot)))
}

/// Where a sentry with the posts `posts` looks for something at `spot`:
/// the spot itself within [`LURE_LEASH`] of the post nearest to it, else
/// the point that far from that post towards it, on the post's floor. With
/// no posts, the spot.
pub fn tethered(posts: &[V3], spot: V3) -> V3 {
    let Some(post) = nearest_post(posts, spot) else {
        return spot;
    };
    let offset = (spot - post).horizontal();
    if offset.len() <= LURE_LEASH {
        spot
    } else {
        post + offset.normalize().scale(LURE_LEASH)
    }
}

/// Flat distance from `p` to the straight walk from `a` to `b`.
fn flat_to_walk(p: V3, a: V3, b: V3) -> f32 {
    let ab = (b - a).horizontal();
    let ap = (p - a).horizontal();
    let len2 = ab.dot(ab);
    let t = if len2 > 0.0 {
        clamp01(ap.dot(ab) / len2)
    } else {
        0.0
    };
    (ap - ab.scale(t)).len()
}

/// True when `pos` is on the round through `posts`: within
/// [`ARRIVE_RADIUS`] of a post or of the straight walk from one post to
/// the next.
fn on_round(posts: &[V3], pos: V3) -> bool {
    let next = posts.iter().cycle().skip(1);
    posts
        .iter()
        .zip(next)
        .any(|(a, b)| flat_to_walk(pos, *a, *b) <= ARRIVE_RADIUS)
}

/// A sentry on his round who heard a lure on his floor (judged by the
/// floor under it, [`Perception::lure_floor`]) walks over to look (Q74), as a guard does whose suspicion reaches [`INVESTIGATE_AT`]. Off
/// his round, on the way back from the last lure, a lure only turns him.
fn follow_lure(g: &mut Guard, p: &Perception) -> Option<GuardOutput> {
    let lure = p.lure.filter(|_| p.sentry)?;
    let post = nearest_post(&g.patrol, lure)?;
    let floor = p.lure_floor.unwrap_or(lure.y);
    if !on_round(&g.patrol, g.pos) || (floor - post.y).abs() > LURE_RISE {
        return None;
    }
    g.last_known = Some(lure);
    g.suspicion = g.suspicion.max(INVESTIGATE_AT);
    Some(begin_investigating(g, true))
}

/// True when a guard at `pos` has reached `target`. A guard held up by
/// another guard's body for `held_for` seconds gets one body's width more,
/// and after [`HELD_WAIT`] counts as arrived wherever he stands.
fn arrived(pos: V3, target: V3, held_for: f32) -> bool {
    let distance = flat_distance(pos, target);
    distance <= ARRIVE_RADIUS
        || (held_for > 0.0 && distance <= HELD_ARRIVE_RADIUS)
        || held_for >= HELD_WAIT
}

/// True when the guard is at `target`: he has begun to wait there, or he
/// has arrived (see [`arrived`]).
fn at_point(g: &Guard, target: V3, held_for: f32) -> bool {
    g.wait_timer > 0.0 || arrived(g.pos, target, held_for)
}

fn patrol(g: &mut Guard, held_for: f32, dt: f32) -> GuardOutput {
    let Some(&target) = g.patrol.get(g.patrol_index % g.patrol.len().max(1)) else {
        return GuardOutput::default();
    };
    if !at_point(g, target, held_for) {
        return GuardOutput {
            desired_move: Some(target),
            speed: g.params.walk_speed,
            ..GuardOutput::default()
        };
    }
    g.wait_timer += dt;
    if g.wait_timer >= g.params.patrol_wait {
        // The index may come from a save: wrap it before stepping on.
        g.patrol_index = (g.patrol_index % g.patrol.len() + 1) % g.patrol.len();
        g.wait_timer = 0.0;
    }
    GuardOutput::default()
}

/// Where an investigating guard goes: his last known point, for a sentry
/// no farther than [`LURE_LEASH`] from his posts (see [`tethered`]).
fn look_spot(g: &Guard, spot: V3, sentry: bool) -> V3 {
    if sentry {
        tethered(&g.patrol, spot)
    } else {
        spot
    }
}

fn begin_investigating(g: &mut Guard, sentry: bool) -> GuardOutput {
    enter(g, AwarenessState::Investigating);
    GuardOutput {
        desired_move: g.last_known.map(|lk| look_spot(g, lk, sentry)),
        speed: g.params.walk_speed,
        bark: Some(say(g, Bark::Investigating)),
        ..GuardOutput::default()
    }
}

fn stand_down(g: &mut Guard) -> GuardOutput {
    enter(g, AwarenessState::Routine);
    g.suspicion = 0.0;
    g.last_known = None;
    GuardOutput {
        bark: Some(say(g, Bark::BackToRoutine)),
        ..GuardOutput::default()
    }
}

fn suspicious(g: &mut Guard, p: &Perception) -> GuardOutput {
    if g.suspicion >= INVESTIGATE_AT {
        return begin_investigating(g, p.sentry);
    }
    if let Some(out) = follow_lure(g, p) {
        return out;
    }
    if g.suspicion < CALM_AT {
        return stand_down(g);
    }
    GuardOutput {
        face: g.last_known,
        ..GuardOutput::default()
    }
}

/// Investigation ends after looking around at the spot, or after
/// `search_duration` in total even if the spot cannot be reached.
fn investigating(g: &mut Guard, p: &Perception, heard_something: bool, dt: f32) -> GuardOutput {
    if g.state_timer >= g.params.search_duration {
        return give_up_investigation(g);
    }
    if heard_something {
        g.wait_timer = 0.0;
    }
    let target = look_spot(g, g.last_known.unwrap_or(g.pos), p.sentry);
    if !at_point(g, target, p.held_for) {
        return GuardOutput {
            desired_move: Some(target),
            speed: g.params.walk_speed,
            ..GuardOutput::default()
        };
    }
    g.wait_timer += dt;
    if g.wait_timer >= INVESTIGATE_LOOK_TIME {
        return give_up_investigation(g);
    }
    GuardOutput::default()
}

fn give_up_investigation(g: &mut Guard) -> GuardOutput {
    enter(g, AwarenessState::Routine);
    g.suspicion = 0.0;
    g.last_known = None;
    GuardOutput {
        bark: Some(say(g, Bark::SearchGiveUp)),
        ..GuardOutput::default()
    }
}

fn guarded(g: &mut Guard) -> GuardOutput {
    if g.state_timer >= GUARDED_DURATION {
        return stand_down(g);
    }
    GuardOutput {
        face: g.last_known,
        ..GuardOutput::default()
    }
}

fn alerted(g: &mut Guard, p: &Perception, sight: f32) -> GuardOutput {
    if sight > 0.0 {
        g.last_known = Some(p.player_pos);
    }
    if g.state_timer < g.params.reaction_delay {
        return GuardOutput {
            face: g.last_known,
            ..GuardOutput::default()
        };
    }
    if sight >= REACQUIRE_SIGHT {
        return start_pursuit(g, p);
    }
    if let Some(center) = g.last_known {
        return begin_search(g, center);
    }
    enter(g, AwarenessState::Guarded);
    g.suspicion = GUARDED_SUSPICION;
    GuardOutput::default()
}

fn start_pursuit(g: &mut Guard, p: &Perception) -> GuardOutput {
    enter(g, AwarenessState::Pursuit);
    let mut out = pursue(g, p);
    out.bark = Some(say(g, Bark::Spotted));
    out
}

fn pursue(g: &mut Guard, p: &Perception) -> GuardOutput {
    g.last_known = Some(p.player_pos);
    GuardOutput {
        desired_move: Some(p.player_pos),
        speed: g.params.run_speed,
        face: Some(p.player_pos),
        ..GuardOutput::default()
    }
}

/// A pursuing guard who keeps away holds back (see [`keep_away`]); one
/// who counts the player as seen fights or pursues him, unless he cannot
/// fight him, and else searches where he last saw him.
fn pursuit(g: &mut Guard, p: &Perception, sight: f32, arms: Arms, dt: f32) -> GuardOutput {
    let step = fight::secs_to_micros(dt);
    if let Some(point) = g.away.point {
        if let Some(out) = keep_away::hold(g, p, point, sight, arms.weapon, step) {
            return out;
        }
    } else if fight::in_view(g, p, sight, step)
        && let Some(out) = keep_away::cut_off(g, p, arms.weapon, step)
    {
        return out;
    }
    if fight::in_view(g, p, sight, step) {
        return fight::engage(g, p, sight, arms, dt);
    }
    let center = g.last_known.unwrap_or(g.pos);
    let mut out = begin_search(g, center);
    out.bark = Some(say(g, Bark::LostTarget));
    out
}

/// Seeded search points: `center` first, then random spots around it.
pub fn search_points(center: V3, rng: &mut SplitMix64) -> Vec<V3> {
    std::iter::once(center)
        .chain((1..SEARCH_POINT_COUNT).map(|_| {
            let angle = rng.range_f32(0.0, TAU);
            let r = rng.range_f32(SEARCH_RADIUS_MIN, SEARCH_RADIUS_MAX);
            center + V3::new(angle.cos() * r, 0.0, angle.sin() * r)
        }))
        .collect()
}

fn begin_search(g: &mut Guard, center: V3) -> GuardOutput {
    enter(g, AwarenessState::Searching);
    g.away.cut_off = 0;
    g.search_points = search_points(center, &mut g.rng);
    g.search_index = 0;
    GuardOutput {
        desired_move: Some(center),
        speed: g.params.run_speed,
        ..GuardOutput::default()
    }
}

/// A search: a clear sight of the player sends him after him, or back to
/// keep away when he cannot fight him (D10 b); it ends after its points or
/// its time, and once the clock of a hunt with keep away has run out (D10 d).
fn searching(
    g: &mut Guard,
    p: &Perception,
    sight: f32,
    heard: Option<(V3, f32)>,
    weapon: Weapon,
    dt: f32,
) -> GuardOutput {
    if sight >= REACQUIRE_SIGHT {
        if !keep_away::can_fight(p, weapon) {
            g.last_known = Some(p.player_pos);
            return keep_away::begin(g, p);
        }
        return start_pursuit(g, p);
    }
    if let Some((pos, _)) = heard {
        let at = g.search_index.min(g.search_points.len());
        g.search_points.insert(at, pos);
        g.wait_timer = 0.0;
        g.last_known = Some(pos);
    }
    if g.state_timer >= g.params.search_duration
        || g.search_index >= g.search_points.len()
        || g.away
            .clock
            .is_some_and(|c| c >= keep_away::KEEP_AWAY_LIMIT)
    {
        return keep_away::give_up(g);
    }
    let target = g.search_points[g.search_index];
    if !at_point(g, target, p.held_for) {
        let speed = if g.search_index == 0 {
            g.params.run_speed
        } else {
            g.params.walk_speed
        };
        return GuardOutput {
            desired_move: Some(target),
            speed,
            ..GuardOutput::default()
        };
    }
    g.wait_timer += dt;
    if g.wait_timer >= SEARCH_PAUSE {
        g.search_index += 1;
        g.wait_timer = 0.0;
    }
    GuardOutput::default()
}

fn faces_last_known(g: &Guard) -> bool {
    g.last_known
        .is_some_and(|lk| g.facing.normalize().dot((lk - g.pos).normalize()) >= KNOCKOUT_FACING_DOT)
}

/// Blackjack takedown. Succeeds unless the guard is already down, is in a
/// fight (braced from every side, design 6.3), or is alerted or pursuing
/// while facing its last known threat position (it sees the blow coming).
/// Returns true when the guard is now unconscious.
pub fn knock_out(guard: &mut Guard) -> bool {
    let braced = guard.fight.is_some()
        || (matches!(
            guard.state,
            AwarenessState::Alerted | AwarenessState::Pursuit
        ) && faces_last_known(guard));
    if guard.state.is_incapacitated() || braced {
        return false;
    }
    incapacitate(guard, AwarenessState::Unconscious);
    true
}

/// Alerts a guard who took a wound or poison; he says a line of `kind`.
/// Each wound is a shout, inside a hunt too (combat design 1); it counts
/// as the shout of his hunt, so his first stand-off adds none (D21).
fn alarm(g: &mut Guard, kind: fn(u8) -> Bark) {
    if !g.state.is_alert() {
        keep_away::begin_hunt(g);
    }
    g.suspicion = 1.0;
    g.pending_bark = Some(say(g, kind));
    g.pending_shout = true;
    g.shouted = true;
    if g.state != AwarenessState::Pursuit {
        enter(g, AwarenessState::Alerted);
    }
}

/// Adds `points` to a guard on his feet, aware of the blow or not (a
/// blade that finds him unaware kills him before this, but an arrow in the
/// body of an unaware guard comes here too): he falls at
/// [`LETHAL_POINTS`], otherwise he raises the alarm towards `from` with
/// a line of `kind` (D9: [`Bark::Cut`] for a sword, [`Bark::Hurt`] for an
/// arrow). In a fight the wound acts on it (design 6.3); `melee` is true
/// for a blade, whose wound starts the one wound per blow.
fn take_points(
    g: &mut Guard,
    points: u8,
    from: V3,
    kind: fn(u8) -> Bark,
    melee: bool,
) -> HitOutcome {
    g.points = g.points.saturating_add(points);
    if g.points >= LETHAL_POINTS {
        incapacitate(g, AwarenessState::Dead);
        return HitOutcome::Killed;
    }
    g.last_known = Some(from);
    alarm(g, kind);
    // In a fight the wound flinches or staggers him; a `melee` wound also
    // starts the one wound per blow (design 6.3).
    if let Some(f) = g.fight.as_mut() {
        fight::openings::wound(f, melee, &mut g.rng);
    }
    HitOutcome::Wounded
}

/// Whether a guard who saw `sight` of the player at a hit is unaware of
/// it (combat design, section 8): down, or not hunting and either seeing
/// nothing of the player, asleep without a bump (Q83: his shut eyes feel a
/// face within [`SLEEPER_VIEW`], but he sleeps on), or hit `behind` (a
/// blade in the back, which even a bump does not let him see coming).
fn unaware(g: &Guard, sight: Sight, behind: bool) -> bool {
    let unseen = sight.strength <= 0.0 || (g.asleep() && !sight.bumped);
    g.state.is_incapacitated() || (!g.state.is_alert() && (unseen || behind))
}

/// Whether `from` lies behind the guard on the ground ([`BEHIND_DOT`]).
/// A point where he stands has no direction and is not behind him.
fn behind(g: &Guard, from: V3) -> bool {
    let to = (from - g.pos).horizontal().normalize();
    g.facing.horizontal().normalize().dot(to) < BEHIND_DOT
}

fn kill(g: &mut Guard) -> HitOutcome {
    incapacitate(g, AwarenessState::Dead);
    HitOutcome::Killed
}

/// A broadhead or fire arrow in `zone` at draw power `power` (combat
/// design, section 8). A guard who lies knocked out dies from it. One who
/// is unaware (not hunting and seeing nothing of the player, see
/// [`Sight`]) dies from a head hit and is wounded by a body hit at any
/// power. Any other guard dies from a head hit and takes
/// [`BODY_ARROW_POINTS`] from a body hit, both only at [`WOUNDING_DRAW`]
/// or more; a weaker arrow glances off. Where the arrow came from does not
/// matter: "behind" is a rule of the blade.
fn pierce(g: &mut Guard, zone: HitZone, power: f32, from: V3, sight: Sight) -> HitOutcome {
    let unaware = unaware(g, sight, false);
    match zone {
        _ if g.state == AwarenessState::Unconscious => kill(g),
        _ if !unaware && power < WOUNDING_DRAW => startle(g, from),
        HitZone::Head => kill(g),
        HitZone::Body => take_points(g, BODY_ARROW_POINTS, from, Bark::Hurt, false),
    }
}

/// Startles the guard as a splash or a clumsy bonk does: he turns to
/// `from` and, unless he is hunting already, goes to look. A guard who is
/// knocked out or dead feels nothing.
pub fn startle(g: &mut Guard, from: V3) -> HitOutcome {
    if g.state.is_incapacitated() {
        return HitOutcome::NoEffect;
    }
    g.last_known = Some(from);
    g.pending_bark = Some(say(g, Bark::Hurt));
    if !g.state.is_alert() {
        g.suspicion = g.suspicion.max(INVESTIGATE_AT);
        enter(g, AwarenessState::Investigating);
    }
    HitOutcome::Startled
}

/// An arrow of `kind`, loosed at draw power `power` from `from`, hits the
/// guard in `zone` (combat design, section 8).
///
/// * Broadhead and fire arrows: a head hit kills; a body hit gives
///   [`BODY_ARROW_POINTS`] and alerts an unaware guard. A guard who is
///   hunting (alerted, pursuing or searching), or who is not but saw the
///   player on his last tick (`sight`, Q62; a sleeper only with a bump,
///   Q83), only feels one loosed at [`WOUNDING_DRAW`] or more; a weaker one
///   startles him. A guard who lies knocked out dies from either zone at any
///   power, whatever `sight` says.
/// * Blunt arrows knock out a guard who is not hunting and only startle a
///   hunting one; `sight` does not matter to them.
/// * Water arrows startle; an unaware guard goes to look where it came from.
/// * Poison alerts the guard, who collapses dead after [`POISON_DELAY`].
/// * Other arrows do nothing to an unconscious guard. Nothing affects a
///   dead guard.
pub fn hit_by_arrow(
    guard: &mut Guard,
    kind: ArrowKind,
    zone: HitZone,
    power: f32,
    from: V3,
    sight: Sight,
) -> HitOutcome {
    match (guard.state, kind) {
        (AwarenessState::Dead, _) => HitOutcome::NoEffect,
        (_, ArrowKind::Broadhead | ArrowKind::Fire) => pierce(guard, zone, power, from, sight),
        (AwarenessState::Unconscious, _) => HitOutcome::NoEffect,
        (_, ArrowKind::Blunt) if !guard.state.is_alert() => {
            incapacitate(guard, AwarenessState::Unconscious);
            HitOutcome::KnockedOut
        }
        (_, ArrowKind::Blunt | ArrowKind::Water) => startle(guard, from),
        (_, ArrowKind::Poison) => {
            guard.last_known = Some(from);
            guard.poison_timer.get_or_insert(POISON_DELAY);
            alarm(guard, Bark::Hurt);
            HitOutcome::Poisoned
        }
    }
}

/// A sword `blow` from `from` hits a guard of `tier` who saw `sight` of
/// the player on his last tick (combat design, section 8; Q62, Q83). It
/// kills a guard who is knocked out, and one who is not hunting when he
/// saw nothing of the player, sleeps without a bump, or takes the blade
/// from behind ([`BEHIND_DOT`]). Any other guard, a hunting one from every
/// side, takes [`SLASH_POINTS`] from a slash ([`MAIL_SLASH_POINTS`] through
/// mail) and [`THRUST_POINTS`] from a thrust, and falls at
/// [`LETHAL_POINTS`]. A guard in a fight parries it where his phase and
/// the one wound per blow say so ([`HitOutcome::Parried`],
/// [`fight::openings`]), and a wound in a fight flinches or staggers him.
pub fn hit_by_sword(
    guard: &mut Guard,
    blow: SwordBlow,
    tier: Tier,
    from: V3,
    sight: Sight,
) -> HitOutcome {
    if guard.state == AwarenessState::Dead {
        return HitOutcome::NoEffect;
    }
    if fight::openings::parried(guard, from) {
        return HitOutcome::Parried;
    }
    if unaware(guard, sight, behind(guard, from)) {
        return kill(guard);
    }
    let points = match blow {
        SwordBlow::Slash if tier.armoured() => MAIL_SLASH_POINTS,
        SwordBlow::Slash => SLASH_POINTS,
        SwordBlow::Thrust => THRUST_POINTS,
    };
    take_points(guard, points, from, Bark::Cut, true)
}

#[cfg(test)]
mod tests;
