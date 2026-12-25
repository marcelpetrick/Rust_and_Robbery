// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust on old iron and steel (WISH-088).
//!
//! [`rust`] is a pure, tiling, seeded mask of small rust flecks that cluster
//! in a few blooms and gather in the dark pits of the metal under them.
//! [`Wear`] grades how much of a surface it may cover: from none to about a
//! sixth, so even a well-worn helmet shows flecks and blooms, never a brown
//! coat. [`rusted`] paints it over the pixels of a colour map and its
//! metallic-roughness map at start-up.

use super::Scan;
use super::noise::{cellular, fbm, hash2, unit, value_noise};
use super::patterns::TextureKind;
use super::patterns::{Rgb, hex, mix, smoothstep, to_byte};
use super::scanned::{Decoded, shrink};
use bevy::color::Color;
use bevy::math::Vec2;

/// Flecks per tile edge: at most one fleck per cell of this grid.
pub const FLECKS: i32 = 32;

/// Edge length in pixels of a rusted map at full texture quality.
pub const WORN_EDGE: u32 = 256;

/// Largest edge of the blade's rust map: it spans the whole blade, so it
/// gets more pixels than a tiling map.
pub const BLADE_EDGE: u32 = 512;

/// sRGB colour of dark, old rust.
pub const RUST_DARK: u32 = 0x4E_2D_1C;

/// sRGB colour of fresh, orange-brown rust.
pub const RUST_ORANGE: u32 = 0x8C_4B_24;

/// Rust below this amount leaves a pixel as it is: the soft rim of a
/// fleck fades out without a change of a byte or two around it.
pub const TRACE: f32 = 1.0 / 64.0;

/// Roughness of rust: dull, it scatters the light wide.
pub const RUST_ROUGHNESS: f32 = 0.92;

/// How worn a piece of metal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wear {
    /// Kept oiled: no rust beyond the base metal's own specks.
    Clean,
    /// A few flecks.
    Light,
    /// Flecks in small blooms.
    Worn,
    /// Well worn: blooms on every side, still no brown coat.
    Heavy,
}

impl Wear {
    /// Every grade, cleanest first.
    pub const ALL: [Self; 4] = [Self::Clean, Self::Light, Self::Worn, Self::Heavy];

    /// Grades with rust to paint: every grade but [`Self::Clean`].
    pub const RUSTY: [Self; 3] = [Self::Light, Self::Worn, Self::Heavy];

    /// Share of the fleck cells that hold a fleck on bare metal outside a
    /// bloom (see [`rust`]).
    pub fn density(self) -> f32 {
        match self {
            Self::Clean => 0.0,
            Self::Light => 0.18,
            Self::Worn => 0.45,
            Self::Heavy => 0.85,
        }
    }

    /// One grade of `table`, picked by `bits`.
    pub fn pick(bits: u32, table: &[Self]) -> Self {
        table[bits as usize % table.len()]
    }

    /// The grade of a guard known by name: from a hash of the name's
    /// UTF-8 bytes, so it is the same on every run and every computer.
    /// Two in eight are clean, three light, two worn and one well worn.
    pub fn for_name(name: &str) -> Self {
        Self::pick(fnv1a(name.as_bytes()), &NAME_GRADES)
    }
}

/// The grades a name can give, two in eight clean, three light, two worn
/// and one well worn (see [`Wear::for_name`]).
pub const NAME_GRADES: [Wear; 8] = [
    Wear::Clean,
    Wear::Clean,
    Wear::Light,
    Wear::Light,
    Wear::Light,
    Wear::Worn,
    Wear::Worn,
    Wear::Heavy,
];

