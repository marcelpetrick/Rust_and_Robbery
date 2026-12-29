// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::ai::fight::{
    Arms, PAUSE_MAX, PAUSE_MIN, STAGGER, STRIKE, Weapon, micros_to_secs, secs_to_micros,
};
use crate::ai::{
    AwarenessState, BODY_ARROW_POINTS, GuardId, GuardOutput, HitZone, LETHAL_POINTS, Perception,
    SLASH_POINTS, contender, hit_by_arrow, share_tokens, tick_armed,
};
use crate::bow::BowState;
use crate::inventory::ArrowKind;
use crate::math::tests::close;

/// Eye height of the guard and the player in these tests.
const EYE: f32 = 1.6;

/// What a guard who sees the player well saw of him on his last tick.
const SEEN: Sight = Sight {
    strength: 1.0,
    bumped: false,
};

/// A point `d` metres from a guard at the origin who faces north (-Z), at
/// `deg` degrees to his right, at eye height.
fn at(d: f32, deg: f32) -> V3 {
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

/// A militia guard at the origin facing north, hunting the player, who has
/// shouted in this hunt, `elapsed` into `phase` of his fight.
fn fighter(phase: FightPhase, elapsed: Micros) -> Guard {
    let mut g = Guard::new(GuardId(1), V3::new(0.0, EYE, 0.0), Vec::new(), 11);
    g.state = AwarenessState::Pursuit;
    g.suspicion = 1.0;
    g.shouted = true;
    g.fight = Some(Fight {
        elapsed,
        pause: PAUSE_MAX,
        ..Fight::new(phase)
    });
    g
}

/// A slash on `g` from `deg` degrees right of his facing, 1.0 m away.
fn slash(g: &mut Guard, deg: f32) -> HitOutcome {
    hit_by_sword(g, SwordBlow::Slash, Tier::Militia, at(1.0, deg), SEEN)
}

/// A broadhead in the body of `g` at full draw from straight ahead.
fn arrow(g: &mut Guard) -> HitOutcome {
    hit_by_arrow(
        g,
        ArrowKind::Broadhead,
        HitZone::Body,
        1.0,
        at(5.0, 0.0),
        SEEN,
    )
}

fn fight_of(g: &Guard) -> Fight {
    g.fight.expect("he fights")
}

const SWORD: Arms = Arms {
    weapon: Weapon::Sword,
    grant: None,
};

/// Ticks `g` before a player 1.0 m ahead for `secs`, in steps of 10 ms.
fn run(g: &mut Guard, secs: f32) {
    let p = seen_at(at(1.0, 0.0));
    for _ in 0..(secs / 0.01).round() as usize {
        tick_armed(g, &p, SWORD, 0.01);
    }
}

/// Ticks `g` until his phase is `phase`, giving him the token in his
/// stand-off; at most 5 s.
fn run_to(g: &mut Guard, phase: FightPhase) {
    let p = seen_at(at(1.0, 0.0));
    for _ in 0..500 {
        if fight_of(g).phase == phase {
            return;
        }
        // The token only for a blow: a stand-off holds without it.
        let arms = Arms {
            grant: phase.holds_token().then_some(0),
            ..SWORD
        };
        tick_armed(g, &p, arms, 0.01);
    }
    panic!("never reached {phase:?}: {:?}", g.fight);
}

#[test]
fn a_ready_guard_parries_a_blow_from_the_front() {
    for phase in [
        FightPhase::Approach,
        FightPhase::StandOff,
        FightPhase::WindUp,
    ] {
        for deg in [0.0, 59.0, -59.0] {
            let mut g = fighter(phase, 100_000);
            let before = g.clone();
            assert_eq!(slash(&mut g, deg), HitOutcome::Parried, "{phase:?} {deg}");
            assert_eq!(g, before, "a parry changes nothing: {phase:?} {deg}");
        }
        // From the side and from behind he is open.
        for deg in [61.0, 90.0, 180.0] {
            let mut g = fighter(phase, 100_000);
            assert_eq!(slash(&mut g, deg), HitOutcome::Wounded, "{phase:?} {deg}");
            assert_eq!(g.points, SLASH_POINTS);
        }
    }
    assert!(parries(
        &fighter(FightPhase::StandOff, 0).fight.unwrap(),
        true
    ));
    assert!(!parries(
        &fighter(FightPhase::StandOff, 0).fight.unwrap(),
        false
    ));
}

#[test]
fn a_guard_in_recovery_takes_a_frontal_blow() {
    for phase in [
        FightPhase::Strike,
        FightPhase::Recovery,
        FightPhase::Stagger,
    ] {
        let mut g = fighter(phase, 10_000);
        assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded, "{phase:?}");
        assert_eq!(g.points, SLASH_POINTS, "{phase:?}");
        assert_eq!(g.state, AwarenessState::Pursuit);
    }
}

