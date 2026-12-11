// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard poses on top of the walking swing: knees and elbows in the walk
//! cycle, breathing and weight shift while standing, the head turned
//! towards the last noise, a lean while investigating, the slack limbs of
//! an unconscious guard and the fold of a carried one.
//!
//! Everything here is a pure function of a [`PoseInput`]; [`super::rig`]
//! applies the result to the joints every frame.

use super::Side;
use bevy::math::{Quat, Vec3};
use rr_core::ai::AwarenessState;

/// Largest head turn to either side, in radians.
pub const HEAD_YAW_LIMIT: f32 = 1.2;
/// Largest head tilt up or down, in radians.
pub const HEAD_PITCH_LIMIT: f32 = 0.5;
/// How far a carried guard folds at the hips, in radians.
pub const CARRIED_FOLD: f32 = 1.4;

/// What a guard is doing, for its pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseInput {
    /// Walk cycle phase in radians.
    pub phase: f32,
    /// Stride, 0 standing to 1 full stride.
    pub stride: f32,
    /// Slump, 0 standing to 1 lying down.
    pub slump: f32,
    /// Seconds since the start, for breathing and weight shift.
    pub time: f32,
    /// A per-guard offset so guards do not breathe in step.
    pub seed: f32,
    /// What the guard is up to.
    pub state: AwarenessState,
    /// Being carried by the player.
    pub carried: bool,
    /// Head yaw and pitch towards the last noise, if it has one.
    pub look_at: Option<(f32, f32)>,
}

/// Joint angles to apply on top of the walking swing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Forward lean of the chest (and with it head and arms), in radians.
    pub lean: f32,
    /// Head turn that replaces the idle glance, if any.
    pub head: Option<Quat>,
    /// Extra downward tilt of the head, in radians.
    pub nod: f32,
    /// Breathing, -1 (out) to 1 (in).
    pub breath: f32,
    /// Sideways weight shift of the body, in metres.
    pub shift: f32,
    /// Knee bend (left, right) in radians; the foot goes back.
    pub knees: [f32; 2],
    /// Elbow bend (left, right) in radians; the hand comes forward.
    pub elbows: [f32; 2],
    /// Arms swung out from the sides, in radians.
    pub arms_out: f32,
    /// Fold at the hips, legs forward, in radians.
    pub hip_fold: f32,
}

/// Index of a side in the `[left, right]` arrays of a [`Pose`].
pub fn side_index(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

/// Knee bend of the left leg in the walk cycle: most while the leg swings
/// forward. The right leg is half a cycle later.
pub fn knee_bend(phase: f32, stride: f32) -> f32 {
    stride * (0.1 + 0.8 * phase.cos().max(0.0))
}

/// Elbow bend of an arm in the walk cycle: relaxed, and more while the arm
/// swings forward.
pub fn elbow_bend(phase: f32, stride: f32, side: Side) -> f32 {
    // The left arm swings forward while sin(phase) is negative.
    0.22 + 0.35 * stride * (side.sign() * phase.sin()).max(0.0)
}

/// Forward lean for an awareness state while standing.
pub fn state_lean(state: AwarenessState) -> f32 {
    match state {
        AwarenessState::Investigating | AwarenessState::Searching => 0.22,
        AwarenessState::Alerted | AwarenessState::Pursuit => 0.12,
        AwarenessState::Suspicious | AwarenessState::Guarded => 0.08,
        AwarenessState::Routine | AwarenessState::Unconscious | AwarenessState::Dead => 0.0,
    }
}

/// True when a guard in `state` turns its head towards the last noise.
pub fn looks_at_noise(state: AwarenessState) -> bool {
    matches!(
        state,
        AwarenessState::Suspicious
            | AwarenessState::Investigating
            | AwarenessState::Searching
            | AwarenessState::Alerted
            | AwarenessState::Pursuit
    )
}

/// Head yaw and pitch (clamped) that look from `eye` at `target`, for a
/// body turned by `body` that faces -Z. Positive yaw turns left,
/// positive pitch looks up.
pub fn look_angles(eye: Vec3, body: Quat, target: Vec3) -> (f32, f32) {
    let local = body.inverse() * (target - eye);
    let flat = local.x.hypot(local.z);
    if flat < 1e-4 {
        return (0.0, 0.0);
    }
    let yaw = (-local.x).atan2(-local.z);
    let pitch = local.y.atan2(flat);
    (
        yaw.clamp(-HEAD_YAW_LIMIT, HEAD_YAW_LIMIT),
        pitch.clamp(-HEAD_PITCH_LIMIT, HEAD_PITCH_LIMIT),
    )
}

/// The pose for an input.
pub fn pose(input: &PoseInput) -> Pose {
    let awake = 1.0 - input.slump;
    let still = 1.0 - input.stride;
    let s = input.stride * awake;
    let (lk, rk) = (
        knee_bend(input.phase, s),
        knee_bend(input.phase + std::f32::consts::PI, s),
    );
    let limp = input.slump;
    let peering = matches!(
        input.state,
        AwarenessState::Investigating | AwarenessState::Searching
    );
    Pose {
        lean: state_lean(input.state) * (1.0 - 0.5 * input.stride) * awake,
        head: input
            .look_at
            .filter(|_| looks_at_noise(input.state) && !input.carried)
            .map(|(yaw, pitch)| Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)),
        nod: limp * 0.6 + if peering { 0.15 * still } else { 0.0 },
        breath: (input.time * 1.7 + input.seed).sin() * awake,
        shift: 0.02 * (input.time * 0.37 + input.seed * 1.3).sin() * still * awake,
        knees: [lk + limp * 0.35, rk + limp * 0.35],
        elbows: [
            elbow_bend(input.phase, s, Side::Left) + limp * 0.5,
            elbow_bend(input.phase, s, Side::Right) + limp * 0.5,
        ],
        arms_out: limp * 0.5,
        hip_fold: if input.carried { CARRIED_FOLD } else { 0.0 },
    }
}

