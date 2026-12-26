// SPDX-License-Identifier: GPL-3.0-or-later
//! An arrow that breaks on stone (Q85): a dry wooden snap. The shaft gives
//! way with one hard, bright crack and a smaller tear of the fibres just
//! after it; two short, low knocks of dry wood carry it, and a few tiny
//! ticks of splinters follow. No ring and no tail: it is over almost at
//! once.

use super::steps::dc_block;
use super::{Rng, add, burst, mode, secs, unit_peak};

/// Length of the snap in seconds.
const SNAP_LEN: f32 = 0.22;

/// A shaft snapping: the crack, the tear, the dry knocks and the ticks of
/// splinters.
pub(super) fn snap(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(SNAP_LEN)];
    let pitch = rng.range(0.92, 1.08);
    let crack = burst(rng, 0.03, 2800.0 * pitch, 0.9, 0.0025);
    add(&mut out, 0.0, &crack, 1.0);
    let tear_at = rng.range(0.008, 0.014);
    let tear = burst(rng, 0.03, 1900.0 * pitch, 1.1, 0.003);
    add(&mut out, tear_at, &tear, 0.6);
    for (hz, tau, gain) in [(820.0, 0.012, 0.35), (1430.0, 0.008, 0.25)] {
        add(&mut out, 0.0, &mode(0.08, hz * pitch, tau), gain);
    }
    for gain in [0.1, 0.07, 0.05] {
        let at = rng.range(0.03, 0.15);
        let tick = burst(rng, 0.02, 4200.0, 2.0, 0.002);
        add(&mut out, at, &tick, gain);
    }
    dc_block(&mut out);
    unit_peak(out)
}
