// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the guard brain. Each state-diagram edge has at least one test.

use super::*;
use crate::bow;
use crate::math::tests::{close, close_v};
use crate::stealth::NoiseKind;

const DT: f32 = 0.1;

fn guard() -> Guard {
    Guard::new(GuardId(1), V3::ZERO, Vec::new(), 7)
}

fn guard_in(state: AwarenessState, last_known: Option<V3>) -> Guard {
    Guard {
        state,
        suspicion: 1.0,
        last_known,
        ..guard()
    }
}

fn seeing(pos: V3, visibility: f32) -> Perception {
    Perception {
        player_pos: pos,
        player_visibility: visibility,
        line_of_sight: true,
        ..Perception::default()
    }
}

fn hearing(pos: V3, loudness: f32) -> Perception {
    Perception {
        noises: vec![NoiseEvent {
            pos,
            loudness,
            kind: NoiseKind::Door,
        }],
        ..Perception::default()
    }
}

fn quiet() -> Perception {
    Perception::default()
}

fn ahead(d: f32) -> V3 {
    V3::new(0.0, 0.0, -d)
}

fn run(g: &mut Guard, p: &Perception, ticks: usize, dt: f32) -> Vec<GuardOutput> {
    (0..ticks).map(|_| tick(g, p, dt)).collect()
}

fn is_kind(bark: Option<Bark>, kind: fn(u8) -> Bark) -> bool {
    bark.is_some_and(|b| b == kind(b.variant()))
}

// ---- basics ---------------------------------------------------------------

#[test]
fn defaults() {
    let p = GuardParams::default();
    close(p.view_distance, 18.0);
    close(p.fov_deg, 110.0);
    close(p.hearing_threshold, 0.12);
    close(p.suspicion_rise, 1.2);
    close(p.suspicion_decay, 0.08);
    close(p.reaction_delay, 0.6);
    close(p.search_duration, 25.0);
    close(p.alert_call_radius, 15.0);
    close(p.walk_speed, 1.4);
    close(p.run_speed, 3.8);
    close(p.patrol_wait, 2.0);
    let g = Guard::new(GuardId(4), V3::new(1.0, 2.0, 3.0), vec![V3::ZERO], 9);
    assert_eq!(g.id, GuardId(4));
    assert_eq!(g.pos, V3::new(1.0, 2.0, 3.0));
    assert_eq!(g.facing, V3::FORWARD);
    assert_eq!(g.state, AwarenessState::Routine);
    assert_eq!(g.last_known, None);
    assert_eq!(g.rng, SplitMix64::new(9));
    assert_eq!(AwarenessState::default(), AwarenessState::Routine);
}

#[test]
fn state_helpers() {
    use AwarenessState as S;
    let all = [
        S::Routine,
        S::Suspicious,
        S::Investigating,
        S::Alerted,
        S::Pursuit,
        S::Searching,
        S::Guarded,
        S::Unconscious,
        S::Dead,
    ];
    let incap: Vec<bool> = all.iter().map(|s| s.is_incapacitated()).collect();
    let alert: Vec<bool> = all.iter().map(|s| s.is_alert()).collect();
    assert_eq!(
        incap,
        [false, false, false, false, false, false, false, true, true]
    );
    assert_eq!(
        alert,
        [false, false, false, true, true, true, false, false, false]
    );
}

// ---- vision ---------------------------------------------------------------

#[test]
fn sight_scales_with_visibility_and_distance() {
    let g = guard();
    close(sees_player(&g, &seeing(ahead(9.0), 0.5)), 0.5);
    close(sees_player(&g, &seeing(ahead(1.8), 1.0)), 1.0);
    close(sees_player(&g, &seeing(ahead(16.2), 0.1)), 0.02);
    // Visibility above 1 is clamped before scaling.
    close(sees_player(&g, &seeing(ahead(13.5), 3.0)), 0.5);
    close(sees_player(&g, &seeing(ahead(9.0), 0.0)), 0.0);
}

#[test]
fn no_sight_without_line_of_sight_or_beyond_range() {
    let g = guard();
    let mut p = seeing(ahead(2.0), 1.0);
    p.line_of_sight = false;
    close(sees_player(&g, &p), 0.0);
    close(sees_player(&g, &seeing(ahead(18.5), 1.0)), 0.0);
    assert!(sees_player(&g, &seeing(ahead(17.9), 1.0)) > 0.0);
}

#[test]
fn view_cone_edges() {
    let g = guard();
    let at_angle = |deg: f32| {
        let r = deg.to_radians();
        V3::new(r.sin() * 5.0, 0.0, -r.cos() * 5.0)
    };
    assert!(sees_player(&g, &seeing(at_angle(54.0), 1.0)) > 0.0);
    assert!(sees_player(&g, &seeing(at_angle(-54.0), 1.0)) > 0.0);
    close(sees_player(&g, &seeing(at_angle(56.0), 1.0)), 0.0);
    close(sees_player(&g, &seeing(ahead(-5.0), 1.0)), 0.0);
    // An unnormalised facing vector works the same.
    let long_facing = Guard {
        facing: V3::new(0.0, 0.0, -10.0),
        ..guard()
    };
    close(sees_player(&long_facing, &seeing(ahead(9.0), 0.5)), 0.5);
}

// ---- incapacitation -------------------------------------------------------

#[test]
fn incapacitated_guards_ignore_everything() {
    let everything = Perception {
        noises: vec![NoiseEvent::new(NoiseKind::Shout, V3::ZERO)],
        allies_calling: vec![V3::ZERO],
        bodies_seen: vec![ahead(1.0)],
        ..seeing(ahead(1.0), 1.0)
    };
    for state in [AwarenessState::Unconscious, AwarenessState::Dead] {
        let mut g = Guard { state, ..guard() };
        let before = g.clone();
        let outs = run(&mut g, &everything, 5, DT);
        assert!(outs.iter().all(|o| *o == GuardOutput::default()));
        assert_eq!(g, before);
    }
}

// ---- routine and patrol ---------------------------------------------------

#[test]
fn patrol_walks_waits_and_loops() {
    let a = V3::new(0.0, 0.0, -5.0);
    let b = V3::new(5.0, 0.0, -5.0);
    let mut g = Guard::new(GuardId(1), V3::ZERO, vec![a, b], 1);
    let out = tick(&mut g, &quiet(), 0.5);
    assert_eq!(out.desired_move, Some(a));
    close(out.speed, 1.4);
    // Arrive (a different height still counts) and wait 2 s.
    g.pos = V3::new(0.0, 1.7, -5.0);
    let outs = run(&mut g, &quiet(), 3, 0.5);
    assert!(outs.iter().all(|o| o.desired_move.is_none()));
    assert_eq!(g.patrol_index, 0);
    tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.patrol_index, 1);
    close(g.wait_timer, 0.0);
    assert_eq!(tick(&mut g, &quiet(), 0.5).desired_move, Some(b));
    g.pos = b;
    run(&mut g, &quiet(), 4, 0.5);
    assert_eq!(g.patrol_index, 0);
}

#[test]
fn empty_patrol_stands_still_and_bad_index_wraps() {
    let mut g = guard();
    assert_eq!(tick(&mut g, &quiet(), DT), GuardOutput::default());
    let mut g = Guard {
        patrol_index: 5,
        ..Guard::new(GuardId(1), V3::ZERO, vec![ahead(1.0), ahead(9.0)], 1)
    };
    assert_eq!(tick(&mut g, &quiet(), DT).desired_move, Some(ahead(9.0)));
}

#[test]
fn the_largest_patrol_index_moves_on_to_the_first_point() {
    // A loaded save may hold any index; the largest points at the last of
    // two points, and the next one is the first.
    let mut g = Guard {
        patrol_index: usize::MAX,
        ..Guard::new(GuardId(1), ahead(9.0), vec![ahead(1.0), ahead(9.0)], 1)
    };
    run(&mut g, &quiet(), 6, 0.5);
    assert_eq!(g.patrol_index, 0);
    assert_eq!(tick(&mut g, &quiet(), DT).desired_move, Some(ahead(1.0)));
}

// ---- sight-driven escalation ---------------------------------------------

#[test]
fn close_lit_sighting_escalates_within_a_second() {
    let mut g = guard();
    let outs = run(&mut g, &seeing(ahead(3.0), 0.9), 10, DT);
    assert_eq!(g.state, AwarenessState::Alerted);
    let alert_tick = outs.iter().position(|o| o.shout_alert).unwrap();
    assert!(alert_tick <= 9, "alerted at tick {alert_tick}");
    assert!(is_kind(outs[alert_tick].bark, Bark::Alerted));
    assert!(outs.iter().any(|o| is_kind(o.bark, Bark::Suspicious)));
    assert!(outs.iter().any(|o| is_kind(o.bark, Bark::Investigating)));
    assert_eq!(g.last_known, Some(ahead(3.0)));
}

#[test]
fn far_dark_sighting_builds_slowly() {
    let mut g = guard();
    run(&mut g, &seeing(ahead(15.0), 0.1), 50, DT);
    assert_eq!(g.state, AwarenessState::Routine);
    assert!((g.suspicion - 0.2).abs() < 1.0e-3, "{}", g.suspicion);
}

// ---- hearing --------------------------------------------------------------

#[test]
fn quiet_noise_makes_suspicious_but_not_alerted() {
    let mut g = guard();
    let out = tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.12), DT);
    assert_eq!(g.state, AwarenessState::Suspicious);
    close(g.suspicion, 0.35);
    assert!(is_kind(out.bark, Bark::Suspicious));
    assert!(!out.shout_alert);
    assert_eq!(out.face, g.last_known);
}

#[test]
fn noise_below_threshold_is_ignored() {
    let mut g = guard();
    let out = tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.11), DT);
    assert_eq!(g.state, AwarenessState::Routine);
    close(g.suspicion, 0.0);
    assert_eq!(out, GuardOutput::default());
    assert_eq!(g.last_known, None);
}

#[test]
fn loud_noise_sends_guard_to_investigate() {
    let mut g = guard();
    let src = V3::new(3.0, 0.0, 0.0);
    let out = tick(&mut g, &hearing(src, 0.3), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.suspicion, 0.875);
    assert!(is_kind(out.bark, Bark::Investigating));
    let target = out.desired_move.unwrap();
    assert!(target.distance(src) <= 1.05 + 1.0e-5);
    close(out.speed, 1.4);
}

#[test]
fn noises_alone_never_confirm_a_threat() {
    let mut g = guard();
    let outs = run(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 2.0), 50, DT);
    assert!(outs.iter().all(|o| !o.shout_alert));
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.suspicion, NOISE_SUSPICION_CAP);
}

#[test]
fn heard_position_error_shrinks_with_loudness() {
    let src = V3::new(3.0, 0.0, 0.0);
    for seed in 0..20 {
        let mut g = Guard::new(GuardId(1), V3::ZERO, Vec::new(), seed);
        tick(&mut g, &hearing(src, 0.12), DT);
        let lk = g.last_known.unwrap();
        assert!(lk.distance(src) <= 1.32 + 1.0e-5);
        close(lk.y, 0.0);
    }
    let mut g = guard();
    tick(&mut g, &hearing(src, 1.0), DT);
    close_v(g.last_known.unwrap(), src);
}

