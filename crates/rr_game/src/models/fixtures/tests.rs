// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the level fixtures.

use super::*;
use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};
use crate::models::{PropKind, VARIANTS, build};

/// Checks every piece of a model.
fn check(m: &Model) {
    assert_ne!(m.pieces.len(), 0);
    for (mat, data) in &m.pieces {
        assert_well_formed(data);
        assert_outward(data);
        assert!(!data.indices.is_empty(), "{mat:?}");
    }
}

/// Asserts that the model lies inside `lo..hi`.
fn inside(m: &Model, lo: Vec3, hi: Vec3) {
    let (a, b) = m.bounds();
    assert!(
        a.cmpge(lo - Vec3::splat(1e-4)).all(),
        "low corner {a} below {lo}"
    );
    assert!(
        b.cmple(hi + Vec3::splat(1e-4)).all(),
        "high corner {b} above {hi}"
    );
}

fn tris(m: &Model, mat: Mat) -> usize {
    m.pieces
        .iter()
        .filter(|(x, _)| *x == mat)
        .map(|(_, d)| d.indices.len() / 3)
        .sum()
}

fn data_bounds(d: &MeshData) -> (Vec3, Vec3) {
    let mut m = Model::default();
    m.add(Mat::Oak, d);
    m.bounds()
}

/// Mean dot product of the normals with the direction from `centre`.
fn outwardness(d: &MeshData, centre: Vec3) -> f32 {
    let sum: f32 = d
        .positions
        .iter()
        .zip(&d.normals)
        .map(|(p, n)| {
            (Vec3::from_array(*p) - centre)
                .normalize_or_zero()
                .dot(Vec3::from_array(*n))
        })
        .sum();
    sum / d.positions.len() as f32
}

fn close(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
    assert!(
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5),
        "{a:?} vs {b:?}"
    );
}

const BED: Vec3 = Vec3::new(1.8, 0.55, 2.0);
const COT: Vec3 = Vec3::new(1.2, 0.5, 1.8);

#[test]
fn sheets_face_along_the_cross_product() {
    let up = sheet(3, 2, |u, w| v(u, 0.0, -w));
    assert_eq!(up.positions.len(), 12);
    assert_eq!(up.indices.len(), 3 * 2 * 3 * 2);
    assert_well_formed(&up);
    assert!(
        up.normals
            .iter()
            .all(|n| Vec3::from_array(*n).abs_diff_eq(Vec3::Y, 1e-5))
    );
    assert_eq!(up.uvs[6], [2.0 / 3.0, 0.5]);
    let down = sheet(1, 1, |u, w| v(u, 0.0, w));
    assert!(Vec3::from_array(down.normals[0]).abs_diff_eq(Vec3::NEG_Y, 1e-5));
    let both = two_sided(&up, 0.01);
    assert_eq!(both.positions.len(), 24);
    assert_eq!(both.indices.len(), 2 * up.indices.len());
    assert_well_formed(&both);
    assert_outward(&both);
    assert!((both.positions[12][1] + 0.01).abs() < 1e-6);
    assert!(Vec3::from_array(both.normals[12]).abs_diff_eq(Vec3::NEG_Y, 1e-5));
}

#[test]
fn texture_helpers_follow_positions() {
    let mut d = sheet(1, 1, |u, w| v(u * 2.0, 0.0, -w));
    project(&mut d, Vec3::X, Vec3::Z, 2.0);
    assert_eq!(d.uvs[1], [1.0, 0.0]);
    assert_eq!(d.uvs[2], [0.0, -0.5]);
    assert_well_formed(&d);
    stretch_uv(&mut d, 4.0, 2.0, 2.0);
    assert_eq!(d.uvs[1], [2.0, 0.0]);
    let mut g = rounded_box(v(1.0, 0.05, 0.05), 0.01, 1, 1.0);
    grain(&mut g, Vec3::X, Vec3::Y, 0.1, 3);
    let tile = Mat::Oak.world_size();
    let shift = rnd(3, 7);
    let (lo, hi) = g.uvs.iter().fold((f32::MAX, f32::MIN), |(a, b), uv| {
        (a.min(uv[1]), b.max(uv[1]))
    });
    // The whole piece stays inside painted row 3.
    assert!(lo > 3.0 / OAK_ROWS && hi < 4.0 / OAK_ROWS, "{lo}..{hi}");
    let u_span = g.uvs.iter().map(|uv| uv[0]).fold(f32::MIN, f32::max) - shift;
    assert!((u_span - 1.0 / tile).abs() < 1e-5);
    assert_well_formed(&g);
}

