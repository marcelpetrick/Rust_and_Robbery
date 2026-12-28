// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound for Rust & Robbery: every effect and every voice is synthesized in
//! code at startup, so the game ships no audio files.
//!
//! [`mod@synth`] turns an effect name or a subtitle line into mono PCM
//! samples. [`source`] wraps those samples in an asset that Bevy's audio
//! player can play directly. [`mix`] sets the level of every clip and the
//! volume of every sound; [`variety`] picks one of several takes and varies
//! its pitch a little, so no footstep sounds like the one before.
//!
//! [`AudioPlugin`] builds the [`SoundBank`] at startup. Each frame it turns
//! what happened into [`Cue`]s (effect requests, the player's and the
//! guards' footsteps, creaking boards, landings, falling things and doors
//! slamming shut), then plays every cue, spatial at its position. A new
//! subtitle line is mumbled in its speaker's voice. [`music`] plays the harp
//! in the menu and, quietly, in a job. Without an audio device
//! (headless runs) the same entities are spawned and simply never heard.
//! With a device, Bevy removes a one-shot sound when its sink has played
//! it; each one also carries a [`SoundLife`] timer that removes it later,
//! once its clip and a tail are over, for runs without a device.

pub mod fight;
pub mod mix;
pub mod music;
pub mod source;
pub mod synth;
pub mod variety;

use crate::bridge;
use crate::falls::{Impact, ImpactKind};
use crate::guards::model::{Side, planted};
use crate::guards::{Carried, GuardInfo, GuardWalk};
use crate::hud::{LineStarted, VoiceId};
use crate::interact::Door;
use crate::level::blueprint::{SurfaceKind, surface_at};
use crate::level::{FoliageCover, StaticWorld};
use crate::menu::MenuSound;
use crate::player::{FootstepMessage, LandedMessage, PlayerState};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{creak_noise, footstep_noise, landing_noise, rustle_noise};
use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, PlaybackSettings, SpatialAudioSink, SpatialScale,
    Volume,
};
use bevy::prelude::*;
use rr_core::stealth::{MotionState, Stance, footstep_loudness};
use source::SynthSound;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use synth::{Floor, Voice, mumble, synth};
use variety::Shuffler;

/// Seed for the effect recipes, so every run sounds the same.
pub const BANK_SEED: u32 = 0x5EED;
/// Seed of the take picker.
pub const SHUFFLE_SEED: u64 = 0x5_0FF1E;
/// Seed distance between two takes of the same sound.
pub const TAKE_STRIDE: u32 = 7_919;
/// Volume of a requested effect.
pub const EFFECT_VOLUME: f32 = 0.8;
/// Volume of the creaks while drawing: close to the ear but soft, under
/// the shot itself.
pub const DRAW_VOLUME: f32 = 0.45;
/// Volume of a dry fire: a soft slap.
pub const DRY_FIRE_VOLUME: f32 = 0.5;
/// Volume of a menu sound before its clip's gain; the clip's gain brings it
/// to the UI bus level.
pub const MENU_VOLUME: f32 = 1.0;
/// Extra time kept by the fallback timer after the clip's duration.
pub const SOUND_TAIL_SECONDS: f32 = 0.25;
/// Volume of a door slamming shut.
pub const DOOR_SLAM_VOLUME: f32 = 0.9;
/// Guards wear boots; the thief does not. Their steps are this much louder.
pub const GUARD_BOOTS: f32 = 1.25;
/// A guard's walk must be at least this far into its stride to sound.
pub const MIN_GUARD_STRIDE: f32 = 0.3;
/// An iron-shod peg on a hard floor is this much louder than a bare foot
/// (and a little louder than a boot).
pub const PEG_TOCK: f32 = 1.3;

/// Floor sound for a level surface: every surface has its own.
pub fn floor_of(surface: SurfaceKind) -> Floor {
    match surface {
        SurfaceKind::Earth => Floor::Earth,
        SurfaceKind::Grass => Floor::Grass,
        SurfaceKind::Cobble => Floor::Cobble,
        SurfaceKind::Gravel => Floor::Gravel,
        SurfaceKind::Carpet => Floor::Carpet,
        SurfaceKind::Straw => Floor::Straw,
        SurfaceKind::Stone => Floor::Stone,
        SurfaceKind::Wood => Floor::Wood,
    }
}

