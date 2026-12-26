// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::collision::{Aabb, CollisionWorld};
use crate::guards::GuardBrain;
use crate::player::GameCommand;
use crate::savegame::SaveDir;
use crate::testing::{command, game_app, place, run, temp_save_dir};
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::AwarenessState;
use rr_core::animal::{AnimalId, AnimalSound, CAT_EXPLANATION, DOG_EXPLANATION};
use rr_core::light::{AabbOccluders, NoOcclusion};
use rr_core::stealth::NoiseKind;
use std::time::Duration;

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-4, "{a} vs {b}");
}

fn close3(a: Vec3, b: Vec3) {
    assert!(a.distance(b) < 1e-4, "{a} vs {b}");
}

fn sense_at(feet: Vec3) -> PlayerSense {
    PlayerSense {
        feet,
        eye: feet + Vec3::Y * 1.6,
        chest: feet + Vec3::Y * 1.2,
        visibility: 0.5,
        motion: MotionState::Walking,
        stance: Stance::Standing,
    }
}

/// A wall box between `min` and `max`, for line-of-sight tests.
fn wall(min: Vec3, max: Vec3) -> AabbOccluders {
    AabbOccluders(vec![rr_core::light::Aabb::new(v3(min), v3(max))])
}

fn cat_at(x: f32, z: f32) -> Animal {
    Animal::cat(AnimalId(1), "Tibbles", V3::new(x, 0.0, z), 7)
}

fn dog_at(x: f32, z: f32) -> Animal {
    Animal::dog(AnimalId(2), "Rex", V3::new(x, 0.0, z), 9)
}

// ---------------------------------------------------------------- pure

#[test]
fn each_state_has_its_posture() {
    use AnimalState::{Cat, Dog};
    let cases = [
        (Cat(CatState::Strolling), Posture::Stand),
        (Cat(CatState::Napping), Posture::Lie),
        (Cat(CatState::Grooming), Posture::HeadDown),
        (Cat(CatState::Wary), Posture::Alert),
        (Cat(CatState::Hissing), Posture::Arched),
        (Cat(CatState::Screaming), Posture::Arched),
        (Cat(CatState::Approaching), Posture::Stand),
        (Cat(CatState::RubbingLegs), Posture::Stand),
        (Dog(DogState::Patrolling), Posture::Stand),
        (Dog(DogState::Sniffing), Posture::HeadDown),
        (Dog(DogState::Suspicious), Posture::Arched),
        (Dog(DogState::Barking), Posture::Alert),
        (Dog(DogState::Chasing), Posture::Alert),
        (Dog(DogState::SeekingMeat), Posture::Stand),
        (Dog(DogState::Eating), Posture::HeadDown),
        (Dog(DogState::Friendly), Posture::Stand),
    ];
    for (state, want) in cases {
        assert_eq!(posture(state), want, "{state:?}");
    }
}

#[test]
fn each_emote_has_its_own_sound() {
    let cases = [
        (AnimalEmote::Meow(1), SoundId::CatMeow),
        (AnimalEmote::Hiss(1), SoundId::CatHiss),
        (AnimalEmote::Scream(1), SoundId::CatScream),
        (AnimalEmote::Purr(1), SoundId::CatPurr),
        (AnimalEmote::RubLegs(1), SoundId::CatPurr),
        (AnimalEmote::Growl(1), SoundId::DogGrowl),
        (AnimalEmote::Bark(1), SoundId::DogBark),
        (AnimalEmote::Chew(1), SoundId::DogChew),
        (AnimalEmote::Whine(1), SoundId::DogWhine),
    ];
    for (emote, sound) in cases {
        assert_eq!(emote_sound(emote), sound, "{emote:?}");
    }
}

#[test]
fn an_emote_line_is_a_caption_under_the_animals_name() {
    let line = emote_line("Grimalkin 🐈", AnimalEmote::Hiss(1));
    let text = AnimalEmote::Hiss(1).line();
    assert_eq!(
        line,
        SubtitleLine::new("Grimalkin 🐈", text, reading_time(text), VoiceId::Caption)
    );
}

#[test]
fn level_animals_get_ids_and_seeds_from_the_level_not_the_list() {
    let cat = AnimalDef {
        id: AnimalId(1),
        kind: AnimalKind::Cat,
        name: "Duchess",
        pos: V3::new(1.0, 0.0, 2.0),
    };
    let dog = AnimalDef {
        id: AnimalId(3),
        kind: AnimalKind::Dog,
        name: "Brutus",
        pos: V3::new(-3.0, 0.0, 4.0),
    };
    // The first animal keeps the seed it always had.
    assert_eq!(ANIMAL_SEED + 1, 0xA41_0000);
    assert_eq!(
        from_def(&cat),
        Animal::cat(AnimalId(1), "Duchess", cat.pos, ANIMAL_SEED + 1)
    );
    assert_eq!(
        from_def(&dog),
        Animal::dog(AnimalId(3), "Brutus", dog.pos, ANIMAL_SEED + 3)
    );
}

#[test]
fn eyes_and_contact_follow_the_body_size() {
    close3(eye_of(AnimalKind::Cat, Vec3::X), Vec3::new(1.0, 0.28, 0.0));
    close3(eye_of(AnimalKind::Dog, Vec3::Z), Vec3::new(0.0, 0.65, 1.0));
    close(contact_distance(AnimalKind::Cat), 0.44);
    close(contact_distance(AnimalKind::Dog), 0.6);
}

#[test]
fn an_animal_sees_the_eye_or_the_chest() {
    let player = sense_at(Vec3::new(0.0, 0.0, -5.0));
    let from = Vec3::new(0.0, 1.2, 0.0);
    assert!(sees(from, &player, &NoOcclusion));
    // A wall up to 1.4 m by the player hides the chest but not the eye.
    let low = wall(Vec3::new(-2.0, 0.0, -4.6), Vec3::new(2.0, 1.4, -4.4));
    assert!(sees(from, &player, &low));
    // A full wall hides both.
    let full = wall(Vec3::new(-2.0, 0.0, -3.0), Vec3::new(2.0, 3.0, -2.5));
    assert!(!sees(from, &player, &full));
}

#[test]
fn the_player_touches_an_animal_within_reach_on_the_same_floor() {
    let feet = Vec3::new(2.0, 0.0, 2.0);
    let reach = contact_distance(AnimalKind::Cat);
    assert!(touches(
        AnimalKind::Cat,
        feet,
        feet + Vec3::X * (reach - 0.01)
    ));
    assert!(!touches(
        AnimalKind::Cat,
        feet,
        feet + Vec3::X * (reach + 0.01)
    ));
    assert!(touches(AnimalKind::Cat, feet, feet + Vec3::Y * 0.99));
    assert!(
        !touches(AnimalKind::Cat, feet, feet + Vec3::Y * 1.0),
        "a floor up"
    );
    assert!(
        !touches(AnimalKind::Cat, feet, feet - Vec3::Y * 1.0),
        "a floor down"
    );
}

