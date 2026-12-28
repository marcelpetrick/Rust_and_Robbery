// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapon arm's keys, blends and aim.

use super::*;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn same(a: ArmKey, b: ArmKey) -> bool {
    [
        (a.shoulder, b.shoulder),
        (a.across, b.across),
        (a.elbow, b.elbow),
        (a.twist, b.twist),
        (a.lean, b.lean),
        (a.blade, b.blade),
    ]
    .into_iter()
    .all(|(x, y)| near(x, y))
}

fn at(phase: FightPhase, p: f32) -> (ArmKey, f32) {
    blow_key(&SWORD_KEYS, Some((phase, p)))
}

#[test]
fn the_poses_read_as_the_blow() {
    use FightPhase::{Approach, Recovery, Stagger, StandOff, Strike, WindUp};
    let k = SWORD_KEYS;
    // Walking up and waiting his turn, the weapon is ready.
    for key in [blow_key(&k, None), at(Approach, 0.5), at(StandOff, 0.5)] {
        assert!(same(key.0, READY) && near(key.1, 0.0), "{key:?}");
    }
    // The wind-up eases from ready to the wound key.
    assert!(same(at(WindUp, 0.0).0, READY));
    assert!(same(at(WindUp, 0.5).0, READY.lerp(k.wound, 0.5)));
    assert!(same(at(WindUp, 1.0).0, k.wound) && near(at(WindUp, 1.0).1, 0.0));
    // The strike speeds up (the square of its progress) and is aimed over
    // its second half.
    assert!(same(at(Strike, 0.0).0, k.wound) && near(at(Strike, 0.0).1, 0.0));
    assert!(same(at(Strike, 0.5).0, k.wound.lerp(k.contact, 0.25)));
    assert!(near(at(Strike, 0.5).1, 0.0));
    assert!(near(at(Strike, 0.75).1, 0.5));
    assert!(same(at(Strike, 1.0).0, k.contact) && near(at(Strike, 1.0).1, 1.0));
    assert!(
        same(at(Strike, 1.5).0, k.contact),
        "progress past the end holds"
    );
    // The recovery drops low in its first 30 % and is back at ready at its
    // end; the aim is gone after its first 20 %.
    assert!(same(at(Recovery, 0.0).0, k.contact) && near(at(Recovery, 0.0).1, 1.0));
    assert!(near(at(Recovery, 0.1).1, 0.5));
    assert!(near(at(Recovery, 0.2).1, 0.0));
    for p in [0.3, 0.4, 0.5] {
        assert!(same(at(Recovery, p).0, LOW), "{p}");
    }
    assert!(same(at(Recovery, 0.75).0, LOW.lerp(READY, 0.5)));
    assert!(same(at(Recovery, 1.0).0, READY));
    // The stagger holds, then comes back to ready in its last 40 %.
    assert!(same(at(Stagger, 0.0).0, STAGGER) && same(at(Stagger, 0.6).0, STAGGER));
    assert!(same(at(Stagger, 0.8).0, STAGGER.lerp(READY, 0.5)));
    assert!(same(at(Stagger, 1.0).0, READY) && near(at(Stagger, 1.0).1, 0.0));
    // A club winds up to its own key.
    let club = blow_key(&CLUB_KEYS, Some((WindUp, 1.0))).0;
    assert!(same(club, CLUB_KEYS.wound) && !same(club, k.wound));
}

#[test]
fn each_weapon_has_its_keys() {
    assert_eq!(keys(Weapon::Unarmed), None);
    assert_eq!(keys(Weapon::Sword), Some(&SWORD_KEYS));
    assert_eq!(keys(Weapon::PracticeSword), Some(&SWORD_KEYS));
    assert_eq!(keys(Weapon::Club), Some(&CLUB_KEYS));
    assert!(same(READY.lerp(LOW, 0.0), READY) && same(READY.lerp(LOW, 1.0), LOW));
    let half = READY.lerp(PARRY, 0.5);
    assert!(near(
        half.shoulder,
        f32::midpoint(READY.shoulder, PARRY.shoulder)
    ));
    assert!(near(half.blade, f32::midpoint(READY.blade, PARRY.blade)));
}

