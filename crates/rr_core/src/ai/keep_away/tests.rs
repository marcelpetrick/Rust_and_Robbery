// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for keep away (combat design 6.4, plan v0.11.0 D10 and D21).

use super::*;
use crate::ai::fight::secs_to_micros;
use crate::ai::{
    Arms, AwarenessState as S, GuardId, REACQUIRE_SIGHT, contender, search_points, tick_armed,
};
use crate::math::tests::{close, close_v};
use crate::stealth::{NoiseEvent, NoiseKind};

/// Steps of 1/60 s, as the game's fixed step.
const DT: f32 = 1.0 / 60.0;
/// The step in microseconds.
fn step() -> Micros {
    secs_to_micros(DT)
}

fn sword() -> Arms {
    Arms {
        weapon: Weapon::Sword,
        grant: None,
    }
}

fn bare() -> Arms {
    Arms::default()
}

/// A guard with eyes at `at`, in `state`, who knows the player at `player`
/// and has shouted in this hunt.
fn hunter(state: AwarenessState, at: V3, player: V3) -> Guard {
    let mut g = Guard::new(GuardId(3), at, vec![at], 11);
    g.state = state;
    g.suspicion = 1.0;
    g.shouted = true;
    g.last_known = Some(player);
    g.facing = (player - at).horizontal().normalize();
    g
}

/// What a guard senses of a lit player at `player` in plain view.
fn view(player: V3) -> Perception {
    Perception {
        player_pos: player,
        player_visibility: 1.0,
        line_of_sight: true,
        ..Perception::default()
    }
}

/// The same player out of sight.
fn hidden(player: V3) -> Perception {
    Perception {
        line_of_sight: false,
        ..view(player)
    }
}

/// The same player on a top that no cell of the guard's floor reaches.
fn on_a_top(player: V3) -> Perception {
    Perception {
        cut_off: true,
        player_rise: 1.5,
        ..view(player)
    }
}

/// Moves the guard as the game would: straight towards his goal at his
/// speed, on the ground.
fn walk(g: &mut Guard, out: &GuardOutput) {
    let Some(to) = out.desired_move else {
        return;
    };
    let d = (to - g.pos).horizontal();
    let len = d.len();
    let stride = out.speed * DT;
    if len > 1e-6 {
        g.pos = g.pos
            + if stride >= len {
                d
            } else {
                d.scale(stride / len)
            };
    }
}

/// As [`walk`], but he stops a metre short of the player at `player`, as
/// the body rules stop him at his stand-off.
fn walk_short(g: &mut Guard, out: &GuardOutput, player: V3) {
    walk(g, out);
    let off = (g.pos - player).horizontal();
    if off.len() < 1.0 {
        let back = off.normalize().scale(1.0);
        g.pos = V3::new(player.x + back.x, g.pos.y, player.z + back.z);
    }
}

fn is_kind(bark: Option<Bark>, kind: fn(u8) -> Bark) -> bool {
    bark.is_some_and(|b| b == kind(b.variant()))
}

/// A servant who keeps away from the player at `player`, at `point`.
fn keeping(arms_point: V3, player: V3) -> Guard {
    let mut g = hunter(S::Pursuit, arms_point, player);
    g.away = KeepAway {
        point: Some(arms_point),
        clock: Some(0),
        ..KeepAway::default()
    };
    g
}

