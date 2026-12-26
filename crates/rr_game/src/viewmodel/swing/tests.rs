// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the blow poses, the camera kick and the sword's trail.

use super::*;
use crate::viewmodel::blow::SLASH_WIND_UP;
use crate::viewmodel::pose::tests::{CLEARANCE, in_view, screen_point};
use crate::viewmodel::shapes::SAP_END;
use crate::viewmodel::{hands, step};
use rr_core::inventory::Equip;

const STROKES: [Stroke; 3] = [
    Stroke::Slash { from_right: true },
    Stroke::Slash { from_right: false },
    Stroke::Thrust { from_right: true },
];
const LEFT_THRUST: Stroke = Stroke::Thrust { from_right: false };

fn key_at(stroke: Stroke, t: f32) -> Key {
    match stroke {
        Stroke::Cosh => blackjack_key(t),
        _ => sword_key(stroke, t),
    }
}

fn all_strokes() -> Vec<Stroke> {
    let mut all = STROKES.to_vec();
    all.extend([LEFT_THRUST, Stroke::Cosh]);
    all
}

/// The far end of the weapon: the sword's point or the sap's end.
fn far_end(stroke: Stroke) -> Vec3 {
    match stroke {
        Stroke::Cosh => Vec3::Y * SAP_END,
        _ => Vec3::Y * SWORD_POINT,
    }
}

fn depth(stroke: Stroke, t: f32) -> f32 {
    -key_at(stroke, t)
        .transform()
        .transform_point(far_end(stroke))
        .z
}

fn same_key(a: Key, b: Key) -> bool {
    a.pos.abs_diff_eq(b.pos, 1e-5)
        && (a.yaw - b.yaw).abs() < 1e-5
        && (a.pitch - b.pitch).abs() < 1e-5
        && (a.tilt - b.tilt).abs() < 1e-5
        && (a.roll - b.roll).abs() < 1e-5
}

#[test]
fn the_rest_keys_are_the_rest_poses() {
    let sword = SWORD_KEY.transform();
    assert_eq!(sword.translation, SWORD_REST);
    assert_eq!(SWORD_REST, Vec3::new(0.4, -0.26, -0.5));
    // Low on the right, the point leaning far forward and a little to the
    // right (X2 of the swing study).
    assert!(sword.rotation.abs_diff_eq(
        Quat::from_rotation_y(-0.2) * Quat::from_rotation_x(-1.25),
        1e-6
    ));
    let sap = BLACKJACK_KEY.transform();
    assert_eq!(sap.translation, BLACKJACK_REST);
    assert!(sap.rotation.abs_diff_eq(
        Quat::from_rotation_x(-0.85) * Quat::from_rotation_z(0.3),
        1e-6
    ));
    assert_eq!(sword_pose(None), sword);
    assert_eq!(blackjack_pose(None), sap);
    let blow = Blow::at(Stroke::Cosh, 0.2);
    assert_eq!(blackjack_pose(Some(&blow)), blackjack_key(0.2).transform());
    let cut = Blow::at(Stroke::Slash { from_right: true }, 0.2);
    assert_eq!(
        sword_pose(Some(&cut)),
        sword_key(cut.stroke, 0.2).transform()
    );
    // The sword has no cosh; asked for one it stays at rest.
    assert_eq!(sword_key(Stroke::Cosh, 0.2), SWORD_KEY);
}

#[test]
fn every_blow_starts_and_ends_at_rest() {
    for stroke in all_strokes() {
        let rest = key_at(stroke, -1.0);
        let expected = if stroke == Stroke::Cosh {
            BLACKJACK_KEY
        } else {
            SWORD_KEY
        };
        assert!(same_key(key_at(stroke, 0.0), expected), "{stroke:?} start");
        assert!(same_key(rest, expected), "{stroke:?} before");
        assert!(
            same_key(key_at(stroke, stroke.length()), expected),
            "{stroke:?} end"
        );
        assert!(
            same_key(key_at(stroke, stroke.length() + 1.0), expected),
            "{stroke:?} after"
        );
    }
}

