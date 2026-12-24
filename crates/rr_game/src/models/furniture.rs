// SPDX-License-Identifier: GPL-3.0-or-later
//! Furniture: tables, benches, chairs and stools, chests, crates, barrels,
//! bookcases and desks.
//!
//! Every builder fits its model into a box of the given size: centred on
//! the origin in X and Z, standing on \`y = 0\`, its front facing +Z. Board,
//! leg, shelf, stave and book counts follow from the size, so a long
//! sideboard gets more boards instead of stretched ones. Seeds pick leg
//! styles, braces, lids and fittings. Oak grain runs along each member.
//! Flat tops end exactly at the top of the box: candles, bread and loot
//! stand there.

use super::Model;
use super::geom::{
    bezier, board, compute_tangents, extrude, fit_uvs, lathe, rounded_box, smooth_normals_creased,
    stud, transformed, tube, whole_repeats,
};
use super::props::{self, rnd};
use crate::level::mesh::{MeshData, box_data};
use crate::textures::Mat;
use crate::textures::noise::hash2;
use bevy::math::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Painted plank rows in one repeat of the oak texture.
const OAK_ROWS: f32 = 6.0;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Texture key of the `i`-th part of a piece.
fn key(seed: u32, i: u32) -> u32 {
    seed.wrapping_mul(31).wrapping_add(i)
}

fn at(data: &MeshData, offset: Vec3) -> MeshData {
    transformed(data, Mat4::from_translation(offset))
}

/// A seed from a position (centimetres), so neighbouring pieces differ but
/// a level always looks the same.
pub fn seed_at(pos: Vec3) -> u32 {
    let c = (pos * 100.0).round();
    hash2(c.x as i32, c.z as i32, c.y as i32 as u32)
}

/// Local size, origin and yaw that fit a piece whose front faces \`front\`
/// (a unit axis: ±X or ±Z) into the world box \`min..max\`.
pub fn fit(min: Vec3, max: Vec3, front: Vec3) -> (Vec3, Vec3, f32) {
    let ext = max - min;
    let size = if front.x.abs() > 0.5 {
        v(ext.z, ext.y, ext.x)
    } else {
        ext
    };
    let c = (min + max) * 0.5;
    (size, v(c.x, min.y, c.z), front.x.atan2(front.z))
}

/// Front of a piece without a front (a table): +Z when the box is longer
/// along X, else +X, so its length runs along the local X axis.
pub fn lengthwise(min: Vec3, max: Vec3) -> Vec3 {
    let ext = max - min;
    if ext.x >= ext.z { Vec3::Z } else { Vec3::X }
}

/// Oak texture coordinates from metres: \`u\` along the grain, \`v\` across it,
/// squeezed so \`across\` metres stay inside one painted plank row. \`k\`
/// picks the row and the offset along the grain.
fn grain(data: &mut MeshData, across: f32, k: u32) {
    let tile = Mat::Oak.world_size();
    let squeeze = (0.8 * tile / (OAK_ROWS * across.max(1e-3))).min(1.0);
    let row = (k % 6) as f32;
    let shift = rnd(k, 7);
    for uv in &mut data.uvs {
        uv[0] = uv[0] / tile + shift;
        uv[1] = (row + 0.5) / OAK_ROWS + uv[1] / tile * squeeze;
    }
    compute_tangents(data);
}

/// Half extents of the box between two corners, turned so its longest
/// side runs along X, and the turn that puts it back in place.
fn lengthways(min: Vec3, max: Vec3) -> (Vec3, Mat4) {
    let half = (max - min) * 0.5;
    if half.y > half.x && half.y >= half.z {
        (v(half.y, half.x, half.z), Mat4::from_rotation_z(FRAC_PI_2))
    } else if half.z > half.x {
        (v(half.z, half.y, half.x), Mat4::from_rotation_y(-FRAC_PI_2))
    } else {
        (half, Mat4::IDENTITY)
    }
}

/// An oak member between two corners whose long edges are chamfered by
/// one and a half times `round` and shaded smooth (see [`board`]); the
/// grain runs along its longest side.
fn timber(min: Vec3, max: Vec3, round: f32, k: u32) -> MeshData {
    let (long, turn) = lengthways(min, max);
    let mut d = board(long, round * 1.5, 1.0);
    grain(&mut d, 2.0 * long.y.max(long.z), k);
    transformed(&d, Mat4::from_translation((min + max) * 0.5) * turn)
}

/// A metal plate between two corners with slightly eased edges.
fn plate(min: Vec3, max: Vec3, mat: Mat) -> MeshData {
    let (long, turn) = lengthways(min, max);
    transformed(
        &board(long, 0.002, mat.world_size()),
        Mat4::from_translation((min + max) * 0.5) * turn,
    )
}

/// Boards side by side filling \`[a, b]\` along one axis with \`gap\` between
/// them; returns the \`(start, end)\` of each.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, w, h.
fn boards(a: f32, b: f32, count: usize, gap: f32) -> Vec<(f32, f32)> {
    let n = count.max(1);
    let w = (b - a - gap * (n - 1) as f32) / n as f32;
    (0..n)
        .map(|i| {
            let s = a + (w + gap) * i as f32;
            (s, s + w)
        })
        .collect()
}

/// Number of boards of about \`width\` metres across \`span\` (at least
/// \`least\`).
fn board_count(span: f32, width: f32, least: usize) -> usize {
    ((span / width).round() as usize).max(least)
}

/// A turned oak leg of radius \`r\` from the floor to \`h\`: a foot, a vase,
/// a ring and a plain top where the rails join.
fn turned_leg(r: f32, h: f32, k: u32) -> MeshData {
    let shape = [
        (0.0, 0.0),
        (0.85, 0.0),
        (0.85, 0.0),
        (0.95, 0.03),
        (0.6, 0.08),
        (0.68, 0.12),
        (1.0, 0.3),
        (0.62, 0.5),
        (0.5, 0.57),
        (0.82, 0.63),
        (0.55, 0.69),
        (1.0, 0.74),
        (1.0, 0.74),
        (1.0, 1.0),
        (1.0, 1.0),
        (0.0, 1.0),
    ];
    let profile: Vec<Vec2> = shape.iter().map(|(a, b)| p(a * r, b * h)).collect();
    let mut d = lathe(&profile, 12);
    let tile = Mat::Oak.world_size();
    let row = (k % 6) as f32;
    let shift = rnd(k, 3);
    for uv in &mut d.uvs {
        let around = 0.25 - (uv[0] - 0.5).abs();
        *uv = [
            uv[1] * h * 1.1 / tile + shift,
            (row + 0.5) / OAK_ROWS + around * 0.2,
        ];
    }
    compute_tangents(&mut d);
    d
}