/// Recipe for a gameplay sound.
pub fn recipe(sound: SoundId) -> synth::Sfx {
    match sound {
        SoundId::BowCreak => synth::Sfx::BowCreak,
        SoundId::BowRelease => synth::Sfx::BowRelease,
        SoundId::BowDrawLow => synth::Sfx::BowDrawLow,
        SoundId::BowDrawMid => synth::Sfx::BowDrawMid,
        SoundId::BowDrawHigh => synth::Sfx::BowDrawHigh,
        SoundId::BowDryFire => synth::Sfx::BowDryFire,
        SoundId::ArrowImpact => synth::Sfx::ArrowImpactWood,
        SoundId::ArrowSnap => synth::Sfx::ArrowSnap,
        SoundId::Hiss => synth::Sfx::Hiss,
        SoundId::DoorCreak => synth::Sfx::DoorCreak,
        SoundId::BlackjackThud => synth::Sfx::BlackjackThud,
        SoundId::SwordSwing => synth::Sfx::SwordSwing,
        SoundId::BladeHit => synth::Sfx::BladeHit,
        SoundId::AlertHorn => synth::Sfx::AlertHorn,
        SoundId::CoinJingle => synth::Sfx::CoinJingle,
        SoundId::Pickup => synth::Sfx::Pickup,
        SoundId::BodyDrop => synth::Sfx::BodyDrop,
        SoundId::Eat => synth::Sfx::Eat,
        SoundId::ChestLid => synth::Sfx::ChestLid,
        SoundId::ChestCreakFast => synth::Sfx::ChestCreakFast,
        SoundId::ChestCreakSlow => synth::Sfx::ChestCreakSlow,
        SoundId::LockRattle => synth::Sfx::LockRattle,
        SoundId::CatHiss => synth::Sfx::CatHiss,
        SoundId::CatScream => synth::Sfx::CatScream,
        SoundId::CatMeow => synth::Sfx::CatMeow,
        SoundId::CatPurr => synth::Sfx::CatPurr,
        SoundId::DogBark => synth::Sfx::DogBark,
        SoundId::DogGrowl => synth::Sfx::DogGrowl,
        SoundId::DogChew => synth::Sfx::DogChew,
        SoundId::DogWhine => synth::Sfx::DogWhine,
        SoundId::GuardGrunt => synth::Sfx::GuardGrunt,
        SoundId::GuardWhoosh => synth::Sfx::GuardWhoosh,
        SoundId::PlayerThud => synth::Sfx::PlayerThud,
        SoundId::SteelClang => synth::Sfx::SteelClang,
    }
}

/// The tavern sound of a menu sound (WISH-016).
pub fn menu_recipe(sound: MenuSound) -> synth::Sfx {
    match sound {
        MenuSound::Move => synth::Sfx::MenuKnock,
        MenuSound::Page => synth::Sfx::MenuPage,
        MenuSound::Confirm => synth::Sfx::MenuCoin,
        MenuSound::Back => synth::Sfx::MenuBack,
    }
}

/// An arrow hitting something over this floor: a thunk into wood, a clack
/// off stone, a muffled thup into anything soft.
pub fn arrow_recipe(floor: Floor) -> synth::Sfx {
    match floor {
        Floor::Wood => synth::Sfx::ArrowImpactWood,
        Floor::Stone | Floor::Cobble | Floor::Gravel => synth::Sfx::ArrowImpactStone,
        Floor::Straw | Floor::Grass | Floor::Earth | Floor::Carpet => synth::Sfx::ArrowImpactStraw,
    }
}

/// The sound of something falling on a floor.
pub fn impact_recipe(kind: ImpactKind, floor: Floor) -> synth::Sfx {
    match kind {
        ImpactKind::Body => synth::Sfx::BodyDrop,
        ImpactKind::Item => synth::Sfx::Drop(floor),
        ImpactKind::Meat => synth::Sfx::MeatSlap,
    }
}

