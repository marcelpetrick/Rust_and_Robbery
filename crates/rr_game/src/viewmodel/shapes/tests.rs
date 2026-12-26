// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapon and arrow meshes.

use super::*;
use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn check(m: &Model) {
    assert_ne!(m.pieces.len(), 0);
    for (mat, d) in &m.pieces {
        assert_well_formed(d);
        assert_outward(d);
        assert!(!d.indices.is_empty(), "{mat:?} is empty");
    }
}

fn piece(m: &Model, mat: Mat) -> &MeshData {
    &m.pieces.iter().find(|(x, _)| *x == mat).unwrap().1
}

#[test]
#[allow(clippy::many_single_char_names)] // Coordinates and sizes read best as x, y, z, w, h.
fn the_blade_tapers_into_a_sharp_point() {
    let (w, t, f) = blade_section(0.0);
    assert!(close(w, BLADE_HALF_WIDTH) && close(t, BLADE_HALF_THICKNESS) && close(f, 1.0));
    assert_eq!(blade_section(-1.0), blade_section(0.0));
    let (w, t, f) = blade_section(0.5);
    assert!(close(w, 0.024 * 0.85), "{w}");
    assert!(close(t, 0.0034 * 0.825), "{t}");
    assert!(close(f, 1.0));
    let (w, t, f) = blade_section(0.9);
    assert!(close(w, 0.024 * 0.73 * 0.75), "{w}");
    assert!(close(t, 0.0034 * 0.685 * 0.75_f32.sqrt()), "{t}");
    assert!(close(f, 0.0));
    assert_eq!(blade_section(1.0), (0.0, 0.0, 0.0));
    assert_eq!(blade_section(2.0), (0.0, 0.0, 0.0));
    // The fuller is a groove at the root and gone near the point.
    let root = blade_outline(0.0);
    assert!(close(root[3].y, 0.0034 * 0.55) && close(root[9].y, -0.0034 * 0.55));
    assert!(close(root[0].x, 0.024) && close(root[6].x, -0.024));
    let near_point = blade_outline(0.9);
    assert!(close(near_point[3].y, near_point[2].y));
    let d = blade();
    assert_well_formed(&d);
    assert_outward(&d);
    assert!(is_watertight(&d));
    let top = d.positions.iter().map(|q| q[1]).fold(f32::MIN, f32::max);
    let bottom = d.positions.iter().map(|q| q[1]).fold(f32::MAX, f32::min);
    assert!(close(top, SWORD_POINT) && close(bottom, GUARD_Y - 0.01));
    let wide = d.positions.iter().map(|q| q[0].abs()).fold(0.0, f32::max);
    let thick = d.positions.iter().map(|q| q[2].abs()).fold(0.0, f32::max);
    assert!(close(wide, BLADE_HALF_WIDTH) && close(thick, BLADE_HALF_THICKNESS));
    // The bevels are flat facets: an edge vertex faces sideways and up.
    let n = Vec3::from_array(d.normals[0]);
    assert!(n.x > 0.0 && n.z > 0.0 && n.y.abs() < 1e-6, "{n}");
}

#[test]
fn the_sword_is_one_piece_about_the_hand() {
    let m = sword();
    check(&m);
    assert!(m.uses(Mat::Blade) && m.uses(Mat::Iron) && m.uses(Mat::LeatherDark));
    // The blade has its own lightly rusted steel; goblets keep the silver.
    assert!(!m.uses(Mat::Silver));
    let (lo, hi) = m.bounds();
    assert!(close(hi.y, SWORD_POINT), "{hi}");
    assert!(close(lo.y, -0.098 - 0.0235), "{lo}");
    assert!(
        close(hi.x, 0.107 + 0.0105) && close(lo.x, -0.1175),
        "{lo} {hi}"
    );
    // The hand (the origin) is inside the grip, under the guard.
    let grip = piece(&m, Mat::LeatherDark);
    assert!(is_watertight(grip));
    let radius = grip
        .positions
        .iter()
        .filter(|q| q[1].abs() < 0.03)
        .map(|q| q[0].hypot(q[2]))
        .fold(f32::MAX, f32::min);
    assert!(radius > 0.0145 - 1e-4, "{radius}");
}

