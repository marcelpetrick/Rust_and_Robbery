// SPDX-License-Identifier: GPL-3.0-or-later
//! Footsteps, landings and dropped things: one physical model per floor.
//!
//! Every floor uses the same chain. A foot (or a dropped thing) hits the
//! floor; the hit is a low thud of the body, a muffled noise of the sole, a
//! bright click where hard meets hard, and the ringing modes of the floor
//! itself. Loose floors add many tiny grains (gravel crunch, straw crackle,
//! grass swish). Hard indoor floors get a few early room reflections. A
//! high-pass at the end removes any DC offset the low thud leaves behind.
//!
//! Stone gets a crisp heel-then-toe pair ("clack-clack"); floorboards get a
//! hollow knock and their own separate creak ([`board_creak`]), which the game
//! plays only on some steps.

use super::{
    CreakSpec, Floor, OnePole, Rng, add, burst, creak, mode, ping, rumble, rustle, secs, thump,
};

/// Corner frequency of the DC-blocking high-pass, in hertz.
const DC_CUT_HZ: f32 = 25.0;

/// How one floor answers a foot. Gains of 0 switch a layer off.
#[derive(Debug, Clone, Copy)]
struct FloorModel {
    /// Length of a normal step in seconds.
    len: f32,
    /// Low thud of the body: pitch, decay and level.
    thud: [f32; 3],
    /// Muffled noise of the sole: low-pass corner, decay and level.
    sole: [f32; 3],
    /// Bright contact click: band centre, quality, decay and level.
    click: [f32; 4],
    /// Ringing modes of the floor: pitch, decay and level of each.
    modes: [[f32; 3]; 3],
    /// Delay of the toe after the heel, lowest and highest, in seconds.
    toe_at: [f32; 2],
    /// Level of the toe relative to the heel, lowest and highest.
    toe_gain: [f32; 2],
    /// Tiny grains per contact (gravel, straw, grass blades).
    grains: usize,
    /// Lowest and highest grain band centre in hertz.
    grain_band: [f32; 2],
    /// Time over which the grains of one contact fall, in seconds.
    grain_spread: f32,
    /// Level of the loudest grain.
    grain_gain: f32,
    /// Rustle of loose material: band centre and level.
    rustle: [f32; 2],
    /// Early room reflections: delay in seconds and level.
    echoes: [[f32; 2]; 3],
    /// Low-pass corner of the reflections in hertz.
    echo_hz: f32,
    /// Level of the first bounce of a dropped thing.
    bounce: f32,
}

/// No ringing modes.
const NO_MODES: [[f32; 3]; 3] = [[100.0, 0.01, 0.0]; 3];
/// No reflections.
const NO_ECHOES: [[f32; 2]; 3] = [[0.0, 0.0]; 3];

