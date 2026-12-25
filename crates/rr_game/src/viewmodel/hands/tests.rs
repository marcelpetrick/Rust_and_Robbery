// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the gloved hands and the sleeved arms.

use super::*;
use crate::viewmodel::blow::{Blow, Stroke};
use crate::viewmodel::pose::tests::screen_point;
use crate::viewmodel::pose::{bow_pose, held_pose};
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
        let string = super::super::STRING_RADIUS;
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
