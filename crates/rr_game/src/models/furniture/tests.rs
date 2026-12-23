// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the furniture builders.

use super::*;
use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};
use crate::models::{PropKind, build};
use bevy::math::Quat;

/// Checks every piece and that the model fills exactly \`lo..hi\`.
fn check(m: &Model, lo: Vec3, hi: Vec3, tolerance: f32) {
    assert_ne!(m.pieces.len(), 0);
    for (mat, data) in &m.pieces {
        assert_well_formed(data);
        assert_outward(data);
        assert!(!data.indices.is_empty(), "{mat:?}");
    }
    let (a, b) = m.bounds();
    assert!(a.abs_diff_eq(lo, tolerance), "low corner {a} != {lo}");
    assert!(b.abs_diff_eq(hi, tolerance), "high corner {b} != {hi}");
}

/// Triangles of one board (a timber member).
const BOARD: usize = 28;
/// Triangles of one turned leg: a lathe of 16 points and 12 sides.
const TURNED: usize = 15 * 12 * 2;

fn tris(m: &Model, mat: Mat) -> usize {
    m.pieces
        .iter()
        .filter(|(x, _)| *x == mat)
        .map(|(_, d)| d.indices.len() / 3)
        .sum()
}

/// First seed whose \`k\`-th choice is above (or not above) \`limit\`.
fn seed_where(k: i32, limit: f32, above: bool) -> u32 {
    (0..200).find(|&s| (rnd(s, k) > limit) == above).unwrap()
}

fn centred(size: Vec3) -> (Vec3, Vec3) {
    (
        v(-size.x * 0.5, 0.0, -size.z * 0.5),
        v(size.x * 0.5, size.y, size.z * 0.5),
    )
}

#[test]
fn seeds_and_placement_follow_the_box() {
    assert_eq!(seed_at(v(1.0, 2.0, 3.0)), seed_at(v(1.001, 2.0, 3.0)));
    assert_ne!(seed_at(v(1.0, 2.0, 3.0)), seed_at(v(1.1, 2.0, 3.0)));
    assert_ne!(seed_at(v(1.0, 2.0, 3.0)), seed_at(v(1.0, 2.1, 3.0)));
    assert_ne!(seed_at(v(1.0, 2.0, 3.0)), seed_at(v(1.0, 2.0, 3.1)));
    let (min, max) = (v(1.0, 0.5, 2.0), v(3.0, 1.5, 2.5));
    let (size, origin, yaw) = fit(min, max, Vec3::Z);
    assert_eq!(size, v(2.0, 1.0, 0.5));
    assert_eq!(origin, v(2.0, 0.5, 2.25));
    assert!(yaw.abs() < 1e-6);
    let (size, origin, yaw) = fit(min, max, Vec3::NEG_X);
    assert_eq!(size, v(0.5, 1.0, 2.0));
    assert_eq!(origin, v(2.0, 0.5, 2.25));
    assert!((yaw + FRAC_PI_2).abs() < 1e-6);
    // The local front turns onto the requested side.
    for front in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let (_, _, yaw) = fit(min, max, front);
        assert!((Quat::from_rotation_y(yaw) * Vec3::Z).abs_diff_eq(front, 1e-6));
    }
    assert_eq!(lengthwise(min, max), Vec3::Z);
    assert_eq!(lengthwise(v(0.0, 0.0, 0.0), v(1.0, 1.0, 2.0)), Vec3::X);
    assert_eq!(lengthwise(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)), Vec3::Z);
}

#[test]
fn a_rotated_piece_fills_its_world_box() {
    let (min, max) = (v(4.0, 3.5, -7.4), v(4.6, 4.1, -6.4));
    let (size, origin, yaw) = fit(min, max, Vec3::NEG_X);
    let m = chest(size, 3).moved(Mat4::from_rotation_translation(
        Quat::from_rotation_y(yaw),
        origin,
    ));
    let (a, b) = m.bounds();
    assert!(a.abs_diff_eq(min, 2e-3), "{a}");
    assert!(b.abs_diff_eq(max, 2e-3), "{b}");
}

