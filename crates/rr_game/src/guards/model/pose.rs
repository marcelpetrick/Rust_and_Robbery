// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard poses on top of the walking swing: knees and elbows in the walk
//! cycle, a torso that twists against the arms and sways over the planted
//! foot, the limp of a peg leg, breathing, the weight resting on one leg
//! and idle glances while standing, the head turned towards the last
//! noise, a lean while investigating, the slack limbs of an unconscious
//! guard and the fold of a carried one.
//!
//! In the walk cycle (see [`super::swing`]) the left leg swings through at
//! phase 0 while the right foot carries the weight; half a cycle later the
//! legs change roles.
//!
//! Everything here is a pure function of a [`PoseInput`]; [`super::rig`]
//! applies the result to the joints every frame.

pub mod arm;
pub mod fight;

use super::Side;
use super::shape::smoothstep;
use arm::{BladePose, FightInput, fight_arm};
use bevy::math::{Quat, Vec3};
use rr_core::ai::AwarenessState;

/// Largest head turn to either side, in radians.
pub const HEAD_YAW_LIMIT: f32 = 1.2;
/// Largest head tilt up or down, in radians.
pub const HEAD_PITCH_LIMIT: f32 = 0.5;
/// How far a carried guard folds at the hips, in radians.
pub const CARRIED_FOLD: f32 = 1.4;
/// Share of the normal knee bend left to the knee above a peg: the strap
/// and the cup keep it nearly straight.
pub const PEG_KNEE: f32 = 0.3;
/// How far a peg swings out to the side while it comes forward, in
/// radians: it cannot bend, so it goes round.
pub const PEG_SWING_OUT: f32 = 0.1;
/// How far the body rises as it vaults over the stiff peg, in metres.
pub const PEG_VAULT: f32 = 0.018;
/// Sideways sway of the hips over the planted foot, in metres.
pub const SWAY: f32 = 0.012;
/// Extra lurch towards the peg while it carries the weight, in metres.
pub const PEG_LURCH: f32 = 0.016;
/// Twist of the chest against the hips at a full stride, in radians.
pub const TWIST: f32 = 0.09;
/// How far the hips move over the leg that carries the weight while
/// standing, in metres.
pub const REST_SHIFT: f32 = 0.025;
/// Body roll per metre of sideways shift: the hip over the free leg drops.
pub const ROLL_PER_SHIFT: f32 = 1.5;
/// Height of the hips the legs turn about to keep the feet planted, in
/// metres (a 1.8 m body).
pub const LEG_LENGTH: f32 = 0.9;
/// The head carried a little forward and down, in radians.
pub const HEAD_FORWARD: f32 = 0.08;
/// The neck carried a little forward of the shoulders, in metres (a 1.8 m
/// body).
pub const NECK_FORWARD: f32 = 0.012;
/// Widest idle glance to either side, in radians.
pub const GLANCE: f32 = 0.45;
/// How fast the idle glance fades in or out, per second: a guard who
/// turns alert brings his head round in about 0.4 s.
pub const GLANCE_FADE: f32 = 2.5;
/// Elbow bend of a relaxed arm, in radians.
pub const ELBOW_REST: f32 = 0.32;
/// Arms hang a little forward of the body, in radians.
pub const ARMS_FORWARD: f32 = 0.07;
/// Arms hang a little out from the sides, clear of the skirt, in radians.
pub const ARMS_OUT: f32 = 0.035;

/// Forward swing at the shoulder of the weapon arm raised before a blow,
/// in radians: the upper arm up and a little ahead of the head.
pub const ARM_RAISED: f32 = 2.5;
/// Elbow bend of the raised weapon arm, in radians: the hand cocked back
/// behind the head.
pub const ELBOW_RAISED: f32 = 1.4;
/// Forward swing at the shoulder of the weapon arm at the contact of a
/// blow, in radians: stretched out ahead at chest height.
pub const ARM_CONTACT: f32 = 1.35;
/// Elbow bend of the weapon arm at the contact of a blow, in radians:
/// nearly straight.
pub const ELBOW_CONTACT: f32 = 0.15;

/// How far a full flinch jolts the chest back, in radians.
pub const FLINCH_LEAN: f32 = 0.25;
/// How far a full flinch tips the head back, in radians.
pub const FLINCH_NOD: f32 = 0.3;
/// How far a full flinch lifts the arms out from the sides, in radians.
pub const FLINCH_ARMS: f32 = 0.15;

/// The weapon arm (the right one) laid over the walking arm.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeaponArm {
    /// How much of the walking arm it replaces, 0 none to 1 all.
    pub weight: f32,
    /// Forward swing at the shoulder, in radians.
    pub shoulder: f32,
    /// Elbow bend, in radians.
    pub elbow: f32,
    /// Turn of the raised upper arm across the body, towards his left,
    /// in radians.
    pub across: f32,
}

