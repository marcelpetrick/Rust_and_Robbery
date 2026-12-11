// SPDX-License-Identifier: GPL-3.0-or-later
//! Listening tests in numbers: each animal must sound like what it is.

use super::animals::swell;
use super::floor_tests::{centroid, envelope, rms, share_below};
use super::*;
use std::collections::HashSet;

/// Length of an analysis frame for pitch tracking.
const FRAME: usize = 1024;

/// Sign changes per sample: noise has a high rate, a low voice a low one.
fn zcr(samples: &[f32]) -> f32 {
    let crossings = samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    crossings as f32 / samples.len() as f32
}

/// Pitch in hertz and periodicity (0 for noise, near 1 for a clean tone) of
/// every half-overlapping frame, searching between `lo` and `hi` hertz. The
/// highest pitch that is nearly as periodic as the best one wins, so a note
/// is not mistaken for the octave below it.
fn track(samples: &[f32], lo: f32, hi: f32) -> Vec<(f32, f32)> {
    let first = (SR / hi) as usize;
    let last = (SR / lo) as usize;
    samples
        .windows(FRAME)
        .step_by(FRAME / 2)
        .map(|frame| {
            let energy: f32 = frame.iter().map(|s| s * s).sum();
            let corr: Vec<f32> = (first..=last)
                .map(|lag| {
                    let sum: f32 = frame[..FRAME - lag]
                        .iter()
                        .zip(&frame[lag..])
                        .map(|(a, b)| a * b)
                        .sum();
                    sum / energy.max(1e-9)
                })
                .collect();
            let best = corr.iter().copied().fold(f32::MIN, f32::max);
            let mut i = corr.iter().position(|&c| c >= 0.9 * best).unwrap_or(0);
            while i + 1 < corr.len() && corr[i + 1] > corr[i] {
                i += 1;
            }
            (SR / (first + i) as f32, corr[i])
        })
        .collect()
}

/// Median pitch of a stretch of sound, in hertz.
fn median_pitch(samples: &[f32], lo: f32, hi: f32) -> f32 {
    let mut pitches: Vec<f32> = track(samples, lo, hi).iter().map(|f| f.0).collect();
    pitches.sort_by(f32::total_cmp);
    pitches[pitches.len() / 2]
}

/// Highest periodicity of any frame: noise stays low, a tone gets close to 1.
fn best_periodicity(samples: &[f32], lo: f32, hi: f32) -> f32 {
    track(samples, lo, hi)
        .iter()
        .map(|f| f.1)
        .fold(0.0, f32::max)
}

/// Lowest periodicity of any frame.
fn worst_periodicity(samples: &[f32], lo: f32, hi: f32) -> f32 {
    track(samples, lo, hi)
        .iter()
        .map(|f| f.1)
        .fold(f32::MAX, f32::min)
}

/// A slice of a sound between two moments in seconds.
fn part(pcm: &Pcm, from: f32, to: f32) -> &[f32] {
    &pcm.samples[secs(from)..secs(to)]
}

/// Number of separate loud lumps: the energy rises above 40% of the top and
/// has to fall below 15% before the next lump counts.
fn lumps(samples: &[f32]) -> usize {
    let mut smooth = OnePole::new(25.0);
    let env: Vec<f32> = samples.iter().map(|s| smooth.low(s.abs())).collect();
    let top = env.iter().copied().fold(0.0, f32::max);
    let (mut count, mut ready) = (0, true);
    for e in env {
        if ready && e > 0.3 * top {
            count += 1;
            ready = false;
        } else if e < 0.12 * top {
            ready = true;
        }
    }
    count
}

/// Seconds until the energy envelope first reaches 80% of its top.
fn rise_time(samples: &[f32]) -> f32 {
    let env = envelope(samples);
    let top = env.iter().copied().fold(0.0, f32::max);
    env.iter().position(|&e| e >= 0.8 * top).unwrap_or(0) as f32 / SR
}

/// How often the energy envelope repeats, in hertz, by autocorrelation over
/// the steady middle of the sound.
fn pulse_rate(samples: &[f32]) -> f32 {
    let env = envelope(&samples[secs(0.3)..secs(1.1)]);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let flat: Vec<f32> = env.iter().map(|e| e - mean).collect();
    let (first, last) = ((SR / 60.0) as usize, (SR / 12.0) as usize);
    let (lag, _) = (first..=last)
        .map(|lag| {
            let sum: f32 = flat.iter().zip(&flat[lag..]).map(|(a, b)| a * b).sum();
            (lag, sum)
        })
        .fold(
            (0, f32::MIN),
            |best, next| {
                if next.1 > best.1 { next } else { best }
            },
        );
    SR / lag as f32
}

