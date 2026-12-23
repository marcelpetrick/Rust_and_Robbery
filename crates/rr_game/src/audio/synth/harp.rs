// SPDX-License-Identifier: GPL-3.0-or-later
//! A plucked harp (WISH-071): gut strings, a wooden sound box and the room.
//!
//! Each string is a Karplus-Strong loop: the shape of the plucked string
//! runs round a delay line one period long and loses a little of its
//! brightness and its level on every pass. A one-pole low-pass damps the
//! high partials; a first-order all-pass adds the fraction of a sample that
//! a whole-sample delay line cannot hold, so every note is in tune
//! ([`HarpString::tuned`]). A string plucked again is damped first, as a
//! harper's hand does, also when the loop comes round to its first pluck.
//!
//! The notes are added into a buffer exactly one loop long; a note that
//! rings past the end wraps round into the start. The sound box (three
//! wooden resonances) and a small room (four damped combs and two
//! all-passes) are then run over the buffer as a circle: one pass to fill
//! their memory, one pass to write. So the loop has no seam: its last
//! sample leads into its first as any two samples do.

use super::tune::Note;
use super::{Band, OnePole, Rng, SR, secs};
use std::f32::consts::TAU;

/// Reverberation time of the lowest string (D2) in seconds.
const LOW_RING_SECS: f32 = 7.0;
/// Frequency of the lowest string in hertz (D2).
const LOW_HZ: f32 = 73.416_19;
/// How fast the ring time falls with pitch.
const RING_SLOPE: f32 = 0.55;
/// Length of the damping fade when a string is plucked again or stops.
const DAMP_SECS: f32 = 0.04;
/// High partials die away much sooner than the note, as on gut: a partial
/// at this frequency in hertz ...
const TOP_HZ: f32 = 3_000.0;
/// ... needs this many seconds to fall by 60 dB.
const TOP_RING_SECS: f32 = 0.6;
/// The finger lets the string go over this many seconds, so a pluck does
/// not start with a click.
const RELEASE_SECS: f32 = 0.002;
/// Largest loop gain, so no string can ring for ever.
const MAX_LOOP_GAIN: f32 = 0.9995;
/// Nearest and farthest pluck point, as a fraction of the string.
const PLUCK_POINT: (f32, f32) = (0.22, 0.42);
/// Breath of noise in the pluck, as a fraction of its shape.
const PLUCK_NOISE: f32 = 0.04;
/// Resonances of the sound box: (hertz, quality, level).
const BODY: [(f32, f32, f32); 3] = [(190.0, 6.0, 0.5), (330.0, 8.0, 0.35), (560.0, 7.0, 0.25)];
/// The box throws off the high partials better than the low ones: above this
/// frequency in hertz ...
const BRIGHT_HZ: f32 = 900.0;
/// ... this much more of the string is heard.
const BRIGHT_LEVEL: f32 = 3.0;
/// The box gives nothing below this frequency in hertz.
const DRIFT_HZ: f32 = 30.0;
/// The room's comb delays in samples (about 25 to 31 ms).
const COMBS: [usize; 4] = [558, 594, 639, 678];
/// The room's all-pass delays in samples.
const ALLPASSES: [usize; 2] = [113, 278];
/// Feedback of the room's combs (about 1.2 s of reverberation).
const ROOM_FEEDBACK: f32 = 0.86;
/// High-frequency damping in the room's combs.
const ROOM_DAMP: f32 = 0.3;
/// How much room is heard next to the dry sound.
const ROOM_WET: f32 = 0.22;
/// Peak of the finished loop.
pub(super) const PEAK: f32 = 0.9;

/// Frequency of a MIDI note in equal temperament (A4 = 440 Hz).
pub(super) fn hz_of(midi: u8) -> f32 {
    440.0 * 2.0_f32.powf((f32::from(midi) - 69.0) / 12.0)
}

/// Seconds a string of `hz` needs to die away by 60 dB: long in the bass,
/// short in the treble.
pub(super) fn ring_secs(hz: f32) -> f32 {
    LOW_RING_SECS * (LOW_HZ / hz).powf(RING_SLOPE)
}

/// Coefficient of the string's one-pole low-pass (the share of the last
/// output it keeps) that makes a partial at [`TOP_HZ`] die away in
/// [`TOP_RING_SECS`] on a string of `hz`.
///
/// For low frequencies `w` the filter `(1 - b) / (1 - b z^-1)` takes
/// `b w^2 / (2 (1 - b)^2)` nepers per pass; the result solves that for `b`.
fn damping(hz: f32) -> f32 {
    let w = TAU * TOP_HZ / SR;
    let nepers = 1_000.0_f32.ln() / (TOP_RING_SECS * hz);
    let d = 2.0 * nepers / (w * w);
    (2.0 * d + 1.0 - (4.0 * d + 1.0).sqrt()) / (2.0 * d)
}

