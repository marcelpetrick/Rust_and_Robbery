// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the mesh building blocks.

use super::*;
use std::collections::HashMap;

fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::from_array(a)
}

/// Checks buffer sizes, unit normals and tangents, and index range.
pub(crate) fn assert_well_formed(d: &MeshData) {
    let n = d.positions.len();
    assert_eq!(d.normals.len(), n);
    assert_eq!(d.uvs.len(), n);
    assert_eq!(d.tangents.len(), n);
    assert_eq!(d.indices.len() % 3, 0);
    assert!(d.indices.iter().all(|&i| (i as usize) < n));
    for (i, nrm) in d.normals.iter().enumerate() {
        let len = v3(*nrm).length();
        assert!((len - 1.0).abs() < 1e-4, "normal {i} has length {len}");
        let t = d.tangents[i];
        let tan = Vec3::new(t[0], t[1], t[2]);
        assert!((tan.length() - 1.0).abs() < 1e-3, "tangent {i}: {tan}");
        assert!(
            tan.dot(v3(*nrm)).abs() < 1e-3,
            "tangent {i} not perpendicular"
        );
        assert!((t[3].abs() - 1.0).abs() < f32::EPSILON);
    }
}

/// Every proper triangle faces the same way as its vertex normals.
pub(crate) fn assert_outward(d: &MeshData) {
    for tri in d.indices.chunks(3) {
        let p = |k: usize| v3(d.positions[tri[k] as usize]);
        let face = (p(1) - p(0)).cross(p(2) - p(0));
        if face.length() < 1e-9 {
            continue;
        }
        let avg: Vec3 = tri.iter().map(|&i| v3(d.normals[i as usize])).sum();
        assert!(
            face.normalize().dot(avg.normalize()) > 0.0,
            "triangle {tri:?} faces inwards"
        );
    }
}

/// Closed and consistently wound: after welding equal positions every
/// directed edge of a proper triangle has exactly one opposite edge.
pub(crate) fn is_watertight(d: &MeshData) -> bool {
    let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
    for tri in d.indices.chunks(3) {
        let k: Vec<[i64; 3]> = tri
            .iter()
            .map(|&i| weld_key(d.positions[i as usize]))
            .collect();
        if k[0] == k[1] || k[1] == k[2] || k[0] == k[2] {
            continue;
        }
        for e in 0..3 {
            *edges.entry((k[e], k[(e + 1) % 3])).or_default() += 1;
        }
    }
    edges
        .iter()
        .all(|(&(a, b), &count)| count == 1 && edges.get(&(b, a)) == Some(&1))
}

fn uvs_in_unit_range(d: &MeshData) -> bool {
    d.uvs
        .iter()
        .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]))
}

fn cylinder_profile(r: f32, h: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(0.0, 0.0),
        Vec2::new(r, 0.0),
        Vec2::new(r, 0.0),
        Vec2::new(r, h),
        Vec2::new(r, h),
        Vec2::new(0.0, h),
    ]
}

#[test]
fn lathe_cylinder_is_closed_with_sharp_rims() {
    let d = lathe(&cylinder_profile(0.5, 2.0), 12);
    assert_eq!(d.positions.len(), 6 * 13);
    assert_eq!(d.indices.len(), 5 * 12 * 6);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    assert!(uvs_in_unit_range(&d));
    // Bottom ring points down, the wall points out, the top up.
    assert!(v3(d.normals[13 + 3]).abs_diff_eq(Vec3::NEG_Y, 1e-6));
    let wall = v3(d.normals[2 * 13]);
    assert!(wall.abs_diff_eq(Vec3::X, 1e-6), "{wall}");
    assert!(v3(d.normals[4 * 13]).abs_diff_eq(Vec3::Y, 1e-6));
    // Tangents run around the axis (+U).
    let t = d.tangents[2 * 13];
    assert!(Vec3::new(t[0], t[1], t[2]).abs_diff_eq(Vec3::Z, 1e-6));
    // V runs by length: bottom radius 0.5 of total 3.0.
    assert!((d.uvs[2 * 13][1] - 0.5 / 3.0).abs() < 1e-6);
    let top = d.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!((top - 2.0).abs() < 1e-6);
}

