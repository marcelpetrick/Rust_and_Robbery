// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapon poses and the view checks.

use super::*;
use crate::viewmodel::shapes::{
    self, BLADE_LENGTH, GUARD_Y, HEAD_LENGTH, LIMB_TIP, SAP_END, SHAFT_FRONT, SWORD_POINT, vertices,
};

/// Width over height of the picture the checks assume (1600 x 900).
const VIEW_ASPECT: f32 = 16.0 / 9.0;

/// Where a point lands on the picture: `-1..=1` from the left to the right
/// edge and from the bottom to the top edge. Points behind the eye give
/// `None`.
fn screen_point(p: Vec3) -> Option<Vec2> {
    let depth = -p.z;
    let half_height = (VIEW_FOV_DEGREES.to_radians() * 0.5).tan() * depth;
    (depth > 0.0).then(|| Vec2::new(p.x / (half_height * VIEW_ASPECT), p.y / half_height))
}

/// True when a point is beyond the near plane and inside the picture.
fn in_view(p: Vec3) -> bool {
    -p.z > VIEW_NEAR && screen_point(p).is_some_and(|s| s.abs().max_element() <= 1.0)
}

/// Every eye-to-weapon distance stays well beyond the near plane.
const CLEARANCE: f32 = 0.15;

fn samples() -> impl Iterator<Item = f32> {
    (0..=20).map(|i| i as f32 / 20.0)
}

fn nearest(points: &[Vec3], pose: Transform) -> f32 {
    points
        .iter()
        .map(|p| -pose.transform_point(*p).z)
        .fold(f32::MAX, f32::min)
}

#[test]
fn the_string_draws_back_with_power() {
    assert!(nock(0.0).abs_diff_eq(Vec3::new(0.0, 0.0, BRACE), 1e-6));
    assert!(nock(-1.0).abs_diff_eq(nock(0.0), 1e-6));
    assert!(nock(2.0).abs_diff_eq(Vec3::new(0.0, 0.0, BRACE + DRAW_LENGTH), 1e-6));
    assert!(arrow_seat(1.0).abs_diff_eq(
        Vec3::new(-ARROW_SIDE, 0.0, BRACE + DRAW_LENGTH - shapes::ARROW_HALF),
        1e-6
    ));
    let rest = bar_between(shapes::tip(true), nock(0.0));
    let drawn = bar_between(shapes::tip(true), nock(1.0));
    assert!(drawn.scale.y > rest.scale.y);
    // The bar's ends sit on the tip and on the nock.
    let end = drawn.translation + drawn.rotation * Vec3::Y * drawn.scale.y * 0.5;
    assert!(end.abs_diff_eq(nock(1.0), 1e-5), "{end}");
    let start = drawn.translation - drawn.rotation * Vec3::Y * drawn.scale.y * 0.5;
    assert!(start.abs_diff_eq(shapes::tip(true), 1e-5), "{start}");
    let still = bar_between(Vec3::ZERO, Vec3::ZERO);
    assert!((still.scale.y - 1e-4).abs() < 1e-9);
}

#[test]
fn blows_swing_the_whole_weapon_about_the_hand() {
    assert!(swing_curve(0.0).abs() < 1e-6);
    assert!(swing_curve(1.0).abs() < 1e-6);
    assert!((swing_curve(0.5) - 1.0).abs() < 1e-6);
    assert!(swing_curve(3.0).abs() < 1e-6);
    let rest = sword_pose(0.0);
    assert_eq!(rest.translation, SWORD_REST);
    assert!(rest.rotation.abs_diff_eq(sword_rest_rotation(), 1e-6));
    assert!(
        sword_pose(1.0)
            .rotation
            .abs_diff_eq(sword_rest_rotation(), 1e-5)
    );
    let mid = sword_pose(MID_SWING);
    assert!(
        mid.translation
            .abs_diff_eq(SWORD_REST + Vec3::new(-0.12, 0.05, -0.14), 1e-6)
    );
    assert!(mid.rotation.abs_diff_eq(
        Quat::from_rotation_y(0.6) * Quat::from_rotation_x(-1.3) * sword_rest_rotation(),
        1e-6
    ));
    let bj = blackjack_pose(MID_SWING);
    assert!(
        bj.translation
            .abs_diff_eq(BLACKJACK_REST + Vec3::new(-0.06, 0.08, -0.12), 1e-6)
    );
    assert!(bj.rotation.abs_diff_eq(
        Quat::from_rotation_x(-1.0) * blackjack_rest_rotation(),
        1e-6
    ));
    assert_eq!(blackjack_pose(0.0).translation, BLACKJACK_REST);
    // One rigid transform: guard, point and pommel keep their distances
    // through the whole arc.
    let pommel = Vec3::new(0.0, -0.098, 0.0);
    for t in samples() {
        let pose = sword_pose(t);
        let guard = pose.transform_point(Vec3::Y * GUARD_Y);
        let point = pose.transform_point(Vec3::Y * SWORD_POINT);
        assert!((guard.distance(point) - BLADE_LENGTH).abs() < 1e-4, "{t}");
        assert!((pose.transform_point(pommel).distance(guard) - (GUARD_Y + 0.098)).abs() < 1e-4);
        assert!(pose.transform_point(Vec3::ZERO).distance(pose.translation) < 1e-6);
    }
}