#[test]
fn timber_grain_runs_along_the_longest_side() {
    for (half, along) in [
        (v(0.5, 0.05, 0.1), Vec3::X),
        (v(0.05, 0.7, 0.05), Vec3::Y),
        (v(0.1, 0.03, 0.9), Vec3::Z),
    ] {
        let d = timber(-half, half, 0.01, 4);
        assert_well_formed(&d);
        assert_outward(&d);
        assert!(is_watertight(&d));
        let (lo, hi) = Model {
            pieces: vec![(Mat::Oak, d.clone())],
        }
        .bounds();
        assert!(lo.abs_diff_eq(-half, 1e-5) && hi.abs_diff_eq(half, 1e-5));
        // On the long faces the texture's U (the grain) follows the length.
        for (n, t) in d.normals.iter().zip(&d.tangents) {
            let n = Vec3::from_array(*n);
            if n.dot(along).abs() < 1e-3 && n.abs().max_element() > 0.999 {
                let t = Vec3::new(t[0], t[1], t[2]);
                assert!(t.dot(along).abs() > 0.99, "{n} {t}");
            }
        }
        // Across the grain the texture stays inside one painted plank row.
        let row = 4.0 / OAK_ROWS;
        for uv in &d.uvs {
            assert!(uv[1] > row && uv[1] < row + 1.0 / OAK_ROWS, "{uv:?}");
        }
    }
    // Rows and offsets change with the key.
    let a = timber(v(0.0, 0.0, 0.0), v(1.0, 0.1, 0.1), 0.0, 1);
    let b = timber(v(0.0, 0.0, 0.0), v(1.0, 0.1, 0.1), 0.0, 2);
    assert!((b.uvs[0][1] - a.uvs[0][1] - 1.0 / OAK_ROWS).abs() < 1e-5);
    assert_ne!(a.uvs[0][0], b.uvs[0][0]);
    assert_eq!(key(1, 2), 33);
    // Keys wrap instead of overflowing.
    assert_eq!(key(u32::MAX, 5), 4_294_967_270);
}

#[test]
fn boards_share_a_span_with_gaps() {
    let b = boards(0.0, 1.0, 4, 0.02);
    assert_eq!(b.len(), 4);
    assert!((b[0].0).abs() < 1e-6 && (b[3].1 - 1.0).abs() < 1e-6);
    assert!((b[1].0 - b[0].1 - 0.02).abs() < 1e-6);
    assert!((b[0].1 - 0.235).abs() < 1e-6);
    assert_eq!(boards(0.0, 1.0, 0, 0.1), vec![(0.0, 1.0)]);
    assert_eq!(board_count(1.0, 0.24, 2), 4);
    assert_eq!(board_count(0.1, 0.24, 2), 2);
    let arc_points = arc(1.0, 0.0, 0.5, 4);
    assert_eq!(arc_points.len(), 5);
    assert!(arc_points[0].abs_diff_eq(p(1.0, 0.0), 1e-5));
    assert!(arc_points[2].abs_diff_eq(p(0.0, 0.5), 1e-5));
    assert!(arc_points[4].abs_diff_eq(p(-1.0, 0.0), 1e-5));
}

#[test]
fn tables_fit_their_box_with_either_leg() {
    let size = v(1.6, 0.75, 0.8);
    let (lo, hi) = centred(size);
    let turned = seed_where(2, 0.5, true);
    let square = seed_where(2, 0.5, false);
    let a = table(size, turned);
    let b = table(size, square);
    check(&a, lo, hi, 1e-4);
    check(&b, lo, hi, 1e-4);
    assert!(a.triangles() < 3_000, "{}", a.triangles());
    assert!(b.triangles() < 3_000, "{}", b.triangles());
    // Three boards of 28 triangles on top (0.8 m / 0.24 m, rounded).
    assert_eq!(tris(&a, Mat::Oak), 3 * BOARD);
    // A turned leg is a lathe of 16 points and 12 sides, a square one a
    // board.
    let stretch = |s: u32| usize::from(rnd(s, 3) > 0.35) * 3 * BOARD;
    assert_eq!(
        tris(&a, Mat::OakDark),
        4 * TURNED + 4 * BOARD + stretch(turned)
    );
    assert_eq!(
        tris(&b, Mat::OakDark),
        4 * BOARD + 4 * BOARD + stretch(square)
    );
    let plain = (0..200)
        .find(|&s| rnd(s, 3) <= 0.35 && rnd(s, 2) <= 0.5)
        .unwrap();
    assert_eq!(tris(&table(size, plain), Mat::OakDark), 8 * BOARD);
    let long = table(v(3.0, 0.8, 2.0), 1);
    check(&long, v(-1.5, 0.0, -1.0), v(1.5, 0.8, 1.0), 1e-4);
    assert_eq!(tris(&long, Mat::Oak), 8 * BOARD);
}

#[test]
fn benches_fit_and_grow_a_back() {
    let size = v(1.4, 0.45, 0.3);
    let (lo, hi) = centred(size);
    let plain = bench(size, 0.0, 2);
    check(&plain, lo, hi, 1e-4);
    // Two trestles of seven sides, a stretcher, two seat boards.
    assert_eq!(tris(&plain, Mat::Oak), 2 * BOARD);
    assert_eq!(tris(&plain, Mat::OakDark), 2 * (7 * 2 + 2 * 5) + BOARD);
    let garden = bench(v(2.0, 0.45, 0.5), 0.45, 2);
    check(&garden, v(-1.0, 0.0, -0.25), v(1.0, 0.9, 0.25), 1e-4);
    // Three seat boards and two back rails.
    assert_eq!(tris(&garden, Mat::Oak), 3 * BOARD + 2 * BOARD);
    assert_eq!(tris(&garden, Mat::OakDark), 2 * 24 + 3 * BOARD);
}

