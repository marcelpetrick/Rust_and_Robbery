// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the gloved hands and the sleeved arms.

use super::*;
use crate::viewmodel::blow::{Blow, Stroke};
use crate::viewmodel::pose::tests::screen_point;
use crate::viewmodel::pose::{bar_between, bow_pose, held_pose};
use crate::viewmodel::string_half;

/// Width over height of the picture the checks assume.
const ASPECT: f32 = 16.0 / 9.0;
/// A finger touches its grip when its leather comes this close: 1.5 mm.
const TOUCH: f32 = 0.0015;
/// Leather may press into the grip's wrap ridges this far: 0.5 mm.
const PRESS: f32 = 0.0005;

const STROKES: [Stroke; 5] = [
    Stroke::Slash { from_right: true },
    Stroke::Slash { from_right: false },
    Stroke::Thrust { from_right: true },
    Stroke::Thrust { from_right: false },
    Stroke::Cosh,
];

fn points(data: &MeshData) -> Vec<Vec3> {
    data.positions
        .iter()
        .map(|q| Vec3::from_array(*q))
        .collect()
}

fn model_points(model: &Model) -> Vec<Vec3> {
    model.pieces.iter().flat_map(|(_, d)| points(d)).collect()
}

/// How far a point lies outside the grip's oval (negative: inside), for
/// points level with the grip.
fn outside(fit: &Fit, p: Vec3) -> f32 {
    let q = Vec2::new(p.x, p.z);
    let n = oval_norm(q, fit.grip.half()).max(1e-6);
    q.length() * (1.0 - 1.0 / n)
}

/// Each stroke at 50 moments from start to end, with the view it gives.
fn blow_views() -> Vec<(Equip, HeldView)> {
    let mut out = Vec::new();
    for stroke in STROKES {
        for i in 0..50 {
            let t = stroke.length() * i as f32 / 49.0;
            out.push((
                stroke.weapon(),
                HeldView {
                    blow: Some(Blow::at(stroke, t)),
                    secs: i as f32 * 0.21,
                    ..HeldView::default()
                },
            ));
        }
    }
    out
}

/// The bow held steady at five draw levels.
fn draws() -> Vec<HeldView> {
    (0..5)
        .map(|i| HeldView {
            power: i as f32 / 4.0,
            ..HeldView::default()
        })
        .collect()
}

/// The shift of a draw finger's knuckle, read back from its joints.
fn hook_offset_seen(hook: &Hook) -> Vec2 {
    let j = hook_joints(hook);
    Vec2::new(j[0].x, j[0].z)
}

/// Every glove vertex of a weapon in viewmodel camera space.
fn glove_seen(equip: Equip, view: &HeldView) -> Vec<Vec3> {
    let pose = held_pose(equip, view);
    let (base, fine) = glove(&fit(equip), equip == Equip::Bow);
    let mut seen: Vec<Vec3> = model_points(&base)
        .into_iter()
        .chain(model_points(&fine))
        .map(|p| pose.transform_point(p))
        .collect();
    if equip == Equip::Bow {
        let draw = pose * draw_hand(view.power);
        let (base, fine) = draw_glove();
        seen.extend(
            model_points(&base)
                .into_iter()
                .chain(model_points(&fine))
                .map(|p| draw.transform_point(p)),
        );
    }
    seen
}

