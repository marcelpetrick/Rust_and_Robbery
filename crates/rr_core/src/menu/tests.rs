// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the main menu rules.

use super::*;
use crate::campaign::{BestRun, MissionId, Profile, mission_def};
use crate::settings::GraphicsPreset;

fn profile(done: &[MissionId]) -> Profile {
    let mut p = Profile::new();
    for &id in done {
        p.record_completion(id, 10);
    }
    p
}

/// The same profile with free choice of jobs off: the campaign order.
fn strict(done: &[MissionId]) -> Profile {
    Profile {
        free_choice: false,
        ..profile(done)
    }
}

fn press(menu: &mut MainMenu, inputs: &[MenuInput]) -> Vec<MenuCommand> {
    inputs.iter().map(|&i| menu.apply(i)).collect()
}

const ALL_INPUTS: [MenuInput; 4] = [
    MenuInput::Up,
    MenuInput::Down,
    MenuInput::Confirm,
    MenuInput::Back,
];

#[test]
fn entries_have_fixed_order_and_labels() {
    assert_eq!(
        MenuEntry::ALL,
        [
            MenuEntry::Continue,
            MenuEntry::NewGame,
            MenuEntry::Missions,
            MenuEntry::Controls,
            MenuEntry::Graphics,
            MenuEntry::Credits,
            MenuEntry::About,
            MenuEntry::Quit,
        ]
    );
    let labels: Vec<&str> = MenuEntry::ALL.iter().map(|e| e.label()).collect();
    assert_eq!(
        labels,
        [
            "Continue", "New game", "Missions", "Controls", "Graphics", "Credits", "About", "Quit"
        ]
    );
}

#[test]
fn pages_have_titles() {
    assert_eq!(MenuPage::Main.title(), "Rust & Robbery");
    assert_eq!(MenuPage::Missions.title(), "Jobs");
    assert_eq!(MenuPage::Controls.title(), "Controls");
    assert_eq!(MenuPage::Graphics.title(), "Graphics");
    assert_eq!(MenuPage::Credits.title(), "Credits");
    assert_eq!(MenuPage::About.title(), "About");
    assert_eq!(MenuPage::ConfirmNewGame.title(), "Start over?");
}

#[test]
fn pages_have_body_text() {
    assert_eq!(MenuPage::Main.body(), ["A quiet hand is a rich hand."]);
    assert_eq!(MenuPage::Missions.body(), [text::MISSIONS_NOTE]);
    assert_eq!(MenuPage::Controls.body(), [text::CONTROLS_NOTE]);
    assert_eq!(MenuPage::Credits.body(), text::CREDITS);
    assert_eq!(MenuPage::Credits.body().len(), 7);
    assert_eq!(MenuPage::About.body(), text::ABOUT);
    assert_eq!(MenuPage::ConfirmNewGame.body(), [text::CONFIRM_TEXT]);
}

#[test]
fn fresh_profile_starts_on_new_game_with_continue_disabled() {
    let menu = MainMenu::new(&Profile::new(), false);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
    assert!(!menu.is_enabled(MenuEntry::Continue));
    for e in &MenuEntry::ALL[1..] {
        assert!(menu.is_enabled(*e), "{e:?}");
    }
    assert_eq!(
        menu.entry_note(MenuEntry::Continue),
        Some(text::CONTINUE_DISABLED)
    );
    assert_eq!(menu.entry_note(MenuEntry::NewGame), None);
}

#[test]
fn a_quicksave_starts_on_continue() {
    let mut menu = MainMenu::new(&Profile::new(), true);
    assert_eq!(menu.selected_entry(), MenuEntry::Continue);
    assert!(menu.is_enabled(MenuEntry::Continue));
    assert_eq!(menu.entry_note(MenuEntry::Continue), None);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::Continue);
}

