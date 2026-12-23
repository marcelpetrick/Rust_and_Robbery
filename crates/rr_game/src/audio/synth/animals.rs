// SPDX-License-Identifier: GPL-3.0-or-later
//! Animal sounds: a cat that hisses, screams, meows and purrs, and a dog
//! that barks, growls, chews and whines.
//!
//! The voiced calls share one source: a glottal pulse train with a little
//! random wobble, shaped by three formant resonators ([`call`]). Each call
//! only changes the pitch contour, the formants and how rough the source is.
//! The hiss, the purr and the chewing are made from filtered noise.

use super::{
    Band, OnePole, Resonator, Rng, SR, TAU, add, band_noise_gain, bell, bubble, burst, decay,
    glottal_flow, lerp, low_noise_gain, render, rumble, secs, smoothstep, whoosh,
};

/// Settings of a voiced call, see [`call`].
#[derive(Debug, Clone, Copy)]
struct Call {
    /// Length in seconds.
    len: f32,
    /// The three formants at the start and at the end, in hertz.
    formants: [[f32; 3]; 2],
    /// Bandwidth of each formant in hertz.
    bandwidth: [f32; 3],
    /// How far the length of each voice cycle wanders, as a fraction.
    jitter: f32,
    /// How much weaker every second cycle is: 0 is smooth, more is harsh.
    flutter: f32,
    /// Level of the breath noise next to the voiced source.
    breath: f32,
    /// How much the source is brightened: 0 keeps it, more adds high
    /// harmonics and a harder edge.
    edge: f32,
}

/// Smooth rise over `attack` seconds and fall over the last `release`
/// seconds of a sound of `len` seconds.
pub(super) fn swell(t: f32, len: f32, attack: f32, release: f32) -> f32 {
    smoothstep(t / attack) * smoothstep((len - t) / release)
}

/// A voiced animal call. `f0` gives the pitch in hertz and `level` the
/// loudness at each moment in seconds.
fn call(
    rng: &mut Rng,
    spec: &Call,
    f0: impl Fn(f32) -> f32,
    level: impl Fn(f32) -> f32,
) -> Vec<f32> {
    // Cycle wobble has its own stream, so it never reshuffles the breath.
    let mut cycles = Rng::new(rng.next_u32());
    let mut formants = [Resonator::default(); 3];
    let mut phase = 0.0_f32;
    let mut last_flow = 0.0_f32;
    let mut last_source = 0.0_f32;
    let mut wobble = 1.0_f32;
    let mut weak = false;
    render(spec.len, |t| {
        let hz = f0(t) * wobble;
        phase += hz / SR;
        if phase >= 1.0 {
            phase -= 1.0;
            wobble = 1.0 + spec.jitter * cycles.bipolar();
            weak = !weak;
        }
        let strength = if weak { 1.0 - spec.flutter } else { 1.0 };
        let flow = glottal_flow(phase) * strength;
        // The derivative of the airflow is what radiates from the mouth.
        let source = (flow - last_flow) * SR / hz;
        last_flow = flow;
        let bright = source + spec.edge * (source - last_source);
        last_source = source;
        let mut sound = bright + spec.breath * rng.bipolar();
        for (k, formant) in formants.iter_mut().enumerate() {
            let along = t / spec.len;
            formant.tune(
                lerp(spec.formants[0][k], spec.formants[1][k], along),
                spec.bandwidth[k],
            );
            sound = formant.run(sound);
        }
        sound * level(t)
    })
}

/// Length of the cat's hiss in seconds.
const HISS_LEN: f32 = 0.8;

/// An angry hiss: a spit, then a long breathy "sss" that stays loud and
/// ripples, with a rasp underneath.
pub(super) fn cat_hiss(rng: &mut Rng) -> Vec<f32> {
    let top = rng.range(5200.0, 6200.0);
    let mut air = Band::new(4500.0, 0.7);
    let air_gain = band_noise_gain(4500.0, 0.7);
    let mut rasp = Band::new(1400.0, 0.6);
    let rasp_gain = band_noise_gain(1400.0, 0.6);
    let mut ripple = OnePole::new(18.0);
    let ripple_gain = low_noise_gain(18.0);
    let mut out = render(HISS_LEN, |t| {
        let noise = rng.bipolar();
        air.tune(lerp(3200.0, top, smoothstep(t / 0.25)), 0.7);
        let breath = air.run(noise) * air_gain + rasp.run(noise) * rasp_gain * 0.4 * decay(t, 0.2);
        let lumps = 1.0 + 0.25 * ripple.low(rng.bipolar()) * ripple_gain;
        breath * lumps.max(0.2) * swell(t, HISS_LEN, 0.004, 0.3)
    });
    let spit = burst(rng, 0.05, 2500.0, 0.8, 0.01);
    add(&mut out, 0.0, &spit, 2.5);
    out
}

