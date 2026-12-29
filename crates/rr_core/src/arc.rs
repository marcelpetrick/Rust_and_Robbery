// SPDX-License-Identifier: GPL-3.0-or-later
//! Which target a melee blow of the player hits (WISH-067; combat design,
//! section 4.2).
//!
//! The game asks once per frame while a blow is under way. It gives the
//! phase of the blow at the start and at the end of the frame, where the
//! eye and each target's feet stood at both ends, the view at the end and
//! the signed turn of the view during the frame. Each frame starts where
//! the last one ended. Within a frame the rule takes the phase, the turn
//! and every movement as running evenly, and each target's bearing as
//! changing evenly from where it stood at the start to where it stands at
//! the end. Reach, height and the free line are judged at the moment the
//! blow meets the target.
//!
//! - **A body in the arc** (Q72). A target counts when any part of its
//!   body (a column of [`BODY_RADIUS`] on the ground) lies in the arc: for
//!   a target `d` metres away on the ground the half arc grows by
//!   asin([`BODY_RADIUS`] / max(d, [`BODY_CONTACT`])) on both sides: at
//!   most 30°, as much as for two bodies that touch. Nearer, the part of
//!   the body inside a wider arc would lie where no blade goes.
//! - **Slash.** The blade sweeps the arc from one edge (phase 0) to the
//!   other (phase 1): from 50° right of the view to 50° left, or back. A
//!   target whose bearing lies inside the arc is hit at the moment the
//!   blade passes its bearing. A target whose bearing lies beyond an edge,
//!   with its body reaching over that edge, is hit while the blade stands
//!   at that edge: at the starting edge in the frame whose phase rises
//!   through 0, at the far edge in the frame whose phase rises through 1.
//!   A target that the turning view or its own walk carries into the arc,
//!   or out of it, counts only if the blade meets it while it is inside.
//!   Of the targets met in one frame the first met wins. A dummy is hit
//!   only while no guard's body lies in the arc, in reach, at that moment.
//! - **Thrust and cosh** do not sweep: they land at the moment the phase
//!   passes 1 (the end of the lunge or of the strike), on a guard whose
//!   body lies in the arc, in reach, at that moment, or, with no guard
//!   there, on a dummy. Of several, one whose centre lies in the arc comes
//!   before one whose body only reaches over its rim, and then the nearest.
//! - **A body in the way.** A guard whose body (a column of
//!   [`BODY_RADIUS`] on the ground) covers the line from the eye to a
//!   farther target shields it: at that moment the blow lands on him
//!   instead, the nearest such guard whose body lies in the arc, in
//!   reach, even with his centre just outside the arc. A dummy shields
//!   only another dummy.
//!
//! "In reach" means within the reach of the height rule of [`crate::body`],
//! measured on the ground from the attacker's eye to the target's feet,
//! with a free line from the attacker's eye to the target's eye or chest.
//! Animals and bodies that are down or carried are never in the arc. A
//! target straight above or below the eye counts as straight ahead, and so
//! does every target of a view straight up or down.
//!
//! The blade moves only while the phase rises: a frame whose phase stands
//! still or runs back hits nobody, however the view turns. The phase must
//! rise from below 0 into the sweep, so that a target on the starting edge
//! is passed in the frame that brings the blade to it. One blow hits one
//! target: once a call returns a target, the blow is spent and the caller
//! asks no more. A frame may turn the view by up to two full circles
//! ([`MAX_TURN`]); a frame that turns it further, or any number that is
//! not finite, hits nobody.
//!
//! What is left between frame rates. Bearings, positions and the view are
//! exact at the ends of each frame, so while a target's bearing runs slower
//! than the blade the rule finds each meeting in the frame it happens in.
//! Within that frame two things can move it: a phase that does not run
//! evenly within the frame (an eased curve), and the true bearing of a
//! moving body, which bends a little between the ends of a frame. So a hit
//! can differ between frame rates only for a target near an edge of the arc
//! or of the reach at that moment, for a target whose bearing runs faster
//! than the blade within one frame (it can pass the blade and back between
//! two frame ends), or for two targets met in the same frame. A target over
//! an edge is judged from where the eye, its feet and the view stand when
//! the blade reaches that edge, so only an uneven phase moves that moment.
//! The end of one frame and the start of the next see a target from the
//! same eye, feet and view heading, so a meeting on a frame end falls in
//! one of the two frames; only the start heading of a frame that turns,
//! its end heading less the turn, can differ from it in the last bit.
//! The tests bound the first two; combat design 4.2 gives the figures.

