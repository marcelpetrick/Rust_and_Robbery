// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard voice lines.
//!
//! Each variant names a situation; its number picks one of several lines,
//! chosen with the guard's seeded generator.

use serde::{Deserialize, Serialize};

use crate::rng::SplitMix64;

const SUSPICIOUS: &[&str] = &[
    "Hello? ...Is that you, Gerald?",
    "Probably rats. Big rats. Rats with boots.",
    "I'm not scared. I'm just standing very still on purpose.",
    "If that's the cat again, I'm telling the cook.",
    "Did that shadow move, or did I?",
];

const INVESTIGATING: &[&str] = &[
    "Right. I'm coming over there. Slowly. With dignity.",
    "Whoever's there, I'm armed. Mostly with opinions.",
    "I'll just have a look. A quick look. A brave, quick look.",
    "If this is a prank, Gerald, it isn't funny.",
];

const SPOTTED: &[&str] = &[
    "There you are! Stop being there!",
    "Oi! You! Yes, you, the suspicious one!",
    "I see you! Er... stop. Please?",
    "Got you now, shadow-lurker!",
];

const ALERTED: &[&str] = &[
    "THIEF! Somebody fetch someone braver!",
    "Intruder! Everyone panic in an orderly fashion!",
    "Alarm! Alarm! ...How do you raise an alarm again?",
    "Thief in the house! And I just mopped!",
];

const LOST_TARGET: &[&str] = &[
    "Where'd they go? Where does anyone go?",
    "Come out! I promise to only arrest you a little!",
    "They were right here. Rooms don't just eat people.",
    "Lost them. Don't tell the captain.",
];

const SEARCH_GIVE_UP: &[&str] = &[
    "Must've been the wind. The wind that wears boots.",
    "Nothing here. Nothing I wanted to find, anyway.",
    "Well, I looked. That counts as looking.",
    "Probably my imagination. It's very sneaky.",
];

const BODY_FOUND: &[&str] = &[
    "Oi, no napping on duty— oh.",
    "Bertram? Bertram! Who's going to finish your shift?",
    "Man down! Well, man lying down. Same thing.",
    "Somebody has been very rude to Hugo.",
];

const BACK_TO_ROUTINE: &[&str] = &[
    "Back to the rounds. The glorious, endless rounds.",
    "Right. Where was I? Walking. I was walking.",
    "Nothing to report. As usual. Thank goodness.",
    "False alarm. Don't write that down.",
];

const ALLY_CALL: &[&str] = &[
    "Coming! Walking briskly!",
    "Hold on, I'll help! From a sensible distance!",
    "On my way! Don't let them leave before I'm ready!",
    "Coming! Somebody tell me what I'm coming for!",
];

const HURT: &[&str] = &[
    "Ow! Who's throwing sticks?",
    "Argh! That was my good arm!",
    "Ow! Rude!",
    "Something bit me! Something pointy!",
];

/// As many lines as [`HURT`], so that a guard's seeded generator picks the
/// same place in either list.
const CUT: &[&str] = &[
    "Ow! That's sharp, that is!",
    "Hey! I only just had this tunic mended!",
    "Right. Now it's personal.",
    "Ow! Wait, wait! I wasn't ready!",
];

/// A guard voice line: the situation plus which of its lines to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bark {
    /// Heard or glimpsed something odd.
    Suspicious(u8),
    /// Walking over to check.
    Investigating(u8),
    /// Sees the intruder clearly.
    Spotted(u8),
    /// Confirmed threat; raising the alarm.
    Alerted(u8),
    /// Lost sight during a chase.
    LostTarget(u8),
    /// Search ended without result.
    SearchGiveUp(u8),
    /// Found an unconscious or dead colleague.
    BodyFound(u8),
    /// Calming down and resuming the patrol.
    BackToRoutine(u8),
    /// Answering a colleague's call for help.
    AllyCall(u8),
    /// Hit by an arrow, a dart or something thrown, or startled by a blow.
    Hurt(u8),
    /// Wounded by a sword (plan v0.10.0, D9). A new variant, so that a
    /// `Hurt` waiting in a version 4 save still loads.
    Cut(u8),
}

impl Bark {
    /// Constructors for every situation, for tables and tests.
    pub const KINDS: [fn(u8) -> Self; 11] = [
        Self::Suspicious,
        Self::Investigating,
        Self::Spotted,
        Self::Alerted,
        Self::LostTarget,
        Self::SearchGiveUp,
        Self::BodyFound,
        Self::BackToRoutine,
        Self::AllyCall,
        Self::Hurt,
        Self::Cut,
    ];

    /// Picks one line for the situation `kind` (for example `Bark::Alerted`).
    pub fn pick(kind: fn(u8) -> Self, rng: &mut SplitMix64) -> Self {
        let count = kind(0).lines().len() as u32;
        kind(rng.below(count) as u8)
    }