#[test]
fn loudest_noise_wins() {
    let mut g = guard();
    let p = Perception {
        noises: vec![
            NoiseEvent {
                pos: V3::new(-5.0, 0.0, 0.0),
                loudness: 0.5,
                kind: NoiseKind::Thrown,
            },
            NoiseEvent {
                pos: V3::new(5.0, 0.0, 0.0),
                loudness: 1.5,
                kind: NoiseKind::BodyDrop,
            },
        ],
        ..Perception::default()
    };
    tick(&mut g, &p, DT);
    close_v(g.last_known.unwrap(), V3::new(5.0, 0.0, 0.0));
}

// ---- suspicious -----------------------------------------------------------

#[test]
fn suspicion_decays_back_to_routine() {
    let mut g = guard();
    tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.12), DT);
    let outs = run(&mut g, &quiet(), 6, 0.5);
    assert_eq!(g.state, AwarenessState::Suspicious);
    for o in &outs {
        assert_eq!(o.face, g.last_known);
        assert_eq!(o.bark, None);
    }
    close(g.suspicion, 0.11);
    let out = tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Routine);
    assert!(is_kind(out.bark, Bark::BackToRoutine));
    close(g.suspicion, 0.0);
    assert_eq!(g.last_known, None);
}

#[test]
fn second_noise_turns_suspicion_into_investigation() {
    let mut g = guard();
    let p = hearing(V3::new(3.0, 0.0, 0.0), 0.12);
    tick(&mut g, &p, DT);
    let out = tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.suspicion, 0.7);
    assert!(is_kind(out.bark, Bark::Investigating));
}

// ---- investigating --------------------------------------------------------

#[test]
fn investigation_looks_around_then_gives_up() {
    let mut g = guard();
    tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.3), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    let walking = tick(&mut g, &quiet(), 0.5);
    assert_eq!(walking.desired_move, g.last_known);
    g.pos = g.last_known.unwrap();
    let outs = run(&mut g, &quiet(), 7, 0.5);
    assert!(outs.iter().all(|o| *o == GuardOutput::default()));
    assert_eq!(g.state, AwarenessState::Investigating);
    let out = tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Routine);
    assert!(is_kind(out.bark, Bark::SearchGiveUp));
    close(g.suspicion, 0.0);
    assert_eq!(g.last_known, None);
}

#[test]
fn new_noise_restarts_the_look_around() {
    let mut g = guard();
    tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.3), DT);
    g.pos = g.last_known.unwrap();
    run(&mut g, &quiet(), 6, 0.5);
    close(g.wait_timer, 3.0);
    // A loud noise right here: exact position, so the guard stays put.
    let here = g.pos;
    tick(&mut g, &hearing(here, 1.0), 0.5);
    close(g.wait_timer, 0.5);
    run(&mut g, &quiet(), 6, 0.5);
    assert_eq!(g.state, AwarenessState::Investigating);
    tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Routine);
}

#[test]
fn unreachable_investigation_still_ends() {
    // The spot is on a roof the guard can never reach.
    let mut g = guard_in(AwarenessState::Investigating, Some(V3::new(30.0, 0.0, 0.0)));
    g.suspicion = 0.7;
    g.params.search_duration = 1.0;
    let walking = tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert_eq!(walking.desired_move, Some(V3::new(30.0, 0.0, 0.0)));
    // 0.75 s in: still going.
    let walking = tick(&mut g, &quiet(), 0.25);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert!(walking.desired_move.is_some());
    // Exactly 1.0 s in: gives up.
    let out = tick(&mut g, &quiet(), 0.25);
    assert_eq!(g.state, AwarenessState::Routine);
    assert!(is_kind(out.bark, Bark::SearchGiveUp));
    assert_eq!(g.last_known, None);
}

#[test]
fn investigation_without_target_looks_around_where_it_stands() {
    let mut g = guard_in(AwarenessState::Investigating, None);
    g.suspicion = 0.7;
    assert_eq!(tick(&mut g, &quiet(), 0.5), GuardOutput::default());
    close(g.wait_timer, 0.5);
}

#[test]
fn investigating_guard_confirms_on_sight() {
    let mut g = guard();
    tick(&mut g, &hearing(V3::new(3.0, 0.0, 0.0), 0.3), DT);
    let outs = run(&mut g, &seeing(ahead(3.0), 1.0), 2, DT);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert!(outs[1].shout_alert);
    assert!(is_kind(outs[1].bark, Bark::Alerted));
    assert_eq!(outs[1].face, Some(ahead(3.0)));
}

// ---- alerted --------------------------------------------------------------

#[test]
fn alerted_guard_reacts_after_delay_then_pursues() {
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(9.0)));
    let p = seeing(ahead(5.0), 1.0);
    let first = tick(&mut g, &p, 0.3);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert_eq!(first.face, Some(ahead(5.0)));
    assert_eq!(first.desired_move, None);
    let out = tick(&mut g, &p, 0.3);
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert_eq!(out.desired_move, Some(ahead(5.0)));
    assert_eq!(out.face, Some(ahead(5.0)));
    close(out.speed, 3.8);
    assert!(is_kind(out.bark, Bark::Spotted));
    assert!(!out.caught_player);
}

#[test]
fn alerted_guard_needs_a_clear_sighting_to_chase() {
    // 2 * 0.05 * 0.5 = 0.05: a faint shape. Search there instead of chasing.
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(2.0)));
    let faint = seeing(ahead(9.0), 0.05);
    tick(&mut g, &faint, 0.3);
    let out = tick(&mut g, &faint, 0.3);
    assert_eq!(g.state, AwarenessState::Searching);
    assert_eq!(g.search_points[0], ahead(9.0));
    assert_eq!(out.bark, None);
    // 2 * 0.2 * 0.5 = 0.2: exactly enough.
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(2.0)));
    let clear = seeing(ahead(9.0), 0.2);
    tick(&mut g, &clear, 0.3);
    tick(&mut g, &clear, 0.3);
    assert_eq!(g.state, AwarenessState::Pursuit);
}

#[test]
fn alerted_without_sight_searches_last_known() {
    let lk = V3::new(4.0, 0.0, 0.0);
    let mut g = guard_in(AwarenessState::Alerted, Some(lk));
    tick(&mut g, &quiet(), 0.3);
    let out = tick(&mut g, &quiet(), 0.3);
    assert_eq!(g.state, AwarenessState::Searching);
    assert_eq!(g.search_points.len(), SEARCH_POINT_COUNT);
    assert_eq!(g.search_points[0], lk);
    assert_eq!(g.search_index, 0);
    assert_eq!(out.desired_move, Some(lk));
    close(out.speed, 3.8);
}

#[test]
fn alerted_with_no_target_stands_guard() {
    let mut g = guard_in(AwarenessState::Alerted, None);
    tick(&mut g, &quiet(), 0.3);
    let out = tick(&mut g, &quiet(), 0.3);
    assert_eq!(g.state, AwarenessState::Guarded);
    close(g.suspicion, GUARDED_SUSPICION);
    assert_eq!(out, GuardOutput::default());
}

// ---- pursuit --------------------------------------------------------------

/// A pursuing guard with eyes at `guard_eye` who sees the player with eyes
/// at `player_eye`, `ground` metres away, his feet `rise` metres higher.
fn pursuing(guard_eye: f32, player_eye: f32, ground: f32, rise: f32) -> (Guard, Perception) {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(5.0)));
    g.pos = V3::new(0.0, guard_eye, 0.0);
    let mut p = seeing(V3::new(0.0, player_eye, -ground), 1.0);
    p.player_rise = rise;
    (g, p)
}

#[test]
fn pursuit_catches_at_arms_length_on_the_ground() {
    // (guard eye, player eye, ground distance, rise of the player's feet, caught)
    let cases = [
        (1.6, 1.6, 1.2, 0.0, true),
        (1.6, 1.6, 1.25, 0.0, true),
        (1.6, 1.6, 1.26, 0.0, false),
        (1.568, 1.62, 1.25, 0.0, true),
        // A crouched player beside a tall guard: the eyes do not count.
        (1.70, 0.88, 1.25, 0.0, true),
        (1.70, 0.88, 1.4, 0.0, false),
        // Just below the height band: still the guard's own reach.
        (1.6, 1.89, 1.25, 0.29, true),
        (1.6, 1.89, 1.3, 0.29, false),
        // In the height band, up or down: 1.6 m.
        (1.6, 1.9, 1.6, 0.3, true),
        (1.6, 1.3, 1.6, -0.3, true),
        (1.6, 3.2, 1.6, 1.6, true),
        (1.6, 3.2, 1.61, 1.6, false),
        // A player on a wall top above is out of reach, though close.
        (1.6, 3.3, 1.5, 1.7, false),
    ];
    for (guard_eye, player_eye, d, rise, caught) in cases {
        let (mut g, p) = pursuing(guard_eye, player_eye, d, rise);
        let out = tick(&mut g, &p, DT);
        let player = p.player_pos;
        assert_eq!(
            out.caught_player, caught,
            "{guard_eye} {player_eye} {d} {rise}"
        );
        assert_eq!(g.last_known, Some(player));
        assert_eq!(g.state, AwarenessState::Pursuit);
        assert_eq!(out.face, Some(player));
        // The game stops the guard at his stand-off, not the brain.
        assert_eq!(out.desired_move, Some(player));
    }
}

#[test]
fn a_crouched_player_one_step_below_is_caught() {
    // The tallest guard's eyes at 1.72 m; a crouched player (eyes 0.88 m
    // above his feet) on a floor one 0.3 m step down: his eyes are 1.14 m
    // below the guard's, but reach compares the feet.
    for ground in [1.0, 1.25, 1.6] {
        let (mut g, p) = pursuing(1.72, -0.3 + 0.88, ground, -0.3);
        assert!(tick(&mut g, &p, DT).caught_player, "{ground}");
    }
    let (mut g, p) = pursuing(1.72, -0.3 + 0.88, 1.61, -0.3);
    assert!(!tick(&mut g, &p, DT).caught_player);
}

#[test]
fn a_player_on_a_1_5_m_crate_is_caught() {
    let (mut g, p) = pursuing(1.6, 1.5 + 1.6, 1.5, 1.5);
    assert!(tick(&mut g, &p, DT).caught_player);
    // Crouched up there makes no difference: the feet count.
    let (mut g, p) = pursuing(1.6, 1.5 + 0.88, 1.5, 1.5);
    assert!(tick(&mut g, &p, DT).caught_player);
}

#[test]
fn losing_sight_turns_pursuit_into_search() {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(5.0)));
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(g.state, AwarenessState::Searching);
    assert!(is_kind(out.bark, Bark::LostTarget));
    assert_eq!(out.desired_move, Some(ahead(5.0)));
    close(out.speed, 3.8);
    assert!(!out.caught_player);
}

