// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::ai::{
    AwarenessState, Bark, Guard, GuardOutput, HitOutcome, Perception, Sight, SwordBlow, Tier,
    contender, hit_by_sword, knock_out, tick_armed,
};
use crate::body::GUARD_STAND_OFF;
use crate::health::Health;
use crate::math::V3;
use crate::math::tests::close;

/// Eye height of the guard and the player in these tests.
const EYE: f32 = 1.6;

/// The player's eyes `d` metres in front of a guard at the origin, at
/// `deg` degrees to his right.
fn player_at(d: f32, deg: f32) -> V3 {
    let r = deg.to_radians();
    V3::new(r.sin() * d, EYE, -r.cos() * d)
}

/// A lit player in plain view at `pos`.
fn seen_at(pos: V3) -> Perception {
    Perception {
        player_pos: pos,
        player_visibility: 1.0,
        line_of_sight: true,
        ..Perception::default()
    }
}

/// A guard at the origin, facing the player, hunting him, who has shouted in
/// this hunt, in `fight`.
fn fighter(id: u32, fight: Option<Fight>) -> Guard {
    let mut g = Guard::new(GuardId(id), V3::new(0.0, EYE, 0.0), Vec::new(), 11);
    g.state = AwarenessState::Pursuit;
    g.suspicion = 1.0;
    g.shouted = true;
    g.fight = fight;
    g
}

fn in_phase(phase: FightPhase, elapsed: Micros, pause: Micros) -> Fight {
    Fight {
        elapsed,
        pause,
        ..Fight::new(phase)
    }
}

/// A guard in his stand-off whose pause ran out long ago.
fn ready_fighter(id: u32) -> Guard {
    fighter(
        id,
        Some(in_phase(FightPhase::StandOff, PAUSE_MAX, PAUSE_MIN)),
    )
}

const SWORD: Arms = Arms {
    weapon: Weapon::Sword,
    grant: None,
};

/// One fixed step as the game runs it: the tokens first, then each guard.
fn step(
    guards: &mut [Guard],
    p: &Perception,
    holders: &mut Vec<GuardId>,
    dt: f32,
) -> Vec<GuardOutput> {
    let contenders: Vec<Contender> = guards
        .iter()
        .map(|g| contender(g, p, Weapon::Sword, dt))
        .collect();
    let grant = share_tokens(holders, &contenders, secs_to_micros(dt));
    guards
        .iter_mut()
        .map(|g| {
            let arms = Arms {
                weapon: Weapon::Sword,
                grant: grant.filter(|gr| gr.id == g.id).map(|gr| gr.at),
            };
            tick_armed(g, p, arms, dt)
        })
        .collect()
}

/// Game time of each boundary of one blow of a ready guard before a still
/// player at 1.0 m, stepped by `dt`: the wind-up, the strike, the contact
/// (with its hit) and the end of the recovery.
fn timeline(dt: f32) -> (Micros, Micros, (Micros, bool), Micros) {
    let mut guards = [ready_fighter(1)];
    let p = seen_at(player_at(1.0, 0.0));
    let mut holders = Vec::new();
    let (mut wind_up, mut strike, mut contact, mut end) = (None, None, None, None);
    let mut now: Micros = 0;
    while end.is_none() {
        let out = step(&mut guards, &p, &mut holders, dt)[0];
        let d = secs_to_micros(dt);
        wind_up = wind_up.or(out.fight.wind_up.map(|at| now + at));
        strike = strike.or(out.fight.strike.map(|at| now + at));
        contact = contact.or(out.fight.contact.map(|c| (now + c.at, c.hit)));
        let fight = guards[0].fight.expect("he fights on");
        if contact.is_some() && fight.phase == FightPhase::StandOff {
            end = Some(now + d - fight.elapsed);
        }
        now += d;
        assert!(now < 3_000_000, "the blow never ended at {dt}");
    }
    (
        wind_up.unwrap(),
        strike.unwrap(),
        contact.unwrap(),
        end.unwrap(),
    )
}

#[test]
fn guard_attack_phases_have_their_set_times() {
    assert_eq!(timeline(0.01), (0, 600_000, (750_000, true), 1_550_000));
    assert_eq!(
        (WIND_UP, STRIKE, RECOVERY, STAGGER),
        (600_000, 150_000, 800_000, 250_000)
    );
    assert_eq!((PAUSE_MIN, PAUSE_MAX), (400_000, 800_000));
}

#[test]
fn guard_attack_phases_hold_at_10_30_and_144_fps() {
    for fps in [10.0, 30.0, 144.0] {
        assert_eq!(
            timeline(1.0 / fps),
            (0, 600_000, (750_000, true), 1_550_000),
            "{fps} fps"
        );
    }
}

#[test]
fn a_wind_up_begins_when_the_pause_ends_inside_a_step() {
    for fps in [10.0, 30.0, 60.0, 144.0] {
        let dt = 1.0 / fps;
        let mut guards = [fighter(1, Some(in_phase(FightPhase::StandOff, 0, 500_000)))];
        let p = seen_at(player_at(1.0, 0.0));
        let mut holders = Vec::new();
        let mut now: Micros = 0;
        let started = loop {
            let out = step(&mut guards, &p, &mut holders, dt)[0];
            if let Some(at) = out.fight.wind_up {
                break now + at;
            }
            now += secs_to_micros(dt);
        };
        assert_eq!(started, 500_000, "{fps} fps");
        assert_eq!(holders, vec![GuardId(1)]);
    }
}

#[test]
fn one_long_step_crosses_every_boundary_in_order() {
    let mut g = fighter(1, Some(in_phase(FightPhase::WindUp, 0, 0)));
    let p = seen_at(player_at(1.0, 0.0));
    let out = tick_armed(&mut g, &p, SWORD, 2.0);
    assert_eq!(out.fight.wind_up, None);
    assert_eq!(out.fight.strike, Some(600_000));
    assert_eq!(
        out.fight.contact,
        Some(Contact {
            at: 750_000,
            hit: true
        })
    );
    let fight = g.fight.unwrap();
    assert_eq!(fight.phase, FightPhase::StandOff);
    assert_eq!(fight.elapsed, 2_000_000 - 1_550_000);
}

#[test]
fn slash_spam_never_cancels_a_wind_up() {
    let mut g = fighter(1, None);
    g = Guard {
        fight: ready_fighter(1).fight,
        ..g
    };
    let p = seen_at(player_at(1.0, 0.0));
    let mut holders = Vec::new();
    let mut guards = [g];
    let dt = 0.05;
    let mut now: Micros = 0;
    let mut strike = None;
    let mut contact = None;
    for i in 0..20 {
        if i == 4 || i == 8 {
            // Cuts from his side: the first wounds him, the second meets the
            // parry of a guard wounded in this blow (one wound per blow).
            let outcome = hit_by_sword(
                &mut guards[0],
                SwordBlow::Slash,
                Tier::Professional,
                player_at(1.0, 90.0),
                Sight {
                    strength: 1.0,
                    bumped: false,
                },
            );
            let want = if i == 4 {
                HitOutcome::Wounded
            } else {
                HitOutcome::Parried
            };
            assert_eq!(outcome, want);
            assert_eq!(guards[0].fight.unwrap().phase, FightPhase::WindUp);
        }
        let out = step(&mut guards, &p, &mut holders, dt)[0];
        strike = strike.or(out.fight.strike.map(|at| now + at));
        contact = contact.or(out.fight.contact.map(|c| (now + c.at, c.hit)));
        now += secs_to_micros(dt);
    }
    assert_eq!(guards[0].points, 2);
    assert_eq!(guards[0].state, AwarenessState::Pursuit);
    assert_eq!(strike, Some(600_000));
    assert_eq!(contact, Some((750_000, true)));
}

