// SPDX-License-Identifier: GPL-3.0-or-later
//! Level fixtures: four-poster beds and their cloth, the straw pallet,
//! ladders, plank door leaves, rope, pans and pots, wall shelves and
//! archery butts.
//!
//! Every builder works in a local frame like the furniture: centred on the
//! origin in X and Z, standing on `y = 0`, its front (the foot of a bed,
//! the open side of a shelf, the painted face of a butt) towards +Z. The
//! door leaf, the rope and the hanging pan name their own frames. Each
//! model stays inside the box of the plain block it replaces, so the
//! colliders and climb volumes of the levels keep fitting what the player
//! sees.

use super::Model;
use super::geom::{
    bezier, compute_tangents, lathe, lathe_warped, merged, rounded_box, smooth_normals,
    transformed, tube,
};
use super::props::rnd;
use crate::level::mesh::MeshData;
use crate::textures::{Mat, Scan};
use bevy::math::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Painted plank rows in one repeat of the oak texture.
const OAK_ROWS: f32 = 6.0;
/// Height of a four-poster's tester, the frame its canopy rests on.
pub const TESTER: f32 = 2.0;
/// Top of a four-poster's canopy cloth.
pub const CANOPY_TOP: f32 = 2.12;
/// Height of a turned bed post's slender waist, above the vase that
/// swells up from the mattress.
const POST_WAIST: f32 = 1.5;
/// Rise of a bed post's vase above the mattress top.
const POST_SWELL: f32 = 0.4;
/// Rise of a four-poster's headboard above the mattress top.
const HEADBOARD_RISE: f32 = 0.85;
/// Highest mattress top of a four-poster: above it the post's vase would
/// climb past its waist and the headboard would reach the tester.
pub const BED_TOP_MAX: f32 = POST_WAIST - POST_SWELL;
/// Lowest mattress top of a four-poster: the post's lower collar starts
/// 0.4 m below the top, so a lower bed would fold the post below its foot.
pub const BED_TOP_MIN: f32 = 0.4;
/// Depth of the pleated valance round a canopy.
const VALANCE: f32 = 0.28;
/// Width of one door plank.
const PLANK: f32 = 0.2;
/// Gap between the two leaves of a double door.
const SEAM: f32 = 0.002;
/// Height of the ring pull above the foot of a door.
pub const DOOR_RING: f32 = 1.05;
/// Radius of a rope.
const ROPE_R: f32 = 0.022;
/// Distance from the axis of the bar a rope hangs over to the rope's axis.
pub const ROPE_WRAP: f32 = 0.085;
/// Length of rope between two rings of its mesh.
const ROPE_STEP: f32 = 0.042;
/// Length of one full twist of the rope's strands.
const ROPE_LAY: f32 = 0.36;
/// Thickness of a shelf board.
pub const SHELF_BOARD: f32 = 0.05;
/// Centre of the painted face of an archery butt.
pub const BUTT_FACE: Vec3 = Vec3::new(0.0, 0.95, 0.38);
/// Half size of the box an archery butt fills; its lower bale fills the
/// lower half of it.
pub const BUTT_HALF: Vec3 = Vec3::new(0.6, 0.7, 0.35);
/// Half width of the narrower box the upper bale of an archery butt fills.
pub const BUTT_TOP_HALF_X: f32 = 0.55;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn at(data: &MeshData, offset: Vec3) -> MeshData {
    transformed(data, Mat4::from_translation(offset))
}

/// Texture coordinates from positions: `u` along `along`, `v` along
/// `across`, in repeats of `tile` metres.
fn project(data: &mut MeshData, along: Vec3, across: Vec3, tile: f32) {
    for (uv, pos) in data.uvs.iter_mut().zip(&data.positions) {
        let q = Vec3::from_array(*pos);
        *uv = [q.dot(along) / tile, q.dot(across) / tile];
    }
    compute_tangents(data);
}

/// Oak grain along `along` for a piece centred on the origin: `width`
/// metres across stay inside the painted plank row picked by `k`, which
/// also shifts the grain.
fn grain(data: &mut MeshData, along: Vec3, across: Vec3, width: f32, k: u32) {
    let tile = Mat::Oak.world_size();
    let squeeze = (0.8 * tile / (OAK_ROWS * width.max(1e-3))).min(1.0);
    let row = (k % 6) as f32;
    let shift = rnd(k, 7);
    for (uv, pos) in data.uvs.iter_mut().zip(&data.positions) {
        let q = Vec3::from_array(*pos);
        *uv = [
            q.dot(along) / tile + shift,
            (row + 0.5) / OAK_ROWS + q.dot(across) / tile * squeeze,
        ];
    }
    compute_tangents(data);
}

/// Scales the texture coordinates of a [`sheet`] from `0..=1` to metres
/// over `tile`.
fn stretch_uv(data: &mut MeshData, width: f32, height: f32, tile: f32) {
    for uv in &mut data.uvs {
        *uv = [uv[0] * width / tile, uv[1] * height / tile];
    }
    compute_tangents(data);
}

/// The longest axis of a box, its second axis and the box's size along
/// the second.
fn axes(half: Vec3) -> (Vec3, Vec3, f32) {
    let mut a = [(half.x, Vec3::X), (half.y, Vec3::Y), (half.z, Vec3::Z)];
    a.sort_by(|p, q| q.0.total_cmp(&p.0));
    (a[0].1, a[1].1, a[1].0 * 2.0)
}

/// An oak member with these half extents at `centre`, its edges rounded
/// and its grain along its longest side.
fn member(centre: Vec3, half: Vec3, k: u32) -> MeshData {
    let mut d = rounded_box(half, half.min_element().min(0.012), 1, 1.0);
    let (along, across, width) = axes(half);
    grain(&mut d, along, across, width, k);
    at(&d, centre)
}

/// A grid surface through `f(u, v)` for `u, v` in `0..=1`, with `cols`
/// by `rows` quads, smooth normals and `(u, v)` as texture coordinates.
/// The front is the side `df/du x df/dv` points to.
fn sheet(cols: u32, rows: u32, f: impl Fn(f32, f32) -> Vec3) -> MeshData {
    let mut data = MeshData::default();
    for j in 0..=rows {
        for i in 0..=cols {
            let (u, w) = (i as f32 / cols as f32, j as f32 / rows as f32);
            data.positions.push(f(u, w).to_array());
            data.uvs.push([u, w]);
        }
    }
    let width = cols + 1;
    for j in 0..rows {
        for i in 0..cols {
            let a = j * width + i;
            let c = a + width;
            data.indices
                .extend_from_slice(&[a, a + 1, c, a + 1, c + 1, c]);
        }
    }
    smooth_normals(&mut data);
    compute_tangents(&mut data);
    data
}

