// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound for Rust & Robbery: every effect and every voice is synthesized in
//! code at startup, so the game ships no audio files.
//!
//! [`mod@synth`] turns an effect name or a subtitle line into mono PCM
//! samples. [`source`] wraps those samples in an asset that Bevy's audio player can
//! play directly. [`AudioPlugin`] builds the [`SoundBank`] at startup and
//! plays effects for [`Sfx`] requests, footsteps and landings (spatial, at
//! the sound's position) and a mumbling voice for every new subtitle line.
//! Without an audio device (headless runs) the same entities are spawned
//! and simply never heard.

pub mod source;
pub mod synth;

use crate::hud::{LineStarted, VoiceId};
use crate::level::blueprint::SurfaceKind;
use crate::player::motor::Motion;
use crate::player::{FootstepMessage, LandedMessage};
use crate::sfx::{Sfx, SoundId};
use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::prelude::*;
use source::SynthSound;
use std::collections::HashMap;
use synth::{Floor, Voice, mumble, synth};

/// Seed for the effect recipes, so every run sounds the same.
pub const BANK_SEED: u32 = 0x5EED;

/// Floor sound for a level surface.
pub fn floor_of(surface: SurfaceKind) -> Floor {
    match surface {
        SurfaceKind::Earth | SurfaceKind::Grass => Floor::Earth,
        SurfaceKind::Cobble | SurfaceKind::Gravel => Floor::Cobble,
        SurfaceKind::Carpet => Floor::Straw,
        SurfaceKind::Stone => Floor::Stone,
        SurfaceKind::Wood => Floor::Wood,
        SurfaceKind::Straw => Floor::Straw,
    }
}

/// Recipe for a gameplay sound.
pub fn recipe(sound: SoundId) -> synth::Sfx {
    match sound {
        SoundId::BowCreak => synth::Sfx::BowCreak,
        SoundId::BowRelease => synth::Sfx::BowRelease,
        SoundId::ArrowImpact => synth::Sfx::ArrowImpactWood,
        SoundId::Hiss => synth::Sfx::Hiss,
        SoundId::DoorCreak => synth::Sfx::DoorCreak,
        SoundId::BlackjackThud => synth::Sfx::BlackjackThud,
        SoundId::SwordSwing => synth::Sfx::SwordSwing,
        SoundId::AlertHorn => synth::Sfx::AlertHorn,
        SoundId::CoinJingle => synth::Sfx::CoinJingle,
        SoundId::Pickup => synth::Sfx::Pickup,
        SoundId::BodyDrop => synth::Sfx::BodyDrop,
        SoundId::Eat => synth::Sfx::Eat,
    }
}

/// Voice of a speaker, or `None` for captions.
pub fn voice_of(voice: VoiceId) -> Option<Voice> {
    match voice {
        VoiceId::Mentor => Some(Voice::mentor()),
        VoiceId::Trainee => Some(Voice::trainee()),
        VoiceId::Sergeant => Some(Voice::sergeant()),
        VoiceId::Caption => None,
    }
}

/// Footstep volume for how the player moves: sneaking is barely audible.
pub fn step_volume(motion: Motion) -> f32 {
    match motion {
        Motion::Sneaking => 0.22,
        Motion::Running => 0.8,
        _ => 0.5,
    }
}

/// Every synthesized effect.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SoundBank {
    /// Gameplay effects.
    pub effects: HashMap<SoundId, Handle<SynthSound>>,
    /// Footsteps by floor.
    pub steps: HashMap<Floor, Handle<SynthSound>>,
    /// Landings by floor.
    pub landings: HashMap<Floor, Handle<SynthSound>>,
}

/// Synthesizes the bank.
pub fn build_bank(mut commands: Commands, mut sounds: ResMut<Assets<SynthSound>>) {
    let mut bank = SoundBank::default();
    for id in SoundId::ALL {
        let pcm = synth(recipe(id), BANK_SEED);
        bank.effects
            .insert(id, sounds.add(SynthSound::from_pcm(&pcm)));
    }
    for floor in Floor::ALL {
        let step = synth(synth::Sfx::Footstep(floor), BANK_SEED);
        bank.steps
            .insert(floor, sounds.add(SynthSound::from_pcm(&step)));
        let land = synth(synth::Sfx::Landing(floor), BANK_SEED);
        bank.landings
            .insert(floor, sounds.add(SynthSound::from_pcm(&land)));
    }
    commands.insert_resource(bank);
}

/// Spawns a one-shot sound.
fn play(commands: &mut Commands, handle: &Handle<SynthSound>, at: Option<Vec3>, volume: f32) {
    let settings = PlaybackSettings::DESPAWN
        .with_spatial(at.is_some())
        .with_volume(Volume::Linear(volume));
    commands.spawn((
        AudioPlayer(handle.clone()),
        settings,
        Transform::from_translation(at.unwrap_or_default()),
    ));
}