#[test]
fn the_blackjack_is_a_small_stitched_leather_sap() {
    let m = blackjack();
    check(&m);
    assert!(m.uses(Mat::LeatherDark) && m.uses(Mat::Leather) && m.uses(Mat::Cord));
    assert!(!m.uses(Mat::Oak) && !m.uses(Mat::OakDark), "no wooden club");
    assert!(is_watertight(piece(&m, Mat::LeatherDark)));
    let (lo, hi) = m.bounds();
    // The welt runs over the end; the strap hangs below the butt.
    assert!(
        hi.y > SAP_END + 0.002 && hi.y <= SAP_END + 0.0028 + 1e-6,
        "{hi}"
    );
    assert!(
        lo.y < -0.168 - 0.002 && lo.y >= -0.168 - 0.0032 - 1e-6,
        "{lo}"
    );
    assert!(hi.x < 0.035 && lo.x > -0.035, "a slim sap: {lo} {hi}");
    assert!(close(sap_squash(0.0), 1.0));
    assert!(close(sap_squash(FRAC_PI_2), 0.86));
    let seam = seam_line();
    assert_eq!(seam.len(), 15);
    assert!(seam[0].abs_diff_eq(Vec3::new(0.0137, 0.05, 0.0), 1e-6));
    assert!(seam[7].abs_diff_eq(Vec3::new(0.0, SAP_END + 0.0012, 0.0), 1e-6));
    assert!(seam[14].abs_diff_eq(Vec3::new(-0.0137, 0.05, 0.0), 1e-6));
}

#[test]
fn the_bow_limbs_end_where_the_string_is_tied() {
    assert_eq!(tip(true), Vec3::new(0.0, LIMB_TIP, BRACE));
    assert_eq!(tip(false), Vec3::new(0.0, -LIMB_TIP, BRACE));
    assert!(close(limb_z(0.0), 0.0));
    assert!(close(limb_z(0.5), 0.19 * 0.25));
    assert!(close(limb_z(0.85), 0.19 * 0.7225 - 0.07 * 0.5));
    assert!(close(limb_z(1.0), BRACE));
    // The recurve: the end of the limb bends less than a plain curve would.
    assert!(limb_z(1.0) - limb_z(0.9) < 0.19 * (1.0 - 0.81));
    let line = bow_line();
    assert_eq!(line.len(), 31);
    assert_eq!(line[0], tip(false));
    assert_eq!(line[15], Vec3::ZERO);
    assert_eq!(line[30], tip(true));
    let m = bow();
    check(&m);
    assert!(m.uses(Mat::Oak) && m.uses(Mat::Leather) && m.uses(Mat::OakDark));
    assert!(m.uses(Mat::LeatherDark), "the arrow shelf");
    let (lo, hi) = m.bounds();
    assert!(close(hi.y, LIMB_TIP + 0.016) && close(lo.y, -LIMB_TIP - 0.016));
    // Limbs are flat: wider side to side than front to back at the grip.
    let limbs = piece(&m, Mat::Oak);
    let near_grip = |axis: usize| {
        limbs
            .positions
            .iter()
            .filter(|q| q[1].abs() < 0.01)
            .map(|q| q[axis].abs())
            .fold(0.0, f32::max)
    };
    assert!(
        near_grip(0) > near_grip(2) * 1.3,
        "{} {}",
        near_grip(0),
        near_grip(2)
    );
}

#[test]
fn drawing_bends_the_limbs_most_at_the_tips() {
    for upper in [true, false] {
        let sign = if upper { 1.0 } else { -1.0 };
        let full = bent_tip(upper, 1.0);
        assert!(full.abs_diff_eq(
            Vec3::new(0.0, sign * (LIMB_TIP - FLEX_IN), BRACE + FLEX_BACK),
            1e-6
        ));
        assert_eq!(bent_tip(upper, 0.0), tip(upper));
    }
    // The grip does not move; the middle of a limb moves a quarter as far
    // as its tip.
    assert_eq!(limb_point(0.0, 1.0, 1.0), limb_point(0.0, 1.0, 0.0));
    let mid = limb_point(0.5, 1.0, 1.0) - limb_point(0.5, 1.0, 0.0);
    assert!(close(mid.z, FLEX_BACK * 0.25));
    assert!(close(mid.y, -FLEX_IN * 0.25));
    let line = bent_bow_line(0.6);
    assert_eq!(line.len(), 31);
    assert_eq!(line[0], bent_tip(false, 0.6));
    assert_eq!(line[15], Vec3::ZERO);
    assert_eq!(line[30], bent_tip(true, 0.6));
    let limbs = bow_limbs(1.0);
    assert_well_formed(&limbs);
    let top = limbs
        .positions
        .iter()
        .map(|q| q[1])
        .fold(f32::MIN, f32::max);
    assert!(top < LIMB_TIP - FLEX_IN + 0.01, "{top}");
    let horn = horn();
    assert_well_formed(&horn);
    // The shelf holds the nocked arrow above the grip wrap.
    let grip = bow_grip();
    check(&grip);
    assert!(grip.uses(Mat::Leather));
    assert!(grip.uses(Mat::LeatherDark));
    let shelf_top = piece(&grip, Mat::LeatherDark)
        .positions
        .iter()
        .map(|q| q[1])
        .fold(f32::MIN, f32::max);
    assert!(close(shelf_top, SHELF.y + 0.004), "{shelf_top}");
    assert!(
        ARROW_RISE - 0.0043 >= shelf_top - 1e-4,
        "the shaft lies on it"
    );
    assert!(ARROW_RISE - 0.0043 < shelf_top + 0.002);
}