#[test]
fn chairs_and_stools() {
    let seat = v(0.44, 0.46, 0.44);
    let (lo, _) = centred(seat);
    // Light oak seats, so the seat and back are the only light parts.
    let light = |above: bool| {
        (0..200)
            .find(|&s| rnd(s, 0) > 0.5 && (rnd(s, 1) > 0.5) == above)
            .unwrap()
    };
    let (slats, splat) = (light(true), light(false));
    for (s, panels) in [(slats, 3), (splat, 2)] {
        let c = chair(seat, 1.0, s);
        check(&c, lo, v(0.22, 1.0, 0.22), 1e-4);
        let mat = wood(s, 0);
        assert_eq!(tris(&c, mat), (2 + panels) * BOARD, "seed {s}");
        // Two square back posts and two turned front legs, eight rails.
        assert_eq!(tris(&c, Mat::OakDark), 2 * BOARD + 2 * TURNED + 8 * BOARD);
        // The back legs carry the back; the front ones stop under the seat.
        let tall = c
            .pieces
            .iter()
            .flat_map(|(_, d)| d.positions.iter())
            .filter(|q| q[1] > 0.9)
            .all(|q| q[2] < -0.15);
        assert!(tall);
    }
    let stool = chair(v(0.35, 0.5, 0.35), 0.5, 7);
    check(&stool, v(-0.175, 0.0, -0.175), v(0.175, 0.5, 0.175), 1e-4);
    // A seat of two boards on four turned legs with eight rails.
    assert_eq!(stool.triangles(), (2 + 8) * BOARD + 4 * TURNED);
}

#[test]
fn chests_have_lids_straps_and_fittings() {
    let size = v(1.0, 0.6, 0.6);
    let (lo, hi) = centred(size);
    let domed = seed_where(1, 0.5, true);
    let flat = seed_where(1, 0.5, false);
    let a = chest(size, domed);
    let b = chest(size, flat);
    check(&a, lo, hi, 1.5e-3);
    check(&b, lo, hi, 1.5e-3);
    assert_ne!(a.triangles(), b.triangles());
    // The domed lid is highest in the middle, the flat one is flat.
    let height_at_edge = |m: &Model| {
        m.pieces
            .iter()
            .filter(|(mat, _)| *mat == Mat::Oak || *mat == Mat::OakDark)
            .flat_map(|(_, d)| d.positions.iter())
            .filter(|q| q[2] > 0.25)
            .map(|q| q[1])
            .fold(0.0, f32::max)
    };
    assert!(height_at_edge(&a) < 0.55, "{}", height_at_edge(&a));
    assert!((height_at_edge(&b) - 0.594).abs() < 1e-4);
    for m in [&a, &b] {
        assert!(m.uses(Mat::Iron));
        assert!(m.uses(Mat::LeatherDark));
    }
    // Rivets on the body straps end flush with the front and back.
    let body = chest_parts(size, domed, false).body;
    let (ilo, ihi) = Model {
        pieces: body
            .pieces
            .iter()
            .filter(|(m, _)| *m == Mat::Iron)
            .cloned()
            .collect(),
    }
    .bounds();
    assert!(
        (ihi.z - 0.3).abs() < 1e-5 && (ilo.z + 0.3).abs() < 1e-5,
        "{ilo} {ihi}"
    );
    let brass = seed_where(2, 0.5, true);
    let iron = seed_where(2, 0.5, false);
    assert!(chest(size, brass).uses(Mat::Brass));
    assert!(!chest(size, iron).uses(Mat::Brass));
    let light = seed_where(3, 0.5, true);
    let dark = seed_where(3, 0.5, false);
    assert!(chest(size, light).uses(Mat::Oak));
    assert!(!chest(size, dark).uses(Mat::Oak));
    // Small chests still fit.
    check(
        &chest(v(0.5, 0.5, 0.45), 9),
        v(-0.25, 0.0, -0.225),
        v(0.25, 0.5, 0.225),
        1.5e-3,
    );
}

#[test]
fn brace_distance_is_measured_across_the_brace() {
    let o = p(0.0, 0.0);
    assert!((brace_distance(p(0.0, 1.0), o, 0.0) - 1.0).abs() < 1e-6);
    assert!((brace_distance(p(0.0, -1.0), o, 0.0) - 1.0).abs() < 1e-6);
    assert!(brace_distance(p(5.0, 0.0), o, 0.0).abs() < 1e-6, "along it");
    let q = std::f32::consts::FRAC_PI_4;
    assert!(brace_distance(p(3.0, 4.0), p(2.0, 3.0), q).abs() < 1e-6);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!((brace_distance(p(3.0, 3.0), p(2.0, 3.0), q) - half).abs() < 1e-6);
    assert!((brace_distance(p(3.0, 4.0), p(2.0, 3.0), -q) - 2.0 * half).abs() < 1e-6);
}

