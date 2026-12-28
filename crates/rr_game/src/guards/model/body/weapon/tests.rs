// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the guards' weapons and where they hang.

use super::*;
use crate::guards::model::{GERALD, OTTOKAR, WATCHMAN};
use crate::models::geom::tests::{assert_outward, assert_well_formed};

const ARMED: [Weapon; 3] = [Weapon::Sword, Weapon::PracticeSword, Weapon::Club];

#[test]
fn each_weapon_is_as_long_as_its_reach_needs() {
    assert!((grip_to_tip(Weapon::Sword) - 0.8).abs() < 1e-6);
    assert!((grip_to_tip(Weapon::PracticeSword) - 0.78).abs() < 1e-6);
    assert!((grip_to_tip(Weapon::Club) - 0.68).abs() < 1e-6);
    assert!(grip_to_tip(Weapon::Unarmed).abs() < 1e-6);
    assert_eq!(weapon_parts(&GERALD, Weapon::Unarmed), None);
    for weapon in ARMED {
        let o = weapon_parts(&OTTOKAR, weapon).unwrap();
        for (paint, data) in &o.pieces {
            assert_well_formed(data);
            assert_outward(data);
            assert!(!data.indices.is_empty(), "{weapon:?} {paint:?}");
        }
        // The tip lies on the blade's axis, the grip's length behind the
        // origin; nothing reaches further, and the weapon is thin.
        let (lo, hi) = o.bounds();
        assert!((lo.z + grip_to_tip(weapon)).abs() < 2e-3, "{weapon:?} {lo}");
        assert!(hi.z > 0.06 && hi.z < 0.13, "{weapon:?} {hi}");
        assert!(hi.x < 0.045 && lo.x > -0.045, "{weapon:?} {lo} {hi}");
        // True metres: the same on a short guard and a tall one.
        assert_eq!(weapon_parts(&GERALD, weapon).unwrap().bounds(), (lo, hi));
    }
    // An iron sword, a wooden practice sword, an oak cudgel.
    let uses = |weapon, paint| weapon_parts(&OTTOKAR, weapon).unwrap().uses(paint);
    assert!(uses(Weapon::Sword, iron(&OTTOKAR)));
    assert!(uses(Weapon::Sword, fitting(&OTTOKAR)));
    assert!(!uses(Weapon::PracticeSword, iron(&OTTOKAR)));
    assert!(uses(Weapon::PracticeSword, Paint::Plain(Mat::Oak)));
    assert!(uses(Weapon::Club, Paint::Plain(Mat::OakDark)));
    // The blade's width lies along Y, the crossguard with it.
    let sword = weapon_parts(&OTTOKAR, Weapon::Sword).unwrap();
    let (lo, hi) = sword.bounds();
    assert!(hi.y > 0.085 && lo.y < -0.085, "{lo} {hi}");
}

#[test]
fn the_belt_cudgel_is_as_long_as_the_one_in_hand() {
    for look in [WATCHMAN, OTTOKAR] {
        assert_eq!(
            belt_parts(&look, Weapon::Club),
            weapon_parts(&look, Weapon::Club)
        );
        assert_eq!(
            belt_parts(&look, Weapon::PracticeSword),
            weapon_parts(&look, Weapon::PracticeSword)
        );
    }
    assert_eq!(belt_parts(&GERALD, Weapon::Unarmed), None);
    // A sword leaves only its hilt out of the scabbard.
    let hilt = belt_parts(&OTTOKAR, Weapon::Sword).unwrap();
    let (lo, _) = hilt.bounds();
    assert!(lo.z > -GUARD_AT - 0.02, "{lo}");
    assert!(!hilt.uses(Paint::Plain(Mat::Oak)));
}

#[test]
fn the_belt_part_hangs_where_the_belt_holds_it() {
    assert_eq!(belt_place(&GERALD, Weapon::Unarmed), None);
    for look in [GERALD, OTTOKAR, WATCHMAN] {
        let s = scale(&look);
        for weapon in [Weapon::Sword, Weapon::PracticeSword] {
            let (at, turn) = belt_place(&look, weapon).unwrap();
            let (mouth, dir) = scabbard_line(&look);
            // The crossguard sits on the mouth, the blade goes down into it.
            let guard = at + turn * BLADE_AXIS * GUARD_AT;
            assert!(guard.abs_diff_eq(mouth * s, 1e-5), "{guard} {mouth}");
            assert!((turn * BLADE_AXIS).abs_diff_eq(dir, 1e-5));
            assert!(at.x < 0.0 && at.y > guard.y);
        }
        let (at, turn) = belt_place(&look, Weapon::Club).unwrap();
        let (top, dir) = thong_line(&look);
        // The butt sits in the thong; the head hangs down the right leg.
        let butt = at - turn * BLADE_AXIS * GUARD_AT;
        assert!(butt.abs_diff_eq(top * s, 1e-5), "{butt} {top}");
        let head = at + turn * BLADE_AXIS * grip_to_tip(Weapon::Club);
        assert!(head.x > 0.15 && head.y < 0.35 * look.height, "{head}");
        assert!((turn * BLADE_AXIS).abs_diff_eq(dir, 1e-5));
    }
}