#[test]
fn members_run_their_grain_along_the_longest_side() {
    assert_eq!(axes(v(0.1, 2.0, 0.3)), (Vec3::Y, Vec3::Z, 0.6));
    assert_eq!(axes(v(1.0, 0.2, 0.3)), (Vec3::X, Vec3::Z, 0.6));
    assert_eq!(axes(v(0.1, 0.2, 0.3)), (Vec3::Z, Vec3::Y, 0.4));
    let m = member(v(1.0, 2.0, 3.0), v(0.5, 0.1, 0.1), 2);
    let (lo, hi) = data_bounds(&m);
    assert!(lo.abs_diff_eq(v(0.5, 1.9, 2.9), 1e-5));
    assert!(hi.abs_diff_eq(v(1.5, 2.1, 3.1), 1e-5));
    assert!(is_watertight(&m));
}

#[test]
fn round_parts_are_closed_and_face_out() {
    let ring = torus(0.1, 0.02, 12, 6);
    assert_well_formed(&ring);
    assert!(is_watertight(&ring));
    assert_eq!(ring.indices.len() / 3, 12 * 6 * 2);
    // Every normal points away from the wire's centre line.
    for (p, n) in ring.positions.iter().zip(&ring.normals) {
        let p = Vec3::from_array(*p);
        let core = v(p.x, p.y, 0.0).normalize() * 0.1;
        assert!((p - core).normalize().dot(Vec3::from_array(*n)) > 0.9);
    }
    let plate = disc(0.05, 0.01, 10);
    assert_well_formed(&plate);
    assert!(is_watertight(&plate));
    let (lo, hi) = data_bounds(&plate);
    assert!(
        (lo.x + 0.05).abs() < 1e-5 && lo.y > -0.05 && (lo.z + 0.005).abs() < 1e-5,
        "{lo}"
    );
    assert!(
        (hi.x - 0.05).abs() < 1e-5 && hi.y < 0.05 && (hi.z - 0.005).abs() < 1e-5,
        "{hi}"
    );
    let rivet = dome(0.01, 0.004);
    assert_well_formed(&rivet);
    assert_outward(&rivet);
    assert!(outwardness(&rivet, Vec3::ZERO) > 0.5);
    assert_eq!(rivet.indices.len() / 3, 6 * 2 * 2);
}

#[test]
fn soft_powers_keep_the_sign() {
    assert!((soft(-0.25, 0.5) + 0.5).abs() < 1e-6);
    assert!((soft(0.25, 0.5) - 0.5).abs() < 1e-6);
    assert!(soft(0.0, 0.5).abs() < 1e-9);
}

#[test]
fn cushions_are_closed_boxy_and_lumpy() {
    let half = v(0.5, 0.1, 0.3);
    let plain = cushion(half, 0.4, 0.2, [16, 10], |_| 0.0);
    assert_well_formed(&plain);
    assert!(is_watertight(&plain));
    assert!(outwardness(&plain, Vec3::ZERO) > 0.5);
    let (lo, hi) = data_bounds(&plain);
    assert!(
        lo.abs_diff_eq(-half, 1e-4) && hi.abs_diff_eq(half, 1e-4),
        "{lo} {hi}"
    );
    let field = lumps(4, 0.02);
    let values: Vec<f32> = (0..20)
        .map(|i| field(v(i as f32 * 0.1, 0.0, 0.3)))
        .collect();
    assert!(values.iter().all(|x| x.abs() <= 0.03));
    assert!(values.iter().any(|x| *x > 0.005) && values.iter().any(|x| *x < -0.005));
    let lumpy = cushion(half, 0.4, 0.2, [16, 10], lumps(4, 0.02));
    assert_ne!(lumpy.positions, plain.positions);
}