/// Whether a strike 10 ms before its contact meets a player `d` metres
/// away on the ground, `deg` degrees off the guard's facing, with his
/// feet `rise` higher and his eyes `eye` above them, the guard's eyes at
/// `guard_eye`. A bump lets the guard see him outside his view cone.
fn strike_meets(guard_eye: f32, eye: f32, d: f32, deg: f32, rise: f32) -> bool {
    let mut g = fighter(1, Some(in_phase(FightPhase::Strike, STRIKE - 10_000, 0)));
    g.pos = V3::new(0.0, guard_eye, 0.0);
    let r = deg.to_radians();
    let mut p = seen_at(V3::new(r.sin() * d, rise + eye, -r.cos() * d));
    p.player_rise = rise;
    p.bumped = true;
    let out = tick_armed(&mut g, &p, SWORD, 0.02);
    let contact = out.fight.contact.expect("the strike reaches its contact");
    assert_eq!(contact.at, 10_000);
    assert_eq!(
        g.fight.unwrap().phase,
        FightPhase::Recovery,
        "{d} {deg} {rise}"
    );
    contact.hit
}

#[test]
fn a_strike_lands_only_within_1_25_m_and_60_degrees() {
    // (guard eye, player eye above his feet, ground distance, degrees off
    // the guard's facing, rise of the player's feet, hit)
    let cases = [
        (1.6, 1.6, 1.0, 0.0, 0.0, true),
        (1.6, 1.6, 1.25, 0.0, 0.0, true),
        (1.6, 1.6, 1.26, 0.0, 0.0, false),
        (1.6, 1.6, 1.0, 59.0, 0.0, true),
        (1.6, 1.6, 1.0, -59.0, 0.0, true),
        (1.6, 1.6, 1.0, 61.0, 0.0, false),
        (1.6, 1.6, 1.0, -61.0, 0.0, false),
        // A crouched player beside a tall guard: the eyes do not count.
        (1.70, 0.88, 1.25, 0.0, 0.0, true),
        (1.70, 0.88, 1.4, 0.0, 0.0, false),
        // Just below the height band: still the guard's own reach.
        (1.6, 1.6, 1.25, 0.0, 0.29, true),
        (1.6, 1.6, 1.3, 0.0, 0.29, false),
        // In the height band, up or down: 1.6 m.
        (1.6, 1.6, 1.6, 0.0, 0.3, true),
        (1.6, 1.6, 1.6, 0.0, -0.3, true),
        (1.6, 1.6, 1.6, 0.0, 1.6, true),
        (1.6, 1.6, 1.61, 0.0, 1.6, false),
        // A player on a wall top above is out of reach, though close.
        (1.6, 1.6, 1.5, 0.0, 1.7, false),
    ];
    for (guard_eye, eye, d, deg, rise, hit) in cases {
        assert_eq!(
            strike_meets(guard_eye, eye, d, deg, rise),
            hit,
            "{guard_eye} {eye} {d} {deg} {rise}"
        );
    }
}

#[test]
fn a_crouched_player_one_step_below_is_caught() {
    // The tallest guard's eyes at 1.72 m, a crouched player (eyes 0.88 m
    // above his feet) one 0.3 m step down: reach compares the feet.
    for ground in [1.0, 1.25, 1.6] {
        assert!(strike_meets(1.72, 0.88, ground, 0.0, -0.3), "{ground}");
    }
    assert!(!strike_meets(1.72, 0.88, 1.61, 0.0, -0.3));
}

#[test]
fn a_player_on_a_1_5_m_crate_is_caught() {
    assert!(strike_meets(1.6, 1.6, 1.5, 0.0, 1.5));
    // Crouched up there makes no difference: the feet count.
    assert!(strike_meets(1.6, 0.88, 1.5, 0.0, 1.5));
}

#[test]
fn a_guard_walks_up_to_a_still_player_with_his_weapon_up() {
    // Beyond 2.0 m he runs as in any pursuit, with no fight.
    let mut g = fighter(1, None);
    let far = seen_at(player_at(2.1, 0.0));
    let out = tick_armed(&mut g, &far, SWORD, 0.1);
    assert_eq!(g.fight, None);
    close(out.speed, 3.8);
    // Within 2.0 m he walks up with his weapon up.
    let near = seen_at(player_at(1.9, 0.0));
    let out = tick_armed(&mut g, &near, SWORD, 0.1);
    assert_eq!(g.fight.unwrap().phase, FightPhase::Approach);
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert_eq!(out.desired_move, Some(near.player_pos));
    assert_eq!(out.face, Some(near.player_pos));
    close(out.speed, 1.4);
    // Once the player is within his reach he holds the stand-off and waits
    // for his pause.
    let at = seen_at(player_at(1.25, 0.0));
    let out = tick_armed(&mut g, &at, SWORD, 0.1);
    let fight = g.fight.unwrap();
    assert_eq!(fight.phase, FightPhase::StandOff);
    assert!((PAUSE_MIN..=PAUSE_MAX).contains(&fight.pause), "{fight:?}");
    assert_eq!(fight.elapsed, 100_000);
    assert_eq!(out.desired_move, Some(at.player_pos));
    close(out.speed, 3.8);
    assert_eq!(out.fight, FightCues::default());
}

#[test]
fn an_unarmed_guard_in_pursuit_never_fights() {
    let mut g = fighter(1, None);
    let near = seen_at(player_at(1.0, 0.0));
    let unarmed = Arms {
        weapon: Weapon::Unarmed,
        grant: Some(0),
    };
    for _ in 0..30 {
        let out = tick_armed(&mut g, &near, unarmed, 0.1);
        assert_eq!(out.fight, FightCues::default());
        // He keeps away instead (combat design 6.4, F6).
        assert_ne!(out.desired_move, Some(near.player_pos));
    }
    assert_eq!(g.fight, None);
    assert!(g.away.keeping());
    assert_eq!(contender(&g, &near, Weapon::Unarmed, 0.1).ready, None);
}

#[test]
fn the_stand_off_pause_is_seeded_between_0_4_and_0_8_s() {
    let pauses: Vec<Micros> = (0..40)
        .map(|seed| {
            let mut g = fighter(1, None);
            g.rng = crate::rng::SplitMix64::new(seed);
            tick_armed(&mut g, &seen_at(player_at(1.0, 0.0)), SWORD, 0.01);
            g.fight.unwrap().pause
        })
        .collect();
    assert!(pauses.iter().all(|p| (PAUSE_MIN..=PAUSE_MAX).contains(p)));
    assert!(pauses.iter().any(|p| *p < 500_000));
    assert!(pauses.iter().any(|p| *p > 700_000));
    let again: Vec<Micros> = (0..40)
        .map(|seed| {
            let mut g = fighter(1, None);
            g.rng = crate::rng::SplitMix64::new(seed);
            tick_armed(&mut g, &seen_at(player_at(1.0, 0.0)), SWORD, 0.01);
            g.fight.unwrap().pause
        })
        .collect();
    assert_eq!(pauses, again);
}

