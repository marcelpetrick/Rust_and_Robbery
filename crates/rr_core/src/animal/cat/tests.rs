// SPDX-License-Identifier: GPL-3.0-or-later
//! Cat rule tests.

use super::*;
use crate::animal::tests::{perception, quiet, seed_where};
use crate::animal::{AnimalId, AnimalOutput, AnimalSound, tick};
use crate::math::tests::{close, close_v};
use crate::rng::SplitMix64;
use crate::stealth::{NoiseEvent, Surface};

const STILL: MotionState = MotionState::Still;
const WALK: MotionState = MotionState::Walking;
const RUN: MotionState = MotionState::Running;
const UP: Stance = Stance::Standing;
const LOW: Stance = Stance::Crouched;

fn cat_in(state: CatState, agitation: f32, seed: u64) -> Animal {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, seed);
    c.state = AnimalState::Cat(state);
    c.agitation = agitation;
    c
}

fn still_at(x: f32) -> AnimalPerception {
    perception(V3::new(x, 1.6, 0.0), STILL, UP)
}

/// The emote the cat's generator will pick next for `kind`.
fn next_emote(c: &Animal, kind: fn(u8) -> AnimalEmote) -> AnimalEmote {
    AnimalEmote::pick(kind, &mut c.rng.clone())
}

#[test]
fn calm_states() {
    let calm: Vec<bool> = CatState::ALL.iter().map(|s| s.is_calm()).collect();
    assert_eq!(
        calm,
        vec![true, true, true, false, false, false, true, true]
    );
}

#[test]
fn constants_keep_their_tuned_values() {
    let values = [
        NOTICE_RADIUS,
        PERSONAL_SPACE,
        RUN_ANNOYANCE,
        CLOSE_ANNOYANCE,
        BUMP_ANNOYANCE,
        STARTLE_GAIN,
        HEARING_THRESHOLD,
        DECAY,
        SOOTHE_DECAY,
        WARY_AT,
        HISS_AT,
        SCREAM_AT,
        CALM_AT,
        AFTER_SCREAM,
        HISS_REPEAT,
        FLEE_MAX,
    ];
    let expected = [
        5.0, 1.5, 0.35, 0.25, 0.5, 0.5, 0.15, 0.05, 0.2, 0.3, 0.6, 1.0, 0.15, 0.5, 2.5, 8.0,
    ];
    for (v, e) in values.iter().zip(expected) {
        close(*v, e);
    }
    let movement = [
        STROLL_SPEED,
        FLEE_SPEED,
        APPROACH_SPEED,
        ROAM_MIN,
        ROAM_MAX,
        CURIOUS_RADIUS,
        CURIOUS_GAP,
        NAP_CHANCE,
        GROOM_CHANCE,
        NAP_MIN,
        NAP_MAX,
        GROOM_MIN,
        GROOM_MAX,
        RUB_RADIUS,
        RUB_WAIT,
        RUB_CHANCE,
        RUB_DISTANCE,
        APPROACH_GIVE_UP,
        RUB_TIME,
    ];
    let expected = [
        0.6, 3.5, 0.4, 1.0, 4.0, 4.0, 1.0, 0.2, 0.3, 15.0, 30.0, 4.0, 8.0, 1.5, 3.0, 0.4, 0.4, 3.0,
        4.0,
    ];
    for (v, e) in movement.iter().zip(expected) {
        close(*v, e);
    }
}

#[test]
fn annoyance_rate_table() {
    // Running in sight: annoying up to and including the notice radius.
    close(annoyance_rate(5.0, RUN, LOW, true), 0.35);
    close(annoyance_rate(5.01, RUN, LOW, true), -0.05);
    // Running out of sight but far away: just decay.
    close(annoyance_rate(3.0, RUN, UP, false), -0.05);
    // Running right next to the cat adds both.
    close(annoyance_rate(1.0, RUN, UP, true), 0.6);
    // Unseen but upright and moving in personal space.
    close(annoyance_rate(1.5, RUN, UP, false), 0.25);
    close(annoyance_rate(1.5, WALK, UP, true), 0.25);
    close(annoyance_rate(1.51, WALK, UP, true), -0.05);
    // Crouched walking is fine, even very close: it soothes.
    close(annoyance_rate(0.5, WALK, LOW, true), -0.2);
    close(annoyance_rate(5.0, WALK, LOW, true), -0.2);
    close(annoyance_rate(5.01, WALK, LOW, true), -0.05);
    // Standing still soothes, even right next to the cat.
    close(annoyance_rate(0.2, STILL, UP, true), -0.2);
    close(annoyance_rate(4.0, STILL, UP, false), -0.2);
    close(annoyance_rate(6.0, STILL, UP, true), -0.05);
    // Crouch-running out of sight does not count as waiting.
    close(annoyance_rate(1.0, RUN, LOW, false), -0.05);
}

