// SPDX-License-Identifier: GPL-3.0-or-later
//! Dog rule tests.

use super::*;
use crate::ai::MAX_KNOWN_BODIES;
use crate::animal::tests::{perception, quiet};
use crate::animal::{AnimalId, AnimalOutput, roam_point, tick};
use crate::math::tests::{close, close_v};
use crate::rng::SplitMix64;
use crate::stealth::{MotionState, NoiseEvent, Stance, Surface};

fn dog_in(state: DogState, agitation: f32) -> Animal {
    let mut d = Animal::dog(AnimalId(2), "Rex", V3::ZERO, 7);
    d.state = AnimalState::Dog(state);
    d.agitation = agitation;
    d
}

/// The player at `pos`, walking, in line of sight, with `visibility`.
fn seen(pos: V3, visibility: f32) -> AnimalPerception {
    AnimalPerception {
        player_visibility: visibility,
        ..perception(pos, MotionState::Walking, Stance::Standing)
    }
}

fn with_meat(meat: Vec<V3>) -> AnimalPerception {
    AnimalPerception { meat, ..quiet() }
}

fn next_emote(d: &Animal, kind: fn(u8) -> AnimalEmote) -> AnimalEmote {
    AnimalEmote::pick(kind, &mut d.rng.clone())
}

fn bark_at(pos: V3) -> NoiseEvent {
    NoiseEvent::new(NoiseKind::Animal(AnimalSound::Bark), pos)
}

#[test]
fn constants_keep_their_tuned_values() {
    let values = [
        SMELL_RANGE,
        MEAT_SMELL_RANGE,
        VIEW_DISTANCE,
        SMELL_RISE,
        SIGHT_RISE,
        HEARING_THRESHOLD,
        NOISE_GAIN,
        DECAY,
        SNIFF_AT,
        GROWL_AT,
        BARK_AT,
        CHASE_AT,
        BARK_INTERVAL,
        WALK_SPEED,
        SNIFF_SPEED,
        RUN_SPEED,
        POST_MIN,
        POST_RADIUS,
        PATROL_WAIT,
        STANDOFF,
        LEASH,
        SEEK_MAX,
        MAX_EAT_TIME,
        FRIENDLY_TIME,
    ];
    let expected = [
        8.0, 10.0, 12.0, 0.3, 0.9, 0.1, 0.25, 0.12, 0.2, 0.45, 0.7, 0.95, 2.0, 1.2, 0.8, 4.0, 0.5,
        3.0, 3.0, 1.5, 12.0, 15.0, 12.0, 45.0,
    ];
    for (v, e) in values.iter().zip(expected) {
        close(*v, e);
    }
}

#[test]
fn ladder_table_and_boundaries() {
    assert_eq!(ladder(0.0, true), DogState::Patrolling);
    assert_eq!(ladder(0.199, true), DogState::Patrolling);
    assert_eq!(ladder(0.2, false), DogState::Sniffing);
    assert_eq!(ladder(0.449, false), DogState::Sniffing);
    assert_eq!(ladder(0.45, false), DogState::Suspicious);
    assert_eq!(ladder(0.699, true), DogState::Suspicious);
    assert_eq!(ladder(0.7, false), DogState::Barking);
    assert_eq!(ladder(0.949, true), DogState::Barking);
    assert_eq!(ladder(0.95, true), DogState::Chasing);
    assert_eq!(ladder(1.0, false), DogState::Barking);
    // The ladder is ordered, so climbing is a comparison.
    assert!(DogState::Patrolling < DogState::Sniffing);
    assert!(DogState::Sniffing < DogState::Suspicious);
    assert!(DogState::Suspicious < DogState::Barking);
    assert!(DogState::Barking < DogState::Chasing);
}