use crate::body::{BAND_REACH, BODY_CONTACT, BODY_RADIUS, Reach};
use crate::math::{EPSILON, V3};
use std::f32::consts::{PI, TAU};

/// Reach of a slash on level ground, centre to centre, in metres.
const SLASH_REACH: f32 = 1.6;
/// Reach of a thrust on level ground: the lunge adds 15 cm.
const THRUST_REACH: f32 = 1.75;
/// Reach of a cosh at every height.
const COSH_REACH: f32 = 1.5;
/// Half the arc of a slash, in degrees either side of the view.
const SLASH_HALF_ARC: f32 = 50.0;
/// Half the arc of a thrust.
const THRUST_HALF_ARC: f32 = 15.0;
/// Half the arc of a cosh.
const COSH_HALF_ARC: f32 = 30.0;
/// The phase at which a thrust or a cosh lands.
const CONTACT: f32 = 1.0;
/// A reach or a bearing (in radians) this little beyond its edge still
/// counts as on the edge: rounding must not decide a hit.
const EDGE: f32 = 1.0e-4;
/// The phase at which a slash waits wound up, held at the top of its
/// wind-up: below the edge where the cut begins by more than ten times
/// the tolerance of that edge, so the waiting blade meets no target there
/// until it is let go, and then it passes it.
pub const WOUND_UP: f32 = -1.0e-3;

// The waiting blade stands well clear of the tolerance at the edge.
const _: () = assert!(WOUND_UP < -10.0 * EDGE / (2.0 * SLASH_HALF_ARC.to_radians()));

/// The largest turn of the view in one frame, in radians either way: two
/// full circles.
pub const MAX_TURN: f32 = 2.0 * TAU;
/// Centres of the arc, in radians, that a bearing counted on through one
/// frame can meet: a bearing starts within half a circle of the view, the
/// view turns by up to [`MAX_TURN`] and the target's own way changes it by
/// up to half a circle more.
const WINDOWS: [f32; 7] = [-3.0 * TAU, -2.0 * TAU, -TAU, 0.0, TAU, 2.0 * TAU, 3.0 * TAU];

// The windows reach every bearing a frame can count on to.
const _: () = assert!(PI + MAX_TURN + PI <= 3.0 * TAU);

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

    /// The height rule of this blow, the one of [`crate::body`]: in the
    /// height band a slash and a thrust reach [`BAND_REACH`] as a guard's
    /// blow does, and the cosh keeps its reach at every height.
    fn rule(self) -> Reach {
        let band = if self == Self::Cosh {
            COSH_REACH
        } else {
            BAND_REACH
        };
        Reach {
            level: self.reach(),
            band,
        }
    }

    /// Half the arc in radians, with the tolerance at its edges.
    fn half(self) -> f32 {
        self.half_arc().to_radians() + EDGE
    }

    /// Whether any part of a body lies in the arc (Q72): its centre
    /// `bearing` radians right of the view (to the left: negative, any
    /// number of circles on), `ground` metres away on the ground. The half
    /// arc grows by what the body reaches to either side of its centre,
    /// asin([`BODY_RADIUS`] / max(`ground`, [`BODY_CONTACT`])). The rule
    /// judges every body by it, and so does the view step of the game, so
    /// both see the same arc.
    pub fn body_in_arc(self, bearing: f32, ground: f32) -> bool {
        wrap(bearing).abs() <= self.half() + widening(ground)
    }

    /// `bearing` radians right of the view, counted the way the blade
    /// sweeps: from minus half the arc at its start to plus half at its end.
    fn towards(self, bearing: f32) -> f32 {
        if self == (Self::Slash { from_right: true }) {
            -bearing
        } else {
            bearing
        }
    }

    /// The phase at which a slash meets a target at `bearing` radians right
    /// of the view: 0 and 1 at the edges of the arc, below 0 and above 1
    /// beyond them.
    fn passage(self, bearing: f32) -> f32 {
        f32::midpoint(1.0, self.towards(bearing) / self.half_arc().to_radians())
    }

    /// Radians by which `bearing` lies beyond the edge of a slash's arc
    /// where the phase is `edge` (0: the starting edge, 1: the far edge);
    /// negative on the inner side of it.
    fn beyond(self, bearing: f32, edge: f32) -> f32 {
        let side = 2.0 * edge - 1.0;
        side * self.towards(bearing) - self.half_arc().to_radians()
    }
}