#[test]
fn a_servant_in_pursuit_never_takes_the_token_and_keeps_away() {
    let player = V3::new(0.0, 1.6, -1.0);
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    // Called by a colleague, he has not shouted in this hunt.
    g.shouted = false;
    let p = view(player);
    let rival = contender(&g, &p, Weapon::Unarmed, DT);
    assert_eq!((rival.phase, rival.ready), (None, None));
    let out = tick_armed(&mut g, &p, bare(), DT);
    let point = V3::new(0.0, 1.6, BACK_OFF - 1.0);
    assert_eq!(g.state, S::Pursuit);
    assert_eq!(g.fight, None);
    assert_eq!(g.away.point, Some(point));
    assert_eq!(out.desired_move, Some(point));
    close(out.speed, g.params.walk_speed);
    assert_eq!(out.face, Some(player));
    assert!(out.shout_alert, "he calls for help");
    assert!(out.hide, "the game may hide him");
    assert!(g.shouted);
    let mut shouts = 1;
    for _ in 0..180 {
        let rival = contender(&g, &p, Weapon::Unarmed, DT);
        assert_eq!((rival.phase, rival.ready), (None, None));
        let out = tick_armed(&mut g, &p, bare(), DT);
        assert_eq!(out.fight, FightCues::default());
        assert!(!out.hide);
        shouts += usize::from(out.shout_alert);
        walk(&mut g, &out);
    }
    assert_eq!(shouts, 1);
    assert_eq!(g.fight, None);
    close(flat(g.pos, player), BACK_OFF);
}

fn flat(a: V3, b: V3) -> f32 {
    (a - b).horizontal().len()
}

use crate::ai::FightCues;

#[test]
fn a_guard_keeping_away_who_loses_the_player_searches_and_goes_back_to_his_round() {
    let player = V3::new(0.0, 1.6, -6.0);
    let point = V3::new(0.0, 1.6, 2.0);
    let mut g = keeping(point, player);
    let p = hidden(player);
    // 2 s without the player: still keeping away one step before.
    let steps = usize::try_from(LOST_AFTER.div_ceil(step())).unwrap();
    for _ in 1..steps {
        let out = tick_armed(&mut g, &p, bare(), DT);
        assert_eq!(g.state, S::Pursuit);
        assert_eq!(out.desired_move, Some(point));
    }
    let out = tick_armed(&mut g, &p, bare(), DT);
    assert_eq!(g.state, S::Searching);
    assert!(is_kind(out.bark, Bark::LostTarget));
    assert_eq!(g.search_points[0], point);
    assert!(!g.away.keeping());
    let mut barks = Vec::new();
    for _ in 0..60 * 60 {
        let out = tick_armed(&mut g, &p, bare(), DT);
        barks.extend(out.bark);
        walk(&mut g, &out);
        if g.state == S::Routine {
            break;
        }
    }
    assert_eq!(g.state, S::Routine);
    assert!(
        is_kind(barks.first().copied(), Bark::SearchGiveUp),
        "{barks:?}"
    );
    assert!(
        is_kind(barks.last().copied(), Bark::BackToRoutine),
        "{barks:?}"
    );
    assert_eq!(barks.len(), 2, "{barks:?}");
}

#[test]
fn a_search_from_keep_away_is_centred_at_the_hiding_place() {
    let player = V3::new(5.0, 1.6, -6.0);
    let point = V3::new(-3.0, 1.6, 4.0);
    let mut g = keeping(point, player);
    g.away.unseen = LOST_AFTER - step();
    let out = tick_armed(&mut g, &hidden(player), bare(), DT);
    assert_eq!(g.state, S::Searching);
    assert_eq!(g.last_known, Some(player));
    assert_eq!(g.search_points[0], point);
    assert_eq!(out.desired_move, Some(point));
    // A search after a pursuit starts where he last saw the player.
    let mut chaser = hunter(S::Pursuit, point, player);
    tick_armed(&mut chaser, &hidden(player), sword(), DT);
    assert_eq!(chaser.search_points[0], player);
}