#[test]
fn blows_are_continuous_without_jumps() {
    let step = 0.0005;
    for stroke in all_strokes() {
        let mut before = key_at(stroke, 0.0).transform();
        let mut t = step;
        while t <= stroke.length() + step {
            let now = key_at(stroke, t).transform();
            let moved = now.translation.distance(before.translation);
            let turned = now.rotation.angle_between(before.rotation);
            assert!(moved < 0.006, "{stroke:?} jumps {moved} m at {t}");
            assert!(turned < 0.04, "{stroke:?} jumps {turned} rad at {t}");
            before = now;
            t += step;
        }
    }
}

#[test]
fn the_far_end_reaches_furthest_at_the_contact() {
    for stroke in all_strokes() {
        let at_contact = depth(stroke, stroke.contact());
        let deepest = (0..=600)
            .map(|i| depth(stroke, stroke.length() * i as f32 / 600.0))
            .fold(f32::MIN, f32::max);
        assert!(
            at_contact >= deepest - 0.01,
            "{stroke:?}: {at_contact} at contact, {deepest} deepest"
        );
        assert!(
            at_contact > depth(stroke, 0.0) + 0.1,
            "{stroke:?} reaches out"
        );
    }
    // A cut meets its target in the middle of the picture.
    for stroke in STROKES {
        let tip = key_at(stroke, stroke.contact())
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT);
        let s = screen_point(tip).unwrap();
        assert!(s.x.abs() < 0.2, "{stroke:?} at {s}");
        assert!(s.y.abs() < 0.3, "{stroke:?} at {s}");
    }
}

#[test]
fn cuts_come_from_alternate_sides_with_the_wrist_rolled() {
    let tip = |stroke, t| {
        let p = key_at(stroke, t)
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT);
        screen_point(p).unwrap().x
    };
    let right = Stroke::Slash { from_right: true };
    let left = Stroke::Slash { from_right: false };
    assert!(tip(right, SLASH_WIND_UP) > 0.4, "wound up on the right");
    assert!(tip(left, SLASH_WIND_UP) < -0.4, "wound up on the left");
    let follow = SLASH_WIND_UP + SLASH_ARC;
    assert!(tip(right, follow) < -0.4, "follows through to the left");
    assert!(tip(left, follow) > 0.4, "follows through to the right");
    assert!(key_at(right, SLASH_WIND_UP).roll > 0.4);
    assert!(key_at(right, follow).roll < -0.4);
}

#[test]
fn cuts_run_diagonally_and_each_retraces_the_last() {
    // X4 of the swing study: the cut from the right runs from high right
    // to low left, the cut from the left back from low left to high right
    // along the same path, and each path is at least half as tall as it is
    // wide.
    let path = |stroke: Stroke| -> Vec<Vec2> {
        (0..=60)
            .map(|i| {
                let t = SLASH_WIND_UP + SLASH_ARC * i as f32 / 60.0;
                let p = key_at(stroke, t)
                    .transform()
                    .transform_point(Vec3::Y * SWORD_POINT);
                screen_point(p).unwrap()
            })
            .collect()
    };
    let right = path(Stroke::Slash { from_right: true });
    let left = path(Stroke::Slash { from_right: false });
    for (name, cut) in [("from the right", &right), ("from the left", &left)] {
        let (lo, hi) = cut.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), s| {
            (lo.min(*s), hi.max(*s))
        });
        let extent = hi - lo;
        assert!(extent.y >= 0.5 * extent.x, "{name}: {extent}");
    }
    let (start, end) = (right[0], right[60]);
    assert!(start.x > 0.3 && start.y > 0.3, "starts high right: {start}");
    assert!(end.x < -0.3 && end.y < -0.3, "ends low left: {end}");
    for (a, b) in right.iter().zip(left.iter().rev()) {
        assert!(a.abs_diff_eq(*b, 1e-3), "{a} against {b}");
    }
}

#[test]
fn a_thrust_pulls_back_before_the_lunge() {
    // X6 of the swing study: a short pull back of at most 8 cm from the
    // end of either wind-up, then a lunge far out.
    for stroke in [Stroke::Thrust { from_right: true }, LEFT_THRUST] {
        let hand = |t| key_at(stroke, t).pos.z;
        let pulled = hand(stroke.fast_start()) - hand(SLASH_WIND_UP);
        assert!(
            (0.02..=0.08).contains(&pulled),
            "{stroke:?} pulls back {pulled} m"
        );
        assert!(hand(stroke.contact()) < SWORD_REST.z - 0.1, "lunged out");
        assert!(same_key(key_at(stroke, stroke.fast_start()), THRUST_READY));
        assert!(same_key(key_at(stroke, stroke.contact()), THRUST_OUT));
    }
}

