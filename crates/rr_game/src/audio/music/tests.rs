// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::audio::mix::{STEPS_DB, db, distance_gain, level_db};
use crate::audio::synth::SAMPLE_RATE;
use crate::audio::{AudioPlugin, Cue, SoundLife, guard_step_volume};
use crate::flow::{FlowRequest, StartInMenu};
use crate::level::blueprint::SurfaceKind;
use crate::stealth::Noise;
use bevy::audio::{Decodable, Source};
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::{Guard, GuardId};
use rr_core::animal::{Animal, AnimalId, CatState};
use rr_core::campaign::MissionId;
use rr_core::math::V3;
use std::time::{Duration, Instant};

/// One update of the test clock in milliseconds.
const STEP_MS: u64 = 100;

/// A score of two short tones, so a test need not wait for the harp.
fn tones() -> &'static OnceLock<Score> {
    let pcm = Pcm {
        sample_rate: SAMPLE_RATE,
        samples: (0..2_205).map(|i| (i as f32 * 0.1).sin()).collect(),
    };
    Box::leak(Box::new(OnceLock::from(
        Music::ALL.map(|m| Take::new(m, &pcm)),
    )))
}

/// An app with the sound plugins only, on `screen`, with the score `source`.
fn app_with(screen: Screen, source: &'static OnceLock<Score>, on: bool) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            STEP_MS,
        )))
        .insert_resource(screen)
        .insert_resource(MusicSource(source))
        .insert_resource(MusicSwitch(on))
        .add_message::<Noise>()
        .add_plugins(AudioPlugin);
    app.finish();
    app
}

/// An app with short tones for a score.
fn app(screen: Screen) -> App {
    app_with(screen, tones(), true)
}

/// Runs `millis` of the test clock.
fn pass(app: &mut App, millis: u64) {
    for _ in 0..millis / STEP_MS {
        app.update();
    }
}

fn level(app: &App) -> MusicLevel {
    *app.world().resource::<MusicLevel>()
}

/// The loops that exist now.
fn playing(app: &mut App) -> Vec<Music> {
    let mut q = app.world_mut().query::<&Music>();
    q.iter(app.world()).copied().collect()
}

/// A guard in `state`.
fn guard(app: &mut App, state: AwarenessState) -> Entity {
    let mut brain = Guard::new(GuardId(1), V3::ZERO, vec![], 1);
    brain.state = state;
    app.world_mut().spawn(GuardBrain(brain)).id()
}

/// A dog or cat in `state`.
fn animal(app: &mut App, state: AnimalState) -> Entity {
    let mut brain = Animal::dog(AnimalId(1), "Biscuit", V3::ZERO, 1);
    brain.state = state;
    app.world_mut().spawn(AnimalBrain(brain)).id()
}

#[test]
fn the_tune_plays_in_the_menu_and_the_briefing() {
    for screen in [Screen::MainMenu, Screen::Briefing(MissionId::Tutorial)] {
        let mut app = app(screen);
        pass(&mut app, 200);
        assert!(app.world().contains_resource::<MusicRendering>());
        assert_eq!(playing(&mut app), [Music::Tune], "{screen:?}");
        assert!(level(&app).fade(Music::Tune).now < 0.5, "it fades in");
        pass(&mut app, 2_000);
        assert_eq!(level(&app).fade(Music::Tune).now, 1.0);
        assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
        let mut q = app
            .world_mut()
            .query_filtered::<(&PlaybackSettings, Has<SoundLife>), With<Music>>();
        let (settings, timed) = q.single(app.world()).unwrap();
        assert!(matches!(settings.mode, bevy::audio::PlaybackMode::Loop));
        assert!(!settings.spatial, "it plays in the player's head");
        assert!(!timed, "no timer ends the music");
    }
}

#[test]
fn a_job_start_silences_the_tune_within_two_seconds() {
    let mut app = app(Screen::MainMenu);
    pass(&mut app, 3_000);
    app.insert_resource(Screen::Game);
    pass(&mut app, 500);
    let half_way = level(&app).fade(Music::Tune).now;
    assert!((0.5..0.8).contains(&half_way), "no hard cut: {half_way}");
    pass(&mut app, 1_500);
    assert_eq!(level(&app).fade(Music::Tune), Fade::default());
    assert_eq!(playing(&mut app), [Music::Phrases]);
    // Back in the menu the tune starts again and is up within two seconds.
    app.insert_resource(Screen::MainMenu);
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Tune).now, 1.0);
    assert_eq!(playing(&mut app), [Music::Tune]);
}