/// Material of the main wood, light or dark by seed.
fn wood(seed: u32, k: i32) -> Mat {
    if rnd(seed, k) > 0.5 {
        Mat::Oak
    } else {
        Mat::OakDark
    }
}

/// A table filling \`size\`: a top of boards along X with small gaps, four
/// legs (turned or chamfered), aprons under the top and, for some seeds,
/// an H-shaped stretcher near the floor.
pub fn table(size: Vec3, seed: u32) -> Model {
    let (hx, hz, top) = (size.x * 0.5, size.z * 0.5, size.y);
    let mut m = Model::default();
    let thick = 0.04 + 0.015 * rnd(seed, 0);
    for (i, (a, b)) in boards(-hz, hz, board_count(size.z, 0.24, 2), 0.004)
        .into_iter()
        .enumerate()
    {
        m.add(
            Mat::Oak,
            &timber(
                v(-hx, top - thick, a),
                v(hx, top, b),
                0.008,
                key(seed, i as u32),
            ),
        );
    }
    let leg = (size.x.min(size.z) * 0.1).clamp(0.05, 0.09);
    let inset = (0.04 + 0.04 * rnd(seed, 1)).min(hx.min(hz) * 0.2);
    let lx = hx - inset - leg * 0.5;
    let lz = hz - inset - leg * 0.5;
    let under = top - thick;
    let turned = rnd(seed, 2) > 0.5;
    let leg_mesh = if turned {
        turned_leg(leg * 0.5, under, seed)
    } else {
        timber(
            v(-leg * 0.5, 0.0, -leg * 0.5),
            v(leg * 0.5, under, leg * 0.5),
            leg * 0.2,
            seed,
        )
    };
    for (x, z) in [(-lx, -lz), (lx, -lz), (-lx, lz), (lx, lz)] {
        m.add(Mat::OakDark, &at(&leg_mesh, v(x, 0.0, z)));
    }
    let apron = (under * 0.18).min(0.1);
    let face = leg * 0.5 - 0.008;
    for s in [-1.0, 1.0] {
        let z = s * (lz + face);
        m.add(
            Mat::OakDark,
            &timber(
                v(-lx, under - apron, z - 0.011),
                v(lx, under, z + 0.011),
                0.004,
                key(seed, 11),
            ),
        );
        let x = s * (lx + face);
        m.add(
            Mat::OakDark,
            &timber(
                v(x - 0.011, under - apron, -lz),
                v(x + 0.011, under, lz),
                0.004,
                key(seed, 12),
            ),
        );
    }
    if rnd(seed, 3) > 0.35 {
        let (y0, y1) = (0.1, 0.15);
        for s in [-1.0, 1.0] {
            m.add(
                Mat::OakDark,
                &timber(
                    v(s * lx - 0.018, y0, -lz),
                    v(s * lx + 0.018, y1, lz),
                    0.006,
                    key(seed, 13),
                ),
            );
        }
        m.add(
            Mat::OakDark,
            &timber(
                v(-lx, y0 + 0.01, -0.016),
                v(lx, y1 - 0.01, 0.016),
                0.006,
                key(seed, 14),
            ),
        );
    }
    m
}

/// A trestle bench filling \`size\`, its seat at the top. With \`back\` above
/// zero a back rail rises that far above the seat along the -Z edge (a
/// garden bench); the model is then that much taller than \`size\`.
pub fn bench(size: Vec3, back: f32, seed: u32) -> Model {
    let (hx, hz, top) = (size.x * 0.5, size.z * 0.5, size.y);
    let mut m = Model::default();
    let seat = 0.05;
    for (i, (a, b)) in boards(-hz, hz, board_count(size.z, 0.2, 1), 0.005)
        .into_iter()
        .enumerate()
    {
        m.add(
            Mat::Oak,
            &timber(
                v(-hx, top - seat, a),
                v(hx, top, b),
                0.008,
                key(seed, i as u32),
            ),
        );
    }
    // Trestle legs: slabs with a notch cut out of the bottom, grain upright.
    let under = top - seat;
    let w = size.z * 0.42;
    let notch = (under * 0.3).min(0.1);
    let outline = [
        p(0.0, -w),
        p(under, -w + 0.02),
        p(under, w - 0.02),
        p(0.0, w),
        p(0.0, w * 0.4),
        p(notch, 0.0),
        p(0.0, -w * 0.4),
    ];
    let thick = 0.045;
    let mut slab = extrude(&outline, thick, 1.0);
    grain(&mut slab, 2.0 * w, key(seed, 5));
    // Outline X goes up, outline Y across (Z), depth along X.
    let upright = Mat4::from_cols(
        Vec3::Y.extend(0.0),
        Vec3::Z.extend(0.0),
        Vec3::X.extend(0.0),
        Vec4::W,
    );
    let inset = (0.12 + 0.08 * rnd(seed, 0)).min(hx * 0.3);
    let leg_x = hx - inset;
    for s in [-1.0, 1.0] {
        m.add(
            Mat::OakDark,
            &transformed(
                &slab,
                Mat4::from_translation(v(s * leg_x, 0.0, 0.0)) * upright,
            ),
        );
    }
    m.add(
        Mat::OakDark,
        &timber(
            v(-leg_x, under * 0.3, -0.02),
            v(leg_x, under * 0.3 + 0.06, 0.02),
            0.006,
            key(seed, 6),
        ),
    );
    if back > 0.0 {
        let crest = top + back;
        for s in [-1.0, 1.0] {
            m.add(
                Mat::OakDark,
                &timber(
                    v(s * leg_x - 0.025, under * 0.5, -hz),
                    v(s * leg_x + 0.025, crest - 0.02, -hz + 0.04),
                    0.008,
                    key(seed, 7),
                ),
            );
        }
        for (y0, y1) in [(top + back * 0.35, top + back * 0.55), (crest - 0.1, crest)] {
            m.add(
                Mat::Oak,
                &timber(v(-hx, y0, -hz), v(hx, y1, -hz + 0.03), 0.008, key(seed, 8)),
            );
        }
    }
    m
}