#[test]
fn a_cut_in_the_recovery_staggers_the_guard_back() {
    let mut g = fighter(FightPhase::Recovery, 400_000);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, 0));
    assert_eq!(f.hurt.lock, Lock::NextStrike);
    // He slides 0.5 m straight back over the 0.25 s, facing the player.
    let p = seen_at(at(1.0, 0.0));
    let start = g.pos;
    let mut steps = 0;
    while fight_of(&g).phase == FightPhase::Stagger {
        let out = tick_armed(&mut g, &p, SWORD, 0.01);
        assert_eq!(out.face, Some(p.player_pos));
        steps += 1;
        assert!(steps < 100, "the stagger never ended");
        if fight_of(&g).phase != FightPhase::Stagger {
            break;
        }
        let to = out.desired_move.expect("he slides");
        close(out.speed, STAGGER_SLIDE / micros_to_secs(STAGGER));
        let dir = (to - g.pos).horizontal().normalize();
        close(dir.z, 1.0);
        g.pos = g.pos + dir * (out.speed * 0.01);
    }
    assert_eq!(steps, 25);
    close((g.pos - start).len(), STAGGER_SLIDE - 0.02);
    assert_eq!(fight_of(&g).phase, FightPhase::Approach);
}

#[test]
fn a_wound_in_the_strike_does_not_stop_the_blow() {
    let mut g = fighter(FightPhase::Strike, 50_000);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    assert!(fight_of(&g).hurt.stagger_owed);
    let p = seen_at(at(1.0, 0.0));
    let out = tick_armed(&mut g, &p, SWORD, 0.15);
    let contact = out.fight.contact.expect("the blow goes on");
    assert_eq!((contact.at, contact.hit), (100_000, true));
    let f = fight_of(&g);
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, 50_000));
    assert!(!f.hurt.stagger_owed);
    // A cut from the side in the wind-up staggers him after his contact.
    let mut g = fighter(FightPhase::WindUp, 500_000);
    assert_eq!(slash(&mut g, 90.0), HitOutcome::Wounded);
    assert_eq!(fight_of(&g).phase, FightPhase::WindUp);
    let out = tick_armed(&mut g, &p, SWORD, 0.3);
    assert_eq!(out.fight.strike, Some(100_000));
    assert_eq!(out.fight.contact.map(|c| c.at), Some(250_000));
    let f = fight_of(&g);
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, 50_000));
}

#[test]
fn a_guard_takes_one_melee_wound_per_blow() {
    // Wounded in his recovery: every melee blow is parried, from any side,
    // through the stagger, the approach, the stand-off and the wind-up of
    // his next blow, until its strike begins.
    let mut g = fighter(FightPhase::Recovery, 100_000);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    for phase in [
        FightPhase::Stagger,
        FightPhase::Approach,
        FightPhase::StandOff,
        FightPhase::WindUp,
    ] {
        run_to(&mut g, phase);
        for deg in [0.0, 90.0, 180.0] {
            assert_eq!(slash(&mut g, deg), HitOutcome::Parried, "{phase:?} {deg}");
        }
    }
    assert_eq!(g.points, SLASH_POINTS);
    run_to(&mut g, FightPhase::Strike);
    assert_eq!(fight_of(&g).hurt.lock, Lock::Open);
    // The strike of his next blow is open: the second cut lands, and two
    // slashes kill a militia man.
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Killed);
    // Wounded from the side in a wind-up: the strike of that blow does not
    // count, the strike of the next one does.
    let mut g = fighter(FightPhase::WindUp, 100_000);
    assert_eq!(slash(&mut g, 90.0), HitOutcome::Wounded);
    assert_eq!(fight_of(&g).hurt.lock, Lock::StrikeAfterNext);
    run_to(&mut g, FightPhase::Strike);
    assert_eq!(fight_of(&g).hurt.lock, Lock::NextStrike);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Parried);
    run_to(&mut g, FightPhase::Stagger);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Parried);
    run_to(&mut g, FightPhase::WindUp);
    run_to(&mut g, FightPhase::Strike);
    assert_eq!(fight_of(&g).hurt.lock, Lock::Open);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Killed);
    assert_eq!(Lock::Open.after_strike(), Lock::Open);
}

