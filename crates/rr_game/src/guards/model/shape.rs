// SPDX-License-Identifier: GPL-3.0-or-later
//! Mesh helpers for bodies: elliptical lofts, wrapped and sculpted
//! surfaces, shells and outfits.
//!
//! A [`loft`] sweeps upright ellipses ([`Ring`]s) like a lathe profile, so
//! a torso can be wider than deep and a belly can push forward. An
//! [`Outfit`] is a [`crate::models::Model`] keyed by [`Paint`] instead of
//! by palette material, because guards wear dyed cloth.

use super::paint::Paint;
use crate::level::mesh::MeshData;
use crate::models::geom;
use bevy::math::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

#[cfg(test)]
thread_local! {
    /// Every mesh given to [`Outfit::add`] on this thread, before it is
    /// merged, while a test records them.
    pub(crate) static ADDED: std::cell::RefCell<Option<Vec<(Paint, MeshData)>>> =
        const { std::cell::RefCell::new(None) };
}

/// One upright elliptical cross-section of a loft.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ring {
    /// Height of the ring.
    pub y: f32,
    /// Half width (along X).
    pub x: f32,
    /// Half depth (along Z).
    pub z: f32,
    /// Shift of the centre along Z (negative is forward).
    pub dz: f32,
}

impl Ring {
    /// A ring from `[y, x, z, dz]`, all multiplied by `s`.
    pub fn at(values: [f32; 4], s: f32) -> Self {
        let [y, x, z, dz] = values.map(|v| v * s);
        Self { y, x, z, dz }
    }

    /// The ring with both radii grown by `by` (closing rings stay closed).
    #[must_use]
    pub fn grown(self, by: f32) -> Self {
        let grow = |r: f32| if r > 0.0 { r + by } else { 0.0 };
        Self {
            x: grow(self.x),
            z: grow(self.z),
            ..self
        }
    }
}

/// How a texture lies round a part: one repeat every `size` metres, and a
/// whole number of `step` repeats round it (see [`repeats_round`]). A bare
/// size gives whole repeats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Metres of surface per texture repeat.
    pub size: f32,
    /// The repeats round a part are a whole number of this many.
    pub step: f32,
}

impl From<f32> for Tile {
    fn from(size: f32) -> Self {
        Self { size, step: 1.0 }
    }
}

/// Texture repeats round a part `girth` metres round: the girth over the
/// tile's size, rounded to a whole number of its steps and at least one
/// step. The painted textures meet themselves only after a whole repeat,
/// so they take whole steps. The scans of leather, quilting, wool, linen
/// and iron repeat a whole number of times in half a tile, so their paints
/// take half steps (see `Paint::tile`): their seam still meets, and a thin
/// limb keeps the cloth near its real scale (whole repeats squeezed a
/// 0.3 m sleeve to a third).
pub fn repeats_round(girth: f32, tile: Tile) -> f32 {
    ((girth / tile.size / tile.step).round() * tile.step).max(tile.step)
}

/// Rings from a table of `[y, x, z, dz]` values for a 1.8 m body, scaled
/// by `s` and grown by `grow`.
pub fn rings(table: &[[f32; 4]], s: f32, grow: f32) -> Vec<Ring> {
    table.iter().map(|v| Ring::at(*v, s).grown(grow)).collect()
}

