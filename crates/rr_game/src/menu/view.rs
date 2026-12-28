// SPDX-License-Identifier: GPL-3.0-or-later
//! What the menu screens show, as plain data: titles, lines and rows with
//! their selection, so the drawing code only lays them out and tests can
//! read every word. Also the fixed menu keys and mouse selection.

use crate::input::{Action, InputBindings};
use bevy::input::ButtonInput;
use bevy::prelude::KeyCode;
use rr_core::campaign::{MissionId, mission_def};
use rr_core::journal::{LESSONS, fill_keys};
use rr_core::menu::{
    ConfirmChoice, MainMenu, MenuEntry, MenuInput, MenuPage, MissionStatus, preset_note, text,
};
use rr_core::mission::TutorialStep;
use rr_core::settings::GraphicsPreset;

/// How a screen is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// The parchment card with a list of rows.
    Card,
    /// The tavern job board with one notice per mission.
    Board,
    /// The parchment card with a long briefing.
    Briefing,
    /// The wide parchment card of the About page.
    About,
}

/// The mark on a job notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stamp {
    /// A plain row.
    None,
    /// A completed job, stamped DONE.
    Done,
    /// An open job.
    Open,
    /// A locked job: a sealed letter.
    Sealed,
}

/// What a click on a row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    /// Select the row with this index and confirm it.
    Pick(usize),
    /// Go back one page.
    Back,
}

/// One row on a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    /// Main text.
    pub label: String,
    /// Second line: a disabled reason, a best run or a locked reason.
    pub detail: Option<String>,
    /// Highlighted.
    pub selected: bool,
    /// Can be chosen.
    pub enabled: bool,
    /// Mark on a job notice.
    pub stamp: Stamp,
    /// What a click does.
    pub action: RowAction,
}

/// Everything a menu screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenView {
    /// Layout.
    pub layout: Layout,
    /// Heading.
    pub title: String,
    /// Lines under the heading.
    pub body: Vec<String>,
    /// Two-column lines (the controls).
    pub pairs: Vec<(String, String)>,
    /// Selectable rows.
    pub rows: Vec<RowView>,
    /// Key help at the bottom.
    pub footer: String,
}

/// Key help on pages with a list.
pub const LIST_KEYS: &str = "W/S or arrows: choose   Enter: take   Esc: back";
/// Key help on read-only pages.
pub const READ_KEYS: &str = "Enter or Esc: back";
/// Key help on the briefing.
pub const BRIEF_KEYS: &str = "Enter: take the job   Esc: back to the board";
/// Label of the back row.
pub const BACK: &str = "Back";
/// Label of the row that starts a briefed job.
pub const TAKE_JOB: &str = "Take the job";
/// Who is briefing, before the contact's name.
pub const BRIEF_BY: &str = "Briefing by";

/// The most visible characters a folder name takes in the old-saves notice
/// (WISH-085), so it fits the menu card.
pub const SAVES_PATH_MAX: usize = 40;

/// Marks the start of a shortened folder name.
const CUT: &str = "...";

/// A folder name the menu font can show, at most `max` visible characters
/// long: letters the font lacks are replaced as on the HUD
/// ([`crate::text::hud_safe`]), and a longer name keeps its end behind
/// "...". Counted and cut by visible character (grapheme).
pub fn short_path(path: &std::path::Path, max: usize) -> String {
    let name = path.to_string_lossy();
    let safe = crate::text::hud_safe(&name);
    let visible = crate::text::graphemes(&safe);
    if visible.len() <= max {
        return safe.into_owned();
    }
    let keep = max.saturating_sub(CUT.len());
    format!("{CUT}{}", visible[visible.len() - keep..].concat())
}

/// The notice about an old save folder left alone (WISH-085): `used` is
/// the folder the game saves to, `old` the old one that still holds
/// saves, as the save rule names it (`saves`, relative to `start`, the
/// folder the game was started from). The notice names the old folder
/// from `start` on, so a player who started the game from a launcher can
/// find it. `None` without an old folder, or when the saves went back to
/// it (the platform folder could not be made).
pub fn saves_notice(
    used: &std::path::Path,
    old: Option<&std::path::Path>,
    start: &std::path::Path,
) -> Option<String> {
    old.filter(|old| *old != used).map(|old| {
        format!(
            "Your saves now live in {}. The old ones in {} are left alone; nobody has touched them.",
            short_path(used, SAVES_PATH_MAX),
            short_path(&start.join(old), SAVES_PATH_MAX)
        )
    })
}

