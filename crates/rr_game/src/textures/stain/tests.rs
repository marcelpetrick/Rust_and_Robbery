// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weathering atlas, and its contact sheets.
#![allow(clippy::many_single_char_names, clippy::cast_possible_wrap)] // Pixel maths: x, y, w, h, k.

use super::*;
use crate::textures::scanned::{Scan, decode};

const EDGE: u32 = 512;

/// The pixels of one cell of an atlas `edge` wide: width, height and
/// RGBA rows.
fn cell_pixels(atlas: &[u8], edge: u32, stain: Stain, v: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let k = edge as f32 / ATLAS_EDGE as f32;
    let [x, y, w, h] = stain.cell(v).map(|c| (c as f32 * k).round() as u32);
    let mut out = Vec::new();
    for py in y..y + h {
        for px in x..x + w {
            let i = ((py * edge + px) * 4) as usize;
            out.push([atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]]);
        }
    }
    (w, h, out)
}

fn luma(p: [u8; 4]) -> f32 {
    (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0
}

#[test]
fn every_cell_lies_inside_the_atlas_and_none_overlap() {
    let mut cells = Vec::new();
    for s in Stain::ALL {
        for v in 0..s.variants() {
            let [x, y, w, h] = s.cell(v);
            assert!(x + w <= ATLAS_EDGE && y + h <= ATLAS_EDGE, "{s:?} {v}");
            cells.push((s, v, [x, y, w, h]));
        }
        // Variants wrap.
        assert_eq!(s.cell(s.variants()), s.cell(0), "{s:?}");
    }
    for (i, a) in cells.iter().enumerate() {
        for b in &cells[i + 1..] {
            let [ax, ay, aw, ah] = a.2;
            let [bx, by, bw, bh] = b.2;
            let apart = ax + aw <= bx || bx + bw <= ax || ay + ah <= by || by + bh <= ay;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
    let (min, max) = Stain::Crack.uv_rect(3);
    assert_eq!(min, Vec2::new(0.0, (896.0 + 96.0) / 1024.0));
    assert_eq!(max, Vec2::new(1.0, 1.0));
}

#[test]
fn every_cell_shows_something_and_keeps_a_clear_border() {
    let atlas = paint(EDGE, &Tones::default());
    assert_eq!(atlas.len(), (EDGE * EDGE * 4) as usize);
    assert_eq!(
        atlas,
        paint(EDGE, &Tones::default()),
        "painted the same each time"
    );
    for s in Stain::ALL {
        let mut cells = Vec::new();
        for v in 0..s.variants() {
            let (w, h, px) = cell_pixels(&atlas, EDGE, s, v);
            assert!(px.iter().any(|p| p[3] > 100), "{s:?} {v} shows");
            for x in 0..w {
                assert_eq!(px[x as usize][3], 0, "{s:?} {v} top");
                assert_eq!(px[((h - 1) * w + x) as usize][3], 0, "{s:?} {v} bottom");
            }
            for y in 0..h {
                assert_eq!(px[(y * w) as usize][3], 0, "{s:?} {v} left");
                assert_eq!(px[(y * w + w - 1) as usize][3], 0, "{s:?} {v} right");
            }
            cells.push(px);
        }
        let n = cells.len();
        cells.dedup();
        assert_eq!(cells.len(), n, "{s:?}: the variants differ");
    }
}

#[test]
fn soft_stains_have_soft_edges() {
    // Share of the visible pixels that are neither clear nor solid: a hard
    // cut-out edge has almost none.
    let atlas = paint(EDGE, &Tones::default());
    for s in [
        Stain::Wash,
        Stain::Damp,
        Stain::Moss,
        Stain::Rain,
        Stain::Corner,
        Stain::Streak,
    ] {
        for v in 0..s.variants() {
            let (_, _, px) = cell_pixels(&atlas, EDGE, s, v);
            let seen = px.iter().filter(|p| p[3] > 4).count();
            let soft = px.iter().filter(|p| (5..=200).contains(&p[3])).count();
            assert!(
                soft as f32 > 0.5 * seen as f32,
                "{s:?} {v}: {soft} of {seen}"
            );
        }
    }
}

#[test]
fn recesses_and_cracks_are_shades_of_the_wall_never_black() {
    let atlas = paint(EDGE, &Tones::default());
    for s in [Stain::Hole, Stain::Crack, Stain::Damp, Stain::Rain] {
        for v in 0..s.variants() {
            let (_, _, px) = cell_pixels(&atlas, EDGE, s, v);
            let darkest = px
                .iter()
                .filter(|p| p[3] > 128)
                .map(|p| luma(*p))
                .fold(1.0, f32::min);
            assert!(darkest >= 0.27, "{s:?} {v}: {darkest}");
        }
    }
}

/// The outline of the fallen patch of a plaster variant: the solid
/// pixels, the edge pixels among them and the mean and spread of their
/// distance from the patch's middle.
fn outline(atlas: &[u8], v: u32) -> (usize, usize, f32, f32) {
    let (w, h, px) = cell_pixels(atlas, EDGE, Stain::Plaster, v);
    let solid = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && x < w as i32
            && y < h as i32
            && px[(y as u32 * w + x as u32) as usize][3] > 250
    };
    let mut inside = Vec::new();
    let mut edge = Vec::new();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if solid(x, y) {
                inside.push(Vec2::new(x as f32, y as f32));
                if !(solid(x - 1, y) && solid(x + 1, y) && solid(x, y - 1) && solid(x, y + 1)) {
                    edge.push(Vec2::new(x as f32, y as f32));
                }
            }
        }
    }
    let c = inside.iter().copied().sum::<Vec2>() / inside.len() as f32;
    let r: Vec<f32> = edge.iter().map(|p| p.distance(c)).collect();
    let mean = r.iter().sum::<f32>() / r.len() as f32;
    let spread = (r.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / r.len() as f32).sqrt();
    (inside.len(), edge.len(), mean, spread / mean)
}