/// How many takes of a sound the bank holds. Footsteps come most often, so
/// they get the most; the bow is heard often while aiming, so its sounds get
/// three like landings, and so do the sounds of a fight, where two or three
/// guards strike in turn.
pub fn takes(sfx: synth::Sfx) -> usize {
    match sfx {
        synth::Sfx::Footstep(_) => 6,
        synth::Sfx::BoardCreak => 4,
        synth::Sfx::Landing(_)
        | synth::Sfx::Drop(_)
        | synth::Sfx::CatHiss
        | synth::Sfx::CatScream
        | synth::Sfx::CatMeow
        | synth::Sfx::CatPurr
        | synth::Sfx::DogBark
        | synth::Sfx::DogGrowl
        | synth::Sfx::DogChew
        | synth::Sfx::DogWhine
        | synth::Sfx::Rustle
        | synth::Sfx::PegTock
        | synth::Sfx::BowRelease
        | synth::Sfx::BowDrawLow
        | synth::Sfx::BowDrawMid
        | synth::Sfx::BowDrawHigh
        | synth::Sfx::BowDryFire
        | synth::Sfx::GuardGrunt
        | synth::Sfx::GuardWhoosh
        | synth::Sfx::PlayerThud
        | synth::Sfx::SteelClang => 3,
        _ => 2,
    }
}

/// Every clip the bank synthesizes at start-up: each effect with the seed
/// of each of its takes.
pub fn bank_recipes() -> impl Iterator<Item = (synth::Sfx, u32)> {
    synth::Sfx::ALL
        .iter()
        .flat_map(|&sfx| (0..takes(sfx)).map(move |take| (sfx, take_seed(take))))
}

/// Synthesis seed of take `take`.
pub fn take_seed(take: usize) -> u32 {
    BANK_SEED.wrapping_add(take as u32 * TAKE_STRIDE)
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

/// Whether a foot came down between two walk phases. A walk cycle is one
/// turn (2 pi) with a heel strike at pi / 2 and at 3 pi / 2 (see
/// [`planted`]); a frame moves far less than half a cycle.
pub fn foot_down(before: f32, now: f32) -> bool {
    (now - FRAC_PI_2).rem_euclid(PI) < (before - FRAC_PI_2).rem_euclid(PI)
}

/// Floor under a position, or earth when no level is loaded.
fn floor_at(world: Option<&StaticWorld>, pos: Vec3) -> Floor {
    floor_of(world.map_or(SurfaceKind::default(), |w| surface_at(&w.zones, pos)))
}

/// Volume of one guard footstep on `surface`.
pub fn guard_step_volume(surface: SurfaceKind) -> f32 {
    let loudness = footstep_loudness(
        bridge::surface(surface),
        MotionState::Walking,
        Stance::Standing,
    );
    mix::step_volume(loudness * GUARD_BOOTS)
}

/// True for floors a peg leg goes "tock" on: boards, flagstones and
/// cobbles. On soft ground a peg sounds like any other step.
pub fn tocks_on(floor: Floor) -> bool {
    matches!(floor, Floor::Wood | Floor::Stone | Floor::Cobble)
}

/// Volume of one peg-leg tock on `surface`.
pub fn peg_tock_volume(surface: SurfaceKind) -> f32 {
    let loudness = footstep_loudness(
        bridge::surface(surface),
        MotionState::Walking,
        Stance::Standing,
    );
    mix::step_volume(loudness * PEG_TOCK)
}

/// The sound of a guard's footfall on `surface` with the `foot` that
/// came down: a tock when that foot is a peg on a hard floor, a booted
/// step otherwise.
pub fn guard_footfall(surface: SurfaceKind, foot: Side, peg: Option<Side>) -> (synth::Sfx, f32) {
    let floor = floor_of(surface);
    if peg == Some(foot) && tocks_on(floor) {
        (synth::Sfx::PegTock, peg_tock_volume(surface))
    } else {
        (synth::Sfx::Footstep(floor), guard_step_volume(surface))
    }
}

/// One take of a sound and the gain that brings it to its bus level.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The samples.
    pub handle: Handle<SynthSound>,
    /// Gain to the bus level.
    pub gain: f32,
    /// Length at normal speed.
    pub seconds: f32,
}

/// Updates a new sound waits before its [`SoundLife`] runs: the one before
/// Bevy can give it a sink and the one in which it does. Long frames then
/// (a level being built) never count as time it has played.
pub const SOUND_START_UPDATES: u8 = 2;

/// How many sounds the timer removed and how many lines were spoken; the
/// same events go to the log ("sound timer removed: ..." and
/// "spoken line: ...") for the release listening check.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SoundLog {
    /// Sounds removed by [`expire_sounds`].
    pub timer_removed: usize,
    /// Lines mumbled by [`speak_lines`].
    pub spoken: usize,
}

/// Words of a spoken line named in the log.
pub const LOGGED_WORDS: usize = 6;