/// The sheet with a back face `gap` metres behind it, so cloth shows
/// from both sides.
fn two_sided(front: &MeshData, gap: f32) -> MeshData {
    let mut back = front.clone();
    for (pos, n) in back.positions.iter_mut().zip(back.normals.iter_mut()) {
        let normal = Vec3::from_array(*n);
        *pos = (Vec3::from_array(*pos) - normal * gap).to_array();
        *n = (-normal).to_array();
    }
    for tri in back.indices.as_chunks_mut::<3>().0 {
        tri.swap(1, 2);
    }
    compute_tangents(&mut back);
    merged([front, &back])
}

/// Sweeps a ring of `sides` points along `path` with frames carried
/// along it without twisting. `radius(s, angle)` is the distance from the
/// path `s` metres along it at `angle` round it, so a radius that turns
/// with `s` gives twisted strands. Normals are smoothed.
fn sweep(path: &[Vec3], sides: u32, radius: impl Fn(f32, f32) -> f32) -> MeshData {
    let n = path.len();
    let ring = sides + 1;
    let mut data = MeshData::default();
    let mut side = (path[1] - path[0]).normalize().any_orthonormal_vector();
    let mut s = 0.0;
    for i in 0..n {
        s += path[i].distance(path[i.saturating_sub(1)]);
        let t = (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize();
        side = (side - t * side.dot(t)).normalize();
        let up = t.cross(side);
        for j in 0..ring {
            let a = j as f32 / sides as f32 * TAU;
            let dir = side * a.cos() + up * a.sin();
            data.positions
                .push((path[i] + dir * radius(s, a)).to_array());
            data.uvs.push([j as f32 / sides as f32, s]);
        }
    }
    for i in 0..(n as u32 - 1) {
        for j in 0..sides {
            let here = i * ring + j;
            let next = here + ring;
            data.indices
                .extend_from_slice(&[here, here + 1, next, here + 1, next + 1, next]);
        }
    }
    smooth_normals(&mut data);
    compute_tangents(&mut data);
    data
}

/// A ring of `radius` bent from wire of radius `wire`, in the XY plane
/// round the origin.
fn torus(radius: f32, wire: f32, segments: u32, sides: u32) -> MeshData {
    sheet(segments, sides, |u, w| {
        let (su, cu) = (u * TAU).sin_cos();
        let (sw, cw) = (w * TAU).sin_cos();
        let r = radius + wire * cw;
        v(r * cu, r * su, wire * sw)
    })
}

/// A low dome on `y = 0` (a rivet head or a staple), open underneath.
fn dome(radius: f32, height: f32) -> MeshData {
    lathe(
        &[
            p(radius, 0.0),
            p(radius * 0.75, height * 0.7),
            p(0.0, height),
        ],
        6,
    )
}

/// A flat round plate `thick` metres thick, its faces looking along ±Z.
fn disc(radius: f32, thick: f32, segments: u32) -> MeshData {
    let h = thick * 0.5;
    let d = lathe(
        &[p(0.0, -h), p(radius, -h), p(radius, h), p(0.0, h)],
        segments,
    );
    transformed(&d, Mat4::from_rotation_x(FRAC_PI_2))
}

/// `c` with its magnitude raised to `e`: below one, round shapes go
/// boxy.
fn soft(c: f32, e: f32) -> f32 {
    // Rounding leaves sin(PI) and cos(PI / 2) a hair off zero, which the
    // power would blow up into a visible seam.
    let c = if c.abs() < 1e-6 { 0.0 } else { c };
    c.signum() * c.abs().powf(e)
}

/// A cushion with these half extents round the origin: a superellipsoid
/// whose corners go boxy with `e` below one and whose edges thin out by
/// `thin`. `lump(p)` pushes each point out by that fraction.
fn cushion(half: Vec3, e: f32, thin: f32, grid: [u32; 2], lump: impl Fn(Vec3) -> f32) -> MeshData {
    sheet(grid[0], grid[1], |u, w| {
        let (st, ct) = (w * PI).sin_cos();
        let (sp, cp) = (u * TAU).sin_cos();
        let x = soft(st * cp, e);
        let z = soft(st * sp, e);
        let flat = 1.0 - thin * (x.powi(4) + z.powi(4));
        let q = v(x, soft(ct, e) * flat, z);
        q * half * (1.0 + lump(q))
    })
}

/// A seeded lump field over a unit-sized shape, about `size` high.
fn lumps(seed: u32, size: f32) -> impl Fn(Vec3) -> f32 {
    let (a, b) = (rnd(seed, 3) * TAU, rnd(seed, 4) * TAU);
    move |q: Vec3| {
        size * ((q.x * 9.0 + a).sin() * (q.z * 7.0 + b).cos()
            + 0.5 * (q.x * 17.0 - q.z * 13.0 + a).sin())
    }
}

/// Corners of a rectangle with these half sizes.
fn corners(hx: f32, hz: f32) -> [(f32, f32); 4] {
    [(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)]
}

/// Point and outward normal at fraction `t` round a rectangle with half
/// sizes `hx` and `hz`, starting at its -X -Z corner and running along +X.
fn around(hx: f32, hz: f32, t: f32) -> (Vec2, Vec2) {
    let perimeter = 4.0 * (hx + hz);
    let s = t.rem_euclid(1.0) * perimeter;
    let (wx, wz) = (2.0 * hx, 2.0 * hz);
    if s < wx {
        (p(-hx + s, -hz), p(0.0, -1.0))
    } else if s < wx + wz {
        (p(hx, -hz + s - wx), p(1.0, 0.0))
    } else if s < 2.0 * wx + wz {
        (p(hx - (s - wx - wz), hz), p(0.0, 1.0))
    } else {
        (p(-hx, hz - (s - 2.0 * wx - wz)), p(-1.0, 0.0))
    }
}

// ---------------------------------------------------------------- beds --

/// A turned post from the floor to the tester for a bed whose mattress
/// tops out at `top`: a block where the rails join, a bead and cove, a
/// vase, a slender shaft, an urn and a plain top.
fn turned_post(top: f32, k: u32) -> MeshData {
    let r = 0.05;
    let profile: Vec<Vec2> = post_profile(top)
        .iter()
        .map(|&(a, y)| p(a * r, y))
        .collect();
    let mut d = lathe(&profile, 10);
    grain(&mut d, Vec3::Y, Vec3::X, 2.0 * r, k);
    d
}

/// Outline of a turned post as (radius in post radii, height) pairs from
/// the foot up, for a mattress top of `top` (from [`BED_TOP_MIN`] to
/// [`BED_TOP_MAX`]).
fn post_profile(top: f32) -> [(f32, f32); 19] {
    [
        (0.0, 0.0),
        (0.92, 0.0),
        (0.92, 0.0),
        (0.96, top - 0.4),
        (1.0, top - 0.38),
        (1.0, top - 0.17),
        (0.7, top - 0.14),
        (0.9, top - 0.1),
        (0.62, top - 0.05),
        (0.88, top + 0.16),
        (0.5, top + POST_SWELL),
        (0.44, POST_WAIST),
        (0.72, 1.64),
        (0.82, 1.72),
        (0.5, 1.82),
        (0.74, 1.9),
        (0.9, 1.96),
        (0.9, TESTER),
        (0.0, TESTER),
    ]
}

/// A frame-and-panel board `depth` thick centred on `z`, `half_w` either
/// side of the middle from `y0` to `y1`: rails top and bottom, muntins
/// and raised panels between them.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, m, k.
fn panelled(m: &mut Model, half_w: f32, [y0, y1]: [f32; 2], z: f32, depth: f32, k: u32) {
    let rail = 0.07;
    let hd = depth * 0.5;
    m.add(
        Mat::OakDark,
        &member(v(0.0, y0 + rail * 0.5, z), v(half_w, rail * 0.5, hd), k),
    );
    m.add(
        Mat::OakDark,
        &member(v(0.0, y1 - rail * 0.5, z), v(half_w, rail * 0.5, hd), k + 1),
    );
    let n = ((half_w * 2.0 / 0.6).round() as u32).max(1);
    let stile = 0.06;
    let span = (half_w * 2.0 - stile * (n - 1) as f32) / n as f32;
    let (py0, py1) = (y0 + rail - 0.005, y1 - rail + 0.005);
    let panel = v(span * 0.5 + 0.005, (py1 - py0) * 0.5, hd * 0.62);
    for i in 0..n {
        let x = -half_w + (span + stile) * i as f32 + span * 0.5;
        m.add(
            Mat::OakDark,
            &member(v(x, f32::midpoint(py0, py1), z), panel, k + 2 + i),
        );
    }
    for i in 1..n {
        let x = -half_w + (span + stile) * i as f32 - stile * 0.5;
        m.add(
            Mat::OakDark,
            &member(
                v(x, f32::midpoint(py0, py1), z),
                v(stile * 0.5, (py1 - py0) * 0.5, hd),
                k + 20 + i,
            ),
        );
    }
}

/// A plump pillow with these half extents round the origin.
fn pillow(half: Vec3) -> MeshData {
    let mut d = cushion(half, 0.6, 0.45, [16, 10], |_| 0.0);
    project(&mut d, Vec3::X, Vec3::Z, Mat::Bedding.world_size());
    d
}

/// The mattress of a bed: a box with softly rounded edges.
fn mattress(half: Vec3) -> MeshData {
    let mut d = rounded_box(half, 0.06, 3, 1.0);
    project(&mut d, Vec3::X, Vec3::Z, Mat::Bedding.world_size());
    d
}

/// Height of the mattress top of a bed of `size`: `size.y`, but never
/// below [`BED_TOP_MIN`] or above [`BED_TOP_MAX`].
fn mattress_top(size: Vec3) -> f32 {
    size.y.clamp(BED_TOP_MIN, BED_TOP_MAX)
}

/// Where the mattress of a bed of `size` lies: its half extents and the
/// height of its centre.
fn mattress_box(size: Vec3) -> (Vec3, f32) {
    let top = mattress_top(size);
    (
        v(size.x * 0.5 - 0.07, 0.095, size.z * 0.5 - 0.09),
        top - 0.155,
    )
}

/// A four-poster bed filling `size` (width, mattress top, length) with
/// its head at -Z; a mattress top above [`BED_TOP_MAX`] stays there: turned posts, rails, a panelled headboard, a low
/// footboard, a mattress with rounded edges, pillows and the tester frame.
/// The blanket and the canopy are cloth in colours of their own
/// ([`Fabric`]).
pub fn bed(size: Vec3, seed: u32) -> Model {
    let (hw, top, hl) = (size.x * 0.5, mattress_top(size), size.z * 0.5);
    let k = |i: u32| seed.wrapping_mul(29).wrapping_add(i);
    let mut m = Model::default();
    for (i, (x, z)) in corners(hw - 0.05, hl - 0.05).into_iter().enumerate() {
        m.add(
            Mat::OakDark,
            &at(&turned_post(top, k(i as u32)), v(x, 0.0, z)),
        );
    }
    let rail_y = top - 0.28;
    for s in [-1.0, 1.0] {
        m.add(
            Mat::OakDark,
            &member(
                v(s * (hw - 0.04), rail_y, 0.0),
                v(0.02, 0.08, hl - 0.09),
                k(5),
            ),
        );
        m.add(
            Mat::OakDark,
            &member(
                v(0.0, rail_y, s * (hl - 0.04)),
                v(hw - 0.09, 0.08, 0.02),
                k(6),
            ),
        );
        m.add(
            Mat::OakDark,
            &member(
                v(s * (hw - 0.05), TESTER + 0.04, 0.0),
                v(0.03, 0.04, hl - 0.02),
                k(7),
            ),
        );
        m.add(
            Mat::OakDark,
            &member(
                v(0.0, TESTER + 0.04, s * (hl - 0.05)),
                v(hw - 0.08, 0.04, 0.03),
                k(8),
            ),
        );
    }
    panelled(
        &mut m,
        hw - 0.08,
        [top - 0.2, top + HEADBOARD_RISE],
        -hl + 0.05,
        0.05,
        k(10),
    );
    panelled(
        &mut m,
        hw - 0.08,
        [top - 0.2, top + 0.14],
        hl - 0.05,
        0.05,
        k(40),
    );
    let (half, y) = mattress_box(size);
    m.add(Mat::Bedding, &at(&mattress(half), v(0.0, y, 0.0)));
    let count = 1 + u32::from(size.x >= 1.5);
    let span = (2.0 * half.x - 0.04) / count as f32;
    let one = pillow(v(span * 0.5 - 0.03, 0.07, 0.19));
    for i in 0..count {
        let x = -half.x + 0.02 + span * (i as f32 + 0.5);
        m.add(Mat::Bedding, &at(&one, v(x, top, -hl + 0.31)));
    }
    m
}

/// Cloth that takes its colour from the level's palette rather than from
/// a model material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fabric {
    /// The canopy of a four-poster of `size` (see [`bed`]): cloth sagging
    /// on the tester and a pleated valance round it.
    Canopy {
        /// Size of the bed.
        size: Vec3,
    },
    /// The blanket of a four-poster of `size`, turned down at the head and
    /// draped over the sides and the foot of the mattress.
    Blanket {
        /// Size of the bed.
        size: Vec3,
        /// Variant of the folds.
        seed: u32,
    },
}

