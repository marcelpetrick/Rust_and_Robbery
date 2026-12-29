// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the gloved hands and the sleeved arms.

use super::*;
use crate::viewmodel::block::BlockView;
use crate::viewmodel::blow::{Blow, Stroke};
use crate::viewmodel::glove::{gloves, held_glove};
use crate::viewmodel::pose::tests::screen_point;
use crate::viewmodel::pose::{bar_between, bow_pose, held_pose};
use crate::viewmodel::string_half;

/// Width over height of the picture the checks assume.
const ASPECT: f32 = 16.0 / 9.0;
/// A finger touches its grip when its leather comes this close: 1.5 mm.
const TOUCH: f32 = 0.0015;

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

/// Every corner of a glove's meshes: fine and plain leather and stitches.
fn hand_points(hand: &crate::viewmodel::glove::Hand) -> Vec<Vec3> {
    [&hand.fine.data, &hand.plain.data, &hand.stitches]
        .into_iter()
        .flat_map(points)
        .collect()
}

/// Every glove vertex of a weapon in viewmodel camera space.
fn glove_seen(equip: Equip, view: &HeldView) -> Vec<Vec3> {
    let pose = held_pose(equip, view);
    let mut seen: Vec<Vec3> = hand_points(held_glove(equip))
        .into_iter()
        .map(|p| pose.transform_point(p))
        .collect();
    if equip == Equip::Bow {
        let draw = pose * draw_hand(view.power);
        seen.extend(
            hand_points(&gloves().draw)
                .into_iter()
                .map(|p| draw.transform_point(p)),
        );
    }
    seen
}

/// The sword raised into the block and lowered again, shaken by a caught
/// blow and trembling with age.
fn block_views() -> Vec<(Equip, HeldView)> {
    (0..=20)
        .map(|i| {
            let block = BlockView {
                raised: i as f32 / 20.0,
                age: if i % 2 == 0 { 9.0 } else { 0.0 },
                since_caught: (i % 3 == 0).then_some(0.014),
            };
            (
                Equip::Sword,
                HeldView {
                    block,
                    secs: i as f32 * 0.37,
                    ..HeldView::default()
                },
            )
        })
        .collect()
}

/// The block views and the cuts started straight out of a block.
fn block_and_cut_views() -> Vec<(Equip, HeldView)> {
    let mut views = block_views();
    views.extend(
        crate::viewmodel::block::tests::cuts_out_of_a_block()
            .into_iter()
            .map(|v| (Equip::Sword, v)),
    );
    views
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
    views.extend(block_and_cut_views());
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
    views.extend(block_and_cut_views());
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
fn the_sword_arm_reaches_the_raised_block_and_every_cut_out_of_it() {
    let s = shoulder(false);
    let lean = |equip: Equip, view: &HeldView| {
        lean_needed(
            s,
            held_pose(equip, view).transform_point(weapon_cuff_mouth(equip)),
        )
    };
    for (equip, view) in block_and_cut_views() {
        let need = lean(equip, &view);
        assert!(need <= LEAN_FORWARD, "leans {need} in {view:?}");
    }
    // The block itself keeps at least 5 cm of the lean in hand; only a
    // lunge stretches the arm towards the limit.
    let most = block_views()
        .iter()
        .map(|(equip, view)| lean(*equip, view))
        .fold(0.0_f32, f32::max);
    assert!(
        most <= LEAN_FORWARD - 0.05,
        "the block needs a lean of {most}"
    );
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
fn no_two_fingers_curl_alike() {
    // Their knuckles sit at four distances from the wrist.
    let backs: std::collections::BTreeSet<i32> = FINGERS
        .iter()
        .map(|f| (f.set_back * 1e5).round() as i32)
        .collect();
    assert_eq!(backs.len(), 4);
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
    let all: Vec<Vec3> = hand_points(&gloves().draw)
        .into_iter()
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