#[test]
fn a_thrust_drives_the_point_to_the_middle() {
    // X6 of the swing study: at contact the point lies within 10 % of the
    // middle of the picture and at least 35 cm further forward than at
    // rest. The view's step forward (the camera nudge of X6) counts
    // towards the 35 cm; the pose alone gives less.
    let rest_point = SWORD_KEY.transform().transform_point(Vec3::Y * SWORD_POINT);
    for stroke in [Stroke::Thrust { from_right: true }, LEFT_THRUST] {
        let point = key_at(stroke, stroke.contact())
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT);
        let s = screen_point(point).unwrap();
        assert!(s.abs().max_element() <= 0.1, "{stroke:?} ends at {s}");
        let by_pose = rest_point.z - point.z;
        let forward = by_pose + step::step_length(stroke);
        eprintln!(
            "{stroke:?}: the point goes {by_pose:.3} m forward by the pose, {forward:.3} m with the step"
        );
        assert!(forward >= 0.35, "{stroke:?} drives {forward} m forward");
        assert!(by_pose > 0.2, "{stroke:?}: the pose alone {by_pose} m");
    }
}

#[test]
fn every_blow_stays_within_the_arms_reach() {
    // The poses stretch the arm (study S3) but never past it: at 200
    // moments of every blow the hand is within the upper arm and the
    // forearm of a shoulder that leans at most LEAN_FORWARD.
    let reach = hands::UPPER_ARM + hands::FOREARM;
    for stroke in all_strokes() {
        let equip = if stroke == Stroke::Cosh {
            Equip::Blackjack
        } else {
            Equip::Sword
        };
        let at_contact = key_at(stroke, stroke.contact())
            .transform()
            .transform_point(hands::weapon_cuff_mouth(equip));
        let lean = hands::lean_needed(hands::shoulder(false), at_contact);
        let mut most = lean;
        for i in 0..=200 {
            let t = stroke.length() * i as f32 / 200.0;
            let hand = key_at(stroke, t)
                .transform()
                .transform_point(hands::weapon_cuff_mouth(equip));
            let rest = hands::shoulder(false);
            let lean = hands::lean_needed(rest, hand);
            let top = rest - Vec3::Z * lean;
            assert!(
                lean <= hands::LEAN_FORWARD,
                "{stroke:?} at {t} leans {lean}"
            );
            assert!(top.distance(hand) <= reach + 1e-4, "{stroke:?} at {t}");
            most = most.max(lean);
        }
        eprintln!(
            "{stroke:?}: the shoulder leans {:.3} m at contact, {most:.3} m at most",
            hands::lean_needed(hands::shoulder(false), at_contact)
        );
    }
}

#[test]
fn the_blackjack_lands_low_in_the_middle_third() {
    // X5 of the swing study: at contact the head of the blackjack lies in
    // the middle third of the picture across and in its lower half.
    let hit = blackjack_key(Stroke::Cosh.contact()).transform();
    for along in [SAP_END, SAP_END - 0.04] {
        let s = screen_point(hit.transform_point(Vec3::Y * along)).unwrap();
        assert!(s.x.abs() <= 1.0 / 3.0, "{s}");
        assert!((-1.0..0.0).contains(&s.y), "{s}");
    }
}

#[test]
fn the_cosh_rises_strikes_and_bounces() {
    let end_y = |t| {
        blackjack_key(t)
            .transform()
            .transform_point(Vec3::Y * SAP_END)
            .y
    };
    let rest = end_y(0.0);
    let up = end_y(COSH_RAISE);
    let hit = end_y(Stroke::Cosh.contact());
    let bounce = end_y(Stroke::Cosh.contact() + COSH_BOUNCE);
    assert!(up > rest + 0.2, "raised: {up} vs {rest}");
    assert!(hit < rest, "struck down: {hit}");
    assert!(bounce > hit + 0.01, "bounced: {bounce} vs {hit}");
    assert!(same_key(blackjack_key(COSH_RAISE), COSH_UP));
    assert!(same_key(blackjack_key(Stroke::Cosh.contact()), COSH_HIT));
}