#[test]
fn a_bump_is_the_moving_start_of_a_touch() {
    assert!(bumped(false, true, MotionState::Walking));
    assert!(bumped(false, true, MotionState::Running));
    assert!(!bumped(false, true, MotionState::Still), "standing still");
    assert!(
        !bumped(true, true, MotionState::Walking),
        "already touching"
    );
    assert!(!bumped(false, false, MotionState::Walking), "not touching");
    assert!(!bumped(true, false, MotionState::Walking), "moving apart");
}

#[test]
fn perception_hears_noises_at_the_animals_eye() {
    let cat = cat_at(0.0, 0.0);
    let player = sense_at(Vec3::new(1.0, 0.0, 2.0));
    let shout = NoiseEvent::new(NoiseKind::Shout, V3::new(4.0, 1.0, 0.0));
    let p = perceive(&cat, &player, true, true, &[shout], &[], &[], &NoOcclusion);
    assert_eq!(p.player_pos, v3(player.feet));
    close(p.player_visibility, 0.5);
    assert_eq!(p.player_motion, MotionState::Walking);
    assert_eq!(p.player_stance, Stance::Standing);
    assert!(p.line_of_sight);
    assert!(p.bumped);
    let eye = v3(eye_of(AnimalKind::Cat, Vec3::ZERO));
    assert_eq!(p.noises.len(), 1);
    close(
        p.noises[0].loudness,
        perceived_loudness_dyn(&shout, eye, &NoOcclusion),
    );
    assert!(p.noises[0].loudness < shout.loudness);
    assert_eq!(p.noises[0].kind, NoiseKind::Shout);
    assert_eq!(p.noises[0].pos, shout.pos);
}

#[test]
fn only_dogs_smell_meat_and_find_bodies() {
    let player = sense_at(Vec3::new(30.0, 0.0, 0.0));
    let near_meat = V3::new(3.0, 0.0, 0.0);
    let far_meat = V3::new(0.0, 0.0, 11.0);
    let meat = [near_meat, far_meat];
    // Bodies: smelled at 7 m, seen at 10 m, too far at 13 m.
    let smelled = V3::new(-7.0, 0.0, 0.0);
    let seen = V3::new(0.0, 0.0, -10.0);
    let far = V3::new(13.0, 0.0, 0.0);
    let bodies = [smelled, seen, far];
    let cat = perceive(
        &cat_at(0.0, 0.0),
        &player,
        false,
        false,
        &[],
        &meat,
        &bodies,
        &NoOcclusion,
    );
    assert_eq!(cat.meat, Vec::<V3>::new());
    assert_eq!(cat.bodies, Vec::<V3>::new());
    let dog = perceive(
        &dog_at(0.0, 0.0),
        &player,
        false,
        false,
        &[],
        &meat,
        &bodies,
        &NoOcclusion,
    );
    assert_eq!(dog.meat, vec![near_meat]);
    assert_eq!(dog.bodies, vec![smelled, seen]);
    // A wall hides the 10 m body from sight, but not the 7 m one from the nose.
    let blind = wall(Vec3::new(-1.0, 0.0, -6.0), Vec3::new(1.0, 3.0, -5.0));
    let dog = perceive(
        &dog_at(0.0, 0.0),
        &player,
        false,
        false,
        &[],
        &[],
        &bodies,
        &blind,
    );
    assert_eq!(dog.bodies, vec![smelled]);
}

#[test]
fn a_dog_does_not_smell_meat_on_another_floor() {
    let player = sense_at(Vec3::new(30.0, 0.0, 0.0));
    let ground = V3::new(3.0, 0.0, 0.0);
    let step_up = V3::new(-3.0, 0.99, 0.0);
    let loft = V3::new(0.0, 1.0, 3.0);
    let dog = perceive(
        &dog_at(0.0, 0.0),
        &player,
        false,
        false,
        &[],
        &[ground, step_up, loft],
        &[],
        &NoOcclusion,
    );
    assert_eq!(dog.meat, vec![ground, step_up]);
}

#[test]
fn an_intent_walks_and_looks_on_the_ground() {
    let out = AnimalOutput {
        desired_move: Some(V3::new(1.0, 5.0, 2.0)),
        speed: 1.5,
        face: Some(V3::new(-1.0, 7.0, 3.0)),
        ..AnimalOutput::default()
    };
    assert_eq!(
        intent_from(&out, 0.5),
        AnimalIntent {
            goal: Some(Vec3::new(1.0, 0.5, 2.0)),
            speed: 1.5,
            face: Some(Vec3::new(-1.0, 0.5, 3.0)),
        }
    );
    assert_eq!(
        intent_from(&AnimalOutput::default(), 0.5),
        AnimalIntent::default()
    );
}

/// A flat floor (top at y = 0) from x -10 to 10 and z -10 to 10, a step
/// (top at y = 0.5) from z -1.5 to -0.5, and a wall from z -7 to -6.
fn throw_world() -> (StaticWorld, AabbOccluders) {
    let floor = Aabb::from_center(Vec3::new(0.0, -0.5, 0.0), Vec3::new(10.0, 0.5, 10.0));
    let step = Aabb::from_center(Vec3::new(0.0, 0.25, -1.0), Vec3::new(10.0, 0.25, 0.5));
    let wall_box = Aabb::from_center(Vec3::new(0.0, 1.5, -6.5), Vec3::new(10.0, 1.5, 0.5));
    let world = StaticWorld {
        collision: CollisionWorld::new(vec![floor, step, wall_box]),
        ladders: Vec::new(),
        zones: Vec::new(),
        stuff: Vec::new(),
        coverings: Vec::new(),
    };
    let occ = wall(Vec3::new(-10.0, 0.0, -7.0), Vec3::new(10.0, 3.0, -6.0));
    (world, occ)
}

#[test]
fn meat_lands_three_metres_ahead_on_the_floor_below() {
    let (world, occ) = throw_world();
    // Facing -z from the origin: over the step, onto the floor.
    let to = landing_point(Vec3::ZERO, 0.0, &occ, &world);
    close3(to, Vec3::new(0.0, 0.0, -3.0));
    // From z = 2 the piece lands on top of the step.
    let on_step = landing_point(Vec3::new(0.0, 0.0, 2.0), 0.0, &occ, &world);
    close3(on_step, Vec3::new(0.0, 0.5, -1.0));
}

