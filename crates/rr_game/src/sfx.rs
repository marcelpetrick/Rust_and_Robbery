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
    /// Bow string creaking under tension.
    BowCreak,
    /// Bow string released.
    BowRelease,
    /// Arrow hitting wood, straw or stone.
    ArrowImpact,
    /// A flame dying.
    Hiss,
    /// A door swinging.
    DoorCreak,
    /// Blackjack on a head (or a straw dummy).
    BlackjackThud,
    /// Sword cutting air.
    SwordSwing,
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
}

impl SoundId {
    /// Every sound, in bank order.
    pub const ALL: [Self; 16] = [
        Self::BowCreak,
        Self::BowRelease,
        Self::ArrowImpact,
        Self::Hiss,
        Self::DoorCreak,
        Self::BlackjackThud,
        Self::SwordSwing,
        Self::AlertHorn,
        Self::CoinJingle,
        Self::Pickup,
        Self::BodyDrop,
        Self::Eat,
        Self::ChestLid,
        Self::ChestCreakFast,
        Self::ChestCreakSlow,
        Self::LockRattle,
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
    }
}