/// Sweeps `rings` in order, like a lathe profile: surfaces facing out run
/// upwards, and a ring with zero radii closes the end. `U` wraps a whole
/// number of texture repeats around, `V` follows the length; both in units
/// of `tile` metres. Normals are smooth.
pub fn loft(rings: &[Ring], segments: u32, tile: impl Into<Tile>) -> MeshData {
    let tile = tile.into();
    let segments = segments.max(3);
    let widest = rings.iter().map(|r| PI * (r.x + r.z)).fold(0.0, f32::max);
    let repeats = repeats_round(widest, tile);
    let mut data = MeshData::default();
    let mut along = 0.0;
    for (i, r) in rings.iter().enumerate() {
        if let Some(prev) = i.checked_sub(1).map(|k| rings[k]) {
            let dr = (r.x + r.z - prev.x - prev.z) * 0.5;
            along += dr.hypot(r.y - prev.y);
        }
        for j in 0..=segments {
            let u = j as f32 / segments as f32;
            let (sin, cos) = (u * TAU).sin_cos();
            data.positions.push([r.x * cos, r.y, r.dz + r.z * sin]);
            data.uvs.push([u * repeats, along / tile.size]);
        }
    }
    let ring = segments + 1;
    for i in 0..rings.len().saturating_sub(1) as u32 {
        for j in 0..segments {
            let a = i * ring + j;
            let b = a + 1;
            let c = a + ring;
            let d = c + 1;
            data.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    data.normals = vec![[0.0, 1.0, 0.0]; data.positions.len()];
    geom::smooth_normals(&mut data);
    geom::compute_tangents(&mut data);
    data
}

/// A closed band (belt, collar, cuff) between `low` and `high` with the
/// given half width, half depth and centre shift; edges are bevelled by
/// `bevel`.
pub fn band(
    low: f32,
    high: f32,
    half: [f32; 2],
    dz: f32,
    bevel: f32,
    tile: impl Into<Tile>,
) -> MeshData {
    let [x, z] = half;
    let ring = |y, inset: f32| Ring {
        y,
        x: x - inset,
        z: z - inset,
        dz,
    };
    let closed = |y| Ring {
        y,
        x: 0.0,
        z: 0.0,
        dz,
    };
    loft(
        &[
            closed(low),
            ring(low, bevel),
            ring(low + bevel, 0.0),
            ring(high - bevel, 0.0),
            ring(high, bevel),
            closed(high),
        ],
        16,
        tile,
    )
}

/// A hanging shell (skirt, cape, aventail) through `rings` from the top
/// down to the hem, `thick` metres thick, closed so its inside never
/// shows a hole. The hem is rounded: its lowest edge lies halfway through
/// the thickness. Fewer than two rings give nothing.
pub fn drape(rings: &[Ring], thick: f32, segments: u32, tile: impl Into<Tile>) -> MeshData {
    let (Some(&top), Some(&hem)) = (rings.first(), rings.last()) else {
        return MeshData::default();
    };
    if rings.len() < 2 {
        return MeshData::default();
    }
    let inner = |r: Ring| r.grown(-thick);
    let closed = |r: Ring| Ring {
        x: 0.0,
        z: 0.0,
        ..r
    };
    let middle = &rings[1..rings.len() - 1];
    let mut all = vec![closed(inner(top)), inner(top)];
    all.extend(middle.iter().map(|&r| inner(r)));
    all.extend([
        Ring {
            y: hem.y + thick,
            ..inner(hem)
        },
        Ring {
            y: hem.y,
            ..hem.grown(-thick * 0.5)
        },
        Ring {
            y: hem.y + thick * 0.5,
            ..hem
        },
    ]);
    all.extend(middle.iter().rev().copied());
    all.extend([
        top,
        closed(Ring {
            y: top.y + thick,
            ..top
        }),
    ]);
    loft(&all, segments, tile)
}

/// A hanging shell from `top` down to `hem` (see [`drape`]).
pub fn shell(top: Ring, hem: Ring, thick: f32, tile: impl Into<Tile>) -> MeshData {
    drape(&[top, hem], thick, 24, tile)
}

/// Keeps every vertex height within `range(position)` (low, high) and
/// rebuilds the normals. Cuts a face opening into a helmet or lowers the
/// front of a mail curtain under the chin.
pub fn clamp_height(data: &mut MeshData, range: impl Fn(Vec3) -> (f32, f32)) {
    for p in &mut data.positions {
        let (low, high) = range(Vec3::from_array(*p));
        p[1] = p[1].clamp(low, high);
    }
    geom::smooth_normals(data);
    geom::compute_tangents(data);
}

/// Removes every triangle whose centre makes `gone` true (unused vertices
/// stay). Opens a face in a hood.
pub fn cut_away(data: &mut MeshData, gone: impl Fn(Vec3) -> bool) {
    let positions = &data.positions;
    let kept: Vec<u32> = data
        .indices
        .chunks(3)
        .filter(|tri| {
            let centre: Vec3 = tri
                .iter()
                .map(|&i| Vec3::from_array(positions[i as usize]))
                .sum::<Vec3>()
                / 3.0;
            !gone(centre)
        })
        .flatten()
        .copied()
        .collect();
    data.indices = kept;
}

/// Removes every triangle whose corners all make `gone` true (unused
/// vertices stay): drops what lies wholly under the skin and keeps the
/// triangles that cross its edge, so the edge stays smooth.
pub fn trim(data: &mut MeshData, gone: impl Fn(Vec3) -> bool) {
    let gone: Vec<bool> = data
        .positions
        .iter()
        .map(|p| gone(Vec3::from_array(*p)))
        .collect();
    let kept: Vec<u32> = data
        .indices
        .chunks(3)
        .filter(|tri| !tri.iter().all(|&i| gone[i as usize]))
        .flatten()
        .copied()
        .collect();
    data.indices = kept;
}

/// How far towards the front (-Z) a point lies around a vertical axis
/// through `centre`: 1 straight ahead, 0 at the sides and behind.
pub fn frontness(p: Vec3, centre: Vec3) -> f32 {
    let d = (p - centre).with_y(0.0);
    let len = d.length();
    if len < 1e-6 {
        0.0
    } else {
        (-d.z / len).max(0.0)
    }
}

/// The mesh moved by `m`.
pub fn placed(data: &MeshData, m: Mat4) -> MeshData {
    geom::transformed(data, m)
}

/// An ellipsoid with these radii centred on `centre`.
pub fn blob(radii: Vec3, centre: Vec3) -> MeshData {
    pebble(radii, centre, 8, 12)
}

/// An ellipsoid of `rings` by `segments` centred on `centre`, for
/// small parts that need few triangles.
pub fn pebble(radii: Vec3, centre: Vec3, rings: u32, segments: u32) -> MeshData {
    placed(
        &geom::ellipsoid(radii, rings, segments),
        Mat4::from_translation(centre),
    )
}

/// A rounded box with these half extents centred on `centre`.
pub fn block(half: Vec3, radius: f32, centre: Vec3, tile: f32) -> MeshData {
    placed(
        &geom::rounded_box(half, radius, 2, tile),
        Mat4::from_translation(centre),
    )
}

/// A finished body part: one mesh per paint.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outfit {
    /// Mesh of each paint, in the order first used.
    pub pieces: Vec<(Paint, MeshData)>,
}

impl Outfit {
    /// Adds a mesh, merging it into the piece of the same paint.
    pub fn add(&mut self, paint: Paint, mesh: &MeshData) {
        #[cfg(test)]
        ADDED.with_borrow_mut(|parts| {
            if let Some(parts) = parts {
                parts.push((paint, mesh.clone()));
            }
        });
        self.merge(paint, mesh);
    }

    /// Merges a mesh into the piece of the same paint.
    fn merge(&mut self, paint: Paint, mesh: &MeshData) {
        match self.pieces.iter_mut().find(|(p, _)| *p == paint) {
            Some((_, data)) => geom::append(data, mesh),
            None => self.pieces.push((paint, mesh.clone())),
        }
    }

    /// Adds a mesh whose texture coordinates span `0..=1` whatever its
    /// size (an ellipsoid or a thin tube), rescaled to the paint's texture
    /// size first (see [`geom::fit_uvs`]), so a scan shows at its real
    /// scale on small fittings. Round the part, U is then stretched to a
    /// whole number of the paint's seam repeats (see [`Paint::seam`] and
    /// [`geom::whole_repeats`]), so the texture meets itself.
    pub fn add_fitted(&mut self, paint: Paint, mesh: &MeshData) {
        let mut fitted = mesh.clone();
        geom::fit_uvs(&mut fitted, paint.tile().size);
        geom::whole_repeats(&mut fitted, 0, paint.seam());
        self.add(paint, &fitted);
    }

    /// Adds every piece of `other`.
    pub fn extend(&mut self, other: &Self) {
        for (paint, mesh) in &other.pieces {
            self.merge(*paint, mesh);
        }
    }

    /// The outfit moved by an affine transform.
    #[must_use]
    pub fn moved(&self, m: Mat4) -> Self {
        Self {
            pieces: self
                .pieces
                .iter()
                .map(|(paint, data)| (*paint, geom::transformed(data, m)))
                .collect(),
        }
    }

    /// Smallest and largest corner of all vertices (zero when empty).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut points = self
            .pieces
            .iter()
            .flat_map(|(_, d)| d.positions.iter().map(|p| Vec3::from_array(*p)))
            .peekable();
        if points.peek().is_none() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        points.fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }

    /// True when some piece uses `paint`.
    pub fn uses(&self, paint: Paint) -> bool {
        self.pieces.iter().any(|(p, _)| *p == paint)
    }

    /// Number of triangles over all pieces.
    pub fn triangles(&self) -> usize {
        self.pieces.iter().map(|(_, d)| d.indices.len() / 3).sum()
    }
}