#[test]
fn pursuit_without_memory_searches_where_it_stands() {
    let mut g = guard_in(AwarenessState::Pursuit, None);
    g.pos = V3::new(2.0, 0.0, 2.0);
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(g.search_points[0], V3::new(2.0, 0.0, 2.0));
    assert_eq!(out.desired_move, Some(V3::new(2.0, 0.0, 2.0)));
}

#[test]
fn guards_are_not_omniscient() {
    for state in [
        AwarenessState::Routine,
        AwarenessState::Alerted,
        AwarenessState::Pursuit,
        AwarenessState::Searching,
    ] {
        let mut a = guard_in(state, Some(ahead(5.0)));
        let mut b = a.clone();
        let hidden = |pos| Perception {
            player_pos: pos,
            player_visibility: 1.0,
            line_of_sight: false,
            ..Perception::default()
        };
        let oa = run(&mut a, &hidden(ahead(2.0)), 10, DT);
        let ob = run(&mut b, &hidden(V3::new(40.0, 0.0, 40.0)), 10, DT);
        assert_eq!(oa, ob, "{state:?}");
        assert_eq!(a, b);
        assert_ne!(a.last_known, Some(ahead(2.0)));
    }
}

// ---- searching ------------------------------------------------------------

/// Teleports the guard to wherever it wants to go.
fn follow(g: &mut Guard, p: &Perception, dt: f32) -> GuardOutput {
    let out = tick(g, p, dt);
    if let Some(t) = out.desired_move {
        g.pos = t;
    }
    out
}

#[test]
fn search_visits_points_then_guards_then_returns_to_routine() {
    let lk = V3::new(4.0, 0.0, 0.0);
    let mut g = guard_in(AwarenessState::Alerted, Some(lk));
    g.params.reaction_delay = 0.0;
    let start = follow(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Searching);
    close(start.speed, 3.8);
    let points = g.search_points.clone();
    let mut visited = vec![lk];
    let mut speeds = Vec::new();
    let mut give_up = None;
    let mut ticks = 0;
    for _ in 0..40 {
        ticks += 1;
        let out = follow(&mut g, &quiet(), 0.5);
        if let Some(t) = out.desired_move {
            visited.push(t);
            speeds.push(out.speed);
        }
        if g.state != AwarenessState::Searching {
            give_up = Some(out);
            break;
        }
    }
    assert_eq!(visited, points);
    // 1.5 s pause = 3 ticks at the first point, then 1 walk + 3 pause ticks for
    // each of the other three points, then the tick that ends the search.
    assert_eq!(ticks, 16);
    assert!(speeds.iter().all(|s| (s - 1.4).abs() < 1.0e-5));
    assert!(is_kind(give_up.unwrap().bark, Bark::SearchGiveUp));
    assert_eq!(g.state, AwarenessState::Guarded);
    close(g.suspicion, GUARDED_SUSPICION);

    let outs = run(&mut g, &quiet(), 29, 0.5);
    assert!(outs.iter().all(|o| o.face == g.last_known));
    assert_eq!(g.state, AwarenessState::Guarded);
    let out = tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Routine);
    assert!(is_kind(out.bark, Bark::BackToRoutine));
}

#[test]
fn first_search_leg_runs_until_arrival() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(8.0)));
    g.search_points = vec![ahead(8.0), ahead(12.0)];
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(out.desired_move, Some(ahead(8.0)));
    close(out.speed, 3.8);
}

#[test]
fn search_ends_after_search_duration() {
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(50.0)));
    g.params.reaction_delay = 0.0;
    g.params.search_duration = 1.0;
    tick(&mut g, &quiet(), 0.5);
    tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Searching);
    let out = tick(&mut g, &quiet(), 0.5);
    assert_eq!(g.state, AwarenessState::Guarded);
    assert!(is_kind(out.bark, Bark::SearchGiveUp));
}

#[test]
fn search_reacquires_only_a_clear_sighting() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(8.0)));
    g.search_points = vec![ahead(8.0)];
    // 2 * 0.05 * 0.5 = 0.05: too faint.
    tick(&mut g, &seeing(ahead(9.0), 0.05), DT);
    assert_eq!(g.state, AwarenessState::Searching);
    // 2 * 0.2 * 0.5 = 0.2: exactly enough.
    let out = tick(&mut g, &seeing(ahead(9.0), 0.2), DT);
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert!(is_kind(out.bark, Bark::Spotted));
    assert_eq!(out.desired_move, Some(ahead(9.0)));
}

#[test]
fn noise_during_search_becomes_next_point() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(8.0)));
    g.search_points = vec![ahead(8.0), ahead(12.0)];
    let src = V3::new(9.0, 0.0, 9.0);
    let out = tick(&mut g, &hearing(src, 1.0), DT);
    assert_eq!(g.search_points.len(), 3);
    close_v(g.search_points[0], src);
    close_v(out.desired_move.unwrap(), src);
    close_v(g.last_known.unwrap(), src);
}

#[test]
fn search_points_are_seeded_and_nearby() {
    let center = V3::new(1.0, 2.0, 3.0);
    let a = search_points(center, &mut SplitMix64::new(3));
    let b = search_points(center, &mut SplitMix64::new(3));
    let c = search_points(center, &mut SplitMix64::new(4));
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), SEARCH_POINT_COUNT);
    assert_eq!(a[0], center);
    for p in &a[1..] {
        let d = p.distance(center);
        assert!((SEARCH_RADIUS_MIN..=SEARCH_RADIUS_MAX).contains(&d), "{d}");
        close(p.y, 2.0);
    }
}

// ---- evidence and communication -------------------------------------------

