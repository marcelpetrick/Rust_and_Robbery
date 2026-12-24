// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapon poses and the view checks.

use super::*;
use crate::viewmodel::blow::Stroke;
use crate::viewmodel::shapes::{
    self, ARROW_RISE, GUARD_Y, HEAD_LENGTH, LIMB_TIP, SAP_END, SHAFT_FRONT, SWORD_POINT, vertices,
};

/// Width over height of the picture the checks assume (1600 x 900).
const VIEW_ASPECT: f32 = 16.0 / 9.0;

/// Where a point lands on the picture: `-1..=1` from the left to the right
/// edge and from the bottom to the top edge. Points behind the eye give
/// `None`. Shared with the blow tests.
pub(in crate::viewmodel) fn screen_point(p: Vec3) -> Option<Vec2> {
    let depth = -p.z;
    let half_height = (VIEW_FOV_DEGREES.to_radians() * 0.5).tan() * depth;
    (depth > 0.0).then(|| Vec2::new(p.x / (half_height * VIEW_ASPECT), p.y / half_height))
}

/// True when a point is beyond the near plane and inside the picture.
pub(in crate::viewmodel) fn in_view(p: Vec3) -> bool {
    -p.z > VIEW_NEAR && screen_point(p).is_some_and(|s| s.abs().max_element() <= 1.0)
}

/// Every eye-to-weapon distance stays well beyond the near plane. Shared
/// with the trail tests.
pub(in crate::viewmodel) const CLEARANCE: f32 = 0.15;

fn samples() -> impl Iterator<Item = f32> {
    (0..=20).map(|i| i as f32 / 20.0)
}

fn nearest(points: &[Vec3], pose: Transform) -> f32 {
    points
        .iter()
        .map(|p| -pose.transform_point(*p).z)
        .fold(f32::MAX, f32::min)
}

/// Every stroke at 61 moments from start to end, as the hands see it.
fn blow_views() -> Vec<(Equip, HeldView)> {
    let strokes = [
        Stroke::Slash { from_right: true },
        Stroke::Slash { from_right: false },
        Stroke::Thrust { from_right: true },
        Stroke::Thrust { from_right: false },
        Stroke::Cosh,
    ];
    let mut out = Vec::new();
    for stroke in strokes {
        for i in 0..=60 {
            let blow = Blow::at(stroke, stroke.length() * i as f32 / 60.0);
            out.push((
                stroke.weapon(),
                HeldView {
                    blow: Some(blow),
                    secs: i as f32 * 0.3,
                    ..HeldView::default()
                },
            ));
        }
    }
    out
}

/// The bow drawn to `power`, swaying and trembling as hard as it can.
fn bow_view(power: f32, secs: f32, since_release: f32) -> HeldView {
    HeldView {
        blow: None,
        secs,
        sway: 1.0,
        power,
        shake: 1.0,
        since_release,
    }
}

#[test]
fn the_string_draws_back_with_power() {
    assert!(nock(0.0).abs_diff_eq(Vec3::new(0.0, ARROW_RISE, BRACE), 1e-6));
    assert!(nock(-1.0).abs_diff_eq(nock(0.0), 1e-6));
    assert!(nock(2.0).abs_diff_eq(Vec3::new(0.0, ARROW_RISE, BRACE + DRAW_LENGTH), 1e-6));
    assert!(arrow_seat(1.0).abs_diff_eq(
        Vec3::new(
            -ARROW_SIDE,
            ARROW_RISE,
            BRACE + DRAW_LENGTH - shapes::ARROW_HALF
        ),
        1e-6
    ));
    // The braced string is straight: the nocking point lies on the line
    // between the tips.
    let (top, bottom) = (shapes::tip(true), shapes::tip(false));
    let on_line = bottom.lerp(top, (ARROW_RISE - bottom.y) / (top.y - bottom.y));
    assert!(on_line.abs_diff_eq(nock(0.0), 1e-6));
    assert!(string_nock(0.0, 0.0).abs_diff_eq(nock(0.0), 1e-6));
    assert!(string_nock(0.5, -1.0).abs_diff_eq(nock(0.5) - Vec3::Z * RING_STRING, 1e-6));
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
    // One rigid transform: guard, point and pommel keep their distances
    // through every blow.
    let pommel = Vec3::new(0.0, -0.098, 0.0);
    for (equip, view) in blow_views() {
        if equip != Equip::Sword {
            continue;
        }
        let pose = held_pose(equip, &view);
        let guard = pose.transform_point(Vec3::Y * GUARD_Y);
        let point = pose.transform_point(Vec3::Y * SWORD_POINT);
        assert!((guard.distance(point) - shapes::BLADE_LENGTH).abs() < 1e-4);
        assert!((pose.transform_point(pommel).distance(guard) - (GUARD_Y + 0.098)).abs() < 1e-4);
        assert!(pose.transform_point(Vec3::ZERO).distance(pose.translation) < 1e-6);
    }
}