/// Plays effect requests, footsteps and landings.
pub fn play_effects(
    mut commands: Commands,
    bank: Option<Res<SoundBank>>,
    mut requests: MessageReader<Sfx>,
    mut steps: MessageReader<FootstepMessage>,
    mut landings: MessageReader<LandedMessage>,
) {
    let Some(bank) = bank else {
        return;
    };
    for r in requests.read() {
        if let Some(h) = bank.effects.get(&r.sound) {
            play(&mut commands, h, r.at, 0.8);
        }
    }
    for s in steps.read() {
        if let Some(h) = bank.steps.get(&floor_of(s.surface)) {
            play(&mut commands, h, Some(s.position), step_volume(s.motion));
        }
    }
    for l in landings.read() {
        if let Some(h) = bank.landings.get(&floor_of(l.surface)) {
            play(&mut commands, h, Some(l.position), 0.8);
        }
    }
}

/// Mumbles every new subtitle line in its speaker's voice.
pub fn speak_lines(
    mut commands: Commands,
    mut lines: MessageReader<LineStarted>,
    mut sounds: ResMut<Assets<SynthSound>>,
) {
    for line in lines.read() {
        let Some(voice) = voice_of(line.0.voice) else {
            continue;
        };
        let pcm = mumble(&line.0.text, &voice);
        let handle = sounds.add(SynthSound::from_pcm(&pcm));
        play(&mut commands, &handle, None, 0.7);
    }
}

/// Synthesized sound and voices.
#[derive(Debug, Default)]
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<Assets<SynthSound>>() {
            app.init_asset::<SynthSound>();
        }
        app.add_message::<Sfx>()
            .add_message::<FootstepMessage>()
            .add_message::<LandedMessage>()
            .add_message::<LineStarted>()
            .add_systems(Startup, build_bank)
            .add_systems(PostUpdate, (play_effects, speak_lines));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::SubtitleLine;

    #[test]
    fn mappings_cover_every_case() {
        assert_eq!(floor_of(SurfaceKind::Earth), Floor::Earth);
        assert_eq!(floor_of(SurfaceKind::Cobble), Floor::Cobble);
        assert_eq!(floor_of(SurfaceKind::Stone), Floor::Stone);
        assert_eq!(floor_of(SurfaceKind::Wood), Floor::Wood);
        assert_eq!(floor_of(SurfaceKind::Straw), Floor::Straw);
        let recipes: std::collections::HashSet<String> = SoundId::ALL
            .iter()
            .map(|s| format!("{:?}", recipe(*s)))
            .collect();
        assert_eq!(recipes.len(), SoundId::ALL.len());
        assert_eq!(voice_of(VoiceId::Caption), None);
        assert_eq!(voice_of(VoiceId::Mentor), Some(Voice::mentor()));
        assert_eq!(voice_of(VoiceId::Trainee), Some(Voice::trainee()));
        assert_eq!(voice_of(VoiceId::Sergeant), Some(Voice::sergeant()));
        assert!(step_volume(Motion::Sneaking) < step_volume(Motion::Walking));
        assert!(step_volume(Motion::Walking) < step_volume(Motion::Running));
    }

    fn players(app: &mut App) -> Vec<(bool, f32)> {
        app.world_mut()
            .query::<&PlaybackSettings>()
            .iter(app.world())
            .map(|p| {
                let Volume::Linear(v) = p.volume else {
                    return (p.spatial, -1.0);
                };
                (p.spatial, v)
            })
            .collect()
    }

    #[test]
    fn requests_steps_and_lines_spawn_players() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .add_plugins(AudioPlugin);
        app.update();
        let bank = app.world().resource::<SoundBank>().clone();
        assert_eq!(bank.effects.len(), SoundId::ALL.len());
        assert_eq!(bank.steps.len(), Floor::ALL.len());
        assert_eq!(bank.landings.len(), Floor::ALL.len());
        app.world_mut()
            .write_message(Sfx::at(SoundId::Hiss, Vec3::X));
        app.world_mut().write_message(Sfx::ui(SoundId::Pickup));
        app.world_mut().write_message(FootstepMessage {
            position: Vec3::ZERO,
            surface: SurfaceKind::Wood,
            motion: Motion::Sneaking,
        });
        app.world_mut().write_message(LandedMessage {
            position: Vec3::ZERO,
            impact_speed: 3.0,
            surface: SurfaceKind::Straw,
        });
        app.world_mut()
            .write_message(LineStarted(SubtitleLine::mentor("Hello, apprentice!", 2.0)));
        app.world_mut().write_message(LineStarted(SubtitleLine::new(
            "Sign",
            "No entry.",
            2.0,
            VoiceId::Caption,
        )));
        app.update();
        let mut got = players(&mut app);
        got.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(
            got,
            vec![
                (true, 0.22),
                (false, 0.7),
                (true, 0.8),
                (false, 0.8),
                (true, 0.8)
            ]
        );
        // The voice line became a new sound asset.
        let count = app.world().resource::<Assets<SynthSound>>().len();
        assert_eq!(count, SoundId::ALL.len() + 2 * Floor::ALL.len() + 1);
    }
}
