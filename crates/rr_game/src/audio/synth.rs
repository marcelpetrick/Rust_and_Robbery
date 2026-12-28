// SPDX-License-Identifier: GPL-3.0-or-later
//! Original sound effects and gibberish speech, synthesized from scratch.
//!
//! Nothing here loads a file. Each effect is a short recipe built from a few
//! physical-sounding parts: filtered noise for scrapes and impacts, decaying
//! sine "modes" for things that ring, a plucked-string model for the bow, a
//! stick-slip pulse train for creaks, and a glottal pulse train shaped by
//! vowel formants for voices.
//!
//! All output is mono PCM at [`SAMPLE_RATE`] and fully deterministic: the same
//! inputs give the same samples. A seed varies the small details, so ten
//! footsteps in a row do not sound like one footstep ten times.

#[cfg(test)]
mod animal_tests;
mod animals;
mod blade;
mod bow;
mod chest;
mod fight;
#[cfg(test)]
mod fight_tests;
#[cfg(test)]
mod floor_tests;
mod harp;
#[cfg(test)]
mod harp_tests;
mod leaves;
mod menu;
mod snap;
mod steps;
mod tune;

use std::f32::consts::{PI, TAU};

/// Sample rate of every synthesized sound, in hertz.
pub const SAMPLE_RATE: u32 = 22_050;

/// [`SAMPLE_RATE`] as a float for the signal maths.
const SR: f32 = SAMPLE_RATE as f32;

/// Mono PCM in -1..=1.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    /// Samples per second.
    pub sample_rate: u32,
    /// The samples, one per frame.
    pub samples: Vec<f32>,
}

impl Pcm {
    /// Length in seconds. A sample rate of 0 is treated as 1 Hz so the result
    /// stays finite.
    pub fn duration_secs(&self) -> f32 {
        self.samples.len() as f32 / self.sample_rate.max(1) as f32
    }

    /// Largest absolute sample value, 0 for an empty buffer.
    pub fn peak(&self) -> f32 {
        peak_of(&self.samples)
    }
}

// ---------------------------------------------------------------------------
// Harp music (WISH-071)
// ---------------------------------------------------------------------------

/// Seed of the harp's plucks (pluck points and breath).
pub const HARP_SEED: u32 = 0x0B0A_7071;

/// The harp tune of the menu and the briefing: one loop of about 76 s whose
/// end runs into its start without a seam.
pub fn harp_tune() -> Pcm {
    let (notes, len) = tune::tune();
    Pcm {
        sample_rate: SAMPLE_RATE,
        samples: harp::play(&notes, len, HARP_SEED),
    }
}

/// The harp of a job: three quiet phrases of the tune, each after a long
/// silence, in one loop of about 123 s that starts with silence.
pub fn harp_job_loop() -> Pcm {
    let (notes, len) = tune::job_tune();
    Pcm {
        sample_rate: SAMPLE_RATE,
        samples: harp::play(&notes, len, HARP_SEED.wrapping_add(1)),
    }
}

// ---------------------------------------------------------------------------
// WAV export
// ---------------------------------------------------------------------------

/// Size of the RIFF/WAVE header that [`encode_wav`] writes.
const WAV_HEADER_LEN: usize = 44;

/// Full scale of a signed 16-bit sample. Both directions use it, so 1.0 and
/// -1.0 map to +32767 and -32767 and back exactly.
const I16_FULL_SCALE: f32 = 32_767.0;

/// Builds the 44-byte header for mono 16-bit PCM.
fn wav_header(sample_rate: u32, data_len: u32) -> Vec<u8> {
    let mut header = Vec::with_capacity(WAV_HEADER_LEN);
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&data_len.saturating_add(36).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16_u32.to_le_bytes()); // size of the fmt chunk
    header.extend_from_slice(&1_u16.to_le_bytes()); // format 1: integer PCM
    header.extend_from_slice(&1_u16.to_le_bytes()); // one channel
    header.extend_from_slice(&sample_rate.to_le_bytes());
    header.extend_from_slice(&sample_rate.saturating_mul(2).to_le_bytes()); // bytes per second
    header.extend_from_slice(&2_u16.to_le_bytes()); // bytes per frame
    header.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_len.to_le_bytes());
    header
}

/// Converts one sample to 16-bit PCM, clamping to full scale. NaN becomes 0.
fn to_i16(sample: f32) -> i16 {
    // The clamp keeps the value inside i16, so the cast cannot saturate.
    (sample.clamp(-1.0, 1.0) * I16_FULL_SCALE).round() as i16
}

/// 44-byte RIFF/WAVE header + 16-bit little-endian PCM, mono.
pub fn encode_wav(pcm: &Pcm) -> Vec<u8> {
    let data_len = u32::try_from(pcm.samples.len() * 2).unwrap_or(u32::MAX);
    let mut bytes = wav_header(pcm.sample_rate, data_len);
    bytes.reserve(pcm.samples.len() * 2);
    for &sample in &pcm.samples {
        bytes.extend_from_slice(&to_i16(sample).to_le_bytes());
    }
    bytes
}

/// Parses what [`encode_wav`] writes (mono 16-bit PCM); `None` for anything
/// else or for truncated data.
pub fn decode_wav(bytes: &[u8]) -> Option<Pcm> {
    let header = bytes.get(..WAV_HEADER_LEN)?;
    let sample_rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]);
    let data_len = u32::from_le_bytes([header[40], header[41], header[42], header[43]]);
    if header != wav_header(sample_rate, data_len).as_slice() || data_len % 2 == 1 {
        return None;
    }
    let data = bytes.get(WAV_HEADER_LEN..WAV_HEADER_LEN + data_len as usize)?;
    let (pairs, _) = data.as_chunks::<2>();
    let samples = pairs
        .iter()
        .map(|&pair| f32::from(i16::from_le_bytes(pair)) / I16_FULL_SCALE)
        .collect();
    Some(Pcm {
        sample_rate,
        samples,
    })
}

// ---------------------------------------------------------------------------
// Small DSP toolkit
// ---------------------------------------------------------------------------

/// Tiny deterministic random number generator (a counter fed through an
/// integer hash). Any seed works, including 0.
#[derive(Debug, Clone)]
struct Rng(u32);

impl Rng {
    /// Starts a stream from a seed.
    fn new(seed: u32) -> Self {
        Self(mix(seed))
    }

    /// Next 32 random bits.
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9);
        mix(self.0)
    }

    /// Uniform value in `[0, 1)`.
    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    /// Uniform value in `[-1, 1)`.
    fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// Uniform value in `[lo, hi)`.
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform index in `0..len`; `len` must not be 0.
    fn pick(&mut self, len: usize) -> usize {
        self.next_u32() as usize % len
    }
}

/// Integer hash ("lowbias32") that spreads every input bit over the output.
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

/// Number of samples in `secs` seconds, rounded to the nearest sample.
fn secs(secs: f32) -> usize {
    (secs * SR).round() as usize
}

/// Linear interpolation from `from` to `to`.
fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Hermite ease from 0 (at `x <= 0`) to 1 (at `x >= 1`).
fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Exponential decay with time constant `tau`.
fn decay(t: f32, tau: f32) -> f32 {
    (-t / tau).exp()
}

/// Linear attack over `attack` seconds, then exponential decay.
fn attack_decay(t: f32, attack: f32, tau: f32) -> f32 {
    (t / attack).min(1.0) * decay(t, tau)
}

/// Bell curve centred on `centre` with half-width `width`.
fn bell(t: f32, centre: f32, width: f32) -> f32 {
    (-((t - centre) / width).powi(2)).exp()
}

/// Smooth window that is 0 at both ends of `0..len` and 1 in the middle.
fn hann(t: f32, len: f32) -> f32 {
    (PI * (t / len).clamp(0.0, 1.0)).sin().powi(2)
}

/// Largest absolute value in a buffer.
fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()))
}

/// Calls `f` with the time of each sample and collects the results.
fn render(len: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..secs(len)).map(|i| f(i as f32 / SR)).collect()
}

/// Mixes `src` into `out` starting `at` seconds in; anything past the end of
/// `out` is dropped.
fn add(out: &mut [f32], at: f32, src: &[f32], gain: f32) {
    for (o, s) in out.iter_mut().skip(secs(at)).zip(src) {
        *o += s * gain;
    }
}

/// Scales a buffer so its peak equals `target`. Silence stays silent.
fn normalize(samples: &mut [f32], target: f32) {
    let gain = target / peak_of(samples).max(f32::MIN_POSITIVE);
    for s in samples {
        *s *= gain;
    }
}

/// Returns the buffer scaled to a peak of 1.
fn unit_peak(mut samples: Vec<f32>) -> Vec<f32> {
    normalize(&mut samples, 1.0);
    samples
}

/// Length in samples (2 ms) of the linear fade-in that makes the first
/// sample of every sound exactly 0, so playback starts without a click.
const FADE_IN_LEN: f32 = 44.0;
/// Length in samples (12 ms) of the linear fade-out that makes the last
/// sample exactly 0.
const FADE_OUT_LEN: f32 = 265.0;

/// Fades both ends of a buffer to exactly 0.
fn fade_ends(samples: &mut [f32]) {
    let last = samples.len().saturating_sub(1);
    for (i, s) in samples.iter_mut().enumerate() {
        let fade_in = i as f32 / FADE_IN_LEN;
        let fade_out = (last - i) as f32 / FADE_OUT_LEN;
        *s *= fade_in.min(fade_out).min(1.0);
    }
}

/// Fades, then normalises to `peak`, and wraps the result as [`Pcm`].
fn finish(mut samples: Vec<f32>, peak: f32) -> Pcm {
    fade_ends(&mut samples);
    normalize(&mut samples, peak);
    Pcm {
        sample_rate: SAMPLE_RATE,
        samples,
    }
}

/// Coefficient of a one-pole low-pass at `hz`.
fn one_pole_coef(hz: f32) -> f32 {
    1.0 - (-TAU * hz / SR).exp()
}

/// One-pole low-pass filter.
#[derive(Debug, Clone, Copy)]
struct OnePole {
    coef: f32,
    state: f32,
}

impl OnePole {
    fn new(hz: f32) -> Self {
        Self {
            coef: one_pole_coef(hz),
            state: 0.0,
        }
    }

    fn low(&mut self, x: f32) -> f32 {
        self.state += self.coef * (x - self.state);
        self.state
    }
}

/// Gain that brings uniform white noise through a one-pole low-pass at `hz`
/// back to an RMS of about 1.
fn low_noise_gain(hz: f32) -> f32 {
    let coef = one_pole_coef(hz);
    (3.0 * (2.0 - coef) / coef).sqrt()
}

/// Gain that brings uniform white noise through a [`Band`] filter at `hz`
/// with quality `q` back to an RMS of about 1.
fn band_noise_gain(hz: f32, q: f32) -> f32 {
    (3.0 * SR * q / (PI * hz)).sqrt()
}