/// The first `count` words of `text`, joined by single spaces.
pub fn first_words(text: &str, count: usize) -> String {
    text.split_whitespace()
        .take(count)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Real seconds left before a one-shot sound entity without a sink is
/// removed, after [`SOUND_START_UPDATES`] updates. Bevy removes a finished
/// sound only through its sink, so a sound that has one is never touched
/// here; without one (no audio device) this timer frees the entity and any
/// samples it owns.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SoundLife {
    /// Seconds of play left, with the tail.
    pub seconds: f32,
    /// Updates left before the seconds count.
    pub start: u8,
}

impl SoundLife {
    /// A timer for `seconds` of play.
    pub fn new(seconds: f32) -> Self {
        Self {
            seconds,
            start: SOUND_START_UPDATES,
        }
    }
}

/// Every synthesized effect, with all its takes.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SoundBank {
    /// Takes of every recipe.
    pub clips: HashMap<synth::Sfx, Vec<Clip>>,
}

/// Picks takes for the whole game.
#[derive(Resource, Debug, Clone)]
pub struct Shuffle(pub Shuffler<synth::Sfx>);

impl Default for Shuffle {
    fn default() -> Self {
        Self(Shuffler::new(SHUFFLE_SEED))
    }
}

/// A sound to play now.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    /// Which recipe.
    pub sfx: synth::Sfx,
    /// World position, or `None` in the player's head.
    pub at: Option<Vec3>,
    /// Volume before the clip's own gain.
    pub volume: f32,
}

/// Synthesizes the bank.
pub fn build_bank(mut commands: Commands, mut sounds: ResMut<Assets<SynthSound>>) {
    let mut bank = SoundBank::default();
    for (sfx, seed) in bank_recipes() {
        let sound = SynthSound::from_pcm(&synth(sfx, seed));
        let clip = Clip {
            gain: mix::gain_to(&sound.samples, mix::bus_of(sfx).target_db()),
            seconds: sound.seconds(),
            handle: sounds.add(sound),
        };
        bank.clips.entry(sfx).or_default().push(clip);
    }
    commands.insert_resource(bank);
}

/// Spawns a one-shot sound `seconds` long at normal speed.
fn play(
    commands: &mut Commands,
    name: Name,
    (handle, seconds): (&Handle<SynthSound>, f32),
    at: Option<Vec3>,
    volume: f32,
    speed: f32,
) {
    let mut settings = PlaybackSettings::DESPAWN
        .with_spatial(at.is_some())
        .with_volume(Volume::Linear(volume));
    settings.speed = speed;
    settings.spatial_scale = at.map(|_| SpatialScale::new(mix::WORLD_SCALE));
    let at = at.unwrap_or_default();
    // The global position too, so the first frame plays at the right place
    // even before Bevy updates the transforms.
    commands.spawn((
        name,
        AudioPlayer(handle.clone()),
        settings,
        Transform::from_translation(at),
        GlobalTransform::from_translation(at),
        SoundLife::new(seconds / speed + SOUND_TAIL_SECONDS),
    ));
}

/// Removes one-shot sounds without a sink whose time is up. Real time,
/// because sounds go on while the game is paused in a menu. A sound with
/// either sink type plays on a device, and Bevy removes it when it ends.
pub fn expire_sounds(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut log: ResMut<SoundLog>,
    mut sounds: Query<
        (Entity, &mut SoundLife, &Name),
        (Without<AudioSink>, Without<SpatialAudioSink>),
    >,
) {
    let dt = time.delta_secs();
    for (sound, mut life, name) in &mut sounds {
        if life.start > 0 {
            life.start -= 1;
            continue;
        }
        life.seconds -= dt;
        if life.seconds <= 0.0 {
            info!("sound timer removed: {name}");
            log.timer_removed += 1;
            commands.entity(sound).try_despawn();
        }
    }
}

/// Playback volume of a requested effect before its clip's gain: the
/// draw creaks and the dry fire are softer than the rest.
pub fn effect_volume(sound: SoundId) -> f32 {
    match sound {
        SoundId::BowDrawLow | SoundId::BowDrawMid | SoundId::BowDrawHigh => DRAW_VOLUME,
        SoundId::BowDryFire => DRY_FIRE_VOLUME,
        _ => EFFECT_VOLUME,
    }
}

