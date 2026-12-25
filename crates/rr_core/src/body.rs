// SPDX-License-Identifier: GPL-3.0-or-later
//! Bodies of people: the player and the guards never overlap, and a blow
//! reaches as far on the ground as the rules of the fight say.
//!
//! Every body is a column of radius [`BODY_RADIUS`] on the ground. Two
//! bodies on the same floor (see [`crate::animal::same_floor`]) touch at
//! [`BODY_CONTACT`]. A body that moves calls [`keep_clear`] for every
//! other body, so it never steps into one. Nobody pushes anybody: only the
//! mover's own step is cut short.
//!
//! Reach is measured on the ground, centre to centre, and depends on how
//! far apart the feet are in height ([`Reach`]): from [`BAND_LOW`] to
//! [`BAND_HIGH`] apart every blow reaches [`BAND_REACH`], further apart
//! none does, and closer each keeps its own reach.

use crate::ai::GuardId;
use crate::animal::same_floor;
use crate::math::V3;

/// Radius of a person's body on the ground (player and guards alike), in metres.
pub const BODY_RADIUS: f32 = 0.3;
/// Two bodies touch at this distance between their centres on the ground.
pub const BODY_CONTACT: f32 = 2.0 * BODY_RADIUS;
/// A pursuing guard stops this far from the player (centre to centre, on
/// the ground): one arm's length between the bodies.
pub const GUARD_STAND_OFF: f32 = 1.0;
/// A guard's blow reaches this far on the ground when the feet are less
/// than [`BAND_LOW`] apart in height. It lies a little beyond
/// [`GUARD_STAND_OFF`], so a guard at his stand-off always reaches.
pub const CATCH_REACH: f32 = 1.25;
/// Feet at least this far apart in height are in the height band. A guard
/// cannot step onto anything higher (the guard wall check begins here).
pub const BAND_LOW: f32 = 0.3;
/// Feet further apart in height than this are out of every reach.
pub const BAND_HIGH: f32 = 1.6;
/// Reach of a slash, a thrust and a guard's blow in the height band.
pub const BAND_REACH: f32 = 1.6;
/// Heights this close to an end of the band count as on it: both ends
/// belong to the band, and a floor at 3.5 m plus a 0.3 m step is not
/// exactly 0.3 m in `f32`.
pub const HEIGHT_TOLERANCE: f32 = 1.0e-3;

// A guard at his stand-off reaches the player, and he never touches him.
const _: () = assert!(BODY_CONTACT < GUARD_STAND_OFF && GUARD_STAND_OFF < CATCH_REACH);

/// How far a blow reaches on the ground, centre to centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// Reach with the feet less than [`BAND_LOW`] apart in height.
    pub level: f32,
    /// Reach with the feet [`BAND_LOW`] to [`BAND_HIGH`] apart.
    pub band: f32,
}

/// A guard's blow: [`CATCH_REACH`] on level ground, [`BAND_REACH`] in the
/// height band, the same as the player's sword there.
pub const GUARD_BLOW: Reach = Reach {
    level: CATCH_REACH,
    band: BAND_REACH,
};

impl Reach {
    /// Reach on the ground against a target whose feet stand `rise` metres
    /// higher than the attacker's (negative: lower); `None` when the feet
    /// are more than [`BAND_HIGH`] apart.
    pub fn on_ground(self, rise: f32) -> Option<f32> {
        let apart = rise.abs();
        if apart > BAND_HIGH + HEIGHT_TOLERANCE {
            None
        } else if apart >= BAND_LOW - HEIGHT_TOLERANCE {
            Some(self.band)
        } else {
            Some(self.level)
        }
    }

    /// True when a target `ground` metres away on the ground, with its feet
    /// `rise` metres higher, is within reach.
    pub fn reaches(self, ground: f32, rise: f32) -> bool {
        self.on_ground(rise).is_some_and(|reach| ground <= reach)
    }
}

/// How far a guard keeps from the player on the ground: the stand-off while
/// he pursues, otherwise just enough not to touch.
pub fn guard_clearance(pursuing: bool) -> f32 {
    if pursuing {
        GUARD_STAND_OFF
    } else {
        BODY_CONTACT
    }
}