#[test]
fn a_paused_game_holds_a_guard_blow() {
    let mut g = fighter(1, Some(in_phase(FightPhase::WindUp, 300_000, 0)));
    let p = seen_at(player_at(1.0, 0.0));
    for _ in 0..10 {
        let out = tick_armed(&mut g, &p, SWORD, 0.0);
        assert_eq!(out.fight, FightCues::default());
    }
    assert_eq!(g.fight, Some(in_phase(FightPhase::WindUp, 300_000, 0)));
    let out = tick_armed(&mut g, &p, SWORD, 0.4);
    assert_eq!(out.fight.strike, Some(300_000));
}

#[test]
fn two_guard_sword_hits_kill_a_healthy_player() {
    let blow = Weapon::Sword.blow().unwrap();
    let mut health = Health::default();
    health.damage(blow.damage, blow.cause);
    assert!(!health.is_dead());
    health.damage(blow.damage, blow.cause);
    assert!(health.is_dead());
    assert_eq!(health.last_cause, Some(crate::health::DamageCause::Blade));
}

#[test]
fn three_practice_sword_hits_drop_a_healthy_player() {
    let blow = Weapon::PracticeSword.blow().unwrap();
    let mut health = Health::default();
    for _ in 0..2 {
        health.damage(blow.damage, blow.cause);
        assert!(!health.is_dead());
    }
    health.damage(blow.damage, blow.cause);
    assert!(health.is_dead());
    assert_eq!(health.last_cause, Some(crate::health::DamageCause::Blunt));
}

#[test]
fn the_weapon_table_gives_damage_and_cause() {
    use crate::health::DamageCause::{Blade, Blunt};
    let rows: Vec<Option<(f32, crate::health::DamageCause)>> = Weapon::ALL
        .iter()
        .map(|w| w.blow().map(|b| (b.damage, b.cause)))
        .collect();
    assert_eq!(
        rows,
        [
            None,
            Some((50.0, Blade)),
            Some((34.0, Blunt)),
            Some((34.0, Blunt))
        ]
    );
    let armed: Vec<bool> = Weapon::ALL.iter().map(|w| w.armed()).collect();
    assert_eq!(armed, [false, true, true, true]);
    assert_eq!(Weapon::default(), Weapon::Unarmed);
}

#[test]
fn a_guard_who_starts_a_fight_calls_for_help() {
    // Called by a colleague, he has not shouted in this hunt.
    let mut g = fighter(1, None);
    g.shouted = false;
    let p = seen_at(player_at(1.0, 0.0));
    let first = tick_armed(&mut g, &p, SWORD, 0.1);
    assert!(first.shout_alert);
    assert!(g.shouted);
    assert_eq!(g.fight.unwrap().phase, FightPhase::StandOff);
    let later: Vec<GuardOutput> = (0..20)
        .map(|_| tick_armed(&mut g, &p, SWORD, 0.1))
        .collect();
    assert!(later.iter().all(|o| !o.shout_alert));
    // One who shouted when he was alerted starts his fight silently.
    let mut g = fighter(2, None);
    assert!(!tick_armed(&mut g, &p, SWORD, 0.1).shout_alert);
    assert_eq!(g.fight.unwrap().phase, FightPhase::StandOff);
}

/// Shouts over `outs`.
fn shouts(outs: &[GuardOutput]) -> usize {
    outs.iter().filter(|o| o.shout_alert).count()
}

#[test]
fn a_guard_shouts_once_per_hunt() {
    let mut g = Guard::new(GuardId(1), V3::new(0.0, EYE, 0.0), Vec::new(), 3);
    let p = seen_at(player_at(1.0, 0.0));
    let mut outs: Vec<GuardOutput> = (0..30)
        .map(|_| tick_armed(&mut g, &p, SWORD, 0.1))
        .collect();
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert!(g.fight.is_some());
    assert_eq!(shouts(&outs), 1);
    // Each wound is a shout of its own, inside the hunt too. The cut comes
    // from his side, where he cannot parry.
    let wound = hit_by_sword(
        &mut g,
        SwordBlow::Slash,
        Tier::Militia,
        player_at(1.0, 90.0),
        Sight {
            strength: 1.0,
            bumped: false,
        },
    );
    assert_eq!(wound, HitOutcome::Wounded);
    let after = tick_armed(&mut g, &p, SWORD, 0.1);
    assert!(after.bark.is_some_and(|b| b == Bark::Cut(b.variant())));
    outs.push(after);
    assert_eq!(shouts(&outs), 2);
    // The fight goes on without another call.
    outs.extend((0..10).map(|_| tick_armed(&mut g, &p, SWORD, 0.1)));
    assert_eq!(shouts(&outs), 2);
    // Back on his round, the next wound starts a new hunt with its shout.
    g.state = AwarenessState::Routine;
    g.fight = None;
    hit_by_sword(
        &mut g,
        SwordBlow::Slash,
        Tier::Professional,
        p.player_pos,
        Sight {
            strength: 1.0,
            bumped: false,
        },
    );
    assert!(tick_armed(&mut g, &p, SWORD, 0.1).shout_alert);
}

#[test]
fn a_player_beyond_2_5_m_is_pursued() {
    let mut g = ready_fighter(1);
    g.fight = Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX));
    let edge = seen_at(player_at(FIGHT_LEAVE, 0.0));
    tick_armed(&mut g, &edge, SWORD, 0.1);
    assert_eq!(g.fight.unwrap().phase, FightPhase::StandOff);
    let beyond = seen_at(player_at(2.51, 0.0));
    let out = tick_armed(&mut g, &beyond, SWORD, 0.1);
    assert_eq!(g.fight, None);
    assert_eq!(g.state, AwarenessState::Pursuit);
    assert_eq!(out.desired_move, Some(beyond.player_pos));
    close(out.speed, 3.8);
}

#[test]
fn a_player_out_of_reach_for_a_second_is_approached_again() {
    let mut g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    let out_of_reach = seen_at(player_at(1.3, 0.0));
    for _ in 0..9 {
        tick_armed(&mut g, &out_of_reach, SWORD, 0.1);
        assert_eq!(g.fight.unwrap().phase, FightPhase::StandOff);
    }
    assert_eq!(g.fight.unwrap().out_of_reach, 900_000);
    // Back in reach, the count starts again.
    tick_armed(&mut g, &seen_at(player_at(1.2, 0.0)), SWORD, 0.1);
    assert_eq!(g.fight.unwrap().out_of_reach, 0);
    for _ in 0..9 {
        tick_armed(&mut g, &out_of_reach, SWORD, 0.1);
    }
    assert_eq!(g.fight.unwrap().phase, FightPhase::StandOff);
    let out = tick_armed(&mut g, &out_of_reach, SWORD, 0.1);
    let fight = g.fight.unwrap();
    assert_eq!((fight.phase, fight.out_of_reach), (FightPhase::Approach, 0));
    close(out.speed, 1.4);
}

/// The player at `pos` where the guard cannot see him: a wall between.
fn unseen_at(pos: V3) -> Perception {
    Perception {
        player_pos: pos,
        player_visibility: 1.0,
        ..Perception::default()
    }
}

