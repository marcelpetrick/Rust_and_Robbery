// SPDX-License-Identifier: GPL-3.0-or-later
//! Listening tests in numbers: each floor must sound like what it is.

use super::chest::clank_times;
use super::*;
use std::collections::HashSet;

/// Root mean square of a buffer.
pub(super) fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Hop between analysis frames.
const HOP: usize = 256;
/// Length of an analysis frame.
const FRAME: usize = 512;

/// Power spectrum of one frame (naive DFT, Hann window), bins 0..FRAME/2.
fn power(frame: &[f32]) -> Vec<f32> {
    let n = frame.len();
    (0..n / 2)
        .map(|k| {
            let (mut re, mut im) = (0.0_f32, 0.0_f32);
            for (i, s) in frame.iter().enumerate() {
                let w = s * (PI * i as f32 / n as f32).sin().powi(2);
                let a = TAU * (k * i) as f32 / n as f32;
                re += w * a.cos();
                im -= w * a.sin();
            }
            re * re + im * im
        })
        .collect()
}

/// Energy-weighted mean spectrum over the whole sound.
pub(super) fn spectrum(samples: &[f32]) -> Vec<f32> {
    let mut sum = vec![0.0; FRAME / 2];
    let mut padded = samples.to_vec();
    padded.resize(samples.len().max(FRAME), 0.0);
    for frame in padded.windows(FRAME).step_by(HOP) {
        for (acc, p) in sum.iter_mut().zip(power(frame)) {
            *acc += p;
        }
    }
    sum
}

/// Hertz of one spectrum bin.
pub(super) fn bin_hz(k: usize) -> f32 {
    k as f32 * SR / FRAME as f32
}

/// Spectral centroid in hertz: where the energy sits on average.
pub(super) fn centroid(samples: &[f32]) -> f32 {
    let s = spectrum(samples);
    let total: f32 = s.iter().sum();
    s.iter()
        .enumerate()
        .map(|(k, p)| bin_hz(k) * p)
        .sum::<f32>()
        / total
}

/// Share of the energy below `hz`.
pub(super) fn share_below(samples: &[f32], hz: f32) -> f32 {
    let s = spectrum(samples);
    let total: f32 = s.iter().sum();
    s.iter()
        .enumerate()
        .filter(|(k, _)| bin_hz(*k) < hz)
        .map(|(_, p)| p)
        .sum::<f32>()
        / total
}

/// Mean centroid of a floor's footstep over several seeds.
fn step_centroid(floor: Floor) -> f32 {
    (0..4)
        .map(|seed| centroid(&synth(Sfx::Footstep(floor), seed).samples))
        .sum::<f32>()
        / 4.0
}

/// Envelope: absolute value smoothed over about 1.5 ms.
pub(super) fn envelope(samples: &[f32]) -> Vec<f32> {
    let mut lp = OnePole::new(100.0);
    samples.iter().map(|s| lp.low(s.abs())).collect()
}

/// Times (s) of envelope peaks above `share` of the loudest, at least
/// `gap` seconds apart.
pub(super) fn onsets(samples: &[f32], share: f32, gap: f32) -> Vec<f32> {
    let env = envelope(samples);
    let top = env.iter().copied().fold(0.0, f32::max);
    let mut found: Vec<f32> = Vec::new();
    for i in 1..env.len() - 1 {
        let t = i as f32 / SR;
        let is_peak = env[i] >= env[i - 1] && env[i] > env[i + 1] && env[i] >= top * share;
        if is_peak && found.last().is_none_or(|last| t - last >= gap) {
            found.push(t);
        }
    }
    found
}