impl Fabric {
    /// The same cloth with its size rounded to millimetres and its seed
    /// wrapped to one of [`VARIANTS`](super::VARIANTS), so cloth that looks
    /// the same shares a mesh.
    #[must_use]
    pub fn canonical(self) -> Self {
        match self {
            Self::Canopy { size } => Self::Canopy {
                size: size.map(super::round_mm),
            },
            Self::Blanket { size, seed } => Self::Blanket {
                size: size.map(super::round_mm),
                seed: seed % super::VARIANTS,
            },
        }
    }
}

/// The mesh of a piece of cloth, its texture repeating every `tile` metres.
pub fn fabric(f: Fabric, tile: f32) -> MeshData {
    match f {
        Fabric::Canopy { size } => canopy(size, tile),
        Fabric::Blanket { size, seed } => bed_blanket(size, seed, tile),
    }
}

fn canopy(size: Vec3, tile: f32) -> MeshData {
    let (hx, hz) = (size.x * 0.5 + 0.03, size.z * 0.5 + 0.03);
    let mut roof = sheet(12, 12, |u, w| {
        let (x, z) = (u * 2.0 - 1.0, 1.0 - w * 2.0);
        let sag = 0.05 * (1.0 - x * x) * (1.0 - z * z);
        v(x * hx, CANOPY_TOP - sag, z * hz)
    });
    stretch_uv(&mut roof, 2.0 * hx, 2.0 * hz, tile);
    let perimeter = 4.0 * (hx + hz);
    let cols = (perimeter / 0.04).round() as u32;
    let mut valance = sheet(cols, 1, |u, w| {
        let (point, out) = around(hx, hz, u);
        let wave = (u * perimeter / 0.16 * TAU).sin();
        let q = point + out * (0.02 * (0.5 + 0.5 * wave) * (0.6 + 0.4 * w));
        v(q.x, CANOPY_TOP - w * VALANCE, q.y)
    });
    stretch_uv(&mut valance, perimeter, VALANCE, tile);
    two_sided(&merged([&roof, &valance]), 0.004)
}

