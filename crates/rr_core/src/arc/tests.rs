// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the arc of a blow: the same first target at any frame rate,
//! reach and arc with their edges, the height rule, walls, and who is never
//! in the arc.

use super::*;
use crate::body::{BAND_HIGH, BAND_LOW, BODY_CONTACT, HEIGHT_TOLERANCE};
use crate::math::tests::close;
use crate::rng::SplitMix64;
use std::cell::RefCell;

const RIGHT: Strike = Strike::Slash { from_right: true };
const LEFT: Strike = Strike::Slash { from_right: false };
const ALL: [Strike; 4] = [RIGHT, LEFT, Strike::Thrust, Strike::Cosh];

/// Seconds of a slash's wind-up and of its arc (combat design 4.1).
const WIND_UP: f32 = 0.12;
const ARC: f32 = 0.15;
/// Seconds to raise the blackjack and of its strike: it lands at 0.23 s.
const RAISE: f32 = 0.16;
const STRIKE: f32 = 0.07;
/// Walking speed of a patrol, in metres per second.
const PATROL: f32 = 1.4;

/// Frame lengths: 30, 60 and 144 frames per second, and uneven frames.
fn rates() -> [(&'static str, Vec<f32>); 4] {
    [
        ("30 fps", vec![1.0 / 30.0]),
        ("60 fps", vec![1.0 / 60.0]),
        ("144 fps", vec![1.0 / 144.0]),
        (
            "uneven",
            vec![0.031, 0.004, 0.017, 0.009, 0.026, 0.002, 0.012],
        ),
    ]
}

/// A standing player at the origin, looking north (-z).
fn me() -> Attacker {
    Attacker {
        eye_before: V3::new(0.0, 1.62, 0.0),
        eye: V3::new(0.0, 1.62, 0.0),
        feet: 0.0,
        facing: V3::FORWARD,
        turn: 0.0,
    }
}

/// The player at rest with the eye at `eye`.
fn eye_at(eye: V3) -> Attacker {
    Attacker {
        eye_before: eye,
        eye,
        ..me()
    }
}

/// The player at rest, looking along `facing` after turning right by
/// `turn` degrees in this frame.
fn turned(facing: V3, turn: f32) -> Attacker {
    Attacker {
        facing,
        turn: turn.to_radians(),
        ..me()
    }
}

/// A guard standing still with his feet at `feet`.
fn still(feet: V3) -> Target {
    Target {
        feet_before: feet,
        feet,
        ..guard(0.0, 0.0)
    }
}

/// A body `ground` metres away, `bearing` degrees right of the view.
fn at(kind: Kind, bearing: f32, ground: f32) -> Target {
    let b = bearing.to_radians();
    let feet = V3::new(ground * b.sin(), 0.0, -ground * b.cos());
    Target {
        feet_before: feet,
        feet,
        eye: if kind == Kind::Dummy { 1.2 } else { 1.6 },
        chest: 1.2,
        kind,
        state: State::Up,
    }
}

fn guard(bearing: f32, ground: f32) -> Target {
    at(Kind::Guard, bearing, ground)
}

fn dummy(bearing: f32, ground: f32) -> Target {
    at(Kind::Dummy, bearing, ground)
}

/// A guard straight ahead on the axis, his feet `rise` above the player's.
fn ahead(ground: f32, rise: f32) -> Target {
    still(V3::new(0.0, rise, -ground))
}

fn open(_: V3, _: V3) -> bool {
    true
}

/// The whole blow in one long step.
fn whole(strike: Strike, targets: &[Target]) -> Option<usize> {
    first_hit(strike, -1.0, 2.0, &me(), targets, &open)
}

/// The blow from 0.1 s to 0.3 s after the press in one long frame, while
/// the view turns right at `turn` degrees a second from north.
fn turning_whole(strike: Strike, turn: f32, targets: &[Target]) -> Option<usize> {
    let phase = match strike {
        Strike::Slash { .. } => even,
        Strike::Thrust | Strike::Cosh => cosh_phase,
    };
    let attacker = turned(heading(turn * 0.3), turn * 0.2);
    first_hit(strike, phase(0.1), phase(0.3), &attacker, targets, &open)
}

/// Phase of a slash `t` seconds after the press, at an even pace.
fn even(t: f32) -> f32 {
    (t - WIND_UP) / ARC
}

/// The same arc on an eased curve: slow, fast in the middle, slow. Before
/// and after the arc the phase runs on below 0 and above 1.
fn eased(t: f32) -> f32 {
    let u = even(t);
    if (0.0..=1.0).contains(&u) {
        u * u * (3.0 - 2.0 * u)
    } else {
        u
    }
}

/// Phase of a cosh `t` seconds after the press: it lands at phase 1.
fn cosh_phase(t: f32) -> f32 {
    (t - RAISE) / STRIKE
}

/// Steps a blow through frames of the given lengths, repeated, while the
/// view turns right at `turn` degrees a second from north, and returns the
/// target hit with the phases of the frame that hit it.
fn play(
    strike: Strike,
    frames: &[f32],
    phase: fn(f32) -> f32,
    turn: f32,
    targets: &[Target],
) -> Option<(usize, f32, f32)> {
    let (mut t, mut k) = (0.0, 0);
    while t <= 0.6 {
        let dt = frames[k % frames.len()];
        k += 1;
        let (before, after) = (phase(t), phase(t + dt));
        let attacker = turned(heading(turn * (t + dt)), turn * dt);
        t += dt;
        if let Some(i) = first_hit(strike, before, after, &attacker, targets, &open) {
            return Some((i, before, after));
        }
    }
    None
}

/// Phase at which a slash passes `bearing` degrees.
fn passage(strike: Strike, bearing: f32) -> f32 {
    let side = if strike == RIGHT { 1.0 } else { -1.0 };
    (1.0 - side * bearing / 50.0) / 2.0
}

#[test]
fn the_reach_and_the_arc_follow_the_combat_design() {
    for (strike, reach, half) in [
        (RIGHT, 1.6, 50.0),
        (LEFT, 1.6, 50.0),
        (Strike::Thrust, 1.75, 15.0),
        (Strike::Cosh, 1.5, 30.0),
    ] {
        close(strike.reach(), reach);
        close(strike.half_arc(), half);
    }
}

#[test]
fn the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps() {
    // (blow, guards as (bearing, distance), the guard it must hit)
    let scenes: [(Strike, &[(f32, f32)], usize); 8] = [
        (RIGHT, &[(-30.0, 1.2), (20.0, 1.5), (45.0, 1.7)], 1),
        (LEFT, &[(-30.0, 1.2), (20.0, 1.5), (45.0, 1.7)], 0),
        (RIGHT, &[(49.0, 1.59), (-49.0, 0.7)], 0),
        (LEFT, &[(49.0, 1.59), (-49.0, 0.7)], 1),
        (RIGHT, &[(-45.0, 0.65), (-10.0, 1.55), (0.0, 1.65)], 1),
        (RIGHT, &[(-10.0, 1.0), (50.0, 1.0)], 1),
        (LEFT, &[(10.0, 1.0), (-50.0, 1.0)], 1),
        (RIGHT, &[(-50.0, 1.0)], 0),
    ];
    for (strike, spots, expected) in scenes {
        let guards: Vec<Target> = spots.iter().map(|&(b, d)| guard(b, d)).collect();
        let u = passage(strike, spots[expected].0);
        for (rate, frames) in rates() {
            for (curve, phase) in [("even", even as fn(f32) -> f32), ("eased", eased)] {
                let (hit, before, after) = play(strike, &frames, phase, 0.0, &guards)
                    .unwrap_or_else(|| panic!("{strike:?} {spots:?} {rate} {curve}: no hit"));
                assert_eq!(hit, expected, "{strike:?} {spots:?} {rate} {curve}");
                assert!(
                    before < u && u <= after,
                    "{strike:?} {spots:?} {rate} {curve}: hit in ({before}, {after}], passes at {u}"
                );
            }
        }
    }
}

#[test]
fn every_frame_rate_hits_what_one_long_step_hits() {
    let mut rng = SplitMix64::new(67);
    let (mut hits, mut misses) = (0, 0);
    for scene in 0..400 {
        let strike = ALL[rng.below(4) as usize];
        let targets: Vec<Target> = (0..=rng.below(4))
            .map(|_| {
                let kind = if rng.below(3) == 0 {
                    Kind::Dummy
                } else {
                    Kind::Guard
                };
                let mut t = at(kind, rng.range_f32(-70.0, 70.0), rng.range_f32(0.2, 2.0));
                if rng.below(6) == 0 {
                    t.state = State::Down;
                }
                t
            })
            .collect();
        // A steady turn on an even phase is exact within one long frame.
        let turn = if rng.below(2) == 0 {
            0.0
        } else {
            rng.range_f32(-300.0, 300.0)
        };
        let expected = turning_whole(strike, turn, &targets);
        if expected.is_some() {
            hits += 1;
        } else {
            misses += 1;
        }
        // An eased sweep is exact only while the view holds still.
        let curves: [fn(f32) -> f32; 2] = match strike {
            Strike::Slash { .. } if turn == 0.0 => [even, eased],
            Strike::Slash { .. } => [even, even],
            Strike::Thrust | Strike::Cosh => [cosh_phase, cosh_phase],
        };
        for (rate, frames) in rates() {
            for phase in curves {
                let got = play(strike, &frames, phase, turn, &targets).map(|h| h.0);
                assert_eq!(
                    got, expected,
                    "scene {scene} {strike:?} turn {turn} {rate}: {targets:?}"
                );
            }
        }
    }
    assert!(hits > 150 && misses > 50, "{hits} hits, {misses} misses");
}

#[test]
fn a_slash_lands_when_the_blade_passes_the_targets_bearing() {
    let guards = [guard(20.0, 1.2)];
    let hit = |strike, before, after| first_hit(strike, before, after, &me(), &guards, &open);
    // From the right the blade passes 20 degrees at 30 % of its arc.
    assert_eq!(hit(RIGHT, 0.2, 0.29), None);
    assert_eq!(hit(RIGHT, 0.29, 0.31), Some(0));
    assert_eq!(hit(RIGHT, 0.31, 0.4), None, "already passed");
    // From the left it passes the same bearing at 70 %.
    assert_eq!(hit(LEFT, 0.6, 0.69), None);
    assert_eq!(hit(LEFT, 0.69, 0.71), Some(0));
    assert_eq!(hit(LEFT, 0.71, 0.8), None);
}

#[test]
fn a_wound_up_blade_hits_nobody_the_view_carries_past_its_edge() {
    // Held wound up, the blade waits at its starting edge, 50 degrees right
    // of the view. A turn to the left carries a guard from 48 to 52 degrees
    // right: across that edge, but the blade does not move.
    let guards = [guard(48.0, 1.0)];
    for phase in [0.0, -1.0e-6, -0.5] {
        let attacker = turned(heading(-4.0), -4.0);
        let hit = first_hit(RIGHT, phase, phase, &attacker, &guards, &open);
        assert_eq!(hit, None, "held at phase {phase}");
    }
    // A blade that runs back hits nobody either.
    assert_eq!(whole_back(RIGHT, &guards), None);
}

#[test]
fn a_wound_up_blade_stands_clear_of_the_edge_where_the_cut_begins() {
    // A guard a hair beyond that edge, within its tolerance, is met when the
    // cut is let go, not when the wind-up brings the blade to wait.
    for bearing in [50.0, 50.003, 50.0055] {
        let guards = [guard(bearing, 1.0)];
        let hit = |before, after| first_hit(RIGHT, before, after, &me(), &guards, &open);
        assert_eq!(hit(-0.8, WOUND_UP), None, "wound up, {bearing}");
        assert_eq!(hit(WOUND_UP, 0.2), Some(0), "let go, {bearing}");
    }
}

/// The whole blow run backwards in one long step.
fn whole_back(strike: Strike, targets: &[Target]) -> Option<usize> {
    first_hit(strike, 2.0, -1.0, &me(), targets, &open)
}

#[test]
fn a_turn_of_half_a_circle_or_more_in_one_frame_keeps_its_way() {
    // The whole cut in one frame while the view turns 190 degrees right.
    let cut = |strike, turn: f32, targets: &[Target]| {
        first_hit(
            strike,
            -1.0,
            2.0,
            &turned(heading(turn), turn),
            targets,
            &open,
        )
    };
    // From 100 degrees right the guard comes through the arc: hit.
    assert_eq!(cut(RIGHT, 190.0, &[guard(100.0, 1.0)]), Some(0));
    // From 100 degrees left he goes round behind and ends 70 degrees
    // right: never in the arc.
    assert_eq!(cut(RIGHT, 190.0, &[guard(-100.0, 1.0)]), None);
    assert_eq!(cut(LEFT, 190.0, &[guard(-100.0, 1.0)]), None);
    // The same turn to the left mirrors both.
    assert_eq!(cut(LEFT, -190.0, &[guard(-100.0, 1.0)]), Some(0));
    assert_eq!(cut(LEFT, -190.0, &[guard(100.0, 1.0)]), None);
    // 300 degrees right carry a guard from 150 degrees left round the back
    // into the arc; the left cut meets him there.
    assert_eq!(cut(LEFT, 300.0, &[guard(-150.0, 1.0)]), Some(0));
    // The blade crosses the arc left to right in one frame while the view
    // turns 460 degrees right: the guard from 30 degrees right meets the
    // blade at 36 degrees left (a seventh of the frame), and again, after a
    // full circle, at 29 degrees right. The first meeting counts. The dummy
    // from 10 degrees left meets the blade before that, while the guard
    // stands in the arc, and again at 21 degrees right, while the guard is
    // out of it; neither makes it the target.
    let twice = [guard(30.0, 1.0), dummy(-10.0, 1.0)];
    assert_eq!(
        first_hit(
            LEFT,
            0.0,
            1.0,
            &turned(heading(460.0), 460.0),
            &twice,
            &open
        ),
        Some(0)
    );
    // A turn of more than two full circles in one frame aims at nothing.
    assert_eq!(cut(RIGHT, 721.0, &[guard(0.0, 1.0)]), None);
    assert_eq!(cut(RIGHT, -721.0, &[guard(0.0, 1.0)]), None);
}

#[test]
fn a_frame_that_passes_two_guards_hits_only_the_first() {
    let guards = [guard(30.0, 1.0), guard(-30.0, 1.0)];
    assert_eq!(whole(RIGHT, &guards), Some(0));
    assert_eq!(whole(LEFT, &guards), Some(1));
}

#[test]
fn a_thrust_or_a_cosh_lands_only_at_its_contact() {
    let guards = [guard(5.0, 1.2)];
    for strike in [Strike::Thrust, Strike::Cosh] {
        let hit = |before, after| first_hit(strike, before, after, &me(), &guards, &open);
        assert_eq!(hit(-0.5, 0.99), None, "{strike:?} before contact");
        assert_eq!(hit(0.99, 1.0), Some(0), "{strike:?} at contact");
        assert_eq!(hit(1.0, 1.5), None, "{strike:?} after contact");
    }
}

/// Degrees a body `ground` metres away reaches beyond its centre (Q72);
/// nearer than two radii, as much as at two radii.
fn widening(ground: f32) -> f32 {
    (BODY_RADIUS / ground.max(BODY_CONTACT)).asin().to_degrees()
}

/// Degrees from the view to the edge of the arc for a body `ground`
/// metres away: the half arc and the half width of the body.
fn rim(strike: Strike, ground: f32) -> f32 {
    strike.half_arc() + widening(ground)
}

#[test]
fn a_guard_outside_the_arc_is_not_hit() {
    for strike in ALL {
        let half = rim(strike, 1.0);
        for side in [1.0, -1.0] {
            let outside = side * (half + 0.5);
            let inside = side * (half - 0.5);
            assert_eq!(
                whole(strike, &[guard(outside, 1.0)]),
                None,
                "{strike:?} {outside}"
            );
            assert_eq!(
                whole(strike, &[guard(inside, 1.0)]),
                Some(0),
                "{strike:?} {inside}"
            );
        }
    }
}

#[test]
fn the_reach_and_the_arc_include_their_edges() {
    for strike in ALL {
        let reach = strike.reach();
        assert_eq!(
            whole(strike, &[ahead(reach, 0.0)]),
            Some(0),
            "{strike:?} at {reach}"
        );
        assert_eq!(
            whole(strike, &[ahead(reach + 0.01, 0.0)]),
            None,
            "{strike:?} beyond"
        );
        let half = rim(strike, 1.0);
        for side in [1.0, -1.0] {
            let edge = side * half;
            let beyond = side * (half + 0.01);
            assert_eq!(
                whole(strike, &[guard(edge, 1.0)]),
                Some(0),
                "{strike:?} at {edge}"
            );
            assert_eq!(
                whole(strike, &[guard(beyond, 1.0)]),
                None,
                "{strike:?} {beyond}"
            );
        }
    }
}

#[test]
fn a_blow_that_crosses_a_body_hits_it() {
    // Q72: a target counts when any part of his body (0.3 m) lies in the
    // arc, so the arc reaches asin(0.3 / d) further for a body d metres
    // away. A thrust no longer misses a lone guard 0.8 m away at 15 to 22
    // degrees, nor a slash one 0.6 to 0.8 m away at 52 to 75 degrees,
    // whose bodies cover the crosshair or the blade's way. Just beyond, the
    // blow misses.
    close(rim(Strike::Thrust, 0.8), 37.024_313);
    close(rim(RIGHT, 0.6), 80.0);
    for strike in ALL {
        for ground in [0.6, 0.8, 1.2, 1.5] {
            let edge = rim(strike, ground);
            for side in [1.0, -1.0] {
                let (inside, beyond) = (side * (edge - 0.01), side * (edge + 0.01));
                assert_eq!(
                    whole(strike, &[guard(inside, ground)]),
                    Some(0),
                    "{strike:?} {ground} m at {inside}"
                );
                assert_eq!(
                    whole(strike, &[guard(beyond, ground)]),
                    None,
                    "{strike:?} {ground} m at {beyond}"
                );
            }
        }
    }
    // Nearer than 0.6 m (two bodies touching) a body reaches no further
    // than there, 30 degrees: the part of it nearer the eye is no blade's
    // way. So no blow reaches behind the shoulder line, however near a
    // lean brings the eye. Leaning towards a guard 100 degrees right puts
    // him 113 degrees right at 0.26 m: out of every arc.
    for ground in [0.26, 0.35, 0.5] {
        for strike in ALL {
            let edge = strike.half_arc() + 30.0;
            for side in [1.0, -1.0] {
                let (inside, beyond) = (side * (edge - 1.0), side * (edge + 1.0));
                assert_eq!(
                    whole(strike, &[guard(inside, ground)]),
                    Some(0),
                    "{strike:?} {ground} m at {inside}"
                );
                assert_eq!(
                    whole(strike, &[guard(beyond, ground)]),
                    None,
                    "{strike:?} {ground} m at {beyond}"
                );
            }
            assert_eq!(whole(strike, &[guard(113.0, 0.26)]), None, "{strike:?}");
        }
    }
    assert_eq!(whole(Strike::Thrust, &[dummy(44.0, 0.25)]), Some(0));
    assert_eq!(whole(Strike::Thrust, &[dummy(46.0, 0.25)]), None);
}

#[test]
fn a_body_over_an_edge_is_met_while_the_blade_stands_there() {
    // A guard 0.7 m away, 60 degrees right: his centre lies beyond the
    // edge where a cut from the right begins (50 degrees), his body reaches
    // over it (25 degrees). The blade meets him in the frame whose phase
    // rises through 0, not during the wind-up and not after it has left
    // the edge. A cut from the left meets him at its end, in the frame
    // whose phase rises through 1.
    let over = [guard(60.0, 0.7)];
    let hit = |strike, before, after| first_hit(strike, before, after, &me(), &over, &open);
    assert_eq!(hit(RIGHT, -0.5, -0.01), None, "during the wind-up");
    assert_eq!(hit(RIGHT, -0.01, 0.01), Some(0));
    // A tap whose frame ends exactly where the cut begins meets him there.
    assert_eq!(hit(RIGHT, -0.5, 0.0), Some(0), "a frame ending on the edge");
    assert_eq!(hit(RIGHT, 0.0, 0.5), None, "the blade has left the edge");
    assert_eq!(hit(LEFT, 0.5, 0.99), None, "before the end of the sweep");
    assert_eq!(hit(LEFT, 0.99, 1.01), Some(0));
    assert_eq!(hit(LEFT, 1.0, 1.5), None, "after the sweep");
    // Met at the start, he comes before a guard whose centre the blade
    // passes later in the same frame; met at the end, after him.
    let two = [guard(60.0, 0.7), guard(30.0, 1.0)];
    assert_eq!(whole(RIGHT, &two), Some(0));
    assert_eq!(whole(LEFT, &two), Some(1));
    // Out of reach at that moment, he is not met.
    assert_eq!(whole(RIGHT, &[guard(56.0, 1.65)]), None);
}

#[test]
fn two_guards_at_one_bearing_give_the_hit_to_the_nearer() {
    for strike in ALL {
        assert_eq!(
            whole(strike, &[guard(15.0, 1.5), guard(15.0, 0.9)]),
            Some(1)
        );
        assert_eq!(
            whole(strike, &[dummy(-15.0, 1.5), dummy(-15.0, 0.9)]),
            Some(1)
        );
        assert_eq!(whole(strike, &[ahead(1.4, 0.0), ahead(0.8, 0.0)]), Some(1));
    }
}

#[test]
fn a_guard_in_front_shields_the_one_behind_him() {
    // Two in a row: the line to the far guard passes 0.06 m from the near
    // one's centre, inside his body (0.3 m). The right cut passes the far
    // one first, but the near one takes the blow, from either side.
    let row = [guard(14.0, 1.5), guard(10.0, 0.8)];
    for strike in [RIGHT, LEFT] {
        assert_eq!(whole(strike, &row), Some(1), "{strike:?}");
        for (rate, frames) in rates() {
            let hit = play(strike, &frames, even, 0.0, &row).map(|h| h.0);
            assert_eq!(hit, Some(1), "{strike:?} {rate}");
        }
    }
    // Three in a row: the blade reaches the farthest first, and of the two
    // in front of him the nearest takes the blow.
    let three = [guard(1.0, 1.5), guard(0.0, 1.1), guard(-1.0, 0.7)];
    assert_eq!(whole(RIGHT, &three), Some(2));
    assert_eq!(whole(LEFT, &three), Some(2));
    // A hair apart in bearing, too, wherever a frame ends.
    let pair = [guard(20.0, 1.5), guard(19.996, 1.0)];
    let (far, near) = (passage(RIGHT, 20.0), passage(RIGHT, 19.996));
    for split in [far - 1.0e-5, f32::midpoint(far, near), near + 1.0e-5] {
        let first = first_hit(RIGHT, -1.0, split, &me(), &pair, &open);
        let second = first_hit(RIGHT, split, 2.0, &me(), &pair, &open);
        assert_eq!(first.or(second), Some(1), "frame ends at {split}");
    }
    // He takes it at the moment the blade reaches the one behind him,
    // even with his own centre just outside the arc.
    let edge = [guard(48.0, 1.5), guard(53.0, 0.7)];
    assert_eq!(whole(RIGHT, &edge), Some(1));
    assert_eq!(whole(LEFT, &edge), Some(1));
    // A dummy in front shields nobody: the guard behind it takes the cut.
    let dummy_first = [guard(14.0, 1.5), dummy(10.0, 0.8)];
    assert_eq!(whole(RIGHT, &dummy_first), Some(0));
    assert_eq!(whole(LEFT, &dummy_first), Some(0));
    // A guard in front of a dummy takes the cut meant for it.
    assert_eq!(whole(RIGHT, &[dummy(48.0, 1.5), guard(53.0, 0.7)]), Some(1));
    // A thrust or a cosh past a guard at the edge of its arc meets him.
    for strike in [Strike::Thrust, Strike::Cosh] {
        let half = strike.half_arc();
        let past = [guard(half - 2.0, 1.45), guard(half + 3.0, 0.7)];
        assert_eq!(whole(strike, &past), Some(1), "{strike:?}");
    }
}

#[test]
fn a_guard_behind_the_shoulder_line_shields_nobody() {
    // A guard shields a farther target only while his own body lies in the
    // arc. One 0.6 m away, 29 degrees beyond a target 1.1 m away, covers
    // the line to it (0.29 m from his centre), but his body ends at the rim
    // of the arc (30 degrees beyond the edge): he takes no blow, whatever
    // it was meant for.
    let cases = [
        (RIGHT, 65.0),
        (LEFT, 65.0),
        (Strike::Thrust, 30.0),
        (Strike::Cosh, 45.0),
    ];
    for (strike, bearing) in cases {
        let behind = guard(bearing + 29.0, 0.6);
        assert_eq!(whole(strike, &[guard(bearing, 1.1)]), Some(0), "{strike:?}");
        assert_eq!(whole(strike, &[behind]), None, "{strike:?}");
        for target in [guard(bearing, 1.1), dummy(bearing, 1.1)] {
            assert_eq!(whole(strike, &[target, behind]), Some(0), "{strike:?}");
        }
    }
    // Leaning 0.35 m right towards a guard 0.6 m from the feet, 100 degrees
    // right, puts him 0.26 m from the eye, 113 degrees right: he covers the
    // line to a guard 1.1 m from the eye at 65 or 40 degrees, and takes
    // neither the cut nor the cosh meant for him.
    let eye = V3::new(0.35, 1.62, 0.0);
    let from_eye = |bearing: f32, ground: f32| {
        let b = bearing.to_radians();
        still(V3::new(eye.x + ground * b.sin(), 0.0, -ground * b.cos()))
    };
    let leaned = guard(100.0, 0.6);
    for (strike, bearing) in [
        (RIGHT, 65.0),
        (LEFT, 65.0),
        (RIGHT, 40.0),
        (Strike::Cosh, 40.0),
    ] {
        let targets = [from_eye(bearing, 1.1), leaned];
        let hit = first_hit(strike, -1.0, 2.0, &eye_at(eye), &targets, &open);
        assert_eq!(hit, Some(0), "{strike:?} at {bearing}");
    }
}

#[test]
fn a_guard_out_of_reach_shields_nobody() {
    // A guard on the floor above, 2 m up, covers the line to one 1.5 m away
    // on the ground, but no blow reaches his feet: the one behind takes it.
    let b = 10.0_f32.to_radians();
    let above = still(V3::new(0.8 * b.sin(), 2.0, -0.8 * b.cos()));
    for strike in ALL {
        assert_eq!(whole(strike, &[above]), None, "{strike:?}");
        assert_eq!(
            whole(strike, &[guard(10.0, 1.5), above]),
            Some(0),
            "{strike:?}"
        );
    }
}

#[test]
fn two_guards_side_by_side_are_hit_in_the_order_the_blade_meets_them() {
    // Shoulder to shoulder, 1 m away: the line to each passes 0.6 m from
    // the other's centre, outside his body.
    let pair = [guard(-18.0, 1.0), guard(18.0, 1.0)];
    assert_eq!(whole(RIGHT, &pair), Some(1));
    assert_eq!(whole(LEFT, &pair), Some(0));
    // One a step nearer: the line to the farther passes 0.53 m from him.
    let staggered = [guard(0.0, 0.95), guard(34.0, 1.05)];
    assert_eq!(whole(RIGHT, &staggered), Some(1));
    assert_eq!(whole(LEFT, &staggered), Some(0));
    // Just outside his body the line is free; just inside it is not.
    let line = |off: f32| [guard(0.0, 1.5), guard(off.asin().to_degrees(), 1.0)];
    assert_eq!(whole(LEFT, &line(0.31)), Some(0));
    assert_eq!(whole(LEFT, &line(0.29)), Some(1));
}

#[test]
fn a_thrust_between_two_guards_hits_the_nearer() {
    let pair = [guard(10.0, 1.7), guard(-10.0, 1.2)];
    assert_eq!(whole(Strike::Thrust, &pair), Some(1));
    let pair = [guard(-10.0, 1.2), guard(10.0, 1.7)];
    assert_eq!(whole(Strike::Thrust, &pair), Some(0));
    // The cosh, too, takes the nearest guard in its arc.
    assert_eq!(
        whole(Strike::Cosh, &[guard(25.0, 1.4), guard(-5.0, 1.45)]),
        Some(0)
    );
    assert_eq!(
        whole(Strike::Cosh, &[guard(-5.0, 1.45), guard(25.0, 1.4)]),
        Some(1)
    );
}

#[test]
fn a_meeting_on_the_end_of_a_frame_is_found_in_one_of_the_two_frames() {
    // A guard walks while the blade sweeps, and a frame ends exactly where
    // the blade meets him. The end of the first frame and the start of the
    // next see the same feet from the same eye and view, so rounding must
    // not leave the meeting between the two frames.
    let mut rng = SplitMix64::new(72);
    let spot = |rng: &mut SplitMix64| {
        let (b, d) = (
            rng.range_f32(-45.0, 45.0).to_radians(),
            rng.range_f32(0.7, 1.4),
        );
        V3::new(d * b.sin(), 0.0, -d * b.cos())
    };
    let mut missed = Vec::new();
    for _ in 0..4000 {
        let strike = [RIGHT, LEFT][rng.below(2) as usize];
        let a = spot(&mut rng);
        let step = |rng: &mut SplitMix64| {
            V3::new(rng.range_f32(-0.03, 0.03), 0.0, rng.range_f32(-0.03, 0.03))
        };
        let b = a + step(&mut rng);
        let c = b + step(&mut rng);
        let walk = |from: V3, to: V3| Target {
            feet_before: from,
            feet: to,
            ..still(to)
        };
        let ends = strike.passage(wrap(direction(b - me().eye).unwrap()));
        let first = first_hit(strike, ends - 0.05, ends, &me(), &[walk(a, b)], &open);
        let second = first_hit(strike, ends, ends + 0.05, &me(), &[walk(b, c)], &open);
        if first.or(second).is_none() {
            missed.push((strike, a, b, c));
        }
    }
    assert!(
        missed.is_empty(),
        "{} missed: {:?}",
        missed.len(),
        &missed[..missed.len().min(3)]
    );
}

#[test]
fn a_thrust_or_a_cosh_takes_the_body_under_the_crosshair_before_one_on_the_rim() {
    // Q72: a body whose centre lies in the arc of a thrust or a cosh takes
    // the blow before a nearer body that only reaches over the rim, in
    // either order. Of two on the rim the nearer takes it, and a guard on
    // the rim still comes before a dummy in the middle.
    for (strike, centre, rim) in [
        (Strike::Cosh, (0.0, 1.2), (50.0, 0.75)),
        (Strike::Thrust, (0.0, 1.5), (38.0, 0.7)),
    ] {
        for kind in [Kind::Guard, Kind::Dummy] {
            let (centred, edge) = (at(kind, centre.0, centre.1), at(kind, rim.0, rim.1));
            assert_eq!(
                whole(strike, &[centred, edge]),
                Some(0),
                "{strike:?} {kind:?}"
            );
            assert_eq!(
                whole(strike, &[edge, centred]),
                Some(1),
                "{strike:?} {kind:?}"
            );
            let farther = at(kind, -(strike.half_arc() + 5.0), 1.0);
            assert_eq!(
                whole(strike, &[farther, edge]),
                Some(1),
                "{strike:?} {kind:?}"
            );
            assert_eq!(
                whole(strike, &[edge, farther]),
                Some(0),
                "{strike:?} {kind:?}"
            );
        }
        let (centred, edge) = (dummy(centre.0, centre.1), guard(rim.0, rim.1));
        assert_eq!(whole(strike, &[centred, edge]), Some(1), "{strike:?}");
    }
}

#[test]
fn a_sweep_passes_a_dummy_while_a_guard_stands_in_the_arc() {
    let guarded = [dummy(10.0, 1.0), guard(-30.0, 1.3)];
    for (rate, frames) in rates() {
        let right = play(RIGHT, &frames, even, 0.0, &guarded).map(|h| h.0);
        assert_eq!(right, Some(1), "{rate}: the blade passes the dummy first");
        let left = play(LEFT, &frames, even, 0.0, &guarded).map(|h| h.0);
        assert_eq!(left, Some(1), "{rate}: the guard comes first");
        let alone = play(RIGHT, &frames, even, 0.0, &guarded[..1]).map(|h| h.0);
        assert_eq!(alone, Some(0), "{rate}: no guard, the dummy");
    }
    let mut down = guard(-30.0, 1.0);
    down.state = State::Down;
    for no_guard in [guard(-70.0, 1.0), guard(-30.0, 1.7), down] {
        assert_eq!(
            whole(RIGHT, &[dummy(10.0, 1.0), no_guard]),
            Some(0),
            "{no_guard:?}"
        );
    }
    // A guard 55 degrees left, his body over the far edge (Q72), spares
    // the dummy and takes the cut at the end of the sweep.
    assert_eq!(
        whole(RIGHT, &[dummy(10.0, 1.0), guard(-55.0, 1.0)]),
        Some(1)
    );
    // A blow that does not sweep takes a guard before a nearer dummy.
    for strike in [Strike::Thrust, Strike::Cosh] {
        assert_eq!(whole(strike, &[dummy(0.0, 0.8), guard(10.0, 1.4)]), Some(1));
        assert_eq!(whole(strike, &[dummy(0.0, 1.0), dummy(5.0, 0.8)]), Some(1));
    }
}

#[test]
fn unconscious_dead_and_carried_guards_are_never_in_the_arc() {
    for state in [State::Down, State::Carried] {
        let mut lying = guard(0.0, 1.0);
        lying.state = state;
        for strike in ALL {
            assert_eq!(whole(strike, &[lying]), None, "{strike:?} {state:?}");
            let mut tipped = dummy(0.0, 1.0);
            tipped.state = state;
            assert_eq!(whole(strike, &[tipped]), None, "{strike:?} dummy {state:?}");
        }
    }
    let dog = at(Kind::Animal, 0.0, 1.0);
    for strike in ALL {
        assert_eq!(whole(strike, &[dog]), None, "{strike:?}: animals never");
    }
}

#[test]
fn a_sleeper_in_bed_is_in_the_arc() {
    // Lying on a bed 0.45 m high: in the height band, eyes and chest low.
    let sleeper = Target {
        eye: 0.25,
        chest: 0.2,
        ..still(V3::new(0.2, 0.45, -1.2))
    };
    for strike in ALL {
        assert_eq!(whole(strike, &[sleeper]), Some(0), "{strike:?}");
    }
}

#[test]
fn a_blow_through_a_wall_misses() {
    let guards = [guard(0.0, 1.0)];
    for strike in ALL {
        assert_eq!(
            first_hit(strike, -1.0, 2.0, &me(), &guards, &|_, _| false),
            None
        );
    }
    // A guard behind a wall leaves the dummy beside him to the blade.
    let wall = guard(-20.0, 1.0);
    let targets = [wall, dummy(20.0, 1.0)];
    let blocked = |_: V3, to: V3| (to.x - wall.feet.x).abs() > 1e-3;
    assert_eq!(
        first_hit(RIGHT, -1.0, 2.0, &me(), &targets, &blocked),
        Some(1)
    );
}

#[test]
fn a_free_line_to_the_eye_or_the_chest_is_enough() {
    let target = ahead(1.2, 0.0);
    let eye = V3::new(0.0, 1.6, -1.2);
    let chest = V3::new(0.0, 1.2, -1.2);
    for blocked_end in [eye, chest] {
        let lines = RefCell::new(Vec::new());
        let free = |from: V3, to: V3| {
            lines.borrow_mut().push((from, to));
            to != blocked_end
        };
        assert_eq!(
            first_hit(Strike::Thrust, 0.0, 1.0, &me(), &[target], &free),
            Some(0)
        );
        for (from, _) in lines.borrow().iter() {
            assert_eq!(*from, me().eye, "the line starts at the attacker's eye");
        }
        // The eye line first; the chest only when the eye is hidden.
        let ends: Vec<V3> = lines.borrow().iter().map(|l| l.1).collect();
        let expected = if blocked_end == eye {
            vec![eye, chest]
        } else {
            vec![eye]
        };
        assert_eq!(ends, expected);
    }
}

#[test]
fn rounding_at_the_edge_of_the_reach_and_the_height_band_still_counts() {
    let (inside, beyond) = (EDGE / 2.0, EDGE * 2.0);
    // Heights take the tolerance of `body`: a little within it, and beyond.
    let (low, high) = (HEIGHT_TOLERANCE / 2.0, HEIGHT_TOLERANCE * 2.0);
    for strike in ALL {
        let reach = strike.reach();
        assert_eq!(
            whole(strike, &[ahead(reach + inside, 0.0)]),
            Some(0),
            "{strike:?}"
        );
        assert_eq!(
            whole(strike, &[ahead(reach + beyond, 0.0)]),
            None,
            "{strike:?}"
        );
        for side in [1.0, -1.0] {
            let rise = side * (BAND_HIGH + low);
            assert_eq!(
                whole(strike, &[ahead(0.5, rise)]),
                Some(0),
                "{strike:?} {rise}"
            );
            let rise = side * (BAND_HIGH + high);
            assert_eq!(
                whole(strike, &[ahead(0.5, rise)]),
                None,
                "{strike:?} {rise}"
            );
        }
    }
    // A hair below 0.3 m of height is in the band: the thrust reaches 1.6 m
    // there, not its own 1.75 m.
    for side in [1.0, -1.0] {
        let rise = side * (BAND_LOW - low);
        assert_eq!(whole(Strike::Thrust, &[ahead(1.7, rise)]), None, "{rise}");
        let rise = side * (BAND_LOW - high);
        assert_eq!(
            whole(Strike::Thrust, &[ahead(1.7, rise)]),
            Some(0),
            "{rise}"
        );
    }
}

#[test]
fn a_number_that_is_not_finite_hits_nobody() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for strike in ALL {
        for x in bad {
            let hit = |attacker: &Attacker, target: Target| {
                first_hit(strike, -1.0, 2.0, attacker, &[target], &open)
            };
            let near = guard(0.0, 1.0);
            let far = guard(0.0, 50.0);
            let behind = guard(180.0, 1.0);
            // The target.
            let mut feet = near;
            feet.feet.x = x;
            let mut feet_before = near;
            feet_before.feet_before.z = x;
            let (mut eye, mut chest) = (near, near);
            eye.eye = x;
            chest.chest = x;
            for target in [feet, feet_before, eye, chest] {
                assert_eq!(hit(&me(), target), None, "{strike:?} {x} {target:?}");
            }
            // The attacker: a lost eye must not reach a guard 50 m away, nor
            // a lost view one behind.
            let mut lost = me();
            lost.eye.x = x;
            assert_eq!(hit(&lost, far), None, "{strike:?} eye {x}");
            let mut lost = me();
            lost.eye_before.z = x;
            assert_eq!(hit(&lost, far), None, "{strike:?} eye before {x}");
            let mut lost = me();
            lost.feet = x;
            assert_eq!(hit(&lost, near), None, "{strike:?} feet {x}");
            let mut lost = me();
            lost.facing.z = x;
            assert_eq!(hit(&lost, behind), None, "{strike:?} facing {x}");
            let lost = Attacker { turn: x, ..me() };
            assert_eq!(hit(&lost, near), None, "{strike:?} turn {x}");
            // The phase.
            for (before, after) in [(x, 2.0), (-1.0, x)] {
                let got = first_hit(strike, before, after, &me(), &[near], &open);
                assert_eq!(got, None, "{strike:?} phases {before} {after}");
            }
        }
    }
}