#[test]
fn the_camera_nods_at_contact_and_settles() {
    for stroke in all_strokes() {
        assert_eq!(kick(stroke, stroke.contact() - 0.01), Vec2::ZERO);
        let k = kick(stroke, stroke.contact());
        assert!((k.x + KICK).abs() < 1e-6, "{stroke:?} nods down");
        let later = kick(stroke, stroke.contact() + KICK_FADE);
        assert!((later.x - k.x / std::f32::consts::E).abs() < 1e-6);
        // What is left when the blow ends is too small to see: the thrust,
        // whose recovery is the shortest after its contact, keeps 2.6 % of
        // the nod, 0.02° or a quarter of a pixel on a picture 1080 high.
        let left = kick(stroke, stroke.length()).length();
        assert!(left < KICK * 0.03, "{stroke:?} {left}");
    }
    assert!(kick(Stroke::Slash { from_right: true }, 0.2).y > 0.0);
    assert!(kick(Stroke::Slash { from_right: false }, 0.2).y < 0.0);
    assert_eq!(kick(Stroke::Cosh, 0.3).y, 0.0);
}

#[test]
fn the_trail_follows_the_point_through_the_fast_part_only() {
    // X3 of the swing study: no trail at rest, in the wind-up, after the
    // fast part or for the blackjack.
    for stroke in all_strokes() {
        let (start, end) = (
            stroke.fast_start(),
            stroke.fast_start() + stroke.fast_length(),
        );
        for i in 0..=200 {
            let t = stroke.length() * 1.2 * i as f32 / 200.0 - 0.05;
            if stroke == Stroke::Cosh || t <= start || t > end {
                assert_eq!(trail(stroke, t), vec![], "{stroke:?} at {t}");
            }
        }
    }
    let stroke = Stroke::Slash { from_right: true };
    let end = stroke.fast_start() + stroke.fast_length();
    assert_eq!(trail(stroke, end + 0.001), vec![], "it does not linger");
    // The cut leaves its wind-up at half its mean speed, so the point keeps
    // with the blade of the rules (review 3, #3) and is fast from the
    // start. The trail still waits until two of its samples lie inside the
    // cut, a sample step in.
    let start = stroke.fast_start();
    for side in [stroke, Stroke::Slash { from_right: false }] {
        let speed = tip_speed(side, start + 0.004);
        assert!(speed >= TRAIL_SPEED, "{side:?}: {speed}");
        assert_eq!(trail(side, start + 0.004), vec![], "{side:?}: one sample");
        assert_eq!(trail(side, start + TRAIL_STEP + 0.004).len(), 2, "{side:?}");
    }
    // At the start of the lunge the point of a thrust only creeps.
    let creep = 0.219;
    assert!(creep - TRAIL_STEP > LEFT_THRUST.fast_start());
    let speed = tip_speed(LEFT_THRUST, creep);
    assert!(speed < TRAIL_SPEED, "{speed}");
    assert_eq!(
        trail(LEFT_THRUST, creep),
        vec![],
        "too slow early in the lunge"
    );
    assert!(tip_speed(stroke, stroke.contact()) > 2.0 * TRAIL_SPEED);
    let thrust = LEFT_THRUST.contact();
    assert!(tip_speed(LEFT_THRUST, thrust) > TRAIL_SPEED);
    assert_ne!(trail(LEFT_THRUST, thrust), vec![], "the end of the lunge");
    // The speed is how fast the point came to where it is.
    let pose = |t| {
        sword_key(stroke, t)
            .transform()
            .transform_point(Vec3::Y * SWORD_POINT)
    };
    let t = stroke.contact();
    let expected = pose(t).distance(pose(t - SPEED_STEP)) / SPEED_STEP;
    assert!((tip_speed(stroke, t) - expected).abs() < 1e-4);
}