#[test]
fn sight_needs_line_of_sight_range_and_front() {
    let ahead = |z: f32, visibility: f32| seen(V3::new(0.0, 1.6, z), visibility);
    // Six metres ahead, half visible: 2 * 0.5 * (1 - 6/12).
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-6.0, 0.5)), 0.5);
    // Close and bright saturates at one.
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-1.0, 1.0)), 1.0);
    // Visibility above one is clamped first: 2 * 1 * 0.25.
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-9.0, 3.0)), 0.5);
    // In the dark the dog sees nothing.
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-2.0, 0.0)), 0.0);
    // Exactly at view distance and beyond.
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-12.0, 1.0)), 0.0);
    close(sight(V3::ZERO, V3::FORWARD, &ahead(-12.5, 1.0)), 0.0);
    // Behind the dog.
    close(sight(V3::ZERO, V3::FORWARD, &ahead(3.0, 1.0)), 0.0);
    // Exactly to the side still counts; facing height is ignored.
    let side = seen(V3::new(3.0, 1.6, 0.0), 0.5);
    close(sight(V3::ZERO, V3::new(0.0, 5.0, -1.0), &side), 0.75);
    // No line of sight.
    let mut hidden = ahead(-1.0, 1.0);
    hidden.line_of_sight = false;
    close(sight(V3::ZERO, V3::FORWARD, &hidden), 0.0);
}

#[test]
fn dogs_hear_everything_but_animals() {
    assert!(hears(NoiseKind::Footstep(Surface::Gravel)));
    assert!(hears(NoiseKind::Door));
    assert!(hears(NoiseKind::Thrown));
    assert!(!hears(NoiseKind::Animal(AnimalSound::Bark)));
    assert!(!hears(NoiseKind::Animal(AnimalSound::Scream)));
}

#[test]
fn leash_limits_the_chase() {
    let home = V3::new(1.0, 0.5, 0.0);
    assert_eq!(
        leashed(home, V3::new(5.0, 1.6, 0.0)),
        V3::new(5.0, 0.5, 0.0)
    );
    assert_eq!(
        leashed(home, V3::new(13.0, 1.6, 0.0)),
        V3::new(13.0, 0.5, 0.0)
    );
    // The leash is measured from the post, not from the world origin.
    close_v(
        leashed(V3::new(8.0, 0.0, 0.0), V3::new(-5.0, 1.6, 0.0)),
        V3::new(-4.0, 0.0, 0.0),
    );
    close_v(
        leashed(home, V3::new(21.0, 1.6, 0.0)),
        V3::new(13.0, 0.5, 0.0),
    );
}

// ---- Senses -------------------------------------------------------------------

#[test]
fn smell_and_sight_add_up_and_remember_the_player() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    let p = seen(V3::new(0.0, 1.6, -6.0), 0.5);
    tick(&mut d, &p, 0.2);
    // (0.25 smell * 0.3 + 0.5 sight * 0.9) * 0.2 s.
    close(d.agitation, 0.105);
    assert_eq!(d.last_known, Some(V3::new(0.0, 0.0, -6.0)));
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
}

#[test]
fn smell_works_in_the_dark_and_walls_halve_it() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    let mut p = seen(V3::new(4.0, 1.6, 0.0), 0.0);
    p.line_of_sight = false;
    tick(&mut d, &p, 1.0);
    // Half strength at four metres, halved by the wall: 0.25 * 0.3.
    close(d.agitation, 0.075);
    assert_eq!(d.last_known, Some(V3::new(4.0, 0.0, 0.0)));
    // Unseen and in the open: full half strength.
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    p.line_of_sight = true;
    tick(&mut d, &p, 1.0);
    close(d.agitation, 0.15);
}

#[test]
fn noises_raise_suspicion_and_point_the_way() {
    let mut d = dog_in(DogState::Patrolling, 0.1);
    d.target = Some(V3::ZERO);
    let mut p = quiet();
    p.noises = vec![
        NoiseEvent {
            pos: V3::new(3.0, 0.0, 3.0),
            loudness: 0.4,
            kind: NoiseKind::Door,
        },
        NoiseEvent {
            pos: V3::new(-3.0, 0.0, 0.0),
            loudness: 0.09,
            kind: NoiseKind::Thrown,
        },
    ];
    tick(&mut d, &p, 1.0);
    // No decay while hearing something: 0.1 + 0.25 * 0.4.
    close(d.agitation, 0.2);
    assert_eq!(d.last_known, Some(V3::new(3.0, 0.0, 3.0)));
    assert_eq!(d.state, AnimalState::Dog(DogState::Sniffing));
}