/// Radians that a body `ground` metres away on the ground reaches to
/// either side of its centre, seen from the eye: asin([`BODY_RADIUS`] / d),
/// with d no less than [`BODY_CONTACT`], so at most 30°.
fn widening(ground: f32) -> f32 {
    (BODY_RADIUS / ground.max(BODY_CONTACT)).asin()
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
    /// Where its feet were at the start of the frame: where they were at
    /// the end of the frame before.
    pub feet_before: V3,
    /// Where its feet are at the end of the frame.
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
    /// The eye at the start of the frame: where it was at the end of the
    /// frame before.
    pub eye_before: V3,
    /// The eye at the end of the frame, leaned or not: reach and bearing
    /// are measured on the ground from the eye, and the free line starts
    /// there.
    pub eye: V3,
    /// Height of the last ground contact: in a jump or a mantle, where the
    /// feet last stood.
    pub feet: f32,
    /// The view direction at the end of the frame; only its part on the
    /// ground counts. A view straight up or down has none, and every target
    /// then counts as straight ahead.
    pub facing: V3,
    /// Radians the view turned to the right during the frame (to the left:
    /// negative), as the mouse turned it, not brought into one circle.
    pub turn: f32,
}

/// True when every number in `numbers` is finite.
fn finite<const N: usize>(numbers: [f32; N]) -> bool {
    numbers.iter().all(|n| n.is_finite())
}

impl Target {
    fn is_sound(&self) -> bool {
        finite(self.feet_before.to_array())
            && finite(self.feet.to_array())
            && finite([self.eye, self.chest])
    }
}

impl Attacker {
    fn is_sound(&self) -> bool {
        finite(self.eye_before.to_array())
            && finite(self.eye.to_array())
            && finite(self.facing.to_array())
            && finite([self.feet, self.turn])
            && self.turn.abs() <= MAX_TURN
    }
}

/// The view's heading on the ground at the start and at the end of the
/// frame, in radians right of north, and its turn to the right during the
/// frame.
#[derive(Debug, Clone, Copy)]
struct View {
    start: f32,
    end: f32,
    turn: f32,
}

/// A target that may be hit, with its bearing at both ends of the frame.
#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    index: usize,
    target: &'a Target,
    guard: bool,
    /// Radians from the view to the target, right positive: at the start
    /// of the frame from -π to π, at its end counted on from there, so that
    /// the difference is the real change. Each end is taken from where the
    /// eye, the feet and the view stand at that end, so the end of one frame
    /// and the start of the next agree to the last bit.
    start: f32,
    end: f32,
}

impl<'a> Candidate<'a> {
    /// `target` as a candidate, unless it can never take the blow.
    fn of(
        index: usize,
        target: &'a Target,
        attacker: &Attacker,
        view: Option<View>,
    ) -> Option<Self> {
        if target.kind == Kind::Animal || target.state != State::Up || !target.is_sound() {
            return None;
        }
        let from = direction(target.feet_before - attacker.eye_before);
        let to = direction(target.feet - attacker.eye);
        let (start, end) = match (view, from.or(to), to.or(from)) {
            (Some(view), Some(from), Some(to)) => {
                let start = wrap(from - view.start);
                let counted = start + wrap(to - from) - view.turn;
                let end = wrap(to - view.end);
                (start, end + TAU * ((counted - end) / TAU).round())
            }
            _ => (0.0, 0.0),
        };
        Some(Self {
            index,
            target,
            guard: target.kind == Kind::Guard,
            start,
            end,
        })
    }

    /// The bearing at the fraction `s` of the frame, counted on.
    fn bearing(&self, s: f32) -> f32 {
        self.start + (self.end - self.start) * s
    }