#[test]
fn nothing_in_hand_comes_near_the_near_plane() {
    let sword = vertices(&shapes::sword());
    let blackjack = vertices(&shapes::blackjack());
    for t in samples() {
        assert!(nearest(&sword, sword_pose(t)) > CLEARANCE, "sword at {t}");
        assert!(
            nearest(&blackjack, blackjack_pose(t)) > CLEARANCE,
            "blackjack at {t}"
        );
    }
    let bow = vertices(&shapes::bow());
    let mut arrow = vertices(&shapes::arrow_body());
    arrow.extend(
        shapes::arrow_vanes()
            .positions
            .iter()
            .map(|q| Vec3::from_array(*q)),
    );
    for secs in [0.0, 0.7, 1.9, 3.3] {
        let pose = bow_pose(secs, 1.0);
        assert!(nearest(&bow, pose) > CLEARANCE, "bow at {secs}");
        for power in samples() {
            let seated: Vec<Vec3> = arrow.iter().map(|p| *p + arrow_seat(power)).collect();
            assert!(nearest(&seated, pose) > CLEARANCE, "arrow at {power}");
            let string = [shapes::tip(true), shapes::tip(false), nock(power)];
            assert!(nearest(&string, pose) > CLEARANCE, "string at {power}");
        }
    }
}

#[test]
fn weapons_sit_where_the_hand_holds_them() {
    for t in samples() {
        let sword = sword_pose(t);
        for y in [GUARD_Y, 0.45, SWORD_POINT] {
            assert!(
                in_view(sword.transform_point(Vec3::Y * y)),
                "sword {y} at {t}"
            );
        }
        let blackjack = blackjack_pose(t);
        for y in [0.15, SAP_END] {
            assert!(
                in_view(blackjack.transform_point(Vec3::Y * y)),
                "sap {y} at {t}"
            );
        }
    }
    let guard = screen_point(sword_pose(0.0).transform_point(Vec3::Y * GUARD_Y)).unwrap();
    assert!(
        guard.x > 0.2 && guard.y < 0.0,
        "sword on the right: {guard}"
    );
    let sap = screen_point(blackjack_pose(0.0).transform_point(Vec3::Y * 0.15)).unwrap();
    assert!(sap.x > 0.25 && sap.y < -0.2, "blackjack low right: {sap}");
    let bow = bow_pose(0.0, 0.0);
    let grip = screen_point(bow.translation).unwrap();
    assert!(
        grip.x < -0.1 && in_view(bow.translation),
        "bow left of centre: {grip}"
    );
    let top = bow.transform_point(Vec3::Y * LIMB_TIP);
    assert!(top.x > bow.translation.x, "the bow is canted inwards");
    for power in samples() {
        let head = arrow_seat(power) + Vec3::Z * (SHAFT_FRONT - HEAD_LENGTH);
        assert!(in_view(bow.transform_point(nock(power))), "nock at {power}");
        assert!(in_view(bow.transform_point(head)), "arrow head at {power}");
    }
}

#[test]
fn the_view_is_sixty_degrees_high_and_sixteen_by_nine() {
    let half = 30.0_f32.to_radians().tan();
    let corner = screen_point(Vec3::new(half * VIEW_ASPECT, half, -1.0)).unwrap();
    assert!(corner.abs_diff_eq(Vec2::ONE, 1e-5), "{corner}");
    assert_eq!(screen_point(Vec3::new(0.0, 0.0, 1.0)), None);
    assert_eq!(screen_point(Vec3::ZERO), None);
    assert!(in_view(Vec3::new(1.0, 0.5, -1.0)));
    assert!(!in_view(Vec3::new(0.0, 0.0, 1.0)));
    assert!(
        !in_view(Vec3::new(0.0, 0.0, -0.005)),
        "inside the near plane"
    );
    assert!(!in_view(Vec3::new(2.0, 0.0, -1.0)));
    assert!(!in_view(Vec3::new(0.0, 0.7, -1.0)));
}

#[test]
fn the_fill_lamp_follows_the_light_and_the_bow_sways() {
    assert!((fill_lumens(0.0) - FILL_FLOOR).abs() < 1e-6);
    assert!((fill_lumens(0.5) - 33.0).abs() < 1e-5);
    assert!((fill_lumens(2.0) - 63.0).abs() < 1e-5);
    assert!((fill_lumens(-1.0) - FILL_FLOOR).abs() < 1e-6);
    assert!(fill_lumens(0.3) > fill_lumens(0.2));
    assert_eq!(sway_offset(3.0, 0.0), Vec3::ZERO);
    assert!(sway_offset(0.0, 1.0).abs_diff_eq(Vec3::new(0.0, 0.04, 0.0), 1e-6));
    let still = bow_pose(0.0, 0.0);
    assert_eq!(still.translation, BOW_REST);
    assert!(
        still
            .rotation
            .abs_diff_eq(Quat::from_rotation_z(BOW_CANT), 1e-6)
    );
    assert_eq!(held_pose(Equip::Bow, 0.7, 1.0, 0.5), bow_pose(1.0, 0.5));
    assert_eq!(held_pose(Equip::Sword, 0.3, 1.0, 0.5), sword_pose(0.3));
    assert_eq!(
        held_pose(Equip::Blackjack, 0.3, 1.0, 0.5),
        blackjack_pose(0.3)
    );
}