#[test]
fn finding_a_body_raises_the_alarm_once() {
    let mut g = guard();
    let body = V3::new(2.0, 0.0, -2.0);
    let p = Perception {
        bodies_seen: vec![body],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert!(is_kind(out.bark, Bark::BodyFound));
    assert!(out.shout_alert);
    assert_eq!(out.face, Some(body));
    assert_eq!(g.last_known, Some(body));
    // Same body (or one within a metre of it) is not news.
    let near = Perception {
        bodies_seen: vec![body, V3::new(2.5, 0.0, -2.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &near, DT);
    assert!(!out.shout_alert);
    assert_eq!(out.bark, None);
    assert_eq!(g.known_bodies, vec![body]);
}

#[test]
fn bodies_do_not_interrupt_a_chase() {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
    let p = Perception {
        bodies_seen: vec![V3::new(1.0, 0.0, 0.0)],
        ..seeing(ahead(3.0), 1.0)
    };
    let out = tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert_eq!(out.bark, None);
    assert_eq!(g.known_bodies.len(), 1);
}

#[test]
fn a_carried_body_is_one_body_and_the_guard_gives_chase() {
    // The player walks across the guard's view at carry pace (1.8 m/s)
    // with a body on his shoulder: one alarm, then a chase.
    let mut g = guard();
    let dt = 1.0 / 60.0;
    let mut shouts = 0;
    let mut chased = false;
    for i in 0..180u16 {
        let player = V3::new(-2.0 + 1.8 * dt * f32::from(i), 0.0, -5.0);
        let p = Perception {
            bodies_seen: vec![player + V3::new(0.0, -0.4, 0.0)],
            ..seeing(player, 1.0)
        };
        let out = tick(&mut g, &p, dt);
        shouts += usize::from(out.shout_alert);
        chased |= g.state == AwarenessState::Pursuit;
    }
    assert_eq!(shouts, 1);
    assert!(chased, "{:?}", g.state);
    assert_eq!(g.known_bodies.len(), 1);
    close_v(
        g.known_bodies[0],
        V3::new(-2.0 + 1.8 * dt * 179.0, -0.4, -5.0),
    );
}

#[test]
fn a_body_carried_past_a_known_one_leaves_it_in_its_place() {
    let lying = V3::new(0.0, 0.0, -4.0);
    for carried_first in [false, true] {
        let mut g = guard();
        g.known_bodies.push(lying);
        let mut shouts = 0;
        // From beside the known body to three metres away from it.
        for i in 0..=30u8 {
            let carried = lying + V3::new(0.1 * f32::from(i), 0.0, 0.0);
            let mut bodies_seen = vec![lying, carried];
            if carried_first {
                bodies_seen.reverse();
            }
            let p = Perception {
                bodies_seen,
                ..Perception::default()
            };
            // Calm again each time: a second alarm would show.
            g.state = AwarenessState::Routine;
            shouts += usize::from(tick(&mut g, &p, DT).shout_alert);
        }
        assert_eq!(shouts, 1, "carried first: {carried_first}");
        assert_eq!(g.known_bodies, vec![lying, lying + V3::new(3.0, 0.0, 0.0)]);
    }
}

#[test]
fn an_alerted_guard_remembers_a_new_body_without_a_second_alarm() {
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(3.0)));
    g.state_timer = 0.3;
    let p = Perception {
        bodies_seen: vec![V3::new(4.0, 0.0, -4.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert!(!out.shout_alert);
    assert_eq!(out.bark, None);
    close(g.state_timer, 0.4);
    assert_eq!(g.known_bodies, vec![V3::new(4.0, 0.0, -4.0)]);
}

#[test]
fn a_known_body_that_moved_while_out_of_sight_raises_the_alarm_again() {
    // Seen again far from where it was left: news for a calm guard.
    let mut g = guard();
    g.known_bodies.push(V3::new(4.0, 0.0, -4.0));
    let p = Perception {
        bodies_seen: vec![V3::new(-4.0, 0.0, -4.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert!(out.shout_alert);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert_eq!(
        g.known_bodies,
        vec![V3::new(4.0, 0.0, -4.0), V3::new(-4.0, 0.0, -4.0)]
    );
}

#[test]
fn the_list_of_known_bodies_keeps_the_newest_only() {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
    let far = |i: usize| V3::new(10.0 * i as f32, 0.0, 0.0);
    g.known_bodies = (0..MAX_KNOWN_BODIES).map(far).collect();
    let p = Perception {
        bodies_seen: vec![far(MAX_KNOWN_BODIES)],
        ..seeing(ahead(3.0), 1.0)
    };
    tick(&mut g, &p, DT);
    assert_eq!(g.known_bodies.len(), MAX_KNOWN_BODIES);
    assert_eq!(g.known_bodies[0], far(1));
    assert_eq!(g.known_bodies[MAX_KNOWN_BODIES - 1], far(MAX_KNOWN_BODIES));
}

#[test]
fn a_body_put_down_in_view_is_the_same_body() {
    // From the shoulder (feet + 1.2 m) to the floor 0.7 m ahead (+ 0.25 m):
    // 1.18 m in a straight line, 0.7 m across the floor.
    let mut g = guard();
    g.known_bodies = vec![V3::new(0.0, 1.2, -5.0)];
    let p = Perception {
        bodies_seen: vec![V3::new(0.7, 0.25, -5.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert!(!out.shout_alert);
    assert_eq!(out.bark, None);
    assert_eq!(g.state, AwarenessState::Routine);
    assert_eq!(g.known_bodies, vec![V3::new(0.7, 0.25, -5.0)]);
}

#[test]
fn the_order_of_bodies_in_view_does_not_matter() {
    // The known body moved 0.9 m on, a second one lies 0.5 m past it.
    let carried = V3::new(3.9, 0.0, 3.0);
    let beside = V3::new(4.4, 0.0, 3.0);
    for bodies_seen in [vec![carried, beside], vec![beside, carried]] {
        let mut g = guard();
        g.known_bodies = vec![V3::new(3.0, 0.0, 3.0)];
        let p = Perception {
            bodies_seen: bodies_seen.clone(),
            ..Perception::default()
        };
        let out = tick(&mut g, &p, DT);
        assert!(out.shout_alert, "{bodies_seen:?}");
        assert_eq!(g.last_known, Some(beside), "{bodies_seen:?}");
        assert_eq!(g.known_bodies, vec![carried, beside], "{bodies_seen:?}");
    }
}

#[test]
fn the_same_body_is_within_a_metre_across_and_one_storey_up_or_down() {
    let k = V3::new(1.0, 2.0, 3.0);
    let across = |d: f32| k + V3::new(0.6 * d, 0.0, 0.8 * d);
    assert!(same_body(k, k));
    assert!(same_body(k, across(BODY_MATCH_RADIUS)));
    assert!(!same_body(k, across(BODY_MATCH_RADIUS + 0.01)));
    for dy in [-BODY_MATCH_HEIGHT, BODY_MATCH_HEIGHT] {
        assert!(same_body(k, k + V3::new(0.0, dy, 0.0)), "{dy}");
        assert!(!same_body(k, k + V3::new(0.0, dy * 1.01, 0.0)), "{dy}");
    }
    // Both limits at once: 1.8 m apart in a straight line, still one body.
    let corner = across(BODY_MATCH_RADIUS) + V3::new(0.0, BODY_MATCH_HEIGHT, 0.0);
    assert!(same_body(k, corner));
}

#[test]
fn a_known_body_moves_to_where_it_was_taken() {
    let a = V3::new(0.0, 0.25, -4.0);
    let b = V3::new(5.0, 0.25, -4.0);
    let mut known = vec![a, b];
    // Lifted at arm's length: 1.8 m across, more than the match radius.
    let lifted = V3::new(1.8, 1.2, -4.0);
    move_known_body(&mut known, V3::new(0.1, 0.25, -4.0), lifted);
    assert_eq!(known, vec![lifted, b]);
    // From a spot near no known body: nothing moves.
    move_known_body(&mut known, V3::new(0.0, 0.25, 4.0), a);
    assert_eq!(known, vec![lifted, b]);
    // Two known bodies within reach of the spot: the nearer one moves.
    let mut known = vec![a, a + V3::new(0.8, 0.0, 0.0)];
    move_known_body(&mut known, a + V3::new(0.5, 0.0, 0.0), lifted);
    assert_eq!(known, vec![a, lifted]);
}

#[test]
fn a_body_one_storey_up_or_down_is_another_body() {
    // Straight above or below a known body, one storey away: a new body.
    for dy in [-3.0, 3.0] {
        let mut g = guard();
        let known = V3::new(2.0, 0.25, -4.0);
        g.known_bodies = vec![known];
        let above = known + V3::new(0.0, dy, 0.0);
        let p = Perception {
            bodies_seen: vec![above],
            ..Perception::default()
        };
        let out = tick(&mut g, &p, DT);
        assert!(out.shout_alert, "{dy}");
        assert_eq!(g.known_bodies, vec![known, above], "{dy}");
    }
}

#[test]
fn ally_call_brings_nearby_guards_only() {
    let mut g = guard();
    let p = Perception {
        allies_calling: vec![V3::new(14.0, 0.0, 0.0), V3::new(8.0, 0.0, 0.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert!(is_kind(out.bark, Bark::AllyCall));
    assert!(!out.shout_alert);
    assert_eq!(out.face, Some(V3::new(8.0, 0.0, 0.0)));
    assert_eq!(g.last_known, Some(V3::new(8.0, 0.0, 0.0)));

    let mut far = guard();
    let p = Perception {
        allies_calling: vec![V3::new(15.5, 0.0, 0.0)],
        ..Perception::default()
    };
    tick(&mut far, &p, DT);
    assert_eq!(far.state, AwarenessState::Routine);

    let mut edge = guard();
    let p = Perception {
        allies_calling: vec![V3::new(15.0, 0.0, 0.0)],
        ..Perception::default()
    };
    tick(&mut edge, &p, DT);
    assert_eq!(edge.state, AwarenessState::Alerted);
}

#[test]
fn a_pending_hurt_line_waits_for_a_free_tick() {
    let mut g = guard();
    body_hit(&mut g, ArrowKind::Water, ahead(12.0));
    let hurt = g.pending_bark;
    assert!(is_kind(hurt, Bark::Hurt));
    // An ally calls in the next tick: that line comes first.
    let p = Perception {
        allies_calling: vec![V3::new(3.0, 0.0, 0.0)],
        ..Perception::default()
    };
    let out = tick(&mut g, &p, DT);
    assert!(is_kind(out.bark, Bark::AllyCall), "{:?}", out.bark);
    assert_eq!(g.pending_bark, hurt, "the hurt line waits");
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(out.bark, hurt);
    assert_eq!(g.pending_bark, None);
}

#[test]
fn searching_guard_ignores_calls() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(8.0)));
    g.search_points = vec![ahead(8.0)];
    let p = Perception {
        allies_calling: vec![V3::new(3.0, 0.0, 0.0)],
        ..Perception::default()
    };
    tick(&mut g, &p, DT);
    assert_eq!(g.state, AwarenessState::Searching);
    assert_eq!(g.last_known, Some(ahead(8.0)));
}

#[test]
fn guarded_guard_reacts_to_a_clear_sighting() {
    let mut g = guard_in(AwarenessState::Guarded, Some(ahead(5.0)));
    g.suspicion = GUARDED_SUSPICION;
    let out = tick(&mut g, &seeing(ahead(3.0), 1.0), 0.5);
    assert_eq!(g.state, AwarenessState::Alerted);
    assert!(out.shout_alert);
}

// ---- blackjack ------------------------------------------------------------

#[test]
fn blackjack_works_on_unaware_guards() {
    for state in [
        AwarenessState::Routine,
        AwarenessState::Suspicious,
        AwarenessState::Investigating,
        AwarenessState::Searching,
        AwarenessState::Guarded,
    ] {
        let mut g = guard_in(state, Some(ahead(5.0)));
        g.poison_timer = Some(1.0);
        assert!(knock_out(&mut g), "{state:?}");
        assert_eq!(g.state, AwarenessState::Unconscious);
        assert_eq!(g.poison_timer, None);
        close(g.suspicion, 0.0);
    }
}

#[test]
fn alert_guard_facing_the_threat_resists() {
    for state in [AwarenessState::Alerted, AwarenessState::Pursuit] {
        let mut g = guard_in(state, Some(ahead(1.0)));
        assert!(!knock_out(&mut g));
        assert_eq!(g.state, state);
        // Facing away from the threat: vulnerable.
        let mut g = guard_in(state, Some(ahead(-1.0)));
        assert!(knock_out(&mut g));
        assert_eq!(g.state, AwarenessState::Unconscious);
        // No memory of a threat: nothing to face.
        let mut g = guard_in(state, None);
        assert!(knock_out(&mut g));
    }
}

#[test]
fn facing_threshold_for_blackjack() {
    // 70 degrees off: cos = 0.342 >= 0.3, braced.
    let r = 70.0_f32.to_radians();
    let mut g = guard_in(
        AwarenessState::Alerted,
        Some(V3::new(r.sin(), 0.0, -r.cos())),
    );
    assert!(!knock_out(&mut g));
    // 75 degrees off: cos = 0.259 < 0.3, vulnerable.
    let r = 75.0_f32.to_radians();
    let mut g = guard_in(
        AwarenessState::Alerted,
        Some(V3::new(r.sin(), 0.0, -r.cos())),
    );
    assert!(knock_out(&mut g));
}

#[test]
fn cannot_knock_out_the_already_down() {
    for state in [AwarenessState::Unconscious, AwarenessState::Dead] {
        let mut g = Guard { state, ..guard() };
        assert!(!knock_out(&mut g));
        assert_eq!(g.state, state);
    }
}

// ---- arrows and swords ----------------------------------------------------

/// A full draw: what the game passes until the arrow carries its power.
const FULL: f32 = 1.0;

/// What a guard who does not see the player at the hit saw.
const UNSEEN: Sight = Sight {
    strength: 0.0,
    bumped: false,
};

/// A broadhead or fire arrow of `kind` in the body at full draw.
fn body_hit(g: &mut Guard, kind: ArrowKind, from: V3) -> HitOutcome {
    hit_by_arrow(g, kind, HitZone::Body, FULL, from, UNSEEN)
}

/// A slash on an alert or unaware guard of `tier`.
fn slash(g: &mut Guard, tier: Tier) -> HitOutcome {
    hit_by_sword(g, SwordBlow::Slash, tier, ahead(1.0), UNSEEN)
}

// The same test as `guards::model::tests::tiers_decide_the_gear` in the
// game, on purpose: this copy keeps the coverage of `Tier` complete when
// this crate is measured alone, and the game copy is the one that
// `docs/traceability.md` cites (AI-007, ART-004), so it keeps its place.
#[test]
fn tiers_decide_the_gear() {
    assert_eq!(
        Tier::ALL.map(|t| (t.gambeson(), t.gloves(), t.sword(), t.boots(), t.armoured())),
        [
            (false, false, false, false, false),
            (true, true, true, true, false),
            (true, true, true, true, true),
        ]
    );
}

#[test]
fn broadhead_and_fire_kill_unaware_guards() {
    // A head hit, at any draw power.
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        for power in [bow::MIN_RELEASE_POWER, FULL] {
            let mut g = guard();
            assert_eq!(
                hit_by_arrow(&mut g, kind, HitZone::Head, power, ahead(10.0), UNSEEN),
                HitOutcome::Killed,
                "{kind:?} at {power}"
            );
            assert_eq!(g.state, AwarenessState::Dead);
            assert_eq!(tick(&mut g, &quiet(), DT), GuardOutput::default());
        }
    }
}

#[test]
fn a_head_hit_kills_an_unaware_guard() {
    for state in [
        AwarenessState::Routine,
        AwarenessState::Suspicious,
        AwarenessState::Investigating,
        AwarenessState::Guarded,
    ] {
        let mut g = guard_in(state, None);
        assert_eq!(
            hit_by_arrow(
                &mut g,
                ArrowKind::Broadhead,
                HitZone::Head,
                bow::MIN_RELEASE_POWER,
                ahead(10.0),
                UNSEEN
            ),
            HitOutcome::Killed,
            "{state:?}"
        );
        assert_eq!(g.points, 0, "{state:?}: a kill counts no points");
    }
}

#[test]
fn a_body_hit_wounds_and_alerts_an_unaware_guard() {
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        let mut g = guard();
        let from = V3::new(-6.0, 0.0, 2.0);
        // Even a quick shot: an unaware guard keeps his rule at any power.
        assert_eq!(
            hit_by_arrow(
                &mut g,
                kind,
                HitZone::Body,
                bow::MIN_RELEASE_POWER,
                from,
                UNSEEN
            ),
            HitOutcome::Wounded,
            "{kind:?}"
        );
        assert_eq!(g.points, BODY_ARROW_POINTS);
        assert_eq!(g.state, AwarenessState::Alerted);
        assert_eq!(g.last_known, Some(from), "he turns to the arrow");
        close(g.suspicion, 1.0);
        let out = tick(&mut g, &quiet(), DT);
        assert!(is_kind(out.bark, Bark::Hurt));
        assert!(out.shout_alert);
    }
}

#[test]
fn alert_guard_survives_one_wound_and_shouts() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(3.0)));
    let from = V3::new(7.0, 0.0, 0.0);
    assert_eq!(
        body_hit(&mut g, ArrowKind::Broadhead, from),
        HitOutcome::Wounded
    );
    assert_eq!(g.state, AwarenessState::Alerted);
    assert_eq!(g.last_known, Some(from));
    assert_eq!(g.points, 2);
    let out = tick(&mut g, &quiet(), DT);
    assert!(is_kind(out.bark, Bark::Hurt));
    assert!(out.shout_alert);
    // Pending reactions are said once.
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(out.bark, None);
    assert!(!out.shout_alert);
}

#[test]
fn a_sword_wound_gets_a_line_of_its_own() {
    // Each blow that wounds, with mail and without, says one of the sword
    // lines (D9) on the next tick, not one about sticks.
    for (blow, tier) in [
        (SwordBlow::Slash, Tier::Militia),
        (SwordBlow::Slash, Tier::Professional),
        (SwordBlow::Thrust, Tier::Professional),
    ] {
        let mut g = guard_in(AwarenessState::Alerted, Some(ahead(3.0)));
        assert_eq!(
            hit_by_sword(&mut g, blow, tier, ahead(1.0), UNSEEN),
            HitOutcome::Wounded,
            "{blow:?} {tier:?}"
        );
        let out = tick(&mut g, &quiet(), DT);
        let line = out.bark.expect("a line").line();
        assert!(
            !Bark::Hurt(0).lines().contains(&line),
            "{blow:?} {tier:?}: {line}"
        );
        assert!(is_kind(out.bark, Bark::Cut), "{blow:?} {tier:?}");
        assert!(out.shout_alert);
    }
}

#[test]
fn an_arrow_wound_keeps_the_stick_lines() {
    // A broadhead or fire arrow in the body, a poisoned dart and an arrow
    // that glances off all keep today's hurt lines.
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire, ArrowKind::Poison] {
        let mut g = guard_in(AwarenessState::Alerted, Some(ahead(3.0)));
        body_hit(&mut g, kind, ahead(9.0));
        assert!(is_kind(g.pending_bark, Bark::Hurt), "{kind:?}");
    }
    let mut g = guard_in(AwarenessState::Alerted, Some(ahead(3.0)));
    let glance = hit_by_arrow(
        &mut g,
        ArrowKind::Broadhead,
        HitZone::Body,
        0.5,
        ahead(9.0),
        UNSEEN,
    );
    assert_eq!(glance, HitOutcome::Startled);
    assert!(is_kind(g.pending_bark, Bark::Hurt));
}

#[test]
fn an_alert_guard_survives_two_body_hits_and_falls_to_the_third() {
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
        assert_eq!(body_hit(&mut g, kind, ahead(9.0)), HitOutcome::Wounded);
        assert_eq!((g.points, g.state), (2, AwarenessState::Pursuit));
        assert_eq!(body_hit(&mut g, kind, ahead(9.0)), HitOutcome::Wounded);
        assert_eq!((g.points, g.state), (4, AwarenessState::Pursuit));
        assert_eq!(body_hit(&mut g, kind, ahead(9.0)), HitOutcome::Killed);
        assert_eq!((g.points, g.state), (6, AwarenessState::Dead));
    }
}

#[test]
fn a_head_hit_at_three_quarters_draw_kills_an_alert_guard() {
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        let mut g = guard_in(AwarenessState::Alerted, Some(ahead(3.0)));
        // The number itself, not the constant: the rule is three quarters.
        assert_eq!(
            hit_by_arrow(&mut g, kind, HitZone::Head, 0.75, ahead(9.0), UNSEEN),
            HitOutcome::Killed,
            "{kind:?}"
        );
        assert_eq!((g.points, g.state), (0, AwarenessState::Dead));
    }
}

#[test]
fn a_quick_head_shot_glances_off_an_alert_guard() {
    let mut g = guard_in(AwarenessState::Searching, Some(ahead(3.0)));
    let from = V3::new(0.0, 0.0, 8.0);
    assert_eq!(
        hit_by_arrow(
            &mut g,
            ArrowKind::Broadhead,
            HitZone::Head,
            0.74,
            from,
            UNSEEN
        ),
        HitOutcome::Startled
    );
    assert_eq!(g.points, 0);
    assert_eq!(g.state, AwarenessState::Searching);
    assert_eq!(g.last_known, Some(from));
    assert!(is_kind(g.pending_bark, Bark::Hurt));
}

#[test]
fn an_arrow_below_three_quarters_draw_glances_off() {
    let below = WOUNDING_DRAW - 1e-4;
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        for zone in [HitZone::Head, HitZone::Body] {
            let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
            assert_eq!(
                hit_by_arrow(&mut g, kind, zone, below, ahead(9.0), UNSEEN),
                HitOutcome::Startled,
                "{kind:?} {zone:?}"
            );
            assert_eq!((g.points, g.state), (0, AwarenessState::Pursuit));
        }
        // At three quarters it bites.
        let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
        assert_eq!(
            hit_by_arrow(
                &mut g,
                kind,
                HitZone::Body,
                WOUNDING_DRAW,
                ahead(9.0),
                UNSEEN
            ),
            HitOutcome::Wounded
        );
        assert_eq!(g.points, BODY_ARROW_POINTS);
    }
}

#[test]
fn mail_turns_a_slash_but_not_a_thrust() {
    let alert = || guard_in(AwarenessState::Alerted, Some(ahead(1.0)));
    // Without mail two slashes fell him, with mail three.
    for (tier, falls_at) in [
        (Tier::Watchman, 2),
        (Tier::Militia, 2),
        (Tier::Professional, 3),
    ] {
        let mut g = alert();
        let step = if tier.armoured() {
            MAIL_SLASH_POINTS
        } else {
            SLASH_POINTS
        };
        for blow in 1..falls_at {
            assert_eq!(slash(&mut g, tier), HitOutcome::Wounded, "{tier:?} {blow}");
            assert_eq!(g.points, step * blow, "{tier:?} {blow}");
        }
        assert_eq!(slash(&mut g, tier), HitOutcome::Killed, "{tier:?}");
        assert_eq!(g.state, AwarenessState::Dead);
    }
    // A thrust gives three points through mail too: two fell any guard.
    for tier in Tier::ALL {
        let mut g = alert();
        assert_eq!(
            hit_by_sword(&mut g, SwordBlow::Thrust, tier, ahead(1.0), UNSEEN),
            HitOutcome::Wounded
        );
        assert_eq!(g.points, THRUST_POINTS, "{tier:?}");
        assert_eq!(
            hit_by_sword(&mut g, SwordBlow::Thrust, tier, ahead(1.0), UNSEEN),
            HitOutcome::Killed
        );
    }
}

#[test]
fn a_wounded_guard_moves_slower() {
    let chase = |points: u8| {
        let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
        g.points = points;
        tick(&mut g, &seeing(ahead(8.0), 1.0), DT).speed
    };
    close(chase(0), 3.8);
    close(chase(1), 2.85);
    close(chase(4), 2.85);
    let patrol = |points: u8| {
        let mut g = Guard::new(GuardId(1), V3::ZERO, vec![ahead(10.0)], 7);
        g.points = points;
        tick(&mut g, &quiet(), DT).speed
    };
    close(patrol(0), 1.4);
    close(patrol(2), 1.05);
    let mut g = guard();
    close(pace(&g), 1.0);
    g.points = 3;
    close(pace(&g), WOUNDED_PACE);
}

#[test]
fn wounded_pursuer_keeps_chasing() {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
    assert_eq!(slash(&mut g, Tier::Militia), HitOutcome::Wounded);
    assert_eq!(g.state, AwarenessState::Pursuit);
}

#[test]
fn sword_kills_unaware_and_ignores_the_dead() {
    for blow in [SwordBlow::Slash, SwordBlow::Thrust] {
        let mut g = guard();
        assert_eq!(
            hit_by_sword(&mut g, blow, Tier::Professional, ahead(1.0), UNSEEN),
            HitOutcome::Killed
        );
        assert_eq!(
            hit_by_sword(&mut g, blow, Tier::Professional, ahead(1.0), UNSEEN),
            HitOutcome::NoEffect
        );
    }
}

#[test]
fn a_startle_turns_the_guard_and_spares_those_who_are_down() {
    let mut g = guard();
    let from = V3::new(0.0, 0.0, 1.0);
    assert_eq!(startle(&mut g, from), HitOutcome::Startled);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert_eq!(g.last_known, Some(from));
    assert_eq!(g.points, 0);
    for state in [AwarenessState::Unconscious, AwarenessState::Dead] {
        let mut g = Guard { state, ..guard() };
        let before = g.clone();
        assert_eq!(startle(&mut g, from), HitOutcome::NoEffect);
        assert_eq!(g, before);
    }
}

#[test]
fn blunt_arrow_knocks_out_unaware_but_never_kills() {
    let mut g = guard();
    assert_eq!(
        body_hit(&mut g, ArrowKind::Blunt, ahead(10.0)),
        HitOutcome::KnockedOut
    );
    assert_eq!(g.state, AwarenessState::Unconscious);

    let mut alert = guard_in(AwarenessState::Pursuit, Some(ahead(2.0)));
    let from = V3::new(0.0, 0.0, 9.0);
    assert_eq!(
        hit_by_arrow(
            &mut alert,
            ArrowKind::Blunt,
            HitZone::Head,
            FULL,
            from,
            UNSEEN
        ),
        HitOutcome::Startled
    );
    assert_eq!(alert.state, AwarenessState::Pursuit);
    assert_eq!(alert.last_known, Some(from));
    assert_eq!(alert.points, 0);
    assert!(is_kind(alert.pending_bark, Bark::Hurt));
}

#[test]
fn water_arrow_startles_into_investigation() {
    let mut g = guard();
    let from = V3::new(0.0, 0.0, 12.0);
    assert_eq!(
        body_hit(&mut g, ArrowKind::Water, from),
        HitOutcome::Startled
    );
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.suspicion, INVESTIGATE_AT);
    assert_eq!(g.last_known, Some(from));
    let out = tick(&mut g, &quiet(), DT);
    assert!(is_kind(out.bark, Bark::Hurt));
    assert_eq!(out.desired_move, Some(from));
    assert!(!out.shout_alert);
}

