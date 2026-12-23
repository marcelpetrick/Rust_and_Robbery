// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu's look, painted in code: a dark oak tavern table, parchment
//! with fibres, stains and burnt torn edges, a red wax seal with a crossed
//! key and spoon, a heraldic banner, a coat of arms, a pewter ale mug,
//! dice, coins, a candle with its glow, the job board and a small dagger
//! that marks the selected row.
//!
//! Every painter returns straight RGBA8 pixels (sRGB, row by row) for a
//! given size and is deterministic, so tests can check shapes and colours.
//! Colours stay muted: nothing is brighter or more saturated than an old
//! tavern by candlelight.

use crate::textures::noise::{fbm, value_noise_xy};
use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// An sRGB colour with alpha, each in `0..=1`.
pub type Rgba = [f32; 4];

/// Dark oak of the table.
pub const OAK_DARK: Rgba = [0.17, 0.11, 0.07, 1.0];
/// Lighter oak of the grain.
pub const OAK_LIGHT: Rgba = [0.30, 0.20, 0.12, 1.0];
/// Parchment.
pub const PARCHMENT: Rgba = [0.84, 0.76, 0.58, 1.0];
/// Old stains on the parchment.
pub const STAIN: Rgba = [0.60, 0.48, 0.30, 1.0];
/// Burnt edges.
pub const BURN: Rgba = [0.22, 0.13, 0.07, 1.0];
/// Red sealing wax.
pub const WAX: Rgba = [0.50, 0.11, 0.09, 1.0];
/// Deep wine red of the banner.
pub const WINE: Rgba = [0.36, 0.09, 0.12, 1.0];
/// Moss green of the banner.
pub const MOSS: Rgba = [0.24, 0.31, 0.16, 1.0];
/// Gold-ochre trim.
pub const OCHRE: Rgba = [0.70, 0.54, 0.24, 1.0];
/// Pewter.
pub const PEWTER: Rgba = [0.52, 0.53, 0.52, 1.0];
/// Ale.
pub const ALE: Rgba = [0.26, 0.15, 0.06, 1.0];
/// Bone dice.
pub const IVORY: Rgba = [0.84, 0.80, 0.68, 1.0];
/// Ink: text, pips and the underline.
pub const INK: Rgba = [0.16, 0.11, 0.08, 1.0];
/// Warm candlelight.
pub const FLAME: Rgba = [1.0, 0.72, 0.36, 1.0];

/// Mixes two colours.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Scales the colour (not the alpha).
pub fn shade(c: Rgba, k: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

/// The colour with a new alpha.
pub fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], a.clamp(0.0, 1.0)]
}

/// Smooth 0 to 1 between `e0` and `e1`.
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Coverage of a shape edge `d` (negative inside) over `soft` units.
pub fn inside(d: f32, soft: f32) -> f32 {
    (0.5 - d / soft).clamp(0.0, 1.0)
}

/// Distance from `p` to the segment `a`-`b`.
pub fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Paints `w` x `h` pixels. The painter gets the pixel centre in `0..1`
/// on both axes (y down) and returns its colour.
pub fn paint(w: u32, h: u32, f: impl Fn(Vec2) -> Rgba) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let uv = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            out.extend(f(uv).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    out
}