/// The weapon arm of a guard whose arm is `raised` (0 down to 1 up) and
/// whose last blow has `follow` of its follow-through left (1 on the
/// frame the blow lands, 0 once it is over). While the blow follows
/// through, the arm comes down from the contact pose to rest; otherwise it
/// eases up towards the raised pose.
pub fn weapon_arm(raised: f32, follow: f32) -> WeaponArm {
    if follow > 0.0 {
        WeaponArm {
            weight: follow.min(1.0),
            shoulder: ARM_CONTACT,
            elbow: ELBOW_CONTACT,
            across: 0.0,
        }
    } else {
        WeaponArm {
            weight: smoothstep(0.0, 1.0, raised),
            shoulder: ARM_RAISED,
            elbow: ELBOW_RAISED,
            across: 0.0,
        }
    }
}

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
    /// The leg that is a wooden peg, if any.
    pub peg: Option<Side>,
    /// How bored the guard is, 0 alert to 1 idle (eased): scales the
    /// idle glance.
    pub bored: f32,
    /// The flinch of a fresh wound, 0 none to 1 full (see
    /// [`crate::flinch`]).
    pub flinch: f32,
    /// His weapon, how far it is drawn, his blow and his parry.
    pub fight: FightInput,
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
    /// Roll of the whole body about the forward axis, in radians
    /// (positive lifts the right hip).
    pub roll: f32,
    /// Extra lift of the body, in metres (vaulting over a peg).
    pub lift: f32,
    /// Twist of the chest about the spine, in radians (positive brings
    /// the right shoulder forward).
    pub twist: f32,
    /// Roll of the chest against the hips, in radians.
    pub tilt: f32,
    /// Idle glance of the head to the left (positive) or right, in radians.
    pub glance: f32,
    /// Extra turn of each leg (left, right) at the hip, on top of the
    /// walking swing: keeps the feet planted under a shifted body, eases
    /// the free leg and swings a peg round.
    pub legs: [Quat; 2],
    /// Arms carried forward of the body, in radians.
    pub arms_forward: f32,
    /// Knee bend (left, right) in radians; the foot goes back.
    pub knees: [f32; 2],
    /// Elbow bend (left, right) in radians; the hand comes forward.
    pub elbows: [f32; 2],
    /// Arms swung out from the sides, in radians.
    pub arms_out: f32,
    /// Fold at the hips, legs forward, in radians.
    pub hip_fold: f32,
    /// The weapon arm: drawn, swung or parrying, or (without a weapon in
    /// hand) raised for a blow or following one through.
    pub weapon: WeaponArm,
    /// The weapon of an armed guard who is drawing or holding it.
    pub blade: Option<BladePose>,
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
    ELBOW_REST + 0.35 * stride * (side.sign() * phase.sin()).max(0.0)
}

/// How far `side`'s leg is through its swing at `phase`: 1 in the middle
/// of its swing, -1 in the middle of its stance (carrying the weight).
pub fn swinging(phase: f32, side: Side) -> f32 {
    match side {
        Side::Left => phase.cos(),
        Side::Right => -phase.cos(),
    }
}

/// Which leg carries a standing guard's weight: -1 the left, 1 the right,
/// changing over smoothly every twenty-odd seconds.
pub fn weight_leg(time: f32, seed: f32) -> f32 {
    2.0 * smoothstep(-0.5, 0.5, (time * 0.13 + seed).sin()) - 1.0
}

/// Idle glance of a bored guard, in radians: mostly ahead, now and then a
/// slow look to one side.
pub fn glance(time: f32, seed: f32) -> f32 {
    GLANCE * (time * 0.17 + seed * 1.7).sin().powi(3)
}

/// How bored a guard in `state` is about to be: 1 for a routine guard
/// on his own feet, 0 for any other. The eased boredom moves towards it.
pub fn boredom(state: AwarenessState, carried: bool) -> f32 {
    if matches!(state, AwarenessState::Routine) && !carried {
        1.0
    } else {
        0.0
    }
}

