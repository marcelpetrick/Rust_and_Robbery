// SPDX-License-Identifier: GPL-3.0-or-later
//! Listening tests in numbers for the sounds of a guard's blow (WISH-068):
//! each must sound like what it is, not like a beep, and fit the timing of
//! the blow (design 6.2: a wind-up of 0.6 s, a strike of 0.15 s with the
//! contact at its end).

use super::fight::{CLANG_LEN, GRUNT_LEN, THUD_LEN, WHOOSH_LEN};
use super::floor_tests::{bin_hz, centroid, envelope, rms, share_below, spectrum};
use super::*;
use crate::audio::variety::SPEED_RANGE;

/// Seeds every check runs over: six plain ones and the takes of the bank.
fn seeds() -> impl Iterator<Item = u32> {
    (0..6).chain((0..3).map(crate::audio::take_seed))
}
/// Length of the guard's wind-up in seconds, from the fight rules.
const WIND_UP: f32 = rr_core::ai::fight::WIND_UP as f32 / rr_core::ai::fight::MICROS_PER_SECOND;
/// Length of the guard's strike in seconds; the blade meets at its end.
const STRIKE: f32 = rr_core::ai::fight::STRIKE as f32 / rr_core::ai::fight::MICROS_PER_SECOND;

/// Mean of `measure` over the seeds.
fn mean(sfx: Sfx, measure: fn(&[f32]) -> f32) -> f32 {
    seeds()
        .map(|seed| measure(&synth(sfx, seed).samples))
        .sum::<f32>()
        / seeds().count() as f32
}

/// Index of the loudest sample.
fn loudest(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map_or(0, |(i, _)| i)
}

/// Energy of a stretch of samples.
fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|x| x * x).sum()
}

/// Share of the energy that lies between `from` and `to` seconds.
fn share_between(samples: &[f32], from: f32, to: f32) -> f32 {
    let end = secs(to).min(samples.len());
    energy(&samples[secs(from)..end]) / energy(samples)
}

/// Middle, in seconds, of the loudest 10 ms of a sound (searched in steps
/// of 1 ms): where the ear hears its peak.
fn loudest_block_at(samples: &[f32]) -> f32 {
    let (block, hop) = (secs(0.01), secs(0.001));
    let start = (0..samples.len() - block)
        .step_by(hop)
        .max_by(|a, b| energy(&samples[*a..a + block]).total_cmp(&energy(&samples[*b..b + block])))
        .unwrap_or(0);
    (start + block / 2) as f32 / SR
}

/// Share of the energy in the strongest bin of the mean spectrum: near 1
/// for a pure tone, small for a sound with a body.
fn strongest_bin_share(samples: &[f32]) -> f32 {
    let s = spectrum(samples);
    let total: f32 = s.iter().sum();
    s.iter().copied().fold(0.0, f32::max) / total
}

/// Octave bands from 125 Hz to 8 kHz that hold at least 3 % of the energy.
fn busy_octaves(samples: &[f32]) -> usize {
    let s = spectrum(samples);
    let total: f32 = s.iter().sum();
    (0..6)
        .filter(|octave| {
            let low = 125.0 * 2.0_f32.powi(*octave);
            let band: f32 = s
                .iter()
                .enumerate()
                .filter(|(k, _)| (low..2.0 * low).contains(&bin_hz(*k)))
                .map(|(_, p)| p)
                .sum();
            band >= 0.03 * total
        })
        .count()
}

/// Pitch in hertz of a 1024-sample frame starting at `at` seconds, by
/// autocorrelation between 60 and 400 Hz, or `None` when it is not voiced.
fn pitch_at(samples: &[f32], at: f32) -> Option<f32> {
    const FRAME: usize = 1024;
    let frame = &samples[secs(at)..secs(at) + FRAME];
    let energy = energy(frame).max(1e-9);
    let (lag, corr) = ((SR / 400.0) as usize..(SR / 60.0) as usize)
        .map(|lag| {
            let corr: f32 = frame[..FRAME - lag]
                .iter()
                .zip(&frame[lag..])
                .map(|(a, b)| a * b)
                .sum();
            (lag, corr / energy)
        })
        .fold(
            (0, f32::MIN),
            |best, next| if next.1 > best.1 { next } else { best },
        );
    (corr > 0.4).then_some(SR / lag as f32)
}