/// 32-bit FNV-1a hash of `bytes`.
pub fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// Rust amount in `0..=1` at `(u, v)` of a tile for a grade; `pit` in
/// `0..=1` is how much darker than average the metal is there.
///
/// Flecks sit on a grid of [`FLECKS`] cells per tile edge, at most one per
/// cell; a cell holds a fleck when its hash falls below the grade's
/// density, raised inside the blooms of a coarse noise and in pits. Fine
/// specks fill the blooms. Every noise repeats with the tile, so the mask
/// tiles too.
pub fn rust(u: f32, v: f32, wear: Wear, seed: u32, pit: f32) -> f32 {
    let density = wear.density();
    if density <= 0.0 {
        return 0.0;
    }
    let bloom = fbm(u * 4.0, v * 4.0, 4, 3, seed ^ 0xB100);
    let cluster = smoothstep(0.35, 0.75, bloom);
    let local = density * (0.35 + 1.6 * cluster) * (1.0 + 1.5 * pit.clamp(0.0, 1.0));
    let f = FLECKS as f32;
    let cell = cellular(u * f, v * f, FLECKS, 0.9, seed);
    let fleck = if unit(cell.id) < local {
        let radius = 0.22 + 0.2 * unit(cell.id.rotate_left(11));
        let ragged = value_noise(u * 96.0, v * 96.0, 96, seed ^ 0x5EC) - 0.5;
        1.0 - smoothstep(radius * 0.55, radius, cell.f1 + ragged * 0.12)
    } else {
        0.0
    };
    let speck_noise = value_noise(u * 160.0, v * 160.0, 160, seed ^ 0x57EC);
    let speck = smoothstep(0.93, 0.97, speck_noise) * cluster * (density * 6.0).min(1.0);
    fleck.max(speck)
}

/// The window of mesh texture coordinates the sword's blade uses: across
/// its twelve facets (0.012 each) and along it, from just below the guard
/// to the point (see [`crate::viewmodel::shapes::blade`]). The blade's
/// material maps this window onto the whole blade map.
pub const BLADE_UV: (Vec2, Vec2) = (Vec2::new(0.0, 0.065), Vec2::new(0.144, 0.815));

/// Metres of steel the blade map spans: once round the blade (both faces
/// and both edges) and along it.
const BLADE_SPAN: Vec2 = Vec2::new(0.1, 0.75);

/// The layout of a rust mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// The tiling flecks of [`rust`], for iron and mail.
    Flecks,
    /// The blade map of [`blade_rust`].
    Blade,
}

/// Rust on the blade map at (`s` round the blade, `t` from the guard
/// to the point), both in `0..1`: fine freckles of many sizes, a few
/// blooms with a brown halo, and thin staining along the edges and in the
/// fullers near the guard, where the scabbard's damp lingers.
#[allow(clippy::many_single_char_names)] // Texel maths reads best as s, t, p, h, d.
pub fn blade_rust(s: f32, t: f32, seed: u32) -> f32 {
    let p = Vec2::new(s, t) * BLADE_SPAN;
    // Freckles: a dot in some cells of a 7 mm grid, most tiny, a few big.
    let cell = cellular(p.x / 0.007, p.y / 0.007, 4096, 0.9, seed ^ 0xF4EC);
    let freckle = if unit(cell.id) < 0.11 {
        let r = 0.08 + 0.42 * unit(cell.id.rotate_left(7)).powi(3);
        1.0 - smoothstep(r * 0.55, r, cell.f1)
    } else {
        0.0
    };
    // Blooms: a few spots of rust, each in a brown halo.
    let mut bloom: f32 = 0.0;
    for k in 0..3 {
        let h = hash2(k, 7, seed ^ 0xB10B);
        let centre = Vec2::new(unit(h), 0.15 + 0.75 * unit(h.rotate_left(13))) * BLADE_SPAN;
        let radius = 0.003 + 0.004 * unit(h.rotate_left(23));
        let ragged = fbm(p.x * 400.0, p.y * 400.0, 4096, 3, seed ^ h) - 0.5;
        let d = (p - centre).length() / radius + ragged * 0.9;
        let core = 1.0 - smoothstep(0.7, 1.0, d);
        let halo = 0.24 * (1.0 - smoothstep(1.0, 2.4, d));
        bloom = bloom.max(core.max(halo));
    }
    // Staining near the guard, thin along the edges and in the fullers.
    let facet = ((s * 12.0) as i32).clamp(0, 11);
    let streak = fbm(p.x * 600.0, p.y * 25.0, 4096, 3, seed ^ 0x57A1);
    let near = 1.0 - smoothstep(0.02, 0.32, t);
    let stain = match facet {
        0 | 5 | 6 | 11 => 0.5 * near * smoothstep(0.5, 0.75, streak),
        2 | 3 | 8 | 9 => 0.45 * near * smoothstep(0.42, 0.68, streak),
        _ => 0.0,
    };
    freckle.max(bloom).max(stain)
}

