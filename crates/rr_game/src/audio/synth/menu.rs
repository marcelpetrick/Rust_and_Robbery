// SPDX-License-Identifier: GPL-3.0-or-later
//! Tavern sounds for the main menu (WISH-016): a knuckle knock on the oak
//! table to move, a parchment rustle to turn a page, a coin clinking onto
//! the table to choose and a soft, low thud to go back.

use super::{Rng, add, burst, mode, ping, rumble, rustle, secs, thump};

/// Length of the knock in seconds.
const KNOCK_LEN: f32 = 0.12;
/// Length of the page rustle in seconds.
const PAGE_LEN: f32 = 0.32;
/// Length of the coin clink in seconds.
const COIN_LEN: f32 = 0.28;
/// Length of the back thud in seconds.
const BACK_LEN: f32 = 0.18;

/// A knuckle on an oak table: a short low thump, two wooden body modes and
/// the click of the contact.
pub(super) fn knock(rng: &mut Rng) -> Vec<f32> {
    let mut out = thump(KNOCK_LEN, rng.range(150.0, 175.0), 0.025);
    for (hz, tau, gain) in [(380.0, 0.02, 0.5), (820.0, 0.01, 0.3)] {
        add(
            &mut out,
            0.0,
            &mode(KNOCK_LEN, hz * rng.range(0.95, 1.05), tau),
            gain,
        );
    }
    let click = burst(rng, KNOCK_LEN, 2500.0, 1.0, 0.002);
    add(&mut out, 0.0, &click, 0.2);
    out
}

/// A parchment page turned: a dry, bright rustle, a crisp edge flicking
/// over and the soft flap of the sheet landing.
pub(super) fn page(rng: &mut Rng) -> Vec<f32> {
    let hz = 2800.0 * rng.range(0.9, 1.1);
    let mut out = rustle(rng, PAGE_LEN, hz);
    let edge = rustle(rng, 0.18, 5000.0);
    add(&mut out, rng.range(0.05, 0.08), &edge, 0.5);
    let flap = rumble(rng, 0.1, 300.0, 0.03);
    add(&mut out, PAGE_LEN - 0.12, &flap, 0.3);
    out
}

/// A coin set down on the table: a tiny tap, a bright ring and two smaller
/// rings as it settles.
pub(super) fn coin(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; secs(COIN_LEN)];
    add(&mut out, 0.0, &thump(0.06, 300.0, 0.01), 0.3);
    let hz = rng.range(2600.0, 3000.0);
    add(&mut out, 0.0, &ping(COIN_LEN, hz, 0.08), 1.0);
    let second = rng.range(0.05, 0.08);
    add(
        &mut out,
        second,
        &ping(0.2, hz * rng.range(1.15, 1.25), 0.05),
        0.7,
    );
    let third = rng.range(0.12, 0.15);
    add(
        &mut out,
        third,
        &ping(0.12, hz * rng.range(0.95, 1.05), 0.03),
        0.35,
    );
    out
}

/// Back one page: a muffled, low thud, like a tankard set down gently.
pub(super) fn back(rng: &mut Rng) -> Vec<f32> {
    let mut out = thump(BACK_LEN, rng.range(95.0, 110.0), 0.04);
    add(
        &mut out,
        0.0,
        &mode(BACK_LEN, 230.0 * rng.range(0.95, 1.05), 0.03),
        0.4,
    );
    add(&mut out, 0.0, &rumble(rng, BACK_LEN, 400.0, 0.03), 0.5);
    out
}
