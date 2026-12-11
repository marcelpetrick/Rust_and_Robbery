// SPDX-License-Identifier: GPL-3.0-or-later
//! Painters for clothing, food and tableware: quilted gambeson, leather,
//! linen, wool, candle wax, bread crust, silver and brass.
//!
//! Same rules as the building surfaces in [`super::patterns`]: every
//! painter takes `(u, v)` in `[0, 1)`, tiles across both edges (all noise
//! frequencies equal their periods) and is fully determined by its seed.

use super::noise::{cellular, fbm, value_noise, value_noise_xy};
use super::patterns::{LINEN, Rgb, Texel, hex, mix, scale, smoothstep};

/// Vision palette: natural wool.
pub const WOOL: u32 = 0x6D_62_56;
/// Tanned leather.
pub const LEATHER: u32 = 0x4A_33_24;
/// Tallow wax, a little yellowed.
pub const WAX: u32 = 0xC9_BC_A0;
/// Baked crust.
pub const CRUST: u32 = 0x8A_5A_30;
/// Polished silver.
pub const SILVER: u32 = 0xB4_B4_B2;
/// Worn brass.
pub const BRASS: u32 = 0x9C_7C_48;

/// Distance from `x` to the nearest integer.
fn seam(x: f32) -> f32 {
    let f = x - x.floor();
    f.min(1.0 - f)
}

/// Quilted gambeson: diamonds of padded linen between sunken stitch lines.
pub fn quilt(u: f32, v: f32, seed: u32) -> Texel {
    const DIAMONDS: f32 = 6.0;
    let a = seam((u + v) * DIAMONDS);
    let b = seam((u - v) * DIAMONDS);
    let to_seam = a.min(b);
    // Padding bulges towards the middle of each diamond.
    let puff = smoothstep(0.0, 0.5, to_seam).sqrt();
    let stitch = 1.0 - smoothstep(0.015, 0.05, to_seam);
    let dots = value_noise_xy(u * 96.0, v * 96.0, 96, 96, seed ^ 0x57);
    let stitch_holes = stitch * smoothstep(0.4, 0.7, dots);
    let grime = fbm(u * 4.0, v * 4.0, 4, 4, seed);
    let weave = value_noise(u * 128.0, v * 128.0, 128, seed ^ 0x3C);
    let cloth = scale(mix(hex(LINEN), hex(0x8E_7E_62), grime), 0.86 + 0.1 * weave);
    let color = scale(cloth, 0.72 + 0.28 * puff - 0.12 * stitch_holes);
    Texel {
        color,
        height: (0.15 + 0.8 * puff - 0.1 * stitch_holes).clamp(0.0, 1.0),
        roughness: 0.93,
        metallic: 0.0,
    }
}

/// Leather: pebbled grain, creases and scuffed, lighter edges of wear.
pub fn leather(u: f32, v: f32, seed: u32) -> Texel {
    let grain = cellular(u * 48.0, v * 48.0, 48, 0.9, seed);
    let pebble = smoothstep(0.0, 0.35, grain.f2 - grain.f1);
    let crease = value_noise_xy(u * 3.0, v * 24.0, 3, 24, seed ^ 0xC2);
    let fold = 1.0 - smoothstep(0.0, 0.08, (crease - 0.5).abs());
    let scuff = smoothstep(0.6, 0.8, fbm(u * 5.0, v * 5.0, 5, 4, seed ^ 0x5C));
    let base = scale(hex(LEATHER), 0.85 + 0.25 * pebble);
    let color = mix(scale(base, 1.0 - 0.3 * fold), hex(0x6E_55_3E), scuff * 0.5);
    Texel {
        color,
        height: (0.5 + 0.3 * pebble - 0.3 * fold).clamp(0.0, 1.0),
        roughness: (0.62 + 0.2 * scuff - 0.1 * pebble).clamp(0.0, 1.0),
        metallic: 0.0,
    }
}

/// Plain-woven linen: threads over and under in a checker, with slubs.
pub fn cloth(u: f32, v: f32, seed: u32) -> Texel {
    const THREADS: f32 = 64.0;
    // The product of two waves bulges up and down in a checker: the weft
    // over the warp, then under it. It is zero on every cell edge, so it
    // stays continuous and tiles.
    let weave =
        (u * THREADS * std::f32::consts::PI).sin() * (v * THREADS * std::f32::consts::PI).sin();
    let thread = 0.5 + 0.5 * weave;
    let slub = value_noise_xy(u * 8.0, v * 64.0, 8, 64, seed);
    let stain = smoothstep(0.55, 0.85, fbm(u * 3.0, v * 3.0, 3, 4, seed ^ 0x51));
    let color = mix(
        scale(hex(LINEN), 0.86 + 0.14 * thread + 0.08 * (slub - 0.5)),
        hex(0x7E_70_58),
        stain * 0.4,
    );
    Texel {
        color,
        height: (0.35 + 0.5 * thread + 0.1 * slub).clamp(0.0, 1.0),
        roughness: 0.95,
        metallic: 0.0,
    }
}