/// The model of each floor.
fn model(floor: Floor) -> FloorModel {
    match floor {
        Floor::Carpet => FloorModel {
            len: 0.18,
            thud: [62.0, 0.025, 0.7],
            sole: [150.0, 0.03, 0.9],
            click: [900.0, 1.0, 0.002, 0.0],
            modes: NO_MODES,
            toe_at: [0.05, 0.07],
            toe_gain: [0.25, 0.35],
            grains: 0,
            grain_band: [1000.0, 1000.0],
            grain_spread: 0.05,
            grain_gain: 0.0,
            rustle: [1200.0, 0.02],
            echoes: NO_ECHOES,
            echo_hz: 2000.0,
            bounce: 0.0,
        },
        Floor::Grass => FloorModel {
            len: 0.22,
            thud: [70.0, 0.03, 0.6],
            sole: [280.0, 0.035, 0.6],
            click: [1500.0, 1.0, 0.002, 0.03],
            modes: NO_MODES,
            toe_at: [0.05, 0.08],
            toe_gain: [0.3, 0.45],
            grains: 14,
            grain_band: [2500.0, 5000.0],
            grain_spread: 0.14,
            grain_gain: 0.12,
            rustle: [1800.0, 0.12],
            echoes: NO_ECHOES,
            echo_hz: 2000.0,
            bounce: 0.0,
        },
        Floor::Earth => FloorModel {
            len: 0.2,
            thud: [75.0, 0.035, 0.8],
            sole: [320.0, 0.045, 0.8],
            click: [900.0, 1.0, 0.004, 0.08],
            modes: NO_MODES,
            toe_at: [0.04, 0.06],
            toe_gain: [0.3, 0.45],
            grains: 6,
            grain_band: [1800.0, 2600.0],
            grain_spread: 0.06,
            grain_gain: 0.2,
            rustle: [900.0, 0.05],
            echoes: NO_ECHOES,
            echo_hz: 2000.0,
            bounce: 0.1,
        },
        Floor::Straw => FloorModel {
            len: 0.28,
            thud: [70.0, 0.03, 0.35],
            sole: [300.0, 0.04, 0.4],
            click: [1000.0, 1.0, 0.003, 0.04],
            modes: NO_MODES,
            toe_at: [0.06, 0.09],
            toe_gain: [0.35, 0.5],
            grains: 18,
            grain_band: [1400.0, 3200.0],
            grain_spread: 0.2,
            grain_gain: 0.2,
            rustle: [750.0, 0.9],
            echoes: NO_ECHOES,
            echo_hz: 2000.0,
            bounce: 0.0,
        },
        Floor::Wood => FloorModel {
            len: 0.26,
            thud: [120.0, 0.045, 0.55],
            sole: [500.0, 0.03, 0.35],
            click: [1400.0, 1.2, 0.005, 0.7],
            modes: [[180.0, 0.09, 0.6], [410.0, 0.06, 0.4], [730.0, 0.04, 0.22]],
            toe_at: [0.05, 0.07],
            toe_gain: [0.35, 0.5],
            grains: 0,
            grain_band: [1000.0, 1000.0],
            grain_spread: 0.05,
            grain_gain: 0.0,
            rustle: [1200.0, 0.0],
            echoes: [[0.019, 0.18], [0.031, 0.1], [0.0, 0.0]],
            echo_hz: 1800.0,
            bounce: 0.35,
        },
        Floor::Stone => FloorModel {
            len: 0.24,
            thud: [95.0, 0.018, 0.12],
            sole: [600.0, 0.015, 0.12],
            click: [2400.0, 3.0, 0.007, 1.0],
            modes: [
                [1900.0, 0.03, 0.25],
                [3100.0, 0.02, 0.15],
                [4600.0, 0.012, 0.08],
            ],
            toe_at: [0.075, 0.1],
            toe_gain: [0.75, 0.9],
            grains: 2,
            grain_band: [4000.0, 5000.0],
            grain_spread: 0.04,
            grain_gain: 0.08,
            rustle: [3000.0, 0.0],
            echoes: [[0.017, 0.3], [0.029, 0.2], [0.043, 0.12]],
            echo_hz: 3000.0,
            bounce: 0.45,
        },
        Floor::Cobble => FloorModel {
            len: 0.22,
            thud: [110.0, 0.018, 0.15],
            sole: [700.0, 0.015, 0.15],
            click: [3300.0, 2.5, 0.006, 1.0],
            modes: [
                [2700.0, 0.025, 0.2],
                [4100.0, 0.015, 0.12],
                [5300.0, 0.01, 0.06],
            ],
            toe_at: [0.06, 0.09],
            toe_gain: [0.6, 0.85],
            grains: 10,
            grain_band: [4500.0, 6500.0],
            grain_spread: 0.12,
            grain_gain: 0.25,
            rustle: [3000.0, 0.0],
            echoes: [[0.025, 0.12], [0.041, 0.08], [0.0, 0.0]],
            echo_hz: 2500.0,
            bounce: 0.4,
        },
        Floor::Gravel => FloorModel {
            len: 0.3,
            thud: [90.0, 0.02, 0.3],
            sole: [600.0, 0.02, 0.3],
            click: [2500.0, 1.5, 0.003, 0.3],
            modes: NO_MODES,
            toe_at: [0.07, 0.1],
            toe_gain: [0.6, 0.8],
            grains: 36,
            grain_band: [1500.0, 6000.0],
            grain_spread: 0.16,
            grain_gain: 0.55,
            rustle: [3000.0, 0.15],
            echoes: NO_ECHOES,
            echo_hz: 2000.0,
            bounce: 0.12,
        },
    }
}