#[test]
fn the_trail_is_a_short_thin_streak_that_fades_to_nothing() {
    for stroke in STROKES {
        let now = trail(stroke, stroke.contact());
        assert_eq!(now.len(), TRAIL_SAMPLES, "{stroke:?}");
        let pose = sword_key(stroke, stroke.contact()).transform();
        let tip = pose.transform_point(Vec3::Y * SWORD_POINT);
        assert!(now[0].tip.abs_diff_eq(tip, 1e-5));
        assert!(
            now[0]
                .root
                .abs_diff_eq(pose.transform_point(Vec3::Y * TRAIL_ROOT), 1e-5)
        );
        // Low peak, falling faster than a straight line, and nothing at
        // the oldest edge.
        assert!((now[0].alpha - TRAIL_ALPHA).abs() < 1e-6);
        let last = now.len() - 1;
        assert_eq!(now[last].alpha, 0.0);
        for (k, pair) in now.windows(2).enumerate() {
            assert!(pair[1].alpha < pair[0].alpha, "older is fainter");
            let straight = TRAIL_ALPHA * (1.0 - (k + 1) as f32 / last as f32);
            assert!(pair[1].alpha <= straight, "{} > {straight}", pair[1].alpha);
            assert!(pair[0].tip.distance(pair[1].tip) > 0.005, "spread out");
        }
        // Thin: the tail a quarter of the width at the blade at most (the
        // outer third of the blade and the low peak are checked where the
        // constants are set).
        let width = |e: &TrailEdge| e.tip.distance(e.root);
        assert!(width(&now[last]) <= width(&now[0]) * 0.25 + 1e-5);
        // Short: the streak spans less than a sixth of the picture width.
        let a = screen_point(now[0].tip).unwrap();
        let b = screen_point(now[last].tip).unwrap();
        assert!((a.x - b.x).abs() < 1.0 / 3.0, "{stroke:?} {a} {b}");
        for edge in &now {
            assert!(in_view(edge.tip) && in_view(edge.root));
            assert!(-edge.tip.z > CLEARANCE && -edge.root.z > CLEARANCE);
        }
    }
    // Early in the arc only a few edges exist; the oldest still fades to
    // nothing.
    let stroke = Stroke::Slash { from_right: false };
    let early = (1..60)
        .map(|i| stroke.fast_start() + i as f32 * 0.001)
        .map(|t| trail(stroke, t))
        .find(|edges| !edges.is_empty())
        .unwrap();
    assert!((2..TRAIL_SAMPLES).contains(&early.len()), "{}", early.len());
    assert!((early[0].alpha - TRAIL_ALPHA).abs() < 1e-6);
    assert_eq!(early[early.len() - 1].alpha, 0.0);
}

#[test]
fn every_trail_edge_stays_in_the_picture_and_off_the_near_plane() {
    for stroke in all_strokes() {
        for i in 0..=120 {
            let t = stroke.length() * i as f32 / 120.0;
            for edge in trail(stroke, t) {
                assert!(in_view(edge.tip) && in_view(edge.root), "{stroke:?} {t}");
                assert!(-edge.tip.z > CLEARANCE && -edge.root.z > CLEARANCE);
                assert!((0.0..=TRAIL_ALPHA).contains(&edge.alpha));
            }
        }
    }
}

#[test]
fn the_idle_sway_is_small_and_slow() {
    assert_eq!(idle_sway(0.0), Vec3::ZERO);
    for i in 0..100 {
        let s = idle_sway(i as f32 * 0.37);
        assert!(s.length() <= IDLE_SWAY * 1.3, "{s}");
        assert_eq!(s.z, 0.0);
    }
    assert!(idle_sway(1.0).distance(idle_sway(1.016)) < 0.0002);
}

#[test]
fn keys_are_built_the_same_at_run_time() {
    let at = std::hint::black_box(Vec3::new(0.1, -0.2, -0.5));
    let key =
        Key::new(at, std::hint::black_box(-0.6), 0.35).turned(std::hint::black_box(0.15), 0.5);
    assert_eq!(
        key,
        Key {
            pos: at,
            yaw: 0.15,
            pitch: -0.6,
            tilt: 0.35,
            roll: 0.5,
        }
    );
}