/// Every vertex of the sleeves of a weapon's arms in camera space.
fn arms_seen(equip: Equip, view: &HeldView) -> Vec<Vec3> {
    let lower = points(&sleeve(FOREARM_RADII.0, FOREARM_RADII.1, 10));
    let upper = points(&sleeve(UPPER_RADII.0, UPPER_RADII.1, 10));
    let pose = held_pose(equip, view);
    arms(equip, pose, view)
        .into_iter()
        .flat_map(|(_, [fore, top])| {
            lower
                .iter()
                .map(move |p| fore.transform_point(*p))
                .chain(upper.iter().map(move |p| top.transform_point(*p)))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_finger_closes_round_its_grip_and_none_cuts_into_it() {
    for (name, fit) in [
        ("sword", SWORD_FIT),
        ("blackjack", BLACKJACK_FIT),
        ("bow", BOW_FIT),
    ] {
        for (k, finger) in FINGERS.iter().enumerate() {
            let joints = finger_joints(&fit, finger);
            assert_eq!(joints.len(), 4);
            for (b, w) in joints.windows(2).enumerate() {
                assert!(
                    (w[0].distance(w[1]) - finger.bones[b]).abs() < 1e-5,
                    "{name} finger {k} bone {b} keeps its length"
                );
                // Each bone touches the grip: the leather of its nearest
                // point lies on the grip's surface.
                let gap = (0..=40)
                    .map(|i| outside(&fit, w[0].lerp(w[1], i as f32 / 40.0)) - finger.radius)
                    .fold(f32::MAX, f32::min);
                assert!(
                    gap.abs() <= TOUCH,
                    "{name} finger {k} bone {b}: {gap} off the grip"
                );
            }
            // The finger wraps a third of the way round or more (the bow's
            // wide oval takes the most leather).
            let angle = |p: Vec3| (p.z / fit.grip.z).atan2(p.x / fit.grip.x);
            let mut swept = angle(joints[3]) - angle(joints[0]);
            if swept < 0.0 {
                swept += TAU;
            }
            assert!(
                swept.to_degrees() > 120.0,
                "{name} finger {k} wraps {} degrees",
                swept.to_degrees()
            );
        }
        let thumb = thumb_joints(&fit);
        let gap = thumb
            .windows(2)
            .flat_map(|w| (0..=40).map(move |i| w[0].lerp(w[1], i as f32 / 40.0)))
            .map(|p| outside(&fit, p) - THUMB_RADIUS)
            .fold(f32::MAX, f32::min);
        assert!(gap.abs() <= TOUCH, "{name} thumb: {gap}");
        // No leather inside the grip, on its whole length.
        let (base, _) = glove(&fit, false);
        let deepest = model_points(&base)
            .into_iter()
            .map(|p| outside(&fit, p))
            .fold(f32::MAX, f32::min);
        assert!(
            deepest >= -PRESS,
            "{name}: leather {deepest} inside the grip"
        );
    }
}

#[test]
fn a_bone_turns_in_until_it_rests_on_the_grip() {
    let ac = Vec2::new(0.02, 0.02);
    // Far out, the tangent point lies beyond the bone: its end rests on
    // the oval.
    let far = next_joint(Vec2::new(0.045, 0.0), 0.03, ac, 1.0);
    assert!((oval_norm(far, ac) - 1.0).abs() < 1e-4, "{far}");
    assert!(far.y > 0.0, "it wraps towards +Z");
    // Close in, it passes the tangent point and stays outside.
    let near = next_joint(Vec2::new(0.025, 0.0), 0.03, ac, 1.0);
    assert!(oval_norm(near, ac) > 1.0);
    let back = next_joint(Vec2::new(0.025, 0.0), 0.03, ac, -1.0);
    assert!(back.y < 0.0, "wrapping the other way");
    assert!((back.x - near.x).abs() < 1e-5 && (back.y + near.y).abs() < 1e-5);
    // Too short to reach: it points straight at the grip.
    let short = next_joint(Vec2::new(0.1, 0.0), 0.01, ac, 1.0);
    assert!(short.abs_diff_eq(Vec2::new(0.09, 0.0), 1e-4), "{short}");
}

#[test]
fn the_fist_sits_on_the_grip_through_every_blow_and_draw() {
    // X1 of the swing study: the hand's grip point lies on the weapon's
    // grip within 1 cm at 50 moments of each blow.
    let axis = |equip: Equip| match equip {
        Equip::Sword => (-0.072, 0.065),
        Equip::Blackjack => (-0.065, 0.03),
        Equip::Bow => (-0.07, 0.07),
    };
    let mut views = blow_views();
    views.extend(draws().into_iter().map(|v| (Equip::Bow, v)));
    for (equip, view) in views {
        let pose = held_pose(equip, &view);
        let centre = pose.transform_point(mirror(fist_centre(&fit(equip)), equip == Equip::Bow));
        let (y0, y1) = axis(equip);
        let (a, b) = (
            pose.transform_point(Vec3::Y * y0),
            pose.transform_point(Vec3::Y * y1),
        );
        let along = ((centre - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        let off = centre.distance(a.lerp(b, along));
        assert!(
            off <= 0.01,
            "{equip:?} fist {off} m off its grip in {view:?}"
        );
    }
    // The bow at five draw levels: the nock lies between the creases of
    // the index and the middle finger within 1 cm, and every hooking
    // finger holds the string in its crease. The string is drawn as two
    // straight bars from the nock, so lower down it leaves the ring
    // finger's crease by up to 2 cm at full draw.
    for view in draws() {
        let pose = bow_pose(&view);
        let draw = pose * draw_hand(view.power);
        let halves = [true, false].map(|upper| {
            let bar = string_half(upper, &view);
            let half = bar.rotation * Vec3::Y * bar.scale.y * 0.5;
            (
                pose.transform_point(bar.translation - half),
                pose.transform_point(bar.translation + half),
            )
        });
        let seen = |hook: &Hook| {
            let k = crease(hook) + hook_offset_seen(hook);
            draw.transform_point(Vec3::new(k.x, hook.y, k.y))
        };
        let between = seen(&HOOKS[0]).lerp(seen(&HOOKS[1]), 0.5);
        let nock_seen = pose.transform_point(nock(view.power));
        let off = Vec2::new(between.x - nock_seen.x, between.z - nock_seen.z).length();
        assert!(
            off <= 0.01,
            "the nock {off} m off the draw hand at {}",
            view.power
        );
        for hook in HOOKS.iter().filter(|h| h.on_string) {
            let crease = seen(hook);
            let off = halves
                .iter()
                .map(|(a, b)| {
                    let along =
                        ((crease - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
                    crease.distance(a.lerp(*b, along))
                })
                .fold(f32::MAX, f32::min);
            assert!(
                off <= 0.02,
                "crease {off} m off the string at {}",
                view.power
            );
            assert!(crease.distance(nock_seen) <= 0.04, "near the nock");
        }
    }
}

#[test]
fn the_draw_fingers_hook_the_string_and_leave_the_arrow_free() {
    for hook in &HOOKS {
        let j = hook_joints(hook);
        for (b, w) in j.windows(2).enumerate() {
            assert!((w[0].distance(w[1]) - hook.bones[b]).abs() < 1e-5);
        }
        // The string (the Y axis) never passes through a finger.
        let closest = (0..=60)
            .map(|i| {
                let t = i as f32 / 60.0 * 3.0;
                let k = (t as usize).min(2);
                let p = j[k].lerp(j[k + 1], t - k as f32);
                Vec2::new(p.x, p.z).length()
            })
            .fold(f32::MAX, f32::min);
        let string = super::super::SERVING_RADIUS;
        if hook.on_string {
            assert!(
                (closest - hook.radius - string).abs() < 0.0015,
                "the string lies on the glove: {closest}"
            );
        } else {
            assert!(closest > hook.radius + string, "{closest}");
        }
    }
    // The arrow's shaft passes between the index finger and the middle
    // finger.
    let shaft = 0.0043 + 0.0055;
    assert!(HOOKS[0].y - HOOKS[0].radius > 0.0043);
    assert!(HOOKS[1].y + HOOKS[1].radius < -0.0043 + shaft);
}

#[test]
fn hands_and_arms_keep_off_the_near_plane() {
    // X1: no part of a hand or a sleeve comes nearer to the eye than three
    // times the near plane. What comes within 9 cm keeps to the outer tenth
    // of the picture, so a glove never fills it. (The draw hand rides the
    // string, which stops 16 cm from the eye, so its knuckles come to
    // 11 cm at full draw.)
    let mut views = blow_views();
    for i in 0..=10 {
        views.push((
            Equip::Bow,
            HeldView {
                power: i as f32 / 10.0,
                ..HeldView::default()
            },
        ));
    }
    for equip in [Equip::Sword, Equip::Blackjack] {
        views.push((equip, HeldView::default()));
    }
    for (equip, view) in views {
        let gloves = glove_seen(equip, &view).into_iter().map(|p| ("glove", p));
        let sleeves = arms_seen(equip, &view).into_iter().map(|p| ("sleeve", p));
        for (part, p) in gloves.chain(sleeves) {
            assert!(-p.z >= ARM_NEAR - 1e-4, "{equip:?} {part} {p} in {view:?}");
            if -p.z < 0.09 {
                let edge = screen_point(p).is_none_or(|s| s.x.abs() > 0.8 || s.y.abs() > 0.8);
                assert!(
                    edge,
                    "{equip:?} {part} {p} close and in the picture in {view:?}"
                );
            }
        }
    }
}

#[test]
fn the_crosshair_stays_clear_at_rest_and_while_aiming() {
    let mut views: Vec<(Equip, HeldView)> = Vec::new();
    for i in 0..20 {
        for equip in [Equip::Sword, Equip::Blackjack] {
            views.push((
                equip,
                HeldView {
                    secs: i as f32 * 0.37,
                    ..HeldView::default()
                },
            ));
        }
    }
    for i in 0..=20 {
        views.push((
            Equip::Bow,
            HeldView {
                power: i as f32 / 20.0,
                ..HeldView::default()
            },
        ));
    }
    for (equip, view) in views {
        let gloves = glove_seen(equip, &view).into_iter().map(|p| ("glove", p));
        let sleeves = arms_seen(equip, &view).into_iter().map(|p| ("sleeve", p));
        for (part, p) in gloves.chain(sleeves) {
            if let Some(s) = screen_point(p) {
                let clear = (s.x * ASPECT).abs() > 0.1 || s.y.abs() > 0.12;
                assert!(
                    clear,
                    "{equip:?} {part} covers the crosshair at {s} in {view:?}"
                );
            }
        }
    }
}

#[test]
fn an_arm_bends_at_the_elbow_and_leans_only_when_it_must() {
    let s = shoulder(false);
    assert_eq!(shoulder(true), Vec3::new(-s.x, s.y, s.z));
    assert_eq!(lean_needed(s, s + Vec3::new(0.0, 0.0, -0.3)), 0.0);
    // Straight ahead and too far: lean by the difference.
    let far = s + Vec3::new(0.0, 0.0, -0.64);
    assert!((lean_needed(s, far) - 0.1).abs() < 1e-5);
    // Too far to the side: leaning does not help.
    assert_eq!(lean_needed(s, s + Vec3::new(0.7, 0.0, -0.2)), 0.0);
    let [top, elbow, hand] = arm_bones(false, far, pole(false));
    assert!((top.z - (s.z - 0.1)).abs() < 1e-5, "leaned");
    assert!((top.distance(elbow) - UPPER_ARM).abs() < 1e-4);
    assert!((elbow.distance(hand) - FOREARM).abs() < 1e-4);
    // Within reach, the elbow bends out and down.
    let near = s + Vec3::new(-0.05, 0.05, -0.4);
    let [top, elbow, hand] = arm_bones(false, near, pole(false));
    assert_eq!(top, s);
    assert!((top.distance(elbow) - UPPER_ARM).abs() < 1e-4);
    assert!((elbow.distance(hand) - FOREARM).abs() < 1e-4);
    assert!(elbow.x > s.x && elbow.y < s.y, "{elbow}");
    let [_, left_elbow, _] = arm_bones(true, mirror(near, true), pole(true));
    assert!(
        left_elbow.abs_diff_eq(mirror(elbow, true), 1e-4),
        "{left_elbow}"
    );
    // Beyond every lean the arm stays straight towards the hand.
    let away = s + Vec3::new(0.0, 0.0, -1.2);
    let [top, elbow, _] = arm_bones(false, away, pole(false));
    assert!((top.z - (s.z - LEAN_FORWARD)).abs() < 1e-5);
    assert!((elbow.x - s.x).abs() < 1e-4 && (elbow.y - s.y).abs() < 1e-4);
    // A bar towards the eye is cut a radius before ARM_NEAR; one away
    // from it is not.
    let cut = cut_at_eye(Vec3::new(0.0, 0.0, -0.2), Vec3::new(0.0, 0.0, 0.1), 0.05);
    assert!((cut.z + ARM_NEAR + 0.05).abs() < 1e-6);
    let whole = Vec3::new(0.0, 0.1, -0.5);
    assert_eq!(cut_at_eye(Vec3::new(0.0, 0.0, -0.2), whole, 0.05), whole);
    let away = Vec3::new(0.0, 0.0, -0.01);
    assert_eq!(cut_at_eye(Vec3::ZERO, away, 0.05), away);
    // The draw arm's elbow rises from down and out at the slack string to
    // out and back at full draw.
    assert_eq!(draw_pole(0.0), DRAW_POLE_SLACK);
    assert_eq!(draw_pole(2.0), DRAW_POLE_FULL);
    const { assert!(DRAW_POLE_SLACK.y < 0.0 && DRAW_POLE_FULL.z > 0.5) };
}

#[test]
fn the_low_preset_leaves_out_the_seams_and_the_gloves_stay_cheap() {
    let mut fine_total = 0;
    for (name, (base, fine)) in [
        ("sword", glove(&SWORD_FIT, false)),
        ("blackjack", glove(&BLACKJACK_FIT, false)),
        ("bow", glove(&BOW_FIT, true)),
        ("draw", draw_glove()),
    ] {
        assert!(
            base.uses(Mat::Leather) && base.uses(Mat::LeatherDark),
            "{name}"
        );
        assert!(fine.uses(Mat::Cord), "{name} has stitches");
        assert!(
            !base.uses(Mat::Cord),
            "{name}: stitches only as fine detail"
        );
        assert!(base.triangles() <= 2400, "{name}: {}", base.triangles());
        assert!(fine.triangles() <= 1600, "{name}: {}", fine.triangles());
        fine_total += fine.triangles();
    }
    assert!(fine_total > 0);
    // A mirrored glove still faces outwards: the left glove is the right
    // one mirrored, triangle for triangle.
    let (right, _) = glove(&BOW_FIT, false);
    let (left, _) = glove(&BOW_FIT, true);
    assert_eq!(right.triangles(), left.triangles());
    let (r, l) = (&right.pieces[0].1, &left.pieces[0].1);
    assert_eq!(r.positions[5][0], -l.positions[5][0]);
    assert_eq!(&r.indices[..3], &[l.indices[0], l.indices[2], l.indices[1]]);
}

#[test]
fn a_sleeve_is_cloth_folded_at_its_ends_and_within_its_taper() {
    // Picture review of v0.9.0: no smooth tubes. The cloth stays within the
    // taper (so the near-plane checks hold) and above 87 % of it; its
    // outline is never round, and it folds most near the cuff and the bend.
    let (r0, r1) = FOREARM_RADII;
    let spread = |t: f32| {
        let radii: Vec<f32> = (0..64)
            .map(|k| cloth_radius(r0, r1, t, k as f32 / 64.0 * TAU))
            .collect();
        let base = r0 + (r1 - r0) * t;
        let (lo, hi) = radii
            .iter()
            .fold((f32::MAX, 0.0_f32), |(l, h), r| (l.min(*r), h.max(*r)));
        assert!(hi <= base && lo >= 0.87 * base, "{t}: {lo} {hi} of {base}");
        (hi - lo) / base
    };
    for i in 0..=40 {
        spread(i as f32 / 40.0);
    }
    assert!(spread(0.5) > 0.02, "the middle is not round either");
    let along = |t0: f32| {
        (0..20)
            .map(|i| {
                cloth_radius(r0, r1, t0 + i as f32 * 0.005, 0.3)
                    / (r0 + (r1 - r0) * (t0 + i as f32 * 0.005))
            })
            .fold((f32::MAX, 0.0_f32), |(l, h), r| (l.min(r), h.max(r)))
    };
    let (cuff, middle) = (along(0.0), along(0.45));
    assert!(
        cuff.1 - cuff.0 > 2.0 * (middle.1 - middle.0),
        "{cuff:?} {middle:?}"
    );
    // The mesh: rings of the cloth, closed at both ends, smooth normals.
    let mesh = sleeve(r0, r1, 12);
    assert_eq!(mesh.positions.len(), 25 * 13 + 2);
    assert_eq!(mesh.indices.len(), 3 * (24 * 12 * 2 + 2 * 12));
    assert!(
        mesh.normals
            .iter()
            .all(|n| (Vec3::from_array(*n).length() - 1.0).abs() < 1e-3)
    );
    let ends: Vec<f32> = points(&mesh).iter().map(|p| p.y).collect();
    assert_eq!(ends.iter().copied().fold(f32::MAX, f32::min), -0.5);
    assert_eq!(ends.iter().copied().fold(f32::MIN, f32::max), 0.5);
    // Both caps face outwards: down at the bottom, up at the top.
    let n = mesh.positions.len();
    for (centre, down) in [(n - 2, true), (n - 1, false)] {
        let tri = mesh
            .indices
            .chunks(3)
            .find(|t| t[0] as usize == centre)
            .unwrap();
        let [a, b, c] =
            [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
        let facing = (b - a).cross(c - a).y;
        assert_eq!(facing < 0.0, down, "{centre}");
    }
}

#[test]
fn the_bow_arm_wears_a_bracer_laced_on_the_inner_side() {
    let (r0, r1) = FOREARM_RADII;
    let parts = bracer(FOREARM, r0, r1);
    let round = |p: Vec3| p.z.atan2(p.x);
    // The shell lies on the cloth, never inside it, from the cuff over half
    // the forearm, and leaves the inner side (-Z) open.
    for p in points(&parts.shell) {
        let t = p.y / FOREARM;
        assert!((0.03 - 0.012..=0.5 + 0.012).contains(&t), "{p}");
        let r = Vec2::new(p.x, p.z).length();
        let most = (0..64)
            .map(|k| cloth_radius(r0, r1, t.clamp(0.0, 1.0), k as f32 / 64.0 * TAU))
            .fold(0.0_f32, f32::max);
        assert!(r > most, "{p}: {r} inside {most}");
        let off_inner = (round(p) - INNER).abs();
        assert!(off_inner > LACE_GAP - 0.1, "{p} in the gap");
    }
    // The lace crosses the gap: every lace point lies on the inner side,
    // and each of its crossings passes the middle of the gap.
    let lace = points(&parts.laces);
    assert!(
        lace.iter()
            .all(|p| (round(*p) - INNER).abs() < LACE_GAP + 0.2),
        "lace off the inner side"
    );
    let over_middle = lace
        .iter()
        .filter(|p| (round(**p) - INNER).abs() < 0.02)
        .count();
    assert!(over_middle > 0);
    // Crossed from each hole to the next on the other side, a bar at the
    // bottom and at the top and two ends of the knot: 2 (n - 1) + 4 cords.
    let cord_points = 7 * (4 + 1) + 2 * 4 + 2;
    assert_eq!(lace.len(), (2 * (LACE_PAIRS - 1) + 4) * cord_points);
    // Two flat straps 12 mm wide over the lace, each with an 18 mm buckle on
    // the back of the arm (+Z), in metres.
    let straps = points(&parts.straps);
    for share in STRAP_AT {
        let y = share * FOREARM;
        let on: Vec<f32> = straps
            .iter()
            .map(|p| p.y)
            .filter(|py| (py - y).abs() < 0.02)
            .collect();
        let (lo, hi) = on
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!(
            (hi - lo - 2.0 * STRAP_HALF).abs() < 2e-4,
            "{share}: {}",
            hi - lo
        );
        let lifted = straps
            .iter()
            .filter(|p| (p.y - y).abs() < STRAP_HALF)
            .map(|p| Vec2::new(p.x, p.z).length())
            .fold(f32::MAX, f32::min);
        let laced = lace
            .iter()
            .filter(|p| (p.y - y).abs() < STRAP_HALF)
            .map(|p| Vec2::new(p.x, p.z).length())
            .fold(0.0_f32, f32::max);
        assert!(
            lifted > laced,
            "the strap covers the lace: {lifted} {laced}"
        );
        let buckle: Vec<Vec3> = points(&parts.buckles)
            .into_iter()
            .filter(|p| (p.y - y).abs() < 0.012)
            .collect();
        let (lo, hi) = buckle
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        assert!(
            (hi - lo - 2.0 * BUCKLE_HALF.y).abs() < 1e-4,
            "{share}: {}",
            hi - lo
        );
        assert!(buckle.iter().all(|p| p.z > r0), "on the back of the arm");
    }
}

#[test]
fn the_bracer_rides_the_forearm_unstretched_with_its_lace_inside() {
    // A forearm bar from the cuff at (0.1, -0.2, -0.4) to the elbow 0.3 m
    // further down and back: the bracer starts at the cuff, runs along the
    // bar, turns its back to the back of the hand and keeps scale 1.
    let (cuff, elbow) = (Vec3::new(0.1, -0.2, -0.4), Vec3::new(0.15, -0.45, -0.25));
    let bar = bar_between(cuff, elbow);
    let back = Vec3::new(0.2, 0.3, 0.9);
    let pose = bracer_pose(&bar, back);
    assert_eq!(pose.scale, Vec3::ONE);
    assert!(
        pose.translation.abs_diff_eq(cuff, 1e-5),
        "{}",
        pose.translation
    );
    let along = (elbow - cuff).normalize();
    assert!((pose.rotation * Vec3::Y).abs_diff_eq(along, 1e-5));
    let z = pose.rotation * Vec3::Z;
    assert!(z.dot(along).abs() < 1e-5 && z.dot(back) > 0.0, "{z}");
    // The inner side faces away from the back of the hand.
    let inner = pose.rotation * Vec3::new(INNER.cos(), 0.0, INNER.sin());
    assert!(inner.dot(back) < 0.0);
    // A back of the hand along the arm gives no turn: any square frame.
    let odd = bracer_pose(&bar, along);
    let z = odd.rotation * Vec3::Z;
    assert!(z.dot(along).abs() < 1e-5 && (z.length() - 1.0).abs() < 1e-5);
    // The bow arm's forearm is never shorter than the bracer assumes, so
    // the real sleeve is never thicker under it.
    for i in 0..=10 {
        let view = HeldView {
            power: i as f32 / 10.0,
            ..HeldView::default()
        };
        let fore = arms(Equip::Bow, bow_pose(&view), &view)[0].1[0];
        assert!(fore.scale.y >= FOREARM - 1e-4, "{}", fore.scale.y);
    }
}

#[test]
fn the_glove_is_dark_leather_worn_at_the_knuckles_with_light_seams() {
    for (fit, left) in [(SWORD_FIT, false), (BLACKJACK_FIT, false), (BOW_FIT, true)] {
        let (base, fine) = glove(&fit, left);
        let tris = |m: &Model, mat: Mat| {
            m.pieces
                .iter()
                .filter(|(p, _)| *p == mat)
                .map(|(_, d)| d.indices.len() / 3)
                .sum::<usize>()
        };
        // Mostly dark; the lighter, worn leather only on the knuckles and
        // the ball of the thumb.
        assert!(tris(&base, Mat::LeatherDark) > 2 * tris(&base, Mat::Leather));
        let worn = merged(&worn_knuckles(&fit));
        let joints: Vec<Vec3> = FINGERS
            .iter()
            .flat_map(|f| finger_joints(&fit, f)[..2].to_vec())
            .collect();
        let root = thumb_root(fit.grip);
        let ball = Vec3::new(root.x - 0.008, fit.index_y + 0.004, fit.grip.z + 0.008);
        for p in points(&worn) {
            let near_joint = joints.iter().any(|j| j.distance(p) < 0.02);
            let near_ball = ball.distance(p) < 0.0205;
            assert!(near_joint || near_ball, "{p}");
        }
        // The seams are of the lighter leather, so they catch a little light.
        assert!(fine.uses(Mat::Leather) && !fine.uses(Mat::LeatherDark));
    }
    let (draw, _) = draw_glove();
    assert!(draw.uses(Mat::Leather) && draw.uses(Mat::LeatherDark));
}

#[test]
fn fingers_taper_swell_at_the_joints_and_close_onto_the_palm() {
    let joints = finger_joints(&SWORD_FIT, &FINGERS[1]);
    let r = FINGERS[1].radius;
    let tube = finger_tube(&joints, r, FINGER_SIDES);
    // Each point's distance from the centre line, and how far along the
    // line it lies.
    let mut starts = vec![0.0];
    for w in joints.windows(2) {
        starts.push(starts[starts.len() - 1] + w[0].distance(w[1]));
    }
    let along_and_out = |p: Vec3| {
        joints
            .windows(2)
            .zip(&starts)
            .map(|(w, s)| {
                let d = w[1] - w[0];
                let u = ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                (s + u * d.length(), p.distance(w[0] + d * u))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    };
    let measured: Vec<(f32, f32)> = points(&tube).into_iter().map(along_and_out).collect();
    let radius_at = |s: f32| {
        measured
            .iter()
            .filter(|(a, _)| (a - s).abs() < 0.0012)
            .map(|(_, d)| *d)
            .fold(0.0_f32, f32::max)
    };
    // Rings lie at quarters of each bone.
    let (root, knuckle) = (radius_at(0.0), radius_at(starts[1]));
    let before = radius_at(starts[1] - 0.25 * FINGERS[1].bones[0]);
    let last = radius_at(starts[2] + 0.25 * FINGERS[1].bones[2]);
    assert!(knuckle > before * 1.02, "{knuckle} {before}");
    assert!(last < root * 0.85, "{last} {root}");
    assert_eq!(FINGER_SIDES, 10);
    // No two fingers curl alike: their knuckles sit at four distances
    // from the wrist.
    let backs: std::collections::BTreeSet<i32> = FINGERS
        .iter()
        .map(|f| (f.set_back * 1e5).round() as i32)
        .collect();
    assert_eq!(backs.len(), 4);
    // Webbing fills the gap between each pair of neighbouring roots.
    let roots: Vec<(Vec3, f32)> = FINGERS
        .iter()
        .map(|f| (finger_joints(&SWORD_FIT, f)[0], f.radius))
        .collect();
    let webs = webbing(&roots);
    assert_eq!(webs.len(), 3);
    for (w, pair) in webs.iter().zip(roots.windows(2)) {
        let mid = pair[0].0.lerp(pair[1].0, 0.5);
        let ps = points(w);
        let (lo, hi) = ps
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        assert!(lo <= pair[1].0.y && hi >= pair[0].0.y, "{lo} {hi}");
        let centre = ps.iter().copied().sum::<Vec3>() / ps.len() as f32;
        assert!(centre.distance(mid) < 0.006, "{centre} {mid}");
    }
    let hooks: Vec<MeshData> = HOOKS.iter().map(hook_knuckle).collect();
    for (cap, hook) in hooks.iter().zip(&HOOKS) {
        let j = hook_joints(hook);
        let c = points(cap).iter().copied().sum::<Vec3>() / cap.positions.len() as f32;
        assert!(c.distance(j[1]) < hook.radius, "{c}");
    }
}

#[test]
fn at_full_draw_only_a_corner_of_the_draw_glove_shows() {
    // Picture review of v0.9.0: at full draw the draw hand keeps out of the
    // picture but for its hooked fingers and part of the glove at the lower
    // left edge, so the target stays free; the arrow on the shelf shows.
    let view = HeldView {
        power: 1.0,
        ..HeldView::default()
    };
    let draw = bow_pose(&view) * draw_hand(1.0);
    let (base, fine) = draw_glove();
    let all: Vec<Vec3> = model_points(&base)
        .into_iter()
        .chain(model_points(&fine))
        .map(|p| draw.transform_point(p))
        .collect();
    let shown: Vec<Vec2> = all
        .iter()
        .filter_map(|p| screen_point(*p))
        .filter(|s| s.x.abs() <= 1.0 && s.y.abs() <= 1.0)
        .collect();
    let share = shown.len() as f32 / all.len() as f32;
    let top = shown.iter().map(|s| s.y).fold(-1.0_f32, f32::max);
    let right = shown.iter().map(|s| s.x).fold(-1.0_f32, f32::max);
    // At the old full draw a quarter of the glove showed, up to y -0.56.
    assert!(share < 0.15, "{share} of the draw glove shows");
    assert!(top < -0.75 && right < -0.55, "up to ({right}, {top})");
}