    /// Where the feet are at the fraction `s` of the frame.
    fn feet(&self, s: f32) -> V3 {
        self.target.feet_before.lerp(self.target.feet, s)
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
    first_hit_at(strike, before, after, attacker, targets, free).map(|(index, _)| index)
}

/// As [`first_hit`], with the fraction of the frame, from 0 to 1, at which
/// the blow meets its target: the moment of the contact inside the frame
/// (study S4).
pub fn first_hit_at(
    strike: Strike,
    before: f32,
    after: f32,
    attacker: &Attacker,
    targets: &[Target],
    free: &dyn Fn(V3, V3) -> bool,
) -> Option<(usize, f32)> {
    if !finite([before, after]) || after <= before || !attacker.is_sound() {
        return None;
    }
    let view = direction(attacker.facing).map(|end| View {
        start: end - attacker.turn,
        end,
        turn: attacker.turn,
    });
    let candidates: Vec<Candidate> = targets
        .iter()
        .enumerate()
        .filter_map(|(index, target)| Candidate::of(index, target, attacker, view))
        .collect();
    let frame = Frame {
        strike,
        before,
        after,
        attacker,
        view,
        candidates: &candidates,
        free,
    };
    match strike {
        Strike::Slash { .. } => frame.sweep(),
        Strike::Thrust | Strike::Cosh => frame.contact(),
    }
}

/// The direction of `offset` on the ground, in radians right of north, or
/// `None` when it has no part on the ground.
fn direction(offset: V3) -> Option<f32> {
    let ground = offset.horizontal();
    (ground.len() > EPSILON).then(|| ground.x.atan2(-ground.z))
}

/// `angle` in radians, brought to -π up to π.
fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// True when a body at `body` on the ground, seen from the eye, stands in
/// the way to a target at `line`: nearer, ahead along the line, and with
/// the line within [`BODY_RADIUS`] of its centre.
fn covers(body: V3, line: V3) -> bool {
    body.len() < line.len()
        && body.dot(line) > 0.0
        && (body.x * line.z - body.z * line.x).abs() <= BODY_RADIUS * line.len()
}

/// One frame of a blow: the phase runs evenly from `before` to `after`.
struct Frame<'a> {
    strike: Strike,
    before: f32,
    after: f32,
    attacker: &'a Attacker,
    view: Option<View>,
    candidates: &'a [Candidate<'a>],
    free: &'a dyn Fn(V3, V3) -> bool,
}