#[test]
fn a_guard_who_cannot_fight_you_and_finds_you_in_his_search_keeps_away_again_without_running_in() {
    let player = V3::new(0.0, 1.6, -6.0);
    let at = V3::new(0.0, 1.6, 0.0);
    let searcher = || {
        let mut g = hunter(S::Searching, at, V3::new(0.0, 1.6, 3.0));
        // He looks towards the player, away from where he last saw him.
        g.facing = V3::FORWARD;
        g.search_points = search_points(V3::new(0.0, 1.6, 3.0), &mut g.rng);
        g.away = KeepAway {
            clock: Some(4_000_000),
            lost_said: true,
            ..KeepAway::default()
        };
        g
    };
    // A servant, and a swordsman whom no cell reaches: back to keep away in
    // the same step, without a run at the player, a line or a shout.
    for (arms, p) in [(bare(), view(player)), (sword(), on_a_top(player))] {
        let mut g = searcher();
        let out = tick_armed(&mut g, &p, arms, DT);
        assert_eq!(g.state, S::Pursuit, "{arms:?}");
        let point = g.away.point.expect("keeps away");
        // Already farther than `BACK_OFF` from the player, he holds there.
        close_v(point, at);
        assert_eq!(out.desired_move, Some(point));
        close(out.speed, g.params.walk_speed);
        assert_eq!(out.bark, None);
        assert!(!out.shout_alert);
        assert_eq!(g.away.clock, Some(4_000_000 + step()));
        assert_eq!(g.last_known, Some(player));
    }
    // A swordsman who can fight runs in, as today.
    let mut g = searcher();
    let out = tick_armed(&mut g, &view(player), sword(), DT);
    assert_eq!(g.state, S::Pursuit);
    assert!(!g.away.keeping());
    assert_eq!(out.desired_move, Some(player));
    assert!(is_kind(out.bark, Bark::Spotted));
    // A faint shape is not enough for either.
    let mut g = searcher();
    let faint = Perception {
        player_visibility: REACQUIRE_SIGHT * 0.25,
        ..view(player)
    };
    tick_armed(&mut g, &faint, bare(), DT);
    assert_eq!(g.state, S::Searching);
}

#[test]
fn an_armed_guard_keeps_away_after_a_second_without_a_cell() {
    let player = V3::new(0.0, 3.1, -6.0);
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    let p = on_a_top(player);
    let steps = usize::try_from(CUT_OFF_LIMIT.div_ceil(step())).unwrap();
    for i in 1..steps {
        let out = tick_armed(&mut g, &p, sword(), DT);
        assert!(!g.away.keeping(), "step {i}");
        // Meanwhile he stands and watches him: a step nearer cannot bring
        // a cell, and below a high top it would take the player out of his
        // view.
        assert_eq!(out.desired_move, None, "step {i}");
        assert_eq!(out.speed, 0.0, "step {i}");
        assert_eq!(out.face, Some(player), "step {i}");
        assert!(!out.hide && !out.shout_alert, "step {i}");
        assert_eq!(g.away.cut_off, step() * u32::try_from(i).unwrap());
    }
    let out = tick_armed(&mut g, &p, sword(), DT);
    assert!(g.away.keeping());
    assert!(out.hide);
    assert!(!out.shout_alert, "he shouted at his alert");
    assert_eq!(g.away.cut_off, 0);
    // One step with a cell that reaches him starts the count again.
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    for _ in 1..steps {
        tick_armed(&mut g, &p, sword(), DT);
    }
    tick_armed(&mut g, &view(player), sword(), DT);
    assert_eq!(g.away.cut_off, 0);
    tick_armed(&mut g, &p, sword(), DT);
    assert!(!g.away.keeping());
}

#[test]
fn keep_away_gives_up_20_s_after_it_first_began_in_a_hunt() {
    let player = V3::new(0.0, 1.6, -6.0);
    // He sees the player all the time, or loses him into a long search
    // after 5 s: either way the hunt ends 20 s after he first kept away.
    for lose_at in [None, Some(300usize)] {
        let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
        g.params.search_duration = 60.0;
        let out = tick_armed(&mut g, &view(player), bare(), DT);
        assert!(out.hide);
        assert_eq!(g.away.clock, Some(0));
        let mut gave_up = None;
        for i in 1..=1300usize {
            let p = if lose_at.is_some_and(|at| i >= at) {
                hidden(player)
            } else {
                view(player)
            };
            let out = tick_armed(&mut g, &p, bare(), DT);
            walk(&mut g, &out);
            if g.state == S::Guarded {
                assert!(is_kind(out.bark, Bark::SearchGiveUp));
                gave_up = Some(i);
                break;
            }
        }
        let want = usize::try_from(KEEP_AWAY_LIMIT.div_ceil(step())).unwrap();
        assert_eq!(gave_up, Some(want), "lost at {lose_at:?}");
        assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
        assert_eq!(g.away.clock, None);
    }
}

