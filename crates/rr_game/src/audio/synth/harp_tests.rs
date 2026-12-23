// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks of the harp and its tune (WISH-071): the score, the tuning of
//! every string, the seamless loop, the level range and the job phrases.

use super::harp::{
    HarpString, PEAK, add_wrapped, circular, hz_of, next_pluck, play, pluck_note, pluck_shape,
    ring_len, ring_secs,
};
use super::tune::{
    BAR_EIGHTHS, BAR_SECS, EIGHTH_SECS, FORM, Figure, LEAD_SECS, Note, REST, STRENGTH_JITTER,
    Section, TIMING_JITTER, TUNE_SEED, bar, humanize, job_layout, job_tune, plucks, tune,
    tune_bars,
};
use super::{HARP_SEED, OnePole, Pcm, Rng, SAMPLE_RATE, harp_job_loop, harp_tune, secs};
use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// The tune, rendered once for all checks.
fn menu() -> &'static Pcm {
    static TUNE: OnceLock<Pcm> = OnceLock::new();
    TUNE.get_or_init(harp_tune)
}

/// The job loop, rendered once for all checks.
fn job() -> &'static Pcm {
    static JOB: OnceLock<Pcm> = OnceLock::new();
    JOB.get_or_init(harp_job_loop)
}

/// Power of `x` at `hz` through a Hann window (one bin of a continuous
/// Fourier transform). The phasor turns by multiplication, without a sine
/// per sample.
fn power_at(x: &[f32], hz: f64) -> f64 {
    let n = x.len();
    let step = TAU * hz / f64::from(SAMPLE_RATE);
    let (sin, cos) = step.sin_cos();
    let (mut pr, mut pi) = (1.0_f64, 0.0_f64);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &s) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos();
        let v = f64::from(s) * w;
        re += v * pr;
        im -= v * pi;
        (pr, pi) = (pr * cos - pi * sin, pr * sin + pi * cos);
    }
    re * re + im * im
}

/// The frequency near `expected` with the most power, found in steps of
/// 0.05 cent.
fn measure_hz(x: &[f32], expected: f64) -> f64 {
    let at = |cents: f64| expected * 2.0_f64.powf(cents / 1200.0);
    let best = |from: f64, to: f64, step: f64| {
        let mut best = (from, f64::MIN);
        let mut c = from;
        while c <= to {
            let p = power_at(x, at(c));
            if p > best.1 {
                best = (c, p);
            }
            c += step;
        }
        best.0
    };
    let coarse = best(-60.0, 60.0, 1.0);
    at(best(coarse - 1.0, coarse + 1.0, 0.05))
}

/// Cents from `expected` to `hz`.
fn cents(hz: f64, expected: f64) -> f64 {
    1200.0 * (hz / expected).log2()
}

/// Root-mean-square of a slice.
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Every pitch the harp plays, in the tune or in a job.
fn pitches() -> BTreeSet<u8> {
    tune()
        .0
        .iter()
        .chain(&job_tune().0)
        .map(|n| n.midi)
        .collect()
}

#[test]
fn every_bar_fills_six_eighths() {
    for (bar, _) in tune_bars() {
        let eighths: u8 = bar.melody.iter().map(|(_, len)| len).sum();
        assert_eq!(eighths, BAR_EIGHTHS, "{bar:?}");
    }
}

#[test]
fn the_melody_keeps_to_d_dorian() {
    // D Dorian: D E F G A B C, no sharps and no flats.
    let mode: BTreeSet<u8> = [2, 4, 5, 7, 9, 11, 0].into();
    for (bar, _) in tune_bars() {
        for &(midi, _) in bar.melody {
            if midi != REST {
                assert!(mode.contains(&(midi % 12)), "{midi} is not in D Dorian");
            }
        }
        assert!(mode.contains(&(bar.root % 12)));
    }
}

#[test]
fn the_left_hand_plays_only_open_fifths_and_octaves() {
    for figure in [Figure::Plain, Figure::Flowing, Figure::Close] {
        for &(eighth, interval, strength) in figure.notes() {
            assert!([0, 7, 12, 19].contains(&interval), "{figure:?} {interval}");
            assert!(eighth < BAR_EIGHTHS);
            assert!((0.3..0.7).contains(&strength));
        }
    }
    let figures: BTreeSet<_> = tune_bars().iter().map(|(b, _)| b.figure as u8).collect();
    assert_eq!(figures.len(), 3, "every figure is used");
}

