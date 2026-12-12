// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared helpers, common rules, and owner-wish acceptance tests (WISH-006 to WISH-008).

use super::*;
use crate::ai::{self, AwarenessState, Guard, GuardId, Perception};
use crate::light::{Aabb, AabbOccluders, NoOcclusion};
use crate::math::tests::{close, close_v};
use crate::stealth::perceive;

/// The player at `player` in line of sight, half visible.
pub(super) fn perception(player: V3, motion: MotionState, stance: Stance) -> AnimalPerception {
    AnimalPerception {
        player_pos: player,
        player_visibility: 0.5,
        player_motion: motion,
        player_stance: stance,
        line_of_sight: true,
        ..AnimalPerception::default()
    }
}

/// The player is still, unseen and 50 m away.
pub(super) fn quiet() -> AnimalPerception {
    AnimalPerception {
        line_of_sight: false,
        ..perception(
            V3::new(50.0, 1.6, 0.0),
            MotionState::Still,
            Stance::Standing,
        )
    }
}

/// First seed in `0..10_000` whose generator satisfies `pred`.
pub(super) fn seed_where(pred: impl Fn(&mut SplitMix64) -> bool) -> u64 {
    (0..10_000)
        .find(|s| pred(&mut SplitMix64::new(*s)))
        .expect("a seed in range")
}

fn noise(kind: NoiseKind, loudness: f32) -> NoiseEvent {
    NoiseEvent {
        pos: V3::new(1.0, 0.0, 1.0),
        loudness,
        kind,
    }
}

#[test]
fn constructors_set_kind_home_and_calm_state() {
    let c = Animal::cat(AnimalId(3), "Mittens", V3::new(1.0, 0.0, 2.0), 9);
    assert_eq!(c.id, AnimalId(3));
    assert_eq!(c.name, "Mittens");
    assert_eq!(c.kind(), AnimalKind::Cat);
    assert_eq!(c.state, AnimalState::Cat(CatState::Strolling));
    assert_eq!(c.pos, V3::new(1.0, 0.0, 2.0));
    assert_eq!(c.home, c.pos);
    assert_eq!(c.facing, V3::FORWARD);
    assert_eq!(c.agitation, 0.0);
    assert_eq!(c.target, None);
    assert_eq!(c.state_timer, 0.0);
    assert_eq!(c.wait_timer, 0.0);
    assert_eq!(c.still_timer, 0.0);
    assert_eq!(c.last_known, None);
    assert_eq!(c.ignored_meat, Vec::<V3>::new());
    assert_eq!(c.known_bodies, Vec::<V3>::new());
    assert_eq!(c.rng, SplitMix64::new(9));
    let d = Animal::dog(AnimalId(4), String::from("Brutus"), V3::ZERO, 1);
    assert_eq!(d.kind(), AnimalKind::Dog);
    assert_eq!(d.state, AnimalState::Dog(DogState::Patrolling));
    assert_eq!(AnimalState::Dog(DogState::Eating).kind(), AnimalKind::Dog);
    assert_eq!(AnimalState::Cat(CatState::Wary).kind(), AnimalKind::Cat);
    assert_eq!(CatState::default(), CatState::Strolling);
    assert_eq!(DogState::default(), DogState::Patrolling);
}

#[test]
fn animal_sound_loudness_and_noise_kind() {
    close(AnimalSound::Hiss.loudness(), 0.4);
    close(AnimalSound::Scream.loudness(), 1.8);
    close(AnimalSound::Growl.loudness(), 0.3);
    close(AnimalSound::Bark.loudness(), 1.5);
    let c = Animal::cat(AnimalId(1), "Tom", V3::new(2.0, 0.0, 3.0), 0);
    let e = sound(&c, AnimalSound::Scream);
    assert_eq!(e.kind, NoiseKind::Animal(AnimalSound::Scream));
    assert_eq!(e.pos, V3::new(2.0, 0.0, 3.0));
    close(e.loudness, 1.8);
}

#[test]
fn negative_dt_counts_as_zero() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 0);
    c.state = AnimalState::Cat(CatState::Napping);
    c.wait_timer = 5.0;
    let out = tick(&mut c, &quiet(), -1.0);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(c.state_timer, 0.0);
    assert_eq!(c.wait_timer, 5.0);
    assert_eq!(c.state, AnimalState::Cat(CatState::Napping));
}