#[test]
fn rectangles_run_round_from_the_low_corner() {
    let (hx, hz) = (1.0, 0.5);
    let at = |t: f32| around(hx, hz, t);
    assert_eq!(at(0.0), (p(-1.0, -0.5), p(0.0, -1.0)));
    assert_eq!(at(1.0 / 6.0), (p(0.0, -0.5), p(0.0, -1.0)));
    let (pt, n) = at(2.5 / 6.0);
    assert!(pt.abs_diff_eq(p(1.0, 0.0), 1e-5) && n == p(1.0, 0.0));
    let (pt, n) = at(4.0 / 6.0);
    assert!(pt.abs_diff_eq(p(0.0, 0.5), 1e-5) && n == p(0.0, 1.0));
    let (pt, n) = at(5.5 / 6.0);
    assert!(pt.abs_diff_eq(p(-1.0, 0.0), 1e-5) && n == p(-1.0, 0.0));
    assert!(at(1.0).0.abs_diff_eq(at(0.0).0, 1e-5));
    assert_eq!(
        corners(1.0, 2.0),
        [(-1.0, -2.0), (1.0, -2.0), (-1.0, 2.0), (1.0, 2.0)]
    );
}

#[test]
fn sweeps_follow_the_path_and_the_radius() {
    let path = [v(0.0, 0.0, 0.0), v(0.0, 0.5, 0.0), v(0.0, 1.0, 0.0)];
    let round = sweep(&path, 8, |_, _| 0.1);
    assert_well_formed(&round);
    assert_eq!(round.positions.len(), 27);
    assert_eq!(round.indices.len() / 3, 2 * 8 * 2);
    for p in &round.positions {
        assert!((v(p[0], 0.0, p[2]).length() - 0.1).abs() < 1e-5);
    }
    assert!(outwardness(&round, v(0.0, 0.5, 0.0)) > 0.3);
    // A radius that turns with the length twists the ridges.
    let twisted = sweep(&path, 9, |s, a| {
        0.1 * (1.0 + 0.2 * (3.0 * a - s * 4.0).cos())
    });
    assert_well_formed(&twisted);
    let r = |i: usize| v(twisted.positions[i][0], 0.0, twisted.positions[i][2]).length();
    assert!((r(0) - 0.12).abs() < 1e-5);
    assert!((r(10) - 0.1 * (1.0 + 0.2 * 2.0_f32.cos())).abs() < 1e-5);
}

#[test]
fn turned_posts_reach_the_tester() {
    let post = turned_post(0.55, 1);
    assert_well_formed(&post);
    let (lo, hi) = data_bounds(&post);
    assert!(
        (lo.x + 0.05).abs() < 1e-4 && lo.y.abs() < 1e-6 && lo.z >= -0.05,
        "{lo}"
    );
    assert!(
        (hi.x - 0.05).abs() < 1e-4 && (hi.y - TESTER).abs() < 1e-5 && hi.z <= 0.05,
        "{hi}"
    );
    assert!(post.indices.len() / 3 <= 400);
}

#[test]
fn four_posters_fill_their_box_within_budget() {
    for (size, pillows) in [(BED, 2), (COT, 1)] {
        let m = bed(size, 3);
        check(&m);
        let (hw, hl) = (size.x * 0.5, size.z * 0.5);
        inside(&m, v(-hw, 0.0, -hl), v(hw, TESTER + 0.08, hl));
        let (lo, hi) = m.bounds();
        assert!((hi.y - (TESTER + 0.08)).abs() < 1e-3 && lo.y.abs() < 1e-4);
        let canopy = fabric(Fabric::Canopy { size }, 1.0);
        let blanket = fabric(Fabric::Blanket { size, seed: 3 }, 1.0);
        for cloth in [&canopy, &blanket] {
            assert_well_formed(cloth);
            assert_outward(cloth);
        }
        let (clo, chi) = data_bounds(&canopy);
        assert!(
            clo.cmpge(v(-hw - 0.05, CANOPY_TOP - VALANCE - 1e-3, -hl - 0.05))
                .all(),
            "{clo}"
        );
        assert!(
            chi.cmple(v(hw + 0.05, CANOPY_TOP + 1e-3, hl + 0.05)).all(),
            "{chi}"
        );
        let (blo, bhi) = data_bounds(&blanket);
        assert!(blo.cmpge(v(-hw + 0.02, size.y - 0.22, -hl)).all(), "{blo}");
        assert!(bhi.cmple(v(hw - 0.02, size.y, hl - 0.07)).all(), "{bhi}");
        // The blanket starts a third down the bed, past the pillows.
        assert!(blo.z > -hl + 0.3 * size.z - 0.01);
        let total = m.triangles() + (canopy.indices.len() + blanket.indices.len()) / 3;
        assert!(total <= 8000, "bed {total} triangles");
        // Two pillows on a wide bed, one on a cot.
        let pillow_tris = 16 * 10 * 2;
        let mattress_tris = rounded_box(Vec3::ONE, 0.1, 3, 1.0).indices.len() / 3;
        assert_eq!(
            tris(&m, Mat::Bedding),
            mattress_tris + pillows * pillow_tris
        );
    }
}