#[test]
fn a_parry_blends_in_and_out() {
    assert!(near(parry_weight(0.0), 0.0));
    assert!(near(parry_weight(1.0), 0.0));
    assert!(near(parry_weight(0.85), 0.5));
    for left in [0.7, 0.5, 0.3] {
        assert!(near(parry_weight(left), 1.0), "{left}");
    }
    assert!(near(parry_weight(0.15), 0.5));
    // At its height the parry key replaces the blow, and the aim is gone.
    let arm = fight_arm(&FightInput {
        weapon: Weapon::Sword,
        drawn: 1.0,
        phase: Some((FightPhase::Strike, 1.0)),
        parry: 0.5,
    })
    .unwrap();
    assert!(same(arm.key, PARRY), "{arm:?}");
    assert!(near(arm.blade.aim, 0.0));
}

#[test]
fn the_hand_goes_to_the_hilt_and_brings_the_weapon_up() {
    let drawn = |weapon, drawn| {
        fight_arm(&FightInput {
            weapon,
            drawn,
            ..FightInput::default()
        })
    };
    // Nothing to draw, or nothing drawn: the walking arm.
    assert_eq!(drawn(Weapon::Unarmed, 1.0), None);
    assert_eq!(drawn(Weapon::Sword, 0.0), None);
    // A quarter in, the hand is half way to the hilt; the weapon is on
    // the belt.
    let reach = drawn(Weapon::Sword, 0.25).unwrap();
    assert!(near(reach.weight, 0.5) && same(reach.key, SWORD_KEYS.hilt));
    assert!(!reach.blade.in_hand);
    // Half way, the hand holds it at the hilt.
    let hilt = drawn(Weapon::Club, 0.5).unwrap();
    assert!(near(hilt.weight, 1.0) && same(hilt.key, CLUB_KEYS.hilt));
    assert!(hilt.blade.in_hand && near(hilt.blade.angle, CLUB_KEYS.hilt.blade));
    assert_eq!(hilt.blade.weapon, Weapon::Club);
    // Drawn, it is ready.
    let ready = drawn(Weapon::PracticeSword, 1.0).unwrap();
    assert!(same(ready.key, READY) && ready.blade.in_hand);
    assert!(near(ready.blade.angle, READY.blade) && near(ready.blade.aim, 0.0));
    let up = drawn(Weapon::Sword, 0.75).unwrap();
    assert!(same(up.key, SWORD_KEYS.hilt.lerp(READY, 0.5)));
    // At the contact the aim is whole once the weapon is drawn.
    let contact = fight_arm(&FightInput {
        weapon: Weapon::Sword,
        drawn: 1.0,
        phase: Some((FightPhase::Strike, 1.0)),
        parry: 0.0,
    })
    .unwrap();
    assert!(near(contact.blade.aim, 1.0) && same(contact.key, SWORD_KEYS.contact));
}

#[test]
fn the_aim_puts_the_tip_over_the_reach() {
    let reach = 1.25;
    // Long enough: right over the reach point, below the grip.
    let grip = Vec3::new(0.1, 1.4, -0.6);
    let tip = aim_at_reach(grip, 0.8, reach);
    assert!(near(tip.x, 0.0) && near(tip.z, -reach), "{tip}");
    assert!(near(tip.distance(grip), 0.8), "{tip}");
    assert!(tip.y < grip.y);
    // Too short: level, towards the reach point.
    let short = aim_at_reach(grip, 0.5, reach);
    assert!(
        near(short.y, grip.y) && near(short.distance(grip), 0.5),
        "{short}"
    );
    let way = (short - grip).normalize();
    let want = Vec3::new(-0.1, 0.0, -0.65).normalize();
    assert!(way.abs_diff_eq(want, 1e-5), "{way}");
}

#[test]
fn an_aimed_blade_points_at_the_tip_and_an_unaimed_one_keeps_its_key() {
    let fore = Quat::from_rotation_x(2.4) * Quat::from_rotation_y(0.3);
    let grip = Vec3::new(0.05, 1.4, -0.56);
    let mut blade = BladePose {
        weapon: Weapon::Sword,
        angle: -2.9,
        aim: 0.0,
        in_hand: true,
    };
    let key = Quat::from_rotation_x(-2.9);
    assert!(blade_turn(fore, grip, &blade, 0.8, 1.25).abs_diff_eq(key, 1e-6));
    blade.aim = 1.0;
    let turn = blade_turn(fore, grip, &blade, 0.8, 1.25);
    let tip = grip + fore * turn * BLADE_AXIS * 0.8;
    let want = aim_at_reach(grip, 0.8, 1.25);
    assert!(tip.abs_diff_eq(want, 1e-4), "{tip} {want}");
    // Half aimed lies between the two.
    blade.aim = 0.5;
    let half = blade_turn(fore, grip, &blade, 0.8, 1.25);
    assert!(half.abs_diff_eq(key.slerp(turn, 0.5), 1e-4));
}
