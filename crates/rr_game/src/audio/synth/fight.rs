// SPDX-License-Identifier: GPL-3.0-or-later
//! The sounds of a guard's blow (WISH-068): his grunt as he winds up, the
//! rush of his blade, the thud when it lands on the thief, and the clang of
//! steel on steel when it is parried or blocked. Each is layered from a few
//! physical parts, and each take varies its pitch and its timing a little.

use super::steps::dc_block;
use super::{
    Band, OnePole, Resonator, Rng, SR, add, band_noise_gain, burst, decay, glottal_flow, lerp,
    low_noise_gain, mode, peak_of, render, rumble, secs, smoothstep, thump,
};

/// Length of the grunt in seconds: over well inside the 0.6 s wind-up.
pub(super) const GRUNT_LEN: f32 = 0.38;
/// Length of the whoosh in seconds.
pub(super) const WHOOSH_LEN: f32 = 0.4;
/// Length of the thud in seconds.
pub(super) const THUD_LEN: f32 = 0.35;
/// Length of the clang in seconds.
pub(super) const CLANG_LEN: f32 = 0.6;

/// Formants of the grunt's open "uh" and of the closing "nh", in hertz.
const GRUNT_FORMANTS: [[f32; 3]; 2] = [[620.0, 1180.0, 2400.0], [380.0, 1000.0, 2300.0]];
/// Bandwidths of the grunt's formants: wide, a pressed throat.
const GRUNT_BANDWIDTH: [f32; 3] = [110.0, 150.0, 220.0];

/// A guard's grunt of effort as he hauls his weapon back: a pressed glottal
/// onset with a little creak, a short low "uh" that falls as the breath is
/// pushed out and closes to a nasal "nh", the throat's breath noise and a
/// short exhale at its end.
pub(super) fn grunt(rng: &mut Rng) -> Vec<f32> {
    let base = 112.0 * rng.range(0.88, 1.12);
    let close_at = rng.range(0.16, 0.22);
    // Cycle wobble has its own stream, so it never reshuffles the breath.
    let mut cycles = Rng::new(rng.next_u32());
    let mut formants = [Resonator::default(); 3];
    let mut nasal = OnePole::new(300.0);
    let mut phase = 0.0_f32;
    let mut last_flow = 0.0_f32;
    let mut wobble = 1.0_f32;
    let mut weak = false;
    let mut out = render(GRUNT_LEN, |t| {
        // Up a little as the effort starts, then down as the air goes out.
        let contour = 1.0 + 0.1 * smoothstep(t / 0.03) - 0.3 * smoothstep((t - 0.03) / 0.3);
        let hz = base * contour * wobble;
        phase += hz / SR;
        if phase >= 1.0 {
            phase -= 1.0;
            wobble = 1.0 + 0.03 * cycles.bipolar();
            weak = !weak;
        }
        // A creaky start: every second cycle weaker for the first 60 ms.
        let creak = 0.45 * (1.0 - smoothstep(t / 0.06));
        let flow = glottal_flow(phase) * if weak { 1.0 - creak } else { 1.0 };
        let source = (flow - last_flow) * SR / hz;
        last_flow = flow;
        let breath = 0.35 * rng.bipolar();
        let shut = smoothstep((t - close_at) / 0.08);
        let mut voice = source + breath;
        for (k, formant) in formants.iter_mut().enumerate() {
            formant.tune(
                lerp(GRUNT_FORMANTS[0][k], GRUNT_FORMANTS[1][k], shut),
                GRUNT_BANDWIDTH[k],
            );
            voice = formant.run(voice);
        }
        // Through the nose once the mouth shuts: duller, softer.
        let murmur = nasal.low(voice);
        let sound = lerp(voice, murmur * 1.6, 0.6 * shut);
        let level = smoothstep(t / 0.012) * (1.0 - 0.55 * smoothstep((t - 0.06) / 0.24));
        sound * level * smoothstep((GRUNT_LEN - t) / 0.06)
    });
    let exhale = breath_out(rng, 0.12);
    let level = 0.25 * peak_of(&out);
    add(&mut out, GRUNT_LEN - 0.14, &exhale, level);
    dc_block(&mut out);
    out
}

/// A short breath out through the mouth: soft noise round 1.2 kHz that
/// swells and fades.
fn breath_out(rng: &mut Rng, len: f32) -> Vec<f32> {
    let mut band = Band::new(1200.0, 0.6);
    let gain = band_noise_gain(1200.0, 0.6);
    render(len, |t| {
        let swell = smoothstep(t / (0.3 * len)) * smoothstep((len - t) / (0.6 * len));
        band.run(rng.bipolar()) * gain * swell
    })
}