/// A body this little inside another's edge counts as on the edge: the
/// last step left it there, up to rounding.
pub const EDGE_TOLERANCE: f32 = 1.0e-4;

/// Distance between `a` and `b` on the ground, ignoring height.
pub fn ground_distance(a: V3, b: V3) -> f32 {
    (a - b).horizontal().len()
}

/// Where a body stepping from `from` to `to` ends, given another body at
/// `other` that it must stay at least `min` away from on the ground.
///
/// - A step that ends at least `min` away, or on another floor, is kept.
/// - A step that ends closer stops on the circle of radius `min` around
///   `other`, so the body slides along it instead of walking in.
/// - A body that already overlaps may step away, never further in.
pub fn keep_clear(from: V3, to: V3, other: V3, min: f32) -> V3 {
    let start = ground_distance(from, other);
    let end = ground_distance(to, other);
    if end >= min || end >= start || !same_floor(to, other) {
        return to;
    }
    if start < min - EDGE_TOLERANCE {
        return from;
    }
    let mut away = (to - other).horizontal().normalize();
    if away == V3::ZERO {
        away = (from - other).horizontal().normalize();
    }
    V3::new(other.x + away.x * min, to.y, other.z + away.z * min)
}

/// Like [`keep_clear`], but a step aimed (almost) straight at the other
/// body does not stall there: when the cut step would make less than half
/// its way, the body steps round the other one by the full step instead,
/// always turning the same way (anticlockwise seen from above). A body that
/// already overlaps only gets [`keep_clear`].
pub fn step_round(from: V3, to: V3, other: V3, min: f32) -> V3 {
    let cut = keep_clear(from, to, other, min);
    let wanted = ground_distance(from, to);
    let start = ground_distance(from, other);
    if 2.0 * ground_distance(from, cut) >= wanted || start < min - EDGE_TOLERANCE {
        return cut;
    }
    let radial = (from - other).horizontal().scale(1.0 / start);
    let round = from + V3::new(radial.z, 0.0, -radial.x).scale(wanted);
    let away = (round - other).horizontal().normalize();
    V3::new(other.x + away.x * min, to.y, other.z + away.z * min)
}

/// Seconds a guard who gives way in a narrow passage waits at most before
/// he goes on.
pub const GIVE_WAY_WAIT: f32 = 3.0;

/// Two guards meet head-on when their headings on the ground lie more than
/// 90° apart. A guard who stands has no heading (zero) and meets nobody.
pub fn head_on(heading: V3, other: V3) -> bool {
    heading != V3::ZERO && other != V3::ZERO && heading.horizontal().dot(other.horizontal()) < 0.0
}

/// True when a guard walks the same way as one in front of him: headings
/// 90° or less apart, both walking.
pub fn same_way(heading: V3, other: V3) -> bool {
    heading != V3::ZERO && other != V3::ZERO && heading.horizontal().dot(other.horizontal()) >= 0.0
}

/// True when guard `me` gives way to guard `other` in a passage where they
/// cannot pass each other; each comes with whether he is hunting (alerted,
/// pursuing or searching). A hunting guard has right of way over a calm
/// one; of two hunting or two calm guards, the one with the higher id
/// gives way.
pub fn gives_way(me: (GuardId, bool), other: (GuardId, bool)) -> bool {
    match (me.1, other.1) {
        (true, false) => false,
        (false, true) => true,
        _ => me.0 > other.0,
    }
}

/// True when a body at `other` has passed one at `me` who faces along
/// `ahead`: its centre lies more than [`BODY_CONTACT`] behind him.
pub fn has_passed(me: V3, ahead: V3, other: V3) -> bool {
    (other - me)
        .horizontal()
        .dot(ahead.horizontal().normalize())
        < -BODY_CONTACT
}

/// True when a body at `me` stands at least [`BODY_CONTACT`] to one side of
/// the path of a body at `other` walking along `heading`.
pub fn beside_path(me: V3, other: V3, heading: V3) -> bool {
    let d = (me - other).horizontal();
    let along = heading.horizontal().normalize();
    (d - along.scale(d.dot(along))).len() >= BODY_CONTACT
}

#[cfg(test)]
mod tests;
