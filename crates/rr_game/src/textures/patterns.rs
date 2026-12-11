// SPDX-License-Identifier: GPL-3.0-or-later
//! Pixel painters for every procedural surface in the game.
//!
//! Each painter turns a texture coordinate `(u, v)` in `[0, 1)` into a
//! [`Texel`]: colour, height, roughness and metalness. [`paint`] samples a
//! painter over a square grid and derives a tangent-space normal map from the
//! height field. Everything is plain data, so it is tested without an engine.

use super::craft;
use super::noise::{cellular, fbm, hash2, unit, value_noise, value_noise_xy};

/// Linear-light-agnostic RGB triple in the `0..=1` range (sRGB encoded).
pub type Rgb = [f32; 3];

/// One painted sample before it is packed into image bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Texel {
    /// sRGB colour.
    pub color: Rgb,
    /// Relative surface height in `0..=1`; drives the normal map and occlusion.
    pub height: f32,
    /// Perceptual roughness in `0..=1`.
    pub roughness: f32,
    /// Metalness in `0..=1`.
    pub metallic: f32,
}

/// The surfaces the game can paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureKind {
    /// Weathered limestone ashlar blocks in lime mortar.
    Limestone,
    /// Lime plaster with stains and hairline cracks.
    Plaster,
    /// Smoke-darkened oak planks.
    Oak,
    /// Rounded cobblestones set in earth.
    Cobble,
    /// Packed earth with patches of moss and grass.
    Ground,
    /// Loose straw.
    Straw,
    /// Dark forged iron with rust.
    Iron,
    /// Quilted gambeson linen.
    Quilt,
    /// Tanned leather.
    Leather,
    /// Plain-woven linen cloth.
    Cloth,
    /// Felted wool.
    Wool,
    /// Tallow candle wax.
    Wax,
    /// Baked bread crust.
    Crust,
    /// Polished, slightly tarnished silver.
    Silver,
    /// Worn brass.
    Brass,
}

impl TextureKind {
    /// Every kind, in a stable order.
    pub const ALL: [Self; 15] = [
        Self::Limestone,
        Self::Plaster,
        Self::Oak,
        Self::Cobble,
        Self::Ground,
        Self::Straw,
        Self::Iron,
        Self::Quilt,
        Self::Leather,
        Self::Cloth,
        Self::Wool,
        Self::Wax,
        Self::Crust,
        Self::Silver,
        Self::Brass,
    ];

    /// Edge length of the generated image in pixels.
    pub fn size(self) -> u32 {
        match self {
            Self::Limestone | Self::Cobble | Self::Ground => 512,
            Self::Plaster
            | Self::Oak
            | Self::Straw
            | Self::Iron
            | Self::Quilt
            | Self::Leather
            | Self::Cloth
            | Self::Wool
            | Self::Wax
            | Self::Crust
            | Self::Silver
            | Self::Brass => 256,
        }
    }

    /// Metres of world surface covered by one repeat of the texture.
    pub fn world_size(self) -> f32 {
        match self {
            Self::Limestone | Self::Plaster => 2.0,
            Self::Oak => 1.5,
            Self::Cobble => 1.6,
            Self::Ground => 3.0,
            Self::Straw
            | Self::Iron
            | Self::Quilt
            | Self::Leather
            | Self::Cloth
            | Self::Wool
            | Self::Wax
            | Self::Crust
            | Self::Silver
            | Self::Brass => 1.0,
        }
    }

    /// Strength of the height-to-normal conversion.
    pub fn bump(self) -> f32 {
        match self {
            Self::Limestone | Self::Cobble => 6.0,
            Self::Plaster | Self::Ground => 2.5,
            Self::Oak | Self::Straw => 3.5,
            Self::Iron | Self::Silver | Self::Brass => 2.0,
            Self::Quilt | Self::Crust => 4.0,
            Self::Leather | Self::Cloth | Self::Wool => 3.0,
            Self::Wax => 1.5,
        }
    }