#[test]
fn state_timer_counts_up() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 0);
    c.state = AnimalState::Cat(CatState::Napping);
    c.wait_timer = 5.0;
    tick(&mut c, &quiet(), 0.5);
    tick(&mut c, &quiet(), 0.25);
    close(c.state_timer, 0.75);
    close(c.wait_timer, 4.25);
}

#[test]
fn horizontal_helpers_ignore_height() {
    close(
        flat_distance(V3::new(0.0, 5.0, 0.0), V3::new(3.0, 0.0, 4.0)),
        5.0,
    );
    assert_eq!(
        at_height(V3::new(1.0, 1.6, 2.0), 0.25),
        V3::new(1.0, 0.25, 2.0)
    );
}

#[test]
fn enter_resets_timers_and_target() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 0);
    c.state_timer = 3.0;
    c.wait_timer = 2.0;
    c.target = Some(V3::UP);
    c.still_timer = 1.5;
    enter(&mut c, AnimalState::Cat(CatState::Wary));
    assert_eq!(c.state, AnimalState::Cat(CatState::Wary));
    assert_eq!(c.state_timer, 0.0);
    assert_eq!(c.wait_timer, 0.0);
    assert_eq!(c.target, None);
    // Stillness is about the player, not the state.
    assert_eq!(c.still_timer, 1.5);
}

#[test]
fn loudest_filters_by_kind_and_threshold() {
    let mut p = quiet();
    p.noises = vec![
        noise(NoiseKind::Door, 0.3),
        noise(NoiseKind::Shout, 0.5),
        noise(NoiseKind::Animal(AnimalSound::Bark), 0.9),
        noise(NoiseKind::Thrown, 0.05),
    ];
    let heard = loudest(&p, 0.1, dog::hears).unwrap();
    assert_eq!(heard.kind, NoiseKind::Shout);
    close(heard.loudness, 0.5);
    let heard = loudest(&p, 0.1, cat::startles).unwrap();
    assert_eq!(heard.kind, NoiseKind::Shout);
    assert_eq!(loudest(&p, 0.6, dog::hears), None);
    // Exactly at the threshold counts.
    assert_eq!(loudest(&p, 0.5, dog::hears).unwrap().kind, NoiseKind::Shout);
    assert_eq!(loudest(&quiet(), 0.0, dog::hears), None);
}

#[test]
fn roam_point_replays_the_generator() {
    let mut a = SplitMix64::new(4);
    let mut b = SplitMix64::new(4);
    let p = roam_point(V3::new(1.0, 0.5, -1.0), 1.0, 3.0, &mut a);
    let angle = b.range_f32(0.0, TAU);
    let r = b.range_f32(1.0, 3.0);
    close_v(
        p,
        V3::new(1.0 + angle.cos() * r, 0.5, -1.0 + angle.sin() * r),
    );
    let dist = flat_distance(p, V3::new(1.0, 0.5, -1.0));
    assert!((1.0..3.0).contains(&dist), "{dist}");
}

#[test]
fn smell_falls_off_and_walls_halve_it() {
    close(smell_strength(0.0, false, 8.0), 1.0);
    close(smell_strength(4.0, false, 8.0), 0.5);
    close(smell_strength(4.0, true, 8.0), 0.25);
    close(smell_strength(8.0, false, 8.0), 0.0);
    close(smell_strength(20.0, true, 8.0), 0.0);
}

#[test]
fn meat_scent_uses_range_and_walls_above_the_floor() {
    close(
        meat_scent(V3::ZERO, V3::new(5.0, 0.0, 0.0), &NoOcclusion),
        0.5,
    );
    // Meat on another floor (a metre or more up or down) has no scent.
    close(
        meat_scent(V3::ZERO, V3::new(0.0, 0.99, 5.0), &NoOcclusion),
        0.5,
    );
    close(
        meat_scent(V3::ZERO, V3::new(0.0, 1.0, 5.0), &NoOcclusion),
        0.0,
    );
    close(
        meat_scent(V3::ZERO, V3::new(0.0, -3.0, 5.0), &NoOcclusion),
        0.0,
    );
    let wall = AabbOccluders(vec![Aabb::new(
        V3::new(2.0, 0.0, -5.0),
        V3::new(2.2, 3.0, 5.0),
    )]);
    close(meat_scent(V3::ZERO, V3::new(5.0, 0.0, 0.0), &wall), 0.25);
    // A floor slab just below the ground never blocks scent.
    let floor = AabbOccluders(vec![Aabb::new(
        V3::new(-10.0, -0.2, -10.0),
        V3::new(10.0, 0.0, 10.0),
    )]);
    close(meat_scent(V3::ZERO, V3::new(5.0, 0.0, 0.0), &floor), 0.5);
    close(
        meat_scent(V3::ZERO, V3::new(10.0, 0.0, 0.0), &NoOcclusion),
        0.0,
    );
}

