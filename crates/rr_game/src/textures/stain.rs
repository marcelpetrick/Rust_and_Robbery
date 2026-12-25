// SPDX-License-Identifier: GPL-3.0-or-later
//! The weathering atlas of old walls (WISH-089), painted in code: damp and
//! moss that rise from the foot of a wall, rain streaks under caps and
//! sills, rust run down from iron, broad washes and worn corners, patches
//! of fallen plaster with the stones or laths behind, cracks, missing
//! stones and stones of a later repair.
//!
//! Every stain lives in one cell of one atlas, so the weathering of a face
//! is drawn with one material, a few metres of it to a mesh, in the order
//! of its quads: soft stains of one piece never change their order when
//! the camera moves. Each cell
//! shows a fixed piece of wall ([`Stain::cell_metres`]), so its stones,
//! cracks and edges keep their real size. Cells keep a clear border, so
//! the mipmaps do not bleed into a neighbour.
//!
//! Most cells hold a brightness, not a colour: the mesh's vertex colour
//! brings the tone of the wall the stain lies on ([`Tones`]), so a recess
//! or a crack is a darker shade of that wall and never black. Moss, rust
//! and the stones behind fallen plaster are painted in their own colours.
//! Colours are sRGB bytes with straight alpha.

use super::noise::{cellular, fbm, hash2, unit};
use super::patterns::{Rgb, mix, scale, smoothstep};
use bevy::prelude::*;

/// Edge of the atlas in pixels at full texture quality.
pub const ATLAS_EDGE: u32 = 1024;

/// Depth bias of the weathering: none. The few millimetres it floats in
/// front of the wall keep it off the wall, and a bias would also sort it
/// as if it lay nearer the camera than the flames and glints in front.
pub const DEPTH_BIAS: f32 = 0.0;

/// Perceptual roughness of every stain: dull, like the stone under it.
pub const ROUGHNESS: f32 = 0.88;

/// Clear border of every cell, in pixels of the full-size atlas.
const MARGIN: f32 = 4.0;

/// Rust, dark and fresh (sRGB).
const RUST_DARK: Rgb = [0.30, 0.16, 0.08];
/// Rust, orange where it ran thin.
const RUST_LIGHT: Rgb = [0.56, 0.30, 0.13];
/// Moss in the shade: still green under a torch.
pub const MOSS_DARK: Rgb = [0.17, 0.23, 0.07];
/// Moss in the light.
pub const MOSS_LIGHT: Rgb = [0.42, 0.49, 0.17];
/// Lichen, grey-green.
const LICHEN: Rgb = [0.50, 0.53, 0.38];
/// Laths behind the plaster.
const WOOD: Rgb = [0.40, 0.32, 0.24];
/// Clay daub between the laths.
const DAUB: Rgb = [0.46, 0.39, 0.30];

/// The tones (sRGB means) of the walls the stains lie on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    /// Ashlar walls.
    pub stone: Rgb,
    /// Plaster walls.
    pub plaster: Rgb,
}

impl Default for Tones {
    /// The tones of the limestone and plaster scans as the game draws them.
    fn default() -> Self {
        Self {
            stone: [0.55, 0.47, 0.36],
            plaster: [0.62, 0.60, 0.55],
        }
    }
}

/// One kind of stain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stain {
    /// A broad, faint wash that varies the tone of a wall.
    Wash,
    /// A dark, damp band that rises from the foot of a wall.
    Damp,
    /// Moss in the angle between the wall and the ground.
    Moss,
    /// Dirt run down from a cap, a sill or the eaves.
    Rain,
    /// A lighter, worn corner.
    Corner,
    /// Rust run down the wall under an iron fitting.
    Streak,
    /// Stones of a later repair, in another tone.
    Repair,
    /// A patch of fallen plaster with the stones or laths behind it.
    Plaster,
    /// A missing stone: a recess with a broken rim.
    Hole,
    /// A thin crack (drawn as a strip along its path).
    Crack,
}

