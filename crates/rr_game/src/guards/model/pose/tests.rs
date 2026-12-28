// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the guard poses.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Where a point at `rest` goes when the body leans forward by `lean`
/// about the waist at height `waist`.
fn leaned(rest: Vec3, waist: f32, lean: f32) -> Vec3 {
    about_waist(rest, waist, Quat::from_rotation_x(-lean))
}

fn input() -> PoseInput {
    PoseInput {
        phase: 0.0,
        stride: 0.0,
        slump: 0.0,
        time: 0.0,
        seed: 0.0,
        state: AwarenessState::Routine,
        carried: false,
        look_at: None,
        peg: None,
        bored: 1.0,
        flinch: 0.0,
        fight: FightInput::default(),
    }
}

fn walking(phase: f32, peg: Option<Side>) -> Pose {
    pose(&PoseInput {
        phase,
        stride: 1.0,
        peg,
        ..input()
    })
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// A time at which the weight rests fully on `side` (seed 0).
fn resting_on(side: Side) -> f32 {
    // sin(0.13 t) = +1 at t = (pi / 2) / 0.13, -1 at three times that.
    match side {
        Side::Right => FRAC_PI_2 / 0.13,
        Side::Left => 3.0 * FRAC_PI_2 / 0.13,
    }
}

#[test]
fn knees_bend_as_the_leg_swings_forward() {
    assert!(near(knee_bend(0.0, 1.0), 0.9));
    assert!(near(knee_bend(PI, 1.0), 0.1));
    assert!(near(knee_bend(0.0, 0.0), 0.0));
    assert!(near(knee_bend(0.0, 0.5), 0.45));
    let p = walking(0.0, None);
    assert!(
        near(p.knees[0], 0.9) && near(p.knees[1], 0.1),
        "{:?}",
        p.knees
    );
}

#[test]
fn elbows_bend_more_on_the_forward_swing() {
    // Left arm forward at sin(phase) = -1, right arm at +1.
    assert!(near(elbow_bend(-FRAC_PI_2, 1.0, Side::Left), 0.67));
    assert!(near(elbow_bend(-FRAC_PI_2, 1.0, Side::Right), ELBOW_REST));
    assert!(near(elbow_bend(FRAC_PI_2, 1.0, Side::Right), 0.67));
    assert!(near(elbow_bend(FRAC_PI_2, 1.0, Side::Left), 0.32));
    assert!(near(elbow_bend(FRAC_PI_2, 0.0, Side::Right), 0.32));
    assert_eq!(side_index(Side::Left), 0);
    assert_eq!(side_index(Side::Right), 1);
}

#[test]
fn legs_take_turns_to_swing_and_to_carry() {
    assert!(near(swinging(0.0, Side::Left), 1.0));
    assert!(near(swinging(0.0, Side::Right), -1.0));
    assert!(near(swinging(PI, Side::Left), -1.0));
    assert!(near(swinging(PI, Side::Right), 1.0));
    assert!(near(swinging(FRAC_PI_2, Side::Right), 0.0));
}

#[test]
fn states_lean_and_look() {
    use AwarenessState as S;
    let leans = [
        (S::Routine, 0.0),
        (S::Suspicious, 0.08),
        (S::Investigating, 0.22),
        (S::Alerted, 0.12),
        (S::Pursuit, 0.12),
        (S::Searching, 0.22),
        (S::Guarded, 0.08),
        (S::Unconscious, 0.0),
        (S::Dead, 0.0),
    ];
    for (state, lean) in leans {
        assert!(near(state_lean(state), lean), "{state:?}");
    }
    let looking: Vec<S> = leans
        .iter()
        .map(|(s, _)| *s)
        .filter(|s| looks_at_noise(*s))
        .collect();
    assert_eq!(
        looking,
        [
            S::Suspicious,
            S::Investigating,
            S::Alerted,
            S::Pursuit,
            S::Searching
        ]
    );
}

#[test]
fn heads_turn_towards_the_noise_within_limits() {
    let eye = Vec3::new(0.0, 1.7, 0.0);
    let (yaw, pitch) = look_angles(eye, Quat::IDENTITY, Vec3::new(-1.0, 1.7, -1.0));
    assert!(near(yaw, PI / 4.0) && near(pitch, 0.0), "left: {yaw}");
    let (yaw, _) = look_angles(eye, Quat::IDENTITY, Vec3::new(1.0, 1.7, -1.0));
    assert!(near(yaw, -PI / 4.0));
    // Behind: clamped; up and down: clamped.
    let (yaw, _) = look_angles(eye, Quat::IDENTITY, Vec3::new(0.1, 1.7, 5.0));
    assert!(near(yaw, -HEAD_YAW_LIMIT));
    let (_, pitch) = look_angles(eye, Quat::IDENTITY, Vec3::new(0.0, 9.0, -1.0));
    assert!(near(pitch, HEAD_PITCH_LIMIT));
    let (_, pitch) = look_angles(eye, Quat::IDENTITY, Vec3::new(0.0, 1.2, -1.0));
    assert!(near(pitch, -0.5f32.atan2(1.0)));
    // The body's turn is taken off.
    let turned = Quat::from_rotation_y(FRAC_PI_2);
    let (yaw, _) = look_angles(eye, turned, Vec3::new(-1.0, 1.7, 0.0));
    assert!(near(yaw, 0.0), "{yaw}");
    assert_eq!(look_angles(eye, Quat::IDENTITY, eye + Vec3::Y), (0.0, 0.0));
}

#[test]
fn suspicious_guards_peer_at_the_noise() {
    let p = pose(&PoseInput {
        state: AwarenessState::Investigating,
        look_at: Some((0.5, -0.2)),
        ..input()
    });
    assert!(near(p.lean, 0.22) && near(p.nod, 0.15 + HEAD_FORWARD));
    let want = Quat::from_rotation_y(0.5) * Quat::from_rotation_x(-0.2);
    assert!(p.head.unwrap().abs_diff_eq(want, 1e-6));
    // Walking halves the lean and stops the peering nod.
    let walking = pose(&PoseInput {
        state: AwarenessState::Investigating,
        stride: 1.0,
        ..input()
    });
    assert!(near(walking.lean, 0.11) && near(walking.nod, HEAD_FORWARD));
    assert_eq!(walking.head, None);
    // A routine guard keeps its idle glance.
    let routine = pose(&PoseInput {
        look_at: Some((0.5, 0.0)),
        ..input()
    });
    assert_eq!(routine.head, None);
    assert!(near(routine.lean, 0.0) && near(routine.nod, HEAD_FORWARD));
    let carried = pose(&PoseInput {
        state: AwarenessState::Suspicious,
        look_at: Some((0.5, 0.0)),
        carried: true,
        ..input()
    });
    assert_eq!(carried.head, None);
}

#[test]
fn bored_guards_glance_about_now_and_then() {
    // Mostly ahead: a cube keeps the head near the middle.
    assert!(near(glance(0.0, 0.0), 0.0));
    let peak = FRAC_PI_2 / 0.17;
    assert!(near(glance(peak, 0.0), GLANCE));
    assert!(near(glance(3.0 * peak, 0.0), -GLANCE));
    let small = glance(0.3 * peak, 0.0);
    assert!(small > 0.0 && small < 0.15 * GLANCE, "{small}");
    // A standing bored guard glances fully, a walking one a little, a
    // half bored one half as far, an alert one not at all.
    let standing = pose(&PoseInput {
        time: peak,
        ..input()
    });
    assert!(near(standing.glance, GLANCE));
    let walking = pose(&PoseInput {
        time: peak,
        stride: 1.0,
        ..input()
    });
    assert!(near(walking.glance, 0.3 * GLANCE));
    let half = pose(&PoseInput {
        time: peak,
        bored: 0.5,
        ..input()
    });
    assert!(near(half.glance, 0.5 * GLANCE));
    let alert = pose(&PoseInput {
        time: peak,
        bored: 0.0,
        ..input()
    });
    assert!(near(alert.glance, 0.0));
}

#[test]
fn only_routine_guards_on_their_own_feet_get_bored() {
    use AwarenessState::{
        Alerted, Dead, Guarded, Investigating, Pursuit, Routine, Searching, Suspicious, Unconscious,
    };
    assert!(near(boredom(Routine, false), 1.0));
    assert!(near(boredom(Routine, true), 0.0));
    for state in [
        Suspicious,
        Investigating,
        Alerted,
        Pursuit,
        Searching,
        Guarded,
        Unconscious,
        Dead,
    ] {
        for carried in [false, true] {
            assert!(near(boredom(state, carried), 0.0), "{state:?}");
        }
    }
}

#[test]
fn a_fading_glance_never_turns_the_head_past_its_limit() {
    // A guard who looks hard to one side while his glance fades out keeps
    // the whole head turn within the limit.
    let peak = FRAC_PI_2 / 0.17;
    for side in [1.0, -1.0] {
        let p = pose(&PoseInput {
            time: peak,
            bored: 1.0,
            state: AwarenessState::Investigating,
            look_at: Some((side * HEAD_YAW_LIMIT, 0.0)),
            ..input()
        });
        assert!(p.head.is_some());
        let total = side * HEAD_YAW_LIMIT + p.glance;
        assert!(total.abs() <= HEAD_YAW_LIMIT + 1e-6, "{total}");
    }
    // Looking straight ahead leaves the glance alone.
    let ahead = pose(&PoseInput {
        time: peak,
        bored: 1.0,
        state: AwarenessState::Investigating,
        look_at: Some((0.0, 0.0)),
        ..input()
    });
    assert!(near(ahead.glance, GLANCE));
}

#[test]
fn easing_moves_at_most_one_step() {
    assert!(near(ease_towards(1.0, 0.0, 0.25), 0.75));
    assert!(near(ease_towards(0.0, 1.0, 0.25), 0.25));
    // Close to the target, it lands there and stays.
    assert!(near(ease_towards(0.9, 1.0, 0.25), 1.0));
    assert!(near(ease_towards(1.0, 1.0, 0.25), 1.0));
}

#[test]
fn standing_guards_breathe_and_rest_on_one_leg() {
    let t = 0.7;
    let p = pose(&PoseInput {
        time: t,
        seed: 0.3,
        ..input()
    });
    assert!(near(p.breath, (t * 1.7 + 0.3).sin()));
    // The weight changes legs smoothly and holds in between.
    assert!(near(weight_leg(resting_on(Side::Right), 0.0), 1.0));
    assert!(near(weight_leg(resting_on(Side::Left), 0.0), -1.0));
    assert!(near(weight_leg(0.0, 0.0), 0.0));
    let w = weight_leg(t, 0.3);
    assert!(near(p.shift, REST_SHIFT * w), "{}", p.shift);
    assert!(near(p.roll, p.shift * ROLL_PER_SHIFT));
    assert!(near(p.tilt, -0.8 * p.roll));
    // On the right leg: the hips move right and the left hip drops; the
    // chest rolls back the other way; the left knee eases.
    let right = pose(&PoseInput {
        time: resting_on(Side::Right),
        ..input()
    });
    assert!(near(right.shift, REST_SHIFT));
    assert!(right.roll > 0.0 && right.tilt < 0.0);
    assert!(near(right.knees[0], 0.12) && near(right.knees[1], 0.0));
    let left = pose(&PoseInput {
        time: resting_on(Side::Left),
        ..input()
    });
    assert!(near(left.shift, -REST_SHIFT));
    assert!(near(left.knees[1], 0.12) && near(left.knees[0], 0.0));
    // The legs turn back so the feet stay planted under the shifted hips.
    let plant = -(right.roll + right.shift / LEG_LENGTH);
    let carrying = right.legs[1];
    assert!(carrying.abs_diff_eq(Quat::from_rotation_z(plant), 1e-6));
    let foot = Quat::from_rotation_z(right.roll) * carrying * Vec3::NEG_Y * LEG_LENGTH;
    assert!(
        (foot.x + right.shift).abs() < 1e-3,
        "foot moves {}",
        foot.x + right.shift
    );
    // The free leg eases forward and out.
    let free = right.legs[0] * Vec3::NEG_Y;
    let planted = right.legs[1] * Vec3::NEG_Y;
    assert!(
        free.z < planted.z - 0.05 && free.x < planted.x - 0.03,
        "{free}"
    );
    // Walking, the weight is on the feet that walk.
    let walking = pose(&PoseInput {
        time: t,
        stride: 1.0,
        phase: FRAC_PI_2,
        ..input()
    });
    assert!(near(walking.shift, 0.0));
    assert!(near(p.elbows[0], ELBOW_REST));
    let s = chest_scale(1.0);
    assert!(s.abs_diff_eq(Vec3::new(1.01, 1.012, 1.02), 1e-6));
    assert_eq!(chest_scale(0.0), Vec3::ONE);
}

#[test]
fn arms_hang_forward_and_out_and_the_head_forward() {
    let p = pose(&input());
    assert!(near(p.arms_forward, ARMS_FORWARD));
    assert!(near(p.arms_out, ARMS_OUT));
    assert!(near(p.nod, HEAD_FORWARD));
}

#[test]
fn walkers_sway_over_the_planted_foot_and_twist() {
    // Phase 0: the right foot carries, the hips sway right.
    let p = walking(0.0, None);
    assert!(near(p.shift, SWAY) && near(p.lift, 0.0));
    assert!(near(walking(PI, None).shift, -SWAY));
    // Right arm forward (sin > 0): right shoulder forward.
    let p = walking(FRAC_PI_2, None);
    assert!(near(p.twist, TWIST));
    let shoulder = Quat::from_rotation_y(p.twist) * Vec3::X;
    assert!(shoulder.z < 0.0);
    assert!(near(walking(-FRAC_PI_2, None).twist, -TWIST));
    // Standing still, no twist.
    assert!(near(pose(&input()).twist, 0.0));
}

#[test]
fn a_peg_leg_limps_stiff_round_and_with_a_lurch() {
    for side in Side::BOTH {
        let i = side_index(side);
        let other = 1 - i;
        // In the middle of the peg's swing its knee barely bends and the
        // peg swings out round.
        let swing_phase = if side == Side::Left { 0.0 } else { PI };
        let p = walking(swing_phase, Some(side));
        let normal = walking(swing_phase, None);
        assert!(near(p.knees[i], normal.knees[i] * PEG_KNEE));
        assert!(near(p.knees[other], normal.knees[other]));
        let out = p.legs[i] * Vec3::NEG_Y;
        let plain = normal.legs[i] * Vec3::NEG_Y;
        assert!(
            (out.x - plain.x) * side.sign() > 0.08,
            "{side:?}: {out} {plain}"
        );
        // On the peg the body rises and lurches over it.
        let stance = walking(swing_phase + PI, Some(side));
        let plain_stance = walking(swing_phase + PI, None);
        assert!(near(stance.lift, PEG_VAULT));
        assert!(near(
            stance.shift - plain_stance.shift,
            PEG_LURCH * side.sign()
        ));
        // On the good leg: no lift, no lurch.
        assert!(near(p.lift, 0.0));
        assert!(near(p.shift, normal.shift));
    }
}

#[test]
fn knocked_out_guards_go_slack_and_carried_ones_fold() {
    let p = pose(&PoseInput {
        slump: 1.0,
        stride: 1.0,
        time: 2.0,
        state: AwarenessState::Unconscious,
        look_at: Some((1.0, 0.0)),
        peg: Some(Side::Left),
        ..input()
    });
    assert!(near(p.breath, 0.0) && near(p.shift, 0.0) && near(p.lean, 0.0));
    assert!(near(p.lift, 0.0) && near(p.twist, 0.0) && near(p.glance, 0.0));
    assert!(near(p.knees[0], 0.35) && near(p.knees[1], 0.35));
    assert!(near(p.elbows[0], ELBOW_REST + 0.5) && near(p.elbows[1], ELBOW_REST + 0.5));
    assert!(near(p.arms_out, 0.5) && near(p.nod, 0.6) && near(p.arms_forward, 0.0));
    assert_eq!(p.head, None);
    assert!(near(p.hip_fold, 0.0));
    for leg in p.legs {
        assert!(leg.abs_diff_eq(Quat::IDENTITY, 1e-6));
    }
    let carried = pose(&PoseInput {
        slump: 1.0,
        carried: true,
        ..input()
    });
    assert!(near(carried.hip_fold, CARRIED_FOLD));
}

#[test]
fn leaning_turns_points_about_the_waist() {
    let head = Vec3::new(0.0, 1.5, 0.0);
    assert_eq!(leaned(head, 1.0, 0.0), head);
    let forward = leaned(head, 1.0, FRAC_PI_2);
    assert!(
        forward.abs_diff_eq(Vec3::new(0.0, 1.0, -0.5), 1e-6),
        "{forward}"
    );
    let small = leaned(Vec3::new(0.2, 1.4, 0.0), 1.0, 0.2);
    assert!(small.z < 0.0 && near(small.x, 0.2));
}

#[test]
fn the_shoulders_turn_with_the_chest() {
    let mut p = walking(FRAC_PI_2, None);
    p.lean = 0.2;
    p.tilt = 0.05;
    let turn = upper_body(&p);
    let want =
        Quat::from_rotation_x(-0.2) * Quat::from_rotation_y(p.twist) * Quat::from_rotation_z(0.05);
    assert!(turn.abs_diff_eq(want, 1e-6));
    // A point of the chest at the shoulder and the arm pivot there move
    // together: both turn about the waist by the same turn.
    let waist = 0.98;
    let shoulder = Vec3::new(0.23, 1.42, 0.0);
    let chest_point = Vec3::new(0.0, waist, 0.0) + turn * (shoulder - Vec3::new(0.0, waist, 0.0));
    assert!(about_waist(shoulder, waist, turn).abs_diff_eq(chest_point, 1e-6));
    // Twisted right-shoulder-forward, the right shoulder comes forward.
    let twisted = about_waist(shoulder, waist, Quat::from_rotation_y(0.1));
    assert!(twisted.z < -0.02, "{twisted}");
    assert_eq!(about_waist(shoulder, waist, Quat::IDENTITY), shoulder);
}

#[test]
fn the_body_rolls_about_the_hips_not_the_feet() {
    let p = Pose {
        shift: 0.02,
        roll: 0.03,
        lift: 0.01,
        ..pose(&input())
    };
    let hip = 0.9;
    let (offset, turn) = body_sway(&p, hip);
    assert!(turn.abs_diff_eq(Quat::from_rotation_z(0.03), 1e-6));
    // The middle of the hips moves only by the shift and the lift.
    let hips = offset + turn * (Vec3::Y * hip);
    assert!(
        hips.abs_diff_eq(Vec3::new(0.02, hip + 0.01, 0.0), 1e-6),
        "{hips}"
    );
    let still = pose(&input());
    let (offset, turn) = body_sway(
        &Pose {
            shift: 0.0,
            roll: 0.0,
            lift: 0.0,
            ..still
        },
        hip,
    );
    assert_eq!(offset, Vec3::ZERO);
    assert_eq!(turn, Quat::IDENTITY);
}

#[test]
fn the_weapon_arm_rises_shows_the_contact_and_follows_through() {
    // Down, half up (eased) and up, with no blow following through.
    assert_eq!(weapon_arm(0.0, 0.0).weight, 0.0);
    assert!((weapon_arm(0.5, 0.0).weight - 0.5).abs() < 1e-6);
    // Eased: a quarter of the way up shows 0.15625 of the raised arm.
    assert!((weapon_arm(0.25, 0.0).weight - 0.156_25).abs() < 1e-6);
    let up = weapon_arm(1.0, 0.0);
    assert_eq!(
        up,
        WeaponArm {
            weight: 1.0,
            shoulder: ARM_RAISED,
            elbow: ELBOW_RAISED,
            across: 0.0,
        }
    );
    // The frame the blow lands: the contact pose, whatever the arm was.
    let contact = WeaponArm {
        weight: 1.0,
        shoulder: ARM_CONTACT,
        elbow: ELBOW_CONTACT,
        across: 0.0,
    };
    assert_eq!(weapon_arm(0.0, 1.0), contact);
    // Half through the follow-through, half of it is left over the walk.
    assert_eq!(
        weapon_arm(1.0, 0.5),
        WeaponArm {
            weight: 0.5,
            ..contact
        }
    );
    // Raised, the upper arm points up and the hand is cocked back; at the
    // contact it points ahead at chest height.
    let points = |a: f32| Quat::from_rotation_x(a) * Vec3::NEG_Y;
    assert!(points(ARM_RAISED).y > 0.75, "{}", points(ARM_RAISED));
    assert!(points(ARM_RAISED + ELBOW_RAISED).z > 0.6);
    assert!(points(ARM_CONTACT + ELBOW_CONTACT).z < -0.99);
}

#[test]
fn a_flinch_jolts_the_chest_and_head_back_and_lifts_the_arms() {
    let rest = pose(&input());
    let full = pose(&PoseInput {
        flinch: 1.0,
        ..input()
    });
    assert!(near(full.lean, rest.lean - FLINCH_LEAN));
    assert!(near(full.nod, rest.nod - FLINCH_NOD));
    assert!(near(full.arms_out, rest.arms_out + FLINCH_ARMS));
    // Nothing else moves.
    assert_eq!(
        Pose {
            lean: rest.lean,
            nod: rest.nod,
            arms_out: rest.arms_out,
            ..full
        },
        rest
    );
    // Half a flinch, half the jolt.
    let half = pose(&PoseInput {
        flinch: 0.5,
        ..input()
    });
    assert!(near(half.lean, rest.lean - 0.5 * FLINCH_LEAN));
    // A body lying down does not flinch.
    let down = PoseInput {
        slump: 1.0,
        ..input()
    };
    assert_eq!(
        pose(&PoseInput {
            flinch: 1.0,
            ..down
        }),
        pose(&down)
    );
}

/// An armed guard in pursuit, `drawn` of the way, at a time his weight
/// would rest on his right leg.
fn armed(drawn: f32, phase: Option<(fight::FightPhase, f32)>) -> Pose {
    pose(&PoseInput {
        state: AwarenessState::Pursuit,
        time: resting_on(Side::Right),
        fight: FightInput {
            weapon: fight::Weapon::Sword,
            drawn,
            phase,
            parry: 0.0,
        },
        ..input()
    })
}

#[test]
fn an_armed_guard_stands_square_with_his_weapon_up() {
    use arm::{READY, STAGGER, SWORD_KEYS};
    let p = armed(1.0, None);
    assert!(near(p.weapon.weight, 1.0) && near(p.weapon.shoulder, READY.shoulder));
    assert!(near(p.weapon.elbow, READY.elbow) && near(p.weapon.across, READY.across));
    let blade = p.blade.unwrap();
    assert!(blade.in_hand && near(blade.angle, READY.blade));
    // Square on his feet: no rest shift onto the right leg.
    assert!(near(p.shift, 0.0) && near(p.knees[0], 0.0), "{}", p.shift);
    assert!(near(p.lean, 0.12 + READY.lean) && near(p.twist, READY.twist));
    // Half way to the hilt, half the key's twist and lean, half the shift.
    let reaching = armed(0.25, None);
    assert!(near(reaching.weapon.weight, 0.5));
    assert!(near(reaching.twist, 0.5 * SWORD_KEYS.hilt.twist));
    assert!(near(reaching.lean, 0.12 + 0.5 * SWORD_KEYS.hilt.lean));
    assert!(near(reaching.shift, 0.5 * REST_SHIFT), "{}", reaching.shift);
    assert!(!reaching.blade.unwrap().in_hand);
    // Staggered, the chest leans back.
    let staggered = armed(1.0, Some((fight::FightPhase::Stagger, 0.3)));
    assert!(near(staggered.lean, 0.12 + STAGGER.lean));
    assert!(staggered.lean < -0.1);
    // A wound at the contact does not jolt him; in the wind-up it does.
    let wounded = |phase| {
        let calm = armed(1.0, Some(phase));
        let hurt = pose(&PoseInput {
            state: AwarenessState::Pursuit,
            time: resting_on(Side::Right),
            flinch: 1.0,
            fight: FightInput {
                weapon: fight::Weapon::Sword,
                drawn: 1.0,
                phase: Some(phase),
                parry: 0.0,
            },
            ..input()
        });
        calm.lean - hurt.lean
    };
    assert!(near(wounded((fight::FightPhase::Strike, 1.0)), 0.0));
    assert!(near(wounded((fight::FightPhase::WindUp, 0.5)), FLINCH_LEAN));
    // Without a weapon, or with it on the belt, nothing changes.
    for p in [armed(0.0, None), pose(&input())] {
        assert_eq!(p.blade, None);
        assert_eq!(p.weapon, WeaponArm::default());
    }
}