#[test]
fn beds_cap_the_mattress_where_the_posts_and_headboard_still_fit() {
    // At the cap the post still climbs to its waist and the headboard
    // stays under the tester.
    let profile = post_profile(BED_TOP_MAX);
    assert!(profile.windows(2).all(|w| w[0].1 <= w[1].1), "{profile:?}");
    const { assert!(BED_TOP_MAX + HEADBOARD_RISE < TESTER) };
    assert!((BED_TOP_MAX - 1.1).abs() < 1e-6);
    // A taller box gets the bed and blanket of the cap; below it the
    // mattress top follows the box.
    let (tall, cap) = (v(1.6, 1.8, 2.0), v(1.6, BED_TOP_MAX, 2.0));
    check(&bed(cap, 2));
    let post = turned_post(BED_TOP_MAX, 2);
    assert_well_formed(&post);
    assert_outward(&post);
    assert_eq!(bed(tall, 2), bed(cap, 2));
    let blanket = |size: Vec3| fabric(Fabric::Blanket { size, seed: 2 }, 1.0);
    assert_eq!(blanket(tall), blanket(cap));
    assert_ne!(bed(v(1.6, 1.0, 2.0), 2), bed(cap, 2));
    assert!((mattress_top(BED) - 0.55).abs() < 1e-6);
    assert!((mattress_top(tall) - BED_TOP_MAX).abs() < 1e-6);
    let (_, y) = mattress_box(tall);
    assert!((y - (BED_TOP_MAX - 0.155)).abs() < 1e-6);
}

#[test]
fn a_low_bed_keeps_its_posts_above_the_floor() {
    // Below the floor limit the mattress top stays at it, so the turned
    // post never folds below its own foot.
    let low = v(1.6, 0.3, 2.0);
    assert!((mattress_top(low) - BED_TOP_MIN).abs() < 1e-6);
    let profile = post_profile(BED_TOP_MIN);
    assert!(profile.iter().all(|p| p.1 >= 0.0), "{profile:?}");
    assert!(profile.windows(2).all(|w| w[0].1 <= w[1].1), "{profile:?}");
    assert_eq!(bed(low, 2), bed(v(1.6, BED_TOP_MIN, 2.0), 2));
}

#[test]
fn cloth_rounds_its_size_and_wraps_its_seed() {
    let size = v(1.600_4, 0.55, 1.999_8);
    assert_eq!(
        Fabric::Blanket { size, seed: 6 }.canonical(),
        Fabric::Blanket {
            size: v(1.6, 0.55, 2.0),
            seed: 2
        }
    );
    assert_eq!(
        Fabric::Canopy { size }.canonical(),
        Fabric::Canopy {
            size: v(1.6, 0.55, 2.0)
        }
    );
}

#[test]
fn mattresses_lie_inside_the_frame() {
    let half = v(0.8, 0.1, 0.9);
    let d = mattress(half);
    assert_well_formed(&d);
    assert!(is_watertight(&d));
    let (lo, hi) = data_bounds(&d);
    assert!(lo.abs_diff_eq(-half, 1e-5) && hi.abs_diff_eq(half, 1e-5));
    let (half, y) = mattress_box(BED);
    assert!(half.abs_diff_eq(v(0.83, 0.095, 0.91), 1e-5) && (y - 0.395).abs() < 1e-5);
}

