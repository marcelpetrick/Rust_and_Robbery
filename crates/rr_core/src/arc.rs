// SPDX-License-Identifier: GPL-3.0-or-later
//! Which target a melee blow of the player hits (WISH-067; combat design,
//! section 4.2).
//!
//! The game asks once per frame while a blow is under way, with the phase
//! of the blow and the view at the start and at the end of the frame.
//! Within a frame the rule takes the phase as running evenly from one to
//! the other, and the view as turning evenly by the shorter way, so the
//! frame must turn the view by less than half a circle. Each frame starts
//! with the phase and the view the last one ended with. Reach, height and
//! the free line are judged where the bodies stand at the end of the frame.
//!
//! - **Slash.** The blade sweeps the arc from one edge (phase 0) to the
//!   other (phase 1): from 50° right of the view to 50° left, or back. A
//!   target is hit at the moment the blade passes its bearing while the
//!   blade is inside the arc: with the view as it is at that moment, the
//!   target's bearing is passed when the phase reaches its passage. In
//!   one frame that is when the passage from the start view lies above
//!   `before` and the passage from the end view at or below `after`. A
//!   target that the turning view carries into the arc, or out of it,
//!   counts only if the blade passes it while both are inside. Of the
//!   targets passed in one frame the first passed wins. Of two of one kind
//!   whose bearings lie within 0.01° of each other (`SAME_BEARING`, a
//!   ten-thousandth of the arc), only the nearer can be hit, whichever
//!   frame the blade passes them in.
//!   A dummy is hit only while no guard stands in the arc and in reach at
//!   that moment.
//! - **Thrust and cosh** do not sweep: they land at the moment the phase
//!   passes 1 (the end of the lunge or of the strike), on the nearest guard
//!   in the arc of the view of that moment and in reach, or, with no guard
//!   there, on the nearest dummy.
//!
//! "In reach" means within the reach of the height rule, measured on the
//! ground from the attacker's eye to the target's feet, with a free line
//! from the attacker's eye to the target's eye or chest. Animals and bodies
//! that are down or carried are never in the arc. A target straight above
//! or below the eye counts as straight ahead.
//!
//! The phase must run on below 0 before the sweep and above 1 after it,
//! so that a target on the arc's starting edge is passed in the first
//! frame that enters the arc. One blow hits one target: once a call
//! returns a target, the blow is spent and the caller asks no more.
//!
//! With an even phase and a steady turn every frame rate hits the same
//! target. On a phase curve that is not even within a frame, a guard that
//! the turning view carries across an edge of the arc while the blade is
//! there can be judged differently at different frame rates; such a guard
//! lies within the turn of one frame of that edge.

use crate::math::{EPSILON, V3};
use std::f32::consts::{PI, TAU};

/// Reach of a slash on level ground, centre to centre, in metres.
const SLASH_REACH: f32 = 1.6;
/// Reach of a thrust on level ground: the lunge adds 15 cm.
const THRUST_REACH: f32 = 1.75;
/// Reach of a cosh at every height.
const COSH_REACH: f32 = 1.5;
/// Reach of a slash or a thrust with the feet from [`BAND_LOW`] to
/// [`BAND_HIGH`] apart in height.
const BAND_REACH: f32 = 1.6;
/// Feet this far apart in height or more are in the height band; below it
/// each weapon keeps its own reach.
const BAND_LOW: f32 = 0.3;
/// Feet further apart in height than this are out of every reach.
const BAND_HIGH: f32 = 1.6;
/// Half the arc of a slash, in degrees either side of the view.
const SLASH_HALF_ARC: f32 = 50.0;
/// Half the arc of a thrust.
const THRUST_HALF_ARC: f32 = 15.0;
/// Half the arc of a cosh.
const COSH_HALF_ARC: f32 = 30.0;
/// The phase at which a thrust or a cosh lands.
const CONTACT: f32 = 1.0;
/// A reach, a height or a bearing (in radians) this little beyond its edge
/// still counts as on the edge: rounding must not decide a hit.
const EDGE: f32 = 1.0e-4;
/// Passages of the blade this close in phase count as one bearing; the
/// nearer target takes the hit.
const SAME_BEARING: f32 = 1.0e-4;

/// The kind of blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strike {
    /// A sword cut across the view; `from_right` sweeps right to left.
    Slash {
        /// The blade starts on the right of the view.
        from_right: bool,
    },
    /// A sword thrust straight ahead.
    Thrust,
    /// A blackjack blow from above.
    Cosh,
}