impl Frame<'_> {
    /// The eye at the fraction `s` of the frame.
    fn eye(&self, s: f32) -> V3 {
        self.attacker.eye_before.lerp(self.attacker.eye, s)
    }

    /// From the eye to `c`'s feet on the ground at the fraction `s`.
    fn offset(&self, c: &Candidate, s: f32) -> V3 {
        (c.feet(s) - self.eye(s)).horizontal()
    }

    /// Radians that `c`'s body reaches to either side of its centre at
    /// the fraction `s` of the frame.
    fn widening(&self, c: &Candidate, s: f32) -> f32 {
        widening(self.offset(c, s).len())
    }

    /// Whether any part of `c`'s body lies in the arc at the fraction `s`
    /// of the frame.
    fn in_arc(&self, c: &Candidate, s: f32) -> bool {
        self.strike
            .body_in_arc(c.bearing(s), self.offset(c, s).len())
    }

    /// Whether `c`'s centre lies in the arc at the fraction `s` of the
    /// frame.
    fn centred(&self, c: &Candidate, s: f32) -> bool {
        wrap(c.bearing(s)).abs() <= self.strike.half()
    }

    /// Whether `c` is in reach at the fraction `s` of the frame: within
    /// the reach of the height rule, with a free line from the eye to its
    /// eye or its chest.
    fn reachable(&self, c: &Candidate, s: f32) -> bool {
        let (eye, feet) = (self.eye(s), c.feet(s));
        let ground = (feet - eye).horizontal().len();
        let seen = |height: f32| (self.free)(eye, feet + V3::UP.scale(height));
        self.strike
            .rule()
            .on_ground(feet.y - self.attacker.feet)
            .is_some_and(|reach| ground <= reach + EDGE)
            && (seen(c.target.eye) || seen(c.target.chest))
    }

    /// The first fraction of the frame at which the blade meets `c`, or
    /// `None`: where it passes `c`'s bearing inside the arc, or where it
    /// stands at an edge that `c`'s body reaches over.
    fn crossing(&self, c: &Candidate) -> Option<f32> {
        WINDOWS
            .iter()
            .filter_map(|&centre| self.crossing_near(c, centre))
            .chain(
                [0.0, 1.0]
                    .into_iter()
                    .filter_map(|edge| self.over_edge(c, edge)),
            )
            .min_by(f32::total_cmp)
    }

    /// The fraction at which the blade passes `c` inside the arc centred
    /// `centre` radians along the bearing counted on, or `None`.
    fn crossing_near(&self, c: &Candidate, centre: f32) -> Option<f32> {
        let (from, to) = (c.start - centre, c.end - centre);
        let start = self.before - self.strike.passage(from);
        let end = self.after - self.strike.passage(to);
        if start >= 0.0 || end < 0.0 {
            return None;
        }
        let s = start / (start - end);
        ((from + (to - from) * s).abs() <= self.strike.half()).then_some(s)
    }

    /// Radians from the view to `c` at the fraction `s` of the frame, from
    /// -π to π, from where the eye, the feet and the view stand then; 0 for
    /// a target without a bearing or a view without a heading.
    fn bearing_at(&self, c: &Candidate, s: f32) -> f32 {
        match (self.view, direction(self.offset(c, s))) {
            (Some(view), Some(to)) => wrap(to - view.start - view.turn * s),
            _ => 0.0,
        }
    }

    /// The fraction at which the phase rises through `edge` (0: the
    /// blade stands at the starting edge, 1: at the far edge), if `c`'s
    /// bearing then lies beyond that edge and its body reaches over it.
    fn over_edge(&self, c: &Candidate, edge: f32) -> Option<f32> {
        if self.before >= edge || edge > self.after {
            return None;
        }
        let s = (edge - self.before) / (self.after - self.before);
        let beyond = self.strike.beyond(self.bearing_at(c, s), edge);
        (beyond > 0.0 && beyond <= self.widening(c, s) + EDGE).then_some(s)
    }

    /// The slash: the first target the blade meets in this frame in reach,
    /// and the fraction of the frame at which it meets it. A dummy counts
    /// only while no guard's body lies in the arc, in reach.
    fn sweep(&self) -> Option<(usize, f32)> {
        let mut passed: Vec<(f32, f32, &Candidate)> = self
            .candidates
            .iter()
            .filter_map(|c| self.crossing(c).map(|s| (s, self.offset(c, s).len(), c)))
            .collect();
        passed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        passed
            .into_iter()
            .find(|&(s, _, c)| {
                self.reachable(c, s)
                    && (c.guard
                        || !self
                            .candidates
                            .iter()
                            .any(|g| g.guard && self.in_arc(g, s) && self.reachable(g, s)))
            })
            .map(|(s, _, c)| (self.shield(c, s), s))
    }

    /// The thrust and the cosh: at the contact, of the bodies in the arc
    /// and in reach, a guard before a dummy, then one whose centre lies in
    /// the arc before one whose body only reaches over its rim, then the
    /// nearest; with the fraction of the frame at the contact.
    fn contact(&self) -> Option<(usize, f32)> {
        if self.before >= CONTACT || CONTACT > self.after {
            return None;
        }
        let s = (CONTACT - self.before) / (self.after - self.before);
        let rank = |c: &Candidate| (!c.guard, !self.centred(c, s), self.offset(c, s).len());
        self.candidates
            .iter()
            .filter(|c| self.in_arc(c, s) && self.reachable(c, s))
            .map(|c| (rank(c), c))
            .min_by(|(a, _), (b, _)| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)))
            .map(|(_, c)| (self.shield(c, s), s))
    }

    /// Who takes a blow meant for `c` at the fraction `s`: the nearest body
    /// in reach and in the arc that covers the line to `c` (a guard, or for
    /// a dummy also a dummy), or `c` itself.
    fn shield(&self, c: &Candidate, s: f32) -> usize {
        let line = self.offset(c, s);
        self.candidates
            .iter()
            .filter(|g| {
                (g.guard || !c.guard)
                    && covers(self.offset(g, s), line)
                    && self.reachable(g, s)
                    && self.in_arc(g, s)
            })
            .map(|g| (self.offset(g, s).len(), g.index))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(c.index, |(_, index)| index)
    }
}

#[cfg(test)]
mod tests;