/// Length of the cat's scream in seconds.
const SCREAM_LEN: f32 = 1.2;

/// A yowl, "mrrraaoooow": the pitch swoops up and comes back down while the
/// mouth opens and closes. Harsh, cracking and loud.
pub(super) fn cat_scream(rng: &mut Rng) -> Vec<f32> {
    let base = 620.0 * rng.range(0.94, 1.06);
    let spec = Call {
        len: SCREAM_LEN,
        formants: [[800.0, 2000.0, 3300.0], [550.0, 1500.0, 3000.0]],
        bandwidth: [160.0, 220.0, 300.0],
        jitter: 0.03,
        flutter: 0.2,
        breath: 0.4,
        edge: 4.0,
    };
    call(
        rng,
        &spec,
        |t| {
            let swoop = 0.55 + 0.9 * bell(t, 0.5, 0.35);
            base * swoop * (1.0 + 0.03 * (TAU * 6.5 * t).sin())
        },
        |t| swell(t, SCREAM_LEN, 0.05, 0.25),
    )
}

/// Length of the cat's meow in seconds.
const MEOW_LEN: f32 = 0.5;

/// A short questioning "mrrp?": a nasal start that opens up while the pitch
/// climbs.
pub(super) fn cat_meow(rng: &mut Rng) -> Vec<f32> {
    let base = 520.0 * rng.range(0.92, 1.08);
    let spec = Call {
        len: MEOW_LEN,
        formants: [[450.0, 1400.0, 2900.0], [850.0, 1900.0, 3100.0]],
        bandwidth: [90.0, 140.0, 200.0],
        jitter: 0.01,
        flutter: 0.05,
        breath: 0.15,
        edge: 0.8,
    };
    call(
        rng,
        &spec,
        |t| base * lerp(0.8, 1.3, smoothstep(t / 0.35)),
        |t| swell(t, MEOW_LEN, 0.04, 0.1),
    )
}

/// Length of the purr in seconds.
const PURR_LEN: f32 = 1.4;
/// Pulses per second of a purr.
const PURR_HZ: f32 = 25.0;

/// A purr: soft, breathy low noise that swells in pulses about 25 times a
/// second.
pub(super) fn cat_purr(rng: &mut Rng) -> Vec<f32> {
    let rate = PURR_HZ * rng.range(0.92, 1.08);
    let mut body = Band::new(280.0, 0.8);
    let body_gain = band_noise_gain(280.0, 0.8);
    let mut air = Band::new(900.0, 0.8);
    let air_gain = band_noise_gain(900.0, 0.8);
    let mut drift = OnePole::new(2.0);
    let drift_gain = low_noise_gain(2.0);
    let mut phase = 0.0_f32;
    render(PURR_LEN, |t| {
        phase += rate * (1.0 + 0.04 * drift.low(rng.bipolar()) * drift_gain) / SR;
        phase = phase.fract();
        let pulse = (0.5 - 0.5 * (TAU * phase).cos()).powi(2);
        let noise = rng.bipolar();
        let breath = body.run(noise) * body_gain + air.run(noise) * air_gain * 0.3;
        breath * (0.15 + 0.85 * pulse) * swell(t, PURR_LEN, 0.2, 0.3)
    })
}

/// Length of the dog's bark in seconds.
const BARK_LEN: f32 = 0.5;
/// Length of one woof in seconds.
const WOOF_LEN: f32 = 0.2;
/// Moments of the two woofs in seconds.
const WOOF_AT: [f32; 2] = [0.0, 0.26];

