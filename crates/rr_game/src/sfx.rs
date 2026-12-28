// SPDX-License-Identifier: GPL-3.0-or-later
//! Requests to play a sound effect.
//!
//! Gameplay code sends [`Sfx`] messages; the audio plugin turns them into
//! sounds (and does nothing in headless runs). Keeping the request separate
//! from playback lets every gameplay rule be tested without audio.

use bevy::prelude::*;

/// A sound effect from the synthesised bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundId {
    /// Bow held at full draw for too long: the wood groans.
    BowCreak,
    /// Start of a draw: a low creak and the string beginning to stretch.
    BowDrawLow,
    /// Half-way through a draw: a higher creak, the string tighter.
    BowDrawMid,
    /// Near full draw: a high, tight creak and a thin string whine.
    BowDrawHigh,
    /// String let go with too little draw: a dull slap, no arrow flies.
    BowDryFire,
    /// Bow string released.
    BowRelease,
    /// Arrow hitting wood, straw or stone.
    ArrowImpact,
    /// An arrow breaking on stone: a dry wooden snap (Q85).
    ArrowSnap,
    /// A flame dying.
    Hiss,
    /// A door swinging.
    DoorCreak,
    /// Blackjack on a head (or a straw dummy).
    BlackjackThud,
    /// Sword cutting air.
    SwordSwing,
    /// A sword meeting a guard: a dry chock of steel on a padded coat.
    BladeHit,
    /// An alarm horn and shout.
    AlertHorn,
    /// Coins jingling.
    CoinJingle,
    /// Something picked up.
    Pickup,
    /// A body set down.
    BodyDrop,
    /// Munching.
    Eat,
    /// A chest lid falling shut.
    ChestLid,
    /// A chest lid yanked open: a quick, loud hinge squeal and a knock.
    ChestCreakFast,
    /// A chest lid eased open: a long, soft, low creak.
    ChestCreakSlow,
    /// A locked chest's padlock and hasp rattled without the key.
    LockRattle,
    /// An angry cat hissing: a spit, then a long breathy "sss".
    CatHiss,
    /// A cat's scream: a harsh yowl that swoops up and down.
    CatScream,
    /// A short questioning meow.
    CatMeow,
    /// A cat purring: soft pulses of breath.
    CatPurr,
    /// A big dog barking twice.
    DogBark,
    /// A low, rough dog growl.
    DogGrowl,
    /// A dog chewing something wet, then a crunch.
    DogChew,
    /// A high, nasal dog whine that falls.
    DogWhine,
    /// A guard's grunt of effort as he winds up a blow: short, low and
    /// voiced, heard from every side (WISH-068).
    GuardGrunt,
    /// The rush of a guard's blade in his strike: heavy and quick.
    GuardWhoosh,
    /// A guard's blow landing on the player: a dull, padded thud.
    PlayerThud,
    /// Steel on steel: a parry or a block rings.
    SteelClang,
}

impl SoundId {
    /// Every sound, in bank order.
    pub const ALL: [Self; 34] = [
        Self::BowCreak,
        Self::BowDrawLow,
        Self::BowDrawMid,
        Self::BowDrawHigh,
        Self::BowDryFire,
        Self::BowRelease,
        Self::ArrowImpact,
        Self::ArrowSnap,
        Self::Hiss,
        Self::DoorCreak,
        Self::BlackjackThud,
        Self::SwordSwing,
        Self::BladeHit,
        Self::AlertHorn,
        Self::CoinJingle,
        Self::Pickup,
        Self::BodyDrop,
        Self::Eat,
        Self::ChestLid,
        Self::ChestCreakFast,
        Self::ChestCreakSlow,
        Self::LockRattle,
        Self::CatHiss,
        Self::CatScream,
        Self::CatMeow,
        Self::CatPurr,
        Self::DogBark,
        Self::DogGrowl,
        Self::DogChew,
        Self::DogWhine,
        Self::GuardGrunt,
        Self::GuardWhoosh,
        Self::PlayerThud,
        Self::SteelClang,
    ];
}

/// Play `sound`, at a world position (spatial) or in the player's head.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Sfx {
    /// Which sound.
    pub sound: SoundId,
    /// World position, or `None` for a non-spatial sound.
    pub at: Option<Vec3>,
}

impl Sfx {
    /// A sound at a world position.
    pub fn at(sound: SoundId, pos: Vec3) -> Self {
        Self {
            sound,
            at: Some(pos),
        }
    }

    /// A sound without position.
    pub fn ui(sound: SoundId) -> Self {
        Self { sound, at: None }
    }
}

/// Height of a guard's mouth above his feet: where his grunt comes from.
pub const GRUNT_HEIGHT: f32 = 1.6;
/// Height above a guard's feet at which his blade passes in the strike.
pub const STRIKE_HEIGHT: f32 = 1.3;
/// How far ahead of a guard, towards whom he strikes, his blade passes.
pub const STRIKE_AHEAD: f32 = 0.6;
/// Height above the feet at which two blades meet in a parry or a block.
pub const CLANG_HEIGHT: f32 = 1.3;