#[test]
fn meat_thrown_at_a_wall_drops_short_of_it() {
    let (world, occ) = throw_world();
    // From z = -4.5 the wall face at z = -6 is 1.5 m ahead; the piece keeps
    // its clearance and lands 1.3 m ahead.
    let to = landing_point(Vec3::new(0.0, 0.0, -4.5), 0.0, &occ, &world);
    close3(to, Vec3::new(0.0, 0.0, -5.8));
    // Right at the wall: dropped at the feet.
    let flat = landing_point(Vec3::new(0.0, 0.0, -5.9), 0.0, &occ, &world);
    close3(flat, Vec3::new(0.0, 0.0, -5.9));
}

#[test]
fn meat_over_a_drop_falls_to_the_feet_height_without_a_floor() {
    let empty = StaticWorld {
        collision: CollisionWorld::new(Vec::new()),
        ladders: Vec::new(),
        zones: Vec::new(),
        stuff: Vec::new(),
        coverings: Vec::new(),
    };
    let to = landing_point(
        Vec3::new(1.0, 2.0, 0.0),
        std::f32::consts::FRAC_PI_2,
        &NoOcclusion,
        &empty,
    );
    close3(
        to,
        Vec3::new(1.0, 2.0, 0.0) + forward_from_yaw(std::f32::consts::FRAC_PI_2) * 3.0,
    );
}

#[test]
fn a_throw_arcs_from_the_hand_to_the_floor() {
    let from = Vec3::new(0.0, 1.3, 0.0);
    let to = Vec3::new(0.0, 0.0, -3.0);
    close3(arc(from, to, 0.0), from);
    close3(arc(from, to, THROW_TIME), to);
    close3(arc(from, to, THROW_TIME * 2.0), to);
    close3(arc(from, to, -1.0), from);
    close3(
        arc(from, to, THROW_TIME / 2.0),
        from.lerp(to, 0.5) + Vec3::Y * THROW_ARC,
    );
}

// ---------------------------------------------------------- small apps

fn bare_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
    app
}

fn walker(app: &mut App, brain: Animal, intent: AnimalIntent) -> Entity {
    let feet = vec3(brain.pos);
    app.world_mut()
        .spawn((
            AnimalBrain(brain),
            intent,
            AnimalWalk::default(),
            Transform::from_translation(feet),
        ))
        .id()
}

fn brain_of(app: &App, e: Entity) -> Animal {
    app.world().get::<AnimalBrain>(e).unwrap().0.clone()
}

fn walk_of(app: &App, e: Entity) -> AnimalWalk {
    app.world().get::<AnimalWalk>(e).unwrap().clone()
}

fn open_nav() -> Nav {
    Nav::new(crate::nav::NavGrid::build(
        Vec2::new(-10.0, -10.0),
        Vec2::new(10.0, 10.0),
        0.5,
        &[],
        0.0,
        0.3,
        1.8,
    ))
}

#[test]
fn without_a_way_there_an_animal_forgets_its_goal() {
    let mut app = bare_app();
    app.add_systems(Update, animal_move);
    let mut far = cat_at(0.0, 0.0);
    far.target = Some(V3::new(5.0, 0.0, 0.0));
    let goal = Some(Vec3::new(5.0, 0.0, 0.0));
    let lost = walker(
        &mut app,
        far,
        AnimalIntent {
            goal,
            speed: 1.0,
            face: None,
        },
    );
    // Already there: nothing to forget.
    let mut near = cat_at(3.0, 3.0);
    near.target = Some(V3::new(3.1, 0.0, 3.0));
    let goal = Some(Vec3::new(3.1, 0.0, 3.0));
    let there = walker(
        &mut app,
        near,
        AnimalIntent {
            goal,
            speed: 1.0,
            face: None,
        },
    );
    run(&mut app, 3);
    assert_eq!(brain_of(&app, lost).target, None);
    close3(vec3(brain_of(&app, lost).pos), Vec3::ZERO);
    assert_eq!(walk_of(&app, lost).stride, 0.0);
    assert_eq!(brain_of(&app, there).target, Some(V3::new(3.1, 0.0, 3.0)));
}

#[test]
fn an_animal_walks_its_path_and_turns_to_where_it_goes() {
    let mut app = bare_app();
    app.insert_resource(open_nav())
        .add_systems(Update, animal_move);
    let goal = Some(Vec3::new(4.0, 0.0, 0.0));
    let mut cat = cat_at(0.0, 0.0);
    cat.target = Some(V3::new(4.0, 0.0, 0.0));
    let e = walker(
        &mut app,
        cat,
        AnimalIntent {
            goal,
            speed: 1.2,
            face: None,
        },
    );
    run(&mut app, 31);
    let a = brain_of(&app, e);
    let w = walk_of(&app, e);
    // About half a metre in half a second (the first update has no time).
    assert!(a.pos.x > 0.4 && a.pos.x < 0.7, "{:?}", a.pos);
    close(a.pos.z, 0.0);
    assert_eq!(a.target, Some(V3::new(4.0, 0.0, 0.0)));
    assert!(w.planned_for == goal && !w.path.is_empty());
    // Stride grows towards 0.8 (1.2 / 1.5), the walk phase runs, it faces +x.
    close(w.stride, 0.8);
    assert!(w.phase > 0.0);
    assert!(a.facing.x > 0.99, "{:?}", a.facing);
    let t = app.world().get::<Transform>(e).unwrap();
    close3(t.translation, vec3(a.pos));
    // A goal far from the planned one is planned again at once.
    let new_goal = Vec3::new(0.0, 0.0, 4.0);
    app.world_mut().get_mut::<AnimalIntent>(e).unwrap().goal = Some(new_goal);
    run(&mut app, 1);
    assert_eq!(walk_of(&app, e).planned_for, Some(new_goal));
    // No goal: the path is dropped and the stride dies down.
    app.world_mut().get_mut::<AnimalIntent>(e).unwrap().goal = None;
    run(&mut app, 30);
    let w = walk_of(&app, e);
    assert!(w.path.is_empty() && w.planned_for.is_none());
    close(w.stride, 0.0);
}

#[test]
fn an_animal_looks_where_it_is_told_while_standing() {
    let mut app = bare_app();
    app.add_systems(Update, animal_move);
    let face = Some(Vec3::new(0.0, 0.0, 5.0));
    let e = walker(
        &mut app,
        cat_at(0.0, 0.0),
        AnimalIntent {
            goal: None,
            speed: 0.0,
            face,
        },
    );
    // A face point right under the feet is ignored.
    let under = Some(Vec3::new(3.0, 0.0, 3.01));
    let still = walker(
        &mut app,
        cat_at(3.0, 3.0),
        AnimalIntent {
            goal: None,
            speed: 0.0,
            face: under,
        },
    );
    run(&mut app, 60);
    assert!(
        brain_of(&app, e).facing.z > 0.99,
        "{:?}",
        brain_of(&app, e).facing
    );
    assert_eq!(brain_of(&app, still).facing, V3::FORWARD);
}