#[test]
fn up_and_down_wrap_and_skip_continue_when_disabled() {
    let mut menu = MainMenu::new(&Profile::new(), false);
    let mut seen = Vec::new();
    for _ in 0..8 {
        assert_eq!(menu.apply(MenuInput::Down), MenuCommand::None);
        seen.push(menu.selected_entry());
    }
    assert_eq!(
        seen,
        [
            MenuEntry::Missions,
            MenuEntry::Controls,
            MenuEntry::Graphics,
            MenuEntry::Credits,
            MenuEntry::About,
            MenuEntry::Quit,
            MenuEntry::NewGame,
            MenuEntry::Missions,
        ]
    );
    // Up from New game wraps to Quit, skipping the disabled Continue.
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_entry(), MenuEntry::Quit);
}

#[test]
fn up_and_down_reach_continue_when_enabled() {
    let mut menu = MainMenu::new(&Profile::new(), true);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_entry(), MenuEntry::Quit);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_entry(), MenuEntry::Continue);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_entry(), MenuEntry::Continue);
}

#[test]
fn back_on_the_main_page_moves_to_quit_and_quit_quits() {
    let mut menu = MainMenu::new(&Profile::new(), false);
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.selected_entry(), MenuEntry::Quit);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::Quit);
}

#[test]
fn new_game_without_progress_starts_at_once() {
    let mut menu = MainMenu::new(&Profile::new(), false);
    assert!(!menu.has_progress());
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::NewGame);
}

#[test]
fn new_game_with_progress_asks_first_and_defaults_to_no() {
    for (done, quicksave) in [(&[MissionId::Tutorial][..], false), (&[][..], true)] {
        let mut menu = MainMenu::new(&profile(done), quicksave);
        assert!(menu.has_progress());
        if quicksave {
            menu.apply(MenuInput::Down);
        }
        assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
        assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
        assert_eq!(menu.page(), MenuPage::ConfirmNewGame);
        assert_eq!(menu.confirm_choice(), ConfirmChoice::No);
        // No: back to the main page, nothing happens.
        assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
        assert_eq!(menu.page(), MenuPage::Main);
        assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
    }
}

#[test]
fn confirm_page_toggles_and_yes_starts_a_new_game() {
    let mut menu = MainMenu::new(&profile(&[MissionId::Tutorial]), false);
    menu.apply(MenuInput::Confirm);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.confirm_choice(), ConfirmChoice::Yes);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.confirm_choice(), ConfirmChoice::No);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.confirm_choice(), ConfirmChoice::Yes);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.confirm_choice(), ConfirmChoice::No);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::NewGame);
}

#[test]
fn back_cancels_the_confirm_page_and_reopening_resets_to_no() {
    let mut menu = MainMenu::new(&profile(&[MissionId::Tutorial]), false);
    menu.apply(MenuInput::Confirm);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Main);
    menu.apply(MenuInput::Confirm);
    assert_eq!(menu.confirm_choice(), ConfirmChoice::No);
}

#[test]
fn confirm_choice_labels() {
    assert_eq!(ConfirmChoice::Yes.label(), "Yes, start over");
    assert_eq!(ConfirmChoice::No.label(), "No, keep my ill-gotten gains");
}

#[test]
fn controls_and_credits_are_read_only_pages() {
    for (downs, page) in [(2, MenuPage::Controls), (4, MenuPage::Credits)] {
        for leave in [MenuInput::Confirm, MenuInput::Back] {
            let mut menu = MainMenu::new(&Profile::new(), false);
            for _ in 0..downs {
                menu.apply(MenuInput::Down);
            }
            assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
            assert_eq!(menu.page(), page);
            assert_eq!(
                press(&mut menu, &[MenuInput::Up, MenuInput::Down]),
                [MenuCommand::None, MenuCommand::None]
            );
            assert_eq!(menu.page(), page);
            assert_eq!(menu.apply(leave), MenuCommand::None);
            assert_eq!(menu.page(), MenuPage::Main);
            assert_eq!(menu.selected_entry(), MenuEntry::ALL[1 + downs]);
        }
    }
}

/// The menu on the About page: five steps down from New game.
fn about_menu() -> MainMenu {
    let mut menu = MainMenu::new(&Profile::new(), false);
    for _ in 0..5 {
        menu.apply(MenuInput::Down);
    }
    assert_eq!(menu.selected_entry(), MenuEntry::About);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::About);
    menu
}

