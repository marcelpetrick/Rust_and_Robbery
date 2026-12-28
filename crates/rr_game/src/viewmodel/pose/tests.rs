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
        from: None,
        secs,
        sway: 1.0,
        power,
        shake: 1.0,
        since_release,
        block: BlockView::default(),
    }
}

#[test]
fn the_string_draws_back_with_power() {
    assert!(nock(0.0).abs_diff_eq(Vec3::new(0.0, ARROW_RISE, BRACE), 1e-6));
    assert!(nock(-1.0).abs_diff_eq(nock(0.0), 1e-6));
    assert!(nock(2.0).abs_diff_eq(Vec3::new(0.0, ARROW_RISE, BRACE + DRAW_LENGTH), 1e-6));
    // The nocked arrow: its nock on the string, its shaft across the shelf
    // beside the grip, its odd vane (+Y of the arrow) pointing away from
    // the bow. It points outwards by 13.1 degrees at rest and 3.6 at full
    // draw.
    let tail = Vec3::Z * shapes::ARROW_HALF;
    let crossing = Vec3::new(-ARROW_SIDE, ARROW_RISE, 0.0);
    for (power, degrees) in [(0.0, 13.134), (1.0, 3.641)] {
        let arrow = nocked_arrow(power);
        assert!(arrow.transform_point(tail).abs_diff_eq(nock(power), 1e-6));
        let reach = nock(power).distance(crossing);
        let over = arrow.transform_point(tail - Vec3::Z * reach);
        assert!(over.abs_diff_eq(crossing, 1e-5), "{over}");
        assert!(
            (arrow.rotation * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-6),
            "upright"
        );
        let out = arrow.rotation * nocked_vanes().rotation * Vec3::Y;
        assert!(out.x < -0.97 && out.y.abs() < 1e-6, "{out}");
        let ahead = arrow.rotation * Vec3::NEG_Z;
        let yaw = (-ahead.x).asin().to_degrees();
        assert!((yaw - degrees).abs() < 0.01, "{yaw}");
        assert_eq!(arrow.scale, Vec3::ONE);
    }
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
                let seat = nocked_arrow(power);
                let seated: Vec<Vec3> = arrow.iter().map(|p| seat.transform_point(*p)).collect();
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
        let head = nocked_arrow(power).transform_point(Vec3::Z * (SHAFT_FRONT - HEAD_LENGTH));
        // Near full draw the nock and the hand on it go out at the lower
        // left corner, but for the finger tips on the string (picture
        // review of v0.9.0); the arrow head stays in view all the way.
        assert!(
            power > 0.7 || in_view(drawn.transform_point(nock(power))),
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
    // The arrow on the string points where the shot goes, straight ahead,
    // and the bow leans as an archer holds it.
    let along = full.rotation * nocked_arrow(1.0).rotation * Vec3::NEG_Z;
    assert!(along.angle_between(Vec3::NEG_Z) < 0.1_f32.to_radians());
    let up = full.rotation * Vec3::Y;
    assert!((up.x.atan2(up.y) + DRAWN_CANT).abs() < 0.01, "{up}");
    // The grip comes in towards the middle and lowers. The nock ends close
    // to the eye, in the lower left corner, like a hand beside the cheek:
    // further left than at rest, which keeps the crosshair free and the
    // arrow in line with the shot, and just below the lower edge, so that
    // of the draw hand only the hooked fingers and part of the glove show
    // at the edge (picture review of v0.9.0).
    assert!(full.translation.x > slack.translation.x);
    assert!(full.translation.y < slack.translation.y);
    let cheek = full.transform_point(nock(1.0));
    assert!(-cheek.z < 0.3, "{cheek}");
    assert!(-cheek.z > CLEARANCE, "{cheek}");
    let s = screen_point(cheek).unwrap();
    assert!(s.x < -0.8 && s.x > -1.0, "{s}");
    assert!(s.y < -1.0 && s.y > -1.15, "{s}");
    let rest_nock = slack.transform_point(nock(0.0));
    assert!(
        cheek.z > rest_nock.z + 0.25,
        "the string comes back to the eye"
    );
}

#[test]
fn a_steady_bow_never_covers_the_crosshair() {
    // At every draw of a steady bow, limbs and grip pass the middle of the
    // picture on the left, a tenth of its half height or more away, so the
    // target shows. Tired arms may sway the limb over it.
    let mut solid = vertices(&shapes::bow_grip());
    for bend in [0.0, 1.0] {
        let limbs = shapes::bow_limbs(bend).positions;
        solid.extend(limbs.iter().map(|q| Vec3::from_array(*q)));
    }
    let mut before: Option<Quat> = None;
    for power in (0..=200).map(|i| i as f32 / 200.0) {
        let pose = bow_pose(&HeldView {
            power,
            ..HeldView::default()
        });
        let beside: Vec<f32> = solid
            .iter()
            .map(|p| screen_point(pose.transform_point(*p)).unwrap())
            .filter(|s| s.y.abs() < 0.12)
            .map(|s| -s.x * VIEW_ASPECT)
            .collect();
        let away = beside.iter().copied().reduce(f32::min).unwrap();
        assert!(away > 0.1, "power {power}: {away}");
        // The bow turns and leans evenly on the way: no jump at any draw.
        if let Some(last) = before.replace(pose.rotation) {
            let turned = last.angle_between(pose.rotation).to_degrees();
            assert!(turned < 1.0, "power {power}: {turned}");
        }
    }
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
        from: None,
        secs: 1.0,
        sway: 0.5,
        power: 0.4,
        shake: 0.2,
        since_release: 0.05,
        block: BlockView::default(),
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

/// Parts that should touch may be this far apart: 5 mm.
const TOUCH: f32 = 0.005;
/// A string without an arrow is straight: its middle lies at most this far
/// from the line between the limb tips.
const STRAIGHT: f32 = 0.001;
/// Around the nock the string sits in the arrow's slot, so the string
/// check skips the arrow there.
const NOCK_SLOT: f32 = 0.012;
/// Largest gap between two points spread over a surface for the checks.
const SPACING: f32 = 0.003;

/// Every way the bow is held: each tenth of the draw while swaying and
/// trembling, every hundredth of a second of the snap and ring after a
/// release (slack, the arrow gone), and a new draw while the limbs still
/// ring. Crouching and leaning move the camera, not the bow in it.
fn bow_states() -> Vec<HeldView> {
    let mut out = Vec::new();
    for i in 0..=10 {
        for secs in [0.0, 0.7, 1.9] {
            out.push(bow_view(i as f32 / 10.0, secs, -1.0));
        }
    }
    for k in 0..=60 {
        out.push(bow_view(0.0, 1.3, k as f32 * 0.01));
    }
    for since in [0.36, 0.42, 0.5] {
        for i in 1..=10 {
            out.push(bow_view(i as f32 / 10.0, 2.2, since));
        }
    }
    out
}

/// Distance of `p` from the segment `a`..`b`, and where along it (0..=1)
/// the nearest point lies.
fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let span = b - a;
    let along = ((p - a).dot(span) / span.length_squared().max(1e-12)).clamp(0.0, 1.0);
    (p.distance(a + span * along), along)
}

/// The two ends of a bar placed by [`bar_between`].
fn bar_ends(bar: Transform) -> (Vec3, Vec3) {
    let half = bar.rotation * Vec3::Y * bar.scale.y * 0.5;
    (bar.translation - half, bar.translation + half)
}

/// Points over every triangle of a mesh, at most [`SPACING`] apart, so a
/// long thin part such as the shaft cannot pass through a check between
/// its vertices.
fn surface_points(data: &crate::level::mesh::MeshData) -> Vec<Vec3> {
    let at = |i: u32| Vec3::from_array(data.positions[i as usize]);
    data.indices
        .chunks(3)
        .flat_map(|t| {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            let edge = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let n = (edge / SPACING).ceil().max(1.0) as u32;
            (0..=n).flat_map(move |i| {
                (0..=n - i).map(move |j| {
                    a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32)
                })
            })
        })
        .collect()
}