#[test]
fn nothing_in_hand_comes_near_the_near_plane() {
    let sword = vertices(&shapes::sword());
    let blackjack = vertices(&shapes::blackjack());
    for (equip, view) in blow_views() {
        let (points, name) = if equip == Equip::Sword {
            (&sword, "sword")
        } else {
            (&blackjack, "blackjack")
        };
        let pose = held_pose(equip, &view);
        assert!(nearest(points, pose) > CLEARANCE, "{name} in {view:?}");
    }
    let grip = vertices(&shapes::bow_grip());
    let mut arrow = vertices(&shapes::arrow_body());
    arrow.extend(
        shapes::arrow_vanes()
            .positions
            .iter()
            .map(|q| Vec3::from_array(*q)),
    );
    for secs in [0.0, 0.7, 1.9, 3.3] {
        for power in samples() {
            for since in [-1.0, 0.0, SNAP_TIME, 0.1] {
                let pose = bow_pose(&bow_view(power, secs, since));
                let bend = power + limb_ring(since);
                let mut bow = grip.clone();
                bow.extend(
                    shapes::bow_limbs(bend)
                        .positions
                        .iter()
                        .map(|q| Vec3::from_array(*q)),
                );
                assert!(nearest(&bow, pose) > CLEARANCE, "bow at {secs} {power}");
                let seated: Vec<Vec3> = arrow.iter().map(|p| *p + arrow_seat(power)).collect();
                assert!(nearest(&seated, pose) > CLEARANCE, "arrow at {power}");
                let string = [
                    shapes::bent_tip(true, bend),
                    shapes::bent_tip(false, bend),
                    string_nock(power, limb_ring(since)),
                ];
                assert!(nearest(&string, pose) > CLEARANCE, "string at {power}");
            }
        }
    }
}

#[test]
fn weapons_sit_where_the_hand_holds_them() {
    // Every part of a blow stays in the picture, from wind-up to recovery.
    for (equip, view) in blow_views() {
        let pose = held_pose(equip, &view);
        let ys: &[f32] = if equip == Equip::Sword {
            &[GUARD_Y, 0.45, SWORD_POINT]
        } else {
            &[0.15, SAP_END]
        };
        for y in ys {
            assert!(
                in_view(pose.transform_point(Vec3::Y * *y)),
                "{equip:?} {y} in {view:?}"
            );
        }
    }
    let rest = HeldView::default();
    let guard =
        screen_point(held_pose(Equip::Sword, &rest).transform_point(Vec3::Y * GUARD_Y)).unwrap();
    assert!(
        guard.x > 0.2 && guard.y < 0.0,
        "sword on the right: {guard}"
    );
    let sap =
        screen_point(held_pose(Equip::Blackjack, &rest).transform_point(Vec3::Y * 0.15)).unwrap();
    assert!(sap.x > 0.25 && sap.y < -0.2, "blackjack low right: {sap}");
    let bow = bow_pose(&rest);
    let grip = screen_point(bow.translation).unwrap();
    assert!(
        grip.x < -0.1 && in_view(bow.translation),
        "bow left of centre: {grip}"
    );
    let top = bow.transform_point(Vec3::Y * LIMB_TIP);
    assert!(top.x > bow.translation.x, "the bow is canted inwards");
    for power in samples() {
        let drawn = bow_pose(&bow_view(power, 1.3, -1.0));
        let head = arrow_seat(power) + Vec3::Z * (SHAFT_FRONT - HEAD_LENGTH);
        assert!(
            in_view(drawn.transform_point(nock(power))),
            "nock at {power}"
        );
        assert!(
            in_view(drawn.transform_point(head)),
            "arrow head at {power}"
        );
    }
}

#[test]
fn the_sword_rests_low_on_the_right_clear_of_the_middle() {
    // X2 of the swing study: every vertex of the blade, at every moment of
    // the idle sway, lies right of the middle third (so the crosshair is
    // free), below 60 % of the picture height, and the blade covers at
    // most 40 % of the height.
    let blade: Vec<Vec3> = shapes::blade()
        .positions
        .iter()
        .map(|q| Vec3::from_array(*q))
        .collect();
    for i in 0..40 {
        let view = HeldView {
            secs: i as f32 * 0.37,
            ..HeldView::default()
        };
        let pose = held_pose(Equip::Sword, &view);
        let seen: Vec<Vec2> = blade
            .iter()
            .map(|p| screen_point(pose.transform_point(*p)).unwrap())
            .collect();
        let left = seen.iter().map(|s| s.x).fold(f32::MAX, f32::min);
        let top = seen.iter().map(|s| s.y).fold(f32::MIN, f32::max);
        let bottom = seen.iter().map(|s| s.y).fold(f32::MAX, f32::min);
        assert!(left > 1.0 / 3.0, "the blade reaches the middle: {left}");
        assert!(top < 0.2, "the point is above 60 % of the height: {top}");
        assert!(
            (top - bottom) * 0.5 <= 0.4,
            "the blade covers {} of the height",
            (top - bottom) * 0.5
        );
        assert!(nearest(&blade, pose) > CLEARANCE);
    }
    // The blade leans away to the upper left at about 35 degrees from
    // upright on a 16:9 picture.
    let rest = held_pose(Equip::Sword, &HeldView::default());
    let guard = screen_point(rest.transform_point(Vec3::Y * GUARD_Y)).unwrap();
    let point = screen_point(rest.transform_point(Vec3::Y * SWORD_POINT)).unwrap();
    let lean = ((guard.x - point.x) * VIEW_ASPECT)
        .atan2(point.y - guard.y)
        .to_degrees();
    assert!((30.0..=40.0).contains(&lean), "leans {lean} degrees");
}