#[test]
fn smelling_the_player_beats_a_noise_for_the_clue() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    let mut p = seen(V3::new(2.0, 1.6, 0.0), 0.0);
    p.noises = vec![NoiseEvent {
        pos: V3::new(-5.0, 0.0, 0.0),
        loudness: 0.1,
        kind: NoiseKind::Thrown,
    }];
    tick(&mut d, &p, 0.0);
    close(d.agitation, 0.025);
    assert_eq!(d.last_known, Some(V3::new(2.0, 0.0, 0.0)));
}

#[test]
fn suspicion_decays_when_nothing_is_sensed() {
    let mut d = dog_in(DogState::Patrolling, 0.15);
    d.target = Some(V3::ZERO);
    tick(&mut d, &quiet(), 0.5);
    close(d.agitation, 0.09);
    tick(&mut d, &quiet(), 10.0);
    close(d.agitation, 0.0);
    assert_eq!(d.last_known, None);
}

#[test]
fn a_barking_dog_hears_another_bark_and_ignores_it() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    let mut p = quiet();
    p.noises = vec![NoiseEvent::new(
        NoiseKind::Animal(AnimalSound::Bark),
        V3::new(1.0, 0.0, 0.0),
    )];
    tick(&mut d, &p, 1.0);
    close(d.agitation, 0.0);
    assert_eq!(d.last_known, None);
}

// ---- Ladder states ------------------------------------------------------------

#[test]
fn sniffing_walks_to_the_clue() {
    let mut d = dog_in(DogState::Patrolling, 0.3);
    d.last_known = Some(V3::new(2.0, 0.0, 2.0));
    let out = tick(&mut d, &quiet(), 0.0);
    assert_eq!(d.state, AnimalState::Dog(DogState::Sniffing));
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(2.0, 0.0, 2.0)),
            speed: SNIFF_SPEED,
            ..AnimalOutput::default()
        }
    );
}

#[test]
fn climbing_to_suspicious_growls_once() {
    let mut d = dog_in(DogState::Sniffing, 0.5);
    d.pos = V3::new(1.0, 0.0, 0.0);
    d.last_known = Some(V3::new(4.0, 0.0, 0.0));
    let growl = next_emote(&d, AnimalEmote::Growl);
    let out = tick(&mut d, &quiet(), 0.0);
    assert_eq!(d.state, AnimalState::Dog(DogState::Suspicious));
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(V3::new(4.0, 0.0, 0.0)),
            noise: Some(NoiseEvent::new(
                NoiseKind::Animal(AnimalSound::Growl),
                V3::new(1.0, 0.0, 0.0)
            )),
            emote: Some(growl),
            ..AnimalOutput::default()
        }
    );
    // Staying suspicious is silent.
    let out = tick(&mut d, &quiet(), 0.0);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(V3::new(4.0, 0.0, 0.0)),
            ..AnimalOutput::default()
        }
    );
    // Climbing down from barking to suspicious is silent too.
    let mut d = dog_in(DogState::Barking, 0.5);
    let out = tick(&mut d, &quiet(), 0.0);
    assert_eq!(d.state, AnimalState::Dog(DogState::Suspicious));
    assert_eq!(out.noise, None);
    assert_eq!(out.emote, None);
}