#[test]
fn water_arrow_keeps_higher_suspicion() {
    let mut g = guard_in(AwarenessState::Investigating, Some(ahead(1.0)));
    g.suspicion = 0.8;
    body_hit(&mut g, ArrowKind::Water, ahead(4.0));
    close(g.suspicion, 0.8);
}

#[test]
fn poison_acts_after_a_delay() {
    let mut g = guard();
    let from = V3::new(5.0, 0.0, 5.0);
    assert_eq!(
        body_hit(&mut g, ArrowKind::Poison, from),
        HitOutcome::Poisoned
    );
    assert_eq!(g.state, AwarenessState::Alerted);
    assert_eq!(g.last_known, Some(from));
    let first = tick(&mut g, &quiet(), 1.0);
    assert!(is_kind(first.bark, Bark::Hurt));
    assert!(first.shout_alert);
    run(&mut g, &quiet(), 3, 1.0);
    assert!(!g.state.is_incapacitated());
    close(g.poison_timer.unwrap(), 1.0);
    // A second dart does not reset the clock.
    body_hit(&mut g, ArrowKind::Poison, from);
    close(g.poison_timer.unwrap(), 1.0);
    let out = tick(&mut g, &quiet(), 1.0);
    assert_eq!(g.state, AwarenessState::Dead);
    assert_eq!(out, GuardOutput::default());
    assert_eq!(g.poison_timer, None);
}