impl Strike {
    /// Reach on level ground (feet less than 0.3 m apart in height), centre
    /// to centre, in metres.
    pub fn reach(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_REACH,
            Self::Thrust => THRUST_REACH,
            Self::Cosh => COSH_REACH,
        }
    }

    /// Half the width of the arc, in degrees either side of the view.
    pub fn half_arc(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_HALF_ARC,
            Self::Thrust => THRUST_HALF_ARC,
            Self::Cosh => COSH_HALF_ARC,
        }
    }

    /// Reach for feet `rise` metres apart in height, or `None` beyond the
    /// height band.
    fn reach_at(self, rise: f32) -> Option<f32> {
        let rise = rise.abs();
        if rise > BAND_HIGH + EDGE {
            None
        } else if rise >= BAND_LOW - EDGE && self != Self::Cosh {
            Some(BAND_REACH)
        } else {
            Some(self.reach())
        }
    }

    /// The phase at which a slash meets a target at `bearing` radians right
    /// of the view: 0 and 1 at the edges of the arc, below 0 and above 1
    /// beyond them.
    fn passage(self, bearing: f32) -> f32 {
        let towards = if self == (Self::Slash { from_right: true }) {
            -bearing
        } else {
            bearing
        };
        f32::midpoint(1.0, towards / self.half_arc().to_radians())
    }
}

/// What a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A person: a guard, a servant, a sleeper in bed.
    Guard,
    /// A practice dummy: hit only when no guard is in the arc.
    Dummy,
    /// A cat or a dog: never in the arc.
    Animal,
}

/// Whether a target can take a blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// On its feet, or asleep in bed.
    Up,
    /// Unconscious, dead, or a tipped dummy: never in the arc.
    Down,
    /// Over somebody's shoulder: never in the arc.
    Carried,
}

/// One body a blow may hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Where its feet are.
    pub feet: V3,
    /// Height of its eyes above its feet. A dummy has no eyes: give it the
    /// height of its chest.
    pub eye: f32,
    /// Height of its chest above its feet (1.2 m for a standing guard).
    pub chest: f32,
    /// What it is.
    pub kind: Kind,
    /// Whether it can take a blow.
    pub state: State,
}

/// The one who strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attacker {
    /// The eye, leaned or not: reach and bearing are measured on the ground
    /// from here, and the free line starts here.
    pub eye: V3,
    /// Height of the last ground contact: in a jump or a mantle, where the
    /// feet last stood.
    pub feet: f32,
    /// The view direction at the start of the frame; only its part on the
    /// ground counts.
    pub facing_before: V3,
    /// The view direction at the end of the frame; only its part on the
    /// ground counts. A view straight up or down has none, and every target
    /// then counts as straight ahead.
    pub facing_after: V3,
}

/// A target the blow can hit.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    index: usize,
    guard: bool,
    ground: f32,
    /// Radians from the view to the target, right positive, at the middle
    /// of the frame.
    bearing: f32,
}

/// How the view turns through the frame.
#[derive(Debug, Clone, Copy)]
struct View {
    /// The view's heading on the ground at the middle of the frame, in
    /// radians right of north, or `None` for a view straight up or down.
    middle: Option<f32>,
    /// Radians the view turns right during the frame, by the shorter way.
    turn: f32,
}

impl View {
    fn of(attacker: &Attacker) -> Self {
        match (
            heading(attacker.facing_before),
            heading(attacker.facing_after),
        ) {
            (Some(start), Some(end)) => {
                let turn = wrap(end - start);
                Self {
                    middle: Some(start + turn / 2.0),
                    turn,
                }
            }
            (start, end) => Self {
                middle: start.or(end),
                turn: 0.0,
            },
        }
    }
}

/// The target the blow hits between phase `before` and `after` of this
/// frame, as an index into `targets`, or `None`. `free(from, to)` is true
/// when nothing solid cuts the line from `from` to `to`. It is a `&dyn`
/// so that the rule is built once for every caller: its branches are then
/// counted once, not once per closure.
pub fn first_hit(
    strike: Strike,
    before: f32,
    after: f32,
    attacker: &Attacker,
    targets: &[Target],
    free: &dyn Fn(V3, V3) -> bool,
) -> Option<usize> {
    let view = View::of(attacker);
    let candidates: Vec<Candidate> = targets
        .iter()
        .enumerate()
        .filter_map(|(index, target)| candidate(strike, attacker, view, index, target, free))
        .collect();
    let frame = Frame {
        strike,
        before,
        after,
        turn: view.turn,
    };
    match strike {
        Strike::Slash { .. } => frame.sweep(&distinct(strike, &candidates)),
        Strike::Thrust | Strike::Cosh => frame.contact(&candidates),
    }
}

