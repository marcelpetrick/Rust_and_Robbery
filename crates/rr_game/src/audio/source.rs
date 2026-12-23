// SPDX-License-Identifier: GPL-3.0-or-later
//! A playable Bevy audio asset that holds synthesized mono PCM in memory.
//!
//! Bevy's own `AudioSource` decodes file formats, and the WAV decoder needs an
//! optional feature. [`SynthSound`] skips decoding: it hands the samples to
//! the audio output as they are, one channel at the stored sample rate.

use std::num::NonZero;
use std::sync::Arc;
use std::time::Duration;

use bevy::asset::Asset;
use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::reflect::TypePath;

use super::synth::{Pcm, SAMPLE_RATE};

/// Rate used when a sound claims a sample rate of 0 Hz.
const FALLBACK_RATE: SampleRate = NonZero::new(SAMPLE_RATE).expect("SAMPLE_RATE is not zero");

/// Nanoseconds per second, for exact durations.
const NANOS_PER_SEC: u64 = 1_000_000_000;

/// In-memory mono PCM that Bevy can play.
///
/// Register it once with `app.add_audio_source::<SynthSound>()`, add sounds
/// to `Assets<SynthSound>` and play the handle with an `AudioPlayer`.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct SynthSound {
    /// Samples per second. A value of 0 plays at [`SAMPLE_RATE`].
    pub sample_rate: u32,
    /// Mono samples in `-1.0..=1.0`, shared between all playing copies.
    pub samples: Arc<[f32]>,
}

impl SynthSound {
    /// Copies synthesized PCM into a playable sound.
    pub fn from_pcm(pcm: &Pcm) -> Self {
        Self {
            sample_rate: pcm.sample_rate,
            samples: Arc::from(pcm.samples.as_slice()),
        }
    }

    /// Length in seconds at normal speed.
    #[allow(
        clippy::cast_precision_loss,
        reason = "clips are far shorter than 2^24 samples, the exact f32 integer limit"
    )]
    pub fn seconds(&self) -> f32 {
        let rate = if self.sample_rate == 0 {
            SAMPLE_RATE
        } else {
            self.sample_rate
        };
        self.samples.len() as f32 / rate as f32
    }
}

/// Streams the samples of one [`SynthSound`] to the audio output.
///
/// It reports one channel and behaves like rodio's `SamplesBuffer`: the whole
/// sound is one span, so `current_span_len` is the full length until the last
/// sample has been read, and 0 after that.
#[derive(Debug, Clone)]
pub struct SynthDecoder {
    /// The shared samples.
    samples: Arc<[f32]>,
    /// Index of the next sample to return.
    position: usize,
    /// Playback rate, never zero.
    rate: SampleRate,
}

impl Iterator for SynthDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let sample = *self.samples.get(self.position)?;
        self.position += 1;
        Some(sample)
    }
}

impl Source for SynthDecoder {
    fn current_span_len(&self) -> Option<usize> {
        let len = self.samples.len();
        Some(if self.position < len { len } else { 0 })
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        let len = self.samples.len() as u64;
        let rate = u64::from(self.rate.get());
        let nanos = (len % rate) * NANOS_PER_SEC / rate;
        Some(Duration::new(len / rate, nanos as u32))
    }
}

impl Decodable for SynthSound {
    type Decoder = SynthDecoder;

    fn decoder(&self) -> SynthDecoder {
        SynthDecoder {
            samples: Arc::clone(&self.samples),
            position: 0,
            rate: NonZero::new(self.sample_rate).unwrap_or(FALLBACK_RATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(sample_rate: u32, samples: &[f32]) -> SynthSound {
        SynthSound::from_pcm(&Pcm {
            sample_rate,
            samples: samples.to_vec(),
        })
    }

    #[test]
    fn from_pcm_copies_rate_and_samples() {
        let sound = sound(8_000, &[0.25, -0.5, 1.0]);
        assert_eq!(sound.sample_rate, 8_000);
        assert_eq!(&*sound.samples, &[0.25, -0.5, 1.0]);
    }

    #[test]
    fn seconds_count_samples_at_the_rate_or_the_default_rate() {
        assert!((sound(4, &[0.0; 6]).seconds() - 1.5).abs() < 1e-6);
        let one_second = vec![0.0; SAMPLE_RATE as usize];
        assert!((sound(0, &one_second).seconds() - 1.0).abs() < 1e-6);
        assert_eq!(sound(8_000, &[]).seconds(), 0.0);
    }

    #[test]
    fn decoder_yields_exactly_the_samples() {
        let decoded: Vec<f32> = sound(4, &[0.5, -0.25, 0.0, 1.0]).decoder().collect();
        assert_eq!(decoded, vec![0.5, -0.25, 0.0, 1.0]);
    }

    #[test]
    fn decoder_reports_mono_and_the_sample_rate() {
        let decoder = sound(11_025, &[0.0]).decoder();
        assert_eq!(decoder.channels().get(), 1);
        assert_eq!(decoder.sample_rate().get(), 11_025);
    }

    #[test]
    fn zero_sample_rate_falls_back_without_panicking() {
        let decoder = sound(0, &[0.0, 0.0]).decoder();
        assert_eq!(decoder.sample_rate().get(), SAMPLE_RATE);
        assert_eq!(decoder.total_duration(), Some(Duration::from_nanos(90_702)));
    }

    #[test]
    fn total_duration_is_exact() {
        let three_halves = sound(2, &[0.0; 3]).decoder();
        assert_eq!(
            three_halves.total_duration(),
            Some(Duration::from_millis(1_500))
        );
        let one_second = sound(SAMPLE_RATE, &vec![0.0; 22_050]).decoder();
        assert_eq!(one_second.total_duration(), Some(Duration::from_secs(1)));
        let one_third = sound(3, &[0.0; 7]).decoder();
        assert_eq!(
            one_third.total_duration(),
            Some(Duration::new(2, 333_333_333))
        );
        let empty = sound(3, &[]).decoder();
        assert_eq!(empty.total_duration(), Some(Duration::ZERO));
    }

    #[test]
    fn span_length_matches_samples_buffer_semantics() {
        let mut decoder = sound(10, &[0.1, 0.2, 0.3]).decoder();
        assert_eq!(decoder.current_span_len(), Some(3));
        assert_eq!(decoder.next(), Some(0.1));
        assert_eq!(decoder.current_span_len(), Some(3));
        assert_eq!(decoder.next(), Some(0.2));
        assert_eq!(decoder.next(), Some(0.3));
        assert_eq!(decoder.current_span_len(), Some(0));
        assert_eq!(decoder.next(), None);
        assert_eq!(decoder.current_span_len(), Some(0));
        assert_eq!(sound(10, &[]).decoder().current_span_len(), Some(0));
    }

    #[test]
    fn decoders_share_samples_and_start_at_the_beginning() {
        let sound = sound(10, &[0.75, -0.75]);
        let mut first = sound.decoder();
        assert_eq!(first.next(), Some(0.75));
        let mut second = sound.decoder();
        assert_eq!(second.next(), Some(0.75));
        assert_eq!(first.next(), Some(-0.75));
        assert_eq!(Arc::strong_count(&sound.samples), 3);
    }

    #[test]
    fn synth_sound_is_a_registrable_audio_asset() {
        fn assert_audio_asset<T: Decodable + Asset>() {}
        assert_audio_asset::<SynthSound>();
    }
}