#[test]
fn a_fight_without_sight_for_2_s_becomes_a_search() {
    // A wall drops between them. For 2 s he fights on: he takes the token,
    // winds up, strikes (and misses, as nothing reaches through the wall)
    // and recovers, and the count runs on across each of those phases.
    let behind_a_wall = unseen_at(player_at(1.0, 0.0));
    let mut guards = [ready_fighter(1)];
    // He saw the player there as the wall dropped.
    guards[0].last_known = Some(behind_a_wall.player_pos);
    let mut holders = Vec::new();
    let mut phases = Vec::new();
    let mut contacts = Vec::new();
    for i in 1..=19_u32 {
        let out = step(&mut guards, &behind_a_wall, &mut holders, 0.1)[0];
        let fight = guards[0].fight.expect("still fighting");
        assert_eq!(guards[0].state, AwarenessState::Pursuit, "{i}");
        assert_eq!(fight.unseen, i * 100_000, "{i}");
        assert_eq!(out.face, Some(behind_a_wall.player_pos));
        if phases.last() != Some(&fight.phase) {
            phases.push(fight.phase);
        }
        contacts.extend(out.fight.contact);
    }
    assert_eq!(
        phases,
        [
            FightPhase::WindUp,
            FightPhase::Strike,
            FightPhase::Recovery,
            FightPhase::StandOff
        ]
    );
    assert_eq!(
        contacts,
        [Contact {
            at: 50_000,
            hit: false
        }]
    );
    // At 2.0 s without sight he searches where he last had him.
    let out = step(&mut guards, &behind_a_wall, &mut holders, 0.1)[0];
    assert_eq!(guards[0].state, AwarenessState::Searching);
    assert_eq!(guards[0].fight, None);
    assert_eq!(guards[0].last_known, Some(behind_a_wall.player_pos));
    assert!(out.bark.is_some_and(|b| b == Bark::LostTarget(b.variant())));
    assert_eq!(out.fight, FightCues::default());
    // Unseen beyond 2.5 m he searches at once: the 2 s hold only within it.
    let mut g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    tick_armed(&mut g, &unseen_at(player_at(2.51, 0.0)), SWORD, 0.01);
    assert_eq!((g.state, g.fight), (AwarenessState::Searching, None));
}

#[test]
fn a_search_after_the_2_s_starts_where_he_last_saw_the_player() {
    // Review of F1b, finding 3: he sees the player, then a wall hides him
    // and he moves on behind it. For 2 s the guard fights on towards the
    // real player, but his last known point stays where he saw him, and
    // the search starts there.
    let mut g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    let seen = player_at(1.0, 0.0);
    tick_armed(&mut g, &seen_at(seen), SWORD, 0.1);
    assert_eq!(g.last_known, Some(seen));
    let on = unseen_at(player_at(1.2, 40.0));
    for i in 0..19 {
        let out = tick_armed(&mut g, &on, SWORD, 0.1);
        assert_eq!(g.state, AwarenessState::Pursuit, "{i}");
        assert_eq!(out.face, Some(on.player_pos), "{i}");
        assert_eq!(g.last_known, Some(seen), "{i}");
    }
    let out = tick_armed(&mut g, &on, SWORD, 0.1);
    assert_eq!((g.state, g.fight), (AwarenessState::Searching, None));
    assert_eq!(out.desired_move, Some(seen));
    assert_eq!(g.search_points.first(), Some(&seen));
}

#[test]
fn a_player_who_circles_a_guard_stays_seen_for_two_seconds() {
    // Behind him, in plain light and with nothing between, the player is
    // out of his view cone: he sees nothing of him, but fights on, faces
    // him and is ready to strike.
    let mut g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MIN)));
    let behind = seen_at(player_at(1.0, 180.0));
    assert!(crate::ai::sees_player(&g, &behind) <= 0.0);
    for _ in 0..10 {
        let out = tick_armed(&mut g, &behind, SWORD, 0.1);
        assert_eq!(out.face, Some(behind.player_pos));
    }
    assert_eq!(g.fight.unwrap().unseen, 1_000_000);
    assert_eq!(
        contender(&g, &behind, Weapon::Sword, 0.1).ready,
        Some(1_100_000 - PAUSE_MIN)
    );
    // A glimpse starts the 2 s again.
    tick_armed(&mut g, &seen_at(player_at(1.0, 30.0)), SWORD, 0.1);
    assert_eq!(g.fight.unwrap().unseen, 0);
    for i in 0..19 {
        tick_armed(&mut g, &behind, SWORD, 0.1);
        assert_eq!(g.state, AwarenessState::Pursuit, "{i}");
    }
    assert_eq!(g.fight.unwrap().unseen, 1_900_000);
    tick_armed(&mut g, &behind, SWORD, 0.1);
    assert_eq!((g.state, g.fight), (AwarenessState::Searching, None));
}

#[test]
fn a_drawn_bow_within_4_m_cuts_the_pause() {
    let waiting = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    let plain = seen_at(player_at(1.0, 0.0));
    let bow = Perception {
        player_bow: BowState::Held { t: 0.0 },
        ..plain.clone()
    };
    assert_eq!(contender(&waiting, &plain, Weapon::Sword, 0.01).ready, None);
    assert_eq!(
        contender(&waiting, &bow, Weapon::Sword, 0.01).ready,
        Some(10_000)
    );
    let mut guards = [waiting];
    let mut holders = Vec::new();
    let out = step(&mut guards, &bow, &mut holders, 0.01)[0];
    assert_eq!(out.fight.wind_up, Some(0));
    assert_eq!(guards[0].fight.unwrap().phase, FightPhase::WindUp);
    // In the approach he runs at a drawn bow and walks up to a still
    // player without one.
    let approach = |p: &Perception| {
        let mut g = fighter(1, Some(Fight::new(FightPhase::Approach)));
        tick_armed(&mut g, p, SWORD, 0.01).speed
    };
    close(approach(&seen_at(player_at(2.0, 0.0))), 1.4);
    close(
        approach(&Perception {
            player_bow: BowState::Drawing { t: 0.1 },
            ..seen_at(player_at(2.0, 0.0))
        }),
        3.8,
    );
    // The bow counts within 4 m on the ground, and only drawn.
    let g = fighter(1, None);
    let at = |d: f32, player_bow: BowState| Perception {
        player_bow,
        ..seen_at(V3::new(0.0, EYE + 1.5, -d))
    };
    let held = BowState::Held { t: 1.0 };
    assert!(bow_threat(&g, &at(BOW_THREAT_RANGE, held)));
    assert!(!bow_threat(&g, &at(BOW_THREAT_RANGE + 0.01, held)));
    assert!(!bow_threat(&g, &at(1.0, BowState::Idle)));
}

#[test]
fn a_fighting_guard_refuses_the_blackjack_from_behind() {
    // His last known point lies behind him, so today's rule would not
    // brace him; in a fight he is braced from every side.
    let behind = V3::new(0.0, EYE, 1.0);
    for phase in FightPhase::ALL {
        let mut g = fighter(1, Some(Fight::new(phase)));
        g.last_known = Some(behind);
        assert!(!knock_out(&mut g), "{phase:?}");
        assert_eq!(g.state, AwarenessState::Pursuit, "{phase:?}");
    }
    // Out of a fight, in pursuit, facing away from that point: out cold.
    let mut g = fighter(1, None);
    g.last_known = Some(behind);
    assert!(knock_out(&mut g));
    assert_eq!(g.state, AwarenessState::Unconscious);
}

/// What became of a chase of a player who walks straight back from a guard.
#[derive(Debug, Default)]
struct Chase {
    /// Game time at which the guard first stood off, in microseconds.
    stood_off: Option<Micros>,
    /// The gap on the ground when he did, in metres.
    stood_off_at: f32,
    /// The first contact of his blow: its game time, its gap on the ground
    /// and whether it hit.
    contact: Option<(Micros, f32, bool)>,
    /// The widest gap in the stand-off before the first wind-up, in metres.
    widest_stand_off: f32,
}

