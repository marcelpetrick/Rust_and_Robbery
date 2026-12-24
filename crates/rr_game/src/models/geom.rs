// SPDX-License-Identifier: GPL-3.0-or-later
//! Procedural mesh building blocks.
//!
//! Every builder returns plain [`MeshData`] (positions, normals, texture
//! coordinates, tangents and triangle indices), so tests can check the
//! geometry without an engine. Triangles wind counter-clockwise seen from
//! outside, like the box meshes of the level. Tangents follow the same
//! convention as [`crate::level::mesh::box_data`]: `w * cross(N, T)` points
//! towards -V, which is "up" in the painted normal maps.
//!
//! - [`lathe`]: a profile turned around the Y axis (candles, goblets, jars,
//!   barrels, helmets, heads).
//! - [`tube`]: a circle swept along a path (straps, handles, drips, limbs).
//! - [`rounded_box`]: a box with rounded edges (boots, buckles, fittings).
//! - [`board`]: a plank with smooth chamfered long edges (furniture).
//! - [`stud`]: a nail head or rivet.
//! - [`circle`]: a closed path for rings, rims and hoops.
//! - [`faceted`]: flat-shaded copy of a mesh (charcoal).
//! - [`extrude`]: a flat outline pushed into depth (key bits, cheese).
//! - [`card`]: a flat quad for flames, smoke and glints.

use crate::level::mesh::MeshData;
use bevy::math::{Mat3, Mat4, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_4, TAU};

/// Squared length below which a vector counts as zero.
const TINY: f32 = 1e-12;

/// Appends `other` to `data`, shifting its indices.
pub fn append(data: &mut MeshData, other: &MeshData) {
    let base = data.positions.len() as u32;
    data.positions.extend_from_slice(&other.positions);
    data.normals.extend_from_slice(&other.normals);
    data.uvs.extend_from_slice(&other.uvs);
    data.tangents.extend_from_slice(&other.tangents);
    data.indices.extend(other.indices.iter().map(|i| i + base));
}

/// All parts joined into one mesh.
pub fn merged<'a>(parts: impl IntoIterator<Item = &'a MeshData>) -> MeshData {
    let mut out = MeshData::default();
    for p in parts {
        append(&mut out, p);
    }
    out
}

/// The mesh moved by an affine transform. Normals use the inverse
/// transpose, a mirroring transform flips the winding, and tangents are
/// rebuilt.
pub fn transformed(data: &MeshData, m: Mat4) -> MeshData {
    let linear = Mat3::from_mat4(m);
    let normal_m = linear.inverse().transpose();
    let mut out = MeshData {
        positions: data
            .positions
            .iter()
            .map(|p| m.transform_point3(Vec3::from_array(*p)).to_array())
            .collect(),
        normals: data
            .normals
            .iter()
            .map(|n| {
                (normal_m * Vec3::from_array(*n))
                    .normalize_or(Vec3::Y)
                    .to_array()
            })
            .collect(),
        uvs: data.uvs.clone(),
        tangents: Vec::new(),
        indices: data.indices.clone(),
    };
    if linear.determinant() < 0.0 {
        for tri in out.indices.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
    compute_tangents(&mut out);
    out
}

/// Rebuilds tangents from the texture coordinates of each triangle.
///
/// The tangent follows +U; the sign in `w` makes `w * cross(N, T)` point
/// along -V. Vertices whose triangles have no usable texture direction get
/// any tangent perpendicular to their normal.
pub fn compute_tangents(data: &mut MeshData) {
    let count = data.positions.len();
    let mut along_u = vec![Vec3::ZERO; count];
    let mut along_v = vec![Vec3::ZERO; count];
    for tri in data.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| i as usize);
        let pa = Vec3::from_array(data.positions[a]);
        let e1 = Vec3::from_array(data.positions[b]) - pa;
        let e2 = Vec3::from_array(data.positions[c]) - pa;
        let ua = Vec2::from_array(data.uvs[a]);
        let d1 = Vec2::from_array(data.uvs[b]) - ua;
        let d2 = Vec2::from_array(data.uvs[c]) - ua;
        let det = d1.perp_dot(d2);
        if det.abs() < 1e-12 {
            continue;
        }
        let tu = (e1 * d2.y - e2 * d1.y) / det;
        let tv = (e2 * d1.x - e1 * d2.x) / det;
        for i in [a, b, c] {
            along_u[i] += tu;
            along_v[i] += tv;
        }
    }
    data.tangents = (0..count)
        .map(|i| {
            let n = Vec3::from_array(data.normals[i]);
            let t = (along_u[i] - n * n.dot(along_u[i]))
                .try_normalize()
                .unwrap_or_else(|| n.any_orthonormal_vector());
            let w = if n.cross(t).dot(along_v[i]) <= 0.0 {
                1.0
            } else {
                -1.0
            };
            [t.x, t.y, t.z, w]
        })
        .collect();
}