#[test]
fn startling_sounds() {
    let kinds = [
        (NoiseKind::ArrowImpact, true),
        (NoiseKind::Thrown, true),
        (NoiseKind::BodyDrop, true),
        (NoiseKind::Shout, true),
        (NoiseKind::Landing(Surface::Wood), true),
        (NoiseKind::Footstep(Surface::Stone), false),
        (NoiseKind::Door, false),
        (NoiseKind::Animal(AnimalSound::Bark), false),
        (NoiseKind::Animal(AnimalSound::Scream), false),
    ];
    for (kind, expected) in kinds {
        assert_eq!(startles(kind), expected, "{kind:?}");
    }
}

#[test]
fn bump_makes_a_calm_cat_wary_and_it_meows() {
    let mut c = cat_in(CatState::Napping, 0.0, 3);
    c.wait_timer = 20.0;
    let mut p = still_at(0.3);
    p.bumped = true;
    let meow = next_emote(&c, AnimalEmote::Meow);
    let out = tick(&mut c, &p, 0.25);
    // 0.5 from the bump, minus 0.2/s soothing for 0.25 s.
    close(c.agitation, 0.45);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
    assert_eq!(c.wait_timer, 0.0);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            emote: Some(meow),
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn startle_scales_with_perceived_loudness_and_threshold() {
    let shout = |loudness: f32| NoiseEvent {
        pos: V3::new(2.0, 0.0, 0.0),
        loudness,
        kind: NoiseKind::Shout,
    };
    let mut p = quiet();
    p.noises = vec![shout(0.4), shout(0.8)];
    let mut c = cat_in(CatState::Napping, 0.0, 3);
    c.wait_timer = 20.0;
    tick(&mut c, &p, 0.0);
    // The loudest counts: 0.5 * 0.8.
    close(c.agitation, 0.4);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));

    // At the threshold it startles, below it does not.
    p.noises = vec![shout(HEARING_THRESHOLD)];
    let mut c = cat_in(CatState::Napping, 0.0, 3);
    c.wait_timer = 20.0;
    tick(&mut c, &p, 0.0);
    close(c.agitation, 0.075);
    p.noises = vec![shout(0.149)];
    let mut c = cat_in(CatState::Napping, 0.0, 3);
    c.wait_timer = 20.0;
    tick(&mut c, &p, 0.0);
    close(c.agitation, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));

    // Annoyance never goes above one.
    p.noises = vec![shout(5.0)];
    let mut c = cat_in(CatState::Hissing, 0.9, 3);
    tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Screaming));
    close(c.agitation, AFTER_SCREAM);
}

#[test]
fn just_below_wary_stays_calm_and_exactly_wary_turns() {
    let mut c = cat_in(CatState::Napping, 0.299, 3);
    c.wait_timer = 20.0;
    tick(&mut c, &quiet(), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
    let mut c = cat_in(CatState::Napping, 0.3, 3);
    c.wait_timer = 20.0;
    tick(&mut c, &quiet(), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
}

#[test]
fn a_rubbing_cat_that_gets_bumped_turns_wary() {
    let mut c = cat_in(CatState::RubbingLegs, 0.0, 3);
    c.wait_timer = 3.0;
    let mut p = still_at(0.3);
    p.bumped = true;
    tick(&mut c, &p, 0.1);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
}

// ---- Strolling, napping, grooming ------------------------------------------

#[test]
fn strolling_walks_to_its_target_until_it_arrives() {
    let mut c = cat_in(CatState::Strolling, 0.0, 3);
    c.target = Some(V3::new(0.0, 0.0, 3.0));
    let rng = c.rng.clone();
    let out = tick(&mut c, &quiet(), 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(0.0, 0.0, 3.0)),
            speed: STROLL_SPEED,
            ..AnimalOutput::default()
        }
    );
    // No random draw while walking.
    assert_eq!(c.rng, rng);
    // Just outside the arrival radius it still walks.
    c.pos = V3::new(0.0, 0.0, 2.69);
    assert_eq!(tick(&mut c, &quiet(), 0.25).desired_move, c.target);
    assert_eq!(c.rng, rng);
}

