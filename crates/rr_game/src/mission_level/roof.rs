// SPDX-License-Identifier: GPL-3.0-or-later
//! Rolled seams of the lead roofs.
//!
//! An old lead roof is laid in flat sheets, and two sheets meet over a
//! wooden roll: a low, round ridge every 0.7 m or so. [`plan`] lays the
//! rolls along X over every slab drawn as [`Look::Lead`], on one pitch for
//! the whole roof, and keeps them clear of the roof's edges, of everything
//! that stands on it (the skylight's frame, the chimney, props) and of the
//! items lying on it. [`seams_mesh`] builds them as one mesh.
//!
//! They are drawn only: no collider, ladder, floor zone or light, and no
//! save holds them, so footing, footsteps, the walk grid, the light gem
//! and the guards stay as they were.

use super::look::Look;
use super::scene::SceneBox;
use crate::collision::Aabb;
use crate::level::mesh::MeshData;
use crate::models::geom::compute_tangents;
use bevy::math::{Mat3, Quat, Vec2, Vec3};

/// Distance aimed at between two rolls, in metres.
pub const SEAM_PITCH: f32 = 0.7;
/// Height of a roll's top over the sheets.
pub const SEAM_HEIGHT: f32 = 0.035;
/// Radius of a roll's round.
pub const SEAM_RADIUS: f32 = 0.022;
/// How far a roll's round reaches below the sheets, so no gap shows.
pub const SEAM_SINK: f32 = 0.002;
/// Gap between a roll and the roof's edge or anything on the roof.
pub const SEAM_CLEAR: f32 = 0.1;
/// Shortest roll worth drawing.
pub const SEAM_SHORTEST: f32 = 0.3;
/// Half the footprint an item on the roof keeps clear: an arrow bundle
/// lies along X and is 0.76 m long; nothing that lies about is wider
/// than 0.2 m.
pub const ITEM_FOOTPRINT: Vec3 = Vec3::new(0.4, 0.3, 0.1);
/// Facets of a roll's round, over its two upright sides.
const SEAM_SIDES: usize = 6;
/// Points of a roll's outline: the foot of each side and the round.
const PROFILE: usize = SEAM_SIDES + 3;
/// Triangles of one roll: two for each facet of its outline, and two end
/// caps of the outline less two each.
pub const SEAM_TRIANGLES: usize = 2 * (PROFILE - 1) + 2 * (PROFILE - 2);

/// One straight roll along X on the top of a lead roof.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seam {
    /// Height of the sheets it lies on.
    pub y: f32,
    /// Where it runs across Z.
    pub z: f32,
    /// West end.
    pub x0: f32,
    /// East end.
    pub x1: f32,
}

impl Seam {
    /// Half the width of the roll at its widest.
    pub const HALF_WIDTH: f32 = SEAM_RADIUS;
}

/// The rolls of every lead roof among `boxes`, clear of `covers` (props
/// and door swings, already grown) and of the `items` lying there.
pub fn plan(boxes: &[SceneBox], covers: &[Aabb], items: &[Vec3]) -> Vec<Seam> {
    let sheets: Vec<Aabb> = boxes
        .iter()
        .filter(|b| is_lead(b))
        .map(SceneBox::aabb)
        .collect();
    let mut tops: Vec<f32> = sheets.iter().map(|s| s.max.y).collect();
    tops.sort_by(f32::total_cmp);
    tops.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut out = Vec::new();
    for y in tops {
        let roof: Vec<Aabb> = sheets
            .iter()
            .filter(|s| (s.max.y - y).abs() < 1e-3)
            .copied()
            .collect();
        let in_way = obstacles(boxes, covers, items, y);
        let z0 = roof.iter().map(|r| r.min.z).fold(f32::MAX, f32::min);
        let z1 = roof.iter().map(|r| r.max.z).fold(f32::MIN, f32::max);
        // One pitch for the whole roof, so the sheets are all one width.
        let n = ((z1 - z0) / SEAM_PITCH).round().max(1.0) as usize;
        let pitch = (z1 - z0) / n as f32;
        for k in 1..n {
            let z = z0 + pitch * k as f32;
            for (x0, x1) in runs(&roof, &in_way, z) {
                out.push(Seam { y, z, x0, x1 });
            }
        }
    }
    out
}

/// What stands or lies on a roof whose sheets are at `y`: every box that
/// is not one of its sheets, grown by [`SEAM_CLEAR`]; the `covers` as they
/// are; and the footprint of each item lying there.
fn obstacles(boxes: &[SceneBox], covers: &[Aabb], items: &[Vec3], y: f32) -> Vec<Aabb> {
    let on_roof = |b: &Aabb| b.min.y < y + SEAM_HEIGHT && b.max.y > y + 1e-3;
    let grow = |b: &Aabb| Aabb {
        min: b.min - Vec3::new(SEAM_CLEAR, 0.0, SEAM_CLEAR),
        max: b.max + Vec3::new(SEAM_CLEAR, 0.0, SEAM_CLEAR),
    };
    let solids = boxes
        .iter()
        .filter(|b| !is_lead(b))
        .map(bounds)
        .filter(on_roof)
        .map(|b| grow(&b));
    let props = covers.iter().copied().filter(on_roof);
    let lying = items
        .iter()
        .map(|p| Aabb::from_center(*p, ITEM_FOOTPRINT))
        .filter(on_roof)
        .map(|b| grow(&b));
    solids.chain(props).chain(lying).collect()
}

