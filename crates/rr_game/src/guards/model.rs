// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard bodies: proportions, clothing choices and the walking swing.
//!
//! A guard is six [`Limb`]s, each turning about its own pivot (hips,
//! shoulders, neck). Knees, elbows, ankles and the chest are extra joints
//! below those pivots ([`rig`]). The meshes are built in code from the
//! [`Look`] ([`body`] and [`dress`], with the mesh helpers of [`shape`]),
//! painted with the texture palette ([`paint`]) and posed every frame
//! ([`pose`]).
//!
//! All sizes are for a 1.8 m body and scale with [`Look::height`].

pub mod body;
pub mod dress;
pub mod paint;
pub mod pose;
pub mod rig;
pub mod shape;

use crate::textures::Wear;
use bevy::math::{Quat, Vec3};

/// Group of parts that move together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limb {
    /// Torso, belt and everything fixed to the hips.
    Torso,
    /// Head, hood or helmet; turns to look around.
    Head,
    /// Left arm; pivots at the shoulder.
    LeftArm,
    /// Right arm; pivots at the shoulder.
    RightArm,
    /// Left leg; pivots at the hip.
    LeftLeg,
    /// Right leg; pivots at the hip.
    RightLeg,
}

impl Limb {
    /// Every limb, in spawn order.
    pub const ALL: [Self; 6] = [
        Self::Torso,
        Self::Head,
        Self::LeftArm,
        Self::RightArm,
        Self::LeftLeg,
        Self::RightLeg,
    ];

    /// Position of this limb in [`Limb::ALL`].
    pub fn index(self) -> usize {
        match self {
            Self::Torso => 0,
            Self::Head => 1,
            Self::LeftArm => 2,
            Self::RightArm => 3,
            Self::LeftLeg => 4,
            Self::RightLeg => 5,
        }
    }
}

/// Left or right, seen from the guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// The guard's left (towards -X when facing -Z).
    Left,
    /// The guard's right (towards +X).
    Right,
}

impl Side {
    /// Both sides, left first.
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    /// `-1` for left, `+1` for right.
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// What a guard's beard looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Beard {
    /// Clean-shaven (or too young to bother).
    None,
    /// A shadow of stubble on jaw and chin.
    Stubble,
    /// A short, trimmed beard with a moustache.
    Short,
    /// A full beard down to the collar.
    Full,
}

/// Head protection worn over the hair (and over the hood, if any).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Helmet {
    /// Nothing.
    None,
    /// A soft wool cap with a rolled brim.
    Cap,
    /// An iron kettle hat with a wide brim.
    Kettle,
    /// A pointed iron skull cap with a mail curtain.
    Bascinet,
}

/// How well an employer pays, which decides the gear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    /// A peasant watchman: shirt, wool vest, a club and a lantern.
    Watchman,
    /// Town militia: quilted gambeson, gloves, boots and a sword.
    Militia,
    /// A professional guard: gambeson, surcoat, mail, plates and a sword.
    Professional,
}

impl Tier {
    /// Every tier, poorest first.
    pub const ALL: [Self; 3] = [Self::Watchman, Self::Militia, Self::Professional];

