// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::collision::Aabb;
use crate::hud::SubtitleLine;
use crate::level::blueprint::{DoorSpec, ZoneSpec};
use crate::player::motor::Motion;
use bevy::audio::AddAudioSource;
use mix::{STEPS_DB, db, distance_gain, level_db, step_volume};
use rr_core::stealth::{BOARD_CREAK_CHANCE, step_roll};
use std::any::TypeId;
use std::collections::HashSet;
use variety::{LEVEL_RANGE, SPEED_RANGE};

const SURFACES: [SurfaceKind; 8] = [
    SurfaceKind::Earth,
    SurfaceKind::Cobble,
    SurfaceKind::Wood,
    SurfaceKind::Straw,
    SurfaceKind::Stone,
    SurfaceKind::Grass,
    SurfaceKind::Carpet,
    SurfaceKind::Gravel,
];

#[test]
fn every_surface_has_its_own_floor_sound() {
    let floors: HashSet<Floor> = SURFACES.iter().map(|s| floor_of(*s)).collect();
    assert_eq!(floors.len(), Floor::ALL.len());
    assert_eq!(floor_of(SurfaceKind::Gravel), Floor::Gravel);
    assert_eq!(floor_of(SurfaceKind::Carpet), Floor::Carpet);
    assert_eq!(floor_of(SurfaceKind::Grass), Floor::Grass);
    assert_eq!(floor_of(SurfaceKind::Cobble), Floor::Cobble);
    assert_eq!(floor_of(SurfaceKind::Earth), Floor::Earth);
    assert_eq!(floor_of(SurfaceKind::Stone), Floor::Stone);
    assert_eq!(floor_of(SurfaceKind::Wood), Floor::Wood);
    assert_eq!(floor_of(SurfaceKind::Straw), Floor::Straw);
}

/// The sounds of a guard's blow and of a parry or block (WISH-068).
const FIGHT_SOUNDS: [(SoundId, synth::Sfx); 4] = [
    (SoundId::GuardGrunt, synth::Sfx::GuardGrunt),
    (SoundId::GuardWhoosh, synth::Sfx::GuardWhoosh),
    (SoundId::PlayerThud, synth::Sfx::PlayerThud),
    (SoundId::SteelClang, synth::Sfx::SteelClang),
];

#[test]
fn mappings_cover_every_case() {
    let recipes: HashSet<synth::Sfx> = SoundId::ALL.iter().map(|s| recipe(*s)).collect();
    assert_eq!(recipes.len(), SoundId::ALL.len());
    assert_eq!(recipe(SoundId::ChestLid), synth::Sfx::ChestLid);
    assert_eq!(recipe(SoundId::ChestCreakFast), synth::Sfx::ChestCreakFast);
    assert_eq!(recipe(SoundId::ChestCreakSlow), synth::Sfx::ChestCreakSlow);
    assert_eq!(recipe(SoundId::LockRattle), synth::Sfx::LockRattle);
    assert_eq!(recipe(SoundId::CatHiss), synth::Sfx::CatHiss);
    assert_eq!(recipe(SoundId::CatScream), synth::Sfx::CatScream);
    assert_eq!(recipe(SoundId::CatMeow), synth::Sfx::CatMeow);
    assert_eq!(recipe(SoundId::CatPurr), synth::Sfx::CatPurr);
    assert_eq!(recipe(SoundId::DogBark), synth::Sfx::DogBark);
    assert_eq!(recipe(SoundId::DogGrowl), synth::Sfx::DogGrowl);
    assert_eq!(recipe(SoundId::DogChew), synth::Sfx::DogChew);
    assert_eq!(recipe(SoundId::DogWhine), synth::Sfx::DogWhine);
    assert_eq!(recipe(SoundId::BladeHit), synth::Sfx::BladeHit);
    assert_eq!(takes(synth::Sfx::BladeHit), 2);
    assert_eq!(mix::bus_of(synth::Sfx::BladeHit), mix::Bus::Effects);
    for (id, sfx) in FIGHT_SOUNDS {
        assert_eq!(recipe(id), sfx, "{id:?}");
        assert_eq!(takes(sfx), 3, "{sfx:?}");
        assert_eq!(mix::bus_of(sfx), mix::Bus::Effects, "{sfx:?}");
        assert!((effect_volume(id) - EFFECT_VOLUME).abs() < f32::EPSILON);
    }
    assert_eq!(recipe(SoundId::ArrowSnap), synth::Sfx::ArrowSnap);
    assert_eq!(takes(synth::Sfx::ArrowSnap), 2);
    assert_eq!(mix::bus_of(synth::Sfx::ArrowSnap), mix::Bus::Effects);
    assert_eq!(arrow_recipe(Floor::Wood), synth::Sfx::ArrowImpactWood);
    for f in [Floor::Stone, Floor::Cobble, Floor::Gravel] {
        assert_eq!(arrow_recipe(f), synth::Sfx::ArrowImpactStone);
    }
    for f in [Floor::Straw, Floor::Grass, Floor::Earth, Floor::Carpet] {
        assert_eq!(arrow_recipe(f), synth::Sfx::ArrowImpactStraw);
    }
    assert_eq!(
        impact_recipe(ImpactKind::Body, Floor::Wood),
        synth::Sfx::BodyDrop
    );
    assert_eq!(
        impact_recipe(ImpactKind::Item, Floor::Gravel),
        synth::Sfx::Drop(Floor::Gravel)
    );
    assert_eq!(
        impact_recipe(ImpactKind::Meat, Floor::Stone),
        synth::Sfx::MeatSlap
    );
    assert_eq!(takes(synth::Sfx::Footstep(Floor::Wood)), 6);
    assert_eq!(takes(synth::Sfx::BoardCreak), 4);
    assert_eq!(takes(synth::Sfx::Landing(Floor::Wood)), 3);
    assert_eq!(takes(synth::Sfx::Drop(Floor::Wood)), 3);
    assert_eq!(takes(synth::Sfx::DoorThud), 2);
    assert_eq!(takes(synth::Sfx::PegTock), 3);
    assert_eq!(mix::bus_of(synth::Sfx::PegTock), mix::Bus::Steps);
    assert_eq!(takes(synth::Sfx::Rustle), 3);
    for bow in [
        synth::Sfx::BowRelease,
        synth::Sfx::BowDrawLow,
        synth::Sfx::BowDrawMid,
        synth::Sfx::BowDrawHigh,
        synth::Sfx::BowDryFire,
    ] {
        assert_eq!(takes(bow), 3, "{bow:?}");
    }
    assert_eq!(takes(synth::Sfx::BowCreak), 2);
    assert_eq!(recipe(SoundId::BowDrawLow), synth::Sfx::BowDrawLow);
    assert_eq!(recipe(SoundId::BowDrawMid), synth::Sfx::BowDrawMid);
    assert_eq!(recipe(SoundId::BowDrawHigh), synth::Sfx::BowDrawHigh);
    assert_eq!(recipe(SoundId::BowDryFire), synth::Sfx::BowDryFire);
    assert_eq!(mix::bus_of(synth::Sfx::BowDrawHigh), mix::Bus::Effects);
    assert_eq!(mix::bus_of(synth::Sfx::BowDryFire), mix::Bus::Effects);
    for draw in [
        SoundId::BowDrawLow,
        SoundId::BowDrawMid,
        SoundId::BowDrawHigh,
    ] {
        assert!(
            (effect_volume(draw) - DRAW_VOLUME).abs() < f32::EPSILON,
            "{draw:?}"
        );
    }
    assert!((effect_volume(SoundId::BowDryFire) - DRY_FIRE_VOLUME).abs() < f32::EPSILON);
    assert!((effect_volume(SoundId::BowRelease) - EFFECT_VOLUME).abs() < f32::EPSILON);
    const { assert!(DRAW_VOLUME < EFFECT_VOLUME && DRY_FIRE_VOLUME < EFFECT_VOLUME) };
    assert_eq!(take_seed(0), BANK_SEED);
    assert_eq!(take_seed(2), BANK_SEED + 2 * TAKE_STRIDE);
    assert_eq!(voice_of(VoiceId::Caption), None);
    assert_eq!(voice_of(VoiceId::Mentor), Some(Voice::mentor()));
    assert_eq!(voice_of(VoiceId::Trainee), Some(Voice::trainee()));
    assert_eq!(voice_of(VoiceId::Sergeant), Some(Voice::sergeant()));
}