#[test]
fn an_arrived_cat_naps_grooms_or_picks_a_new_spot() {
    let nap = seed_where(|r| r.next_f32() < 0.2);
    let mut c = cat_in(CatState::Strolling, 0.0, nap);
    c.target = Some(V3::new(0.0, 0.0, 0.3));
    let mut r = SplitMix64::new(nap);
    r.next_f32();
    let length = r.range_f32(NAP_MIN, NAP_MAX);
    assert_eq!(tick(&mut c, &quiet(), 0.25), AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
    close(c.wait_timer, length);
    assert_eq!(c.target, None);
    assert_eq!(c.rng, r);

    let groom = seed_where(|r| (0.2..0.5).contains(&r.next_f32()));
    let mut c = cat_in(CatState::Strolling, 0.0, groom);
    let mut r = SplitMix64::new(groom);
    r.next_f32();
    let length = r.range_f32(GROOM_MIN, GROOM_MAX);
    assert_eq!(tick(&mut c, &quiet(), 0.25), AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Grooming));
    close(c.wait_timer, length);

    let walk = seed_where(|r| r.next_f32() >= 0.5);
    let mut c = cat_in(CatState::Strolling, 0.0, walk);
    let mut r = SplitMix64::new(walk);
    r.next_f32();
    let spot = crate::animal::roam_point(V3::ZERO, ROAM_MIN, ROAM_MAX, &mut r);
    let out = tick(&mut c, &quiet(), 0.25);
    assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
    assert_eq!(c.target, Some(spot));
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(spot),
            speed: STROLL_SPEED,
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn a_curious_cat_strolls_up_to_a_still_player() {
    let walk = seed_where(|r| r.next_f32() >= 0.5);
    let mut c = cat_in(CatState::Strolling, 0.0, walk);
    c.pos = V3::new(0.0, 0.25, 0.0);
    let out = tick(&mut c, &still_at(4.0), 0.25);
    // One metre short of the player, on the cat's side, at the cat's height.
    assert_eq!(out.desired_move, Some(V3::new(3.0, 0.25, 0.0)));
    close_v(c.target.unwrap(), V3::new(3.0, 0.25, 0.0));

    // A walking player or one beyond the curious radius is ignored.
    for p in [
        still_at(4.01),
        perception(V3::new(3.0, 1.6, 0.0), WALK, LOW),
    ] {
        let mut c = cat_in(CatState::Strolling, 0.0, walk);
        let mut r = SplitMix64::new(walk);
        r.next_f32();
        let spot = crate::animal::roam_point(V3::ZERO, ROAM_MIN, ROAM_MAX, &mut r);
        assert_eq!(tick(&mut c, &p, 0.25).desired_move, Some(spot));
    }
}

#[test]
fn resting_counts_down_then_strolls() {
    for state in [CatState::Napping, CatState::Grooming] {
        let mut c = cat_in(state, 0.0, 3);
        c.wait_timer = 1.0;
        assert_eq!(tick(&mut c, &quiet(), 0.75), AnimalOutput::default());
        assert_eq!(c.state, AnimalState::Cat(state));
        close(c.wait_timer, 0.25);
        tick(&mut c, &quiet(), 0.25);
        assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
        assert_eq!(c.wait_timer, 0.0);
    }
}

// ---- Leg rubs ----------------------------------------------------------------

/// A napping cat with a long nap ahead and the given stillness count.
fn dozing(seed: u64, still: f32) -> Animal {
    let mut c = cat_in(CatState::Napping, 0.0, seed);
    c.wait_timer = 100.0;
    c.still_timer = still;
    c
}

#[test]
fn stillness_counts_up_and_rolls_every_three_seconds() {
    let yes = seed_where(|r| r.next_f32() < 0.4);
    let mut c = dozing(yes, 0.0);
    let rng = c.rng.clone();
    tick(&mut c, &still_at(1.0), 1.0);
    tick(&mut c, &still_at(1.0), 1.0);
    close(c.still_timer, 2.0);
    assert_eq!(c.rng, rng);
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
    let out = tick(&mut c, &still_at(1.0), 1.0);
    assert_eq!(c.still_timer, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Approaching));
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::ZERO + V3::new(1.0, 0.0, 0.0)),
            speed: APPROACH_SPEED,
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn a_failed_roll_waits_for_the_next_three_seconds() {
    let no = seed_where(|r| r.next_f32() >= 0.4);
    let mut c = dozing(no, 2.9);
    let mut r = SplitMix64::new(no);
    r.next_f32();
    tick(&mut c, &still_at(1.5), 0.1);
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
    assert_eq!(c.still_timer, 0.0);
    assert_eq!(c.rng, r);
    // Grooming and strolling cats roll too.
    let yes = seed_where(|r| r.next_f32() < 0.4);
    for state in [CatState::Grooming, CatState::Strolling] {
        let mut c = cat_in(state, 0.0, yes);
        c.wait_timer = 100.0;
        c.target = Some(V3::new(0.0, 0.0, 3.0));
        c.still_timer = 2.9;
        tick(&mut c, &still_at(1.0), 0.1);
        assert_eq!(c.state, AnimalState::Cat(CatState::Approaching));
    }
}