#[test]
fn blankets_bend_over_the_edge_and_hang() {
    let d = Drape {
        flat: p(0.5, 0.8),
        top: 1.0,
        bend: 0.1,
        side: 0.2,
        foot: 0.1 * FRAC_PI_2,
        head: -0.5,
        seed: 0,
    };
    let middle = drape_point(&d, 0.0, 0.0);
    assert!(middle.x.abs() < 1e-6 && middle.z.abs() < 1e-6 && (middle.y - 1.0).abs() < 0.006);
    // A quarter turn round the edge ends straight below its start.
    let edge = drape_point(&d, 0.5 + 0.1 * FRAC_PI_2, 0.0);
    assert!(
        (edge.x - 0.6).abs() < 1e-4 && (edge.y - 0.9).abs() < 1e-4,
        "{edge}"
    );
    // Below the bend it hangs, flaring out a little, with folds.
    let hem = drape_point(&d, 0.5 + 0.1 * FRAC_PI_2 + 0.2, 0.0);
    assert!((hem.y - 0.7).abs() < 1e-4, "{hem}");
    assert!((hem.x - (0.6 + 0.024)).abs() <= 0.016 + 1e-4, "{hem}");
    // The head end rolls up.
    assert!((drape_point(&d, 0.0, -0.5).y - drape_point(&d, 0.0, -0.3).y).abs() > 0.01);
    let sheet = drape(&d, [8, 8], 1.0);
    assert_well_formed(&sheet);
    assert_outward(&sheet);
    assert_eq!(sheet.indices.len() / 3, 8 * 8 * 2 * 2);
}

#[test]
fn straw_pallets_fill_their_box() {
    let size = v(1.75, 0.3, 1.95);
    let m = straw_pallet(size, 2);
    check(&m);
    inside(&m, v(-0.875, 0.0, -0.975), v(0.875, 0.3, 0.975));
    assert!(m.triangles() <= 3000, "{}", m.triangles());
    for mat in [Mat::Straw, Mat::Wool, Mat::Cloth] {
        assert!(m.uses(mat), "{mat:?}");
    }
    let (_, hi) = m.bounds();
    assert!(hi.y > 0.29);
}

#[test]
fn ladders_have_round_rails_and_a_rung_every_step() {
    let m = ladder(4.9, 0.56, 1);
    check(&m);
    inside(&m, v(-0.317, 0.0, -0.035), v(0.317, 4.9, 0.035));
    // Rungs from 0.3 m every 0.3 m below 4.8 m: fifteen of them.
    let one_rung = 6 * 8 * 2 + 2 * 8;
    assert_eq!(tris(&m, Mat::Oak), 15 * one_rung);
    let per_5m = m.triangles() as f32 * 5.0 / 4.9;
    assert!(per_5m <= 2500.0, "{per_5m}");
    // Rungs are waisted in the middle and thinner where they pass the rails.
    let rungs = &m.pieces.iter().find(|(x, _)| *x == Mat::Oak).unwrap().1;
    let lowest: Vec<Vec3> = rungs
        .positions
        .iter()
        .map(|p| Vec3::from_array(*p))
        .filter(|p| p.y < 0.35)
        .collect();
    let radius_at = |x: f32| {
        lowest
            .iter()
            .filter(|p| (p.x - x).abs() < 1e-3)
            .map(|p| p.z.abs())
            .fold(0.0, f32::max)
    };
    assert!(radius_at(0.315) < 0.0135);
    assert!(radius_at(0.0) > 0.014);
    assert!(radius_at(0.0) < radius_at(0.18));
}

#[test]
fn door_leaves_stay_inside_their_slab() {
    for t in [0.058, 0.07, 0.1] {
        let size = v(1.2, 2.15, t);
        let m = door_leaf(size, false, 4);
        check(&m);
        inside(&m, v(-0.6, 0.0, -t * 0.5), v(0.6, 2.15, t * 0.5));
        assert!(m.triangles() <= 3000, "{}", m.triangles());
        // Hinges, studs and rings of a door weather: worn iron.
        assert!(m.uses(Mat::Oak) && m.uses(Mat::RustyIron) && m.uses(Mat::OakDark));
        assert!(!m.uses(Mat::Iron));
    }
    let wide = door_leaf(v(2.4, 3.0, 0.1), true, 4);
    check(&wide);
    inside(&wide, v(-1.2, 0.0, -0.05), v(1.2, 3.0, 0.05));
    assert!(wide.triangles() <= 6000, "{}", wide.triangles());
    close(&band_heights(3.0), &[0.39, 1.29, 2.59]);
}