#[test]
fn a_cut_into_the_stagger_is_parried() {
    let mut g = fighter(FightPhase::Recovery, 100_000);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    assert_eq!(fight_of(&g).phase, FightPhase::Stagger);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Parried);
    // A stagger an arrow caused is open from the front.
    let mut g = fighter(FightPhase::Recovery, 100_000);
    assert_eq!(arrow(&mut g), HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!((f.phase, f.hurt.lock), (FightPhase::Stagger, Lock::Open));
    run(&mut g, 0.1);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    // The cut does not restart the stagger.
    let f = fight_of(&g);
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, 100_000));
    assert_eq!(g.points, BODY_ARROW_POINTS + SLASH_POINTS);
}

#[test]
fn an_arrow_is_never_parried() {
    // In the stand-off, from the front: wounded, and he flinches.
    let mut g = fighter(FightPhase::StandOff, PAUSE_MAX);
    assert_eq!(arrow(&mut g), HitOutcome::Wounded);
    assert_eq!(g.points, BODY_ARROW_POINTS);
    let f = fight_of(&g);
    assert_eq!(
        (f.phase, f.elapsed, f.hurt.flinch),
        (FightPhase::StandOff, 0, FLINCH)
    );
    assert!((PAUSE_MIN..=PAUSE_MAX).contains(&f.pause));
    assert_eq!(f.hurt.lock, Lock::Open);
    // In a stagger it adds its points without restarting it.
    let mut g = fighter(FightPhase::Stagger, 100_000);
    assert_eq!(arrow(&mut g), HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, 100_000));
    // Behind the lock of a melee wound too.
    let mut g = fighter(FightPhase::Recovery, 100_000);
    assert_eq!(slash(&mut g, 0.0), HitOutcome::Wounded);
    assert_eq!(arrow(&mut g), HitOutcome::Wounded);
    assert_eq!(g.points, SLASH_POINTS + BODY_ARROW_POINTS);
}

#[test]
fn a_flinch_roots_a_guard_and_his_pause_starts_after_it() {
    let mut g = fighter(FightPhase::StandOff, PAUSE_MAX);
    assert_eq!(slash(&mut g, 90.0), HitOutcome::Wounded);
    let pause = fight_of(&g).pause;
    // In the approach, too, he flinches.
    let mut a = fighter(FightPhase::Approach, 100_000);
    assert_eq!(slash(&mut a, 90.0), HitOutcome::Wounded);
    assert_eq!(fight_of(&a).hurt.flinch, FLINCH);
    let p = seen_at(at(1.0, 0.0));
    let mut ready_at = None;
    for step in 1..=200u32 {
        let rooted = fight_of(&g).hurt.flinch > 0;
        if ready_at.is_none() && contender(&g, &p, Weapon::Sword, 0.01).ready.is_some() {
            ready_at = Some(step);
        }
        let out = tick_armed(&mut g, &p, SWORD, 0.01);
        assert_eq!(out.desired_move.is_none(), rooted, "step {step}");
    }
    // Ready in the step in which the flinch and the pause have run out.
    let want = (FLINCH + pause).div_ceil(10_000);
    assert_eq!(ready_at, Some(want));
}

