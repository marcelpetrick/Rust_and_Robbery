// SPDX-License-Identifier: GPL-3.0-or-later
//! Small engine-independent vector math.
//!
//! The game crate converts [`V3`] to and from its engine vector type, so the
//! rules in this crate never depend on the engine.

use std::ops::{Add, Mul, Neg, Sub};

use serde::{Deserialize, Serialize};

/// Lengths below this are treated as zero.
pub const EPSILON: f32 = 1.0e-6;

/// A three-component vector in metres. `y` points up.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct V3 {
    /// East-west component.
    pub x: f32,
    /// Vertical component (up is positive).
    pub y: f32,
    /// North-south component.
    pub z: f32,
}

impl V3 {
    /// The zero vector.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    /// Unit vector pointing up.
    pub const UP: Self = Self::new(0.0, 1.0, 0.0);
    /// Default forward direction (negative z).
    pub const FORWARD: Self = Self::new(0.0, 0.0, -1.0);

    /// Creates a vector from its components.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Dot product.
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Squared length.
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// Euclidean length.
    pub fn len(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Multiplies every component by `s`.
    #[must_use]
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    /// Unit vector in the same direction, or [`V3::ZERO`] for a (near) zero vector.
    #[must_use]
    pub fn normalize(self) -> Self {
        let len = self.len();
        if len < EPSILON {
            Self::ZERO
        } else {
            self.scale(1.0 / len)
        }
    }

    /// Distance between two points.
    pub fn distance(self, other: Self) -> f32 {
        (self - other).len()
    }

    /// The same vector with its vertical component removed.
    #[must_use]
    pub fn horizontal(self) -> Self {
        Self::new(self.x, 0.0, self.z)
    }

    /// Linear interpolation from `self` (t = 0) to `other` (t = 1).
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self).scale(t)
    }

    /// Components as an array `[x, y, z]`.
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for V3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        self.scale(rhs)
    }
}

impl Neg for V3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Clamps a value into `0.0..=1.0`.
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Smooth Hermite step: 0 at or below `edge0`, 1 at or above `edge1`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp01((x - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Asserts two floats are equal within `1e-5`.
    #[track_caller]
    pub(crate) fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1.0e-5, "{a} != {b}");
    }

    /// Asserts two vectors are equal within `1e-5` per component.
    #[track_caller]
    pub(crate) fn close_v(a: V3, b: V3) {
        close(a.x, b.x);
        close(a.y, b.y);
        close(a.z, b.z);
    }

    #[test]
    fn arithmetic_operators_work_per_component() {
        let a = V3::new(1.0, 2.0, 3.0);
        let b = V3::new(0.5, -1.0, 4.0);
        assert_eq!(a + b, V3::new(1.5, 1.0, 7.0));
        assert_eq!(a - b, V3::new(0.5, 3.0, -1.0));
        assert_eq!(a * 2.0, V3::new(2.0, 4.0, 6.0));
        assert_eq!(a.scale(-1.0), -a);
        assert_eq!(-a, V3::new(-1.0, -2.0, -3.0));
    }

    #[test]
    fn dot_length_and_distance() {
        let a = V3::new(3.0, 0.0, 4.0);
        close(a.dot(V3::new(1.0, 2.0, 3.0)), 15.0);
        close(a.length_squared(), 25.0);
        close(a.len(), 5.0);
        close(V3::ZERO.distance(a), 5.0);
        close(a.distance(a), 0.0);
    }

    #[test]
    fn normalize_gives_unit_length_or_zero() {
        close_v(V3::new(0.0, 0.0, -7.0).normalize(), V3::FORWARD);
        close(V3::new(1.0, 2.0, 2.0).normalize().len(), 1.0);
        assert_eq!(V3::ZERO.normalize(), V3::ZERO);
        assert_eq!(V3::new(1.0e-8, 0.0, 0.0).normalize(), V3::ZERO);
    }

    #[test]
    fn horizontal_lerp_and_array() {
        assert_eq!(V3::new(1.0, 9.0, 2.0).horizontal(), V3::new(1.0, 0.0, 2.0));
        let a = V3::new(0.0, 0.0, 0.0);
        let b = V3::new(2.0, 4.0, -2.0);
        assert_eq!(a.lerp(b, 0.5), V3::new(1.0, 2.0, -1.0));
        assert_eq!(a.lerp(b, 1.0), b);
        assert_eq!(b.to_array(), [2.0, 4.0, -2.0]);
        assert_eq!(V3::default(), V3::ZERO);
        assert_eq!(V3::UP, V3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn clamp_and_smoothstep() {
        close(clamp01(-0.5), 0.0);
        close(clamp01(0.25), 0.25);
        close(clamp01(3.0), 1.0);
        close(smoothstep(0.0, 1.0, -1.0), 0.0);
        close(smoothstep(0.0, 1.0, 0.5), 0.5);
        close(smoothstep(0.0, 2.0, 0.5), 0.156_25);
        close(smoothstep(0.0, 1.0, 2.0), 1.0);
    }

    #[test]
    fn serde_round_trip() {
        let v = V3::new(1.5, -2.0, 0.25);
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, r#"{"x":1.5,"y":-2.0,"z":0.25}"#);
        assert_eq!(serde_json::from_str::<V3>(&json).unwrap(), v);
    }
}