#[test]
fn the_about_page_opens_the_project_page_and_goes_back() {
    // WISH-028: Enter asks the game to open the project page and stays on
    // the page; Up and Down do nothing; Esc goes back to the About entry.
    let mut menu = about_menu();
    assert_eq!(menu.about_note(), None);
    assert_eq!(
        press(&mut menu, &[MenuInput::Up, MenuInput::Down]),
        [MenuCommand::None, MenuCommand::None]
    );
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::OpenProjectPage);
    assert_eq!(menu.page(), MenuPage::About);
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.selected_entry(), MenuEntry::About);
}

#[test]
fn a_failed_browser_shows_a_note_until_the_page_is_left() {
    let mut menu = about_menu();
    menu.note_link_failed();
    assert_eq!(menu.about_note(), Some(text::OPEN_FAILED));
    // Trying again keeps the note; leaving clears it.
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::OpenProjectPage);
    assert_eq!(menu.about_note(), Some(text::OPEN_FAILED));
    menu.apply(MenuInput::Back);
    assert_eq!(menu.about_note(), None);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::About);
    assert_eq!(menu.about_note(), None);
    // A note asked for on another page is never shown.
    let mut main = MainMenu::new(&Profile::new(), false);
    main.note_link_failed();
    assert_eq!(main.about_note(), None);
    for _ in 0..4 {
        main.apply(MenuInput::Down);
    }
    main.apply(MenuInput::Confirm);
    assert_eq!(main.about_note(), None);
}

#[test]
fn the_about_text_names_the_makers_the_author_and_the_project_page() {
    assert_eq!(
        text::PROJECT_URL,
        "https://github.com/marcelpetrick/Rust_and_Robbery"
    );
    assert_eq!(text::AUTHOR_MAIL, "mail@marcelpetrick.it");
    assert!(
        text::ABOUT[0].starts_with("Made by Garlic Buddies."),
        "{}",
        text::ABOUT[0]
    );
    assert_eq!(
        text::ABOUT[1],
        "Author: Marcel Petrick, mail@marcelpetrick.it"
    );
    assert_eq!(
        text::ABOUT[2],
        "Project page: https://github.com/marcelpetrick/Rust_and_Robbery"
    );
    assert!(
        text::ABOUT[3].starts_with("License: GPL-3.0-or-later."),
        "{}",
        text::ABOUT[3]
    );
    // WISH-029: the page names the CC0 scans next to what the game makes.
    assert!(
        text::ABOUT.contains(
            &"Art and sound: made by the game, in code, plus CC0 textures from ambientCG."
        ),
        "{:?}",
        text::ABOUT
    );
    assert_eq!(text::OPEN_PROJECT_PAGE, "Open the project page");
    assert_eq!(
        text::OPEN_FAILED,
        "Could not open the browser. The address is shown above."
    );
}

#[test]
fn locked_reasons_are_funny_and_specific() {
    assert_eq!(
        locked_reason(MissionId::Tutorial),
        "The practice yard is never locked. Old Benedikt lost the key years ago."
    );
    assert_eq!(
        locked_reason(MissionId::Mansion),
        "Wrenna does not hire strangers. Finish the practice yard first."
    );
    assert_eq!(
        locked_reason(MissionId::Warehouse),
        "The Harbour Guild only fears thieves with a reputation. Rob the merchant's mansion first."
    );
}

#[test]
fn mission_rows_follow_campaign_order_and_lock_rules() {
    let rows = mission_rows(&strict(&[]));
    let ids: Vec<MissionId> = rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, MissionId::ALL);
    for row in &rows {
        assert_eq!(row.title, mission_def(row.id).title);
    }
    assert_eq!(rows[0].status, MissionStatus::Playable);
    assert_eq!(rows[1].status, MissionStatus::Locked);
    assert_eq!(rows[2].status, MissionStatus::Locked);
    assert!(rows[0].is_playable());
    assert!(!rows[1].is_playable());

    let mut p = strict(&[MissionId::Tutorial]);
    p.record_best(MissionId::Tutorial, 15, 754);
    let rows = mission_rows(&p);
    assert_eq!(
        rows[0].status,
        MissionStatus::Completed(Some(BestRun {
            mission: MissionId::Tutorial,
            loot: 15,
            seconds: 754
        }))
    );
    assert_eq!(rows[1].status, MissionStatus::Playable);
    assert_eq!(rows[2].status, MissionStatus::Locked);
    assert!(rows[0].is_playable());

    let rows = mission_rows(&profile(&MissionId::ALL));
    for row in &rows {
        assert_eq!(row.status, MissionStatus::Completed(None));
    }
}

