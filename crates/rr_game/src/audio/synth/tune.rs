// SPDX-License-Identifier: GPL-3.0-or-later
//! An original tune for the harp (WISH-071): D Dorian, 6/8, a dotted
//! quarter at 54 per minute.
//!
//! The form is a two-bar opening of the left hand alone, then a first part
//! (A) played twice with a first and a second ending, then a second part (B)
//! played twice the same way. The left hand plays only open fifths and
//! octaves over the root of each bar, as a medieval harper would. The
//! melody stays in the mode (no C sharp: the B natural and the C natural
//! give it its old colour). Played through once the tune lasts 34 bars,
//! about 75.6 seconds; then it starts again.
//!
//! In a job the harp plays only three four-bar phrases of the tune, each
//! after a long silence ([`job_layout`]).

use super::Rng;

/// Eighth notes in one bar of 6/8.
pub(super) const BAR_EIGHTHS: u8 = 6;
/// One eighth note in seconds: a dotted quarter (three eighths) at 54 per
/// minute.
pub(super) const EIGHTH_SECS: f32 = 60.0 / 54.0 / 3.0;
/// One bar in seconds.
pub(super) const BAR_SECS: f32 = EIGHTH_SECS * BAR_EIGHTHS as f32;
/// Time between the strings of a rolled chord, low to high.
pub(super) const ROLL_SECS: f32 = 0.035;
/// The tune starts this late in its loop, so the first samples hold the
/// ringing tails of the last bar.
pub(super) const LEAD_SECS: f32 = 0.06;
/// Largest timing deviation of a note, in seconds.
pub(super) const TIMING_JITTER: f32 = 0.012;
/// Largest strength deviation of a note, as a fraction.
pub(super) const STRENGTH_JITTER: f32 = 0.08;
/// Seed of the timing and strength variation.
pub(super) const TUNE_SEED: u32 = 0x4A12_7071;
/// A melody note with no accent.
const MELODY: f32 = 0.78;
/// Extra strength on the first eighth of a bar.
const DOWNBEAT: f32 = 0.12;
/// Extra strength on the fourth eighth (the second beat of 6/8).
const BACKBEAT: f32 = 0.05;
/// The second part sings out a little more.
const SECOND_PART: f32 = 1.08;

/// A rest in a melody.
pub(super) const REST: u8 = 0;
// The notes in MIDI numbers (middle C is 60).
const C2: u8 = 36;
const D2: u8 = 38;
const F2: u8 = 41;
const G2: u8 = 43;
const A2: u8 = 45;
const C4: u8 = 60;
const D4: u8 = 62;
const E4: u8 = 64;
const F4: u8 = 65;
const G4: u8 = 67;
const A4: u8 = 69;
const B4: u8 = 71;
const C5: u8 = 72;
const D5: u8 = 74;
const E5: u8 = 76;
const F5: u8 = 77;

/// What the left hand plays in one bar: (eighth, interval above the root,
/// strength). Notes on the same eighth are rolled from low to high.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Figure {
    /// Root and fifth together, the octave on the second beat.
    Plain,
    /// A walking figure: root and fifth, octave, the fifth above the
    /// octave, octave.
    Flowing,
    /// A rolled closing chord: root, fifth and octave.
    Close,
}

impl Figure {
    /// The notes of the figure.
    pub(super) fn notes(self) -> &'static [(u8, u8, f32)] {
        match self {
            Self::Plain => &[(0, 0, 0.62), (0, 7, 0.5), (3, 12, 0.46)],
            Self::Flowing => &[
                (0, 0, 0.62),
                (0, 7, 0.5),
                (2, 12, 0.42),
                (3, 19, 0.4),
                (5, 12, 0.38),
            ],
            Self::Close => &[(0, 0, 0.66), (0, 7, 0.56), (0, 12, 0.5)],
        }
    }
}

/// One bar: the melody as (MIDI note or [`REST`], eighths), the root of
/// the left hand and its figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Bar {
    /// Melody notes and their lengths in eighths.
    pub melody: &'static [(u8, u8)],
    /// Lowest note of the left hand.
    pub root: u8,
    /// What the left hand plays.
    pub figure: Figure,
}