#[test]
fn every_animal_sound_has_three_takes_on_the_effects_bus() {
    let animals = [
        synth::Sfx::CatHiss,
        synth::Sfx::CatScream,
        synth::Sfx::CatMeow,
        synth::Sfx::CatPurr,
        synth::Sfx::DogBark,
        synth::Sfx::DogGrowl,
        synth::Sfx::DogChew,
        synth::Sfx::DogWhine,
    ];
    for sfx in animals {
        assert_eq!(takes(sfx), 3, "{sfx:?}");
        assert_eq!(mix::bus_of(sfx), mix::Bus::Effects, "{sfx:?}");
    }
}

#[test]
fn feet_come_down_twice_per_walk_cycle() {
    // At the heel strikes: pi / 2 (the left foot) and 3 pi / 2 (the right).
    let (left, right) = (0.5 * PI, 1.5 * PI);
    assert!(foot_down(left - 0.05, left + 0.05));
    assert!(foot_down(right - 0.05, right + 0.05));
    // Not as the legs pass each other at 0 and pi, nor in between.
    assert!(!foot_down(2.0 * PI - 0.05, 0.05));
    assert!(!foot_down(PI - 0.05, PI + 0.05));
    assert!(!foot_down(0.5, 0.6));
    assert!(!foot_down(right + 0.1, right + 0.3));
    assert!(!foot_down(1.0, 1.0));
}

#[test]
fn guards_in_boots_are_louder_than_the_thief_and_follow_the_floor() {
    let thief = step_volume(0.6);
    let guard = guard_step_volume(SurfaceKind::Stone);
    assert!((guard - step_volume(0.6 * GUARD_BOOTS)).abs() < 1e-6);
    assert!(guard > thief);
    assert!(guard_step_volume(SurfaceKind::Grass) < guard_step_volume(SurfaceKind::Wood));
    assert!(guard_step_volume(SurfaceKind::Wood) < guard);
}

#[test]
fn a_guard_walking_ten_metres_away_is_still_heard() {
    // Level at the listener in dBFS: the bus level, the step's volume and
    // the distance. -50 dBFS is about where a quiet effect stops being heard.
    let at = |d: f32| STEPS_DB + db(guard_step_volume(SurfaceKind::Stone)) + db(distance_gain(d));
    assert!(at(10.0) > -50.0, "{}", at(10.0));
    assert!(at(20.0) < at(10.0) - 10.0);
    assert!((at(2.0) - at(3.0)).abs() < 1e-4, "full volume up close");
    let grass = STEPS_DB + db(guard_step_volume(SurfaceKind::Grass)) + db(distance_gain(10.0));
    assert!(grass < at(10.0));
}

/// Every check that starts Bevy's audio output runs here, on one thread.
/// The audio library keeps one device list for the whole program, made on
/// the thread that first opens it; on Windows that list stops working when
/// its thread ends, and a later test thread crashed the Windows runner.
#[test]
fn checks_that_open_the_audio_device() {
    synthesized_sounds_reach_the_audio_output();
    expect_panic(
        the_game_plugin_before_bevys_audio_stops_the_start,
        "add Bevy's audio plugin before the game's",
    );
    #[cfg(debug_assertions)]
    expect_panic(
        a_store_made_before_the_plugin_is_refused_when_sound_is_played,
        "a sound store made before the game's AudioPlugin",
    );
}

/// Runs `check` and asserts that it stops with a panic naming `expected`.
fn expect_panic(check: fn(), expected: &str) {
    let err = std::panic::catch_unwind(check).expect_err("the check should stop the start");
    let message = err
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| err.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(message.contains(expected), "{message}");
}

/// The engine with Bevy's own audio output, as a windowed or offscreen run
/// has it.
fn engine_with_audio() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::audio::AudioPlugin::default(),
    ));
    app
}

/// Every system type in `PostUpdate` after one frame.
fn post_update_systems(app: &mut App) -> HashSet<TypeId> {
    app.update();
    app.get_schedule(PostUpdate)
        .unwrap()
        .systems()
        .unwrap()
        .map(|(_, s)| s.system_type())
        .collect()
}

fn synthesized_sounds_reach_the_audio_output() {
    // Bevy plays an `AudioPlayer<T>` only when `T` is registered as an
    // audio source; otherwise every cue is spawned and never heard.
    let mut reference = engine_with_audio();
    reference.add_audio_source::<SynthSound>();
    let needed = post_update_systems(&mut reference);
    drop(reference);
    let mut game = engine_with_audio();
    game.insert_resource(music::MusicSwitch(false))
        .add_plugins(AudioPlugin);
    game.finish();
    let scheduled = post_update_systems(&mut game);
    assert_eq!(needed.difference(&scheduled).count(), 0);
    let bank: usize = synth::Sfx::ALL.iter().map(|s| takes(*s)).sum();
    assert_eq!(game.world().resource::<Assets<SynthSound>>().len(), bank);
}

fn the_game_plugin_before_bevys_audio_stops_the_start() {
    // In this order the sounds would be stored but never played.
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .add_plugins(AudioPlugin)
        .add_plugins(bevy::audio::AudioPlugin::default());
    app.finish();
}