#[test]
fn fallen_plaster_has_an_irregular_outline_and_a_soft_damp_rim() {
    let atlas = paint(EDGE, &Tones::default());
    for v in 0..Stain::Plaster.variants() {
        let (area, edge, _, spread) = outline(&atlas, v);
        // A circle has perimeter^2 / (4 pi area) = 1; a ragged outline more.
        let ragged = (edge * edge) as f32 / (4.0 * std::f32::consts::PI * area as f32);
        assert!(ragged > 1.4, "variant {v}: {ragged}");
        assert!(spread > 0.12, "variant {v}: radius spread {spread}");
        // Big: at least a fifth of the cell is open.
        let (w, h, px) = cell_pixels(&atlas, EDGE, Stain::Plaster, v);
        assert!(area as f32 > 0.2 * (w * h) as f32, "variant {v}: {area}");
        // The damp rim around it: half-clear pixels, darker than plaster.
        let rim: Vec<&[u8; 4]> = px.iter().filter(|p| (20..=150).contains(&p[3])).collect();
        assert!(rim.len() > edge, "variant {v}: {} rim pixels", rim.len());
        let plaster = Tones::default().plaster;
        let p_luma = 0.2126 * plaster[0] + 0.7152 * plaster[1] + 0.0722 * plaster[2];
        assert!(rim.iter().all(|p| luma(**p) < p_luma), "variant {v}");
    }
}

#[test]
fn hole_sizes_follow_the_courses() {
    assert_eq!(hole_size(Vec2::new(0.2, 0.16)), 0);
    assert_eq!(hole_size(Vec2::new(0.32, 0.16)), 1);
    assert_eq!(hole_size(Vec2::new(0.18, 0.08)), 2);
    assert_eq!(hole_size(Vec2::new(0.4, 0.07)), 3);
    for v in 0..8 {
        let m = Stain::Hole.cell_metres(v);
        assert_eq!(m, HOLE_SIZES[(v / 2) as usize] + Vec2::splat(0.05));
    }
}

#[test]
fn the_material_blends_and_never_shines_like_metal() {
    let image = Handle::<Image>::default();
    let m = material(image.clone());
    assert_eq!(m.base_color_texture, Some(image));
    assert_eq!(m.alpha_mode, AlphaMode::Blend);
    assert!(m.metallic.abs() < f32::EPSILON);
    assert!((m.perceptual_roughness - ROUGHNESS).abs() < f32::EPSILON);
    // No sort bias: a bias would sort a piece of stains as if it lay
    // nearer the camera than a flame or a glint in front of its wall.
    assert!(m.depth_bias.abs() < f32::EPSILON);
}

