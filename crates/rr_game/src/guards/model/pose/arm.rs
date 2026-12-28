// SPDX-License-Identifier: GPL-3.0-or-later
//! The weapon arm of an armed guard: the hand to the hilt and the weapon
//! up to the ready guard while he draws, the wind-up, the strike, the
//! recovery, the stagger and the parry, each a key of the right arm
//! (shoulder, the turn across the body, elbow, the chest's twist and lean,
//! and the weapon's turn in the hand).
//!
//! At the contact the weapon is aimed so that its tip lies on the reach
//! of the blow ([`aim_at_reach`]), whatever the size, step or flinch of
//! the body: fixed angles alone leave the tip 0.3 to 0.45 m short.
//!
//! Angles are in radians. The shoulder swings the upper arm forward from
//! hanging down, `across` then turns it towards the guard's left, the
//! elbow bends the forearm forward, and `blade` turns the weapon about
//! the forearm's X axis: at 0 it points forward out of the fist of a
//! hanging arm, along [`BLADE_AXIS`].

use super::fight::{FightPhase, Weapon};
use crate::guards::model::shape::smoothstep;
use bevy::math::{Quat, Vec3};

/// Seconds a guard takes to draw his weapon or to put it back.
pub const DRAW_TIME: f32 = 0.6;
/// Where the weapon is held, below the elbow on a 1.8 m body.
pub const GRIP: f32 = -0.28;
/// The way a weapon points from the grip to the tip, in its own frame.
pub const BLADE_AXIS: Vec3 = Vec3::NEG_Z;

/// One pose of the weapon arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmKey {
    /// Forward swing of the upper arm at the shoulder.
    pub shoulder: f32,
    /// Turn of the raised upper arm across the body, towards his left.
    pub across: f32,
    /// Bend of the elbow.
    pub elbow: f32,
    /// Twist of the chest; positive brings the right shoulder forward.
    pub twist: f32,
    /// Forward lean of the chest.
    pub lean: f32,
    /// Turn of the weapon in the hand.
    pub blade: f32,
}

impl ArmKey {
    /// The key `t` of the way from this one to `other`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            shoulder: mix(self.shoulder, other.shoulder),
            across: mix(self.across, other.across),
            elbow: mix(self.elbow, other.elbow),
            twist: mix(self.twist, other.twist),
            lean: mix(self.lean, other.lean),
            blade: mix(self.blade, other.blade),
        }
    }
}

/// Weapon up in front, point high: the guard while he hunts, walks up
/// and waits his turn.
pub const READY: ArmKey = ArmKey {
    shoulder: 0.45,
    across: -0.15,
    elbow: 1.7,
    twist: 0.0,
    lean: 0.0,
    blade: -0.75,
};
/// The weapon low across to his left: the recovery after a blow.
pub const LOW: ArmKey = ArmKey {
    shoulder: 0.96,
    across: 0.86,
    elbow: 0.18,
    twist: 0.25,
    lean: 0.25,
    blade: -1.55,
};
/// Knocked back: the chest leans back and the arm flies out.
pub const STAGGER: ArmKey = ArmKey {
    shoulder: 0.5,
    across: -0.5,
    elbow: 0.6,
    twist: -0.2,
    lean: -0.3,
    blade: -0.3,
};
/// The weapon above the eyes, across to his left, against a blow.
pub const PARRY: ArmKey = ArmKey {
    shoulder: 1.73,
    across: 0.53,
    elbow: 1.49,
    twist: 0.15,
    lean: 0.0,
    blade: -2.8,
};

/// The keys that differ by weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponKeys {
    /// The hand at the weapon on the belt.
    pub hilt: ArmKey,
    /// The end of the wind-up.
    pub wound: ArmKey,
    /// The contact of the strike (the weapon is then aimed).
    pub contact: ArmKey,
}

/// A sword (and the practice sword): drawn from the left hip, wound back
/// over the right shoulder.
pub const SWORD_KEYS: WeaponKeys = WeaponKeys {
    hilt: ArmKey {
        shoulder: 0.9,
        across: 1.28,
        elbow: 0.12,
        twist: 0.5,
        lean: 0.26,
        blade: -2.53,
    },
    wound: ArmKey {
        shoulder: 2.45,
        across: -0.24,
        elbow: 2.12,
        twist: -0.3,
        lean: 0.0,
        blade: -1.43,
    },
    contact: ArmKey {
        shoulder: 2.3,
        across: 0.15,
        elbow: 0.5,
        twist: 0.4,
        lean: 0.2,
        blade: -3.45,
    },
};

/// A club: taken from the right hip, raised high above the head.
pub const CLUB_KEYS: WeaponKeys = WeaponKeys {
    hilt: ArmKey {
        shoulder: 0.0,
        across: 0.55,
        elbow: 0.47,
        twist: -0.5,
        lean: 0.25,
        blade: -1.76,
    },
    wound: ArmKey {
        shoulder: 2.69,
        across: 0.63,
        elbow: 0.94,
        twist: -0.15,
        lean: -0.05,
        blade: -1.13,
    },
    contact: ArmKey {
        shoulder: 2.1,
        across: 0.3,
        elbow: 0.5,
        twist: 0.25,
        lean: 0.3,
        blade: -3.2,
    },
};

