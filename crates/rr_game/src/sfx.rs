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
}

impl SoundId {
    /// Every sound, in bank order.
    pub const ALL: [Self; 30] = [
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
        assert_eq!(SoundId::ALL.len(), 30);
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
    }
}