/// Metres of surface per unit of texture coordinate along U and along V,
/// each averaged over the triangles weighted by their area. Triangles
/// whose texture coordinates do not span an area are left out; a mesh
/// without any gives zero.
pub fn uv_scale(data: &MeshData) -> Vec2 {
    let mut sum = Vec2::ZERO;
    let mut area = 0.0;
    for tri in data.indices.as_chunks::<3>().0 {
        let Some((tu, tv, a)) = uv_frame(data, *tri) else {
            continue;
        };
        sum += Vec2::new(tu.length(), tv.length()) * a;
        area += a;
    }
    if area > 0.0 { sum / area } else { Vec2::ZERO }
}

/// The world directions of +U and +V on one triangle, in metres per unit
/// (see [`compute_tangents`]), and its area; `None` when the texture
/// coordinates or the positions span no area.
pub fn uv_frame(data: &MeshData, tri: [u32; 3]) -> Option<(Vec3, Vec3, f32)> {
    let [a, b, c] = tri.map(|i| i as usize);
    let pa = Vec3::from_array(data.positions[a]);
    let e1 = Vec3::from_array(data.positions[b]) - pa;
    let e2 = Vec3::from_array(data.positions[c]) - pa;
    let ua = Vec2::from_array(data.uvs[a]);
    let d1 = Vec2::from_array(data.uvs[b]) - ua;
    let d2 = Vec2::from_array(data.uvs[c]) - ua;
    let det = d1.perp_dot(d2);
    let area = e1.cross(e2).length() * 0.5;
    if det.abs() < 1e-12 || area < 1e-12 {
        return None;
    }
    Some((
        (e1 * d2.y - e2 * d1.y) / det,
        (e2 * d1.x - e1 * d2.x) / det,
        area,
    ))
}

/// Rescales the texture coordinates so that one unit spans `tile` metres
/// along U and along V, on average over the mesh (see [`uv_scale`]), and
/// rebuilds the tangents. For meshes whose builders give coordinates in
/// `0..=1` (lathes, tubes, rings) whatever their size. Where U runs round
/// a part, its seam then meets only when [`whole_repeats`] follows.
pub fn fit_uvs(data: &mut MeshData, tile: f32) {
    let scale = uv_scale(data);
    for uv in &mut data.uvs {
        *uv = [uv[0] * scale.x / tile, uv[1] * scale.y / tile];
    }
    compute_tangents(data);
}

/// Stretches texture axis `axis` (0 for U, 1 for V) so that it ends on a
/// whole number of `period` units, at least one; the coordinates on it are
/// taken to start at zero. Where a mesh closes on that axis (round a
/// lathe, tube or ellipsoid, along a ring), its texture then meets itself
/// at the seam when it repeats every `period` units. Stretching one axis
/// keeps the directions of the tangents.
pub fn whole_repeats(data: &mut MeshData, axis: usize, period: f32) {
    let span = data.uvs.iter().map(|uv| uv[axis]).fold(0.0, f32::max);
    let whole = (span / period).round().max(1.0) * period;
    let k = whole / span.max(f32::EPSILON);
    for uv in &mut data.uvs {
        uv[axis] *= k;
    }
}