#[test]
fn lathe_tangents_match_recomputed_ones() {
    let mut d = lathe(&cylinder_profile(0.3, 1.0), 8);
    let analytic = d.tangents.clone();
    compute_tangents(&mut d);
    // Compare on the wall, away from the poles.
    for i in 2 * 9..4 * 9 {
        let a = analytic[i];
        let b = d.tangents[i];
        assert!(
            Vec3::new(a[0], a[1], a[2]).abs_diff_eq(Vec3::new(b[0], b[1], b[2]), 1e-3),
            "{i}"
        );
        assert!((a[3] - b[3]).abs() < f32::EPSILON, "{i}");
    }
}

#[test]
fn lathe_smooths_curves_and_handles_odd_profiles() {
    // A slanted cone wall: the normal leans up.
    let d = lathe(&[Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)], 3);
    let n = v3(d.normals[0]);
    assert!(
        n.abs_diff_eq(Vec3::new(1.0, 1.0, 0.0).normalize(), 1e-6),
        "{n}"
    );
    // Smooth middle point averages both neighbours.
    let s = lathe(
        &[
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 2.0),
        ],
        4,
    );
    let mid = v3(s.normals[5]);
    assert!(mid.y > 0.1 && mid.x > 0.8, "{mid}");
    // A single point has no direction; it gets a sideways normal.
    let p = lathe(&[Vec2::new(1.0, 0.0)], 2);
    assert_eq!(p.positions.len(), 4, "segments are at least 3");
    assert_eq!(p.indices, Vec::<u32>::new());
    assert!(v3(p.normals[0]).abs_diff_eq(Vec3::X, 1e-6));
    let empty = lathe(&[], 5);
    assert_eq!(empty.positions.len(), 0);
}

#[test]
fn warped_lathe_scales_radius_and_stays_closed() {
    let d = lathe_warped(&sphere_profile(8), 12, |_, _| 2.0);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    let max_x = d.positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!((max_x - 2.0).abs() < 1e-5);
    let wobbly = lathe_warped(&sphere_profile(8), 12, |a, v| {
        1.0 + 0.1 * (a * 3.0).sin() * v
    });
    assert!(is_watertight(&wobbly));
    assert_outward(&wobbly);
}

#[test]
fn ellipsoid_has_its_radii() {
    let r = Vec3::new(0.2, 0.5, 0.3);
    let d = ellipsoid(r, 10, 16);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    for p in &d.positions {
        let q = v3(*p) / r;
        assert!((q.length() - 1.0).abs() < 1e-4);
    }
    assert_eq!(sphere_profile(1).len(), 3, "at least two rings");
    let p = sphere_profile(4);
    assert!(p[0].abs_diff_eq(Vec2::new(0.0, -1.0), 1e-6));
    assert!(p[4].abs_diff_eq(Vec2::new(0.0, 1.0), 1e-6));
}

#[test]
fn transforms_move_and_mirror() {
    let d = lathe(&cylinder_profile(0.5, 1.0), 6);
    let moved = transformed(&d, Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)));
    assert!(v3(moved.positions[0]).abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-6));
    assert_eq!(moved.indices, d.indices);
    let mirrored = transformed(&d, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
    assert_ne!(mirrored.indices, d.indices);
    assert_well_formed(&mirrored);
    assert_outward(&mirrored);
    assert!(is_watertight(&mirrored));
    let squashed = transformed(&d, Mat4::from_scale(Vec3::new(2.0, 0.5, 1.0)));
    assert_well_formed(&squashed);
    assert_outward(&squashed);
}

