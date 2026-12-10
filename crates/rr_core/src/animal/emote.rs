// SPDX-License-Identifier: GPL-3.0-or-later
//! Animal sounds as subtitles.
//!
//! Each variant names a sound; its number picks one of several subtitle
//! lines, chosen with the animal's seeded generator.

use serde::{Deserialize, Serialize};

use crate::rng::SplitMix64;

const MEOW: &[&str] = &[
    "Mrrp? (Translation: who invited you?)",
    "Meow. (Translation: you are standing in my spot.)",
    "Mew. (Translation: I will remember your face.)",
    "Mrow? (Translation: state your business, biped.)",
];

const HISS: &[&str] = &[
    "Hssss! (Translation: one more step and I tell everyone.)",
    "Kkhhh! (Translation: personal space, please.)",
    "Hsst! (Translation: I have claws and a lawyer.)",
    "Hhhhss! (Translation: this is your final warning.)",
];

const SCREAM: &[&str] = &[
    "MRRRAAAOOOW! (Translation: THIEF! THIEF IN MY HOUSE!)",
    "YEEEOOOWWL! (Translation: everybody look over here!)",
    "RRAAAOOOWW! (Translation: I am telling the cook!)",
    "MAAAOOOOOW! (Translation: murder! Well, mild inconvenience!)",
];

const PURR: &[&str] = &[
    "Prrrrr. (Translation: you may live.)",
    "Rrrrrr. (Translation: acceptable shins.)",
    "Prrrp. (Translation: same time tomorrow.)",
    "Mrrrrr. (Translation: I have decided you are furniture.)",
];

const RUB_LEGS: &[&str] = &[
    "*rubs against your legs* (You are now covered in cat hair. And evidence.)",
    "*headbutts your ankle* (Translation: this leg belongs to me now.)",
    "*weaves between your feet* (Try not to trip. The cat is hoping you will.)",
    "*leans on your boot* (Translation: you smell like the larder. Good.)",
];

const GROWL: &[&str] = &[
    "Grrrr. (Translation: I know a stranger when I smell one.)",
    "Rrrrr... (Translation: who are you and what is in your pockets?)",
    "Grrmm. (Translation: I am thinking about barking. Don't make me.)",
    "Grrrrr. (Translation: you smell of fear and someone else's silver.)",
];

const BARK: &[&str] = &[
    "WOOF! WOOF! (Translation: INTRUDER! Also, hello!)",
    "RRUFF! (Translation: everyone wake up, there's a person!)",
    "WOOF! (Translation: I see you! I smell you! I bark at you!)",
    "BORK! BORK! (Translation: master, the house is being stolen!)",
];

const CHEW: &[&str] = &[
    "*chomp chomp* (Translation: what intruder?)",
    "*happy gnawing* (Translation: best day of my life.)",
    "*slobbery chewing* (Translation: you're alright, actually.)",
    "*crunch* (Translation: the guards can guard themselves.)",
];

const WHINE: &[&str] = &[
    "Hnnnn. (Translation: the meat is RIGHT THERE.)",
    "Whiiine. (Translation: life is unfair and so is that fence.)",
    "Mmmnnn. (Translation: you tease. You cruel, cruel tease.)",
    "Hnn-hnn. (Translation: I would have been your friend.)",
];

/// A sound an animal makes, with the subtitle line to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimalEmote {
    /// A cat noticing you and disapproving.
    Meow(u8),
    /// A cat warning you off.
    Hiss(u8),
    /// A cat telling the whole house about you.
    Scream(u8),
    /// A content cat.
    Purr(u8),
    /// A cat claiming your legs.
    RubLegs(u8),
    /// A dog with doubts about you.
    Growl(u8),
    /// A dog without doubts about you.
    Bark(u8),
    /// A dog busy with meat.
    Chew(u8),
    /// A dog that cannot reach its meat.
    Whine(u8),
}

impl AnimalEmote {
    /// Constructors for every sound, for tables and tests.
    pub const KINDS: [fn(u8) -> Self; 9] = [
        Self::Meow,
        Self::Hiss,
        Self::Scream,
        Self::Purr,
        Self::RubLegs,
        Self::Growl,
        Self::Bark,
        Self::Chew,
        Self::Whine,
    ];