/// A chair or stool: \`size\` is the seat footprint and the seat height,
/// \`back\` the top of the back above the floor. A back no higher than the
/// seat makes a stool. The sitter faces +Z; the back is on the -Z side.
pub fn chair(size: Vec3, back: f32, seed: u32) -> Model {
    let (hx, hz, top) = (size.x * 0.5, size.z * 0.5, size.y);
    let mut m = Model::default();
    let seat = 0.035;
    let under = top - seat;
    let wood = wood(seed, 0);
    for (i, (a, b)) in boards(-hz, hz, 2, 0.004).into_iter().enumerate() {
        m.add(
            wood,
            &timber(v(-hx, under, a), v(hx, top, b), 0.006, key(seed, i as u32)),
        );
    }
    let leg = 0.04;
    let has_back = back > top + 0.05;
    let (lx, lz) = (hx - leg * 0.5, hz - leg * 0.5);
    // Square back posts carry the back; the other legs are turned.
    let turned = turned_leg(leg * 0.5, under, key(seed, 3));
    for (x, z) in [(-lx, -lz), (lx, -lz), (-lx, lz), (lx, lz)] {
        let mesh = if has_back && z < 0.0 {
            timber(
                v(x - leg * 0.5, 0.0, z - leg * 0.5),
                v(x + leg * 0.5, back, z + leg * 0.5),
                0.008,
                key(seed, 3),
            )
        } else {
            at(&turned, v(x, 0.0, z))
        };
        m.add(Mat::OakDark, &mesh);
    }
    // Rails under the seat and stretchers near the floor.
    for (y0, y1, t) in [(under - 0.06, under, 0.018), (0.12, 0.15, 0.012)] {
        for s in [-1.0, 1.0] {
            m.add(
                Mat::OakDark,
                &timber(
                    v(-lx, y0, s * lz - t),
                    v(lx, y1, s * lz + t),
                    0.004,
                    key(seed, 4),
                ),
            );
            m.add(
                Mat::OakDark,
                &timber(
                    v(s * lx - t, y0, -lz),
                    v(s * lx + t, y1, lz),
                    0.004,
                    key(seed, 5),
                ),
            );
        }
    }
    if has_back {
        let z = -lz;
        if rnd(seed, 1) > 0.5 {
            // Three slats.
            let span = back - 0.02 - (top + 0.12);
            for i in 0..3 {
                let y = top + 0.12 + span * i as f32 / 2.0;
                m.add(
                    wood,
                    &timber(
                        v(-lx, y - 0.05, z - 0.012),
                        v(lx, y, z + 0.012),
                        0.005,
                        key(seed, 6 + i),
                    ),
                );
            }
        } else {
            // A wide splat under a crest rail.
            m.add(
                wood,
                &timber(
                    v(-lx * 0.45, top + 0.06, z - 0.01),
                    v(lx * 0.45, back - 0.09, z + 0.01),
                    0.005,
                    key(seed, 9),
                ),
            );
            m.add(
                wood,
                &timber(
                    v(-lx, back - 0.1, z - 0.014),
                    v(lx, back - 0.02, z + 0.014),
                    0.006,
                    key(seed, 10),
                ),
            );
        }
    }
    m
}

/// Points of an arc over \`[-half, half]\` rising from \`base\` to \`crown\`,
/// from +X to -X (\`count\` + 1 points).
fn arc(half: f32, base: f32, crown: f32, count: u32) -> Vec<Vec2> {
    let rise = crown - base;
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let centre = crown - radius;
    let end = (half / radius).asin();
    (0..=count)
        .map(|i| {
            let a = end - 2.0 * end * i as f32 / count as f32;
            p(radius * a.sin(), centre + radius * a.cos())
        })
        .collect()
}

/// Plank thickness of the chest walls.
const CHEST_BOARD: f32 = 0.025;
/// Gap between the planked walls and the outer face of the iron fittings.
const CHEST_EDGE: f32 = 0.006;
/// Thickness of the planked bottom.
const CHEST_BOTTOM: f32 = 0.02;
/// Thickness of the dark lining inside the chest.
const CHEST_LINING: f32 = 0.004;
/// Depth of the quilt's top below the wall tops.
const CHEST_QUILT_GAP: f32 = 0.12;
/// Width of the iron straps.
const CHEST_STRAP: f32 = 0.045;
/// How far the rivet heads stand proud of the body straps.
const CHEST_RIVET: f32 = 0.0025;

/// Parts of an openable chest.
///
/// All coordinates are chest-local: the origin is the bottom centre and the
/// lock faces +Z. The lid is given relative to [`hinge`](ChestParts::hinge): place it
/// as a child at `translation = hinge` and turn it about +X (a negative
/// angle raises the front).
#[derive(Debug, Clone, PartialEq)]
pub struct ChestParts {
    /// Everything that never moves: walls, bottom, lining, fittings and, when
    /// asked for, the padlock.
    pub body: Model,
    /// The lid with its straps, hasp and hinge knuckles, relative to
    /// `hinge`.
    pub lid: Model,
    /// The pivot: back-top edge of the body walls.
    pub hinge: Vec3,
    /// Height of the inside floor, where the contents rest.
    pub floor: f32,
    /// Height of the underside of the shut lid.
    pub lid_base: f32,
}

/// Measures shared by the body and the lid of one chest.
struct ChestShape {
    hz: f32,
    wx: f32,
    wz: f32,
    reach: f32,
    body: f32,
    domed: bool,
    fitting: Mat,
    wood: Mat,
    lid_base: f32,
    lid_top: f32,
    strap_xs: [f32; 2],
    hinge_xs: [f32; 2],
    lock: f32,
    size_y: f32,
}

/// Height of the quilt's top, where the contents rest: a hand below the
/// wall tops, so the contents show over the front wall.
fn quilt_top(s: &ChestShape) -> f32 {
    s.body - CHEST_QUILT_GAP
}

fn chest_shape(size: Vec3, seed: u32) -> ChestShape {
    let (hx, hz) = (size.x * 0.5, size.z * 0.5);
    let reach = (hx * 0.15).min(0.035);
    let wx = hx - reach;
    let body = size.y * (0.62 + 0.06 * rnd(seed, 0));
    ChestShape {
        hz,
        wx,
        wz: hz - CHEST_EDGE,
        reach,
        body,
        domed: rnd(seed, 1) > 0.5,
        fitting: if rnd(seed, 2) > 0.5 {
            Mat::Brass
        } else {
            Mat::Iron
        },
        wood: wood(seed, 3),
        lid_base: body + 0.004,
        lid_top: size.y - CHEST_EDGE,
        strap_xs: [-0.62 * wx, 0.62 * wx],
        hinge_xs: [-0.3 * wx, 0.3 * wx],
        lock: (body * 0.3).min(0.12),
        size_y: size.y,
    }
}