/// One string, tuned to a pitch.
#[derive(Debug, Clone)]
pub(super) struct HarpString {
    /// The delay line.
    line: Vec<f32>,
    /// Next position in the line.
    pos: usize,
    /// Loss per pass.
    gain: f32,
    /// Coefficient of the low-pass.
    damp: f32,
    /// Last output of the low-pass.
    low: f32,
    /// Coefficient of the all-pass.
    tune: f32,
    /// Last input of the all-pass.
    tune_in: f32,
    /// Last output of the all-pass.
    tune_out: f32,
}

impl HarpString {
    /// A string at `hz` with its delay line filled by `shape`, which gets
    /// the length of the line.
    ///
    /// One period is the delay line, the delay of the low-pass at `hz` and
    /// the rest, 0.1 to 1.1 samples, which the all-pass adds exactly at
    /// `hz`.
    pub(super) fn tuned(hz: f32, shape: impl FnOnce(usize) -> Vec<f32>) -> Self {
        let w = TAU * hz / SR;
        let damp = damping(hz);
        let (sin, cos) = w.sin_cos();
        let low_delay = (damp * sin).atan2(1.0 - damp * cos) / w;
        let low_gain = (1.0 - damp) / (1.0 - 2.0 * damp * cos + damp * damp).sqrt();
        let rest = SR / hz - low_delay;
        let len = (rest - 0.1).floor().max(1.0);
        let fraction = rest - len;
        let tune = ((1.0 - fraction) * w / 2.0).sin() / ((1.0 + fraction) * w / 2.0).sin();
        let loss = 10.0_f32.powf(-3.0 / (hz * ring_secs(hz)));
        let gain = (loss / low_gain).min(MAX_LOOP_GAIN);
        let line = shape(len as usize);
        // The filters start as if the string had stood still in its last
        // point; from zero they would send a tick round the loop.
        let last = line[line.len() - 1];
        Self {
            line,
            pos: 0,
            gain,
            damp,
            low: last,
            tune,
            tune_in: last * gain,
            tune_out: last * gain,
        }
    }

    /// The next sample.
    pub(super) fn next(&mut self) -> f32 {
        let here = self.line[self.pos];
        self.low = here * (1.0 - self.damp) + self.low * self.damp;
        let turned = self.low * self.gain;
        self.tune_out = self.tune * (turned - self.tune_out) + self.tune_in;
        self.tune_in = turned;
        self.line[self.pos] = self.tune_out;
        self.pos = (self.pos + 1) % self.line.len();
        here
    }
}

/// The shape of a string pulled aside by a finger at `point` (a fraction of
/// its length), sampled at `len` points, softened, with a breath of noise
/// and without any offset.
pub(super) fn pluck_shape(rng: &mut Rng, len: usize, point: f32) -> Vec<f32> {
    let n = len as f32;
    let raw: Vec<f32> = (0..len)
        .map(|i| {
            let x = i as f32 / n;
            let tri = if x < point {
                x / point
            } else {
                (1.0 - x) / (1.0 - point)
            };
            tri + PLUCK_NOISE * rng.bipolar()
        })
        .collect();
    let soft: Vec<f32> = (0..len)
        .map(|i| (raw[(i + len - 1) % len] + 2.0 * raw[i] + raw[(i + 1) % len]) / 4.0)
        .collect();
    let mean = soft.iter().sum::<f32>() / n;
    soft.into_iter().map(|s| s - mean).collect()
}

/// One pluck of strength `strength` on a string of `hz`, `len` samples
/// long: it starts from silence within [`RELEASE_SECS`] and fades to
/// silence over its last [`DAMP_SECS`].
pub(super) fn pluck_note(rng: &mut Rng, hz: f32, strength: f32, len: usize) -> Vec<f32> {
    let point = rng.range(PLUCK_POINT.0, PLUCK_POINT.1);
    let mut string = HarpString::tuned(hz, |period| pluck_shape(rng, period, point));
    let release = secs(RELEASE_SECS) as f32;
    let damp = secs(DAMP_SECS) as f32;
    (0..len)
        .map(|i| {
            let on = (i as f32 / release).min(1.0);
            let off = ((len - 1 - i) as f32 / damp).min(1.0);
            string.next() * strength * on * off
        })
        .collect()
}

/// Samples a note rings: until it has died away, or until the same string
/// is plucked again at `again` seconds (then it is damped).
pub(super) fn ring_len(note: &Note, again: f32) -> usize {
    let ring = ring_secs(hz_of(note.midi));
    secs((again - note.at + DAMP_SECS).min(ring)).max(1)
}