/// Plays guard `g`, at the origin facing the player, for `secs` in steps
/// of 1/60 s against a player who starts `gap` metres in front of him and
/// walks straight away at `speed` m/s, with a drawn bow if `bow`. Each
/// step the player moves first; then the guard thinks, walks to his goal
/// at his speed and stops at the stand-off, as the game's body rule stops
/// a pursuing guard, and faces the player.
fn chase(mut g: Guard, gap: f32, speed: f32, bow: bool, secs: f32) -> Chase {
    let dt = 1.0 / 60.0;
    let mut player = player_at(gap, 0.0);
    let mut holders = Vec::new();
    let mut chase = Chase::default();
    let mut now: Micros = 0;
    while now < secs_to_micros(secs) {
        player.z -= speed * dt;
        let p = Perception {
            player_velocity: V3::new(0.0, 0.0, -speed),
            player_bow: if bow {
                BowState::Held { t: 0.0 }
            } else {
                BowState::Idle
            },
            ..seen_at(player)
        };
        let mut one = [g];
        let out = step(&mut one, &p, &mut holders, dt)[0];
        [g] = one;
        let ground = flat_distance(g.pos, player);
        let fight = g.fight.map(|f| f.phase);
        if fight == Some(FightPhase::StandOff) && chase.stood_off.is_none() {
            chase.stood_off = Some(now);
            chase.stood_off_at = ground;
        }
        if fight == Some(FightPhase::StandOff) && holders.is_empty() && chase.contact.is_none() {
            chase.widest_stand_off = chase.widest_stand_off.max(ground);
        }
        if let (Some(c), None) = (out.fight.contact, chase.contact) {
            chase.contact = Some((now + c.at, ground, c.hit));
        }
        if let Some(goal) = out.desired_move {
            let to = (goal - g.pos).horizontal();
            let walk = (out.speed * dt).min(to.len());
            let moved = g.pos + to.normalize().scale(walk);
            let from_player = (moved - player).horizontal();
            g.pos = if from_player.len() < GUARD_STAND_OFF {
                player + from_player.normalize().scale(GUARD_STAND_OFF)
            } else {
                moved
            };
            g.pos.y = EYE;
        }
        g.facing = (player - g.pos).horizontal().normalize();
        now += secs_to_micros(dt);
    }
    chase
}

#[test]
fn a_backpedalling_player_is_reached_within_2_s() {
    // He runs at 1.4 m/s more than the player backs away, at most 3.8:
    // against a walk back at 3.0 m/s he closes 0.8 m/s and stands off at
    // 1.0 m, plus the player's step of that tick.
    let c = chase(fighter(1, None), 1.9, 3.0, false, 2.0);
    let at = c.stood_off.expect("reached within 2 s");
    assert!(at < 2_000_000, "{c:?}");
    assert!(c.stood_off_at <= GUARD_STAND_OFF + 0.06, "{c:?}");
    // His speed in the approach: the backing speed plus 1.4, at most 3.8.
    let mut g = fighter(1, Some(Fight::new(FightPhase::Approach)));
    let backing = |speed: f32| Perception {
        player_velocity: V3::new(0.0, 0.0, -speed),
        ..seen_at(player_at(1.9, 0.0))
    };
    close(tick_armed(&mut g, &backing(1.0), SWORD, 0.01).speed, 2.4);
    close(tick_armed(&mut g, &backing(3.0), SWORD, 0.01).speed, 3.8);
    close(tick_armed(&mut g, &backing(-1.0), SWORD, 0.01).speed, 1.4);
}

#[test]
fn a_guard_in_stand_off_holds_a_metre_from_a_backing_player() {
    // In his pause he moves with a player who walks back at 3.0 m/s and
    // stays at 1.0 m, plus the player's step of a tick.
    let g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    let c = chase(g, 1.0, 3.0, false, 0.7);
    assert_eq!(c.contact, None);
    assert!(c.widest_stand_off <= GUARD_STAND_OFF + 0.051, "{c:?}");
}

#[test]
fn a_wounded_guard_in_stand_off_holds_a_metre_from_a_backing_player() {
    // His wounds do not slow his stand-off (review of F1b, finding 2): he
    // holds 1.0 m at his full run, as in the wind-up and the strike.
    let mut g = fighter(1, Some(in_phase(FightPhase::StandOff, 0, PAUSE_MAX)));
    g.points = crate::ai::BODY_ARROW_POINTS;
    let c = chase(g, 1.0, 3.0, false, 0.7);
    assert_eq!(c.contact, None);
    assert!(c.widest_stand_off <= GUARD_STAND_OFF + 0.051, "{c:?}");
}

#[test]
fn a_crouched_player_backing_from_the_stand_off_is_hit() {
    // Crouched he backs away at 1.6 m/s; in the wind-up and the strike the
    // guard steps after him at 1.4, so the gap grows by 0.15 m in 0.75 s.
    let c = chase(ready_fighter(1), 1.0, 1.6, false, 1.0);
    let (_, gap, hit) = c.contact.expect("a blow");
    assert!(hit, "{c:?}");
    assert!((1.14..1.19).contains(&gap), "{c:?}");
}

#[test]
fn a_backpedalling_archer_is_hit() {
    // A wounded guard (x0.75) after an archer who backs away at 1.6 m/s
    // with a drawn bow: he runs in at 2.85 m/s to the stand-off, winds up
    // at once and steps after him at 1.4 m/s, wounded or not.
    let mut g = fighter(1, None);
    g.points = crate::ai::BODY_ARROW_POINTS;
    let c = chase(g, 1.9, 1.6, true, 2.0);
    let (_, gap, hit) = c.contact.expect("a blow");
    assert!(hit, "{c:?}");
    assert!((1.14..1.21).contains(&gap), "{c:?}");
    let mut stepping = fighter(1, Some(in_phase(FightPhase::WindUp, 0, 0)));
    stepping.points = crate::ai::BODY_ARROW_POINTS;
    let out = tick_armed(&mut stepping, &seen_at(player_at(1.2, 0.0)), SWORD, 0.01);
    close(out.speed, 1.4);
    assert_eq!(out.desired_move, Some(player_at(1.2, 0.0)));
}

#[test]
fn a_dropped_guard_ends_his_fight_and_frees_the_token() {
    let p = seen_at(player_at(1.0, 0.0));
    let mut first = fighter(1, Some(in_phase(FightPhase::WindUp, 100_000, 0)));
    first.points = 3;
    let second = ready_fighter(2);
    let mut holders = vec![GuardId(1)];
    // From his side, where his wind-up does not parry.
    let outcome = hit_by_sword(
        &mut first,
        SwordBlow::Slash,
        Tier::Militia,
        player_at(1.0, 90.0),
        Sight {
            strength: 1.0,
            bumped: false,
        },
    );
    assert_eq!(outcome, HitOutcome::Killed);
    assert_eq!(first.fight, None);
    let mut guards = [first, second];
    let outs = step(&mut guards, &p, &mut holders, 0.01);
    assert_eq!(holders, vec![GuardId(2)]);
    assert_eq!(outs[1].fight.wind_up, Some(0));
    assert_eq!(guards[1].fight.unwrap().phase, FightPhase::WindUp);
}

fn waiting(id: u32, phase: Option<FightPhase>, ready: Option<Micros>) -> Contender {
    Contender {
        id: GuardId(id),
        phase,
        ready,
        done: None,
        blow_age: None,
    }
}