#[test]
fn free_choice_makes_every_job_playable_on_a_fresh_profile() {
    // WISH-036: the default profile opens every job.
    let rows = mission_rows(&Profile::new());
    let status: Vec<MissionStatus> = rows.iter().map(|r| r.status).collect();
    assert_eq!(status, [MissionStatus::Playable; 3]);
    let mut menu = MainMenu::new(&Profile::new(), false);
    press(&mut menu, &[MenuInput::Down, MenuInput::Confirm]);
    press(&mut menu, &[MenuInput::Down, MenuInput::Down]);
    assert_eq!(menu.selected_mission(), Some(MissionId::Warehouse));
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::StartMission(MissionId::Warehouse)
    );
}

#[test]
fn the_free_choice_row_toggles_the_setting_and_the_locks() {
    let mut menu = MainMenu::new(&Profile::new(), false);
    assert!(menu.free_choice());
    press(&mut menu, &[MenuInput::Down, MenuInput::Confirm]);
    // The row after the jobs is the setting.
    press(&mut menu, &[MenuInput::Up]);
    assert_eq!(menu.selected_mission(), None);
    assert!(menu.free_choice_selected());
    assert_eq!(menu.free_choice_label(), text::FREE_CHOICE_ON);
    assert_eq!(menu.free_choice_note(), text::FREE_CHOICE_ON_NOTE);
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetFreeChoice(false)
    );
    assert!(!menu.free_choice());
    assert_eq!(menu.page(), MenuPage::Missions);
    assert!(menu.free_choice_selected());
    assert_eq!(menu.free_choice_label(), text::FREE_CHOICE_OFF);
    assert_eq!(menu.free_choice_note(), text::FREE_CHOICE_OFF_NOTE);
    assert_eq!(menu.missions(), mission_rows(&strict(&[])).as_slice());
    assert_eq!(menu.missions()[2].status, MissionStatus::Locked);
    // Down wraps from the setting to the first job.
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_mission(), Some(MissionId::Tutorial));
    menu.apply(MenuInput::Up);
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetFreeChoice(true)
    );
    assert_eq!(menu.missions(), mission_rows(&Profile::new()).as_slice());
    assert!(menu.free_choice_selected());
    menu.apply(MenuInput::Down);
    assert!(!menu.free_choice_selected());
}

/// The menu on the Graphics page: three steps down from New game.
fn graphics_menu(p: &Profile) -> MainMenu {
    let mut menu = MainMenu::new(p, false);
    for _ in 0..3 {
        menu.apply(MenuInput::Down);
    }
    assert_eq!(menu.selected_entry(), MenuEntry::Graphics);
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Graphics);
    menu
}

fn preset_labels(menu: &MainMenu) -> Vec<String> {
    GraphicsPreset::ALL
        .iter()
        .map(|p| menu.preset_label(*p))
        .collect()
}

#[test]
fn the_graphics_page_lists_the_four_presets_and_marks_the_one_in_use() {
    // WISH-084: one line each on what a preset does, the present one marked.
    let p = Profile {
        graphics: GraphicsPreset::Medium,
        ..Profile::new()
    };
    let menu = graphics_menu(&p);
    assert_eq!(menu.page().title(), "Graphics");
    assert_eq!(menu.page().body(), [text::GRAPHICS_NOTE]);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Medium);
    assert_eq!(menu.graphics_saved(), GraphicsPreset::Medium);
    assert_eq!(menu.selected_preset(), GraphicsPreset::Medium);
    assert_eq!(
        preset_labels(&menu),
        ["Low", "Medium (in use)", "High", "Ultra"]
    );
    let notes: Vec<&str> = GraphicsPreset::ALL.map(preset_note).to_vec();
    assert_eq!(
        notes,
        [
            text::GRAPHICS_LOW_NOTE,
            text::GRAPHICS_MEDIUM_NOTE,
            text::GRAPHICS_HIGH_NOTE,
            text::GRAPHICS_ULTRA_NOTE
        ]
    );
    assert_eq!(menu.graphics_override_note(), None);
    // A fresh profile starts on high.
    let fresh = graphics_menu(&Profile::new());
    assert_eq!(fresh.selected_preset(), GraphicsPreset::High);
    assert_eq!(
        preset_labels(&fresh),
        ["Low", "Medium", "High (in use)", "Ultra"]
    );
}