#[test]
fn poisoned_pursuer_keeps_chasing() {
    let mut g = guard_in(AwarenessState::Pursuit, Some(ahead(3.0)));
    body_hit(&mut g, ArrowKind::Poison, ahead(3.0));
    assert_eq!(g.state, AwarenessState::Pursuit);
    close(g.poison_timer.unwrap(), POISON_DELAY);
}

#[test]
fn nothing_affects_the_dead() {
    for kind in ArrowKind::ALL {
        for zone in [HitZone::Head, HitZone::Body] {
            let mut g = Guard {
                state: AwarenessState::Dead,
                ..guard()
            };
            let before = g.clone();
            assert_eq!(
                hit_by_arrow(&mut g, kind, zone, FULL, ahead(1.0), UNSEEN),
                HitOutcome::NoEffect
            );
            assert_eq!(g, before);
        }
    }
}

#[test]
fn only_lethal_hits_affect_the_unconscious() {
    let down = || Guard {
        state: AwarenessState::Unconscious,
        ..guard()
    };
    for kind in [ArrowKind::Water, ArrowKind::Blunt, ArrowKind::Poison] {
        let mut g = down();
        let before = g.clone();
        assert_eq!(body_hit(&mut g, kind, ahead(1.0)), HitOutcome::NoEffect);
        assert_eq!(g, before);
    }
    // In either zone and at any draw power: he lies still, so he is
    // unaware whatever else holds.
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        for zone in [HitZone::Head, HitZone::Body] {
            for power in [bow::MIN_RELEASE_POWER, FULL] {
                let mut g = down();
                assert_eq!(
                    hit_by_arrow(&mut g, kind, zone, power, ahead(1.0), UNSEEN),
                    HitOutcome::Killed,
                    "{kind:?} {zone:?} {power}"
                );
                assert_eq!(g.state, AwarenessState::Dead);
            }
        }
    }
    for blow in [SwordBlow::Slash, SwordBlow::Thrust] {
        let mut g = down();
        assert_eq!(
            hit_by_sword(&mut g, blow, Tier::Professional, ahead(1.0), UNSEEN),
            HitOutcome::Killed
        );
        assert_eq!(g.state, AwarenessState::Dead);
    }
    // What his eyes held on his last tick does not matter: he lies still,
    // so a broadhead or a fire arrow kills him at any power in either zone,
    // and so does a sword, also with a strength of 1.0 from a bump.
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        for zone in [HitZone::Head, HitZone::Body] {
            for power in [bow::MIN_RELEASE_POWER, FULL] {
                let mut g = down();
                assert_eq!(
                    hit_by_arrow(&mut g, kind, zone, power, ahead(1.0), BUMPED),
                    HitOutcome::Killed,
                    "{kind:?} {zone:?} {power} seen"
                );
                assert_eq!(g.state, AwarenessState::Dead);
            }
        }
    }
    for blow in [SwordBlow::Slash, SwordBlow::Thrust] {
        let mut g = down();
        assert_eq!(
            hit_by_sword(&mut g, blow, Tier::Professional, ahead(1.0), BUMPED),
            HitOutcome::Killed,
            "{blow:?} seen"
        );
        assert_eq!(g.state, AwarenessState::Dead);
    }
}

/// A sight of `strength` without a bump.
fn seen(strength: f32) -> Sight {
    Sight {
        strength,
        bumped: false,
    }
}

/// The sight of a guard who just bumped into the player.
const BUMPED: Sight = Sight {
    strength: 1.0,
    bumped: true,
};

/// Behind a guard who faces [`V3::FORWARD`], 1 m away.
fn behind(d: f32) -> V3 {
    V3::new(0.0, 0.0, d)
}

#[test]
fn a_quick_shot_glances_off_an_investigating_guard_who_sees_the_player() {
    // Study T1: an investigating guard 1.2 m from a player of visibility
    // 0.25 sees him at 0.4666. A quick broadhead or fire arrow glances off
    // him as off an alert guard, in either zone; a full draw wounds him in
    // the body and kills him in the head.
    let from = ahead(4.0);
    for kind in [ArrowKind::Broadhead, ArrowKind::Fire] {
        for zone in [HitZone::Head, HitZone::Body] {
            let mut g = guard_in(AwarenessState::Investigating, Some(ahead(1.2)));
            let power = bow::MIN_RELEASE_POWER;
            assert_eq!(
                hit_by_arrow(&mut g, kind, zone, power, from, seen(0.4666)),
                HitOutcome::Startled,
                "{kind:?} {zone:?}"
            );
            assert_eq!(g.points, 0);
            assert_eq!(g.state, AwarenessState::Investigating);
            assert_eq!(g.last_known, Some(from));
        }
        let mut g = guard_in(AwarenessState::Investigating, Some(ahead(1.2)));
        assert_eq!(
            hit_by_arrow(
                &mut g,
                kind,
                HitZone::Body,
                WOUNDING_DRAW,
                from,
                seen(0.4666)
            ),
            HitOutcome::Wounded
        );
        assert_eq!(
            (g.points, g.state),
            (BODY_ARROW_POINTS, AwarenessState::Alerted)
        );
        let mut g = guard_in(AwarenessState::Investigating, Some(ahead(1.2)));
        assert_eq!(
            hit_by_arrow(
                &mut g,
                kind,
                HitZone::Head,
                WOUNDING_DRAW,
                from,
                seen(0.4666)
            ),
            HitOutcome::Killed
        );
        assert_eq!(g.state, AwarenessState::Dead);
    }
}

#[test]
fn behind_is_a_rule_of_the_blade_only() {
    // A bump lets a guard who is not hunting feel the player all round, and
    // a blade in his back still kills him. An arrow does not ask where it
    // came from: a quick broadhead in his back glances off, in either zone.
    for zone in [HitZone::Head, HitZone::Body] {
        let mut g = guard_in(AwarenessState::Suspicious, None);
        let power = bow::MIN_RELEASE_POWER;
        assert_eq!(
            hit_by_arrow(
                &mut g,
                ArrowKind::Broadhead,
                zone,
                power,
                behind(4.0),
                BUMPED
            ),
            HitOutcome::Startled,
            "{zone:?}"
        );
        assert_eq!((g.points, g.state), (0, AwarenessState::Investigating));
        assert_eq!(g.last_known, Some(behind(4.0)));
    }
    let mut g = guard_in(AwarenessState::Suspicious, None);
    assert_eq!(
        hit_by_sword(&mut g, SwordBlow::Slash, Tier::Militia, behind(0.6), BUMPED),
        HitOutcome::Killed
    );
}

#[test]
fn a_sleeper_who_is_not_bumped_counts_as_unaware() {
    // Q83: within his 1.0 m a sleeper sees a thief faintly even in the
    // dark (study T1: 0.4908 lit, 0.0117 dark, 0.509 m from eye to eye).
    let sleeper = || {
        let mut g = guard();
        g.params.view_distance = SLEEPER_VIEW;
        g
    };
    assert!(sleeper().asleep());
    assert!(!guard().asleep());
    // 1.0 too: a lit thief within 0.5 m of his eyes gives that without a
    // bump, and only the bump wakes him to the blade.
    for strength in [1.0, 0.4908, 0.0117] {
        let mut g = sleeper();
        assert_eq!(
            hit_by_sword(
                &mut g,
                SwordBlow::Slash,
                Tier::Militia,
                ahead(0.6),
                seen(strength)
            ),
            HitOutcome::Killed,
            "{strength}"
        );
        assert_eq!((g.state, g.points), (AwarenessState::Dead, 0));
        // A quick body shot wounds him as it wounds any unaware guard; it
        // does not glance off.
        let mut g = sleeper();
        let power = bow::MIN_RELEASE_POWER;
        assert_eq!(
            hit_by_arrow(
                &mut g,
                ArrowKind::Broadhead,
                HitZone::Body,
                power,
                ahead(5.0),
                seen(strength)
            ),
            HitOutcome::Wounded,
            "{strength}"
        );
        assert_eq!(
            (g.state, g.points),
            (AwarenessState::Alerted, BODY_ARROW_POINTS)
        );
        // A guard with open eyes at the same strength sees the blade.
        let mut g = guard();
        assert_eq!(
            hit_by_sword(
                &mut g,
                SwordBlow::Slash,
                Tier::Militia,
                ahead(0.6),
                seen(strength)
            ),
            HitOutcome::Wounded,
            "{strength}"
        );
        assert_eq!((g.state, g.points), (AwarenessState::Alerted, SLASH_POINTS));
        let mut g = guard();
        assert_eq!(
            hit_by_arrow(
                &mut g,
                ArrowKind::Broadhead,
                HitZone::Body,
                power,
                ahead(5.0),
                seen(strength)
            ),
            HitOutcome::Startled,
            "{strength}"
        );
        assert_eq!((g.state, g.points), (AwarenessState::Investigating, 0));
    }
    // A sleeper who bumped into the player is awake to it: wounded from
    // the front, killed from behind.
    let mut g = sleeper();
    assert_eq!(
        hit_by_sword(&mut g, SwordBlow::Slash, Tier::Militia, ahead(0.6), BUMPED),
        HitOutcome::Wounded
    );
    assert_eq!((g.state, g.points), (AwarenessState::Alerted, SLASH_POINTS));
    let mut g = sleeper();
    assert_eq!(
        hit_by_sword(&mut g, SwordBlow::Slash, Tier::Militia, behind(0.6), BUMPED),
        HitOutcome::Killed
    );
    assert_eq!((g.state, g.points), (AwarenessState::Dead, 0));
}