#[test]
fn one_slow_frame_does_not_cut_the_tune() {
    let mut app = app(Screen::MainMenu);
    pass(&mut app, 3_000);
    app.insert_resource(Screen::Game);
    // A job start that takes two seconds, in one frame.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
    app.update();
    let after = level(&app).fade(Music::Tune).now;
    assert!((after - (1.0 - 0.1 / FADE_SECS)).abs() < 1e-6, "{after}");
    // Normal frames then fade it out in the time that is left.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        STEP_MS,
    )));
    pass(&mut app, 1_400);
    assert!(level(&app).fade(Music::Tune).now > 0.0);
    pass(&mut app, 100);
    assert_eq!(level(&app).fade(Music::Tune), Fade::default());
}

#[test]
fn a_job_that_loads_for_half_a_second_still_silences_the_tune_within_two_seconds() {
    let mut app = app(Screen::MainMenu);
    pass(&mut app, 3_000);
    app.insert_resource(Screen::Game);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        STEP_MS,
    )));
    pass(&mut app, 1_500);
    assert_eq!(level(&app).fade(Music::Tune), Fade::default());
    assert_eq!(playing(&mut app), [Music::Phrases]);
}

#[test]
fn without_a_screen_the_level_counts_as_a_job() {
    let mut app = app(Screen::Game);
    app.world_mut().remove_resource::<Screen>();
    pass(&mut app, 200);
    assert!(level(&app).in_job);
    assert_eq!(playing(&mut app), [Music::Phrases]);
}

#[test]
fn only_a_guard_who_noticed_something_is_an_alarm() {
    use AwarenessState as S;
    use DogState as D;
    for (state, alarmed) in [
        (S::Routine, false),
        (S::Suspicious, true),
        (S::Investigating, true),
        (S::Alerted, true),
        (S::Pursuit, true),
        (S::Searching, true),
        (S::Guarded, false),
        (S::Unconscious, false),
        (S::Dead, false),
    ] {
        assert_eq!(guard_alarmed(state), alarmed, "{state:?}");
    }
    for (state, alarmed) in [
        (D::Patrolling, false),
        (D::Sniffing, false),
        (D::Suspicious, true),
        (D::Barking, true),
        (D::Chasing, true),
        (D::SeekingMeat, false),
        (D::Eating, false),
        (D::Friendly, false),
    ] {
        assert_eq!(
            animal_alarmed(AnimalState::Dog(state)),
            alarmed,
            "{state:?}"
        );
    }
    assert!(!animal_alarmed(AnimalState::Cat(CatState::Strolling)));
}

#[test]
fn an_alarm_silences_the_harp_until_twenty_seconds_of_calm() {
    let mut app = app(Screen::Game);
    let watcher = guard(&mut app, AwarenessState::Routine);
    let dog = animal(&mut app, AnimalState::Dog(DogState::Patrolling));
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
    let set_guard = |app: &mut App, state| {
        app.world_mut()
            .get_mut::<GuardBrain>(watcher)
            .unwrap()
            .0
            .state = state;
    };
    let set_dog = |app: &mut App, state| {
        app.world_mut().get_mut::<AnimalBrain>(dog).unwrap().0.state = AnimalState::Dog(state);
    };
    for by_dog in [false, true] {
        if by_dog {
            set_dog(&mut app, DogState::Barking);
        } else {
            set_guard(&mut app, AwarenessState::Suspicious);
        }
        pass(&mut app, 2_000);
        assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
        assert_eq!(playing(&mut app), [Music::Phrases], "silent, not gone");
        set_dog(&mut app, DogState::Friendly);
        set_guard(&mut app, AwarenessState::Guarded);
        pass(&mut app, 19_800);
        assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
        pass(&mut app, 2_400);
        assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
    }
}