/// A big dog's "woof woof": two sharp voiced bursts that start on a high
/// note and drop, the second a little weaker and higher.
pub(super) fn dog_bark(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(BARK_LEN)];
    let base = 230.0 * rng.range(0.92, 1.08);
    for (k, at) in WOOF_AT.into_iter().enumerate() {
        let lift = 1.0 + 0.1 * k as f32;
        let spec = Call {
            len: WOOF_LEN,
            formants: [[650.0, 1150.0, 2400.0], [480.0, 950.0, 2300.0]],
            bandwidth: [100.0, 150.0, 200.0],
            jitter: 0.02,
            flutter: 0.1,
            breath: 0.5,
            edge: 0.8,
        };
        let woof = call(
            rng,
            &spec,
            |t| base * lift * lerp(1.25, 0.8, smoothstep(t / 0.15)),
            |t| (t / 0.003).min(1.0) * decay(t, 0.07),
        );
        add(&mut out, at, &woof, 1.0 - 0.25 * k as f32);
        let snap = burst(rng, 0.03, 1600.0, 0.8, 0.008);
        add(&mut out, at, &snap, 0.5);
    }
    out
}

/// Length of the dog's growl in seconds.
const GROWL_LEN: f32 = 1.2;

/// A growl: a very low, ragged voice with wide formants, a slow rumble in
/// its loudness and plenty of breath.
pub(super) fn dog_growl(rng: &mut Rng) -> Vec<f32> {
    let base = 62.0 * rng.range(0.92, 1.08);
    let rumble_hz = rng.range(9.0, 13.0);
    let spec = Call {
        len: GROWL_LEN,
        formants: [[450.0, 850.0, 2100.0], [380.0, 750.0, 2000.0]],
        bandwidth: [90.0, 140.0, 200.0],
        jitter: 0.18,
        flutter: 0.3,
        breath: 0.8,
        edge: 0.0,
    };
    call(
        rng,
        &spec,
        |t| base * (1.0 + 0.08 * (TAU * 3.1 * t).sin()),
        |t| swell(t, GROWL_LEN, 0.15, 0.3) * (0.75 + 0.25 * (TAU * rumble_hz * t).sin()),
    )
}

/// Length of the chewing in seconds.
const CHEW_LEN: f32 = 1.0;
/// Number of wet bites before the crunch.
const BITES: usize = 4;
/// Time between two bites in seconds.
const BITE_GAP: f32 = 0.2;
/// Moment of the crunch in seconds.
const CRUNCH_AT: f32 = 0.84;
/// Cracks in the crunch.
const CRACKS: usize = 6;

/// Wet chewing: a few soft squelchy bites, each a swept noise, a bubble and a
/// dull jaw thump, then one dry crunch.
pub(super) fn dog_chew(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(CHEW_LEN)];
    for bite in 0..BITES {
        let at = 0.02 + BITE_GAP * bite as f32 + rng.range(0.0, 0.03);
        let (low, high) = (rng.range(350.0, 500.0), rng.range(1100.0, 1600.0));
        let squelch = whoosh(rng, 0.16, 0.06, 0.035, low, high);
        add(&mut out, at, &squelch, rng.range(0.7, 1.0));
        let slop = bubble(0.06, rng.range(260.0, 420.0), 0.02);
        add(&mut out, at + 0.03, &slop, 0.4);
        let jaw = rumble(rng, 0.09, 180.0, 0.025);
        add(&mut out, at, &jaw, 0.4);
    }
    let jaw = rumble(rng, 0.1, 220.0, 0.03);
    add(&mut out, CRUNCH_AT, &jaw, 0.9);
    for _ in 0..CRACKS {
        let at = CRUNCH_AT + rng.range(0.0, 0.06);
        let hz = rng.range(1200.0, 3000.0);
        let crack = burst(rng, 0.03, hz, 1.0, 0.006);
        add(&mut out, at, &crack, rng.range(0.8, 1.6));
    }
    out
}

/// Length of the whine in seconds.
const WHINE_LEN: f32 = 0.8;

/// A whine: a high, thin, nasal note that shivers and slides down.
pub(super) fn dog_whine(rng: &mut Rng) -> Vec<f32> {
    let base = 1000.0 * rng.range(0.92, 1.08);
    let spec = Call {
        len: WHINE_LEN,
        formants: [[500.0, 1500.0, 2600.0], [450.0, 1300.0, 2500.0]],
        bandwidth: [60.0, 90.0, 130.0],
        jitter: 0.01,
        flutter: 0.0,
        breath: 0.1,
        edge: 0.6,
    };
    call(
        rng,
        &spec,
        |t| {
            let slide = 1.0 + 0.2 * smoothstep(t / 0.12) - 0.5 * smoothstep((t - 0.1) / 0.6);
            base * slide * (1.0 + 0.04 * (TAU * 9.0 * t).sin())
        },
        |t| swell(t, WHINE_LEN, 0.05, 0.15),
    )
}