#[test]
fn a_blade_kills_only_a_guard_who_is_not_hunting_and_does_not_see_it_coming() {
    // The truth table of "unaware" for a sword (Q62, Q78): every state on
    // his feet, a cut from the front, the side and behind, seen or not.
    let side = V3::new(1.0, 0.0, 0.0);
    // Just inside and just outside "behind" (dot -0.2).
    let rear_edge = V3::new(0.97, 0.0, 0.21);
    let side_edge = V3::new(0.98, 0.0, 0.19);
    let states = [
        AwarenessState::Routine,
        AwarenessState::Suspicious,
        AwarenessState::Investigating,
        AwarenessState::Guarded,
        AwarenessState::Alerted,
        AwarenessState::Pursuit,
        AwarenessState::Searching,
    ];
    for state in states {
        for (from, from_behind) in [
            (ahead(1.0), false),
            (side, false),
            (side_edge, false),
            (rear_edge, true),
            (behind(1.0), true),
        ] {
            for sight in [UNSEEN, seen(0.0222), BUMPED] {
                let mut g = guard_in(state, Some(ahead(3.0)));
                let unaware = !state.is_alert() && (sight.strength <= 0.0 || from_behind);
                let want = if unaware {
                    (HitOutcome::Killed, AwarenessState::Dead, 0)
                } else {
                    (HitOutcome::Wounded, AwarenessState::Alerted, SLASH_POINTS)
                };
                let got = hit_by_sword(&mut g, SwordBlow::Slash, Tier::Militia, from, sight);
                let pursuing = state == AwarenessState::Pursuit && !unaware;
                let want_state = if pursuing {
                    AwarenessState::Pursuit
                } else {
                    want.1
                };
                assert_eq!(
                    (got, g.state, g.points),
                    (want.0, want_state, want.2),
                    "{state:?} from {from:?} {sight:?}"
                );
            }
        }
    }
    // A blade that comes from where he stands has no direction: it is not
    // from behind.
    let mut g = guard();
    let at = g.pos;
    assert_eq!(
        hit_by_sword(&mut g, SwordBlow::Slash, Tier::Militia, at, seen(0.5)),
        HitOutcome::Wounded
    );
}

// ---- determinism and persistence -------------------------------------------

#[test]
fn same_seed_same_story() {
    let script = [
        hearing(V3::new(3.0, 0.0, 0.0), 0.2),
        quiet(),
        seeing(ahead(6.0), 0.8),
        seeing(ahead(6.0), 0.8),
        quiet(),
        hearing(V3::new(-3.0, 0.0, 1.0), 0.5),
    ];
    let mut a = Guard::new(GuardId(1), V3::ZERO, vec![ahead(10.0)], 1234);
    let mut b = a.clone();
    for _ in 0..20 {
        for p in &script {
            assert_eq!(tick(&mut a, p, 0.25), tick(&mut b, p, 0.25));
        }
    }
    assert_eq!(a, b);
}

#[test]
fn guard_round_trips_through_json() {
    let mut g = Guard::new(GuardId(3), V3::new(1.0, 0.0, 2.0), vec![ahead(4.0)], 77);
    body_hit(&mut g, ArrowKind::Poison, ahead(3.0));
    g.known_bodies.push(V3::new(5.0, 0.0, 5.0));
    let json = serde_json::to_string(&g).unwrap();
    let back: Guard = serde_json::from_str(&json).unwrap();
    assert_eq!(back, g);
}

// ---- bodies ---------------------------------------------------------------

#[test]
fn a_bumped_guard_sees_the_player_at_full_strength_in_any_light_and_direction() {
    let g = guard();
    // Behind him, in the dark, beyond his view: nothing without the bump.
    let mut p = seeing(V3::new(0.0, 0.0, 30.0), 0.0);
    close(sees_player(&g, &p), 0.0);
    p.bumped = true;
    close(sees_player(&g, &p), 1.0);
    // The bump is not felt through a wall.
    p.line_of_sight = false;
    close(sees_player(&g, &p), 0.0);
}

fn held_for(seconds: f32) -> Perception {
    Perception {
        held_for: seconds,
        ..Perception::default()
    }
}

#[test]
fn a_guard_held_by_another_on_his_post_counts_as_arrived() {
    let post = ahead(1.05);
    let mut g = Guard::new(GuardId(1), V3::ZERO, vec![post, ahead(-5.0)], 7);
    let walking = tick(&mut g, &quiet(), DT);
    assert_eq!(walking.desired_move, Some(post), "free: walks on");
    let out = tick(&mut g, &held_for(DT), DT);
    assert_eq!(out, GuardOutput::default(), "held: stands at the post");
    close(g.wait_timer, DT);
    close(
        HELD_ARRIVE_RADIUS,
        ARRIVE_RADIUS + crate::body::BODY_CONTACT,
    );
    // Further than one body past the arrival radius he walks on, until he
    // has been held for HELD_WAIT seconds.
    let far = ahead(1.2);
    let mut g = Guard::new(GuardId(1), V3::ZERO, vec![far, ahead(-5.0)], 7);
    let out = tick(&mut g, &held_for(HELD_WAIT - 0.01), DT);
    assert_eq!(out.desired_move, Some(far));
    let out = tick(&mut g, &held_for(HELD_WAIT), DT);
    assert_eq!(out.desired_move, None, "waited long enough: arrived");
    close(g.wait_timer, DT);
    close(HELD_WAIT, 3.0);
}

#[test]
fn a_held_guard_investigates_and_searches_from_behind_the_body() {
    let mut g = guard_in(AwarenessState::Investigating, Some(ahead(0.9)));
    g.suspicion = 0.7;
    let out = tick(&mut g, &held_for(DT), DT);
    assert_eq!(out.desired_move, None, "looks around");
    close(g.wait_timer, DT);
    let mut s = guard_in(AwarenessState::Searching, Some(ahead(0.9)));
    s.search_points = vec![ahead(0.9), ahead(6.0)];
    let out = tick(&mut s, &held_for(DT), DT);
    assert_eq!(out.desired_move, None, "pauses at the point");
    close(s.wait_timer, DT);
    // Free again, he pauses out his time at the point all the same, then
    // walks to the next one.
    let out = tick(&mut s, &quiet(), DT);
    assert_eq!(out.desired_move, None, "pauses on");
    run(&mut s, &quiet(), 14, DT);
    let out = tick(&mut s, &quiet(), DT);
    assert_eq!(s.search_index, 1);
    assert_eq!(out.desired_move, Some(ahead(6.0)));
}

#[test]
fn a_guard_who_began_to_wait_at_his_post_waits_on_when_no_longer_held() {
    let far = ahead(1.2);
    let mut g = Guard::new(GuardId(1), V3::ZERO, vec![far, ahead(-5.0)], 7);
    let out = tick(&mut g, &held_for(HELD_WAIT), DT);
    assert_eq!(out.desired_move, None);
    // Standing, he is held no longer, yet he waits out his time there.
    let mut ticks = 1;
    while g.patrol_index == 0 {
        let out = tick(&mut g, &quiet(), DT);
        assert_eq!(out.desired_move, None, "tick {ticks}");
        ticks += 1;
        assert!(ticks <= 21, "waits no longer than his patrol wait");
    }
    assert!(ticks >= 19, "waited {ticks} ticks");
    let out = tick(&mut g, &quiet(), DT);
    assert_eq!(
        out.desired_move,
        Some(ahead(-5.0)),
        "then walks to his next post"
    );
}

