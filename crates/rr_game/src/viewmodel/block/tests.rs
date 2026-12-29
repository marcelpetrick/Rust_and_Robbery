// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the sword held up in a block.

use super::*;
use crate::viewmodel::blow::{Blow, Stroke};
use crate::viewmodel::pose::tests::{CLEARANCE, in_view, screen_point};
use crate::viewmodel::pose::{HeldView, held_pose};
use crate::viewmodel::shapes::{self, GUARD_Y, SWORD_POINT, vertices};
use crate::viewmodel::swing::{SWORD_KEY, sword_at};
use rr_core::block::BLOCK_NO_REGEN;
use rr_core::inventory::Equip;

fn up(raised: f32) -> BlockView {
    BlockView {
        raised,
        ..BlockView::default()
    }
}

fn view(block: BlockView, secs: f32) -> HeldView {
    HeldView {
        secs,
        block,
        ..HeldView::default()
    }
}

/// Every vertex of the blade, and both edges sampled every 2 cm from
/// the guard to the point.
fn blade() -> Vec<Vec3> {
    let mut points: Vec<Vec3> = shapes::blade()
        .positions
        .iter()
        .map(|q| Vec3::from_array(*q))
        .collect();
    for i in 0..=37 {
        let v = i as f32 / 37.0;
        let (half, _, _) = shapes::blade_section(v);
        let y = GUARD_Y + shapes::BLADE_LENGTH * v;
        points.extend([Vec3::new(half, y, 0.0), Vec3::new(-half, y, 0.0)]);
    }
    points
}

/// True when a point of the picture lies in its middle: the middle third
/// of its width and of its height, where the crosshair and the guard are.
fn in_middle(s: Vec2) -> bool {
    s.x.abs() < 1.0 / 3.0 && s.y.abs() < 1.0 / 3.0
}

/// The block at every lift, shaking and trembling as hard as it can.
fn block_views() -> Vec<HeldView> {
    let mut out = Vec::new();
    for i in 0..=40 {
        let raised = i as f32 / 40.0;
        for (k, since) in [None, Some(0.0), Some(0.007), Some(0.014), Some(0.03)]
            .into_iter()
            .enumerate()
        {
            let block = BlockView {
                raised,
                age: [0.0, 2.0, 9.0][k % 3],
                since_caught: since,
            };
            out.push(view(block, i as f32 * 0.37 + k as f32 * 0.011));
        }
    }
    out
}

#[test]
fn a_lowered_block_leaves_every_pose_as_it_was() {
    let shaking = BlockView {
        raised: 0.0,
        age: 9.0,
        since_caught: Some(0.014),
    };
    let stroke = Stroke::Slash { from_right: true };
    for t in [0.0, 0.1, stroke.contact(), 0.4] {
        let blow = Some(Blow::at(stroke, t));
        let plain = HeldView {
            blow,
            secs: 1.3,
            ..HeldView::default()
        };
        let with = HeldView {
            block: shaking,
            ..plain
        };
        assert_eq!(
            held_pose(Equip::Sword, &with),
            held_pose(Equip::Sword, &plain)
        );
    }
    assert_eq!(held_up(SWORD_KEY, &shaking, 2.0), SWORD_KEY);
    // The blackjack and the bow never block.
    for equip in [Equip::Blackjack, Equip::Bow] {
        let raised = view(up(1.0), 0.5);
        assert_eq!(
            held_pose(equip, &raised),
            held_pose(equip, &view(up(0.0), 0.5))
        );
    }
}

#[test]
fn the_raised_sword_lies_across_the_upper_view() {
    let pose = held_pose(Equip::Sword, &view(up(1.0), 0.0));
    let guard = screen_point(pose.transform_point(Vec3::Y * GUARD_Y)).unwrap();
    let point = screen_point(pose.transform_point(Vec3::Y * SWORD_POINT)).unwrap();
    assert!(in_view(pose.transform_point(Vec3::Y * GUARD_Y)));
    assert!(
        guard.x > 1.0 / 3.0 && guard.y > 1.0 / 3.0,
        "guard upper right: {guard}"
    );
    assert!(
        point.x < -1.0 / 3.0,
        "the point crosses to the left: {point}"
    );
    assert!(
        point.y > 1.0 / 3.0 && point.y < 0.6,
        "the point stays high: {point}"
    );
    // The blade lies more across than upright on a 16:9 picture.
    let rise = (point.y - guard.y).abs() / ((guard.x - point.x) * 16.0 / 9.0);
    assert!(rise < 0.2, "the blade rises {rise}");
    // Its flat side faces the eye, or the blade would show as a hairline.
    let middle = pose.transform_point(Vec3::Y * (GUARD_Y + SWORD_POINT) / 2.0);
    let flat = (pose.rotation * Vec3::Z).dot(-middle.normalize()).abs();
    assert!(flat > 0.4, "the blade turns {flat} of its flat to the eye");
}