#[test]
fn nothing_moves_in_a_paused_tick() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(Update, animal_move);
    let face = Some(Vec3::new(0.0, 0.0, 5.0));
    let e = walker(
        &mut app,
        cat_at(0.0, 0.0),
        AnimalIntent {
            goal: None,
            speed: 0.0,
            face,
        },
    );
    run(&mut app, 5);
    assert_eq!(walk_of(&app, e), AnimalWalk::default());
    assert_eq!(brain_of(&app, e).facing, V3::FORWARD);
}

#[test]
fn the_ears_hold_only_this_ticks_noises() {
    let mut app = bare_app();
    app.init_resource::<AnimalEars>()
        .add_message::<Noise>()
        .add_systems(Update, listen);
    let n = NoiseEvent::new(NoiseKind::Shout, V3::new(1.0, 2.0, 3.0));
    app.world_mut().write_message(Noise(n));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<AnimalEars>().0, vec![n]);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<AnimalEars>().0, Vec::new());
}

#[test]
fn chewing_eats_the_piece_under_the_nose_only() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let here = world
        .spawn(Meat(MeatPiece::new(V3::new(1.0, 0.0, 1.0))))
        .id();
    let there = world
        .spawn(Meat(MeatPiece::new(V3::new(5.0, 0.0, 5.0))))
        .id();
    let bite = |world: &mut World, at: V3, dt: f32| {
        world
            .run_system_once(move |mut c: Commands, mut q: Query<(Entity, &mut Meat)>| {
                chew(&mut c, &mut q, at, dt);
            })
            .unwrap();
    };
    bite(&mut world, V3::new(1.3, 0.0, 1.0), 2.0);
    close(
        world.get::<Meat>(here).unwrap().0.remaining,
        animal::MEAT_CHEW_TIME - 2.0,
    );
    close(
        world.get::<Meat>(there).unwrap().0.remaining,
        animal::MEAT_CHEW_TIME,
    );
    // Nothing within reach: nothing happens.
    bite(&mut world, V3::new(3.0, 0.0, 3.0), 2.0);
    close(
        world.get::<Meat>(here).unwrap().0.remaining,
        animal::MEAT_CHEW_TIME - 2.0,
    );
    bite(&mut world, V3::new(1.0, 0.0, 1.0), animal::MEAT_CHEW_TIME);
    assert!(world.get_entity(here).is_err(), "eaten up");
    assert!(world.get_entity(there).is_ok());
}

#[test]
fn chewing_never_eats_through_the_floor() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let loft = world
        .spawn(Meat(MeatPiece::new(V3::new(1.0, 3.0, 1.0))))
        .id();
    let ground = world
        .spawn(Meat(MeatPiece::new(V3::new(1.0, 0.0, 1.0))))
        .id();
    world
        .run_system_once(|mut c: Commands, mut q: Query<(Entity, &mut Meat)>| {
            chew(&mut c, &mut q, V3::new(1.0, 0.0, 1.0), 2.0);
        })
        .unwrap();
    close(
        world.get::<Meat>(loft).unwrap().0.remaining,
        animal::MEAT_CHEW_TIME,
    );
    close(
        world.get::<Meat>(ground).unwrap().0.remaining,
        animal::MEAT_CHEW_TIME - 2.0,
    );
}

#[test]
fn thrown_meat_lands_with_a_slap_even_outside_a_level() {
    let mut app = bare_app();
    app.add_message::<Impact>().add_systems(Update, fly_meat);
    let from = Vec3::new(0.0, 1.3, 0.0);
    let to = Vec3::new(0.0, 0.0, -3.0);
    let e = app
        .world_mut()
        .spawn((ThrownMeat { from, to, t: 0.0 }, Transform::default()))
        .id();
    run(&mut app, 2);
    let t = app.world().get::<Transform>(e).unwrap().translation;
    assert!(t.y > to.y && t.z < 0.0 && t.z > -3.0, "{t}");
    assert!(app.world().get::<Meat>(e).is_none());
    let mut slaps = Vec::new();
    for _ in 0..40 {
        run(&mut app, 1);
        slaps.extend(
            app.world()
                .resource::<Messages<Impact>>()
                .iter_current_update_messages()
                .copied(),
        );
    }
    assert_eq!(
        slaps,
        vec![Impact {
            position: to,
            kind: ImpactKind::Meat,
            mass_kg: MEAT_MASS_KG,
            speed: MEAT_LAND_SPEED,
            surface: SurfaceKind::default(),
        }]
    );
    assert!(app.world().get::<ThrownMeat>(e).is_none());
    assert_eq!(
        app.world().get::<Meat>(e),
        Some(&Meat(MeatPiece::new(v3(to))))
    );
    close3(app.world().get::<Transform>(e).unwrap().translation, to);
}

// ---------------------------------------------------------- whole game

fn the_cat(app: &mut App) -> Entity {
    app.world_mut()
        .query::<(Entity, &AnimalBrain)>()
        .iter(app.world())
        .find(|(_, b)| b.0.kind() == AnimalKind::Cat)
        .map(|(e, _)| e)
        .unwrap()
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap()
}

/// Puts an animal at `feet` (its home, too) in `state` with `agitation`.
fn put(app: &mut App, e: Entity, feet: Vec3, state: AnimalState, agitation: f32) {
    let mut brain = app.world_mut().get_mut::<AnimalBrain>(e).unwrap();
    brain.0.pos = v3(feet);
    brain.0.home = v3(feet);
    brain.0.state = state;
    brain.0.agitation = agitation;
    brain.0.target = None;
    brain.0.wait_timer = 10.0;
    app.world_mut().get_mut::<Transform>(e).unwrap().translation = feet;
}

fn spawn_dog(app: &mut App, id: u32, feet: Vec3) -> Entity {
    let dog = Animal::dog(AnimalId(id), "Rex", v3(feet), 11);
    let world = app.world_mut();
    let e = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
        world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
            let mut commands = world.commands();
            spawn_animal(&mut commands, &mut meshes, &mut materials, dog)
        })
    });
    world.flush();
    e
}

/// Runs one update and returns the noises and sounds it made.
fn step(app: &mut App) -> (Vec<NoiseEvent>, Vec<Sfx>) {
    run(app, 1);
    let noises = app
        .world()
        .resource::<Messages<Noise>>()
        .iter_current_update_messages()
        .map(|n| n.0)
        .collect();
    let sounds = app
        .world()
        .resource::<Messages<Sfx>>()
        .iter_current_update_messages()
        .copied()
        .collect();
    (noises, sounds)
}

fn mentor_says(app: &App, text: &str) -> bool {
    app.world()
        .resource::<Subtitles>()
        .current_text()
        .is_some_and(|t| t.contains(text))
}

fn quiet_mentor(app: &mut App) {
    app.world_mut().resource_mut::<Subtitles>().clear_mentor();
}