    /// Seed used for this surface.
    pub fn seed(self) -> u32 {
        match self {
            Self::Limestone => 0x5107_E001,
            Self::Plaster => 0x5107_E002,
            Self::Oak => 0x5107_E003,
            Self::Cobble => 0x5107_E004,
            Self::Ground => 0x5107_E005,
            Self::Straw => 0x5107_E006,
            Self::Iron => 0x5107_E007,
            Self::Quilt => 0x5107_E008,
            Self::Leather => 0x5107_E009,
            Self::Cloth => 0x5107_E00A,
            Self::Wool => 0x5107_E00B,
            Self::Wax => 0x5107_E00C,
            Self::Crust => 0x5107_E00D,
            Self::Silver => 0x5107_E00E,
            Self::Brass => 0x5107_E00F,
        }
    }

    /// Paints one sample of this surface.
    pub fn sample(self, u: f32, v: f32) -> Texel {
        let seed = self.seed();
        match self {
            Self::Limestone => limestone(u, v, seed),
            Self::Plaster => plaster(u, v, seed),
            Self::Oak => oak(u, v, seed),
            Self::Cobble => cobble(u, v, seed),
            Self::Ground => ground(u, v, seed),
            Self::Straw => straw(u, v, seed),
            Self::Iron => iron(u, v, seed),
            Self::Quilt => craft::quilt(u, v, seed),
            Self::Leather => craft::leather(u, v, seed),
            Self::Cloth => craft::cloth(u, v, seed),
            Self::Wool => craft::wool(u, v, seed),
            Self::Wax => craft::wax(u, v, seed),
            Self::Crust => craft::crust(u, v, seed),
            Self::Silver => craft::silver(u, v, seed),
            Self::Brass => craft::brass(u, v, seed),
        }
    }
}

/// Converts `0xRRGGBB` into an sRGB triple.
pub fn hex(rgb: u32) -> Rgb {
    [
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
    ]
}