#[test]
fn a_guard_who_fights_when_the_clock_runs_out_fights_on_and_gives_up_when_he_would_keep_away() {
    let player = V3::new(0.0, 1.6, -3.0);
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    g.away.clock = Some(KEEP_AWAY_LIMIT);
    let out = tick_armed(&mut g, &view(player), sword(), DT);
    assert_eq!(g.state, S::Pursuit);
    assert_eq!(out.desired_move, Some(player));
    let steps = usize::try_from(CUT_OFF_LIMIT.div_ceil(step())).unwrap();
    let mut last = GuardOutput::default();
    for _ in 0..steps {
        last = tick_armed(&mut g, &on_a_top(player), sword(), DT);
    }
    assert_eq!(g.state, S::Guarded);
    assert!(is_kind(last.bark, Bark::SearchGiveUp));
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
}

#[test]
fn a_search_from_keep_away_that_ends_early_sets_the_give_up_mark() {
    let player = V3::new(0.0, 1.6, -6.0);
    let ends_with = |kept_away: bool| {
        let mut g = hunter(S::Searching, V3::new(0.0, 1.6, 4.0), player);
        g.search_points = vec![V3::new(0.0, 1.6, 4.0)];
        if kept_away {
            g.away = KeepAway {
                clock: Some(3_000_000),
                lost_said: true,
                ..KeepAway::default()
            };
        }
        let mut last = GuardOutput::default();
        for _ in 0..200 {
            last = tick_armed(&mut g, &hidden(player), bare(), DT);
            if g.state != S::Searching {
                break;
            }
        }
        assert_eq!(g.state, S::Guarded);
        assert!(is_kind(last.bark, Bark::SearchGiveUp));
        g.away
    };
    assert_eq!(
        ends_with(true),
        KeepAway {
            mark: Some(GIVE_UP_MEMORY),
            ..KeepAway::default()
        }
    );
    // A hunt without keep away leaves no mark.
    assert_eq!(ends_with(false), KeepAway::default());
}

/// A guard back from a hunt in which he kept away, with the full mark.
fn marked(state: AwarenessState, at: V3) -> Guard {
    let mut g = Guard::new(GuardId(5), at, vec![at], 13);
    g.state = state;
    g.away.mark = Some(GIVE_UP_MEMORY);
    if state == S::Guarded {
        g.suspicion = GUARDED_SUSPICION;
    }
    g
}

#[test]
fn the_give_up_mark_counts_only_on_his_round_out_of_sight() {
    let player = V3::new(0.0, 1.6, -5.0);
    let at = V3::new(0.0, 1.6, 0.0);
    // On guard he sees the servant's player: no suspicion, no last known
    // point, and the mark holds its time.
    let mut g = marked(S::Guarded, at);
    for _ in 0..300 {
        tick_armed(&mut g, &view(player), bare(), DT);
    }
    assert_eq!(g.state, S::Guarded);
    assert!(g.suspicion < GUARDED_SUSPICION);
    assert_eq!(g.last_known, None);
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
    // Out of sight on guard it holds too.
    tick_armed(&mut g, &hidden(player), bare(), DT);
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
    // After a noise, suspicious or investigating, it holds as well.
    let mut g = marked(S::Routine, at);
    let noise = Perception {
        noises: vec![NoiseEvent {
            pos: V3::new(2.0, 0.0, 0.0),
            loudness: 0.5,
            kind: NoiseKind::Door,
        }],
        ..view(player)
    };
    tick_armed(&mut g, &noise, bare(), DT);
    assert!(
        matches!(g.state, S::Suspicious | S::Investigating),
        "{:?}",
        g.state
    );
    for _ in 0..60 {
        tick_armed(&mut g, &hidden(player), bare(), DT);
    }
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
    // On his round he sees the player: nothing happens, and it holds.
    let mut g = marked(S::Routine, at);
    for _ in 0..600 {
        let out = tick_armed(&mut g, &view(player), bare(), DT);
        assert_eq!(out.bark, None);
    }
    assert_eq!((g.state, g.suspicion), (S::Routine, 0.0));
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
    // On his round without the player it runs out after 10 s.
    let steps = usize::try_from(GIVE_UP_MEMORY.div_ceil(step())).unwrap();
    for i in 1..steps {
        tick_armed(&mut g, &hidden(player), bare(), DT);
        let left = GIVE_UP_MEMORY - step() * u32::try_from(i).unwrap();
        assert_eq!(g.away.mark, Some(left));
    }
    tick_armed(&mut g, &hidden(player), bare(), DT);
    assert_eq!(g.away.mark, None);
    // Then the sight of the player makes him suspicious again.
    let out = tick_armed(&mut g, &view(player), bare(), DT);
    assert!(g.suspicion > 0.0);
    assert_eq!(out.bark, None);
}