#[test]
fn up_and_down_wrap_over_the_presets_and_enter_applies_and_keeps_the_page() {
    let mut menu = graphics_menu(&Profile::new());
    let mut seen = Vec::new();
    for _ in 0..4 {
        assert_eq!(menu.apply(MenuInput::Down), MenuCommand::None);
        seen.push(menu.selected_preset());
    }
    assert_eq!(
        seen,
        [
            GraphicsPreset::Ultra,
            GraphicsPreset::Low,
            GraphicsPreset::Medium,
            GraphicsPreset::High
        ]
    );
    assert_eq!(menu.apply(MenuInput::Up), MenuCommand::None);
    assert_eq!(menu.selected_preset(), GraphicsPreset::Medium);
    let command = menu.apply(MenuInput::Confirm);
    assert_eq!(command, MenuCommand::SetGraphics(GraphicsPreset::Medium));
    assert!(command.keeps_menu_open());
    assert_eq!(menu.page(), MenuPage::Graphics);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Medium);
    assert_eq!(menu.graphics_saved(), GraphicsPreset::Medium);
    assert_eq!(
        preset_labels(&menu),
        ["Low", "Medium (in use)", "High", "Ultra"]
    );
    // Back returns to the Graphics entry; the choice stays.
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.selected_entry(), MenuEntry::Graphics);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Medium);
    // Opened again, the highlight starts on the preset in use.
    menu.apply(MenuInput::Confirm);
    assert_eq!(menu.selected_preset(), GraphicsPreset::Medium);
}

#[test]
fn back_leaves_the_graphics_page_without_a_change() {
    let mut menu = graphics_menu(&Profile::new());
    menu.apply(MenuInput::Down);
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::High);
    assert_eq!(menu.graphics_saved(), GraphicsPreset::High);
}

#[test]
fn a_preset_from_the_command_line_is_in_use_and_the_saved_one_stays_marked() {
    // WISH-084: --quality wins for the run and does not touch the saved
    // choice; a choice in the menu then counts for both.
    let mut menu = MainMenu::new(&Profile::new(), false);
    menu.use_graphics(GraphicsPreset::Low);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Low);
    assert_eq!(menu.graphics_saved(), GraphicsPreset::High);
    for _ in 0..3 {
        menu.apply(MenuInput::Down);
    }
    menu.apply(MenuInput::Confirm);
    assert_eq!(menu.selected_preset(), GraphicsPreset::Low);
    assert_eq!(
        preset_labels(&menu),
        ["Low (in use)", "Medium", "High (saved)", "Ultra"]
    );
    assert_eq!(menu.graphics_override_note(), Some(text::GRAPHICS_OVERRIDE));
    menu.apply(MenuInput::Up);
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetGraphics(GraphicsPreset::Ultra)
    );
    assert_eq!(
        preset_labels(&menu),
        ["Low", "Medium", "High", "Ultra (in use)"]
    );
    assert_eq!(menu.graphics_override_note(), None);
}

#[test]
fn free_choice_keeps_the_menu_open() {
    for stays in [
        MenuCommand::None,
        MenuCommand::OpenProjectPage,
        MenuCommand::SetFreeChoice(true),
        MenuCommand::SetFreeChoice(false),
        MenuCommand::SetGraphics(GraphicsPreset::Low),
    ] {
        assert!(stays.keeps_menu_open(), "{stays:?}");
    }
    for leaves in [
        MenuCommand::Continue,
        MenuCommand::StartMission(MissionId::Mansion),
        MenuCommand::NewGame,
        MenuCommand::Quit,
    ] {
        assert!(!leaves.keeps_menu_open(), "{leaves:?}");
    }
}

