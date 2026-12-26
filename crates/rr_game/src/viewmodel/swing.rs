// SPDX-License-Identifier: GPL-3.0-or-later
//! Poses of the sword and the blackjack during a blow, as pure functions of
//! the blow's time, and the fading trail behind the sword's point.
//!
//! A pose is a [`Key`]: where the hand is and how the weapon is turned
//! (yaw, pitch, tilt and a roll about the blade). Between keys every
//! number is blended, so a blow is continuous. The phases come from
//! [`super::blow`]:
//!
//! - **Slash**: rest to the wind-up on one side (eased in and out), then one
//!   curve through the contact key to the follow-through on the other side.
//!   The curve is eased so it is fastest at contact, half-way through the
//!   arc; the wrist rolls the edge round on the way. Then back to rest.
//! - **Thrust**: the same wind-up, a short pull back, a lunge that ends
//!   with the point furthest out (the contact), and back to rest.
//! - **Cosh**: raise the blackjack high, strike down with growing speed to
//!   the contact, bounce a little, and back to rest.
//!
//! Every blow starts and ends exactly at the rest pose. All positions are
//! in viewmodel camera space (see [`super::pose`]).

use super::blow::{
    BLEND, Blow, COSH_BOUNCE, COSH_RAISE, COSH_RECOVER, COSH_STRIKE, SLASH_ARC, SLASH_RECOVER,
    SLASH_WIND_UP, Stroke, THRUST_LUNGE, THRUST_PULL, THRUST_RECOVER,
};
use super::pose::{BLACKJACK_REST, SWORD_REST};
use super::shapes::{GUARD_Y, SWORD_POINT};
use bevy::prelude::*;

/// Samples along the sword's trail.
pub const TRAIL_SAMPLES: usize = 4;
/// Seconds between two trail samples.
pub const TRAIL_STEP: f32 = 0.008;
/// Opacity of the newest edge of the trail, at the point.
pub const TRAIL_ALPHA: f32 = 0.22;
/// Where the trail starts along the blade, as a height above the hand:
/// the start of the outer third of the blade.
pub const TRAIL_ROOT: f32 = 0.57;
/// Width of the oldest edge of the trail, as a share of the newest.
pub const TRAIL_TAIL: f32 = 0.25;
// A faint trail behind the outer third of the blade (X3 of the swing
// study).
const _: () = assert!(TRAIL_ALPHA <= 0.25);
const _: () = assert!(TRAIL_ROOT - GUARD_Y >= (SWORD_POINT - GUARD_Y) * 2.0 / 3.0);
/// The trail shows only while the point moves faster than this (m/s).
pub const TRAIL_SPEED: f32 = 4.0;
/// Seconds back over which the point's speed is measured.
pub const SPEED_STEP: f32 = 0.002;
/// Camera kick at contact, in radians (pitch down, yaw with the cut).
pub const KICK: f32 = 0.012;
/// Seconds for the camera kick to fade to a third.
pub const KICK_FADE: f32 = 0.06;
/// Idle sway of a weapon at rest, in metres.
pub const IDLE_SWAY: f32 = 0.004;

/// One pose of a weapon about the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    /// The hand.
    pub pos: Vec3,
    /// Turn about the vertical axis.
    pub yaw: f32,
    /// Tip forward (negative) or back.
    pub pitch: f32,
    /// Lean sideways: positive leans the tip left.
    pub tilt: f32,
    /// Roll about the blade.
    pub roll: f32,
}

impl Key {
    /// A pose without yaw or roll.
    pub const fn new(pos: Vec3, pitch: f32, tilt: f32) -> Self {
        Self {
            pos,
            yaw: 0.0,
            pitch,
            tilt,
            roll: 0.0,
        }
    }

    /// The same pose turned by `yaw` and rolled by `roll`.
    #[must_use]
    pub const fn turned(self, yaw: f32, roll: f32) -> Self {
        Self { yaw, roll, ..self }
    }