#[test]
fn tangents_without_texture_direction_are_still_perpendicular() {
    let mut d = MeshData {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        uvs: vec![[0.5, 0.5]; 3],
        tangents: Vec::new(),
        indices: vec![0, 1, 2],
    };
    compute_tangents(&mut d);
    assert_well_formed(&d);
    assert!((d.tangents[0][3] - 1.0).abs() < f32::EPSILON);
    // With a proper mapping (V down the image) the sign is +1 and the
    // bitangent points to -V like the level boxes.
    d.uvs = vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]];
    compute_tangents(&mut d);
    let t = d.tangents[0];
    assert!(Vec3::new(t[0], t[1], t[2]).abs_diff_eq(Vec3::X, 1e-6));
    assert!((t[3] - 1.0).abs() < f32::EPSILON);
    // Flipped V gives the other sign.
    d.uvs = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    compute_tangents(&mut d);
    assert!((d.tangents[0][3] + 1.0).abs() < f32::EPSILON);
}

#[test]
fn smooth_normals_weld_seams_and_default_lonely_vertices() {
    let mut d = lathe(&sphere_profile(6), 8);
    d.positions.push([9.0, 9.0, 9.0]);
    d.normals.push([1.0, 0.0, 0.0]);
    d.uvs.push([0.0, 0.0]);
    d.tangents.push([1.0, 0.0, 0.0, 1.0]);
    smooth_normals(&mut d);
    // The seam columns (u = 0 and u = 1) share a normal.
    let first = v3(d.normals[2 * 9]);
    let last = v3(d.normals[2 * 9 + 8]);
    assert!(first.abs_diff_eq(last, 1e-5));
    assert_eq!(*d.normals.last().unwrap(), [0.0, 1.0, 0.0]);
    assert_eq!(weld_key([0.000_01, -1.0, 2.5]), [1, -100_000, 250_000]);
}

#[test]
fn tubes_follow_their_path_and_close_with_caps() {
    let path = [
        Vec3::ZERO,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
    ];
    let d = tube(&path, |t| 0.1 + 0.1 * t, 8, true);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    assert_eq!(d.positions.len(), 3 * 9 + 2 * 9);
    // Radius grows from 0.1 to 0.2 along the path.
    let r0 = Vec2::new(d.positions[0][0], d.positions[0][2]).length();
    let r2 = Vec2::new(d.positions[18][0], d.positions[18][2]).length();
    assert!((r0 - 0.1).abs() < 1e-6 && (r2 - 0.2).abs() < 1e-6);
    let open = tube(&path, |_| 0.1, 8, false);
    assert!(!is_watertight(&open));
    assert_outward(&open);
    let bent = tube(
        &bezier(
            Vec3::ZERO,
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(2.0, 0.0, 0.5),
            12,
        ),
        |_| 0.05,
        6,
        true,
    );
    assert_well_formed(&bent);
    assert_outward(&bent);
    assert!(is_watertight(&bent));
    assert_eq!(tube(&[Vec3::ZERO], |_| 1.0, 8, true).positions.len(), 0);
}

#[test]
fn loops_close_round_without_a_seam() {
    let path = circle(1.0, 0.5, 12);
    let n = path.len();
    let ring = 9;
    let d = tube_loop(&path, |t| 0.1 + 0.05 * (t * TAU).sin(), 8);
    assert_well_formed(&d);
    assert_outward(&d);
    // Same rings and triangles as an open tube, but the ends are welded.
    assert_eq!(d.positions.len(), n * ring);
    assert_eq!(d.indices.len(), (n - 1) * 8 * 6);
    assert!(is_watertight(&d));
    assert!(!is_watertight(&tube(&path, |_| 0.1, 8, false)));
    let last = (n - 1) * ring;
    assert_eq!(d.positions[..ring], d.positions[last..]);
    assert_eq!(d.normals[..ring], d.normals[last..]);
    // The texture still runs once round: the last ring keeps v = 1.
    assert!(d.uvs[..ring].iter().all(|uv| uv[1] == 0.0));
    assert!(d.uvs[last..].iter().all(|uv| (uv[1] - 1.0).abs() < 1e-6));
    // The seam ring stands square to the path through it.
    let t = (path[1] - path[n - 2]).normalize();
    for q in &d.positions[..ring] {
        let off = Vec3::from_array(*q) - path[0];
        assert!(off.dot(t).abs() < 1e-6, "{off}");
        assert!((off.length() - 0.1).abs() < 1e-6, "{off}");
    }
}