#[test]
fn one_token_goes_to_the_guard_who_waited_longest() {
    let stand = Some(FightPhase::StandOff);
    let mut holders = Vec::new();
    let grant = share_tokens(
        &mut holders,
        &[
            waiting(1, stand, Some(10_000)),
            waiting(2, stand, Some(30_000)),
            waiting(3, stand, None),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(2),
            at: 0
        })
    );
    assert_eq!(holders, vec![GuardId(2)]);
    // Equal waits go to the lower id; one who becomes ready inside the step
    // begins at that moment.
    let mut holders = Vec::new();
    let grant = share_tokens(
        &mut holders,
        &[
            waiting(5, stand, Some(4_000)),
            waiting(4, stand, Some(4_000)),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(4),
            at: 12_000
        })
    );
}

#[test]
fn a_blow_under_way_keeps_the_token() {
    let stand = Some(FightPhase::StandOff);
    // While a blow is under way nobody else begins one.
    for phase in [FightPhase::WindUp, FightPhase::Strike] {
        let mut holders = vec![GuardId(1)];
        let grant = share_tokens(
            &mut holders,
            &[
                waiting(1, Some(phase), None),
                waiting(2, stand, Some(90_000)),
            ],
            16_000,
        );
        assert_eq!(grant, None);
        assert_eq!(holders, vec![GuardId(1)]);
    }
    // At the end of the strike it passes, at that moment.
    let mut holders = vec![GuardId(1)];
    let mut striking = waiting(1, Some(FightPhase::Strike), None);
    striking.done = Some(6_000);
    let grant = share_tokens(
        &mut holders,
        &[striking, waiting(2, stand, Some(90_000))],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(2),
            at: 6_000
        })
    );
    assert_eq!(holders, vec![GuardId(2)]);
    // A holder in his recovery, or out of every fight, gives it up.
    for gone in [
        waiting(1, Some(FightPhase::Recovery), None),
        waiting(1, None, None),
    ] {
        let mut holders = vec![GuardId(1)];
        let grant = share_tokens(&mut holders, &[gone], 16_000);
        assert_eq!(grant, None);
        assert_eq!(holders, Vec::new());
    }
}

#[test]
fn a_saved_holder_who_no_longer_fights_frees_the_token_in_the_first_step() {
    // The holder of a save is dead, knocked out, carried or not in the save:
    // the game lists him with no fight, or not at all.
    let stand = Some(FightPhase::StandOff);
    for listed in [true, false] {
        let mut contenders = vec![waiting(1, stand, Some(1))];
        if listed {
            contenders.push(waiting(2, None, None));
        }
        let mut holders = vec![GuardId(2)];
        let grant = share_tokens(&mut holders, &contenders, 16_000);
        assert_eq!(grant.map(|g| g.id), Some(GuardId(1)), "{listed}");
        assert_eq!(holders, vec![GuardId(1)]);
    }
}

#[test]
fn a_contender_is_ready_only_in_his_stand_off_in_reach_and_in_sight() {
    let p = seen_at(player_at(1.0, 0.0));
    let ready = ready_fighter(1);
    assert_eq!(
        contender(&ready, &p, Weapon::Sword, 0.01),
        Contender {
            id: GuardId(1),
            phase: Some(FightPhase::StandOff),
            ready: Some(PAUSE_MAX - PAUSE_MIN + 10_000),
            done: None,
            blow_age: None,
        }
    );
    assert_eq!(contender(&ready, &p, Weapon::Unarmed, 0.01).ready, None);
    assert_eq!(
        contender(&ready, &seen_at(player_at(1.3, 0.0)), Weapon::Sword, 0.01).ready,
        None
    );
    // Unseen for 2 s, or out of a fight, he is not ready.
    let mut forgotten = ready_fighter(1);
    forgotten.fight.as_mut().unwrap().unseen = SIGHT_MEMORY - 10_000;
    let unseen = unseen_at(player_at(1.0, 0.0));
    assert_eq!(
        contender(&forgotten, &unseen, Weapon::Sword, 0.01).ready,
        None
    );
    assert!(
        contender(&forgotten, &unseen, Weapon::Sword, 0.005)
            .ready
            .is_some()
    );
    // Before his pause has run out he is not ready, unless it runs out in
    // this step.
    let waiting = fighter(1, Some(in_phase(FightPhase::StandOff, 0, 500_000)));
    assert_eq!(contender(&waiting, &p, Weapon::Sword, 0.4).ready, None);
    assert_eq!(
        contender(&waiting, &p, Weapon::Sword, 0.6).ready,
        Some(100_000)
    );
    // A strike that reaches its contact in this step frees the token then.
    let striking = fighter(1, Some(in_phase(FightPhase::Strike, 140_000, 0)));
    assert_eq!(
        contender(&striking, &p, Weapon::Sword, 0.02).done,
        Some(10_000)
    );
    assert_eq!(contender(&striking, &p, Weapon::Sword, 0.005).done, None);
    let mut down = ready_fighter(1);
    down.state = AwarenessState::Dead;
    assert_eq!(contender(&down, &p, Weapon::Sword, 0.01).phase, None);
}

/// Game time at which a still player dies to `count` sword guards who
/// stand in reach from the start, at `fps`, with the pause of each stand-off
/// of each guard (per guard, in order).
fn still_player_death(count: u32, fps: f32) -> (Micros, Vec<Vec<Micros>>) {
    let dt = 1.0 / fps;
    let mut guards: Vec<Guard> = (1..=count)
        .map(|id| seeded_fighter(id, 0x5EED_0000 + u64::from(id)))
        .collect();
    let p = seen_at(player_at(1.0, 0.0));
    let mut holders = Vec::new();
    let mut health = Health::default();
    let mut pauses = vec![Vec::new(); guards.len()];
    let mut now: Micros = 0;
    loop {
        let outs = step(&mut guards, &p, &mut holders, dt);
        for (g, guard) in guards.iter().enumerate() {
            let fight = guard.fight.unwrap();
            if fight.phase == FightPhase::StandOff && pauses[g].last() != Some(&fight.pause) {
                pauses[g].push(fight.pause);
            }
        }
        let mut contacts: Vec<Micros> = outs
            .iter()
            .filter_map(|o| o.fight.contact.filter(|c| c.hit).map(|c| c.at))
            .collect();
        contacts.sort_unstable();
        for at in contacts {
            let blow = Weapon::Sword.blow().unwrap();
            health.damage(blow.damage, blow.cause);
            if health.is_dead() {
                return (now + at, pauses);
            }
        }
        now += secs_to_micros(dt);
        assert!(now < 10_000_000);
    }
}

#[test]
fn the_time_to_beat_a_still_player_matches_the_design_table() {
    // Design 12. One guard: P + W + S, then R + P + W + S, so 2.3 s plus his
    // two pauses; 3.5 s with pauses of 0.6 s, 3.1 to 3.9 s. Two: the one
    // ready first strikes at P + W + S and the token passes at his contact,
    // so the second lands W + S later: 1.5 s plus the shorter pause, 2.1 s
    // (1.9 to 2.3). Three: the second token lets a second wind-up begin
    // 0.3 s after the first, or when its guard is ready: W + S after that,
    // 1.65 s (1.45 to 1.85).
    for (count, range) in [
        (1, 3_100_000..=3_900_000),
        (2, 1_900_000..=2_300_000),
        (3, 1_450_000..=1_850_000),
    ] {
        let mut deaths = Vec::new();
        for fps in [10.0, 30.0, 144.0] {
            let (dead_at, pauses) = still_player_death(count, fps);
            let mut first: Vec<Micros> = pauses.iter().map(|p| p[0]).collect();
            first.sort_unstable();
            let expected = match count {
                1 => {
                    assert_eq!(pauses[0].len(), 2, "{fps}");
                    2_300_000 + pauses[0][0] + pauses[0][1]
                }
                2 => 1_500_000 + first[0],
                _ => (first[0] + SECOND_TOKEN_LAG).max(first[1]) + WIND_UP + STRIKE,
            };
            assert_eq!(dead_at, expected, "{count} guards, {fps} fps, {pauses:?}");
            assert!(range.contains(&dead_at), "{count}: {dead_at}");
            deaths.push(dead_at);
        }
        assert!(deaths.windows(2).all(|w| w[0] == w[1]), "{deaths:?}");
    }
}