/// How a blanket lies on a mattress.
#[derive(Debug, Clone, Copy)]
struct Drape {
    /// Half size of the flat top it rests on (inside the rounded edge).
    flat: Vec2,
    /// Height of its top.
    top: f32,
    /// Radius it bends with over the mattress edge.
    bend: f32,
    /// How far it hangs below the bend at the sides.
    side: f32,
    /// How far it reaches beyond the flat top at the foot (+Z).
    foot: f32,
    /// Where it starts at the head end, turned down.
    head: f32,
    /// Variant of the folds.
    seed: u32,
}

/// A point of a blanket over `(x, z)` of the unfolded cloth: flat on the
/// top, bent round the edge, hanging and flaring below it.
fn drape_point(d: &Drape, x: f32, z: f32) -> Vec3 {
    let inner = v(x.clamp(-d.flat.x, d.flat.x), 0.0, z.min(d.flat.y));
    let out = v(x - inner.x, 0.0, z - inner.z);
    let dist = out.length();
    let dir = out.normalize_or_zero();
    let arc = d.bend * FRAC_PI_2;
    let a = dist.min(arc) / d.bend;
    // Past the hem length the cloth bunches up instead (the corners).
    let hang = (dist - arc).clamp(0.0, d.side);
    let ph = rnd(d.seed, 5) * TAU;
    let fold = 0.016 * (hang / d.side).min(1.0) * ((inner.x + inner.z) * 30.0 + ph).sin();
    let reach = d.bend * a.sin() + hang * 0.12 + fold;
    let drop = d.bend * (1.0 - a.cos()) + hang;
    let on_top = 1.0 - a / FRAC_PI_2;
    let lump = 0.005 * on_top * ((x * 5.0 + ph).sin() * (z * 4.0 - ph).cos());
    let near = (1.0 - (z - d.head) / 0.07).max(0.0);
    let roll = 0.022 * near * near * (3.0 - 2.0 * near);
    inner + dir * reach + Vec3::Y * (d.top - drop + lump + roll)
}

/// A two-sided blanket lying as `d` says.
fn drape(d: &Drape, grid: [u32; 2], tile: f32) -> MeshData {
    let reach = d.bend * FRAC_PI_2 + d.side;
    let wide = d.flat.x + reach;
    let long = d.flat.y + d.foot - d.head;
    let mut top = sheet(grid[0], grid[1], |u, w| {
        drape_point(d, (1.0 - 2.0 * u) * wide, d.head + w * long)
    });
    stretch_uv(&mut top, 2.0 * wide, long, tile);
    two_sided(&top, 0.005)
}

/// The blanket of a four-poster (see [`bed`]).
fn bed_blanket(size: Vec3, seed: u32, tile: f32) -> MeshData {
    let (half, y) = mattress_box(size);
    let round = 0.06;
    let lift = 0.014;
    let bend = round + lift;
    let d = Drape {
        flat: p(half.x - round, half.z - round),
        top: y + half.y + lift,
        bend,
        side: 0.08,
        foot: bend * FRAC_PI_2,
        head: -size.z * 0.5 + 0.3 * size.z,
        seed,
    };
    drape(&d, [18, 20], tile)
}