/// The four sizes of stone a missing stone can have: tall or thin course,
/// narrow or wide stone (see [`hole_size`]).
pub const HOLE_SIZES: [Vec2; 4] = [
    Vec2::new(0.2, 0.155),
    Vec2::new(0.3, 0.155),
    Vec2::new(0.2, 0.075),
    Vec2::new(0.3, 0.075),
];

/// Broken rim around a missing stone, in metres.
pub const HOLE_RIM: f32 = 0.025;

/// Half width of a crack strip, in metres.
pub const CRACK_HALF_WIDTH: f32 = 0.015;

/// The class (index into [`HOLE_SIZES`]) of a stone `size` metres big.
pub fn hole_size(size: Vec2) -> u32 {
    u32::from(size.y < 0.11) * 2 + u32::from(size.x > 0.25)
}

impl Stain {
    /// Every stain, in the order the planner lays them on a wall: washes
    /// first, cracks last.
    pub const ALL: [Self; 10] = [
        Self::Wash,
        Self::Damp,
        Self::Moss,
        Self::Rain,
        Self::Corner,
        Self::Streak,
        Self::Repair,
        Self::Plaster,
        Self::Hole,
        Self::Crack,
    ];

    /// How many variants the atlas holds.
    pub fn variants(self) -> u32 {
        match self {
            Self::Hole => 8,
            Self::Plaster | Self::Rain | Self::Crack => 4,
            Self::Damp | Self::Moss => 3,
            Self::Wash | Self::Corner | Self::Streak | Self::Repair => 2,
        }
    }

    /// The cell of a variant, in pixels of the full-size atlas: x, y,
    /// width, height.
    pub fn cell(self, variant: u32) -> [u32; 4] {
        let v = variant % self.variants();
        let u = 128;
        match self {
            Self::Plaster => [2 * u * v, 0, 2 * u, 2 * u],
            Self::Damp => [2 * u * v, 2 * u, 2 * u, u],
            Self::Wash => [(6 + v) * u, 2 * u, u, u],
            Self::Moss => [2 * u * v, 3 * u, 2 * u, u],
            Self::Repair => [(6 + v) * u, 3 * u, u, u],
            Self::Rain => [v * u, 4 * u, u, 2 * u],
            Self::Streak => [(4 + v) * u, 4 * u, u, 2 * u],
            Self::Corner => [(6 + v) * u, 4 * u, u, 2 * u],
            Self::Hole => [v * u, 6 * u, u, u],
            Self::Crack => [0, 7 * u + 32 * v, 8 * u, 32],
        }
    }

    /// The piece of wall (width, height in metres) a cell shows at its
    /// nominal size.
    pub fn cell_metres(self, variant: u32) -> Vec2 {
        match self {
            Self::Plaster => Vec2::splat(1.2),
            Self::Damp => Vec2::new(1.6, 0.8),
            Self::Wash => Vec2::splat(1.5),
            Self::Moss => Vec2::new(1.6, 0.5),
            Self::Repair => Vec2::splat(0.3),
            Self::Rain => Vec2::new(0.8, 1.6),
            Self::Streak => Vec2::new(0.3, 0.8),
            Self::Corner => Vec2::new(0.4, 2.0),
            Self::Hole => HOLE_SIZES[(variant % 8 / 2) as usize] + Vec2::splat(2.0 * HOLE_RIM),
            Self::Crack => Vec2::new(2.0, 2.0 * CRACK_HALF_WIDTH),
        }
    }

    /// Texture coordinates (min, max) of a variant's cell.
    pub fn uv_rect(self, variant: u32) -> (Vec2, Vec2) {
        let [x, y, w, h] = self.cell(variant);
        let edge = ATLAS_EDGE as f32;
        let min = Vec2::new(x as f32, y as f32) / edge;
        (min, min + Vec2::new(w as f32, h as f32) / edge)
    }