#[test]
fn spectra_order_soft_floors_below_hard_ones() {
    let c = |f| step_centroid(f);
    let (carpet, earth, grass, straw) = (
        c(Floor::Carpet),
        c(Floor::Earth),
        c(Floor::Grass),
        c(Floor::Straw),
    );
    let (wood, stone, cobble, gravel) = (
        c(Floor::Wood),
        c(Floor::Stone),
        c(Floor::Cobble),
        c(Floor::Gravel),
    );
    let all = [carpet, earth, grass, straw, wood, stone, cobble, gravel];
    assert!(
        all.iter()
            .all(|x| *x > carpet || (*x - carpet).abs() < f32::EPSILON),
        "{all:?}"
    );
    assert!(carpet < earth && earth < straw && earth < grass, "{all:?}");
    assert!(wood < stone && stone < cobble, "{all:?}");
    assert!(grass < stone && earth < wood && wood < straw, "{all:?}");
    assert!(gravel > wood && gravel > straw, "{all:?}");
    assert!(carpet < 400.0, "a rug is muffled: {carpet}");
    assert!(stone > 1500.0, "stone is crisp: {stone}");
}

#[test]
fn wood_knocks_low_and_hollow() {
    for seed in 0..4 {
        let wood = synth(Sfx::Footstep(Floor::Wood), seed).samples;
        let stone = synth(Sfx::Footstep(Floor::Stone), seed).samples;
        let (w, s) = (share_below(&wood, 800.0), share_below(&stone, 800.0));
        assert!(w > 0.6, "seed {seed}: wood {w} stone {s}");
        assert!(s < 0.35, "seed {seed}: wood {w} stone {s}");
    }
}

#[test]
fn stone_goes_clack_clack() {
    for seed in 0..6 {
        let pcm = synth(Sfx::Footstep(Floor::Stone), seed);
        let hits = onsets(&pcm.samples, 0.4, 0.04);
        assert!(hits.len() >= 2, "seed {seed}: {hits:?}");
        assert!(hits[0] < 0.01, "heel first: {hits:?}");
        let gap = hits[1] - hits[0];
        assert!(
            (0.06..0.12).contains(&gap),
            "seed {seed}: heel to toe {gap}"
        );
    }
}

#[test]
fn stone_rooms_answer_and_soft_floors_do_not_ring() {
    // The echoes add energy after the heel, before the toe.
    let pcm = synth(Sfx::Footstep(Floor::Stone), 3);
    let early = &pcm.samples[secs(0.012)..secs(0.05)];
    let rug = synth(Sfx::Footstep(Floor::Carpet), 3);
    let rug_early = &rug.samples[secs(0.012)..secs(0.05)];
    let ratio = |s: &[f32], all: &[f32]| {
        s.iter().map(|x| x * x).sum::<f32>() / all.iter().map(|x| x * x).sum::<f32>()
    };
    assert!(ratio(early, &pcm.samples) > 0.05);
    assert!(centroid(rug_early) < 600.0);
}

#[test]
fn gravel_crunches_in_many_grains() {
    for seed in 0..4 {
        let gravel = synth(Sfx::Footstep(Floor::Gravel), seed).samples;
        let stone = synth(Sfx::Footstep(Floor::Stone), seed).samples;
        let grains = onsets(&gravel, 0.1, 0.004).len();
        let clacks = onsets(&stone, 0.1, 0.004).len();
        assert!(grains >= 10, "seed {seed}: {grains} grains");
        assert!(grains > 2 * clacks, "seed {seed}: {grains} vs {clacks}");
    }
}

#[test]
fn board_creaks_are_slow_and_pitched() {
    for seed in 0..4 {
        let pcm = synth(Sfx::BoardCreak, seed);
        assert!(pcm.duration_secs() >= 0.3 && pcm.duration_secs() <= 0.46);
        let c = centroid(&pcm.samples);
        assert!((400.0..2000.0).contains(&c), "seed {seed}: {c}");
    }
    // Every take has its own pitch.
    let a = centroid(&synth(Sfx::BoardCreak, 1).samples);
    let b = centroid(&synth(Sfx::BoardCreak, 2).samples);
    assert!((a - b).abs() > 10.0, "{a} {b}");
}

#[test]
fn dropped_things_bounce_on_hard_floors_only() {
    for seed in 0..4 {
        let stone = synth(Sfx::Drop(Floor::Stone), seed).samples;
        let rug = synth(Sfx::Drop(Floor::Carpet), seed).samples;
        let late = |s: &[f32]| rms(&s[secs(0.1)..secs(0.25)]) / rms(s);
        assert!(late(&stone) > 2.0 * late(&rug), "seed {seed}");
    }
}