/// A straw pallet filling `size` with its head at -Z: a lumpy straw
/// mattress, a rough wool blanket over the foot end and a linen bolster.
pub fn straw_pallet(size: Vec3, seed: u32) -> Model {
    let (hx, hz) = (size.x * 0.5, size.z * 0.5);
    let straw_h = size.y * 0.66;
    let half = v(hx - 0.03, straw_h * 0.5, hz - 0.03);
    let mut straw = cushion(half, 0.35, 0.12, [24, 14], lumps(seed, 0.012));
    project(&mut straw, Vec3::X, Vec3::Z, Mat::Straw.world_size());
    let mut m = Model::default();
    m.add(Mat::Straw, &at(&straw, v(0.0, straw_h * 0.5 + 0.002, 0.0)));
    let bend = 0.07;
    let d = Drape {
        flat: p(half.x - 0.07, half.z - 0.07),
        top: straw_h + 0.025,
        bend,
        side: (straw_h - 0.06 - bend).max(0.02),
        foot: bend * FRAC_PI_2 + 0.06,
        head: -0.15 * size.z,
        seed,
    };
    m.add(Mat::Wool, &drape(&d, [16, 16], Mat::Wool.world_size()));
    let r = (size.y - straw_h) * 0.55;
    let len = (hx - 0.25).max(0.2);
    let profile: Vec<Vec2> = (0..=8)
        .map(|i| {
            let a = PI * i as f32 / 8.0;
            p(r * a.sin().max(0.0).powf(0.4), -len * a.cos())
        })
        .collect();
    let mut bolster = lathe(&profile, 12);
    project(&mut bolster, Vec3::Y, Vec3::X, Mat::Cloth.world_size());
    let lying =
        Mat4::from_translation(v(0.0, size.y - r, -hz + 0.22)) * Mat4::from_rotation_z(FRAC_PI_2);
    m.add(Mat::Cloth, &transformed(&bolster, lying));
    m
}

// -------------------------------------------------------------- ladders --

/// A wooden ladder `height` tall with its rails `width` apart, across X;
/// round rails with rounded tops and rungs every 0.3 m from 0.3 m up,
/// slightly waisted where hands and feet wore them, their tenons showing
/// through the rails.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, r, m, i.
pub fn ladder(height: f32, width: f32, seed: u32) -> Model {
    let r = 0.035;
    let hw = width * 0.5;
    let mut m = Model::default();
    for (i, x) in [-hw, hw].into_iter().enumerate() {
        let profile = [
            p(0.0, 0.0),
            p(r, 0.0),
            p(r, 0.0),
            p(r * 0.96, height * 0.5),
            p(r, height - 0.03),
            p(r * 0.7, height - 0.006),
            p(0.0, height),
        ];
        let mut rail = lathe(&profile, 10);
        grain(
            &mut rail,
            Vec3::Y,
            Vec3::X,
            2.0 * r,
            seed.wrapping_add(i as u32),
        );
        m.add(Mat::OakDark, &at(&rail, v(x, 0.0, 0.0)));
    }
    let end = hw + r;
    let xs = [
        -end,
        -(hw - 0.04),
        -(hw - 0.1),
        0.0,
        hw - 0.1,
        hw - 0.04,
        end,
    ];
    let mut y = 0.3;
    let mut i = 0;
    while y < height - 0.1 {
        let k = seed.wrapping_mul(7).wrapping_add(i);
        let tilt = 0.012 * (rnd(k, 1) - 0.5);
        let sag = 0.006 * rnd(k, 2);
        let path: Vec<Vec3> = xs
            .iter()
            .map(|&x| v(x, y + tilt * x / end - sag * (1.0 - (x / end).powi(2)), 0.0))
            .collect();
        let body = 0.017 + 0.003 * rnd(k, 3);
        let rung_r = move |t: f32| {
            let x = (2.0 * t - 1.0) * end;
            let worn = 0.002 * (x * PI / width).cos();
            let into = ((x.abs() - (hw - 0.04)) / (end - hw + 0.04)).clamp(0.0, 1.0);
            (body - worn) * (1.0 - into) + 0.013 * into
        };
        let mut rung = tube(&path, rung_r, 8, true);
        grain(&mut rung, Vec3::X, Vec3::Z, 0.04, k);
        m.add(Mat::Oak, &rung);
        y += 0.3;
        i += 1;
    }
    m
}

// ---------------------------------------------------------------- doors --

/// Centres of the three iron bands of a door leaf `height` tall.
pub fn band_heights(height: f32) -> [f32; 3] {
    [0.39, 1.29, height - 0.41]
}

/// A plank door leaf filling `size` (width, height, thickness): upright
/// planks with bevelled edges over a core that closes the gaps, raised
/// iron bands with rivets and strap hinges on both faces, and a ring pull.
/// It stands on `y = 0`, centred in X and Z, its faces looking along ±Z
/// and its hinges on the -X edge; a `double` leaf is a pair meeting in
/// the middle, hinged on both outer edges.
pub fn door_leaf(size: Vec3, double: bool, seed: u32) -> Model {
    let mut m = Model::default();
    let half = size.x * 0.5;
    if double {
        leaf(&mut m, [-half, -SEAM], size, true, seed);
        leaf(&mut m, [SEAM, half], size, false, seed.wrapping_add(17));
    } else {
        leaf(&mut m, [-half, half], size, true, seed);
    }
    m
}