#[test]
fn bezier_runs_from_start_to_end() {
    let pts = bezier(Vec3::ZERO, Vec3::Y, Vec3::X, 4);
    assert_eq!(pts.len(), 5);
    assert_eq!(pts[0], Vec3::ZERO);
    assert!(pts[4].abs_diff_eq(Vec3::X, 1e-6));
    assert!(pts[2].abs_diff_eq(Vec3::new(0.25, 0.5, 0.0), 1e-6));
    assert_eq!(bezier(Vec3::ZERO, Vec3::Y, Vec3::X, 0).len(), 2);
}

#[test]
fn rounded_boxes_keep_their_size_and_close() {
    let half = Vec3::new(0.5, 0.3, 0.2);
    for (radius, bevel) in [(0.05, 3), (0.0, 2), (0.2, 4), (1.0, 0)] {
        let d = rounded_box(half, radius, bevel, 1.0);
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d), "radius {radius}");
        let max = d
            .positions
            .iter()
            .fold(Vec3::splat(f32::MIN), |m, p| m.max(v3(*p)));
        assert!(max.abs_diff_eq(half, 1e-5), "{max}");
    }
    // A sharp box is six quads.
    let sharp = rounded_box(half, 0.0, 3, 1.0);
    assert_eq!(sharp.positions.len(), 24);
    assert_eq!(sharp.indices.len(), 36);
    // Texture coordinates are metres over the tile size.
    let tiled = rounded_box(Vec3::ONE, 0.0, 1, 2.0);
    let span = tiled.uvs.iter().map(|uv| uv[0]).fold(f32::MIN, f32::max);
    assert!((span - 0.5).abs() < 1e-6);
    assert_eq!(rounded_axis(1.0, 0.0, 2), vec![-1.0, 1.0]);
    assert_eq!(rounded_axis(1.0, 1.0, 1), vec![-1.0, 0.0, 1.0]);
}

fn l_shape() -> Vec<Vec2> {
    vec![
        Vec2::new(0.0, 0.0),
        Vec2::new(2.0, 0.0),
        Vec2::new(2.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 2.0),
        Vec2::new(0.0, 2.0),
    ]
}

#[test]
fn triangulation_covers_concave_outlines() {
    let pts = l_shape();
    assert!((signed_area(&pts) - 3.0).abs() < 1e-6);
    let tris = triangulate(&pts);
    assert_eq!(tris.len(), 4);
    let area: f32 = tris
        .iter()
        .map(|t| (pts[t[1]] - pts[t[0]]).perp_dot(pts[t[2]] - pts[t[0]]) * 0.5)
        .sum();
    assert!((area - 3.0).abs() < 1e-5);
    assert!(
        tris.iter()
            .all(|t| { (pts[t[1]] - pts[t[0]]).perp_dot(pts[t[2]] - pts[t[0]]) > 0.0 })
    );
    // A degenerate (flat) outline still ends.
    let flat: Vec<Vec2> = (0..5).map(|i| Vec2::new(i as f32, 0.0)).collect();
    assert_eq!(triangulate(&flat).len(), 3);
    assert_eq!(triangulate(&flat[..2]), Vec::<[usize; 3]>::new());
    assert!(in_triangle(
        Vec2::new(0.2, 0.2),
        Vec2::ZERO,
        Vec2::X,
        Vec2::Y
    ));
    assert!(!in_triangle(
        Vec2::new(0.8, 0.8),
        Vec2::ZERO,
        Vec2::X,
        Vec2::Y
    ));
}

#[test]
fn extrusions_are_closed_prisms_either_way_round() {
    let mut pts = l_shape();
    let d = extrude(&pts, 0.5, 1.0);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    assert_eq!(d.positions.len(), 6 * 2 + 6 * 4);
    pts.reverse();
    assert!(signed_area(&pts) < 0.0);
    let back = extrude(&pts, 0.5, 1.0);
    assert_outward(&back);
    assert!(is_watertight(&back));
    let zs: Vec<f32> = d.positions.iter().map(|p| p[2]).collect();
    assert!(zs.iter().all(|z| (z.abs() - 0.25).abs() < 1e-6));
}