#[test]
fn the_form_has_first_and_second_endings() {
    use Section::{AFirst, AHead, ASecond, BFirst, BHead, BSecond, Opening};
    assert_eq!(
        FORM,
        [
            Opening, AHead, AFirst, AHead, ASecond, BHead, BFirst, BHead, BSecond
        ]
    );
    assert_ne!(AFirst.bars(), ASecond.bars());
    assert_ne!(BFirst.bars(), BSecond.bars());
    // The first endings stop open on A, the second ones come home to D.
    for (ending, last) in [(AFirst, 69), (BFirst, 69), (ASecond, 62), (BSecond, 62)] {
        assert_eq!(ending.bars()[1].melody, &[(last, 6)]);
    }
    assert!(!AHead.is_second_part() && !Opening.is_second_part());
    assert!(BHead.is_second_part() && BFirst.is_second_part() && BSecond.is_second_part());
}

#[test]
fn the_tune_lasts_between_60_and_90_seconds() {
    let (notes, len) = tune();
    assert_eq!(tune_bars().len(), 34);
    assert!((len - 34.0 * BAR_SECS).abs() < 1e-3);
    assert!((60.0..=90.0).contains(&len), "{len}");
    assert!((EIGHTH_SECS - 0.370_370).abs() < 1e-5);
    assert!(notes.len() > 200, "{}", notes.len());
    let pcm = menu();
    assert_eq!(pcm.sample_rate, SAMPLE_RATE);
    assert_eq!(pcm.samples.len(), secs(len));
}

#[test]
fn plucks_follow_the_score_with_accents_and_rolled_chords() {
    let bars = tune_bars();
    let notes = plucks(&bars[2..3], 1.0);
    // Bar one of the first part: D4 on the downbeat, A4 on the second
    // eighth, A4 on the fourth (the second beat), then G4 and A4.
    let melody: Vec<&Note> = notes.iter().filter(|n| n.midi >= 60).collect();
    let times: Vec<f32> = melody.iter().map(|n| n.at).collect();
    let expected = [0.0, 1.0, 3.0, 4.0, 5.0].map(|e| 1.0 + e * EIGHTH_SECS);
    for (t, e) in times.iter().zip(expected) {
        assert!((t - e).abs() < 1e-5);
    }
    assert!((melody[0].strength - 0.90).abs() < 1e-5, "downbeat");
    assert!((melody[2].strength - 0.83).abs() < 1e-5, "second beat");
    assert!((melody[1].strength - 0.78).abs() < 1e-5, "plain");
    // The left hand rolls root and fifth, then plays the octave.
    let low: Vec<&Note> = notes.iter().filter(|n| n.midi < 60).collect();
    assert_eq!(low.iter().map(|n| n.midi).collect::<Vec<_>>(), [38, 45, 50]);
    assert!((low[1].at - low[0].at - 0.035).abs() < 1e-5);
    assert!((low[2].at - 1.0 - 3.0 * EIGHTH_SECS).abs() < 1e-5);
    // The second part sings out more; rests make no sound.
    let second = plucks(&bars[18..19], 0.0);
    assert!(
        second
            .iter()
            .any(|n| (n.strength - 0.78 * 1.08).abs() < 1e-5)
    );
    assert!(plucks(&bars[..1], 0.0).iter().all(|n| n.midi < 60));
}

#[test]
fn a_rest_is_silent_and_a_closing_chord_is_rolled() {
    let half_empty = bar(&[(REST, 3), (62, 3)], 38, Figure::Close);
    let notes = plucks(&[(half_empty, false)], 0.0);
    let played: Vec<u8> = notes.iter().map(|n| n.midi).collect();
    assert_eq!(played, [62, 38, 45, 50]);
    assert!((notes[0].at - 3.0 * EIGHTH_SECS).abs() < 1e-5);
    assert_eq!(notes[1].at, 0.0);
    assert!((notes[3].at - 0.07).abs() < 1e-5);
}

#[test]
fn the_player_varies_timing_and_strength_a_little_and_always_the_same() {
    let bars = tune_bars();
    let plain = plucks(&bars, LEAD_SECS);
    let mut a = plain.clone();
    humanize(&mut a, TUNE_SEED);
    let mut b = plain.clone();
    humanize(&mut b, TUNE_SEED);
    assert_eq!(a, b);
    let mut moved = 0;
    for (p, h) in plain.iter().zip(&a) {
        let dt = (h.at - p.at).abs();
        assert!(dt <= TIMING_JITTER, "{dt}");
        assert!((h.strength / p.strength - 1.0).abs() <= STRENGTH_JITTER + 1e-6);
        moved += usize::from(dt > 0.002);
    }
    assert!(moved > plain.len() / 2, "the timing varies");
    let mut other = plain;
    humanize(&mut other, TUNE_SEED + 1);
    assert_ne!(a, other);
}