/// Effect requests become cues; arrows sound like what they hit.
pub fn cue_effects(
    world: Option<Res<StaticWorld>>,
    mut requests: MessageReader<Sfx>,
    mut cues: MessageWriter<Cue>,
) {
    for r in requests.read() {
        let sfx = match (r.sound, r.at) {
            (SoundId::ArrowImpact, Some(at)) => arrow_recipe(floor_at(world.as_deref(), at)),
            (sound, _) => recipe(sound),
        };
        cues.write(Cue {
            sfx,
            at: r.at,
            volume: effect_volume(r.sound),
        });
    }
}

/// Menu sounds become cues in the player's head, on the UI bus.
pub fn cue_menu_sounds(mut sounds: MessageReader<MenuSound>, mut cues: MessageWriter<Cue>) {
    for s in sounds.read() {
        cues.write(Cue {
            sfx: menu_recipe(*s),
            at: None,
            volume: MENU_VOLUME,
        });
    }
}

/// The player's footsteps, board creaks, rustling leaves and landings
/// become cues, as loud as the noise the guards hear.
pub fn cue_player_steps(
    state: Option<Res<PlayerState>>,
    covers: Query<&FoliageCover>,
    mut steps: MessageReader<FootstepMessage>,
    mut landings: MessageReader<LandedMessage>,
    mut cues: MessageWriter<Cue>,
) {
    let stance = state.map_or(Stance::Standing, |s| bridge::stance(s.stance()));
    for s in steps.read() {
        cues.write(Cue {
            sfx: synth::Sfx::Footstep(floor_of(s.surface)),
            at: Some(s.position),
            volume: mix::step_volume(footstep_noise(s, stance).loudness),
        });
        if let Some(creak) = creak_noise(s, stance) {
            cues.write(Cue {
                sfx: synth::Sfx::BoardCreak,
                at: Some(s.position),
                volume: mix::step_volume(creak.loudness),
            });
        }
        if let Some(rustle) = rustle_noise(s, covers.iter()) {
            cues.write(Cue {
                sfx: synth::Sfx::Rustle,
                at: Some(s.position),
                volume: mix::step_volume(rustle.loudness),
            });
        }
    }
    for l in landings.read() {
        cues.write(Cue {
            sfx: synth::Sfx::Landing(floor_of(l.surface)),
            at: Some(l.position),
            volume: mix::step_volume(landing_noise(l).loudness),
        });
    }
}

/// Falling things become cues, as loud as their noise.
pub fn cue_impacts(mut impacts: MessageReader<Impact>, mut cues: MessageWriter<Cue>) {
    for i in impacts.read() {
        cues.write(Cue {
            sfx: impact_recipe(i.kind, floor_of(i.surface)),
            at: Some(i.position),
            volume: mix::impact_volume(i.loudness()),
        });
    }
}

/// Last walk phase of every guard.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct GuardPhases(pub HashMap<Entity, f32>);

/// Every footfall of a walking guard becomes a cue at his feet; a peg leg
/// on a hard floor goes "tock". These are sounds for the player only:
/// guards do not alert each other by walking.
pub fn cue_guard_steps(
    world: Option<Res<StaticWorld>>,
    guards: Query<(Entity, &Transform, &GuardWalk, Option<&GuardInfo>), Without<Carried>>,
    mut phases: ResMut<GuardPhases>,
    mut cues: MessageWriter<Cue>,
) {
    let mut now = HashMap::new();
    for (e, t, walk, info) in &guards {
        let before = phases.0.get(&e).copied().unwrap_or(walk.phase);
        if walk.stride >= MIN_GUARD_STRIDE && foot_down(before, walk.phase) {
            let surface = world.as_deref().map_or(SurfaceKind::default(), |w| {
                surface_at(&w.zones, t.translation)
            });
            let peg = info.and_then(GuardInfo::peg_leg);
            let (sfx, volume) = guard_footfall(surface, planted(walk.phase), peg);
            cues.write(Cue {
                sfx,
                at: Some(t.translation),
                volume,
            });
        }
        now.insert(e, walk.phase);
    }
    phases.0 = now;
}

/// How far open every door was last frame.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct DoorSwings(pub HashMap<Entity, f32>);

/// A door that swings all the way shut slams.
pub fn cue_door_slams(
    doors: Query<(Entity, &Door)>,
    mut swings: ResMut<DoorSwings>,
    mut cues: MessageWriter<Cue>,
) {
    let mut now = HashMap::new();
    for (e, door) in &doors {
        let before = swings.0.get(&e).copied().unwrap_or(door.t);
        if before > 0.0 && door.t <= 0.0 {
            cues.write(Cue {
                sfx: synth::Sfx::DoorThud,
                at: Some(door.spec.hinge),
                volume: DOOR_SLAM_VOLUME,
            });
        }
        now.insert(e, door.t);
    }
    swings.0 = now;
}