#[test]
fn switching_free_choice_keeps_completed_jobs_and_their_best_runs() {
    // The menu keeps only the setting; the rows it rebuilds still show the
    // completed jobs, their best runs and the campaign locks.
    let mut p = profile(&[MissionId::Tutorial]);
    p.record_best(MissionId::Tutorial, 165, 312);
    let mut menu = MainMenu::new(&p, false);
    press(&mut menu, &[MenuInput::Down, MenuInput::Confirm]);
    while !menu.free_choice_selected() {
        menu.apply(MenuInput::Down);
    }
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetFreeChoice(false)
    );
    let off = Profile {
        free_choice: false,
        ..p.clone()
    };
    assert_eq!(menu.missions(), mission_rows(&off).as_slice());
    assert_eq!(
        menu.missions()[0].status,
        MissionStatus::Completed(p.best(MissionId::Tutorial))
    );
    assert_eq!(menu.missions()[1].status, MissionStatus::Playable);
    assert_eq!(menu.missions()[2].status, MissionStatus::Locked);
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetFreeChoice(true)
    );
    assert_eq!(menu.missions(), mission_rows(&p).as_slice());
    // A completed job without a recorded best run stays completed too.
    let mut menu = MainMenu::new(&profile(&[MissionId::Tutorial]), false);
    press(&mut menu, &[MenuInput::Down, MenuInput::Confirm]);
    // The list opens on the mansion, the next job; Up goes to the tutorial
    // and wraps to the setting.
    press(&mut menu, &[MenuInput::Up, MenuInput::Up]);
    assert!(menu.free_choice_selected());
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::SetFreeChoice(false)
    );
    assert_eq!(
        menu.missions(),
        mission_rows(&strict(&[MissionId::Tutorial])).as_slice()
    );
}

#[test]
fn mission_details_show_best_runs_open_jobs_and_lock_reasons() {
    let mut p = profile(&[MissionId::Tutorial, MissionId::Mansion]);
    p.record_best(MissionId::Mansion, 340, 725);
    let rows = mission_rows(&p);
    assert_eq!(rows[0].detail(), "Done. Nobody wrote down the numbers.");
    assert_eq!(rows[1].detail(), "Best haul: 340 crowns. Fastest: 12:05.");
    assert_eq!(rows[2].detail(), "Not done yet. The job is waiting.");
    assert_eq!(
        mission_rows(&Profile::new())[2].detail(),
        "Not done yet. The job is waiting."
    );
    let fresh = mission_rows(&strict(&[]));
    assert_eq!(fresh[1].detail(), locked_reason(MissionId::Mansion));
    assert_eq!(fresh[2].detail(), locked_reason(MissionId::Warehouse));
}

#[test]
fn clock_formats_minutes_and_seconds() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(9), "0:09");
    assert_eq!(clock(59), "0:59");
    assert_eq!(clock(60), "1:00");
    assert_eq!(clock(725), "12:05");
    assert_eq!(clock(3725), "62:05");
    assert_eq!(clock(u32::MAX), "71582788:15");
}

#[test]
fn missions_page_starts_on_the_next_job() {
    for (done, expected) in [
        (&[][..], MissionId::Tutorial),
        (&[MissionId::Tutorial][..], MissionId::Mansion),
        (
            &[MissionId::Tutorial, MissionId::Mansion][..],
            MissionId::Warehouse,
        ),
        (&MissionId::ALL[..], MissionId::Warehouse),
    ] {
        let mut menu = MainMenu::new(&profile(done), false);
        assert_eq!(menu.selected_mission(), Some(expected), "{done:?}");
        press(&mut menu, &[MenuInput::Down, MenuInput::Confirm]);
        assert_eq!(menu.page(), MenuPage::Missions);
        assert_eq!(menu.missions(), mission_rows(&profile(done)).as_slice());
    }
}