#[test]
fn same_floor_and_same_piece_mean_less_than_a_metre_up_or_down() {
    close(FLOOR_GAP, 1.0);
    assert!(same_floor(V3::ZERO, V3::new(9.0, 0.99, 0.0)));
    assert!(same_floor(V3::ZERO, V3::new(0.0, -0.99, 9.0)));
    assert!(!same_floor(V3::ZERO, V3::new(0.0, 1.0, 0.0)));
    assert!(!same_floor(V3::ZERO, V3::new(0.0, -1.0, 0.0)));
    assert!(same_piece(V3::ZERO, V3::new(0.5, 0.99, 0.0)));
    assert!(!same_piece(V3::ZERO, V3::new(0.51, 0.0, 0.0)));
    assert!(!same_piece(V3::ZERO, V3::new(0.0, 1.0, 0.0)));
}

#[test]
fn meat_piece_chews_down_and_never_below_zero() {
    let mut m = MeatPiece::new(V3::new(1.0, 0.0, 0.0));
    assert_eq!(m.pos, V3::new(1.0, 0.0, 0.0));
    close(m.remaining, MEAT_CHEW_TIME);
    close(MEAT_CHEW_TIME, 6.0);
    assert!(!m.chew(2.0));
    close(m.remaining, 4.0);
    assert!(!m.chew(-3.0));
    close(m.remaining, 4.0);
    assert!(m.chew(4.0));
    close(m.remaining, 0.0);
    assert!(m.chew(1.0));
    close(m.remaining, 0.0);
}

#[test]
fn chew_meat_finds_the_piece_and_removes_it_when_gone() {
    let mut pieces = vec![
        MeatPiece::new(V3::new(5.0, 0.0, 0.0)),
        MeatPiece::new(V3::new(1.0, 0.0, 0.0)),
    ];
    assert!(!chew_meat(&mut pieces, V3::new(1.4, 0.7, 0.0), 2.0));
    close(pieces[1].remaining, 4.0);
    close(pieces[0].remaining, 6.0);
    // A dog a floor above or below the piece does not chew it.
    assert!(!chew_meat(&mut pieces, V3::new(1.0, 1.0, 0.0), 2.0));
    assert!(!chew_meat(&mut pieces, V3::new(1.0, -1.0, 0.0), 2.0));
    close(pieces[1].remaining, 4.0);
    // Nothing within reach of this spot.
    assert!(!chew_meat(&mut pieces, V3::new(3.0, 0.0, 0.0), 2.0));
    assert_eq!(pieces.len(), 2);
    assert!(chew_meat(&mut pieces, V3::new(1.0, 0.0, 0.0), 4.0));
    assert_eq!(pieces, vec![MeatPiece::new(V3::new(5.0, 0.0, 0.0))]);
}

#[test]
fn first_encounter_explains_each_kind_once() {
    let mut seen = FirstEncounters::default();
    assert!(!seen.has_met(AnimalKind::Cat));
    assert!(!seen.has_met(AnimalKind::Dog));
    assert_eq!(seen.notice(AnimalKind::Cat), Some(CAT_EXPLANATION));
    assert!(seen.has_met(AnimalKind::Cat));
    assert!(!seen.has_met(AnimalKind::Dog));
    assert_eq!(seen.notice(AnimalKind::Cat), None);
    assert_eq!(seen.notice(AnimalKind::Dog), Some(DOG_EXPLANATION));
    assert_eq!(seen.notice(AnimalKind::Dog), None);
    assert_eq!(
        seen,
        FirstEncounters {
            met_cat: true,
            met_dog: true
        }
    );
    assert_eq!(explanation(AnimalKind::Cat), CAT_EXPLANATION);
    assert_eq!(explanation(AnimalKind::Dog), DOG_EXPLANATION);
}