#[test]
fn crates_are_slatted_braced_and_flat_on_top() {
    for (size, dark) in [(v(0.9, 0.9, 0.9), false), (v(1.2, 0.5, 0.6), true)] {
        let (lo, hi) = centred(size);
        let c = wooden_crate(size, dark, 5);
        check(&c, lo, hi, 1e-4);
        assert_eq!(c.uses(Mat::Oak), !dark);
        assert!(c.uses(Mat::LeatherDark));
        // Many vertices lie exactly on the top: the lid is flat.
        let on_top = c
            .pieces
            .iter()
            .flat_map(|(_, d)| d.positions.iter())
            .filter(|q| (q[1] - size.y).abs() < 1e-5)
            .count();
        // Twelve vertices of every lid board lie exactly on the top: its
        // face, the edges of both chamfers and the corners of both ends.
        let boards = board_count(size.z, 0.15, 2);
        assert_eq!(on_top, 12 * boards, "{on_top}");
    }
    let c = wooden_crate(v(0.9, 0.9, 0.9), false, 5);
    // 4 sides x (4 planks + 2 rails + brace) + 4 battens + 6 lid boards,
    // the dark inside and a nail of ten triangles at each plank end the
    // brace leaves free: it covers one end of the bottom and of the top
    // plank on every side.
    assert_eq!(c.triangles(), (4 * 7 + 4 + 6) * BOARD + 12 + 4 * 6 * 10);
    assert_eq!(tris(&c, Mat::Iron), 4 * 6 * 10);
    // On the low crate the brace passes 6 mm beside two plank-end nails of
    // each narrow side: the nails stay, mostly visible.
    let low = wooden_crate(v(1.2, 0.5, 0.6), true, 5);
    assert_eq!(tris(&low, Mat::Iron), 4 * 4 * 10);
    // The nails sit on the recessed planks, inside the box.
    let iron = &c.pieces.iter().find(|(m, _)| *m == Mat::Iron).unwrap().1;
    let deepest = iron
        .positions
        .iter()
        .map(|q| q[0].abs().max(q[2].abs()))
        .fold(0.0, f32::max);
    assert!(
        (deepest - (0.45 - 0.02 + 0.003)).abs() < 1e-5,
        "nail heads stand 3 mm proud of the planks, behind the rails: {deepest}"
    );
    // Braces lean one way or the other by seed.
    let brace_top = |s: u32| {
        let m = wooden_crate(v(0.9, 0.9, 0.9), false, s);
        let front: Vec<[f32; 3]> = m.pieces[2]
            .1
            .positions
            .iter()
            .filter(|q| q[2] > 0.44 && q[1] > 0.68 && q[1] < 0.8 && q[0].abs() < 0.43)
            .copied()
            .collect();
        front.iter().map(|q| q[0]).sum::<f32>()
    };
    let up = seed_where(0, 0.5, true);
    let down = seed_where(0, 0.5, false);
    // Rails and battens are symmetric and cancel out; the brace does not.
    assert!(brace_top(up) > 0.5 && brace_top(down) < -0.5);
    // No nail hides under the brace of the front: every nail vertex stays
    // at least half the brace thickness (0.9 x 0.07) from its centre line,
    // which runs through the middle of the panel (0.76 x 0.678 between
    // the battens and the rails).
    for (seed, dir) in [(up, 1.0_f32), (down, -1.0)] {
        let m = wooden_crate(v(0.9, 0.9, 0.9), false, seed);
        let iron = &m.pieces.iter().find(|(x, _)| *x == Mat::Iron).unwrap().1;
        let (sin, cos) = (dir * 0.678_f32.atan2(0.76)).sin_cos();
        let front: Vec<&[f32; 3]> = iron.positions.iter().filter(|q| q[2] > 0.4).collect();
        assert_eq!(
            front.len(),
            6 * iron.positions.len() / 24,
            "six front nails"
        );
        for q in front {
            let off = (cos * (q[1] - (0.1 + 0.339)) - sin * q[0]).abs();
            assert!(off >= 0.063 * 0.5, "{seed}: nail under the brace at {q:?}");
        }
    }
}

#[test]
fn barrels_bulge_to_their_radius() {
    // A light body, so the bung (a lathe of 5 x 9 points) shares its
    // piece and the dark head planks do not.
    let light = seed_where(2, 0.5, true);
    let c = barrel(0.33, 0.9, light);
    check(&c, v(-0.33, 0.0, -0.33), v(0.33, 0.9, 0.33), 1e-4);
    assert!(c.uses(Mat::Iron));
    // The ends are narrower than the belly.
    let body = &c.pieces[0].1;
    let widest_at = |y: f32| {
        body.positions
            .iter()
            .filter(|q| (q[1] - y).abs() < 1e-4)
            .map(|q| q[0].hypot(q[2]))
            .fold(0.0, f32::max)
    };
    assert!(widest_at(0.0) < 0.29 && widest_at(0.45) > 0.329);
    // The joints between the staves are grooves of uneven depth.
    let mut joints: Vec<i32> = body
        .positions
        .iter()
        .filter(|q| (q[1] - 0.45).abs() < 1e-4 && q[0].hypot(q[2]) < 0.329)
        .map(|q| (q[0].hypot(q[2]) * 1e4).round() as i32)
        .collect();
    joints.sort_unstable();
    joints.dedup();
    assert!(joints.len() > 6, "{joints:?}");
    // Joints sink between 0.8 % and 2 % of the radius.
    assert!(joints.iter().all(|&r| r > 3232 && r < 3275), "{joints:?}");
    // The hoops stand proud of the staves but inside the belly.
    let iron = &c.pieces.iter().find(|(m, _)| *m == Mat::Iron).unwrap().1;
    let reach = iron
        .positions
        .iter()
        .map(|q| q[0].hypot(q[2]))
        .fold(0.0, f32::max);
    assert!(reach > 0.32 && reach <= 0.33 + 1e-5, "{reach}");
    // 24 staves: 48 sides; head of three or four planks.
    assert_eq!((body.positions.len() - 45) % 49, 0);
    let head = |four: bool| {
        (0..200)
            .find(|&s| rnd(s, 2) > 0.5 && (rnd(s, 3) > 0.5) == four)
            .unwrap()
    };
    let (three, four) = (head(false), head(true));
    let planks = |s: u32| tris(&barrel(0.33, 0.9, s), Mat::OakDark) / 36;
    assert_eq!(planks(three), 3);
    assert_eq!(planks(four), 4);
    let small = barrel(0.2, 0.6, light);
    check(&small, v(-0.2, 0.0, -0.2), v(0.2, 0.6, 0.2), 1e-4);
    assert_eq!((small.pieces[0].1.positions.len() - 45) % 25, 0);
}