/// Puts the old-saves notice on the main page, after a message and before
/// the tagline. Other pages stay as they are.
pub fn add_saves_notice(view: &mut ScreenView, menu: &MainMenu, line: Option<&str>) {
    if menu.page() == MenuPage::Main
        && let Some(line) = line
    {
        let at = view.body.len() - 1;
        view.body.insert(at, line.to_string());
    }
}

/// Actions on the controls page, in reading order, with their names.
pub const CONTROL_ACTIONS: [(Action, &str); 31] = [
    (Action::Forward, "Walk forwards"),
    (Action::Back, "Walk backwards"),
    (Action::Left, "Step left"),
    (Action::Right, "Step right"),
    (Action::Sprint, "Sprint"),
    (Action::Crouch, "Crouch"),
    (Action::Jump, "Jump or climb"),
    (Action::LeanLeft, "Lean left"),
    (Action::LeanRight, "Lean right"),
    (Action::Interact, "Take, open, use"),
    (Action::Primary, "Attack or draw the bow"),
    (Action::Cancel, "Block, or ease the bow"),
    (Action::Slot1, "Blackjack"),
    (Action::Slot2, "Sword"),
    (Action::Slot3, "Bow"),
    (Action::BroadheadArrow, "Broadhead arrow"),
    (Action::WaterArrow, "Water arrow"),
    (Action::FireArrow, "Fire arrow"),
    (Action::BluntArrow, "Blunt arrow"),
    (Action::PoisonArrow, "Poison arrow"),
    (Action::NextArrow, "Next arrow"),
    (Action::PrevArrow, "Previous arrow"),
    (Action::Eat, "Eat"),
    (Action::ThrowMeat, "Throw meat for a dog"),
    (Action::Map, "Map"),
    (Action::Inventory, "Lessons and tasks at a glance"),
    (Action::Journal, "Journal"),
    (Action::QuickSave, "Quicksave"),
    (Action::QuickLoad, "Quickload"),
    (Action::Restart, "Restart after a fall"),
    (Action::Pause, "Pause menu"),
];

/// The controls as (what, keys) pairs, read from the real bindings. An
/// action with several inputs lists them all.
pub fn control_pairs(bindings: &InputBindings) -> Vec<(String, String)> {
    CONTROL_ACTIONS
        .iter()
        .map(|(action, name)| {
            let keys: Vec<String> = bindings
                .bindings(*action)
                .iter()
                .map(|b| b.label())
                .collect();
            let keys = if keys.is_empty() {
                "(unbound)".to_string()
            } else {
                keys.join(" / ")
            };
            ((*name).to_string(), keys)
        })
        .collect()
}

fn row(label: &str, detail: Option<String>, selected: bool, action: RowAction) -> RowView {
    RowView {
        label: label.to_string(),
        detail,
        selected,
        enabled: true,
        stamp: Stamp::None,
        action,
    }
}

fn back_row() -> RowView {
    row(BACK, None, false, RowAction::Back)
}