/// One leaf from `x0` to `x1`, hinged on `x0` when `hinge_low`, else on
/// `x1`.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, h, t.
fn leaf(m: &mut Model, [x0, x1]: [f32; 2], size: Vec3, hinge_low: bool, seed: u32) {
    let (h, t) = (size.y, size.z);
    let relief = (t * 0.25).min(0.014);
    let board = t - 2.0 * relief;
    let w = x1 - x0;
    let core = rounded_box(
        v(w * 0.5 - 0.004, h * 0.5 - 0.02, board * 0.25),
        0.0,
        1,
        1.0,
    );
    m.add(
        Mat::OakDark,
        &at(&core, v(f32::midpoint(x0, x1), h * 0.5, 0.0)),
    );
    let count = ((w / PLANK).round() as u32).max(2);
    let gap = 0.006;
    let pw = (w - gap * (count - 1) as f32) / count as f32;
    for i in 0..count {
        let k = seed.wrapping_mul(13).wrapping_add(i);
        let short = 0.012 * rnd(k, 1);
        let sink = 0.002 * rnd(k, 2);
        let half = v(pw * 0.5, (h - short) * 0.5, board * 0.5 - sink);
        let mut d = rounded_box(half, 0.007, 1, 1.0);
        grain(&mut d, Vec3::Y, Vec3::X, pw, k);
        let x = x0 + (pw + gap) * i as f32 + pw * 0.5;
        m.add(Mat::Oak, &at(&d, v(x, short + half.y, 0.0)));
    }
    let inward = if hinge_low { 1.0 } else { -1.0 };
    let (hinge, free) = if hinge_low { (x0, x1) } else { (x1, x0) };
    let tip = free - inward * 0.12;
    let band_t = relief * 0.55;
    let stud_h = relief - band_t;
    let iron = Mat::RustyIron.world_size();
    let knuckle_r = (t * 0.5).min(0.016);
    let (a, b) = (hinge.min(tip), hinge.max(tip));
    let strap = rounded_box(v((b - a) * 0.5, 0.035, band_t * 0.5), 0.004, 1, iron);
    let end = disc(0.045, band_t, 10);
    for (k, y) in (10..).zip(band_heights(h)) {
        let y = y + 0.02 * (rnd(seed, k) - 0.5);
        let kx = hinge + inward * knuckle_r;
        let knuckle = tube(
            &[v(kx, y - 0.05, 0.0), v(kx, y + 0.05, 0.0)],
            |_| knuckle_r,
            10,
            true,
        );
        m.add_fitted(Mat::RustyIron, &knuckle);
        for side in [-1.0_f32, 1.0] {
            let z = side * (board * 0.5 + band_t * 0.5);
            m.add(Mat::RustyIron, &at(&strap, v(f32::midpoint(a, b), y, z)));
            m.add_fitted(Mat::RustyIron, &at(&end, v(tip, y, z)));
            let stud = transformed(
                &dome(0.011, stud_h),
                Mat4::from_rotation_x(side * FRAC_PI_2),
            );
            for x in [hinge + inward * 0.07, f32::midpoint(hinge, tip), tip] {
                let surface = side * (board * 0.5 + band_t);
                m.add_fitted(Mat::RustyIron, &at(&stud, v(x, y, surface)));
            }
        }
    }
    let lock = free - inward * 0.16;
    let ring = torus(0.042, relief * 0.4, 14, 6);
    let plate = disc(0.04, band_t, 10);
    for side in [-1.0_f32, 1.0] {
        let face = side * board * 0.5;
        m.add_fitted(
            Mat::RustyIron,
            &at(&plate, v(lock, DOOR_RING, face + side * band_t * 0.5)),
        );
        m.add_fitted_loop(
            Mat::RustyIron,
            &at(
                &ring,
                v(lock, DOOR_RING - 0.042, face + side * relief * 0.42),
            ),
        );
        let staple = transformed(
            &dome(0.012, stud_h),
            Mat4::from_rotation_x(side * FRAC_PI_2),
        );
        m.add_fitted(
            Mat::RustyIron,
            &at(&staple, v(lock, DOOR_RING, face + side * band_t)),
        );
    }
}

// ----------------------------------------------------------------- rope --

/// A smooth bump of height one at `at`, about `width` wide.
fn bump(s: f32, at: f32, width: f32) -> f32 {
    (-((s - at) / width).powi(2)).exp()
}

/// Points of a rope's axis: up from its foot `length` below the bar on
/// the -X side, over the bar and down a short tail on the +X side.
fn rope_path(length: f32) -> Vec<Vec3> {
    let n = (length / ROPE_STEP).ceil().max(1.0) as u32;
    let mut path: Vec<Vec3> = (0..=n)
        .map(|i| v(-ROPE_WRAP, -length + length * i as f32 / n as f32, 0.0))
        .collect();
    path.extend((1..=8).map(|i| {
        let a = PI - PI * i as f32 / 8.0;
        v(ROPE_WRAP * a.cos(), ROPE_WRAP * a.sin(), 0.0)
    }));
    path.extend((1..=2).map(|i| v(ROPE_WRAP, -0.035 * i as f32, 0.0)));
    path
}

/// Distances from the foot of a rope `length` long to its grip knots:
/// every half metre from 0.3 m while they stay well below the bar.
pub fn rope_knots(length: f32) -> Vec<f32> {
    let mut knots = Vec::new();
    let mut s = 0.3;
    while s < length - 0.32 {
        knots.push(s);
        s += 0.5;
    }
    knots
}

/// A three-strand rope hanging `length` metres below a bar that runs
/// along local Z through the origin. It climbs on the -X side, goes over
/// the bar and ends in a short tail on the +X side. Grip knots (see
/// [`rope_knots`]) and a stopper knot at its foot give the hands
/// something to hold.
pub fn rope(length: f32, seed: u32) -> Model {
    let path = rope_path(length);
    let total = length + PI * ROPE_WRAP + 0.07;
    let phase = rnd(seed, 1) * TAU;
    let knots = rope_knots(length);
    let mut d = sweep(&path, 9, |s, a| {
        let strands = 1.0 + 0.14 * (3.0 * (a - TAU * s / ROPE_LAY) + phase).cos();
        let grip: f32 = knots.iter().map(|k| bump(s, *k, 0.045)).sum::<f32>() * 0.9;
        let stopper = bump(s, 0.07, 0.035) * 1.3;
        let end = (s.min(total - s) / 0.03).clamp(0.3, 1.0);
        ROPE_R * strands * (1.0 + grip + stopper) * end
    });
    laid(&mut d, 1.0, ROPE_LAY);
    let mut m = Model::default();
    m.add(Mat::Rope, &d);
    m
}

/// Lays the rope scan along a rope or cord whose texture coordinates run
/// once round it (`0..=1`) and `per_v` metres along it per unit: three
/// strands round the circumference, slanting so that they turn once
/// round every `lay` metres, like the strands of the mesh. The scan's
/// strands cross its edges at 45°, eight to a repeat, so three of them
/// span `3 / 8` of a repeat both ways.
fn laid(data: &mut MeshData, per_v: f32, lay: f32) {
    let three = 3.0 * Scan::Rope.world_size() / 8.0 / Mat::Rope.world_size();
    for uv in &mut data.uvs {
        *uv = [uv[0] * three, uv[1] * per_v / lay * three];
    }
    compute_tangents(data);
}