/// The space a box takes, turned or not.
fn bounds(b: &SceneBox) -> Aabb {
    if b.rotation == Quat::IDENTITY {
        return b.aabb();
    }
    let m = Mat3::from_quat(b.rotation);
    let reach = Vec3::new(
        m.row(0).abs().dot(b.half),
        m.row(1).abs().dot(b.half),
        m.row(2).abs().dot(b.half),
    );
    Aabb::from_center(b.center, reach)
}

/// The stretches along X of the roll at `z`: over the sheets of `roof`,
/// [`SEAM_CLEAR`] short of their edges, and out of the way of `in_way`.
fn runs(roof: &[Aabb], in_way: &[Aabb], z: f32) -> Vec<(f32, f32)> {
    let mut spans: Vec<(f32, f32)> = roof
        .iter()
        .filter(|r| r.min.z <= z && r.max.z >= z)
        .map(|r| (r.min.x, r.max.x))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (a, b) in spans {
        match merged.last_mut() {
            Some(last) if a <= last.1 + 1e-3 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    let mut free: Vec<(f32, f32)> = merged
        .into_iter()
        .map(|(a, b)| (a + SEAM_CLEAR, b - SEAM_CLEAR))
        .collect();
    let hw = Seam::HALF_WIDTH;
    for o in in_way
        .iter()
        .filter(|o| o.min.z < z + hw && o.max.z > z - hw)
    {
        free = free
            .into_iter()
            .flat_map(|(a, b)| {
                let west = (a, b.min(o.min.x));
                let east = (a.max(o.max.x), b);
                [west, east]
            })
            .filter(|(a, b)| b > a)
            .collect();
    }
    free.retain(|(a, b)| b - a >= SEAM_SHORTEST);
    free
}

/// The outline of a roll across it, from its south foot over the round
/// to its north foot: each point as (z, y) from the roll's line on the
/// sheets, with its outward normal.
fn profile() -> [(Vec2, Vec2); PROFILE] {
    let centre = SEAM_HEIGHT - SEAM_RADIUS;
    let mut out = [(Vec2::ZERO, Vec2::ZERO); PROFILE];
    out[0] = (Vec2::new(SEAM_RADIUS, -SEAM_SINK), Vec2::X);
    for (i, p) in out.iter_mut().enumerate().skip(1).take(SEAM_SIDES + 1) {
        let a = std::f32::consts::PI * (i - 1) as f32 / SEAM_SIDES as f32;
        let n = Vec2::new(a.cos(), a.sin());
        *p = (Vec2::new(0.0, centre) + n * SEAM_RADIUS, n);
    }
    out[PROFILE - 1] = (Vec2::new(-SEAM_RADIUS, -SEAM_SINK), Vec2::NEG_X);
    out
}

/// One mesh for all `seams`, its texture repeating every `tile` metres.
pub fn seams_mesh(seams: &[Seam], tile: f32) -> MeshData {
    let mut data = MeshData::default();
    let outline = profile();
    for s in seams {
        roll(&mut data, s, &outline, tile);
    }
    compute_tangents(&mut data);
    data
}

/// Adds the round and the two end caps of roll `s`.
fn roll(data: &mut MeshData, s: &Seam, outline: &[(Vec2, Vec2); PROFILE], tile: f32) {
    let at = |x: f32, p: Vec2| [x, s.y + p.y, s.z + p.x];
    // The round: each outline point at both ends, the texture along the
    // roll and around it.
    let base = data.positions.len() as u32;
    let mut around = 0.0;
    for (i, (p, n)) in outline.iter().enumerate() {
        if i > 0 {
            around += p.distance(outline[i - 1].0);
        }
        for x in [s.x0, s.x1] {
            data.positions.push(at(x, *p));
            data.normals.push([0.0, n.y, n.x]);
            data.uvs.push([x / tile, around / tile]);
        }
    }
    for i in 0..PROFILE as u32 - 1 {
        let [a0, a1, b0, b1] = [0, 1, 2, 3].map(|k| base + 2 * i + k);
        data.indices.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
    }
    // The caps: a fan over the outline at each end.
    for (x, east) in [(s.x0, false), (s.x1, true)] {
        let base = data.positions.len() as u32;
        let normal = if east { 1.0 } else { -1.0 };
        for (p, _) in outline {
            data.positions.push(at(x, *p));
            data.normals.push([normal, 0.0, 0.0]);
            data.uvs.push([(x + p.x) / tile, -p.y / tile]);
        }
        for i in 1..PROFILE as u32 - 1 {
            if east {
                data.indices
                    .extend_from_slice(&[base, base + i + 1, base + i]);
            } else {
                data.indices
                    .extend_from_slice(&[base, base + i, base + i + 1]);
            }
        }
    }
}

/// True for the boxes the rolls lie on.
fn is_lead(b: &SceneBox) -> bool {
    b.look == Some(Look::Lead) && b.collide
}

#[cfg(test)]
mod tests;