#[test]
fn barking_repeats_every_two_seconds() {
    let mut d = dog_in(DogState::Suspicious, 0.8);
    d.last_known = Some(V3::new(0.0, 0.0, -4.0));
    let bark = next_emote(&d, AnimalEmote::Bark);
    let out = tick(&mut d, &quiet(), 0.0);
    assert_eq!(d.state, AnimalState::Dog(DogState::Barking));
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(V3::new(0.0, 0.0, -4.0)),
            noise: Some(bark_at(V3::ZERO)),
            emote: Some(bark),
            ..AnimalOutput::default()
        }
    );
    close(d.wait_timer, BARK_INTERVAL);
    // Pin suspicion with a steady noise so the dog keeps barking.
    let mut p = quiet();
    p.noises = vec![NoiseEvent {
        pos: V3::new(0.0, 0.0, -4.0),
        loudness: 0.1,
        kind: NoiseKind::Door,
    }];
    let out = tick(&mut d, &p, 1.0);
    assert_eq!(out.noise, None);
    close(d.wait_timer, 1.0);
    let out = tick(&mut d, &p, 0.999);
    assert_eq!(out.noise, None);
    let bark = next_emote(&d, AnimalEmote::Bark);
    let out = tick(&mut d, &p, 0.001);
    assert_eq!(out.noise, Some(bark_at(V3::ZERO)));
    assert_eq!(out.emote, Some(bark));
    close(d.wait_timer, BARK_INTERVAL);
}

#[test]
fn chasing_runs_at_the_player_barking_and_stops_short() {
    let mut d = dog_in(DogState::Barking, 0.94);
    d.wait_timer = 1.5;
    let p = seen(V3::new(0.0, 1.6, -5.0), 1.0);
    let out = tick(&mut d, &p, 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::Chasing));
    // Barking and chasing share one bark rhythm: no extra bark on the switch.
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(0.0, 0.0, -5.0)),
            speed: RUN_SPEED,
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    close(d.wait_timer, 1.4);
    close(d.state_timer, 0.0);
    // At the standoff distance it only faces the player.
    d.pos = V3::new(0.0, 0.0, -3.5);
    let out = tick(&mut d, &p, 0.1);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(p.player_pos),
            ..AnimalOutput::default()
        }
    );
    assert_eq!(d.state, AnimalState::Dog(DogState::Chasing));
}

#[test]
fn chasing_is_leashed_to_the_post() {
    let mut d = dog_in(DogState::Chasing, 1.0);
    d.wait_timer = 5.0;
    d.pos = V3::new(-6.0, 0.0, 0.0);
    d.facing = V3::new(-1.0, 0.0, 0.0);
    let p = seen(V3::new(-14.0, 1.6, 0.0), 1.0);
    let out = tick(&mut d, &p, 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::Chasing));
    close_v(out.desired_move.unwrap(), V3::new(-12.0, 0.0, 0.0));
}

#[test]
fn losing_the_player_drops_the_chase_to_barking_silently() {
    let mut d = dog_in(DogState::Chasing, 1.0);
    d.wait_timer = 1.5;
    d.last_known = Some(V3::new(0.0, 0.0, -4.0));
    let out = tick(&mut d, &quiet(), 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::Barking));
    // Climbing down is silent; the bark rhythm carries on.
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(V3::new(0.0, 0.0, -4.0)),
            ..AnimalOutput::default()
        }
    );
    close(d.wait_timer, 1.4);
    close(d.state_timer, 0.0);
}

#[test]
fn climbing_straight_into_the_chase_barks_at_once() {
    let mut d = dog_in(DogState::Suspicious, 0.94);
    d.wait_timer = 1.5;
    let p = seen(V3::new(0.0, 1.6, -5.0), 1.0);
    let bark = next_emote(&d, AnimalEmote::Bark);
    let out = tick(&mut d, &p, 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::Chasing));
    assert_eq!(out.noise, Some(bark_at(V3::ZERO)));
    assert_eq!(out.emote, Some(bark));
    close(d.wait_timer, BARK_INTERVAL);
}

#[test]
fn a_flickering_chase_keeps_the_two_second_bark_rhythm() {
    // The player drops in and out of the dog's senses every tick, so the
    // dog switches between chasing and barking every tick.
    let mut d = dog_in(DogState::Chasing, 1.0);
    d.wait_timer = BARK_INTERVAL;
    let sensed = seen(V3::new(0.0, 1.6, -5.0), 1.0);
    let mut states = Vec::new();
    let mut barks = 0;
    for i in 0..30 {
        let p = if i % 2 == 0 { quiet() } else { sensed.clone() };
        let out = tick(&mut d, &p, 0.1);
        states.push(d.state);
        barks += usize::from(out.noise.is_some());
    }
    assert!(states.contains(&AnimalState::Dog(DogState::Barking)));
    assert!(states.contains(&AnimalState::Dog(DogState::Chasing)));
    // 3 s of flicker at one bark per 2 s.
    assert_eq!(barks, 1);
}