    /// Colour and alpha at (x, y) of one variant, both in 0..1 with y
    /// down; the cell has `px` pixels per metre of wall.
    fn texel(self, x: f32, y: f32, variant: u32, tones: &Tones, px: f32) -> (Rgb, f32) {
        let seed = 0x5741_0000 + (self as u32) * 16 + variant;
        let m = self.cell_metres(variant);
        match self {
            Self::Wash => wash(x, y, seed),
            Self::Damp => damp(x, y, seed),
            Self::Moss => moss(x, y, seed),
            Self::Rain => rain(x, y, seed),
            Self::Corner => corner(x, y, seed),
            Self::Streak => streak(x, y, seed),
            Self::Repair => repair(x, y, seed),
            Self::Plaster => plaster(x * m.x, y * m.y, variant, tones, seed, px),
            Self::Hole => hole(x * m.x, y * m.y, m, seed, px),
            Self::Crack => crack(x * m.x, y * m.y, variant, seed, px),
        }
    }
}

/// The atlas, `edge` pixels wide (RGBA8, sRGB, straight alpha), painted
/// with the wall tones `tones`.
pub fn paint(edge: u32, tones: &Tones) -> Vec<u8> {
    let mut out = vec![0; (edge * edge * 4) as usize];
    for stain in Stain::ALL {
        for v in 0..stain.variants() {
            blit(&mut out, edge, &paint_cell(edge, stain, v, tones));
        }
    }
    out
}

/// One painted cell of an atlas: its place (x, y, width, height in
/// pixels) and its RGBA pixels, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaintedCell {
    /// Place in the atlas, in pixels.
    pub rect: [u32; 4],
    /// RGBA8 pixels.
    pub rgba: Vec<u8>,
}

/// Paints one cell of an atlas `edge` pixels wide. Pixels on the cell's
/// border stay clear, in the colour of the cell's middle.
pub fn paint_cell(edge: u32, stain: Stain, variant: u32, tones: &Tones) -> PaintedCell {
    let k = edge as f32 / ATLAS_EDGE as f32;
    let [cx, cy, cw, ch] = stain.cell(variant).map(|c| (c as f32 * k).round() as u32);
    let (cw, ch) = (cw.max(1), ch.max(1));
    // A tiny atlas rounds the thin crack strips up: keep them inside.
    let (cx, cy) = (cx.min(edge - cw), cy.min(edge - ch));
    let margin = (MARGIN * k).max(1.0);
    let (mx, my) = (margin, margin.min(ch as f32 * 0.1));
    let px = cw as f32 / stain.cell_metres(variant).x;
    let rest = stain.texel(0.5, 0.5, variant, tones, px).0;
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for py in 0..ch {
        for pxl in 0..cw {
            let (fx, fy) = (pxl as f32 + 0.5, py as f32 + 0.5);
            let inside = fx > mx && fx < cw as f32 - mx && fy > my && fy < ch as f32 - my;
            let (c, a) = if inside {
                stain.texel(fx / cw as f32, fy / ch as f32, variant, tones, px)
            } else {
                (rest, 0.0)
            };
            rgba.extend(c.map(byte));
            rgba.push(byte(a));
        }
    }
    PaintedCell {
        rect: [cx, cy, cw, ch],
        rgba,
    }
}

/// Copies a painted cell into its place in an atlas `edge` pixels wide.
pub fn blit(atlas: &mut [u8], edge: u32, cell: &PaintedCell) {
    let [x, y, w, h] = cell.rect;
    for row in 0..h {
        let from = (row * w * 4) as usize;
        let to = (((y + row) * edge + x) * 4) as usize;
        atlas[to..to + (w * 4) as usize].copy_from_slice(&cell.rgba[from..from + (w * 4) as usize]);
    }
}