/// Planked walls, bottom and lining, the body straps and fittings, the
/// grab handles, the hinge straps on the back and, with `padlock`, a padlock.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, w, h.
fn chest_body(s: &ChestShape, seed: u32, padlock: bool) -> Model {
    let mut m = Model::default();
    let (wx, wz, hz, body) = (s.wx, s.wz, s.hz, s.body);
    for (i, (y0, y1)) in boards(0.0, body, board_count(body, 0.18, 1), 0.003)
        .into_iter()
        .enumerate()
    {
        for sign in [-1.0, 1.0] {
            let (z0, z1) = (sign * wz, sign * (wz - CHEST_BOARD));
            m.add(
                s.wood,
                &timber(
                    v(-wx, y0, z0.min(z1)),
                    v(wx, y1, z0.max(z1)),
                    0.004,
                    key(seed, i as u32),
                ),
            );
        }
    }
    for sign in [-1.0, 1.0] {
        let (x0, x1) = (sign * wx, sign * (wx - CHEST_BOARD));
        m.add(
            s.wood,
            &timber(
                v(x0.min(x1), 0.0, -wz + CHEST_BOARD),
                v(x0.max(x1), body, wz - CHEST_BOARD),
                0.004,
                key(seed, 9),
            ),
        );
    }
    // Planked bottom, boards running along X inside the walls.
    let (ix, iz) = (wx - CHEST_BOARD, wz - CHEST_BOARD);
    for (i, (a, b)) in boards(-iz, iz, board_count(2.0 * iz, 0.15, 2), 0.0)
        .into_iter()
        .enumerate()
    {
        m.add(
            s.wood,
            &timber(
                v(-ix, 0.0, a),
                v(ix, CHEST_BOTTOM, b),
                0.003,
                key(seed, 20 + i as u32),
            ),
        );
    }
    // Dark lining on the floor and the four inner walls.
    let floor = CHEST_BOTTOM + CHEST_LINING;
    let lining = |lo: Vec3, hi: Vec3| plate(lo, hi, Mat::Cloth);
    m.add(
        Mat::Cloth,
        &lining(v(-ix, CHEST_BOTTOM, -iz), v(ix, floor, iz)),
    );
    for sign in [-1.0, 1.0] {
        let (z0, z1) = (sign * iz, sign * (iz - CHEST_LINING));
        m.add(
            Mat::Cloth,
            &lining(v(-ix, floor, z0.min(z1)), v(ix, body, z0.max(z1))),
        );
        let (x0, x1) = (sign * ix, sign * (ix - CHEST_LINING));
        m.add(
            Mat::Cloth,
            &lining(
                v(x0.min(x1), floor, -iz + CHEST_LINING),
                v(x0.max(x1), body, iz - CHEST_LINING),
            ),
        );
    }
    // A padded quilt on the lining lifts the contents up to the rim.
    let quilt = v(ix - CHEST_LINING, 0.0, iz - CHEST_LINING);
    let (q0, q1) = (floor, quilt_top(s));
    m.add(
        Mat::Quilt,
        &at(
            &rounded_box(
                v(quilt.x, (q1 - q0) * 0.5, quilt.z),
                0.02,
                2,
                Mat::Quilt.world_size(),
            ),
            v(0.0, f32::midpoint(q0, q1), 0.0),
        ),
    );
    // Straps down the front and back of the body, each held by three
    // rivets whose heads end on the outside of the chest.
    let rivet = stud(0.0065, CHEST_RIVET, 6);
    for x in s.strap_xs {
        for sign in [-1.0, 1.0] {
            let (z0, z1) = (sign * wz, sign * (hz - CHEST_RIVET));
            m.add(
                Mat::Iron,
                &plate(
                    v(x - CHEST_STRAP * 0.5, 0.0, z0.min(z1)),
                    v(x + CHEST_STRAP * 0.5, body, z0.max(z1)),
                    Mat::Iron,
                ),
            );
            for f in [0.22, 0.5, 0.78] {
                let out = Mat4::from_rotation_translation(
                    Quat::from_rotation_x(sign * FRAC_PI_2),
                    v(x, body * f, z1),
                );
                m.add_fitted(Mat::Iron, &transformed(&rivet, out));
            }
        }
    }
    // Corner fittings: little plates at every corner of the body.
    let c = (wx * 0.25).min(0.08);
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            for (y0, y1) in [(0.0, c), (body - c, body)] {
                let (x0, x1) = (sx * wx, sx * (wx - c));
                let (z0, z1) = (sz * wz, sz * hz);
                m.add(
                    s.fitting,
                    &plate(
                        v(x0.min(x1), y0, z0.min(z1)),
                        v(x0.max(x1), y1, z0.max(z1)),
                        s.fitting,
                    ),
                );
            }
        }
    }
    // Lock plate with a keyhole.
    let lock = s.lock;
    m.add(
        s.fitting,
        &plate(
            v(-0.05, body - lock - 0.01, wz),
            v(0.05, body - 0.01, wz + 0.004),
            s.fitting,
        ),
    );
    m.add(
        Mat::LeatherDark,
        &plate(
            v(-0.005, body - lock * 0.75, wz + 0.004),
            v(0.005, body - lock * 0.45, wz + 0.0045),
            Mat::LeatherDark,
        ),
    );
    // Grab handles on the ends, on two small mounts.
    let y = body * 0.72;
    let a = (wz * 0.5).min(0.08);
    let r = 0.007;
    for sign in [-1.0, 1.0] {
        let out = sign * (wx + s.reach - r);
        let bend = a * 0.3;
        let mut path = bezier(v(sign * wx, y, -a), v(out, y, -a), v(out, y, -a + bend), 3);
        path.extend(bezier(
            v(out, y, a - bend),
            v(out, y, a),
            v(sign * wx, y, a),
            3,
        ));
        m.add_fitted(Mat::Iron, &tube(&path, |_| r, 8, true));
        for z in [-a, a] {
            let (x0, x1) = (sign * wx, sign * (wx + 0.006));
            m.add(
                Mat::Iron,
                &plate(
                    v(x0.min(x1), y - 0.025, z - 0.015),
                    v(x0.max(x1), y + 0.025, z + 0.015),
                    Mat::Iron,
                ),
            );
        }
    }
    // The body halves of the two hinge straps, running down the back.
    let drop = (body * 0.5).min(0.16);
    for x in s.hinge_xs {
        m.add(
            Mat::Iron,
            &plate(
                v(x - CHEST_STRAP * 0.5, body - drop, -hz),
                v(x + CHEST_STRAP * 0.5, body, -wz),
                Mat::Iron,
            ),
        );
    }
    if padlock {
        m.add_all(&chest_padlock(s));
    }
    m
}

/// A small iron padlock hanging in front of the hasp.
fn chest_padlock(s: &ChestShape) -> Model {
    let mut m = Model::default();
    let top = s.body - s.lock * 0.4 - 0.02;
    let z = s.hz + 0.012;
    m.add(
        Mat::Iron,
        &plate(
            v(-0.022, top - 0.036, z - 0.01),
            v(0.022, top, z + 0.01),
            Mat::Iron,
        ),
    );
    let shackle = bezier(
        v(-0.012, top, z),
        v(0.0, top + 0.05, z),
        v(0.012, top, z),
        6,
    );
    m.add_fitted(Mat::Iron, &tube(&shackle, |_| 0.003, 6, true));
    m
}