/// The rush of a guard's blade: air pushed aside by a heavy blade. It swells
/// fast to its loudest as the blade arrives at the end of the strike, with
/// the band rising, then falls in pitch and fades as the blade goes past.
/// A thin whistle of the edge rides on top and a low push of air beneath.
pub(super) fn whoosh(rng: &mut Rng) -> Vec<f32> {
    let centre = rng.range(0.118, 0.128);
    let top = rng.range(1050.0, 1300.0);
    let shape = |t: f32| {
        if t < centre {
            decay(centre - t, 0.028)
        } else {
            decay(t - centre, 0.055)
        }
    };
    let mut air = Band::new(250.0, 1.1);
    let mut edge = Band::new(2500.0, 5.0);
    let mut push = OnePole::new(220.0);
    let push_gain = low_noise_gain(220.0);
    let mut out = render(WHOOSH_LEN, |t| {
        let swell = shape(t);
        // Up to the top as the blade nears, well down once it has passed.
        let hz = if t < centre {
            lerp(260.0, top, swell)
        } else {
            lerp(220.0, top, swell * swell)
        };
        air.tune(hz, 1.1);
        edge.tune(2.3 * hz, 5.0);
        let rush = air.run(rng.bipolar()) * band_noise_gain(hz, 1.1);
        let whistle = edge.run(rng.bipolar()) * band_noise_gain(2.3 * hz, 5.0) * 0.2;
        let low = push.low(rng.bipolar()) * push_gain * 0.35;
        (rush + whistle + low) * swell
    });
    dc_block(&mut out);
    out
}

/// A guard's blow landing on the thief: a deep thump of the body, the
/// chest ringing low for a moment, the padded give of a jerkin, a dull
/// knock of its leather and the slap of cloth.
pub(super) fn thud(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(THUD_LEN)];
    let pitch = rng.range(0.9, 1.1);
    let body = thump(THUD_LEN, 82.0 * pitch, 0.055);
    add(&mut out, 0.0, &body, 0.45);
    for (hz, tau, gain) in [
        (150.0, 0.04, 0.35),
        (235.0, 0.025, 0.25),
        (340.0, 0.015, 0.15),
    ] {
        add(&mut out, 0.0, &mode(0.2, hz * pitch, tau), gain);
    }
    let pad = rumble(rng, THUD_LEN, 420.0, 0.035);
    add(&mut out, 0.001, &pad, 0.8);
    let leather = rumble(rng, 0.12, 950.0, 0.012);
    add(&mut out, 0.0, &leather, 0.35);
    let slap_at = rng.range(0.0, 0.004);
    let slap = burst(rng, 0.04, 2100.0 * pitch, 0.8, 0.005);
    add(&mut out, slap_at, &slap, 0.6);
    dc_block(&mut out);
    out
}

/// Bending modes of a free bar, as ratios of its lowest: a blade rings in
/// these, not in a harmonic row.
const BAR_MODES: [f32; 4] = [1.0, 2.756, 5.404, 8.933];
/// Level of each mode of a blade.
const BAR_GAIN: [f32; 4] = [0.8, 0.8, 0.45, 0.25];
/// How long each mode rings, in seconds: the high ones die first.
const BAR_TAU: [f32; 4] = [0.2, 0.13, 0.07, 0.04];

/// Steel on steel: the hard crack of the meeting edges and a short scrape
/// as they slide, a dull knock of the hilts, then both blades ringing in
/// their own inharmonic modes. The guard's blade sits a little higher than
/// the other, and one mode of each is split in two, so the ring beats.
pub(super) fn clang(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(CLANG_LEN)];
    let low = rng.range(820.0, 940.0);
    let blades = [(low, 1.0), (low * rng.range(1.14, 1.24), 0.8)];
    for (hz, level) in blades {
        // The highest mode stays under 10.5 kHz, below half the sample rate.
        for ((ratio, gain), tau) in BAR_MODES.iter().zip(BAR_GAIN).zip(BAR_TAU) {
            add(
                &mut out,
                0.0,
                &mode(CLANG_LEN, hz * ratio, tau),
                gain * level * 0.5,
            );
        }
        // The split mode: a second, slightly detuned partner of the second.
        let split = hz * BAR_MODES[1] * rng.range(1.004, 1.009);
        add(
            &mut out,
            0.0,
            &mode(CLANG_LEN, split, BAR_TAU[1]),
            0.25 * level,
        );
    }
    let crack = burst(rng, 0.03, 4600.0, 0.7, 0.003);
    add(&mut out, 0.0, &crack, 0.8);
    let slide = rng.range(0.03, 0.05);
    let scrape = scrape(rng, slide);
    add(&mut out, 0.002, &scrape, 0.35);
    let knock = thump(0.08, 260.0, 0.012);
    add(&mut out, 0.0, &knock, 0.3);
    dc_block(&mut out);
    out
}

/// Edges sliding on each other: bright noise whose band falls from 6 kHz
/// to 2.5 kHz over `len` seconds.
fn scrape(rng: &mut Rng, len: f32) -> Vec<f32> {
    let mut band = Band::new(6000.0, 2.0);
    render(len, |t| {
        let hz = lerp(6000.0, 2500.0, t / len);
        band.tune(hz, 2.0);
        band.run(rng.bipolar()) * band_noise_gain(hz, 2.0) * (1.0 - t / len)
    })
}