#[test]
fn bookcases_are_full_of_books() {
    let size = v(3.0, 2.4, 0.45);
    let (lo, hi) = centred(size);
    let m = bookcase(size, 4);
    check(&m, lo, hi, 1e-4);
    assert!(m.triangles() < 20_000, "{}", m.triangles());
    let covers = COVERS.iter().filter(|c| m.uses(**c)).count();
    assert!(covers >= 4, "{covers}");
    assert!(m.uses(Mat::Silver), "a jar or goblet on a shelf");
    // Many books: each is 12 triangles.
    let books: usize = COVERS[..5].iter().map(|c| tris(&m, *c)).sum();
    assert!(books > 200 * 12, "{books}");
    // A low shelf has a single level and no books when it is too low.
    let low = bookcase(v(1.0, 0.2, 0.4), 1);
    check(&low, v(-0.5, 0.0, -0.2), v(0.5, 0.2, 0.2), 1e-4);
    assert_eq!(COVERS.iter().filter(|c| low.uses(**c)).count(), 0);
}

#[test]
fn a_shelf_too_low_for_jars_and_piles_holds_only_standing_books() {
    let shelf = |room: f32| {
        let mut m = Model::default();
        for s in 0..40 {
            shelf_of_books(&mut m, 0.0, 1.0, s as f32, room, 0.2, 0.3, s);
        }
        m
    };
    // A book lying flat turns its rounded spine up and down: its spine
    // normals lean far along Y, a standing or leaning one's hardly.
    let lying_spines = |m: &Model| {
        m.pieces
            .iter()
            .flat_map(|(_, d)| d.normals.iter())
            .filter(|n| n[2] > 0.5 && n[1].abs() > 0.3)
            .count()
    };
    // With room to spare, some shelves carry a jar or a goblet and a pile.
    let tall = shelf(0.35);
    assert!(tall.pieces.iter().any(|(mat, _)| !COVERS.contains(mat)));
    assert!(lying_spines(&tall) > 0);
    // Under 16 cm there is room for neither.
    let low = shelf(0.15);
    assert!(low.pieces.iter().all(|(mat, _)| COVERS.contains(mat)));
    assert_eq!(lying_spines(&low), 0);
    for (_, d) in &low.pieces {
        for q in &d.positions {
            let above = q[1] - (q[1] + 1e-4).floor();
            assert!(above < 0.15, "{q:?}");
        }
    }
}

#[test]
fn shelves_mix_standing_leaning_and_piled_books() {
    let mut m = Model::default();
    for s in 0..40 {
        shelf_of_books(&mut m, 0.0, 1.0, s as f32, 0.35, 0.2, 0.3, s);
    }
    let all: Vec<Vec3> = m
        .pieces
        .iter()
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .collect();
    for q in &all {
        let shelf = (q.y + 1e-4).floor();
        assert!(q.x > -1e-4 && q.x < 1.0 + 1e-4, "{q}");
        assert!(q.y - shelf < 0.35, "{q}");
        assert!(q.z <= 0.2 + 1e-4 && q.z > 0.2 - 0.32, "{q}");
    }
    // Lying books are wider than tall; leaning ones are tilted.
    let b = book(0.04, 0.25, 0.2);
    let one = Model {
        pieces: vec![(Mat::Leather, b.clone())],
    };
    let (lo, hi) = one.bounds();
    assert!(lo.abs_diff_eq(v(0.0, 0.0, -0.2), 1e-5), "{lo}");
    assert!(hi.abs_diff_eq(v(0.04, 0.25, 0.0), 1e-5), "{hi}");
    assert_eq!(b.indices.len() / 3, 12);
    // The spine shades round: its normals lean out towards the covers.
    let spine: Vec<Vec3> = b
        .normals
        .iter()
        .map(|n| Vec3::from_array(*n))
        .filter(|n| n.z > 0.5)
        .collect();
    assert_eq!(spine.len(), 4);
    assert!(
        spine.iter().all(|n| n.x.abs() > 0.4 && n.z > 0.8),
        "{spine:?}"
    );
    assert_outward(&b);
    assert!(m.uses(Mat::Silver));
}