    /// The rotation of this pose.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_x(self.pitch)
            * Quat::from_rotation_z(self.tilt)
            * Quat::from_rotation_y(self.roll)
    }

    /// The transform of this pose.
    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.pos).with_rotation(self.rotation())
    }

    /// Blend of the poses with weights.
    fn weighted(parts: &[(Self, f32)]) -> Self {
        parts.iter().fold(
            Self {
                pos: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                tilt: 0.0,
                roll: 0.0,
            },
            |acc, (k, w)| Self {
                pos: acc.pos + k.pos * *w,
                yaw: acc.yaw + k.yaw * w,
                pitch: acc.pitch + k.pitch * w,
                tilt: acc.tilt + k.tilt * w,
                roll: acc.roll + k.roll * w,
            },
        )
    }
}

/// Straight blend from `a` (`s = 0`) to `b` (`s = 1`).
pub fn mix(a: Key, b: Key, s: f32) -> Key {
    Key::weighted(&[(a, 1.0 - s), (b, s)])
}

/// A curve from `a` to `c` that passes through `b` at `s = 0.5` with
/// its speed unbroken there.
pub fn through(from: Key, mid: Key, to: Key, s: f32) -> Key {
    let ctrl = Key::weighted(&[(mid, 2.0), (from, -0.5), (to, -0.5)]);
    let rest = 1.0 - s;
    Key::weighted(&[(from, rest * rest), (ctrl, 2.0 * s * rest), (to, s * s)])
}