/// A guard's grunt at the start of his wind-up, from his mouth; `feet` is
/// where he stands. Every play is a fresh take with its own pitch.
pub fn guard_grunt(feet: Vec3) -> Sfx {
    Sfx::at(SoundId::GuardGrunt, feet + Vec3::Y * GRUNT_HEIGHT)
}

/// The whoosh of a guard's strike, where his blade passes: in front of him
/// towards `target`, level with his sword arm. A target right above or
/// below him gives the point above his feet.
pub fn guard_whoosh(feet: Vec3, target: Vec3) -> Sfx {
    let ahead = (target - feet).with_y(0.0).normalize_or_zero() * STRIKE_AHEAD;
    Sfx::at(SoundId::GuardWhoosh, feet + ahead + Vec3::Y * STRIKE_HEIGHT)
}

/// A guard's blow landing on the player: felt in the body, so it plays in
/// the player's head, not out in the world.
pub fn player_thud() -> Sfx {
    Sfx::ui(SoundId::PlayerThud)
}

/// Steel meeting steel between a guard standing at `guard_feet` and the
/// player standing at `player_feet`: half-way between them, at the height
/// of the blades.
pub fn steel_clang(guard_feet: Vec3, player_feet: Vec3) -> Sfx {
    let middle = guard_feet.midpoint(player_feet);
    Sfx::at(SoundId::SteelClang, middle + Vec3::Y * CLANG_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_set_the_position() {
        let a = Sfx::at(SoundId::Hiss, Vec3::X);
        assert_eq!(a.at, Some(Vec3::X));
        assert_eq!(a.sound, SoundId::Hiss);
        assert_eq!(Sfx::ui(SoundId::Pickup).at, None);
        let mut seen = std::collections::HashSet::new();
        assert!(SoundId::ALL.iter().all(|s| seen.insert(*s)));
        assert_eq!(SoundId::ALL.len(), 34);
        assert!(SoundId::ALL.contains(&SoundId::ArrowSnap));
        assert!(SoundId::ALL.contains(&SoundId::DogWhine));
        for bow in [
            SoundId::BowDrawLow,
            SoundId::BowDrawMid,
            SoundId::BowDrawHigh,
            SoundId::BowDryFire,
        ] {
            assert!(SoundId::ALL.contains(&bow), "{bow:?}");
        }
        for fight in [
            SoundId::GuardGrunt,
            SoundId::GuardWhoosh,
            SoundId::PlayerThud,
            SoundId::SteelClang,
        ] {
            assert!(SoundId::ALL.contains(&fight), "{fight:?}");
        }
    }

    #[test]
    fn fight_sounds_come_from_where_they_happen() {
        let feet = Vec3::new(2.0, 0.5, -3.0);
        let grunt = guard_grunt(feet);
        assert_eq!(grunt.sound, SoundId::GuardGrunt);
        assert!(
            grunt
                .at
                .is_some_and(|at| at.abs_diff_eq(Vec3::new(2.0, 2.1, -3.0), 1e-5)),
            "{:?}",
            grunt.at
        );
        // The blade passes 0.6 m towards the target, level with the arm,
        // whatever the height of the target.
        let whoosh = guard_whoosh(feet, Vec3::new(2.0, 3.0, 1.0));
        assert_eq!(whoosh.sound, SoundId::GuardWhoosh);
        assert!(
            whoosh
                .at
                .is_some_and(|at| at.abs_diff_eq(Vec3::new(2.0, 1.8, -2.4), 1e-5)),
            "{:?}",
            whoosh.at
        );
        let side = guard_whoosh(feet, Vec3::new(-8.0, 0.5, -3.0));
        assert!(
            side.at
                .is_some_and(|at| at.abs_diff_eq(Vec3::new(1.4, 1.8, -3.0), 1e-5)),
            "{:?}",
            side.at
        );
        // A target straight above him: no way to face, so above his feet.
        let above = guard_whoosh(feet, feet + Vec3::Y * 2.0);
        assert!(
            above
                .at
                .is_some_and(|at| at.abs_diff_eq(Vec3::new(2.0, 1.8, -3.0), 1e-5)),
            "{:?}",
            above.at
        );
        let thud = player_thud();
        assert_eq!(thud.sound, SoundId::PlayerThud);
        assert_eq!(thud.at, None);
        let clang = steel_clang(feet, Vec3::new(4.0, 1.5, -3.0));
        assert_eq!(clang.sound, SoundId::SteelClang);
        assert!(
            clang
                .at
                .is_some_and(|at| at.abs_diff_eq(Vec3::new(3.0, 2.3, -3.0), 1e-5)),
            "{:?}",
            clang.at
        );
    }
}