#[test]
fn desks_have_drawers_and_a_leather_top() {
    let size = v(2.0, 0.8, 1.0);
    let (lo, hi) = centred(size);
    let d = desk(size, 2);
    check(&d, lo, hi, 1e-4);
    assert!(d.uses(Mat::Leather) && d.uses(Mat::Brass));
    // Three drawers a side, front and back, each with a knob of 8 sides.
    assert_eq!(tris(&d, Mat::Brass), 3 * 2 * 2 * 5 * 8 * 2);
    // Each pedestal stands on a plinth reaching a centimetre further in.
    let plinth = |x: f32| {
        d.pieces
            .iter()
            .filter(|(m, _)| *m == Mat::OakDark)
            .flat_map(|(_, q)| q.positions.iter())
            .any(|q| (q[0] - x).abs() < 1e-5 && q[1] < 0.071)
    };
    let pw = 0.5;
    assert!(plinth(1.0 - pw - 0.01) && plinth(-1.0 + pw + 0.01));
    let small = desk(v(0.6, 0.7, 0.5), 2);
    check(&small, v(-0.3, 0.0, -0.25), v(0.3, 0.7, 0.25), 1e-4);
}

/// True when two boxes have a face on the same plane, facing the same way,
/// and those faces overlap: the two surfaces would flicker.
fn share_a_face(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    (0..3).any(|k| {
        let overlap = (0..3)
            .filter(|&j| j != k)
            .all(|j| a.0[j].max(b.0[j]) + 1e-4 < a.1[j].min(b.1[j]));
        overlap && ((a.0[k] - b.0[k]).abs() < 1e-4 || (a.1[k] - b.1[k]).abs() < 1e-4)
    })
}

#[test]
fn desk_plinths_share_no_face_with_their_pedestals() {
    // The check itself: a shared floor flickers, a stacked box does not.
    let unit = (Vec3::ZERO, Vec3::ONE);
    assert!(share_a_face(unit, (v(0.5, 0.0, 0.0), v(2.0, 1.0, 1.0))));
    assert!(share_a_face(unit, (v(0.5, -1.0, 0.2), v(2.0, 0.5, 1.0))));
    assert!(!share_a_face(unit, (v(0.0, 1.0, 0.0), v(1.0, 2.0, 1.0))));
    assert!(!share_a_face(unit, (v(0.2, 0.2, 0.2), v(0.8, 0.8, 0.8))));
    for (hx, hz, under, pw) in [(1.0, 0.5, 0.76, 0.5), (0.3, 0.25, 0.66, 0.18)] {
        for s in [-1.0_f32, 1.0] {
            let [pedestal, plinth] = desk_pedestal(hx, hz, under, pw, s);
            assert!(!share_a_face(pedestal, plinth), "{pedestal:?} {plinth:?}");
            // The pedestal stands on the plinth; the plinth reaches the
            // desk's outer edge and a centimetre past the pedestal inside.
            assert_eq!(pedestal.0.y, DESK_PLINTH);
            assert_eq!(pedestal.1.y, under);
            assert_eq!((plinth.0.y, plinth.1.y), (0.0, DESK_PLINTH));
            let (outer, inner) = if s > 0.0 {
                (plinth.1.x, plinth.0.x)
            } else {
                (plinth.0.x, plinth.1.x)
            };
            assert_eq!(outer, s * hx);
            assert!((inner - s * (hx - pw - 0.01)).abs() < 1e-6, "{inner}");
            assert!((pedestal.1.z - (hz - 0.02)).abs() < 1e-6);
            assert!((plinth.1.z - (hz - 0.01)).abs() < 1e-6);
            assert_eq!(pedestal.0.z, -pedestal.1.z);
            assert_eq!(plinth.0.z, -plinth.1.z);
        }
    }
}

#[test]
fn seeds_vary_every_piece() {
    let size = v(1.0, 0.8, 0.6);
    let differ = |f: &dyn Fn(u32) -> Model| {
        (0..4)
            .map(f)
            .collect::<Vec<_>>()
            .windows(2)
            .any(|w| w[0] != w[1])
    };
    assert!(differ(&|s| table(size, s)));
    assert!(differ(&|s| bench(size, 0.0, s)));
    assert!(differ(&|s| chair(size, 1.0, s)));
    assert!(differ(&|s| chest(size, s)));
    assert!(differ(&|s| wooden_crate(size, false, s)));
    assert!(differ(&|s| barrel(0.3, 0.8, s)));
    assert!(differ(&|s| bookcase(v(1.0, 1.0, 0.4), s)));
    assert!(differ(&|s| desk(size, s)));
}