#[test]
fn a_target_behind_is_never_hit() {
    let behind = [
        guard(180.0, 0.8),
        guard(120.0, 0.8),
        guard(-120.0, 0.8),
        guard(90.0, 0.8),
    ];
    for strike in ALL {
        assert_eq!(whole(strike, &behind), None, "{strike:?}");
    }
}

#[test]
fn a_target_at_zero_distance_counts_as_straight_ahead() {
    for facing in [
        V3::FORWARD,
        V3::new(-0.6, -0.3, -0.8),
        V3::new(0.6, 0.2, 0.8),
    ] {
        let attacker = turned(facing, 0.0);
        // A hair behind the eye: seen from the eye, straight behind, but
        // too close to have a bearing.
        let inside = [still(V3::new(0.0, 0.0, 0.5 * EPSILON))];
        let hit =
            |strike, before, after| first_hit(strike, before, after, &attacker, &inside, &open);
        assert_eq!(hit(RIGHT, 0.4, 0.5), Some(0), "{facing:?}");
        assert_eq!(hit(RIGHT, 0.5, 0.6), None, "{facing:?}");
        // Straight ahead, it is over neither edge of the arc, however near.
        assert_eq!(hit(RIGHT, -0.01, 0.01), None, "{facing:?}");
        assert_eq!(hit(LEFT, 0.99, 1.01), None, "{facing:?}");
        assert_eq!(hit(LEFT, 0.45, 0.55), Some(0), "{facing:?}");
        assert_eq!(hit(Strike::Thrust, 0.9, 1.1), Some(0), "{facing:?}");
        assert_eq!(hit(Strike::Cosh, 0.9, 1.1), Some(0), "{facing:?}");
    }
}

