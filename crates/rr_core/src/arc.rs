// SPDX-License-Identifier: GPL-3.0-or-later
//! Which target a melee blow of the player hits (WISH-067; combat design,
//! section 4.2).
//!
//! The game asks once per frame while a blow is under way, with the phase
//! of the blow at the start and at the end of the frame:
//!
//! - **Slash.** The blade sweeps the arc at an even pace from one edge
//!   (phase 0) to the other (phase 1): from 50° right of the view to 50°
//!   left, or back. A target is hit in the frame in which the blade passes
//!   its bearing, phase `before` excluded and `after` included, so every
//!   bearing is passed in exactly one frame, whatever their length. Of the
//!   targets passed in one frame the first passed wins, and of two at one
//!   bearing the nearer. A dummy is hit only while no guard stands in the
//!   arc and in reach.
//! - **Thrust and cosh** do not sweep: they land when the phase passes 1
//!   (the end of the lunge or of the strike), on the nearest guard in the
//!   arc and in reach, or, with no guard there, on the nearest dummy.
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

use crate::math::{EPSILON, V3};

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

    /// The phase at which the blow meets a target at `bearing` radians
    /// right of the view, or `None` outside the arc.
    fn passage(self, bearing: f32) -> Option<f32> {
        let half = self.half_arc().to_radians();
        if bearing.abs() > half + EDGE {
            return None;
        }
        match self {
            Self::Slash { from_right } => {
                let towards = if from_right { -bearing } else { bearing };
                Some(f32::midpoint(1.0, towards / half).clamp(0.0, 1.0))
            }
            Self::Thrust | Self::Cosh => Some(CONTACT),
        }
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
    /// The view direction; only its part on the ground counts. A view
    /// straight up or down has none, and every target then counts as
    /// straight ahead.
    pub facing: V3,
}

/// A target the blow can hit.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    index: usize,
    guard: bool,
    passage: f32,
    ground: f32,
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
    let candidates: Vec<Candidate> = targets
        .iter()
        .enumerate()
        .filter_map(|(index, target)| candidate(strike, attacker, index, target, free))
        .collect();
    let guard_in_arc = candidates.iter().any(|c| c.guard);
    first(
        candidates
            .iter()
            .filter(|c| c.guard == guard_in_arc && before < c.passage && c.passage <= after),
    )
}

/// `target` as a candidate: in the arc, in reach and in sight of the eye.
fn candidate(
    strike: Strike,
    attacker: &Attacker,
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
    let passage = strike.passage(bearing(attacker.facing, offset, ground))?;
    let seen = |height: f32| free(attacker.eye, target.feet + V3::UP.scale(height));
    (seen(target.eye) || seen(target.chest)).then_some(Candidate {
        index,
        guard: target.kind == Kind::Guard,
        passage,
        ground,
    })
}

/// Radians from the view to `offset` on the ground, right positive.
fn bearing(facing: V3, offset: V3, ground: f32) -> f32 {
    if ground <= EPSILON {
        return 0.0;
    }
    let ahead = facing.horizontal();
    let right = V3::new(-ahead.z, 0.0, ahead.x);
    offset.dot(right).atan2(offset.dot(ahead))
}

/// The candidate the blade meets first; of those at one bearing, the
/// nearest.
fn first<'a>(passed: impl Iterator<Item = &'a Candidate> + Clone) -> Option<usize> {
    let lead = passed.clone().map(|c| c.passage).reduce(f32::min)?;
    passed
        .filter(|c| c.passage <= lead + SAME_BEARING)
        .min_by(|a, b| a.ground.total_cmp(&b.ground))
        .map(|c| c.index)
}

#[cfg(test)]
mod tests;