/// Wraps painted pixels into a UI image.
pub fn image(w: u32, h: u32, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Wood planks: `across` planks, grain running along x when `along_x`.
fn planks(uv: Vec2, across: f32, along_x: bool, base: Rgba, light: Rgba, seed: u32) -> Rgba {
    let (u, v) = if along_x { (uv.x, uv.y) } else { (uv.y, uv.x) };
    let row = (v * across).floor();
    let local = v * across - row;
    let s = seed.wrapping_add(row as u32 * 31);
    let grain = value_noise_xy(u * 3.0 + row * 0.37, local * 24.0, 64, 64, s);
    let rings = (grain * 22.0).sin() * 0.5 + 0.5;
    let blotch = fbm(u * 4.0, v * 4.0, 4, 3, seed ^ 0x9E37);
    let seam = smooth(0.0, 0.06, local) * smooth(0.0, 0.06, 1.0 - local);
    let wood = mix(base, light, 0.25 + 0.45 * rings * blotch);
    shade(wood, 0.45 + 0.55 * seam)
}

/// The tavern table seen from above, lit by a candle at `light` (in
/// `0..1` of the picture) and darkening to the corners.
pub fn table(w: u32, h: u32, light: Vec2) -> Vec<u8> {
    let aspect = w as f32 / h as f32;
    paint(w, h, |uv| {
        let wood = planks(uv, 5.0, true, OAK_DARK, OAK_LIGHT, 7);
        let d = Vec2::new((uv.x - light.x) * aspect, uv.y - light.y).length();
        let warm = 0.35 + 0.95 * (-d * d * 2.2).exp();
        let edge = Vec2::new((uv.x - 0.5) * aspect, uv.y - 0.5).length();
        let vignette = 1.0 - 0.6 * smooth(0.35, 1.0, edge);
        let lit = shade(wood, warm * vignette);
        mix(lit, [lit[0] * 1.08, lit[1] * 0.98, lit[2] * 0.85, 1.0], 0.5)
    })
}

/// A parchment sheet with fibres, stains and a burnt, torn edge. The
/// corners and the torn edge are transparent.
pub fn parchment(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let aspect = w as f32 / h as f32;
    paint(w, h, |uv| {
        let fibre = value_noise_xy(uv.x * 160.0, uv.y * 9.0, 160, 9, seed);
        let cloud = fbm(uv.x * 5.0 * aspect, uv.y * 5.0, 64, 4, seed ^ 0x51);
        let stain = smooth(0.62, 0.78, fbm(uv.x * 3.0, uv.y * 3.0, 64, 3, seed ^ 0xA7));
        let mut c = mix(PARCHMENT, STAIN, 0.25 * cloud + 0.35 * stain);
        c = shade(c, 0.92 + 0.12 * fibre);
        // Distance to the nearest side, in picture heights, made ragged.
        let side = uv.x.min(1.0 - uv.x) * aspect;
        let edge = side.min(uv.y).min(1.0 - uv.y);
        let rag = fbm(uv.x * 40.0, uv.y * 40.0, 64, 3, seed ^ 0x3C) * 0.035;
        let e = edge - rag;
        let burnt = 1.0 - smooth(0.0, 0.05, e);
        c = mix(c, BURN, burnt * 0.9);
        alpha(c, smooth(0.0, 0.006, e))
    })
}

/// The emblem of the wax seal: a key and a spoon, crossed. Distance in
/// seal radii from `p` (centre 0) to the emblem; negative inside.
pub fn emblem(p: Vec2) -> f32 {
    let key_shaft = segment(p, Vec2::new(-0.42, 0.42), Vec2::new(0.30, -0.30)) - 0.055;
    let key_bow = (p.distance(Vec2::new(0.36, -0.36)) - 0.13).abs() - 0.05;
    let key_bit = segment(p, Vec2::new(-0.30, 0.30), Vec2::new(-0.16, 0.44)) - 0.05;
    let spoon_handle = segment(p, Vec2::new(0.42, 0.42), Vec2::new(-0.18, -0.18)) - 0.045;
    let q = p - Vec2::new(-0.30, -0.30);
    let r = Vec2::new(q.x + q.y, q.y - q.x) * std::f32::consts::FRAC_1_SQRT_2;
    let spoon_bowl = (Vec2::new(r.x / 0.2, r.y / 0.13)).length() * 0.13 - 0.13;
    key_shaft
        .min(key_bow)
        .min(key_bit)
        .min(spoon_handle)
        .min(spoon_bowl)
}

/// A red wax seal with an uneven rim and the raised key-and-spoon emblem.
pub fn wax_seal(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let p = (uv - Vec2::splat(0.5)) * 2.0;
        let angle = p.y.atan2(p.x);
        let wobble = 0.06 * (angle * 7.0).sin() + 0.04 * (angle * 13.0 + 1.0).sin();
        let r = p.length();
        let rim = 0.88 + wobble;
        let cover = inside(r - rim, 0.04);
        let pressed = 0.62;
        let lip = smooth(pressed - 0.05, pressed + 0.05, r) * (1.0 - smooth(rim - 0.1, rim, r));
        let e = emblem(p / pressed);
        let raised = inside(e, 0.05);
        let lit = inside(emblem((p - Vec2::new(-0.03, -0.03)) / pressed), 0.05);
        let mut c = shade(WAX, 0.78 + 0.3 * lip);
        c = mix(c, shade(WAX, 1.25), raised * 0.6);
        c = mix(c, shade(WAX, 0.55), (lit - raised).max(0.0) * 0.8);
        c = shade(c, 1.0 - 0.25 * smooth(0.0, 1.0, (p.x + p.y + 1.4) / 2.8));
        alpha(c, cover)
    })
}