/// Shorthand for a bar.
pub(super) const fn bar(melody: &'static [(u8, u8)], root: u8, figure: Figure) -> Bar {
    Bar {
        melody,
        root,
        figure,
    }
}

/// The left hand alone, before the melody comes in.
const OPENING: [Bar; 2] = [
    bar(&[(REST, 6)], D2, Figure::Plain),
    bar(&[(REST, 6)], D2, Figure::Flowing),
];

/// The first part, up to its endings.
const A_HEAD: [Bar; 6] = [
    bar(
        &[(D4, 1), (A4, 2), (A4, 1), (G4, 1), (A4, 1)],
        D2,
        Figure::Plain,
    ),
    bar(&[(C5, 3), (B4, 1), (A4, 1), (G4, 1)], C2, Figure::Plain),
    bar(&[(A4, 2), (F4, 1), (G4, 2), (E4, 1)], A2, Figure::Plain),
    bar(&[(D4, 6)], D2, Figure::Flowing),
    bar(
        &[(F4, 1), (G4, 1), (A4, 1), (C5, 2), (A4, 1)],
        F2,
        Figure::Plain,
    ),
    bar(&[(B4, 2), (G4, 1), (A4, 3)], G2, Figure::Plain),
];

/// First ending of the first part: it stops open, on A.
const A_FIRST: [Bar; 2] = [
    bar(
        &[(G4, 1), (F4, 1), (E4, 1), (F4, 2), (G4, 1)],
        C2,
        Figure::Plain,
    ),
    bar(&[(A4, 6)], A2, Figure::Flowing),
];

/// Second ending of the first part: it comes home to D.
const A_SECOND: [Bar; 2] = [
    bar(
        &[(C5, 1), (B4, 1), (G4, 1), (A4, 2), (E4, 1)],
        A2,
        Figure::Plain,
    ),
    bar(&[(D4, 6)], D2, Figure::Close),
];

/// The second part, higher, up to its endings.
const B_HEAD: [Bar; 6] = [
    bar(&[(A4, 2), (D5, 1), (D5, 2), (E5, 1)], D2, Figure::Flowing),
    bar(&[(F5, 3), (E5, 1), (D5, 1), (C5, 1)], D2, Figure::Flowing),
    bar(&[(D5, 2), (A4, 1), (C5, 2), (B4, 1)], G2, Figure::Flowing),
    bar(&[(A4, 3), (G4, 1), (F4, 1), (G4, 1)], A2, Figure::Flowing),
    bar(&[(A4, 2), (D5, 1), (C5, 2), (A4, 1)], F2, Figure::Flowing),
    bar(&[(G4, 2), (B4, 1), (A4, 3)], G2, Figure::Flowing),
];

/// First ending of the second part: up to B, then open on A.
const B_FIRST: [Bar; 2] = [
    bar(&[(F4, 1), (G4, 1), (A4, 1), (B4, 3)], G2, Figure::Flowing),
    bar(&[(A4, 6)], A2, Figure::Flowing),
];

/// Second ending of the second part: down through the C natural to D.
const B_SECOND: [Bar; 2] = [
    bar(
        &[(F4, 1), (E4, 1), (D4, 1), (C4, 2), (E4, 1)],
        C2,
        Figure::Plain,
    ),
    bar(&[(D4, 6)], D2, Figure::Close),
];

/// A part of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    /// The left hand alone.
    Opening,
    /// The first part up to its endings.
    AHead,
    /// Its first ending.
    AFirst,
    /// Its second ending.
    ASecond,
    /// The second part up to its endings.
    BHead,
    /// Its first ending.
    BFirst,
    /// Its second ending.
    BSecond,
}

impl Section {
    /// The bars of the section.
    pub(super) fn bars(self) -> &'static [Bar] {
        match self {
            Self::Opening => &OPENING,
            Self::AHead => &A_HEAD,
            Self::AFirst => &A_FIRST,
            Self::ASecond => &A_SECOND,
            Self::BHead => &B_HEAD,
            Self::BFirst => &B_FIRST,
            Self::BSecond => &B_SECOND,
        }
    }

    /// True in the second part.
    pub(super) fn is_second_part(self) -> bool {
        matches!(self, Self::BHead | Self::BFirst | Self::BSecond)
    }
}