/// Where a point at `rest` goes when the body leans forward by `lean`
/// about the waist at height `waist`.
pub fn leaned(rest: Vec3, waist: f32, lean: f32) -> Vec3 {
    let w = Vec3::new(0.0, waist, 0.0);
    w + Quat::from_rotation_x(-lean) * (rest - w)
}

/// Scale of the chest for a breath (-1 to 1).
pub fn chest_scale(breath: f32) -> Vec3 {
    Vec3::new(
        1.0 + 0.006 * breath,
        1.0 + 0.01 * breath,
        1.0 + 0.014 * breath,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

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
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn knees_bend_as_the_leg_swings_forward() {
        assert!(near(knee_bend(0.0, 1.0), 0.9));
        assert!(near(knee_bend(PI, 1.0), 0.1));
        assert!(near(knee_bend(0.0, 0.0), 0.0));
        assert!(near(knee_bend(0.0, 0.5), 0.45));
        let p = pose(&PoseInput {
            stride: 1.0,
            ..input()
        });
        assert!(
            near(p.knees[0], 0.9) && near(p.knees[1], 0.1),
            "{:?}",
            p.knees
        );
    }

    #[test]
    fn elbows_bend_more_on_the_forward_swing() {
        // Left arm forward at sin(phase) = -1, right arm at +1.
        assert!(near(elbow_bend(-FRAC_PI_2, 1.0, Side::Left), 0.57));
        assert!(near(elbow_bend(-FRAC_PI_2, 1.0, Side::Right), 0.22));
        assert!(near(elbow_bend(FRAC_PI_2, 1.0, Side::Right), 0.57));
        assert!(near(elbow_bend(FRAC_PI_2, 1.0, Side::Left), 0.22));
        assert!(near(elbow_bend(FRAC_PI_2, 0.0, Side::Right), 0.22));
        assert_eq!(side_index(Side::Left), 0);
        assert_eq!(side_index(Side::Right), 1);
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
        assert!(near(p.lean, 0.22) && near(p.nod, 0.15));
        let want = Quat::from_rotation_y(0.5) * Quat::from_rotation_x(-0.2);
        assert!(p.head.unwrap().abs_diff_eq(want, 1e-6));
        // Walking halves the lean and stops the peering nod.
        let walking = pose(&PoseInput {
            state: AwarenessState::Investigating,
            stride: 1.0,
            ..input()
        });
        assert!(near(walking.lean, 0.11) && near(walking.nod, 0.0));
        assert_eq!(walking.head, None);
        // A routine guard keeps its idle glance.
        let routine = pose(&PoseInput {
            look_at: Some((0.5, 0.0)),
            ..input()
        });
        assert_eq!(routine.head, None);
        assert!(near(routine.lean, 0.0) && near(routine.nod, 0.0));
        let carried = pose(&PoseInput {
            state: AwarenessState::Suspicious,
            look_at: Some((0.5, 0.0)),
            carried: true,
            ..input()
        });
        assert_eq!(carried.head, None);
    }

    #[test]
    fn standing_guards_breathe_and_shift_their_weight() {
        let t = 0.7;
        let p = pose(&PoseInput {
            time: t,
            seed: 0.3,
            ..input()
        });
        assert!(near(p.breath, (t * 1.7 + 0.3).sin()));
        assert!(near(p.shift, 0.02 * (t * 0.37 + 0.39).sin()));
        let walking = pose(&PoseInput {
            time: t,
            stride: 1.0,
            ..input()
        });
        assert!(near(walking.shift, 0.0));
        assert!(near(p.knees[0], 0.0) && near(p.elbows[0], 0.22));
        let s = chest_scale(1.0);
        assert!(s.abs_diff_eq(Vec3::new(1.006, 1.01, 1.014), 1e-6));
        assert_eq!(chest_scale(0.0), Vec3::ONE);
    }

    #[test]
    fn knocked_out_guards_go_slack_and_carried_ones_fold() {
        let p = pose(&PoseInput {
            slump: 1.0,
            stride: 1.0,
            time: 2.0,
            state: AwarenessState::Unconscious,
            look_at: Some((1.0, 0.0)),
            ..input()
        });
        assert!(near(p.breath, 0.0) && near(p.shift, 0.0) && near(p.lean, 0.0));
        assert!(near(p.knees[0], 0.35) && near(p.knees[1], 0.35));
        assert!(near(p.elbows[0], 0.72) && near(p.elbows[1], 0.72));
        assert!(near(p.arms_out, 0.5) && near(p.nod, 0.6));
        assert_eq!(p.head, None);
        assert!(near(p.hip_fold, 0.0));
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
}