/// A hanging banner, per pale wine red and moss green, with a gold-ochre
/// trim and a swallowtail.
pub fn banner(w: u32, h: u32) -> Vec<u8> {
    let aspect = w as f32 / h as f32;
    paint(w, h, |uv| {
        let notch = 0.82 + 0.18 * (uv.x - 0.5).abs() * 2.0;
        let cover = inside(uv.y - notch, 0.01);
        let field = if uv.x < 0.5 { WINE } else { MOSS };
        let cloth = value_noise_xy(uv.x * 120.0, uv.y * 3.0, 120, 3, 11);
        let fold = 0.85 + 0.15 * (uv.x * std::f32::consts::TAU * 3.0).sin();
        let border = (uv.x.min(1.0 - uv.x) * aspect).min(uv.y).min(notch - uv.y);
        let trim = 1.0 - smooth(0.035, 0.05, border);
        let c = mix(
            shade(field, fold * (0.9 + 0.15 * cloth)),
            shade(OCHRE, fold),
            trim,
        );
        alpha(c, cover)
    })
}

/// A small heater shield: wine red with a moss green chief and an ochre
/// bordure.
pub fn coat_of_arms(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let p = uv - Vec2::new(0.5, 0.0);
        // Straight sides to 55 %, then curving in to the point.
        let half = if uv.y < 0.55 {
            0.42
        } else {
            0.42 * (1.0 - ((uv.y - 0.55) / 0.43).clamp(0.0, 1.0).powf(1.6))
        };
        let d = (p.x.abs() - half).max(0.04 - uv.y).max(uv.y - 0.97);
        let cover = inside(d, 0.02);
        let field = if uv.y < 0.3 { MOSS } else { WINE };
        let c = mix(field, OCHRE, smooth(-0.07, -0.05, d));
        alpha(shade(c, 0.85 + 0.2 * (1.0 - uv.y)), cover)
    })
}

/// A pewter ale mug from above: rim, ale with a little foam, and a handle.
pub fn mug(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let p = (uv - Vec2::new(0.42, 0.5)) * 2.0;
        let r = p.length();
        let handle = segment(uv, Vec2::new(0.78, 0.4), Vec2::new(0.78, 0.6)) - 0.07;
        let handle_hole = segment(uv, Vec2::new(0.78, 0.44), Vec2::new(0.78, 0.56)) - 0.025;
        let body = inside(r - 0.78, 0.03);
        let grip = inside(handle, 0.02) * (1.0 - inside(handle_hole, 0.02));
        let ale = inside(r - 0.62, 0.03);
        let foam = smooth(0.55, 0.75, fbm(uv.x * 8.0, uv.y * 8.0, 8, 3, 5)) * ale;
        let sheen = 0.8 + 0.35 * smooth(-0.8, 0.8, -p.x - p.y);
        let metal = shade(PEWTER, sheen);
        let c = mix(mix(metal, ALE, ale), [0.78, 0.72, 0.58, 1.0], foam * 0.8);
        alpha(c, body.max(grip))
    })
}

/// Pip positions of a die face (`1..=6`) in `0..1`.
pub fn pips(face: u8) -> Vec<Vec2> {
    let (lo, mid, hi) = (0.27, 0.5, 0.73);
    let p = |x, y| Vec2::new(x, y);
    match face {
        1 => vec![p(mid, mid)],
        2 => vec![p(lo, lo), p(hi, hi)],
        3 => vec![p(lo, lo), p(mid, mid), p(hi, hi)],
        4 => vec![p(lo, lo), p(hi, lo), p(lo, hi), p(hi, hi)],
        5 => vec![p(lo, lo), p(hi, lo), p(mid, mid), p(lo, hi), p(hi, hi)],
        _ => vec![
            p(lo, lo),
            p(hi, lo),
            p(lo, mid),
            p(hi, mid),
            p(lo, hi),
            p(hi, hi),
        ],
    }
}

/// A bone die showing `face`, a rounded square with ink pips.
pub fn die(size: u32, face: u8) -> Vec<u8> {
    let spots = pips(face);
    paint(size, size, |uv| {
        let q = (uv - Vec2::splat(0.5)).abs() - Vec2::splat(0.36);
        let d = q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - 0.08;
        let cover = inside(d, 0.03);
        let pip = spots
            .iter()
            .map(|s| inside(uv.distance(*s) - 0.075, 0.03))
            .fold(0.0_f32, f32::max);
        let c = mix(shade(IVORY, 0.8 + 0.25 * (1.0 - uv.y)), INK, pip);
        alpha(c, cover)
    })
}