#[cfg(debug_assertions)]
fn a_store_made_before_the_plugin_is_refused_when_sound_is_played() {
    // Registering the audio source replaces the store and its sounds.
    let mut app = engine_with_audio();
    app.init_asset::<SynthSound>();
    app.add_plugins(AudioPlugin);
}

#[test]
fn a_spatial_sound_starts_where_its_cue_is() {
    // Bevy's audio reads the world position; until the transforms are
    // updated it would otherwise sit at the world origin.
    let mut app = audio_app();
    let at = Vec3::new(3.0, 1.5, -7.25);
    app.world_mut().write_message(Cue {
        sfx: synth::Sfx::DoorThud,
        at: Some(at),
        volume: 1.0,
    });
    app.update();
    let mut q = app
        .world_mut()
        .query_filtered::<&GlobalTransform, With<AudioPlayer<SynthSound>>>();
    let placed: Vec<Vec3> = q
        .iter(app.world())
        .map(GlobalTransform::translation)
        .collect();
    assert_eq!(placed, vec![at]);
}

/// The sound effects without the harp, so a test counts only its own sounds.
fn audio_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .insert_resource(music::MusicSwitch(false))
        .add_plugins(AudioPlugin);
    app.finish();
    app.update();
    app
}

fn samples(app: &App, h: &Handle<SynthSound>) -> Vec<f32> {
    app.world()
        .resource::<Assets<SynthSound>>()
        .get(h)
        .unwrap()
        .samples
        .to_vec()
}

#[test]
fn the_bank_holds_every_take_at_its_bus_level() {
    let app = audio_app();
    let bank = app.world().resource::<SoundBank>().clone();
    assert_eq!(bank.clips.len(), synth::Sfx::ALL.len());
    let mut handles = HashSet::new();
    for &sfx in synth::Sfx::ALL {
        let clips = &bank.clips[&sfx];
        assert_eq!(clips.len(), takes(sfx), "{sfx:?}");
        let target = mix::bus_of(sfx).target_db();
        for clip in clips {
            assert!(handles.insert(clip.handle.id()));
            let s = samples(&app, &clip.handle);
            let peak = s.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
            let level = level_db(&s).unwrap() + db(clip.gain);
            assert!(peak * clip.gain <= mix::CEILING + 1e-5, "{sfx:?} clips");
            let at_target = (level - target).abs() < 0.05;
            let at_ceiling = (peak * clip.gain - mix::CEILING).abs() < 1e-4;
            assert!(at_target || at_ceiling, "{sfx:?} at {level} dB");
            assert!(level <= target + 0.05, "{sfx:?} too loud");
        }
    }
}

#[test]
fn played_footsteps_follow_the_owners_order() {
    let app = audio_app();
    let bank = app.world().resource::<SoundBank>();
    let order = [
        SurfaceKind::Carpet,
        SurfaceKind::Grass,
        SurfaceKind::Earth,
        SurfaceKind::Straw,
        SurfaceKind::Wood,
        SurfaceKind::Stone,
        SurfaceKind::Gravel,
    ];
    let played = |surface: SurfaceKind, motion: Motion, crouched: bool| {
        let step = FootstepMessage {
            position: Vec3::ZERO,
            surface,
            motion,
        };
        let stance = if crouched {
            Stance::Crouched
        } else {
            Stance::Standing
        };
        let volume = step_volume(footstep_noise(&step, stance).loudness);
        let clips = &bank.clips[&synth::Sfx::Footstep(floor_of(surface))];
        clips
            .iter()
            .map(|c| level_db(&samples(&app, &c.handle)).unwrap() + db(c.gain * volume))
            .sum::<f32>()
            / clips.len() as f32
    };
    for (motion, crouched) in [
        (Motion::Walking, false),
        (Motion::Sneaking, true),
        (Motion::Running, false),
    ] {
        for pair in order.windows(2) {
            let quiet = played(pair[0], motion, crouched);
            let loud = played(pair[1], motion, crouched);
            assert!(quiet < loud, "{pair:?} {motion:?}: {quiet} vs {loud}");
        }
    }
    let sneak = played(SurfaceKind::Carpet, Motion::Sneaking, true);
    let run = played(SurfaceKind::Gravel, Motion::Running, false);
    assert!(run - sneak > 12.0, "{sneak} {run}");
}

/// Cues sent since the last call, sorted for comparison.
fn cues(app: &mut App) -> Vec<Cue> {
    let mut all: Vec<Cue> = app
        .world_mut()
        .resource_mut::<Messages<Cue>>()
        .drain()
        .collect();
    all.sort_by_key(|c| format!("{:?}{:?}", c.sfx, c.at));
    all
}

fn players(app: &mut App) -> Vec<(Entity, Handle<SynthSound>, PlaybackSettings)> {
    let mut all: Vec<_> = app
        .world_mut()
        .query::<(Entity, &AudioPlayer<SynthSound>, &PlaybackSettings)>()
        .iter(app.world())
        .map(|(e, a, p)| (e, a.0.clone(), *p))
        .collect();
    all.sort_by_key(|p| p.0);
    all
}

/// A step at `x` on `surface` whose board creaks (or not).
fn step_at(surface: SurfaceKind, creaks: bool) -> FootstepMessage {
    let x = (0..10_000)
        .map(|i| i as f32 * 0.05)
        .find(|x| (step_roll(bridge::v3(Vec3::new(*x, 0.0, 0.0))) < BOARD_CREAK_CHANCE) == creaks)
        .unwrap();
    FootstepMessage {
        position: Vec3::new(x, 0.0, 0.0),
        surface,
        motion: Motion::Walking,
    }
}