#[test]
fn a_call_a_wound_or_a_body_clears_the_give_up_mark() {
    let at = V3::new(0.0, 1.6, 0.0);
    let mut called = marked(S::Routine, at);
    let call = Perception {
        allies_calling: vec![V3::new(3.0, 1.6, 0.0)],
        ..Perception::default()
    };
    tick_armed(&mut called, &call, bare(), DT);
    assert_eq!(
        (called.state, called.away),
        (S::Alerted, KeepAway::default())
    );
    let mut found = marked(S::Routine, at);
    let body = Perception {
        bodies_seen: vec![V3::new(2.0, 0.2, 0.0)],
        ..Perception::default()
    };
    tick_armed(&mut found, &body, bare(), DT);
    assert_eq!((found.state, found.away), (S::Alerted, KeepAway::default()));
    let mut hurt = marked(S::Routine, at);
    crate::ai::hit_by_arrow(
        &mut hurt,
        crate::inventory::ArrowKind::Broadhead,
        crate::ai::HitZone::Body,
        1.0,
        V3::new(0.0, 1.6, -4.0),
        crate::ai::Sight::default(),
    );
    assert_eq!((hurt.state, hurt.away), (S::Alerted, KeepAway::default()));
}

#[test]
fn a_guard_who_gave_up_starts_a_new_hunt_when_he_can_fight_you() {
    let player = V3::new(0.0, 1.6, -5.0);
    let at = V3::new(0.0, 1.6, 0.0);
    // Where no cell reaches the player, the mark hides him.
    let mut g = marked(S::Routine, at);
    for _ in 0..120 {
        tick_armed(&mut g, &on_a_top(player), sword(), DT);
    }
    assert_eq!((g.state, g.suspicion), (S::Routine, 0.0));
    assert_eq!(g.away.mark, Some(GIVE_UP_MEMORY));
    // Where one does, the mark goes at once and he hunts him as today.
    let out = tick_armed(&mut g, &view(player), sword(), DT);
    assert_eq!(g.away.mark, None);
    assert!(g.suspicion > 0.0);
    assert_eq!(out.bark, None);
    let mut shouts = 0;
    for _ in 0..120 {
        shouts += usize::from(tick_armed(&mut g, &view(player), sword(), DT).shout_alert);
    }
    assert!(g.state.is_alert(), "{:?}", g.state);
    assert_eq!(shouts, 1);
    // A servant never fights: the mark hides the player from him.
    let mut servant = marked(S::Routine, at);
    tick_armed(&mut servant, &view(player), bare(), DT);
    assert_eq!(servant.away.mark, Some(GIVE_UP_MEMORY));
}

#[test]
fn a_player_at_the_edge_of_a_top_who_steps_in_and_out_raises_one_alarm() {
    // A table 0.8 m high, so he sees the player from his stand-off.
    let player = V3::new(0.0, 2.4, -6.0);
    let mut g = Guard::new(
        GuardId(7),
        V3::new(0.0, 1.6, 0.0),
        vec![V3::new(0.0, 1.6, 0.0)],
        17,
    );
    let (mut shouts, mut kept, mut back) = (0, 0, 0);
    let mut was_keeping = false;
    for i in 0..60 * 15 {
        // Out of reach for 2 s, at the edge for 2 s, in turn.
        let p = Perception {
            cut_off: (i / 120) % 2 == 0,
            player_rise: 0.8,
            ..view(player)
        };
        let out = tick_armed(&mut g, &p, sword(), DT);
        shouts += usize::from(out.shout_alert);
        let keeping = g.away.keeping();
        kept += usize::from(keeping && !was_keeping);
        back += usize::from(!keeping && was_keeping);
        was_keeping = keeping;
        walk_short(&mut g, &out, player);
    }
    assert_eq!(shouts, 1);
    assert!(kept >= 2, "kept away {kept} times");
    assert!(back >= 2, "came back {back} times");
}