#[test]
fn the_bearing_follows_the_view_on_the_ground() {
    // Looking east and down: east is straight ahead, south (+z) is right.
    let attacker = Attacker {
        facing: V3::new(1.0, -0.5, 0.0),
        ..eye_at(V3::new(2.0, 1.62, 3.0))
    };
    let b = 40.0_f32.to_radians();
    let east = still(V3::new(3.2, 0.0, 3.0));
    let right_40 = still(V3::new(2.0 + 1.2 * b.cos(), 0.0, 3.0 + 1.2 * b.sin()));
    let north = still(V3::new(2.0, 0.0, 2.0));
    let hit =
        |strike, before, after, t: Target| first_hit(strike, before, after, &attacker, &[t], &open);
    assert_eq!(hit(Strike::Thrust, 0.9, 1.0, east), Some(0));
    assert_eq!(
        hit(RIGHT, 0.05, 0.15, right_40),
        Some(0),
        "passed at 10 % of the arc"
    );
    assert_eq!(hit(RIGHT, 0.15, 1.0, right_40), None, "already passed");
    assert_eq!(hit(LEFT, 0.85, 0.95, right_40), Some(0), "passed at 90 %");
    assert_eq!(hit(Strike::Thrust, 0.9, 1.0, right_40), None);
    for strike in ALL {
        assert_eq!(
            hit(strike, -1.0, 2.0, north),
            None,
            "{strike:?}: north is 90 degrees left"
        );
    }
}