#[test]
fn progress_and_the_ready_wait_read_the_phase() {
    close(Fight::new(FightPhase::Approach).progress(), 0.0);
    close(in_phase(FightPhase::WindUp, 300_000, 0).progress(), 0.5);
    close(in_phase(FightPhase::Strike, 300_000, 0).progress(), 1.0);
    close(
        in_phase(FightPhase::StandOff, 200_000, 400_000).progress(),
        0.5,
    );
    close(Fight::new(FightPhase::StandOff).progress(), 1.0);
    assert_eq!(
        in_phase(FightPhase::StandOff, 500_000, 400_000).ready_wait(),
        Some(100_000)
    );
    assert_eq!(
        in_phase(FightPhase::StandOff, 300_000, 400_000).ready_wait(),
        None
    );
    assert_eq!(in_phase(FightPhase::WindUp, 500_000, 0).ready_wait(), None);
    let durations: Vec<Option<Micros>> = FightPhase::ALL.iter().map(|p| p.duration()).collect();
    assert_eq!(
        durations,
        [
            None,
            None,
            Some(600_000),
            Some(150_000),
            Some(800_000),
            Some(250_000)
        ]
    );
    let holds: Vec<bool> = FightPhase::ALL.iter().map(|p| p.holds_token()).collect();
    assert_eq!(holds, [false, false, true, true, false, false]);
    let turns: Vec<Option<f32>> = FightPhase::ALL.iter().map(|p| p.turn_limit()).collect();
    assert_eq!(turns, [None, None, Some(1.5), Some(1.5), None, None]);
}

#[test]
fn seconds_and_microseconds_convert_both_ways() {
    assert_eq!(secs_to_micros(0.6), 600_000);
    assert_eq!(secs_to_micros(1.0 / 60.0), 16_667);
    assert_eq!(secs_to_micros(-1.0), 0);
    assert_eq!(secs_to_micros(f32::NAN), 0);
    assert_eq!(secs_to_micros(1.0e12), Micros::MAX);
    close(micros_to_secs(750_000), 0.75);
}

/// A guard like [`fighter`] at `pos`, whose pauses come from `seed`.
fn seeded_fighter(id: u32, seed: u64) -> Guard {
    let mut g = fighter(id, None);
    g.rng = crate::rng::SplitMix64::new(seed);
    g
}

/// A contender in a blow begun `age` ago, holding a token.
fn busy(id: u32, phase: FightPhase, age: Micros) -> Contender {
    Contender {
        blow_age: Some(age),
        ..waiting(id, Some(phase), None)
    }
}

#[test]
fn two_guards_share_one_token() {
    let stand = Some(FightPhase::StandOff);
    // Two ready guards and no holder: one token, to one of them.
    let mut holders = Vec::new();
    let grant = share_tokens(
        &mut holders,
        &[
            waiting(1, stand, Some(50_000)),
            waiting(2, stand, Some(50_000)),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(1),
            at: 0
        })
    );
    assert_eq!(holders, vec![GuardId(1)]);
    // However long the first has wound up, the second waits for his strike
    // to end.
    for age in [0, 300_000, 590_000, WIND_UP + 100_000] {
        let phase = if age < WIND_UP {
            FightPhase::WindUp
        } else {
            FightPhase::Strike
        };
        let mut holders = vec![GuardId(1)];
        let grant = share_tokens(
            &mut holders,
            &[busy(1, phase, age), waiting(2, stand, Some(900_000))],
            16_000,
        );
        assert_eq!(grant, None, "{age}");
        assert_eq!(holders, vec![GuardId(1)]);
    }
}

#[test]
fn the_token_passes_at_the_end_of_a_strike() {
    let mut striking = busy(1, FightPhase::Strike, WIND_UP + 140_000);
    striking.done = Some(10_000);
    let mut holders = vec![GuardId(1)];
    let grant = share_tokens(
        &mut holders,
        &[
            striking,
            waiting(2, Some(FightPhase::StandOff), Some(400_000)),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(2),
            at: 10_000
        })
    );
    assert_eq!(holders, vec![GuardId(2)]);
}

#[test]
fn the_token_is_free_when_its_holder_falls() {
    // He fell in his wind-up: the game lists him without a fight.
    let mut holders = vec![GuardId(1)];
    let grant = share_tokens(
        &mut holders,
        &[
            waiting(1, None, None),
            waiting(2, Some(FightPhase::StandOff), Some(400_000)),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(2),
            at: 0
        })
    );
    assert_eq!(holders, vec![GuardId(2)]);
}

#[test]
fn equal_waits_give_the_token_to_the_lower_id() {
    let stand = Some(FightPhase::StandOff);
    let mut holders = Vec::new();
    let grant = share_tokens(
        &mut holders,
        &[
            waiting(7, stand, Some(20_000)),
            waiting(3, stand, Some(20_000)),
            waiting(5, stand, Some(20_000)),
        ],
        16_000,
    );
    assert_eq!(
        grant,
        Some(Grant {
            id: GuardId(3),
            at: 0
        })
    );
}

#[test]
fn a_third_guard_brings_a_second_token_0_3_s_behind_the_first() {
    let stand = Some(FightPhase::StandOff);
    let third = waiting(3, stand, None);
    // The first has wound up 0.1 s: the second token waits.
    let mut holders = vec![GuardId(1)];
    let early = [
        busy(1, FightPhase::WindUp, 100_000),
        waiting(2, stand, Some(500_000)),
        third,
    ];
    assert_eq!(share_tokens(&mut holders, &early, 16_000), None);
    // 0.29 s into his wind-up, the second begins 10 ms into the step, 0.3 s
    // after the first.
    let late = [
        busy(1, FightPhase::WindUp, 290_000),
        waiting(2, stand, Some(500_000)),
        third,
    ];
    assert_eq!(
        share_tokens(&mut holders, &late, 16_000),
        Some(Grant {
            id: GuardId(2),
            at: 10_000
        })
    );
    assert_eq!(holders, vec![GuardId(1), GuardId(2)]);
    // In his strike the first is far enough ahead: the second waits only for
    // his own pause.
    let mut holders = vec![GuardId(1)];
    let striking = [
        busy(1, FightPhase::Strike, WIND_UP + 20_000),
        waiting(2, stand, Some(6_000)),
        third,
    ];
    assert_eq!(
        share_tokens(&mut holders, &striking, 16_000),
        Some(Grant {
            id: GuardId(2),
            at: 10_000
        })
    );
    // Two blows under way: the third waits; with two fighters left there is
    // one token, and the blows under way run to their ends.
    let full = [
        busy(1, FightPhase::WindUp, 400_000),
        busy(2, FightPhase::WindUp, 100_000),
        waiting(3, stand, Some(900_000)),
    ];
    let mut holders = vec![GuardId(1), GuardId(2)];
    assert_eq!(share_tokens(&mut holders, &full, 16_000), None);
    let fallen = [
        busy(1, FightPhase::WindUp, 400_000),
        busy(2, FightPhase::WindUp, 100_000),
        waiting(3, None, None),
    ];
    let mut holders = vec![GuardId(1), GuardId(2)];
    assert_eq!(share_tokens(&mut holders, &fallen, 16_000), None);
    assert_eq!(holders, vec![GuardId(1), GuardId(2)]);
    let left = [
        busy(1, FightPhase::WindUp, 400_000),
        waiting(2, stand, Some(900_000)),
        waiting(3, None, None),
    ];
    let mut holders = vec![GuardId(1)];
    assert_eq!(share_tokens(&mut holders, &left, 16_000), None);
    // In the game: three ready guards, the second wind-up begins 0.3 s after
    // the first at 10, 30 and 144 fps.
    for fps in [10.0, 30.0, 144.0] {
        let dt = 1.0 / fps;
        let p = seen_at(player_at(1.0, 0.0));
        let mut guards = [ready_fighter(1), ready_fighter(2), ready_fighter(3)];
        let mut holders = Vec::new();
        let mut starts = Vec::new();
        let mut now: Micros = 0;
        while starts.len() < 2 {
            for (g, out) in step(&mut guards, &p, &mut holders, dt).iter().enumerate() {
                if let Some(at) = out.fight.wind_up {
                    starts.push((g, now + at));
                }
            }
            now += secs_to_micros(dt);
            assert!(now < 2_000_000, "{fps}");
        }
        assert_eq!(starts, [(0, 0), (1, SECOND_TOKEN_LAG)], "{fps} fps");
    }
}

