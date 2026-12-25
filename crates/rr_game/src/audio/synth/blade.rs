// SPDX-License-Identifier: GPL-3.0-or-later
//! A sword meeting a guard (WISH-067): a firm, dry chock of steel on a
//! padded coat. It should satisfy, not sicken: no squelch and no cry, only
//! the bite of the edge, the dull give of the body behind the cloth, a
//! moment of ringing steel and the cloth settling.

use super::steps::dc_block;
use super::{Rng, add, burst, mode, rumble, rustle, secs, thump, unit_peak};

/// Length of the hit in seconds.
const HIT_LEN: f32 = 0.3;

/// A blade on a guard: a short bright tick of the edge, a low quick thump
/// and a padded rumble through the coat, two quiet high modes of the steel
/// and a little cloth rustle.
pub(super) fn hit(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(HIT_LEN)];
    let pitch = rng.range(0.93, 1.07);
    let tick = burst(rng, 0.04, 3200.0 * pitch, 1.2, 0.004);
    add(&mut out, 0.0, &tick, 0.7);
    let body = thump(HIT_LEN, 150.0 * pitch, 0.035);
    add(&mut out, 0.0, &body, 0.8);
    let pad = rumble(rng, HIT_LEN, 700.0, 0.03);
    add(&mut out, 0.002, &pad, 0.6);
    for (hz, tau, gain) in [(2350.0, 0.05, 0.12), (3720.0, 0.035, 0.08)] {
        add(&mut out, 0.0, &mode(0.15, hz * pitch, tau), gain);
    }
    let cloth = rustle(rng, 0.16, 1500.0);
    add(&mut out, 0.03, &cloth, 0.25);
    dc_block(&mut out);
    unit_peak(out)
}
