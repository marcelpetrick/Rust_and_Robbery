// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the blow poses, the camera kick and the sword's trail.

use super::*;
use crate::viewmodel::blow::SLASH_WIND_UP;
use crate::viewmodel::pose::tests::{in_view, screen_point};
use crate::viewmodel::shapes::SAP_END;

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
fn the_rest_keys_are_the_old_rest_poses() {
    let sword = SWORD_KEY.transform();
    assert_eq!(sword.translation, SWORD_REST);
    assert!(sword.rotation.abs_diff_eq(
        Quat::from_rotation_x(-0.6) * Quat::from_rotation_z(0.35),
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
fn a_thrust_pulls_back_before_the_lunge() {
    let stroke = Stroke::Thrust { from_right: true };
    let hand = |t| key_at(stroke, t).pos.z;
    assert!(
        hand(stroke.fast_start()) > SWORD_REST.z + 0.1,
        "pulled back"
    );
    assert!(hand(stroke.contact()) < SWORD_REST.z - 0.1, "lunged out");
    assert!(same_key(key_at(stroke, stroke.fast_start()), THRUST_READY));
    assert!(same_key(key_at(stroke, stroke.contact()), THRUST_OUT));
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
        assert!(kick(stroke, stroke.length()).length() < KICK * 0.02);
    }
    assert!(kick(Stroke::Slash { from_right: true }, 0.2).y > 0.0);
    assert!(kick(Stroke::Slash { from_right: false }, 0.2).y < 0.0);
    assert_eq!(kick(Stroke::Cosh, 0.3).y, 0.0);
}

#[test]
fn the_trail_follows_the_point_through_the_fast_part_only() {
    let stroke = Stroke::Slash { from_right: true };
    assert_eq!(trail(stroke, stroke.fast_start()), vec![]);
    assert_eq!(trail(Stroke::Cosh, Stroke::Cosh.contact()), vec![]);
    assert_eq!(trail(stroke, 5.0), vec![]);
    let now = trail(stroke, stroke.contact());
    assert_eq!(now.len(), TRAIL_SAMPLES.min(7));
    let pose = sword_key(stroke, stroke.contact()).transform();
    assert!(
        now[0]
            .tip
            .abs_diff_eq(pose.transform_point(Vec3::Y * SWORD_POINT), 1e-5)
    );
    assert!(
        now[0]
            .root
            .abs_diff_eq(pose.transform_point(Vec3::Y * TRAIL_ROOT), 1e-5)
    );
    assert!((now[0].alpha - TRAIL_ALPHA).abs() < 1e-6);
    for pair in now.windows(2) {
        assert!(pair[1].alpha < pair[0].alpha, "older is fainter");
        assert!(pair[0].tip.distance(pair[1].tip) > 0.005, "spread out");
    }
    for edge in &now {
        assert!(in_view(edge.tip));
        assert!(in_view(edge.root));
    }
    // Just after the arc the last edges still show, then fade away.
    let end = stroke.fast_start() + stroke.fast_length();
    let after = trail(stroke, end + TRAIL_STEP * 2.5);
    assert_ne!(after, vec![]);
    assert!(after.len() < TRAIL_SAMPLES);
    assert!(after[0].alpha < TRAIL_ALPHA);
    let thrust = trail(LEFT_THRUST, LEFT_THRUST.contact());
    assert_ne!(thrust, vec![]);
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
