// SPDX-License-Identifier: GPL-3.0-or-later
//! Harp music (WISH-071): when the harp plays and how loud it is.
//!
//! Two loops exist: the whole tune for the menu and the briefing, and a few
//! quiet phrases with long silences for a job. A thread of its own renders
//! them ([`start_rendering`]), so the start of the game does not wait; the
//! harp begins as soon as they are ready.
//!
//! Each frame [`aim_music`] decides which loop may be heard. In a job that
//! is none while any guard or dog has noticed something, and for
//! [`CALM_SECS`] after. [`fade_music`] moves the levels there within
//! [`FADE_SECS`], in real time, because game time stands still in a menu.
//! [`play_music`] starts and ends the loops and sets their volume.
//!
//! The music is for the player only: it makes no [`crate::stealth::Noise`],
//! so no guard ever hears it. `--no-music` turns it off ([`MusicSwitch`]).

use super::source::SynthSound;
use super::synth::{Pcm, harp_job_loop, harp_tune};
use super::{Clip, mix};
use crate::animals::AnimalBrain;
use crate::flow::Screen;
use crate::guards::GuardBrain;
use bevy::audio::{
    AudioPlayer, AudioSink, AudioSinkPlayback, GlobalVolume, PlaybackSettings, Volume,
};
use bevy::prelude::*;
use rr_core::ai::AwarenessState;
use rr_core::animal::AnimalState;
use rr_core::animal::dog::DogState;
use std::sync::OnceLock;

/// Seconds a full fade takes; the owner allows 2.
pub const FADE_SECS: f32 = 1.5;
/// Seconds of game time without any alarm before the harp comes back.
pub const CALM_SECS: f32 = 20.0;
/// Most seconds one frame may move a fade, so a slow frame (a job that
/// takes half a second to load) does not cut the music.
pub const MAX_FADE_STEP_SECS: f32 = 0.1;

/// Whether the harp plays at all; `--no-music` sets it to false.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicSwitch(pub bool);

impl Default for MusicSwitch {
    fn default() -> Self {
        Self(true)
    }
}

/// Run condition: the music is on.
pub fn music_is_on(switch: Res<MusicSwitch>) -> bool {
    switch.0
}

/// One of the two loops.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Music {
    /// The whole tune, for the menu and the briefing.
    Tune,
    /// Quiet phrases between long silences, for a job.
    Phrases,
}

impl Music {
    /// Both loops.
    pub const ALL: [Self; 2] = [Self::Tune, Self::Phrases];

    /// Target level at full gain in dBFS.
    pub fn target_db(self) -> f32 {
        match self {
            Self::Tune => mix::MUSIC_DB,
            Self::Phrases => mix::JOB_MUSIC_DB,
        }
    }

    /// Renders the loop.
    fn render(self) -> Pcm {
        match self {
            Self::Tune => harp_tune(),
            Self::Phrases => harp_job_loop(),
        }
    }
}

/// A rendered loop and the gain that brings it to its level.
#[derive(Debug, Clone)]
pub struct Take {
    /// The samples.
    pub sound: SynthSound,
    /// Gain to the level of the loop.
    pub gain: f32,
}

impl Take {
    /// Levels a rendered loop.
    pub fn new(music: Music, pcm: &Pcm) -> Self {
        Self {
            sound: SynthSound::from_pcm(pcm),
            gain: mix::gain_to(&pcm.samples, music.target_db()),
        }
    }
}

/// Both rendered loops, in the order of [`Music::ALL`].
pub type Score = [Take; 2];

/// Renders both loops.
pub fn render_score() -> Score {
    Music::ALL.map(|m| Take::new(m, &m.render()))
}

/// The score of this process. Every game in it (tests start many) shares
/// the one rendering.
static SCORE: OnceLock<Score> = OnceLock::new();

/// Where the rendered score appears.
#[derive(Resource, Debug, Clone, Copy)]
pub struct MusicSource(pub &'static OnceLock<Score>);

impl Default for MusicSource {
    fn default() -> Self {
        Self(&SCORE)
    }
}

/// Present once [`start_rendering`] has asked for the score, so a check
/// can see that `--no-music` never starts the rendering.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicRendering;

/// Renders the score on its own thread, unless it is there already.
pub fn start_rendering(mut commands: Commands, source: Res<MusicSource>) {
    commands.insert_resource(MusicRendering);
    let score = source.0;
    let thread = std::thread::Builder::new().name("harp".to_string());
    let started = thread.spawn(move || {
        score.get_or_init(render_score);
    });
    started.map_or_else(|e| warn!("no harp music: {e}"), drop);
}

/// The loops as playable sounds, in the order of [`Music::ALL`].
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct MusicBank(pub [Clip; 2]);

impl MusicBank {
    /// The clip of a loop.
    pub fn clip(&self, music: Music) -> &Clip {
        &self.0[music as usize]
    }
}

/// Puts the score into the sound store once it is rendered.
pub fn store_music(
    mut commands: Commands,
    source: Res<MusicSource>,
    mut sounds: ResMut<Assets<SynthSound>>,
) {
    if let Some(score) = source.0.get() {
        commands.insert_resource(MusicBank(score.clone().map(|take| Clip {
            gain: take.gain,
            seconds: take.sound.seconds(),
            handle: sounds.add(take.sound),
        })));
    }
}

/// A level between 0 (silent) and 1 on its way to a target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fade {
    /// Where the level goes.
    pub target: f32,
    /// The level now.
    pub now: f32,
}