/// One minute with a lit player on a top that no cell of the guard's floor
/// reaches (plan D10, variants A and B). The guard sees all round
/// (`fov_deg` 360), so only walls hide the player: `hidden` says where he
/// cannot see him. `hide` is the hiding place the game gives. Returns the
/// barks with their step, the shouts, the steps of the hunt's end, and his
/// time on his round without the player and with him.
struct Minute {
    barks: Vec<(usize, Bark)>,
    shouts: Vec<usize>,
    hunt_end: Option<usize>,
    kept_from: Option<usize>,
    routine_unseen: usize,
    routine_seen: usize,
    states: Vec<AwarenessState>,
}

fn minute(hidden_at: fn(V3) -> bool, hide: V3, tune: fn(&mut Guard)) -> Minute {
    let post = V3::new(0.0, 1.6, 0.0);
    let player = V3::new(0.0, 3.1, -6.0);
    let mut g = Guard::new(GuardId(8), post, vec![post], 23);
    g.params.fov_deg = 360.0;
    tune(&mut g);
    let mut m = Minute {
        barks: Vec::new(),
        shouts: Vec::new(),
        hunt_end: None,
        kept_from: None,
        routine_unseen: 0,
        routine_seen: 0,
        states: Vec::new(),
    };
    for i in 0..60 * 60 {
        let p = Perception {
            line_of_sight: !hidden_at(g.pos),
            ..on_a_top(player)
        };
        let routine = g.state == S::Routine;
        let sees = crate::ai::sees_player(&g, &p) > 0.0;
        let mut out = tick_armed(&mut g, &p, sword(), DT);
        if out.hide {
            hide_at(&mut g, hide);
            out.desired_move = Some(hide);
            m.kept_from.get_or_insert(i);
        }
        if routine && m.hunt_end.is_some() {
            if sees {
                m.routine_seen += 1;
            } else {
                m.routine_unseen += 1;
            }
        }
        if g.state == S::Guarded && m.hunt_end.is_none() {
            m.hunt_end = Some(i);
        }
        m.barks.extend(out.bark.map(|b| (i, b)));
        if out.shout_alert {
            m.shouts.push(i);
        }
        m.states.push(g.state);
        walk_short(&mut g, &out, player);
    }
    m
}

/// The checks both variants share (plan D10).
fn one_alarm_and_back_to_his_round(m: &Minute, label: &str) {
    assert_eq!(m.shouts.len(), 1, "{label}: shouts at {:?}", m.shouts);
    let alarm = m.shouts[0];
    let count = |kind: fn(u8) -> Bark| {
        m.barks
            .iter()
            .filter(|(_, b)| is_kind(Some(*b), kind))
            .count()
    };
    for (kind, name) in [
        (Bark::Suspicious as fn(u8) -> Bark, "Suspicious"),
        (Bark::Investigating, "Investigating"),
        (Bark::Alerted, "Alerted"),
        (Bark::Spotted, "Spotted"),
        (Bark::LostTarget, "LostTarget"),
        (Bark::SearchGiveUp, "SearchGiveUp"),
        (Bark::BackToRoutine, "BackToRoutine"),
    ] {
        assert_eq!(count(kind), 1, "{label}: {name} in {:?}", m.barks);
    }
    assert_eq!(m.barks.len(), 7, "{label}: {:?}", m.barks);
    for (at, bark) in &m.barks {
        if is_kind(Some(*bark), Bark::Suspicious) || is_kind(Some(*bark), Bark::Investigating) {
            assert!(*at < alarm, "{label}: {bark:?} after the alarm");
        }
    }
    let end = m.hunt_end.expect("the hunt ends");
    let routine_from = end + 15 * 60 + 1;
    assert!(routine_from < 60 * 60, "{label}");
    assert!(
        m.states[routine_from..].iter().all(|s| *s == S::Routine),
        "{label}: on his round from {routine_from}"
    );
    assert!(
        m.routine_unseen < 10 * 60,
        "{label}: {} steps unseen",
        m.routine_unseen
    );
    assert!(
        m.routine_seen > 0,
        "{label}: he sees the player on his round"
    );
}

