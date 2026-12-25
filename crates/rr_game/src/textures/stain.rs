// SPDX-License-Identifier: GPL-3.0-or-later
//! Stains of an old town, painted in code (WISH-089): rust that ran down
//! from iron fittings, damp at the foot of a wall, moss, patches where the
//! plaster fell off and shows the stones behind it, cracks and missing
//! stones.
//!
//! Each stain is an atlas of four variants in a 2 × 2 grid. Every variant
//! keeps a clear border, so a decal can show one quarter and the mipmaps
//! never bleed into a neighbour. Colours are sRGB bytes with straight
//! alpha.

use super::noise::{cellular, fbm, hash2, unit};
use super::patterns::{Rgb, mix, smoothstep};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Variants in each atlas.
pub const VARIANTS: u32 = 4;

/// Depth bias of every stain, on top of the few millimetres it floats in
/// front of the wall.
pub const DEPTH_BIAS: f32 = 4.0;

/// Part of a variant's edge kept clear on each side.
const MARGIN: f32 = 0.04;

/// Rust, dark and fresh (sRGB).
const RUST_DARK: Rgb = [0.24, 0.13, 0.07];
/// Rust, orange where it ran thin.
const RUST_LIGHT: Rgb = [0.55, 0.29, 0.12];
/// Damp stone.
const DAMP_DARK: Rgb = [0.09, 0.10, 0.07];
/// Damp stone with a green tinge.
const DAMP_GREEN: Rgb = [0.15, 0.17, 0.10];
/// Moss in the shade.
const MOSS_DARK: Rgb = [0.13, 0.20, 0.06];
/// Moss in the light.
const MOSS_LIGHT: Rgb = [0.33, 0.40, 0.12];
/// Stones behind the plaster.
const STONE_DARK: Rgb = [0.38, 0.34, 0.29];
/// Light stones behind the plaster.
const STONE_LIGHT: Rgb = [0.62, 0.57, 0.49];
/// Mortar between the stones.
const MORTAR: Rgb = [0.30, 0.28, 0.25];
/// The inside of a crack or a hole.
const GAP: Rgb = [0.06, 0.05, 0.045];

/// One kind of stain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stain {
    /// Rust that ran down the wall under an iron fitting.
    Streak,
    /// A dark, damp band that rises from the foot of a wall.
    Damp,
    /// A patch of moss.
    Moss,
    /// A patch of fallen plaster with the stones behind it.
    Plaster,
    /// A thin crack.
    Crack,
    /// A missing stone: a dark recess with a broken rim.
    Hole,
}

impl Stain {
    /// Every stain.
    pub const ALL: [Self; 6] = [
        Self::Streak,
        Self::Damp,
        Self::Moss,
        Self::Plaster,
        Self::Crack,
        Self::Hole,
    ];

    /// Edge of the atlas in pixels at full quality: the two with stones in
    /// them get more.
    pub fn edge(self) -> u32 {
        match self {
            Self::Plaster | Self::Hole => 512,
            _ => 256,
        }
    }

    /// How the stain lies on the wall: soft washes blend, the others are
    /// cut out (cheaper, and they sort like solid surfaces).
    pub fn alpha_mode(self) -> AlphaMode {
        match self {
            Self::Streak | Self::Damp => AlphaMode::Blend,
            _ => AlphaMode::Mask(0.5),
        }
    }

    /// Perceptual roughness: damp stone shines a little.
    pub fn roughness(self) -> f32 {
        match self {
            Self::Damp => 0.62,
            Self::Streak => 0.86,
            Self::Plaster => 0.9,
            Self::Moss | Self::Crack | Self::Hole => 0.96,
        }
    }

    /// Colour of the clear pixels, so mipmaps fade to the stain's own hue.
    fn rest(self) -> Rgb {
        match self {
            Self::Streak => RUST_DARK,
            Self::Damp => DAMP_DARK,
            Self::Moss => MOSS_DARK,
            Self::Plaster => STONE_DARK,
            Self::Crack | Self::Hole => GAP,
        }
    }

