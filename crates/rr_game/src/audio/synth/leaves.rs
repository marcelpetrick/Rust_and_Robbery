// SPDX-License-Identifier: GPL-3.0-or-later
//! Leaves rustling around someone pushing through a bush (WISH-027).

use super::steps::dc_block;
use super::{Rng, add, burst, rumble, rustle, secs};

/// Length of the rustle in seconds.
pub(super) const LEAVES_LEN: f32 = 0.5;

/// Leaves brushed aside: a swell of dry, bright crackles over a soft swish
/// of foliage and a faint, low brush of twigs on the cloak.
pub(super) fn leaf_rustle(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(LEAVES_LEN)];
    // The swish: two lumpy bands of noise, one bright, one duller.
    let hz = rng.range(2800.0, 3600.0);
    let bright = rustle(rng, 0.42, hz);
    add(&mut out, 0.02, &bright, 0.7);
    let soft = rustle(rng, 0.36, 1300.0);
    add(&mut out, 0.05, &soft, 0.35);
    // Crackles of single leaves, thickest in the middle of the push: the
    // sum of two uniform values bunches the times there.
    let count = 28 + rng.pick(10);
    for _ in 0..count {
        let at = 0.04 + 0.19 * (rng.unit() + rng.unit());
        let hz = rng.range(2500.0, 6500.0);
        let tau = rng.range(0.002, 0.006);
        let level = rng.range(0.15, 0.6);
        let click = burst(rng, 0.03, hz, 1.2, tau);
        add(&mut out, at, &click, level);
    }
    let brush = rumble(rng, 0.3, 500.0, 0.12);
    add(&mut out, 0.03, &brush, 0.08);
    dc_block(&mut out);
    out
}