#[test]
fn a_cut_is_judged_at_its_moment_in_the_step() {
    let step = secs_to_micros(1.0 / 60.0);
    let p = seen_at(at(1.0, 0.0));
    // The guard's brain holds the end of the step; the cut finds him as he
    // stood at its moment.
    let judge = |phase, elapsed, cut_at, deg| {
        let mut g = fighter(phase, elapsed);
        let start = g.fight;
        tick_armed(&mut g, &p, SWORD, micros_to_secs(step));
        let moment = CutMoment {
            start,
            grant: None,
            at: cut_at,
            step,
        };
        let outcome = cut(
            &mut g,
            SwordBlow::Slash,
            Tier::Militia,
            at(1.0, deg),
            SEEN,
            moment,
        );
        (outcome, g.fight)
    };
    // 595 ms into the wind-up he still parries; at 605 ms he strikes.
    let (outcome, _) = judge(FightPhase::WindUp, 590_000, 5_000, 0.0);
    assert_eq!(outcome, HitOutcome::Parried);
    let (outcome, f) = judge(FightPhase::WindUp, 590_000, 15_000, 0.0);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = f.unwrap();
    assert_eq!((f.phase, f.elapsed), (FightPhase::Strike, step - 10_000));
    assert!(f.hurt.stagger_owed);
    // 5 ms before the end of his recovery he staggers from the cut's
    // moment; 5 ms after it he parries in his stand-off.
    let (outcome, f) = judge(FightPhase::Recovery, 790_000, 5_000, 0.0);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = f.unwrap();
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, step - 5_000));
    let (outcome, f) = judge(FightPhase::Recovery, 790_000, 15_000, 0.0);
    assert_eq!(outcome, HitOutcome::Parried);
    assert_eq!(f.unwrap().phase, FightPhase::StandOff);
    // A cut in the strike before its contact staggers him at the contact.
    let (outcome, f) = judge(FightPhase::Strike, STRIKE - 10_000, 2_000, 0.0);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = f.unwrap();
    assert_eq!((f.phase, f.elapsed), (FightPhase::Stagger, step - 10_000));
    // A guard whose fight began in the step parries from its start.
    let mut g = fighter(FightPhase::Approach, 0);
    g.fight = None;
    tick_armed(&mut g, &p, SWORD, micros_to_secs(step));
    assert!(g.fight.is_some());
    let moment = CutMoment {
        start: None,
        grant: None,
        at: 1,
        step,
    };
    assert_eq!(
        cut(
            &mut g,
            SwordBlow::Slash,
            Tier::Militia,
            at(1.0, 0.0),
            SEEN,
            moment
        ),
        HitOutcome::Parried
    );
    // Without a fight the cut lands as it always did.
    let mut g = fighter(FightPhase::Approach, 0);
    g.fight = None;
    let moment = CutMoment {
        start: None,
        grant: None,
        at: 1,
        step,
    };
    assert_eq!(
        cut(
            &mut g,
            SwordBlow::Slash,
            Tier::Militia,
            at(1.0, 0.0),
            SEEN,
            moment
        ),
        HitOutcome::Wounded
    );
    // The projection draws nothing from his generator.
    let g = fighter(FightPhase::Recovery, 790_000);
    let projected = project(&g.fight.unwrap(), &g.rng, None, 20_000);
    assert_eq!(projected.phase, FightPhase::StandOff);
    assert_eq!(projected.elapsed, 10_000);
    // A cut that kills him at its moment leaves him no fight to carry on.
    let mut g = fighter(FightPhase::Recovery, 400_000);
    g.points = LETHAL_POINTS - SLASH_POINTS;
    let start = g.fight;
    tick_armed(&mut g, &p, SWORD, micros_to_secs(step));
    let moment = CutMoment {
        start,
        grant: None,
        at: 5_000,
        step,
    };
    let outcome = cut(
        &mut g,
        SwordBlow::Slash,
        Tier::Militia,
        at(1.0, 0.0),
        SEEN,
        moment,
    );
    assert_eq!(outcome, HitOutcome::Killed);
    assert_eq!((g.state, g.fight), (AwarenessState::Dead, None));
}

/// One step of `dt` of a lone guard `g` before `p`: the tokens are shared
/// among the holders, then he thinks with his grant.
fn turn(g: &mut Guard, p: &Perception, holders: &mut Vec<GuardId>, dt: Micros) -> GuardOutput {
    let secs = micros_to_secs(dt);
    let rival = contender(g, p, Weapon::Sword, secs);
    let grant = share_tokens(holders, &[rival], dt)
        .filter(|grant| grant.id == g.id)
        .map(|grant| grant.at);
    let arms = Arms {
        weapon: Weapon::Sword,
        grant,
    };
    tick_armed(g, p, arms, secs)
}

#[test]
fn a_wound_before_his_grant_in_a_step_frees_the_token_until_his_new_pause_ends() {
    // His pause ends 5 ms into a step and he takes the token there; a cut
    // from his side met him 2 ms into the same step. The cut comes first:
    // he flinches and draws a new pause, the next step frees the token, and
    // he winds up once the flinch and the new pause have run from the cut.
    let p = seen_at(at(1.0, 0.0));
    let mut g = fighter(FightPhase::StandOff, PAUSE_MAX - 5_000);
    let mut holders = Vec::new();
    let step = 10_000;
    let start = g.fight;
    let out = turn(&mut g, &p, &mut holders, step);
    assert_eq!(out.fight.wind_up, Some(5_000));
    assert_eq!(holders, vec![GuardId(1)]);
    let moment = CutMoment {
        start,
        grant: Some(5_000),
        at: 2_000,
        step,
    };
    let side = at(1.0, 90.0);
    let outcome = cut(&mut g, SwordBlow::Slash, Tier::Militia, side, SEEN, moment);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!(
        (f.phase, f.elapsed, f.hurt.flinch),
        (FightPhase::StandOff, 0, FLINCH - 8_000)
    );
    turn(&mut g, &p, &mut holders, step);
    assert!(holders.is_empty(), "{holders:?}");
    let due = 2_000 + FLINCH + f.pause;
    let mut now = 2 * step;
    loop {
        let out = turn(&mut g, &p, &mut holders, step);
        if let Some(begun) = out.fight.wind_up {
            assert_eq!(now + begun, due);
            break;
        }
        now += step;
        assert!(now < 2_000_000, "he never winds up again");
    }
}