/// One contact with the floor: thud, sole, click, modes and grains.
fn contact(rng: &mut Rng, m: &FloorModel, len: f32, pitch: f32, weight: f32) -> Vec<f32> {
    let [thud_hz, thud_tau, thud_gain] = m.thud;
    let mut out = thump(len, thud_hz * pitch / weight.sqrt(), thud_tau * weight);
    for s in &mut out {
        *s *= thud_gain * weight;
    }
    let [sole_hz, sole_tau, sole_gain] = m.sole;
    let sole = rumble(rng, len, sole_hz * pitch, sole_tau * weight);
    add(&mut out, 0.0, &sole, sole_gain * weight * 0.35);
    // A harder blow excites the bright parts more than the body thud.
    let hard = weight * weight;
    let [click_hz, click_q, click_tau, click_gain] = m.click;
    let click = burst(rng, len, click_hz * pitch, click_q, click_tau);
    add(&mut out, 0.0, &click, click_gain * hard * 0.35);
    for [hz, tau, gain] in m.modes {
        let tone = mode(len, hz * pitch * rng.range(0.97, 1.03), tau);
        add(&mut out, 0.0, &tone, gain * hard * 0.5);
    }
    for _ in 0..m.grains {
        let u = rng.unit();
        let at = m.grain_spread * u * u.sqrt();
        let hz = rng.range(m.grain_band[0], m.grain_band[1]) * pitch;
        let tau = rng.range(0.0008, 0.002);
        let grain = burst(rng, 0.008, hz, 2.5, tau);
        let level = m.grain_gain * rng.range(0.3, 1.0) * (1.0 - 0.6 * u);
        add(&mut out, at, &grain, level * hard * 0.35);
    }
    out
}

/// Adds the room's early reflections: low-passed, delayed copies.
fn reflect(dry: &[f32], m: &FloorModel) -> Vec<f32> {
    let mut out = dry.to_vec();
    for [delay, gain] in m.echoes {
        let mut lp = OnePole::new(m.echo_hz);
        let echo: Vec<f32> = dry.iter().map(|&s| lp.low(s)).collect();
        add(&mut out, delay, &echo, gain);
    }
    out
}

/// Removes DC with a one-pole high-pass at [`DC_CUT_HZ`].
pub(super) fn dc_block(samples: &mut [f32]) {
    let mut lp = OnePole::new(DC_CUT_HZ);
    for s in samples {
        *s -= lp.low(*s);
    }
}

/// One footstep: heel, then toe, then the floor's own rustle and the room.
/// `heavy` goes from 0 (a step) to 1 (a landing after a drop).
pub(super) fn step(rng: &mut Rng, floor: Floor, heavy: f32) -> Vec<f32> {
    let m = model(floor);
    let weight = 1.0 + 0.6 * heavy;
    let len = m.len * weight;
    let pitch = rng.range(0.92, 1.08) * (1.0 - 0.25 * heavy);
    let mut out = vec![0.0; secs(len)];
    let heel = contact(rng, &m, len, pitch, weight);
    add(&mut out, 0.0, &heel, 1.0);
    let toe = contact(rng, &m, len, pitch * 1.12, 1.0);
    let toe_at = rng.range(m.toe_at[0], m.toe_at[1]);
    let toe_gain = rng.range(m.toe_gain[0], m.toe_gain[1]) * (1.0 - 0.7 * heavy);
    add(&mut out, toe_at, &toe, toe_gain);
    let [rustle_hz, rustle_gain] = m.rustle;
    // Loose material rustles for as long as a foot takes, however hard it lands.
    let loose = rustle(rng, m.len, rustle_hz * pitch);
    add(&mut out, 0.0, &loose, rustle_gain * weight);
    let mut out = reflect(&out, &m);
    dc_block(&mut out);
    out
}

/// Length of a dropped-thing sound in seconds.
const DROP_LEN: f32 = 0.42;

/// Something small dropped: a light, bright hit, the knock of the thing
/// itself, and up to two bounces on floors that throw it back.
pub(super) fn dropped(rng: &mut Rng, floor: Floor) -> Vec<f32> {
    let m = model(floor);
    let pitch = rng.range(1.2, 1.4);
    let mut out = vec![0.0; secs(DROP_LEN)];
    let hit = contact(rng, &m, 0.3, pitch, 0.6);
    add(&mut out, 0.0, &hit, 1.0);
    let knock = mode(0.2, rng.range(650.0, 900.0), 0.03);
    add(&mut out, 0.0, &knock, 0.25);
    let first = rng.range(0.11, 0.14);
    let second = first + rng.range(0.07, 0.09);
    for (at, gain) in [(first, m.bounce), (second, m.bounce * 0.4)] {
        let bounce = contact(rng, &m, 0.15, pitch * 1.1, 0.4);
        add(&mut out, at, &bounce, gain);
    }
    let mut out = reflect(&out, &m);
    dc_block(&mut out);
    out
}