#[test]
fn explanations_teach_the_mechanic() {
    assert!(CAT_EXPLANATION.contains("Stand still"));
    assert!(CAT_EXPLANATION.contains("run past it"));
    assert!(DOG_EXPLANATION.contains("meat"));
    // The only first-time word on meat names the throw key.
    assert!(DOG_EXPLANATION.contains("throw some with {throw_meat}"));
    assert!(DOG_EXPLANATION.contains("smells you even in the dark"));
    for text in [CAT_EXPLANATION, DOG_EXPLANATION] {
        // One or two sentences.
        let sentences = text.matches(". ").count() + 1;
        assert!((1..=2).contains(&sentences), "{text}");
        assert!(!text.contains("  "), "{text}");
    }
}

#[test]
fn noticed_needs_sight_and_distance() {
    let c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 0);
    assert!(noticed_by_player(&c, V3::new(8.0, 1.6, 0.0), true));
    assert!(!noticed_by_player(&c, V3::new(8.1, 1.6, 0.0), true));
    assert!(!noticed_by_player(&c, V3::new(1.0, 1.6, 0.0), false));
}

#[test]
fn unicode_names_survive_a_save() {
    let name = "Graf Schnurrbart von Köln, 猫, 🐈‍⬛";
    let c = Animal::cat(AnimalId(1), name, V3::ZERO, 0);
    let json = serde_json::to_string(&c).unwrap();
    let back: Animal = serde_json::from_str(&json).unwrap();
    assert_eq!(back.name, name);
    assert_eq!(back, c);
    // 30 code points of text plus the black cat, which is one visible
    // symbol made of three code points (cat, zero-width joiner, black square).
    assert_eq!(back.name.chars().count(), 33);
    assert!(back.name.len() > 33);
    assert!(back.name.ends_with("🐈\u{200d}⬛"));
}

#[test]
fn perception_and_encounters_round_trip() {
    let mut p = perception(
        V3::new(1.0, 2.0, 3.0),
        MotionState::Running,
        Stance::Crouched,
    );
    p.bumped = true;
    p.meat = vec![V3::UP];
    p.bodies = vec![V3::FORWARD];
    p.noises = vec![noise(NoiseKind::Animal(AnimalSound::Growl), 0.2)];
    let back: AnimalPerception = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
    let seen = FirstEncounters {
        met_cat: true,
        met_dog: false,
    };
    let json = serde_json::to_string(&seen).unwrap();
    assert_eq!(json, r#"{"met_cat":true,"met_dog":false}"#);
    assert_eq!(
        serde_json::from_str::<FirstEncounters>(&json).unwrap(),
        seen
    );
    // Older saves without the record, or with only one field, still load.
    assert_eq!(
        serde_json::from_str::<FirstEncounters>("{}").unwrap(),
        FirstEncounters::default()
    );
    assert_eq!(
        serde_json::from_str::<FirstEncounters>(r#"{"met_dog":true}"#).unwrap(),
        FirstEncounters {
            met_cat: false,
            met_dog: true
        }
    );
}

/// Ticks a copy through serde and the original side by side; they must stay equal.
fn assert_save_load_continues(mut a: Animal, p: &AnimalPerception) {
    let json = serde_json::to_string(&a).unwrap();
    let mut b: Animal = serde_json::from_str(&json).unwrap();
    assert_eq!(a, b);
    for _ in 0..8 {
        let oa = tick(&mut a, p, 0.25);
        let ob = tick(&mut b, p, 0.25);
        assert_eq!(oa, ob);
        assert_eq!(a, b);
    }
}

#[test]
fn save_mid_flee_and_mid_meal_then_continue() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 5);
    c.state = AnimalState::Cat(CatState::Screaming);
    c.pos = V3::new(4.0, 0.0, 0.0);
    c.agitation = cat::AFTER_SCREAM;
    c.state_timer = 1.0;
    assert_save_load_continues(c, &quiet());

    let mut d = Animal::dog(AnimalId(2), "Rex", V3::ZERO, 6);
    let meat = V3::new(0.2, 0.0, 0.0);
    let mut p = quiet();
    p.meat = vec![meat];
    tick(&mut d, &p, 0.25);
    assert_eq!(d.state, AnimalState::Dog(DogState::Eating));
    assert_save_load_continues(d, &p);
}

// ---- Owner-wish acceptance tests ------------------------------------------