/// Mixes two colours; `t = 0` gives `a`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Multiplies a colour by a scalar.
pub fn scale(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Hermite step between two edges, clamped to `0..=1`.
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Vision palette: limestone.
pub const LIMESTONE: u32 = 0x77_73_6B;
/// Vision palette: lime plaster.
pub const PLASTER: u32 = 0xA1_9A_87;
/// Vision palette: oak.
pub const OAK: u32 = 0x4D_39_2C;
/// Vision palette: linen.
pub const LINEN: u32 = 0xB0_A2_8A;
/// Vision palette: moss.
pub const MOSS: u32 = 0x55_5D_43;
/// Vision palette: iron.
pub const IRON: u32 = 0x41_45_48;
/// Vision palette: candle amber.
pub const AMBER: u32 = 0xCF_97_51;

/// Distance from `x` to the nearest integer.
fn seam_distance(x: f32) -> f32 {
    let f = x - x.floor();
    f.min(1.0 - f)
}

fn limestone(u: f32, v: f32, seed: u32) -> Texel {
    // Four courses per repeat; each course holds two or three blocks with a
    // random horizontal shift so the joints never line up.
    const COURSES: f32 = 4.0;
    const MORTAR: f32 = 0.012;
    let row_f = v * COURSES;
    let row = row_f.floor() as i32;
    let row_hash = hash2(row, 0, seed);
    let blocks = 2.0 + (row_hash & 1) as f32;
    let shift = unit(row_hash.rotate_left(7));
    let col_f = (u + shift) * blocks;
    let col = (col_f.floor() as i32).rem_euclid(blocks as i32);
    let block_hash = hash2(col, row, seed ^ 0xB10C);
    let dx = seam_distance(col_f) / blocks;
    let dy = seam_distance(row_f) / COURSES;
    let edge = dx.min(dy);
    let chips = fbm(u * 16.0, v * 16.0, 16, 3, seed ^ 0xC41);
    let edge_noise = (chips - 0.5) * 0.010;
    let in_block = smoothstep(MORTAR, MORTAR + 0.018, edge + edge_noise);

    let tint = 0.86 + unit(block_hash) * 0.24;
    let warm = unit(block_hash.rotate_left(11)) - 0.5;
    let base = hex(LIMESTONE);
    let mottle = fbm(u * 8.0, v * 8.0, 8, 4, seed ^ 0x3A);
    let streak = value_noise_xy(u * 24.0, v * 3.0, 24, 3, seed ^ 0x57) - 0.5;
    let mut stone = scale(base, tint * (0.82 + 0.36 * mottle) + streak * 0.12);
    stone = mix(stone, hex(0x86_7A_62), (warm * 0.6).max(0.0));
    let pits = fbm(u * 64.0, v * 64.0, 64, 2, seed ^ 0x9F);
    stone = scale(stone, 0.9 + 0.2 * pits);
    let lichen = smoothstep(0.62, 0.75, fbm(u * 5.0, v * 5.0, 5, 3, seed ^ 0x11C));
    stone = mix(stone, hex(MOSS), lichen * 0.45);

    let mortar = scale(hex(0x8C_86_77), 0.85 + 0.2 * pits);
    let color = mix(mortar, stone, in_block);
    let height = in_block * (0.75 + 0.25 * mottle) - (1.0 - pits) * 0.08 * in_block;
    Texel {
        color,
        height: height.clamp(0.0, 1.0),
        roughness: 0.78 + 0.18 * (1.0 - in_block) + 0.04 * pits,
        metallic: 0.0,
    }
}

/// Hairline crack strength `0..=1` of the plaster: fine lines along cell
/// edges, only inside a few sparse patches, so most of the wall is whole.
pub fn plaster_crack(u: f32, v: f32, seed: u32) -> f32 {
    let cell = cellular(u * 6.0, v * 6.0, 6, 0.9, seed ^ 0xC7);
    let mask = smoothstep(0.7, 0.8, fbm(u * 3.0, v * 3.0, 3, 3, seed ^ 0xA1));
    (1.0 - smoothstep(0.0, 0.012, cell.f2 - cell.f1)) * mask
}

fn plaster(u: f32, v: f32, seed: u32) -> Texel {
    let blotch = fbm(u * 4.0, v * 4.0, 4, 5, seed);
    let wear = fbm(u * 2.0, v * 2.0, 2, 3, seed ^ 0x3E);
    let grain = value_noise(u * 128.0, v * 128.0, 128, seed ^ 0x6A);
    let crack = plaster_crack(u, v, seed);
    let drip = value_noise_xy(u * 20.0, v * 2.0, 20, 2, seed ^ 0xD1);
    let base = hex(PLASTER);
    // Mottled lime wash, worn thin in soft patches, with faint rain streaks.
    let mut color = scale(base, 0.84 + 0.24 * blotch + 0.06 * (grain - 0.5));
    color = mix(color, hex(0x8A_80_6C), smoothstep(0.55, 0.85, wear) * 0.3);
    color = mix(color, hex(0x5E_57_4A), smoothstep(0.6, 0.95, drip) * 0.2);
    color = mix(color, hex(0x4A_44_3A), crack * 0.35);
    Texel {
        color,
        height: (0.6 + 0.2 * blotch + 0.1 * grain - 0.08 * wear - 0.12 * crack).clamp(0.0, 1.0),
        roughness: 0.9 + 0.08 * grain,
        metallic: 0.0,
    }
}

fn oak(u: f32, v: f32, seed: u32) -> Texel {
    // Six horizontal planks per repeat, each with one butt joint.
    const PLANKS: f32 = 6.0;
    let row_f = v * PLANKS;
    let row = row_f.floor() as i32;
    let plank_hash = hash2(row, 7, seed);
    let joint = unit(plank_hash.rotate_left(5));
    let gap_y = seam_distance(row_f) / PLANKS;
    let gap_x = seam_distance(u - joint);
    let gap = gap_y.min(gap_x);
    let in_plank = smoothstep(0.004, 0.012, gap);
    let local_v = row_f - row_f.floor();
    let warp = fbm(u * 3.0, local_v * 2.0 + row as f32 * 1.7, 3, 3, seed ^ 0x5A);
    let rings =
        ((local_v * 9.0 + warp * 6.0 + unit(plank_hash) * 3.0) * std::f32::consts::TAU).sin();
    let fibre = value_noise_xy(u * 6.0, v * 160.0, 6, 160, seed ^ 0xF1);
    let fibre2 = value_noise_xy(u * 48.0, v * 160.0, 48, 160, seed ^ 0xF2);
    let tint = 0.8 + unit(plank_hash.rotate_left(17)) * 0.35;
    let soot = fbm(u * 2.0, v * 2.0, 2, 4, seed ^ 0x500);
    let base = hex(OAK);
    let mut wood = scale(
        base,
        tint * (0.92 + 0.10 * rings + 0.12 * (fibre - 0.5) + 0.08 * (fibre2 - 0.5)),
    );
    wood = mix(wood, hex(0x2A_21_1B), smoothstep(0.45, 0.8, soot) * 0.5);
    wood = mix(wood, hex(0x6B_55_3F), smoothstep(0.7, 0.9, fibre2) * 0.15);
    // One nail head a little to the right of each butt joint.
    let along = seam_distance(u - joint - 0.025);
    let across = (local_v - 0.5) / PLANKS;
    let nail_dist = along.hypot(across);
    let nail = (1.0 - smoothstep(0.004, 0.008, nail_dist)) * in_plank;
    let color = mix(mix(hex(0x14_10_0D), wood, in_plank), hex(IRON), nail * 0.85);
    Texel {
        color,
        height: (in_plank * (0.8 + 0.1 * rings + 0.1 * fibre) + nail * 0.2).clamp(0.0, 1.0),
        roughness: 0.72 + 0.2 * soot - 0.25 * nail,
        metallic: nail * 0.6,
    }
}

fn cobble(u: f32, v: f32, seed: u32) -> Texel {
    const STONES: i32 = 8;
    let c = cellular(u * STONES as f32, v * STONES as f32, STONES, 0.75, seed);
    let border = c.f2 - c.f1;
    let in_stone = smoothstep(0.06, 0.16, border);
    let dome = smoothstep(0.0, 0.5, border);
    let tint = 0.75 + unit(c.id) * 0.4;
    let hue = unit(c.id.rotate_left(9));
    let grit = fbm(u * 48.0, v * 48.0, 48, 3, seed ^ 0x6B);
    let base = mix(hex(LIMESTONE), hex(0x6E_63_55), hue);
    let mut stone = scale(base, tint * (0.85 + 0.25 * grit));
    let wet = smoothstep(0.55, 0.8, fbm(u * 3.0, v * 3.0, 3, 3, seed ^ 0x3E));
    stone = scale(stone, 1.0 - 0.25 * wet);
    let earth = mix(
        hex(0x2E_27_1F),
        hex(MOSS),
        smoothstep(0.45, 0.7, grit) * 0.6,
    );
    let color = mix(earth, stone, in_stone);
    Texel {
        color,
        height: (in_stone * (0.4 + 0.6 * dome) + 0.05 * grit).clamp(0.0, 1.0),
        roughness: (0.85 - 0.35 * wet * in_stone).clamp(0.0, 1.0),
        metallic: 0.0,
    }
}

fn ground(u: f32, v: f32, seed: u32) -> Texel {
    let patches = fbm(u * 3.0, v * 3.0, 3, 5, seed);
    let grass_mask = smoothstep(0.42, 0.62, patches);
    let blades = value_noise(u * 220.0, v * 220.0, 220, seed ^ 0x6A);
    let clumps = fbm(u * 24.0, v * 24.0, 24, 3, seed ^ 0xC1);
    let gravel = cellular(u * 40.0, v * 40.0, 40, 0.9, seed ^ 0x9E);
    let pebble = (1.0 - smoothstep(0.12, 0.2, gravel.f1))
        * (1.0 - grass_mask)
        * f32::from(unit(gravel.id) > 0.7);
    let earth = scale(hex(0x4A_3D_2F), 0.8 + 0.4 * clumps);
    let grass = scale(mix(hex(MOSS), hex(0x6A_6B_45), blades), 0.7 + 0.5 * clumps);
    let mut color = mix(earth, grass, grass_mask);
    color = mix(color, hex(0x7A_74_68), pebble);
    Texel {
        color,
        height: (0.4 + 0.3 * clumps + 0.2 * grass_mask * blades + 0.3 * pebble).clamp(0.0, 1.0),
        roughness: 0.95,
        metallic: 0.0,
    }
}

fn straw(u: f32, v: f32, seed: u32) -> Texel {
    let a = value_noise_xy(u * 6.0, v * 90.0, 6, 90, seed);
    let b = value_noise_xy(u * 9.0 + 0.37, v * 120.0, 9, 120, seed ^ 0x2B);
    let ridge_a = 1.0 - (2.0 * a - 1.0).abs();
    let ridge_b = 1.0 - (2.0 * b - 1.0).abs();
    let strands = ridge_a.max(ridge_b * 0.9);
    let shade = fbm(u * 4.0, v * 4.0, 4, 3, seed ^ 0x77);
    let gold = mix(hex(LINEN), hex(0xB8_96_58), shade);
    let color = scale(gold, 0.45 + 0.65 * strands.powf(1.5));
    Texel {
        color,
        height: strands,
        roughness: 0.85,
        metallic: 0.0,
    }
}

fn iron(u: f32, v: f32, seed: u32) -> Texel {
    let mottle = fbm(u * 6.0, v * 6.0, 6, 4, seed);
    let rust = smoothstep(0.58, 0.72, fbm(u * 4.0, v * 4.0, 4, 5, seed ^ 0x2E));
    let dents = cellular(u * 10.0, v * 10.0, 10, 0.9, seed ^ 0xDE);
    let hammer = smoothstep(0.0, 0.6, dents.f1);
    let metal = scale(hex(IRON), 0.75 + 0.4 * mottle);
    let color = mix(metal, scale(hex(0x6B_42_2A), 0.8 + 0.4 * mottle), rust);
    Texel {
        color,
        height: (0.5 * hammer + 0.3 * rust + 0.2 * mottle).clamp(0.0, 1.0),
        roughness: 0.45 + 0.5 * rust,
        metallic: 0.85 * (1.0 - rust),
    }
}

/// Packed image bytes for one surface, all `size × size` RGBA8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelMaps {
    /// Edge length in pixels.
    pub size: u32,
    /// sRGB colour.
    pub albedo: Vec<u8>,
    /// Tangent-space normal map (linear).
    pub normal: Vec<u8>,
    /// Occlusion (R), roughness (G) and metalness (B), linear.
    pub orm: Vec<u8>,
}