#[test]
fn raising_and_lowering_keep_the_middle_free_and_the_blade_off_the_eye() {
    let sword = vertices(&shapes::sword());
    let blade = blade();
    for v in block_views() {
        let pose = held_pose(Equip::Sword, &v);
        for p in &blade {
            let s = screen_point(pose.transform_point(*p)).expect("in front of the eye");
            assert!(!in_middle(s), "the blade covers the middle at {s} in {v:?}");
        }
        let nearest = sword
            .iter()
            .map(|p| -pose.transform_point(*p).z)
            .fold(f32::MAX, f32::min);
        assert!(
            nearest > CLEARANCE,
            "the sword comes to {nearest} m in {v:?}"
        );
        assert!(
            in_view(pose.transform_point(Vec3::Y * GUARD_Y)),
            "the guard leaves the picture in {v:?}"
        );
    }
}

/// A cut started the moment the block is let go, at 144 frames a second:
/// the lift falls while the cut winds up.
pub(in crate::viewmodel) fn cuts_out_of_a_block() -> Vec<HeldView> {
    let frame = 1.0 / 144.0;
    let mut out = Vec::new();
    for stroke in [
        Stroke::Slash { from_right: true },
        Stroke::Slash { from_right: false },
        Stroke::Thrust { from_right: true },
        Stroke::Thrust { from_right: false },
    ] {
        let mut lift = 1.0;
        let mut t = 0.0;
        while t < stroke.length() {
            out.push(HeldView {
                blow: Some(Blow::at(stroke, t)),
                block: up(lift),
                ..HeldView::default()
            });
            t += frame;
            lift = block_lift(lift, false, frame);
        }
    }
    out
}

#[test]
fn a_cut_straight_out_of_a_block_has_left_it_before_its_trail() {
    let sword = vertices(&shapes::sword());
    for v in cuts_out_of_a_block() {
        let blow = v.blow.unwrap();
        if blow.t > blow.stroke.fast_start() {
            assert_eq!(v.block.raised, 0.0, "still lifted in the fast part: {v:?}");
        }
        let pose = held_pose(Equip::Sword, &v);
        let nearest = sword
            .iter()
            .map(|p| -pose.transform_point(*p).z)
            .fold(f32::MAX, f32::min);
        assert!(
            nearest > CLEARANCE,
            "the sword comes to {nearest} m in {v:?}"
        );
        assert!(in_view(pose.transform_point(Vec3::Y * GUARD_Y)), "{v:?}");
    }
}

#[test]
fn the_block_eases_up_and_down() {
    let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-6, "{a} != {b}");
    close(block_lift(0.0, true, 0.075), 0.5);
    close(block_lift(0.5, true, 0.075), 1.0);
    assert_eq!(block_lift(0.9, true, 0.075), 1.0);
    close(block_lift(1.0, false, 0.06), 0.5);
    close(block_lift(0.5, false, 0.06), 0.0);
    assert_eq!(block_lift(0.1, false, 0.06), 0.0);
    // Half-way up the blade stands on the right; fully up it lies across.
    assert_eq!(raised_key(SWORD_KEY, 0.5), BLOCK_UP);
    assert_eq!(raised_key(SWORD_KEY, 1.0), BLOCK_KEY);
    assert_eq!(raised_key(SWORD_KEY, 0.0), SWORD_KEY);
    // Eased: it leaves rest slowly and arrives slowly.
    let hand = |raised: f32| raised_key(SWORD_KEY, raised).pos;
    let first = hand(0.05).distance(SWORD_KEY.pos);
    let middle = hand(0.275).distance(hand(0.225));
    let last = BLOCK_KEY.pos.distance(hand(0.95));
    let whole_half = BLOCK_UP.pos.distance(SWORD_KEY.pos);
    assert!(first < 0.05 * whole_half, "starts slowly: {first}");
    assert!(middle > 0.1 * whole_half, "fast in the middle: {middle}");
    assert!(
        last < 0.05 * BLOCK_KEY.pos.distance(BLOCK_UP.pos),
        "lands slowly: {last}"
    );
    // From any blow it lifts out of where the sword is.
    let mid_cut = sword_at(Some(&Blow::at(Stroke::Slash { from_right: true }, 0.1)));
    assert_eq!(raised_key(mid_cut, 0.5), BLOCK_UP);
}