    /// Colour and alpha at (`x`, `y`) of one variant, both in `0..1`
    /// with `y` down.
    fn texel(self, x: f32, y: f32, seed: u32) -> (Rgb, f32) {
        match self {
            Self::Streak => streak(x, y, seed),
            Self::Damp => damp(x, y, seed),
            Self::Moss => moss(x, y, seed),
            Self::Plaster => plaster(x, y, seed),
            Self::Crack => crack(x, y, seed),
            Self::Hole => hole(x, y, seed),
        }
    }
}

/// The atlas of `stain`, `edge` pixels wide (RGBA8, sRGB).
pub fn paint(stain: Stain, edge: u32) -> Vec<u8> {
    let half = (edge / 2).max(1);
    let rest = stain.rest();
    let mut out = Vec::with_capacity((edge * edge * 4) as usize);
    for py in 0..edge {
        for px in 0..edge {
            let variant = (py / half).min(1) * 2 + (px / half).min(1);
            let x = ((px % half) as f32 + 0.5) / half as f32;
            let y = ((py % half) as f32 + 0.5) / half as f32;
            let inside = (MARGIN..1.0 - MARGIN).contains(&x) && (MARGIN..1.0 - MARGIN).contains(&y);
            let seed = 0x5741_0000 + (stain as u32) * 16 + variant;
            let (c, a) = if inside {
                stain.texel(x, y, seed)
            } else {
                (rest, 0.0)
            };
            out.extend(c.map(byte));
            out.push(byte(a));
        }
    }
    out
}