/// Band-pass biquad with 0 dB gain at the centre (the classic "cookbook"
/// design). It can be retuned every sample for sweeps and formant glides.
#[derive(Debug, Clone, Copy, Default)]
struct Band {
    b0: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Band {
    fn new(hz: f32, q: f32) -> Self {
        let mut band = Self::default();
        band.tune(hz, q);
        band
    }

    /// Sets the centre frequency and quality, keeping the filter state.
    fn tune(&mut self, hz: f32, q: f32) {
        let w = TAU * hz.clamp(20.0, 0.45 * SR) / SR;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.a1 = -2.0 * w.cos() / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * (x - self.x2) - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Two-pole resonator with a gain of 1 at 0 Hz (the classic cascade formant
/// filter). Several in a row shape a vowel while keeping the low harmonics.
#[derive(Debug, Clone, Copy, Default)]
struct Resonator {
    a: f32,
    b: f32,
    c: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    /// Sets the resonance frequency and bandwidth, keeping the filter state.
    fn tune(&mut self, hz: f32, bandwidth: f32) {
        let radius = (-PI * bandwidth / SR).exp();
        self.c = -radius * radius;
        self.b = 2.0 * radius * (TAU * hz / SR).cos();
        self.a = 1.0 - self.b - self.c;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

// ---------------------------------------------------------------------------
// Sound building blocks
// ---------------------------------------------------------------------------

/// Low sine thump whose pitch drops quickly after the hit, like a body or a
/// heavy door meeting the ground.
fn thump(len: f32, hz: f32, tau: f32) -> Vec<f32> {
    render(len, |t| {
        let cycles = hz * t + hz * 0.6 * 0.02 * (1.0 - decay(t, 0.02));
        (TAU * cycles).sin() * attack_decay(t, 0.002, tau)
    })
}

/// Dull noise impact: white noise through two low-pass poles.
fn rumble(rng: &mut Rng, len: f32, hz: f32, tau: f32) -> Vec<f32> {
    let mut first = OnePole::new(hz);
    let mut second = OnePole::new(hz);
    let gain = low_noise_gain(hz) * 1.4;
    render(len, |t| {
        second.low(first.low(rng.bipolar())) * gain * attack_decay(t, 0.001, tau)
    })
}

/// Sharp noise burst in a frequency band: clicks, ticks and crunches.
fn burst(rng: &mut Rng, len: f32, hz: f32, q: f32, tau: f32) -> Vec<f32> {
    let mut band = Band::new(hz, q);
    let gain = band_noise_gain(hz, q);
    render(len, |t| {
        band.run(rng.bipolar()) * gain * attack_decay(t, 0.0005, tau)
    })
}

/// A decaying sine: one ringing mode of a struck object.
fn mode(len: f32, hz: f32, tau: f32) -> Vec<f32> {
    render(len, |t| (TAU * hz * t).sin() * decay(t, tau))
}

/// Dry rustle of straw, cloth or leather: band-limited noise gated by a
/// lumpy random envelope, inside a smooth window.
fn rustle(rng: &mut Rng, len: f32, hz: f32) -> Vec<f32> {
    let mut band = Band::new(hz, 0.9);
    let mut lumps = OnePole::new(40.0);
    let gain = band_noise_gain(hz, 0.9);
    render(len, |t| {
        // A high power of a uniform value is mostly tiny with rare spikes.
        let spark = rng.unit().powi(12) * 8.0;
        band.run(rng.bipolar()) * gain * lumps.low(spark) * hann(t, len)
    })
}

/// Settings for [`creak`].
#[derive(Debug, Clone, Copy)]
struct CreakSpec {
    /// Length in seconds.
    len: f32,
    /// Stick-slip rate at the start and at the end, in pulses per second.
    rate: [f32; 2],
    /// How far the rate wanders at random, as a fraction.
    wander: f32,
    /// Resonances of the wood or metal that the pulses excite, in hertz.
    res: [f32; 3],
    /// Quality of those resonances.
    q: f32,
}

/// Relative loudness of the three creak resonances.
const CREAK_RES_GAIN: [f32; 3] = [1.0, 0.6, 0.35];

/// Stick-slip friction: a train of irregular pulses that rings a few
/// resonances. Slow pulse rates give a wooden creak, fast ones a hinge squeal.
fn creak(rng: &mut Rng, spec: &CreakSpec) -> Vec<f32> {
    let mut bands = spec.res.map(|hz| Band::new(hz, spec.q));
    let mut drift = OnePole::new(3.0);
    let drift_gain = low_noise_gain(3.0);
    // Pulse strengths come from their own stream, so a pulse that lands one
    // sample earlier or later does not reshuffle the drift noise.
    let mut kicks = Rng::new(rng.next_u32());
    let mut phase = 0.0_f32;
    let ringing = render(spec.len, |t| {
        let wander = 1.0 + spec.wander * drift.low(rng.bipolar()) * drift_gain;
        let rate = lerp(spec.rate[0], spec.rate[1], t / spec.len) * wander.max(0.2);
        phase += rate / SR;
        let mut kick = 0.0;
        if phase >= 1.0 {
            phase -= 1.0;
            kick = kicks.range(0.6, 1.0);
        }
        let resonance: f32 = bands
            .iter_mut()
            .zip(CREAK_RES_GAIN)
            .map(|(band, gain)| band.run(kick) * gain)
            .sum();
        resonance * (t / 0.06).min(1.0) * ((spec.len - t) / 0.12).min(1.0)
    });
    unit_peak(ringing)
}

/// Plucked string (Karplus-Strong): a noise burst circulating in a delay line
/// one period long, softened a little on every pass.
fn pluck(rng: &mut Rng, len: f32, hz: f32, damping: f32) -> Vec<f32> {
    let period = ((SR / hz).round() as usize).max(2);
    let mut line: Vec<f32> = (0..period).map(|_| rng.bipolar()).collect();
    (0..secs(len))
        .map(|i| {
            let here = line[i % period];
            let next = line[(i + 1) % period];
            line[i % period] = here.midpoint(next) * damping;
            here
        })
        .collect()
}

/// Rush of air: noise through a band that sweeps up and back down while the
/// level swells and fades, centred at `centre` seconds.
fn whoosh(rng: &mut Rng, len: f32, centre: f32, width: f32, low: f32, high: f32) -> Vec<f32> {
    let mut band = Band::new(low, 1.5);
    let gain = band_noise_gain(low, 1.5);
    render(len, |t| {
        let swell = bell(t, centre, width);
        band.tune(lerp(low, high, swell), 1.5);
        band.run(rng.bipolar()) * gain * swell
    })
}

/// Air bubble: a sine that chirps upward as it decays.
fn bubble(len: f32, hz: f32, tau: f32) -> Vec<f32> {
    render(len, |t| {
        (TAU * hz * (t + 1.25 * t * t)).sin() * attack_decay(t, 0.001, tau)
    })
}

/// Inharmonic partials of a small coin: (frequency ratio, gain).
const COIN_PARTIALS: [(f32, f32); 4] = [(1.0, 1.0), (1.58, 0.6), (2.31, 0.4), (2.98, 0.25)];

/// One metallic ping. The top partial stays below the Nyquist limit for
/// `hz` up to 3.6 kHz.
fn ping(len: f32, hz: f32, tau: f32) -> Vec<f32> {
    render(len, |t| {
        COIN_PARTIALS
            .iter()
            .map(|&(ratio, gain)| {
                (TAU * hz * ratio * t).sin() * gain * decay(t, tau / ratio.sqrt())
            })
            .sum()
    })
}

// ---------------------------------------------------------------------------
// Sound effects
// ---------------------------------------------------------------------------

/// Floor kinds for footsteps (the game maps its own floor enum onto this).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Floor {
    /// Packed soil: a soft, dull thud.
    Earth,
    /// Cobblestones: a hard click with a little grit.
    Cobble,
    /// Wooden boards: a hollow knock.
    Wood,
    /// Loose straw: a dry rustle.
    Straw,
    /// Flagstones: a crisp heel-and-toe clack-clack with a short echo.
    Stone,
    /// Lawn: a low thump and a swish of blades.
    Grass,
    /// A rug: a muffled pat.
    Carpet,
    /// Loose gravel: a granular crunch.
    Gravel,
}

impl Floor {
    /// Every floor kind.
    pub const ALL: [Floor; 8] = [
        Floor::Earth,
        Floor::Cobble,
        Floor::Wood,
        Floor::Straw,
        Floor::Stone,
        Floor::Grass,
        Floor::Carpet,
        Floor::Gravel,
    ];
}

/// Every sound effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// One step, specific to the surface.
    Footstep(Floor),
    /// Landing after a drop: a heavier step.
    Landing(Floor),
    /// Bow held too long at full draw: a groaning wooden creak of about 1 s.
    BowCreak,
    /// Bow string let go: a thwack, a twang and the whoosh of the arrow.
    BowRelease,
    /// Start of a draw: a low creak and the string beginning to stretch.
    BowDrawLow,
    /// Half-way through a draw: a higher creak and a tighter stretch.
    BowDrawMid,
    /// Near full draw: a high, quick creak and a thin whine of the string.
    BowDrawHigh,
    /// String let go with too little draw: a dull slap, no whoosh.
    BowDryFire,
    /// Arrow hitting wood: a thunk and a quivering shaft.
    ArrowImpactWood,
    /// Arrow hitting stone: a clack and a skitter.
    ArrowImpactStone,
    /// Arrow hitting straw: a muffled thup.
    ArrowImpactStraw,
    /// Arrow breaking on stone: a dry wooden snap (Q85).
    ArrowSnap,
    /// Water arrow bursting.
    WaterSplash,
    /// A flame doused: a noisy hiss whose high band dies first.
    Hiss,
    /// Hinge squeal of a slowly opening door, about 1.2 s.
    DoorCreak,
    /// A door closing.
    DoorThud,
    /// A dull, soft blackjack thump.
    BlackjackThud,
    /// A sword cutting the air.
    SwordSwing,
    /// A sword hitting a straw dummy.
    SwordHitStraw,
    /// A sword hitting a guard: a dry chock of steel on a padded coat.
    BladeHit,
    /// A short horn blast: brassy and a bit off-key.
    AlertHorn,
    /// A wordless "HEY!".
    Shout,
    /// A few coins clinking.
    CoinJingle,
    /// Picking something up: a soft cloth and leather rustle.
    Pickup,
    /// Eating: two crunchy bites.
    Eat,
    /// A body hitting the floor.
    BodyDrop,
    /// Menu: a knuckle knock on the tavern table (the highlight moved).
    MenuKnock,
    /// Menu: a parchment page turned.
    MenuPage,
    /// Menu: a coin clinking onto the table (something was chosen).
    MenuCoin,
    /// Menu: a soft, low thud (back one page).
    MenuBack,
    /// Something small dropped on a floor: a hit and, on hard floors, a bounce.
    Drop(Floor),
    /// A floorboard giving under a foot: a slow, pitched creak.
    BoardCreak,
    /// A lump of meat landing: a wet slap.
    MeatSlap,
    /// A chest lid falling shut: hinge, thunk and latch.
    ChestLid,
    /// A chest lid yanked open: a rising hinge squeal and a wooden knock.
    ChestCreakFast,
    /// A chest lid eased open: a long, soft, low creak.
    ChestCreakSlow,
    /// A padlock and hasp rattled without the key.
    LockRattle,
    /// An angry cat: a spit and a long breathy hiss, about 0.8 s.
    CatHiss,
    /// A cat's yowl: a wavering, harsh swoop up and down, about 1.2 s.
    CatScream,
    /// A short questioning meow, about 0.5 s.
    CatMeow,
    /// A low purr: soft breathy pulses 25 times a second, about 1.4 s.
    CatPurr,
    /// A big dog's two sharp barks, about 0.5 s.
    DogBark,
    /// A low, rough, rumbling growl, about 1.2 s.
    DogGrowl,
    /// Wet chewing and a crunch, about 1 s.
    DogChew,
    /// A high, nasal, falling whine, about 0.8 s.
    DogWhine,
    /// Leaves rustling around someone moving through a bush.
    Rustle,
    /// A wooden peg leg with an iron tip on a hard floor: a dry "tock".
    PegTock,
    /// A guard's grunt of effort at the start of his wind-up.
    GuardGrunt,
    /// The heavy, quick rush of a guard's blade in his strike.
    GuardWhoosh,
    /// A guard's blow landing on the player: a dull, padded thud.
    PlayerThud,
    /// Steel on steel in a parry or a block: a bright, ringing clang.
    SteelClang,
}

impl Sfx {
    /// Every effect, including footsteps and landings on every floor.
    pub const ALL: &'static [Sfx] = &[
        Sfx::Footstep(Floor::Earth),
        Sfx::Footstep(Floor::Cobble),
        Sfx::Footstep(Floor::Wood),
        Sfx::Footstep(Floor::Straw),
        Sfx::Footstep(Floor::Stone),
        Sfx::Footstep(Floor::Grass),
        Sfx::Footstep(Floor::Carpet),
        Sfx::Footstep(Floor::Gravel),
        Sfx::Landing(Floor::Earth),
        Sfx::Landing(Floor::Cobble),
        Sfx::Landing(Floor::Wood),
        Sfx::Landing(Floor::Straw),
        Sfx::Landing(Floor::Stone),
        Sfx::Landing(Floor::Grass),
        Sfx::Landing(Floor::Carpet),
        Sfx::Landing(Floor::Gravel),
        Sfx::BowCreak,
        Sfx::BowRelease,
        Sfx::BowDrawLow,
        Sfx::BowDrawMid,
        Sfx::BowDrawHigh,
        Sfx::BowDryFire,
        Sfx::ArrowImpactWood,
        Sfx::ArrowImpactStone,
        Sfx::ArrowImpactStraw,
        Sfx::ArrowSnap,
        Sfx::WaterSplash,
        Sfx::Hiss,
        Sfx::DoorCreak,
        Sfx::DoorThud,
        Sfx::BlackjackThud,
        Sfx::SwordSwing,
        Sfx::SwordHitStraw,
        Sfx::BladeHit,
        Sfx::AlertHorn,
        Sfx::Shout,
        Sfx::CoinJingle,
        Sfx::Pickup,
        Sfx::Eat,
        Sfx::BodyDrop,
        Sfx::MenuKnock,
        Sfx::MenuPage,
        Sfx::MenuCoin,
        Sfx::MenuBack,
        Sfx::Drop(Floor::Earth),
        Sfx::Drop(Floor::Cobble),
        Sfx::Drop(Floor::Wood),
        Sfx::Drop(Floor::Straw),
        Sfx::Drop(Floor::Stone),
        Sfx::Drop(Floor::Grass),
        Sfx::Drop(Floor::Carpet),
        Sfx::Drop(Floor::Gravel),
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
}

/// Deterministic: same (sfx, seed) -> identical samples. Seed varies small
/// details so repeated footsteps differ.
pub fn synth(sfx: Sfx, seed: u32) -> Pcm {
    let rng = &mut Rng::new(seed);
    let (samples, peak) = match sfx {
        Sfx::Footstep(floor) => (steps::step(rng, floor, 0.0), 0.45),
        Sfx::Landing(floor) => (steps::step(rng, floor, 1.0), 0.7),
        Sfx::Drop(floor) => (steps::dropped(rng, floor), 0.6),
        Sfx::BoardCreak => (steps::board_creak(rng), 0.4),
        Sfx::MeatSlap => (steps::meat_slap(rng), 0.6),
        Sfx::ChestLid => (steps::chest_lid(rng), 0.7),
        Sfx::ChestCreakFast => (chest::creak_fast(rng), 0.8),
        Sfx::ChestCreakSlow => (chest::creak_slow(rng), 0.25),
        Sfx::LockRattle => (chest::lock_rattle(rng), 0.6),
        Sfx::CatHiss => (animals::cat_hiss(rng), 0.55),
        Sfx::CatScream => (animals::cat_scream(rng), 0.85),
        Sfx::CatMeow => (animals::cat_meow(rng), 0.6),
        Sfx::CatPurr => (animals::cat_purr(rng), 0.4),
        Sfx::DogBark => (animals::dog_bark(rng), 0.8),
        Sfx::DogGrowl => (animals::dog_growl(rng), 0.6),
        Sfx::DogChew => (animals::dog_chew(rng), 0.5),
        Sfx::DogWhine => (animals::dog_whine(rng), 0.5),
        Sfx::Rustle => (leaves::leaf_rustle(rng), 0.5),
        Sfx::PegTock => (steps::peg_tock(rng), 0.5),
        Sfx::GuardGrunt => (fight::grunt(rng), 0.7),
        Sfx::GuardWhoosh => (fight::whoosh(rng), 0.55),
        Sfx::PlayerThud => (fight::thud(rng), 0.75),
        Sfx::SteelClang => (fight::clang(rng), 0.7),
        Sfx::BowCreak => (bow_creak(rng), 0.5),
        Sfx::BowRelease => (bow::release(rng), 0.7),
        Sfx::BowDrawLow => (bow::draw_grain(rng, 0), 0.35),
        Sfx::BowDrawMid => (bow::draw_grain(rng, 1), 0.35),
        Sfx::BowDrawHigh => (bow::draw_grain(rng, 2), 0.35),
        Sfx::BowDryFire => (bow::dry_fire(rng), 0.45),
        Sfx::ArrowImpactWood => (arrow_wood(rng), 0.75),
        Sfx::ArrowImpactStone => (arrow_stone(rng), 0.7),
        Sfx::ArrowImpactStraw => (arrow_straw(rng), 0.55),
        Sfx::ArrowSnap => (snap::snap(rng), 0.6),
        Sfx::WaterSplash => (water_splash(rng), 0.7),
        Sfx::Hiss => (hiss(rng), 0.6),
        Sfx::DoorCreak => (door_creak(rng), 0.5),
        Sfx::DoorThud => (door_thud(rng), 0.75),
        Sfx::BlackjackThud => (blackjack(rng), 0.65),
        Sfx::SwordSwing => (sword_swing(rng), 0.5),
        Sfx::SwordHitStraw => (sword_hit_straw(rng), 0.6),
        Sfx::BladeHit => (blade::hit(rng), 0.65),
        Sfx::AlertHorn => (alert_horn(rng), 0.8),
        Sfx::Shout => (shout(rng), 0.8),
        Sfx::CoinJingle => (coin_jingle(rng), 0.5),
        Sfx::Pickup => (pickup(rng), 0.4),
        Sfx::Eat => (eat(rng), 0.55),
        Sfx::BodyDrop => (body_drop(rng), 0.8),
        Sfx::MenuKnock => (menu::knock(rng), 0.5),
        Sfx::MenuPage => (menu::page(rng), 0.4),
        Sfx::MenuCoin => (menu::coin(rng), 0.45),
        Sfx::MenuBack => (menu::back(rng), 0.5),
    };
    finish(samples, peak)
}

/// Bow being drawn: slow creaking clicks that speed up with the tension,
/// over a low groan of the limbs.
fn bow_creak(rng: &mut Rng) -> Vec<f32> {
    let tension = rng.range(0.9, 1.1);
    let mut out = creak(
        rng,
        &CreakSpec {
            len: 1.0,
            rate: [14.0 * tension, 55.0 * tension],
            wander: 0.3,
            res: [620.0, 1150.0, 2300.0],
            q: 7.0,
        },
    );
    let groan = creak(
        rng,
        &CreakSpec {
            len: 1.0,
            rate: [90.0, 140.0],
            wander: 0.15,
            res: [240.0, 480.0, 900.0],
            q: 5.0,
        },
    );
    add(&mut out, 0.0, &groan, 0.3);
    out
}

/// Arrow into wood: a sharp click, the woody thunk, and the shaft quivering.
fn arrow_wood(rng: &mut Rng) -> Vec<f32> {
    let len = 0.45;
    let pitch = rng.range(0.92, 1.08);
    let mut out = burst(rng, len, 2200.0, 1.0, 0.003);
    for s in &mut out {
        *s *= 0.5;
    }
    add(&mut out, 0.0, &mode(len, 240.0 * pitch, 0.05), 0.8);
    add(&mut out, 0.0, &mode(len, 610.0 * pitch, 0.03), 0.5);
    let quiver = render(len, |t| {
        (TAU * 72.0 * pitch * t).sin() * decay(t, 0.12) * (0.6 + 0.4 * (TAU * 11.0 * t).cos())
    });
    add(&mut out, 0.0, &quiver, 0.35);
    out
}

/// Arrow on stone: a hard clack with a short ring, then the arrow skittering.
fn arrow_stone(rng: &mut Rng) -> Vec<f32> {
    let len = 0.35;
    let pitch = rng.range(0.92, 1.08);
    let mut out = burst(rng, len, 4200.0 * pitch, 1.5, 0.004);
    let knock = rumble(rng, len, 500.0, 0.01);
    add(&mut out, 0.0, &knock, 0.3);
    add(&mut out, 0.0, &mode(len, 3300.0 * pitch, 0.012), 0.4);
    add(&mut out, 0.0, &mode(len, 5100.0 * pitch, 0.008), 0.3);
    for gain in [0.35, 0.2] {
        let at = rng.range(0.08, 0.24);
        let tick = burst(rng, 0.05, 3800.0, 2.0, 0.003);
        add(&mut out, at, &tick, gain);
    }
    out
}

/// Arrow into straw: a muffled thup and a rustle.
fn arrow_straw(rng: &mut Rng) -> Vec<f32> {
    let len = 0.3;
    let mut out = rumble(rng, len, 380.0, 0.03);
    let rustle = rustle(rng, 0.25, 1600.0);
    add(&mut out, 0.0, &rustle, 0.6);
    let pat = burst(rng, len, 900.0, 0.7, 0.01);
    add(&mut out, 0.0, &pat, 0.3);
    out
}

/// Water arrow bursting: a falling wash of spray and a scatter of bubbles.
fn water_splash(rng: &mut Rng) -> Vec<f32> {
    let len = 0.6;
    let mut band = Band::new(3000.0, 0.7);
    let gain = band_noise_gain(1500.0, 0.7);
    let mut out = render(len, |t| {
        band.tune(400.0 + 2600.0 * decay(t, 0.08), 0.7);
        band.run(rng.bipolar()) * gain * attack_decay(t, 0.004, 0.09)
    });
    for _ in 0..14 {
        let at = rng.range(0.02, 0.45);
        let hz = rng.range(500.0, 1600.0);
        let tau = rng.range(0.015, 0.04);
        let level = rng.range(0.4, 1.0);
        add(&mut out, at, &bubble(0.12, hz, tau), level);
    }
    out
}

/// Flame doused: broadband hiss whose high band dies away first, with a few
/// pops at the start.
fn hiss(rng: &mut Rng) -> Vec<f32> {
    let len = 1.3;
    let mut high = Band::new(5500.0, 1.2);
    let mut broad = Band::new(1800.0, 0.5);
    let high_gain = band_noise_gain(5500.0, 1.2);
    let broad_gain = band_noise_gain(1800.0, 0.5);
    let mut out = render(len, |t| {
        let noise = rng.bipolar();
        let sizzle = high.run(noise) * high_gain * decay(t, 0.18);
        let steam = broad.run(noise) * broad_gain * 0.5 * decay(t, 0.7);
        (sizzle + steam) * (t / 0.01).min(1.0) * ((len - t) / 0.3).min(1.0)
    });
    for _ in 0..4 {
        let at = rng.range(0.0, 0.25);
        let level = rng.range(0.5, 1.0);
        let pop = burst(rng, 0.03, 1800.0, 1.0, 0.002);
        add(&mut out, at, &pop, level);
    }
    out
}

/// Door creaking open: a squealing hinge that wanders in pitch.
fn door_creak(rng: &mut Rng) -> Vec<f32> {
    let pitch = rng.range(0.9, 1.1);
    creak(
        rng,
        &CreakSpec {
            len: 1.25,
            rate: [160.0 * pitch, 330.0 * pitch],
            wander: 0.35,
            res: [900.0, 1850.0, 2900.0],
            q: 14.0,
        },
    )
}

/// Door closing: the heavy panel meeting the frame, then the latch clicking.
fn door_thud(rng: &mut Rng) -> Vec<f32> {
    let len = 0.55;
    let pitch = rng.range(0.92, 1.08);
    let mut out = thump(len, 62.0 * pitch, 0.09);
    add(&mut out, 0.0, &mode(len, 118.0 * pitch, 0.08), 0.4);
    add(&mut out, 0.0, &mode(len, 260.0 * pitch, 0.05), 0.3);
    let knock = rumble(rng, len, 300.0, 0.06);
    add(&mut out, 0.0, &knock, 0.5);
    let latch = burst(rng, 0.05, 2400.0, 4.0, 0.004);
    add(&mut out, 0.03, &latch, 0.3);
    add(&mut out, 0.03, &mode(0.05, 2100.0, 0.02), 0.15);
    out
}

/// Blackjack: a dull, soft thump through cloth and leather.
fn blackjack(rng: &mut Rng) -> Vec<f32> {
    let len = 0.25;
    let mut out = thump(len, 85.0 * rng.range(0.9, 1.1), 0.03);
    for s in &mut out {
        *s *= 0.8;
    }
    let body = rumble(rng, len, 220.0, 0.025);
    add(&mut out, 0.0, &body, 0.8);
    let slap = burst(rng, len, 900.0, 0.7, 0.006);
    add(&mut out, 0.0, &slap, 0.2);
    out
}

/// Sword swing: one whoosh.
fn sword_swing(rng: &mut Rng) -> Vec<f32> {
    let centre = rng.range(0.18, 0.24);
    whoosh(rng, 0.45, centre, 0.06, 450.0, 2200.0)
}

/// Sword into a straw dummy: the tail of the swing, a muffled hit and the
/// straw stalks snapping.
fn sword_hit_straw(rng: &mut Rng) -> Vec<f32> {
    let len = 0.35;
    let mut out = whoosh(rng, len, 0.03, 0.03, 500.0, 2000.0);
    for s in &mut out {
        *s *= 0.4;
    }
    let hit = rumble(rng, 0.3, 600.0, 0.04);
    add(&mut out, 0.04, &hit, 0.8);
    let rustle = rustle(rng, 0.28, 1800.0);
    add(&mut out, 0.04, &rustle, 0.7);
    for _ in 0..5 {
        let at = 0.04 + rng.range(0.0, 0.1);
        let hz = rng.range(2500.0, 4000.0);
        let level = rng.range(0.2, 0.5);
        let snap = burst(rng, 0.03, hz, 1.5, 0.002);
        add(&mut out, at, &snap, level);
    }
    out
}

/// Harmonics in the horn tone. The highest stays well below Nyquist.
const HORN_HARMONICS: u8 = 10;

/// Alert horn: a brassy note that starts flat, cracks up a fourth for a
/// moment, and sags at the end as the guard runs out of breath.
fn alert_horn(rng: &mut Rng) -> Vec<f32> {
    let len = 1.3;
    let base = 233.0 * rng.range(0.96, 0.99);
    let crack_at = rng.range(0.45, 0.65);
    let mut breath = OnePole::new(900.0);
    let breath_gain = low_noise_gain(900.0) * 0.05;
    let mut phase = 0.0_f32;
    render(len, |t| {
        let swell = (t / 0.06).min(1.0) * ((len - t) / 0.3).min(1.0);
        let scoop = 1.0 - 0.07 * decay(t, 0.08);
        let sag = 1.0 - 0.04 * smoothstep((t - 0.8) / 0.4);
        let crack = 1.0 + 0.33 * bell(t, crack_at, 0.025);
        let wobble = 1.0 + 0.008 * (TAU * 5.5 * t).sin();
        phase = (phase + base * scoop * sag * crack * wobble / SR).fract();
        // Brass gets brighter as it gets louder.
        let bright = 0.3 + 0.45 * swell;
        let mut level = 1.0;
        let mut tone = 0.0;
        for k in 1..=HORN_HARMONICS {
            tone += (TAU * f32::from(k) * phase).sin() * level;
            level *= bright;
        }
        (tone + breath.low(rng.bipolar()) * breath_gain) * swell
    })
}

/// A wordless "HEY!": breathy h, then a vowel gliding from "e" to "i" with
/// the pitch jumping up and falling.
fn shout(rng: &mut Rng) -> Vec<f32> {
    let voice = Voice {
        pitch_hz: 175.0 * rng.range(0.94, 1.06),
        formant_scale: 1.0,
        speed: 1.0,
        wobble: 0.03,
        seed: 0,
    };
    let syllable = Syllable {
        dur: 0.5,
        cons: H,
        from: VOWELS[1],
        to: VOWELS[2],
        f0: [voice.pitch_hz * 1.2, voice.pitch_hz * 0.85],
        lift: 0.05,
    };
    sing(&syllable, &voice, rng)
}

/// Coins: several small metallic pings at random moments.
fn coin_jingle(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(0.55)];
    for _ in 0..6 {
        let at = rng.range(0.0, 0.3);
        let hz = rng.range(1900.0, 3100.0);
        let tau = rng.range(0.04, 0.09);
        let level = rng.range(0.4, 1.0);
        add(&mut out, at, &ping(0.25, hz, tau), level);
    }
    out
}

/// Picking something up: cloth and leather rustling, and a soft bump.
fn pickup(rng: &mut Rng) -> Vec<f32> {
    let mut out = rustle(rng, 0.35, 1100.0);
    let leather = rustle(rng, 0.2, 2200.0);
    add(&mut out, 0.08, &leather, 0.4);
    let bump = rumble(rng, 0.2, 250.0, 0.02);
    add(&mut out, 0.0, &bump, 0.2);
    out
}

/// Eating: two bites, each a jaw thump with a handful of crunchy cracks.
fn eat(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(0.45)];
    for bite in [0.0, 0.2] {
        let at = bite + rng.range(0.0, 0.03);
        let jaw = rumble(rng, 0.08, 200.0, 0.02);
        add(&mut out, at, &jaw, 0.5);
        for _ in 0..7 {
            let crack_at = at + rng.range(0.0, 0.09);
            let hz = rng.range(1500.0, 3500.0);
            let tau = rng.range(0.003, 0.009);
            let level = rng.range(0.2, 0.7);
            let crack = burst(rng, 0.03, hz, 1.0, tau);
            add(&mut out, crack_at, &crack, level);
        }
    }
    out
}

/// A body dropping: the heavy torso, a limb a moment later, gear rattling.
fn body_drop(rng: &mut Rng) -> Vec<f32> {
    let len = 0.6;
    let pitch = rng.range(0.9, 1.1);
    let mut out = thump(len, 52.0 * pitch, 0.08);
    let torso = rumble(rng, len, 250.0, 0.07);
    add(&mut out, 0.0, &torso, 0.8);
    let limb_at = rng.range(0.07, 0.11);
    add(&mut out, limb_at, &thump(0.3, 70.0 * pitch, 0.04), 0.45);
    let limb = rumble(rng, 0.3, 300.0, 0.03);
    add(&mut out, limb_at, &limb, 0.3);
    let gear = rustle(rng, 0.25, 1300.0);
    add(&mut out, 0.02, &gear, 0.25);
    out
}

// ---------------------------------------------------------------------------
// Voices
// ---------------------------------------------------------------------------

/// A character's speaking voice for the mumbling "gibberish" speech under
/// subtitles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Voice {
    /// Average pitch of the voice in hertz.
    pub pitch_hz: f32,
    /// Scales all vowel formants: below 1 sounds larger and darker, above 1
    /// smaller and brighter.
    pub formant_scale: f32,
    /// Speaking rate; 1 is average, 2 twice as fast.
    pub speed: f32,
    /// Unsteadiness as a fraction: vibrato depth, pitch jitter and roughness.
    pub wobble: f32,
    /// Picks this character's own syllables, so two voices saying the same
    /// line do not sound alike.
    pub seed: u32,
}

impl Voice {
    /// Old Benedikt: low, slow, gravelly, a bit grumpy.
    pub fn mentor() -> Self {
        Self {
            pitch_hz: 92.0,
            formant_scale: 0.92,
            speed: 0.8,
            wobble: 0.08,
            seed: 0x0B3E_D1C7,
        }
    }