/// A metal that rusts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Metal {
    /// Wrought iron: fittings, helmets, plates, arrow heads.
    Iron,
    /// Riveted mail.
    Mail,
    /// The steel of a blade.
    Steel,
}

impl Metal {
    /// Every metal.
    pub const ALL: [Self; 3] = [Self::Iron, Self::Mail, Self::Steel];

    /// The surface this metal is drawn with when its scan is loaded (if
    /// it has one), and the painted surface otherwise.
    pub fn sources(self) -> (Option<Scan>, TextureKind) {
        match self {
            Self::Iron => (Some(Scan::Iron), TextureKind::Iron),
            Self::Mail => (Some(Scan::Chainmail), TextureKind::Iron),
            Self::Steel => (None, TextureKind::Silver),
        }
    }
}

/// The maps a rusted surface was painted over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// A painted surface.
    Painted(TextureKind),
    /// A photo-scanned surface.
    Scanned(Scan),
}

/// sRGB colour of the rust at `(u, v)`: dark brown going to an orange
/// brown, mottled.
pub fn rust_color(u: f32, v: f32, seed: u32) -> Rgb {
    let mottle = fbm(u * 24.0, v * 24.0, 24, 3, seed ^ 0xC010);
    mix(
        hex(RUST_DARK),
        hex(RUST_ORANGE),
        smoothstep(0.3, 0.75, mottle),
    )
}

/// The colour and metallic-roughness maps of one rusted surface, both
/// `size` pixels square, RGBA8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustedMaps {
    /// Edge length in pixels.
    pub size: u32,
    /// sRGB colour.
    pub albedo: Vec<u8>,
    /// Occlusion (R), roughness (G) and metalness (B), linear.
    pub orm: Vec<u8>,
}

/// Paints rust of `wear` over a colour map and its metallic-roughness map.
/// Both maps are first shrunk to at most `edge` pixels and to the same
/// size. `tint` is the sRGB colour the material multiplies the map with,
/// so the rust shows its own colour under any tint. Where rust lies the
/// colour turns to rust, the roughness rises to [`RUST_ROUGHNESS`] and the
/// metalness drops to zero; occlusion stays.
pub fn rusted(
    albedo: Decoded,
    orm: Decoded,
    wear: Wear,
    seed: u32,
    tint: Rgb,
    edge: u32,
) -> RustedMaps {
    rusted_with(albedo, orm, (wear, Pattern::Flecks), seed, tint, edge)
}

/// [`rusted`] with the rust laid out by `pattern`; the blade's rust
/// grows with its grade's density. The blade's map is painted at `edge`
/// itself, over its base enlarged when that is smaller, so its freckles
/// keep their size whatever the base; the tiling flecks keep to the
/// smaller of the two maps.
pub fn rusted_with(
    albedo: Decoded,
    orm: Decoded,
    (wear, pattern): (Wear, Pattern),
    seed: u32,
    tint: Rgb,
    edge: u32,
) -> RustedMaps {
    let size = match pattern {
        Pattern::Blade => edge,
        Pattern::Flecks => edge.min(albedo.size).min(orm.size),
    }
    .max(1);
    let mut albedo = fitted(albedo, size).rgba;
    let mut orm = fitted(orm, size).rgba;
    let mean = mean_luma(&albedo).max(1e-3);
    let n = size as usize;
    for (i, (c, o)) in albedo
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(orm.as_chunks_mut::<4>().0)
        .enumerate()
    {
        let u = ((i % n) as f32 + 0.5) / size as f32;
        let v = ((i / n) as f32 + 0.5) / size as f32;
        let pit = ((mean - luma(*c)) / mean * 2.0).clamp(0.0, 1.0);
        let amount = match pattern {
            Pattern::Flecks => rust(u, v, wear, seed, pit),
            Pattern::Blade => {
                blade_rust(u, v, seed) * (wear.density() / Wear::Light.density()).min(2.0)
            }
        };
        if amount < TRACE {
            continue;
        }
        let target = untinted(rust_color(u, v, seed), tint);
        for k in 0..3 {
            c[k] =
                to_byte(f32::from(c[k]) / 255.0 + (target[k] - f32::from(c[k]) / 255.0) * amount);
        }
        let rough = f32::from(o[1]) / 255.0;
        o[1] = to_byte(rough + (RUST_ROUGHNESS - rough) * amount);
        o[2] = to_byte(f32::from(o[2]) / 255.0 * (1.0 - amount));
    }
    RustedMaps { size, albedo, orm }
}