/// Runs a cat until it screams (at most 40 ticks of 0.25 s) while the player
/// runs one metre away. Returns every emote, every noise and the ticks used.
fn pester_until_scream(c: &mut Animal) -> (Vec<AnimalEmote>, Vec<NoiseEvent>, u32) {
    let p = perception(
        V3::new(1.0, 1.6, 0.0),
        MotionState::Running,
        Stance::Standing,
    );
    let mut emotes = Vec::new();
    let mut noises = Vec::new();
    let mut ticks = 0;
    while ticks < 40 && c.state != AnimalState::Cat(CatState::Screaming) {
        let out = tick(c, &p, 0.25);
        emotes.extend(out.emote);
        noises.extend(out.noise);
        ticks += 1;
    }
    (emotes, noises, ticks)
}

#[test]
fn wish006_running_near_a_cat_ends_in_a_scream() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 21);
    c.target = Some(V3::new(0.0, 0.0, 3.0));
    let (emotes, noises, ticks) = pester_until_scream(&mut c);
    assert_eq!(c.state, AnimalState::Cat(CatState::Screaming));
    let kinds: Vec<_> = emotes.iter().map(std::mem::discriminant).collect();
    assert_eq!(
        kinds,
        vec![
            std::mem::discriminant(&AnimalEmote::Meow(0)),
            std::mem::discriminant(&AnimalEmote::Hiss(0)),
            std::mem::discriminant(&AnimalEmote::Scream(0)),
        ]
    );
    let sounds: Vec<_> = noises.iter().map(|n| n.kind).collect();
    assert_eq!(
        sounds,
        vec![
            NoiseKind::Animal(AnimalSound::Hiss),
            NoiseKind::Animal(AnimalSound::Scream)
        ]
    );
    // 0.6 annoyance per second reaches 1.0 after 1.75 s (7 ticks).
    assert_eq!(ticks, 7);
}

#[test]
fn wish006_a_scream_makes_a_nearby_guard_investigate_but_not_alarm() {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 21);
    c.target = Some(V3::new(0.0, 0.0, 3.0));
    let (_, noises, _) = pester_until_scream(&mut c);
    let scream = noises[1];
    let mut guard = Guard::new(GuardId(1), V3::new(6.0, 1.7, 0.0), Vec::new(), 3);
    let heard = perceive(
        &scream,
        guard.pos,
        guard.params.hearing_threshold,
        &NoOcclusion,
    )
    .unwrap();
    // 1.8 * 16 / (16 + 36 + 1.7²)
    close(heard.loudness, 1.8 * 16.0 / (16.0 + 36.0 + 2.89));
    let out = ai::tick(
        &mut guard,
        &Perception {
            noises: vec![heard],
            ..Perception::default()
        },
        0.1,
    );
    assert_eq!(guard.state, AwarenessState::Investigating);
    close(guard.suspicion, ai::NOISE_SUSPICION_CAP);
    assert_eq!(out.desired_move, guard.last_known);
    assert!(guard.last_known.unwrap().distance(V3::ZERO) <= ai::NOISE_POSITION_ERROR);
    assert!(!out.shout_alert);
}

#[test]
fn wish006_a_hiss_is_too_quiet_for_a_distant_guard() {
    let hiss = NoiseEvent::new(NoiseKind::Animal(AnimalSound::Hiss), V3::ZERO);
    let threshold = ai::GuardParams::default().hearing_threshold;
    assert_eq!(
        perceive(&hiss, V3::new(10.0, 0.0, 0.0), threshold, &NoOcclusion),
        None
    );
    assert!(perceive(&hiss, V3::new(3.0, 0.0, 0.0), threshold, &NoOcclusion).is_some());
}

/// Seconds until a hissing cat at annoyance 0.72 is strolling again while the
/// player stands still at `player`.
fn seconds_to_calm(player: V3) -> f32 {
    let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 2);
    c.state = AnimalState::Cat(CatState::Hissing);
    c.agitation = 0.72;
    c.wait_timer = 100.0;
    let p = perception(player, MotionState::Still, Stance::Standing);
    let mut t = 0.0;
    while c.state != AnimalState::Cat(CatState::Strolling) {
        tick(&mut c, &p, 0.25);
        t += 0.25;
        assert!(t < 60.0);
    }
    t
}

#[test]
fn wish006_waiting_nearby_calms_a_cat_four_times_faster() {
    // Strolling again below 0.15. Losing 0.57 at 0.2/s takes 2.85 s, at
    // 0.05/s it takes 11.4 s; ticks are 0.25 s long.
    close(seconds_to_calm(V3::new(2.0, 1.6, 0.0)), 3.0);
    close(seconds_to_calm(V3::new(10.0, 1.6, 0.0)), 11.5);
}