/// `value` moved towards `target` by at most `step`.
pub fn ease_towards(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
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
    let phase = input.phase;
    let is_peg = |side: Side| input.peg == Some(side);
    let stiff = |side: Side| if is_peg(side) { PEG_KNEE } else { 1.0 };
    let limp = input.slump;
    let peering = matches!(
        input.state,
        AwarenessState::Investigating | AwarenessState::Searching
    );
    // With the weapon up he stands square, and its key turns the chest.
    let arm = fight_arm(&input.fight);
    let up = arm.map_or(0.0, |a| a.weight);
    let (key_lean, key_twist) = arm.map_or((0.0, 0.0), |a| (a.key.lean * up, a.key.twist * up));
    // Standing, the weight rests on one leg and the other eases.
    let rest = still * awake * (1.0 - up);
    let w = weight_leg(input.time, input.seed);
    let free = |side: Side| (-side.sign() * w).max(0.0) * rest;
    // Walking, the hips sway over the planted foot and lurch onto a peg.
    let peg_stance = input
        .peg
        .map_or(0.0, |side| (-swinging(phase, side)).max(0.0));
    let peg_dir = input.peg.map_or(0.0, Side::sign);
    let shift = REST_SHIFT * w * rest + s * (SWAY * phase.cos() + PEG_LURCH * peg_stance * peg_dir);
    let roll = shift * ROLL_PER_SHIFT;
    // Turned back by this much, the legs keep the feet where they were.
    let plant = -(roll + shift / LEG_LENGTH);
    let leg = |side: Side| {
        let round = if is_peg(side) {
            PEG_SWING_OUT * s * swinging(phase, side).max(0.0)
        } else {
            0.0
        };
        let out = free(side) * 0.04 + round;
        Quat::from_rotation_z(plant + side.sign() * out) * Quat::from_rotation_x(free(side) * 0.06)
    };
    let knee = |side: Side, bend: f32| bend * stiff(side) + limp * 0.35 + free(side) * 0.12;
    // The look towards a noise already turns the head; the glance only gets
    // the turn that is left, so the two never pass the neck's limit.
    let look_yaw = input
        .look_at
        .filter(|_| looks_at_noise(input.state) && !input.carried)
        .map_or(0.0, |(yaw, _)| yaw);
    let room = (HEAD_YAW_LIMIT - look_yaw.abs()).max(0.0);
    // A fresh wound jolts the chest and head back and the arms out, but
    // not a guard who strikes: he strikes through it.
    let aim = arm.map_or(0.0, |a| a.blade.aim);
    let jolt = input.flinch * awake * (1.0 - aim);
    Pose {
        lean: state_lean(input.state) * (1.0 - 0.5 * input.stride) * awake - FLINCH_LEAN * jolt
            + key_lean,
        head: input
            .look_at
            .filter(|_| looks_at_noise(input.state) && !input.carried)
            .map(|(yaw, pitch)| Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)),
        nod: limp * 0.6 + HEAD_FORWARD * awake + if peering { 0.15 * still } else { 0.0 }
            - FLINCH_NOD * jolt,
        breath: (input.time * 1.7 + input.seed).sin() * awake,
        shift,
        roll,
        lift: PEG_VAULT * s * peg_stance,
        twist: TWIST * s * phase.sin() + key_twist,
        tilt: -0.8 * roll,
        glance: (glance(input.time, input.seed) * input.bored * awake * (0.3 + 0.7 * still))
            .clamp(-room, room),
        knees: [
            knee(Side::Left, knee_bend(phase, s)),
            knee(Side::Right, knee_bend(phase + std::f32::consts::PI, s)),
        ],
        elbows: [
            elbow_bend(phase, s, Side::Left) + limp * 0.5,
            elbow_bend(phase, s, Side::Right) + limp * 0.5,
        ],
        arms_out: ARMS_OUT * awake + limp * 0.5 + FLINCH_ARMS * jolt,
        arms_forward: ARMS_FORWARD * awake,
        hip_fold: if input.carried { CARRIED_FOLD } else { 0.0 },
        legs: [leg(Side::Left), leg(Side::Right)],
        weapon: arm.map_or(WeaponArm::default(), |a| WeaponArm {
            weight: a.weight,
            shoulder: a.key.shoulder,
            elbow: a.key.elbow,
            across: a.key.across,
        }),
        blade: arm.map(|a| a.blade),
    }
}

/// The turn of the chest (and with it the shoulders and the neck) about
/// the waist in a pose: lean, then twist, then the roll against the hips.
pub fn upper_body(p: &Pose) -> Quat {
    Quat::from_rotation_x(-p.lean) * Quat::from_rotation_y(p.twist) * Quat::from_rotation_z(p.tilt)
}

/// Where a point at `rest` goes when the upper body turns by `turn`
/// about the waist at height `waist`.
pub fn about_waist(rest: Vec3, waist: f32, turn: Quat) -> Vec3 {
    let w = Vec3::new(0.0, waist, 0.0);
    w + turn * (rest - w)
}

/// Scale of the chest for a breath (-1 to 1): 1 % wider, 1.2 % taller and
/// 2 % deeper at a full breath in.
pub fn chest_scale(breath: f32) -> Vec3 {
    Vec3::new(
        1.0 + 0.01 * breath,
        1.0 + 0.012 * breath,
        1.0 + 0.02 * breath,
    )
}

/// How the body moves for a pose: the sideways shift and the lift, and
/// the roll turned about the hips at height `hip` (so the hips, not the
/// feet, swing). Returns the offset to add and the turn to apply.
pub fn body_sway(p: &Pose, hip: f32) -> (Vec3, Quat) {
    let turn = Quat::from_rotation_z(p.roll);
    let h = Vec3::Y * hip;
    (h - turn * h + Vec3::new(p.shift, p.lift, 0.0), turn)
}

#[cfg(test)]
mod tests;