#[test]
fn a_pause_does_not_count_as_calm() {
    let mut app = app(Screen::Game);
    let watcher = guard(&mut app, AwarenessState::Pursuit);
    pass(&mut app, 500);
    app.world_mut().despawn(watcher);
    pass(&mut app, 5_000);
    let before = level(&app).calm;
    assert!((4.8..5.2).contains(&before), "{before}");
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    pass(&mut app, 30_000);
    assert!((level(&app).calm - before).abs() < 0.11);
    assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
    // A pause in a calm job leaves the harp as it was.
    app.world_mut().resource_mut::<Time<Virtual>>().unpause();
    pass(&mut app, 18_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    pass(&mut app, 3_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
}

#[test]
fn a_new_job_after_an_alarm_starts_calm() {
    let mut app = app(Screen::Game);
    let watcher = guard(&mut app, AwarenessState::Pursuit);
    pass(&mut app, 500);
    app.world_mut().despawn(watcher);
    app.insert_resource(Screen::MainMenu);
    pass(&mut app, 100);
    app.insert_resource(Screen::Game);
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
}

#[test]
fn a_sink_follows_the_level() {
    let mut app = app(Screen::MainMenu);
    pass(&mut app, 100);
    let mut q = app.world_mut().query_filtered::<Entity, With<Music>>();
    let entity = q.single(app.world()).unwrap();
    app.world_mut()
        .entity_mut(entity)
        .insert(AudioSink::new(rodio::Player::new().0));
    let volume = |app: &App| {
        let sink = app.world().get::<AudioSink>(entity).unwrap();
        sink.volume().to_linear()
    };
    let gain = app.world().resource::<MusicBank>().clip(Music::Tune).gain;
    pass(&mut app, 2_000);
    assert!((volume(&app) - gain).abs() < 1e-6);
    // The game's global volume applies to the music too.
    app.insert_resource(GlobalVolume::new(Volume::Linear(0.5)));
    pass(&mut app, 100);
    assert!((volume(&app) - gain * 0.5).abs() < 1e-6, "{}", volume(&app));
    app.insert_resource(GlobalVolume::default());
    pass(&mut app, 100);
    assert!((volume(&app) - gain).abs() < 1e-6);
    app.insert_resource(Screen::Game);
    pass(&mut app, 800);
    let fading = volume(&app);
    assert!(fading > 0.0 && fading < gain, "{fading} of {gain}");
}

#[test]
fn the_music_makes_no_noise_and_no_cue() {
    for (screen, music) in [
        (Screen::MainMenu, Music::Tune),
        (Screen::Game, Music::Phrases),
    ] {
        let mut app = app(screen);
        // Messages live for two updates only, so look after every one.
        for frame in 0..30 {
            app.update();
            let world = app.world();
            let silent = world.resource::<Messages<Noise>>().is_empty()
                && world.resource::<Messages<Cue>>().is_empty();
            assert!(silent, "{screen:?}, frame {frame}");
        }
        assert_eq!(level(&app).fade(music).now, 1.0, "{screen:?}");
    }
}

#[test]
fn switched_off_nothing_is_rendered_and_nothing_plays() {
    let source: &'static OnceLock<Score> = Box::leak(Box::default());
    let mut app = app_with(Screen::MainMenu, source, false);
    pass(&mut app, 3_000);
    assert!(!app.world().contains_resource::<MusicRendering>());
    assert!(source.get().is_none());
    assert_eq!(playing(&mut app), []);
    assert_eq!(level(&app), MusicLevel::default());
    // Even a finished score is left alone.
    let mut app = app_with(Screen::MainMenu, tones(), false);
    pass(&mut app, 3_000);
    assert!(!app.world().contains_resource::<MusicRendering>());
    assert!(!app.world().contains_resource::<MusicBank>());
    assert_eq!(playing(&mut app), []);
    assert!(
        MusicSwitch::default().0,
        "without the option the harp plays"
    );
}

#[test]
fn the_harp_waits_until_it_is_rendered() {
    let source: &'static OnceLock<Score> = Box::leak(Box::default());
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<SynthSound>()
        .insert_resource(MusicSource(source))
        .add_systems(Update, store_music);
    app.update();
    assert!(!app.world().contains_resource::<MusicBank>());
    source.set(tones().get().unwrap().clone()).unwrap();
    app.update();
    let bank = app.world().resource::<MusicBank>();
    assert!((bank.clip(Music::Tune).seconds - 0.1).abs() < 1e-6);
    assert_ne!(
        bank.clip(Music::Tune).handle,
        bank.clip(Music::Phrases).handle
    );
}

#[test]
fn a_loop_repeats_without_a_gap() {
    let sound = SynthSound::from_pcm(&Pcm {
        sample_rate: SAMPLE_RATE,
        samples: vec![0.25, 0.5, -0.5],
    });
    let twice: Vec<f32> = sound.decoder().repeat_infinite().take(7).collect();
    assert_eq!(twice, [0.25, 0.5, -0.5, 0.25, 0.5, -0.5, 0.25]);
}

/// The whole game without a window plays the rendered harp: in the menu,
/// then in a job; and the harp keeps its place in the mix.
#[test]
fn the_whole_game_plays_the_harp_at_its_level() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            STEP_MS,
        )))
        .insert_resource(crate::savegame::SaveDir(crate::testing::temp_save_dir()))
        .insert_resource(StartInMenu(Some(crate::cli::MenuStart::Main)))
        .add_plugins(crate::GamePlugin);
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    let start = Instant::now();
    while !app.world().contains_resource::<MusicBank>() {
        assert!(start.elapsed() < Duration::from_mins(5), "no score");
        app.update();
        std::thread::sleep(Duration::from_millis(20));
    }
    pass(&mut app, 2_000);
    assert_eq!(playing(&mut app), [Music::Tune]);
    assert_eq!(level(&app).fade(Music::Tune).now, 1.0);
    app.world_mut()
        .write_message(FlowRequest::Start(MissionId::Tutorial));
    pass(&mut app, 2_100);
    assert_eq!(playing(&mut app), [Music::Phrases]);
    assert_eq!(level(&app).fade(Music::Tune), Fade::default());

    let bank = app.world().resource::<MusicBank>().clone();
    let sounds = app.world().resource::<Assets<SynthSound>>();
    let heard = |music| {
        let clip = bank.clip(music);
        let samples = &sounds.get(&clip.handle).unwrap().samples;
        level_db(samples).unwrap() + db(clip.gain)
    };
    let (tune, phrases) = (heard(Music::Tune), heard(Music::Phrases));
    assert!((tune - mix::MUSIC_DB).abs() < 0.1, "{tune}");
    assert!((phrases - tune + 16.0).abs() < 0.2, "{phrases}");
    let step = STEPS_DB + db(guard_step_volume(SurfaceKind::Stone)) + db(distance_gain(8.0));
    assert!(
        phrases <= step - 3.0,
        "harp {phrases:.1} dB, step {step:.1} dB"
    );
    for bus in [mix::EFFECTS_DB, mix::STEPS_DB, mix::VOICE_DB, mix::UI_DB] {
        assert!(tune <= bus - 5.0, "the tune stays under {bus} dB");
    }
}