/// Rebuilds smooth normals from the faces, welding vertices that share a
/// position (so texture seams do not show as creases).
pub fn smooth_normals(data: &mut MeshData) {
    let mut sums: HashMap<[i64; 3], Vec3> = HashMap::new();
    for tri in data.indices.as_chunks::<3>().0 {
        let p = |k: usize| Vec3::from_array(data.positions[tri[k] as usize]);
        let face = (p(1) - p(0)).cross(p(2) - p(0));
        for &i in tri {
            *sums
                .entry(weld_key(data.positions[i as usize]))
                .or_default() += face;
        }
    }
    data.normals = data
        .positions
        .iter()
        .map(|p| {
            sums.get(&weld_key(*p))
                .copied()
                .unwrap_or(Vec3::Y)
                .normalize_or(Vec3::Y)
                .to_array()
        })
        .collect();
}

/// Rebuilds normals smoothing only across edges where neighbouring faces
/// meet at less than `crease` radians, so curved runs of flat facets
/// (an extruded arc) shade round while real corners stay sharp. Faces
/// are weighted by area and meet where their vertices share a position.
pub fn smooth_normals_creased(data: &mut MeshData, crease: f32) {
    let tris = data.indices.as_chunks::<3>().0;
    let face: Vec<Vec3> = tris
        .iter()
        .map(|t| {
            let p = |k: usize| Vec3::from_array(data.positions[t[k] as usize]);
            (p(1) - p(0)).cross(p(2) - p(0))
        })
        .collect();
    let mut around: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (f, t) in tris.iter().enumerate() {
        for &i in t {
            around
                .entry(weld_key(data.positions[i as usize]))
                .or_default()
                .push(f);
        }
    }
    let limit = crease.cos();
    let mut sums = vec![Vec3::ZERO; data.positions.len()];
    for (f, t) in tris.iter().enumerate() {
        let own = face[f].normalize_or(Vec3::Y);
        for &i in t {
            let near = &around[&weld_key(data.positions[i as usize])];
            sums[i as usize] += near
                .iter()
                .map(|&g| face[g])
                .filter(|n| n.normalize_or(Vec3::Y).dot(own) >= limit)
                .sum::<Vec3>();
        }
    }
    for (n, sum) in data.normals.iter_mut().zip(sums) {
        if let Some(unit) = sum.try_normalize() {
            *n = unit.to_array();
        }
    }
    compute_tangents(data);
}

/// Position rounded to 0.01 mm, for welding.
pub fn weld_key(p: [f32; 3]) -> [i64; 3] {
    p.map(|c| (f64::from(c) * 1e5).round() as i64)
}

/// Outward 2D normal of a profile at point `i` (`x` radius, `y` height).
/// A point repeated twice in a row makes a sharp crease there.
fn profile_normal(profile: &[Vec2], i: usize) -> Vec2 {
    let p = profile[i];
    let incoming = (i > 0)
        .then(|| p - profile[i - 1])
        .filter(|d| d.length_squared() > TINY);
    let outgoing = profile
        .get(i + 1)
        .map(|next| *next - p)
        .filter(|d| d.length_squared() > TINY);
    let along = match (incoming, outgoing) {
        (Some(a), Some(b)) => a.normalize() + b.normalize(),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => Vec2::Y,
    };
    Vec2::new(along.y, -along.x).normalize_or(Vec2::X)
}