#[test]
fn drawing_brings_the_string_back_to_the_cheek() {
    let slack = bow_pose(&HeldView::default());
    let full = bow_pose(&HeldView {
        power: 1.0,
        ..HeldView::default()
    });
    assert_eq!(full.translation, BOW_DRAWN);
    assert!(
        full.rotation
            .abs_diff_eq(Quat::from_rotation_z(DRAWN_CANT), 1e-6)
    );
    // The bow comes in towards the middle and lowers a little, so the
    // arrow comes up to the eye line; the nock ends close to the eye, low
    // and just left of the middle, like a hand at the cheek.
    assert!(full.translation.x > slack.translation.x);
    assert!(full.translation.y < slack.translation.y);
    let cheek = full.transform_point(nock(1.0));
    assert!(-cheek.z < 0.3, "{cheek}");
    assert!(-cheek.z > CLEARANCE, "{cheek}");
    let s = screen_point(cheek).unwrap();
    assert!(s.x.abs() < 0.35, "{s}");
    assert!(s.y < 0.0, "{s}");
    let rest_nock = slack.transform_point(nock(0.0));
    assert!(
        cheek.z > rest_nock.z + 0.25,
        "the string comes back to the eye"
    );
    let rest_seen = screen_point(rest_nock).unwrap();
    assert!(s.x > rest_seen.x, "the hand moves in towards the middle");
}

#[test]
fn tired_arms_tremble_and_a_release_snaps_and_rings() {
    assert_eq!(shake(0.0), 0.0);
    assert!((shake(1.5) - 0.5).abs() < 1e-6);
    assert_eq!(shake(10.0), 1.0);
    assert_eq!(tremor(0.0).z, 0.0);
    for i in 0..50 {
        assert!(tremor(i as f32 * 0.11).length() <= TREMOR * 1.5);
    }
    let calm = bow_pose(&HeldView {
        power: 1.0,
        secs: 2.0,
        ..HeldView::default()
    });
    let shaking = bow_pose(&HeldView {
        power: 1.0,
        secs: 2.0,
        shake: 1.0,
        ..HeldView::default()
    });
    assert!((shaking.translation - calm.translation).abs_diff_eq(tremor(2.0), 1e-6));
    // The jump: nothing before a release, furthest at SNAP_TIME, then back.
    assert_eq!(release_snap(-0.5), 0.0);
    assert_eq!(release_snap(0.0), 0.0);
    assert!((release_snap(SNAP_TIME) - SNAP).abs() < 1e-6);
    assert!(release_snap(0.3) < SNAP * 0.01);
    let jumped = bow_pose(&HeldView {
        since_release: SNAP_TIME,
        ..HeldView::default()
    });
    assert!((jumped.translation.z - (BOW_REST.z - SNAP)).abs() < 1e-6);
    // The ring: nothing before, quick swings that die away.
    assert_eq!(limb_ring(-0.1), 0.0);
    assert_eq!(limb_ring(0.0), 0.0);
    let quarter = 0.25 / RING_HZ;
    assert!((limb_ring(quarter) - RING_DEPTH * (-quarter / RING_FADE).exp()).abs() < 1e-5);
    assert!(limb_ring(3.0 * quarter) < 0.0);
    assert!(limb_ring(0.6).abs() < RING_DEPTH * 0.01);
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
    let still = bow_pose(&HeldView::default());
    assert_eq!(still.translation, BOW_REST);
    assert!(
        still
            .rotation
            .abs_diff_eq(Quat::from_rotation_z(BOW_CANT), 1e-6)
    );
    let view = HeldView {
        blow: Some(Blow::at(Stroke::Cosh, 0.2)),
        secs: 1.0,
        sway: 0.5,
        power: 0.4,
        shake: 0.2,
        since_release: 0.05,
    };
    assert_eq!(held_pose(Equip::Bow, &view), bow_pose(&view));
    let mut sword = swing::sword_pose(None);
    sword.translation += swing::idle_sway(1.0);
    let rest = HeldView {
        secs: 1.0,
        ..HeldView::default()
    };
    assert_eq!(held_pose(Equip::Sword, &rest), sword);
    let mut sap = swing::blackjack_pose(view.blow.as_ref());
    sap.translation += swing::idle_sway(1.0);
    assert_eq!(held_pose(Equip::Blackjack, &view), sap);
}