// ---------------------------------------------------------- pans, pots --

/// A thin-walled vessel turned from an outer profile (bottom to rim): the
/// wall is `wall` thick, with a rolled lip, and open at the top.
fn vessel(outer: &[Vec2], wall: f32, segments: u32) -> MeshData {
    let rim = outer[outer.len() - 1];
    let mut profile = vec![p(0.0, 0.0)];
    profile.extend_from_slice(outer);
    profile.push(p(rim.x + wall * 0.6, rim.y + wall * 0.6));
    profile.push(p(rim.x - wall * 0.6, rim.y + wall));
    profile.extend(
        outer
            .iter()
            .rev()
            .map(|q| p((q.x - wall).max(0.0), q.y + wall)),
    );
    profile.push(p(0.0, outer[0].y + wall));
    lathe(&profile, segments)
}

/// A pan hanging by the loop at the end of its handle: the origin is the
/// top of the loop and the pan hangs below it, its open side towards -X.
/// Seeds pick a frying pan, a skillet, a brass saucepan or a large pan.
pub fn pan(seed: u32) -> Model {
    let (radius, depth, mat, reach) = match seed % 4 {
        0 => (0.13, 0.045, Mat::Iron, 0.22),
        1 => (0.1, 0.04, Mat::Iron, 0.18),
        2 => (0.09, 0.09, Mat::Brass, 0.16),
        _ => (0.15, 0.05, Mat::Iron, 0.24),
    };
    let base = radius * 0.8;
    let outer = [
        p(base - 0.01, 0.0),
        p(base, 0.004),
        p(radius * 0.95, depth * 0.7),
        p(radius, depth),
    ];
    let mut body = vessel(&outer, 0.004, 18);
    project(&mut body, Vec3::X, Vec3::Z, mat.world_size());
    let start = v(radius - 0.006, depth * 0.85, 0.0);
    let tip = v(radius + reach, depth + 0.04, 0.0);
    let path = bezier(start, v(radius + reach * 0.5, depth + 0.01, 0.0), tip, 6);
    let handle = tube(&path, |t| 0.009 - 0.002 * t, 6, true);
    let hole = torus(0.018, 0.005, 12, 5);
    let hole_at = tip + v(0.016, 0.0, 0.0);
    let mut m = Model::default();
    m.add(mat, &body);
    m.add_fitted(mat, &handle);
    m.add_fitted_loop(mat, &at(&hole, hole_at));
    let hang = hole_at + v(0.023, 0.0, 0.0);
    m.moved(Mat4::from_rotation_z(FRAC_PI_2) * Mat4::from_translation(-hang))
}

/// A pot standing on `y = 0`. Seeds pick an iron pot with a lid, a brass
/// pot with a lid, a three-legged iron cauldron or a brass jug.
pub fn pot(seed: u32) -> Model {
    match seed % 4 {
        0 => lidded_pot(Mat::Iron, 0.12, 0.15),
        1 => lidded_pot(Mat::Brass, 0.1, 0.13),
        2 => cauldron(),
        _ => jug(),
    }
}

fn lidded_pot(mat: Mat, r: f32, h: f32) -> Model {
    let outer = [
        p(r * 0.8, 0.0),
        p(r * 0.95, h * 0.15),
        p(r, h * 0.55),
        p(r * 0.94, h * 0.95),
        p(r * 0.96, h),
    ];
    let body = vessel(&outer, 0.005, 16);
    let lid = lathe(
        &[
            p(r * 0.99, h - 0.004),
            p(r * 0.92, h + 0.012),
            p(r * 0.5, h + 0.03),
            p(0.018, h + 0.034),
            p(0.016, h + 0.05),
            p(0.026, h + 0.058),
            p(0.0, h + 0.064),
        ],
        16,
    );
    let mut all = merged([&body, &lid]);
    project(&mut all, Vec3::X, Vec3::Y, mat.world_size());
    let mut m = Model::default();
    m.add(mat, &all);
    let lug = transformed(&torus(0.016, 0.005, 8, 4), Mat4::from_rotation_x(FRAC_PI_2));
    for s in [-1.0, 1.0] {
        m.add_fitted_loop(mat, &at(&lug, v(s * (r + 0.008), h * 0.8, 0.0)));
    }
    m
}

#[allow(clippy::many_single_char_names)] // Angles and coordinates read best as a, s, c, r, i.
fn cauldron() -> Model {
    let r = 0.13;
    let profile: Vec<Vec2> = (0..=5)
        .map(|i| {
            let a = PI * 0.08 + PI * 0.62 * i as f32 / 5.0;
            p(r * a.sin(), 0.13 - r * a.cos() * 0.9)
        })
        .collect();
    let mut body = vessel(&profile, 0.006, 16);
    project(&mut body, Vec3::X, Vec3::Y, Mat::Iron.world_size());
    let mut m = Model::default();
    m.add(Mat::Iron, &body);
    for i in 0..3 {
        let a = TAU * i as f32 / 3.0;
        let (s, c) = a.sin_cos();
        let foot = tube(
            &[v(c * 0.08, 0.035, s * 0.08), v(c * 0.08, 0.0, s * 0.08)],
            |t| 0.012 - 0.004 * t,
            6,
            true,
        );
        m.add_fitted(Mat::Iron, &foot);
    }
    let top = profile[profile.len() - 1];
    let bail = bezier(
        v(-top.x, top.y, 0.0),
        v(0.0, top.y + 0.2, 0.0),
        v(top.x, top.y, 0.0),
        10,
    );
    m.add_fitted(Mat::Iron, &tube(&bail, |_| 0.004, 5, true));
    m
}

fn jug() -> Model {
    let outer = [
        p(0.06, 0.0),
        p(0.075, 0.03),
        p(0.085, 0.09),
        p(0.06, 0.16),
        p(0.045, 0.19),
        p(0.052, 0.22),
    ];
    let mut body = vessel(&outer, 0.004, 16);
    project(&mut body, Vec3::X, Vec3::Y, Mat::Brass.world_size());
    let handle = bezier(
        v(0.046, 0.2, 0.0),
        v(0.13, 0.17, 0.0),
        v(0.075, 0.06, 0.0),
        8,
    );
    let mut m = Model::default();
    m.add(Mat::Brass, &body);
    m.add(Mat::Brass, &tube(&handle, |_| 0.007, 6, true));
    m
}