#[test]
fn reach_and_tip_agree_within_5_cm() {
    // On level ground the far end of the weapon at contact, plus the step
    // of the view, shows the reach of the rules (combat design 4.2; S3).
    // The reach is the one of `rr_core::arc`.
    use rr_core::arc::Strike;
    use step::{
        EASE_PEAK, MOST_STEP, longest_step, reach, seen_reach, step_length, step_times, tip,
        tip_reach,
    };
    for stroke in all_strokes() {
        let seen = seen_reach(stroke);
        let (start, contact, end) = step_times(stroke);
        let peak = EASE_PEAK * step_length(stroke) / (contact - start).min(end - contact);
        let screen = screen_point(tip(stroke)).unwrap();
        eprintln!(
            "{stroke:?}: reach {} m, far end {:.4} m, step {:.4} m, seen {:.4} m, gap {:.4} m, \
             step peak {peak:.2} m/s, far end on screen ({:.3}, {:.3})",
            reach(stroke),
            tip_reach(stroke),
            step_length(stroke),
            seen,
            reach(stroke) - seen,
            screen.x,
            screen.y
        );
        assert!(
            (seen - reach(stroke)).abs() <= 0.05,
            "{stroke:?} shows {seen} m of {} m",
            reach(stroke)
        );
        assert!(step_length(stroke) <= MOST_STEP);
    }
    // Each blow takes the reach of its kind in the rules.
    for (stroke, strike) in [
        (
            Stroke::Slash { from_right: true },
            Strike::Slash { from_right: true },
        ),
        (
            Stroke::Slash { from_right: false },
            Strike::Slash { from_right: false },
        ),
        (Stroke::Thrust { from_right: true }, Strike::Thrust),
        (LEFT_THRUST, Strike::Thrust),
        (Stroke::Cosh, Strike::Cosh),
    ] {
        assert_eq!(step::strike(stroke), strike);
        assert_eq!(reach(stroke).to_bits(), strike.reach().to_bits());
    }
    // Cuts and thrusts close the gap; only the cosh keeps a small one,
    // where comfort caps its step (Q70).
    for stroke in [
        Stroke::Slash { from_right: true },
        Stroke::Thrust { from_right: false },
    ] {
        assert!(
            (seen_reach(stroke) - reach(stroke)).abs() < 1e-4,
            "{stroke:?}"
        );
    }
    assert!((step_length(Stroke::Cosh) - longest_step(Stroke::Cosh)).abs() < 1e-6);
}

#[test]
fn the_drawn_cut_sweeps_the_arc_of_the_rule() {
    // Review 3, #3: the point shows where the rule's blade stands. The
    // blade sweeps the arc evenly in the phase of the fast part, from one
    // edge (phase 0) to the other (phase 1), and a body whose centre lies
    // in the arc is hit as the blade passes its bearing. At that moment
    // the drawn point lies within 0.12 half pictures of the body across
    // the picture. A body that only reaches over an edge (Q72) is hit
    // while the blade stands at that edge, so the point then stands at
    // the edge too, short of the body's centre.
    let world_half = (crate::bootstrap::WORLD_FOV_DEGREES.to_radians() * 0.5).tan() * 16.0 / 9.0;
    let across = |bearing: f32| bearing.tan() / world_half;
    for stroke in [
        Stroke::Slash { from_right: true },
        Stroke::Slash { from_right: false },
    ] {
        let side = if stroke == (Stroke::Slash { from_right: true }) {
            1.0
        } else {
            -1.0
        };
        let half = step::strike(stroke).half_arc().to_radians();
        let mut worst = 0.0_f32;
        let mut ends = Vec::new();
        for i in 0..=200 {
            let phase = i as f32 / 200.0;
            let t = stroke.fast_start() + phase * stroke.fast_length();
            let point = key_at(stroke, t)
                .transform()
                .transform_point(Vec3::Y * SWORD_POINT);
            let shown = screen_point(point).unwrap().x;
            let met = across(side * half * (1.0 - 2.0 * phase));
            let gap = (shown - met).abs();
            if i % 200 == 0 {
                ends.push(screen_point(point).unwrap());
            }
            assert!(
                gap <= 0.12,
                "{stroke:?} at phase {phase}: point at {shown}, body at {met}"
            );
            worst = worst.max(gap);
        }
        // The edges show at about 0.92 of the half picture.
        assert!((across(half) - 0.92).abs() < 0.01, "{}", across(half));
        eprintln!(
            "{stroke:?}: the point stays within {worst:.3} of the blade, from {:.3} to {:.3}",
            ends[0], ends[1]
        );
    }
}