#[test]
fn furniture_kinds_round_to_millimetres() {
    let k = PropKind::Table {
        size: v(1.600_4, 0.75, 0.799_8),
        seed: 6,
    };
    assert_eq!(
        k.canonical(),
        PropKind::Table {
            size: v(1.6, 0.75, 0.8),
            seed: 2,
        }
    );
    assert_eq!(
        PropKind::Bench {
            size: v(1.0, 0.45, 0.300_2),
            back: 0.450_1,
            seed: 5,
        }
        .canonical(),
        PropKind::Bench {
            size: v(1.0, 0.45, 0.3),
            back: 0.45,
            seed: 1,
        }
    );
    assert_eq!(
        PropKind::Chair {
            size: v(0.44, 0.46, 0.44),
            back: 0.999_9,
            seed: 4,
        }
        .canonical(),
        PropKind::Chair {
            size: v(0.44, 0.46, 0.44),
            back: 1.0,
            seed: 0,
        }
    );
    assert_eq!(
        PropKind::Crate {
            size: v(0.900_1, 0.9, 0.9),
            dark: true,
            seed: 7,
        }
        .canonical(),
        PropKind::Crate {
            size: v(0.9, 0.9, 0.9),
            dark: true,
            seed: 3,
        }
    );
    assert_eq!(
        PropKind::Barrel {
            radius: 0.330_2,
            height: 0.9,
            seed: 9,
        }
        .canonical(),
        PropKind::Barrel {
            radius: 0.33,
            height: 0.9,
            seed: 1,
        }
    );
    for (kind, model) in [
        (
            PropKind::Chest {
                size: v(1.0, 0.6, 0.600_3),
                seed: 5,
            },
            chest(v(1.0, 0.6, 0.6), 1),
        ),
        (
            PropKind::Bookcase {
                size: v(1.0, 1.0, 0.400_2),
                seed: 6,
            },
            bookcase(v(1.0, 1.0, 0.4), 2),
        ),
        (
            PropKind::Desk {
                size: v(2.0, 0.8, 1.000_4),
                seed: 7,
            },
            desk(v(2.0, 0.8, 1.0), 3),
        ),
    ] {
        assert_eq!(build(kind.canonical()), model, "{kind:?}");
    }
    assert_eq!(
        build(PropKind::Barrel {
            radius: 0.3,
            height: 0.8,
            seed: 1
        }),
        barrel(0.3, 0.8, 1)
    );
}

/// Every piece of a model is a clean, outward-facing mesh.
fn assert_clean(m: &Model) {
    assert_ne!(m.pieces.len(), 0);
    for (_, data) in &m.pieces {
        assert_well_formed(data);
        assert_outward(data);
    }
}

#[test]
fn an_openable_chest_has_a_hinge_a_floor_and_a_lined_bottom() {
    let size = v(1.0, 0.6, 0.6);
    for seed in [seed_where(1, 0.5, true), seed_where(1, 0.5, false)] {
        let parts = chest_parts(size, seed, false);
        let s = chest_shape(size, seed);
        assert_eq!(parts.hinge, v(0.0, s.body, -(0.3 - 0.006)));
        assert!(
            parts.hinge.y > 0.37 && parts.hinge.y < 0.41,
            "{}",
            parts.hinge
        );
        assert!((parts.floor - (s.body - CHEST_QUILT_GAP)).abs() < 1e-6);
        assert!(parts.floor > 0.0 && parts.floor < parts.hinge.y);
        assert_clean(&parts.body);
        assert_clean(&parts.lid);
        // The body has a bottom and stands on the ground, below the hinge.
        let (lo, hi) = parts.body.bounds();
        assert!(lo.y.abs() < 1e-5, "{lo}");
        assert!(hi.y <= parts.hinge.y + 1e-4, "{hi}");
        assert!(hi.z <= 0.3 + 1e-4 && lo.z >= -0.3 - 1e-4, "{lo} {hi}");
        // The lining is the only dark cloth: floor on top of the bottom, up
        // to the wall tops, and the lid has none.
        let cloth = Model {
            pieces: parts
                .body
                .pieces
                .iter()
                .filter(|(m, _)| *m == Mat::Cloth)
                .cloned()
                .collect(),
        };
        let (clo, chi) = cloth.bounds();
        assert!(
            (clo.y - 0.02).abs() < 1e-4 && (chi.y - s.body).abs() < 1e-4,
            "{clo} {chi}"
        );
        assert!(chi.x < 0.5 - 0.025 && clo.x > -0.5 + 0.025, "{clo} {chi}");
        assert!(!parts.lid.uses(Mat::Cloth));
        // The lid is relative to the hinge: it touches the origin.
        let (llo, lhi) = parts.lid.bounds();
        // The knuckle sits on the pivot; the hasp reaches below it.
        assert!(llo.y > -0.05 && llo.y < -0.004, "{llo}");
        assert!((llo.z + 0.006).abs() < 1e-4 && lhi.z > 0.55, "{llo} {lhi}");
        assert!(llo.x < 0.0 && lhi.x > 0.0);
        // Closed, body and lid make up the chest.
        let closed = chest(size, seed);
        check(&closed, v(-0.5, 0.0, -0.3), v(0.5, 0.6, 0.3), 1.5e-3);
        assert_eq!(
            closed.triangles(),
            parts.body.triangles() + parts.lid.triangles()
        );
        let lid_back = parts.lid.moved(Mat4::from_translation(parts.hinge));
        for (mat, data) in &lid_back.pieces {
            let (_, lid_data) = closed.pieces.iter().find(|(m, _)| m == mat).unwrap();
            assert!(lid_data.positions.ends_with(&data.positions));
        }
    }
}