    /// Gerald, nervous trainee guard: higher, faster, wobbly and quavering.
    pub fn trainee() -> Self {
        Self {
            pitch_hz: 165.0,
            formant_scale: 1.08,
            speed: 1.3,
            wobble: 0.14,
            seed: 0x6E2A_1D00,
        }
    }

    /// The same voice with every setting clamped to a range that renders
    /// cleanly: pitch 40 to 1000 Hz, formant scale 0.5 to 2, speed 0.1 to
    /// 10 and wobble 0 to 0.3.
    fn playable(&self) -> Self {
        Self {
            pitch_hz: self.pitch_hz.clamp(40.0, 1000.0),
            formant_scale: self.formant_scale.clamp(0.5, 2.0),
            speed: self.speed.clamp(0.1, 10.0),
            wobble: self.wobble.clamp(0.0, 0.3),
            seed: self.seed,
        }
    }

    /// Sergeant Ottokar: gruff, clipped, loud.
    pub fn sergeant() -> Self {
        Self {
            pitch_hz: 118.0,
            formant_scale: 0.96,
            speed: 1.15,
            wobble: 0.02,
            seed: 0x0770_CA12,
        }
    }
}

/// A consonant: a noise burst in a band, plus an optional voiced murmur
/// (for m, n, l, b, d, g).
#[derive(Debug, Clone, Copy)]
struct Phone {
    /// Centre of the noise band in hertz.
    hz: f32,
    /// Quality of the noise band.
    q: f32,
    /// Length of the consonant in seconds.
    len: f32,
    /// Level of the noise.
    noise: f32,
    /// Level of the voiced murmur.
    murmur: f32,
}

/// The breathy "h".
const H: Phone = Phone {
    hz: 1500.0,
    q: 0.4,
    len: 0.06,
    noise: 0.25,
    murmur: 0.0,
};

/// Consonants: b, d, g, p, t, k, s, sh, f, h, m, n, l.
const CONSONANTS: [Phone; 13] = [
    Phone {
        hz: 600.0,
        q: 1.0,
        len: 0.015,
        noise: 0.5,
        murmur: 0.4,
    },
    Phone {
        hz: 1800.0,
        q: 1.0,
        len: 0.015,
        noise: 0.5,
        murmur: 0.4,
    },
    Phone {
        hz: 2400.0,
        q: 2.0,
        len: 0.02,
        noise: 0.5,
        murmur: 0.3,
    },
    Phone {
        hz: 800.0,
        q: 0.7,
        len: 0.03,
        noise: 0.8,
        murmur: 0.0,
    },
    Phone {
        hz: 3500.0,
        q: 1.0,
        len: 0.035,
        noise: 0.8,
        murmur: 0.0,
    },
    Phone {
        hz: 2600.0,
        q: 1.5,
        len: 0.04,
        noise: 0.8,
        murmur: 0.0,
    },
    Phone {
        hz: 6000.0,
        q: 2.0,
        len: 0.09,
        noise: 0.45,
        murmur: 0.0,
    },
    Phone {
        hz: 3000.0,
        q: 1.5,
        len: 0.09,
        noise: 0.5,
        murmur: 0.0,
    },
    Phone {
        hz: 4500.0,
        q: 0.5,
        len: 0.07,
        noise: 0.25,
        murmur: 0.0,
    },
    H,
    Phone {
        hz: 300.0,
        q: 1.0,
        len: 0.06,
        noise: 0.0,
        murmur: 1.0,
    },
    Phone {
        hz: 300.0,
        q: 1.0,
        len: 0.05,
        noise: 0.0,
        murmur: 1.0,
    },
    Phone {
        hz: 400.0,
        q: 1.0,
        len: 0.04,
        noise: 0.0,
        murmur: 0.8,
    },
];

/// Vowel formants F1, F2, F3 in hertz (adult male averages): a, e, i, o, u,
/// schwa, ae, uh.
const VOWELS: [[f32; 3]; 8] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [300.0, 2250.0, 2950.0],
    [570.0, 840.0, 2410.0],
    [300.0, 870.0, 2240.0],
    [500.0, 1500.0, 2500.0],
    [660.0, 1720.0, 2410.0],
    [640.0, 1190.0, 2390.0],
];