/// Writes RGBA pixels as a PNG.
pub(crate) fn save_png(path: &std::path::Path, w: u32, h: u32, rgba: Vec<u8>) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.try_into_dynamic().unwrap().save(path).unwrap();
}

/// Folder of the contact sheets.
pub(crate) fn sheets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/wear_sheets")
}

/// Box-filters an RGBA image `w` x `h` down by an integer `k`.
pub(crate) fn shrink_by(rgba: &[u8], w: u32, h: u32, k: u32) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = (w / k, h / k);
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let mut s = [0u32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    let i = (((y * k + dy) * w + x * k + dx) * 4) as usize;
                    for c in 0..4 {
                        s[c] += u32::from(rgba[i + c]);
                    }
                }
            }
            out.extend(s.map(|v| (v / (k * k)) as u8));
        }
    }
    (nw, nh, out)
}

/// A wall of `scan` under `tint`, `w` x `h` pixels at `ppm` pixels
/// per metre, with its texture tiled at world scale (V down from y = 0).
pub(crate) fn wall(scan: Scan, tint: Rgb, w: u32, h: u32, ppm: f32) -> Vec<u8> {
    let map = decode(scan.files().color).unwrap();
    let size = scan.world_size();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 / ppm / size).rem_euclid(1.0);
            let v = (y as f32 / ppm / size).rem_euclid(1.0);
            let px = (u * map.size as f32) as u32 % map.size;
            let py = (v * map.size as f32) as u32 % map.size;
            let i = ((py * map.size + px) * 4) as usize;
            for c in 0..3 {
                out.push((f32::from(map.rgba[i + c]) * tint[c]) as u8);
            }
            out.push(255);
        }
    }
    out
}

/// Bilinear sample (straight alpha, sRGB as stored) of an atlas.
pub(crate) fn sample(atlas: &[u8], edge: u32, uv: Vec2) -> [f32; 4] {
    let p = uv * edge as f32 - Vec2::splat(0.5);
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let at = |x: f32, y: f32| {
        let (x, y) = (
            (x as i32).clamp(0, edge as i32 - 1),
            (y as i32).clamp(0, edge as i32 - 1),
        );
        let i = ((y as u32 * edge + x as u32) * 4) as usize;
        [0, 1, 2, 3].map(|c| f32::from(atlas[i + c]) / 255.0)
    };
    let (a, b, c, d) = (
        at(x0, y0),
        at(x0 + 1.0, y0),
        at(x0, y0 + 1.0),
        at(x0 + 1.0, y0 + 1.0),
    );
    [0, 1, 2, 3].map(|k| {
        let top = a[k] + (b[k] - a[k]) * fx;
        let bottom = c[k] + (d[k] - c[k]) * fx;
        top + (bottom - top) * fy
    })
}

