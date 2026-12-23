// SPDX-License-Identifier: GPL-3.0-or-later
//! Text that the HUD font can show.
//!
//! The bundled UI font covers printable ASCII only. Every string that goes on
//! screen passes through [`hud_safe`] at the single point where it enters a
//! text widget. Typographic punctuation becomes its ASCII cousin, common
//! accented Latin letters lose their accents, and anything else becomes one
//! `?` per visible character, so a missing glyph never shows as a box.
//!
//! "Visible character" is a grapheme: a base character followed by any
//! combining marks, joiners, variation selectors or emoji modifiers, emoji
//! linked by a joiner, and a pair of regional indicators (a flag). This
//! covers the text the game produces without pulling in a full segmentation
//! table.

use std::borrow::Cow;

/// True when `c` is in the HUD font (printable ASCII, U+0020..=U+007E).
pub fn font_has(c: char) -> bool {
    (' '..='~').contains(&c)
}

/// True for characters that attach to the previous one and are not seen on
/// their own: combining marks, zero-width joiner, variation selectors and
/// emoji skin-tone modifiers.
pub fn is_extender(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{200D}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{E0100}'..='\u{E01EF}'
            | '\u{1F3FB}'..='\u{1F3FF}'
    )
}

/// True for the regional indicator letters that pair up into flags.
pub fn is_regional_indicator(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// True for characters that a zero-width joiner can join to an emoji
/// before it: Unicode's `Extended_Pictographic`, taken by whole blocks, so
/// some plain symbols and unassigned code points between them count too.
pub fn is_pictographic(c: char) -> bool {
    matches!(
        c,
        '\u{00A9}'
            | '\u{00AE}'
            | '\u{203C}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2194}'..='\u{21AA}'
            | '\u{231A}'..='\u{23FF}'
            | '\u{24C2}'
            | '\u{25AA}'..='\u{25FE}'
            | '\u{2600}'..='\u{27BF}'
            | '\u{2934}'..='\u{2935}'
            | '\u{2B05}'..='\u{2B55}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'..='\u{3299}'
            | '\u{1F000}'..='\u{1F1E5}'
            | '\u{1F200}'..='\u{1F3FA}'
            | '\u{1F400}'..='\u{1FAFF}'
            | '\u{1FC00}'..='\u{1FFFD}'
    )
}

/// Splits text into visible characters (see the module documentation).
pub fn graphemes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // The text so far ends in an emoji with nothing but extenders other
    // than a joiner after it.
    let mut emoji = false;
    // The last character is a joiner right after such an emoji.
    let mut joiner = false;
    let mut flag_open = false;
    for c in text.chars() {
        // Unicode rule GB11: a joiner joins an emoji to an emoji only.
        let linked = joiner && is_pictographic(c);
        let attach = linked || is_extender(c) || (flag_open && is_regional_indicator(c));
        match out.last_mut() {
            Some(last) if attach => {
                last.push(c);
                flag_open = false;
            }
            _ => {
                out.push(c.to_string());
                flag_open = is_regional_indicator(c);
            }
        }
        joiner = emoji && c == '\u{200D}';
        emoji = is_pictographic(c) || (emoji && is_extender(c) && !joiner);
    }
    out
}

/// ASCII stand-in for a typographic or accented character, if there is one.
pub fn fold_char(c: char) -> Option<&'static str> {
    let s = match c {
        '\u{2014}' => "--",
        '\u{2013}' | '\u{2010}' | '\u{2011}' | '\u{2212}' => "-",
        '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{2032}' => "'",
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{00AB}' | '\u{00BB}' => "\"",
        '\u{2026}' => "...",
        '\u{00B7}' | '\u{2022}' => "|",
        '\u{00A0}' | '\u{2009}' | '\u{202F}' => " ",
        '\u{00D7}' => "x",
        'À'..='Å' => "A",
        'Æ' => "AE",
        'Ç' => "C",
        'È'..='Ë' => "E",
        'Ì'..='Ï' => "I",
        'Ñ' => "N",
        'Ò'..='Ö' | 'Ø' => "O",
        'Ù'..='Ü' => "U",
        'Ý' => "Y",
        'ß' => "ss",
        'à'..='å' => "a",
        'æ' => "ae",
        'ç' => "c",
        'è'..='ë' => "e",
        'ì'..='ï' => "i",
        'ñ' => "n",
        'ò'..='ö' | 'ø' => "o",
        'ù'..='ü' => "u",
        'ý' | 'ÿ' => "y",
        _ => return None,
    };
    Some(s)
}