impl Fade {
    /// Moves the level for `dt` seconds; the whole way takes [`FADE_SECS`].
    pub fn run(&mut self, dt: f32) {
        let step = dt / FADE_SECS;
        self.now = if self.now < self.target {
            (self.now + step).min(self.target)
        } else {
            (self.now - step).max(self.target)
        };
    }
}

/// How loud each loop is, and why.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct MusicLevel {
    /// The levels, in the order of [`Music::ALL`].
    pub fades: [Fade; 2],
    /// True while the level is on screen, false in the menu and briefing.
    pub in_job: bool,
    /// Seconds of game time since the last alarm, up to [`CALM_SECS`].
    pub calm: f32,
}

impl Default for MusicLevel {
    fn default() -> Self {
        Self {
            fades: [Fade::default(); 2],
            in_job: false,
            calm: CALM_SECS,
        }
    }
}

impl MusicLevel {
    /// The level of a loop.
    pub fn fade(&self, music: Music) -> Fade {
        self.fades[music as usize]
    }

    /// Whether this screen has this loop, heard or not.
    pub fn belongs(&self, music: Music) -> bool {
        self.in_job == (music == Music::Phrases)
    }
}

/// True for a guard who has noticed something and is not done with it.
pub fn guard_alarmed(state: AwarenessState) -> bool {
    match state {
        AwarenessState::Suspicious
        | AwarenessState::Investigating
        | AwarenessState::Alerted
        | AwarenessState::Pursuit
        | AwarenessState::Searching => true,
        AwarenessState::Routine
        | AwarenessState::Guarded
        | AwarenessState::Unconscious
        | AwarenessState::Dead => false,
    }
}

/// True for a dog that growls, barks or chases.
pub fn animal_alarmed(state: AnimalState) -> bool {
    matches!(
        state,
        AnimalState::Dog(DogState::Suspicious | DogState::Barking | DogState::Chasing)
    )
}

/// Decides which loop may be heard. The calm is counted in game time, so a
/// paused game does not bring the harp back.
pub fn aim_music(
    time: Res<Time>,
    screen: Option<Res<Screen>>,
    guards: Query<&GuardBrain>,
    animals: Query<&AnimalBrain>,
    mut level: ResMut<MusicLevel>,
) {
    let in_job = screen.is_none_or(|s| s.is_game());
    let alarmed = guards.iter().any(|g| guard_alarmed(g.0.state))
        || animals.iter().any(|a| animal_alarmed(a.0.state));
    level.in_job = in_job;
    level.calm = match (in_job, alarmed) {
        (false, _) => CALM_SECS,
        (true, true) => 0.0,
        (true, false) => (level.calm + time.delta_secs()).min(CALM_SECS),
    };
    let calm = level.calm >= CALM_SECS;
    for music in Music::ALL {
        let heard = level.belongs(music) && calm;
        level.fades[music as usize].target = f32::from(u8::from(heard));
    }
}

/// Moves the levels to their targets, in real time, at most
/// [`MAX_FADE_STEP_SECS`] per frame.
pub fn fade_music(time: Res<Time<Real>>, mut level: ResMut<MusicLevel>) {
    let dt = time.delta_secs().min(MAX_FADE_STEP_SECS);
    for fade in &mut level.fades {
        fade.run(dt);
    }
}

/// Starts the loop of this screen, removes the other one once it is silent
/// and sets the volume of both, under the game's [`GlobalVolume`]. A loop
/// starts at its beginning, from silence, so every job started from the menu
/// opens with the same long quiet; a restart or a load keeps its loop running.
pub fn play_music(
    mut commands: Commands,
    bank: Res<MusicBank>,
    global: Res<GlobalVolume>,
    mut level: ResMut<MusicLevel>,
    mut playing: Query<(Entity, &Music, Option<&mut AudioSink>)>,
) {
    for music in Music::ALL {
        let clip = bank.clip(music);
        let now = level.fade(music).now;
        let belongs = level.belongs(music);
        let found = playing.iter_mut().find(|(_, m, _)| **m == music);
        if let Some((entity, _, sink)) = found {
            if let Some(mut sink) = sink {
                sink.set_volume(Volume::Linear(clip.gain * now) * global.volume);
            }
            if !belongs && now <= 0.0 {
                commands.entity(entity).despawn();
            }
        } else if belongs {
            level.fades[music as usize].now = 0.0;
            commands.spawn((
                Name::new(format!("Harp: {music:?}")),
                music,
                AudioPlayer(clip.handle.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
            ));
        }
    }
}

/// The harp in the menu and, quietly, in a job.
#[derive(Debug, Default)]
pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MusicSwitch>()
            .init_resource::<GlobalVolume>()
            .init_resource::<MusicSource>()
            .init_resource::<MusicLevel>()
            .add_systems(Startup, start_rendering.run_if(music_is_on))
            .add_systems(
                Update,
                (
                    store_music.run_if(not(resource_exists::<MusicBank>)),
                    aim_music,
                    fade_music,
                    play_music.run_if(resource_exists::<MusicBank>),
                )
                    .chain()
                    .run_if(music_is_on),
            );
    }
}

#[cfg(test)]
mod tests;