/// The neutral vowel that the first syllable glides from.
const SCHWA: [f32; 3] = VOWELS[5];

/// Bandwidths of the three formants in hertz.
const FORMANT_BW: [f32; 3] = [70.0, 100.0, 140.0];

/// Part of each glottal cycle during which the vocal folds are open.
const OPEN_QUOTIENT: f32 = 0.6;

/// Vibrato rate of a wobbly voice in hertz.
const VIBRATO_HZ: f32 = 6.5;

/// One syllable ready to render.
#[derive(Debug, Clone, Copy)]
struct Syllable {
    /// Length in seconds.
    dur: f32,
    /// Leading consonant.
    cons: Phone,
    /// Formants at the start of the vowel (where the last one ended).
    from: [f32; 3],
    /// Formants the vowel glides to.
    to: [f32; 3],
    /// Pitch at the start and at the end, in hertz.
    f0: [f32; 2],
    /// How far the formants rise over the syllable (a tense, rising voice).
    lift: f32,
}

/// Glottal airflow over one cycle (`phase` in `[0, 1)`): a smooth opening
/// pulse that closes sharply, then stays shut. The peak is 1.
fn glottal_flow(phase: f32) -> f32 {
    let x = (phase / OPEN_QUOTIENT).min(1.0);
    x * x * (1.0 - x) * 6.75
}

/// Renders one syllable: consonant noise and murmur, then a voiced vowel
/// made from a glottal pulse train through three formant resonators in a row.
fn sing(syllable: &Syllable, voice: &Voice, rng: &mut Rng) -> Vec<f32> {
    let dur = syllable.dur.max(0.02);
    let cons_len = syllable.cons.len.min(0.45 * dur);
    let vowel_len = dur - cons_len;
    let mut hiss = Band::new(syllable.cons.hz, syllable.cons.q);
    let hiss_gain = band_noise_gain(syllable.cons.hz, syllable.cons.q);
    let mut nasal = OnePole::new(350.0);
    let mut formants = [Resonator::default(); 3];
    // Per-cycle jitter comes from its own stream, apart from the consonant
    // noise, so the two never reshuffle each other.
    let mut cycles = Rng::new(rng.next_u32());
    let mut phase = 0.0_f32;
    let mut last_flow = 0.0_f32;
    let mut jitter = 1.0_f32;
    let mut shimmer = 1.0_f32;
    render(dur, |t| {
        let along = t / dur;
        let vibrato = 1.0 + 0.6 * voice.wobble * (TAU * VIBRATO_HZ * t).sin();
        let f0 = lerp(syllable.f0[0], syllable.f0[1], along) * vibrato * jitter;
        phase += f0 / SR;
        if phase >= 1.0 {
            phase -= 1.0;
            jitter = 1.0 + 0.4 * voice.wobble * cycles.bipolar();
            shimmer = 1.0 - 3.0 * voice.wobble * cycles.unit();
        }
        let flow = glottal_flow(phase) * shimmer;
        // The derivative of the airflow is what radiates from the lips.
        let source = (flow - last_flow) * SR / f0;
        last_flow = flow;
        let glide = smoothstep((t - cons_len) / (0.4 * vowel_len));
        let lift = (1.0 + syllable.lift * along) * voice.formant_scale;
        let mut vowel = source;
        for (k, formant) in formants.iter_mut().enumerate() {
            formant.tune(
                lerp(syllable.from[k], syllable.to[k], glide) * lift,
                FORMANT_BW[k],
            );
            vowel = formant.run(vowel);
        }
        let onset = smoothstep((t - cons_len) / 0.025);
        let release = smoothstep((dur - t) / 0.035);
        let murmur = nasal.low(source) * syllable.cons.murmur * (1.0 - onset);
        let noise = hiss.run(rng.bipolar())
            * hiss_gain
            * syllable.cons.noise
            * 0.3
            * attack_decay(t, 0.003, 0.3 * cons_len + 0.01);
        (vowel * onset + murmur + noise) * release
    })
}

/// How a sentence ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Statement,
    Question,
    Exclaim,
}

/// What a character does to the speech.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Class {
    /// Spoken: letters, digits, emoji and other symbols.
    Letter,
    /// Not spoken and no pause: combining marks, joiners, quotes, brackets.
    Skip,
    /// A pause of this many seconds (at speed 1).
    Gap(f32),
    /// End of a sentence.
    End(Tone),
}

/// Pause between words, in seconds at speed 1.
const SPACE_GAP: f32 = 0.05;
/// Pause at a comma, colon or dash.
const COMMA_GAP: f32 = 0.16;
/// Pause after a sentence.
const STOP_GAP: f32 = 0.3;

/// True for characters that attach to the previous one and are not a letter
/// of their own: combining marks, variation selectors, zero-width joiners and
/// skin-tone modifiers. Counting text this way comes close to counting the
/// characters a reader sees, so "e" + U+0301 counts like "é".
fn is_attachment(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C..=0x200D
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1_F3FB..=0x1_F3FF
            | 0xE_0100..=0xE_01EF
    )
}

/// Punctuation that is neither spoken nor paused on.
fn is_silent_mark(c: char) -> bool {
    c.is_ascii_punctuation() || matches!(c, '¿' | '¡' | '«' | '»' | '“' | '”' | '„' | '‘' | '’')
}

/// Sorts a character into what it does to the speech.
fn classify(c: char) -> Class {
    match c {
        '?' | '？' => Class::End(Tone::Question),
        '!' | '！' => Class::End(Tone::Exclaim),
        '.' | '…' | '。' => Class::End(Tone::Statement),
        ',' | ';' | ':' | '–' | '—' | '、' | '，' => Class::Gap(COMMA_GAP),
        c if c.is_whitespace() => Class::Gap(SPACE_GAP),
        c if is_attachment(c) || is_silent_mark(c) => Class::Skip,
        _ => Class::Letter,
    }
}

/// One step of a spoken line.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Event {
    /// A syllable in a sentence with this ending; `from_end` counts the
    /// syllables after it in the same sentence (0 for the last one).
    Syllable { tone: Tone, from_end: usize },
    /// Silence of this many seconds at speed 1.
    Gap(f32),
}

/// Ends the current word: about one syllable per 2.5 visible characters.
fn flush_word(events: &mut Vec<Event>, letters: &mut usize) {
    let count = (*letters * 2).div_ceil(5);
    events.extend((0..count).map(|_| Event::Syllable {
        tone: Tone::Statement,
        from_end: 0,
    }));
    *letters = 0;
}

/// Adds a pause. Pauses never start a line, and back-to-back pauses merge
/// into the longest one.
fn push_gap(events: &mut Vec<Event>, gap: f32) {
    match events.last_mut() {
        Some(Event::Gap(last)) => *last = last.max(gap),
        Some(Event::Syllable { .. }) => events.push(Event::Gap(gap)),
        None => {}
    }
}

/// Gives every syllable of a finished sentence its tone and position.
fn close_sentence(sentence: &mut [Event], tone: Tone) {
    let mut from_end = 0;
    for event in sentence.iter_mut().rev() {
        if let Event::Syllable {
            tone: t,
            from_end: f,
        } = event
        {
            *t = tone;
            *f = from_end;
            from_end += 1;
        }
    }
}

/// Turns text into syllables and pauses. Iterates characters, never bytes.
fn plan(text: &str) -> Vec<Event> {
    let mut events = Vec::new();
    let mut letters = 0;
    let mut sentence_start = 0;
    for c in text.chars() {
        match classify(c) {
            Class::Letter => letters += 1,
            Class::Skip => {}
            Class::Gap(gap) => {
                flush_word(&mut events, &mut letters);
                push_gap(&mut events, gap);
            }
            Class::End(tone) => {
                flush_word(&mut events, &mut letters);
                close_sentence(&mut events[sentence_start..], tone);
                push_gap(&mut events, STOP_GAP);
                sentence_start = events.len();
            }
        }
    }
    flush_word(&mut events, &mut letters);
    close_sentence(&mut events[sentence_start..], Tone::Statement);
    if let Some(Event::Gap(_)) = events.last() {
        events.pop();
    }
    events
}

/// FNV-1a hash of the spoken characters only, so "Halt!" and "Halt?" pick
/// the same syllables and differ only in their melody.
fn text_hash(text: &str) -> u32 {
    text.chars()
        .filter(|&c| classify(c) == Class::Letter)
        .fold(0x811C_9DC5, |hash, c| {
            (hash ^ u32::from(c)).wrapping_mul(0x0100_0193)
        })
}

/// Melody and level of one syllable.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    /// Pitch factor at the start and at the end of the syllable.
    start: f32,
    end: f32,
    /// Formant rise over the syllable.
    lift: f32,
    /// Loudness factor.
    gain: f32,
    /// Length factor.
    stretch: f32,
}

/// The melody of a syllable from its sentence tone and its distance from the
/// sentence end: questions rise at the end, statements fall, exclamations
/// are louder and higher throughout.
fn contour(tone: Tone, from_end: usize) -> Shape {
    let (start, end, lift, gain, stretch) = match (tone, from_end) {
        (Tone::Question, 0) => (1.35, 2.0, 0.4, 1.0, 1.3),
        (Tone::Question, 1) => (1.12, 1.35, 0.2, 1.0, 1.0),
        (Tone::Question, 2) => (1.0, 1.12, 0.1, 1.0, 1.0),
        (Tone::Statement, 0) => (1.0, 0.82, 0.0, 0.9, 1.2),
        (Tone::Exclaim, 0) => (1.25, 0.95, 0.1, 1.6, 1.15),
        (Tone::Exclaim, _) => (1.15, 1.2, 0.05, 1.5, 1.0),
        (Tone::Statement | Tone::Question, _) => (1.0, 0.97, 0.0, 1.0, 1.0),
    };
    Shape {
        start,
        end,
        lift,
        gain,
        stretch,
    }
}