/// Text rewritten so every character is in the HUD font. Plain text, the
/// usual case, is passed through without a copy.
pub fn hud_safe(text: &str) -> Cow<'_, str> {
    if text.chars().all(|c| font_has(c) || c == '\n') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for g in graphemes(text) {
        let mut chars = g.chars();
        let base = chars.next().unwrap_or(' ');
        let rest_hidden = chars.all(is_extender);
        if font_has(base) && rest_hidden {
            out.push(base);
        } else if let Some(folded) = fold_char(base).filter(|_| rest_hidden) {
            out.push_str(folded);
        } else if base == '\n' {
            out.push('\n');
        } else {
            out.push('?');
        }
    }
    Cow::Owned(out)
}

/// Number of visible characters, for layout decisions.
pub fn visible_len(text: &str) -> usize {
    graphemes(text).len()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Code points mapped by a TrueType font's format-4 `cmap` subtable.
    /// Enough to check the bundled font; panics on malformed data.
    pub(crate) fn font_coverage(data: &[u8]) -> Vec<u32> {
        let u16_at = |o: usize| u32::from(u16::from_be_bytes([data[o], data[o + 1]]));
        let u32_at =
            |o: usize| u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
        let tables = u16_at(4) as usize;
        let cmap = (0..tables)
            .map(|i| 12 + 16 * i)
            .find(|&rec| &data[rec..rec + 4] == b"cmap")
            .map(|rec| u32_at(rec + 8) as usize)
            .expect("font has a cmap table");
        let subtables = u16_at(cmap + 2) as usize;
        let mut out = Vec::new();
        for i in 0..subtables {
            let start = cmap + u32_at(cmap + 4 + 8 * i + 4) as usize;
            if u16_at(start) != 4 {
                continue;
            }
            let segs = u16_at(start + 6) as usize / 2;
            for s in 0..segs {
                let end = u16_at(start + 14 + 2 * s);
                let begin = u16_at(start + 16 + 2 * segs + 2 * s);
                if begin != 0xFFFF {
                    out.extend(begin..=end);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Asserts that every character of `text` has a glyph in the HUD font.
    #[track_caller]
    pub(crate) fn assert_font_safe(text: &str) {
        let coverage = font_coverage(bevy::text::DEFAULT_FONT_DATA);
        for c in text.chars() {
            assert!(
                c == '\n' || coverage.binary_search(&u32::from(c)).is_ok(),
                "{c:?} (U+{:04X}) has no glyph in {text:?}",
                u32::from(c)
            );
        }
    }

    #[test]
    fn the_bundled_font_is_exactly_printable_ascii() {
        let coverage = font_coverage(bevy::text::DEFAULT_FONT_DATA);
        let ascii: Vec<u32> = (0x20..=0x7E).collect();
        assert_eq!(coverage, ascii);
        for c in [' ', 'A', '~', '|'] {
            assert!(font_has(c));
        }
        for c in ['\u{1F}', '\u{7F}', 'é', '·', '—'] {
            assert!(!font_has(c));
        }
    }

    #[test]
    fn plain_ascii_is_unchanged() {
        let s = "Standing, still | Health 100/100 [F] Take the spoon!";
        assert_eq!(hud_safe(s), s);
        assert_eq!(hud_safe("line one\nline two"), "line one\nline two");
    }

    #[test]
    fn typography_and_accents_fold_to_ascii() {
        assert_eq!(
            hud_safe("Oi, no napping on duty— oh."),
            "Oi, no napping on duty-- oh."
        );
        assert_eq!(hud_safe("a – b · c… “q” ‘s’"), "a - b | c... \"q\" 's'");
        assert_eq!(
            hud_safe("Grüße aus Köln, ça va? Ærø"),
            "Grusse aus Koln, ca va? AEro"
        );
        assert_eq!(
            hud_safe("ÀÉÎÕÜÑÇÝ àéîõüñçýÿ æ ø Ø"),
            "AEIOUNCY aeiouncyy ae o O"
        );
        assert_eq!(hud_safe("2\u{00D7}3\u{00A0}m"), "2x3 m");
    }

    #[test]
    fn combining_marks_stay_with_their_letter() {
        // "e" + combining acute is one visible character: an accented e.
        assert_eq!(hud_safe("Cafe\u{0301}"), "Cafe");
        assert_eq!(visible_len("Cafe\u{0301}"), 4);
        // A folded letter with an extra mark keeps its base letter only.
        assert_eq!(hud_safe("\u{00E9}\u{0323}"), "e");
        // A mark on an unsupported base is still one "?".
        assert_eq!(hud_safe("\u{0436}\u{0301}x"), "?x");
    }

    #[test]
    fn other_scripts_and_emoji_become_one_mark_per_character() {
        assert_eq!(hud_safe("帳簿を盗め"), "?????");
        assert_eq!(hud_safe("Привет"), "??????");
        assert_eq!(hud_safe("Ring 💍!"), "Ring ?!");
        // Family emoji joined by ZWJ, a thumbs up with skin tone, a flag.
        assert_eq!(hud_safe("👨\u{200D}👩\u{200D}👧"), "?");
        assert_eq!(hud_safe("👍\u{1F3FD}"), "?");
        assert_eq!(hud_safe("🇩🇪🇫🇷"), "??");
        assert_eq!(hud_safe("☕\u{FE0F}"), "?");
        assert_eq!(visible_len("🇩🇪 ok"), 4);
        assert_eq!(hud_safe("\u{0301}x"), "?x");
        assert_eq!(hud_safe(""), "");
        // Line breaks survive the rewrite too.
        assert_eq!(hud_safe("Köln\nBonn"), "Koln\nBonn");
    }

    #[test]
    fn hud_text_copies_only_strings_that_need_rewriting() {
        let inputs = ["Loot: 5 crowns\nF: Take", "Health 100/100", "Köln"];
        let outputs = ["Loot: 5 crowns\nF: Take", "Health 100/100", "Koln"];
        let copied = std::array::from_fn(|i| {
            let input = inputs[i];
            let output = hud_safe(input);
            assert_eq!(output, outputs[i]);
            !std::ptr::eq(output.as_ptr(), input.as_ptr())
        });
        assert_eq!(copied, [false, false, true], "HUD string copies");
    }

    #[test]
    fn joined_letters_stay_letters_and_joined_emoji_show_as_one_mark() {
        // A joiner between letters joins nothing and is not drawn.
        assert_eq!(hud_safe("x a\u{200D}b y"), "x ab y");
        assert_eq!(hud_safe("a\u{200D}"), "a");
        // Joined emoji are one mark, also when the font has the first one.
        assert_eq!(graphemes("©\u{200D}👧"), vec!["©\u{200D}👧"]);
        assert_eq!(hud_safe("x ©\u{200D}👧 y"), "x ? y");
    }

    #[test]
    fn grapheme_splitting() {
        assert_eq!(graphemes("ab"), vec!["a", "b"]);
        assert_eq!(graphemes("e\u{0301}x"), vec!["e\u{0301}", "x"]);
        assert_eq!(graphemes("🇩🇪🇫"), vec!["🇩🇪", "🇫"]);
        // A joiner joins an emoji to an emoji and nothing else (GB11).
        assert_eq!(graphemes("a\u{200D}b"), vec!["a\u{200D}", "b"]);
        assert_eq!(graphemes("👩\u{200D}b"), vec!["👩\u{200D}", "b"]);
        assert_eq!(graphemes("a\u{200D}👩"), vec!["a\u{200D}", "👩"]);
        assert_eq!(graphemes("👩x\u{200D}👧"), vec!["👩", "x\u{200D}", "👧"]);
        assert_eq!(graphemes("👩\u{200D}\n"), vec!["👩\u{200D}", "\n"]);
        // Only the one joiner right after the emoji and its extenders.
        assert_eq!(
            graphemes("👩\u{200D}\u{200D}👧"),
            vec!["👩\u{200D}\u{200D}", "👧"]
        );
        // The first emoji may carry a skin tone or a variation selector.
        for joined in ["👩\u{200D}👧", "👍🏽\u{200D}👧", "❤\u{FE0F}\u{200D}🔥"] {
            assert_eq!(graphemes(joined), vec![joined]);
        }
        assert_eq!(hud_safe("é\u{200D}\nb"), "e\nb");
        assert!(is_extender('\u{200D}'));
        assert!(is_extender('\u{E0100}'));
        assert!(!is_extender('a'));
        assert!(is_regional_indicator('🇦'));
        assert!(!is_regional_indicator('A'));
        assert!(is_pictographic('☕'));
        assert!(!is_pictographic('帳'));
        // The edges next to the flag letters and the skin tones.
        assert!(is_pictographic('\u{1F1E5}'));
        assert!(!is_pictographic('\u{1F1E6}'));
        assert!(is_pictographic('\u{1F3FA}'));
        assert!(!is_pictographic('\u{1F3FB}'));
        assert_eq!(fold_char('q'), None);
    }

    #[test]
    fn folded_output_is_always_in_the_font() {
        let samples = [
            "Oi, no napping on duty— oh.",
            "Kaufmanns Siegelring 💍 — ein Erbstück",
            "Stiehl das Hauptbuch. 帳簿を盗め。",
            "café_spoon_☕ «quoted» ’tis",
            "\u{2010}\u{2011}\u{2212}\u{201A}\u{2032}\u{201E}\u{2022}\u{2009}\u{202F}",
        ];
        for s in samples {
            assert_font_safe(&hud_safe(s));
        }
    }
}