#[test]
fn requests_steps_landings_and_impacts_become_cues_and_players() {
    let mut app = audio_app();
    let step = step_at(SurfaceKind::Wood, false);
    let landing = LandedMessage {
        position: Vec3::Z,
        impact_speed: 3.0,
        surface: SurfaceKind::Straw,
    };
    let purse = Impact {
        position: Vec3::Y,
        kind: ImpactKind::Item,
        mass_kg: 0.3,
        speed: 4.0,
        surface: SurfaceKind::Stone,
    };
    app.world_mut()
        .write_message(Sfx::at(SoundId::Hiss, Vec3::X));
    app.world_mut().write_message(Sfx::ui(SoundId::Pickup));
    app.world_mut().write_message(step);
    app.world_mut().write_message(landing);
    app.world_mut().write_message(purse);
    app.update();
    let mut expected = vec![
        Cue {
            sfx: synth::Sfx::Hiss,
            at: Some(Vec3::X),
            volume: EFFECT_VOLUME,
        },
        Cue {
            sfx: synth::Sfx::Pickup,
            at: None,
            volume: EFFECT_VOLUME,
        },
        Cue {
            sfx: synth::Sfx::Footstep(Floor::Wood),
            at: Some(step.position),
            volume: step_volume(0.45),
        },
        Cue {
            sfx: synth::Sfx::Landing(Floor::Straw),
            at: Some(Vec3::Z),
            volume: step_volume(landing_noise(&landing).loudness),
        },
        Cue {
            sfx: synth::Sfx::Drop(Floor::Stone),
            at: Some(Vec3::Y),
            volume: mix::impact_volume(purse.loudness()),
        },
    ];
    expected.sort_by_key(|c| format!("{:?}{:?}", c.sfx, c.at));
    assert_eq!(cues(&mut app), expected);
    let bank = app.world().resource::<SoundBank>().clone();
    let played = players(&mut app);
    assert_eq!(played.len(), expected.len());
    for (_, handle, settings) in played {
        let (sfx, clip) = bank
            .clips
            .iter()
            .find_map(|(sfx, clips)| clips.iter().find(|c| c.handle == handle).map(|c| (*sfx, c)))
            .unwrap();
        let cue = expected.iter().find(|c| c.sfx == sfx).unwrap();
        assert_eq!(settings.spatial, cue.at.is_some(), "{sfx:?}");
        let scale = settings.spatial_scale.map(|s| s.0);
        assert_eq!(scale, cue.at.map(|_| Vec3::splat(mix::WORLD_SCALE)));
        assert!((SPEED_RANGE[0]..SPEED_RANGE[1]).contains(&settings.speed));
        let Volume::Linear(v) = settings.volume else {
            panic!("linear volume expected");
        };
        let full = clip.gain * cue.volume;
        assert!(
            v >= full * LEVEL_RANGE[0] - 1e-6 && v <= full,
            "{sfx:?} {v} {full}"
        );
    }
}

#[test]
fn creaky_boards_add_a_creak_and_body_and_meat_sound_their_part() {
    let mut app = audio_app();
    let creaky = step_at(SurfaceKind::Wood, true);
    app.world_mut().write_message(creaky);
    app.world_mut()
        .write_message(Impact::body(Vec3::X, 3.0, SurfaceKind::Wood));
    app.world_mut().write_message(Impact {
        kind: ImpactKind::Meat,
        mass_kg: 0.5,
        ..Impact::body(Vec3::Y, 3.0, SurfaceKind::Grass)
    });
    app.update();
    let sent = cues(&mut app);
    let sfx: Vec<synth::Sfx> = sent.iter().map(|c| c.sfx).collect();
    assert_eq!(
        sfx,
        vec![
            synth::Sfx::BoardCreak,
            synth::Sfx::BodyDrop,
            synth::Sfx::Footstep(Floor::Wood),
            synth::Sfx::MeatSlap,
        ]
    );
    let creak = sent[0];
    assert_eq!(creak.at, Some(creaky.position));
    assert!((creak.volume - step_volume(rr_core::stealth::BOARD_CREAK_LOUDNESS)).abs() < 1e-6);
}

#[test]
fn steps_through_a_bush_rustle_the_leaves() {
    use crate::level::FoliageCover;
    use crate::player::motor::Motion;
    use rr_core::foliage::{BushSize, Plant};
    let mut app = audio_app();
    let cover = Plant::bush(BushSize::Small, 0.0, 0.0, 0.0).cover().unwrap();
    app.world_mut().spawn(FoliageCover(cover));
    let inside = FootstepMessage {
        position: Vec3::new(0.2, 0.0, 0.1),
        surface: SurfaceKind::Grass,
        motion: Motion::Walking,
    };
    app.world_mut().write_message(inside);
    app.update();
    let sent = cues(&mut app);
    let sfx: Vec<synth::Sfx> = sent.iter().map(|c| c.sfx).collect();
    assert_eq!(
        sfx,
        vec![synth::Sfx::Footstep(Floor::Grass), synth::Sfx::Rustle]
    );
    let rustle = sent[1];
    assert_eq!(rustle.at, Some(inside.position));
    assert!((rustle.volume - step_volume(rr_core::foliage::RUSTLE_LOUDNESS)).abs() < 1e-6);
    let outside = FootstepMessage {
        position: Vec3::new(3.0, 0.0, 0.0),
        ..inside
    };
    app.world_mut().write_message(outside);
    app.update();
    let sfx: Vec<synth::Sfx> = cues(&mut app).iter().map(|c| c.sfx).collect();
    assert_eq!(sfx, vec![synth::Sfx::Footstep(Floor::Grass)]);
}

#[test]
fn crouching_makes_the_players_steps_quieter() {
    let mut app = audio_app();
    let step = step_at(SurfaceKind::Stone, false);
    app.world_mut().write_message(step);
    app.update();
    let standing = cues(&mut app)[0].volume;
    let mut state = PlayerState::default();
    state.body.stance = crate::player::motor::Stance::Crouching;
    app.insert_resource(state);
    app.world_mut().write_message(step);
    app.update();
    let crouched = cues(&mut app)[0].volume;
    assert!((standing - step_volume(0.6)).abs() < 1e-6);
    assert!((crouched - step_volume(0.3)).abs() < 1e-6, "{crouched}");
}

fn world_with(surface: SurfaceKind) -> StaticWorld {
    StaticWorld {
        zones: vec![ZoneSpec {
            surface,
            bounds: Aabb::from_center(Vec3::ZERO, Vec3::new(10.0, 3.0, 10.0)),
        }],
        ..default()
    }
}

#[test]
fn arrows_sound_like_the_floor_they_hit() {
    let mut app = audio_app();
    app.world_mut()
        .write_message(Sfx::at(SoundId::ArrowImpact, Vec3::ZERO));
    app.update();
    assert_eq!(
        cues(&mut app)[0].sfx,
        synth::Sfx::ArrowImpactStraw,
        "earth outside any level"
    );
    for (surface, expected) in [
        (SurfaceKind::Stone, synth::Sfx::ArrowImpactStone),
        (SurfaceKind::Wood, synth::Sfx::ArrowImpactWood),
        (SurfaceKind::Straw, synth::Sfx::ArrowImpactStraw),
    ] {
        app.insert_resource(world_with(surface));
        app.world_mut()
            .write_message(Sfx::at(SoundId::ArrowImpact, Vec3::new(1.0, 0.5, 1.0)));
        app.update();
        assert_eq!(cues(&mut app)[0].sfx, expected, "{surface:?}");
    }
    // A request without a place has no floor: it keeps its plain recipe.
    app.world_mut().write_message(Sfx::ui(SoundId::ArrowImpact));
    app.update();
    assert_eq!(cues(&mut app)[0].sfx, synth::Sfx::ArrowImpactWood);
}