/// Length of an average syllable at speed 1, in seconds.
const SYLLABLE_SECS: f32 = 0.15;
/// Level of an average syllable before the soft limiter.
const SPEECH_LEVEL: f32 = 0.5;
/// Ceiling of the soft limiter.
const SPEECH_CEILING: f32 = 0.9;
/// Shortest line: 0.3 s.
const MIN_LINE_LEN: usize = 6_615;
/// Longest line: 6.0 s.
const MAX_LINE_LEN: usize = 132_300;

/// Formant-ish gibberish syllables (consonant noise bursts + vowel formants
/// on a glottal pulse train), one syllable per about 2.5 characters of `text`
/// (counting characters, not bytes, so any Unicode text works), pauses at
/// spaces and punctuation, a rising pitch at question marks and a louder,
/// higher voice for exclamations.
///
/// Syllable choice is seeded by `voice.seed` and the text, so the same line
/// always sounds the same. Timing depends only on the shape of the text and
/// the voice. The result lasts 0.3 to 6.0 s; longer text is cut off.
/// Voice settings outside a sensible range are clamped into it.
pub fn mumble(text: &str, voice: &Voice) -> Pcm {
    let events = plan(text);
    let total = events
        .iter()
        .filter(|e| matches!(e, Event::Syllable { .. }))
        .count();
    let voice = &voice.playable();
    let speed = voice.speed;
    let mut timing = Rng::new(voice.seed);
    let mut choice = Rng::new(voice.seed ^ text_hash(text).rotate_left(7));
    let mut out = Vec::new();
    let mut from = SCHWA;
    let mut index = 0;
    for event in events {
        if out.len() >= MAX_LINE_LEN {
            break;
        }
        match event {
            Event::Gap(gap) => out.resize(out.len() + secs(gap / speed), 0.0),
            Event::Syllable { tone, from_end } => {
                let shape = contour(tone, from_end);
                let dur = SYLLABLE_SECS / speed * timing.range(0.8, 1.2) * shape.stretch;
                let declination = 1.0 - 0.12 * index as f32 / total as f32;
                let pitch = voice.pitch_hz * declination * (1.0 + 0.08 * choice.bipolar());
                let to = VOWELS[choice.pick(VOWELS.len())];
                let syllable = Syllable {
                    dur,
                    cons: CONSONANTS[choice.pick(CONSONANTS.len())],
                    from,
                    to,
                    f0: [pitch * shape.start, pitch * shape.end],
                    lift: shape.lift,
                };
                let stress = choice.range(0.75, 1.0);
                let mut grain = Rng::new(choice.next_u32());
                let mut wave = sing(&syllable, voice, &mut grain);
                normalize(&mut wave, SPEECH_LEVEL * shape.gain * stress);
                out.extend(wave);
                from = to;
                index += 1;
            }
        }
    }
    out.truncate(MAX_LINE_LEN);
    out.resize(out.len().max(MIN_LINE_LEN), 0.0);
    for s in &mut out {
        *s = SPEECH_CEILING * (*s / SPEECH_CEILING).tanh();
    }
    fade_ends(&mut out);
    Pcm {
        sample_rate: SAMPLE_RATE,
        samples: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Sign changes per sample: a cheap brightness measure.
    fn zcr(samples: &[f32]) -> f32 {
        let crossings = samples
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        crossings as f32 / samples.len() as f32
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    /// Sign changes per sample after a strong low-pass: follows the pitch.
    fn low_zcr(samples: &[f32]) -> f32 {
        let mut first = OnePole::new(250.0);
        let mut second = OnePole::new(250.0);
        let low: Vec<f32> = samples.iter().map(|&s| second.low(first.low(s))).collect();
        zcr(&low)
    }

    /// Energy-weighted brightness: RMS of the sample-to-sample change over the
    /// RMS of the signal. Rises with the dominant frequency.
    fn brightness(samples: &[f32]) -> f32 {
        let diff: Vec<f32> = samples.windows(2).map(|w| w[1] - w[0]).collect();
        rms(&diff) / rms(samples)
    }

    /// Median pitch in hertz of the voiced frames, by autocorrelation.
    fn pitch(samples: &[f32]) -> f32 {
        const FRAME: usize = 1024;
        let lags = (SR / 400.0) as usize..(SR / 60.0) as usize;
        let mut found: Vec<f32> = samples
            .windows(FRAME)
            .step_by(FRAME / 2)
            .filter_map(|frame| {
                let energy: f32 = frame.iter().map(|s| s * s).sum();
                let (lag, corr) = lags
                    .clone()
                    .map(|lag| {
                        let corr: f32 = frame[..FRAME - lag]
                            .iter()
                            .zip(&frame[lag..])
                            .map(|(a, b)| a * b)
                            .sum();
                        (lag, corr / energy.max(1e-9))
                    })
                    .fold(
                        (0, f32::MIN),
                        |best, next| if next.1 > best.1 { next } else { best },
                    );
                (corr > 0.4).then_some(SR / lag as f32)
            })
            .collect();
        found.sort_by(f32::total_cmp);
        found[found.len() / 2]
    }

    fn mean_of(sfx: impl Fn(Floor) -> Sfx, floor: Floor, measure: fn(&[f32]) -> f32) -> f32 {
        (0..8)
            .map(|seed| measure(&synth(sfx(floor), seed).samples))
            .sum::<f32>()
            / 8.0
    }

    #[test]
    fn pcm_reports_duration_and_peak() {
        let pcm = Pcm {
            sample_rate: 4,
            samples: vec![0.5, -0.75, 0.25, 0.0, 0.1, 0.2],
        };
        assert_eq!(pcm.duration_secs(), 1.5);
        assert_eq!(pcm.peak(), 0.75);
        let zero_rate = Pcm {
            sample_rate: 0,
            samples: vec![0.0; 3],
        };
        assert_eq!(zero_rate.duration_secs(), 3.0);
        let empty = Pcm {
            sample_rate: SAMPLE_RATE,
            samples: Vec::new(),
        };
        assert_eq!(empty.duration_secs(), 0.0);
        assert_eq!(empty.peak(), 0.0);
    }

    #[test]
    fn wav_header_and_samples_are_exact() {
        let pcm = Pcm {
            sample_rate: 22_050,
            samples: vec![0.0, 1.0, -1.0, 0.5, 2.0, -2.0, f32::NAN],
        };
        let bytes = encode_wav(&pcm);
        let mut expected = Vec::new();
        expected.extend_from_slice(b"RIFF");
        expected.extend_from_slice(&[50, 0, 0, 0]);
        expected.extend_from_slice(b"WAVEfmt ");
        expected.extend_from_slice(&[16, 0, 0, 0, 1, 0, 1, 0]);
        expected.extend_from_slice(&[0x22, 0x56, 0, 0, 0x44, 0xAC, 0, 0]);
        expected.extend_from_slice(&[2, 0, 16, 0]);
        expected.extend_from_slice(b"data");
        expected.extend_from_slice(&[14, 0, 0, 0]);
        expected.extend_from_slice(&[0, 0, 0xFF, 0x7F, 0x01, 0x80, 0x00, 0x40]);
        expected.extend_from_slice(&[0xFF, 0x7F, 0x01, 0x80, 0, 0]);
        assert_eq!(bytes, expected);
    }

    #[test]
    fn wav_decode_gives_exact_values() {
        let pcm = Pcm {
            sample_rate: 8_000,
            samples: vec![0.0, 1.0, -1.0, 0.5],
        };
        let decoded = decode_wav(&encode_wav(&pcm)).expect("valid wav");
        assert_eq!(decoded.sample_rate, 8_000);
        assert_eq!(decoded.samples, vec![0.0, 1.0, -1.0, 16_384.0 / 32_767.0]);
    }

    #[test]
    fn wav_round_trip_is_within_one_step() {
        let pcm = synth(Sfx::DoorThud, 3);
        let decoded = decode_wav(&encode_wav(&pcm)).expect("valid wav");
        assert_eq!(decoded.sample_rate, SAMPLE_RATE);
        assert_eq!(decoded.samples.len(), pcm.samples.len());
        let worst = pcm
            .samples
            .iter()
            .zip(&decoded.samples)
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(worst <= 1.0 / 32_767.0, "worst error {worst}");
    }

    #[test]
    fn wav_decode_accepts_an_empty_sound() {
        let empty = Pcm {
            sample_rate: 100,
            samples: Vec::new(),
        };
        assert_eq!(decode_wav(&encode_wav(&empty)), Some(empty));
    }

    #[test]
    fn wav_decode_rejects_anything_else() {
        let good = encode_wav(&Pcm {
            sample_rate: 22_050,
            samples: vec![0.25, -0.25, 0.5, -0.5],
        });
        assert!(decode_wav(&good).is_some());
        // Corrupt one header field at a time: RIFF tag, RIFF size, WAVE tag,
        // fmt tag, fmt size, format, channels (stereo), byte rate, frame
        // size, bits per sample (8), data tag.
        for (offset, value) in [
            (0, b'X'),
            (4, 99),
            (8, b'X'),
            (12, b'X'),
            (16, 18),
            (20, 3),
            (22, 2),
            (24, 0x11),
            (28, 0),
            (32, 4),
            (34, 8),
            (36, b'X'),
        ] {
            let mut bad = good.clone();
            bad[offset] = value;
            assert_eq!(decode_wav(&bad), None, "offset {offset}");
        }
        assert_eq!(decode_wav(&[]), None);
        assert_eq!(decode_wav(&good[..43]), None);
        assert_eq!(decode_wav(&good[..44]), None);
        assert_eq!(decode_wav(&good[..51]), None);
        // An odd data length that is otherwise consistent.
        let mut odd = good[..51].to_vec();
        odd[4] = 43;
        odd[40] = 7;
        assert_eq!(decode_wav(&odd), None);
    }

    #[test]
    fn rng_is_deterministic_and_never_stuck() {
        let mut zero = Rng::new(0);
        let first: Vec<u32> = (0..4).map(|_| zero.next_u32()).collect();
        let mut again = Rng::new(0);
        let second: Vec<u32> = (0..4).map(|_| again.next_u32()).collect();
        assert_eq!(first, second);
        assert_eq!(first.iter().collect::<HashSet<_>>().len(), 4);
        let mut one = Rng::new(1);
        assert_ne!(first, (0..4).map(|_| one.next_u32()).collect::<Vec<_>>());
        assert_eq!(mix(0), 0);
        assert_eq!(mix(1), 1_753_845_952);
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let unit = rng.unit();
            assert!((0.0..1.0).contains(&unit));
            let bipolar = rng.bipolar();
            assert!((-1.0..1.0).contains(&bipolar));
            let ranged = rng.range(2.0, 3.0);
            assert!((2.0..3.0).contains(&ranged));
            assert!(rng.pick(3) < 3);
        }
    }

    #[test]
    fn helpers_give_exact_values() {
        assert_eq!(secs(1.0), 22_050);
        assert_eq!(secs(0.3), MIN_LINE_LEN);
        assert_eq!(secs(6.0), MAX_LINE_LEN);
        assert_eq!(lerp(2.0, 4.0, 0.25), 2.5);
        assert_eq!(smoothstep(-1.0), 0.0);
        assert_eq!(smoothstep(0.5), 0.5);
        assert_eq!(smoothstep(2.0), 1.0);
        assert_eq!(decay(0.0, 0.1), 1.0);
        assert!((decay(0.1, 0.1) - (-1.0_f32).exp()).abs() < 1e-6);
        assert_eq!(attack_decay(0.0, 0.01, 1.0), 0.0);
        assert!((attack_decay(0.005, 0.01, 1.0) - 0.5 * decay(0.005, 1.0)).abs() < 1e-6);
        assert_eq!(bell(0.3, 0.3, 0.1), 1.0);
        assert!((bell(0.4, 0.3, 0.1) - (-1.0_f32).exp()).abs() < 1e-6);
        assert_eq!(hann(0.0, 1.0), 0.0);
        assert_eq!(hann(0.5, 1.0), 1.0);
        assert_eq!(glottal_flow(0.0), 0.0);
        assert!((glottal_flow(0.4) - 1.0).abs() < 1e-6);
        assert_eq!(glottal_flow(0.8), 0.0);
        assert!((one_pole_coef(SR / TAU) - (1.0 - (-1.0_f32).exp())).abs() < 1e-6);
    }

    #[test]
    fn mixing_offsets_and_truncates() {
        let mut out = vec![0.0; secs(0.001) + 2];
        add(&mut out, 0.001, &[1.0, 2.0, 3.0], 0.5);
        assert_eq!(&out[out.len() - 3..], &[0.0, 0.5, 1.0]);
    }

    #[test]
    fn fades_and_normalising_are_exact() {
        let mut ones = vec![1.0; 1000];
        fade_ends(&mut ones);
        assert_eq!(ones[0], 0.0);
        assert_eq!(ones[22], 0.5);
        assert_eq!(ones[500], 1.0);
        assert_eq!(ones[999], 0.0);
        let mut tiny = vec![1.0];
        fade_ends(&mut tiny);
        assert_eq!(tiny, vec![0.0]);
        let mut empty: Vec<f32> = Vec::new();
        fade_ends(&mut empty);
        let mut silent = vec![0.0; 4];
        normalize(&mut silent, 0.8);
        assert_eq!(silent, vec![0.0; 4]);
        let mut loud = vec![0.5, -2.0, 1.0];
        normalize(&mut loud, 0.8);
        assert_eq!(loud, vec![0.2, -0.8, 0.4]);
        let finished = finish(vec![0.0; 10], 0.5);
        assert_eq!(finished.sample_rate, SAMPLE_RATE);
        assert_eq!(finished.samples, vec![0.0; 10]);
    }

    #[test]
    fn filters_pass_their_band_and_block_the_rest() {
        let tone = |hz: f32| render(0.2, move |t| (TAU * hz * t).sin());
        let through_band = |hz: f32| {
            let mut band = Band::new(1000.0, 2.0);
            let out: Vec<f32> = tone(hz).iter().map(|&s| band.run(s)).collect();
            peak_of(&out[secs(0.1)..])
        };
        assert!((through_band(1000.0) - 1.0).abs() < 0.02);
        assert!(through_band(150.0) < 0.1);
        assert!(through_band(6000.0) < 0.1);
        let mut low = OnePole::new(200.0);
        let out: Vec<f32> = tone(4000.0).iter().map(|&s| low.low(s)).collect();
        assert!(peak_of(&out[secs(0.1)..]) < 0.06);
        let mut dc = OnePole::new(200.0);
        let settled = (0..2000).map(|_| dc.low(1.0)).last().unwrap_or(0.0);
        assert!((settled - 1.0).abs() < 1e-4);
    }

    #[test]
    fn noise_gains_bring_noise_to_unit_rms() {
        let mut rng = Rng::new(11);
        let mut band = Band::new(2000.0, 1.0);
        let gain = band_noise_gain(2000.0, 1.0);
        let banded: Vec<f32> = (0..44_100)
            .map(|_| band.run(rng.bipolar()) * gain)
            .collect();
        assert!((rms(&banded) - 1.0).abs() < 0.15, "{}", rms(&banded));
        let mut low = OnePole::new(300.0);
        let gain = low_noise_gain(300.0);
        let lowered: Vec<f32> = (0..44_100).map(|_| low.low(rng.bipolar()) * gain).collect();
        assert!((rms(&lowered) - 1.0).abs() < 0.15, "{}", rms(&lowered));
    }

    #[test]
    fn pluck_rings_at_its_pitch() {
        let mut rng = Rng::new(5);
        let string = pluck(&mut rng, 0.5, 98.0, 0.996);
        assert_eq!(string.len(), secs(0.5));
        // 98 Hz gives a 225-sample loop, so the wave nearly repeats.
        let late = &string[secs(0.2)..secs(0.2) + 225];
        let next = &string[secs(0.2) + 225..secs(0.2) + 450];
        let error: f32 = late.iter().zip(next).map(|(a, b)| (a - b).abs()).sum();
        let size: f32 = late.iter().map(|a| a.abs()).sum();
        assert!(error < 0.2 * size, "{error} vs {size}");
    }

    #[test]
    fn sfx_all_lists_every_effect_once() {
        assert_eq!(Sfx::ALL.len(), 72);
        assert_eq!(Sfx::ALL.iter().collect::<HashSet<_>>().len(), 72);
        assert!(Sfx::ALL.contains(&Sfx::ArrowSnap));
        assert!(Sfx::ALL.contains(&Sfx::BladeHit));
        assert_eq!(Floor::ALL.iter().collect::<HashSet<_>>().len(), 8);
        for floor in Floor::ALL {
            assert!(Sfx::ALL.contains(&Sfx::Footstep(floor)));
            assert!(Sfx::ALL.contains(&Sfx::Landing(floor)));
            assert!(Sfx::ALL.contains(&Sfx::Drop(floor)));
        }
    }

    #[test]
    fn every_effect_is_clean_short_and_seeded() {
        let long = [
            Sfx::BowCreak,
            Sfx::DoorCreak,
            Sfx::AlertHorn,
            Sfx::Hiss,
            Sfx::ChestLid,
            Sfx::ChestCreakFast,
            Sfx::LockRattle,
            Sfx::CatHiss,
            Sfx::CatScream,
            Sfx::CatPurr,
            Sfx::DogGrowl,
            Sfx::DogChew,
            Sfx::DogWhine,
        ];
        for &sfx in Sfx::ALL {
            let pcm = synth(sfx, 1);
            let samples = &pcm.samples;
            assert_eq!(pcm.sample_rate, SAMPLE_RATE);
            assert!(samples.iter().all(|s| s.is_finite()), "{sfx:?}");
            let peak = pcm.peak();
            assert!(peak > 0.05, "{sfx:?} peak {peak}");
            assert!(peak <= 0.9, "{sfx:?} peak {peak}");
            assert!(rms(samples) > 0.01, "{sfx:?} is nearly silent");
            assert!(samples[0].abs() < 0.02, "{sfx:?} starts with a click");
            assert!(
                samples[samples.len() - 1].abs() < 0.02,
                "{sfx:?} ends with a click"
            );
            let limit = if sfx == Sfx::ChestCreakSlow {
                2.1
            } else if long.contains(&sfx) {
                1.5
            } else {
                0.6
            };
            assert!(pcm.duration_secs() <= limit, "{sfx:?} is too long");
            assert_eq!(synth(sfx, 1), pcm, "{sfx:?} is not deterministic");
            assert_ne!(
                synth(sfx, 2).samples,
                pcm.samples,
                "{sfx:?} ignores the seed"
            );
        }
    }

    #[test]
    fn menu_sounds_are_short_bounded_deterministic_and_distinct() {
        // WISH-016: tavern sounds for the menu.
        let menu = [Sfx::MenuKnock, Sfx::MenuPage, Sfx::MenuCoin, Sfx::MenuBack];
        for sfx in menu {
            for seed in 0..6 {
                let pcm = synth(sfx, seed);
                assert_eq!(pcm, synth(sfx, seed), "{sfx:?} is deterministic");
                assert!(pcm.duration_secs() > 0.05 && pcm.duration_secs() < 0.5);
                assert!(pcm.samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                assert!(pcm.peak() > 0.2, "{sfx:?} is not silent");
                assert!(rms(&pcm.samples) > 0.01, "{sfx:?} is not silent");
            }
            assert_ne!(synth(sfx, 1).samples, synth(sfx, 2).samples, "{sfx:?}");
        }
        let mean = |sfx: Sfx, measure: fn(&[f32]) -> f32| {
            (0..6).map(|s| measure(&synth(sfx, s).samples)).sum::<f32>() / 6.0
        };
        // The coin rings high, the knock and the thud are low and wooden,
        // the thud lower still; the parchment is noise, brighter than wood.
        let coin = mean(Sfx::MenuCoin, brightness);
        let knock = mean(Sfx::MenuKnock, brightness);
        let back = mean(Sfx::MenuBack, brightness);
        let page = mean(Sfx::MenuPage, zcr);
        assert!(coin > knock * 2.0, "coin {coin} knock {knock}");
        assert!(back < knock, "back {back} knock {knock}");
        assert!(page > mean(Sfx::MenuKnock, zcr) * 2.0, "page {page}");
        // The page rustle lasts longest of the four, the knock is the shortest.
        let len = |sfx| synth(sfx, 3).samples.len();
        assert!(len(Sfx::MenuPage) > len(Sfx::MenuCoin));
        assert!(len(Sfx::MenuKnock) < len(Sfx::MenuBack));
    }

    #[test]
    fn an_arrow_snap_is_short_dry_and_bright() {
        // Q85: an arrow that breaks on stone snaps like a dry stick. Checked
        // by numbers, not by ear: it peaks at once and never clips, lasts
        // 0.22 s with nearly all of it in the first 60 ms (no ring, no
        // skitter), and is brighter than an arrow into wood.
        for seed in 0..6 {
            let pcm = synth(Sfx::ArrowSnap, seed);
            let s = &pcm.samples;
            assert_eq!(s.len(), secs(0.22), "seed {seed}");
            assert!(
                (pcm.peak() - 0.6).abs() < 1e-6,
                "seed {seed}: {}",
                pcm.peak()
            );
            assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 0.6 + 1e-6));
            let loudest = s
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(i, _)| i)
                .unwrap();
            assert!(loudest < secs(0.015), "seed {seed}: loudest at {loudest}");
            let energy = |part: &[f32]| part.iter().map(|x| x * x).sum::<f32>();
            let early = energy(&s[..secs(0.06)]) / energy(s);
            assert!(early > 0.95, "seed {seed}: {early}");
        }
        let mean = |sfx: Sfx, measure: fn(&[f32]) -> f32| {
            (0..6).map(|s| measure(&synth(sfx, s).samples)).sum::<f32>() / 6.0
        };
        let snap = mean(Sfx::ArrowSnap, brightness);
        let wood = mean(Sfx::ArrowImpactWood, brightness);
        assert!(snap > wood * 1.5, "snap {snap} wood {wood}");
    }

    #[test]
    fn a_blade_hit_is_short_sharp_and_dry() {
        // Decision 0003 checks the character by analysis, not by ear. A
        // blade on a padded coat hits at once, is over within a third of a
        // second with nearly all of it in the first tenth (dry: no wet
        // tail), is brighter than the blackjack's club and less noisy than
        // the swing's rush of air.
        for seed in 0..6 {
            let s = synth(Sfx::BladeHit, seed).samples;
            let loudest = s
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(i, _)| i)
                .unwrap();
            assert!(loudest < secs(0.015), "seed {seed}: loudest at {loudest}");
            assert!(s.len() <= secs(0.3), "seed {seed}: {} samples", s.len());
            let energy = |part: &[f32]| part.iter().map(|x| x * x).sum::<f32>();
            let early = energy(&s[..secs(0.1)]) / energy(&s);
            assert!(early > 0.9, "seed {seed}: {early}");
        }
        let mean = |sfx: Sfx, measure: fn(&[f32]) -> f32| {
            (0..6).map(|s| measure(&synth(sfx, s).samples)).sum::<f32>() / 6.0
        };
        let blade = mean(Sfx::BladeHit, brightness);
        let club = mean(Sfx::BlackjackThud, brightness);
        assert!(blade > club * 1.5, "blade {blade} club {club}");
        let noise = mean(Sfx::BladeHit, zcr);
        let swing = mean(Sfx::SwordSwing, zcr);
        assert!(noise < swing, "blade {noise} swing {swing}");
    }

    #[test]
    fn effect_lengths_are_exact() {
        let expected = [
            (Sfx::Footstep(Floor::Earth), 4_410),
            (Sfx::Footstep(Floor::Cobble), 4_851),
            (Sfx::Footstep(Floor::Wood), 5_733),
            (Sfx::Footstep(Floor::Straw), 6_174),
            (Sfx::Footstep(Floor::Stone), 5_292),
            (Sfx::Footstep(Floor::Grass), 4_851),
            (Sfx::Footstep(Floor::Carpet), 3_969),
            (Sfx::Footstep(Floor::Gravel), 6_615),
            (Sfx::Landing(Floor::Earth), 7_056),
            (Sfx::Landing(Floor::Cobble), 7_762),
            (Sfx::Landing(Floor::Wood), 9_173),
            (Sfx::Landing(Floor::Straw), 9_878),
            (Sfx::Landing(Floor::Stone), 8_467),
            (Sfx::Landing(Floor::Grass), 7_762),
            (Sfx::Landing(Floor::Carpet), 6_350),
            (Sfx::Landing(Floor::Gravel), 10_584),
            (Sfx::BowCreak, 22_050),
            (Sfx::BowRelease, 11_025),
            (Sfx::BowDrawLow, 6_615),
            (Sfx::BowDrawMid, 6_615),
            (Sfx::BowDrawHigh, 6_615),
            (Sfx::BowDryFire, 6_615),
            (Sfx::ArrowImpactWood, 9_923),
            (Sfx::ArrowImpactStone, 7_718),
            (Sfx::ArrowImpactStraw, 6_615),
            (Sfx::ArrowSnap, 4_851),
            (Sfx::WaterSplash, 13_230),
            (Sfx::Hiss, 28_665),
            (Sfx::DoorCreak, 27_563),
            (Sfx::DoorThud, 12_128),
            (Sfx::BlackjackThud, 5_513),
            (Sfx::SwordSwing, 9_923),
            (Sfx::SwordHitStraw, 7_718),
            (Sfx::BladeHit, 6_615),
            (Sfx::AlertHorn, 28_665),
            (Sfx::Shout, 11_025),
            (Sfx::CoinJingle, 12_128),
            (Sfx::Pickup, 7_718),
            (Sfx::Eat, 9_923),
            (Sfx::BodyDrop, 13_230),
            (Sfx::MenuKnock, 2_646),
            (Sfx::MenuPage, 7_056),
            (Sfx::MenuCoin, 6_174),
            (Sfx::MenuBack, 3_969),
            (Sfx::Drop(Floor::Earth), 9_261),
            (Sfx::Drop(Floor::Cobble), 9_261),
            (Sfx::Drop(Floor::Wood), 9_261),
            (Sfx::Drop(Floor::Straw), 9_261),
            (Sfx::Drop(Floor::Stone), 9_261),
            (Sfx::Drop(Floor::Grass), 9_261),
            (Sfx::Drop(Floor::Carpet), 9_261),
            (Sfx::Drop(Floor::Gravel), 9_261),
            (Sfx::BoardCreak, 9_689),
            (Sfx::MeatSlap, 6_615),
            (Sfx::ChestLid, 15_435),
            (Sfx::ChestCreakFast, 16_538),
            (Sfx::ChestCreakSlow, 44_100),
            (Sfx::LockRattle, 12_128),
            (Sfx::CatHiss, 17_640),
            (Sfx::CatScream, 26_460),
            (Sfx::CatMeow, 11_025),
            (Sfx::CatPurr, 30_870),
            (Sfx::DogBark, 11_025),
            (Sfx::DogGrowl, 26_460),
            (Sfx::DogChew, 22_050),
            (Sfx::DogWhine, 17_640),
            (Sfx::PegTock, 4_851),
            (Sfx::GuardGrunt, 8_379),
            (Sfx::GuardWhoosh, 8_820),
            (Sfx::PlayerThud, 7_718),
            (Sfx::SteelClang, 13_230),
        ];
        for (sfx, len) in expected {
            assert_eq!(synth(sfx, 9).samples.len(), len, "{sfx:?}");
        }
    }

    #[test]
    fn hard_floors_sound_brighter_than_soft_ones() {
        // Averaged over eight seeds. Zero-crossing rate first, then an
        // energy-weighted measure that ignores the quiet tails.
        for sfx in [Sfx::Footstep as fn(Floor) -> Sfx, Sfx::Landing] {
            let earth = mean_of(sfx, Floor::Earth, zcr);
            let straw = mean_of(sfx, Floor::Straw, zcr);
            let earth_energy = mean_of(sfx, Floor::Earth, brightness);
            let straw_energy = mean_of(sfx, Floor::Straw, brightness);
            for hard in [Floor::Cobble, Floor::Stone] {
                let bright = mean_of(sfx, hard, zcr);
                assert!(bright > 1.5 * earth, "{hard:?} {bright} vs earth {earth}");
                assert!(bright > 1.25 * straw, "{hard:?} {bright} vs straw {straw}");
                let energy = mean_of(sfx, hard, brightness);
                assert!(energy > 3.0 * earth_energy, "{hard:?} {energy}");
                assert!(energy > 1.1 * straw_energy, "{hard:?} {energy}");
            }
        }
    }

    #[test]
    fn landings_are_longer_and_deeper_than_steps() {
        for floor in Floor::ALL {
            let step = synth(Sfx::Footstep(floor), 4);
            let landing = synth(Sfx::Landing(floor), 4);
            assert!(landing.samples.len() > step.samples.len(), "{floor:?}");
            assert!(
                low_zcr(&landing.samples) < low_zcr(&step.samples) * 1.05,
                "{floor:?}"
            );
        }
    }

    #[test]
    fn hiss_loses_its_high_band_first() {
        let pcm = synth(Sfx::Hiss, 2);
        let early = &pcm.samples[secs(0.05)..secs(0.25)];
        let late = &pcm.samples[secs(0.8)..secs(1.0)];
        assert!(brightness(early) > brightness(late) * 1.2);
        assert!(zcr(early) > zcr(late));
        assert!(rms(early) > rms(late) * 2.0);
    }

    #[test]
    fn the_draw_creaks_climb_as_the_string_tightens() {
        // WISH-035: the draw sounds rise with the draw power.
        let mean = |sfx: Sfx, measure: fn(&[f32]) -> f32| {
            (0..3).map(|s| measure(&synth(sfx, s).samples)).sum::<f32>() / 3.0
        };
        let low = mean(Sfx::BowDrawLow, brightness);
        let mid = mean(Sfx::BowDrawMid, brightness);
        let high = mean(Sfx::BowDrawHigh, brightness);
        assert!(low < mid && mid < high, "{low} {mid} {high}");
        let (zl, zh) = (mean(Sfx::BowDrawLow, zcr), mean(Sfx::BowDrawHigh, zcr));
        assert!(zh > zl * 1.3, "{zl} {zh}");
        for sfx in [Sfx::BowDrawLow, Sfx::BowDrawMid, Sfx::BowDrawHigh] {
            let pcm = synth(sfx, 5);
            // Each creak grows over its length: the pulses quicken.
            let n = pcm.samples.len();
            let first = &pcm.samples[n / 10..n * 4 / 10];
            let last = &pcm.samples[n * 5 / 10..n * 8 / 10];
            assert!(zcr(last) > zcr(first) * 0.9, "{sfx:?}");
            assert!(pcm.duration_secs() <= 0.31, "{sfx:?} is a short grain");
        }
        // A stage past the last is the last.
        let rng = &mut Rng::new(9);
        let past = bow::draw_grain(rng, 7);
        let rng = &mut Rng::new(9);
        assert_eq!(past, bow::draw_grain(rng, 2));
    }

    #[test]
    fn a_shot_whooshes_away_and_a_dry_fire_only_slaps() {
        for seed in 0..3 {
            let shot = synth(Sfx::BowRelease, seed).samples;
            let dry = synth(Sfx::BowDryFire, seed).samples;
            // The twang carries the low string note in both, before the
            // whoosh of a shot takes over.
            assert!(low_zcr(&shot[..secs(0.05)]) < 0.03, "seed {seed}");
            assert!(low_zcr(&dry[..secs(0.05)]) < 0.03, "seed {seed}");
            // The whoosh: shortly after the twang the shot is bright and
            // still loud; the dry fire has already died down.
            let shot_air = &shot[secs(0.06)..secs(0.14)];
            let dry_air = &dry[secs(0.06)..secs(0.14)];
            assert!(brightness(shot_air) > brightness(dry_air), "seed {seed}");
            let early = rms(&dry[..secs(0.05)]);
            assert!(rms(dry_air) < early * 0.4, "the slap is short");
            assert!(rms(shot_air) > rms(&shot[..secs(0.05)]) * 0.3);
            assert!(dry.len() < shot.len());
        }
    }

    #[test]
    fn bow_creak_speeds_up_and_horn_sags() {
        let bow = synth(Sfx::BowCreak, 3);
        let first = &bow.samples[secs(0.1)..secs(0.4)];
        let last = &bow.samples[secs(0.6)..secs(0.9)];
        assert!(rms(last) > rms(first), "creak should get denser");
        let horn = synth(Sfx::AlertHorn, 3);
        let middle = low_zcr(&horn.samples[secs(0.2)..secs(0.4)]);
        let end = low_zcr(&horn.samples[secs(1.05)..secs(1.25)]);
        assert!(end < middle, "middle {middle} end {end}");
    }

    #[test]
    fn voices_have_their_own_character() {
        let mentor = Voice::mentor();
        let trainee = Voice::trainee();
        let sergeant = Voice::sergeant();
        assert_eq!(mentor.pitch_hz, 92.0);
        assert_eq!(trainee.pitch_hz, 165.0);
        assert_eq!(sergeant.pitch_hz, 118.0);
        assert!(trainee.speed > sergeant.speed);
        assert!(sergeant.speed > mentor.speed);
        assert!(trainee.wobble > mentor.wobble);
        assert!(mentor.wobble > sergeant.wobble);
        assert!(mentor.formant_scale < sergeant.formant_scale);
        assert!(sergeant.formant_scale < trainee.formant_scale);
        let line = "Keep to the shadows and mind the dogs, lad.";
        let low = mumble(line, &mentor);
        let high = mumble(line, &trainee);
        let gruff = mumble(line, &sergeant);
        let (low_hz, high_hz, gruff_hz) = (
            pitch(&low.samples),
            pitch(&high.samples),
            pitch(&gruff.samples),
        );
        assert!((75.0..100.0).contains(&low_hz), "mentor {low_hz}");
        assert!((140.0..180.0).contains(&high_hz), "trainee {high_hz}");
        assert!((95.0..130.0).contains(&gruff_hz), "sergeant {gruff_hz}");
        assert!(low_zcr(&high.samples) > low_zcr(&low.samples));
        assert!(high.samples.len() < gruff.samples.len());
        assert!(gruff.samples.len() < low.samples.len());
    }

    #[test]
    fn classify_covers_every_kind_of_character() {
        assert_eq!(classify('?'), Class::End(Tone::Question));
        assert_eq!(classify('？'), Class::End(Tone::Question));
        assert_eq!(classify('!'), Class::End(Tone::Exclaim));
        assert_eq!(classify('…'), Class::End(Tone::Statement));
        assert_eq!(classify('.'), Class::End(Tone::Statement));
        assert_eq!(classify(','), Class::Gap(COMMA_GAP));
        assert_eq!(classify('—'), Class::Gap(COMMA_GAP));
        assert_eq!(classify(' '), Class::Gap(SPACE_GAP));
        assert_eq!(classify('\n'), Class::Gap(SPACE_GAP));
        assert_eq!(classify('\u{301}'), Class::Skip);
        assert_eq!(classify('\u{200D}'), Class::Skip);
        assert_eq!(classify('\u{1F3FD}'), Class::Skip);
        assert_eq!(classify('"'), Class::Skip);
        assert_eq!(classify('¿'), Class::Skip);
        assert_eq!(classify('’'), Class::Skip);
        assert_eq!(classify('a'), Class::Letter);
        assert_eq!(classify('ß'), Class::Letter);
        assert_eq!(classify('語'), Class::Letter);
        assert_eq!(classify('🙂'), Class::Letter);
        assert_eq!(classify('7'), Class::Letter);
    }

    #[test]
    fn plan_counts_syllables_and_pauses() {
        let syl = |tone, from_end| Event::Syllable { tone, from_end };
        assert_eq!(plan(""), Vec::new());
        assert_eq!(plan("  , "), Vec::new());
        assert_eq!(plan("a"), vec![syl(Tone::Statement, 0)]);
        assert_eq!(
            plan("  Hello, you?! Go"),
            vec![
                syl(Tone::Question, 3),
                syl(Tone::Question, 2),
                Event::Gap(COMMA_GAP),
                syl(Tone::Question, 1),
                syl(Tone::Question, 0),
                Event::Gap(STOP_GAP),
                syl(Tone::Statement, 0),
            ]
        );
        assert_eq!(
            plan("Halt! Now."),
            vec![
                syl(Tone::Exclaim, 1),
                syl(Tone::Exclaim, 0),
                Event::Gap(STOP_GAP),
                syl(Tone::Statement, 1),
                syl(Tone::Statement, 0),
            ]
        );
        // "don't" is one word of four letters; the combining accent and the
        // apostrophe are not letters.
        assert_eq!(plan("don't"), plan("dont"));
        assert_eq!(plan("e\u{301}e\u{301}e\u{301}"), plan("ééé"));
    }

    #[test]
    fn plan_syllable_count_follows_letter_count() {
        let count = |text: &str| {
            plan(text)
                .iter()
                .filter(|e| matches!(e, Event::Syllable { .. }))
                .count()
        };
        assert_eq!(count("a"), 1);
        assert_eq!(count("ab"), 1);
        assert_eq!(count("abc"), 2);
        assert_eq!(count("abcde"), 2);
        assert_eq!(count("abcdef"), 3);
        assert_eq!(count("ééééé"), 2);
        assert_eq!(count("🙂🙂🙂"), 2);
    }

    #[test]
    fn contour_shapes_every_tone() {
        let shape = |start, end, lift, gain, stretch| Shape {
            start,
            end,
            lift,
            gain,
            stretch,
        };
        // A question climbs over its last three syllables.
        assert_eq!(contour(Tone::Question, 2), shape(1.0, 1.12, 0.1, 1.0, 1.0));
        assert_eq!(contour(Tone::Question, 1), shape(1.12, 1.35, 0.2, 1.0, 1.0));
        assert_eq!(contour(Tone::Question, 0), shape(1.35, 2.0, 0.4, 1.0, 1.3));
        // A statement drifts down and falls at the end.
        assert_eq!(contour(Tone::Statement, 3), shape(1.0, 0.97, 0.0, 1.0, 1.0));
        assert_eq!(contour(Tone::Question, 3), contour(Tone::Statement, 3));
        assert_eq!(contour(Tone::Statement, 0), shape(1.0, 0.82, 0.0, 0.9, 1.2));
        // An exclamation is louder and higher throughout.
        assert_eq!(contour(Tone::Exclaim, 4), shape(1.15, 1.2, 0.05, 1.5, 1.0));
        assert_eq!(contour(Tone::Exclaim, 0), shape(1.25, 0.95, 0.1, 1.6, 1.15));
    }

    #[test]
    fn text_hash_ignores_punctuation_only() {
        assert_eq!(text_hash("Halt!"), text_hash("Halt?"));
        assert_eq!(text_hash("Halt!"), text_hash("Halt"));
        assert_ne!(text_hash("Halt"), text_hash("Hold"));
        assert_eq!(text_hash(""), 0x811C_9DC5);
    }

    #[test]
    fn mumble_is_clamped_to_its_limits() {
        let voice = Voice::trainee();
        assert_eq!(mumble("", &voice).samples, vec![0.0; MIN_LINE_LEN]);
        assert_eq!(mumble(" ?! ", &voice).samples, vec![0.0; MIN_LINE_LEN]);
        assert_eq!(mumble("a", &voice).samples.len(), MIN_LINE_LEN);
        let long = "Psst! ".repeat(200);
        let pcm = mumble(&long, &voice);
        assert_eq!(pcm.samples.len(), MAX_LINE_LEN);
        assert_eq!(pcm.samples[0], 0.0);
        assert_eq!(pcm.samples[MAX_LINE_LEN - 1], 0.0);
    }

    #[test]
    fn mumble_grows_with_text_and_is_deterministic() {
        let voice = Voice::sergeant();
        let short = mumble("Halt there.", &voice);
        let medium = mumble("Halt there, you scoundrel, and show me your hands.", &voice);
        let long = mumble(
            "Halt there, you scoundrel, and show me your hands. Slowly. No, the other hand.",
            &voice,
        );
        assert!(short.samples.len() < medium.samples.len());
        assert!(medium.samples.len() < long.samples.len());
        assert_eq!(mumble("Halt there.", &voice), short);
        let other = Voice { seed: 99, ..voice };
        assert_ne!(mumble("Halt there.", &other).samples, short.samples);
        for pcm in [&short, &medium, &long] {
            assert!(pcm.samples.iter().all(|s| s.is_finite()));
            assert!(pcm.peak() <= SPEECH_CEILING);
            assert!(pcm.peak() > 0.2);
            assert_eq!(pcm.samples[0], 0.0);
            assert_eq!(pcm.samples[pcm.samples.len() - 1], 0.0);
        }
    }

    #[test]
    fn mumble_counts_characters_not_bytes() {
        let voice = Voice::mentor();
        let accented = mumble("ééééé ééééé ééééé ééééé", &voice);
        let plain = mumble("eeeee eeeee eeeee eeeee", &voice);
        let decomposed = mumble(
            &"e\u{301}e\u{301}e\u{301}e\u{301}e\u{301} ".repeat(4),
            &voice,
        );
        assert_eq!(accented.samples.len(), plain.samples.len());
        assert_eq!(decomposed.samples.len(), plain.samples.len());
        assert_ne!(accented.samples, plain.samples);
        let greeting = mumble("Grüß Gott 🙂", &voice);
        assert!(greeting.samples.iter().all(|s| s.is_finite()));
        assert!(greeting.peak() > 0.2);
        assert!(greeting.duration_secs() > 0.5);
        let emoji_only = mumble("🙂", &voice);
        assert!(emoji_only.samples.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn extreme_voices_are_clamped_and_stay_clean() {
        let silly = Voice {
            pitch_hz: 0.0,
            formant_scale: 0.0,
            speed: 0.0,
            wobble: 5.0,
            seed: 1,
        };
        assert_eq!(
            silly.playable(),
            Voice {
                pitch_hz: 40.0,
                formant_scale: 0.5,
                speed: 0.1,
                wobble: 0.3,
                seed: 1,
            }
        );
        let huge = Voice {
            pitch_hz: 1e9,
            formant_scale: 9.0,
            speed: 1e9,
            wobble: -1.0,
            seed: 2,
        };
        assert_eq!(
            huge.playable(),
            Voice {
                pitch_hz: 1000.0,
                formant_scale: 2.0,
                speed: 10.0,
                wobble: 0.0,
                seed: 2,
            }
        );
        assert_eq!(Voice::trainee().playable(), Voice::trainee());
        for voice in [silly, huge] {
            let pcm = mumble("Well, this is awkward.", &voice);
            assert!(pcm.samples.iter().all(|s| s.is_finite()));
            assert!(pcm.peak() > 0.1);
            assert!(pcm.samples.len() >= MIN_LINE_LEN);
            assert!(pcm.samples.len() <= MAX_LINE_LEN);
        }
        assert_eq!(
            mumble("Well, this is awkward.", &silly).samples.len(),
            MAX_LINE_LEN
        );
    }

    #[test]
    fn non_latin_scripts_and_emoji_are_spoken() {
        let voice = Voice::sergeant();
        for text in [
            "Стой! Кто идёт?",
            "止まれ！誰だ？",
            "قف هناك",
            "👩\u{200D}🚀 🙂🙂",
        ] {
            let pcm = mumble(text, &voice);
            assert!(pcm.samples.iter().all(|s| s.is_finite()), "{text}");
            assert!(pcm.peak() > 0.2, "{text}");
            assert!(pcm.samples.len() > MIN_LINE_LEN, "{text}");
        }
        // The joiner and the skin tone attach to the emoji before them.
        assert_eq!(plan("👍\u{1F3FD}👍\u{1F3FD}👍\u{1F3FD}"), plan("👍👍👍"));
    }

    /// Sines in one yardstick loop.
    const YARDSTICK_LEN: usize = 2_000_000;
    /// Allowed synthesis time per clip, in yardsticks: 852 for the 213
    /// clips of the bank. The whole run measured about 16 yardsticks in a
    /// debug build, 14 in a release build and 226 to 486 under coverage
    /// instrumentation next to the rest of the suite.
    const SYNTH_RATIO_PER_CLIP: f32 = 4.0;

    /// Highest allowed synthesis time for `clips` clips, in yardsticks.
    /// It grows with the clip count, so new sounds or takes do not push a
    /// healthy run over the limit.
    fn synthesis_limit(clips: usize) -> f32 {
        SYNTH_RATIO_PER_CLIP * clips as f32
    }

    #[test]
    fn synthesis_limit_grows_with_the_clip_count() {
        assert_eq!(synthesis_limit(0), 0.0);
        assert_eq!(synthesis_limit(1), 4.0);
        assert_eq!(synthesis_limit(213), 852.0);
    }

    /// Attempts before a slow synthesis fails the test.
    const SYNTH_ATTEMPTS: usize = 4;

    /// Time of a plain loop over `n` sines: a yardstick that slows down
    /// with the machine, the build and the load just like synthesis does.
    fn yardstick(n: usize) -> std::time::Duration {
        let started = std::time::Instant::now();
        let mut acc = 0.0_f32;
        for i in 0..n {
            acc += std::hint::black_box(i as f32 * 0.001).sin();
        }
        std::hint::black_box(acc);
        started.elapsed()
    }

    #[test]
    fn the_startup_check_synthesizes_every_take_of_the_bank() {
        let bank: usize = Sfx::ALL.iter().map(|s| crate::audio::takes(*s)).sum();
        let recipes: Vec<(Sfx, u32)> = crate::audio::bank_recipes().collect();
        assert_eq!(recipes.len(), bank);
        let steps: Vec<u32> = recipes
            .iter()
            .filter(|(sfx, _)| *sfx == Sfx::Footstep(Floor::Wood))
            .map(|(_, seed)| *seed)
            .collect();
        assert_eq!(
            steps,
            (0..6).map(crate::audio::take_seed).collect::<Vec<_>>()
        );
    }

    #[test]
    fn startup_synthesis_is_fast() {
        // Every take of every effect, as the bank makes them at start-up,
        // plus twenty voice lines. In an optimised build this takes about
        // 0.9 s. A wall-clock limit fails when the suite
        // runs many tests in parallel or under coverage, so the time is
        // compared with a yardstick loop measured right before and after.
        // The limit catches a gross slowdown such as an accidentally
        // quadratic loop, not small drifts.
        // A load spike from other tests can still hit the synthesis but
        // not the yardstick, so the best of a few attempts counts: a real
        // slowdown fails every attempt, a passing spike only one.
        let limit = synthesis_limit(crate::audio::bank_recipes().count());
        let mut best = f32::INFINITY;
        let mut seen = Vec::new();
        for _ in 0..SYNTH_ATTEMPTS {
            let before = yardstick(YARDSTICK_LEN);
            let started = std::time::Instant::now();
            let mut total = 0;
            for (sfx, seed) in crate::audio::bank_recipes() {
                total += synth(sfx, seed).samples.len();
            }
            for i in 0..20 {
                let text =
                    format!("Line number {i}: mind the dogs, check the gate, and keep quiet!");
                total += mumble(&text, &Voice::mentor()).samples.len();
            }
            let elapsed = started.elapsed();
            let yard = (before + yardstick(YARDSTICK_LEN)) / 2;
            assert!(total > 20 * MIN_LINE_LEN);
            let ratio = elapsed.as_secs_f32() / yard.as_secs_f32();
            seen.push(format!("{elapsed:?} = {ratio:.0} yardsticks"));
            best = best.min(ratio);
            if best < limit {
                break;
            }
        }
        assert!(
            best < limit,
            "every attempt was slower than {limit:.0} yardsticks: {seen:?}"
        );
    }

    #[test]
    fn questions_rise_at_the_end() {
        for voice in [Voice::mentor(), Voice::trainee(), Voice::sergeant()] {
            for line in [
                "Did you really leave the gate open again",
                "Is that a rat in the cellar or the cook",
            ] {
                // The same syllables, so only the melody differs.
                let question = mumble(&format!("{line}?"), &voice).samples;
                let statement = mumble(&format!("{line}."), &voice).samples;
                let first = &question[..question.len() / 5];
                let last = &question[question.len() - question.len() / 5..];
                let flat = &statement[statement.len() - statement.len() / 5..];
                // Consonant noise dominates the raw crossing rate of a whole
                // stretch of speech, so the pitch is compared by
                // autocorrelation and the crossing rate only between lines.
                assert!(pitch(last) > pitch(first) * 1.05, "{line}");
                assert!(pitch(last) > pitch(flat) * 1.2, "{line}");
                assert!(zcr(last) > zcr(flat), "{line}");
                assert!(low_zcr(last) > low_zcr(flat), "{line}");
                assert!(brightness(last) > brightness(flat), "{line}");
            }
        }
    }

    #[test]
    fn exclamations_are_louder() {
        for voice in [Voice::mentor(), Voice::trainee(), Voice::sergeant()] {
            let shouted = mumble("Halt, thief!", &voice);
            let said = mumble("Halt, thief.", &voice);
            assert!(shouted.peak() > said.peak() * 1.15);
            assert!(rms(&shouted.samples) > rms(&said.samples) * 1.15);
        }
    }

    #[test]
    fn effect_fingerprints_stay_stable() {
        // Coarse features with a loose tolerance: they catch real changes to
        // a recipe but not last-bit differences between maths libraries.
        let expected = [
            (Sfx::Footstep(Floor::Earth), 0.07569, 0.04898),
            (Sfx::Footstep(Floor::Cobble), 0.03933, 0.26469),
            (Sfx::Footstep(Floor::Wood), 0.06947, 0.02128),
            (Sfx::Footstep(Floor::Straw), 0.08407, 0.14480),
            (Sfx::Footstep(Floor::Stone), 0.04119, 0.18972),
            (Sfx::Footstep(Floor::Grass), 0.07079, 0.16203),
            (Sfx::Footstep(Floor::Carpet), 0.07602, 0.05089),
            (Sfx::Footstep(Floor::Gravel), 0.07757, 0.28602),
            (Sfx::Landing(Floor::Earth), 0.14579, 0.02126),
            (Sfx::Landing(Floor::Cobble), 0.04158, 0.12368),
            (Sfx::Landing(Floor::Wood), 0.07390, 0.01417),
            (Sfx::Landing(Floor::Straw), 0.10044, 0.08362),
            (Sfx::Landing(Floor::Stone), 0.05726, 0.13747),
            (Sfx::Landing(Floor::Grass), 0.12833, 0.07730),
            (Sfx::Landing(Floor::Carpet), 0.12996, 0.01764),
            (Sfx::Landing(Floor::Gravel), 0.06840, 0.16610),
            (Sfx::BowCreak, 0.03885, 0.04880),
            (Sfx::BowRelease, 0.08065, 0.13424),
            (Sfx::BowDrawLow, 0.06928, 0.10522),
            (Sfx::BowDrawMid, 0.07274, 0.13938),
            (Sfx::BowDrawHigh, 0.05163, 0.19017),
            (Sfx::BowDryFire, 0.04064, 0.09040),
            (Sfx::ArrowImpactWood, 0.07956, 0.01250),
            (Sfx::ArrowImpactStone, 0.03690, 0.30915),
            (Sfx::ArrowImpactStraw, 0.07773, 0.17264),
            (Sfx::ArrowSnap, 0.04181, 0.11668),
            (Sfx::WaterSplash, 0.08932, 0.13802),
            (Sfx::Hiss, 0.07907, 0.34753),
            (Sfx::DoorCreak, 0.08593, 0.13562),
            (Sfx::DoorThud, 0.09069, 0.00775),
            (Sfx::BlackjackThud, 0.09443, 0.01016),
            (Sfx::SwordSwing, 0.05260, 0.14149),
            (Sfx::SwordHitStraw, 0.10298, 0.21094),
            (Sfx::BladeHit, 0.07970, 0.11217),
            (Sfx::AlertHorn, 0.30124, 0.02944),
            (Sfx::Shout, 0.25659, 0.06458),
            (Sfx::CoinJingle, 0.08721, 0.20696),
            (Sfx::Pickup, 0.07374, 0.19280),
            (Sfx::Eat, 0.06224, 0.10662),
            (Sfx::BodyDrop, 0.09970, 0.03900),
            (Sfx::MenuKnock, 0.09650, 0.01663),
            (Sfx::MenuPage, 0.07459, 0.34127),
            (Sfx::MenuCoin, 0.08867, 0.29900),
            (Sfx::MenuBack, 0.08723, 0.01209),
            (Sfx::Drop(Floor::Earth), 0.06188, 0.03801),
            (Sfx::Drop(Floor::Cobble), 0.05920, 0.23453),
            (Sfx::Drop(Floor::Wood), 0.07064, 0.03239),
            (Sfx::Drop(Floor::Straw), 0.05581, 0.05399),
            (Sfx::Drop(Floor::Stone), 0.06251, 0.18378),
            (Sfx::Drop(Floor::Grass), 0.05099, 0.03563),
            (Sfx::Drop(Floor::Carpet), 0.05961, 0.03995),
            (Sfx::Drop(Floor::Gravel), 0.06741, 0.19501),
            (Sfx::BoardCreak, 0.04183, 0.04848),
            (Sfx::MeatSlap, 0.05006, 0.06259),
            (Sfx::ChestLid, 0.08963, 0.05222),
            (Sfx::ChestCreakFast, 0.08922, 0.10370),
            (Sfx::ChestCreakSlow, 0.01712, 0.01887),
            (Sfx::LockRattle, 0.04890, 0.11774),
            (Sfx::CatHiss, 0.06900, 0.48356),
            (Sfx::CatScream, 0.26522, 0.08632),
            (Sfx::CatMeow, 0.24621, 0.05333),
            (Sfx::CatPurr, 0.06533, 0.13294),
            (Sfx::DogBark, 0.16000, 0.03519),
            (Sfx::DogGrowl, 0.12479, 0.02109),
            (Sfx::DogChew, 0.07047, 0.09270),
            (Sfx::DogWhine, 0.12183, 0.09751),
            (Sfx::Rustle, 0.08208, 0.27193),
            (Sfx::PegTock, 0.05315, 0.07586),
            (Sfx::GuardGrunt, 0.17534, 0.06994),
            (Sfx::GuardWhoosh, 0.06531, 0.10703),
            (Sfx::PlayerThud, 0.08949, 0.01529),
            (Sfx::SteelClang, 0.08584, 0.14467),
        ];
        assert_eq!(expected.len(), Sfx::ALL.len());
        for (sfx, want_rms, want_zcr) in expected {
            let pcm = synth(sfx, 21);
            let got_rms = rms(&pcm.samples);
            let got_zcr = zcr(&pcm.samples);
            assert!(
                (got_rms - want_rms).abs() < 2e-4,
                "{sfx:?} rms {got_rms:.5}"
            );
            assert!(
                (got_zcr - want_zcr).abs() < 1e-3,
                "{sfx:?} zcr {got_zcr:.5}"
            );
        }
    }

    #[test]
    fn line_lengths_stay_stable() {
        // Exact lengths: timing uses only basic arithmetic, which rounds the
        // same way on every platform. Coarse features get a loose tolerance.
        let lines = [
            ("Halt there.", Voice::sergeant(), 13_686, 0.11842, 0.07394),
            (
                "Keep to the shadows and mind the dogs, lad.",
                Voice::mentor(),
                87_517,
                0.10496,
                0.05464,
            ),
            (
                "Is it... is it a ghost?",
                Voice::trainee(),
                28_260,
                0.09294,
                0.09561,
            ),
            ("Grüß Gott 🙂", Voice::trainee(), 15_888, 0.09173, 0.09202),
        ];
        for (text, voice, len, want_rms, want_zcr) in lines {
            let pcm = mumble(text, &voice);
            assert_eq!(pcm.samples.len(), len, "{text}");
            let got_rms = rms(&pcm.samples);
            let got_zcr = zcr(&pcm.samples);
            assert!((got_rms - want_rms).abs() < 2e-4, "{text} rms {got_rms:.5}");
            assert!((got_zcr - want_zcr).abs() < 1e-3, "{text} zcr {got_zcr:.5}");
        }
    }
}