/// A floorboard giving under a foot: a slow stick-slip creak with its own
/// pitch, so no two creaks match.
pub(super) fn board_creak(rng: &mut Rng) -> Vec<f32> {
    let pitch = rng.range(0.85, 1.2);
    let spec = CreakSpec {
        len: rng.range(0.3, 0.45),
        rate: [28.0 * pitch, 55.0 * pitch],
        wander: 0.3,
        res: [480.0 * pitch, 900.0 * pitch, 1500.0 * pitch],
        q: 14.0,
    };
    creak(rng, &spec)
}

/// Length of a peg-leg tock in seconds.
const TOCK_LEN: f32 = 0.22;

/// A wooden peg leg with an iron ferrule striking a hard floor: the hard
/// click of the iron tip, the short hollow ring of the turned oak (the
/// "tock" itself), a light knock of the leg behind it and a small answer
/// from the room. No heel and toe: a peg lands all at once.
pub(super) fn peg_tock(rng: &mut Rng) -> Vec<f32> {
    let pitch = rng.range(0.94, 1.06);
    let mut out = vec![0.0; secs(TOCK_LEN)];
    let tip = burst(rng, TOCK_LEN, 3200.0 * pitch, 2.0, 0.004);
    add(&mut out, 0.0, &tip, 0.5);
    for (hz, tau, gain) in [
        (820.0, 0.03, 1.0),
        (1930.0, 0.014, 0.35),
        (2900.0, 0.008, 0.2),
    ] {
        let tone = mode(TOCK_LEN, hz * pitch * rng.range(0.98, 1.02), tau);
        add(&mut out, 0.0, &tone, gain);
    }
    let knock = thump(TOCK_LEN, 140.0 * pitch, 0.02);
    add(&mut out, 0.0, &knock, 0.35);
    let mut lp = OnePole::new(2500.0);
    let echo: Vec<f32> = out.iter().map(|&s| lp.low(s)).collect();
    add(&mut out, 0.021, &echo, 0.18);
    dc_block(&mut out);
    out
}

/// A lump of meat landing: a wet, low slap and two squelches.
pub(super) fn meat_slap(rng: &mut Rng) -> Vec<f32> {
    let len = 0.3;
    let slap_hz = rng.range(800.0, 1000.0);
    let mut out = burst(rng, len, slap_hz, 0.8, 0.018);
    let body = thump(len, rng.range(100.0, 120.0), 0.03);
    add(&mut out, 0.0, &body, 0.6);
    for at in [0.02, 0.05] {
        let squelch_hz = rng.range(420.0, 650.0);
        let squelch = burst(rng, 0.12, squelch_hz, 4.0, 0.03);
        add(&mut out, at, &squelch, 0.4);
    }
    dc_block(&mut out);
    out
}

/// A chest lid falling shut: a short hinge squeak, a heavy wooden thunk and
/// the tiny ping of the iron latch.
pub(super) fn chest_lid(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(0.7)];
    let hinge = creak(
        rng,
        &CreakSpec {
            len: 0.25,
            rate: [180.0, 120.0],
            wander: 0.15,
            res: [900.0, 1700.0, 2600.0],
            q: 10.0,
        },
    );
    add(&mut out, 0.0, &hinge, 0.35);
    let shut = rng.range(0.26, 0.3);
    let mut lid = thump(0.4, rng.range(80.0, 90.0), 0.05);
    for (hz, tau, gain) in [(160.0, 0.12, 0.5), (340.0, 0.08, 0.3)] {
        add(&mut lid, 0.0, &mode(0.4, hz, tau), gain);
    }
    add(&mut lid, 0.0, &rumble(rng, 0.4, 400.0, 0.04), 0.4);
    add(&mut out, shut, &lid, 0.9);
    let latch = ping(0.2, rng.range(1900.0, 2300.0), 0.04);
    add(&mut out, shut + 0.03, &latch, 0.25);
    dc_block(&mut out);
    out
}
