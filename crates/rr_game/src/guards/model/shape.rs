// SPDX-License-Identifier: GPL-3.0-or-later
//! Mesh helpers for bodies: elliptical lofts, shells and outfits.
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

/// One upright elliptical cross-section of a loft.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Rings from a table of `[y, x, z, dz]` values for a 1.8 m body, scaled
/// by `s` and grown by `grow`.
pub fn rings(table: &[[f32; 4]], s: f32, grow: f32) -> Vec<Ring> {
    table.iter().map(|v| Ring::at(*v, s).grown(grow)).collect()
}

/// Sweeps `rings` in order, like a lathe profile: surfaces facing out run
/// upwards, and a ring with zero radii closes the end. `U` wraps a whole
/// number of texture repeats around, `V` follows the length; both in units
/// of `tile` metres. Normals are smooth.
pub fn loft(rings: &[Ring], segments: u32, tile: f32) -> MeshData {
    let segments = segments.max(3);
    let widest = rings.iter().map(|r| PI * (r.x + r.z)).fold(0.0, f32::max);
    let repeats = (widest / tile).round().max(1.0);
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
            data.uvs.push([u * repeats, along / tile]);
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
pub fn band(low: f32, high: f32, half: [f32; 2], dz: f32, bevel: f32, tile: f32) -> MeshData {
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
        20,
        tile,
    )
}

/// A hanging shell (skirt, cape, aventail) from `top` down to `hem`,
/// `thick` metres thick, closed so its inside never shows a hole. The
/// hem is rounded: its lowest edge lies halfway through the thickness.
pub fn shell(top: Ring, hem: Ring, thick: f32, tile: f32) -> MeshData {
    let inner = |r: Ring| r.grown(-thick);
    let closed = |r: Ring| Ring {
        x: 0.0,
        z: 0.0,
        ..r
    };
    loft(
        &[
            closed(inner(top)),
            inner(top),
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
            top,
            closed(Ring {
                y: top.y + thick,
                ..top
            }),
        ],
        24,
        tile,
    )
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
    placed(
        &geom::ellipsoid(radii, 8, 12),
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
        match self.pieces.iter_mut().find(|(p, _)| *p == paint) {
            Some((_, data)) => geom::append(data, mesh),
            None => self.pieces.push((paint, mesh.clone())),
        }
    }

    /// Adds every piece of `other`.
    pub fn extend(&mut self, other: &Self) {
        for (paint, mesh) in &other.pieces {
            self.add(*paint, mesh);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};
    use crate::textures::Mat;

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
    fn helpers_place_parts_where_asked() {
        let b = blob(Vec3::new(0.1, 0.2, 0.3), Vec3::new(1.0, 2.0, 3.0));
        let o = Outfit {
            pieces: vec![(Paint::Eye, b)],
        };
        let (lo, hi) = o.bounds();
        assert!(lo.abs_diff_eq(Vec3::new(0.9, 1.8, 2.7), 1e-4), "{lo}");
        assert!(hi.abs_diff_eq(Vec3::new(1.1, 2.2, 3.3), 1e-4), "{hi}");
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
        assert!(o.uses(leather) && o.uses(Paint::Eye) && !o.uses(Paint::Mail));
        let mut both = Outfit::default();
        both.extend(&o);
        both.extend(&o);
        assert_eq!(both.pieces.len(), 2);
        assert_eq!(both.triangles(), 2 * o.triangles());
        let up = o.moved(Mat4::from_translation(Vec3::Y));
        assert!(up.bounds().0.abs_diff_eq(Vec3::new(-0.1, 0.9, -0.1), 1e-5));
    }
}