/// `target` as a candidate: in reach and in sight of the eye. Whether it is
/// in the arc depends on the moment, so that is judged later.
fn candidate(
    strike: Strike,
    attacker: &Attacker,
    view: View,
    index: usize,
    target: &Target,
    free: &dyn Fn(V3, V3) -> bool,
) -> Option<Candidate> {
    if target.kind == Kind::Animal || target.state != State::Up {
        return None;
    }
    let reach = strike.reach_at(target.feet.y - attacker.feet)?;
    let offset = (target.feet - attacker.eye).horizontal();
    let ground = offset.len();
    if ground > reach + EDGE {
        return None;
    }
    let seen = |height: f32| free(attacker.eye, target.feet + V3::UP.scale(height));
    (seen(target.eye) || seen(target.chest)).then(|| Candidate {
        index,
        guard: target.kind == Kind::Guard,
        ground,
        bearing: bearing(view.middle, offset, ground),
    })
}

/// Radians from the view's `heading` to `offset` on the ground, right
/// positive, from -π to π. A target straight above or below the eye, and
/// every target of a view straight up or down, counts as straight ahead.
fn bearing(heading: Option<f32>, offset: V3, ground: f32) -> f32 {
    match heading {
        Some(heading) if ground > EPSILON => wrap(offset.x.atan2(-offset.z) - heading),
        _ => 0.0,
    }
}

/// The heading of `facing` on the ground, in radians right of north, or
/// `None` when it has no part on the ground.
fn heading(facing: V3) -> Option<f32> {
    let ground = facing.horizontal();
    (ground.len() > EPSILON).then(|| ground.x.atan2(-ground.z))
}

/// `angle` in radians, brought to -π up to π.
fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The slash candidates without the farther of two at one bearing: of
/// targets of one kind whose bearings the blade passes within
/// [`SAME_BEARING`] of each other, only the nearest can take the hit.
/// Bearings differ by the same angle whichever way the view points, so this
/// does not depend on the frames.
fn distinct(strike: Strike, candidates: &[Candidate]) -> Vec<Candidate> {
    let close = SAME_BEARING * 2.0 * strike.half_arc().to_radians();
    candidates
        .iter()
        .filter(|c| {
            !candidates.iter().any(|other| {
                other.guard == c.guard
                    && wrap(other.bearing - c.bearing).abs() <= close
                    && (other.ground, other.index) < (c.ground, c.index)
            })
        })
        .copied()
        .collect()
}

/// One frame of a blow: the phase runs evenly from `before` to `after`
/// while the view turns evenly by `turn` radians.
#[derive(Debug, Clone, Copy)]
struct Frame {
    strike: Strike,
    before: f32,
    after: f32,
    turn: f32,
}

impl Frame {
    /// The bearing of `c` at the fraction `s` of the frame.
    fn bearing(self, c: &Candidate, s: f32) -> f32 {
        c.bearing - self.turn * (s - 0.5)
    }

    /// Whether `c` lies in the arc at the fraction `s` of the frame.
    fn in_arc(self, c: &Candidate, s: f32) -> bool {
        self.bearing(c, s).abs() <= self.strike.half_arc().to_radians() + EDGE
    }

    /// The fraction of the frame at which the blade passes `c` inside the
    /// arc, or `None`.
    fn crossing(self, c: &Candidate) -> Option<f32> {
        let start = self.before - self.strike.passage(self.bearing(c, 0.0));
        let end = self.after - self.strike.passage(self.bearing(c, 1.0));
        if start >= 0.0 || end < 0.0 {
            return None;
        }
        let s = start / (start - end);
        self.in_arc(c, s).then_some(s)
    }

    /// The slash: the first target the blade passes in this frame. A dummy
    /// counts only while no guard stands in the arc.
    fn sweep(self, candidates: &[Candidate]) -> Option<usize> {
        let mut passed: Vec<(f32, &Candidate)> = candidates
            .iter()
            .filter_map(|c| self.crossing(c).map(|s| (s, c)))
            .collect();
        passed.sort_by(|a, b| a.0.total_cmp(&b.0));
        passed
            .into_iter()
            .find(|&(s, c)| c.guard || !candidates.iter().any(|g| g.guard && self.in_arc(g, s)))
            .map(|(_, c)| c.index)
    }

    /// The thrust and the cosh: at the contact, the nearest guard in the
    /// arc, or with none there the nearest dummy.
    fn contact(self, candidates: &[Candidate]) -> Option<usize> {
        if !(self.before < CONTACT && CONTACT <= self.after) {
            return None;
        }
        let s = (CONTACT - self.before) / (self.after - self.before);
        let in_arc: Vec<&Candidate> = candidates.iter().filter(|c| self.in_arc(c, s)).collect();
        let guard = in_arc.iter().any(|c| c.guard);
        in_arc
            .into_iter()
            .filter(|c| c.guard == guard)
            .min_by(|a, b| a.ground.total_cmp(&b.ground))
            .map(|c| c.index)
    }
}

#[cfg(test)]
mod tests;