#[test]
fn the_yard_has_grimalkin_with_a_body() {
    let mut app = game_app();
    let cat = the_cat(&mut app);
    let start = app.world().get::<AnimalStart>(cat).unwrap().0.clone();
    assert_eq!(start, from_def(&campaign::YARD_CAT));
    assert_eq!(start.name, "Grimalkin");
    let pivots = app
        .world_mut()
        .query::<&PartPivot>()
        .iter(app.world())
        .count();
    assert_eq!(pivots, model::Part::ALL.len());
}

/// Names of every animal in the world, sorted, and the number of meat
/// pieces lying or flying.
fn animal_names(app: &mut App) -> (Vec<String>, usize) {
    let mut names: Vec<String> = app
        .world_mut()
        .query::<&AnimalBrain>()
        .iter(app.world())
        .map(|b| b.0.name.clone())
        .collect();
    names.sort();
    let meat = app
        .world_mut()
        .query_filtered::<(), Or<(With<Meat>, With<ThrownMeat>)>>()
        .iter(app.world())
        .count();
    (names, meat)
}

#[test]
fn a_level_swap_replaces_the_animals_and_clears_the_meat() {
    use rr_core::campaign::MissionId;
    let mut app = game_app();
    assert_eq!(animal_names(&mut app), (vec!["Grimalkin".to_string()], 0));
    app.world_mut()
        .spawn(Meat(MeatPiece::new(V3::new(1.0, 0.0, 1.0))));
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    let mansion = vec!["Brutus".to_string(), "Duchess".to_string()];
    assert_eq!(animal_names(&mut app), (mansion.clone(), 0));
    let pivots = app
        .world_mut()
        .query::<&PartPivot>()
        .iter(app.world())
        .count();
    assert_eq!(pivots, 2 * model::Part::ALL.len(), "one body each");
    crate::flow::start_mission(app.world_mut(), MissionId::Warehouse);
    assert_eq!(animal_names(&mut app), (vec!["Anchor".to_string()], 0));
    // Restarting the same mission builds the animals once, not twice.
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    assert_eq!(animal_names(&mut app), (mansion, 0));
}

/// Gerald in the yard with Grimalkin six metres away, startled by a small
/// thud that Gerald barely hears. A cat already hissing screams at it.
fn startle_the_cat(hissing: bool) -> (App, Entity, Entity, Vec3, Vec<NoiseEvent>, Vec<Sfx>) {
    let mut app = game_app();
    run(&mut app, 2);
    let g = gerald(&mut app);
    let guard_feet = app.world().get::<Transform>(g).unwrap().translation;
    let feet = Vec3::new(guard_feet.x, 0.0, guard_feet.z + 6.0);
    let cat = the_cat(&mut app);
    let (state, agitation) = if hissing {
        (AnimalState::Cat(CatState::Hissing), 0.95)
    } else {
        (AnimalState::Cat(CatState::Strolling), 0.0)
    };
    put(&mut app, cat, feet, state, agitation);
    let thud = NoiseEvent {
        pos: v3(feet + Vec3::Y * 0.3),
        loudness: 0.35,
        kind: NoiseKind::Thrown,
    };
    app.world_mut().write_message(Noise(thud));
    let (noises, sounds) = step(&mut app);
    (app, g, cat, feet, noises, sounds)
}

#[test]
fn a_screaming_cat_is_heard_by_a_nearby_guard() {
    let (mut app, g, cat, feet, noises, sounds) = startle_the_cat(true);
    assert_eq!(
        app.world().get::<AnimalBrain>(cat).unwrap().0.state,
        AnimalState::Cat(CatState::Screaming)
    );
    let scream = NoiseKind::Animal(AnimalSound::Scream);
    let made: Vec<_> = noises.iter().filter(|n| n.kind == scream).collect();
    assert_eq!(made.len(), 1, "{noises:?}");
    assert_eq!(made[0].pos, v3(feet));
    assert_eq!(sounds, vec![Sfx::at(SoundId::CatScream, feet)]);
    run(&mut app, 30);
    let gerald = app.world().get::<GuardBrain>(g).unwrap().0.clone();
    assert_ne!(gerald.state, AwarenessState::Routine);
    let heard = vec3(gerald.last_known.unwrap());
    assert!(heard.xz().distance(feet.xz()) < 1.0, "{heard} vs {feet}");
}

#[test]
fn a_calm_cat_startled_by_the_same_thud_stays_quiet() {
    let (mut app, g, cat, _, noises, sounds) = startle_the_cat(false);
    assert_eq!(
        app.world().get::<AnimalBrain>(cat).unwrap().0.state,
        AnimalState::Cat(CatState::Strolling)
    );
    assert!(
        noises
            .iter()
            .all(|n| !matches!(n.kind, NoiseKind::Animal(_)))
    );
    assert_eq!(sounds, Vec::new());
    run(&mut app, 30);
    assert_eq!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Routine
    );
}

#[test]
fn a_cat_caption_never_covers_a_guard_line_still_showing() {
    let mut app = game_app();
    run(&mut app, 2);
    // Far from Gerald, so he hears nothing and keeps quiet himself.
    let g = gerald(&mut app);
    let guard_feet = app.world().get::<Transform>(g).unwrap().translation;
    let feet = Vec3::new(guard_feet.x, 0.0, guard_feet.z + 30.0);
    let cat = the_cat(&mut app);
    let scream = |app: &mut App| {
        put(app, cat, feet, AnimalState::Cat(CatState::Hissing), 0.95);
        app.world_mut().write_message(Noise(NoiseEvent {
            pos: v3(feet + Vec3::Y * 0.3),
            loudness: 0.35,
            kind: NoiseKind::Thrown,
        }));
        step(app).1
    };
    let guard = SubtitleLine::new("Gerald", "Who's there?", 5.0, VoiceId::Trainee);
    app.world_mut()
        .resource_mut::<Subtitles>()
        .bark(guard.clone());
    // The cat screams: its sound plays, but the guard line stays.
    assert_eq!(scream(&mut app), vec![Sfx::at(SoundId::CatScream, feet)]);
    assert_eq!(
        app.world().resource::<Subtitles>().bark_text(),
        Some(guard.formatted())
    );
    // Once the guard line is gone, the next scream gets its caption.
    app.world_mut().resource_mut::<Subtitles>().tick(10.0);
    assert_eq!(app.world().resource::<Subtitles>().bark_text(), None);
    scream(&mut app);
    let shown = app.world().resource::<Subtitles>().bark_text().unwrap();
    assert!(shown.starts_with("Grimalkin: "), "{shown}");
}

