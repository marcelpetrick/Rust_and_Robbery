// SPDX-License-Identifier: GPL-3.0-or-later
//! Seeded, tileable noise used to paint the procedural textures.
//!
//! Every function here is pure and deterministic: the same inputs always give
//! the same output on every platform. All noise is periodic so the textures
//! tile without seams when the sampler repeats them.

/// Hashes a lattice point and a seed into 32 well-mixed bits.
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    // A small integer mixer (variant of the "lowbias32" finaliser).
    let mut h = seed
        ^ (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77).rotate_left(13);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h
}

/// Maps 32 hash bits to a float in `[0, 1)`.
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

/// Random value in `[0, 1)` at an integer lattice point.
pub fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    unit(hash2(x, y, seed))
}

/// Smooth Hermite fade `3t² − 2t³` used for interpolation weights.
pub fn fade(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Linear interpolation.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Tileable 2D value noise in `[0, 1)` with the same period on both axes.
///
/// The lattice repeats every `period` cells in both directions, so sampling
/// `x` and `x + period` gives the same value. `period` must be at least 1.
pub fn value_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    value_noise_xy(x, y, period, period, seed)
}

/// Tileable 2D value noise in `[0, 1)` with separate periods per axis, for
/// stretched patterns such as wood grain. Both periods must be at least 1.
pub fn value_noise_xy(x: f32, y: f32, period_x: i32, period_y: i32, seed: u32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let tx = fade(x - x0);
    let ty = fade(y - y0);
    let ix = x0 as i32;
    let iy = y0 as i32;
    let (xa, xb) = (ix.rem_euclid(period_x), (ix + 1).rem_euclid(period_x));
    let (ya, yb) = (iy.rem_euclid(period_y), (iy + 1).rem_euclid(period_y));
    let top = lerp(lattice(xa, ya, seed), lattice(xb, ya, seed), tx);
    let bottom = lerp(lattice(xa, yb, seed), lattice(xb, yb, seed), tx);
    lerp(top, bottom, ty)
}

/// Fractal sum of tileable value noise, normalised to `[0, 1)`.
///
/// Each octave doubles the frequency and the period, and halves the weight.
/// `octaves` of 0 is treated as 1.
pub fn fbm(x: f32, y: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut weight = 1.0;
    let mut total = 0.0;
    let mut frequency = 1.0;
    let mut p = period;
    for octave in 0..octaves.max(1) {
        sum += weight * value_noise(x * frequency, y * frequency, p, seed.wrapping_add(octave));
        total += weight;
        weight *= 0.5;
        frequency *= 2.0;
        p *= 2;
    }
    sum / total
}

/// Result of a cellular (Worley) noise lookup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// Distance to the nearest feature point, in cell units.
    pub f1: f32,
    /// Distance to the second nearest feature point, in cell units.
    pub f2: f32,
    /// Stable hash of the nearest cell, for per-stone colour variation.
    pub id: u32,
}