#[test]
fn cards_face_forward_and_cross() {
    let c = card(0.2, 0.5);
    assert_well_formed(&c);
    assert_eq!(c.indices.len(), 6);
    assert!(uvs_in_unit_range(&c));
    let tops = c
        .positions
        .iter()
        .filter(|p| (p[1] - 0.5).abs() < 1e-6)
        .count();
    assert_eq!(tops, 2);
    let x = crossed_cards(0.2, 0.5, 3);
    assert_eq!(x.positions.len(), 12);
    assert_well_formed(&x);
    let normals: Vec<Vec3> = (0..3).map(|k| v3(x.normals[k * 4])).collect();
    assert!(normals[0].dot(normals[1]).abs() < 0.6);
    assert_eq!(crossed_cards(0.2, 0.5, 0).positions.len(), 4);
}

#[test]
fn append_and_merge_shift_indices() {
    let a = card(1.0, 1.0);
    let m = merged([&a, &a]);
    assert_eq!(m.positions.len(), 8);
    assert_eq!(&m.indices[6..], &[4, 5, 6, 4, 6, 7]);
}

fn extent(d: &MeshData) -> (Vec3, Vec3) {
    d.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(v3(*p)), hi.max(v3(*p))),
    )
}

#[test]
fn boards_are_closed_planks_with_smooth_chamfers() {
    let half = Vec3::new(0.5, 0.03, 0.1);
    let d = board(half, 0.01, 1.0);
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    assert_eq!((d.positions.len(), d.indices.len() / 3), (48, 28));
    let (lo, hi) = extent(&d);
    assert!(
        lo.abs_diff_eq(-half, 1e-6) && hi.abs_diff_eq(half, 1e-6),
        "{lo} {hi}"
    );
    // The long edges are cut back by the bevel; nothing sits on the old
    // corner line.
    let at = |y: f32, z: f32| {
        d.positions
            .iter()
            .filter(|p| (p[1] - y).abs() < 1e-6 && (p[2] - z).abs() < 1e-6)
            .count()
    };
    assert_eq!(at(0.03, 0.1), 0);
    assert_eq!(at(0.02, 0.1), 6, "two side quads and two caps meet there");
    assert_eq!(at(0.03, 0.09), 6);
    // Every normal is the normal of a face: chamfers borrow both of theirs.
    for n in &d.normals {
        assert!(v3(*n).abs().max_element() > 0.999, "{n:?}");
    }
    let leaning = d
        .indices
        .chunks(3)
        .filter(|t| {
            let n = |k: usize| v3(d.normals[t[k] as usize]);
            n(0) != n(1) || n(1) != n(2)
        })
        .count();
    assert_eq!(leaning, 8, "four chamfers of two triangles");
    // U runs along X in metres over the tile, and so does the tangent on
    // the long sides; V stays within the half extents.
    let fine = board(half, 0.01, 0.5);
    for ((p, uv), (n, t)) in fine
        .positions
        .iter()
        .zip(&fine.uvs)
        .zip(fine.normals.iter().zip(&fine.tangents))
    {
        if n[0].abs() < 0.5 {
            assert!((uv[0] - p[0] / 0.5).abs() < 1e-6);
            assert!(t[0].abs() > 0.999, "{t:?}");
        }
        assert!(uv[1].abs() <= 0.1 / 0.5 + 1e-6, "{uv:?}");
    }
    // The bevel is clamped to the thin side and never vanishes.
    let deep = board(half, 1.0, 1.0);
    assert!(
        deep.positions
            .iter()
            .any(|p| (p[1] - (0.03 - 0.0135)).abs() < 1e-6)
    );
    let none = board(half, 0.0, 1.0);
    assert!(is_watertight(&none));
    // A foil thinner than the smallest bevel still gets a valid chamfer.
    let foil = board(Vec3::new(0.05, 0.0001, 0.02), 0.01, 1.0);
    assert_well_formed(&foil);
    assert!(
        foil.positions
            .iter()
            .any(|p| (p[1] - 0.000_055).abs() < 1e-7)
    );
    assert!(
        none.positions
            .iter()
            .any(|p| (p[1] - (0.03 - 1e-4)).abs() < 1e-7)
    );
}