/// Turns a profile of `(radius, height)` points around the Y axis.
///
/// Profiles run from the bottom to the top; a closed solid starts and ends
/// on the axis (radius 0). Repeat a point to get a sharp edge. `U` runs once
/// around (the seam column is doubled), `V` along the profile by length,
/// both in `0..=1`.
pub fn lathe(profile: &[Vec2], segments: u32) -> MeshData {
    let segments = segments.max(3);
    let mut lengths = vec![0.0_f32; profile.len()];
    for i in 1..profile.len() {
        lengths[i] = lengths[i - 1] + profile[i].distance(profile[i - 1]);
    }
    let total = lengths.last().copied().unwrap_or(0.0).max(1e-6);
    let mut data = MeshData::default();
    let ring = segments + 1;
    for (i, p) in profile.iter().enumerate() {
        let n2 = profile_normal(profile, i);
        for j in 0..ring {
            let u = j as f32 / segments as f32;
            let (sin, cos) = (u * TAU).sin_cos();
            data.positions.push([p.x * cos, p.y, p.x * sin]);
            data.normals.push([n2.x * cos, n2.y, n2.x * sin]);
            data.uvs.push([u, lengths[i] / total]);
            data.tangents.push([-sin, 0.0, cos, 1.0]);
        }
    }
    for i in 0..profile.len().saturating_sub(1) as u32 {
        for j in 0..segments {
            let a = i * ring + j;
            let b = a + 1;
            let c = a + ring;
            let d = c + 1;
            data.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    data
}

/// A lathe whose radius is scaled by `warp(angle, v)` (angle in radians,
/// `v` along the profile in `0..=1`), with normals rebuilt. Gives melted
/// candle tops, sagging sacks and lumpy bread.
pub fn lathe_warped(profile: &[Vec2], segments: u32, warp: impl Fn(f32, f32) -> f32) -> MeshData {
    let mut data = lathe(profile, segments);
    for (p, uv) in data.positions.iter_mut().zip(&data.uvs) {
        let k = warp(uv[0] * TAU, uv[1]);
        p[0] *= k;
        p[2] *= k;
    }
    smooth_normals(&mut data);
    compute_tangents(&mut data);
    data
}

/// Profile of a sphere of radius 1 from the south to the north pole.
pub fn sphere_profile(rings: u32) -> Vec<Vec2> {
    let rings = rings.max(2);
    (0..=rings)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / rings as f32;
            // sin(PI) is a hair below zero in f32; a negative radius would
            // turn the pole triangles inside out.
            Vec2::new(a.sin().max(0.0), -a.cos())
        })
        .collect()
}

/// An ellipsoid with these radii, centred on the origin.
pub fn ellipsoid(radii: Vec3, rings: u32, segments: u32) -> MeshData {
    transformed(
        &lathe(&sphere_profile(rings), segments),
        Mat4::from_scale(radii),
    )
}

/// Sweeps a circle along `path`, its radius given by `radius(t)` for `t`
/// in `0..=1` along the path. With `caps` the ends are closed with flat
/// discs. Frames are carried along the path without twisting.
pub fn tube(path: &[Vec3], radius: impl Fn(f32) -> f32, sides: u32, caps: bool) -> MeshData {
    sweep(
        path,
        &radius,
        sides,
        if caps { Ends::Capped } else { Ends::Open },
    )
}

/// A [`tube`] along a closed `path` whose last point repeats the first,
/// such as a [`circle`]: a ring without a seam, in any plane or out of
/// it (a turn left after going round is spread over the rings). The ring at the joint
/// stands square to the path through it, and the last ring repeats the
/// first, so the two ends meet exactly.
pub fn tube_loop(path: &[Vec3], radius: impl Fn(f32) -> f32, sides: u32) -> MeshData {
    sweep(path, &radius, sides, Ends::Closed)
}

/// How the ends of a swept tube finish.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// Left open.
    Open,
    /// Closed with flat discs.
    Capped,
    /// Joined to each other: the path is a loop.
    Closed,
}