// ---- Patrol -------------------------------------------------------------------

#[test]
fn patrol_walks_to_a_point_near_the_post_waits_and_picks_another() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    let mut r = SplitMix64::new(7);
    let first = roam_point(V3::ZERO, POST_MIN, POST_RADIUS, &mut r);
    let out = tick(&mut d, &quiet(), 0.5);
    assert_eq!(d.target, Some(first));
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(first),
            speed: WALK_SPEED,
            ..AnimalOutput::default()
        }
    );
    // Arrived: wait three seconds.
    d.pos = first;
    assert_eq!(tick(&mut d, &quiet(), 2.0), AnimalOutput::default());
    close(d.wait_timer, 2.0);
    assert_eq!(d.target, Some(first));
    tick(&mut d, &quiet(), 0.999);
    assert_eq!(d.target, Some(first));
    tick(&mut d, &quiet(), 0.001);
    assert_eq!(d.target, None);
    assert_eq!(d.wait_timer, 0.0);
    let second = roam_point(V3::ZERO, POST_MIN, POST_RADIUS, &mut r);
    assert_eq!(tick(&mut d, &quiet(), 0.1).desired_move, Some(second));
    // Within the arrival radius counts as there.
    d.pos = second + V3::new(0.29, 0.0, 0.0);
    assert_eq!(tick(&mut d, &quiet(), 0.1), AnimalOutput::default());
}

// ---- Meat ---------------------------------------------------------------------

#[test]
fn smelling_meat_drops_everything_and_runs_for_it() {
    let mut d = dog_in(DogState::Chasing, 1.0);
    let p = AnimalPerception {
        meat: vec![V3::new(6.0, 0.0, 0.0), V3::new(0.0, 0.0, 3.0)],
        ..seen(V3::new(1.0, 1.6, 0.0), 1.0)
    };
    let out = tick(&mut d, &p, 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    assert_eq!(d.agitation, 0.0);
    assert_eq!(d.target, Some(V3::new(0.0, 0.0, 3.0)));
    assert_eq!(
        out,
        AnimalOutput {
            desired_move: Some(V3::new(0.0, 0.0, 3.0)),
            speed: RUN_SPEED,
            ..AnimalOutput::default()
        }
    );
    // Seeking keeps its clock and ignores the player.
    let out = tick(&mut d, &p, 0.25);
    close(d.state_timer, 0.25);
    assert_eq!(d.agitation, 0.0);
    assert_eq!(out.desired_move, Some(V3::new(0.0, 0.0, 3.0)));
}

#[test]
fn reaching_meat_starts_a_meal() {
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    d.pos = V3::new(0.0, 0.0, 2.4);
    let meat = V3::new(0.0, 0.0, 3.0);
    let chew = next_emote(&d, AnimalEmote::Chew);
    let out = tick(&mut d, &with_meat(vec![meat]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::Eating));
    assert_eq!(d.target, Some(meat));
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(meat),
            emote: Some(chew),
            chewing: Some(meat),
            ..AnimalOutput::default()
        }
    );
    // Eating ignores the player completely.
    let p = AnimalPerception {
        meat: vec![meat],
        ..seen(V3::new(0.0, 1.6, 2.0), 1.0)
    };
    let rng = d.rng.clone();
    let out = tick(&mut d, &p, 0.25);
    assert_eq!(
        out,
        AnimalOutput {
            face: Some(meat),
            chewing: Some(meat),
            ..AnimalOutput::default()
        }
    );
    assert_eq!(d.agitation, 0.0);
    assert_eq!(d.rng, rng);
}