#[test]
fn movement_distance_or_annoyance_resets_the_stillness_count() {
    let yes = seed_where(|r| r.next_f32() < 0.4);
    let cases = [
        (perception(V3::new(1.0, 1.6, 0.0), WALK, LOW), 0.0),
        (still_at(1.51), 0.0),
        (still_at(1.0), 0.25),
    ];
    for (p, agitation) in cases {
        let mut c = dozing(yes, 2.9);
        c.agitation = agitation;
        let rng = c.rng.clone();
        tick(&mut c, &p, 0.25);
        assert_eq!(c.still_timer, 0.0);
        assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
        assert_eq!(c.rng, rng);
    }
    // Just calm enough: annoyance 0.149 after soothing still counts.
    let mut c = dozing(yes, 1.0);
    c.agitation = 0.199;
    tick(&mut c, &still_at(1.0), 0.25);
    close(c.agitation, 0.149);
    close(c.still_timer, 1.25);
}

#[test]
fn approaching_walks_up_then_rubs() {
    let mut c = cat_in(CatState::Approaching, 0.0, 3);
    c.pos = V3::new(0.0, 0.2, 0.0);
    let out = tick(&mut c, &still_at(2.0), 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(2.0, 0.2, 0.0)),
            speed: APPROACH_SPEED,
            ..AnimalOutput::default()
        }
    );
    assert_eq!(c.state, AnimalState::Cat(CatState::Approaching));

    c.pos = V3::new(1.6, 0.0, 0.0);
    let rub = next_emote(&c, AnimalEmote::RubLegs);
    let p = still_at(2.0);
    let out = tick(&mut c, &p, 0.25);
    assert_eq!(c.state, AnimalState::Cat(CatState::RubbingLegs));
    close(c.wait_timer, RUB_TIME);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            emote: Some(rub),
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn approaching_gives_up_when_the_player_moves_or_is_far() {
    let walking = perception(V3::new(1.0, 1.6, 0.0), WALK, LOW);
    for p in [walking, still_at(3.01)] {
        let mut c = cat_in(CatState::Approaching, 0.0, 3);
        let rng = c.rng.clone();
        assert_eq!(tick(&mut c, &p, 0.25), AnimalOutput::default());
        assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
        assert_eq!(c.rng, rng);
    }
}

#[test]
fn approach_boundaries_are_inclusive() {
    // Exactly at the rub distance it rubs; exactly at give-up it keeps going.
    let mut c = cat_in(CatState::Approaching, 0.0, 3);
    c.pos = V3::new(1.6, 0.0, 0.0);
    tick(&mut c, &still_at(2.0), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::RubbingLegs));
    let mut c = cat_in(CatState::Approaching, 0.0, 3);
    tick(&mut c, &still_at(0.41), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Approaching));
    tick(&mut c, &still_at(3.0), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Approaching));
}

#[test]
fn rubbing_lasts_then_purrs() {
    let mut c = cat_in(CatState::RubbingLegs, 0.0, 3);
    c.wait_timer = 0.5;
    let p = still_at(0.3);
    let out = tick(&mut c, &p, 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    close(c.wait_timer, 0.25);
    let purr = next_emote(&c, AnimalEmote::Purr);
    let out = tick(&mut c, &p, 0.25);
    assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
    assert_eq!(
        out,
        AnimalOutput {
            emote: Some(purr),
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn rubbing_stops_silently_when_the_player_moves() {
    let mut c = cat_in(CatState::RubbingLegs, 0.0, 3);
    c.wait_timer = 3.0;
    let rng = c.rng.clone();
    let out = tick(&mut c, &perception(V3::new(0.3, 1.6, 0.0), WALK, LOW), 0.25);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
    assert_eq!(c.rng, rng);
}

// ---- Wary, hissing, screaming ------------------------------------------------

#[test]
fn wary_watches_hisses_or_relaxes() {
    let p = still_at(2.0);
    let mut c = cat_in(CatState::Wary, 0.4, 3);
    let out = tick(&mut c, &p, 0.0);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));

    let mut c = cat_in(CatState::Wary, HISS_AT, 3);
    c.pos = V3::new(0.5, 0.0, 0.5);
    let hiss = next_emote(&c, AnimalEmote::Hiss);
    let out = tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Hissing));
    close(c.wait_timer, HISS_REPEAT);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            noise: Some(NoiseEvent::new(
                NoiseKind::Animal(AnimalSound::Hiss),
                V3::new(0.5, 0.0, 0.5)
            )),
            emote: Some(hiss),
            ..AnimalOutput::default()
        }
    );

    let mut c = cat_in(CatState::Wary, 0.149, 3);
    assert_eq!(tick(&mut c, &p, 0.0), AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
    // Exactly at the calm line it stays wary.
    let mut c = cat_in(CatState::Wary, CALM_AT, 3);
    tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
    // Just below the hiss line it stays wary.
    let mut c = cat_in(CatState::Wary, 0.599, 3);
    tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
}