/// The tube builder behind [`tube`] and [`tube_loop`].
fn sweep(path: &[Vec3], radius: &dyn Fn(f32) -> f32, sides: u32, ends: Ends) -> MeshData {
    let sides = sides.max(3);
    let n = path.len();
    let mut data = MeshData::default();
    if n < 2 {
        return data;
    }
    let mut lengths = vec![0.0_f32; n];
    for i in 1..n {
        lengths[i] = lengths[i - 1] + path[i].distance(path[i - 1]);
    }
    let total = lengths[n - 1].max(1e-6);
    let mut tangents: Vec<Vec3> = (0..n)
        .map(|i| (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y))
        .collect();
    if ends == Ends::Closed {
        // The first point is also the last: its tangent runs from the point
        // before the joint to the one after it, at both ends.
        tangents[0] = (path[1] - path[n - 2]).normalize_or(Vec3::Y);
        tangents[n - 1] = tangents[0];
    }
    // Parallel transport: each ring's frame is the one before it, turned
    // by the arc from the old tangent to the new one, so nothing drifts.
    let mut frames = Vec::with_capacity(n);
    let mut side = tangents[0].any_orthonormal_vector();
    for i in 0..n {
        if i > 0 {
            side = Quat::from_rotation_arc(tangents[i - 1], tangents[i]) * side;
            side = (side - tangents[i] * side.dot(tangents[i])).normalize_or(side);
        }
        frames.push((side, tangents[i].cross(side)));
    }
    if ends == Ends::Closed {
        // A loop that leaves its plane comes back turned: spread the turn
        // over the rings so the last ring meets the first.
        let (s0, u0) = frames[0];
        let back = frames[n - 1].0;
        let twist = back.dot(u0).atan2(back.dot(s0));
        for (i, frame) in frames.iter_mut().enumerate() {
            let (sin, cos) = (-twist * lengths[i] / total).sin_cos();
            let (s, u) = *frame;
            *frame = (s * cos + u * sin, u * cos - s * sin);
        }
    }
    let ring = sides + 1;
    let mut rings = Vec::with_capacity(n);
    for i in 0..n {
        let (side, up) = frames[i];
        let r = radius(lengths[i] / total);
        for j in 0..ring {
            let u = j as f32 / sides as f32;
            let (sin, cos) = (u * TAU).sin_cos();
            let dir = side * cos + up * sin;
            data.positions.push((path[i] + dir * r).to_array());
            data.normals.push(dir.to_array());
            data.uvs.push([u, lengths[i] / total]);
        }
        rings.push((side, up));
    }
    if ends == Ends::Closed {
        // Weld the last ring onto the first; only its texture row differs.
        let (first, last) = (0..ring as usize, (n - 1) * ring as usize);
        data.positions.copy_within(first.clone(), last);
        data.normals.copy_within(first, last);
    }
    for i in 0..(n as u32 - 1) {
        for j in 0..sides {
            let here = i * ring + j;
            let next = here + ring;
            data.indices
                .extend_from_slice(&[here, here + 1, next, here + 1, next + 1, next]);
        }
    }
    if ends == Ends::Capped {
        for (end, outward) in [(0, -tangents[0]), (n - 1, tangents[n - 1])] {
            let (s, u) = rings[end];
            let r = radius(lengths[end] / total);
            let centre = data.positions.len() as u32;
            data.positions.push(path[end].to_array());
            data.normals.push(outward.to_array());
            data.uvs.push([0.5, 0.5]);
            for j in 0..sides {
                let (sin, cos) = (j as f32 / sides as f32 * TAU).sin_cos();
                data.positions
                    .push((path[end] + (s * cos + u * sin) * r).to_array());
                data.normals.push(outward.to_array());
                data.uvs.push([0.5 + 0.5 * cos, 0.5 + 0.5 * sin]);
            }
            for j in 0..sides {
                let here = centre + 1 + j;
                let next = centre + 1 + (j + 1) % sides;
                if end == 0 {
                    data.indices.extend_from_slice(&[centre, next, here]);
                } else {
                    data.indices.extend_from_slice(&[centre, here, next]);
                }
            }
        }
    }
    compute_tangents(&mut data);
    data
}

/// Points of a quadratic Bézier curve from `a` to `c` bending towards `b`.
pub fn bezier(a: Vec3, b: Vec3, c: Vec3, steps: u32) -> Vec<Vec3> {
    let steps = steps.max(1);
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + c * t * t
        })
        .collect()
}