#[test]
fn a_player_in_view_on_a_top_for_60_s_raises_one_alarm_when_the_clock_runs_out() {
    // A nook a metre round the hiding place: every search point shows him
    // the player, so he keeps away and searches in turn until the clock.
    let hide = V3::new(0.0, 1.6, 2.0);
    let m = minute(
        |at| (at - V3::new(0.0, 1.6, 2.0)).horizontal().len() < 1.0,
        hide,
        |_| (),
    );
    one_alarm_and_back_to_his_round(&m, "A");
    let kept = m.kept_from.expect("he keeps away");
    let end = m.hunt_end.unwrap();
    let limit = usize::try_from(KEEP_AWAY_LIMIT.div_ceil(step())).unwrap();
    assert_eq!(end - kept, limit, "A: the hunt ends at the clock");
}

#[test]
fn a_player_in_view_on_a_top_for_60_s_raises_one_alarm_when_the_search_ends_early() {
    // Everything beyond a wall at z = 1 is out of the player's sight, the
    // hiding place 6 m behind it: no search point shows him the player, and
    // the search ends on its own before the clock.
    let hide = V3::new(0.0, 1.6, 7.0);
    let m = minute(|at| at.z > 1.0, hide, |g| g.params.search_duration = 10.0);
    one_alarm_and_back_to_his_round(&m, "B");
    let kept = m.kept_from.expect("he keeps away");
    let end = m.hunt_end.unwrap();
    let limit = usize::try_from(KEEP_AWAY_LIMIT.div_ceil(step())).unwrap();
    assert!(end - kept < limit, "B: the search ends before the clock");
}

#[test]
fn back_off_goes_4_m_straight_back_and_a_guard_over_the_player_backs_off_behind_himself() {
    let player = V3::new(1.0, 1.6, 1.0);
    let mut g = hunter(S::Pursuit, V3::new(1.0, 1.7, 2.0), player);
    assert_eq!(back_off(&g, player), V3::new(1.0, 1.7, 5.0));
    // 5 m off already: he stays where he is.
    g.pos = V3::new(1.0, 1.7, 6.0);
    assert_eq!(back_off(&g, player), g.pos);
    // Right over the player: behind himself.
    g.pos = V3::new(1.0, 2.0, 1.0);
    g.facing = V3::new(1.0, 0.0, 0.0);
    assert_eq!(back_off(&g, player), V3::new(-3.0, 2.0, 1.0));
}

#[test]
fn only_a_guard_who_keeps_away_takes_a_hiding_place() {
    let at = V3::new(0.0, 1.6, 0.0);
    let player = V3::new(0.0, 1.6, -5.0);
    let spot = V3::new(3.0, 1.6, 3.0);
    let mut g = hunter(S::Pursuit, at, player);
    hide_at(&mut g, spot);
    assert_eq!(g.away, KeepAway::default());
    let mut g = keeping(at, player);
    hide_at(&mut g, spot);
    assert_eq!(g.away.point, Some(spot));
}

#[test]
fn a_body_found_in_a_search_keeps_the_clock_of_the_hunt() {
    let at = V3::new(0.0, 1.6, 0.0);
    let mut g = hunter(S::Searching, at, V3::new(0.0, 1.6, -5.0));
    let hunt = KeepAway {
        clock: Some(5_000_000),
        lost_said: true,
        ..KeepAway::default()
    };
    g.away = hunt;
    let body = Perception {
        bodies_seen: vec![V3::new(0.0, 0.2, -2.0)],
        ..Perception::default()
    };
    tick_armed(&mut g, &body, bare(), DT);
    assert_eq!(g.state, S::Alerted);
    assert_eq!(
        g.away,
        KeepAway {
            clock: Some(5_000_000 + step()),
            ..hunt
        }
    );
}