/// The screen for the main menu state. `notice` is a message such as a
/// damaged save, shown under the title.
pub fn menu_view(menu: &MainMenu, bindings: &InputBindings, notice: Option<&str>) -> ScreenView {
    let page = menu.page();
    let mut body: Vec<String> = notice.into_iter().map(str::to_string).collect();
    body.extend(page.body().iter().map(|s| (*s).to_string()));
    let mut view = ScreenView {
        layout: Layout::Card,
        title: page.title().to_string(),
        body,
        pairs: Vec::new(),
        rows: Vec::new(),
        footer: LIST_KEYS.to_string(),
    };
    match page {
        MenuPage::Main => {
            view.rows = MenuEntry::ALL
                .iter()
                .enumerate()
                .map(|(i, e)| RowView {
                    enabled: menu.is_enabled(*e),
                    ..row(
                        e.label(),
                        menu.entry_note(*e).map(str::to_string),
                        menu.selected_entry() == *e,
                        RowAction::Pick(i),
                    )
                })
                .collect();
        }
        MenuPage::Missions => {
            view.layout = Layout::Board;
            view.rows = menu
                .missions()
                .iter()
                .enumerate()
                .map(|(i, m)| RowView {
                    enabled: m.is_playable(),
                    stamp: match m.status {
                        MissionStatus::Completed(_) => Stamp::Done,
                        MissionStatus::Playable => Stamp::Open,
                        MissionStatus::Locked => Stamp::Sealed,
                    },
                    ..row(
                        m.title,
                        Some(m.detail()),
                        menu.selected_mission() == Some(m.id),
                        RowAction::Pick(i),
                    )
                })
                .collect();
            view.rows.push(row(
                menu.free_choice_label(),
                Some(menu.free_choice_note().to_string()),
                menu.free_choice_selected(),
                RowAction::Pick(menu.missions().len()),
            ));
            view.rows.push(back_row());
        }
        MenuPage::Graphics => {
            // WISH-084: one row per preset with what it does, the preset in
            // use marked, then Back.
            view.body
                .extend(menu.graphics_override_note().map(str::to_string));
            view.rows = GraphicsPreset::ALL
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    row(
                        &menu.preset_label(*p),
                        Some(preset_note(*p).to_string()),
                        menu.selected_preset() == *p,
                        RowAction::Pick(i),
                    )
                })
                .collect();
            view.rows.push(back_row());
        }
        MenuPage::Controls => {
            view.pairs = control_pairs(bindings);
            view.rows.push(back_row());
            view.footer = READ_KEYS.to_string();
        }
        MenuPage::Credits => {
            view.body.push(crate::version::current());
            view.rows.push(back_row());
            view.footer = READ_KEYS.to_string();
        }
        MenuPage::About => {
            // WISH-028: the version line first, the libraries after the
            // fixed lines, and the note of a failed browser last, under the
            // address it points to.
            view.layout = Layout::About;
            let at = view.body.len() - page.body().len();
            view.body.insert(at, crate::version::current());
            view.body.push(crate::about::this_build_line());
            view.body.extend(menu.about_note().map(str::to_string));
            view.rows = vec![
                row(text::OPEN_PROJECT_PAGE, None, true, RowAction::Pick(0)),
                back_row(),
            ];
            view.footer = crate::about::ABOUT_KEYS.to_string();
        }
        MenuPage::ConfirmNewGame => {
            view.rows = [ConfirmChoice::Yes, ConfirmChoice::No]
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    row(
                        c.label(),
                        None,
                        menu.confirm_choice() == *c,
                        RowAction::Pick(i),
                    )
                })
                .collect();
        }
    }
    view
}

/// The briefing card of a mission: who briefs, the briefing with the
/// player's keys, the tutorial's numbered lessons from the one lesson list
/// (WISH-037), and the objectives.
pub fn briefing_view(id: MissionId, bindings: &InputBindings) -> ScreenView {
    let def = mission_def(id);
    let mut body = vec![
        format!("{BRIEF_BY} {}", def.contact),
        fill_keys(def.briefing, &|name| bindings.label_for_name(name)),
    ];
    if id == MissionId::Tutorial {
        let lessons: Vec<String> = TutorialStep::ALL.iter().map(|s| s.list_entry()).collect();
        body.push(format!("{LESSONS}: {}.", lessons.join("; ")));
    }
    body.extend(def.objectives.iter().map(|o| {
        let optional = if o.optional { " (optional)" } else { "" };
        format!("- {}{optional}", o.text)
    }));
    ScreenView {
        layout: Layout::Briefing,
        title: def.title.to_string(),
        body,
        pairs: Vec::new(),
        rows: vec![row(TAKE_JOB, None, true, RowAction::Pick(0)), back_row()],
        footer: BRIEF_KEYS.to_string(),
    }
}

/// Menu inputs from the keys pressed this frame: W/S or arrows move,
/// Enter or Space confirm, Esc goes back. Menu keys are fixed so a broken
/// binding can never lock the player in the menu.
pub fn menu_keys(keys: &ButtonInput<KeyCode>) -> Vec<MenuInput> {
    [
        (KeyCode::KeyW, MenuInput::Up),
        (KeyCode::ArrowUp, MenuInput::Up),
        (KeyCode::KeyS, MenuInput::Down),
        (KeyCode::ArrowDown, MenuInput::Down),
        (KeyCode::Enter, MenuInput::Confirm),
        (KeyCode::NumpadEnter, MenuInput::Confirm),
        (KeyCode::Space, MenuInput::Confirm),
        (KeyCode::Escape, MenuInput::Back),
    ]
    .into_iter()
    .filter(|(k, _)| keys.just_pressed(*k))
    .map(|(_, i)| i)
    .collect()
}