/// Coordinates along one axis of a rounded box: the flat middle and
/// `bevel` steps on each side whose projection spreads evenly over the arc.
fn rounded_axis(half: f32, radius: f32, bevel: u32) -> Vec<f32> {
    let inner = half - radius;
    let mut out: Vec<f32> = (0..=bevel)
        .rev()
        .map(|k| -inner - radius * (FRAC_PI_4 * k as f32 / bevel as f32).tan())
        .collect();
    out.extend((0..=bevel).map(|k| inner + radius * (FRAC_PI_4 * k as f32 / bevel as f32).tan()));
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

/// One face of a box: outward normal, +U and +V directions.
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
    (Vec3::Z, Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::X, Vec3::Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z),
];

/// A box with these half extents whose edges are rounded with `radius`
/// (clamped to the smallest half extent) in `bevel` steps. Texture
/// coordinates are the face position in metres divided by `tile`.
pub fn rounded_box(half: Vec3, radius: f32, bevel: u32, tile: f32) -> MeshData {
    let bevel = bevel.max(1);
    let radius = radius.clamp(0.0, half.min_element());
    let inner = half - Vec3::splat(radius);
    let mut data = MeshData::default();
    for (n, u_dir, v_dir) in FACES {
        let us = rounded_axis(half.dot(u_dir.abs()), radius, bevel);
        let vs = rounded_axis(half.dot(v_dir.abs()), radius, bevel);
        let base = data.positions.len() as u32;
        for v in &vs {
            for u in &us {
                let on_box = n * half.dot(n.abs()) + u_dir * *u + v_dir * *v;
                let core = on_box.clamp(-inner, inner);
                let dir = (on_box - core).normalize_or(n);
                let p = core + dir * radius;
                data.positions.push(p.to_array());
                data.normals.push(dir.to_array());
                data.uvs.push([p.dot(u_dir) / tile, p.dot(v_dir) / tile]);
            }
        }
        let width = us.len() as u32;
        for row in 0..vs.len() as u32 - 1 {
            for col in 0..width - 1 {
                let here = base + row * width + col;
                let below = here + width;
                // U x V points into the box on every face of the table.
                data.indices.extend_from_slice(&[
                    here,
                    below,
                    here + 1,
                    here + 1,
                    below,
                    below + 1,
                ]);
            }
        }
    }
    compute_tangents(&mut data);
    data
}