#[test]
fn the_arrow_head_is_lightly_rusted_iron() {
    use crate::textures::{Metal, Wear};
    // Held, flying and stuck arrows all use this body (WISH-088).
    assert!(arrow_body().uses(Mat::Iron));
    assert_eq!(Mat::Iron.wear(), Some((Metal::Iron, Wear::Light)));
}

#[test]
fn arrows_point_along_minus_z() {
    let body = arrow_body();
    check(&body);
    let (lo, hi) = body.bounds();
    assert!(close(lo.z, SHAFT_FRONT - HEAD_LENGTH), "{lo}");
    assert!(close(hi.z, ARROW_HALF + 0.009), "{hi}");
    let head = piece(&body, Mat::Iron);
    let point = head.positions.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
    assert!(close(point, SHAFT_FRONT - HEAD_LENGTH));
    let vanes = arrow_vanes();
    assert_well_formed(&vanes);
    assert_outward(&vanes);
    assert!(is_watertight(&vanes));
    assert_eq!(vanes.positions.len() % 3, 0);
    let back = ARROW_HALF - VANE_GAP;
    for q in &vanes.positions {
        let r = q[0].hypot(q[1]);
        assert!((0.0029..=0.0166).contains(&r), "{q:?}");
        assert!(
            q[2] >= back - VANE_LENGTH - 1e-5 && q[2] <= back + 1e-5,
            "{q:?}"
        );
    }
    // One vane stands straight up (the cock feather).
    assert!(
        vanes
            .positions
            .iter()
            .any(|q| close(q[1], 0.0165) && q[0].abs() < 0.001)
    );
}

#[test]
fn grips_are_wrapped_and_uvs_scale() {
    let mut d = MeshData {
        uvs: vec![[0.5, 0.25]],
        ..MeshData::default()
    };
    scale_uvs(&mut d, 2.0, 4.0);
    assert_eq!(d.uvs, vec![[1.0, 1.0]]);
    let g = wrapped_grip(0.01, 0.0, 0.1, 3.0);
    assert_well_formed(&g);
    assert_outward(&g);
    assert!(is_watertight(&g));
    let radii: Vec<f32> = g
        .positions
        .iter()
        .filter(|q| q[1] > 0.01 && q[1] < 0.09)
        .map(|q| q[0].hypot(q[2]))
        .collect();
    let (lo, hi) = radii
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), r| (lo.min(*r), hi.max(*r)));
    assert!(
        lo >= 0.01 - 1e-5 && hi <= 0.011 + 1e-5 && hi - lo > 0.0009,
        "{lo} {hi}"
    );
    let m = sword();
    let count: usize = m.pieces.iter().map(|(_, d)| d.positions.len()).sum();
    assert_eq!(vertices(&m).len(), count);
}

#[test]
fn the_blade_edges_and_the_fittings_can_take_a_second_metal() {
    let (all, flats, edges) = (blade(), blade_flats(), blade_edges());
    let triangles = |d: &MeshData| d.indices.len() / 3;
    assert!(triangles(&edges) > 0);
    assert_eq!(triangles(&flats) + triangles(&edges), triangles(&all));
    assert_eq!(
        flats.positions.len() + edges.positions.len(),
        all.positions.len()
    );
    // In every row of the blade the edges lie outside the flats (the root
    // cap, facing down, closes the whole section and is left out).
    let flat_sides = |y: f32| {
        flats
            .positions
            .iter()
            .zip(&flats.normals)
            .filter(|(q, n)| (q[1] - y).abs() < 1e-7 && n[1] > -0.5)
            .map(|(q, _)| q[0].abs())
            .fold(0.0_f32, f32::max)
    };
    for q in &edges.positions {
        assert!(q[0].abs() >= flat_sides(q[1]) - 1e-6, "{q:?}");
    }
    // The sword takes its edges and its fittings from named metals: the
    // edges once, and the quillons, two knobs, the block, two ferrules and
    // the pommel's wheel.
    let parts = crate::models::tests::added_parts(sword);
    assert!(parts.contains(&(EDGE_METAL, blade_edges())));
    assert!(parts.contains(&(Mat::Blade, blade_flats())));
    let fittings = parts.iter().filter(|(m, _)| *m == FITTING_METAL).count();
    assert_eq!(fittings, 7);
    assert_ne!(EDGE_METAL, FITTING_METAL);
}