/// The index of the highlighted row of a menu page, if it has a list.
pub fn selected_row(menu: &MainMenu) -> Option<usize> {
    match menu.page() {
        MenuPage::Main => MenuEntry::ALL
            .iter()
            .position(|e| *e == menu.selected_entry()),
        // The free choice row follows the jobs.
        MenuPage::Missions => Some(
            menu.missions()
                .iter()
                .position(|m| Some(m.id) == menu.selected_mission())
                .unwrap_or(menu.missions().len()),
        ),
        MenuPage::Graphics => GraphicsPreset::ALL
            .iter()
            .position(|p| *p == menu.selected_preset()),
        MenuPage::ConfirmNewGame => Some(usize::from(menu.confirm_choice() == ConfirmChoice::No)),
        // Enter always opens the project page; the back row is taken by Esc.
        MenuPage::About => Some(0),
        MenuPage::Controls | MenuPage::Credits => None,
    }
}

/// Moves the highlight to row `index` (a mouse hover). Disabled rows and
/// pages without a list keep the highlight where it is. Returns true when
/// the highlight moved.
pub fn select_row(menu: &mut MainMenu, index: usize) -> bool {
    let Some(start) = selected_row(menu) else {
        return false;
    };
    if start == index {
        return false;
    }
    let steps = match menu.page() {
        MenuPage::Main => MenuEntry::ALL.len(),
        MenuPage::Missions => menu.missions().len() + 1,
        MenuPage::Graphics => GraphicsPreset::ALL.len(),
        _ => 2,
    };
    for _ in 0..steps {
        menu.apply(MenuInput::Down);
        if selected_row(menu) == Some(index) {
            return true;
        }
    }
    // Not reachable (a disabled entry): put the highlight back.
    while selected_row(menu) != Some(start) {
        menu.apply(MenuInput::Down);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_core::campaign::Profile;
    use std::path::Path;

    #[test]
    fn a_short_path_is_shown_whole_and_a_long_one_keeps_its_end() {
        // WISH-085: paths fit the card; the font shows ASCII, so other
        // letters become one stand-in each (`text::hud_safe`).
        assert_eq!(short_path(Path::new("saves"), 40), "saves");
        let long = Path::new("/home/someone/.local/share/rust_and_robbery/saves");
        assert_eq!(
            short_path(long, 40),
            "...e/.local/share/rust_and_robbery/saves"
        );
        assert_eq!(crate::text::visible_len(&short_path(long, 40)), 40);
        assert_eq!(short_path(long, 50), long.to_string_lossy());
        // Accents fold, other scripts and emoji become one ? per visible
        // character, also a family joined by joiners and a flag.
        assert_eq!(
            short_path(Path::new("/home/zoë/Спасти"), 40),
            "/home/zoe/??????"
        );
        let family = "/д/👨\u{200D}👩\u{200D}👧/🇩🇪/e\u{0301}";
        assert_eq!(short_path(Path::new(family), 40), "/?/?/?/e");
        // Cut by visible characters: never inside a joined emoji.
        let many = format!("/{}", "👨\u{200D}👩\u{200D}👧".repeat(50));
        let cut = short_path(Path::new(&many), 12);
        assert_eq!(cut, "...?????????");
        assert_eq!(crate::text::visible_len(&cut), 12);
    }

    #[test]
    fn the_old_saves_notice_names_both_folders_only_while_they_differ() {
        let used = Path::new("/data/rust_and_robbery/saves");
        let old = Path::new("saves");
        // The old folder is named from the start folder on, so a player
        // who started from a launcher can find it (shown as the HUD shows
        // letters the font lacks).
        let start = Path::new("/home/zoë/Spiele");
        let sep = std::path::MAIN_SEPARATOR;
        let line = saves_notice(used, Some(old), start);
        assert_eq!(
            line,
            Some(format!(
                "Your saves now live in /data/rust_and_robbery/saves. The old ones in \
/home/zoe/Spiele{sep}saves are left alone; nobody has touched them."
            ))
        );
        // An old folder given whole is named as it is.
        let whole = Path::new("/srv/alt/saves");
        assert!(
            saves_notice(used, Some(whole), start)
                .unwrap()
                .contains("The old ones in /srv/alt/saves are")
        );
        // No old saves, or the saves went back to the old folder after a
        // fallback: no notice.
        assert_eq!(saves_notice(used, None, start), None);
        assert_eq!(saves_notice(old, Some(old), start), None);
        // On the main page only, after a message and before the tagline.
        let menu = MainMenu::new(&Profile::new(), false);
        let mut v = menu_view(&menu, &InputBindings::default(), Some("Hm."));
        add_saves_notice(&mut v, &menu, line.as_deref());
        assert_eq!(
            v.body,
            vec![
                "Hm.".to_string(),
                line.clone().unwrap(),
                text::TAGLINE.to_string()
            ]
        );
        let mut v = menu_view(&menu, &InputBindings::default(), None);
        add_saves_notice(&mut v, &menu, None);
        assert_eq!(v.body, vec![text::TAGLINE.to_string()]);
        let jobs = crate::flow::menu_for(&Profile::new(), false, Some(MenuEntry::Missions));
        let mut v = menu_view(&jobs, &InputBindings::default(), None);
        add_saves_notice(&mut v, &jobs, line.as_deref());
        assert_eq!(v.body, vec![text::MISSIONS_NOTE.to_string()]);
    }

    #[test]
    fn the_graphics_page_shows_four_presets_with_their_lines_and_back() {
        // WISH-084.
        let mut menu = crate::flow::menu_for(&Profile::new(), false, Some(MenuEntry::Graphics));
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.layout, Layout::Card);
        assert_eq!(v.title, text::GRAPHICS);
        assert_eq!(v.body, vec![text::GRAPHICS_NOTE.to_string()]);
        let labels: Vec<&str> = v.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Low", "Medium", "High (in use)", "Ultra", "Back"]);
        assert_eq!(v.rows[0].detail.as_deref(), Some(text::GRAPHICS_LOW_NOTE));
        assert_eq!(v.rows[3].detail.as_deref(), Some(text::GRAPHICS_ULTRA_NOTE));
        assert!(v.rows[2].selected);
        assert_eq!(v.rows.iter().filter(|r| r.selected).count(), 1);
        assert_eq!(v.rows[3].action, RowAction::Pick(3));
        assert_eq!(v.rows[4], back_row());
        assert_eq!(v.footer, LIST_KEYS);
        // The mouse picks a preset; the highlight follows.
        assert_eq!(selected_row(&menu), Some(2));
        assert!(select_row(&mut menu, 0));
        assert_eq!(selected_row(&menu), Some(0));
        assert!(!select_row(&mut menu, 0));
        assert!(select_row(&mut menu, 3));
        assert_eq!(menu.selected_preset(), GraphicsPreset::Ultra);
        // A preset from the command line: the note says the saved one returns.
        menu.use_graphics(GraphicsPreset::Low);
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(
            v.body,
            vec![
                text::GRAPHICS_NOTE.to_string(),
                text::GRAPHICS_OVERRIDE.to_string()
            ]
        );
        assert_eq!(v.rows[0].label, "Low (in use)");
        assert_eq!(v.rows[2].label, "High (saved)");
    }

    fn press(keys: &[KeyCode]) -> Vec<MenuInput> {
        let mut input = ButtonInput::<KeyCode>::default();
        for k in keys {
            input.press(*k);
        }
        menu_keys(&input)
    }

    #[test]
    fn menu_keys_map_to_inputs() {
        assert_eq!(press(&[KeyCode::KeyW]), vec![MenuInput::Up]);
        assert_eq!(press(&[KeyCode::ArrowUp]), vec![MenuInput::Up]);
        assert_eq!(press(&[KeyCode::KeyS]), vec![MenuInput::Down]);
        assert_eq!(press(&[KeyCode::ArrowDown]), vec![MenuInput::Down]);
        assert_eq!(press(&[KeyCode::Enter]), vec![MenuInput::Confirm]);
        assert_eq!(press(&[KeyCode::NumpadEnter]), vec![MenuInput::Confirm]);
        assert_eq!(press(&[KeyCode::Space]), vec![MenuInput::Confirm]);
        assert_eq!(press(&[KeyCode::Escape]), vec![MenuInput::Back]);
        assert_eq!(press(&[KeyCode::KeyQ]), Vec::<MenuInput>::new());
        assert_eq!(
            press(&[KeyCode::Escape, KeyCode::KeyW]),
            vec![MenuInput::Up, MenuInput::Back]
        );
    }

    #[test]
    fn the_main_page_lists_eight_entries_with_continue_disabled() {
        let menu = MainMenu::new(&Profile::new(), false);
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.layout, Layout::Card);
        assert_eq!(v.title, "Rust & Robbery");
        assert_eq!(v.body, vec![text::TAGLINE.to_string()]);
        let labels: Vec<&str> = v.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Continue", "New game", "Missions", "Controls", "Graphics", "Credits", "About",
                "Quit"
            ]
        );
        assert!(!v.rows[0].enabled);
        assert_eq!(v.rows[0].detail.as_deref(), Some(text::CONTINUE_DISABLED));
        assert!(v.rows[1].selected && v.rows[1].enabled);
        assert_eq!(v.rows.iter().filter(|r| r.selected).count(), 1);
        assert_eq!(v.rows[7].action, RowAction::Pick(7));
        assert_eq!(v.footer, LIST_KEYS);
        let noted = menu_view(&menu, &InputBindings::default(), Some("Hm."));
        assert_eq!(noted.body[0], "Hm.");
    }

    fn missions_menu(profile: &Profile) -> MainMenu {
        let mut menu = MainMenu::new(profile, false);
        menu.apply(MenuInput::Down);
        menu.apply(MenuInput::Confirm);
        menu
    }

    #[test]
    fn the_job_board_stamps_done_open_and_sealed_jobs() {
        let mut profile = Profile::new();
        profile.free_choice = false;
        profile.completed.push(MissionId::Tutorial);
        let menu = missions_menu(&profile);
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.layout, Layout::Board);
        assert_eq!(v.title, text::MISSIONS_TITLE);
        let stamps: Vec<Stamp> = v.rows.iter().map(|r| r.stamp).collect();
        assert_eq!(
            stamps,
            [
                Stamp::Done,
                Stamp::Open,
                Stamp::Sealed,
                Stamp::None,
                Stamp::None
            ]
        );
        assert_eq!(v.rows[1].label, "The Merchant's Mansion");
        assert!(v.rows[1].selected);
        assert!(!v.rows[2].enabled);
        assert_eq!(v.rows[2].detail.as_deref(), Some(text::LOCKED_WAREHOUSE));
        assert_eq!(v.rows[3].label, text::FREE_CHOICE_OFF);
        assert_eq!(
            v.rows[3].detail.as_deref(),
            Some(text::FREE_CHOICE_OFF_NOTE)
        );
        assert_eq!(v.rows[3].action, RowAction::Pick(3));
        assert!(!v.rows[3].selected);
        assert_eq!(v.rows[4].action, RowAction::Back);
    }

    #[test]
    fn free_choice_opens_every_notice_and_its_row_can_be_picked() {
        let mut menu = missions_menu(&Profile::new());
        let v = menu_view(&menu, &InputBindings::default(), None);
        let stamps: Vec<Stamp> = v.rows.iter().map(|r| r.stamp).collect();
        assert_eq!(
            stamps,
            [
                Stamp::Open,
                Stamp::Open,
                Stamp::Open,
                Stamp::None,
                Stamp::None
            ]
        );
        assert!(v.rows.iter().all(|r| r.enabled));
        assert_eq!(v.rows[3].label, text::FREE_CHOICE_ON);
        assert_eq!(selected_row(&menu), Some(0));
        assert!(select_row(&mut menu, 3));
        assert_eq!(selected_row(&menu), Some(3));
        assert!(menu.free_choice_selected());
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert!(v.rows[3].selected);
        assert!(!v.rows[0].selected);
        assert_eq!(
            click_free_choice(&mut menu),
            rr_core::menu::MenuCommand::SetFreeChoice(false)
        );
    }

    fn click_free_choice(menu: &mut MainMenu) -> rr_core::menu::MenuCommand {
        menu.apply(MenuInput::Confirm)
    }

    #[test]
    fn controls_come_from_the_bindings() {
        let mut bindings = InputBindings::default();
        bindings.rebind(Action::Map, crate::input::Binding::Key(KeyCode::KeyK));
        bindings.map.remove(&Action::Eat);
        let pairs = control_pairs(&bindings);
        assert_eq!(pairs.len(), CONTROL_ACTIONS.len());
        assert_eq!(
            pairs[0],
            ("Walk forwards".to_string(), "W / Up".to_string())
        );
        assert!(pairs.contains(&("Map".to_string(), "K".to_string())));
        assert!(pairs.contains(&("Eat".to_string(), "(unbound)".to_string())));
        // Slot 1 is the blackjack and slot 2 the sword, as in the rules.
        assert!(pairs.contains(&("Blackjack".to_string(), "1".to_string())));
        assert!(pairs.contains(&("Sword".to_string(), "2".to_string())));
        // The right mouse button blocks with the sword and eases the bow.
        assert!(pairs.contains(&(
            "Block, or ease the bow".to_string(),
            "Right Mouse".to_string()
        )));
        for (name, key) in [
            ("Broadhead arrow", "4"),
            ("Water arrow", "5"),
            ("Fire arrow", "6"),
            ("Blunt arrow", "7"),
            ("Poison arrow", "8"),
        ] {
            assert!(
                pairs.contains(&(name.to_string(), key.to_string())),
                "{name}"
            );
        }
        let mut menu = MainMenu::new(&Profile::new(), false);
        menu.apply(MenuInput::Down);
        menu.apply(MenuInput::Down);
        menu.apply(MenuInput::Confirm);
        let v = menu_view(&menu, &bindings, None);
        assert_eq!(v.title, text::CONTROLS);
        assert_eq!(v.pairs, pairs);
        assert_eq!(v.footer, READ_KEYS);
        assert_eq!(v.rows, vec![back_row()]);
        assert_eq!(selected_row(&menu), None);
        assert!(!select_row(&mut menu, 0));
    }

    #[test]
    fn credits_and_the_confirmation_have_their_rows() {
        let mut profile = Profile::new();
        profile.completed.push(MissionId::Tutorial);
        let mut menu = MainMenu::new(&profile, false);
        for _ in 0..4 {
            menu.apply(MenuInput::Down);
        }
        menu.apply(MenuInput::Confirm);
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.title, text::CREDITS_LABEL);
        // WISH-025: the last credits line says which build runs.
        assert_eq!(v.body.len(), text::CREDITS.len() + 1);
        assert_eq!(v.body.last(), Some(&crate::version::current()));
        assert_eq!(v.rows.len(), 1);
        menu.apply(MenuInput::Back);
        for _ in 0..4 {
            menu.apply(MenuInput::Up);
        }
        assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
        menu.apply(MenuInput::Confirm);
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.title, text::CONFIRM_TITLE);
        assert_eq!(v.rows[0].label, text::CONFIRM_YES);
        assert!(v.rows[1].selected);
        assert_eq!(selected_row(&menu), Some(1));
        assert!(select_row(&mut menu, 0));
        assert_eq!(menu.confirm_choice(), ConfirmChoice::Yes);
    }

    fn about_menu() -> MainMenu {
        crate::flow::menu_for(&Profile::new(), false, Some(MenuEntry::About))
    }

    #[test]
    fn the_about_page_names_the_build_the_makers_and_the_libraries() {
        // WISH-028.
        let mut menu = about_menu();
        let v = menu_view(&menu, &InputBindings::default(), None);
        assert_eq!(v.layout, Layout::About);
        assert_eq!(v.title, text::ABOUT_LABEL);
        let mut body = vec![crate::version::current()];
        body.extend(text::ABOUT.map(str::to_string));
        body.push(crate::about::this_build_line());
        assert_eq!(v.body, body);
        assert_eq!(
            v.rows,
            vec![
                row(text::OPEN_PROJECT_PAGE, None, true, RowAction::Pick(0)),
                back_row()
            ]
        );
        assert_eq!(v.footer, crate::about::ABOUT_KEYS);
        assert_eq!(selected_row(&menu), Some(0));
        assert!(!select_row(&mut menu, 0));
        assert!(!select_row(&mut menu, 1));
        assert_eq!(menu.page(), MenuPage::About);
        // A notice (a damaged save) still comes first; the note of a
        // failed browser comes last, under the address.
        menu.note_link_failed();
        let v = menu_view(&menu, &InputBindings::default(), Some("Hm."));
        assert_eq!(v.body[0], "Hm.");
        assert_eq!(v.body[1], crate::version::current());
        assert_eq!(v.body[2], text::ABOUT[0]);
        assert_eq!(v.body.last().map(String::as_str), Some(text::OPEN_FAILED));
        assert_eq!(v.body.len(), body.len() + 2);
    }

    #[test]
    fn the_briefing_names_the_contact_and_the_objectives() {
        let v = briefing_view(MissionId::Mansion, &InputBindings::default());
        assert_eq!(v.layout, Layout::Briefing);
        assert_eq!(v.title, "The Merchant's Mansion");
        assert_eq!(v.body[0], "Briefing by Mother Wrenna");
        assert!(v.body[1].starts_with("Sit down, dear"));
        // The briefing names the player's keys, never a placeholder.
        assert!(v.body[1].contains("walk into the trunk with W to climb it"));
        assert!(!v.body.iter().any(|l| l.contains(['{', '}'])));
        assert!(v.body.contains(
            &"- Find the Embarrassing Love Letters hidden in the library. (optional)".to_string()
        ));
        assert!(
            v.body
                .contains(&"- Get back to Mother Wrenna's turnip cart.".to_string())
        );
        assert_eq!(v.rows[0].label, TAKE_JOB);
        assert_eq!(v.rows[1].action, RowAction::Back);
        assert_eq!(v.footer, BRIEF_KEYS);
    }

    #[test]
    fn the_tutorial_briefing_lists_the_numbered_lessons_and_the_keys() {
        // WISH-037: the briefing reads the one lesson list and the bindings.
        let mut bindings = InputBindings::default();
        bindings.rebind(Action::Journal, crate::input::Binding::Key(KeyCode::KeyK));
        let v = briefing_view(MissionId::Tutorial, &bindings);
        assert_eq!(v.body[0], "Briefing by Old Benedikt");
        assert!(v.body[1].contains("eleven lessons, in order"));
        assert!(v.body[1].contains("Press Tab for the list of lessons, or K for your journal"));
        assert_eq!(
            v.body[2],
            "Lessons, in order: 1. Look around and walk; 2. Sprint; 3. Crouch through the \
tunnel; 4. Jump onto the crates; 5. Climb the ladder to the rampart; 6. Pinch out the candle; \
7. Sneak past Gerald; 8. Take the bow; 9. Hit two straw targets; 10. Blackjack the dummy from \
behind; 11. Take the lucky spoon and leave by the gate unseen."
        );
        assert_eq!(
            v.body[3..],
            [
                "- Take Benedikt's lucky spoon",
                "- Leave through the gate unseen, once every lesson is done",
                "- Find the silver goblet on the crates (optional)",
                "- Pocket the coin purse on the rampart (optional)",
            ]
        );
        assert!(!v.body.iter().any(|l| l.contains(['{', '}'])));
    }

    #[test]
    fn the_controls_name_the_real_slots() {
        // Slot 1 holds the blackjack and slot 2 the sword
        // (`rr_core::inventory`), and the controls page says so.
        let pairs = control_pairs(&InputBindings::default());
        assert!(pairs.contains(&("Blackjack".to_string(), "1".to_string())));
        assert!(pairs.contains(&("Sword".to_string(), "2".to_string())));
        assert_eq!(
            rr_core::inventory::slot(1),
            Some(rr_core::inventory::Equip::Blackjack)
        );
        assert_eq!(
            rr_core::inventory::slot(2),
            Some(rr_core::inventory::Equip::Sword)
        );
    }

    #[test]
    fn hovering_selects_enabled_rows_only() {
        let mut menu = MainMenu::new(&Profile::new(), false);
        assert_eq!(selected_row(&menu), Some(1));
        assert!(!select_row(&mut menu, 1));
        assert!(select_row(&mut menu, 5));
        assert_eq!(menu.selected_entry(), MenuEntry::Credits);
        // Continue is disabled without a quicksave.
        assert!(!select_row(&mut menu, 0));
        assert_eq!(menu.selected_entry(), MenuEntry::Credits);
        let mut board = missions_menu(&Profile::new());
        assert!(select_row(&mut board, 2));
        assert_eq!(board.selected_mission(), Some(MissionId::Warehouse));
    }
}