/// Eased progress through a phase `t` seconds into `len`: slow, fast in
/// the middle, slow (smoothstep, 3u² − 2u³).
pub fn ease(t: f32, len: f32) -> f32 {
    let u = (t / len).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Progress through the fast arc of a cut `t` seconds into `len`: half
/// even, half eased, so the blade leaves the wind-up and reaches the
/// follow-through at half its mean speed and keeps close to the blade of
/// the rules, which sweeps the arc evenly (`rr_core::arc`).
pub fn cut_ease(t: f32, len: f32) -> f32 {
    f32::midpoint((t / len).clamp(0.0, 1.0), ease(t, len))
}

/// The sword at rest: low on the right, the blade leaning far forward and
/// a little to the right, so it rises to the upper left in the picture
/// and keeps clear of the middle.
pub const SWORD_KEY: Key = Key::new(SWORD_REST, -1.25, 0.0).turned(-0.2, 0.0);
/// Wind-up of a cut from the right: the hand high on the right, the blade
/// cocked up and over to the right with the edge rolled round, so the cut
/// runs down to the low left (X4 of the swing study).
pub const WIND_RIGHT: Key =
    Key::new(Vec3::new(0.245, -0.065, -0.545), -0.535, -0.75).turned(0.075, 0.56);
/// Follow-through of a cut from the right: low on the left, the edge
/// rolled the other way.
pub const FOLLOW_LEFT: Key =
    Key::new(Vec3::new(-0.1, -0.26, -0.505), -1.59, 0.835).turned(0.195, -0.51);
/// Wind-up of a cut from the left: where the cut from the right ended, so
/// the next cut runs back up the same diagonal.
pub const WIND_LEFT: Key = FOLLOW_LEFT;
/// Follow-through of a cut from the left: where the cut from the right
/// began.
pub const FOLLOW_RIGHT: Key = WIND_RIGHT;
/// Contact: the arm stretched, the shoulder leaning in, the blade level
/// and the point just right of and below the middle. Its point reaches
/// 1.52 m on level ground; the view's step makes up the rest of the
/// slash's reach (see [`super::step`]).
pub const CONTACT: Key = Key::new(Vec3::new(0.07, -0.24, -0.733), -1.3, 0.12).turned(-0.1, 0.0);
/// Before the lunge: the hand drawn back a few centimetres and low on the
/// right, the point level with the eye just right of the middle (X6 of
/// the swing study). From there the lunge drives the point fast enough
/// for the whole trail at contact.
pub const THRUST_READY: Key =
    Key::new(Vec3::new(0.28, -0.26, -0.475), -1.22, 0.15).turned(-0.2, 0.0);
/// End of the lunge: the arm out, the point furthest forward and in the
/// middle of the picture.
pub const THRUST_OUT: Key =
    Key::new(Vec3::new(0.045, -0.16, -0.74), -1.42, 0.18).turned(-0.27, 0.0);

/// The blackjack at rest: up and forward, leaning slightly inwards.
pub const BLACKJACK_KEY: Key = Key::new(BLACKJACK_REST, -0.85, 0.3);
/// The blackjack raised high, the sap tipped back.
pub const COSH_UP: Key = Key::new(Vec3::new(0.2, -0.1, -0.5), 0.35, 0.2).turned(0.1, 0.0);
/// The blackjack at the end of its strike: the arm stretched down and
/// forward, the sap low in the middle third of the picture (X5 of the
/// swing study).
pub const COSH_HIT: Key = Key::new(Vec3::new(0.16, -0.26, -0.78), -1.35, -0.1).turned(-0.2, 0.0);
/// The top of the bounce after the strike.
pub const COSH_BOUNCE_KEY: Key =
    Key::new(Vec3::new(0.17, -0.23, -0.72), -1.4, -0.08).turned(-0.25, 0.0);

/// The wind-up and follow-through keys of a cut from one side.
fn sides(from_right: bool) -> (Key, Key) {
    if from_right {
        (WIND_RIGHT, FOLLOW_LEFT)
    } else {
        (WIND_LEFT, FOLLOW_RIGHT)
    }
}

/// The sword's pose `t` seconds into a stroke.
pub fn sword_key(stroke: Stroke, t: f32) -> Key {
    let (from_right, thrust) = match stroke {
        Stroke::Slash { from_right } => (from_right, false),
        Stroke::Thrust { from_right } => (from_right, true),
        Stroke::Cosh => return SWORD_KEY,
    };
    let (wind, follow) = sides(from_right);
    if t < SLASH_WIND_UP {
        return mix(SWORD_KEY, wind, ease(t, SLASH_WIND_UP));
    }
    let t = t - SLASH_WIND_UP;
    if !thrust {
        if t < SLASH_ARC {
            return through(wind, CONTACT, follow, cut_ease(t, SLASH_ARC));
        }
        return mix(follow, SWORD_KEY, ease(t - SLASH_ARC, SLASH_RECOVER));
    }
    if t < THRUST_PULL {
        return mix(wind, THRUST_READY, ease(t, THRUST_PULL));
    }
    let t = t - THRUST_PULL;
    if t < THRUST_LUNGE {
        // Accelerating all the way: the point is fastest and furthest out
        // at the end of the lunge.
        let u = t / THRUST_LUNGE;
        return mix(THRUST_READY, THRUST_OUT, u * u);
    }
    mix(
        THRUST_OUT,
        SWORD_KEY,
        ease(t - THRUST_LUNGE, THRUST_RECOVER),
    )
}

/// The blackjack's pose `t` seconds into a cosh.
pub fn blackjack_key(t: f32) -> Key {
    if t < COSH_RAISE {
        return mix(BLACKJACK_KEY, COSH_UP, ease(t, COSH_RAISE));
    }
    let t = t - COSH_RAISE;
    if t < COSH_STRIKE {
        // Speeding up until it lands.
        let u = t / COSH_STRIKE;
        return mix(COSH_UP, COSH_HIT, u * u);
    }
    let t = t - COSH_STRIKE;
    if t < COSH_BOUNCE {
        let u = t / COSH_BOUNCE;
        return mix(
            COSH_HIT,
            COSH_BOUNCE_KEY,
            (u * std::f32::consts::FRAC_PI_2).sin(),
        );
    }
    mix(
        COSH_BOUNCE_KEY,
        BLACKJACK_KEY,
        ease(t - COSH_BOUNCE, COSH_RECOVER),
    )
}

/// Key of the sword during `blow`, or at rest without one.
pub fn sword_at(blow: Option<&Blow>) -> Key {
    blow.map_or(SWORD_KEY, |b| sword_key(b.stroke, b.t))
}

/// Key of the blackjack during `blow`, or at rest without one.
pub fn blackjack_at(blow: Option<&Blow>) -> Key {
    blow.map_or(BLACKJACK_KEY, |b| blackjack_key(b.t))
}

/// Pose of the sword during `blow`, or at rest without one.
pub fn sword_pose(blow: Option<&Blow>) -> Transform {
    sword_at(blow).transform()
}

/// Pose of the blackjack during `blow`, or at rest without one.
pub fn blackjack_pose(blow: Option<&Blow>) -> Transform {
    blackjack_at(blow).transform()
}

/// `now`, eased in over [`BLEND`] from `from`: where the last drawn blow
/// stood when this one began, `age` seconds ago. So a blow started while
/// the last one still comes back starts from where the weapon is.
pub fn eased_in(now: Key, from: Option<(Key, f32)>) -> Key {
    from.map_or(now, |(old, age)| mix(old, now, ease(age, BLEND)))
}

/// A slow breathing sway of a weapon at rest, in metres.
pub fn idle_sway(secs: f32) -> Vec3 {
    Vec3::new((secs * 1.3).sin(), (secs * 2.1).sin() * 0.7, 0.0) * IDLE_SWAY
}

/// Camera kick of a blow `t` seconds in: nothing before contact, then a
/// small nod (pitch, yaw) that fades. The yaw follows the cut.
pub fn kick(stroke: Stroke, t: f32) -> Vec2 {
    let since = t - stroke.contact();
    if since < 0.0 {
        return Vec2::ZERO;
    }
    let side = match stroke {
        Stroke::Slash { from_right: true } => 1.0,
        Stroke::Slash { from_right: false } => -1.0,
        Stroke::Thrust { .. } | Stroke::Cosh => 0.0,
    };
    Vec2::new(-1.0, 0.5 * side) * KICK * (-since / KICK_FADE).exp()
}

/// How fast the sword's point came to where it is `t` seconds into a
/// stroke, in metres per second.
pub fn tip_speed(stroke: Stroke, t: f32) -> f32 {
    let point = |at| {
        sword_key(stroke, at)
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT)
    };
    point(t).distance(point(t - SPEED_STEP)) / SPEED_STEP
}