/// Lays a quad of the atlas over `img` (`w` wide): its top left corner at
/// pixel `at`, `size` pixels big, coloured by `tone` and `alpha`.
pub(crate) fn stamp(
    img: &mut [u8],
    w: u32,
    atlas: &[u8],
    edge: u32,
    (stain, variant, mirror): (Stain, u32, bool),
    (at, size): (Vec2, Vec2),
    (tone, alpha): (Rgb, f32),
) {
    let (min, max) = stain.uv_rect(variant);
    let h = img.len() as u32 / 4 / w;
    for py in at.y.max(0.0) as u32..((at.y + size.y) as u32).min(h) {
        for px in at.x.max(0.0) as u32..((at.x + size.x) as u32).min(w) {
            let mut t = (Vec2::new(px as f32 + 0.5, py as f32 + 0.5) - at) / size;
            if mirror {
                t.x = 1.0 - t.x;
            }
            let s = sample(atlas, edge, min + (max - min) * t);
            let a = s[3] * alpha;
            let i = ((py * w + px) * 4) as usize;
            for c in 0..3 {
                let base = f32::from(img[i + c]) / 255.0;
                img[i + c] = ((base + (s[c] * tone[c] - base) * a).clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }
}

/// Multiplies an image by a light colour: the night under a torch.
pub(crate) fn lit(img: &[u8], light: Rgb) -> Vec<u8> {
    img.chunks(4)
        .flat_map(|p| {
            [0, 1, 2]
                .map(|c| (f32::from(p[c]) * light[c]) as u8)
                .into_iter()
                .chain([255])
        })
        .collect()
}

/// Torch light at night, as a multiplier of sRGB values.
pub(crate) const TORCH: Rgb = [0.62, 0.43, 0.26];

#[test]
#[ignore = "writes the contact sheets of the atlas to target/wear_sheets"]
fn contact_sheet_of_the_atlas() {
    let tones = Tones::default();
    let atlas = paint(ATLAS_EDGE, &tones);
    // The atlas over a mid grey checker.
    let mut raw = Vec::with_capacity(atlas.len());
    for (i, p) in atlas.chunks(4).enumerate() {
        let (x, y) = (i as u32 % ATLAS_EDGE, i as u32 / ATLAS_EDGE);
        let bg = if (x / 16 + y / 16) % 2 == 0 {
            0.45
        } else {
            0.55
        };
        let a = f32::from(p[3]) / 255.0;
        for &ch in &p[..3] {
            raw.push(((bg + (f32::from(ch) / 255.0 - bg) * a) * 255.0) as u8);
        }
        raw.push(255);
    }
    save_png(&sheets().join("atlas.png"), ATLAS_EDGE, ATLAS_EDGE, raw);
    // Every stain on its wall at world scale: 200 px per metre, then as
    // seen at 10 m and 20 m (about 62 and 31 px per metre at 1600 x 900).
    let ppm = 200.0;
    let (cw, ch) = (480, 480);
    for (name, scan, tint, stains) in [
        (
            "stone",
            Scan::Limestone,
            [1.0; 3],
            vec![
                Stain::Hole,
                Stain::Repair,
                Stain::Damp,
                Stain::Moss,
                Stain::Rain,
                Stain::Corner,
                Stain::Wash,
                Stain::Streak,
                Stain::Crack,
            ],
        ),
        (
            "plaster",
            Scan::Plaster,
            [0.82, 0.8, 0.76],
            vec![Stain::Plaster, Stain::Crack, Stain::Damp, Stain::Rain],
        ),
    ] {
        let tone = if name == "stone" {
            tones.stone
        } else {
            tones.plaster
        };
        let cols = 4u32;
        let tiles: Vec<(Stain, u32)> = stains
            .iter()
            .flat_map(|s| (0..s.variants()).map(move |v| (*s, v)))
            .collect();
        let rows = (tiles.len() as u32).div_ceil(cols);
        let (w, h) = (cw * cols, ch * rows);
        let mut img = wall(scan, tint, w, h, ppm);
        for (i, (s, v)) in tiles.iter().enumerate() {
            let (tx, ty) = ((i as u32 % cols) * cw, (i as u32 / cols) * ch);
            let m = s.cell_metres(*v) * ppm;
            let at = Vec2::new(
                tx as f32 + (cw as f32 - m.x) * 0.5,
                ty as f32 + (ch as f32 - m.y) * 0.5,
            );
            let absolute = matches!(s, Stain::Moss | Stain::Streak | Stain::Plaster);
            let (shade, alpha) = match s {
                Stain::Hole => (1.15, 1.0),
                Stain::Crack => (1.2, 1.0),
                Stain::Repair => (1.12, 0.45),
                Stain::Wash => (0.75, 0.25),
                Stain::Corner => (1.35, 0.35),
                Stain::Damp | Stain::Rain => (1.0, 0.8),
                _ => (1.0, 1.0),
            };
            let c = if absolute {
                [1.0; 3]
            } else {
                tone.map(|t| (t * shade).min(1.0))
            };
            stamp(
                &mut img,
                w,
                &atlas,
                ATLAS_EDGE,
                (*s, *v, false),
                (at, m),
                (c, alpha),
            );
        }
        save_png(
            &sheets().join(format!("{name}_200ppm.png")),
            w,
            h,
            img.clone(),
        );
        let night = lit(&img, TORCH);
        for (k, dist) in [(3, 10), (6, 20)] {
            let (sw, sh, small) = shrink_by(&night, w, h, k);
            save_png(
                &sheets().join(format!("{name}_night_{dist}m.png")),
                sw,
                sh,
                small,
            );
        }
    }
}