/// Smooth step from 0 at `a` to 1 at `b` (clamped outside).
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Spreads angles around a ring so more of them face the front (-Z):
/// `k` from 0 (even) towards 1 (dense at the front, sparse behind).
pub fn front_dense(angle: f32, k: f32) -> f32 {
    angle - k * angle.cos()
}

/// A soft push: points near `centre` move by `offset`, fading with the
/// distance measured in `radii` like a Gaussian. A `pair` also pushes
/// the mirror image on the other side (X negated).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bump {
    /// Middle of the bump.
    pub centre: Vec3,
    /// Reach along each axis.
    pub radii: Vec3,
    /// How far the middle moves.
    pub offset: Vec3,
    /// Also mirrored to the other side.
    pub pair: bool,
}

impl Bump {
    /// A bump from plain arrays.
    pub const fn new(centre: [f32; 3], radii: [f32; 3], offset: [f32; 3], pair: bool) -> Self {
        Self {
            centre: Vec3::new(centre[0], centre[1], centre[2]),
            radii: Vec3::new(radii[0], radii[1], radii[2]),
            offset: Vec3::new(offset[0], offset[1], offset[2]),
            pair,
        }
    }

    /// How far this bump moves `p`.
    pub fn at(&self, p: Vec3) -> Vec3 {
        let push = |centre: Vec3, offset: Vec3| {
            offset * (-((p - centre) / self.radii).length_squared()).exp()
        };
        let mut d = push(self.centre, self.offset);
        if self.pair {
            let mirror = Vec3::new(-1.0, 1.0, 1.0);
            d += push(self.centre * mirror, self.offset * mirror);
        }
        d
    }
}

/// `p` moved by every bump.
pub fn bumped(p: Vec3, bumps: &[Bump]) -> Vec3 {
    p + bumps.iter().map(|b| b.at(p)).sum::<Vec3>()
}

/// One horizontal ring of a head: a half ellipse behind and a flattened
/// half (a superellipse of exponent `flat`) in front, widest at z = 0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Oval {
    /// Height of the ring.
    pub y: f32,
    /// Half width (along X); zero closes the ring to a pole.
    pub x: f32,
    /// Z of the front (negative).
    pub front: f32,
    /// Z of the back (positive).
    pub back: f32,
    /// Exponent of the front half: 2 is round, more is flatter.
    pub flat: f32,
}

impl Oval {
    /// An oval from `[y, x, front, back, flat]`.
    pub const fn at(v: [f32; 5]) -> Self {
        Self {
            y: v[0],
            x: v[1],
            front: v[2],
            back: v[3],
            flat: v[4],
        }
    }

    /// The point at `angle` (x = cos, z = sin, like [`loft`]) with the
    /// ring grown outwards by `grow`. A closed ring is a pole, which a
    /// growth lifts.
    pub fn point(self, angle: f32, grow: f32) -> Vec3 {
        if self.x <= 0.0 {
            return Vec3::new(0.0, self.y + grow, 0.0);
        }
        let (sin, cos) = angle.sin_cos();
        let x = self.x + grow;
        if sin < 0.0 {
            let e = 2.0 / self.flat;
            Vec3::new(
                x * cos.signum() * cos.abs().powf(e),
                self.y,
                (self.front - grow) * (-sin).powf(e),
            )
        } else {
            Vec3::new(x * cos, self.y, (self.back + grow) * sin)
        }
    }

    /// The ring `t` of the way from this one to `other`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            y: mix(self.y, other.y),
            x: mix(self.x, other.x),
            front: mix(self.front, other.front),
            back: mix(self.back, other.back),
            flat: mix(self.flat, other.flat),
        }
    }
}

/// The ring of `table` (sorted by height) at height `y`, blended
/// between its neighbours; the end rings beyond the table, a default
/// ring for an empty table.
pub fn oval_at(table: &[Oval], y: f32) -> Oval {
    let below = table.iter().rev().find(|o| o.y <= y).or(table.first());
    let above = table.iter().find(|o| o.y >= y).or(table.last());
    match (below, above) {
        (Some(a), Some(b)) if b.y > a.y => a.lerp(*b, (y - a.y) / (b.y - a.y)),
        (Some(a), _) => *a,
        (None, _) => Oval::default(),
    }
}