/// A channel in `0..=1` as a byte.
fn byte(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A random number in `0..1` for the `k`th choice of a variant.
fn pick(seed: u32, k: i32) -> f32 {
    unit(hash2(k, 0, seed))
}

/// Rust run-off: three rivulets from the top, narrowing and fading as they
/// run down.
fn streak(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let mut a: f32 = 0.0;
    for k in 0..3 {
        let centre = 0.5 + (pick(seed, k) - 0.5) * 0.4;
        let width = 0.04 + 0.07 * pick(seed, k + 10);
        let length = 0.55 + 0.4 * pick(seed, k + 20);
        let wobble = (fbm(y * 3.0, k as f32 * 1.7, 64, 2, seed) - 0.5) * 0.14 * y;
        let d = (x - centre - wobble) / (width * (1.0 - 0.5 * (y / length).min(1.0)));
        let along = smoothstep(length, length * 0.3, y);
        a += (-d * d).exp() * along * (0.6 + 0.4 * pick(seed, k + 30));
    }
    let grain = fbm(x * 8.0, y * 8.0, 64, 3, seed ^ 0xA5);
    let a = (a.min(1.0) * smoothstep(0.0, 0.07, y) * (0.6 + 0.4 * grain)).min(0.8);
    (mix(RUST_DARK, RUST_LIGHT, 0.25 + 0.5 * y + 0.25 * grain), a)
}

/// Damp rising from the foot: dark below a ragged tide line.
fn damp(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let tide = 0.35 + 0.3 * fbm(x * 4.0, 0.5, 64, 3, seed);
    let wet = smoothstep(tide - 0.06, tide + 0.2, y);
    let sides = smoothstep(0.0, 0.2, x) * smoothstep(1.0, 0.8, x);
    let grain = fbm(x * 6.0, y * 6.0, 64, 3, seed ^ 0x5A);
    let line = 0.15 * (-((y - tide) / 0.025).powi(2)).exp();
    let a = (wet * (0.45 + 0.25 * grain) + line) * sides;
    (mix(DAMP_DARK, DAMP_GREEN, grain), a.min(0.8))
}

/// A patch of moss: clumps that thin out towards the rim.
fn moss(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let radius = (x - 0.5).hypot((y - 0.5) * 1.25) * 2.0;
    let clumps = fbm(x * 5.0, y * 5.0, 64, 4, seed);
    let cell = cellular(x * 10.0, y * 10.0, 64, 0.9, seed ^ 0x33);
    let cover = clumps + 0.6 * (1.0 - radius) - 0.12 * cell.f1;
    let alpha = if cover > 0.68 { 1.0 } else { 0.0 };
    let shade = 0.75 + 0.25 * (cell.f2 - cell.f1).min(1.0);
    let colour = mix(MOSS_DARK, MOSS_LIGHT, 0.5 * unit(cell.id) + 0.5 * clumps);
    (colour.map(|v| v * shade), alpha)
}

/// Fallen plaster: coursed stones inside a ragged outline, shaded under
/// the upper lip of the plaster that is left.
fn plaster(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let (dx, dy) = (x - 0.5, y - 0.5);
    let around = (dy.atan2(dx) / TAU + 0.5) * 8.0;
    let rim =
        0.3 + 0.12 * fbm(around, 0.5, 8, 3, seed) + 0.04 * fbm(x * 16.0, y * 16.0, 64, 2, seed);
    let r = dx.hypot(dy);
    if r > rim {
        return (STONE_DARK, 0.0);
    }
    let course = 0.11;
    let row = (y / course).floor();
    let length = 0.17 + 0.06 * pick(seed, row as i32);
    let shift = if row as i32 % 2 == 0 {
        0.0
    } else {
        length * 0.5
    };
    let col = ((x + shift) / length).floor();
    let (jx, jy) = ((x + shift) / length - col, y / course - row);
    let joint = jx.min(1.0 - jx) * length < 0.008 || jy.min(1.0 - jy) * course < 0.008;
    let stone = unit(hash2(col as i32, row as i32, seed));
    let grain = fbm(x * 12.0, y * 12.0, 64, 3, seed ^ 0x77);
    let base = if joint {
        MORTAR
    } else {
        mix(STONE_DARK, STONE_LIGHT, 0.3 + 0.4 * stone + 0.3 * grain)
    };
    // The plaster's broken edge casts a shadow, deeper under the top.
    let lip =
        smoothstep(rim - 0.05, rim, r) * (0.55 + 0.45 * smoothstep(0.2, -0.3, dy / rim.max(1e-3)));
    (base.map(|c| c * (1.0 - 0.6 * lip)), 1.0)
}

/// A crack: a jagged line from top to bottom with two short branches.
fn crack(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let mut points = [Vec2::new(0.4 + 0.2 * pick(seed, 0), 0.08); 11];
    for (k, step) in (1..11).zip(1_i32..) {
        let last = points[k - 1];
        points[k] = Vec2::new(
            (last.x + (pick(seed, step) - 0.5) * 0.16).clamp(0.12, 0.88),
            0.08 + 0.084 * step as f32,
        );
    }
    let here = Vec2::new(x, y);
    let mut best = f32::MAX;
    let mut along = 0.0;
    for (k, pair) in points.windows(2).enumerate() {
        let (dist, part) = to_segment(here, pair[0], pair[1]);
        if dist < best {
            best = dist;
            along = (k as f32 + part) / 10.0;
        }
    }
    for (b, from) in [(0, 3), (1, 6)] {
        let start = points[from];
        let side = if pick(seed, 40 + b) < 0.5 { -1.0 } else { 1.0 };
        let end = start + Vec2::new(side * (0.12 + 0.1 * pick(seed, 50 + b)), 0.14);
        let (dist, part) = to_segment(here, start, end);
        best = best.min(dist + 0.004 * part);
    }
    let width = 0.004 + 0.008 * (along * PI).sin();
    let a = if best < width { 1.0 } else { 0.0 };
    (GAP, a)
}

/// Distance from `p` to the segment `a`–`b` and how far along it the
/// nearest point lies (`0..=1`).
fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((a + ab * t).distance(p), t)
}