#[test]
fn thrown_meat_turns_a_barking_dog_into_a_friend() {
    let mut app = game_app();
    run(&mut app, 2);
    // On Gerald's clear gate path: the thief, and the dog 3.5 m along it.
    let feet = Vec3::new(-0.5, 0.0, 11.5);
    let along = Vec3::new(8.0, 0.0, -3.0).normalize();
    let dog_feet = feet + along * 3.5;
    let dog = spawn_dog(&mut app, 2, dog_feet);
    put(
        &mut app,
        dog,
        dog_feet,
        AnimalState::Dog(DogState::Barking),
        0.8,
    );
    place(&mut app, feet, dog_feet + Vec3::Y * 0.5);
    app.world_mut()
        .resource_mut::<PlayerInventory>()
        .0
        .add(ItemKind::Meat)
        .unwrap();
    command(&mut app, GameCommand::ThrowMeat);
    run(&mut app, 1);
    let notes: Vec<String> = app
        .world()
        .resource::<Messages<Notify>>()
        .iter_current_update_messages()
        .map(|n| n.0.clone())
        .collect();
    assert_eq!(notes, vec![THROWN.to_string()]);
    let inventory = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(inventory.count(&ItemKind::Meat), 0);
    let flying: Vec<ThrownMeat> = app
        .world_mut()
        .query::<&ThrownMeat>()
        .iter(app.world())
        .copied()
        .collect();
    assert_eq!(flying.len(), 1);
    assert!(
        flying[0].to.distance(feet + along * THROW_DISTANCE) < 0.2,
        "{:?}",
        flying[0]
    );
    let mut states = vec![app.world().get::<AnimalBrain>(dog).unwrap().0.state];
    let mut slaps = 0;
    let mut chews = 0;
    for _ in 0..60 * 12 {
        let (_, sounds) = step(&mut app);
        chews += sounds
            .iter()
            .filter(|s| s.sound == SoundId::DogChew)
            .count();
        slaps += app
            .world()
            .resource::<Messages<Impact>>()
            .iter_current_update_messages()
            .filter(|i| i.kind == ImpactKind::Meat)
            .count();
        let s = app.world().get::<AnimalBrain>(dog).unwrap().0.state;
        if states.last() != Some(&s) {
            states.push(s);
        }
    }
    assert_eq!(slaps, 1);
    assert!(chews >= 1);
    assert!(
        states.contains(&AnimalState::Dog(DogState::Eating)),
        "{states:?}"
    );
    assert_eq!(
        states.last(),
        Some(&AnimalState::Dog(DogState::Friendly)),
        "{states:?}"
    );
    let left = app.world_mut().query::<&Meat>().iter(app.world()).count();
    assert_eq!(left, 0, "eaten up");
}

#[test]
fn no_meat_no_throw_and_never_while_dead_or_carrying() {
    let mut app = game_app();
    let notes = |app: &App| -> Vec<String> {
        app.world()
            .resource::<Messages<Notify>>()
            .iter_current_update_messages()
            .map(|n| n.0.clone())
            .collect()
    };
    let in_air = |app: &mut App| {
        app.world_mut()
            .query::<&ThrownMeat>()
            .iter(app.world())
            .count()
    };
    command(&mut app, GameCommand::ThrowMeat);
    run(&mut app, 1);
    assert_eq!(notes(&app), vec![NO_MEAT.to_string()]);
    assert_eq!(in_air(&mut app), 0);
    app.world_mut()
        .resource_mut::<PlayerInventory>()
        .0
        .add(ItemKind::Meat)
        .unwrap();
    // Carrying a body: both hands are busy.
    let body = app.world_mut().spawn(Carried).id();
    command(&mut app, GameCommand::ThrowMeat);
    run(&mut app, 1);
    assert_eq!(notes(&app), Vec::<String>::new());
    assert_eq!(in_air(&mut app), 0);
    app.world_mut().despawn(body);
    // Dead: nothing.
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    command(&mut app, GameCommand::ThrowMeat);
    run(&mut app, 1);
    assert_eq!(in_air(&mut app), 0);
    let inventory = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(inventory.count(&ItemKind::Meat), 1);
    // No command: nothing either.
    *app.world_mut().resource_mut::<Phase>() = Phase::Playing;
    run(&mut app, 1);
    assert_eq!(in_air(&mut app), 0);
}

#[test]
fn a_dog_barks_at_a_body_it_finds() {
    let mut app = game_app();
    run(&mut app, 2);
    let g = gerald(&mut app);
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    let body = app.world().get::<Transform>(g).unwrap().translation;
    let dog = spawn_dog(&mut app, 2, Vec3::new(body.x, 0.0, body.z + 3.0));
    let mut barks = 0;
    for _ in 0..30 {
        let (noises, _) = step(&mut app);
        barks += noises
            .iter()
            .filter(|n| n.kind == NoiseKind::Animal(AnimalSound::Bark))
            .count();
    }
    assert!(barks >= 1);
    assert_eq!(
        app.world()
            .get::<AnimalBrain>(dog)
            .unwrap()
            .0
            .known_bodies
            .len(),
        1
    );
}

#[test]
fn a_dog_does_not_see_a_body_on_the_shoulder() {
    let mut app = game_app();
    run(&mut app, 2);
    let g = gerald(&mut app);
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    app.world_mut().entity_mut(g).insert(Carried);
    run(&mut app, 1);
    let body = app.world().get::<Transform>(g).unwrap().translation;
    let dog = spawn_dog(&mut app, 2, Vec3::new(body.x, 0.0, body.z + 3.0));
    let barks_in = |app: &mut App, ticks: usize| {
        let mut barks = 0;
        for _ in 0..ticks {
            let (noises, _) = step(app);
            barks += noises
                .iter()
                .filter(|n| n.kind == NoiseKind::Animal(AnimalSound::Bark))
                .count();
        }
        barks
    };
    let known = |app: &App| {
        app.world()
            .get::<AnimalBrain>(dog)
            .unwrap()
            .0
            .known_bodies
            .len()
    };
    assert_eq!(barks_in(&mut app, 30), 0);
    assert_eq!(known(&app), 0, "a body on the shoulder is not a body");
    // Put down where it is, the same body is news.
    app.world_mut().entity_mut(g).remove::<Carried>();
    assert!(barks_in(&mut app, 30) >= 1);
    assert_eq!(known(&app), 1);
}