/// When the string of `notes[index]` is plucked next in a loop of `len`
/// seconds: later in this round, or else at its first pluck in the next
/// round, so the last note of a round is damped as the loop starts again.
pub(super) fn next_pluck(notes: &[Note], index: usize, len: f32) -> f32 {
    let note = notes[index];
    let wait = |n: &Note| {
        let gap = (n.at - note.at).rem_euclid(len);
        if gap > 0.0 { gap } else { len }
    };
    let soonest = notes
        .iter()
        .filter(|n| n.midi == note.midi)
        .map(wait)
        .fold(len, f32::min);
    note.at + soonest
}

/// Adds `src` into the circle `out` from sample `start` on, wrapping
/// round the end.
pub(super) fn add_wrapped(out: &mut [f32], start: isize, src: &[f32]) {
    let len = out.len();
    let first = start.rem_euclid(len.cast_signed()).cast_unsigned();
    for (i, s) in src.iter().enumerate() {
        out[(first + i) % len] += s;
    }
}

/// A level far below hearing (-400 dB). See [`circular`].
const KEEP_AWAKE: f32 = 1e-20;

/// Runs `filter` over `samples` as a circle: once to fill its memory, then
/// once to write, so the end leads into the start without a seam.
///
/// In a long silence a filter's memory would shrink to numbers so small
/// that the processor handles them many times slower than others. A wave of
/// [`KEEP_AWAKE`], 64 samples long, keeps them out of that range.
pub(super) fn circular(samples: &mut [f32], mut filter: impl FnMut(f32) -> f32) {
    let awake = |i: usize| if i & 32 == 0 { KEEP_AWAKE } else { -KEEP_AWAKE };
    for (i, s) in samples.iter().enumerate() {
        filter(s + awake(i));
    }
    for (i, s) in samples.iter_mut().enumerate() {
        *s = filter(*s + awake(i));
    }
}

/// The wooden sound box: the string, more of its high partials, three
/// resonances, a soft top and nothing below hearing.
fn sound_box() -> impl FnMut(f32) -> f32 {
    let mut bands = BODY.map(|(hz, q, level)| (Band::new(hz, q), level));
    let mut dull = OnePole::new(BRIGHT_HZ);
    let mut top = OnePole::new(7_000.0);
    let mut drift = OnePole::new(DRIFT_HZ);
    move |x| {
        let body: f32 = bands.iter_mut().map(|(b, level)| b.run(x) * *level).sum();
        let bright = (x - dull.low(x)) * BRIGHT_LEVEL;
        let sound = top.low(x + bright + body);
        sound - drift.low(sound)
    }
}

/// A feedback comb with damping in its loop.
#[derive(Debug, Clone)]
struct Comb {
    line: Vec<f32>,
    pos: usize,
    store: f32,
}

impl Comb {
    fn run(&mut self, x: f32) -> f32 {
        let y = self.line[self.pos];
        self.store = y * (1.0 - ROOM_DAMP) + self.store * ROOM_DAMP;
        self.line[self.pos] = x + self.store * ROOM_FEEDBACK;
        self.pos = (self.pos + 1) % self.line.len();
        y
    }
}

/// A Schroeder all-pass.
#[derive(Debug, Clone)]
struct Diffuser {
    line: Vec<f32>,
    pos: usize,
}

impl Diffuser {
    fn run(&mut self, x: f32) -> f32 {
        let delayed = self.line[self.pos];
        self.line[self.pos] = x + delayed * 0.5;
        self.pos = (self.pos + 1) % self.line.len();
        delayed - x
    }
}

/// A small stone room: the dry sound plus a little reverberation.
fn room() -> impl FnMut(f32) -> f32 {
    let mut combs = COMBS.map(|len| Comb {
        line: vec![0.0; len],
        pos: 0,
        store: 0.0,
    });
    let mut diffusers = ALLPASSES.map(|len| Diffuser {
        line: vec![0.0; len],
        pos: 0,
    });
    move |x| {
        let wet: f32 = combs.iter_mut().map(|c| c.run(x)).sum::<f32>() / COMBS.len() as f32;
        let wet = diffusers.iter_mut().fold(wet, |s, d| d.run(s));
        x + wet * ROOM_WET
    }
}

/// Plays `notes` on the harp into a loop of `len` seconds, peaking at
/// [`PEAK`]. The same notes and seed give the same samples.
pub(super) fn play(notes: &[Note], len: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let mut out = vec![0.0; secs(len)];
    for (i, note) in notes.iter().enumerate() {
        let rings = ring_len(note, next_pluck(notes, i, len));
        let sound = pluck_note(&mut rng, hz_of(note.midi), note.strength, rings);
        add_wrapped(&mut out, (note.at * SR).round() as isize, &sound);
    }
    circular(&mut out, sound_box());
    circular(&mut out, room());
    let peak = out.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
    let gain = PEAK / peak.max(f32::MIN_POSITIVE);
    for s in &mut out {
        *s *= gain;
    }
    out
}