/// The lid in closed position (chest-local coordinates): flat or domed
/// planks, straps, the hasp over the lock and the hinge knuckles.
fn chest_lid(s: &ChestShape, seed: u32) -> Model {
    let mut m = Model::default();
    let (wx, wz, hz) = (s.wx, s.wz, s.hz);
    let (lid_base, lid_top) = (s.lid_base, s.lid_top);
    let rim = if s.domed {
        let rim = (lid_top - lid_base) * 0.35;
        let mut outline = vec![p(-wz, lid_base), p(wz, lid_base)];
        outline.extend(arc(wz, lid_base + rim, lid_top, 10));
        let mut lid = extrude(&outline, 2.0 * wx, 1.0);
        smooth_normals_creased(&mut lid, 0.5);
        for uv in &mut lid.uvs {
            uv.swap(0, 1);
        }
        grain(&mut lid, 0.2, key(seed, 10));
        let sideways = Mat4::from_rotation_y(FRAC_PI_2);
        m.add(s.wood, &transformed(&lid, sideways));
        // Straps over the dome: a thin ring sector outside the lid.
        let mut band = arc(wz, lid_base + rim, lid_top + CHEST_EDGE, 10);
        let inner = arc(wz, lid_base + rim, lid_top, 10);
        band.extend(inner[1..inner.len() - 1].iter().rev());
        let mut band = extrude(&band, CHEST_STRAP, Mat::Iron.world_size());
        smooth_normals_creased(&mut band, 0.5);
        for x in s.strap_xs {
            m.add(
                Mat::Iron,
                &transformed(&band, Mat4::from_translation(v(x, 0.0, 0.0)) * sideways),
            );
        }
        lid_base + rim
    } else {
        for (i, (a, b)) in boards(-wz, wz, board_count(2.0 * wz, 0.22, 2), 0.004)
            .into_iter()
            .enumerate()
        {
            m.add(
                s.wood,
                &timber(
                    v(-wx, lid_base, a),
                    v(wx, lid_top, b),
                    0.006,
                    key(seed, 11 + i as u32),
                ),
            );
        }
        for x in s.strap_xs {
            m.add(
                Mat::Iron,
                &plate(
                    v(x - CHEST_STRAP * 0.5, lid_top, -hz),
                    v(x + CHEST_STRAP * 0.5, s.size_y, hz),
                    Mat::Iron,
                ),
            );
        }
        lid_top
    };
    // Straps down the front and back of the lid.
    for x in s.strap_xs {
        for sign in [-1.0, 1.0] {
            let (z0, z1) = (sign * wz, sign * hz);
            m.add(
                Mat::Iron,
                &plate(
                    v(x - CHEST_STRAP * 0.5, lid_base, z0.min(z1)),
                    v(x + CHEST_STRAP * 0.5, rim, z0.max(z1)),
                    Mat::Iron,
                ),
            );
        }
    }
    // The hasp hangs over the lock plate.
    m.add(
        s.fitting,
        &plate(
            v(-0.018, s.body - s.lock * 0.4, wz + 0.004),
            v(0.018, (rim - 0.01).max(s.body + 0.02), hz),
            s.fitting,
        ),
    );
    // The lid halves of the hinge straps, with a knuckle at the pivot.
    for x in s.hinge_xs {
        m.add(
            Mat::Iron,
            &plate(
                v(x - CHEST_STRAP * 0.5, lid_base, -hz),
                v(x + CHEST_STRAP * 0.5, rim, -wz),
                Mat::Iron,
            ),
        );
        let knuckle = [
            v(x - CHEST_STRAP * 0.5, s.body, -wz),
            v(x + CHEST_STRAP * 0.5, s.body, -wz),
        ];
        m.add_fitted(Mat::Iron, &tube(&knuckle, |_| CHEST_EDGE, 8, true));
    }
    m
}

/// An openable chest filling `size`: the fixed body and the lid, which
/// pivots at the back (see [`ChestParts`]). With `padlock` a small iron
/// padlock hangs from the hasp and belongs to the body.
pub fn chest_parts(size: Vec3, seed: u32, padlock: bool) -> ChestParts {
    let s = chest_shape(size, seed);
    let hinge = v(0.0, s.body, -s.wz);
    ChestParts {
        body: chest_body(&s, seed, padlock),
        lid: chest_lid(&s, seed).moved(Mat4::from_translation(-hinge)),
        hinge,
        floor: quilt_top(&s),
        lid_base: s.lid_base,
    }
}

/// An iron-bound chest filling `size`, its front (hasp and lock plate) on
/// +Z, closed: planked walls, a flat or domed lid, straps, corner fittings
/// and a grab handle on each end. Fittings are iron or brass.
pub fn chest(size: Vec3, seed: u32) -> Model {
    let parts = chest_parts(size, seed, false);
    let mut m = parts.body;
    m.add_all(&parts.lid.moved(Mat4::from_translation(parts.hinge)));
    m
}

/// Radius of the head of a forged crate nail.
const NAIL: f32 = 0.0075;

/// Distance of `q` from the centre line of a brace that runs through
/// `centre`, tilted by `angle` from the horizontal.
fn brace_distance(q: Vec2, centre: Vec2, angle: f32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    (cos * (q.y - centre.y) - sin * (q.x - centre.x)).abs()
}

/// Planks, rails and a diagonal brace of one crate side, built for the +Z
/// side: \`width\` across X, \`plane\` the outer face. \`dir\` (±1) tilts the
/// brace.
fn crate_side(
    m: &mut Model,
    width: f32,
    height: f32,
    plane: f32,
    dims: CrateDims,
    dir: f32,
    wood: Mat,
    turn: Mat4,
    k: u32,
) {
    let CrateDims {
        batten,
        rail,
        outer,
        plank,
        lid,
    } = dims;
    let half = width * 0.5;
    let body = height - lid;
    let mut put = |mat: Mat, d: MeshData| m.add(mat, &transformed(&d, turn));
    let face = (plane - outer - plank, plane - outer);
    let planks = boards(0.0, body, board_count(body, CRATE_PLANK, 2), 0.012);
    for (i, (y0, y1)) in planks.iter().copied().enumerate() {
        put(
            wood,
            timber(
                v(-half + batten * 0.5, y0, face.0),
                v(half - batten * 0.5, y1, face.1),
                0.003,
                k + i as u32,
            ),
        );
    }
    for (y0, y1) in [(0.0, rail), (body - rail, body)] {
        put(
            Mat::OakDark,
            timber(
                v(-half + batten, y0, plane - outer),
                v(half - batten, y1, plane),
                0.004,
                k + 20,
            ),
        );
    }
    let (pw, ph) = (width - 2.0 * batten, body - 2.0 * rail);
    let length = pw.hypot(ph);
    let thick = batten.min(rail) * 0.9;
    let brace = timber(
        v(-length * 0.5, -thick * 0.5, plane - outer),
        v(length * 0.5, thick * 0.5, plane),
        0.004,
        k + 21,
    );
    let centre = p(0.0, rail + ph * 0.5);
    let angle = dir * ph.atan2(pw);
    let tilt = Mat4::from_translation(centre.extend(0.0)) * Mat4::from_rotation_z(angle);
    put(Mat::OakDark, transformed(&brace, tilt));
    // A square forged nail near each end of every plank, except where the
    // centre of the nail lies under the brace: it could never be seen.
    let mut nail = stud(NAIL, 0.003, 4);
    fit_uvs(&mut nail, Mat::Iron.world_size());
    whole_repeats(&mut nail, 0, Mat::Iron.scan_repeat());
    let reach = half - batten - 0.03;
    for (y0, y1) in planks {
        for x in [-reach, reach] {
            let spot = p(x, f32::midpoint(y0, y1));
            if brace_distance(spot, centre, angle) < thick * 0.5 {
                continue;
            }
            let head = Mat4::from_rotation_translation(
                Quat::from_rotation_x(FRAC_PI_2),
                spot.extend(face.1),
            );
            put(Mat::Iron, transformed(&nail, head));
        }
    }
}

