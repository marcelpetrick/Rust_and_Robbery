// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening a treasure chest: a lid yanked up, a lid eased up, and a locked
//! hasp rattled by someone without the key.

use super::steps::dc_block;
use super::{
    CreakSpec, Rng, SR, TAU, add, burst, creak, lerp, mode, ping, render, rumble, secs, smoothstep,
    thump, unit_peak,
};

/// Length of the yanked-open sound in seconds.
const FAST_LEN: f32 = 0.75;
/// Moment in seconds when the yanked lid hits its stop.
const FAST_STOP: f32 = 0.5;
/// Length of the eased-open sound in seconds.
const SLOW_LEN: f32 = 2.0;
/// Length of the rattle in seconds.
const RATTLE_LEN: f32 = 0.55;

/// A lid yanked open: a loud iron hinge that squeals upward in pitch, then a
/// wooden knock as the lid meets its stop.
pub(super) fn creak_fast(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(FAST_LEN)];
    let squeal_len = FAST_STOP + 0.02;
    let rise = rng.range(0.9, 1.1);
    let hinge = creak(
        rng,
        &CreakSpec {
            len: squeal_len,
            rate: [70.0 * rise, 260.0 * rise],
            wander: 0.2,
            res: [1100.0 * rise, 1900.0 * rise, 3000.0 * rise],
            q: 12.0,
        },
    );
    add(&mut out, 0.0, &hinge, 0.6);
    // The thin whistle of dry iron: a tone that climbs while the lid swings.
    let (from, to) = (rng.range(850.0, 1000.0), rng.range(1900.0, 2300.0));
    let mut phase = 0.0_f32;
    let whistle = render(squeal_len, |t| {
        phase += lerp(from, to, t / squeal_len) / SR;
        (TAU * phase).sin() * smoothstep(t / 0.12) * smoothstep((squeal_len - t) / 0.05)
    });
    add(&mut out, 0.0, &whistle, 0.25);
    let knock = knock(rng);
    add(&mut out, FAST_STOP, &knock, 1.0);
    dc_block(&mut out);
    unit_peak(out)
}

/// The knock of a lid on its stop: a wooden thump with two body modes.
fn knock(rng: &mut Rng) -> Vec<f32> {
    let mut out = thump(0.25, rng.range(95.0, 115.0), 0.04);
    for (hz, tau, gain) in [(210.0, 0.05, 0.5), (470.0, 0.03, 0.3)] {
        add(
            &mut out,
            0.0,
            &mode(0.25, hz * rng.range(0.95, 1.05), tau),
            gain,
        );
    }
    add(&mut out, 0.0, &rumble(rng, 0.25, 500.0, 0.02), 0.5);
    out
}

/// A lid eased open over two seconds: a very slow, low creak under a faint
/// groan of the wood, and three tiny ticks of the hinge pin.
pub(super) fn creak_slow(rng: &mut Rng) -> Vec<f32> {
    let slow = rng.range(0.85, 1.15);
    let mut out = creak(
        rng,
        &CreakSpec {
            len: SLOW_LEN,
            rate: [6.0 * slow, 15.0 * slow],
            wander: 0.4,
            res: [170.0 * slow, 340.0 * slow, 640.0 * slow],
            q: 6.0,
        },
    );
    let groan = creak(
        rng,
        &CreakSpec {
            len: SLOW_LEN,
            rate: [3.0, 7.0],
            wander: 0.3,
            res: [95.0, 210.0, 400.0],
            q: 5.0,
        },
    );
    add(&mut out, 0.0, &groan, 0.5);
    for slot in 0..3 {
        let at = 0.3 + 0.55 * slot as f32 + rng.range(0.0, 0.3);
        let tick_hz = rng.range(1500.0, 2500.0);
        let tick = burst(rng, 0.03, tick_hz, 3.0, 0.004);
        add(&mut out, at, &tick, rng.range(0.1, 0.2));
    }
    dc_block(&mut out);
    unit_peak(out)
}

/// Moments of the clanks of a rattle: three to five, 60 to 100 ms apart.
pub(super) fn clank_times(rng: &mut Rng) -> Vec<f32> {
    let mut at = 0.0;
    (0..3 + rng.pick(3))
        .map(|_| {
            let now = at;
            at += rng.range(0.06, 0.1);
            now
        })
        .collect()
}

/// A padlock and hasp rattled by someone without the key: three to five
/// quick clanks of iron on iron, each with a little ring.
pub(super) fn lock_rattle(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(RATTLE_LEN)];
    for (n, at) in clank_times(rng).into_iter().enumerate() {
        let level = (1.0 - 0.12 * n as f32) * rng.range(0.7, 1.0);
        let hit_hz = rng.range(2500.0, 4200.0);
        let hit = burst(rng, 0.06, hit_hz, 2.0, 0.006);
        add(&mut out, at, &hit, level);
        let chime = ping(0.25, rng.range(1100.0, 1700.0), rng.range(0.03, 0.06));
        add(&mut out, at, &chime, 0.3 * level);
    }
    dc_block(&mut out);
    unit_peak(out)
}