/// A missing stone: a dark recess, lighter at the bottom where the light
/// falls in, inside a broken rim of lighter stone.
fn hole(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let (hx, hy) = (0.36 + 0.06 * pick(seed, 0), 0.24 + 0.05 * pick(seed, 1));
    let ragged = 0.04 * fbm(x * 12.0, y * 12.0, 64, 3, seed);
    let qx = (x - 0.5).abs() - (hx - ragged);
    let qy = (y - 0.5).abs() - (hy - ragged);
    let outside = Vec2::new(qx.max(0.0), qy.max(0.0)).length() + qx.max(qy).min(0.0);
    let grain = fbm(x * 10.0, y * 10.0, 64, 3, seed ^ 0x99);
    if outside > 0.035 {
        (GAP, 0.0)
    } else if outside > 0.0 {
        (mix(STONE_DARK, STONE_LIGHT, 0.5 + 0.5 * grain), 1.0)
    } else {
        let depth = ((y - (0.5 - hy)) / (2.0 * hy)).clamp(0.0, 1.0);
        (
            mix(
                GAP,
                [0.2, 0.18, 0.15],
                depth.powf(0.7) * (0.7 + 0.3 * grain),
            ),
            1.0,
        )
    }
}

/// Texture coordinates (min, max) of a variant in the atlas.
pub fn variant_rect(variant: u32) -> (Vec2, Vec2) {
    let v = variant % VARIANTS;
    let min = Vec2::new((v % 2) as f32, (v / 2) as f32) * 0.5;
    (min, min + Vec2::splat(0.5))
}