#[test]
fn a_quilt_raises_the_contents_close_to_the_rim() {
    // WISH-019: seen from eye height, the floor of a deep chest hides
    // behind its front wall. A padded quilt lifts the contents up.
    for size in [v(1.0, 0.6, 0.55), v(1.2, 0.55, 0.5), v(1.0, 0.7, 1.0)] {
        for seed in [seed_where(1, 0.5, true), seed_where(1, 0.5, false)] {
            let parts = chest_parts(size, seed, false);
            let s = chest_shape(size, seed);
            assert!(parts.floor > s.body * 0.6, "{} {}", parts.floor, s.body);
            // The underside of the shut lid, just above the wall tops.
            assert!((parts.lid_base - (s.body + 0.004)).abs() < 1e-6);
            assert!((parts.lid_base - parts.floor - CHEST_QUILT_GAP - 0.004).abs() < 1e-5);
            assert!(parts.floor < s.body - 0.05, "{} {}", parts.floor, s.body);
            let quilt = Model {
                pieces: parts
                    .body
                    .pieces
                    .iter()
                    .filter(|(m, _)| *m == Mat::Quilt)
                    .cloned()
                    .collect(),
            };
            assert_clean(&quilt);
            let (lo, hi) = quilt.bounds();
            // From the lined bottom up to where the contents rest, filling
            // the lined inside.
            assert!((lo.y - (CHEST_BOTTOM + CHEST_LINING)).abs() < 1e-4, "{lo}");
            assert!((hi.y - parts.floor).abs() < 1e-4, "{hi}");
            let (ix, iz) = (
                s.wx - CHEST_BOARD - CHEST_LINING,
                s.wz - CHEST_BOARD - CHEST_LINING,
            );
            assert!(lo.abs_diff_eq(v(-ix, lo.y, -iz), 1e-4), "{lo}");
            assert!(hi.abs_diff_eq(v(ix, hi.y, iz), 1e-4), "{hi}");
        }
    }
}

#[test]
fn an_opened_lid_lies_behind_and_above_the_body() {
    let size = v(1.0, 0.6, 0.6);
    for seed in [seed_where(1, 0.5, true), seed_where(1, 0.5, false)] {
        let parts = chest_parts(size, seed, false);
        let open = parts
            .lid
            .moved(Mat4::from_translation(parts.hinge) * Mat4::from_rotation_x(-1.9));
        let (lo, hi) = open.bounds();
        // Above the wall tops and behind the back face: clear of the front.
        assert!(lo.y > parts.hinge.y - 0.1, "{lo}");
        assert!(hi.z < parts.hinge.z + 0.01, "{hi}");
        assert!(lo.z > parts.hinge.z - 0.6, "{lo}");
        let (_, body_hi) = parts.body.bounds();
        assert!(hi.y > body_hi.y + 0.5, "the front is raised: {hi}");
        // A positive angle would instead sink the front into the body.
        let shut = parts.lid.moved(Mat4::from_rotation_x(0.5));
        assert!(shut.bounds().0.y < -0.2);
    }
}

#[test]
fn a_padlock_hangs_in_front_of_the_hasp_only_when_asked() {
    let size = v(1.0, 0.6, 0.6);
    let seed = seed_where(2, 0.5, false);
    let open = chest_parts(size, seed, false);
    let locked = chest_parts(size, seed, true);
    assert_eq!(open.lid, locked.lid);
    assert_eq!((open.hinge, open.floor), (locked.hinge, locked.floor));
    assert!(tris(&locked.body, Mat::Iron) > tris(&open.body, Mat::Iron));
    assert_clean(&locked.body);
    let (_, open_hi) = open.body.bounds();
    let (lo, hi) = locked.body.bounds();
    assert!(open_hi.z <= 0.3 + 1e-4);
    assert!(hi.z > 0.3 + 0.015, "{hi}");
    assert_eq!(lo, open.body.bounds().0);
    // The padlock hangs below the lid line, above the bottom.
    let iron = |m: &Model| {
        m.pieces
            .iter()
            .find(|(mat, _)| *mat == Mat::Iron)
            .unwrap()
            .1
            .positions
            .clone()
    };
    let before = iron(&open.body).len();
    let added = iron(&locked.body);
    assert!(added.len() > before);
    assert!(
        added[before..]
            .iter()
            .all(|q| q[2] > 0.3 && q[1] < locked.hinge.y && q[1] > CHEST_BOTTOM)
    );
    assert_eq!(chest(size, seed), chest(size, seed));
    assert_eq!(chest_parts(size, seed, false), open);
}