#[test]
fn the_harp_comes_back_after_a_guard_kept_away() {
    use rr_core::ai::KeepAway;
    use rr_core::ai::keep_away::GIVE_UP_MEMORY;
    let mut app = app(Screen::Game);
    let servant = guard(&mut app, AwarenessState::Routine);
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
    let set = |app: &mut App, state, away| {
        let mut b = app.world_mut().get_mut::<GuardBrain>(servant).unwrap();
        b.0.state = state;
        b.0.away = away;
    };
    // He keeps away: still a pursuit, so an alarm for the music.
    let keeping = KeepAway {
        point: Some(V3::new(0.0, 1.6, 4.0)),
        clock: Some(0),
        ..KeepAway::default()
    };
    set(&mut app, AwarenessState::Pursuit, keeping);
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
    // He gave up with the give-up mark: the harp comes back after 20 s of
    // calm, as after any search.
    let marked = KeepAway {
        mark: Some(GIVE_UP_MEMORY),
        ..KeepAway::default()
    };
    set(&mut app, AwarenessState::Guarded, marked);
    pass(&mut app, 19_800);
    assert_eq!(level(&app).fade(Music::Phrases), Fade::default());
    pass(&mut app, 2_400);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
    // Back on his round with the mark, it plays on.
    set(&mut app, AwarenessState::Routine, marked);
    pass(&mut app, 2_000);
    assert_eq!(level(&app).fade(Music::Phrases).now, 1.0);
}