/// A plank or beam along X: a box with these half extents whose four long
/// edges are chamfered by `bevel` and shaded smooth, so they catch the
/// light like worn, rounded arrises; the sawn ends stay square. `bevel` is
/// at least 0.1 mm and at most 0.45 of the smaller half extent across
/// (which wins for foil-thin plates). Texture
/// U runs along X, V across each long face; both are metres divided by
/// `tile`. Always 28 triangles, a quarter of a [`rounded_box`].
pub fn board(half: Vec3, bevel: f32, tile: f32) -> MeshData {
    let b = bevel.max(1e-4).min(0.45 * half.y.min(half.z));
    let (hy, hz) = (half.y, half.z);
    // Corners of the cross-section as (y, z), counter-clockwise about +X,
    // from the top face next to its +Z chamfer. Odd sides (from corner j
    // to j + 1) are the faces, even ones the chamfers.
    let ring = [
        Vec2::new(hy, hz - b),
        Vec2::new(hy - b, hz),
        Vec2::new(-hy + b, hz),
        Vec2::new(-hy, hz - b),
        Vec2::new(-hy, -hz + b),
        Vec2::new(-hy + b, -hz),
        Vec2::new(hy - b, -hz),
        Vec2::new(hy, -hz + b),
    ];
    let at = |c: Vec2, x: f32| Vec3::new(x, c.x, c.y);
    let along = |j: usize| (at(ring[(j + 1) % 8], 0.0) - at(ring[j], 0.0)).normalize();
    let normal = |j: usize| along(j).cross(Vec3::X);
    let mut data = MeshData::default();
    for j in 0..8 {
        // A chamfer takes the normals (and texture directions) of the faces
        // on either side, so it shades like a rounded edge.
        let (before, after) = if j % 2 == 1 {
            (j, j)
        } else {
            ((j + 7) % 8, j + 1)
        };
        let base = data.positions.len() as u32;
        for (corner, side) in [(ring[j], before), (ring[(j + 1) % 8], after)] {
            for x in [-half.x, half.x] {
                let q = at(corner, x);
                data.positions.push(q.to_array());
                data.normals.push(normal(side).to_array());
                data.uvs.push([x / tile, q.dot(along(side)) / tile]);
            }
        }
        data.indices
            .extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    for (x, n, u_dir) in [
        (half.x, Vec3::X, Vec3::NEG_Z),
        (-half.x, Vec3::NEG_X, Vec3::Z),
    ] {
        let base = data.positions.len() as u32;
        for corner in ring {
            let q = at(corner, x);
            data.positions.push(q.to_array());
            data.normals.push(n.to_array());
            data.uvs.push([q.dot(u_dir) / tile, -q.y / tile]);
        }
        for k in 1..7 {
            // The ring turns counter-clockwise about +X: reverse it on -X.
            let (b1, b2) = if x > 0.0 { (k, k + 1) } else { (k + 1, k) };
            data.indices
                .extend_from_slice(&[base, base + b1, base + b2]);
        }
    }
    compute_tangents(&mut data);
    data
}

/// A forged nail head or rivet: a frustum of `sides` sides, `radius` at
/// its foot on `y = 0` and a flat top at `height` half as wide. The foot is
/// open, as it sits on the wood. `3 * sides - 2` triangles.
pub fn stud(radius: f32, height: f32, sides: u32) -> MeshData {
    let sides = sides.max(3);
    let top = radius * 0.5;
    let mut data = MeshData::default();
    for j in 0..=sides {
        let u = j as f32 / sides as f32;
        let (sin, cos) = (u * TAU).sin_cos();
        let n = Vec3::new(cos * height, radius - top, sin * height).normalize();
        for (r, y) in [(radius, 0.0), (top, height)] {
            data.positions.push([r * cos, y, r * sin]);
            data.normals.push(n.to_array());
            data.uvs.push([u, y / height.max(1e-6)]);
        }
    }
    for j in 0..sides {
        let (b0, t0, b1, t1) = (2 * j, 2 * j + 1, 2 * j + 2, 2 * j + 3);
        data.indices.extend_from_slice(&[b0, t0, b1, b1, t0, t1]);
    }
    let cap = data.positions.len() as u32;
    for j in 0..sides {
        let (sin, cos) = (j as f32 / sides as f32 * TAU).sin_cos();
        data.positions.push([top * cos, height, top * sin]);
        data.normals.push([0.0, 1.0, 0.0]);
        data.uvs.push([0.5 + 0.5 * cos, 0.5 + 0.5 * sin]);
    }
    for k in 1..sides - 1 {
        data.indices.extend_from_slice(&[cap, cap + k + 1, cap + k]);
    }
    compute_tangents(&mut data);
    data
}

/// `steps` + 1 points of a closed circle of `radius` around the Y axis at
/// height `y`; the last point repeats the first, so a [`tube_loop`] along
/// it closes into a ring without a seam.
pub fn circle(radius: f32, y: f32, steps: u32) -> Vec<Vec3> {
    let steps = steps.max(3);
    (0..=steps)
        .map(|k| {
            let (sin, cos) = (k as f32 / steps as f32 * TAU).sin_cos();
            Vec3::new(radius * cos, y, radius * sin)
        })
        .collect()
}

/// The mesh with every triangle on its own vertices and normal, so it
/// shades in flat facets (charcoal, rough stone). Triangles without area,
/// such as those at the poles of a lathe, are dropped.
pub fn faceted(data: &MeshData) -> MeshData {
    let mut out = MeshData::default();
    for tri in data.indices.as_chunks::<3>().0 {
        let p = |k: usize| Vec3::from_array(data.positions[tri[k] as usize]);
        let face = (p(1) - p(0)).cross(p(2) - p(0));
        if face.length_squared() < TINY {
            continue;
        }
        let n = face.normalize();
        for &i in tri {
            out.indices.push(out.positions.len() as u32);
            out.positions.push(data.positions[i as usize]);
            out.normals.push(n.to_array());
            out.uvs.push(data.uvs[i as usize]);
        }
    }
    compute_tangents(&mut out);
    out
}

/// Signed area of a closed outline (positive when counter-clockwise).
pub fn signed_area(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        * 0.5
}

/// True when `p` lies inside or on the triangle `a b c` (counter-clockwise).
fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    (b - a).perp_dot(p - a) >= 0.0
        && (c - b).perp_dot(p - b) >= 0.0
        && (a - c).perp_dot(p - c) >= 0.0
}