/// The form of the whole tune, once through.
pub(super) const FORM: [Section; 9] = [
    Section::Opening,
    Section::AHead,
    Section::AFirst,
    Section::AHead,
    Section::ASecond,
    Section::BHead,
    Section::BFirst,
    Section::BHead,
    Section::BSecond,
];

/// One pluck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Note {
    /// Start in seconds from the start of the loop.
    pub at: f32,
    /// MIDI note number.
    pub midi: u8,
    /// How hard the string is plucked, about 0.3 to 1.
    pub strength: f32,
}

/// Every bar of the tune once through, with whether it is in the second part.
pub(super) fn tune_bars() -> Vec<(Bar, bool)> {
    FORM.iter()
        .flat_map(|s| s.bars().iter().map(move |b| (*b, s.is_second_part())))
        .collect()
}

/// The plucks of `bars` played from `start` seconds, before any variation.
pub(super) fn plucks(bars: &[(Bar, bool)], start: f32) -> Vec<Note> {
    let mut notes = Vec::new();
    for (i, (bar, second)) in bars.iter().enumerate() {
        let bar_at = start + i as f32 * BAR_SECS;
        let lift = if *second { SECOND_PART } else { 1.0 };
        let mut eighth = 0_u8;
        for &(midi, len) in bar.melody {
            if midi != REST {
                notes.push(Note {
                    at: bar_at + f32::from(eighth) * EIGHTH_SECS,
                    midi,
                    strength: (MELODY + accent(eighth)) * lift,
                });
            }
            eighth += len;
        }
        let mut rolled = 0.0;
        let mut last_eighth = None;
        for &(eighth, interval, strength) in bar.figure.notes() {
            rolled = if last_eighth == Some(eighth) {
                rolled + ROLL_SECS
            } else {
                0.0
            };
            last_eighth = Some(eighth);
            notes.push(Note {
                at: bar_at + f32::from(eighth) * EIGHTH_SECS + rolled,
                midi: bar.root + interval,
                strength,
            });
        }
    }
    notes
}

/// Accent of a melody note on `eighth` of its bar.
fn accent(eighth: u8) -> f32 {
    match eighth {
        0 => DOWNBEAT,
        3 => BACKBEAT,
        _ => 0.0,
    }
}

/// Adds the small timing and strength variation of a player, the same for
/// every run of the same seed.
pub(super) fn humanize(notes: &mut [Note], seed: u32) {
    let mut rng = Rng::new(seed);
    for note in notes {
        note.at += rng.range(-TIMING_JITTER, TIMING_JITTER);
        note.strength *= rng.range(1.0 - STRENGTH_JITTER, 1.0 + STRENGTH_JITTER);
    }
}

/// The whole tune once through: its notes and its length in seconds.
pub(super) fn tune() -> (Vec<Note>, f32) {
    let bars = tune_bars();
    let mut notes = plucks(&bars, LEAD_SECS);
    humanize(&mut notes, TUNE_SEED);
    (notes, bars.len() as f32 * BAR_SECS)
}

/// The phrases the harp plays in a job, each with the silence before it in
/// seconds, and the silence after the last one.
pub(super) fn job_layout() -> (Vec<(f32, Vec<(Bar, bool)>)>, f32) {
    let phrase = |bars: &[Bar], second: bool| bars.iter().map(|b| (*b, second)).collect();
    let closing: Vec<Bar> = A_HEAD[4..].iter().chain(&A_SECOND).copied().collect();
    (
        vec![
            (18.0, phrase(&A_HEAD[..4], false)),
            (30.0, phrase(&B_HEAD[..4], true)),
            (26.0, phrase(&closing, false)),
        ],
        22.0,
    )
}

/// The job loop: its notes and its length in seconds.
pub(super) fn job_tune() -> (Vec<Note>, f32) {
    let (phrases, tail) = job_layout();
    let mut notes = Vec::new();
    let mut at = 0.0;
    for (silence, bars) in &phrases {
        at += silence;
        notes.extend(plucks(bars, at));
        at += bars.len() as f32 * BAR_SECS;
    }
    humanize(&mut notes, TUNE_SEED.wrapping_add(1));
    (notes, at + tail)
}