/// Converts a `0..=1` value to a byte, clamping out-of-range input.
pub fn to_byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Paints a surface into packed RGBA8 maps.
pub fn paint(kind: TextureKind) -> PixelMaps {
    paint_with(kind.size(), kind.bump(), |u, v| kind.sample(u, v))
}

/// Paints any sampler into packed RGBA8 maps of `size × size` pixels.
pub fn paint_with(size: u32, bump: f32, sampler: impl Fn(f32, f32) -> Texel) -> PixelMaps {
    let n = size as usize;
    let inv = 1.0 / size as f32;
    let texels: Vec<Texel> = (0..n * n)
        .map(|i| {
            let x = (i % n) as f32;
            let y = (i / n) as f32;
            sampler((x + 0.5) * inv, (y + 0.5) * inv)
        })
        .collect();
    let mut albedo = Vec::with_capacity(n * n * 4);
    let mut normal = Vec::with_capacity(n * n * 4);
    let mut orm = Vec::with_capacity(n * n * 4);
    let h = |x: usize, y: usize| texels[(y % n) * n + (x % n)].height;
    for (i, t) in texels.iter().enumerate() {
        let x = i % n;
        let y = i / n;
        albedo.extend_from_slice(&[
            to_byte(t.color[0]),
            to_byte(t.color[1]),
            to_byte(t.color[2]),
            255,
        ]);
        let dx = (h(x + 1, y) - h(x + n - 1, y)) * bump;
        let dy = (h(x, y + 1) - h(x, y + n - 1)) * bump;
        let len = (dx * dx + dy * dy + 1.0).sqrt();
        // Green points "up" the image (OpenGL convention), so a height that
        // grows towards larger y tilts the normal towards -y.
        let nx = -dx / len;
        let ny = dy / len;
        let nz = 1.0 / len;
        normal.extend_from_slice(&[
            to_byte(nx * 0.5 + 0.5),
            to_byte(ny * 0.5 + 0.5),
            to_byte(nz * 0.5 + 0.5),
            255,
        ]);
        let occlusion = 0.55 + 0.45 * t.height;
        orm.extend_from_slice(&[
            to_byte(occlusion),
            to_byte(t.roughness),
            to_byte(t.metallic),
            255,
        ]);
    }
    PixelMaps {
        size,
        albedo,
        normal,
        orm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: f32, _: f32) -> Texel {
        Texel {
            color: [0.5, 0.25, 1.0],
            height: 0.5,
            roughness: 0.8,
            metallic: 0.2,
        }
    }

    #[test]
    fn hex_and_mix_and_scale() {
        assert_eq!(hex(0xFF_00_80), [1.0, 0.0, 128.0 / 255.0]);
        assert_eq!(
            mix([0.0, 1.0, 0.5], [1.0, 0.0, 0.5], 0.25),
            [0.25, 0.75, 0.5]
        );
        assert_eq!(scale([0.5, 0.25, 1.0], 2.0), [1.0, 0.5, 2.0]);
    }

    #[test]
    fn smoothstep_clamps_and_is_smooth() {
        assert!(smoothstep(0.0, 1.0, -1.0).abs() < f32::EPSILON);
        assert!((smoothstep(0.0, 1.0, 2.0) - 1.0).abs() < f32::EPSILON);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < f32::EPSILON);
        assert!((smoothstep(2.0, 4.0, 2.5) - 0.156_25).abs() < 1e-6);
    }

    #[test]
    fn seam_distance_is_distance_to_nearest_integer() {
        assert!(seam_distance(3.0).abs() < f32::EPSILON);
        assert!((seam_distance(3.25) - 0.25).abs() < 1e-6);
        assert!((seam_distance(3.75) - 0.25).abs() < 1e-6);
        assert!((seam_distance(-0.1) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn to_byte_clamps_and_rounds() {
        assert_eq!(to_byte(-1.0), 0);
        assert_eq!(to_byte(2.0), 255);
        assert_eq!(to_byte(0.5), 128);
        assert_eq!(to_byte(0.0), 0);
        assert_eq!(to_byte(1.0), 255);
    }

    #[test]
    fn flat_height_gives_straight_up_normals_and_packed_orm() {
        let maps = paint_with(4, 5.0, flat);
        assert_eq!(maps.size, 4);
        assert_eq!(maps.albedo.len(), 64);
        assert_eq!(&maps.albedo[0..4], &[128, 64, 255, 255]);
        assert_eq!(&maps.normal[0..4], &[128, 128, 255, 255]);
        // occlusion 0.55 + 0.45 * 0.5 = 0.775 -> 198
        assert_eq!(&maps.orm[0..4], &[198, 204, 51, 255]);
    }

    #[test]
    fn slope_tilts_normals_with_the_expected_sign_and_wraps() {
        // Height rises with x: normals lean towards -x (red below 128).
        let ramp_x = paint_with(8, 1.0, |u, _| Texel {
            height: u,
            ..flat(0.0, 0.0)
        });
        assert!(ramp_x.normal[4 * 3] < 128);
        // At x = 0 the left neighbour wraps to the highest column: a cliff the
        // other way, so the normal leans towards +x.
        assert!(ramp_x.normal[0] > 128);
        // Height rises with y: green above 128.
        let ramp_y = paint_with(8, 1.0, |_, v| Texel {
            height: v,
            ..flat(0.0, 0.0)
        });
        let px = (3 * 8 + 2) * 4;
        assert!(ramp_y.normal[px + 1] > 128);
        assert_eq!(ramp_y.normal[px], 128);
    }

    #[test]
    fn sampler_receives_pixel_centres() {
        let maps = paint_with(2, 1.0, |u, v| Texel {
            color: [u, v, 0.0],
            ..flat(0.0, 0.0)
        });
        // Pixel (1, 0): u = 0.75, v = 0.25
        assert_eq!(&maps.albedo[4..7], &[191, 64, 0]);
        // Pixel (0, 1): u = 0.25, v = 0.75
        assert_eq!(&maps.albedo[8..11], &[64, 191, 0]);
    }

    fn mean_color(maps: &PixelMaps) -> Rgb {
        let mut sum = [0.0_f64; 3];
        for px in maps.albedo.as_chunks::<4>().0 {
            for c in 0..3 {
                sum[c] += f64::from(px[c]) / 255.0;
            }
        }
        let n = (maps.albedo.len() / 4) as f64;
        [
            (sum[0] / n) as f32,
            (sum[1] / n) as f32,
            (sum[2] / n) as f32,
        ]
    }

    fn assert_near(actual: Rgb, expected: Rgb, tol: f32, what: &str) {
        for c in 0..3 {
            assert!(
                (actual[c] - expected[c]).abs() < tol,
                "{what}: channel {c} {actual:?} vs {expected:?}"
            );
        }
    }

    #[test]
    fn every_surface_has_expected_metadata() {
        for kind in TextureKind::ALL {
            assert!((256..=512).contains(&kind.size()));
            assert!(kind.world_size() >= 1.0);
            assert!(kind.bump() > 0.0);
        }
        let seeds: std::collections::HashSet<u32> =
            TextureKind::ALL.iter().map(|k| k.seed()).collect();
        assert_eq!(seeds.len(), TextureKind::ALL.len());
        assert_eq!(TextureKind::Quilt.size(), 256);
        assert!((TextureKind::Brass.world_size() - 1.0).abs() < f32::EPSILON);
        assert!((TextureKind::Silver.bump() - 2.0).abs() < f32::EPSILON);
        assert!((TextureKind::Crust.bump() - 4.0).abs() < f32::EPSILON);
        assert!((TextureKind::Wool.bump() - 3.0).abs() < f32::EPSILON);
        assert!((TextureKind::Wax.bump() - 1.5).abs() < f32::EPSILON);
        assert_eq!(TextureKind::Limestone.size(), 512);
        assert_eq!(TextureKind::Iron.size(), 256);
        assert!((TextureKind::Ground.world_size() - 3.0).abs() < f32::EPSILON);
        assert!((TextureKind::Oak.world_size() - 1.5).abs() < f32::EPSILON);
        assert!((TextureKind::Cobble.world_size() - 1.6).abs() < f32::EPSILON);
        assert!((TextureKind::Straw.world_size() - 1.0).abs() < f32::EPSILON);
        assert!((TextureKind::Limestone.bump() - 6.0).abs() < f32::EPSILON);
        assert!((TextureKind::Plaster.bump() - 2.5).abs() < f32::EPSILON);
        assert!((TextureKind::Oak.bump() - 3.5).abs() < f32::EPSILON);
        assert!((TextureKind::Iron.bump() - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn plaster_cracks_are_rare_and_fine() {
        let seed = TextureKind::Plaster.seed();
        let n = 256;
        let mut cracked = 0;
        let mut strongest: f32 = 0.0;
        for y in 0..n {
            for x in 0..n {
                let c = plaster_crack(x as f32 / n as f32, y as f32 / n as f32, seed);
                strongest = strongest.max(c);
                if c > 0.5 {
                    cracked += 1;
                }
            }
        }
        let share = cracked as f32 / (n * n) as f32;
        assert!(share < 0.01, "{share}");
        assert!(strongest > 0.5, "there are still a few cracks");
    }

    #[test]
    fn surfaces_average_near_their_palette_colour() {
        // Each surface stays recognisably close to the vision palette.
        let cases = [
            (TextureKind::Limestone, hex(LIMESTONE), 0.08),
            (TextureKind::Plaster, hex(PLASTER), 0.08),
            (TextureKind::Oak, hex(OAK), 0.07),
            (TextureKind::Cobble, hex(0x5A_52_48), 0.09),
            (TextureKind::Ground, hex(0x4E_4B_38), 0.08),
            (TextureKind::Straw, hex(0x8C_7C_5C), 0.12),
            (TextureKind::Iron, hex(IRON), 0.09),
            (TextureKind::Quilt, hex(0x8C_80_6A), 0.1),
            (TextureKind::Leather, hex(craft::LEATHER), 0.08),
            (TextureKind::Cloth, hex(LINEN), 0.1),
            (TextureKind::Wool, hex(craft::WOOL), 0.08),
            (TextureKind::Wax, hex(craft::WAX), 0.08),
            (TextureKind::Crust, hex(craft::CRUST), 0.12),
            (TextureKind::Silver, hex(craft::SILVER), 0.15),
            (TextureKind::Brass, hex(craft::BRASS), 0.12),
        ];
        for (kind, expected, tol) in cases {
            let maps = paint_with(64, kind.bump(), |u, v| kind.sample(u, v));
            assert_near(mean_color(&maps), expected, tol, &format!("{kind:?}"));
        }
    }

    #[test]
    fn surfaces_are_deterministic_and_bounded() {
        for kind in TextureKind::ALL {
            for i in 0..64 {
                let u = (i as f32 * 0.137).fract();
                let v = (i as f32 * 0.291).fract();
                let a = kind.sample(u, v);
                assert_eq!(a, kind.sample(u, v));
                assert!(
                    (0.0..=1.0).contains(&a.height),
                    "{kind:?} height {}",
                    a.height
                );
                assert!(
                    (0.0..=1.0).contains(&a.roughness),
                    "{kind:?} rough {}",
                    a.roughness
                );
                assert!(
                    (0.0..=1.0).contains(&a.metallic),
                    "{kind:?} metal {}",
                    a.metallic
                );
            }
        }
    }

    fn color_gap(a: Rgb, b: Rgb) -> f32 {
        (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
    }

    #[test]
    fn surfaces_tile_across_both_edges() {
        for kind in TextureKind::ALL {
            let mut across_u = 0.0;
            let mut across_v = 0.0;
            for i in 0..64 {
                let t = (i as f32 + 0.5) / 64.0;
                across_u += color_gap(kind.sample(1e-4, t).color, kind.sample(1.0 - 1e-4, t).color);
                across_v += color_gap(kind.sample(t, 1e-4).color, kind.sample(t, 1.0 - 1e-4).color);
            }
            assert!(
                across_u / 64.0 < 0.05,
                "{kind:?} u seam {}",
                across_u / 64.0
            );
            assert!(
                across_v / 64.0 < 0.05,
                "{kind:?} v seam {}",
                across_v / 64.0
            );
        }
    }

    #[test]
    fn limestone_mortar_is_flat_and_blocks_are_raised() {
        // v = 0 lies on a course joint, the middle of a course is stone.
        let joint = limestone(0.3, 0.0, 1);
        let mut raised = 0;
        for i in 0..20 {
            let s = limestone(i as f32 / 20.0, 0.125, 1);
            if s.height > 0.4 {
                raised += 1;
            }
        }
        assert!(joint.height < 0.05);
        assert!(raised >= 15);
        assert!(joint.roughness > 0.9);
    }

    #[test]
    fn iron_is_metallic_where_not_rusted() {
        let mut metallic = 0;
        for i in 0..100 {
            let s = iron(i as f32 / 100.0, 0.5, TextureKind::Iron.seed());
            if s.metallic > 0.5 {
                metallic += 1;
            }
        }
        assert!(metallic > 30);
    }

    #[test]
    fn full_size_paint_has_consistent_buffers() {
        let maps = paint(TextureKind::Straw);
        let n = 256 * 256 * 4;
        assert_eq!(maps.size, 256);
        assert_eq!(maps.albedo.len(), n);
        assert_eq!(maps.normal.len(), n);
        assert_eq!(maps.orm.len(), n);
        assert!(maps.albedo.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }
}