#[test]
fn a_cut_after_his_grant_in_a_step_finds_him_in_his_wind_up() {
    // His pause ends 5 ms into a step and he takes the token there, and his
    // grunt goes out; a cut meets him 8 ms into the same step. His wind-up
    // began first: from the front he parries it, from the side it wounds him
    // in the wind-up, which goes on with a stagger owed (design 6.3).
    let p = seen_at(at(1.0, 0.0));
    let step = 10_000;
    let granted = |cut_at: Micros, deg: f32| {
        let mut g = fighter(FightPhase::StandOff, PAUSE_MAX - 5_000);
        let mut holders = Vec::new();
        let start = g.fight;
        let out = turn(&mut g, &p, &mut holders, step);
        assert_eq!(out.fight.wind_up, Some(5_000));
        let moment = CutMoment {
            start,
            grant: Some(5_000),
            at: cut_at,
            step,
        };
        let from = at(1.0, deg);
        let outcome = cut(&mut g, SwordBlow::Slash, Tier::Militia, from, SEEN, moment);
        (outcome, g, holders)
    };
    let (outcome, g, _) = granted(8_000, 0.0);
    assert_eq!(outcome, HitOutcome::Parried);
    let f = fight_of(&g);
    assert_eq!(
        (f.phase, f.elapsed, f.hurt),
        (FightPhase::WindUp, 5_000, Hurt::default())
    );
    let wounded = Hurt {
        flinch: 0,
        stagger_owed: true,
        lock: Lock::StrikeAfterNext,
    };
    let (outcome, mut g, mut holders) = granted(8_000, 90.0);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!(
        (f.phase, f.elapsed, f.hurt),
        (FightPhase::WindUp, 5_000, wounded)
    );
    turn(&mut g, &p, &mut holders, step);
    assert_eq!(holders, vec![GuardId(1)], "he keeps the token");
    assert_eq!(fight_of(&g).phase, FightPhase::WindUp);
    // At the very moment of his grant the guard comes first: his wind-up
    // has begun.
    let (outcome, g, _) = granted(5_000, 90.0);
    assert_eq!(outcome, HitOutcome::Wounded);
    let f = fight_of(&g);
    assert_eq!(
        (f.phase, f.elapsed, f.hurt),
        (FightPhase::WindUp, 5_000, wounded)
    );
}

#[test]
fn a_flinch_holds_his_wind_up_before_a_drawn_bow_until_it_ends() {
    // A drawn bow close by leaves him no pause (design 6.3), but the
    // flinch still roots him: he is ready, takes the token and winds up
    // only at the moment the flinch ends.
    let mut p = seen_at(at(1.0, 0.0));
    p.player_bow = BowState::Drawing { t: 0.1 };
    let step = 10_000;
    let flinching = |flinch: Micros| {
        let mut g = fighter(FightPhase::StandOff, 0);
        g.fight.as_mut().unwrap().hurt.flinch = flinch;
        g
    };
    // A flinch 1 µs longer than the step: not ready in it.
    let g = flinching(step + 1);
    assert_eq!(
        contender(&g, &p, Weapon::Sword, micros_to_secs(step)).ready,
        None
    );
    // A flinch that ends inside the step or at its end: ready from there,
    // and the wind-up begins as it ends.
    for flinch in [step, 7_000] {
        let mut g = flinching(flinch);
        let rival = contender(&g, &p, Weapon::Sword, micros_to_secs(step));
        assert_eq!(rival.ready, Some(step - flinch), "{flinch}");
        let out = turn(&mut g, &p, &mut Vec::new(), step);
        assert_eq!(out.fight.wind_up, Some(flinch), "{flinch}");
    }
    // A whole flinch: the wind-up begins at its end, not before.
    let mut g = flinching(FLINCH);
    let mut holders = Vec::new();
    let mut now = 0;
    let begun = loop {
        let out = turn(&mut g, &p, &mut holders, step);
        if let Some(at) = out.fight.wind_up {
            break now + at;
        }
        now += step;
        assert!(now < 2_000_000, "he never winds up");
    };
    assert_eq!(begun, FLINCH);
}