#[test]
fn missions_page_wraps_and_starts_playable_jobs_only() {
    let mut menu = MainMenu::new(&strict(&[MissionId::Tutorial]), false);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_entry(), MenuEntry::Missions);
    menu.apply(MenuInput::Confirm);
    assert_eq!(menu.selected_mission(), Some(MissionId::Mansion));
    // Locked jobs can be selected to read the reason, but not started.
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_mission(), Some(MissionId::Warehouse));
    assert_eq!(menu.apply(MenuInput::Confirm), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Missions);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_mission(), None);
    menu.apply(MenuInput::Down);
    assert_eq!(menu.selected_mission(), Some(MissionId::Tutorial));
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::StartMission(MissionId::Tutorial)
    );
    menu.apply(MenuInput::Up);
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_mission(), Some(MissionId::Warehouse));
    menu.apply(MenuInput::Up);
    assert_eq!(menu.selected_mission(), Some(MissionId::Mansion));
    assert_eq!(
        menu.apply(MenuInput::Confirm),
        MenuCommand::StartMission(MissionId::Mansion)
    );
    assert_eq!(menu.apply(MenuInput::Back), MenuCommand::None);
    assert_eq!(menu.page(), MenuPage::Main);
    assert_eq!(menu.selected_entry(), MenuEntry::Missions);
}

#[test]
fn text_table_has_every_static_string_once_and_clean() {
    let table = static_text();
    let mut sorted = table.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted, table, "the table is sorted and has no duplicates");
    for s in &table {
        assert_ne!(*s, "");
        assert_eq!(s.trim(), *s, "{s:?} has outer whitespace");
        assert!(!s.chars().any(char::is_control), "{s:?}");
    }
    for id in MissionId::ALL {
        assert!(table.contains(&mission_def(id).title));
        assert!(table.contains(&locked_reason(id)));
    }
    for e in MenuEntry::ALL {
        assert!(table.contains(&e.label()));
    }
    for c in [ConfirmChoice::Yes, ConfirmChoice::No] {
        assert!(table.contains(&c.label()));
    }
    for p in [
        MenuPage::Main,
        MenuPage::Missions,
        MenuPage::Controls,
        MenuPage::Graphics,
        MenuPage::Credits,
        MenuPage::About,
        MenuPage::ConfirmNewGame,
    ] {
        assert!(table.contains(&p.title()));
    }
    for s in text::CREDITS.into_iter().chain(text::ABOUT) {
        assert!(table.contains(&s));
    }
    for s in [
        text::TAGLINE,
        text::CONTINUE_DISABLED,
        text::CONTROLS_NOTE,
        text::CONFIRM_TEXT,
        text::MISSION_OPEN,
        text::MISSION_DONE_NO_RECORD,
        text::FREE_CHOICE_ON,
        text::FREE_CHOICE_OFF,
        text::FREE_CHOICE_ON_NOTE,
        text::FREE_CHOICE_OFF_NOTE,
        text::OPEN_PROJECT_PAGE,
        text::OPEN_FAILED,
        text::GRAPHICS_NOTE,
        text::GRAPHICS_IN_USE,
        text::GRAPHICS_SAVED,
        text::GRAPHICS_OVERRIDE,
    ] {
        assert!(table.contains(&s), "{s:?}");
    }
    for p in GraphicsPreset::ALL {
        assert!(table.contains(&preset_name(p)), "{p:?}");
        assert!(table.contains(&preset_note(p)), "{p:?}");
    }
}