#[test]
fn a_fight_under_way_goes_on_while_he_counts_and_a_blow_begun_ends_before_he_keeps_away() {
    use crate::ai::fight::openings::Hurt;
    use crate::ai::fight::{Fight, FightPhase, STRIKE, WIND_UP};
    let player = V3::new(0.0, 3.1, -1.2);
    let p = on_a_top(player);
    let fight = |phase| Fight {
        hurt: Hurt::default(),
        phase,
        elapsed: 0,
        pause: 5_000_000,
        out_of_reach: 0,
        unseen: 0,
    };
    // In the stand-off: the fight goes on for the second, then he keeps
    // away with no fight and no claim on a token.
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    g.fight = Some(fight(FightPhase::StandOff));
    let steps = usize::try_from(CUT_OFF_LIMIT.div_ceil(step())).unwrap();
    for i in 1..steps {
        tick_armed(&mut g, &p, sword(), DT);
        assert!(g.fight.is_some() && !g.away.keeping(), "step {i}");
    }
    tick_armed(&mut g, &p, sword(), DT);
    assert!(g.away.keeping());
    assert_eq!(g.fight, None);
    assert_eq!(contender(&g, &p, Weapon::Sword, DT).phase, None);
    // A wind-up begun as the second runs out: the blow runs to the end of
    // its strike, and then he keeps away.
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    g.fight = Some(fight(FightPhase::WindUp));
    g.away.cut_off = CUT_OFF_LIMIT - step();
    let blow = usize::try_from((WIND_UP + STRIKE).div_ceil(step())).unwrap();
    for i in 1..blow {
        tick_armed(&mut g, &p, sword(), DT);
        let phase = g.fight.map(|f| f.phase);
        assert!(
            matches!(phase, Some(FightPhase::WindUp | FightPhase::Strike)),
            "step {i}: {phase:?}"
        );
        assert!(!g.away.keeping(), "step {i}");
    }
    let kept = (0..3).any(|_| {
        tick_armed(&mut g, &p, sword(), DT);
        g.away.keeping()
    });
    assert!(kept, "{:?}", g.fight);
    assert_eq!(g.fight, None);
    assert_eq!(contender(&g, &p, Weapon::Sword, DT).phase, None);
}

#[test]
fn a_called_guard_who_had_given_up_does_not_call_again() {
    let player = V3::new(0.0, 1.6, -5.0);
    for gave_up in [false, true] {
        let mut g = marked(S::Routine, V3::new(0.0, 1.6, 0.0));
        if !gave_up {
            g.away.mark = None;
        }
        let call = Perception {
            allies_calling: vec![player],
            ..hidden(player)
        };
        tick_armed(&mut g, &call, bare(), DT);
        assert_eq!(g.state, S::Alerted, "gave up: {gave_up}");
        assert_eq!(g.away.mark, None, "the hunt is a new one");
        let calls = (0..300)
            .filter(|_| tick_armed(&mut g, &view(player), bare(), DT).shout_alert)
            .count();
        assert!(g.away.keeping());
        assert_eq!(calls, usize::from(!gave_up), "gave up: {gave_up}");
    }
}

#[test]
fn a_search_between_starts_the_second_without_a_cell_afresh() {
    let player = V3::new(0.0, 1.6, -3.0);
    let mut g = hunter(S::Pursuit, V3::new(0.0, 1.6, 0.0), player);
    for _ in 0..54 {
        tick_armed(&mut g, &on_a_top(player), sword(), DT);
    }
    assert!(g.away.cut_off > 0 && !g.away.keeping());
    tick_armed(&mut g, &hidden(player), sword(), DT);
    assert_eq!(g.state, S::Searching);
    assert_eq!(g.away.cut_off, 0);
}