/// Felted wool: soft fuzz over a diagonal twill.
pub fn wool(u: f32, v: f32, seed: u32) -> Texel {
    const RIBS: f32 = 48.0;
    let twill = ((u + v) * RIBS * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let fuzz = fbm(u * 64.0, v * 64.0, 64, 3, seed);
    let blotch = fbm(u * 3.0, v * 3.0, 3, 4, seed ^ 0x77);
    let color: Rgb = scale(
        mix(hex(WOOL), hex(0x5A_50_46), blotch),
        0.85 + 0.12 * twill + 0.12 * (fuzz - 0.5),
    );
    Texel {
        color,
        height: (0.3 + 0.35 * twill + 0.3 * fuzz).clamp(0.0, 1.0),
        roughness: 0.97,
        metallic: 0.0,
    }
}

/// Tallow wax: creamy, slightly waxy sheen, with faint run streaks.
pub fn wax(u: f32, v: f32, seed: u32) -> Texel {
    let runs = value_noise_xy(u * 16.0, v * 2.0, 16, 2, seed);
    let mottle = fbm(u * 6.0, v * 6.0, 6, 3, seed ^ 0x3A);
    let color = scale(
        mix(hex(WAX), hex(0xB0_9C_74), smoothstep(0.55, 0.9, runs) * 0.5),
        0.92 + 0.1 * mottle,
    );
    Texel {
        color,
        height: (0.5 + 0.25 * runs + 0.1 * mottle).clamp(0.0, 1.0),
        roughness: 0.42 + 0.1 * mottle,
        metallic: 0.0,
    }
}

/// Bread crust: browned blisters, darker cracks and a dusting of flour.
pub fn crust(u: f32, v: f32, seed: u32) -> Texel {
    let blisters = cellular(u * 12.0, v * 12.0, 12, 0.85, seed);
    let bubble = smoothstep(0.0, 0.4, blisters.f2 - blisters.f1);
    let bake = fbm(u * 4.0, v * 4.0, 4, 4, seed ^ 0xBA);
    let flour = smoothstep(0.62, 0.78, fbm(u * 6.0, v * 6.0, 6, 4, seed ^ 0xF1));
    let brown = mix(hex(CRUST), hex(0x5C_36_1C), smoothstep(0.4, 0.8, bake));
    let color = mix(
        scale(brown, 0.8 + 0.3 * bubble),
        hex(0xD8_CC_B4),
        flour * 0.6,
    );
    Texel {
        color,
        height: (0.3 + 0.6 * bubble).clamp(0.0, 1.0),
        roughness: 0.82 + 0.1 * flour,
        metallic: 0.0,
    }
}

/// Polished silver with tarnish settling into the low spots and fine
/// scratches.
pub fn silver(u: f32, v: f32, seed: u32) -> Texel {
    let tarnish = smoothstep(0.5, 0.8, fbm(u * 4.0, v * 4.0, 4, 5, seed));
    let scratches = value_noise_xy(u * 2.0, v * 128.0, 2, 128, seed ^ 0x5C);
    let scratch = smoothstep(0.85, 0.95, scratches);
    let color = mix(hex(SILVER), hex(0x4E_4A_44), tarnish * 0.7);
    Texel {
        color: scale(color, 1.0 + 0.06 * scratch),
        height: (0.6 - 0.2 * tarnish - 0.2 * scratch).clamp(0.0, 1.0),
        roughness: (0.18 + 0.4 * tarnish + 0.15 * scratch).clamp(0.0, 1.0),
        metallic: 1.0 - 0.25 * tarnish,
    }
}

/// Worn brass: warm metal, darker and duller where hands never reach.
pub fn brass(u: f32, v: f32, seed: u32) -> Texel {
    let patina = smoothstep(0.45, 0.8, fbm(u * 5.0, v * 5.0, 5, 5, seed));
    let rub = fbm(u * 32.0, v * 32.0, 32, 2, seed ^ 0x7B);
    let color = mix(
        scale(hex(BRASS), 0.9 + 0.2 * rub),
        hex(0x50_4A_34),
        patina * 0.6,
    );
    Texel {
        color,
        height: (0.5 + 0.2 * rub - 0.2 * patina).clamp(0.0, 1.0),
        roughness: (0.3 + 0.45 * patina).clamp(0.0, 1.0),
        metallic: 1.0 - 0.3 * patina,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quilt_stitches_sink_below_the_padding() {
        // u = v = 0 lies on a stitch line; the diamond centre is padded.
        let line = quilt(0.0, 0.0, 1);
        let centre = quilt(1.0 / 12.0, 0.0, 1);
        assert!(line.height < 0.2, "{}", line.height);
        assert!(centre.height > 0.8, "{}", centre.height);
        assert!(centre.color[0] > line.color[0]);
    }

    #[test]
    fn linen_threads_alternate_over_and_under() {
        // Neighbouring cells bulge up and down.
        let a = cloth(0.5 / 64.0, 0.5 / 64.0, 3);
        let b = cloth(1.5 / 64.0, 0.5 / 64.0, 3);
        assert!(a.height > b.height, "{} vs {}", a.height, b.height);
    }

    #[test]
    fn metals_are_metallic_and_cloth_is_not() {
        let mut shiny = 0;
        for i in 0..100 {
            let u = i as f32 / 100.0;
            if silver(u, 0.3, 9).metallic > 0.8 {
                shiny += 1;
            }
            assert!(brass(u, 0.7, 9).metallic >= 0.7);
            assert!(leather(u, 0.5, 9).metallic.abs() < f32::EPSILON);
            assert!(wool(u, 0.5, 9).metallic.abs() < f32::EPSILON);
        }
        assert!(shiny > 50, "{shiny}");
        // Clean silver is smoother than tarnished silver.
        assert!(silver(0.1, 0.1, 9).roughness < 0.75);
    }

    #[test]
    fn wax_is_smoother_than_crust_and_lighter() {
        let w = wax(0.3, 0.6, 4);
        let c = crust(0.3, 0.6, 4);
        assert!(w.roughness < c.roughness);
        assert!(w.color[0] > c.color[0]);
        assert!((seam(2.25) - 0.25).abs() < 1e-6);
        assert!((seam(-0.9) - 0.1).abs() < 1e-6);
    }
}