#[test]
fn a_view_straight_up_or_down_counts_every_target_as_straight_ahead() {
    let east = [still(V3::new(1.2, 0.0, 0.0))];
    let thrust = |facing, turn| {
        first_hit(
            Strike::Thrust,
            0.9,
            1.1,
            &turned(facing, turn),
            &east,
            &open,
        )
    };
    for turn in [0.0, 90.0, -200.0] {
        assert_eq!(thrust(V3::UP, turn), Some(0), "up, turned {turn}");
        assert_eq!(thrust(V3::UP.scale(-1.0), turn), Some(0), "down, {turn}");
        // A slash meets it straight ahead, in the middle of its sweep, and
        // not at either edge.
        let cut =
            |before, after| first_hit(RIGHT, before, after, &turned(V3::UP, turn), &east, &open);
        assert_eq!(cut(-0.01, 0.01), None, "up, turned {turn}: the start");
        assert_eq!(cut(0.45, 0.55), Some(0), "up, turned {turn}: the middle");
        assert_eq!(cut(0.99, 1.01), None, "up, turned {turn}: the end");
    }
    // With a view on the ground east is 90 degrees right, out of the arc.
    assert_eq!(thrust(V3::FORWARD, 0.0), None);
    assert_eq!(thrust(heading(90.0), 0.0), Some(0));
}