#[test]
fn a_guard_looking_around_walks_to_a_new_glimpse_and_starts_his_look_again() {
    // He has looked around at the spot for 2 s.
    let mut g = guard_in(AwarenessState::Investigating, Some(V3::ZERO));
    g.suspicion = 0.7;
    run(&mut g, &quiet(), 20, DT);
    close(g.wait_timer, 2.0);
    // A dim glimpse 3 m ahead: too faint to alert him, but he walks there.
    let glimpse = ahead(3.0);
    let out = tick(&mut g, &seeing(glimpse, 0.05), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert_eq!(g.last_known, Some(glimpse));
    assert_eq!(out.desired_move, Some(glimpse), "walks to the glimpse");
    close(g.wait_timer, 0.0);
    // There he looks around for the full 4 s again.
    g.pos = glimpse;
    run(&mut g, &quiet(), 39, DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    // The 40th tick of 0.1 s may round just below 4 s.
    run(&mut g, &quiet(), 2, DT);
    assert_eq!(g.state, AwarenessState::Routine);
}

#[test]
fn a_glimpse_where_he_stands_does_not_restart_his_look() {
    let mut g = guard_in(AwarenessState::Investigating, Some(V3::ZERO));
    g.suspicion = 0.7;
    run(&mut g, &quiet(), 20, DT);
    // A glimpse within the arrival radius: he looks on, the clock runs on.
    let out = tick(&mut g, &seeing(ahead(0.4), 0.05), DT);
    assert_eq!(g.last_known, Some(ahead(0.4)));
    assert_eq!(out.desired_move, None);
    close(g.wait_timer, 2.1);
}

#[test]
fn a_glimpse_does_not_cut_a_patrol_wait_short() {
    // Waiting at his post in Routine, a faint glimpse moves his last known
    // point but not his post: his wait runs on.
    let post = ahead(0.0);
    let mut g = Guard::new(GuardId(1), V3::ZERO, vec![post, ahead(-5.0)], 7);
    run(&mut g, &quiet(), 5, DT);
    close(g.wait_timer, 0.5);
    tick(&mut g, &seeing(ahead(3.0), 0.05), DT);
    assert_eq!(g.state, AwarenessState::Routine);
    close(g.wait_timer, 0.6);
}

#[test]
fn a_held_guard_looking_around_short_of_the_spot_finishes_his_look() {
    // Held by another guard for 3 s, 3 m short of the spot, he counts as
    // there: his look runs on and ends after 4 s, though he never reached it.
    let mut g = guard_in(AwarenessState::Investigating, Some(ahead(3.0)));
    g.suspicion = 0.7;
    run(&mut g, &held_for(HELD_WAIT), 39, DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    run(&mut g, &held_for(HELD_WAIT), 2, DT);
    assert_eq!(g.state, AwarenessState::Routine);
}

// ---- sentries and lures (Q74, BUG-009) ------------------------------------

/// A sentry standing at the first of his posts, (0, 0, 0) and (2, 0, 0),
/// with his eyes 1.6 m up.
fn sentry() -> Guard {
    Guard::new(
        GuardId(1),
        V3::new(0.0, 1.6, 0.0),
        vec![V3::ZERO, V3::new(2.0, 0.0, 0.0)],
        7,
    )
}

/// A blunt arrow that lands at `pos`, heard at `loudness` in the open,
/// by a sentry or by somebody else.
fn lure_at(pos: V3, loudness: f32, sentry: bool) -> Perception {
    Perception {
        noises: vec![NoiseEvent {
            pos,
            loudness,
            kind: NoiseKind::ArrowImpact,
        }],
        lure: Some(pos),
        sentry,
        ..Perception::default()
    }
}

/// Nothing to hear or see, for a sentry.
fn on_watch() -> Perception {
    Perception {
        sentry: true,
        ..quiet()
    }
}

/// Ticks a sentry quietly until he is back in Routine, at most `seconds`.
fn calm_down(g: &mut Guard, seconds: f32) {
    let mut t = 0.0;
    while g.state != AwarenessState::Routine {
        assert!(t < seconds, "still {:?} after {t} s", g.state);
        tick(g, &on_watch(), DT);
        t += DT;
    }
}

#[test]
fn a_sentry_at_his_post_walks_over_to_look_at_a_lure_that_only_turns_others() {
    // Heard at 0.15, the lure adds 0.44 to his suspicion: enough to turn
    // anybody to it, not enough to walk over.
    let far = V3::new(-10.0, 0.0, 0.0);
    let mut other = sentry();
    let out = tick(&mut other, &lure_at(far, 0.15, false), DT);
    assert_eq!(other.state, AwarenessState::Suspicious);
    assert_eq!(out.desired_move, None, "only turns");
    let mut g = sentry();
    let out = tick(&mut g, &lure_at(far, 0.15, true), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert!(is_kind(out.bark, Bark::Investigating));
    close(g.suspicion, INVESTIGATE_AT);
    assert_eq!(g.last_known, Some(far));
    // At his walking pace, at most 8 m from his post: 2 m short of it.
    assert_eq!(out.desired_move, Some(V3::new(-8.0, 0.0, 0.0)));
    close(out.speed, g.params.walk_speed);
    // There he looks around for 4 s and goes back to his post.
    g.pos = V3::new(-8.0, 1.6, 0.0);
    let out = tick(&mut g, &on_watch(), DT);
    assert_eq!(out.desired_move, None, "arrived");
    run(&mut g, &on_watch(), 38, DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    run(&mut g, &on_watch(), 2, DT);
    assert_eq!(g.state, AwarenessState::Routine);
    let out = tick(&mut g, &on_watch(), DT);
    assert_eq!(out.desired_move, Some(V3::ZERO), "back to his post");
}

#[test]
fn a_lure_works_again_only_when_the_sentry_is_back_at_his_post() {
    let mut g = sentry();
    tick(&mut g, &lure_at(V3::new(-10.0, 0.0, 0.0), 0.15, true), DT);
    g.pos = V3::new(-8.0, 1.6, 0.0);
    calm_down(&mut g, 5.0);
    // On his way back a second lure only turns him.
    let east = V3::new(12.0, 0.0, 0.0);
    let out = tick(&mut g, &lure_at(east, 0.15, true), DT);
    assert_eq!(g.state, AwarenessState::Suspicious);
    assert_eq!(out.desired_move, None);
    calm_down(&mut g, 6.0);
    // Back at a post he follows the next one, measured from the post
    // nearest to it: 8 m east of (2, 0, 0).
    g.pos = V3::new(0.0, 1.6, 0.0);
    tick(&mut g, &on_watch(), DT);
    let out = tick(&mut g, &lure_at(east, 0.15, true), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert_eq!(out.desired_move, Some(V3::new(10.0, 0.0, 0.0)));
}

#[test]
fn a_noise_while_the_sentry_looks_moves_his_look_within_the_leash() {
    // As for every guard, a noise he hears while he looks around draws his
    // look to it and starts it afresh, but a sentry's never goes beyond his
    // leash: a second arrow 12.8 m from his post sends him only 8 m that way.
    let mut g = sentry();
    tick(&mut g, &lure_at(V3::new(-10.0, 0.0, 0.0), 0.15, true), DT);
    g.pos = V3::new(-8.0, 1.6, 0.0);
    run(&mut g, &on_watch(), 20, DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.wait_timer, 2.0);
    let out = tick(&mut g, &lure_at(V3::new(-8.0, 0.0, -10.0), 1.0, true), DT);
    assert_eq!(g.state, AwarenessState::Investigating);
    close(g.wait_timer, 0.0);
    close_v(
        out.desired_move.unwrap(),
        V3::new(-8.0, 0.0, -10.0).scale(8.0 / 164.0_f32.sqrt()),
    );
}

#[test]
fn a_sentry_only_turns_to_a_noise_he_cannot_follow() {
    let turns = |g: &mut Guard, p: &Perception| {
        let out = tick(g, p, DT);
        assert_eq!(g.state, AwarenessState::Suspicious, "{p:?}");
        assert_eq!(out.desired_move, None, "{p:?}");
    };
    let far = V3::new(-10.0, 0.0, 0.0);
    // A noise that is no lure, or a lure from beyond a wall (the game
    // leaves `lure` empty then).
    turns(
        &mut sentry(),
        &Perception {
            lure: None,
            ..lure_at(far, 0.15, true)
        },
    );
    // A lure two metres and more above or below his posts: another floor.
    turns(
        &mut sentry(),
        &lure_at(V3::new(-10.0, 2.01, 0.0), 0.15, true),
    );
    turns(
        &mut sentry(),
        &lure_at(V3::new(-10.0, -2.01, 0.0), 0.15, true),
    );
    // A sentry with no posts.
    let mut lost = sentry();
    lost.patrol.clear();
    turns(&mut lost, &lure_at(far, 0.15, true));
    // A sentry more than half a metre off his round, the walk between his
    // posts.
    let mut off = sentry();
    off.pos = V3::new(1.0, 1.6, 0.6);
    turns(&mut off, &lure_at(far, 0.15, true));
    let mut beyond = sentry();
    beyond.pos = V3::new(2.6, 1.6, 0.0);
    turns(&mut beyond, &lure_at(far, 0.15, true));
    // A sentry with one post, 0.6 m from it.
    let mut single = sentry();
    single.patrol.truncate(1);
    single.pos = V3::new(0.0, 1.6, -0.6);
    turns(&mut single, &lure_at(far, 0.15, true));
    // On his round (half a metre off it, between his posts, half a metre
    // past a post, at his single post) and up to two metres above or below
    // it, he goes.
    let goes = |pos: V3, posts: usize, lure: V3| {
        let mut g = sentry();
        g.patrol.truncate(posts);
        g.pos = pos;
        tick(&mut g, &lure_at(lure, 0.15, true), DT);
        assert_eq!(g.state, AwarenessState::Investigating, "{pos:?} {lure:?}");
    };
    goes(V3::new(0.0, 1.6, 0.5), 2, V3::new(-4.0, 2.0, 0.0));
    goes(V3::new(1.0, 1.6, 0.0), 2, V3::new(-4.0, -2.0, 0.0));
    goes(V3::new(2.5, 1.6, 0.0), 2, far);
    goes(V3::new(0.0, 1.6, 0.5), 1, far);
}

#[test]
fn the_floor_under_a_lure_decides_whether_it_is_on_his_floor() {
    // A lure 3 m up a wall over his floor sends him; one 0.5 m above his
    // feet but over a floor 3.5 m up only turns him. With no floor known,
    // the lure's own height counts.
    let high = V3::new(-4.0, 3.0, 0.0);
    let with_floor = |floor: Option<f32>, pos: V3| {
        let mut g = sentry();
        let p = Perception {
            lure_floor: floor,
            ..lure_at(pos, 0.15, true)
        };
        tick(&mut g, &p, DT);
        g.state
    };
    assert_eq!(with_floor(Some(0.0), high), AwarenessState::Investigating);
    assert_eq!(with_floor(None, high), AwarenessState::Suspicious);
    let low = V3::new(-4.0, 0.5, 0.0);
    assert_eq!(with_floor(Some(3.5), low), AwarenessState::Suspicious);
    assert_eq!(with_floor(None, low), AwarenessState::Investigating);
}

#[test]
fn a_suspicious_sentry_at_his_post_follows_a_lure_too() {
    // He turned to a noise 3 s ago and has nearly calmed down: a lure now
    // adds 0.35 and leaves him below 0.6, yet at his post he walks over.
    let mut g = sentry();
    tick(&mut g, &lure_at(V3::new(-10.0, 0.0, 0.0), 0.12, false), DT);
    run(&mut g, &on_watch(), 29, DT);
    assert_eq!(g.state, AwarenessState::Suspicious);
    assert!(g.suspicion + NOISE_GAIN < INVESTIGATE_AT, "{}", g.suspicion);
    let out = tick(&mut g, &lure_at(V3::new(0.0, 0.0, 9.0), 0.12, true), DT);
    close(g.suspicion, INVESTIGATE_AT);
    assert_eq!(g.state, AwarenessState::Investigating);
    assert_eq!(out.desired_move, Some(V3::new(0.0, 0.0, 8.0)));
}

#[test]
fn a_calm_sentry_looks_no_farther_than_his_leash() {
    // A loud step 20 m off sends anybody to look; a sentry stops 8 m from
    // his post, looks around there and goes back.
    let step = Perception {
        noises: vec![NoiseEvent {
            pos: V3::new(-20.0, 0.0, 0.0),
            loudness: 1.0,
            kind: NoiseKind::Footstep(crate::stealth::Surface::Stone),
        }],
        ..Perception::default()
    };
    let mut other = sentry();
    let out = tick(&mut other, &step, DT);
    assert_eq!(other.state, AwarenessState::Investigating);
    assert_eq!(out.desired_move, Some(V3::new(-20.0, 0.0, 0.0)));
    let mut g = sentry();
    let sentry_step = Perception {
        sentry: true,
        ..step.clone()
    };
    let out = tick(&mut g, &sentry_step, DT);
    assert_eq!(out.desired_move, Some(V3::new(-8.0, 0.0, 0.0)));
    let out = tick(&mut g, &on_watch(), DT);
    assert_eq!(out.desired_move, Some(V3::new(-8.0, 0.0, 0.0)));
    g.pos = V3::new(-8.0, 1.6, 0.0);
    run(&mut g, &on_watch(), 41, DT);
    assert_eq!(g.state, AwarenessState::Routine);
}

#[test]
fn tethered_keeps_a_spot_within_the_leash_of_the_nearest_post() {
    let posts = [V3::ZERO, V3::new(2.0, 0.0, 0.0)];
    let near = V3::new(-3.0, 0.5, 4.0);
    assert_eq!(tethered(&posts, near), near, "5 m off: kept");
    let edge = V3::new(-8.0, 0.0, 0.0);
    assert_eq!(tethered(&posts, edge), edge, "8 m off: kept");
    close_v(
        tethered(&posts, V3::new(0.0, 3.0, -16.0)),
        V3::new(0.0, 0.0, -8.0),
    );
    close_v(
        tethered(&posts, V3::new(12.0, 0.0, 0.0)),
        V3::new(10.0, 0.0, 0.0),
    );
    assert_eq!(
        tethered(&[], V3::new(50.0, 0.0, 0.0)),
        V3::new(50.0, 0.0, 0.0)
    );
    close(LURE_LEASH, 8.0);
    close(LURE_RISE, 2.0);
}