#[test]
fn the_note_waits_for_the_mentor_and_shows_once_per_kind() {
    let mut app = game_app();
    run(&mut app, 2);
    let cat = the_cat(&mut app);
    let cat_feet = Vec3::new(14.75, 0.0, 9.25);
    put(
        &mut app,
        cat,
        cat_feet,
        AnimalState::Cat(CatState::Napping),
        0.0,
    );
    // Out of range: nothing.
    quiet_mentor(&mut app);
    place(&mut app, Vec3::new(0.0, 0.0, 11.5), cat_feet);
    run(&mut app, 5);
    assert!(!app.world().resource::<Encounters>().0.met_cat);
    // In range, but Benedikt is talking: the note waits.
    let here = cat_feet + Vec3::new(0.0, 0.0, -4.0);
    place(&mut app, here, cat_feet);
    app.world_mut()
        .resource_mut::<Subtitles>()
        .push(SubtitleLine::mentor("Hush.", 30.0));
    run(&mut app, 5);
    assert!(!app.world().resource::<Encounters>().0.met_cat);
    quiet_mentor(&mut app);
    run(&mut app, 2);
    assert!(app.world().resource::<Encounters>().0.met_cat);
    assert!(mentor_says(&app, CAT_EXPLANATION));
    // Seen again: no second note.
    quiet_mentor(&mut app);
    run(&mut app, 10);
    assert!(!mentor_says(&app, CAT_EXPLANATION));
    // A dog is new, though. Its note names the player's own throw key.
    app.world_mut()
        .resource_mut::<crate::input::InputBindings>()
        .rebind(
            crate::input::Action::ThrowMeat,
            crate::input::Binding::Key(KeyCode::KeyT),
        );
    spawn_dog(&mut app, 2, cat_feet + Vec3::X * 2.0);
    run(&mut app, 2);
    let (before, after) = DOG_EXPLANATION.split_once("{throw_meat}").unwrap();
    assert!(mentor_says(&app, &format!("{before}T{after}")));
    let shown = app.world().resource::<Subtitles>().current_text().unwrap();
    assert!(!shown.contains('{') && !shown.contains("[throw"), "{shown}");
    assert!(shown.chars().all(crate::text::font_has), "{shown}");
    assert_eq!(
        app.world().resource::<Encounters>().0,
        FirstEncounters {
            met_cat: true,
            met_dog: true
        }
    );
}

#[test]
fn no_note_while_dead() {
    let mut app = game_app();
    run(&mut app, 2);
    quiet_mentor(&mut app);
    let cat_feet = Vec3::new(14.75, 0.0, 9.25);
    let cat = the_cat(&mut app);
    put(
        &mut app,
        cat,
        cat_feet,
        AnimalState::Cat(CatState::Napping),
        0.0,
    );
    place(&mut app, cat_feet + Vec3::new(0.0, 0.0, -4.0), cat_feet);
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    run(&mut app, 5);
    assert!(!app.world().resource::<Encounters>().0.met_cat);
}

#[test]
fn the_pose_follows_the_state_and_the_walk() {
    let mut app = game_app();
    let cat = the_cat(&mut app);
    put(
        &mut app,
        cat,
        Vec3::new(14.75, 0.0, 9.25),
        AnimalState::Cat(CatState::Napping),
        0.0,
    );
    // Something else hanging on the cat (a bell, say) is not a body part
    // and is left where it is.
    let bell_at = Transform::from_xyz(0.0, 0.3, -0.2);
    let bell = app.world_mut().spawn((bell_at, ChildOf(cat))).id();
    run(&mut app, 3);
    assert_eq!(app.world().get::<Transform>(bell), Some(&bell_at));
    let walk = app.world().get::<AnimalWalk>(cat).unwrap().clone();
    let offset = model::body_offset(AnimalKind::Cat, Posture::Lie, walk.phase, walk.stride);
    let mut posed = 0;
    let mut q = app.world_mut().query::<(&PartPivot, &Transform)>();
    for (pivot, t) in q.iter(app.world()) {
        close3(t.translation, pivot.rest + offset);
        let want = model::pose(
            AnimalKind::Cat,
            pivot.part,
            Posture::Lie,
            walk.phase,
            walk.stride,
            walk.time,
        );
        assert!(
            t.rotation.abs_diff_eq(want, 1e-5),
            "{:?} {:?} {:?} {:?}",
            pivot.part,
            t.rotation,
            want,
            walk
        );
        posed += 1;
    }
    assert_eq!(posed, model::Part::ALL.len());
}

// ------------------------------------------------------- save and load

#[test]
fn capture_sorts_animals_by_id_and_meat_by_place() {
    let mut app = game_app();
    spawn_dog(&mut app, 0, Vec3::new(2.0, 0.0, 2.0));
    let ids: Vec<u32> = capture_animals(app.world_mut())
        .iter()
        .map(|a| a.id.0)
        .collect();
    assert_eq!(ids, vec![0, 1]);
    let world = app.world_mut();
    world.spawn(Meat(MeatPiece::new(V3::new(2.0, 0.0, 0.0))));
    world.spawn(Meat(MeatPiece::new(V3::new(-1.0, 0.0, 5.0))));
    world.spawn(Meat(MeatPiece::new(V3::new(-1.0, 0.0, -5.0))));
    world.spawn(ThrownMeat {
        from: Vec3::Y,
        to: Vec3::new(0.5, 0.0, 0.0),
        t: 0.1,
    });
    let at: Vec<(f32, f32)> = capture_meat(world)
        .iter()
        .map(|m| (m.pos.x, m.pos.z))
        .collect();
    assert_eq!(at, vec![(-1.0, -5.0), (-1.0, 5.0), (0.5, 0.0), (2.0, 0.0)]);
}

#[test]
fn restore_puts_back_animals_and_meat_and_only_adds_encounters() {
    let mut app = game_app();
    let cat = the_cat(&mut app);
    let start = app.world().get::<AnimalStart>(cat).unwrap().0.clone();
    put(
        &mut app,
        cat,
        Vec3::new(10.0, 0.0, 9.0),
        AnimalState::Cat(CatState::Wary),
        0.4,
    );
    app.world_mut().get_mut::<AnimalWalk>(cat).unwrap().touching = true;
    app.world_mut()
        .spawn(Meat(MeatPiece::new(V3::new(1.0, 0.0, 1.0))));
    app.world_mut().spawn(ThrownMeat {
        from: Vec3::Y,
        to: Vec3::X,
        t: 0.1,
    });
    app.world_mut().resource_mut::<Encounters>().0.met_cat = true;
    let mut chewed = MeatPiece::new(V3::new(3.0, 0.0, 4.0));
    assert!(!chewed.chew(2.0));
    let only_dog = FirstEncounters {
        met_cat: false,
        met_dog: true,
    };
    // A save from before animals: the cat starts afresh.
    restore(app.world_mut(), &[], &[chewed], only_dog);
    assert_eq!(app.world().get::<AnimalBrain>(cat).unwrap().0, start);
    assert_eq!(
        app.world().get::<AnimalWalk>(cat),
        Some(&AnimalWalk::default())
    );
    assert_eq!(
        app.world().get::<AnimalIntent>(cat),
        Some(&AnimalIntent::default())
    );
    close3(
        app.world().get::<Transform>(cat).unwrap().translation,
        vec3(start.pos),
    );
    assert_eq!(capture_meat(app.world_mut()), vec![chewed]);
    // Loaded with the player against the cat: already touching, so the
    // first tick after the load is no bump.
    let feet = vec3(start.pos);
    place(&mut app, feet + Vec3::X * 0.3, feet);
    restore(app.world_mut(), &[], &[chewed], only_dog);
    assert!(app.world().get::<AnimalWalk>(cat).unwrap().touching);
    let in_air = app
        .world_mut()
        .query::<&ThrownMeat>()
        .iter(app.world())
        .count();
    assert_eq!(in_air, 0);
    assert_eq!(
        app.world().resource::<Encounters>().0,
        FirstEncounters {
            met_cat: true,
            met_dog: true
        }
    );
    // A save with the cat: it is put back as saved.
    let mut saved = start.clone();
    saved.pos = V3::new(12.0, 0.0, 8.0);
    saved.facing = V3::new(1.0, 0.0, 0.0);
    saved.state = AnimalState::Cat(CatState::Grooming);
    restore(
        app.world_mut(),
        &[saved.clone()],
        &[],
        FirstEncounters::default(),
    );
    assert_eq!(app.world().get::<AnimalBrain>(cat).unwrap().0, saved);
    let t = app.world().get::<Transform>(cat).unwrap();
    close3(t.translation, Vec3::new(12.0, 0.0, 8.0));
    close3(t.rotation * Vec3::NEG_Z, Vec3::X);
    assert_eq!(capture_meat(app.world_mut()), Vec::new());
}