/// Peaks of the spectrum between 500 Hz and 8 kHz above a tenth of the
/// strongest, in hertz.
fn partials(samples: &[f32]) -> Vec<f32> {
    let s = spectrum(samples);
    let top = s.iter().copied().fold(0.0, f32::max);
    (1..s.len() - 1)
        .filter(|&k| {
            let hz = bin_hz(k);
            (500.0..8000.0).contains(&hz)
                && s[k] > s[k - 1]
                && s[k] >= s[k + 1]
                && s[k] >= 0.1 * top
        })
        .map(bin_hz)
        .collect()
}

#[test]
fn no_fight_sound_is_a_beep() {
    // A pure tone puts most of its energy in one bin (a plain sine of
    // 120 Hz: 0.61) and one octave. Each of these is layered: noise, a body
    // and its resonances, so no bin holds more than about half of that.
    for sfx in [
        Sfx::GuardGrunt,
        Sfx::GuardWhoosh,
        Sfx::PlayerThud,
        Sfx::SteelClang,
    ] {
        for seed in seeds() {
            let s = synth(sfx, seed).samples;
            let strongest = strongest_bin_share(&s);
            assert!(
                strongest < 0.35,
                "{sfx:?} seed {seed}: one bin holds {strongest}"
            );
            let octaves = busy_octaves(&s);
            assert!(octaves >= 3, "{sfx:?} seed {seed}: {octaves} busy octaves");
        }
    }
}

#[test]
fn a_grunt_is_a_short_low_voice_that_falls_and_ends_inside_the_wind_up() {
    // Even played at the slowest speed it is over before the strike.
    const { assert!(GRUNT_LEN / SPEED_RANGE[0] < WIND_UP) };
    for seed in seeds() {
        let s = synth(Sfx::GuardGrunt, seed).samples;
        assert_eq!(s.len(), secs(GRUNT_LEN), "seed {seed}");
        // The effort comes at once: the loudest part is early.
        let at = loudest(&s) as f32 / SR;
        assert!(at < 0.15, "seed {seed}: loudest at {at}");
        // A low male voice that falls as the breath is pushed out.
        let early = pitch_at(&s, 0.04).expect("voiced at the start");
        let late = pitch_at(&s, 0.2).expect("voiced later on");
        assert!((85.0..170.0).contains(&early), "seed {seed}: {early} Hz");
        assert!(late < early * 0.97, "seed {seed}: {early} to {late} Hz");
        // Chest and throat, not a shout: most energy under 1.5 kHz.
        let low = share_below(&s, 1500.0);
        assert!(low > 0.75, "seed {seed}: {low} under 1.5 kHz");
    }
    // Lower and shorter than the alarm's "HEY!", so it never reads as one.
    for seed in seeds() {
        let grunt = pitch_at(&synth(Sfx::GuardGrunt, seed).samples, 0.04).unwrap();
        let shout = pitch_at(&synth(Sfx::Shout, seed).samples, 0.15).expect("a voiced shout");
        assert!(
            grunt < shout * 0.8,
            "seed {seed}: grunt {grunt} Hz, shout {shout} Hz"
        );
    }
    assert!(synth(Sfx::GuardGrunt, 1).samples.len() < synth(Sfx::Shout, 1).samples.len());
    // Each take is another breath: the pitch differs from take to take.
    let pitches: Vec<f32> = seeds()
        .map(|seed| pitch_at(&synth(Sfx::GuardGrunt, seed).samples, 0.04).unwrap())
        .collect();
    let high = pitches.iter().copied().fold(f32::MIN, f32::max);
    let low = pitches.iter().copied().fold(f32::MAX, f32::min);
    assert!(high > low * 1.06, "pitches {pitches:?}");
}