#[test]
fn walking_guards_step_on_every_footfall_but_carried_ones_do_not() {
    let mut app = audio_app();
    app.insert_resource(world_with(SurfaceKind::Stone));
    let at = Vec3::new(2.0, 0.0, -3.0);
    let walk = |phase, stride| GuardWalk {
        phase,
        stride,
        ..default()
    };
    let g = app
        .world_mut()
        .spawn((Transform::from_translation(at), walk(4.6, 1.0)))
        .id();
    let carried = app
        .world_mut()
        .spawn((Transform::default(), walk(4.6, 1.0), Carried))
        .id();
    app.update();
    assert_eq!(cues(&mut app).len(), 0, "first sight is no footfall");
    for e in [g, carried] {
        app.world_mut().get_mut::<GuardWalk>(e).unwrap().phase = 4.8;
    }
    app.update();
    assert_eq!(
        cues(&mut app),
        vec![Cue {
            sfx: synth::Sfx::Footstep(Floor::Stone),
            at: Some(at),
            volume: guard_step_volume(SurfaceKind::Stone),
        }]
    );
    // Mid-stride: nothing. Barely moving: nothing.
    app.world_mut().get_mut::<GuardWalk>(g).unwrap().phase = 4.0;
    app.update();
    assert_eq!(cues(&mut app).len(), 0);
    *app.world_mut().get_mut::<GuardWalk>(g).unwrap() = walk(0.1, 0.1);
    app.update();
    assert_eq!(cues(&mut app).len(), 0);
    app.world_mut().despawn(g);
    app.update();
    assert_eq!(app.world().resource::<GuardPhases>().0.len(), 0);
}

#[test]
fn a_peg_goes_tock_on_hard_floors_and_steps_on_soft_ones() {
    for floor in Floor::ALL {
        let hard = matches!(floor, Floor::Wood | Floor::Stone | Floor::Cobble);
        assert_eq!(tocks_on(floor), hard, "{floor:?}");
    }
    let stone = SurfaceKind::Stone;
    let tock = (synth::Sfx::PegTock, peg_tock_volume(stone));
    let step = (synth::Sfx::Footstep(Floor::Stone), guard_step_volume(stone));
    assert_eq!(guard_footfall(stone, Side::Right, Some(Side::Right)), tock);
    assert_eq!(guard_footfall(stone, Side::Left, Some(Side::Right)), step);
    assert_eq!(guard_footfall(stone, Side::Left, None), step);
    let grass = SurfaceKind::Grass;
    assert_eq!(
        guard_footfall(grass, Side::Left, Some(Side::Left)),
        (synth::Sfx::Footstep(Floor::Grass), guard_step_volume(grass))
    );
    // Iron on stone is louder than a boot; both follow the floor.
    assert!((peg_tock_volume(stone) - step_volume(0.6 * PEG_TOCK)).abs() < 1e-6);
    assert!(peg_tock_volume(stone) > guard_step_volume(stone));
    assert!(peg_tock_volume(SurfaceKind::Wood) < peg_tock_volume(stone));
}

#[test]
fn a_peg_legged_guard_tocks_on_every_other_footfall() {
    let mut app = audio_app();
    app.insert_resource(world_with(SurfaceKind::Stone));
    let info = GuardInfo {
        name: "Pegleg".to_string(),
        voice: crate::hud::VoiceId::Sergeant,
        body: crate::guards::model::OTTOKAR,
        peg: Some(rr_core::ai::peg::PegSide::Right),
    };
    let walk = |phase| GuardWalk {
        phase,
        stride: 1.0,
        ..default()
    };
    let g = app
        .world_mut()
        .spawn((Transform::default(), walk(4.6), info))
        .id();
    app.update();
    let mut heard = Vec::new();
    // At 3 pi / 2 the right foot (the peg) lands, at pi / 2 the left.
    for phase in [4.8, 1.4, 1.7, 4.6, 4.8] {
        app.world_mut().get_mut::<GuardWalk>(g).unwrap().phase = phase;
        app.update();
        heard.extend(cues(&mut app).into_iter().map(|c| c.sfx));
    }
    assert_eq!(
        heard,
        [
            synth::Sfx::PegTock,
            synth::Sfx::Footstep(Floor::Stone),
            synth::Sfx::PegTock
        ]
    );
}

/// Footfalls of a guard walking on stone for `seconds` at 60 frames per
/// second: when each came, and what it sounded like. The walk cycle moves
/// as in `guard_move`, and a footfall is cued as in `cue_guard_steps`.
fn footfalls(peg: Option<Side>, seconds: f32) -> Vec<(f32, synth::Sfx)> {
    let dt = 1.0 / 60.0;
    let speed = 1.4;
    let mut phase = 0.3;
    let mut heard = Vec::new();
    for frame in 1..=(seconds / dt) as usize {
        let before = phase;
        phase = crate::guards::model::advance_phase(phase, speed, dt, peg);
        if foot_down(before, phase) {
            let (sfx, _) = guard_footfall(SurfaceKind::Stone, planted(phase), peg);
            heard.push((frame as f32 * dt, sfx));
        }
    }
    heard
}