#[test]
fn every_floor_sound_is_clean() {
    let floors = Floor::ALL
        .iter()
        .flat_map(|&f| [Sfx::Footstep(f), Sfx::Landing(f), Sfx::Drop(f)]);
    let extra = [
        Sfx::BoardCreak,
        Sfx::MeatSlap,
        Sfx::ChestLid,
        Sfx::ChestCreakFast,
        Sfx::ChestCreakSlow,
        Sfx::LockRattle,
        Sfx::CatHiss,
        Sfx::CatScream,
        Sfx::CatMeow,
        Sfx::CatPurr,
        Sfx::DogBark,
        Sfx::DogGrowl,
        Sfx::DogChew,
        Sfx::DogWhine,
        Sfx::Rustle,
        Sfx::PegTock,
        Sfx::GuardGrunt,
        Sfx::GuardWhoosh,
        Sfx::PlayerThud,
        Sfx::SteelClang,
    ];
    for sfx in floors.chain(extra) {
        for seed in 0..3 {
            let s = synth(sfx, seed).samples;
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(mean.abs() < 0.02 * rms(&s), "{sfx:?} DC {mean}");
            assert!(s.iter().all(|x| x.abs() <= 0.9), "{sfx:?} clips");
            // Click-free: both ends are exactly silent and ramp from there.
            let last = s.len() - 1;
            assert!(s[0] == 0.0 && s[1].abs() < 0.03, "{sfx:?} start");
            assert!(s[last] == 0.0 && s[last - 1].abs() < 0.01, "{sfx:?} end");
        }
    }
}

#[test]
fn a_peg_goes_tock_once_short_and_woody() {
    // The bank keeps three takes of the tock.
    for seed in 0..3 {
        let tock = synth(Sfx::PegTock, seed).samples;
        let wood = synth(Sfx::Footstep(Floor::Wood), seed).samples;
        let stone = synth(Sfx::Footstep(Floor::Stone), seed).samples;
        // One hit, no heel and toe: a peg lands all at once.
        let hits = onsets(&tock, 0.4, 0.04);
        assert_eq!(hits.len(), 1, "seed {seed}: {hits:?}");
        assert!(hits[0] < 0.01, "seed {seed}: {hits:?}");
        // Short: nearly all of it is over within 60 ms.
        let total: f32 = tock.iter().map(|x| x * x).sum();
        let early: f32 = tock[..secs(0.06)].iter().map(|x| x * x).sum();
        assert!(early > 0.9 * total, "seed {seed}: {}", early / total);
        // The hollow ring of the turned wood sits between the low thud of a
        // booted step on boards and the bright clack of stone.
        let c = centroid(&tock);
        assert!((700.0..1500.0).contains(&c), "seed {seed}: {c}");
        assert!(
            c > centroid(&wood) && c < centroid(&stone),
            "seed {seed}: {c}"
        );
        assert!(share_below(&tock, 300.0) < 0.5 * share_below(&wood, 300.0));
        // Its loudest band is the ring of the peg near 820 Hz.
        let s = spectrum(&tock);
        let loudest = (0..s.len()).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
        assert!((700.0..950.0).contains(&bin_hz(loudest)), "seed {seed}");
    }
    // The takes differ a little in pitch.
    let a = centroid(&synth(Sfx::PegTock, 0).samples);
    let b = centroid(&synth(Sfx::PegTock, 1).samples);
    assert!((a - b).abs() > 5.0 && (a - b).abs() < 150.0, "{a} {b}");
}