#[test]
fn a_caught_blow_jolts_the_raised_sword_and_dies_away() {
    assert!((JOLT_DIR.length() - 1.0).abs() < 1e-6);
    assert_eq!(jolt(None), 0.0);
    assert_eq!(jolt(Some(0.0)), 0.0);
    let quarter = 0.25 / JOLT_HZ;
    let peak = jolt(Some(quarter));
    let expected = JOLT * (-quarter / JOLT_FADE).exp();
    assert!((peak - expected).abs() < 1e-6, "{peak} != {expected}");
    assert!(jolt(Some(0.5)).abs() < 0.01 * JOLT, "gone in half a second");
    // Raised, the sword moves with it; lowered, it does not.
    let steady = held_pose(Equip::Sword, &view(up(1.0), 0.0));
    let caught = BlockView {
        since_caught: Some(quarter),
        ..up(1.0)
    };
    let jolted = held_pose(Equip::Sword, &view(caught, 0.0));
    let moved = steady.translation.distance(jolted.translation);
    assert!((moved - peak).abs() < 1e-5, "moved {moved}, jolt {peak}");
    assert_ne!(steady.rotation, jolted.rotation, "the blade leans with it");
    let half = BlockView {
        raised: 0.5,
        ..caught
    };
    let at_half = held_up(SWORD_KEY, &half, 0.0);
    let calm_half = held_up(SWORD_KEY, &up(0.5), 0.0);
    // Half-way up, the eased lift is a half, and so is the jolt.
    assert!((at_half.pos.distance(calm_half.pos) - peak * 0.5).abs() < 1e-5);
}

#[test]
fn a_long_held_block_trembles_more() {
    let at = |age: f32| {
        let block = BlockView { age, ..up(1.0) };
        held_up(SWORD_KEY, &block, 0.3).pos
    };
    let fresh = at(0.0);
    assert_eq!(fresh, BLOCK_KEY.pos, "a fresh block is steady");
    let half = at(FULL_TREMBLE * 0.5).distance(fresh);
    let full = at(FULL_TREMBLE).distance(fresh);
    assert!(full > 0.0);
    assert!((full - 2.0 * half).abs() < 1e-6, "{full} != 2 x {half}");
    assert_eq!(
        at(FULL_TREMBLE * 3.0),
        at(FULL_TREMBLE),
        "no worse than a tired bow arm"
    );
}

#[test]
fn the_view_of_the_saved_block() {
    let caught = Block {
        raised: true,
        age: 250_000,
        broken: false,
        no_regen: 1_000_000,
    };
    assert_eq!(
        BlockView::from_block(&caught, 0.75),
        BlockView {
            raised: 0.75,
            age: 0.25,
            since_caught: Some(0.5),
        }
    );
    let fresh = Block {
        no_regen: BLOCK_NO_REGEN,
        ..caught
    };
    assert_eq!(BlockView::from_block(&fresh, 1.0).since_caught, Some(0.0));
    assert_eq!(
        BlockView::from_block(&Block::default(), 0.0),
        BlockView::default()
    );
}

#[test]
fn the_shake_of_a_caught_blow_runs_on_between_fixed_steps() {
    let caught = Block {
        raised: true,
        age: 250_000,
        broken: false,
        no_regen: 1_000_000,
    };
    let drawn = BlockView::from_block(&caught, 0.75).later(0.004);
    assert_eq!(
        drawn,
        BlockView {
            raised: 0.75,
            age: 0.25,
            since_caught: Some(0.504),
        }
    );
    // No caught blow, no shake, however late the frame.
    let calm = BlockView::from_block(&Block::default(), 1.0);
    assert_eq!(calm.later(0.015), calm);
}