/// Every reachable state: all profiles, with and without a quicksave,
/// after every input sequence of up to four inputs.
fn every_shown_string() -> Vec<String> {
    let mut shown = Vec::new();
    let profiles = [Profile::new(), strict(&[MissionId::Tutorial]), {
        let mut p = profile(&MissionId::ALL);
        p.record_best(MissionId::Warehouse, 1234, 4321);
        p.graphics = GraphicsPreset::Ultra;
        p
    }];
    for p in &profiles {
        for quicksave in [false, true] {
            let mut overridden = MainMenu::new(p, quicksave);
            overridden.use_graphics(GraphicsPreset::Low);
            let mut stack = vec![MainMenu::new(p, quicksave), overridden];
            for _ in 0..5 {
                let mut next = Vec::new();
                for menu in &stack {
                    shown.push(menu.page().title().to_owned());
                    shown.extend(menu.page().body().iter().map(|s| (*s).to_owned()));
                    for e in MenuEntry::ALL {
                        shown.push(e.label().to_owned());
                        shown.extend(menu.entry_note(e).map(str::to_owned));
                    }
                    for row in menu.missions() {
                        shown.push(row.title.to_owned());
                        shown.push(row.detail());
                    }
                    shown.push(menu.free_choice_label().to_owned());
                    shown.push(menu.free_choice_note().to_owned());
                    shown.push(menu.confirm_choice().label().to_owned());
                    shown.extend(menu.about_note().map(str::to_owned));
                    for preset in GraphicsPreset::ALL {
                        let label = menu.preset_label(preset);
                        shown.extend(label.split_once(" (").map_or_else(
                            || vec![label.clone()],
                            |(name, mark)| vec![name.to_owned(), format!("({mark}")],
                        ));
                        shown.push(preset_note(preset).to_owned());
                    }
                    shown.extend(menu.graphics_override_note().map(str::to_owned));
                    let mut failed = menu.clone();
                    failed.note_link_failed();
                    shown.extend(failed.about_note().map(str::to_owned));
                    for i in ALL_INPUTS {
                        let mut m = menu.clone();
                        m.apply(i);
                        next.push(m);
                    }
                }
                stack = next;
            }
        }
    }
    shown
}

#[test]
fn every_shown_string_uses_only_table_glyphs() {
    let glyphs = required_glyphs();
    let table = static_text();
    for s in every_shown_string() {
        for c in s.chars() {
            assert!(
                glyphs.contains(&c),
                "{c:?} in {s:?} is not in the glyph set"
            );
        }
        if !s.starts_with(text::BEST_LOOT) {
            assert!(table.contains(&s.as_str()), "{s:?} is not in the table");
        }
    }
}

#[test]
fn required_glyphs_are_sorted_unique_and_include_digits() {
    let glyphs = required_glyphs();
    let mut sorted = glyphs.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(glyphs, sorted);
    for c in "0123456789: &'?,.".chars() {
        assert!(glyphs.contains(&c), "{c:?}");
    }
    assert!(!glyphs.contains(&'\n'));
}

#[test]
fn glyphs_of_counts_code_points_once() {
    assert_eq!(glyphs_of(["Café", "東京", "a🗝️a"]), {
        let mut v = vec!['C', 'a', 'f', 'é', '東', '京', '🗝', '\u{FE0F}'];
        v.sort_unstable();
        v
    });
    assert_eq!(glyphs_of(Vec::<&str>::new()), Vec::<char>::new());
}

#[test]
fn missing_glyphs_lists_what_a_font_lacks() {
    assert_eq!(missing_glyphs(|_| true), Vec::<char>::new());
    let all = required_glyphs();
    assert_eq!(missing_glyphs(|_| false), all);
    // A font without digits and without the ampersand.
    let missing = missing_glyphs(|c| !c.is_ascii_digit() && c != '&');
    assert_eq!(
        missing,
        ['&', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']
    );
}

#[test]
fn the_job_board_note_says_what_to_do_and_the_credits_name_gerald() {
    // WISH-037: say what to do first; the practice guard is Gerald.
    assert!(text::MISSIONS_NOTE.starts_with("Pick a job and press Enter"));
    assert!(
        text::CREDITS
            .iter()
            .any(|l| l.starts_with("Gerald, the practice guard"))
    );
    assert!(!text::CREDITS.iter().any(|l| l.contains("Ulf")));
}

#[test]
fn the_credits_name_the_scanned_textures_and_claim_no_scratch_made_textures() {
    // WISH-029: some textures are CC0 scans, so no line may say that every
    // texture is made from scratch, and one line names where the scans come from.
    assert!(
        text::CREDITS
            .iter()
            .any(|l| l.contains("CC0 textures from ambientCG")),
        "{:?}",
        text::CREDITS
    );
    assert!(
        !text::CREDITS
            .iter()
            .any(|l| l.contains("textures") && l.contains("from scratch")),
        "{:?}",
        text::CREDITS
    );
}