#[test]
fn meat_just_out_of_eating_reach_is_still_walked_to() {
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    let meat = V3::new(0.61, 0.0, 0.0);
    let out = tick(&mut d, &with_meat(vec![meat]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    assert_eq!(out.desired_move, Some(meat));
}

#[test]
fn meat_on_a_loft_overhead_is_out_of_eating_reach() {
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    let loft = V3::new(0.0, 1.0, 0.3);
    let out = tick(&mut d, &with_meat(vec![loft]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    assert_eq!(out.chewing, None);
    assert_eq!(out.desired_move, Some(loft));
    // Just under a metre up (a low step) is still in reach.
    let step = V3::new(0.0, 0.99, 0.3);
    let out = tick(&mut d, &with_meat(vec![step]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::Eating));
    assert_eq!(out.chewing, Some(step));
}

#[test]
fn meat_out_of_reach_is_given_up_with_a_whine() {
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    d.state_timer = 14.75;
    let meat = V3::new(0.0, 0.0, 8.0);
    let p = with_meat(vec![meat]);
    tick(&mut d, &p, 0.249);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    let whine = next_emote(&d, AnimalEmote::Whine);
    let out = tick(&mut d, &p, 0.001);
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.ignored_meat, vec![meat]);
    assert_eq!(
        out,
        AnimalOutput {
            emote: Some(whine),
            ..AnimalOutput::default()
        }
    );
    // Afterwards that piece (or one lying within half a metre) is ignored,
    // but a different piece is not.
    d.target = Some(V3::ZERO);
    tick(&mut d, &with_meat(vec![V3::new(0.0, 0.0, 8.5)]), 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    tick(&mut d, &with_meat(vec![V3::new(0.0, 0.0, 8.51)]), 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
}

#[test]
fn a_nearer_piece_gets_its_own_seek_time() {
    let far = V3::new(0.0, 0.0, 8.0);
    let near = V3::new(0.0, 0.0, 3.0);
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    d.target = Some(far);
    d.state_timer = 14.75;
    // The new piece takes over just as the time for the old one runs out.
    let out = tick(&mut d, &with_meat(vec![far, near]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    assert_eq!(out.desired_move, Some(near));
    assert_eq!(d.target, Some(near));
    assert_eq!(d.ignored_meat, Vec::<V3>::new());
    close(d.state_timer, 0.0);
    // The new piece has the full time, and only that.
    tick(&mut d, &with_meat(vec![far, near]), 14.75);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
    tick(&mut d, &with_meat(vec![far, near]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.ignored_meat, vec![near]);
    // The same piece, nudged a little, keeps its clock.
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    d.target = Some(far);
    d.state_timer = 14.75;
    let nudged = far + V3::new(0.0, 0.0, 0.4);
    tick(&mut d, &with_meat(vec![nudged]), 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.ignored_meat, vec![nudged]);
}

#[test]
fn meat_that_vanishes_while_seeking_ends_the_hunt() {
    let mut d = dog_in(DogState::SeekingMeat, 0.0);
    d.target = Some(V3::new(3.0, 0.0, 0.0));
    let out = tick(&mut d, &quiet(), 0.25);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.target, None);
}

#[test]
fn a_finished_meal_makes_a_friend() {
    let mut d = dog_in(DogState::Eating, 0.0);
    d.target = Some(V3::new(0.2, 0.0, 0.0));
    d.last_known = Some(V3::new(9.0, 0.0, 0.0));
    let out = tick(&mut d, &quiet(), 0.25);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Friendly));
    assert_eq!(d.last_known, None);
    assert_eq!(d.ignored_meat, Vec::<V3>::new());
}

#[test]
fn an_endless_meal_ends_after_twelve_seconds() {
    let mut d = dog_in(DogState::Eating, 0.0);
    let meat = V3::new(0.2, 0.0, 0.0);
    d.target = Some(meat);
    d.state_timer = 11.5;
    let p = with_meat(vec![meat]);
    assert_eq!(tick(&mut d, &p, 0.499).chewing, Some(meat));
    assert_eq!(tick(&mut d, &p, 0.001), AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Friendly));
    assert_eq!(d.ignored_meat, vec![meat]);
    // A meal without a remembered piece uses the dog's own spot.
    let mut d = dog_in(DogState::Eating, 0.0);
    d.pos = V3::new(1.0, 0.0, 1.0);
    d.state_timer = 12.0;
    tick(&mut d, &quiet(), 0.0);
    assert_eq!(d.ignored_meat, vec![V3::new(1.0, 0.0, 1.0)]);
}

#[test]
fn a_meal_continues_while_any_matching_piece_lies_there() {
    let mut d = dog_in(DogState::Eating, 0.0);
    let meat = V3::new(0.2, 0.0, 0.0);
    d.target = Some(meat);
    let near = with_meat(vec![V3::new(5.0, 0.0, 0.0), V3::new(0.7, 0.0, 0.0)]);
    assert_eq!(tick(&mut d, &near, 0.25).chewing, Some(meat));
    let gone = with_meat(vec![V3::new(0.71, 0.0, 0.0)]);
    assert_eq!(tick(&mut d, &gone, 0.25).chewing, None);
    assert_eq!(d.state, AnimalState::Dog(DogState::Friendly));
}

#[test]
fn friendly_dogs_ignore_the_player_then_go_back_to_work() {
    let mut d = dog_in(DogState::Friendly, 0.0);
    d.state_timer = 44.0;
    let p = seen(V3::new(0.0, 1.6, -1.0), 1.0);
    assert_eq!(tick(&mut d, &p, 0.999), AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Friendly));
    assert_eq!(d.agitation, 0.0);
    assert_eq!(tick(&mut d, &p, 0.001), AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.state_timer, 0.0);
    // Meat still tempts a friendly dog.
    let mut d = dog_in(DogState::Friendly, 0.0);
    tick(&mut d, &with_meat(vec![V3::new(3.0, 0.0, 0.0)]), 0.1);
    assert_eq!(d.state, AnimalState::Dog(DogState::SeekingMeat));
}

// ---- Bodies -------------------------------------------------------------------

#[test]
fn a_new_body_sets_off_barking_even_when_friendly() {
    for state in [
        DogState::Friendly,
        DogState::Barking,
        DogState::Chasing,
        DogState::Patrolling,
    ] {
        let mut d = dog_in(state, 0.0);
        d.wait_timer = 1.0;
        let body = V3::new(3.0, 0.0, 3.0);
        let p = AnimalPerception {
            bodies: vec![body],
            ..quiet()
        };
        let bark = next_emote(&d, AnimalEmote::Bark);
        // A real step: the decay of a tick without a clue must not take the
        // bark back.
        let out = tick(&mut d, &p, 1.0 / 64.0);
        assert_eq!(d.state, AnimalState::Dog(DogState::Barking), "{state:?}");
        close(d.agitation, BARK_AT);
        assert_eq!(d.known_bodies, vec![body]);
        assert_eq!(d.last_known, Some(body));
        assert_eq!(
            out,
            AnimalOutput {
                face: Some(body),
                noise: Some(bark_at(V3::ZERO)),
                emote: Some(bark),
                ..AnimalOutput::default()
            }
        );
    }
}

#[test]
fn a_known_body_is_not_news() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    d.known_bodies = vec![V3::new(3.0, 0.0, 3.0)];
    let p = AnimalPerception {
        bodies: vec![V3::new(3.0, 0.0, 4.0)],
        ..quiet()
    };
    assert_eq!(tick(&mut d, &p, 0.0), AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    // The entry follows the body to where it lies now.
    assert_eq!(d.known_bodies, vec![V3::new(3.0, 0.0, 4.0)]);
    // A second body farther away is new; very high suspicion stays.
    let mut d = dog_in(DogState::Barking, 0.9);
    d.known_bodies = vec![V3::new(3.0, 0.0, 3.0)];
    let p = AnimalPerception {
        bodies: vec![V3::new(3.0, 0.0, 3.5), V3::new(3.0, 0.0, 4.01)],
        ..quiet()
    };
    let out = tick(&mut d, &p, 0.0);
    close(d.agitation, 0.9);
    assert_eq!(
        d.known_bodies,
        vec![V3::new(3.0, 0.0, 3.5), V3::new(3.0, 0.0, 4.01)]
    );
    assert_eq!(out.noise, Some(bark_at(V3::ZERO)));
}

#[test]
fn a_carried_body_stays_one_body() {
    // Somebody carries a body past the dog, 0.9 m a tick, further each
    // tick than the match radius from where the dog first saw it.
    let mut d = dog_in(DogState::Patrolling, 0.0);
    let at = |k: f32| V3::new(3.0 + 0.9 * k, 0.0, 3.0);
    tick(
        &mut d,
        &AnimalPerception {
            bodies: vec![at(0.0)],
            ..quiet()
        },
        0.25,
    );
    assert_eq!(d.state, AnimalState::Dog(DogState::Barking));
    for k in 1..=5 {
        let p = AnimalPerception {
            bodies: vec![at(k as f32)],
            ..quiet()
        };
        tick(&mut d, &p, 0.25);
    }
    assert_eq!(d.known_bodies, vec![at(5.0)]);
    assert_eq!(d.last_known, Some(at(0.0)), "no new body");
    close(d.agitation, BARK_AT - 5.0 * 0.25 * DECAY);
    // Carried past a body on the floor, it does not take that one's place.
    let floor = V3::new(3.0, 0.0, 6.0);
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.known_bodies = vec![floor];
    let p = AnimalPerception {
        bodies: vec![floor, V3::new(3.0, 0.0, 6.6)],
        ..quiet()
    };
    tick(&mut d, &p, 0.25);
    assert_eq!(d.known_bodies, vec![floor], "carried right past it");
}

#[test]
fn a_moved_body_does_not_swallow_a_new_one_beside_it() {
    // The known body is carried 0.9 m on while a second body lies 0.5 m
    // past it. The second one was never seen: it is new, and the dog barks.
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.known_bodies = vec![V3::new(3.0, 0.0, 3.0)];
    let carried = V3::new(3.9, 0.0, 3.0);
    let beside = V3::new(4.4, 0.0, 3.0);
    let p = AnimalPerception {
        bodies: vec![carried, beside],
        ..quiet()
    };
    let out = tick(&mut d, &p, 0.25);
    assert_eq!(d.known_bodies, vec![carried, beside]);
    assert_eq!(d.last_known, Some(beside));
    assert_eq!(d.state, AnimalState::Dog(DogState::Barking));
    assert_eq!(out.noise, Some(bark_at(V3::ZERO)));
}

#[test]
fn a_body_put_down_before_the_dog_is_the_same_body() {
    // From the shoulder to the floor: 0.95 m down and 0.8 m on, 1.24 m in a
    // straight line but within a metre across the floor.
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::ZERO);
    d.known_bodies = vec![V3::new(3.0, 1.2, 3.0)];
    let p = AnimalPerception {
        bodies: vec![V3::new(3.8, 0.25, 3.0)],
        ..quiet()
    };
    assert_eq!(tick(&mut d, &p, 0.0), AnimalOutput::default());
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(d.known_bodies, vec![V3::new(3.8, 0.25, 3.0)]);
}

#[test]
fn a_dog_remembers_only_the_newest_bodies() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    let body = |i: usize| V3::new(2.0 * i as f32, 0.0, 30.0);
    for i in 0..MAX_KNOWN_BODIES + 8 {
        let p = AnimalPerception {
            bodies: vec![body(i)],
            ..quiet()
        };
        tick(&mut d, &p, 0.25);
    }
    let newest: Vec<V3> = (8..MAX_KNOWN_BODIES + 8).map(body).collect();
    assert_eq!(d.known_bodies, newest);
    // Two new bodies at once are both remembered.
    let mut d = dog_in(DogState::Patrolling, 0.0);
    let p = AnimalPerception {
        bodies: vec![body(1), body(2)],
        ..quiet()
    };
    tick(&mut d, &p, 0.25);
    assert_eq!(d.known_bodies, vec![body(1), body(2)]);
    assert_eq!(d.last_known, Some(body(1)));
}

#[test]
fn patrol_arrival_radius_is_inclusive() {
    let mut d = dog_in(DogState::Patrolling, 0.0);
    d.target = Some(V3::new(0.3, 0.0, 0.0));
    assert_eq!(tick(&mut d, &quiet(), 0.5), AnimalOutput::default());
    close(d.wait_timer, 0.5);
}