/// The gaps after a tock and after a step, averaged over a walk.
fn gaps_after(heard: &[(f32, synth::Sfx)]) -> (f32, f32) {
    let mut after_tock = Vec::new();
    let mut after_step = Vec::new();
    for pair in heard.windows(2) {
        let gap = pair[1].0 - pair[0].0;
        if pair[0].1 == synth::Sfx::PegTock {
            after_tock.push(gap);
        } else {
            after_step.push(gap);
        }
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    (mean(&after_tock), mean(&after_step))
}

#[test]
fn a_peg_leg_is_heard_as_a_quick_tock_step_and_a_long_wait() {
    // The peg is hurried over, so its tock is followed closely by the good
    // foot's step, and the good leg is lingered on until the next tock.
    let step = synth::Sfx::Footstep(Floor::Stone);
    for peg in Side::BOTH {
        let heard = footfalls(Some(peg), 20.0);
        assert!(heard.len() > 20, "{peg:?}: {}", heard.len());
        for pair in heard.windows(2) {
            assert_ne!(pair[0].1, pair[1].1, "{peg:?}: tock and step take turns");
        }
        let (after_tock, after_step) = gaps_after(&heard);
        // In walk-cycle time the peg carries for 4 atan(sqrt((1 - L) / (1 + L)))
        // of the 2 pi; the good leg the rest (about 2.21 against 4.07).
        let l = crate::guards::model::LIMP;
        let on_peg = 4.0 * ((1.0 - l) / (1.0 + l)).sqrt().atan();
        let want = (std::f32::consts::TAU - on_peg) / on_peg;
        let ratio = after_step / after_tock;
        assert!(
            (ratio - want).abs() < 0.05,
            "{peg:?}: {after_tock} {after_step} {ratio} {want}"
        );
        assert!(ratio > 1.8, "{peg:?}: {ratio}");
    }
    // Two good legs: even steps, and no tock.
    let even = footfalls(None, 20.0);
    assert!(even.iter().all(|(_, sfx)| *sfx == step));
    let gaps: Vec<f32> = even.windows(2).map(|p| p[1].0 - p[0].0).collect();
    let (lo, hi) = (
        gaps.iter().copied().fold(f32::INFINITY, f32::min),
        gaps.iter().copied().fold(0.0, f32::max),
    );
    assert!(hi - lo < 0.02, "{lo} {hi}");
}

#[test]
fn a_guard_outside_any_level_walks_on_earth() {
    let mut app = audio_app();
    let g = app
        .world_mut()
        .spawn((
            Transform::default(),
            GuardWalk {
                phase: 4.6,
                stride: 0.8,
                ..default()
            },
        ))
        .id();
    app.update();
    app.world_mut().get_mut::<GuardWalk>(g).unwrap().phase = 4.8;
    app.update();
    assert_eq!(cues(&mut app)[0].sfx, synth::Sfx::Footstep(Floor::Earth));
}

#[test]
fn a_door_that_swings_shut_slams_once() {
    let mut app = audio_app();
    let hinge = Vec3::new(4.0, 0.0, 1.0);
    let spec = DoorSpec {
        id: "test_door".to_string(),
        hinge,
        width: 1.0,
        height: 2.0,
        thickness: 0.1,
        open_angle: 1.5,
    };
    let door = app
        .world_mut()
        .spawn(Door {
            spec,
            open: true,
            t: 0.0,
        })
        .id();
    app.update();
    // Opening makes no slam.
    app.world_mut().get_mut::<Door>(door).unwrap().t = 0.5;
    app.update();
    assert_eq!(cues(&mut app).len(), 0);
    // Swinging back part of the way makes no slam either.
    app.world_mut().get_mut::<Door>(door).unwrap().t = 0.2;
    app.update();
    assert_eq!(cues(&mut app).len(), 0);
    app.world_mut().get_mut::<Door>(door).unwrap().t = 0.0;
    app.update();
    assert_eq!(
        cues(&mut app),
        vec![Cue {
            sfx: synth::Sfx::DoorThud,
            at: Some(hinge),
            volume: DOOR_SLAM_VOLUME,
        }]
    );
    app.update();
    assert_eq!(cues(&mut app).len(), 0);
    app.world_mut().despawn(door);
    app.update();
    assert_eq!(app.world().resource::<DoorSwings>().0.len(), 0);
}

#[test]
fn fight_sounds_play_where_they_happen_with_a_fresh_take_each_time() {
    // Three guards grunt in turn: the bank's three takes come round without
    // two in a row, each in the world at his mouth; the thud plays in the
    // player's head; the whoosh and the clang play where the blades are.
    let mut app = audio_app();
    let bank = app.world().resource::<SoundBank>().clone();
    let guard = Vec3::new(1.0, 0.0, 2.0);
    let player = Vec3::new(1.0, 0.0, 3.0);
    let mut known: HashSet<Entity> = players(&mut app).into_iter().map(|p| p.0).collect();
    let mut grunts = Vec::new();
    for _ in 0..6 {
        app.world_mut()
            .write_message(crate::sfx::guard_grunt(guard));
        app.update();
        let new: Vec<_> = players(&mut app)
            .into_iter()
            .filter(|p| known.insert(p.0))
            .collect();
        assert_eq!(new.len(), 1);
        grunts.push(new[0].clone());
    }
    let takes_heard: HashSet<_> = grunts.iter().map(|g| g.1.id()).collect();
    assert_eq!(takes_heard.len(), takes(synth::Sfx::GuardGrunt));
    for pair in grunts.windows(2) {
        assert_ne!(pair[0].1, pair[1].1, "the same grunt twice in a row");
    }
    for (_, handle, settings) in &grunts {
        assert!(
            bank.clips[&synth::Sfx::GuardGrunt]
                .iter()
                .any(|c| c.handle == *handle)
        );
        assert!(settings.spatial);
        assert!((SPEED_RANGE[0]..SPEED_RANGE[1]).contains(&settings.speed));
    }
    let speeds: HashSet<u32> = grunts.iter().map(|g| g.2.speed.to_bits()).collect();
    assert!(speeds.len() > 1, "every grunt at the same pitch");
    let grunt_at = app
        .world_mut()
        .query::<(&AudioPlayer<SynthSound>, &Transform)>()
        .iter(app.world())
        .find(|(a, _)| a.0 == grunts[0].1)
        .map(|(_, t)| t.translation);
    assert_eq!(grunt_at, crate::sfx::guard_grunt(guard).at);
    cues(&mut app);
    for request in [
        crate::sfx::guard_whoosh(guard, player),
        crate::sfx::player_thud(),
        crate::sfx::steel_clang(guard, player),
    ] {
        app.world_mut().write_message(request);
        app.update();
        let cue = cues(&mut app);
        assert_eq!(
            cue,
            vec![Cue {
                sfx: recipe(request.sound),
                at: request.at,
                volume: EFFECT_VOLUME,
            }]
        );
        let new: Vec<_> = players(&mut app)
            .into_iter()
            .filter(|p| known.insert(p.0))
            .collect();
        assert_eq!(new.len(), 1, "{:?}", request.sound);
        assert_eq!(
            new[0].2.spatial,
            request.at.is_some(),
            "{:?}",
            request.sound
        );
        let clips = &bank.clips[&recipe(request.sound)];
        assert!(clips.iter().any(|c| c.handle == new[0].1));
    }
}

#[test]
fn the_audio_plugin_plays_the_sounds_of_a_guards_blow() {
    // The plugin itself reads the fight events: a wind-up grunts at the
    // guard's mouth and a hit thuds in the player's head, in that frame.
    let mut app = audio_app();
    let feet = Vec3::new(3.0, 0.0, -2.0);
    let g = app
        .world_mut()
        .spawn((
            crate::guards::GuardBrain(rr_core::ai::Guard::new(
                rr_core::ai::GuardId(5),
                rr_core::math::V3::new(3.0, 1.7, -2.0),
                vec![],
                1,
            )),
            Transform::from_translation(feet),
        ))
        .id();
    cues(&mut app);
    for (event, request) in [
        (
            crate::guards::GuardEvent::WindUp(g),
            crate::sfx::guard_grunt(feet),
        ),
        (crate::guards::GuardEvent::Hit(g), crate::sfx::player_thud()),
    ] {
        app.world_mut().write_message(event);
        app.update();
        assert_eq!(
            cues(&mut app),
            vec![Cue {
                sfx: recipe(request.sound),
                at: request.at,
                volume: EFFECT_VOLUME,
            }],
            "{event:?}"
        );
    }
}

#[test]
fn the_same_take_never_plays_twice_in_a_row() {
    let mut app = audio_app();
    let mut seen = HashSet::new();
    let mut last: Option<Handle<SynthSound>> = None;
    let mut known: HashSet<Entity> = players(&mut app).into_iter().map(|p| p.0).collect();
    for i in 0..24 {
        app.world_mut().write_message(FootstepMessage {
            position: Vec3::new(i as f32, 0.0, 0.0),
            surface: SurfaceKind::Gravel,
            motion: Motion::Walking,
        });
        app.update();
        let new: Vec<_> = players(&mut app)
            .into_iter()
            .filter(|p| known.insert(p.0))
            .collect();
        assert_eq!(new.len(), 1);
        let handle = new[0].1.clone();
        assert_ne!(Some(&handle), last.as_ref(), "step {i}");
        seen.insert(handle.id());
        last = Some(handle);
    }
    assert_eq!(seen.len(), takes(synth::Sfx::Footstep(Floor::Gravel)));
}

#[test]
fn voices_play_at_the_voice_level_and_captions_stay_silent() {
    let mut app = audio_app();
    app.world_mut()
        .write_message(LineStarted(SubtitleLine::mentor("Hello, apprentice!", 2.0)));
    app.world_mut().write_message(LineStarted(SubtitleLine::new(
        "Sign",
        "No entry.",
        2.0,
        VoiceId::Caption,
    )));
    app.update();
    let played = players(&mut app);
    assert_eq!(played.len(), 1);
    let (_, handle, settings) = &played[0];
    assert!(!settings.spatial);
    let s = samples(&app, handle);
    let Volume::Linear(v) = settings.volume else {
        panic!("linear volume expected");
    };
    assert!((v - mix::gain_to(&s, mix::VOICE_DB)).abs() < 1e-6);
    assert!((level_db(&s).unwrap() + db(v) - mix::VOICE_DB).abs() < 0.05);
    let count = app.world().resource::<Assets<SynthSound>>().len();
    let bank: usize = synth::Sfx::ALL.iter().map(|s| takes(*s)).sum();
    assert_eq!(count, bank + 1);
}

#[test]
fn one_shot_sounds_end_without_a_sound_device() {
    // Headless: no Bevy audio, so no sink ever despawns a finished sound.
    let mut app = audio_app();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(50),
    ));
    app.world_mut().write_message(Cue {
        sfx: synth::Sfx::MenuKnock,
        at: None,
        volume: 1.0,
    });
    app.world_mut()
        .write_message(LineStarted(SubtitleLine::mentor("Hello, apprentice!", 2.0)));
    app.update();
    let bank: usize = synth::Sfx::ALL.iter().map(|s| takes(*s)).sum();
    let store = |app: &App| app.world().resource::<Assets<SynthSound>>().len();
    assert_eq!(store(&app), bank + 1, "the spoken line is stored");
    let played = players(&mut app);
    assert_eq!(played.len(), 2);
    let longest = played
        .iter()
        .map(|(_, h, s)| {
            let sound = app.world().resource::<Assets<SynthSound>>().get(h).unwrap();
            sound.samples.len() as f32 / sound.sample_rate as f32 / s.speed
        })
        .fold(0.0, f32::max);
    // The copied handles would keep the spoken line alive.
    drop(played);
    assert!(longest > 0.5, "{longest}");
    // Still there while the longer one plays.
    let frames = |seconds: f32| (seconds / 0.05) as usize;
    run_frames(&mut app, frames(longest * 0.9));
    assert_eq!(players(&mut app).len(), 1);
    // Gone, with the spoken line's samples, soon after the end (the timer
    // starts after the first updates).
    let start = usize::from(SOUND_START_UPDATES);
    run_frames(
        &mut app,
        frames(longest * 0.1 + SOUND_TAIL_SECONDS) + 4 + start,
    );
    assert_eq!(players(&mut app).len(), 0);
    assert_eq!(store(&app), bank, "the spoken line is freed");
    assert_eq!(
        *app.world().resource::<SoundLog>(),
        SoundLog {
            timer_removed: 2,
            spoken: 1
        }
    );
}

