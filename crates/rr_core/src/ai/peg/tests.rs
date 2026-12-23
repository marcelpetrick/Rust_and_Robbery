// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the peg-leg rules.

use super::*;

const NAMES: [&str; 6] = ["Anna", "Bert", "Carl", "Dörte", "Emil", "Frieda 🗝"];

/// Guard `id` of [`NAMES`], walking a route or standing still.
fn def(id: usize, walks: bool) -> (&'static str, bool) {
    (NAMES[id % NAMES.len()], walks)
}

#[test]
fn a_peg_leg_makes_a_guard_fifteen_percent_slower() {
    assert!((peg_leg_pace(1.4, None) - 1.4).abs() < f32::EPSILON);
    assert!((peg_leg_pace(1.4, Some(PegSide::Left)) - 1.19).abs() < 1e-6);
    assert!((peg_leg_pace(3.8, Some(PegSide::Right)) - 3.23).abs() < 1e-6);
    assert!((PEG_LEG_PACE - 0.85).abs() < f32::EPSILON);
}

#[test]
fn about_one_guard_in_four_rolls_a_peg_leg_on_either_side() {
    let rolls: Vec<Option<PegSide>> = (0..4000).map(roll_peg_leg).collect();
    let pegs = rolls.iter().filter(|r| r.is_some()).count();
    assert!((900..1100).contains(&pegs), "{pegs}");
    let left = rolls.iter().filter(|r| **r == Some(PegSide::Left)).count();
    assert!(
        left * 10 > pegs * 4 && left * 10 < pegs * 6,
        "{left} of {pegs}"
    );
    // The same seed always gives the same leg.
    for seed in 0..64 {
        assert_eq!(roll_peg_leg(seed), roll_peg_leg(seed));
    }
    // Pinned values: a change of the rule shows here.
    let first: Vec<Option<PegSide>> = (0..12).map(roll_peg_leg).collect();
    let raw: Vec<u64> = (0..12).map(|s| SplitMix64::new(s).next_u64()).collect();
    for (r, got) in raw.iter().zip(&first) {
        let want = (r % 4 == 0).then(|| {
            if (r >> 32) & 1 == 1 {
                PegSide::Left
            } else {
                PegSide::Right
            }
        });
        assert_eq!(*got, want, "{r}");
    }
}

#[test]
fn names_give_stable_and_different_seeds() {
    // FNV-1a: the empty name is the offset basis, one byte is one round.
    assert_eq!(name_seed(""), 0xCBF2_9CE4_8422_2325);
    assert_eq!(
        name_seed("a"),
        (0xCBF2_9CE4_8422_2325_u64 ^ 0x61).wrapping_mul(0x0100_0000_01B3)
    );
    // Bytes, not characters: "ö" is the two bytes C3 B6, so two rounds.
    assert_eq!(
        name_seed("ö"),
        ((0xCBF2_9CE4_8422_2325_u64 ^ 0xC3).wrapping_mul(0x0100_0000_01B3) ^ 0xB6)
            .wrapping_mul(0x0100_0000_01B3)
    );
    let seeds: std::collections::HashSet<u64> = NAMES.iter().map(|n| name_seed(n)).collect();
    assert_eq!(seeds.len(), NAMES.len());
    assert_ne!(name_seed("Dörte"), name_seed("Dorte"));
}

/// The seed guard `i` of [`NAMES`] rolls with.
fn seed_of(base: u64, i: usize) -> u64 {
    base ^ name_seed(NAMES[i])
}

#[test]
fn rolled_peg_legs_are_kept_as_they_fell() {
    // Find a base seed where the dice give at least one peg leg in six.
    let base = (0..1000)
        .find(|b| (0..6).any(|i| roll_peg_leg(seed_of(*b, i)).is_some()))
        .unwrap();
    let guards: Vec<(&str, bool)> = (0..6).map(|i| def(i, true)).collect();
    let legs = peg_legs(&guards, base);
    let rolled: Vec<Option<PegSide>> = (0..6).map(|i| roll_peg_leg(seed_of(base, i))).collect();
    assert_eq!(legs, rolled);
}

#[test]
fn a_mission_without_lucky_rolls_still_gets_one_walking_peg_leg() {
    // A base seed where none of three guards rolls a peg leg.
    let base = (0..1000)
        .find(|b| (1..4).all(|i| roll_peg_leg(seed_of(*b, i)).is_none()))
        .unwrap();
    // The first guard stands still; the second walks a route.
    let guards = vec![def(1, false), def(2, true), def(3, true)];
    let legs = peg_legs(&guards, base);
    assert_eq!(legs[0], None);
    assert!(legs[1].is_some());
    assert_eq!(legs[2], None);
    let raw = SplitMix64::new(seed_of(base, 2)).next_u64();
    let side = if (raw >> 32) & 1 == 1 {
        PegSide::Left
    } else {
        PegSide::Right
    };
    assert_eq!(legs[1], Some(side));
    // Nobody walks: the first guard gets it.
    let still = vec![def(1, false), def(2, false), def(3, false)];
    let legs = peg_legs(&still, base);
    assert!(legs[0].is_some() && legs[1].is_none(), "{legs:?}");
    // No guards, no legs.
    assert_eq!(peg_legs(&[], base), Vec::new());
}

#[test]
fn a_peg_on_a_guard_who_stands_still_does_not_count_for_the_walkers() {
    // A base seed where the standing first guard rolls a peg leg and the
    // two walkers do not.
    let base = (0..5000)
        .find(|b| {
            roll_peg_leg(seed_of(*b, 1)).is_some()
                && (2..4).all(|i| roll_peg_leg(seed_of(*b, i)).is_none())
        })
        .unwrap();
    let guards = vec![def(1, false), def(2, true), def(3, true)];
    let legs = peg_legs(&guards, base);
    // The stander keeps the leg the dice gave him, and the first walker
    // gets one too, on the side his own roll points to.
    assert_eq!(legs[0], roll_peg_leg(seed_of(base, 1)));
    assert_eq!(
        legs[1],
        Some(side_of(SplitMix64::new(seed_of(base, 2)).next_u64()))
    );
    assert_eq!(legs[2], None);
    // Nobody walks: whatever the dice gave stays as it fell.
    let still = [def(1, false), def(2, false), def(3, false)];
    let rolled: Vec<Option<PegSide>> = (1..4).map(|i| roll_peg_leg(seed_of(base, i))).collect();
    assert_eq!(peg_legs(&still, base), rolled);
}

#[test]
fn both_sides_come_up_in_the_fallback() {
    let mut sides = std::collections::HashSet::new();
    for base in 0..400 {
        if (1..3).all(|i| roll_peg_leg(seed_of(base, i)).is_none()) {
            let legs = peg_legs(&[def(1, true), def(2, true)], base);
            sides.insert(legs[0]);
        }
    }
    assert_eq!(sides.len(), 2, "{sides:?}");
}