/// How deep `p` lies inside the limbs bent along `line` (positive:
/// inside), from the limb's centre line and its half thickness there.
fn depth_in_limbs(p: Vec3, line: &[Vec3]) -> f32 {
    let q = Vec3::new(p.x / shapes::LIMB_WIDTH, p.y, p.z);
    let mut run = vec![0.0_f32];
    for w in line.windows(2) {
        run.push(run[run.len() - 1] + w[0].distance(w[1]));
    }
    let total = run[run.len() - 1];
    line.windows(2)
        .enumerate()
        .map(|(i, w)| {
            let (d, k) = to_segment(q, w[0], w[1]);
            shapes::limb_radius((run[i] + (run[i + 1] - run[i]) * k) / total) - d
        })
        .fold(f32::MIN, f32::max)
}

/// Lowest and highest corner of the pieces of `model` made of `mat`.
fn bounds_of(model: &crate::models::Model, mat: crate::textures::Mat) -> (Vec3, Vec3) {
    model
        .pieces
        .iter()
        .filter(|(m, _)| *m == mat)
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// The arrow's surface with its vanes turned as on the string, the shelf's
/// corners and the grip wrap's half size.
struct BowParts {
    arrow: Vec<Vec3>,
    shelf: (Vec3, Vec3),
    wrap: Vec3,
}

impl BowParts {
    fn new() -> Self {
        use crate::textures::Mat;
        let turn = nocked_vanes();
        let mut arrow: Vec<Vec3> = shapes::arrow_body()
            .pieces
            .iter()
            .flat_map(|(_, d)| surface_points(d))
            .collect();
        arrow.extend(
            surface_points(&shapes::arrow_vanes())
                .into_iter()
                .map(|p| turn.transform_point(p)),
        );
        let grip = shapes::bow_grip();
        Self {
            arrow,
            shelf: bounds_of(&grip, Mat::LeatherDark),
            wrap: bounds_of(&grip, Mat::Leather).1,
        }
    }
}

/// The worst of each measure over every state the bow is held in.
#[derive(Debug, Default)]
struct BowFit {
    /// Gap between an end of the string and its limb tip.
    tip_gap: f32,
    /// Gap between the middle of the string and the arrow's nock.
    nock_gap: f32,
    /// How far the middle of a string without an arrow lies off the line
    /// between the tips.
    slack_bend: f32,
    /// How deep the arrow reaches into the limbs, the grip wrap and the
    /// shelf, and the string into the arrow away from its nock.
    in_limbs: f32,
    in_grip: f32,
    in_shelf: f32,
    in_string: f32,
    /// How far the shaft lies off the top of the shelf where it crosses
    /// the grip, or beside the shelf.
    off_shelf: f32,
    /// States with and without an arrow on the string.
    nocked: u32,
    slack: u32,
}

/// Measures the string of one state: its ends against the limb tips, its
/// thickness, the meeting of its halves; a string without an arrow must
/// be straight. Gives the two halves, each from its tip to the nock.
fn fit_string(view: &HeldView, line: &[Vec3], fit: &mut BowFit) -> [(Vec3, Vec3); 2] {
    use crate::viewmodel::string_half;
    let pose = bow_pose(view);
    let tips = [line[line.len() - 1], line[0]];
    let halves = [true, false].map(|upper| {
        let half = string_half(upper, view);
        assert_eq!((half.scale.x, half.scale.z), (1.0, 1.0), "one thickness");
        bar_ends(half)
    });
    for ((from, _), tip) in halves.iter().zip(tips) {
        let gap = pose
            .transform_point(*from)
            .distance(pose.transform_point(tip));
        fit.tip_gap = fit.tip_gap.max(gap);
    }
    // A half that points almost straight down turns with a rounding error
    // of up to 0.2 mm, so the halves meet within half a millimetre.
    let joint = halves[0].1.distance(halves[1].1);
    assert!(joint < 0.0005, "the halves meet: {joint} in {view:?}");
    if !crate::equipment::arrow_on_string(true, view.since_release) {
        fit.slack += 1;
        let (off, _) = to_segment(halves[0].1, tips[0], tips[1]);
        fit.slack_bend = fit.slack_bend.max(off);
    }
    halves
}

/// Measures the nocked arrow of one state against the string, the limbs
/// bent along `line`, the grip wrap and the shelf.
fn fit_arrow(
    view: &HeldView,
    line: &[Vec3],
    halves: &[(Vec3, Vec3); 2],
    parts: &BowParts,
    fit: &mut BowFit,
) {
    fit.nocked += 1;
    let pose = bow_pose(view);
    let seat = nocked_arrow(view.power);
    let notch = seat.transform_point(Vec3::Z * shapes::ARROW_HALF);
    for (_, middle) in halves {
        let gap = pose
            .transform_point(notch)
            .distance(pose.transform_point(*middle));
        fit.nock_gap = fit.nock_gap.max(gap);
    }
    let (shelf_lo, shelf_hi) = parts.shelf;
    for p in parts.arrow.iter().map(|p| seat.transform_point(*p)) {
        fit.in_limbs = fit.in_limbs.max(depth_in_limbs(p, line));
        if p.y.abs() < parts.wrap.y {
            let e = Vec2::new(p.x / parts.wrap.x, p.z / parts.wrap.z).length();
            fit.in_grip = fit.in_grip.max(1.0 - e);
        }
        let inside = (p - shelf_lo)
            .min_element()
            .min((shelf_hi - p).min_element());
        fit.in_shelf = fit.in_shelf.max(inside);
        if p.distance(notch) > NOCK_SLOT {
            for (a, b) in halves {
                let (d, _) = to_segment(p, *a, *b);
                fit.in_string = fit.in_string.max(crate::viewmodel::STRING_RADIUS - d);
            }
        }
    }
    // The shaft crosses the grip on top of the shelf.
    let front = seat.transform_point(Vec3::Z * shapes::SHAFT_FRONT);
    let over = notch.lerp(front, (notch.z - shapes::SHELF.z) / (notch.z - front.z));
    let lift = over.y - 0.0043 - shelf_hi.y;
    let beside = (shelf_lo.x - over.x).max(over.x - shelf_hi.x);
    fit.off_shelf = fit.off_shelf.max(lift.abs()).max(beside);
}

#[test]
fn the_string_meets_both_tips_and_the_nock_at_every_draw() {
    let parts = BowParts::new();
    let mut fit = BowFit::default();
    for view in bow_states() {
        let line = shapes::bent_bow_line(crate::viewmodel::bow_bend(&view));
        let halves = fit_string(&view, &line, &mut fit);
        if crate::equipment::arrow_on_string(true, view.since_release) {
            fit_arrow(&view, &line, &halves, &parts, &mut fit);
        }
    }
    assert!(fit.nocked > 40 && fit.slack > 30, "{fit:?}");
    assert!(
        fit.tip_gap <= TOUCH,
        "string ends off the limb tips: {fit:?}"
    );
    assert!(fit.nock_gap <= TOUCH, "string middle off the nock: {fit:?}");
    assert!(
        fit.slack_bend <= STRAIGHT,
        "a string without an arrow bends: {fit:?}"
    );
    assert!(
        fit.in_limbs <= 0.0,
        "the arrow cuts through the limbs: {fit:?}"
    );
    assert!(
        fit.in_grip <= 0.0,
        "the arrow cuts through the grip: {fit:?}"
    );
    assert!(
        fit.in_shelf <= 0.0,
        "the arrow cuts through the shelf: {fit:?}"
    );
    assert!(
        fit.in_string <= 0.0,
        "the arrow cuts through the string: {fit:?}"
    );
    assert!(
        fit.off_shelf <= 0.001,
        "the arrow is off the shelf: {fit:?}"
    );
}