/// A surface wrapped around the Y axis: one ring of `cols` + 1 points
/// per entry of `rows`, placed by `at(angle, row)` (angle `0..=TAU`,
/// x = cos and z = sin like [`loft`]; rows run upwards so the surface
/// faces out). `U` wraps a whole number of `tile`-metre repeats
/// around, `V` follows the rows. Normals are smooth.
pub fn wrap(
    rows: &[f32],
    cols: u32,
    tile: impl Into<Tile>,
    at: impl Fn(f32, f32) -> Vec3,
) -> MeshData {
    let tile = tile.into();
    let cols = cols.max(3);
    let ring = cols as usize + 1;
    let mut data = MeshData::default();
    for &row in rows {
        for j in 0..ring {
            let angle = j as f32 / cols as f32 * TAU;
            data.positions.push(at(angle, row).to_array());
        }
    }
    let point = |k: usize| Vec3::from_array(data.positions[k]);
    let widest = (0..rows.len())
        .map(|i| {
            (0..ring - 1)
                .map(|j| point(i * ring + j).distance(point(i * ring + j + 1)))
                .sum::<f32>()
        })
        .fold(0.0, f32::max);
    let repeats = repeats_round(widest, tile);
    let mut uvs = Vec::with_capacity(data.positions.len());
    let mut along = 0.0;
    for i in 0..rows.len() {
        if i > 0 {
            along += (0..ring)
                .map(|j| point(i * ring + j).distance(point((i - 1) * ring + j)))
                .sum::<f32>()
                / ring as f32;
        }
        for j in 0..ring {
            uvs.push([j as f32 / cols as f32 * repeats, along / tile.size]);
        }
    }
    data.uvs = uvs;
    let ring = ring as u32;
    for i in 0..rows.len().saturating_sub(1) as u32 {
        for j in 0..cols {
            let a = i * ring + j;
            let b = a + 1;
            let c = a + ring;
            let d = c + 1;
            data.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    data.normals = vec![[0.0, 1.0, 0.0]; data.positions.len()];
    geom::smooth_normals(&mut data);
    geom::compute_tangents(&mut data);
    data
}

/// Quilts a surface made by [`loft`] or [`wrap`] with `segments` columns:
/// every odd column is pushed out from the axis by `depth(position)`, so
/// the stitched even columns lie in channels between padded ridges. The
/// seam columns are even, so a closed surface stays closed.
pub fn quilt(data: &mut MeshData, segments: u32, depth: impl Fn(Vec3) -> f32) {
    let ring = segments as usize + 1;
    for (k, p) in data.positions.iter_mut().enumerate() {
        let j = k % ring;
        if j % 2 == 1 {
            let u = j as f32 / segments as f32 * TAU;
            let d = depth(Vec3::from_array(*p));
            p[0] += u.cos() * d;
            p[2] += u.sin() * d;
        }
    }
    geom::smooth_normals(data);
    geom::compute_tangents(data);
}

/// Hanging folds: pushes every point out from the axis by a share of its
/// distance, `amount(position)` times a wave of `folds` crests around,
/// turned by `turn` radians. A skirt flares in soft pleats.
pub fn pleat(data: &mut MeshData, folds: f32, turn: f32, amount: impl Fn(Vec3) -> f32) {
    sculpt(data, |p| {
        let wave = (p.z.atan2(p.x) * folds + turn).sin();
        let k = 1.0 + amount(p) * wave;
        Vec3::new(p.x * k, p.y, p.z * k)
    });
}

/// Moves every vertex by `f` and rebuilds the normals: curls fingers,
/// flattens the back of a beard.
pub fn sculpt(data: &mut MeshData, f: impl Fn(Vec3) -> Vec3) {
    for p in &mut data.positions {
        *p = f(Vec3::from_array(*p)).to_array();
    }
    geom::smooth_normals(data);
    geom::compute_tangents(data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};
    use crate::textures::{Mat, Wear};

    fn closed_pill() -> Vec<Ring> {
        rings(
            &[
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 0.2, 0.1, 0.0],
                [1.0, 0.3, 0.15, -0.05],
                [2.0, 0.2, 0.1, 0.0],
                [2.0, 0.0, 0.0, 0.0],
            ],
            1.0,
            0.0,
        )
    }

    #[test]
    fn rings_scale_and_grow_but_closed_ends_stay_closed() {
        let r = Ring::at([1.0, 2.0, 3.0, -0.5], 2.0);
        assert_eq!(
            r,
            Ring {
                y: 2.0,
                x: 4.0,
                z: 6.0,
                dz: -1.0
            }
        );
        assert_eq!(r.grown(0.5).x, 4.5);
        assert_eq!(r.grown(0.5).z, 6.5);
        let closed = Ring::at([1.0, 0.0, 0.0, 0.0], 1.0).grown(0.3);
        assert_eq!((closed.x, closed.z), (0.0, 0.0));
        let list = rings(&[[1.0, 1.0, 1.0, 0.0]], 0.5, 0.1);
        assert_eq!(
            list,
            vec![Ring {
                y: 0.5,
                x: 0.6,
                z: 0.6,
                dz: 0.0
            }]
        );
    }

    #[test]
    fn a_closed_loft_is_a_watertight_outward_solid() {
        let d = loft(&closed_pill(), 16, 1.0);
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d));
        assert_eq!(d.positions.len(), 5 * 17);
        assert_eq!(d.indices.len(), 4 * 16 * 6);
        // Ellipse: wider than deep, centre shifted forward at the middle.
        let o = Outfit {
            pieces: vec![(Paint::Eye, d)],
        };
        let (lo, hi) = o.bounds();
        assert!((hi.x - 0.3).abs() < 1e-5 && (lo.x + 0.3).abs() < 1e-5);
        assert!((lo.z + 0.2).abs() < 1e-3, "{lo}");
        assert!((hi.y - 2.0).abs() < 1e-6 && lo.y.abs() < 1e-6);
        // Normals point away from the axis: the widest point faces +X.
        let d = &o.pieces[0].1;
        let i = d
            .positions
            .iter()
            .position(|p| Vec3::from_array(*p).distance(Vec3::new(0.3, 1.0, -0.05)) < 1e-5)
            .expect("widest vertex");
        assert!(d.normals[i][0] > 0.9, "{:?}", d.normals[i]);
    }

    #[test]
    fn fitted_outfit_pieces_show_their_paint_at_its_size() {
        // A knob about 0.1 m round (area-weighted) under 0.05 m mail tiles:
        // 2 tiles, 12 ring columns, so it keeps its size and meets its seam.
        let knob = geom::ellipsoid(Vec3::splat(0.02), 4, 8);
        let mut o = Outfit::default();
        o.add_fitted(Paint::Mail(Wear::Clean), &knob);
        o.add(Paint::Eye, &knob);
        let mail = geom::uv_scale(&o.pieces[0].1);
        let fit = geom::uv_scale(&{
            let mut f = knob.clone();
            geom::fit_uvs(&mut f, 0.05);
            f
        });
        assert!((fit.y - 0.05).abs() < 1e-4, "{fit}");
        assert!((mail.y - 0.05).abs() < 1e-4, "{mail}");
        let round = o.pieces[0].1.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        let columns = round / Paint::Mail(Wear::Clean).seam();
        assert!((columns - columns.round()).abs() < 1e-3, "{columns}");
        assert!(
            (mail.x - fit.x).abs() < 0.5 * Paint::Mail(Wear::Clean).seam() * fit.x,
            "{mail} {fit}"
        );
        assert_eq!(o.pieces[1].1.uvs, knob.uvs);
        // Brass has no scan: a whole painted repeat round a small pommel.
        let mut o = Outfit::default();
        o.add_fitted(Paint::Plain(Mat::Brass), &knob);
        let round = o.pieces[0].1.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((round - 1.0).abs() < 1e-5, "{round}");
    }

    #[test]
    fn scanned_guard_cloth_leather_iron_and_mail_meet_at_their_seams() {
        // WISH-029, WISH-038: round any part, a guard's leather, quilt,
        // wool, linen, iron and mail repeat a whole number of times (mail:
        // whole ring columns of its scan), and every painted texture a
        // whole number of tiles, so no seam shows.
        let paints = [
            Paint::Plain(Mat::Leather),
            Paint::Plain(Mat::LeatherDark),
            Paint::Plain(Mat::Quilt),
            Paint::Plain(Mat::Wool),
            Paint::Plain(Mat::Cloth),
            Paint::Plain(Mat::Bedding),
            Paint::Plain(Mat::Iron),
            Paint::Mail(Wear::Clean),
            Paint::Plain(Mat::Wax),
            Paint::Plain(Mat::Felt),
            Paint::Plain(Mat::Brass),
            Paint::Eye,
            Paint::Horn,
        ];
        for paint in paints {
            let tile = paint.tile();
            for girth in (0..200).map(|i| i as f32 * 0.013) {
                let n = repeats_round(girth, tile) / paint.seam();
                assert!((n - n.round()).abs() < 1e-3, "{paint:?} round {girth}: {n}");
            }
        }
    }

    #[test]
    fn repeats_round_a_part_go_by_whole_steps() {
        // A 0.3 m sleeve under 1 m tiles in half steps: a half, so a
        // 0.25 m scan repeats twice round it instead of four times
        // squeezed.
        let half = Tile {
            size: 1.0,
            step: 0.5,
        };
        assert!((repeats_round(0.3, half) - 0.5).abs() < 1e-6);
        assert!((repeats_round(0.8, half) - 1.0).abs() < 1e-6);
        assert!((repeats_round(1.6, half) - 1.5).abs() < 1e-6);
        let quarter_metre = Tile {
            size: 0.25,
            step: 0.5,
        };
        assert!((repeats_round(1.41, quarter_metre) - 5.5).abs() < 1e-6);
        // A bare size gives whole repeats.
        assert_eq!(
            Tile::from(0.25),
            Tile {
                size: 0.25,
                step: 1.0
            }
        );
        assert!((repeats_round(0.3, Tile::from(1.0)) - 1.0).abs() < 1e-6);
        assert!((repeats_round(1.6, Tile::from(1.0)) - 2.0).abs() < 1e-6);
        assert!((repeats_round(1.41, Tile::from(0.25)) - 6.0).abs() < 1e-6);
        // Never below one step.
        assert!((repeats_round(0.0, half) - 0.5).abs() < 1e-6);
        assert!((repeats_round(0.01, half) - 0.5).abs() < 1e-6);
        assert!((repeats_round(0.01, Tile::from(1.0)) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn painted_skin_and_hair_wrap_whole_repeats() {
        // Skin and hair have no scan: their painted texture repeats once
        // per tile, so a head and a bare forearm wrap whole tiles.
        let skin = Paint::dyed(Mat::Wax, [0.8, 0.6, 0.5]);
        let d = loft(&closed_pill(), 8, skin.tile());
        let max_u = d.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 1.0).abs() < 1e-6, "{max_u}");
        // Wool takes half steps: 1.41 m round is 1.5 tiles, six scans.
        let wool = Paint::dyed(Mat::Wool, [0.3, 0.2, 0.1]);
        let d = loft(&closed_pill(), 8, wool.tile());
        let max_u = d.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 1.5).abs() < 1e-6, "{max_u}");
    }

    #[test]
    fn loft_texture_wraps_whole_tiles_and_runs_along_the_length() {
        let d = loft(&closed_pill(), 3, 0.25);
        // Widest ring: PI * (0.3 + 0.15) = 1.41 m, over 0.25 m tiles: 6.
        let max_u = d.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 6.0).abs() < 1e-5, "{max_u}");
        let max_v = d.uvs.iter().map(|uv| uv[1]).fold(0.0, f32::max);
        // Path: 0.15 + hypot(0.075, 1) + hypot(0.075, 1) + 0.15 metres.
        let expect = (0.15 + 2.0 * 0.075f32.hypot(1.0) + 0.15) / 0.25;
        assert!((max_v - expect).abs() < 1e-4, "{max_v} vs {expect}");
        // A tiny loft still gets one whole repeat; fewer than 3 segments
        // are raised to 3.
        let tiny = loft(&closed_pill(), 1, 100.0);
        assert_eq!(tiny.positions.len(), 5 * 4);
        let max_u = tiny.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 1.0).abs() < 1e-6);
        assert_eq!(loft(&[], 8, 1.0).positions.len(), 0);
    }

    #[test]
    fn bands_and_shells_are_closed_and_face_out() {
        let b = band(0.9, 1.0, [0.2, 0.15], -0.01, 0.005, 1.0);
        assert_well_formed(&b);
        assert_outward(&b);
        assert!(is_watertight(&b));
        let o = Outfit {
            pieces: vec![(Paint::Eye, b)],
        };
        let (lo, hi) = o.bounds();
        assert!((lo.y - 0.9).abs() < 1e-6 && (hi.y - 1.0).abs() < 1e-6);
        assert!((hi.x - 0.2).abs() < 1e-5 && (lo.z + 0.16).abs() < 1e-5);
        let top = Ring::at([1.0, 0.2, 0.15, 0.0], 1.0);
        let hem = Ring::at([0.7, 0.25, 0.2, 0.0], 1.0);
        let s = shell(top, hem, 0.01, 1.0);
        assert_well_formed(&s);
        assert!(is_watertight(&s));
        let o = Outfit {
            pieces: vec![(Paint::Eye, s)],
        };
        let (lo, hi) = o.bounds();
        assert!((lo.y - 0.7).abs() < 1e-6 && (hi.y - 1.01).abs() < 1e-6);
        assert!((hi.x - 0.25).abs() < 1e-5);
        assert_outward(&o.pieces[0].1);
        // The hem's inside faces in, its outside out.
        let inner_hem = Vec3::new(0.0, 0.71, -0.19);
        let i = o.pieces[0]
            .1
            .positions
            .iter()
            .position(|p| Vec3::from_array(*p).distance(inner_hem) < 1e-4)
            .expect("inner hem vertex");
        assert!(o.pieces[0].1.normals[i][2] > 0.0, "inside faces in");
    }

    #[test]
    fn clamping_heights_cuts_openings_by_direction() {
        let mut d = loft(&closed_pill(), 16, 1.0);
        clamp_height(&mut d, |p| {
            let lift = frontness(p, Vec3::ZERO);
            (0.5 * lift, 2.0)
        });
        assert_well_formed(&d);
        for p in &d.positions {
            let v = Vec3::from_array(*p);
            assert!(v.y >= 0.5 * frontness(v, Vec3::ZERO) - 1e-6);
        }
        let front = d
            .positions
            .iter()
            .map(|p| Vec3::from_array(*p))
            .filter(|p| p.z < -0.09 && p.x.abs() < 1e-3)
            .fold(f32::INFINITY, |m, p| m.min(p.y));
        assert!((front - 0.5).abs() < 1e-5, "{front}");
        assert!((frontness(Vec3::new(0.0, 3.0, -2.0), Vec3::ZERO) - 1.0).abs() < 1e-6);
        assert!(frontness(Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO).abs() < 1e-6);
        assert!(frontness(Vec3::new(0.0, 0.0, 1.0), Vec3::ZERO).abs() < 1e-6);
        assert!(frontness(Vec3::new(0.0, 5.0, 0.0), Vec3::ZERO).abs() < 1e-6);
    }

    #[test]
    fn wide_capes_face_out_at_the_hem() {
        let d = shell(
            Ring {
                y: 0.06,
                x: 0.09,
                z: 0.085,
                dz: 0.01,
            },
            Ring {
                y: -0.13,
                x: 0.25,
                z: 0.18,
                dz: 0.015,
            },
            0.01,
            1.0,
        );
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d));
    }

    #[test]
    fn cutting_away_drops_whole_triangles() {
        let mut d = loft(&closed_pill(), 8, 1.0);
        let before = d.indices.len();
        cut_away(&mut d, |c| c.y > 1.0);
        assert_eq!(d.indices.len(), before / 2);
        assert!(
            d.indices
                .chunks(3)
                .all(|t| t.iter().all(|&i| d.positions[i as usize][1] <= 1.0))
        );
        cut_away(&mut d, |_| false);
        assert_eq!(d.indices.len(), before / 2);
        cut_away(&mut d, |_| true);
        assert_eq!(d.indices, Vec::<u32>::new());
    }

    #[test]
    fn trimming_keeps_triangles_with_a_corner_left() {
        let mut d = loft(&closed_pill(), 8, 1.0);
        let before = d.indices.len();
        // Only the top cap lies wholly above; the band below it keeps a
        // corner on the middle ring.
        trim(&mut d, |p| p.y > 1.5);
        assert_eq!(d.indices.len(), before / 4 * 3);
        assert!(
            d.indices
                .chunks(3)
                .all(|t| t.iter().any(|&i| d.positions[i as usize][1] <= 1.0))
        );
        trim(&mut d, |_| false);
        assert_eq!(d.indices.len(), before / 4 * 3);
        trim(&mut d, |_| true);
        assert_eq!(d.indices, Vec::<u32>::new());
    }

    #[test]
    fn helpers_place_parts_where_asked() {
        let b = blob(Vec3::new(0.1, 0.2, 0.3), Vec3::new(1.0, 2.0, 3.0));
        let o = Outfit {
            pieces: vec![(Paint::Eye, b)],
        };
        let (lo, hi) = o.bounds();
        assert!(lo.abs_diff_eq(Vec3::new(0.9, 1.8, 2.7), 1e-4), "{lo}");
        assert!(hi.abs_diff_eq(Vec3::new(1.1, 2.2, 3.3), 1e-4), "{hi}");
        let small = pebble(Vec3::splat(0.1), Vec3::X, 3, 4);
        assert_eq!(small.positions.len(), 4 * 5);
        assert_eq!(small.indices.len(), 3 * 4 * 6);
        assert_well_formed(&small);
        assert_outward(&small);
        let k = block(Vec3::new(0.1, 0.1, 0.2), 0.02, Vec3::Y, 1.0);
        let o = Outfit {
            pieces: vec![(Paint::Eye, k)],
        };
        let (lo, hi) = o.bounds();
        assert!(lo.abs_diff_eq(Vec3::new(-0.1, 0.9, -0.2), 1e-5));
        assert!(hi.abs_diff_eq(Vec3::new(0.1, 1.1, 0.2), 1e-5));
        let moved = placed(
            &loft(&closed_pill(), 4, 1.0),
            Mat4::from_translation(Vec3::X),
        );
        assert!(moved.positions.iter().all(|p| p[0] >= 0.69));
    }

    #[test]
    fn outfits_merge_by_paint() {
        let leather = Paint::Plain(Mat::Leather);
        let mut o = Outfit::default();
        assert_eq!(o.bounds(), (Vec3::ZERO, Vec3::ZERO));
        let piece = block(Vec3::splat(0.1), 0.01, Vec3::ZERO, 1.0);
        o.add(leather, &piece);
        o.add(Paint::Eye, &piece);
        o.add(leather, &piece);
        assert_eq!(o.pieces.len(), 2);
        assert_eq!(o.pieces[0].1.positions.len(), 2 * piece.positions.len());
        assert_eq!(o.triangles(), 3 * piece.indices.len() / 3);
        assert!(o.uses(leather) && o.uses(Paint::Eye) && !o.uses(Paint::Mail(Wear::Clean)));
        let mut both = Outfit::default();
        both.extend(&o);
        both.extend(&o);
        assert_eq!(both.pieces.len(), 2);
        assert_eq!(both.triangles(), 2 * o.triangles());
        let up = o.moved(Mat4::from_translation(Vec3::Y));
        assert!(up.bounds().0.abs_diff_eq(Vec3::new(-0.1, 0.9, -0.1), 1e-5));
    }

    #[test]
    fn smoothstep_and_front_density() {
        assert!(smoothstep(0.0, 1.0, -1.0).abs() < f32::EPSILON);
        assert!((smoothstep(0.0, 1.0, 2.0) - 1.0).abs() < f32::EPSILON);
        assert!((smoothstep(0.0, 2.0, 1.0) - 0.5).abs() < 1e-6);
        assert!((smoothstep(0.0, 1.0, 0.25) - 0.156_25).abs() < 1e-6);
        assert!(front_dense(0.0, 0.0).abs() < f32::EPSILON);
        assert!((front_dense(0.0, 0.5) + 0.5).abs() < 1e-6);
        // Steps near the front (3/2 pi) shrink, steps behind grow.
        let step = |a: f32| front_dense(a + 0.01, 0.5) - front_dense(a, 0.5);
        assert!(step(1.5 * PI) < 0.006, "{}", step(1.5 * PI));
        assert!(step(0.5 * PI) > 0.014, "{}", step(0.5 * PI));
    }

    #[test]
    fn bumps_push_nearby_points_and_mirror_in_pairs() {
        let b = Bump::new(
            [0.1, 0.0, 0.0],
            [0.01, 0.01, 0.01],
            [0.0, 0.0, -0.02],
            false,
        );
        let p = Vec3::new(0.1, 0.0, 0.0);
        assert!(b.at(p).abs_diff_eq(Vec3::new(0.0, 0.0, -0.02), 1e-7));
        assert!(b.at(-p).length() < 1e-9);
        // One radius away the push falls to 1/e.
        let one = b.at(Vec3::new(0.11, 0.0, 0.0));
        assert!((one.z + 0.02 / std::f32::consts::E).abs() < 1e-6, "{one}");
        let pair = Bump {
            offset: Vec3::new(0.01, 0.0, 0.0),
            pair: true,
            ..b
        };
        assert!(pair.at(-p).abs_diff_eq(Vec3::new(-0.01, 0.0, 0.0), 1e-6));
        assert!(pair.at(p).abs_diff_eq(Vec3::new(0.01, 0.0, 0.0), 1e-6));
        assert!(bumped(p, &[b, b]).abs_diff_eq(Vec3::new(0.1, 0.0, -0.04), 1e-6));
        assert_eq!(bumped(p, &[]), p);
    }

    #[test]
    fn ovals_are_flat_in_front_round_behind_and_blend() {
        let o = Oval::at([1.0, 0.1, -0.12, 0.08, 4.0]);
        assert!(
            o.point(0.0, 0.0)
                .abs_diff_eq(Vec3::new(0.1, 1.0, 0.0), 1e-6)
        );
        assert!(
            o.point(PI, 0.0)
                .abs_diff_eq(Vec3::new(-0.1, 1.0, 0.0), 1e-4)
        );
        assert!(
            o.point(1.5 * PI, 0.0)
                .abs_diff_eq(Vec3::new(0.0, 1.0, -0.12), 1e-4)
        );
        assert!(
            o.point(0.5 * PI, 0.0)
                .abs_diff_eq(Vec3::new(0.0, 1.0, 0.08), 1e-6)
        );
        // Growing moves every side out.
        assert!(
            o.point(1.5 * PI, 0.01)
                .abs_diff_eq(Vec3::new(0.0, 1.0, -0.13), 1e-4)
        );
        assert!(
            o.point(0.0, 0.01)
                .abs_diff_eq(Vec3::new(0.11, 1.0, 0.0), 1e-6)
        );
        assert!(
            o.point(0.5 * PI, 0.01)
                .abs_diff_eq(Vec3::new(0.0, 1.0, 0.09), 1e-6)
        );
        // The front is fuller than an ellipse halfway round.
        let a = 1.75 * PI;
        let p = o.point(a, 0.0);
        let round = Oval { flat: 2.0, ..o }.point(a, 0.0);
        assert!(p.x > round.x + 0.01, "{p} {round}");
        assert!(p.z < round.z - 0.01, "{p} {round}");
        // A closed ring is a pole that growth lifts.
        let pole = Oval::at([0.3, 0.0, 0.0, 0.0, 2.0]);
        assert!(
            pole.point(1.0, 0.02)
                .abs_diff_eq(Vec3::new(0.0, 0.32, 0.0), 1e-6)
        );
        let table = [
            Oval::at([0.0, 0.1, -0.1, 0.1, 2.0]),
            Oval::at([1.0, 0.3, -0.2, 0.2, 4.0]),
        ];
        let mid = oval_at(&table, 0.5);
        assert!((mid.y - 0.5).abs() < 1e-6);
        assert!((mid.x - 0.2).abs() < 1e-6);
        assert!((mid.flat - 3.0).abs() < 1e-6);
        assert!((mid.front + 0.15).abs() < 1e-6);
        assert!((mid.back - 0.15).abs() < 1e-6);
        assert_eq!(oval_at(&table, -1.0), table[0]);
        assert_eq!(oval_at(&table, 2.0), table[1]);
        assert_eq!(oval_at(&table, 1.0), table[1]);
        assert_eq!(oval_at(&[], 0.5), Oval::default());
    }

    #[test]
    fn wrapped_surfaces_follow_their_rows_and_face_out() {
        let rows = [-1.0, -0.5, 0.0, 0.5, 1.0];
        let sphere = |a: f32, y: f32| {
            let r = (1.0 - y * y).max(0.0).sqrt();
            Vec3::new(r * a.cos(), y, r * a.sin())
        };
        let d = wrap(&rows, 12, 1.0, sphere);
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d));
        assert_eq!(d.positions.len(), 5 * 13);
        assert_eq!(d.indices.len(), 4 * 12 * 6);
        // The equator: 12 chords of a unit circle over 1 m tiles, 6 repeats.
        let max_u = d.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 6.0).abs() < 1e-5, "{max_u}");
        // Rows 60, 30, 30 and 60 degrees apart.
        let max_v = d.uvs.iter().map(|uv| uv[1]).fold(0.0, f32::max);
        let expect = 2.0 + 4.0 * (PI / 12.0).sin();
        assert!((max_v - expect).abs() < 1e-4, "{max_v} vs {expect}");
        // Fewer than three columns are raised to three, a thin surface
        // still gets one whole repeat, and no rows give nothing.
        let axis = wrap(&rows, 1, 1.0, |_, y| Vec3::new(0.0, y, 0.0));
        assert_eq!(axis.positions.len(), 5 * 4);
        let max_u = axis.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        assert!((max_u - 1.0).abs() < 1e-6);
        assert_eq!(wrap(&[], 8, 1.0, |_, _| Vec3::ZERO), MeshData::default());
    }

    #[test]
    fn sculpting_moves_vertices_and_renews_normals() {
        let mut d = loft(&closed_pill(), 8, 1.0);
        sculpt(&mut d, |p| p * Vec3::new(2.0, 1.0, 1.0));
        assert_well_formed(&d);
        assert_outward(&d);
        let max_x = d.positions.iter().map(|p| p[0]).fold(0.0, f32::max);
        assert!((max_x - 0.6).abs() < 1e-5, "{max_x}");
        let i = d
            .positions
            .iter()
            .position(|p| (p[0] - 0.6).abs() < 1e-5)
            .expect("widest vertex");
        assert!(d.normals[i][0] > 0.9, "{:?}", d.normals[i]);
    }

    #[test]
    fn drapes_pass_through_their_middle_rings() {
        let top = Ring::at([1.0, 0.1, 0.1, 0.0], 1.0);
        let mid = Ring::at([0.8, 0.3, 0.2, 0.0], 1.0);
        let hem = Ring::at([0.5, 0.25, 0.2, 0.0], 1.0);
        let d = drape(&[top, mid, hem], 0.01, 16, 1.0);
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d));
        assert_eq!(d.positions.len(), 9 * 17);
        let o = Outfit {
            pieces: vec![(Paint::Eye, d)],
        };
        let (lo, hi) = o.bounds();
        assert!((hi.x - 0.3).abs() < 1e-5, "{hi}");
        assert!((lo.y - 0.5).abs() < 1e-6, "{lo}");
        assert_eq!(
            shell(top, hem, 0.01, 1.0),
            drape(&[top, hem], 0.01, 24, 1.0)
        );
        assert_eq!(drape(&[top], 0.01, 16, 1.0), MeshData::default());
        assert_eq!(drape(&[], 0.01, 16, 1.0), MeshData::default());
    }
}