/// `map` at twice its edge: each new pixel takes three quarters of the
/// old pixel it lies in and one quarter of the next one across and down,
/// wrapping round the tile.
fn doubled(map: &Decoded) -> Decoded {
    let n = map.size as usize;
    // The two old pixels a new one lies between, and the first one's share.
    let pair = |i: usize| {
        if i % 2 == 0 {
            ((i / 2 + n - 1) % n, i / 2, 0.25)
        } else {
            (i / 2, (i / 2 + 1) % n, 0.75)
        }
    };
    let mut rgba = Vec::with_capacity(n * n * 16);
    for y in 0..2 * n {
        let (y0, y1, fy) = pair(y);
        for x in 0..2 * n {
            let (x0, x1, fx) = pair(x);
            for k in 0..4 {
                let at = |px: usize, py: usize| f32::from(map.rgba[(py * n + px) * 4 + k]);
                let top = at(x0, y0) * fx + at(x1, y0) * (1.0 - fx);
                let bottom = at(x0, y1) * fx + at(x1, y1) * (1.0 - fx);
                rgba.push((top * fy + bottom * (1.0 - fy)).round() as u8);
            }
        }
    }
    Decoded {
        size: map.size * 2,
        rgba,
    }
}

/// `map` enlarged (see [`doubled`]) or shrunk to `size` pixels.
fn fitted(mut map: Decoded, size: u32) -> Decoded {
    while map.size < size {
        map = doubled(&map);
    }
    shrink(map, size)
}

/// Luma (`0..=1`) of one sRGB pixel.
fn luma(px: [u8; 4]) -> f32 {
    (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2])) / 255.0
}

/// Average luma of RGBA8 pixels; zero for none.
fn mean_luma(rgba: &[u8]) -> f32 {
    let pixels = rgba.as_chunks::<4>().0;
    pixels.iter().map(|p| luma(*p)).sum::<f32>() / pixels.len().max(1) as f32
}