#[test]
fn hinges_and_rings_sit_on_the_right_edges() {
    let iron = |m: &Model| -> Vec<Vec3> {
        m.pieces
            .iter()
            .filter(|(x, _)| *x == Mat::RustyIron)
            .flat_map(|(_, d)| d.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    };
    // A single leaf: knuckles on the -X edge, the ring near the +X edge.
    let single = iron(&door_leaf(v(1.2, 2.15, 0.07), false, 1));
    let near = |pts: &[Vec3], x: f32, y: f32| {
        pts.iter()
            .any(|p| (p.x - x).abs() < 0.02 && (p.y - y).abs() < 0.03)
    };
    assert!(near(&single, -0.6, 0.39));
    assert!(!near(&single, 0.6, 0.39));
    assert!(near(&single, 0.44, DOOR_RING - 0.084));
    // A pair: knuckles on both outer edges, rings beside the seam.
    let pair = iron(&door_leaf(v(2.4, 3.0, 0.1), true, 1));
    assert!(near(&pair, -1.2, 0.39) && near(&pair, 1.2, 0.39));
    assert!(near(&pair, -0.16, DOOR_RING - 0.084) && near(&pair, 0.16, DOOR_RING - 0.084));
}

#[test]
fn ropes_hang_knotted_within_budget() {
    let m = rope(4.0, 2);
    check(&m);
    assert!(m.triangles() <= 2000, "{}", m.triangles());
    let (lo, hi) = m.bounds();
    assert!((lo.y + 4.0).abs() < 0.01, "{lo}");
    assert!(hi.y > ROPE_WRAP && hi.y < ROPE_WRAP + 0.04, "{hi}");
    assert!(lo.x > -ROPE_WRAP - 0.07 && hi.x < ROPE_WRAP + 0.04);
    close(&rope_knots(1.5), &[0.3, 0.8]);
    assert_eq!(rope_knots(0.5), Vec::<f32>::new());
    // Thicker at a grip knot than between knots.
    let d = &m.pieces[0].1;
    let width_at = |y: f32| {
        d.positions
            .iter()
            .filter(|p| (p[1] - y).abs() < 0.025)
            .map(|p| (p[0] + ROPE_WRAP).hypot(p[2]))
            .fold(0.0, f32::max)
    };
    assert!(width_at(-4.0 + 0.3) > 1.5 * width_at(-4.0 + 0.55));
    assert_eq!(rope_path(1.0).len(), 25 + 8 + 2);
}

#[test]
fn pans_hang_below_their_loop() {
    for seed in 0..4 {
        let m = pan(seed);
        check(&m);
        assert!(m.triangles() <= 800, "{seed}: {}", m.triangles());
        let (lo, hi) = m.bounds();
        assert!(hi.y.abs() < 1e-4, "{seed}: {hi}");
        assert!(lo.y < -0.35, "{seed}: {lo}");
        // The pan opens towards -X.
        assert!(lo.x > -0.04 && hi.x < 0.14, "{seed}: {lo} {hi}");
    }
    assert!(pan(2).uses(Mat::Brass) && !pan(2).uses(Mat::Iron));
    assert!(pan(3).bounds().0.y < pan(1).bounds().0.y);
}

#[test]
fn pots_stand_on_the_shelf() {
    for seed in 0..4 {
        let m = pot(seed);
        check(&m);
        assert!(m.triangles() <= 800, "{seed}: {}", m.triangles());
        let (lo, hi) = m.bounds();
        assert!(lo.y.abs() < 1e-3, "{seed}: {lo}");
        assert!(
            hi.y < 0.42 && lo.x > -0.15 && hi.x < 0.15 && hi.z < 0.14,
            "{seed}: {lo} {hi}"
        );
    }
    assert!(pot(0).uses(Mat::Iron) && pot(1).uses(Mat::Brass));
    assert!(pot(2).uses(Mat::Iron) && pot(3).uses(Mat::Brass));
}

#[test]
fn shelves_fill_their_box() {
    close(&shelf_tops(1.85, 3), &[0.05, 0.95, 1.85]);
    close(&shelf_tops(1.0, 1), &[0.05, 1.0]);
    let size = v(1.8, 1.9, 0.4);
    let m = shelf(size, 4, 1);
    check(&m);
    inside(&m, v(-0.9, 0.0, -0.2), v(0.9, 1.9, 0.2));
    let (lo, hi) = m.bounds();
    assert!(lo.abs_diff_eq(v(-0.9, 0.0, -0.2), 1e-4) && hi.abs_diff_eq(v(0.9, 1.9, 0.2), 1e-4));
    // Two ends, four boards and two fully rounded back rails.
    let one = rounded_box(Vec3::ONE, 0.1, 1, 1.0).indices.len() / 3;
    let rail = rounded_box(v(1.0, 0.025, 0.012), 0.012, 1, 1.0)
        .indices
        .len()
        / 3;
    assert_eq!(m.triangles(), 6 * one + 2 * rail);
}

#[test]
fn archery_butts_fill_the_old_block() {
    let m = archery_butt(3);
    check(&m);
    inside(
        &m,
        v(-BUTT_HALF.x, 0.0, -BUTT_HALF.z),
        v(BUTT_HALF.x, 2.0 * BUTT_HALF.y, BUTT_FACE.z),
    );
    assert!(m.triangles() <= 2500, "{}", m.triangles());
    let paint = &m
        .pieces
        .iter()
        .find(|(x, _)| *x == Mat::TargetPaint)
        .unwrap()
        .1;
    let bull = paint
        .positions
        .iter()
        .map(|p| Vec3::from_array(*p))
        .min_by(|a, b| a.distance(BUTT_FACE).total_cmp(&b.distance(BUTT_FACE)))
        .unwrap();
    assert!(bull.distance(BUTT_FACE) < 1e-3, "{bull}");
    assert!(m.uses(Mat::Linen) && m.uses(Mat::Straw) && m.uses(Mat::Rope));
    assert!(!m.uses(Mat::Cloth));
    // Straw fills both collider boxes up to their front, so arrows stuck
    // in the collider sit in straw: the upper box's corners too.
    let straw = &m.pieces.iter().find(|(x, _)| *x == Mat::Straw).unwrap().1;
    let reaches = |x: f32, y: f32| {
        straw.positions.iter().any(|p| {
            (p[0] - x).abs() < 0.08 && (p[1] - y).abs() < 0.08 && p[2] > BUTT_HALF.z - 0.03
        })
    };
    for (x, y) in [(0.42, 1.3), (-0.42, 0.8), (0.46, 0.6), (-0.46, 0.1)] {
        assert!(reaches(x, y), "{x} {y}");
    }
}

#[test]
fn archery_butts_lie_in_their_two_collider_boxes() {
    let [low, high] = butt_boxes();
    assert_eq!(low, (v(-0.6, 0.0, -0.35), v(0.6, 0.7, 0.35)));
    assert_eq!(high, (v(-0.55, 0.7, -0.35), v(0.55, 1.4, 0.35)));
    // Only the painted boss bulges out of the front, up to the face.
    let e = 1e-4;
    let within = |p: Vec3, (lo, hi): (Vec3, Vec3)| {
        p.x >= lo.x - e && p.x <= hi.x + e && p.y >= lo.y - e && p.y <= hi.y + e
    };
    for seed in 0..VARIANTS {
        let m = archery_butt(seed);
        for (_, d) in &m.pieces {
            for p in d.positions.iter().map(|p| Vec3::from_array(*p)) {
                assert!(within(p, low) || within(p, high), "{seed} {p}");
                assert!(
                    p.z >= -BUTT_HALF.z - e && p.z <= BUTT_FACE.z + e,
                    "{seed} {p}"
                );
            }
        }
    }
}

#[test]
fn fixture_kinds_build_through_the_catalogue() {
    let kinds = [
        (PropKind::Bed { size: BED, seed: 5 }, bed(BED, 1)),
        (
            PropKind::StrawPallet {
                size: v(1.75, 0.3, 1.95),
                seed: 6,
            },
            straw_pallet(v(1.75, 0.3, 1.95), 2),
        ),
        (
            PropKind::Ladder {
                height: 4.9,
                width: 0.56,
                seed: 7,
            },
            ladder(4.9, 0.56, 3),
        ),
        (
            PropKind::DoorLeaf {
                size: v(1.2, 2.15, 0.07),
                double: false,
                seed: 8,
            },
            door_leaf(v(1.2, 2.15, 0.07), false, 0),
        ),
        (
            PropKind::Rope {
                length: 3.8,
                seed: 9,
            },
            rope(3.8, 1),
        ),
        (PropKind::Pan { seed: 10 }, pan(2)),
        (PropKind::Pot { seed: 11 }, pot(3)),
        (
            PropKind::Shelf {
                size: v(1.8, 1.9, 0.4),
                boards: 4,
                seed: 12,
            },
            shelf(v(1.8, 1.9, 0.4), 4, 0),
        ),
        (PropKind::ArcheryButt { seed: 13 }, archery_butt(1)),
    ];
    for (kind, model) in kinds {
        let c = kind.canonical();
        assert_eq!(c, c.canonical());
        assert_ne!(c, kind, "{kind:?}");
        assert_eq!(build(c), model, "{kind:?}");
    }
    assert_eq!(
        PropKind::Rope {
            length: 3.800_4,
            seed: 4
        }
        .canonical(),
        PropKind::Rope {
            length: 3.8,
            seed: 0
        }
    );
}

#[test]
fn rope_strands_follow_the_lay_of_the_mesh() {
    // The rope wears the rope scan, its strands on the mesh's strands:
    // three round the rope, one full turn every ROPE_LAY metres.
    let m = rope(2.0, 1);
    assert!(m.uses(Mat::Rope) && !m.uses(Mat::Cloth));
    let d = &m.pieces[0].1;
    assert_eq!(d.tangents.len(), d.positions.len());
    // The material scales mesh units into repeats of the scan.
    let to_scan = Mat::Rope.world_size() / Scan::Rope.world_size();
    let three = 3.0 / 8.0;
    let max = |k: usize| d.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max) * to_scan;
    assert!((max(0) - three).abs() < 1e-5, "{}", max(0));
    let length = 2.0 + PI * ROPE_WRAP + 0.07;
    let want = length / ROPE_LAY * three;
    assert!((max(1) - want).abs() < 0.01 * want, "{} {want}", max(1));
    // The scan's strands cross it at 45°, along lines of equal U - V. The
    // mesh's strands swell its radius by cos(3 (a - TAU s / ROPE_LAY) +
    // phase); measured on the plain stretch between the foot's two knots,
    // that swell follows U - V alone, so the scan's strands lie on the
    // mesh's.
    let phase = rnd(1, 1) * TAU;
    let foot = -2.0;
    let mut on_stretch = 0;
    for (p, uv) in d.positions.iter().zip(&d.uvs) {
        let s = p[1] - foot;
        if !(0.45..=0.65).contains(&s) || p[0] > 0.0 {
            continue;
        }
        on_stretch += 1;
        let r = (p[0] + ROPE_WRAP).hypot(p[2]) / ROPE_R;
        let turns = (uv[0] - uv[1]) * to_scan / three;
        let want = 1.0 + 0.14 * (3.0 * TAU * turns + phase).cos();
        assert!((r - want).abs() < 1e-3, "at {s}: {r} vs {want}");
    }
    assert!(on_stretch >= 40, "{on_stretch}");
    // Round the rope one mesh unit is about one metre, the rope's tile:
    // the 44 mm rope's 0.138 m girth holds three strands of 46 mm.
    let girth = TAU * ROPE_R;
    let per_unit = girth / (three / to_scan);
    assert!(
        (per_unit - Mat::Rope.world_size()).abs() < 0.01,
        "{per_unit}"
    );
    // Twine is laid the same way along its own length and lay.
    let mut twine = tube(&[v(0.0, 0.0, 0.0), v(0.5, 0.0, 0.0)], |_| 0.005, 4, false);
    laid(&mut twine, 0.5, 0.08);
    let tmax = |k: usize| twine.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max) * to_scan;
    assert!((tmax(0) - three).abs() < 1e-5);
    assert!((tmax(1) - 0.5 / 0.08 * three).abs() < 1e-4, "{}", tmax(1));
    assert_eq!(twine.tangents.len(), twine.positions.len());
}