fn run_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

#[test]
fn a_long_frame_after_the_spawn_does_not_cut_a_sound() {
    // A sound spawned at the end of one frame starts playing on a device
    // only in the next frame's PostUpdate. Long frames before that (a
    // level being built) must not count as time it has played.
    let mut app = audio_app();
    let step = |app: &mut App, millis: u64| {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(millis),
        ));
        app.update();
    };
    app.world_mut().write_message(Cue {
        sfx: synth::Sfx::MenuKnock,
        at: None,
        volume: 1.0,
    });
    step(&mut app, 10);
    let played = players(&mut app);
    assert_eq!(played.len(), 1);
    let (_, handle, settings) = &played[0];
    let sound = app
        .world()
        .resource::<Assets<SynthSound>>()
        .get(handle)
        .unwrap();
    let length = sound.seconds() / settings.speed;
    assert!(length < 1.0, "a short sound: {length}");
    // Two long frames: the one before the sink starts and
    // the one in which it starts.
    step(&mut app, 1_300);
    assert_eq!(
        app.world().resource::<Time<Real>>().delta(),
        std::time::Duration::from_millis(1_300)
    );
    assert_eq!(players(&mut app).len(), 1, "cut on the first long frame");
    step(&mut app, 1_300);
    assert_eq!(players(&mut app).len(), 1, "cut before it could play");
    // Then it lives its length and the tail, counted from there.
    let frames = ((length + SOUND_TAIL_SECONDS) / 0.01).floor() as usize;
    for _ in 0..frames {
        step(&mut app, 10);
    }
    assert_eq!(players(&mut app).len(), 1, "cut before its end and tail");
    assert_eq!(app.world().resource::<SoundLog>().timer_removed, 0);
    for _ in 0..3 {
        step(&mut app, 10);
    }
    assert_eq!(players(&mut app).len(), 0, "kept after its end and tail");
    assert_eq!(app.world().resource::<SoundLog>().timer_removed, 1);
}

/// One long update of `millis` real milliseconds.
fn long_update(app: &mut App, millis: u64) {
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(millis),
    ));
    app.update();
}