/// Width of a side plank of a crate.
const CRATE_PLANK: f32 = 0.2;

/// Thicknesses of the parts of a crate.
#[derive(Debug, Clone, Copy)]
struct CrateDims {
    batten: f32,
    rail: f32,
    outer: f32,
    plank: f32,
    lid: f32,
}

/// A slatted crate filling \`size\`: planked sides with gaps showing the
/// dark inside, forged nails at the plank ends the brace leaves free,
/// rails at top and bottom, corner battens, a diagonal brace on every side
/// and a planked lid flush with the top.
pub fn wooden_crate(size: Vec3, dark: bool, seed: u32) -> Model {
    let (hx, hz) = (size.x * 0.5, size.z * 0.5);
    let mut m = Model::default();
    let wood = if dark { Mat::OakDark } else { Mat::Oak };
    let dims = CrateDims {
        batten: (size.min_element() * 0.1).clamp(0.035, 0.07),
        rail: (size.y * 0.12).clamp(0.05, 0.1),
        outer: 0.02,
        plank: 0.018,
        lid: 0.022,
    };
    let body = size.y - dims.lid;
    // The dark inside seen through the gaps.
    let inside = v(hx, 0.0, hz) - Vec3::splat(dims.outer + dims.plank - 0.002);
    m.add(
        Mat::LeatherDark,
        &at(
            &box_data(v(inside.x, body * 0.5, inside.z), Vec3::ZERO, 1.0),
            v(0.0, body * 0.5, 0.0),
        ),
    );
    let sides = [
        (size.x, hz, Mat4::IDENTITY),
        (size.x, hz, Mat4::from_rotation_y(PI)),
        (size.z, hx, Mat4::from_rotation_y(FRAC_PI_2)),
        (size.z, hx, Mat4::from_rotation_y(-FRAC_PI_2)),
    ];
    for (i, (width, plane, turn)) in (0_u8..).zip(sides) {
        let dir = if rnd(seed, i32::from(i)) > 0.5 {
            1.0
        } else {
            -1.0
        };
        crate_side(
            &mut m,
            width,
            size.y,
            plane,
            dims,
            dir,
            wood,
            turn,
            key(seed, 30 * u32::from(i)),
        );
    }
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let (x0, x1) = (sx * hx, sx * (hx - dims.batten));
            let (z0, z1) = (sz * hz, sz * (hz - dims.batten));
            m.add(
                Mat::OakDark,
                &timber(
                    v(x0.min(x1), 0.0, z0.min(z1)),
                    v(x0.max(x1), body, z0.max(z1)),
                    0.006,
                    key(seed, 3),
                ),
            );
        }
    }
    for (i, (a, b)) in boards(-hz, hz, board_count(size.z, 0.15, 2), 0.008)
        .into_iter()
        .enumerate()
    {
        m.add(
            wood,
            &timber(
                v(-hx, body, a),
                v(hx, size.y, b),
                0.004,
                key(seed, 40 + i as u32),
            ),
        );
    }
    m
}

/// A barrel of \`radius\` at its belly and \`height\`: bulging oak staves
/// with grooves between them, four iron hoops and a planked head with a
/// bung.
pub fn barrel(radius: f32, height: f32, seed: u32) -> Model {
    let mut m = Model::default();
    let end = radius * (0.82 + 0.04 * rnd(seed, 0));
    let belly = |y: f32| {
        let t = 2.0 * y / height - 1.0;
        end + (radius - end) * (1.0 - t * t)
    };
    // A multiple of four puts stave middles on the axes, so the barrel
    // reaches exactly its radius along X and Z; a multiple of six lets the
    // painted plank rows (one per stave) close up around it.
    let staves = (((TAU * radius / 0.11) / 12.0).round() * 12.0).max(12.0);
    let segments = staves as u32 * 2;
    let chime = (height * 0.06).min(0.035);
    let wall = 0.024;
    let ease = 0.008;
    let inner = end - wall;
    // Eased bottom edge, the bulging staves, a rounded top edge and the
    // chime: the stave ends standing above the head.
    let mut profile = vec![p(0.0, 0.0), p(end - ease, 0.0), p(belly(ease), ease)];
    profile.extend((1..6).map(|i| {
        let y = height * i as f32 / 6.0;
        p(belly(y), y)
    }));
    profile.extend([
        p(belly(height - ease), height - ease),
        p(end - ease, height),
        p(inner + 0.005, height),
        p(inner, height - 0.006),
        p(inner, height - chime),
        p(inner, height - chime),
        p(0.0, height - chime),
    ]);
    let mut body = lathe(&profile, segments);
    let tile = Mat::Oak.world_size();
    let shift = rnd(seed, 1);
    for (pos, uv) in body.positions.iter_mut().zip(body.uvs.iter_mut()) {
        // Grooves between the staves, each joint a little deeper or
        // shallower than the next.
        let along = uv[0] * staves + 0.5;
        let joint = along.round() as i32;
        let depth = 0.008 + 0.012 * rnd(seed, 600 + joint % staves as i32);
        let dip = 1.0 - depth * (2.0 * along.fract() - 1.0).powi(2);
        pos[0] *= dip;
        pos[2] *= dip;
        *uv = [uv[1] * height * 1.1 / tile + shift, along / OAK_ROWS];
    }
    compute_tangents(&mut body);
    m.add(wood(seed, 2), &body);
    // Broad iron hoops standing proud of the staves, their edges rounded.
    for f in [0.08, 0.24, 0.76, 0.92] {
        let (y0, y1) = (height * f - 0.022, height * f + 0.022);
        let band = [
            p(belly(y0) - 0.003, y0),
            p((belly(y0) + 0.007).min(radius), y0 + 0.005),
            p((belly(y1) + 0.007).min(radius), y1 - 0.005),
            p(belly(y1) - 0.003, y1),
        ];
        let mut hoop = lathe(&band, segments);
        let around = TAU * radius / Mat::Iron.world_size();
        for uv in &mut hoop.uvs {
            uv[0] *= around;
            uv[1] *= 0.1;
        }
        whole_repeats(&mut hoop, 0, Mat::Iron.scan_repeat());
        compute_tangents(&mut hoop);
        m.add(Mat::Iron, &hoop);
    }
    // The head: three or four planks across the top, inside the chime.
    let rh = end - wall;
    let count = 3 + usize::from(rnd(seed, 3) > 0.5);
    let flat = Mat4::from_translation(v(0.0, height - chime + 0.006, 0.0))
        * Mat4::from_rotation_x(-FRAC_PI_2);
    for (i, (za, zb)) in boards(-rh, rh, count, 0.004).into_iter().enumerate() {
        let side = |z: f32| (rh * rh - z * z).max(0.0).sqrt().max(0.003);
        let zs: Vec<f32> = (0..=4).map(|k| za + (zb - za) * k as f32 / 4.0).collect();
        let mut outline: Vec<Vec2> = zs.iter().map(|&z| p(side(z), z)).collect();
        outline.extend(zs.iter().rev().map(|&z| p(-side(z), z)));
        let mut plank = extrude(&outline, 0.012, 1.0);
        grain(&mut plank, zb - za, key(seed, i as u32));
        m.add(Mat::OakDark, &transformed(&plank, flat));
    }
    let bung = lathe(
        &[
            p(0.0, 0.0),
            p(0.022, 0.0),
            p(0.022, 0.0),
            p(0.02, 0.008),
            p(0.0, 0.009),
        ],
        8,
    );
    m.add(
        Mat::Oak,
        &at(&bung, v(rh * 0.45, height - chime + 0.012, 0.0)),
    );
    m
}