    /// Picks one line for the sound `kind` (for example `AnimalEmote::Hiss`).
    pub fn pick(kind: fn(u8) -> Self, rng: &mut SplitMix64) -> Self {
        let count = kind(0).lines().len() as u32;
        kind(rng.below(count) as u8)
    }

    fn parts(self) -> (&'static [&'static str], u8) {
        match self {
            Self::Meow(i) => (MEOW, i),
            Self::Hiss(i) => (HISS, i),
            Self::Scream(i) => (SCREAM, i),
            Self::Purr(i) => (PURR, i),
            Self::RubLegs(i) => (RUB_LEGS, i),
            Self::Growl(i) => (GROWL, i),
            Self::Bark(i) => (BARK, i),
            Self::Chew(i) => (CHEW, i),
            Self::Whine(i) => (WHINE, i),
        }
    }

    /// All lines for this sound.
    pub fn lines(self) -> &'static [&'static str] {
        self.parts().0
    }

    /// Which line of the sound this is.
    pub fn variant(self) -> u8 {
        self.parts().1
    }

    /// The subtitle text. Out-of-range variants wrap around.
    pub fn line(self) -> &'static str {
        let (lines, i) = self.parts();
        lines[usize::from(i) % lines.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_four_distinct_non_empty_lines() {
        for kind in AnimalEmote::KINDS {
            let lines = kind(0).lines();
            assert_eq!(lines.len(), 4, "{:?}", kind(0));
            let mut sorted = lines.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), lines.len());
            for l in lines {
                assert_ne!(l.trim(), "");
            }
        }
    }

    #[test]
    fn each_kind_maps_to_its_own_table() {
        let expected = [
            "Mrrp? (Translation: who invited you?)",
            "Hssss! (Translation: one more step and I tell everyone.)",
            "MRRRAAAOOOW! (Translation: THIEF! THIEF IN MY HOUSE!)",
            "Prrrrr. (Translation: you may live.)",
            "*rubs against your legs* (You are now covered in cat hair. And evidence.)",
            "Grrrr. (Translation: I know a stranger when I smell one.)",
            "WOOF! WOOF! (Translation: INTRUDER! Also, hello!)",
            "*chomp chomp* (Translation: what intruder?)",
            "Hnnnn. (Translation: the meat is RIGHT THERE.)",
        ];
        for (kind, line) in AnimalEmote::KINDS.iter().zip(expected) {
            assert_eq!(kind(0).line(), line);
        }
    }

    #[test]
    fn line_variant_and_wrap() {
        assert_eq!(
            AnimalEmote::Hiss(2).line(),
            "Hsst! (Translation: I have claws and a lawyer.)"
        );
        assert_eq!(AnimalEmote::Hiss(2).variant(), 2);
        assert_eq!(AnimalEmote::Whine(3).variant(), 3);
        // Four lines each, so 6 wraps to line 2.
        assert_eq!(AnimalEmote::Bark(6).line(), AnimalEmote::Bark(2).line());
        assert_eq!(
            AnimalEmote::Bark(6).line(),
            "WOOF! (Translation: I see you! I smell you! I bark at you!)"
        );
    }

    #[test]
    fn pick_is_seeded_in_range_and_reaches_every_line() {
        let mut a = SplitMix64::new(5);
        let mut b = SplitMix64::new(5);
        for kind in AnimalEmote::KINDS {
            let x = AnimalEmote::pick(kind, &mut a);
            assert_eq!(x, AnimalEmote::pick(kind, &mut b));
            assert_eq!(x, kind(x.variant()));
            assert!(usize::from(x.variant()) < x.lines().len());
        }
        // Seed 0's first draw is 0xE220A8397B1DCDAF, which is 3 modulo 4.
        assert_eq!(
            AnimalEmote::pick(AnimalEmote::Meow, &mut SplitMix64::new(0)),
            AnimalEmote::Meow(3)
        );
        let mut rng = SplitMix64::new(11);
        let mut seen = [false; 4];
        for _ in 0..100 {
            seen[usize::from(AnimalEmote::pick(AnimalEmote::Purr, &mut rng).variant())] = true;
        }
        assert_eq!(seen, [true; 4]);
    }
}