#[test]
fn a_saved_brain_goes_back_only_into_a_body_of_its_id_and_kind() {
    let mut app = game_app();
    let cat = the_cat(&mut app);
    let dog = spawn_dog(&mut app, 2, Vec3::new(4.0, 0.0, 4.0));
    let cat_start = app.world().get::<AnimalStart>(cat).unwrap().0.clone();
    let dog_start = app.world().get::<AnimalStart>(dog).unwrap().0.clone();
    assert_eq!(cat_start.id, AnimalId(1));
    // A later layout gave the ids to other kinds: a dog saved as 1 and a
    // cat saved as 2. Neither brain moves into the other kind's body.
    let mut old_dog = Animal::dog(AnimalId(1), "Pepper", V3::new(9.0, 0.0, 9.0), 3);
    old_dog.state = AnimalState::Dog(DogState::Barking);
    let mut old_cat = Animal::cat(AnimalId(2), "Duchess", V3::new(8.0, 0.0, 8.0), 4);
    old_cat.state = AnimalState::Cat(CatState::Screaming);
    restore(
        app.world_mut(),
        &[old_dog, old_cat],
        &[],
        FirstEncounters::default(),
    );
    assert_eq!(app.world().get::<AnimalBrain>(cat).unwrap().0, cat_start);
    assert_eq!(app.world().get::<AnimalBrain>(dog).unwrap().0, dog_start);
    // A saved cat with another id is not this cat either.
    let mut stranger = cat_start.clone();
    stranger.id = AnimalId(7);
    stranger.state = AnimalState::Cat(CatState::Grooming);
    restore(
        app.world_mut(),
        &[stranger],
        &[],
        FirstEncounters::default(),
    );
    assert_eq!(app.world().get::<AnimalBrain>(cat).unwrap().0, cat_start);
    // The same id and kind: the saved brain comes back.
    let mut same = cat_start.clone();
    same.state = AnimalState::Cat(CatState::Grooming);
    restore(
        app.world_mut(),
        std::slice::from_ref(&same),
        &[],
        FirstEncounters::default(),
    );
    assert_eq!(app.world().get::<AnimalBrain>(cat).unwrap().0, same);
}

#[test]
fn animals_meat_and_notes_survive_a_quicksave_and_load_quietly() {
    let mut app = game_app();
    app.insert_resource(SaveDir(temp_save_dir()));
    run(&mut app, 2);
    quiet_mentor(&mut app);
    let cat = the_cat(&mut app);
    let cat_feet = Vec3::new(14.75, 0.0, 9.25);
    put(
        &mut app,
        cat,
        cat_feet,
        AnimalState::Cat(CatState::Napping),
        0.0,
    );
    let here = cat_feet + Vec3::new(0.0, 0.0, -4.0);
    place(&mut app, here, cat_feet);
    run(&mut app, 2);
    assert!(app.world().resource::<Encounters>().0.met_cat);
    // A piece in the air when saving lies where it would land.
    let to = here + Vec3::new(1.0, 0.0, 0.0);
    app.world_mut().spawn(ThrownMeat {
        from: here + Vec3::Y,
        to,
        t: 0.0,
    });
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let dir = app.world().resource::<SaveDir>().0.clone();
    let name = crate::savegame::quicksave_name(campaign::MissionId::Tutorial);
    let saved = crate::savegame::read_save(&dir, &name).unwrap();
    assert!(saved.world.encounters.met_cat);
    assert_eq!(saved.animals.len(), 1);
    assert_eq!(saved.animals[0].name, "Grimalkin");
    assert_eq!(saved.world.meat, vec![MeatPiece::new(v3(to))]);
    // Things change: the note is forgotten, the cat wakes up and walks off.
    run(&mut app, 40);
    *app.world_mut().resource_mut::<Encounters>() = Encounters::default();
    put(
        &mut app,
        cat,
        Vec3::new(10.0, 0.0, 9.0),
        AnimalState::Cat(CatState::Wary),
        0.5,
    );
    app.world_mut()
        .resource_mut::<Messages<Impact>>()
        .drain()
        .count();
    command(&mut app, GameCommand::QuickLoad);
    quiet_mentor(&mut app);
    let mut loud = Vec::new();
    let mut cries = Vec::new();
    let mut slaps = 0;
    for _ in 0..30 {
        let (noises, sounds) = step(&mut app);
        cries.extend(sounds.iter().map(|s| s.sound).filter(|s| {
            matches!(
                s,
                SoundId::CatHiss | SoundId::CatScream | SoundId::DogBark | SoundId::DogGrowl
            )
        }));
        loud.extend(
            noises
                .into_iter()
                .filter(|n| matches!(n.kind, NoiseKind::Animal(_))),
        );
        slaps += app
            .world()
            .resource::<Messages<Impact>>()
            .iter_current_update_messages()
            .filter(|i| i.kind == ImpactKind::Meat)
            .count();
    }
    assert_eq!(loud, Vec::new());
    assert_eq!(cries, Vec::new());
    assert_eq!(slaps, 0, "a loaded piece does not land again");
    assert!(app.world().resource::<Encounters>().0.met_cat);
    assert!(!mentor_says(&app, CAT_EXPLANATION), "no second note");
    let brain = app.world().get::<AnimalBrain>(cat).unwrap().0.clone();
    assert_eq!(brain.name, "Grimalkin");
    assert!(vec3(brain.pos).distance(cat_feet) < 0.5, "{:?}", brain.pos);
    assert_eq!(capture_meat(app.world_mut()), vec![MeatPiece::new(v3(to))]);
}