#[test]
fn a_guard_who_cannot_reach_his_place_leaves_the_token_free() {
    let p = seen_at(player_at(1.0, 0.0));
    let ready = ready_fighter(1);
    let place = |d: f32, deg: f32| Perception {
        place: Some(player_at(1.0, 0.0) + (player_at(d, deg) - player_at(0.0, 0.0))),
        ..p.clone()
    };
    // The guard stands at the origin, 1.0 m in front of the player; a place
    // 0.3 m from him counts, 0.31 m does not.
    let near = Perception {
        place: Some(V3::new(0.3, EYE, 0.0)),
        ..p.clone()
    };
    let far = Perception {
        place: Some(V3::new(0.31, EYE, 0.0)),
        ..p.clone()
    };
    assert!(
        contender(&ready, &near, Weapon::Sword, 0.01)
            .ready
            .is_some()
    );
    assert_eq!(contender(&ready, &far, Weapon::Sword, 0.01).ready, None);
    // Of two ready guards, the one who has not reached his place leaves the
    // token to the other, though he waited longer.
    let mut longer = ready_fighter(2);
    longer.fight.as_mut().unwrap().elapsed += 100_000;
    let contenders = [
        contender(&ready, &near, Weapon::Sword, 0.01),
        contender(&longer, &place(1.0, 90.0), Weapon::Sword, 0.01),
    ];
    let mut holders = Vec::new();
    let grant = share_tokens(&mut holders, &contenders, 10_000);
    assert_eq!(grant.map(|g| g.id), Some(GuardId(1)));
}

/// The bearing of `at` round `player` on the ground, in degrees from +x
/// towards +z, from 0 to 360.
fn bearing_deg(player: V3, at: V3) -> f32 {
    let d = at - player;
    d.z.atan2(d.x).to_degrees().rem_euclid(360.0)
}

#[test]
fn a_second_guard_takes_the_place_opposite_the_first() {
    let player = V3::new(2.0, EYE, 3.0);
    let first = player + V3::new(1.0, 0.0, 0.0);
    let second = player + V3::new(0.7, 0.0, 0.7);
    let out = places(player, &[(GuardId(4), second), (GuardId(2), first)]);
    assert_eq!(out.len(), 2);
    // The first (the lower id) keeps his bearing, the second goes opposite.
    let place = |id| out.iter().find(|(g, _)| *g == GuardId(id)).unwrap().1;
    close(bearing_deg(player, place(2)), 0.0);
    close(bearing_deg(player, place(4)), 180.0);
    for id in [2, 4] {
        close((place(id) - player).horizontal().len(), PLACE_RADIUS);
        close(place(id).y, EYE);
    }
    // One guard alone keeps his bearing at the stand-off.
    let alone = places(player, &[(GuardId(4), second)]);
    close(bearing_deg(player, alone[0].1), 45.0);
    close((alone[0].1 - player).horizontal().len(), GUARD_STAND_OFF);
}

#[test]
fn a_third_guard_splits_the_widest_gap() {
    let player = V3::new(0.0, EYE, 0.0);
    let at = |deg: f32| {
        let r = deg.to_radians();
        player + V3::new(r.cos(), 0.0, r.sin())
    };
    // The first at 0°, the second opposite, the third comes in at 30°.
    let out = places(
        player,
        &[
            (GuardId(1), at(0.0)),
            (GuardId(2), at(180.0)),
            (GuardId(3), at(30.0)),
        ],
    );
    let place = |id| {
        bearing_deg(
            player,
            out.iter().find(|(g, _)| *g == GuardId(id)).unwrap().1,
        )
    };
    close(place(1), 0.0);
    close(place(3), 120.0);
    close(place(2), 240.0);
    // So the third stands in the gap on his side, a third of a circle from
    // each of the others.
}

#[test]
fn the_anchor_given_keeps_his_bearing() {
    let player = V3::new(0.0, EYE, 0.0);
    let first = player + V3::new(1.0, 0.0, 0.0);
    let second = player + V3::new(0.0, 0.0, 1.0);
    let fighters = [(GuardId(2), first), (GuardId(5), second)];
    let out = places_from(player, GuardId(5), &fighters);
    let place = |id| out.iter().find(|(g, _)| *g == GuardId(id)).unwrap().1;
    close(bearing_deg(player, place(5)), 90.0);
    close(bearing_deg(player, place(2)), 270.0);
    // An anchor who does not fight, or no guard at all, gives no places.
    assert_eq!(places_from(player, GuardId(7), &fighters), Vec::new());
    assert_eq!(places(player, &[]), Vec::new());
}

#[test]
fn a_guard_walks_round_the_player_to_his_place() {
    let player = player_at(1.0, 0.0);
    // His place lies behind the player: he walks round, at most a quarter
    // of the circle ahead of where he stands, and holds the stand-off.
    let behind = player + V3::new(0.0, 0.0, -1.0);
    let goal = toward_place(V3::new(0.0, EYE, 0.0), player, behind);
    close((goal - player).horizontal().len(), PLACE_RADIUS);
    close(bearing_deg(player, goal), 0.0);
    // Inside the stand-off, where his body may only step away, he first
    // steps straight out.
    let close_in = player + V3::new(0.0, 0.0, 0.6);
    let out = toward_place(close_in, player, behind);
    close(
        (out - player).horizontal().len(),
        GUARD_STAND_OFF + STEP_OUT,
    );
    close(bearing_deg(player, out), bearing_deg(player, close_in));
    // Within a quarter of the circle he makes straight for it.
    let beside = player + V3::new(-1.0, 0.0, 0.0);
    assert_eq!(toward_place(V3::new(0.0, EYE, 0.0), player, beside), beside);
    // In the stand-off he walks there at his run.
    let mut g = ready_fighter(1);
    g.fight.as_mut().unwrap().pause = 900_000;
    g.fight.as_mut().unwrap().elapsed = 0;
    let p = Perception {
        place: Some(behind),
        ..seen_at(player)
    };
    let out = tick_armed(&mut g, &p, SWORD, 0.01);
    let goal = out.desired_move.unwrap();
    close(bearing_deg(player, goal), 0.0);
    close(out.speed, g.params.run_speed);
}