/// Tileable cellular noise: one jittered feature point per lattice cell.
///
/// `jitter` in `[0, 1]` controls how far each point may stray from its cell
/// centre. The pattern repeats every `period` cells.
pub fn cellular(x: f32, y: f32, period: i32, jitter: f32, seed: u32) -> Cell {
    let cx = x.floor() as i32;
    let cy = y.floor() as i32;
    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    let mut id = 0;
    for oy in -1..=1 {
        for ox in -1..=1 {
            let gx = cx + ox;
            let gy = cy + oy;
            let wx = gx.rem_euclid(period);
            let wy = gy.rem_euclid(period);
            let h = hash2(wx, wy, seed);
            let px = gx as f32 + 0.5 + (unit(h) - 0.5) * jitter;
            let py = gy as f32 + 0.5 + (unit(h.rotate_left(16)) - 0.5) * jitter;
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = h;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    Cell { f1, f2, id }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic_and_seed_sensitive() {
        assert_eq!(hash2(3, -7, 42), hash2(3, -7, 42));
        assert_ne!(hash2(3, -7, 42), hash2(3, -7, 43));
        assert_ne!(hash2(3, -7, 42), hash2(-7, 3, 42));
        assert_ne!(hash2(0, 0, 0), hash2(1, 0, 0));
    }

    #[test]
    fn hash_has_a_known_value() {
        // Pins the mixer so that textures stay identical across refactors.
        assert_eq!(hash2(0, 0, 0), 0);
        assert_eq!(hash2(1, 2, 3), hash2(1, 2, 3));
        let h = hash2(1, 0, 0);
        assert_eq!(h, {
            let mut h: u32 = 0x9E37_79B1;
            h ^= h >> 16;
            h = h.wrapping_mul(0x7FEB_352D);
            h ^= h >> 15;
            h = h.wrapping_mul(0x846C_A68B);
            h ^= h >> 16;
            h
        });
    }

    #[test]
    fn unit_maps_extremes() {
        assert!(unit(0).abs() < f32::EPSILON);
        let top = unit(u32::MAX);
        assert!(top < 1.0);
        assert!(top > 0.999_99);
        assert!((unit(0x8000_0000) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn fade_and_lerp_known_values() {
        assert!(fade(0.0).abs() < f32::EPSILON);
        assert!((fade(1.0) - 1.0).abs() < f32::EPSILON);
        assert!((fade(0.5) - 0.5).abs() < f32::EPSILON);
        assert!((fade(0.25) - 0.156_25).abs() < 1e-6);
        assert!((lerp(2.0, 6.0, 0.25) - 3.0).abs() < f32::EPSILON);
    }

    #[test]
    fn value_noise_hits_lattice_values_at_integer_points() {
        let v = value_noise(2.0, 3.0, 8, 9);
        assert!((v - lattice(2, 3, 9)).abs() < 1e-6);
        let mid = value_noise(2.5, 3.0, 8, 9);
        let expect = f32::midpoint(lattice(2, 3, 9), lattice(3, 3, 9));
        assert!((mid - expect).abs() < 1e-6);
        let mid_y = value_noise(2.0, 3.5, 8, 9);
        let expect_y = f32::midpoint(lattice(2, 3, 9), lattice(2, 4, 9));
        assert!((mid_y - expect_y).abs() < 1e-6);
    }

    #[test]
    fn value_noise_is_in_range_and_tiles() {
        for i in 0..400 {
            let x = i as f32 * 0.173 - 20.0;
            let y = i as f32 * 0.311 - 31.0;
            let v = value_noise(x, y, 4, 7);
            assert!((0.0..1.0).contains(&v), "{v}");
            let shifted = value_noise(x + 4.0, y - 8.0, 4, 7);
            assert!((v - shifted).abs() < 1e-4, "{v} vs {shifted}");
        }
    }

    #[test]
    fn stretched_noise_tiles_on_each_axis_separately() {
        for i in 0..200 {
            let x = i as f32 * 0.173;
            let y = i as f32 * 1.311;
            let v = value_noise_xy(x, y, 3, 40, 2);
            assert!((0.0..1.0).contains(&v));
            assert!((v - value_noise_xy(x + 3.0, y, 3, 40, 2)).abs() < 1e-4);
            assert!((v - value_noise_xy(x, y + 40.0, 3, 40, 2)).abs() < 1e-4);
        }
        assert!(
            (value_noise(1.5, 2.5, 4, 1) - value_noise_xy(1.5, 2.5, 4, 4, 1)).abs() < f32::EPSILON
        );
    }

    #[test]
    fn fbm_is_in_range_tiles_and_is_deterministic() {
        for i in 0..200 {
            let x = i as f32 * 0.137;
            let y = i as f32 * 0.071;
            let v = fbm(x, y, 4, 4, 11);
            assert!((0.0..1.0).contains(&v));
            assert!((v - fbm(x + 4.0, y + 4.0, 4, 4, 11)).abs() < 1e-4);
            assert!((v - fbm(x, y, 4, 4, 11)).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn fbm_with_one_octave_equals_value_noise_and_zero_is_one() {
        let a = fbm(1.3, 2.7, 4, 1, 5);
        assert!((a - value_noise(1.3, 2.7, 4, 5)).abs() < 1e-6);
        let z = fbm(1.3, 2.7, 4, 0, 5);
        assert!((z - a).abs() < 1e-6);
    }

    #[test]
    fn fbm_two_octaves_weights_second_half() {
        let v = fbm(1.3, 2.7, 4, 2, 5);
        let expect = (value_noise(1.3, 2.7, 4, 5) + 0.5 * value_noise(2.6, 5.4, 8, 6)) / 1.5;
        assert!((v - expect).abs() < 1e-6);
    }

    #[test]
    fn fbm_differs_between_seeds() {
        let a: f32 = (0..50).map(|i| fbm(i as f32 * 0.3, 0.7, 8, 3, 1)).sum();
        let b: f32 = (0..50).map(|i| fbm(i as f32 * 0.3, 0.7, 8, 3, 2)).sum();
        assert!((a - b).abs() > 0.01);
    }

    #[test]
    fn cellular_orders_distances_and_tiles() {
        for i in 0..200 {
            let x = i as f32 * 0.217;
            let y = i as f32 * 0.093 + 1.0;
            let c = cellular(x, y, 5, 0.8, 3);
            assert!(c.f1 <= c.f2);
            assert!(c.f1 >= 0.0);
            // With jitter < 1 the nearest point is never farther than ~1.2 cells.
            assert!(c.f1 < 1.3);
            let t = cellular(x + 5.0, y + 10.0, 5, 0.8, 3);
            assert!((c.f1 - t.f1).abs() < 1e-4);
            assert!((c.f2 - t.f2).abs() < 1e-4);
            assert_eq!(c.id, t.id);
        }
    }

    #[test]
    fn cellular_without_jitter_is_a_regular_grid() {
        let c = cellular(0.5, 0.5, 4, 0.0, 1);
        assert!(c.f1.abs() < 1e-6);
        assert!((c.f2 - 1.0).abs() < 1e-6);
        assert_eq!(c.id, hash2(0, 0, 1));
        let edge = cellular(1.0, 0.5, 4, 0.0, 1);
        assert!((edge.f1 - 0.5).abs() < 1e-6);
        assert!((edge.f2 - 0.5).abs() < 1e-6);
    }
}
