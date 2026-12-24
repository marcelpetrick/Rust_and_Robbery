// SPDX-License-Identifier: GPL-3.0-or-later
//! The bow: creaks of the limbs and the stretch of the string while it is
//! drawn, the twang and whoosh of a shot, and the slap of a dry fire.
//!
//! A draw is too short and too varied for one long recording: the player
//! may stop at any point. So the draw is three short creaks, played as the
//! draw power passes a mark (see `crate::equipment::DRAW_GRAINS`). Each
//! creak is higher and tighter than the one before: the wood and the string
//! complain more the further they are pulled.

use super::steps::dc_block;
use super::{
    Band, CreakSpec, Rng, SR, TAU, add, band_noise_gain, burst, creak, decay, lerp, pluck, render,
    rumble, smoothstep, thump, unit_peak, whoosh,
};

/// Length of one creak of the draw in seconds.
pub(super) const GRAIN_LEN: f32 = 0.3;
/// Length of a shot in seconds.
pub(super) const RELEASE_LEN: f32 = 0.5;
/// Length of a dry fire in seconds.
pub(super) const DRY_LEN: f32 = 0.3;

/// One creak of the draw.
#[derive(Debug, Clone, Copy)]
struct Stage {
    /// Stick-slip rate at the start and at the end, in pulses per second.
    rate: [f32; 2],
    /// Resonances of the limb wood, in hertz.
    res: [f32; 3],
    /// Centre of the string-stretch noise at the start and the end, in hertz.
    stretch: [f32; 2],
    /// Level of the thin whine of the string (0: none).
    whine: f32,
    /// Pitch of the whine at the start and the end, in hertz.
    whine_hz: [f32; 2],
}

/// The low, middle and high creak.
const STAGES: [Stage; 3] = [
    Stage {
        rate: [10.0, 22.0],
        res: [380.0, 720.0, 1400.0],
        stretch: [500.0, 900.0],
        whine: 0.0,
        whine_hz: [0.0, 0.0],
    },
    Stage {
        rate: [18.0, 36.0],
        res: [520.0, 980.0, 1900.0],
        stretch: [800.0, 1400.0],
        whine: 0.06,
        whine_hz: [700.0, 820.0],
    },
    Stage {
        rate: [30.0, 60.0],
        res: [700.0, 1300.0, 2600.0],
        stretch: [1200.0, 2200.0],
        whine: 0.12,
        whine_hz: [900.0, 1150.0],
    },
];

/// One creak of the draw: `stage` 0 (just begun) to 2 (nearly full). The
/// limbs creak in stick-slip pulses that quicken, the string stretches
/// with a rising band of noise, and near full draw it whines thinly.
pub(super) fn draw_grain(rng: &mut Rng, stage: usize) -> Vec<f32> {
    let s = STAGES[stage.min(STAGES.len() - 1)];
    let wobble = rng.range(0.94, 1.06);
    let mut out = creak(
        rng,
        &CreakSpec {
            len: GRAIN_LEN,
            rate: s.rate.map(|r| r * wobble),
            wander: 0.25,
            res: s.res.map(|hz| hz * wobble),
            q: 7.0,
        },
    );
    let mut band = Band::new(s.stretch[0], 3.0);
    let gain = band_noise_gain(s.stretch[0], 3.0);
    let stretch = render(GRAIN_LEN, |t| {
        let u = t / GRAIN_LEN;
        band.tune(lerp(s.stretch[0], s.stretch[1], u) * wobble, 3.0);
        band.run(rng.bipolar()) * gain * smoothstep(u / 0.3) * smoothstep((1.0 - u) / 0.25)
    });
    add(&mut out, 0.0, &stretch, 0.3);
    let mut phase = 0.0_f32;
    let whine = render(GRAIN_LEN, |t| {
        let u = t / GRAIN_LEN;
        phase = (phase + lerp(s.whine_hz[0], s.whine_hz[1], u) * wobble / SR).fract();
        (TAU * phase).sin() * smoothstep(u / 0.4) * smoothstep((1.0 - u) / 0.3)
    });
    add(&mut out, 0.0, &whine, s.whine);
    dc_block(&mut out);
    unit_peak(out)
}

/// A shot: a low, damped twang of the string, the slap on the bracer, a
/// sharp crack at the start and the whoosh of the arrow leaving.
pub(super) fn release(rng: &mut Rng) -> Vec<f32> {
    let hz = 98.0 * rng.range(0.94, 1.06);
    let mut out = unit_peak(pluck(rng, RELEASE_LEN, hz, 0.993));
    for (i, s) in out.iter_mut().enumerate() {
        *s *= decay(i as f32 / SR, 0.12);
    }
    // The string's buzzy upper ring dies faster than the fundamental.
    let mut buzz = unit_peak(pluck(rng, RELEASE_LEN, hz * 2.02, 0.985));
    for (i, s) in buzz.iter_mut().enumerate() {
        *s *= decay(i as f32 / SR, 0.05);
    }
    add(&mut out, 0.0, &buzz, 0.35);
    add(&mut out, 0.0, &rumble(rng, RELEASE_LEN, 260.0, 0.02), 0.5);
    add(
        &mut out,
        0.0,
        &burst(rng, RELEASE_LEN, 1600.0, 0.8, 0.02),
        0.25,
    );
    let centre = rng.range(0.08, 0.11);
    let air = whoosh(rng, RELEASE_LEN, centre, 0.05, 700.0, 2600.0);
    add(&mut out, 0.0, &air, 0.45);
    dc_block(&mut out);
    unit_peak(out)
}

/// A dry fire: the string let go with too little draw. A short, dull slap
/// and a dead buzz; nothing flies, so there is no whoosh.
pub(super) fn dry_fire(rng: &mut Rng) -> Vec<f32> {
    let hz = 110.0 * rng.range(0.94, 1.06);
    let mut out = unit_peak(pluck(rng, DRY_LEN, hz, 0.96));
    for (i, s) in out.iter_mut().enumerate() {
        *s *= decay(i as f32 / SR, 0.04);
    }
    add(
        &mut out,
        0.0,
        &thump(DRY_LEN, 140.0 * rng.range(0.9, 1.1), 0.03),
        0.7,
    );
    add(&mut out, 0.0, &burst(rng, DRY_LEN, 700.0, 1.2, 0.015), 0.3);
    dc_block(&mut out);
    unit_peak(out)
}