/// One edge of the trail: the blade point and a point down the blade, and
/// how opaque the trail is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrailEdge {
    /// The sword's point.
    pub tip: Vec3,
    /// A point down the blade.
    pub root: Vec3,
    /// Opacity, `0..=1`.
    pub alpha: f32,
}

/// The trail behind the sword's point at blow time `t`: the blade at the
/// last few moments, newest first. It shows only in the fast part of a
/// sword blow while the point moves faster than [`TRAIL_SPEED`], so never
/// at rest, in a wind-up or in a recovery. Each edge reaches from the
/// point a little way down the blade, narrower and fainter with age, and
/// the oldest is fully clear. Fewer than two edges make no trail.
pub fn trail(stroke: Stroke, t: f32) -> Vec<TrailEdge> {
    let start = stroke.fast_start();
    let end = start + stroke.fast_length();
    let fast = |at: f32| at > start && at <= end && tip_speed(stroke, at) >= TRAIL_SPEED;
    let times: Vec<f32> = (0..TRAIL_SAMPLES)
        .map(|k| t - TRAIL_STEP * k as f32)
        .take_while(|at| fast(*at))
        .collect();
    if times.len() < 2 {
        return Vec::new();
    }
    let last = (times.len() - 1) as f32;
    times
        .iter()
        .enumerate()
        .map(|(k, at)| {
            let age = k as f32 / last;
            let pose = sword_key(stroke, *at).transform();
            let tip = pose.transform_point(Vec3::Y * SWORD_POINT);
            let root = pose.transform_point(Vec3::Y * TRAIL_ROOT);
            let fade = 1.0 - age;
            TrailEdge {
                tip,
                root: tip.lerp(root, 1.0 - (1.0 - TRAIL_TAIL) * age),
                alpha: TRAIL_ALPHA * fade * fade,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