#[test]
fn in_the_height_band_slash_and_thrust_reach_1_6_m() {
    for rise in [0.3, 1.0, 1.6, -0.3, -1.0, -1.6] {
        for strike in [RIGHT, LEFT, Strike::Thrust] {
            assert_eq!(
                whole(strike, &[ahead(1.6, rise)]),
                Some(0),
                "{strike:?} {rise}"
            );
            assert_eq!(
                whole(strike, &[ahead(1.61, rise)]),
                None,
                "{strike:?} {rise}"
            );
        }
    }
}

#[test]
fn at_0_29_m_of_height_the_player_weapons_keep_their_reach() {
    for rise in [0.0, 0.29, -0.29] {
        for (strike, reach) in [
            (RIGHT, 1.6),
            (LEFT, 1.6),
            (Strike::Thrust, 1.75),
            (Strike::Cosh, 1.5),
        ] {
            assert_eq!(
                whole(strike, &[ahead(reach, rise)]),
                Some(0),
                "{strike:?} {rise}"
            );
            assert_eq!(
                whole(strike, &[ahead(reach + 0.01, rise)]),
                None,
                "{strike:?} {rise}"
            );
        }
    }
}

#[test]
fn the_cosh_reaches_1_5_m_at_every_height() {
    for rise in [0.0, 0.29, -0.29, 0.3, -0.3, 1.0, 1.6, -1.6] {
        assert_eq!(whole(Strike::Cosh, &[ahead(1.5, rise)]), Some(0), "{rise}");
        assert_eq!(whole(Strike::Cosh, &[ahead(1.51, rise)]), None, "{rise}");
    }
}

#[test]
fn the_height_rule_is_the_one_of_the_guards_blow() {
    use crate::body::GUARD_BLOW;
    // Near both ends of the band, within the tolerance of `body` and just
    // beyond it, a slash and a thrust reach in the band exactly where a
    // guard's blow does, and none reaches where his does not.
    let (inside, beyond) = (HEIGHT_TOLERANCE / 2.0, HEIGHT_TOLERANCE * 2.0);
    for side in [1.0, -1.0] {
        for rise in [
            BAND_LOW - inside,
            BAND_LOW - beyond,
            BAND_HIGH + inside,
            BAND_HIGH + beyond,
        ] {
            let rise = side * rise;
            let expected = GUARD_BLOW.on_ground(rise).map(|reach| {
                if reach == BAND_REACH {
                    BAND_REACH
                } else {
                    Strike::Thrust.reach()
                }
            });
            let reaches = |ground| whole(Strike::Thrust, &[ahead(ground, rise)]).is_some();
            let got = [BAND_REACH, Strike::Thrust.reach()]
                .into_iter()
                .rfind(|&ground| reaches(ground));
            assert_eq!(got, expected, "{rise}");
            assert_eq!(reaches(0.5), expected.is_some(), "{rise}");
            assert!(!reaches(Strike::Thrust.reach() + 0.01), "{rise}");
            for strike in [RIGHT, LEFT] {
                assert_eq!(
                    whole(strike, &[ahead(BAND_REACH, rise)]).is_some(),
                    expected.is_some(),
                    "{strike:?} {rise}"
                );
            }
        }
    }
}

#[test]
fn a_target_1_61_m_up_or_down_is_out_of_reach() {
    for strike in ALL {
        for rise in [1.61, -1.61, 2.5] {
            assert_eq!(
                whole(strike, &[ahead(0.5, rise)]),
                None,
                "{strike:?} {rise}"
            );
        }
        assert_eq!(whole(strike, &[ahead(0.5, 1.6)]), Some(0), "{strike:?}");
    }
}

#[test]
fn the_height_rule_compares_the_feet_not_the_eyes() {
    // In a jump the eye is high, but the feet count from the last ground
    // contact: level ground, the thrust keeps its 1.75 m.
    let jumping = eye_at(V3::new(0.0, 2.7, 0.0));
    let target = [ahead(1.75, 0.0)];
    assert_eq!(
        first_hit(Strike::Thrust, 0.0, 1.0, &jumping, &target, &open),
        Some(0)
    );
    // On a 1.5 m crate the guard below is in the band: 1.6 m, not 1.75 m.
    let on_crate = Attacker {
        feet: 1.5,
        ..eye_at(V3::new(0.0, 3.12, 0.0))
    };
    assert_eq!(
        first_hit(Strike::Thrust, 0.0, 1.0, &on_crate, &target, &open),
        None
    );
    let near = [ahead(1.6, 0.0)];
    assert_eq!(
        first_hit(Strike::Thrust, 0.0, 1.0, &on_crate, &near, &open),
        Some(0)
    );
}

