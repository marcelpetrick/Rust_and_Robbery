// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the arc of a blow: the same first target at any frame rate,
//! reach and arc with their edges, the height rule, walls, and who is never
//! in the arc.

use super::*;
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
        eye: V3::new(0.0, 1.62, 0.0),
        feet: 0.0,
        facing: V3::FORWARD,
    }
}

/// A body `ground` metres away, `bearing` degrees right of the view.
fn at(kind: Kind, bearing: f32, ground: f32) -> Target {
    let b = bearing.to_radians();
    Target {
        feet: V3::new(ground * b.sin(), 0.0, -ground * b.cos()),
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
    Target {
        feet: V3::new(0.0, rise, -ground),
        ..guard(0.0, 0.0)
    }
}

fn open(_: V3, _: V3) -> bool {
    true
}

/// The whole blow in one long step.
fn whole(strike: Strike, targets: &[Target]) -> Option<usize> {
    first_hit(strike, -1.0, 2.0, &me(), targets, &open)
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

/// Steps a blow through frames of the given lengths, repeated, and returns
/// the target hit with the phases of the frame that hit it.
fn play(
    strike: Strike,
    frames: &[f32],
    phase: fn(f32) -> f32,
    targets: &[Target],
) -> Option<(usize, f32, f32)> {
    let (mut t, mut k) = (0.0, 0);
    while t <= 0.6 {
        let dt = frames[k % frames.len()];
        k += 1;
        let (before, after) = (phase(t), phase(t + dt));
        t += dt;
        if let Some(i) = first_hit(strike, before, after, &me(), targets, &open) {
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
        (RIGHT, &[(-45.0, 0.65), (-44.5, 1.55), (0.0, 1.65)], 1),
        (RIGHT, &[(-10.0, 1.0), (50.0, 1.0)], 1),
        (LEFT, &[(10.0, 1.0), (-50.0, 1.0)], 1),
        (RIGHT, &[(-50.0, 1.0)], 0),
    ];
    for (strike, spots, expected) in scenes {
        let guards: Vec<Target> = spots.iter().map(|&(b, d)| guard(b, d)).collect();
        let u = passage(strike, spots[expected].0);
        for (rate, frames) in rates() {
            for (curve, phase) in [("even", even as fn(f32) -> f32), ("eased", eased)] {
                let (hit, before, after) = play(strike, &frames, phase, &guards)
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
        let expected = whole(strike, &targets);
        if expected.is_some() {
            hits += 1;
        } else {
            misses += 1;
        }
        let curves: [fn(f32) -> f32; 2] = match strike {
            Strike::Slash { .. } => [even, eased],
            Strike::Thrust | Strike::Cosh => [cosh_phase, cosh_phase],
        };
        for (rate, frames) in rates() {
            for phase in curves {
                let got = play(strike, &frames, phase, &targets).map(|h| h.0);
                assert_eq!(
                    got, expected,
                    "scene {scene} {strike:?} {rate}: {targets:?}"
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

#[test]
fn a_guard_outside_the_arc_is_not_hit() {
    for strike in ALL {
        let half = strike.half_arc();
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
        let half = strike.half_arc();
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
fn a_sweep_passes_a_dummy_while_a_guard_stands_in_the_arc() {
    let guarded = [dummy(10.0, 1.0), guard(-30.0, 1.3)];
    for (rate, frames) in rates() {
        let right = play(RIGHT, &frames, even, &guarded).map(|h| h.0);
        assert_eq!(right, Some(1), "{rate}: the blade passes the dummy first");
        let left = play(LEFT, &frames, even, &guarded).map(|h| h.0);
        assert_eq!(left, Some(1), "{rate}: the guard comes first");
        let alone = play(RIGHT, &frames, even, &guarded[..1]).map(|h| h.0);
        assert_eq!(alone, Some(0), "{rate}: no guard, the dummy");
    }
    let mut down = guard(-30.0, 1.0);
    down.state = State::Down;
    for no_guard in [guard(-55.0, 1.0), guard(-30.0, 1.7), down] {
        assert_eq!(
            whole(RIGHT, &[dummy(10.0, 1.0), no_guard]),
            Some(0),
            "{no_guard:?}"
        );
    }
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
        feet: V3::new(0.2, 0.45, -1.2),
        eye: 0.25,
        chest: 0.2,
        ..guard(0.0, 0.0)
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
        let attacker = Attacker { facing, ..me() };
        let inside = [Target {
            feet: V3::new(0.0, 0.0, 0.0),
            ..guard(0.0, 0.0)
        }];
        let hit =
            |strike, before, after| first_hit(strike, before, after, &attacker, &inside, &open);
        assert_eq!(hit(RIGHT, 0.4, 0.5), Some(0), "{facing:?}");
        assert_eq!(hit(RIGHT, 0.5, 0.6), None, "{facing:?}");
        assert_eq!(hit(LEFT, 0.45, 0.55), Some(0), "{facing:?}");
        assert_eq!(hit(Strike::Thrust, 0.9, 1.1), Some(0), "{facing:?}");
        assert_eq!(hit(Strike::Cosh, 0.9, 1.1), Some(0), "{facing:?}");
    }
}

#[test]
fn the_bearing_follows_the_view_on_the_ground() {
    // Looking east and down: east is straight ahead, south (+z) is right.
    let attacker = Attacker {
        eye: V3::new(2.0, 1.62, 3.0),
        feet: 0.0,
        facing: V3::new(1.0, -0.5, 0.0),
    };
    let b = 40.0_f32.to_radians();
    let east = Target {
        feet: V3::new(3.2, 0.0, 3.0),
        ..guard(0.0, 0.0)
    };
    let right_40 = Target {
        feet: V3::new(2.0 + 1.2 * b.cos(), 0.0, 3.0 + 1.2 * b.sin()),
        ..east
    };
    let north = Target {
        feet: V3::new(2.0, 0.0, 2.0),
        ..east
    };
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
    let jumping = Attacker {
        eye: V3::new(0.0, 2.7, 0.0),
        ..me()
    };
    let target = [ahead(1.75, 0.0)];
    assert_eq!(
        first_hit(Strike::Thrust, 0.0, 1.0, &jumping, &target, &open),
        Some(0)
    );
    // On a 1.5 m crate the guard below is in the band: 1.6 m, not 1.75 m.
    let on_crate = Attacker {
        eye: V3::new(0.0, 3.12, 0.0),
        feet: 1.5,
        ..me()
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
        t += dt;
        let player = Attacker {
            eye: V3::new(0.0, 0.88, -speed * t),
            feet: 0.0,
            facing: V3::FORWARD,
        };
        let patrol = Target {
            feet: V3::new(0.0, 0.0, -press - PATROL * t),
            ..guard(0.0, 0.0)
        };
        if first_hit(Strike::Cosh, before, after, &player, &[patrol], &open).is_some() {
            return true;
        }
    }
    false
}

#[test]
fn the_cosh_behind_a_walking_patrol_lands_within_one_frame_of_the_table() {
    // The table of the combat design (4.2): press within 1.18 m standing
    // still, 1.55 m following crouched, 1.87 m walking after him.
    let contact = RAISE + STRIKE;
    for (speed, table) in [(0.0, 1.18), (1.6, 1.55), (3.0, 1.87)] {
        let limit = 1.5 - (PATROL - speed) * contact;
        assert!((limit - table).abs() < 0.005, "{limit} vs {table}");
        for (rate, frames) in rates() {
            // The rule judges the bodies where they stand at the end of the
            // frame in which the blow lands: up to one frame after contact.
            let late = frames.iter().copied().fold(0.0, f32::max);
            let drift = (PATROL - speed) * late;
            let hit = limit - 0.01 - drift.max(0.0);
            let miss = limit + 0.01 - drift.min(0.0);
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

#[test]
fn tmp_literal_table() {
    for (speed, table) in [(0.0, 1.18), (1.6, 1.55), (3.0, 1.87)] {
        for (rate, frames) in rates() {
            let inside = cosh_behind(speed, table - 0.01, &frames);
            let beyond = cosh_behind(speed, table + 0.01, &frames);
            println!("LITERAL speed {speed} table {table} {rate}: hit at -0.01 {inside}, hit at +0.01 {beyond}");
        }
    }
}
