// SPDX-License-Identifier: GPL-3.0-or-later
//! Levels: how loud each kind of sound plays, and how it fades with distance.
//!
//! Every clip in the bank is brought to the target level of its bus. The
//! level is a gated RMS: the signal is cut into 10 ms blocks, blocks more
//! than [`GATE_DB`] below the loudest block are ignored (so the silent tail
//! of a footstep does not count), and the rest is averaged. This is close in
//! spirit to a loudness meter's gate but has no frequency weighting, so it is
//! not LUFS. A peak ceiling keeps every clip below full scale.

use super::synth::{SAMPLE_RATE, Sfx};

/// Target gated RMS level of effects (doors, arrows, coins), in dBFS.
pub const EFFECTS_DB: f32 = -16.0;
/// Target level of footsteps, landings and creaks: they come often, so they
/// sit below the effects.
pub const STEPS_DB: f32 = -20.0;
/// Target level of the mumbled voices: under the effects, so a door or a
/// horn still cuts through a conversation.
pub const VOICE_DB: f32 = -21.0;
/// Target level of the menu sounds: a little under the effects, so a
/// knock on the table never startles.
pub const UI_DB: f32 = -19.0;
/// Target level of the harp in the menu and the briefing (WISH-071): under
/// every other sound.
pub const MUSIC_DB: f32 = -26.0;
/// Target level of the harp in a job: at least 3 dB under a guard's step on
/// stone 8 m away, so the music never hides one.
pub const JOB_MUSIC_DB: f32 = MUSIC_DB - 16.0;
/// No clip may peak above this (about -1 dBFS).
pub const CEILING: f32 = 0.89;
/// Blocks quieter than the loudest block by more than this are ignored.
pub const GATE_DB: f32 = 30.0;
/// Length of one metering block in samples (10 ms).
pub const BLOCK_LEN: usize = (SAMPLE_RATE / 100) as usize;

/// Spatial scale for world sounds. Bevy plays a spatial sound at
/// `1 / (distance * scale)^2` of its volume, never above 1. At 0.3 a sound
/// is at full volume within 3.3 m and loses 12 dB for every doubling of the
/// distance beyond that.
pub const WORLD_SCALE: f32 = 0.3;

/// Footstep loudness (rules scale) that plays at full volume: running on
/// gravel.
pub const FULL_STEP_LOUDNESS: f32 = 1.35;
/// Impact loudness (rules scale) that plays at full volume.
pub const FULL_IMPACT_LOUDNESS: f32 = 1.5;
/// Curve from rules loudness to playback volume. Below 1 it keeps quiet
/// steps audible while their order stays the same.
pub const VOLUME_CURVE: f32 = 0.7;

/// Mixing bus of a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    /// Footsteps, landings and creaks.
    Steps,
    /// Everything else in the bank.
    Effects,
    /// Mumbled voices.
    Voice,
    /// Menu sounds.
    Ui,
}

impl Bus {
    /// Target level in dBFS.
    pub fn target_db(self) -> f32 {
        match self {
            Self::Steps => STEPS_DB,
            Self::Effects => EFFECTS_DB,
            Self::Voice => VOICE_DB,
            Self::Ui => UI_DB,
        }
    }
}

/// The bus a bank effect plays on.
pub fn bus_of(sfx: Sfx) -> Bus {
    match sfx {
        Sfx::Footstep(_) | Sfx::Landing(_) | Sfx::BoardCreak | Sfx::PegTock => Bus::Steps,
        Sfx::MenuKnock | Sfx::MenuPage | Sfx::MenuCoin | Sfx::MenuBack => Bus::Ui,
        _ => Bus::Effects,
    }
}

/// Decibels of a linear amplitude (for the checks of the mix).
#[cfg(test)]
pub fn db(amplitude: f32) -> f32 {
    20.0 * amplitude.log10()
}

/// Volume of a sound at `distance` metres, as Bevy's spatial audio plays it
/// with [`WORLD_SCALE`] (one ear, ignoring the small gap between the ears);
/// for the checks of the mix.
#[cfg(test)]
pub fn distance_gain(distance: f32) -> f32 {
    let d = distance * WORLD_SCALE;
    (1.0 / (d * d)).min(1.0)
}

/// Linear amplitude of a level in decibels.
pub fn amplitude(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Gated RMS level in dBFS, or `None` for silence.
pub fn level_db(samples: &[f32]) -> Option<f32> {
    let blocks: Vec<f32> = samples
        .chunks(BLOCK_LEN)
        .map(|b| b.iter().map(|s| s * s).sum::<f32>() / b.len() as f32)
        .collect();
    let loudest = blocks.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return None;
    }
    let gate = loudest * amplitude(-GATE_DB).powi(2);
    let kept: Vec<f32> = blocks.into_iter().filter(|p| *p >= gate).collect();
    let mean = kept.iter().sum::<f32>() / kept.len() as f32;
    Some(10.0 * mean.log10())
}

/// Gain that brings a clip to `target_db` without its peak passing
/// [`CEILING`]. Silence keeps a gain of 1.
pub fn gain_to(samples: &[f32], target_db: f32) -> f32 {
    let Some(level) = level_db(samples) else {
        return 1.0;
    };
    let peak = samples.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
    amplitude(target_db - level).min(CEILING / peak)
}

/// Playback volume for a footstep, landing or creak of rules `loudness`.
pub fn step_volume(loudness: f32) -> f32 {
    (loudness.max(0.0) / FULL_STEP_LOUDNESS)
        .powf(VOLUME_CURVE)
        .min(1.0)
}

/// Playback volume for something falling with rules `loudness`.
pub fn impact_volume(loudness: f32) -> f32 {
    (loudness.max(0.0) / FULL_IMPACT_LOUDNESS)
        .powf(VOLUME_CURVE)
        .min(1.0)
}

#[cfg(test)]
mod tests;