/// Plays a cosh pressed `press` metres behind a patrol who walks away at
/// [`PATROL`] while the player follows at `speed`; true when it lands.
fn cosh_behind(speed: f32, press: f32, frames: &[f32]) -> bool {
    let (mut t, mut k) = (0.0, 0);
    while t <= 0.51 {
        let dt = frames[k % frames.len()];
        k += 1;
        let (before, after) = (cosh_phase(t), cosh_phase(t + dt));
        let eye = |t: f32| V3::new(0.0, 0.88, -speed * t);
        let feet = |t: f32| V3::new(0.0, 0.0, -press - PATROL * t);
        let player = Attacker {
            eye_before: eye(t),
            eye: eye(t + dt),
            ..me()
        };
        let patrol = Target {
            feet_before: feet(t),
            ..still(feet(t + dt))
        };
        t += dt;
        if first_hit(Strike::Cosh, before, after, &player, &[patrol], &open).is_some() {
            return true;
        }
    }
    false
}

#[test]
fn the_cosh_behind_a_walking_patrol_lands_from_the_press_distances_of_the_table() {
    // The table of the combat design (4.2): press within 1.18 m standing
    // still, 1.55 m following crouched, 1.87 m walking after him. Each row
    // lands from 0.01 m inside and misses from 0.01 m beyond, at every
    // frame rate: the bodies are judged where they stand at the contact.
    let contact = RAISE + STRIKE;
    for (speed, table) in [(0.0, 1.18), (1.6, 1.55), (3.0, 1.87)] {
        let limit = 1.5 - (PATROL - speed) * contact;
        assert!((limit - table).abs() < 0.005, "{limit} vs {table}");
        for (rate, frames) in rates() {
            let (hit, miss) = (table - 0.01, table + 0.01);
            assert!(
                cosh_behind(speed, hit, &frames),
                "{rate}: {speed} m/s from {hit}"
            );
            assert!(
                !cosh_behind(speed, miss, &frames),
                "{rate}: {speed} m/s from {miss}"
            );
        }
    }
}

/// A view on the ground, `degrees` right of north.
fn heading(degrees: f32) -> V3 {
    let r = degrees.to_radians();
    V3::new(r.sin(), 0.0, -r.cos())
}

/// The blade's lead over a target in phase: negative before the blade
/// reaches the target's bearing, positive once it has passed it.
fn lead(strike: Strike, phase: f32, bearing: f32) -> f32 {
    let side = if strike == RIGHT { 1.0 } else { -1.0 };
    phase - (1.0 - side * bearing / 50.0) / 2.0
}