#[test]
fn every_string_is_in_tune_within_five_cents() {
    let mut worst = 0.0_f64;
    for midi in pitches() {
        let hz = hz_of(midi);
        let mut rng = Rng::new(u32::from(midi));
        let note = pluck_note(&mut rng, hz, 0.8, secs(0.6));
        let window = &note[secs(0.05)..secs(0.05) + 8_192];
        let off = cents(measure_hz(window, f64::from(hz)), f64::from(hz));
        worst = worst.max(off.abs());
        assert!(
            off.abs() < 5.0,
            "MIDI {midi} ({hz:.2} Hz) is {off:+.2} cents off"
        );
    }
    eprintln!("worst tuning error: {worst:.3} cents");
}

#[test]
fn equal_temperament_has_a440_and_octaves() {
    assert!((hz_of(69) - 440.0).abs() < 1e-3);
    assert!((hz_of(57) - 220.0).abs() < 1e-3);
    assert!((hz_of(62) - 293.665).abs() < 1e-2);
}

#[test]
fn bass_strings_ring_longer_than_treble_strings() {
    assert!((ring_secs(73.42) - 7.0).abs() < 1e-3);
    assert!(ring_secs(hz_of(50)) > ring_secs(hz_of(62)));
    assert!(ring_secs(hz_of(77)) > 1.5);
}

#[test]
fn a_pluck_is_harmonic_decaying_and_starts_without_offset() {
    let hz = hz_of(50);
    let mut rng = Rng::new(7);
    let note = pluck_note(&mut rng, hz, 1.0, secs(2.0));
    let window = &note[secs(0.05)..secs(0.05) + 8_192];
    let f = f64::from(hz);
    let partials: Vec<f64> = (1..=6)
        .map(|k| power_at(window, f * f64::from(k)))
        .collect();
    let between: Vec<f64> = (1..=6)
        .map(|k| power_at(window, f * (f64::from(k) + 0.5)))
        .collect();
    for k in [0, 1, 3] {
        let gap = 10.0 * (partials[k] / between[k]).log10();
        assert!(gap > 25.0, "partial {} stands {gap:.1} dB out", k + 1);
    }
    assert!(partials[0] > partials[1] && partials[0] > partials[3] && partials[0] > partials[5]);
    let early = rms(&note[..secs(0.2)]);
    let late = rms(&note[secs(1.6)..]);
    assert!(late < early * 0.6, "{early} {late}");
    assert!(note.iter().all(|s| s.is_finite()));
    assert_eq!(*note.last().unwrap(), 0.0, "the tail ends in silence");
    let shape = pluck_shape(&mut rng, 100, 0.3);
    assert!(shape.iter().sum::<f32>().abs() < 1e-4, "no offset");
    let top = shape.iter().copied().fold(f32::MIN, f32::max);
    let at = shape.iter().position(|s| *s >= top).unwrap();
    assert!((25..=35).contains(&at), "the finger pulls at 30 %: {at}");
}

#[test]
fn a_string_is_damped_when_it_is_plucked_again() {
    let note = Note {
        at: 1.0,
        midi: 38,
        strength: 0.6,
    };
    assert_eq!(ring_len(&note, 2.0), secs(1.04));
    assert_eq!(ring_len(&note, 20.0), secs(7.0));
    let short = pluck_note(&mut Rng::new(1), 300.0, 1.0, 1);
    assert_eq!(short, vec![0.0]);
}

#[test]
fn the_last_pluck_of_a_string_is_damped_by_its_first_in_the_next_round() {
    let note = |at, midi| Note {
        at,
        midi,
        strength: 0.6,
    };
    let notes = [note(1.0, 38), note(2.0, 50), note(9.0, 38)];
    assert_eq!(next_pluck(&notes, 0, 10.0), 9.0);
    assert_eq!(next_pluck(&notes, 2, 10.0), 11.0);
    // A string plucked once a round rings until it comes round again.
    assert_eq!(next_pluck(&notes, 1, 10.0), 12.0);
}

#[test]
fn a_string_cannot_ring_for_ever() {
    let mut string = HarpString::tuned(hz_of(100), |n| vec![1.0; n]);
    let mut last = 0.0;
    for _ in 0..secs(20.0) {
        last = string.next();
    }
    assert!(last.abs() < 0.01, "{last}");
}

#[test]
fn notes_wrap_round_the_end_of_the_loop() {
    let mut out = vec![0.0; 4];
    add_wrapped(&mut out, 3, &[1.0, 2.0]);
    add_wrapped(&mut out, -1, &[0.5, 0.25]);
    assert_eq!(out, vec![2.25, 0.0, 0.0, 1.5]);
}