/// A worn coin with a rim and a stamped cross; `gold` picks the metal.
pub fn coin(size: u32, gold: bool) -> Vec<u8> {
    let metal: Rgba = if gold {
        [0.66, 0.52, 0.27, 1.0]
    } else {
        [0.62, 0.62, 0.58, 1.0]
    };
    paint(size, size, |uv| {
        let p = (uv - Vec2::splat(0.5)) * 2.0;
        let r = p.length();
        let cover = inside(r - 0.92, 0.05);
        let rim = smooth(0.7, 0.8, r);
        let cross = (p.x.abs().min(p.y.abs()) - 0.09).max(r - 0.5);
        let stamp = inside(cross, 0.06);
        let wear = fbm(uv.x * 6.0, uv.y * 6.0, 6, 3, if gold { 3 } else { 4 });
        let sheen = 0.75 + 0.4 * smooth(-1.0, 1.0, -p.x - p.y);
        let c = shade(
            metal,
            sheen * (0.85 + 0.2 * wear) * (1.0 + 0.15 * rim - 0.2 * stamp),
        );
        alpha(c, cover)
    })
}

/// A candle from above: a wax disc with a melted rim, the wick and a
/// small bright flame.
pub fn candle(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let p = (uv - Vec2::splat(0.5)) * 2.0;
        let r = p.length();
        let cover = inside(r - 0.8, 0.04);
        let melt = smooth(0.5, 0.75, r);
        let wax = shade([0.82, 0.76, 0.6, 1.0], 0.75 + 0.2 * melt);
        let wick = inside(r - 0.08, 0.03);
        let flame = inside((Vec2::new(p.x, (p.y + 0.12) * 0.6)).length() - 0.16, 0.08);
        let c = mix(mix(wax, INK, wick), FLAME, flame);
        alpha(c, cover.max(flame))
    })
}

/// Warm candle glow: colour fading to transparent at the edge.
pub fn glow(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let r = ((uv - Vec2::splat(0.5)) * 2.0).length();
        let a = (1.0 - r).max(0.0).powi(2);
        alpha(FLAME, a * 0.55)
    })
}

/// The job board: upright planks in a darker frame.
pub fn board(w: u32, h: u32) -> Vec<u8> {
    let aspect = w as f32 / h as f32;
    paint(w, h, |uv| {
        let wood = planks(
            uv,
            7.0,
            false,
            [0.26, 0.17, 0.10, 1.0],
            [0.40, 0.28, 0.16, 1.0],
            21,
        );
        let border = (uv.x.min(1.0 - uv.x) * aspect).min(uv.y.min(1.0 - uv.y));
        let frame = 1.0 - smooth(0.035, 0.045, border);
        let framed = mix(wood, shade(OAK_DARK, 0.9), frame);
        alpha(framed, 1.0)
    })
}

/// The selection marker: a small dagger pointing right.
pub fn dagger(width: u32, height: u32) -> Vec<u8> {
    let aspect = width as f32 / height as f32;
    paint(width, height, |uv| {
        let pos = Vec2::new(uv.x * aspect, uv.y);
        let mid = 0.5;
        let blade_len = aspect - 0.1;
        let along = (pos.x - 0.42) / (blade_len - 0.42);
        let blade = (pos.y - mid).abs() - 0.12 * (1.0 - along).max(0.0);
        let blade = blade.max(0.42 - pos.x).max(pos.x - blade_len);
        let guard = segment(pos, Vec2::new(0.38, 0.12), Vec2::new(0.38, 0.88)) - 0.06;
        let grip = segment(pos, Vec2::new(0.08, mid), Vec2::new(0.36, mid)) - 0.07;
        let steel = inside(blade, 0.03);
        let hilt = inside(guard.min(grip), 0.03);
        let c = mix(
            shade(PEWTER, 0.6 + 0.5 * (1.0 - uv.y)),
            shade(OCHRE, 0.8),
            hilt,
        );
        alpha(c, steel.max(hilt))
    })
}