    fn parts(self) -> (&'static [&'static str], u8) {
        match self {
            Self::Suspicious(i) => (SUSPICIOUS, i),
            Self::Investigating(i) => (INVESTIGATING, i),
            Self::Spotted(i) => (SPOTTED, i),
            Self::Alerted(i) => (ALERTED, i),
            Self::LostTarget(i) => (LOST_TARGET, i),
            Self::SearchGiveUp(i) => (SEARCH_GIVE_UP, i),
            Self::BodyFound(i) => (BODY_FOUND, i),
            Self::BackToRoutine(i) => (BACK_TO_ROUTINE, i),
            Self::AllyCall(i) => (ALLY_CALL, i),
            Self::Hurt(i) => (HURT, i),
            Self::Cut(i) => (CUT, i),
        }
    }

    /// All lines for this bark's situation.
    pub fn lines(self) -> &'static [&'static str] {
        self.parts().0
    }

    /// Which line of the situation this is.
    pub fn variant(self) -> u8 {
        self.parts().1
    }

    /// The text to say and subtitle. Out-of-range variants wrap around.
    pub fn line(self) -> &'static str {
        let (lines, i) = self.parts();
        lines[usize::from(i) % lines.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_situation_has_at_least_four_distinct_lines() {
        for kind in Bark::KINDS {
            let lines = kind(0).lines();
            assert!(lines.len() >= 4, "{:?}", kind(0));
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
    fn line_and_variant_select_text() {
        assert_eq!(Bark::Suspicious(0).line(), "Hello? ...Is that you, Gerald?");
        assert_eq!(
            Bark::Suspicious(1).line(),
            "Probably rats. Big rats. Rats with boots."
        );
        assert_eq!(
            Bark::SearchGiveUp(0).line(),
            "Must've been the wind. The wind that wears boots."
        );
        assert_eq!(
            Bark::Alerted(0).line(),
            "THIEF! Somebody fetch someone braver!"
        );
        assert_eq!(Bark::BodyFound(0).line(), "Oi, no napping on duty— oh.");
        assert_eq!(Bark::Hurt(2).line(), "Ow! Rude!");
        assert_eq!(Bark::Hurt(2).variant(), 2);
        // Wraps: Hurt has 4 lines, so 6 is line 2.
        assert_eq!(Bark::Hurt(6).line(), "Ow! Rude!");
        // Each line reads right after any cut, the first as well as a
        // second one.
        assert_eq!(Bark::Cut(0).line(), "Ow! That's sharp, that is!");
        assert_eq!(
            Bark::Cut(5).line(),
            "Hey! I only just had this tunic mended!"
        );
        assert_eq!(Bark::Cut(2).line(), "Right. Now it's personal.");
        assert_eq!(Bark::Cut(3).line(), "Ow! Wait, wait! I wasn't ready!");
        // The same count as the hurt lines: a seeded run picks the same
        // place in either list.
        assert_eq!(Bark::Cut(0).lines().len(), Bark::Hurt(0).lines().len());
    }

    #[test]
    fn each_kind_maps_to_its_own_table() {
        let firsts: Vec<&str> = Bark::KINDS.iter().map(|k| k(0).line()).collect();
        let mut unique = firsts.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), Bark::KINDS.len());
        assert_eq!(Bark::Investigating(0).lines().len(), 4);
        assert_eq!(Bark::Suspicious(0).lines().len(), 5);
        assert_eq!(Bark::Spotted(3).line(), "Got you now, shadow-lurker!");
        assert_eq!(
            Bark::LostTarget(3).line(),
            "Lost them. Don't tell the captain."
        );
        assert_eq!(
            Bark::BackToRoutine(3).line(),
            "False alarm. Don't write that down."
        );
        assert_eq!(Bark::AllyCall(0).line(), "Coming! Walking briskly!");
    }

    #[test]
    fn pick_is_seeded_and_in_range() {
        let mut a = SplitMix64::new(5);
        let mut b = SplitMix64::new(5);
        for kind in Bark::KINDS {
            let x = Bark::pick(kind, &mut a);
            let y = Bark::pick(kind, &mut b);
            assert_eq!(x, y);
            assert_eq!(x, kind(x.variant()));
            assert!(usize::from(x.variant()) < x.lines().len());
        }
    }

    #[test]
    fn pick_reaches_every_line() {
        let mut rng = SplitMix64::new(11);
        let mut seen = [false; 5];
        for _ in 0..200 {
            seen[usize::from(Bark::pick(Bark::Suspicious, &mut rng).variant())] = true;
        }
        assert_eq!(seen, [true; 5]);
    }
}