#[test]
fn hissing_repeats_on_its_timer() {
    let p = still_at(2.0);
    let mut c = cat_in(CatState::Hissing, 0.8, 3);
    c.wait_timer = 0.5;
    let out = tick(&mut c, &p, 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    close(c.wait_timer, 0.25);
    let hiss = next_emote(&c, AnimalEmote::Hiss);
    let out = tick(&mut c, &p, 0.25);
    assert_eq!(out.emote, Some(hiss));
    assert_eq!(
        out.noise.map(|n| n.kind),
        Some(NoiseKind::Animal(AnimalSound::Hiss))
    );
    close(c.wait_timer, HISS_REPEAT);
    assert_eq!(c.state_timer, 0.0);
}

#[test]
fn hissing_calms_down_to_wary() {
    let p = still_at(2.0);
    let mut c = cat_in(CatState::Hissing, 0.299, 3);
    c.wait_timer = 2.0;
    let out = tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    let mut c = cat_in(CatState::Hissing, WARY_AT, 3);
    c.wait_timer = 2.0;
    tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Hissing));
}

#[test]
fn a_full_scream_runs_home_loudly() {
    let mut c = cat_in(CatState::Hissing, 0.95, 3);
    c.home = V3::new(5.0, 0.0, 5.0);
    c.pos = V3::new(1.0, 0.0, 0.0);
    let scream = next_emote(&c, AnimalEmote::Scream);
    let mut p = still_at(2.0);
    p.bumped = true;
    let out = tick(&mut c, &p, 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Screaming));
    close(c.agitation, AFTER_SCREAM);
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(5.0, 0.0, 5.0)),
            speed: FLEE_SPEED,
            noise: Some(NoiseEvent::new(
                NoiseKind::Animal(AnimalSound::Scream),
                V3::new(1.0, 0.0, 0.0)
            )),
            emote: Some(scream),
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn just_below_scream_keeps_hissing() {
    let mut c = cat_in(CatState::Hissing, 0.999, 3);
    c.wait_timer = 2.0;
    tick(&mut c, &quiet(), 0.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Hissing));
}

#[test]
fn screaming_flees_home_then_turns_wary() {
    let mut c = cat_in(CatState::Screaming, AFTER_SCREAM, 3);
    c.home = V3::new(4.0, 0.0, 0.0);
    let out = tick(&mut c, &quiet(), 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(4.0, 0.0, 0.0)),
            speed: FLEE_SPEED,
            ..AnimalOutput::default()
        }
    );
    // Within the arrival radius (height ignored) it settles.
    c.pos = V3::new(3.7, 1.0, 0.0);
    assert_eq!(tick(&mut c, &quiet(), 0.25), AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
    // A screaming cat does not calm itself into a calm state on the way.
    let mut c = cat_in(CatState::Screaming, 0.0, 3);
    c.home = V3::new(4.0, 0.0, 0.0);
    tick(&mut c, &quiet(), 0.25);
    assert_eq!(c.state, AnimalState::Cat(CatState::Screaming));
}

#[test]
fn a_cornered_cat_stops_fleeing_after_eight_seconds() {
    let mut c = cat_in(CatState::Screaming, AFTER_SCREAM, 3);
    c.home = V3::new(9.0, 0.0, 0.0);
    c.state_timer = 7.5;
    tick(&mut c, &quiet(), 0.49);
    assert_eq!(c.state, AnimalState::Cat(CatState::Screaming));
    let out = tick(&mut c, &quiet(), 0.01);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
}
