// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu fonts, built into the binary: `UnifrakturMaguntia` for titles
//! and IM Fell English for everything else (both under the SIL Open Font
//! License, see `crates/rr_game/assets/fonts`).
//!
//! Runs without a text renderer (headless tests) have no font assets; the
//! menu then uses the default font handle, which nobody sees.

use bevy::prelude::*;
use bevy::text::FontSource;

/// `UnifrakturMaguntia`, for titles.
pub const TITLE_FONT: &[u8] = include_bytes!("../../assets/fonts/UnifrakturMaguntia-Book.ttf");
/// IM Fell English, for entries and running text.
pub const BODY_FONT: &[u8] = include_bytes!("../../assets/fonts/IMFellEnglish-Regular.ttf");

/// Handles of the menu fonts.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct MenuFonts {
    /// Blackletter for titles.
    pub title: Handle<Font>,
    /// Old-style roman for text.
    pub body: Handle<Font>,
}

impl MenuFonts {
    /// A title font at `size` pixels.
    pub fn title(&self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.title.clone()),
            ..TextFont::from_font_size(size)
        }
    }

    /// A text font at `size` pixels.
    pub fn body(&self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.body.clone()),
            ..TextFont::from_font_size(size)
        }
    }
}

/// Adds the fonts to the font assets, when there are any.
pub fn load_fonts(mut commands: Commands, fonts: Option<ResMut<Assets<Font>>>) {
    let loaded = fonts.map_or_else(MenuFonts::default, |mut fonts| MenuFonts {
        title: fonts.add(Font::from_bytes(TITLE_FONT.to_vec())),
        body: fonts.add(Font::from_bytes(BODY_FONT.to_vec())),
    });
    commands.insert_resource(loaded);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::font_coverage;

    /// The characters of `texts` that `font` has no glyph for.
    pub(crate) fn missing(font: &[u8], texts: &[String]) -> Vec<char> {
        let coverage = font_coverage(font);
        let mut out: Vec<char> = texts
            .iter()
            .flat_map(|t| t.chars())
            .filter(|c| *c != '\n' && coverage.binary_search(&u32::from(*c)).is_err())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    #[test]
    fn both_fonts_load_and_cover_ascii_letters() {
        for font in [TITLE_FONT, BODY_FONT] {
            let coverage = font_coverage(font);
            for c in ('A'..='Z').chain('a'..='z') {
                assert!(coverage.binary_search(&u32::from(c)).is_ok(), "{c}");
            }
        }
        let mut app = App::new();
        app.add_systems(Startup, load_fonts);
        app.update();
        assert_eq!(*app.world().resource::<MenuFonts>(), MenuFonts::default());
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Font>()
            .add_systems(Startup, load_fonts);
        app.update();
        let fonts = app.world().resource::<MenuFonts>().clone();
        assert_ne!(fonts.title, fonts.body);
        assert_eq!(app.world().resource::<Assets<Font>>().len(), 2);
        assert_eq!(
            fonts.title(40.0).font,
            FontSource::Handle(fonts.title.clone())
        );
        assert_eq!(
            fonts.body(18.0).font,
            FontSource::Handle(fonts.body.clone())
        );
    }

    #[test]
    fn every_menu_string_has_glyphs() {
        let core: Vec<String> = rr_core::menu::static_text()
            .into_iter()
            .map(str::to_string)
            .chain(std::iter::once(
                rr_core::menu::text::NUMBER_GLYPHS.to_string(),
            ))
            .collect();
        assert_eq!(missing(BODY_FONT, &core), Vec::<char>::new());
        let game = super::super::all_menu_text(&crate::input::InputBindings::default());
        assert_eq!(missing(BODY_FONT, &game), Vec::<char>::new());
        let titles = super::super::all_titles();
        assert_eq!(missing(TITLE_FONT, &titles), Vec::<char>::new());
        // The check finds what a font lacks.
        assert_eq!(
            missing(BODY_FONT, &["a\u{1F5DD}b".to_string()]),
            vec!['\u{1F5DD}']
        );
    }

    #[test]
    fn the_rewritten_texts_are_listed_and_have_glyphs() {
        // WISH-037: the rewritten texts. Menu and journal texts must be in
        // the lists the font check reads; HUD texts must be plain ASCII.
        use rr_core::campaign::{MissionId, mission_def};
        use rr_core::mission::TutorialStep;
        let b = crate::input::InputBindings::default();
        let listed: Vec<String> = super::super::all_menu_text(&b)
            .into_iter()
            .chain(rr_core::menu::static_text().into_iter().map(str::to_string))
            .collect();
        let mut menu: Vec<String> = vec![
            rr_core::journal::LESSONS.to_string(),
            rr_core::menu::text::MISSIONS_NOTE.to_string(),
            rr_core::menu::text::FREE_CHOICE_ON_NOTE.to_string(),
            rr_core::menu::text::FREE_CHOICE_OFF_NOTE.to_string(),
            "Lessons and tasks at a glance".to_string(),
        ];
        for id in MissionId::ALL {
            let v = crate::menu::view::briefing_view(id, &b);
            menu.extend(v.body);
            menu.extend(
                mission_def(id)
                    .objectives
                    .iter()
                    .map(|o| o.text.to_string()),
            );
        }
        menu.extend(TutorialStep::ALL.map(TutorialStep::list_entry));
        menu.extend(TutorialStep::ALL.map(|s| format!("Now: {}", s.label())));
        menu.extend(
            TutorialStep::ALL.map(|s| format!("Hint: {}", crate::tutorial::hint_for(s, &b))),
        );
        for s in &menu {
            assert!(
                listed.iter().any(|l| l.contains(s.as_str())),
                "not listed: {s}"
            );
        }
        assert_eq!(missing(BODY_FONT, &menu), Vec::<char>::new());
        let mut hud: Vec<String> = vec![
            crate::tutorial::SPOILED_LINE.to_string(),
            crate::tutorial::RETRY_LINE.to_string(),
            crate::tutorial::FAREWELL_LINE.to_string(),
        ];
        hud.extend(TutorialStep::ALL.map(|s| crate::tutorial::hint_line(s, &b)));
        hud.extend(TutorialStep::ALL.map(|s| s.mentor_line().to_string()));
        for s in &hud {
            assert!(s.chars().all(crate::text::font_has), "not plain ASCII: {s}");
        }
    }
}