/// Plays `sfx` (spatial when `at` is given), gives the new sound a real
/// sink made without a device, and returns it with its timer.
fn cue_with_a_sink(app: &mut App, sfx: synth::Sfx, at: Option<Vec3>) -> (Entity, SoundLife) {
    app.world_mut().write_message(Cue {
        sfx,
        at,
        volume: 1.0,
    });
    app.update();
    let [(entity, _, settings)] = players(app).try_into().unwrap();
    assert_eq!(settings.spatial, at.is_some());
    let mut sound = app.world_mut().entity_mut(entity);
    if at.is_some() {
        let (mixer, _output) = rodio::mixer::mixer(
            std::num::NonZero::new(2).unwrap(),
            std::num::NonZero::new(44_100).unwrap(),
        );
        let player = rodio::SpatialPlayer::connect_new(
            &mixer,
            [0.0, 0.0, 0.0],
            [-0.1, 0.0, 0.0],
            [0.1, 0.0, 0.0],
        );
        sound.insert(SpatialAudioSink::new(player));
    } else {
        sound.insert(AudioSink::new(rodio::Player::new().0));
    }
    let life = *app.world().get::<SoundLife>(entity).unwrap();
    (entity, life)
}

/// Runs long updates well past the timer's limit and checks that the
/// sound with a sink is still there, untouched by the timer.
fn outlives_the_timer(app: &mut App, entity: Entity, life: SoundLife, name: &str) {
    assert!(life.seconds < 1.3, "the update outlasts the clip and tail");
    for _ in 0..usize::from(SOUND_START_UPDATES) + 2 {
        long_update(app, 1_300);
        assert!(app.world().resource::<Time<Real>>().delta_secs() >= 1.3);
    }
    assert_eq!(
        app.world().get::<Name>(entity).map(Name::as_str),
        Some(name),
        "the timer cut a sound with a sink"
    );
    assert_eq!(app.world().get::<SoundLife>(entity), Some(&life));
    assert_eq!(app.world().resource::<SoundLog>().timer_removed, 0);
}

#[test]
fn the_timer_leaves_a_plain_sound_with_a_sink_to_bevy() {
    let mut app = audio_app();
    let (entity, life) = cue_with_a_sink(&mut app, synth::Sfx::MenuKnock, None);
    outlives_the_timer(&mut app, entity, life, "MenuKnock");
}

#[test]
fn the_timer_leaves_a_spatial_sound_with_a_sink_to_bevy() {
    let mut app = audio_app();
    let at = Some(Vec3::new(2.0, 1.0, -3.0));
    let (entity, life) = cue_with_a_sink(&mut app, synth::Sfx::DoorThud, at);
    outlives_the_timer(&mut app, entity, life, "DoorThud");
}

#[test]
fn a_spoken_line_is_counted_and_named_by_its_first_words() {
    let mut app = audio_app();
    app.world_mut()
        .write_message(LineStarted(SubtitleLine::mentor(
            "Gently, apprentice: a lock is a question, not a quarrel.",
            2.0,
        )));
    app.update();
    assert_eq!(app.world().resource::<SoundLog>().spoken, 1);
    let mut names = app.world_mut().query::<&Name>();
    let names: Vec<String> = names.iter(app.world()).map(ToString::to_string).collect();
    assert_eq!(names.len(), 1);
    assert!(
        names[0].ends_with(": Gently, apprentice: a lock is a"),
        "{names:?}"
    );
}

#[test]
fn first_words_keep_whole_words_and_letters() {
    assert_eq!(
        first_words("  Grüß   Gott,\tmein Herr  ", 6),
        "Grüß Gott, mein Herr"
    );
    assert_eq!(first_words("Ça va? 🙂 oui, très bien.", 3), "Ça va? 🙂");
    assert_eq!(first_words("", 6), "");
    assert_eq!(first_words("one two", 0), "");
}

#[test]
fn the_plugin_reuses_an_existing_sound_store() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .insert_resource(music::MusicSwitch(false))
        .init_asset::<SynthSound>();
    let early = app
        .world_mut()
        .resource_mut::<Assets<SynthSound>>()
        .add(SynthSound::from_pcm(&synth(synth::Sfx::MenuKnock, 1)));
    app.add_plugins(AudioPlugin);
    app.update();
    let sounds = app.world().resource::<Assets<SynthSound>>();
    assert!(sounds.get(&early).is_some());
    let bank: usize = synth::Sfx::ALL.iter().map(|s| takes(*s)).sum();
    assert_eq!(sounds.len(), bank + 1);
}

#[test]
fn cues_without_a_bank_or_a_take_are_skipped() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<SynthSound>()
        .init_resource::<Shuffle>()
        .add_message::<Cue>()
        .add_systems(Update, play_cues);
    let cue = Cue {
        sfx: synth::Sfx::DoorThud,
        at: None,
        volume: 1.0,
    };
    app.world_mut().write_message(cue);
    app.update();
    assert_eq!(players(&mut app).len(), 0);
    app.insert_resource(SoundBank::default());
    app.world_mut().write_message(cue);
    app.update();
    assert_eq!(players(&mut app).len(), 0);
}

#[test]
fn every_menu_sound_has_its_own_tavern_recipe_on_the_ui_bus() {
    // WISH-016: a wood knock to move, a parchment rustle to turn a page, a
    // coin clink to choose and a soft thud to go back.
    assert_eq!(menu_recipe(MenuSound::Move), synth::Sfx::MenuKnock);
    assert_eq!(menu_recipe(MenuSound::Page), synth::Sfx::MenuPage);
    assert_eq!(menu_recipe(MenuSound::Confirm), synth::Sfx::MenuCoin);
    assert_eq!(menu_recipe(MenuSound::Back), synth::Sfx::MenuBack);
    let recipes: HashSet<synth::Sfx> = MenuSound::ALL.iter().map(|s| menu_recipe(*s)).collect();
    assert_eq!(recipes.len(), MenuSound::ALL.len());
    for sfx in recipes {
        assert_eq!(mix::bus_of(sfx), mix::Bus::Ui, "{sfx:?}");
        assert!(synth::Sfx::ALL.contains(&sfx), "{sfx:?} is in the bank");
    }
}

#[test]
fn a_menu_sound_plays_in_the_head_at_the_ui_level() {
    let mut app = audio_app();
    for sound in MenuSound::ALL {
        app.world_mut().write_message(sound);
        app.update();
        let played = players(&mut app);
        let (e, handle, settings) = played.last().unwrap().clone();
        assert!(!settings.spatial, "{sound:?}");
        let Volume::Linear(v) = settings.volume else {
            panic!("linear volume expected");
        };
        let level = level_db(&samples(&app, &handle)).unwrap() + db(v);
        // Shuffled takes vary by up to 1.5 dB below the bus level.
        assert!(level <= mix::UI_DB + 0.05, "{sound:?} at {level}");
        assert!(level > mix::UI_DB - 2.0, "{sound:?} at {level}");
        app.world_mut().despawn(e);
    }
}