/// A bearing in degrees, wrapped to -180 to 180.
fn wrapped(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Metres from the player to the still guard of a turning sweep.
const TURNING_GROUND: f32 = 1.2;

/// One slash at a still guard `TURNING_GROUND` away and `bearing` degrees
/// right of north, while the view turns right at `turn` degrees a second
/// from north.
#[derive(Debug, Clone, Copy)]
struct Turning {
    strike: Strike,
    phase: fn(f32) -> f32,
    turn: f32,
    bearing: f32,
}

impl Turning {
    /// The guard's bearing from the view at time `t`.
    fn bearing_at(self, t: f32) -> f32 {
        wrapped(self.bearing - self.turn * t)
    }

    /// Degrees by which the guard's bearing lies beyond the edge of the
    /// arc where the blade stands at phase `edge` (0 or 1), when it stands
    /// there (0.12 s and 0.27 s on both curves).
    fn beyond(self, edge: f32) -> f32 {
        let side = if self.strike == RIGHT { 1.0 } else { -1.0 };
        let (at, sign) = if edge == 0.0 {
            (WIND_UP, side)
        } else {
            (WIND_UP + ARC, -side)
        };
        sign * self.bearing_at(at) - 50.0
    }

    /// The phases at which the blade meets the guard, apart from the rule:
    /// where it passes his bearing while the blade is in its arc (with the
    /// rule's tolerance at its edges), found on a grid of 50 µs, each
    /// crossing placed by straight interpolation; and where it stands at an
    /// edge that his body reaches over (Q72).
    fn crossings(self) -> Vec<f32> {
        let over = |edge: f32| {
            let beyond = self.beyond(edge);
            beyond > 0.0 && beyond <= widening(TURNING_GROUND) + EDGE.to_degrees()
        };
        let gap = |t: f32| lead(self.strike, (self.phase)(t), self.bearing_at(t));
        let tolerance = EDGE / (2.0 * 50.0_f32.to_radians());
        let mut found = Vec::new();
        let step = 5.0e-5;
        // The arc lies between 0.12 s and 0.27 s on both curves.
        let first = 0.11;
        let mut k = 0;
        let mut t = first;
        while t < 0.28 {
            k += 1;
            let next = first + k as f32 * step;
            let (start, end) = (gap(t), gap(next));
            if start < 0.0 && end >= 0.0 {
                let s = start / (start - end);
                let (from, to) = ((self.phase)(t), (self.phase)(next));
                let u = from + s * (to - from);
                // A real crossing lies in the arc, near the bearing it
                // crosses; the jump of a guard behind from -180 to 180
                // degrees is none.
                // Just beyond an edge that his body reaches over, he is met
                // at that edge instead.
                if (-tolerance..=1.0 + tolerance).contains(&u)
                    && self.bearing_at(t + s * step).abs() < 90.0
                    && !(u < 0.0 && over(0.0))
                    && !(u > 1.0 && over(1.0))
                {
                    found.push(u);
                }
            }
            t = next;
        }
        let ends = [0.0, 1.0].into_iter().filter(|&edge| over(edge));
        ends.chain(found).collect()
    }

    /// Plays the slash through frames of `dt` seconds, asking on after a
    /// hit, and returns the phase at the end of every frame that hit.
    fn hits(self, dt: f32) -> Vec<f32> {
        let guards = [still(V3::new(
            TURNING_GROUND * self.bearing.to_radians().sin(),
            0.0,
            -TURNING_GROUND * self.bearing.to_radians().cos(),
        ))];
        let mut found = Vec::new();
        let mut k = 0;
        loop {
            let (t, next) = (k as f32 * dt, (k + 1) as f32 * dt);
            if t > 0.6 {
                return found;
            }
            k += 1;
            let attacker = turned(heading(self.turn * next), self.turn * (next - t));
            let (before, after) = ((self.phase)(t), (self.phase)(next));
            if first_hit(self.strike, before, after, &attacker, &guards, &open).is_some() {
                found.push(after);
            }
        }
    }
}

/// Every scene of the sweep: both cuts, both curves, turns of 0 to 300
/// degrees a second both ways, guards all round the player.
fn turning_scenes(curve: fn(f32) -> f32) -> Vec<Turning> {
    let mut scenes = Vec::new();
    for strike in [RIGHT, LEFT] {
        for step in -12..=12 {
            for b in 0..144 {
                scenes.push(Turning {
                    strike,
                    phase: curve,
                    turn: step as f32 * 25.0,
                    bearing: -180.0 + 0.37 + b as f32 * 2.5,
                });
            }
        }
    }
    scenes
}

#[test]
fn a_turning_view_misses_no_guard_the_blade_crosses_and_hits_none_twice() {
    let (mut crossed, mut entered) = (0, 0);
    let (mut missed, mut twice, mut extra) = (0, 0, 0);
    for scene in turning_scenes(even) {
        let truth = scene.crossings();
        assert!(truth.len() <= 1, "{scene:?}: {truth:?}");
        crossed += truth.len();
        let start = scene.bearing_at(WIND_UP).abs() > 50.0;
        let end = scene.bearing_at(WIND_UP + ARC).abs() > 50.0;
        if !truth.is_empty() && (start || end) {
            entered += 1;
        }
        for fps in [30.0, 60.0, 144.0] {
            let hits = scene.hits(1.0 / fps);
            match (truth.len(), hits.len()) {
                (1, 0) => missed += 1,
                (0, 1) => extra += 1,
                (t, h) if h > t => twice += 1,
                _ => {}
            }
        }
    }
    assert_eq!(
        (missed, twice, extra),
        (0, 0, 0),
        "missed, hit twice, hit without a crossing; of {crossed} crossings"
    );
    // Not empty: about 2600 crossings (2580 on the reference run, with the
    // bodies over an edge of Q72), 1046 of them by a guard whom the view
    // carries into the arc or out of it.
    assert!(
        crossed > 2400 && entered > 900,
        "{crossed} crossed, {entered} entered or left the arc"
    );
}

#[test]
fn on_an_eased_sweep_frame_rates_differ_only_near_the_edges_of_the_arc() {
    // The rule takes the phase as even within a frame. On a curve that is
    // slow at both edges, a guard the turning view carries across an edge
    // of the arc while the blade is there may be judged one way at one
    // frame rate and the other way at another. Every such guard lies
    // within the turn of one frame of that edge when the blade is there.
    let (mut crossed, mut missed, mut twice, mut extra) = (0, 0, 0, 0);
    for scene in turning_scenes(eased) {
        let truth = scene.crossings();
        crossed += truth.len();
        // The edges: where the bearing leaves the arc, and where the body
        // no longer reaches over it, at either end of the sweep.
        let off_edge = [0.0, 1.0]
            .into_iter()
            .flat_map(|edge| {
                let beyond = scene.beyond(edge);
                [beyond.abs(), (beyond - widening(TURNING_GROUND)).abs()]
            })
            .fold(f32::INFINITY, f32::min);
        for fps in [30.0, 60.0, 144.0] {
            let hits = scene.hits(1.0 / fps);
            match (truth.len(), hits.len()) {
                (1, 0) => missed += 1,
                (0, 1) => extra += 1,
                (t, h) if h > t => twice += 1,
                _ => continue,
            }
            assert!(
                off_edge <= scene.turn.abs() / fps,
                "{scene:?} at {fps} fps: {off_edge} degrees off the edge, crossed at {truth:?}, hit at {hits:?}"
            );
        }
    }
    // Nobody twice; the rest are few (80 of 21 600 runs on the reference
    // run, 53 before a body over an edge counted, Q72), each within the
    // bound above.
    assert_eq!(twice, 0, "hit twice");
    assert!(
        crossed > 2400 && missed + extra <= 100,
        "{crossed} crossed, {missed} missed, {extra} hit without a crossing"
    );
}

/// One slash at one guard while the bodies move: the eye and the guard's
/// feet each move at a steady speed on the ground, and the view turns
/// steadily. Positions (x, z) in metres at the press, speeds in metres a
/// second; the view looks north at the press and turns right at `turn`
/// degrees a second.
#[derive(Debug, Clone, Copy)]
struct Moving {
    strike: Strike,
    turn: f64,
    eye: [f64; 2],
    eye_speed: [f64; 2],
    feet: [f64; 2],
    walk: [f64; 2],
}

/// Where the blade met a guard: the time, his distance on the ground then,
/// whether he lay in the arc then (with the rule's tolerance at its edges),
/// and how far, in degrees, from the edge that decides it.
#[derive(Debug, Clone, Copy)]
struct Meeting {
    t: f64,
    ground: f64,
    inside: bool,
    edge: f64,
}

impl Meeting {
    /// How far the meeting lies from the edge of the arc, in degrees, and
    /// from the edge of the reach, in metres.
    fn off_edges(self) -> (f64, f64) {
        (self.edge, (self.ground - f64::from(SLASH_REACH)).abs())
    }
}

impl Moving {
    fn eye_at(self, t: f64) -> [f64; 2] {
        [
            self.eye[0] + self.eye_speed[0] * t,
            self.eye[1] + self.eye_speed[1] * t,
        ]
    }

    fn feet_at(self, t: f64) -> [f64; 2] {
        [
            self.feet[0] + self.walk[0] * t,
            self.feet[1] + self.walk[1] * t,
        ]
    }

    /// The guard's distance on the ground and his bearing, in degrees right
    /// of the view from -180 to 180, from where both stand at `t`.
    fn sight(self, t: f64) -> (f64, f64) {
        let (eye, feet) = (self.eye_at(t), self.feet_at(t));
        let (dx, dz) = (feet[0] - eye[0], feet[1] - eye[1]);
        let world = dx.atan2(-dz).to_degrees();
        let bearing = (world - self.turn * t + 180.0).rem_euclid(360.0) - 180.0;
        (dx.hypot(dz), bearing)
    }

    /// The blade's lead over the guard in degrees at `t`: negative before
    /// it passes him, at an even pace (combat design 4.1).
    fn lead(self, t: f64) -> f64 {
        let side = if self.strike == RIGHT { 1.0 } else { -1.0 };
        let phase = (t - f64::from(WIND_UP)) / f64::from(ARC);
        let blade = side * 50.0 * (1.0 - 2.0 * phase);
        side * (self.sight(t).1 - blade)
    }

    /// Every moment the blade passes the guard's bearing, found on a grid
    /// of 10 µs apart from the rule, each placed by straight interpolation
    /// (the jump of a guard behind from -180 to 180 degrees is none); and
    /// each end of the sweep with his bearing beyond the edge where the
    /// blade then stands, where his body may reach over it (Q72).
    fn meetings(self) -> Vec<Meeting> {
        let tolerance = f64::from(EDGE).to_degrees();
        let step = 1.0e-5;
        let side = if self.strike == RIGHT { 1.0 } else { -1.0 };
        let start = f64::from(WIND_UP);
        let ends = [(start, side), (start + f64::from(ARC), -side)];
        let mut found: Vec<Meeting> = ends
            .into_iter()
            .filter_map(|(t, sign)| {
                let (ground, bearing) = self.sight(t);
                let (beyond, reach) = (sign * bearing - 50.0, widening(ground as f32));
                (beyond > 0.0).then_some(Meeting {
                    t,
                    ground,
                    inside: beyond <= f64::from(reach) + tolerance,
                    edge: (beyond - f64::from(reach)).abs(),
                })
            })
            .collect();
        let mut before = self.lead(0.11);
        for k in 1..=17_000 {
            let t = 0.11 + f64::from(k) * step;
            let lead = self.lead(t);
            if before < 0.0 && lead >= 0.0 {
                let at = t - step * lead / (lead - before);
                let (ground, bearing) = self.sight(at);
                // Beyond the edges of the arc he counts only where his body
                // reaches over them, above.
                if bearing.abs() < 90.0 {
                    found.push(Meeting {
                        t: at,
                        ground,
                        inside: bearing.abs() <= 50.0 + tolerance,
                        edge: (bearing.abs() - 50.0).abs(),
                    });
                }
            }
            before = lead;
        }
        found.sort_by(|a, b| a.t.total_cmp(&b.t));
        found
    }

    /// The meetings inside the arc and the reach of a slash, with the
    /// rule's tolerance at their edges: the blows that land.
    fn crossings(self) -> Vec<Meeting> {
        let tolerance = f64::from(EDGE);
        self.meetings()
            .into_iter()
            .filter(|m| m.inside && m.ground <= f64::from(SLASH_REACH) + tolerance)
            .collect()
    }

    /// Plays the slash through frames of `dt` seconds, asking on after a
    /// hit, and returns the time at the end of every frame that hit.
    fn hits(self, dt: f32) -> Vec<f32> {
        let on_ground = |p: [f64; 2], y: f32| V3::new(p[0] as f32, y, p[1] as f32);
        let mut found = Vec::new();
        for k in 0..=(0.6 / dt) as u32 {
            let (t, next) = (k as f32 * dt, (k + 1) as f32 * dt);
            let (t64, next64) = (f64::from(t), f64::from(next));
            let attacker = Attacker {
                eye_before: on_ground(self.eye_at(t64), 1.62),
                eye: on_ground(self.eye_at(next64), 1.62),
                feet: 0.0,
                facing: heading((self.turn * next64) as f32),
                turn: ((self.turn * f64::from(dt)) as f32).to_radians(),
            };
            let guards = [Target {
                feet_before: on_ground(self.feet_at(t64), 0.0),
                ..still(on_ground(self.feet_at(next64), 0.0))
            }];
            if first_hit(self.strike, even(t), even(next), &attacker, &guards, &open).is_some() {
                found.push(next);
            }
        }
        found
    }
}

/// What a sweep of moving scenes found at 30, 60 and 144 fps.
#[derive(Debug, Default)]
struct Tally {
    crossed: usize,
    missed: usize,
    extra: usize,
    twice: usize,
    /// Runs judged unlike the reference whose guard ran faster than the
    /// blade in that frame: he can pass it and back within one frame.
    outrun: usize,
    /// Runs judged unlike the reference with the meeting near an edge: the
    /// largest distance from the arc's edge, in degrees and in parts of the
    /// guard's change of bearing in that frame, and from the reach's edge,
    /// in metres and in parts of his movement in that frame.
    near_edge: usize,
    worst_arc: (f64, f64),
    worst_reach: (f64, f64),
    /// Runs judged unlike the reference that neither explains.
    unexplained: Vec<String>,
}

impl Moving {
    /// The frame of `dt` seconds that holds the time `t`.
    fn frame_of(t: f64, dt: f64) -> (f64, f64) {
        let start = (t / dt).floor() * dt;
        (start, start + dt)
    }

    /// Whether the blade's lead over the guard both rises and falls within
    /// the frame from `start` to `end`: then the guard's bearing runs
    /// faster than the blade there.
    fn outruns(self, (start, end): (f64, f64)) -> bool {
        let steps: Vec<f64> = (0..=100)
            .map(|k| self.lead(start + (end - start) * f64::from(k) / 100.0))
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        steps.iter().any(|d| *d > 0.0) && steps.iter().any(|d| *d < 0.0)
    }

    /// How far the guard's bearing (degrees) and his distance (metres)
    /// change through the frame from `start` to `end`.
    fn change(self, (start, end): (f64, f64)) -> (f64, f64) {
        let (a, b) = (self.sight(start), self.sight(end));
        let turn = (b.1 - a.1 + 180.0).rem_euclid(360.0) - 180.0;
        (turn.abs(), (b.0 - a.0).abs())
    }
}

fn sweep_moving(scenes: &[Moving]) -> Tally {
    let mut tally = Tally::default();
    for scene in scenes {
        let truth = scene.crossings();
        tally.crossed += truth.len();
        for fps in [30.0, 60.0, 144.0] {
            let hits = scene.hits(1.0 / fps);
            match (truth.len(), hits.len()) {
                (t, 0) if t > 0 => tally.missed += 1,
                (0, h) if h > 0 => tally.extra += 1,
                (t, h) if h > t => tally.twice += 1,
                _ => continue,
            }
            let dt = 1.0 / f64::from(fps);
            // The frames that matter: those of the reference's meetings and
            // those the rule hit in.
            let frames: Vec<(f64, f64)> = scene
                .meetings()
                .iter()
                .map(|m| Moving::frame_of(m.t, dt))
                .chain(hits.iter().map(|&h| (f64::from(h) - dt, f64::from(h))))
                .collect();
            if frames.iter().any(|&f| scene.outruns(f)) {
                tally.outrun += 1;
                continue;
            }
            // Otherwise a meeting near an edge: within the guard's change of
            // bearing in that frame of the arc's edge, or within his
            // movement in that frame of the reach's edge.
            let near = scene
                .meetings()
                .into_iter()
                .map(|m| {
                    let (turn, walk) = scene.change(Moving::frame_of(m.t, dt));
                    let (arc, reach) = m.off_edges();
                    (arc / turn, reach / walk, arc, reach)
                })
                .min_by(|a, b| a.0.min(a.1).total_cmp(&b.0.min(b.1)))
                .filter(|n| n.0.min(n.1) <= 1.0);
            if let Some((arc_part, reach_part, arc, reach)) = near {
                tally.near_edge += 1;
                if arc_part <= reach_part {
                    tally.worst_arc.0 = tally.worst_arc.0.max(arc);
                    tally.worst_arc.1 = tally.worst_arc.1.max(arc_part);
                } else {
                    tally.worst_reach.0 = tally.worst_reach.0.max(reach);
                    tally.worst_reach.1 = tally.worst_reach.1.max(reach_part);
                }
            } else {
                tally
                    .unexplained
                    .push(format!("{scene:?} {fps} fps: {truth:?} {hits:?}"));
            }
        }
    }
    tally
}

/// A patrol walking across the view at 1.4 m/s, either way, on rows 0.6
/// to 1.4 m ahead of a still player; both cuts.
fn patrols() -> Vec<Moving> {
    let mut scenes = Vec::new();
    for strike in [RIGHT, LEFT] {
        for way in [1.0, -1.0] {
            for row in [0.6, 0.8, 1.0, 1.2, 1.4] {
                for k in 0..=160 {
                    scenes.push(Moving {
                        strike,
                        turn: 0.0,
                        eye: [0.0, 0.0],
                        eye_speed: [0.0, 0.0],
                        feet: [-2.0 + f64::from(k) * 0.025, -row],
                        walk: [way * f64::from(PATROL), 0.0],
                    });
                }
            }
        }
    }
    scenes
}

#[test]
fn a_patrol_walking_across_is_hit_as_the_reference_finds_at_30_60_and_144_fps() {
    let tally = sweep_moving(&patrols());
    assert_eq!(
        (tally.missed, tally.extra, tally.twice),
        (0, 0, 0),
        "{tally:?}"
    );
    assert!(tally.crossed > 1000, "{tally:?}");
}

#[test]
fn the_two_movers_of_the_review_are_hit_at_30_60_and_144_fps() {
    // A right-to-left cut. A guard 1.2 m away at 37.66 degrees left walks
    // west at 1.4 m/s; or the player strafes west at 3 m/s past a guard
    // 1.0 m away at 36.36 degrees left. Each stands there with the blade in
    // the middle of the arc.
    let middle = 0.195;
    for (eye_speed, walk, bearing, ground) in [
        ([0.0, 0.0], [-1.4, 0.0], -37.66_f64, 1.2),
        ([-3.0, 0.0], [0.0, 0.0], -36.36, 1.0),
    ] {
        let b = bearing.to_radians();
        let scene = Moving {
            strike: RIGHT,
            turn: 0.0,
            eye: [-eye_speed[0] * middle, 0.0],
            eye_speed,
            feet: [ground * b.sin() - walk[0] * middle, -ground * b.cos()],
            walk,
        };
        assert_eq!(scene.crossings().len(), 1, "{scene:?}");
        for fps in [30.0, 60.0, 144.0] {
            assert_eq!(scene.hits(1.0 / fps).len(), 1, "{scene:?} at {fps} fps");
        }
    }
}

/// A still guard in rows 0.6 to 1.4 m ahead while the player strafes at
/// 3 m/s, either way; both cuts.
fn strafes() -> Vec<Moving> {
    patrols()
        .into_iter()
        .map(|scene| Moving {
            eye_speed: [-scene.walk[0] / f64::from(PATROL) * 3.0, 0.0],
            walk: [0.0, 0.0],
            ..scene
        })
        .collect()
}

#[test]
fn a_strafing_player_hits_as_the_reference_finds_at_30_60_and_144_fps() {
    let tally = sweep_moving(&strafes());
    assert_eq!(
        (tally.missed, tally.extra, tally.twice),
        (0, 0, 0),
        "{tally:?}"
    );
    assert!(tally.crossed > 1000, "{tally:?}");
}

/// A still guard from 60 degrees right to 60 degrees left, 0.7 to 1.55 m
/// away, while the eye moves at 4 m/s in one of eight directions (the step
/// of the view of D17); both cuts.
fn moving_eyes() -> Vec<Moving> {
    let mut scenes = Vec::new();
    for strike in [RIGHT, LEFT] {
        for way in 0..8 {
            let w = f64::from(way) * std::f64::consts::FRAC_PI_4;
            for b in -20..=20 {
                let b = f64::from(b * 3).to_radians();
                for ground in [0.7, 1.0, 1.3, 1.55] {
                    scenes.push(Moving {
                        strike,
                        turn: 0.0,
                        // The eye passes its spot at the press when the
                        // blade is in the middle of the arc.
                        eye: [-4.0 * w.sin() * 0.195, 4.0 * w.cos() * 0.195],
                        eye_speed: [4.0 * w.sin(), -4.0 * w.cos()],
                        feet: [ground * b.sin(), -ground * b.cos()],
                        walk: [0.0, 0.0],
                    });
                }
            }
        }
    }
    scenes
}

#[test]
fn an_eye_that_moves_during_the_blow_hits_as_the_reference_finds() {
    let tally = sweep_moving(&moving_eyes());
    assert_eq!(
        (tally.missed, tally.extra, tally.twice),
        (0, 0, 0),
        "{tally:?}"
    );
    assert!(tally.crossed > 1000, "{tally:?}");
}

/// Random scenes with all three at once: a patrol walking at 1.4 m/s, a
/// player strafing at up to 3 m/s and an eye moving at up to 4 m/s on top,
/// with a view that holds still or turns at up to 300 degrees a second
/// either way. Each guard stands 0.5 to 1.7 m away and 70 degrees right to
/// 70 degrees left of the view when the blade is in the middle of the arc.
fn all_at_once(turning: bool) -> Vec<Moving> {
    let mut rng = SplitMix64::new(if turning { 1067 } else { 67 });
    let mut direction = || f64::from(rng.range_f32(-180.0, 180.0)).to_radians();
    let mut scenes = Vec::new();
    for k in 0..4000 {
        let (strafe, step, walk) = (direction(), direction(), direction());
        let (b, rest) = (direction() * 70.0 / 180.0, direction());
        let ground = 1.1 + 0.6 * rest.sin();
        let turn = if turning { 300.0 * rest.cos() } else { 0.0 };
        let eye_speed = [
            3.0 * strafe.cos() + 4.0 * step.cos(),
            3.0 * strafe.sin() + 4.0 * step.sin(),
        ];
        let walk = [1.4 * walk.cos(), 1.4 * walk.sin()];
        // At the middle of the arc the eye is at the origin and the view
        // has turned by turn * 0.195 s.
        let middle = 0.195;
        let world = b + (turn * middle).to_radians();
        let feet = [ground * world.sin(), -ground * world.cos()];
        scenes.push(Moving {
            strike: if k % 2 == 0 { RIGHT } else { LEFT },
            turn,
            eye: [-eye_speed[0] * middle, -eye_speed[1] * middle],
            eye_speed,
            feet: [feet[0] - walk[0] * middle, feet[1] - walk[1] * middle],
            walk,
        });
    }
    scenes
}

#[test]
fn a_patrol_a_strafe_and_a_moving_eye_together_hit_as_the_reference_finds() {
    for turning in [false, true] {
        let tally = sweep_moving(&all_at_once(turning));
        // Every run judged unlike the reference is explained: the guard
        // outran the blade within a frame, or the meeting lay within a
        // tenth of his change of bearing in that frame of the arc's edge,
        // or within a hundredth of his movement in that frame of the
        // reach's edge (4.6 % and 0.3 % on the reference run).
        assert!(tally.unexplained.is_empty(), "turning {turning}: {tally:?}");
        assert!(
            tally.worst_arc.1 <= 0.1 && tally.worst_reach.1 <= 0.01,
            "turning {turning}: {tally:?}"
        );
        // Few: 7 of 24 000 runs on the reference run (4 before a close
        // body reached at most 30 degrees, 18 before a body over an edge
        // was judged from where it stands, Q72); nobody twice.
        assert!(
            tally.outrun + tally.near_edge <= 30 && tally.twice == 0 && tally.crossed > 2000,
            "turning {turning}: {tally:?}"
        );
    }
}

#[test]
fn a_body_lies_in_the_arc_by_its_centre_or_its_rim() {
    // Q72, the one rule the blow and the view step share: a body counts
    // while any part of it lies in the arc. It reaches asin(0.3 m / d)
    // beyond its centre, and never more than at two radii (30°).
    for (ground, margin) in [
        (0.0, 30.0),
        (0.3, 30.0),
        (0.6, 30.0),
        (1.0, 17.457_6),
        (1.5, 11.536_96),
    ] {
        assert!(
            (super::widening(ground).to_degrees() - margin).abs() < 1e-3,
            "{ground} m"
        );
        for strike in [RIGHT, LEFT, Strike::Thrust, Strike::Cosh] {
            let rim = strike.half_arc() + margin;
            for side in [1.0, -1.0] {
                let inside = (side * (rim - 0.01)).to_radians();
                let outside = (side * (rim + 0.01)).to_radians();
                assert!(strike.body_in_arc(inside, ground), "{strike:?} {ground} m");
                assert!(
                    !strike.body_in_arc(outside, ground),
                    "{strike:?} {ground} m"
                );
            }
            // A bearing counted on past a full circle is the same bearing.
            assert!(strike.body_in_arc(TAU, ground), "{strike:?}");
            assert!(!strike.body_in_arc(PI, ground), "{strike:?}");
        }
    }
}

#[test]
fn a_blow_tells_the_moment_of_its_contact_in_the_frame() {
    // A slash meets a guard straight ahead where its blade passes his
    // bearing; the moment is that phase's place in the frame.
    let one = [guard(0.0, 1.0)];
    let pass = passage(RIGHT, 0.0);
    let (index, s) = first_hit_at(RIGHT, pass - 0.5, pass + 0.5, &me(), &one, &open).unwrap();
    assert_eq!(index, 0);
    close(s, 0.5);
    let (_, s) = first_hit_at(RIGHT, pass - 0.25, pass + 0.75, &me(), &one, &open).unwrap();
    close(s, 0.25);
    // A thrust and a cosh meet him at their contact.
    for strike in [Strike::Thrust, Strike::Cosh] {
        let (index, s) = first_hit_at(strike, 0.2, 1.8, &me(), &one, &open).unwrap();
        assert_eq!(index, 0);
        close(s, 0.5);
    }
    // No hit, no moment; and the index agrees with the plain rule.
    assert_eq!(first_hit_at(RIGHT, -1.0, 2.0, &me(), &[], &open), None);
    assert_eq!(whole(LEFT, &one), Some(0));
}