#[test]
fn studs_are_open_frustums_with_a_flat_top() {
    let s = stud(0.01, 0.004, 6);
    assert_well_formed(&s);
    assert_outward(&s);
    assert_eq!(s.indices.len() / 3, 3 * 6 - 2);
    let (lo, hi) = extent(&s);
    assert!(lo.y.abs() < 1e-7 && (hi.y - 0.004).abs() < 1e-7);
    assert!((hi.x - 0.01).abs() < 1e-6 && (lo.x + 0.01).abs() < 1e-3);
    for (p, n) in s.positions.iter().zip(&s.normals) {
        let r = p[0].hypot(p[2]);
        if p[1] < 1e-6 {
            assert!((r - 0.01).abs() < 1e-6);
        } else {
            assert!((r - 0.005).abs() < 1e-6, "the top is half as wide");
        }
        // Sides lean out and up; the top faces straight up.
        assert!(n[1] > 0.0, "{n:?}");
    }
    assert_eq!(
        stud(0.01, 0.004, 1).indices.len() / 3,
        7,
        "at least three sides"
    );
}

#[test]
fn circles_close_round_the_axis() {
    let c = circle(2.0, 1.0, 8);
    assert_eq!(c.len(), 9);
    assert!(c[0].abs_diff_eq(Vec3::new(2.0, 1.0, 0.0), 1e-6));
    assert!(c[8].abs_diff_eq(c[0], 1e-5));
    assert!(c[2].abs_diff_eq(Vec3::new(0.0, 1.0, 2.0), 1e-5));
    assert!(
        c.iter()
            .all(|p| (p.x.hypot(p.z) - 2.0).abs() < 1e-5 && (p.y - 1.0).abs() < 1e-7)
    );
    assert_eq!(circle(1.0, 0.0, 1).len(), 4);
}

#[test]
fn faceted_meshes_shade_flat_and_drop_slivers() {
    let ball = lathe(&sphere_profile(3), 5);
    let flat = faceted(&ball);
    assert_well_formed(&flat);
    assert_outward(&flat);
    assert!(is_watertight(&flat));
    // The two pole rings lose their five empty triangles each.
    assert_eq!(ball.indices.len() / 3, 30);
    assert_eq!(flat.indices.len() / 3, 20);
    assert_eq!(flat.positions.len(), 60);
    for tri in flat.indices.chunks(3) {
        let n = |k: usize| v3(flat.normals[tri[k] as usize]);
        assert_eq!(n(0), n(1));
        assert_eq!(n(1), n(2));
    }
}

#[test]
fn creased_smoothing_rounds_arcs_and_keeps_corners() {
    // An extruded half disc: the arc should shade round, the flat bottom
    // and the caps stay flat.
    let mut outline = vec![Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0)];
    outline.extend((1..12).map(|k| {
        let a = std::f32::consts::PI * k as f32 / 12.0;
        Vec2::new(a.cos(), a.sin())
    }));
    let mut d = extrude(&outline, 2.0, 1.0);
    smooth_normals_creased(&mut d, 0.6);
    assert_well_formed(&d);
    assert_outward(&d);
    for (p, n) in d.positions.iter().zip(&d.normals) {
        let (p, n) = (v3(*p), v3(*n));
        if n.z.abs() > 0.999 {
            // A cap vertex keeps the cap's normal.
            assert!((p.z.abs() - 1.0).abs() < 1e-6);
        } else if p.y.abs() < 1e-6 && n.y < -0.999 {
            // The flat bottom stays flat, even at its corners.
        } else {
            // On the arc the normal points away from the axis.
            let radial = Vec3::new(p.x, p.y, 0.0).normalize();
            assert!(n.dot(radial) > 0.97, "{p} {n}");
        }
    }
    // A wide crease angle melts the corners too; a lonely vertex keeps
    // whatever it had.
    let mut melted = rounded_box(Vec3::ONE, 0.0, 1, 1.0);
    smooth_normals_creased(&mut melted, 2.0);
    assert!(
        melted
            .normals
            .iter()
            .any(|n| v3(*n).abs().max_element() < 0.99)
    );
    let mut lonely = card(1.0, 1.0);
    lonely.positions.push([9.0, 9.0, 9.0]);
    lonely.normals.push([1.0, 0.0, 0.0]);
    lonely.uvs.push([0.0, 0.0]);
    smooth_normals_creased(&mut lonely, 0.5);
    assert_eq!(lonely.normals[4], [1.0, 0.0, 0.0]);
    assert_eq!(lonely.normals[0], [0.0, 0.0, 1.0]);
}