    /// Wears a quilted gambeson (otherwise a linen shirt and a wool vest).
    pub fn gambeson(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears leather gloves.
    pub fn gloves(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Carries a sword in a scabbard (otherwise a club).
    pub fn sword(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears knee boots with cuffs (otherwise shoes and leg wraps).
    pub fn boots(self) -> bool {
        !matches!(self, Self::Watchman)
    }

    /// Wears a surcoat over the gambeson, mail and iron plates.
    pub fn armoured(self) -> bool {
        matches!(self, Self::Professional)
    }
}

/// What a guard wears and how tall it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Height from the feet to the top of the head, in metres.
    pub height: f32,
    /// Outer garment colour: vest, surcoat, hood and cap (sRGB).
    pub tunic: [f32; 3],
    /// Quilted gambeson colour (sRGB).
    pub gambeson: [f32; 3],
    /// Hose colour (sRGB).
    pub hose: [f32; 3],
    /// Skin colour (sRGB).
    pub skin: [f32; 3],
    /// Wears a hood (under the helmet, if any).
    pub hood: bool,
    /// Extra width of the waist and shoulders in metres (0 = slim).
    pub girth: f32,
    /// Hair and beard colour (sRGB).
    pub hair: [f32; 3],
    /// Beard style.
    pub beard: Beard,
    /// Helmet or cap.
    pub helmet: Helmet,
    /// Wealth tier of the employer, which decides the gear.
    pub tier: Tier,
    /// Carries a lit lantern in the left hand (night patrols).
    pub lantern: bool,
    /// The leg that is a wooden peg below the knee, if any (WISH-030).
    pub peg: Option<Side>,
    /// How rusty his helmet, plates, hilt, lantern and mail are
    /// (WISH-088).
    pub wear: Wear,
}

/// Gerald: a tall, thin, nervous trainee of the town militia, lost in a
/// hood a size too big.
pub const GERALD: Look = Look {
    height: 1.84,
    tunic: [0.36, 0.33, 0.24],
    gambeson: [0.52, 0.47, 0.38],
    hose: [0.22, 0.2, 0.18],
    skin: [0.78, 0.6, 0.49],
    hood: true,
    girth: 0.0,
    hair: [0.36, 0.25, 0.16],
    beard: Beard::None,
    helmet: Helmet::None,
    tier: Tier::Militia,
    lantern: false,
    peg: None,
    wear: Wear::Light,
};

/// Sergeant Ottokar: short, broad, grey-bearded, kettle hat and a faded
/// red surcoat over mail; carries the lantern so the young ones don't.
pub const OTTOKAR: Look = Look {
    height: 1.68,
    tunic: [0.42, 0.19, 0.15],
    gambeson: [0.46, 0.41, 0.33],
    hose: [0.2, 0.19, 0.2],
    skin: [0.69, 0.5, 0.4],
    hood: false,
    girth: 0.05,
    hair: [0.5, 0.48, 0.45],
    beard: Beard::Full,
    helmet: Helmet::Kettle,
    tier: Tier::Professional,
    lantern: true,
    peg: None,
    wear: Wear::Worn,
};

/// A village watchman: a linen shirt, a brown wool vest, a cap and a club.
pub const WATCHMAN: Look = Look {
    height: 1.72,
    tunic: [0.34, 0.27, 0.2],
    gambeson: [0.52, 0.47, 0.38],
    hose: [0.3, 0.27, 0.22],
    skin: [0.74, 0.56, 0.44],
    hood: false,
    girth: 0.01,
    hair: [0.3, 0.22, 0.15],
    beard: Beard::Stubble,
    helmet: Helmet::Cap,
    tier: Tier::Watchman,
    lantern: true,
    peg: None,
    wear: Wear::Heavy,
};

/// A town militiaman: natural gambeson and an iron kettle hat.
pub const MILITIA: Look = Look {
    height: 1.77,
    tunic: [0.33, 0.35, 0.27],
    gambeson: [0.55, 0.5, 0.38],
    hose: [0.25, 0.23, 0.2],
    skin: [0.8, 0.63, 0.52],
    hood: false,
    girth: 0.02,
    hair: [0.22, 0.16, 0.11],
    beard: Beard::Short,
    helmet: Helmet::Kettle,
    tier: Tier::Militia,
    lantern: false,
    peg: None,
    wear: Wear::Worn,
};

/// A professional guard of a rich house: bascinet, mail and a woad-blue
/// surcoat.
pub const PROFESSIONAL: Look = Look {
    height: 1.8,
    tunic: [0.25, 0.34, 0.42],
    gambeson: [0.44, 0.4, 0.32],
    hose: [0.18, 0.18, 0.2],
    skin: [0.62, 0.45, 0.35],
    hood: false,
    girth: 0.03,
    hair: [0.14, 0.11, 0.09],
    beard: Beard::Short,
    helmet: Helmet::Bascinet,
    tier: Tier::Professional,
    lantern: false,
    peg: None,
    wear: Wear::Clean,
};

/// Heights a hired guard may have.
const HEIGHTS: [f32; 5] = [1.66, 1.71, 1.75, 1.79, 1.85];
/// Builds from slim to broad.
const GIRTHS: [f32; 3] = [0.0, 0.025, 0.05];
/// Skin tones from fair to brown.
const SKINS: [[f32; 3]; 5] = [
    [0.82, 0.66, 0.56],
    [0.78, 0.6, 0.49],
    [0.7, 0.52, 0.41],
    [0.6, 0.44, 0.33],
    [0.47, 0.34, 0.26],
];
/// Hair from black to grey.
const HAIRS: [[f32; 3]; 5] = [
    [0.12, 0.1, 0.09],
    [0.3, 0.21, 0.14],
    [0.5, 0.4, 0.27],
    [0.44, 0.25, 0.15],
    [0.55, 0.53, 0.5],
];
/// Beard styles.
const BEARDS: [Beard; 4] = [Beard::None, Beard::Stubble, Beard::Short, Beard::Full];
/// Muted outer garment colours: wool brown, moss, woad blue, madder red.
const TUNICS: [[f32; 3]; 4] = [
    [0.36, 0.29, 0.22],
    [0.33, 0.36, 0.26],
    [0.25, 0.34, 0.42],
    [0.44, 0.24, 0.21],
];
/// Gambeson linen from natural to sooty.
const GAMBESONS: [[f32; 3]; 3] = [[0.55, 0.5, 0.39], [0.5, 0.43, 0.3], [0.4, 0.38, 0.33]];
/// Hose colours.
const HOSES: [[f32; 3]; 3] = [[0.22, 0.2, 0.18], [0.28, 0.25, 0.2], [0.2, 0.21, 0.24]];

/// The rust grades a tier's guards may have (WISH-088), in the order of
/// [`Tier::ALL`]: a village watch lets its iron go, a rich house keeps it
/// oiled.
pub const WEARS: [[Wear; 4]; 3] = [
    [Wear::Light, Wear::Worn, Wear::Heavy, Wear::Heavy],
    [Wear::Light, Wear::Worn, Wear::Worn, Wear::Heavy],
    [Wear::Clean, Wear::Clean, Wear::Light, Wear::Worn],
];

/// A well-mixed number from a seed and a salt (one table pick each).
fn mix(seed: u32, salt: u32) -> u32 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

/// One entry of `table`, picked by `seed` and `salt`.
fn pick<T: Copy>(table: &[T], seed: u32, salt: u32) -> T {
    table[mix(seed, salt) as usize % table.len()]
}

/// A guard of `tier` whose body, face and colours are varied by `seed`.
/// The tier decides the gear; the same seed always gives the same guard.
pub fn look_for(tier: Tier, seed: u32) -> Look {
    let helmet = match tier {
        Tier::Watchman => pick(&[Helmet::Cap, Helmet::None], seed, 7),
        Tier::Militia => pick(&[Helmet::Kettle, Helmet::Kettle, Helmet::None], seed, 7),
        Tier::Professional => pick(&[Helmet::Bascinet, Helmet::Kettle], seed, 7),
    };
    Look {
        height: pick(&HEIGHTS, seed, 1),
        tunic: pick(&TUNICS, seed, 2),
        gambeson: pick(&GAMBESONS, seed, 3),
        hose: pick(&HOSES, seed, 4),
        skin: pick(&SKINS, seed, 5),
        hood: helmet == Helmet::None
            || (helmet == Helmet::Kettle && mix(seed, 8).is_multiple_of(3)),
        girth: pick(&GIRTHS, seed, 6),
        hair: pick(&HAIRS, seed, 9),
        beard: pick(&BEARDS, seed, 10),
        helmet,
        tier,
        lantern: tier == Tier::Watchman || mix(seed, 11).is_multiple_of(4),
        peg: None,
        wear: pick(&WEARS[tier as usize], seed, 12),
    }
}

/// Height of the hip joints above the feet on a 1.8 m body.
pub const HIP: f32 = 0.9;
/// Height of the knees on a 1.8 m body.
pub const KNEE: f32 = 0.49;
/// Height of the shoulder joints on a 1.8 m body.
pub const SHOULDER: f32 = 1.42;
/// Height of the elbows on a 1.8 m body.
pub const ELBOW: f32 = 1.12;
/// Height of the waist (the chest joint) on a 1.8 m body.
pub const WAIST: f32 = 0.98;
/// Height of the neck (head pivot) on a 1.8 m body.
pub const NECK: f32 = 1.5;
/// Height of the eyes on a 1.8 m body.
pub const EYES: f32 = 1.68;

/// Size factor of a look against the 1.8 m reference body.
pub fn scale(look: &Look) -> f32 {
    look.height / 1.8
}

/// Where each limb pivots, relative to the feet, for a look.
pub fn pivot(look: &Look, limb: Limb) -> Vec3 {
    let s = scale(look);
    let shoulder_x = 0.23 * s + look.girth;
    let hip_x = 0.095 * s + look.girth * 0.5;
    match limb {
        Limb::Torso => Vec3::ZERO,
        Limb::Head => Vec3::new(0.0, NECK * s, 0.0),
        Limb::LeftArm => Vec3::new(-shoulder_x, SHOULDER * s, 0.0),
        Limb::RightArm => Vec3::new(shoulder_x, SHOULDER * s, 0.0),
        Limb::LeftLeg => Vec3::new(-hip_x, HIP * s, 0.0),
        Limb::RightLeg => Vec3::new(hip_x, HIP * s, 0.0),
    }
}

/// Height of the eyes above the feet.
pub fn eye_height(look: &Look) -> f32 {
    EYES * scale(look)
}

/// Rotation of a limb pivot while walking at `phase` radians, swinging
/// with `amount` (0 = still, 1 = full stride).
pub fn swing(limb: Limb, phase: f32, amount: f32) -> Quat {
    let a = phase.sin() * 0.55 * amount;
    match limb {
        Limb::LeftLeg | Limb::RightArm => Quat::from_rotation_x(a),
        Limb::RightLeg | Limb::LeftArm => Quat::from_rotation_x(-a),
        Limb::Torso | Limb::Head => Quat::IDENTITY,
    }
}

/// Vertical bob of the body while walking: highest as the body passes over
/// the planted foot (phase 0 and pi), lowest as the feet change.
pub fn bob(phase: f32, amount: f32) -> f32 {
    (0.5 + 0.5 * (phase * 2.0).cos()) * 0.035 * amount
}

/// How unevenly a peg-legged guard walks: the share by which the walk
/// cycle hurries through the peg's stance and lingers on the good leg.
pub const LIMP: f32 = 0.45;

/// Rate at which the walk cycle runs at `phase`, as a share of the even
/// rate. With a peg leg the cycle hurries over the peg (it hurts, and it
/// does not bend) and lingers on the good leg. The feet land at pi / 2 and
/// 3 pi / 2 (see [`planted`]), so the good foot comes down soon after the
/// peg, and the peg a long while after the good foot: tock-step, wait,
/// tock-step. The rate never stops, and a whole cycle takes as long as an
/// even one.
pub fn limp_rate(phase: f32, peg: Option<Side>) -> f32 {
    peg.map_or(1.0, |side| {
        // The right foot carries the weight around phase 0, the left
        // around pi (see `pose::swinging`).
        let stance = -pose::swinging(phase, side);
        (1.0 + LIMP * stance) / (1.0 - LIMP * LIMP).sqrt()
    })
}

/// The foot that carries the weight when the walk cycle reaches `phase`.
/// The legs are furthest apart at pi / 2, where the left heel strikes, and
/// at 3 pi / 2, where the right one does (see [`swing`]). So the left foot
/// carries from pi / 2 to 3 pi / 2, and the right foot the rest of the
/// cycle. A footfall sounds as each foot lands.
pub fn planted(phase: f32) -> Side {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    if (phase - FRAC_PI_2).rem_euclid(TAU) < PI {
        Side::Left
    } else {
        Side::Right
    }
}

/// Walk phase after `dt` seconds of walking at `speed` m/s from `phase`,
/// limping when there is a `peg` leg (see [`limp_rate`]). One metre is
/// 3.4 radians of the cycle; the result stays in 0 to 2 pi.
pub fn advance_phase(phase: f32, speed: f32, dt: f32, peg: Option<Side>) -> f32 {
    (phase + speed * dt * 3.4 * limp_rate(phase, peg)) % std::f32::consts::TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn hired_guards_rust_by_tier_and_seed() {
        use crate::textures::Wear;
        for tier in Tier::ALL {
            let grades: Vec<Wear> = (0..64).map(|s| look_for(tier, s).wear).collect();
            assert_eq!(look_for(tier, 9).wear, grades[9], "fixed per guard");
            let kinds = Wear::ALL.iter().filter(|w| grades.contains(w)).count();
            assert!(kinds >= 3, "{tier:?}: {grades:?}");
            let table = &WEARS[tier as usize];
            assert!(grades.iter().all(|g| table.contains(g)), "{tier:?}");
        }
        // A rich house keeps its gear oiled; a village watch does not.
        assert!(!WEARS[Tier::Professional as usize].contains(&Wear::Heavy));
        assert!(!WEARS[Tier::Watchman as usize].contains(&Wear::Clean));
        // The grade is a new pick: every other part of the look of every
        // seed is what it was before the grade came (pinned on the text of
        // the looks without it).
        let mut hash = crate::textures::wear::fnv1a(b"looks");
        for tier in Tier::ALL {
            for seed in 0..32 {
                let look = format!("{:?}", look_for(tier, seed));
                let (before, grade) = look.rsplit_once(", wear: ").unwrap();
                assert!(grade.ends_with(" }"), "{look}");
                for byte in before.bytes() {
                    hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
                }
            }
        }
        assert_eq!(hash, 3_147_074_454);
        assert_eq!(GERALD.wear, Wear::Light, "a trainee's new kit");
        assert_eq!(OTTOKAR.wear, Wear::Worn, "the sergeant's old kit");
        assert_eq!(WATCHMAN.wear, Wear::Heavy);
        assert_eq!(MILITIA.wear, Wear::Worn);
        assert_eq!(PROFESSIONAL.wear, Wear::Clean);
    }

    #[test]
    fn eye_heights_stay_where_the_senses_expect_them() {
        // Values from before the detailed bodies; the AI and saves use them.
        assert!(near(
            eye_height(&GERALD),
            1.5 * 1.84 / 1.8 + 0.18 * 1.84 / 1.8,
            1e-6
        ));
        assert!(near(
            eye_height(&OTTOKAR),
            1.5 * 1.68 / 1.8 + 0.18 * 1.68 / 1.8,
            1e-6
        ));
        assert!(near(eye_height(&GERALD), 1.717_333_3, 1e-5));
        assert!(near(eye_height(&OTTOKAR), 1.568, 1e-5));
        assert!(near(scale(&PROFESSIONAL), 1.0, 1e-6));
    }

    #[test]
    fn gerald_and_ottokar_stay_recognisable() {
        const { assert!(GERALD.height - OTTOKAR.height > 0.1) };
        const { assert!(GERALD.hood && !OTTOKAR.hood) };
        assert_eq!(GERALD.helmet, Helmet::None);
        assert_eq!(OTTOKAR.helmet, Helmet::Kettle);
        const { assert!(OTTOKAR.girth > GERALD.girth) };
        assert_eq!(GERALD.beard, Beard::None);
        assert_eq!(OTTOKAR.beard, Beard::Full);
        const { assert!(!GERALD.lantern && OTTOKAR.lantern) };
        const { assert!(GERALD.peg.is_none() && OTTOKAR.peg.is_none()) };
    }

    #[test]
    fn pivots_are_symmetric_and_broad_guards_are_wider() {
        for look in [GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL] {
            let s = scale(&look);
            let l = pivot(&look, Limb::LeftArm);
            let r = pivot(&look, Limb::RightArm);
            assert!(near(l.x, -r.x, 1e-6) && near(l.y, r.y, 1e-6));
            assert!(near(r.x, 0.23 * s + look.girth, 1e-6));
            assert!(near(r.y, SHOULDER * s, 1e-6));
            let hl = pivot(&look, Limb::LeftLeg);
            let hr = pivot(&look, Limb::RightLeg);
            assert!(near(hr.x, 0.095 * s + look.girth * 0.5, 1e-6));
            assert!(near(hl.x, -hr.x, 1e-6) && near(hl.y, HIP * s, 1e-6));
            assert_eq!(pivot(&look, Limb::Head), Vec3::new(0.0, NECK * s, 0.0));
            assert_eq!(pivot(&look, Limb::Torso), Vec3::ZERO);
        }
        let g = pivot(&GERALD, Limb::RightArm).x / GERALD.height;
        let o = pivot(&OTTOKAR, Limb::RightArm).x / OTTOKAR.height;
        assert!(o > g);
    }

    #[test]
    fn limb_indices_follow_the_spawn_order() {
        for (i, limb) in Limb::ALL.into_iter().enumerate() {
            assert_eq!(limb.index(), i);
        }
        assert!(near(Side::Left.sign(), -1.0, 0.0));
        assert!(near(Side::Right.sign(), 1.0, 0.0));
        assert_eq!(Side::BOTH, [Side::Left, Side::Right]);
    }

    #[test]
    fn limbs_swing_in_opposition() {
        let phase = std::f32::consts::FRAC_PI_2;
        let l = swing(Limb::LeftLeg, phase, 1.0);
        let r = swing(Limb::RightLeg, phase, 1.0);
        assert!(l.abs_diff_eq(r.inverse(), 1e-6));
        assert!(l.abs_diff_eq(Quat::from_rotation_x(0.55), 1e-6));
        assert!(swing(Limb::RightArm, phase, 1.0).abs_diff_eq(l, 1e-6));
        assert!(swing(Limb::LeftArm, phase, 1.0).abs_diff_eq(r, 1e-6));
        assert_eq!(swing(Limb::Head, phase, 1.0), Quat::IDENTITY);
        assert_eq!(swing(Limb::Torso, phase, 1.0), Quat::IDENTITY);
        assert!(swing(Limb::LeftLeg, phase, 0.0).abs_diff_eq(Quat::IDENTITY, 1e-6));
        assert!(near(bob(0.0, 1.0), 0.035, 1e-6));
        assert!(near(bob(0.0, 0.0), 0.0, 1e-6));
        // Highest over the planted foot, lowest as the feet change.
        assert!(near(bob(std::f32::consts::PI, 1.0), 0.035, 1e-6));
        assert!(near(bob(phase, 1.0), 0.0, 1e-6));
        assert!(near(bob(phase * 0.5, 0.5), 0.00875, 1e-6));
    }

    #[test]
    fn a_peg_leg_hurries_over_the_peg_and_keeps_the_beat() {
        use std::f32::consts::{PI, TAU};
        assert!(near(limp_rate(1.0, None), 1.0, 0.0));
        let k = (1.0 - LIMP * LIMP).sqrt();
        // The right foot carries at phase 0, the left at pi.
        assert!(near(
            limp_rate(0.0, Some(Side::Right)),
            (1.0 + LIMP) / k,
            1e-6
        ));
        assert!(near(
            limp_rate(PI, Some(Side::Right)),
            (1.0 - LIMP) / k,
            1e-6
        ));
        assert!(near(
            limp_rate(PI, Some(Side::Left)),
            (1.0 + LIMP) / k,
            1e-6
        ));
        assert!(near(
            limp_rate(0.0, Some(Side::Left)),
            (1.0 - LIMP) / k,
            1e-6
        ));
        for side in Side::BOTH {
            // Never stops, and a whole cycle takes as long as an even one:
            // the time is the sum of d(phase) / rate.
            let steps = 20_000;
            let d = TAU / steps as f32;
            let time: f32 = (0..steps)
                .map(|i| {
                    let rate = limp_rate((i as f32 + 0.5) * d, Some(side));
                    assert!(rate > 0.4);
                    d / rate
                })
                .sum();
            assert!(near(time, TAU, 2e-3), "{side:?}: {time}");
            // From the peg's heel strike to the good foot's it takes
            // 4 atan(sqrt((1 - L) / (1 + L))), about 2.21 of the 2 pi.
            let peg_lands = match side {
                Side::Left => PI / 2.0,
                Side::Right => 1.5 * PI,
            };
            let on_peg: f32 = (0..steps / 2)
                .map(|i| d / limp_rate(peg_lands + (i as f32 + 0.5) * d, Some(side)))
                .sum();
            let want = 4.0 * ((1.0 - LIMP) / (1.0 + LIMP)).sqrt().atan();
            assert!(near(on_peg, want, 2e-3), "{side:?}: {on_peg} {want}");
            assert!(near(on_peg, 2.209, 2e-3), "{side:?}: {on_peg}");
        }
    }

    #[test]
    fn each_foot_carries_from_its_heel_strike_to_the_other_one() {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        assert_eq!(planted(0.0), Side::Right);
        assert_eq!(planted(FRAC_PI_2 - 0.01), Side::Right);
        assert_eq!(planted(FRAC_PI_2), Side::Left);
        assert_eq!(planted(PI), Side::Left);
        assert_eq!(planted(3.0 * FRAC_PI_2 - 0.01), Side::Left);
        assert_eq!(planted(3.0 * FRAC_PI_2 + 0.01), Side::Right);
        assert_eq!(planted(TAU - 0.01), Side::Right);
        assert_eq!(planted(TAU + FRAC_PI_2 + 0.1), Side::Left);
        assert_eq!(planted(-FRAC_PI_2 - 0.1), Side::Left);
        // The walk cycle agrees: at pi / 2 the left leg is furthest
        // forward, at 3 pi / 2 the right one; the left knee bends most
        // (swinging) at 0, between its toe-off and its heel strike.
        let ahead = |limb, phase| (swing(limb, phase, 1.0) * Vec3::NEG_Y).z;
        assert!(near(ahead(Limb::LeftLeg, FRAC_PI_2), -0.55_f32.sin(), 1e-6));
        assert!(near(ahead(Limb::RightLeg, FRAC_PI_2), 0.55_f32.sin(), 1e-6));
        assert!(near(
            ahead(Limb::RightLeg, 3.0 * FRAC_PI_2),
            -0.55_f32.sin(),
            1e-6
        ));
        assert!(pose::knee_bend(0.0, 1.0) > pose::knee_bend(PI, 1.0));
    }

    #[test]
    fn the_walk_cycle_runs_with_the_speed_and_limps_with_a_peg() {
        use std::f32::consts::TAU;
        assert!(near(advance_phase(1.0, 1.0, 0.5, None), 2.7, 1e-6));
        assert!(near(advance_phase(TAU - 0.1, 1.0, 0.1, None), 0.24, 1e-5));
        assert!(near(
            advance_phase(1.0, 0.0, 0.5, Some(Side::Left)),
            1.0,
            0.0
        ));
        let rate = limp_rate(1.0, Some(Side::Right));
        assert!(near(
            advance_phase(1.0, 1.4, 0.01, Some(Side::Right)),
            1.0 + 1.4 * 0.01 * 3.4 * rate,
            1e-6
        ));
    }

    #[test]
    fn tiers_decide_the_gear() {
        assert_eq!(
            Tier::ALL.map(|t| (t.gambeson(), t.gloves(), t.sword(), t.boots(), t.armoured())),
            [
                (false, false, false, false, false),
                (true, true, true, true, false),
                (true, true, true, true, true),
            ]
        );
    }

    #[test]
    fn hired_guards_vary_with_the_seed_but_keep_their_tier() {
        assert_eq!(mix(0, 0), 0);
        assert_eq!(mix(1, 0), mix(1, 0));
        assert_ne!(mix(1, 0), mix(1, 1));
        assert_eq!(pick(&[3, 4, 5], 1, 0), [3, 4, 5][mix(1, 0) as usize % 3]);
        for tier in Tier::ALL {
            let looks: Vec<Look> = (0..64).map(|seed| look_for(tier, seed)).collect();
            assert!(looks.iter().all(|l| l.tier == tier));
            assert_eq!(look_for(tier, 5), looks[5], "deterministic");
            for (field, count) in [
                ("height", distinct(&looks, |l| l.height.to_bits())),
                ("skin", distinct(&looks, |l| l.skin[0].to_bits())),
                ("hair", distinct(&looks, |l| l.hair[0].to_bits())),
                ("girth", distinct(&looks, |l| l.girth.to_bits())),
                ("beard", distinct(&looks, |l| l.beard as u32)),
                ("tunic", distinct(&looks, |l| l.tunic[2].to_bits())),
                ("gambeson", distinct(&looks, |l| l.gambeson[1].to_bits())),
                ("hose", distinct(&looks, |l| l.hose[2].to_bits())),
                ("helmet", distinct(&looks, |l| l.helmet as u32)),
                ("hood", distinct(&looks, |l| u32::from(l.hood))),
            ] {
                assert!(count >= 2, "{tier:?} {field}");
            }
            for l in &looks {
                assert!(HEIGHTS.contains(&l.height));
                // A guard without a helmet always has a hood.
                assert!(l.helmet != Helmet::None || l.hood);
                assert!(l.helmet != Helmet::Bascinet || !l.hood);
            }
        }
        let watch: Vec<Look> = (0..64).map(|s| look_for(Tier::Watchman, s)).collect();
        assert!(watch.iter().all(|l| l.lantern));
        assert!(
            watch
                .iter()
                .all(|l| matches!(l.helmet, Helmet::Cap | Helmet::None))
        );
        assert!(watch.iter().all(|l| l.hood == (l.helmet == Helmet::None)));
        let pro: Vec<Look> = (0..64).map(|s| look_for(Tier::Professional, s)).collect();
        assert!(
            pro.iter()
                .all(|l| matches!(l.helmet, Helmet::Kettle | Helmet::Bascinet))
        );
        assert_eq!(distinct(&pro, |l| u32::from(l.lantern)), 2);
        let militia: Vec<Look> = (0..64).map(|s| look_for(Tier::Militia, s)).collect();
        assert!(
            militia
                .iter()
                .all(|l| matches!(l.helmet, Helmet::Kettle | Helmet::None))
        );
        // Some kettle hats sit on a hood, some do not.
        assert!(militia.iter().any(|l| l.helmet == Helmet::Kettle && l.hood));
        assert!(
            militia
                .iter()
                .any(|l| l.helmet == Helmet::Kettle && !l.hood)
        );
    }

    fn distinct(looks: &[Look], key: impl Fn(&Look) -> u32) -> usize {
        let mut keys: Vec<u32> = looks.iter().map(key).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.len()
    }

    #[test]
    fn the_palette_stays_muted() {
        for look in [GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL]
            .into_iter()
            .chain((0..32).map(|s| look_for(Tier::Professional, s)))
        {
            for c in [look.tunic, look.gambeson, look.hose, look.skin, look.hair] {
                let max = c[0].max(c[1]).max(c[2]);
                let min = c[0].min(c[1]).min(c[2]);
                assert!(max <= 0.85 && max - min <= 0.36, "{c:?}");
            }
        }
    }
}