/// Book cover colours: dark and brown leather, ochre-red, felt, quilt.
const COVERS: [Mat; 6] = [
    Mat::Leather,
    Mat::LeatherDark,
    Mat::TargetPaint,
    Mat::Felt,
    Mat::Quilt,
    Mat::Leather,
];

/// A book \`width\` thick (X), \`height\` tall and \`depth\` deep (Z), its
/// spine on +Z, standing on the origin from \`x = 0\` to \`width\`: a plain
/// box whose spine normals lean out towards the covers, so the spine
/// shades round at a fraction of the triangles.
fn book(width: f32, height: f32, depth: f32) -> MeshData {
    let mut d = box_data(v(width * 0.5, height * 0.5, depth * 0.5), Vec3::ZERO, 0.25);
    for (q, n) in d.positions.iter().zip(d.normals.iter_mut()) {
        if n[2] > 0.5 {
            *n = v(q[0].signum() * 0.6, 0.0, 1.0).normalize().to_array();
        }
    }
    compute_tangents(&mut d);
    at(&d, v(width * 0.5, height * 0.5, -depth * 0.5))
}

/// One shelf of books, standing, leaning and stacked, with the odd jar or
/// goblet, from \`x0\` to \`x1\` on a shelf at \`y\` with \`room\` above it.
/// Spines end at \`front\`; books reach back at most \`depth\`.
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, w, h.
fn shelf_of_books(
    m: &mut Model,
    x0: f32,
    x1: f32,
    y: f32,
    room: f32,
    front: f32,
    depth: f32,
    seed: u32,
) {
    let tallest = room - 0.03;
    let mut x = x0 + 0.004;
    let mut j = 0;
    while x < x1 - 0.03 {
        let r = rnd(seed, j * 7);
        let cover = COVERS[(rnd(seed, j * 7 + 1) * COVERS.len() as f32) as usize % COVERS.len()];
        let w = 0.022 + 0.03 * rnd(seed, j * 7 + 2);
        let h = tallest * (0.62 + 0.38 * rnd(seed, j * 7 + 3));
        let d = depth * (0.7 + 0.3 * rnd(seed, j * 7 + 4));
        let back = front - 0.01 * rnd(seed, j * 7 + 5);
        j += 1;
        if r < 0.06 {
            // A gap where a book was borrowed and never returned.
            x += 0.03 + 0.05 * rnd(seed, j * 7 + 6);
        } else if r < 0.12 && x1 - x > 0.16 && room > 0.2 {
            let k = seed.wrapping_add(j as u32);
            let thing = if r < 0.09 {
                props::jar_turned(k, 12)
            } else {
                props::goblet_turned(k, 12)
            };
            for (mat, data) in thing
                .moved(Mat4::from_translation(v(x + 0.075, y, front - 0.12)))
                .pieces
            {
                m.add(mat, &data);
            }
            x += 0.15;
        } else if r < 0.18 && x1 - x > tallest * 0.9 + 0.02 && room > 0.16 {
            // A pile lying flat, spines out.
            let long = tallest * 0.85;
            let mut top = y;
            for s in 0..3 {
                let w = 0.03 + 0.02 * rnd(seed, j * 7 + 8 + s);
                let lie =
                    Mat4::from_translation(v(x, top + w, 0.0)) * Mat4::from_rotation_z(-FRAC_PI_2);
                let mat = COVERS[(s as usize + j as usize) % COVERS.len()];
                m.add(
                    mat,
                    &transformed(
                        &at(&book(w, long - 0.03 * s as f32, d), v(0.0, 0.0, back)),
                        lie,
                    ),
                );
                top += w;
            }
            x += long + 0.01;
        } else if r < 0.24 && x1 - x > w + h * 0.3 + 0.01 {
            // Leaning on its neighbour, resting on one corner.
            let tilt = 0.28_f32;
            let lean = Mat4::from_translation(v(x + h * tilt.sin(), y, back))
                * Mat4::from_rotation_z(tilt);
            m.add(cover, &transformed(&book(w, h, d), lean));
            x += w * tilt.cos() + h * tilt.sin() + 0.004;
        } else if x + w <= x1 {
            m.add(cover, &at(&book(w, h, d), v(x, y, back)));
            x += w + 0.001;
        } else {
            break;
        }
    }
}