#[test]
fn a_tilted_loop_closes_without_a_twist() {
    // A ring in the XY plane, starting at 45 degrees. Carried round
    // without a twist, every ring keeps its first corner at the same
    // angle to the plane, so the welded last ring meets the one before it
    // without a turn.
    let steps = 24;
    let path: Vec<Vec3> = (0..=steps)
        .map(|k| {
            let a = FRAC_PI_4 + k as f32 / steps as f32 * TAU;
            Vec3::new(0.05 * a.cos(), 0.05 * a.sin(), 0.0)
        })
        .collect();
    let sides = 6;
    let ring = sides as usize + 1;
    let m = tube_loop(&path, |_| 0.003, sides);
    let tilt = |r: usize| {
        (Vec3::from(m.positions[r * ring]) - path[r])
            .normalize()
            .dot(Vec3::Z)
    };
    let first = tilt(0);
    for r in 0..=steps as usize {
        assert!(
            (tilt(r) - first).abs() < 1e-3,
            "ring {r}: {} against {first}",
            tilt(r)
        );
    }
}

#[test]
fn a_bent_loop_spreads_its_twist() {
    // This loop leaves its plane, so carrying the ring round comes back
    // turned (about 14 degrees). Spread along the length, the turn shows as
    // the same small extra roll per metre on every segment.
    let steps = 32;
    let path: Vec<Vec3> = (0..=steps)
        .map(|k| {
            let a = k as f32 / steps as f32 * TAU;
            Vec3::new(
                0.05 * a.cos(),
                0.02 * (2.0 * a).sin() + 0.03 * a.cos(),
                0.05 * a.sin(),
            )
        })
        .collect();
    let sides = 8;
    let ring = sides as usize + 1;
    let m = tube_loop(&path, |_| 0.003, sides);
    let corner = |r: usize, j: usize| (Vec3::from(m.positions[r * ring + j]) - path[r]).normalize();
    // The tangent comes from the mesh: corner 2 is a quarter turn on.
    let frame = |r: usize| {
        let a = corner(r, 0);
        (a, a.cross(corner(r, 2)).normalize())
    };
    let roll: Vec<f32> = (0..steps as usize)
        .map(|r| {
            let (a0, t0) = frame(r);
            let (a1, t1) = frame(r + 1);
            (Quat::from_rotation_arc(t0, t1) * a0).angle_between(a1)
        })
        .collect();
    let per_metre: Vec<f32> = roll
        .iter()
        .enumerate()
        .map(|(r, d)| d / path[r].distance(path[r + 1]))
        .collect();
    assert!(roll[0] > 0.005, "the loop must twist: {roll:?}");
    for p in &per_metre {
        assert!(
            (p - per_metre[0]).abs() < 0.05 * per_metre[0],
            "{per_metre:?}"
        );
    }
}