#[test]
fn leaves_rustle_bright_crackly_and_short() {
    let grass = step_centroid(Floor::Grass);
    let mut takes = Vec::new();
    for seed in 0..4 {
        let s = synth(Sfx::Rustle, seed).samples;
        // Half a second: long enough to hear, short enough for every step.
        assert_eq!(s.len(), secs(super::leaves::LEAVES_LEN), "seed {seed}");
        // Leaves are bright: the energy sits high, above a grass step, and
        // almost none of it is a low thump.
        let c = centroid(&s);
        assert!((2_000.0..6_000.0).contains(&c), "seed {seed}: centroid {c}");
        assert!(c > grass, "seed {seed}: {c} vs grass {grass}");
        assert!(share_below(&s, 300.0) < 0.05, "seed {seed}: too boomy");
        // Many small crackles, not one hit.
        let hits = onsets(&s, 0.2, 0.01).len();
        assert!(hits >= 6, "seed {seed}: {hits} crackles");
        // The middle of the push is busier than its ends.
        let middle = rms(&s[secs(0.15)..secs(0.35)]);
        let tail = rms(&s[secs(0.42)..]);
        assert!(middle > 2.0 * tail, "seed {seed}: {middle} vs {tail}");
        takes.push(s);
    }
    assert_ne!(takes[0], takes[1]);
}

/// Minimal sanity check of the analysis itself.
#[test]
fn analysis_finds_a_tone_and_two_hits() {
    let tone: Vec<f32> = (0..secs(0.2))
        .map(|i| (TAU * 1000.0 * i as f32 / SR).sin())
        .collect();
    assert!((centroid(&tone) - 1000.0).abs() < 60.0);
    assert!(share_below(&tone, 800.0) < 0.05);
    let mut hits = vec![0.0; secs(0.3)];
    hits[secs(0.05)] = 1.0;
    hits[secs(0.15)] = 1.0;
    let found = onsets(&hits, 0.5, 0.04);
    assert_eq!(found.len(), 2);
    assert!((found[1] - found[0] - 0.1).abs() < 0.002);
}

#[test]
fn a_yanked_lid_squeals_upward_and_knocks_at_the_end() {
    for seed in 0..4 {
        let pcm = synth(Sfx::ChestCreakFast, seed);
        let s = &pcm.samples;
        let early = centroid(&s[..secs(0.2)]);
        let late = centroid(&s[secs(0.3)..secs(0.48)]);
        assert!(late > 1.2 * early, "seed {seed}: {early} -> {late}");
        // The knock is the loudest thing, right where the squeal ends.
        let knock = onsets(s, 0.6, 0.05);
        assert!((knock[0] - 0.5).abs() < 0.02, "seed {seed}: {knock:?}");
        let tail = &s[secs(0.52)..];
        assert!(share_below(tail, 300.0) > 0.3, "seed {seed}");
    }
}

#[test]
fn an_eased_lid_is_longer_softer_and_lower_than_a_yanked_one() {
    for seed in 0..4 {
        let fast = synth(Sfx::ChestCreakFast, seed);
        let slow = synth(Sfx::ChestCreakSlow, seed);
        assert!(
            slow.duration_secs() > 2.0 * fast.duration_secs(),
            "seed {seed}"
        );
        assert!(slow.peak() < 0.5 * fast.peak(), "seed {seed}");
        assert!(rms(&slow.samples) < 0.3 * rms(&fast.samples), "seed {seed}");
        assert!(
            centroid(&slow.samples) < 0.7 * centroid(&fast.samples),
            "seed {seed}"
        );
        // Not silent: the creak is soft but present throughout.
        let (a, b) = slow.samples.split_at(slow.samples.len() / 2);
        assert!(rms(a) > 0.005 && rms(b) > 0.005, "seed {seed}");
    }
}

#[test]
fn a_rattle_has_three_to_five_bright_clanks() {
    let mut counts = HashSet::new();
    for seed in 0..40 {
        let at = clank_times(&mut Rng::new(seed));
        counts.insert(at.len());
        assert_eq!(at[0], 0.0);
        for pair in at.windows(2) {
            let gap = pair[1] - pair[0];
            assert!((0.06..0.1).contains(&gap), "seed {seed}: gap {gap}");
        }
    }
    assert_eq!(counts, HashSet::from([3, 4, 5]));
    for seed in 0..4 {
        let pcm = synth(Sfx::LockRattle, seed);
        assert!(centroid(&pcm.samples) > 2000.0, "seed {seed}");
        assert!(share_below(&pcm.samples, 300.0) < 0.01, "seed {seed}");
        assert!(onsets(&pcm.samples, 0.3, 0.03).len() >= 3, "seed {seed}");
    }
}