/// The keys of a weapon; none for a guard without one.
pub fn keys(weapon: Weapon) -> Option<&'static WeaponKeys> {
    match weapon {
        Weapon::Unarmed => None,
        Weapon::Sword | Weapon::PracticeSword => Some(&SWORD_KEYS),
        Weapon::Club => Some(&CLUB_KEYS),
    }
}

/// What a guard's weapon arm is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FightInput {
    /// The weapon he carries.
    pub weapon: Weapon,
    /// 0 on the belt to 1 in the hand, eased over [`DRAW_TIME`].
    pub drawn: f32,
    /// The phase of his fight and its progress, 0 to 1.
    pub phase: Option<(FightPhase, f32)>,
    /// The share of a parry pose left, 1 at the parry to 0.
    pub parry: f32,
}

/// The weapon of a posed arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BladePose {
    /// Which weapon.
    pub weapon: Weapon,
    /// Its turn in the hand (see [`ArmKey::blade`]).
    pub angle: f32,
    /// How much it is aimed at the reach of the blow, 0 to 1.
    pub aim: f32,
    /// In the hand (true) or still on the belt.
    pub in_hand: bool,
}

/// The weapon arm of an armed guard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmPose {
    /// Where the arm is.
    pub key: ArmKey,
    /// How much of the walking arm it replaces, 0 to 1.
    pub weight: f32,
    /// The weapon.
    pub blade: BladePose,
}

/// The key of the blow in `phase` (ready when there is none) and how much
/// of the aim at the reach it takes. The wind-up eases from ready to the
/// wound key; the strike speeds from there to the contact and blends the
/// aim in over its second half; the recovery drops to low in its first
/// 30 % and comes back to ready in its last half, the aim gone after its
/// first 20 %; the stagger holds and comes back in its last 40 %.
pub fn blow_key(keys: &WeaponKeys, phase: Option<(FightPhase, f32)>) -> (ArmKey, f32) {
    match phase {
        None | Some((FightPhase::Approach | FightPhase::StandOff, _)) => (READY, 0.0),
        Some((FightPhase::WindUp, p)) => (READY.lerp(keys.wound, smoothstep(0.0, 1.0, p)), 0.0),
        Some((FightPhase::Strike, p)) => {
            let p = p.clamp(0.0, 1.0);
            (
                keys.wound.lerp(keys.contact, p * p),
                smoothstep(0.5, 1.0, p),
            )
        }
        Some((FightPhase::Recovery, p)) => (
            keys.contact
                .lerp(LOW, smoothstep(0.0, 0.3, p))
                .lerp(READY, smoothstep(0.5, 1.0, p)),
            1.0 - smoothstep(0.0, 0.2, p),
        ),
        Some((FightPhase::Stagger, p)) => (STAGGER.lerp(READY, smoothstep(0.6, 1.0, p)), 0.0),
    }
}

/// How much of the parry pose shows with `left` of it left: it blends in
/// over the first 30 % and out over the last 30 %.
pub fn parry_weight(left: f32) -> f32 {
    smoothstep(0.0, 0.3, 1.0 - left) * smoothstep(0.0, 0.3, left)
}

/// The weapon arm for `input`; none for a guard without a weapon or with
/// it on the belt. In the first half of the draw the hand goes to the
/// hilt; then the weapon is in the hand and comes up to the key of the
/// fight. Sheathing runs the same way back.
pub fn fight_arm(input: &FightInput) -> Option<ArmPose> {
    let keys = keys(input.weapon).filter(|_| input.drawn > 0.0)?;
    let (blow, aim) = blow_key(keys, input.phase);
    let parry = parry_weight(input.parry);
    let bring = smoothstep(0.5, 1.0, input.drawn);
    let key = keys.hilt.lerp(blow.lerp(PARRY, parry), bring);
    Some(ArmPose {
        key,
        weight: smoothstep(0.0, 0.5, input.drawn),
        blade: BladePose {
            weapon: input.weapon,
            angle: key.blade,
            aim: aim * (1.0 - parry) * bring,
            in_hand: input.drawn >= 0.5,
        },
    })
}

/// Where the tip of a weapon `length` long held at `grip` (in the
/// guard's frame, facing -Z) lies when it is aimed at the reach of the
/// blow: right over the point `reach` ahead of his centre, as far below
/// the grip as the length leaves. A weapon too short to get there points
/// level towards it.
pub fn aim_at_reach(grip: Vec3, length: f32, reach: f32) -> Vec3 {
    let flat = Vec3::new(-grip.x, 0.0, -reach - grip.z);
    let d = flat.length();
    if d >= length {
        grip + flat / d * length
    } else {
        grip + flat - Vec3::Y * (length * length - d * d).sqrt()
    }
}

/// The turn of a weapon in the hand: its key turn, aimed by `blade.aim`
/// at the reach (see [`aim_at_reach`]). `fore` is the turn of the
/// forearm and `grip` the grip, both in the guard's frame.
pub fn blade_turn(fore: Quat, grip: Vec3, blade: &BladePose, length: f32, reach: f32) -> Quat {
    let key = Quat::from_rotation_x(blade.angle);
    if blade.aim <= 0.0 {
        return key;
    }
    let held = fore * key;
    let dir = (aim_at_reach(grip, length, reach) - grip).normalize();
    let aimed = Quat::from_rotation_arc(held * BLADE_AXIS, dir) * held;
    fore.inverse() * held.slerp(aimed, blade.aim)
}

#[cfg(test)]
mod tests;