/// The material of a stain whose atlas is `image`.
pub fn material(stain: Stain, image: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(image),
        alpha_mode: stain.alpha_mode(),
        perceptual_roughness: stain.roughness(),
        metallic: 0.0,
        reflectance: 0.3,
        depth_bias: DEPTH_BIAS,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: u32 = 64;

    /// Alpha of the pixel at (x, y) of an atlas `edge` wide.
    fn alpha(atlas: &[u8], edge: u32, x: u32, y: u32) -> u8 {
        atlas[((y * edge + x) * 4 + 3) as usize]
    }

    /// Mean alpha of rows `y0..y1` of variant 0 (the top left quarter).
    fn band(atlas: &[u8], y0: u32, y1: u32) -> f32 {
        let half = EDGE / 2;
        let mut sum = 0.0;
        for y in y0..y1 {
            for x in 0..half {
                sum += f32::from(alpha(atlas, EDGE, x, y));
            }
        }
        sum / ((y1 - y0) * half) as f32
    }

    #[test]
    fn every_stain_paints_four_variants_with_a_clear_border() {
        let half = EDGE / 2;
        for stain in Stain::ALL {
            let atlas = paint(stain, EDGE);
            assert_eq!(atlas.len(), (EDGE * EDGE * 4) as usize, "{stain:?}");
            assert_eq!(
                atlas,
                paint(stain, EDGE),
                "{stain:?} is painted the same each time"
            );
            let mut cells = Vec::new();
            for v in 0..VARIANTS {
                let (x0, y0) = ((v % 2) * half, (v / 2) * half);
                let cell: Vec<u8> = (y0..y0 + half)
                    .flat_map(|y| (x0..x0 + half).map(move |x| (x, y)))
                    .map(|(x, y)| alpha(&atlas, EDGE, x, y))
                    .collect();
                assert!(cell.iter().any(|a| *a > 128), "{stain:?} variant {v} shows");
                // The outermost pixels stay clear, so mips never bleed.
                for i in 0..half {
                    for (x, y) in [(i, 0), (i, half - 1), (0, i), (half - 1, i)] {
                        assert_eq!(alpha(&atlas, EDGE, x0 + x, y0 + y), 0, "{stain:?} {v}");
                    }
                }
                cells.push(cell);
            }
            cells.dedup();
            assert_eq!(cells.len(), 4, "{stain:?}: the variants differ");
        }
    }

    #[test]
    fn rust_runs_down_from_the_iron_and_damp_rises_from_the_foot() {
        let streak = paint(Stain::Streak, EDGE);
        assert!(band(&streak, 3, 10) > band(&streak, 22, 29) + 20.0);
        let damp = paint(Stain::Damp, EDGE);
        assert!(band(&damp, 22, 29) > band(&damp, 3, 10) + 40.0);
        // Neither is ever a solid coat.
        assert!(streak.chunks(4).all(|p| p[3] <= 210));
        assert!(damp.chunks(4).all(|p| p[3] <= 210));
    }

    #[test]
    fn a_fallen_patch_shows_stones_and_a_hole_is_dark_inside() {
        let px = |atlas: &[u8], x: u32, y: u32| {
            let i = ((y * EDGE + x) * 4) as usize;
            [atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]]
        };
        let plaster = paint(Stain::Plaster, EDGE);
        let hole = paint(Stain::Hole, EDGE);
        for v in 0..VARIANTS {
            let (cx, cy) = ((v % 2) * 32 + 16, (v / 2) * 32 + 16);
            assert_eq!(
                px(&plaster, cx, cy)[3],
                255,
                "the patch is solid in the middle"
            );
            assert_eq!(px(&hole, cx, cy)[3], 255);
            // The recess is darker than the stones behind the plaster.
            let luma = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
            assert!(
                luma(px(&hole, cx, cy - 2)) < 200,
                "{:?}",
                px(&hole, cx, cy - 2)
            );
            assert!(
                luma(px(&plaster, cx, cy)) > 150,
                "{:?}",
                px(&plaster, cx, cy)
            );
        }
        // Masked stains are cut out: no half-clear pixels in the core.
        let moss = paint(Stain::Moss, EDGE);
        let solid = moss.chunks(4).filter(|p| p[3] == 255).count();
        assert!(solid > 100, "{solid}");
        let crack = paint(Stain::Crack, EDGE);
        let lines = crack.chunks(4).filter(|p| p[3] == 255).count();
        assert!((20..600).contains(&lines), "a crack is thin: {lines}");
    }

    #[test]
    fn variants_are_the_quarters_of_the_atlas() {
        assert_eq!(variant_rect(0), (Vec2::ZERO, Vec2::splat(0.5)));
        assert_eq!(variant_rect(1), (Vec2::new(0.5, 0.0), Vec2::new(1.0, 0.5)));
        assert_eq!(variant_rect(2), (Vec2::new(0.0, 0.5), Vec2::new(0.5, 1.0)));
        assert_eq!(variant_rect(7), (Vec2::splat(0.5), Vec2::ONE));
    }

    #[test]
    fn stains_blend_or_cut_out_and_never_shine_like_metal() {
        let image = Handle::<Image>::default();
        for stain in Stain::ALL {
            let m = material(stain, image.clone());
            assert_eq!(m.base_color_texture, Some(image.clone()));
            assert_eq!(m.alpha_mode, stain.alpha_mode());
            assert!(m.metallic.abs() < f32::EPSILON);
            assert!(m.depth_bias > 0.0);
            assert!((0.5..=1.0).contains(&m.perceptual_roughness), "{stain:?}");
        }
        assert_eq!(Stain::Streak.alpha_mode(), AlphaMode::Blend);
        assert_eq!(Stain::Damp.alpha_mode(), AlphaMode::Blend);
        for stain in [Stain::Moss, Stain::Plaster, Stain::Crack, Stain::Hole] {
            assert_eq!(stain.alpha_mode(), AlphaMode::Mask(0.5));
        }
        assert_eq!(Stain::Plaster.edge(), 512);
        assert_eq!(Stain::Hole.edge(), 512);
        assert_eq!(Stain::Moss.edge(), 256);
        // Wet stone looks a little glossier than dry moss.
        assert!(Stain::Damp.roughness() < Stain::Moss.roughness());
    }
}