#[test]
fn a_guard_whoosh_is_heavy_air_that_peaks_at_the_contact() {
    for seed in seeds() {
        let s = synth(Sfx::GuardWhoosh, seed).samples;
        assert_eq!(s.len(), secs(WHOOSH_LEN), "seed {seed}");
        let env = envelope(&s);
        let top = env.iter().copied().fold(0.0, f32::max);
        let peak = loudest_block_at(&s);
        // It swells from nothing and is loudest as the blade arrives,
        // which is the end of the 0.15 s strike at any playback speed.
        let first = env[..secs(0.01)].iter().copied().fold(0.0, f32::max);
        assert!(first < 0.2 * top, "seed {seed}: starts at {first} of {top}");
        let earliest = (STRIKE - 0.05) * SPEED_RANGE[1];
        let latest = STRIKE * SPEED_RANGE[0];
        assert!(
            (earliest..latest).contains(&peak),
            "seed {seed}: peak at {peak}"
        );
        // Air, not a voice or a tone.
        assert!(pitch_at(&s, peak - 0.02).is_none(), "seed {seed}: voiced");
        // The rush falls in pitch once the blade has passed.
        let at_peak = centroid(&s[secs(peak - 0.03)..secs(peak + 0.03)]);
        let after = centroid(&s[secs(peak + 0.06)..secs(peak + 0.16)]);
        assert!(after < at_peak * 0.9, "seed {seed}: {at_peak} then {after}");
    }
    // Heavier than the thief's own swing: lower, and its peak comes sooner.
    let guard = mean(Sfx::GuardWhoosh, centroid);
    let thief = mean(Sfx::SwordSwing, centroid);
    assert!(guard < thief, "guard {guard} thief {thief}");
}

#[test]
fn a_thud_on_the_player_is_dull_short_and_padded() {
    for seed in seeds() {
        let s = synth(Sfx::PlayerThud, seed).samples;
        assert_eq!(s.len(), secs(THUD_LEN), "seed {seed}");
        let at = loudest(&s);
        assert!(at < secs(0.015), "seed {seed}: loudest at {at}");
        let early = share_between(&s, 0.0, 0.12);
        assert!(early > 0.9, "seed {seed}: {early} in the first 0.12 s");
        let low = share_below(&s, 800.0);
        assert!(low > 0.8, "seed {seed}: {low} under 800 Hz");
        // The slap of cloth and leather sits on top of the body.
        let slap = 1.0 - share_below(&s[..secs(0.03)], 1500.0);
        assert!(slap > 0.02, "seed {seed}: {slap} over 1.5 kHz at the slap");
    }
    // Much darker than a blade biting into a guard's coat.
    let thud = mean(Sfx::PlayerThud, centroid);
    let blade = mean(Sfx::BladeHit, centroid);
    assert!(thud < blade * 0.5, "thud {thud} blade {blade}");
}

#[test]
fn a_clang_rings_bright_with_several_inharmonic_partials() {
    for seed in seeds() {
        let s = synth(Sfx::SteelClang, seed).samples;
        assert_eq!(s.len(), secs(CLANG_LEN), "seed {seed}");
        let at = loudest(&s);
        assert!(at < secs(0.015), "seed {seed}: loudest at {at}");
        // It rings on, unlike the dry chock of a blade in a coat, and dies
        // away before its end.
        let ring = share_between(&s, 0.1, CLANG_LEN);
        assert!(ring > 0.25, "seed {seed}: {ring} after 0.1 s");
        let tail = share_between(&s, CLANG_LEN - 0.1, CLANG_LEN);
        assert!(tail < 0.03, "seed {seed}: {tail} in the last 0.1 s");
        // Two blades ring together: several partials, not a harmonic row.
        let found = partials(&s[secs(0.05)..]);
        assert!(found.len() >= 3, "seed {seed}: partials {found:?}");
        let ratio = found[1] / found[0];
        let off = (ratio - ratio.round()).abs();
        assert!(off > 0.08, "seed {seed}: partials {found:?} are harmonic");
        // The strike itself is a burst of noise over the ring.
        let hit = rms(&s[..secs(0.01)]);
        let ring_rms = rms(&s[secs(0.2)..secs(0.21)]);
        assert!(
            hit > ring_rms * 2.0,
            "seed {seed}: hit {hit} ring {ring_rms}"
        );
    }
    let clang = mean(Sfx::SteelClang, centroid);
    let blade = mean(Sfx::BladeHit, centroid);
    assert!(clang > 1500.0, "clang centroid {clang}");
    assert!(clang > blade * 1.2, "clang {clang} blade {blade}");
}