#[test]
fn wish006_leg_rub_happens_only_when_calm() {
    let seed = seed_where(|r| r.next_f32() < cat::RUB_CHANCE);
    let p = perception(V3::new(1.0, 1.6, 0.0), MotionState::Still, Stance::Standing);
    let run = |agitation: f32| {
        let mut c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, seed);
        c.state = AnimalState::Cat(CatState::Napping);
        c.wait_timer = 100.0;
        c.agitation = agitation;
        for _ in 0..12 {
            tick(&mut c, &p, 0.25);
        }
        c.state
    };
    assert_eq!(run(0.0), AnimalState::Cat(CatState::Approaching));
    // Slightly annoyed: it soothes towards calm but the stillness clock
    // only starts once it is calm, so three seconds are not enough.
    assert_eq!(run(0.25), AnimalState::Cat(CatState::Napping));
}

#[test]
fn wish007_a_bark_makes_a_nearby_guard_investigate() {
    let mut d = Animal::dog(AnimalId(2), "Rex", V3::ZERO, 4);
    d.agitation = dog::BARK_AT;
    d.last_known = Some(V3::new(0.0, 0.0, -3.0));
    let out = tick(&mut d, &quiet(), 0.0);
    let bark = out.noise.unwrap();
    assert_eq!(bark.kind, NoiseKind::Animal(AnimalSound::Bark));
    let mut guard = Guard::new(GuardId(1), V3::new(8.0, 0.0, 0.0), Vec::new(), 3);
    let heard = perceive(
        &bark,
        guard.pos,
        guard.params.hearing_threshold,
        &NoOcclusion,
    )
    .unwrap();
    close(heard.loudness, 0.3);
    ai::tick(
        &mut guard,
        &Perception {
            noises: vec![heard],
            ..Perception::default()
        },
        0.1,
    );
    close(guard.suspicion, 0.875);
    assert_eq!(guard.state, AwarenessState::Investigating);
}

#[test]
fn wish007_meat_turns_a_chasing_dog_into_a_friend() {
    let mut d = Animal::dog(AnimalId(2), "Rex", V3::ZERO, 4);
    d.state = AnimalState::Dog(DogState::Chasing);
    d.agitation = 1.0;
    let mut pieces = vec![MeatPiece::new(V3::new(2.0, 0.0, 0.0))];
    let mut p = perception(
        V3::new(3.0, 1.6, 0.0),
        MotionState::Walking,
        Stance::Standing,
    );
    let mut ate = false;
    for _ in 0..200 {
        p.meat = pieces
            .iter()
            .map(|m| m.pos)
            .filter(|m| meat_scent(d.pos, *m, &NoOcclusion) > 0.0)
            .collect();
        let out = tick(&mut d, &p, 0.25);
        if let Some(target) = out.desired_move {
            // The game moves the dog.
            let step = (target - d.pos).horizontal();
            let len = step.len().min(out.speed * 0.25);
            d.pos = d.pos + step.normalize().scale(len);
        }
        if let Some(at) = out.chewing {
            ate |= chew_meat(&mut pieces, at, 0.25);
        }
        if d.state == AnimalState::Dog(DogState::Friendly) {
            break;
        }
    }
    assert!(ate);
    assert_eq!(pieces, Vec::<MeatPiece>::new());
    assert_eq!(d.state, AnimalState::Dog(DogState::Friendly));
    assert_eq!(d.agitation, 0.0);
    // While friendly, the player standing right there changes nothing.
    let out = tick(&mut d, &p, 1.0);
    assert_eq!(out, AnimalOutput::default());
    assert_eq!(d.agitation, 0.0);
}

#[test]
fn wish008_explanations_are_saved_with_the_game() {
    let mut seen = FirstEncounters::default();
    let c = Animal::cat(AnimalId(1), "Tom", V3::ZERO, 0);
    assert!(noticed_by_player(&c, V3::new(3.0, 1.6, 0.0), true));
    assert_eq!(seen.notice(c.kind()), Some(CAT_EXPLANATION));
    let mut loaded: FirstEncounters =
        serde_json::from_str(&serde_json::to_string(&seen).unwrap()).unwrap();
    assert_eq!(loaded.notice(AnimalKind::Cat), None);
    assert_eq!(loaded.notice(AnimalKind::Dog), Some(DOG_EXPLANATION));
}