#[test]
fn a_circular_filter_has_no_seam() {
    // A one-sample delay run as a circle moves every sample one step on,
    // and the last sample comes round to the first.
    let mut samples = vec![1.0, 2.0, 3.0];
    let mut held = 0.0;
    circular(&mut samples, |x| std::mem::replace(&mut held, x));
    assert_eq!(samples, vec![3.0, 1.0, 2.0]);
}

#[test]
fn a_long_silence_does_not_slow_the_filters_down() {
    // Without help the memory of a filter shrinks to subnormal numbers,
    // which a processor handles many times slower.
    let mut samples = vec![0.0; 100_000];
    samples[0] = 1.0;
    let mut filter = OnePole::new(500.0);
    let mut slow = 0;
    circular(&mut samples, |x| {
        let y = filter.low(x);
        slow += usize::from(y.is_subnormal());
        y
    });
    assert_eq!(slow, 0);
    assert!(samples[99_999].abs() < 1e-19, "and nobody hears the help");
}

#[test]
fn a_pluck_starts_without_a_click() {
    let note = pluck_note(&mut Rng::new(3), 110.0, 1.0, secs(0.5));
    assert_eq!(note[0], 0.0);
    let steps: Vec<f32> = note.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let first = steps[..secs(0.005)].iter().copied().fold(0.0, f32::max);
    let all = steps.iter().copied().fold(0.0, f32::max);
    assert!(first < 0.05 && all < 0.05, "{first} {all}");
}

#[test]
fn the_tune_is_bounded_and_the_same_every_time() {
    let pcm = menu();
    assert!(pcm.samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    assert!((pcm.peak() - PEAK).abs() < 1e-4, "{}", pcm.peak());
    let (notes, len) = tune();
    assert_eq!(play(&notes, len, HARP_SEED), pcm.samples);
}

/// The step from the last sample of a loop to its first, and the largest
/// step between neighbours within 10 ms on either side of it.
fn join_and_near(s: &[f32]) -> (f32, f32) {
    let n = s.len();
    let w = secs(0.010);
    let step = |p: &[f32]| (p[1] - p[0]).abs();
    let near = s[n - 1 - w..]
        .windows(2)
        .chain(s[..=w].windows(2))
        .map(step)
        .fold(0.0, f32::max);
    ((s[0] - s[n - 1]).abs(), near)
}

/// Whether a loop joins with no larger step than those around the join.
fn joins_smoothly(s: &[f32]) -> bool {
    let (join, near) = join_and_near(s);
    join <= near
}

#[test]
fn the_join_check_finds_a_cut() {
    // A quiet tone of exactly 100 periods, with a loud rattle in the middle,
    // loops without a seam ...
    let mut s: Vec<f32> = (0..44_100)
        .map(|i| 0.1 * (std::f32::consts::TAU * i as f32 / 441.0).cos())
        .collect();
    for (i, x) in s[20_000..22_000].iter_mut().enumerate() {
        *x = if i % 2 == 0 { 0.3 } else { -0.3 };
    }
    assert!(joins_smoothly(&s));
    // ... until its last 100 samples are cut off.
    s.truncate(44_000);
    assert!(!joins_smoothly(&s));
}

#[test]
fn the_loop_joins_without_a_click() {
    let s = &menu().samples;
    let (join, near) = join_and_near(s);
    eprintln!("join step {join}, largest step within 10 ms {near}");
    assert!(join <= near, "join step {join} against {near} within 10 ms");
    // The last notes ring on into the start of the loop.
    let lead = rms(&s[..secs(LEAD_SECS) - secs(TIMING_JITTER)]);
    assert!(lead > 0.01, "{lead}");
}

#[test]
fn a_job_starts_in_silence_and_plays_three_phrases() {
    let (phrases, tail) = job_layout();
    assert_eq!(phrases.len(), 3);
    assert!(
        phrases
            .iter()
            .all(|(silence, bars)| *silence >= 18.0 && bars.len() == 4)
    );
    assert!(tail >= 20.0);
    let pcm = job();
    assert!(pcm.samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    let quiet = pcm.samples[..secs(17.9)]
        .iter()
        .fold(0.0_f32, |p, s| p.max(s.abs()));
    assert!(quiet < 1e-4, "{quiet}");
    // Count the phrases: runs of loud 1 s blocks.
    let loud: Vec<bool> = pcm
        .samples
        .chunks(secs(1.0))
        .map(|b| rms(b) > 0.01)
        .collect();
    let starts = loud.windows(2).filter(|w| !w[0] && w[1]).count();
    assert_eq!(starts, 3);
    let (_, len) = job_tune();
    assert!((115.0..135.0).contains(&len), "{len}");
}