const ANIMALS: [Sfx; 8] = [
    Sfx::CatHiss,
    Sfx::CatScream,
    Sfx::CatMeow,
    Sfx::CatPurr,
    Sfx::DogBark,
    Sfx::DogGrowl,
    Sfx::DogChew,
    Sfx::DogWhine,
];

/// Seeds every test below runs over: four small ones and the three seeds the
/// game itself uses for the takes of a sound.
const SEEDS: [u32; 7] = [0, 1, 2, 3, 0x5EED, 0x5EED + 7_919, 0x5EED + 2 * 7_919];

#[test]
fn swell_rises_holds_and_falls() {
    assert_eq!(swell(0.0, 1.0, 0.1, 0.1), 0.0);
    assert_eq!(swell(1.0, 1.0, 0.1, 0.1), 0.0);
    assert_eq!(swell(0.5, 1.0, 0.1, 0.1), 1.0);
    assert!((swell(0.05, 1.0, 0.1, 0.1) - 0.5).abs() < 1e-5);
    assert!((swell(0.95, 1.0, 0.1, 0.1) - 0.5).abs() < 1e-5);
}

#[test]
fn animal_sounds_have_their_lengths() {
    let expected = [
        (Sfx::CatHiss, 0.7..=1.0),
        (Sfx::CatScream, 1.0..=1.4),
        (Sfx::CatMeow, 0.4..=0.6),
        (Sfx::CatPurr, 1.2..=1.5),
        (Sfx::DogBark, 0.4..=0.6),
        (Sfx::DogGrowl, 1.0..=1.4),
        (Sfx::DogChew, 0.8..=1.2),
        (Sfx::DogWhine, 0.6..=1.0),
    ];
    assert_eq!(expected.len(), ANIMALS.len());
    for (sfx, range) in expected {
        let secs = synth(sfx, 1).duration_secs();
        assert!(range.contains(&secs), "{sfx:?} lasts {secs} s");
    }
}

#[test]
fn every_take_of_every_animal_is_different() {
    let mut seen = HashSet::new();
    for sfx in ANIMALS {
        for seed in SEEDS {
            let bits: Vec<u32> = synth(sfx, seed)
                .samples
                .iter()
                .map(|s| s.to_bits())
                .collect();
            assert!(seen.insert(bits), "{sfx:?} seed {seed} repeats a take");
        }
    }
}

#[test]
fn cat_hiss_is_breathy_noise_with_a_sharp_onset() {
    for seed in SEEDS {
        let hiss = synth(Sfx::CatHiss, seed);
        let s = &hiss.samples;
        assert!(zcr(s) > 0.4, "seed {seed}: crossing rate {}", zcr(s));
        assert!(centroid(s) > 3000.0, "seed {seed}: {}", centroid(s));
        let tone = best_periodicity(s, 60.0, 1800.0);
        assert!(tone < 0.3, "seed {seed}: periodicity {tone}");
        assert!(rise_time(s) < 0.015, "seed {seed}: {}", rise_time(s));
        // It stays loud where the doused flame has already died away.
        let old = synth(Sfx::Hiss, seed);
        let kept = rms(part(&hiss, 0.5, 0.65)) / rms(part(&hiss, 0.05, 0.2));
        let died = rms(part(&old, 0.5, 0.65)) / rms(part(&old, 0.05, 0.2));
        assert!(kept > 0.55, "seed {seed}: kept {kept}");
        assert!(died < 0.45, "seed {seed}: died {died}");
    }
}

#[test]
fn cat_scream_is_a_loud_harsh_swoop_up_and_down() {
    for seed in SEEDS {
        let scream = synth(Sfx::CatScream, seed);
        let rising = median_pitch(part(&scream, 0.0, 0.25), 300.0, 1500.0);
        let top = median_pitch(part(&scream, 0.4, 0.6), 300.0, 1500.0);
        let falling = median_pitch(part(&scream, 0.95, 1.2), 300.0, 1500.0);
        assert!(top > 1.4 * rising, "seed {seed}: {rising} then {top}");
        assert!(top > 1.8 * falling, "seed {seed}: {top} then {falling}");
        assert!((700.0..1100.0).contains(&top), "seed {seed}: top {top}");
        let steady = worst_periodicity(&scream.samples, 300.0, 1500.0);
        assert!(steady > 0.6, "seed {seed}: pitched, but only {steady}");
        let harsh = 1.0 - share_below(&scream.samples, 1500.0);
        assert!(harsh > 0.1, "seed {seed}: only {harsh} above 1.5 kHz");
        assert!(scream.peak() > synth(Sfx::CatMeow, seed).peak());
    }
}