/// The sRGB colour a map needs so that, multiplied with the sRGB `tint` in
/// linear light, it shows `want`; each channel at most one.
fn untinted(want: Rgb, tint: Rgb) -> Rgb {
    let lin = |c: f32| Color::srgb(c, c, c).to_linear().red;
    let srgb = |c: f32| Color::linear_rgb(c, c, c).to_srgba().red;
    [0, 1, 2].map(|k| srgb((lin(want[k]) / lin(tint[k]).max(1e-3)).min(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of a 128 x 128 grid where the rust is at least one half.
    fn coverage(wear: Wear, pit: f32) -> f32 {
        let n = 128;
        let mut hit = 0;
        for i in 0..n * n {
            let u = ((i % n) as f32 + 0.5) / n as f32;
            let v = ((i / n) as f32 + 0.5) / n as f32;
            if rust(u, v, wear, 0x0005_EED5, pit) >= 0.5 {
                hit += 1;
            }
        }
        hit as f32 / (n * n) as f32
    }

    #[test]
    fn a_clean_grade_has_no_rust_even_in_deep_pits() {
        for (u, v) in [(0.1, 0.2), (0.5, 0.5), (0.93, 0.07)] {
            assert!(rust(u, v, Wear::Clean, 3, 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn each_grade_covers_its_share_and_none_is_a_coat() {
        assert!(coverage(Wear::Clean, 1.0) < f32::EPSILON);
        let light = coverage(Wear::Light, 0.0);
        let worn = coverage(Wear::Worn, 0.0);
        let heavy = coverage(Wear::Heavy, 0.0);
        assert!((0.01..=0.05).contains(&light), "light {light}");
        assert!((0.04..=0.11).contains(&worn), "worn {worn}");
        assert!((0.09..=0.2).contains(&heavy), "heavy {heavy}");
        assert!(light < worn && worn < heavy);
    }

    #[test]
    fn rust_gathers_in_pits_and_stays_in_range() {
        for wear in Wear::RUSTY {
            let (bare, pitted) = (coverage(wear, 0.0), coverage(wear, 1.0));
            assert!(
                pitted > bare + 0.03,
                "{wear:?}: {bare} bare, {pitted} in pits"
            );
            assert!(pitted < 0.25, "{wear:?}: {pitted} in pits");
        }
        for i in 0..500 {
            let (u, v) = (i as f32 * 0.0137 % 1.0, i as f32 * 0.0291 % 1.0);
            let r = rust(u, v, Wear::Heavy, 7, 0.5);
            assert!((0.0..=1.0).contains(&r), "{r}");
        }
    }

    #[test]
    fn the_mask_tiles_and_follows_its_seed() {
        let mut differs = false;
        for i in 0..400 {
            let (u, v) = (i as f32 * 0.0173 % 1.0, i as f32 * 0.0311 % 1.0);
            let a = rust(u, v, Wear::Heavy, 3, 0.2);
            assert!((a - rust(u + 1.0, v - 1.0, Wear::Heavy, 3, 0.2)).abs() < 1e-4);
            assert_eq!(a, rust(u, v, Wear::Heavy, 3, 0.2), "same seed, same rust");
            differs |= (a - rust(u, v, Wear::Heavy, 4, 0.2)).abs() > 0.5;
        }
        assert!(differs, "another seed moves the flecks");
    }

    #[test]
    fn rust_colours_lie_between_dark_and_orange_brown() {
        let (dark, orange) = (hex(RUST_DARK), hex(RUST_ORANGE));
        for i in 0..100 {
            let c = rust_color(i as f32 * 0.031 % 1.0, i as f32 * 0.017 % 1.0, 9);
            for k in 0..3 {
                assert!(c[k] >= dark[k] - 1e-6 && c[k] <= orange[k] + 1e-6, "{c:?}");
            }
            assert!(c[0] > c[1] && c[1] > c[2], "brown: {c:?}");
        }
    }

    #[test]
    fn grades_are_picked_from_their_table_by_the_bits() {
        let table = [Wear::Light, Wear::Heavy];
        assert_eq!(Wear::pick(0, &table), Wear::Light);
        assert_eq!(Wear::pick(1, &table), Wear::Heavy);
        assert_eq!(Wear::pick(7, &table), Wear::Heavy);
        assert_eq!(Wear::pick(8, &[Wear::Worn]), Wear::Worn);
    }

    #[test]
    fn a_name_always_gives_the_same_grade_and_names_give_all_grades() {
        assert_eq!(Wear::for_name("Bruno"), Wear::for_name("Bruno"));
        let names: Vec<String> = (0..64).map(|i| format!("Guard {i}")).collect();
        let grades: Vec<Wear> = names.iter().map(|n| Wear::for_name(n)).collect();
        for wear in Wear::ALL {
            let n = grades.iter().filter(|g| **g == wear).count();
            assert!((3..=34).contains(&n), "{wear:?}: {n} of 64");
        }
        // Pinned, so the grade of a guard never changes between versions:
        // FNV-1a of the UTF-8 bytes, modulo the eight table slots.
        assert_eq!(fnv1a(b""), 0x811C_9DC5);
        assert_eq!(fnv1a(b"a"), 0xE40C_292C);
        assert_eq!(
            Wear::for_name("Jürgen"),
            Wear::pick(fnv1a("Jürgen".as_bytes()), &NAME_GRADES)
        );
    }

    fn flat_maps(size: u32, rgba: [u8; 4], orm: [u8; 4]) -> (Decoded, Decoded) {
        let n = (size * size) as usize;
        (
            Decoded {
                size,
                rgba: rgba.repeat(n),
            },
            Decoded {
                size,
                rgba: orm.repeat(n),
            },
        )
    }

    #[test]
    fn rusted_maps_turn_dull_and_brown_only_where_rust_lies() {
        let (albedo, orm) = flat_maps(64, [128, 128, 130, 255], [200, 100, 220, 255]);
        let maps = rusted(albedo, orm, Wear::Heavy, 5, [1.0; 3], 32);
        assert_eq!(maps.size, 32);
        assert_eq!(maps.albedo.len(), 32 * 32 * 4);
        assert_eq!(maps.orm.len(), 32 * 32 * 4);
        let (mut rusty, mut bare) = (0, 0);
        for (c, o) in maps
            .albedo
            .as_chunks::<4>()
            .0
            .iter()
            .zip(maps.orm.as_chunks::<4>().0)
        {
            assert_eq!(o[0], 200, "occlusion stays");
            assert_eq!(c[3], 255);
            if o[2] < 110 {
                rusty += 1;
                assert!(c[0] > c[2] + 20, "brown {c:?}");
                // Over half rust: at least half way from 100 to 235.
                assert!(o[1] > 167, "dull {o:?}");
            } else if *c == [128, 128, 130, 255] {
                bare += 1;
                assert_eq!(*o, [200, 100, 220, 255], "untouched");
            }
        }
        assert!(rusty > 20 && bare > 600, "{rusty} rusty, {bare} bare");
        // A clean grade changes nothing but the size.
        let (albedo, orm) = flat_maps(8, [10, 20, 30, 255], [1, 2, 3, 255]);
        let clean = rusted(albedo, orm, Wear::Clean, 5, [1.0; 3], 4);
        assert_eq!(clean.albedo, [10, 20, 30, 255].repeat(16));
        assert_eq!(clean.orm, [1, 2, 3, 255].repeat(16));
    }

    #[test]
    fn the_blade_map_is_painted_at_its_own_size_over_a_smaller_base() {
        let steel = [180, 180, 185, 255];
        let (albedo, orm) = flat_maps(256, steel, [255, 60, 255, 255]);
        let blade = |edge: u32| {
            rusted_with(
                albedo.clone(),
                orm.clone(),
                (Wear::Light, Pattern::Blade),
                5,
                [1.0; 3],
                edge,
            )
        };
        let maps = blade(BLADE_EDGE);
        assert_eq!(maps.size, BLADE_EDGE);
        assert_eq!(maps.albedo.len(), (BLADE_EDGE * BLADE_EDGE * 4) as usize);
        assert_eq!(maps.orm.len(), (BLADE_EDGE * BLADE_EDGE * 4) as usize);
        // The enlarged base is the base: bare steel keeps its colour.
        let bare = maps
            .albedo
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| **c == steel)
            .count();
        assert!(bare * 10 > (BLADE_EDGE * BLADE_EDGE * 8) as usize, "{bare}");
        // Never past the texture setting; the tiling flecks keep to the
        // smaller map.
        assert_eq!(blade(16).size, 16);
        let flecks = rusted_with(
            albedo,
            orm,
            (Wear::Light, Pattern::Flecks),
            5,
            [1.0; 3],
            512,
        );
        assert_eq!(flecks.size, 256);
    }

    #[test]
    fn a_doubled_map_blends_its_neighbours_and_wraps_round_the_tile() {
        // Two columns, black and 200 red: each new pixel takes three
        // quarters of its own old pixel and one quarter of the next one.
        let px = |r: u8| [r, 0, 0, 255];
        let map = Decoded {
            size: 2,
            rgba: [px(0), px(200), px(0), px(200)].concat(),
        };
        let big = doubled(&map);
        assert_eq!(big.size, 4);
        let reds: Vec<u8> = big.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        assert_eq!(reds, [50, 50, 150, 150].repeat(4));
        assert!(big.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        assert_eq!(fitted(map.clone(), 8).size, 8);
        assert_eq!(fitted(map, 1).size, 1);
    }

    #[test]
    fn rust_keeps_its_colour_under_the_tint_and_maps_of_two_sizes_meet() {
        let (albedo, _) = flat_maps(32, [128, 128, 128, 255], [0; 4]);
        let orm = Decoded {
            size: 16,
            rgba: [255, 120, 153, 255].repeat(256),
        };
        let dim = rusted(albedo.clone(), orm.clone(), Wear::Heavy, 5, [0.67; 3], 256);
        let full = rusted(albedo, orm, Wear::Heavy, 5, [1.0; 3], 256);
        assert_eq!(dim.size, 16, "the smaller map decides");
        // The darkening tint is undone on the rust: its pixels are brighter.
        let red = |m: &RustedMaps| {
            m.albedo
                .as_chunks::<4>()
                .0
                .iter()
                .zip(m.orm.as_chunks::<4>().0)
                .filter(|(_, o)| o[2] < 60)
                .map(|(c, _)| u32::from(c[0]))
                .sum::<u32>()
        };
        assert!(red(&dim) > red(&full), "{} vs {}", red(&dim), red(&full));
    }
}