/// A channel in 0..=1 as a byte.
fn byte(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A random number in 0..1 for the kth choice of a variant.
fn pick(seed: u32, k: i32) -> f32 {
    unit(hash2(k, 0, seed))
}

/// Grey of brightness `v`.
fn grey(v: f32) -> Rgb {
    [v; 3]
}

/// One inside 0..1, fading to zero within `w` of both ends.
fn ends(t: f32, w: f32) -> f32 {
    smoothstep(0.0, w, t) * smoothstep(1.0, 1.0 - w, t)
}

/// A broad, soft blob of uneven strength; white, coloured by the mesh.
#[allow(clippy::many_single_char_names)] // Texel maths reads best as x, y, r, n, a.
fn wash(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let r = (x - 0.5).hypot(y - 0.5) * 2.0;
    let n = fbm(x * 3.0, y * 3.0, 256, 4, seed);
    let a = smoothstep(1.0, 0.25, r + (n - 0.5) * 0.9) * (0.55 + 0.45 * n);
    (grey(1.0), a)
}

/// Damp rising from the foot: darkest at the ground, fading upwards to a
/// ragged tide line with a faint pale salt line on it.
fn damp(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let tide = 0.45 + 0.5 * fbm(x * 2.5, 0.5, 256, 4, seed);
    let up = 1.0 - y;
    let wet = smoothstep(tide + 0.1, tide - 0.25, up);
    let foot = smoothstep(0.45, 0.0, up);
    let grain = fbm(x * 9.0, y * 6.0, 256, 3, seed ^ 0x5A);
    let salt = (-((up - tide) / 0.02).powi(2)).exp() * smoothstep(0.45, 0.7, grain);
    let a = (wet * (0.5 + 0.35 * foot) * (0.75 + 0.35 * grain) + 0.22 * salt) * ends(x, 0.12);
    let shade = mix(
        grey(0.7 + 0.1 * grain),
        grey(1.0),
        salt / (salt + wet + 1e-3),
    );
    (shade, a.min(0.85))
}

/// Moss in the angle between wall and ground: soft clumps, thick at the
/// foot and thinning upwards, with grey lichen above them.
fn moss(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let up = 1.0 - y;
    let clumps = fbm(x * 9.0, y * 3.0, 256, 4, seed);
    let reach = 0.25 + 0.55 * fbm(x * 2.5, 0.3, 256, 3, seed ^ 0x77);
    let cover = clumps + 0.55 * (1.0 - up / reach) - 0.55;
    let cell = cellular(x * 40.0, y * 12.0, 256, 0.9, seed ^ 0x33);
    let tuft = 0.7 + 0.3 * (cell.f2 - cell.f1).min(1.0);
    let a_moss = smoothstep(0.0, 0.32, cover) * ends(x, 0.18);
    let lichen = smoothstep(0.62, 0.8, fbm(x * 14.0, y * 5.0, 256, 3, seed ^ 0x1C))
        * smoothstep(reach + 0.3, reach, up)
        * ends(x, 0.25);
    let lit = smoothstep(0.35, 0.75, clumps) * tuft;
    let green = mix(MOSS_DARK, MOSS_LIGHT, lit.min(1.0));
    let a = a_moss.max(0.6 * lichen);
    (mix(LICHEN, green, a_moss / (a + 1e-3)), a.min(1.0))
}

/// Dirt run down from an edge: many thin streaks of their own length,
/// strongest under the edge and soft at both sides.
fn rain(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let broad = fbm(x * 6.0, 0.5, 256, 3, seed);
    let fine = fbm(x * 28.0, y * 1.5, 256, 2, seed ^ 0x6F);
    let length = 0.3 + 0.7 * fbm(x * 9.0, 3.5, 256, 3, seed ^ 0x2B);
    let run = smoothstep(length, length * 0.05, y) * smoothstep(0.0, 0.02, y);
    let a = run * smoothstep(0.2, 0.6, broad) * (0.75 + 0.25 * fine);
    (grey(0.62 + 0.1 * fine), (a * ends(x, 0.2) * 0.85).min(0.85))
}

/// A worn corner: lighter at the arris (x = 0), fading into the wall.
fn corner(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let edge = 0.35 + 0.4 * fbm(1.5, y * 8.0, 256, 3, seed);
    let n = fbm(x * 6.0, y * 20.0, 256, 3, seed ^ 0xC0);
    let a = smoothstep(edge, 0.0, x) * ends(y, 0.15) * (0.6 + 0.4 * n);
    (grey(1.0), a)
}

/// Rust run-off: three rivulets from the top, narrowing and fading as they
/// run down.
fn streak(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let mut a: f32 = 0.0;
    for k in 0..3 {
        let centre = 0.5 + (pick(seed, k) - 0.5) * 0.35;
        let width = 0.05 + 0.08 * pick(seed, k + 10);
        let length = 0.5 + 0.45 * pick(seed, k + 20);
        let wobble = (fbm(y * 3.0, k as f32 * 1.7, 256, 2, seed) - 0.5) * 0.14 * y;
        let d = (x - centre - wobble) / (width * (1.0 - 0.5 * (y / length).min(1.0)));
        let along = smoothstep(length, length * 0.25, y);
        a += (-d * d).exp() * along * (0.55 + 0.45 * pick(seed, k + 30));
    }
    let grain = fbm(x * 8.0, y * 8.0, 256, 3, seed ^ 0xA5);
    let a = a.min(1.0) * smoothstep(0.0, 0.06, y) * (0.6 + 0.4 * grain);
    (
        mix(RUST_DARK, RUST_LIGHT, 0.2 + 0.5 * y + 0.3 * grain),
        (a * ends(x, 0.12)).min(0.7),
    )
}

/// A stone of a later repair: an even tone with a little grain; the quad
/// is the stone, so its edge follows the joints.
fn repair(x: f32, y: f32, seed: u32) -> (Rgb, f32) {
    let n = fbm(x * 5.0, y * 5.0, 256, 3, seed);
    (grey(0.88 + 0.12 * n), 0.6)
}

/// Fallen plaster at (`x`, `y`) metres into its 1.2 m cell: an
/// irregular outline (a union of blobs, warped by noise) around stones or
/// laths at the size of the wall's own stones, shaded under the upper
/// edge, a thin broken plaster edge that is lit along the bottom, and a
/// soft damp halo on the plaster around it. Variant 0 runs out of the top
/// of its cell (a beam above), 1 out of the left side (a post or a
/// corner), 2 shows laths and 3 is a patch on its own.
fn plaster(x: f32, y: f32, variant: u32, tones: &Tones, seed: u32, px: f32) -> (Rgb, f32) {
    let field = |x: f32, y: f32| plaster_field(x, y, variant, seed);
    let f = field(x, y);
    let halo = 0.09;
    let aa = 1.0 / px;
    let damp_plaster = scale(tones.plaster, 0.62);
    if f < -halo - aa {
        return (damp_plaster, 0.0);
    }
    let halo_a =
        0.42 * smoothstep(-halo, 0.0, f) * (0.6 + 0.4 * fbm(x * 9.0, y * 9.0, 256, 3, seed));
    let behind = if variant == 2 {
        laths(x, y, seed)
    } else {
        stones(x, y, tones, seed)
    };
    let above = field(x, y - 0.045);
    let shadow = if above < 0.0 {
        0.5 + 0.5 * smoothstep(-0.03, 0.0, above)
    } else {
        1.0
    };
    // What is left of the plaster ends in a thin edge, lit where the
    // patch lies below it.
    let lit = field(x, y + 0.025) < 0.0;
    let rim = scale(tones.plaster, if lit { 1.12 } else { 0.92 });
    let inner = mix(
        scale(behind, 0.86 * shadow),
        rim,
        smoothstep(0.011, 0.011 - aa, f),
    );
    let t = smoothstep(-aa, aa, f);
    (mix(damp_plaster, inner, t), halo_a + (1.0 - halo_a) * t)
}

/// Inside (> 0, about metres) or outside (< 0) the fallen patch of a
/// variant of the plaster cell.
#[allow(clippy::many_single_char_names)] // Texel maths reads best as x, y, k, d, r.
fn plaster_field(x: f32, y: f32, variant: u32, seed: u32) -> f32 {
    let mut f: f32 = -1.0;
    let blobs = 4 + (pick(seed, 99) * 3.0) as i32;
    let anchor = 0.55 + 0.15 * (pick(seed, 40) - 0.5);
    for k in 0..blobs {
        let mut c = Vec2::new(0.3 + 0.6 * pick(seed, k), 0.3 + 0.6 * pick(seed, k + 10));
        // The first blob starts at the edge the patch runs out of.
        if k == 0 {
            match variant {
                0 => c = Vec2::new(anchor, 0.28),
                1 => c = Vec2::new(0.28, anchor),
                _ => {}
            }
        }
        let r = 0.16 + 0.12 * pick(seed, k + 20);
        let squash = 0.7 + 0.5 * pick(seed, k + 30);
        let d = Vec2::new((x - c.x) * squash, (y - c.y) / squash).length();
        f = f.max(r - d);
    }
    let c = anchor;
    let w = 0.2 + 0.12 * pick(seed, 41);
    let room = match variant {
        0 => {
            f = f.max(0.14 - y - ((x - c).abs() - w).max(0.0) * 1.5);
            x.min(1.2 - x).min(1.2 - y)
        }
        1 => {
            f = f.max(0.12 - x - ((y - c).abs() - w).max(0.0) * 1.5);
            y.min(1.2 - y).min(1.2 - x)
        }
        _ => x.min(1.2 - x).min(y).min(1.2 - y),
    };
    let warp = (fbm(x * 4.0, y * 4.0, 256, 4, seed ^ 0xF00) - 0.5) * 0.2
        + (fbm(x * 22.0, y * 22.0, 256, 2, seed ^ 0xF01) - 0.5) * 0.045;
    // The cell edge bounds the patch with a ragged margin, not a ruler.
    (f + warp).min(room - 0.12 + warp)
}

/// Coursed stones as the limestone wall shows them: tall and thin courses
/// in turn (0.16 m and 0.08 m), stones 0.2 to 0.34 m long, lime mortar.
#[allow(clippy::similar_names)] // A warm and a cool stone tone.
fn stones(x: f32, y: f32, tones: &Tones, seed: u32) -> Rgb {
    let period = 0.24;
    let pair = (y / period).floor();
    let within = y - pair * period;
    let (row, top, height) = if within < 0.16 {
        (pair as i32 * 2, pair * period, 0.16)
    } else {
        (pair as i32 * 2 + 1, pair * period + 0.16, 0.08)
    };
    let length = 0.2 + 0.14 * unit(hash2(row, 7, seed));
    let shift = unit(hash2(row, 3, seed)) * length;
    let col = ((x + shift) / length).floor();
    let jx = (x + shift) - col * length;
    let jy = y - top;
    let mortar = 0.011;
    let grain = fbm(x * 30.0, y * 30.0, 256, 3, seed ^ 0x77);
    if jx.min(length - jx) < mortar || jy.min(height - jy) < mortar {
        return scale(mix(tones.stone, tones.plaster, 0.55), 0.86 + 0.14 * grain);
    }
    let id = hash2(col as i32, row, seed ^ 0x51);
    let hue = unit(id.rotate_left(9)) - 0.5;
    let warm = mix(tones.stone, [0.58, 0.47, 0.35], (hue * 0.5).max(0.0));
    let cool = mix(warm, scale(tones.plaster, 0.8), (-hue * 0.4).max(0.0));
    scale(cool, 0.8 + 0.28 * unit(id) + 0.16 * (grain - 0.5))
}

/// Laths with clay daub between them, behind the plaster of a framed wall.
fn laths(x: f32, y: f32, seed: u32) -> Rgb {
    let pitch = 0.05;
    let row = (y / pitch).floor();
    let j = y / pitch - row;
    let grain = fbm(x * 40.0, y * 3.0, 256, 3, seed ^ (row as u32));
    if j < 0.28 {
        let straw = smoothstep(0.7, 0.8, fbm(x * 90.0 + y * 40.0, y * 20.0, 256, 2, seed));
        mix(
            scale(DAUB, 0.7 + 0.2 * grain),
            [0.6, 0.53, 0.38],
            straw * 0.5,
        )
    } else {
        scale(
            WOOD,
            0.75 + 0.35 * grain + 0.1 * unit(hash2(row as i32, 1, seed)),
        )
    }
}

/// A missing stone at (`x`, `y`) metres into a cell of size `m`
/// (stone plus rim): a recess in a darker shade of the wall with the
/// joint of the stone behind it, shaded under its top edge and lit on its
/// bottom ledge, inside a broken rim of lighter mortar and stone.
fn hole(x: f32, y: f32, m: Vec2, seed: u32, px: f32) -> (Rgb, f32) {
    let stone = m - Vec2::splat(2.0 * HOLE_RIM);
    let ragged = |s: u32| fbm(x * 40.0, y * 40.0, 256, 3, seed ^ s);
    // Distance outside the stone's rectangle (negative inside).
    let qx = (x - m.x * 0.5).abs() - stone.x * 0.5;
    let qy = (y - m.y * 0.5).abs() - stone.y * 0.5;
    let outside = Vec2::new(qx.max(0.0), qy.max(0.0)).length() + qx.max(qy).min(0.0);
    let aa = 1.0 / px;
    // The broken rim reaches out to an uneven line, a little past the joint.
    let reach = HOLE_RIM * (0.1 + 1.4 * ragged(1)).min(0.95);
    let a = smoothstep(reach, reach - aa, outside);
    let grain = fbm(x * 60.0, y * 60.0, 256, 3, seed ^ 0x99);
    let inset = 0.004 + 0.016 * ragged(2);
    if outside > -inset {
        // The rim: broken mortar and the fresh edge of the stones around.
        return (grey(0.9 + 0.1 * grain), a * 0.75);
    }
    // The recess: the stone behind, deeper and darker, with its joint.
    let top = (m.y - stone.y) * 0.5;
    let depth = ((y - top) / stone.y).clamp(0.0, 1.0);
    let joint_x = m.x * (0.3 + 0.4 * pick(seed, 3));
    let joint = (x - joint_x).abs() < 0.007 && pick(seed, 4) < 0.7;
    let base = if joint { 0.74 } else { 0.52 + 0.1 * grain };
    let shade = 0.4 + 0.6 * smoothstep(0.0, 0.45, depth);
    let ledge = smoothstep(stone.y - 0.022, stone.y - 0.008, y - top);
    (grey((base * shade).max(0.28) + 0.22 * ledge), a)
}

/// A crack strip at (`x`, `y`) metres into its cell (2 m along, the
/// strip's width across): a dark, broken line that wanders a little, with
/// a lighter upper lip.
fn crack(x: f32, y: f32, variant: u32, seed: u32, px: f32) -> (Rgb, f32) {
    let mid = CRACK_HALF_WIDTH + (fbm(x * 12.0, 0.5, 256, 3, seed) - 0.5) * 0.008;
    let width =
        (0.0012 + 0.0022 * fbm(x * 6.0, 1.5, 256, 2, seed ^ 0x1D)) * (1.0 + 0.25 * variant as f32);
    let d = y - mid;
    let aa = 0.8 / px;
    let core = smoothstep(width + aa, width, d.abs());
    let lip = smoothstep(width + 0.0025, width, -d) * (1.0 - core);
    let broken = smoothstep(0.38, 0.5, fbm(x * 9.0, 2.5, 256, 3, seed ^ 0xB0));
    let c = if core >= lip { grey(0.32) } else { grey(1.0) };
    (c, ((core + 0.55 * lip) * broken).min(1.0))
}

/// The material of the weathering atlas `image`: blended, dull, never
/// metal, coloured by the mesh's vertex colours.
pub fn material(image: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(image),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: ROUGHNESS,
        metallic: 0.0,
        reflectance: 0.3,
        depth_bias: DEPTH_BIAS,
        ..default()
    }
}

#[cfg(test)]
pub(crate) mod tests;