/// Plays every cue: a fresh take, a touch of pitch and level variation.
pub fn play_cues(
    mut commands: Commands,
    bank: Option<Res<SoundBank>>,
    mut shuffle: ResMut<Shuffle>,
    mut cues: MessageReader<Cue>,
) {
    let Some(bank) = bank else {
        return;
    };
    for cue in cues.read() {
        let Some(clips) = bank.clips.get(&cue.sfx) else {
            continue;
        };
        let (take, speed, level) = shuffle.0.next(cue.sfx, clips.len());
        let clip = &clips[take];
        play(
            &mut commands,
            Name::new(format!("{:?}", cue.sfx)),
            (&clip.handle, clip.seconds),
            cue.at,
            clip.gain * cue.volume * level,
            speed,
        );
    }
}

/// Mumbles every new subtitle line in its speaker's voice, at the voice level.
pub fn speak_lines(
    mut commands: Commands,
    mut lines: MessageReader<LineStarted>,
    mut sounds: ResMut<Assets<SynthSound>>,
    mut log: ResMut<SoundLog>,
) {
    for line in lines.read() {
        let Some(voice) = voice_of(line.0.voice) else {
            continue;
        };
        let sound = SynthSound::from_pcm(&mumble(&line.0.text, &voice));
        let gain = mix::gain_to(&sound.samples, mix::VOICE_DB);
        let seconds = sound.seconds();
        let handle = sounds.add(sound);
        let words = first_words(&line.0.text, LOGGED_WORDS);
        info!("spoken line: {words}");
        log.spoken += 1;
        play(
            &mut commands,
            Name::new(format!("{}: {words}", line.0.speaker)),
            (&handle, seconds),
            None,
            gain,
            1.0,
        );
    }
}

/// Marks that [`SynthSound`] is registered with Bevy's audio player.
#[derive(Resource)]
struct HeardThroughBevy;

/// Synthesized sound and voices.
///
/// Add it after Bevy's audio plugin, or no sound is ever played; the start
/// stops when the order is wrong. With Bevy's audio plugin present, no
/// `Assets<SynthSound>` store may exist yet: registering the sound type
/// makes a new store and would drop the sounds of an earlier one. Without
/// Bevy's audio plugin (headless runs) an existing store is kept.
#[derive(Debug, Default)]
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            debug_assert!(
                !app.world().contains_resource::<Assets<SynthSound>>(),
                "a sound store made before the game's AudioPlugin would be replaced"
            );
            // Bevy plays an `AudioPlayer<SynthSound>` only through the
            // playback systems this registers (it creates the store too).
            app.add_audio_source::<SynthSound>()
                .insert_resource(HeardThroughBevy);
        } else if !app.world().contains_resource::<Assets<SynthSound>>() {
            // Headless: no audio output, so only the store is needed.
            app.init_asset::<SynthSound>();
        }
        app.init_resource::<Shuffle>()
            .init_resource::<SoundLog>()
            .init_resource::<GuardPhases>()
            .init_resource::<DoorSwings>()
            .add_message::<Sfx>()
            .add_message::<Cue>()
            .add_message::<Impact>()
            .add_message::<FootstepMessage>()
            .add_message::<LandedMessage>()
            .add_message::<LineStarted>()
            .add_message::<MenuSound>()
            .add_message::<crate::guards::GuardEvent>()
            .add_plugins(music::MusicPlugin)
            .add_systems(Startup, build_bank)
            .add_systems(
                PostUpdate,
                (
                    (
                        cue_effects,
                        cue_menu_sounds,
                        cue_player_steps,
                        cue_impacts,
                        cue_guard_steps,
                        cue_door_slams,
                    ),
                    play_cues,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, speak_lines)
            .add_systems(Update, (expire_sounds, fight::request_fight_sounds));
    }

    /// Stops the start when Bevy's audio plugin came after this one: the
    /// game would run, store every sound and play none of them.
    fn finish(&self, app: &mut App) {
        assert!(
            !app.is_plugin_added::<bevy::audio::AudioPlugin>()
                || app.world().contains_resource::<HeardThroughBevy>(),
            "add Bevy's audio plugin before the game's AudioPlugin, or no sound is ever played"
        );
    }
}

#[cfg(test)]
mod tests;