/// A bookcase filling \`size\`, open to +Z: sides, bay dividers, a cornice,
/// a plinth, a back of upright boards and shelves of books.
pub fn bookcase(size: Vec3, seed: u32) -> Model {
    let (hx, hz) = (size.x * 0.5, size.z * 0.5);
    let mut m = Model::default();
    let wood = wood(seed, 0);
    let (panel, back, plinth, cornice, shelf) = (0.03, 0.015, 0.08, 0.05, 0.025);
    let carcass = size.y - cornice;
    let bays = board_count(size.x, 0.95, 1);
    let bay = (size.x - panel * (bays + 1) as f32) / bays as f32;
    for i in 0..=bays {
        let x = -hx + (bay + panel) * i as f32;
        m.add(
            wood,
            &timber(
                v(x, 0.0, -hz),
                v(x + panel, carcass, hz),
                0.004,
                key(seed, i as u32),
            ),
        );
    }
    m.add(
        wood,
        &timber(
            v(-hx, carcass, -hz),
            v(hx, size.y, hz),
            0.008,
            key(seed, 20),
        ),
    );
    m.add(
        wood,
        &timber(
            v(-hx + panel, 0.0, -hz),
            v(hx - panel, plinth, hz - 0.02),
            0.004,
            key(seed, 21),
        ),
    );
    for (i, (a, b)) in boards(-hx + panel, hx - panel, board_count(size.x, 0.22, 1), 0.003)
        .into_iter()
        .enumerate()
    {
        m.add(
            Mat::OakDark,
            &timber(
                v(a, plinth, -hz),
                v(b, carcass, -hz + back),
                0.003,
                key(seed, 30 + i as u32),
            ),
        );
    }
    let levels = (((carcass - plinth) / 0.38).floor() as usize).max(1);
    let pitch = (carcass - plinth) / levels as f32;
    let front = hz - 0.015;
    let depth = size.z - back - 0.03;
    for b in 0..bays {
        let x0 = -hx + panel + (bay + panel) * b as f32;
        for l in 0..levels {
            let y = plinth + pitch * l as f32;
            m.add(
                wood,
                &timber(
                    v(x0, y, -hz + back),
                    v(x0 + bay, y + shelf, hz - 0.005),
                    0.004,
                    key(seed, 40) + l as u32,
                ),
            );
            let room = pitch - shelf;
            if room > 0.12 {
                let k = seed.wrapping_mul(97).wrapping_add((b * 16 + l) as u32);
                shelf_of_books(&mut m, x0, x0 + bay, y + shelf, room, front, depth, k);
            }
        }
    }
    m
}

/// Height of the dark plinth under each desk pedestal.
const DESK_PLINTH: f32 = 0.07;

/// The two boxes of the desk pedestal on side `s` (-1 or 1), as
/// `(min, max)` corners: the drawer carcass, then the plinth it stands on.
/// The plinth stands a centimetre proud at the inner side, the front and
/// the back, and ends flush with the desk's outer edge. The carcass starts
/// on top of the plinth, so no two faces share a plane and flicker.
fn desk_pedestal(hx: f32, hz: f32, under: f32, pw: f32, s: f32) -> [(Vec3, Vec3); 2] {
    let (x0, x1) = (s * hx, s * (hx - pw));
    let (xa, xb) = (x0.min(x1), x0.max(x1));
    [
        (v(xa, DESK_PLINTH, -hz + 0.02), v(xb, under, hz - 0.02)),
        (
            v(xa - 0.01 * s.max(0.0), 0.0, -hz + 0.01),
            v(xb - 0.01 * s.min(0.0), DESK_PLINTH, hz - 0.01),
        ),
    ]
}

/// A pedestal desk filling \`size\`: a top with a leather writing surface,
/// two drawer pedestals with brass knobs on both faces, a middle drawer
/// and a modesty board.
pub fn desk(size: Vec3, seed: u32) -> Model {
    let (hx, hz, top) = (size.x * 0.5, size.z * 0.5, size.y);
    let mut m = Model::default();
    let wood = wood(seed, 0);
    let thick = 0.04;
    let under = top - thick;
    for (i, (a, b)) in boards(-hz, hz, board_count(size.z, 0.25, 2), 0.003)
        .into_iter()
        .enumerate()
    {
        m.add(
            wood,
            &timber(
                v(-hx, under, a),
                v(hx, top - 0.002, b),
                0.005,
                key(seed, i as u32),
            ),
        );
    }
    m.add(
        Mat::Leather,
        &at(
            &rounded_box(
                v((hx - 0.15).max(0.02), 0.002, (hz - 0.12).max(0.02)),
                0.002,
                1,
                0.5,
            ),
            v(0.0, top - 0.002, 0.0),
        ),
    );
    let pw = (size.x * 0.3).min(0.5);
    let knob = lathe(
        &[
            p(0.0, 0.0),
            p(0.008, 0.0),
            p(0.008, 0.0),
            p(0.004, 0.004),
            p(0.011, 0.009),
            p(0.0, 0.012),
        ],
        8,
    );
    let drawers = boards(0.08, under - 0.02, board_count(under - 0.1, 0.2, 1), 0.02);
    for s in [-1.0, 1.0] {
        let [(lo, hi), (plo, phi)] = desk_pedestal(hx, hz, under, pw, s);
        let (xa, xb) = (lo.x, hi.x);
        m.add(wood, &timber(lo, hi, 0.006, key(seed, 5)));
        // A plinth standing a finger proud of the pedestal at the floor.
        m.add(Mat::OakDark, &timber(plo, phi, 0.006, key(seed, 9)));
        for f in [-1.0, 1.0] {
            let (z0, z1) = (f * (hz - 0.02), f * (hz - 0.012));
            for (i, (y0, y1)) in drawers.iter().enumerate() {
                m.add(
                    Mat::Oak,
                    &timber(
                        v(xa + 0.03, *y0, z0.min(z1)),
                        v(xb - 0.03, *y1, z0.max(z1)),
                        0.004,
                        key(seed, 6 + i as u32),
                    ),
                );
                let out =
                    Mat4::from_translation(v(f32::midpoint(xa, xb), f32::midpoint(*y0, *y1), z1))
                        * Mat4::from_rotation_x(f * FRAC_PI_2);
                m.add(Mat::Brass, &transformed(&knob, out));
            }
        }
    }
    let (ka, kb) = (-hx + pw, hx - pw);
    m.add(
        Mat::OakDark,
        &timber(
            v(ka, under * 0.35, -0.01),
            v(kb, under, 0.01),
            0.004,
            key(seed, 7),
        ),
    );
    for f in [-1.0, 1.0] {
        let (z0, z1) = (f * (hz - 0.03), f * (hz - 0.012));
        m.add(
            Mat::Oak,
            &timber(
                v(ka + 0.02, under - 0.1, z0.min(z1)),
                v(kb - 0.02, under - 0.01, z0.max(z1)),
                0.004,
                key(seed, 8),
            ),
        );
    }
    m
}

#[cfg(test)]
mod tests;