#[test]
fn uv_scale_measures_metres_per_unit_and_fit_uvs_sets_it() {
    // A lathe cylinder 0.1 m in radius and 0.5 m tall spans 0..1 both ways.
    let cyl = lathe(&[Vec2::new(0.1, 0.0), Vec2::new(0.1, 0.5)], 32);
    let chords = 64.0 * 0.1 * (std::f32::consts::PI / 32.0).sin();
    let s = uv_scale(&cyl);
    assert!((s.x - chords).abs() < 1e-4, "{s}");
    assert!((s.y - 0.5).abs() < 1e-4, "{s}");
    let mut fitted = cyl.clone();
    fit_uvs(&mut fitted, 0.25);
    let f = uv_scale(&fitted);
    assert!(
        (f.x - 0.25).abs() < 1e-4 && (f.y - 0.25).abs() < 1e-4,
        "{f}"
    );
    assert_eq!(fitted.tangents.len(), fitted.positions.len());
    let max_u = fitted.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
    assert!((max_u - chords / 0.25).abs() < 1e-3, "{max_u}");
    // No texture area: left out, and a mesh of only such triangles is zero.
    let mut flat = cyl.clone();
    flat.uvs.fill([0.0, 0.0]);
    assert!(uv_frame(&flat, [0, 1, 34]).is_none());
    assert_eq!(uv_scale(&flat), Vec2::ZERO);
    assert_eq!(uv_scale(&MeshData::default()), Vec2::ZERO);
    // No surface area: left out too.
    let point = MeshData {
        positions: vec![[0.0; 3]; 3],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        tangents: Vec::new(),
        indices: vec![0, 1, 2],
    };
    assert!(uv_frame(&point, [0, 1, 2]).is_none());
    // One right triangle, 2 m by 3 m, with U along X and V along Z.
    let tri = MeshData {
        positions: vec![[0.0; 3], [2.0, 0.0, 0.0], [0.0, 0.0, 3.0]],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        tangents: Vec::new(),
        indices: vec![0, 1, 2],
    };
    let (tu, tv, area) = uv_frame(&tri, [0, 1, 2]).unwrap();
    assert!(tu.abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 1e-6), "{tu}");
    assert!(tv.abs_diff_eq(Vec3::new(0.0, 0.0, 3.0), 1e-6), "{tv}");
    assert!((area - 3.0).abs() < 1e-6);
}

#[test]
fn whole_repeats_end_an_axis_on_whole_periods() {
    let mut d = lathe(&[Vec2::new(0.1, 0.0), Vec2::new(0.1, 0.5)], 8);
    for uv in &mut d.uvs {
        *uv = [uv[0] * 1.3, uv[1] * 0.7];
    }
    let before = d.clone();
    // 1.3 is 5.2 quarters: five, so U ends on 1.25; V stays.
    whole_repeats(&mut d, 0, 0.25);
    let max = |d: &MeshData, k: usize| d.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max);
    assert!((max(&d, 0) - 1.25).abs() < 1e-6, "{}", max(&d, 0));
    assert!((max(&d, 1) - 0.7).abs() < 1e-6);
    // Stretching keeps zero where it was and every value in proportion.
    for (a, b) in before.uvs.iter().zip(&d.uvs) {
        assert!((b[0] - a[0] * 1.25 / 1.3).abs() < 1e-6, "{a:?} {b:?}");
    }
    // V: 0.7 is 1.4 halves, so one half; never below one period.
    whole_repeats(&mut d, 1, 0.5);
    assert!((max(&d, 1) - 0.5).abs() < 1e-6, "{}", max(&d, 1));
    whole_repeats(&mut d, 1, 2.0);
    assert!((max(&d, 1) - 2.0).abs() < 1e-6, "{}", max(&d, 1));
    // A flat axis stays flat, and an empty mesh stays empty.
    let mut flat = d.clone();
    for uv in &mut flat.uvs {
        uv[0] = 0.0;
    }
    whole_repeats(&mut flat, 0, 0.25);
    assert!(flat.uvs.iter().all(|uv| uv[0] == 0.0));
    let mut empty = MeshData::default();
    whole_repeats(&mut empty, 0, 0.25);
    assert_eq!(empty, MeshData::default());
}