#[test]
fn cat_meow_is_short_and_asks() {
    for seed in SEEDS {
        let meow = synth(Sfx::CatMeow, seed);
        let scream = synth(Sfx::CatScream, seed);
        assert!(meow.samples.len() * 2 < scream.samples.len());
        let start = median_pitch(part(&meow, 0.0, 0.15), 300.0, 1500.0);
        let end = median_pitch(part(&meow, 0.35, 0.5), 300.0, 1500.0);
        assert!(end > 1.3 * start, "seed {seed}: {start} then {end}");
        let steady = worst_periodicity(&meow.samples, 300.0, 1500.0);
        assert!(steady > 0.85, "seed {seed}: pitched, but only {steady}");
    }
}

#[test]
fn cat_purr_pulses_about_twenty_five_times_a_second() {
    for seed in SEEDS {
        let purr = synth(Sfx::CatPurr, seed);
        let rate = pulse_rate(&purr.samples);
        assert!((20.0..30.0).contains(&rate), "seed {seed}: {rate} Hz");
        // Breath, not a note.
        let tone = best_periodicity(&purr.samples, 60.0, 1800.0);
        assert!(tone < 0.5, "seed {seed}: periodicity {tone}");
        assert!(zcr(&purr.samples) > 0.05, "seed {seed}");
    }
}

#[test]
fn dog_bark_is_two_sharp_pitched_woofs() {
    for seed in SEEDS {
        let bark = synth(Sfx::DogBark, seed);
        assert_eq!(lumps(&bark.samples), 2, "seed {seed}");
        assert!(rise_time(&bark.samples) < 0.01, "seed {seed}");
        let pitch = median_pitch(part(&bark, 0.0, 0.15), 100.0, 500.0);
        assert!((180.0..320.0).contains(&pitch), "seed {seed}: {pitch}");
        let tone = best_periodicity(&bark.samples, 100.0, 500.0);
        assert!(tone > 0.8, "seed {seed}: periodicity {tone}");
        let growl = synth(Sfx::DogGrowl, seed);
        let low = median_pitch(&growl.samples, 40.0, 120.0);
        assert!(pitch > 2.5 * low, "seed {seed}: bark {pitch} growl {low}");
    }
}

#[test]
fn dog_growl_is_low_and_rough() {
    for seed in SEEDS {
        let growl = synth(Sfx::DogGrowl, seed);
        let s = &growl.samples;
        let pitch = median_pitch(s, 40.0, 120.0);
        assert!((45.0..85.0).contains(&pitch), "seed {seed}: {pitch}");
        // A low pulse train, but ragged: never as clean as a bark.
        assert!(best_periodicity(s, 40.0, 120.0) > 0.5, "seed {seed}");
        assert!(worst_periodicity(s, 40.0, 120.0) < 0.4, "seed {seed}");
        let bark = synth(Sfx::DogBark, seed);
        assert!(centroid(s) < 400.0, "seed {seed}: {}", centroid(s));
        assert!(centroid(s) < 0.7 * centroid(&bark.samples), "seed {seed}");
        assert!(share_below(s, 300.0) > 0.3, "seed {seed}");
        let hiss = synth(Sfx::CatHiss, seed);
        assert!(centroid(&hiss.samples) > 10.0 * centroid(s), "seed {seed}");
    }
}

#[test]
fn dog_chew_has_separate_bites_and_a_crunch() {
    for seed in SEEDS {
        let chew = synth(Sfx::DogChew, seed);
        // Four wet bites and the crunch after them.
        assert_eq!(lumps(&chew.samples), 5, "seed {seed}");
        let crunch = rms(part(&chew, 0.84, 0.95));
        let bites = rms(part(&chew, 0.0, 0.8));
        assert!(crunch > 0.3 * bites, "seed {seed}: {crunch} vs {bites}");
        assert!(centroid(&chew.samples) > 800.0, "seed {seed}");
    }
}

#[test]
fn dog_whine_is_high_nasal_and_falls() {
    for seed in SEEDS {
        let whine = synth(Sfx::DogWhine, seed);
        let start = median_pitch(part(&whine, 0.0, 0.25), 300.0, 1800.0);
        let middle = median_pitch(part(&whine, 0.3, 0.5), 300.0, 1800.0);
        let end = median_pitch(part(&whine, 0.55, 0.75), 300.0, 1800.0);
        assert!(start > middle && middle > end, "seed {seed}");
        assert!(start > 1.3 * end, "seed {seed}: {start} then {end}");
        assert!((600.0..1400.0).contains(&end), "seed {seed}: end {end}");
        let steady = worst_periodicity(&whine.samples, 300.0, 1800.0);
        assert!(steady > 0.8, "seed {seed}: pitched, but only {steady}");
        let bark = median_pitch(part(&synth(Sfx::DogBark, seed), 0.0, 0.15), 100.0, 500.0);
        assert!(start > 3.0 * bark, "seed {seed}: whine {start} bark {bark}");
    }
}