/// Splits a simple counter-clockwise polygon into triangles by ear clipping.
pub fn triangulate(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut out = Vec::new();
    // Every pass removes one corner, so this ends.
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let (ia, ib, ic) = (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
            let (a, b, c) = (outline[ia], outline[ib], outline[ic]);
            (b - a).perp_dot(c - b) > 0.0
                && !left
                    .iter()
                    .filter(|&&o| o != ia && o != ib && o != ic)
                    .any(|&o| in_triangle(outline[o], a, b, c))
        });
        let k = ear.unwrap_or(0);
        out.push([left[(k + n - 1) % n], left[k], left[(k + 1) % n]]);
        left.remove(k);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

/// Pushes a flat outline (in the XY plane) into a prism from `z = -depth/2`
/// to `z = +depth/2`. The outline may be concave and run either way round.
/// Texture coordinates are positions divided by `tile`.
pub fn extrude(outline: &[Vec2], depth: f32, tile: f32) -> MeshData {
    let mut pts = outline.to_vec();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let half = depth * 0.5;
    let mut data = MeshData::default();
    let tris = triangulate(&pts);
    for (z, normal) in [(half, Vec3::Z), (-half, Vec3::NEG_Z)] {
        let base = data.positions.len() as u32;
        for p in &pts {
            data.positions.push([p.x, p.y, z]);
            data.normals.push(normal.to_array());
            data.uvs.push([p.x / tile, -p.y / tile]);
        }
        for t in &tris {
            let [a, b, c] = t.map(|i| base + i as u32);
            if z > 0.0 {
                data.indices.extend_from_slice(&[a, b, c]);
            } else {
                data.indices.extend_from_slice(&[a, c, b]);
            }
        }
    }
    let mut run = 0.0;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let edge = b - a;
        let out = Vec3::new(edge.y, -edge.x, 0.0).normalize_or(Vec3::X);
        let base = data.positions.len() as u32;
        let len = edge.length();
        for (p, along) in [(a, run), (b, run + len)] {
            for z in [half, -half] {
                data.positions.push([p.x, p.y, z]);
                data.normals.push(out.to_array());
                data.uvs.push([along / tile, -z / tile]);
            }
        }
        run += len;
        // a_front, a_back, b_front, b_back.
        let [af, ab, bf, bb] = [base, base + 1, base + 2, base + 3];
        data.indices.extend_from_slice(&[ab, bb, bf, ab, bf, af]);
    }
    compute_tangents(&mut data);
    data
}

/// A flat quad in the XY plane facing +Z: `width` wide, from `y = 0` to
/// `y = height`, with texture coordinates `0..=1` (V down the quad).
pub fn card(width: f32, height: f32) -> MeshData {
    let w = width * 0.5;
    let mut data = MeshData {
        positions: vec![
            [-w, 0.0, 0.0],
            [w, 0.0, 0.0],
            [w, height, 0.0],
            [-w, height, 0.0],
        ],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        tangents: Vec::new(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    compute_tangents(&mut data);
    data
}

/// `count` cards crossed around the Y axis, for flames seen from anywhere.
pub fn crossed_cards(width: f32, height: f32, count: u32) -> MeshData {
    let one = card(width, height);
    let parts: Vec<MeshData> = (0..count.max(1))
        .map(|k| {
            let angle = std::f32::consts::PI * k as f32 / count.max(1) as f32;
            transformed(&one, Mat4::from_rotation_y(angle))
        })
        .collect();
    merged(&parts)
}

#[cfg(test)]
pub(crate) mod tests;