/// A quill tick for finished journal entries: a short stroke down and a
/// long one up, in ink, on a transparent square.
pub fn tick(size: u32) -> Vec<u8> {
    paint(size, size, |uv| {
        let short = segment(uv, Vec2::new(0.16, 0.52), Vec2::new(0.4, 0.8));
        let long = segment(uv, Vec2::new(0.4, 0.8), Vec2::new(0.86, 0.16));
        // The long stroke thins towards its end, as a quill does.
        let width = 0.09 - 0.04 * ((0.8 - uv.y) / 0.64).clamp(0.0, 1.0);
        alpha(INK, inside(short.min(long) - width, 0.03))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(data: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    }

    /// Largest channel spread (a cheap saturation) over opaque pixels.
    fn max_saturation(data: &[u8]) -> u8 {
        data.chunks(4)
            .filter(|p| p[3] > 128)
            .map(|p| p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn helpers_mix_shade_and_measure() {
        assert_eq!(mix(INK, PARCHMENT, 0.0), INK);
        let end = mix(INK, PARCHMENT, 2.0);
        assert!((0..4).all(|i| (end[i] - PARCHMENT[i]).abs() < 1e-6));
        assert_eq!(shade([0.5, 0.5, 0.5, 0.3], 2.0), [1.0, 1.0, 1.0, 0.3]);
        assert_eq!(alpha(INK, 7.0)[3], 1.0);
        assert_eq!(smooth(0.0, 1.0, 0.5), 0.5);
        assert_eq!(smooth(0.0, 1.0, -1.0), 0.0);
        assert_eq!(inside(-1.0, 0.1), 1.0);
        assert_eq!(inside(1.0, 0.1), 0.0);
        let d = segment(Vec2::new(0.0, 1.0), Vec2::ZERO, Vec2::new(2.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
        let beyond = segment(Vec2::new(3.0, 0.0), Vec2::ZERO, Vec2::new(2.0, 0.0));
        assert!((beyond - 1.0).abs() < 1e-6);
        let data = paint(3, 2, |uv| [uv.x, uv.y, 0.0, 1.0]);
        assert_eq!(data.len(), 3 * 2 * 4);
        assert_eq!(px(&data, 3, 0, 0), [43, 64, 0, 255]);
        let img = image(3, 2, data);
        assert_eq!(img.width(), 3);
        assert_eq!(img.height(), 2);
    }

    #[test]
    fn the_table_is_dark_wood_lit_by_the_candle() {
        let (w, h) = (96, 54);
        let t = table(w, h, Vec2::new(0.85, 0.2));
        assert_eq!(t.len(), (w * h * 4) as usize);
        assert!(t.chunks(4).all(|p| p[3] == 255));
        let lum = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
        let near = lum(px(&t, w, 81, 11));
        let far = lum(px(&t, w, 2, 52));
        assert!(near > far * 2, "{near} vs {far}");
        // Warm: red above blue everywhere.
        assert!(t.chunks(4).all(|p| p[0] >= p[2]));
        assert!(max_saturation(&t) < 140);
        assert_eq!(t, table(w, h, Vec2::new(0.85, 0.2)));
    }

    #[test]
    fn parchment_has_a_torn_transparent_edge_and_a_solid_middle() {
        let (w, h) = (80, 100);
        let p = parchment(w, h, 1);
        assert_eq!(px(&p, w, 0, 0)[3], 0);
        assert_eq!(px(&p, w, w - 1, h - 1)[3], 0);
        let mid = px(&p, w, 40, 50);
        assert_eq!(mid[3], 255);
        assert!(mid[0] > 150 && mid[0] > mid[2], "{mid:?}");
        assert!(max_saturation(&p) < 140);
        assert_ne!(p, parchment(w, h, 2));
    }

    #[test]
    fn the_seal_is_red_wax_with_a_raised_emblem() {
        let s = wax_seal(64);
        assert_eq!(px(&s, 64, 0, 0)[3], 0);
        let centre = px(&s, 64, 32, 32);
        assert_eq!(centre[3], 255);
        assert!(centre[0] > centre[1] * 2, "{centre:?}");
        // The emblem crosses the centre; a point between the arms does not.
        assert!(emblem(Vec2::ZERO) < 0.0);
        assert!(emblem(Vec2::new(0.0, 0.6)) > 0.0);
        assert!(emblem(Vec2::new(-0.3, -0.3)) < 0.0, "spoon bowl");
        assert!(emblem(Vec2::new(0.36, -0.36)) > 0.0, "hole of the key bow");
        // Raised wax catches more light than the flat field around it.
        let flat = px(&s, 64, 32, 43);
        assert!(emblem(Vec2::new(0.0, 0.35) / 0.62) > 0.0);
        assert!(centre[0] > flat[0], "{centre:?} vs {flat:?}");
    }

    #[test]
    fn the_banner_is_wine_and_moss_with_a_swallowtail() {
        let (w, h) = (60, 120);
        let b = banner(w, h);
        let left = px(&b, w, 15, 40);
        let right = px(&b, w, 45, 40);
        assert!(left[0] > left[1] * 2, "wine {left:?}");
        assert!(right[1] > right[0], "moss {right:?}");
        // The notch at the bottom middle is cut out; the tails are cloth.
        assert_eq!(px(&b, w, 30, h - 2)[3], 0);
        assert_eq!(px(&b, w, 5, 100)[3], 255);
        // The trim is ochre.
        let trim = px(&b, w, 1, 40);
        assert!(trim[0] > 140 && trim[2] < 90, "{trim:?}");
    }

    #[test]
    fn the_coat_of_arms_is_a_shield() {
        let c = coat_of_arms(64);
        assert_eq!(px(&c, 64, 0, 63)[3], 0);
        assert_eq!(px(&c, 64, 32, 40)[3], 255);
        let chief = px(&c, 64, 32, 12);
        assert!(chief[1] > chief[0], "{chief:?}");
        let field = px(&c, 64, 32, 40);
        assert!(field[0] > field[1] * 2, "{field:?}");
        // Narrow at the point.
        assert_eq!(px(&c, 64, 12, 60)[3], 0);
    }

    #[test]
    fn props_are_round_and_muted() {
        for data in [mug(48), coin(32, true), coin(32, false), candle(48)] {
            assert_eq!(data[3], 0, "corner is transparent");
            let n = (data.len() / 4) as u32;
            let side = f64::from(n).sqrt() as u32;
            assert_eq!(px(&data, side, side / 2 - 2, side / 2)[3], 255);
            assert!(max_saturation(&data) < 200);
        }
        let ale = px(&mug(48), 48, 20, 24);
        assert!(ale[0] < 140 && ale[0] > ale[2], "{ale:?}");
        assert_ne!(coin(16, true), coin(16, false));
        let g = glow(32);
        assert!(g[3] == 0 && px(&g, 32, 16, 16)[3] > 100);
    }

    #[test]
    fn dice_show_their_pips() {
        for face in 1..=6_u8 {
            assert_eq!(pips(face).len(), usize::from(face));
        }
        let one = die(40, 1);
        let centre = px(&one, 40, 20, 20);
        assert!(centre[0] < 80, "ink pip {centre:?}");
        let two = die(40, 2);
        let blank = px(&two, 40, 20, 20);
        assert!(blank[0] > 150, "ivory {blank:?}");
        assert_eq!(one[3], 0);
    }

    #[test]
    fn board_and_dagger() {
        let b = board(80, 50);
        assert!(b.chunks(4).all(|p| p[3] == 255));
        let frame = px(&b, 80, 0, 25);
        let inner = px(&b, 80, 40, 25);
        assert!(frame[0] <= inner[0], "{frame:?} {inner:?}");
        let d = dagger(64, 24);
        assert_eq!(px(&d, 64, 0, 0)[3], 0);
        assert_eq!(px(&d, 64, 40, 12)[3], 255, "blade");
        assert_eq!(px(&d, 64, 63, 2)[3], 0, "past the tip");
        let hilt = px(&d, 64, 10, 12);
        assert!(hilt[3] == 255 && hilt[0] > hilt[2], "{hilt:?}");
    }

    #[test]
    fn the_tick_is_two_ink_strokes() {
        let t = tick(40);
        assert_eq!(px(&t, 40, 0, 0)[3], 0, "corner");
        assert_eq!(px(&t, 40, 36, 36)[3], 0, "under the long stroke");
        // The joint of the strokes, and a point on each stroke.
        let joint = px(&t, 40, 16, 31);
        assert_eq!(joint[3], 255, "{joint:?}");
        assert!(joint[0] < 60, "dark ink {joint:?}");
        assert!(joint[0] > joint[2], "brown ink {joint:?}");
        assert_eq!(px(&t, 40, 9, 24)[3], 255, "short stroke");
        assert_eq!(px(&t, 40, 28, 15)[3], 255, "long stroke");
    }
}