// -------------------------------------------------------------- shelves --

/// Tops of `boards` shelf boards spread evenly from the floor to `height`.
pub fn shelf_tops(height: f32, boards: u32) -> Vec<f32> {
    let n = boards.max(2);
    (0..n)
        .map(|i| SHELF_BOARD + (height - SHELF_BOARD) * i as f32 / (n - 1) as f32)
        .collect()
}

/// An open shelf rack filling `size`, open to +Z: two end boards,
/// `boards` shelf boards (see [`shelf_tops`]) and a back rail above each
/// raised board to stop pots sliding off.
pub fn shelf(size: Vec3, boards: u32, seed: u32) -> Model {
    let (hx, hz) = (size.x * 0.5, size.z * 0.5);
    let k = |i: u32| seed.wrapping_mul(17).wrapping_add(i);
    let mut m = Model::default();
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        m.add(
            Mat::OakDark,
            &member(
                v(s * (hx - 0.02), size.y * 0.5, 0.0),
                v(0.02, size.y * 0.5, hz),
                k(i as u32),
            ),
        );
    }
    for (i, top) in shelf_tops(size.y, boards).into_iter().enumerate() {
        let i = i as u32;
        m.add(
            Mat::OakDark,
            &member(
                v(0.0, top - SHELF_BOARD * 0.5, 0.01),
                v(hx - 0.035, SHELF_BOARD * 0.5, hz - 0.01),
                k(2 + i),
            ),
        );
        if i > 0 && top < size.y - 0.1 {
            m.add(
                Mat::OakDark,
                &member(
                    v(0.0, top + 0.12, -hz + 0.015),
                    v(hx - 0.035, 0.025, 0.012),
                    k(20 + i),
                ),
            );
        }
    }
    m
}

// ------------------------------------------------------- archery butts --

/// One straw bale with these half extents standing on `foot`, bound
/// with two loops of twine round it at `±tie` along X.
fn bale(m: &mut Model, foot: Vec3, half: Vec3, tie: f32, seed: u32) {
    let centre = foot + v(0.0, half.y + 0.005, 0.0);
    let mut straw = cushion(half, 0.3, 0.05, [24, 12], lumps(seed, 0.01));
    project(&mut straw, Vec3::X, Vec3::Y, Mat::Straw.world_size());
    m.add(Mat::Straw, &at(&straw, centre));
    for x in [-tie, tie] {
        let path: Vec<Vec3> = (0..=16)
            .map(|i| {
                let a = TAU * i as f32 / 16.0;
                centre
                    + v(
                        x,
                        soft(a.cos(), 0.3) * (half.y - 0.003),
                        soft(a.sin(), 0.3) * (half.z + 0.002),
                    )
            })
            .collect();
        // Twine 10 mm thick, laid like the rope but twisting in step with
        // its smaller girth.
        let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut twine = tube(&path, |_| 0.005, 4, false);
        laid(&mut twine, length, ROPE_LAY * 0.005 / ROPE_R);
        m.add(Mat::Rope, &twine);
    }
}

/// The two collider boxes of an archery butt as (low, high) corners round
/// its foot: the wide lower bale's and the narrower upper bale's on it.
/// Only the painted boss bulges out of their front, up to [`BUTT_FACE`].
pub fn butt_boxes() -> [(Vec3, Vec3); 2] {
    let h = BUTT_HALF;
    let t = BUTT_TOP_HALF_X;
    [
        (v(-h.x, 0.0, -h.z), v(h.x, h.y, h.z)),
        (v(-t, h.y, -h.z), v(t, 2.0 * h.y, h.z)),
    ]
}

/// A straw archery butt filling the two boxes of its collider round
/// `x = 0, z = 0` (see [`butt_boxes`]): a wide bale with a narrower one on
/// it, bound with twine, and a shallow coiled straw boss on their front
/// whose painted face is centred on [`BUTT_FACE`]. Arrows stop on the
/// straw wherever they hit the collider.
pub fn archery_butt(seed: u32) -> Model {
    let mut m = Model::default();
    let depth = BUTT_HALF.z - 0.01;
    bale(
        &mut m,
        Vec3::ZERO,
        v(BUTT_HALF.x - 0.02, 0.34, depth),
        0.3,
        seed,
    );
    bale(
        &mut m,
        v(0.0, BUTT_HALF.y, 0.0),
        v(BUTT_TOP_HALF_X - 0.02, 0.34, depth),
        0.28,
        seed.wrapping_add(1),
    );
    let front = BUTT_HALF.z + 0.002;
    let rim = 0.44;
    let profile = [
        p(0.0, front - 0.05),
        p(rim, front - 0.05),
        p(rim + 0.004, front - 0.03),
        p(rim - 0.002, front - 0.012),
        p(rim - 0.02, front),
        p(0.0, front),
    ];
    let ph = rnd(seed, 2) * TAU;
    let boss = lathe_warped(&profile, 24, |a, _| 1.0 + 0.008 * (7.0 * a + ph).sin());
    let lay = Mat4::from_translation(v(0.0, BUTT_FACE.y, 0.0)) * Mat4::from_rotation_x(FRAC_PI_2);
    let mut boss = transformed(&boss, lay);
    project(&mut boss, Vec3::X, Vec3::Y, Mat::Straw.world_size());
    m.add(Mat::Straw, &boss);
    let dome = BUTT_FACE.z - front;
    let face = |r: f32| front + dome * (1.0 - (r / 0.41).powi(2));
    for (outer, inner, mat) in [
        (0.41, 0.3, Mat::Linen),
        (0.3, 0.14, Mat::TargetPaint),
        (0.14, 0.05, Mat::Linen),
        (0.05, 0.0, Mat::TargetPaint),
    ] {
        let mid = f32::midpoint(outer, inner);
        let ring = lathe(
            &[
                p(outer, face(outer)),
                p(mid, face(mid)),
                p(inner, face(inner)),
            ],
            24,
        );
        let mut ring = transformed(&ring, lay);
        project(&mut ring, Vec3::X, Vec3::Y, mat.world_size());
        m.add(mat, &ring);
    }
    m
}

#[cfg(test)]
mod tests;
