// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::flow::StartInMenu;
use crate::testing::{game_app, run};
use std::collections::HashSet;

fn at(frame: u32, step: Step) -> Command {
    Command { frame, step }
}

#[test]
fn parses_every_command_and_skips_comments() {
    let text = "# A tour of the commands.\r\n\n  0 menu down\n\
                0\tmenu confirm\n5 press quicksave\n 6 hold lean-left \n\
                9 release lean-left\n10 menu up\n10 menu back\n12 report\n# done\n30 exit\n";
    let script = parse_script(text).unwrap();
    assert_eq!(
        script.commands,
        vec![
            at(0, Step::Menu(MenuInput::Down)),
            at(0, Step::Menu(MenuInput::Confirm)),
            at(5, Step::Press(Action::QuickSave)),
            at(6, Step::Hold(Action::LeanLeft)),
            at(9, Step::Release(Action::LeanLeft)),
            at(10, Step::Menu(MenuInput::Up)),
            at(10, Step::Menu(MenuInput::Back)),
            at(12, Step::Report),
            at(30, Step::Exit),
        ]
    );
    assert_eq!(parse_script(""), Ok(Script::default()));
    assert_eq!(parse_script("# nothing\n\n"), Ok(Script::default()));
}

#[test]
fn a_leading_byte_order_mark_is_skipped() {
    // Some editors start a UTF-8 file with U+FEFF.
    assert_eq!(
        parse_script("\u{FEFF}5 report\n9 exit\n"),
        Ok(Script {
            commands: vec![at(5, Step::Report), at(9, Step::Exit)]
        })
    );
    assert_eq!(
        parse_script("\u{FEFF}# Überfall 🗝\n1 menu confirm\n"),
        Ok(Script {
            commands: vec![at(1, Step::Menu(MenuInput::Confirm))]
        })
    );
    // Only a leading mark is skipped; one inside a line is an error.
    assert!(parse_script("1 report\n\u{FEFF}2 exit\n").is_err());
}

#[test]
fn every_action_has_one_script_name() {
    let names: HashSet<&str> = ACTION_NAMES.iter().map(|(n, _)| *n).collect();
    let actions: HashSet<Action> = ACTION_NAMES.iter().map(|(_, a)| *a).collect();
    assert_eq!(names.len(), ACTION_NAMES.len());
    assert_eq!(actions.len(), ACTION_NAMES.len());
    for (name, action) in ACTION_NAMES {
        assert_eq!(action_named(name), Some(action));
        assert_eq!(
            parse_script(&format!("1 press {name}")).unwrap().commands,
            vec![at(1, Step::Press(action))]
        );
    }
    assert_eq!(action_named("attack"), Some(Action::Primary));
    assert_eq!(action_named("journal"), Some(Action::Journal));
    assert_eq!(action_named("inventory"), Some(Action::Inventory));
    assert_eq!(action_named("fire-arrow"), Some(Action::FireArrow));
    assert_eq!(action_named("poison-arrow"), Some(Action::PoisonArrow));
    assert_eq!(action_named("Forward"), None);
    for (name, key) in MENU_NAMES {
        assert_eq!(menu_key_named(name), Some(key));
    }
    assert_eq!(menu_key_named("left"), None);
}

#[test]
fn reports_the_first_bad_line() {
    let cases = [
        (
            "ten menu down",
            "line 1: expected a frame number, got \"ten\"",
        ),
        ("-1 exit", "line 1: expected a frame number, got \"-1\""),
        (
            "zehn🕙 exit",
            "line 1: expected a frame number, got \"zehn🕙\"",
        ),
        ("# fine\n\n7", "line 3: a frame needs a command"),
        (
            "1 fly",
            "line 1: unknown command \"fly\" (expected press, hold, release, menu, report, journal or exit)",
        ),
        ("1 press", "line 1: press needs an action"),
        ("1 hold", "line 1: hold needs an action"),
        ("1 release", "line 1: release needs an action"),
        ("1 press sprïnt🏃", "line 1: unknown action \"sprïnt🏃\""),
        (
            "1 menu",
            "line 1: menu needs a key (up, down, confirm or back)",
        ),
        (
            "1 menu links",
            "line 1: unknown menu key \"links\" (expected up, down, confirm or back)",
        ),
        (
            "1 report now",
            "line 1: report takes no argument, got \"now\"",
        ),
        ("1 exit 0", "line 1: exit takes no argument, got \"0\""),
        (
            "1 press jump twice",
            "line 1: unexpected \"twice\" at the end",
        ),
        (
            "5 report\n# back in time\n4 exit",
            "line 3: frame 4 comes after frame 5",
        ),
    ];
    for (text, message) in cases {
        assert_eq!(parse_script(text), Err(message.to_string()), "{text}");
    }
}

#[test]
fn names_screens_and_phases() {
    assert_eq!(screen_name(Screen::MainMenu), "main menu");
    assert_eq!(
        screen_name(Screen::Briefing(MissionId::Warehouse)),
        "briefing warehouse"
    );
    assert_eq!(screen_name(Screen::Game), "game");
    assert_eq!(phase_name(Phase::Playing), "playing");
    assert_eq!(phase_name(Phase::Dead), "dead");
    assert_eq!(phase_name(Phase::Complete), "complete");
}

#[test]
fn the_report_line_quotes_the_notices() {
    let mut r = Report {
        frame: 42,
        screen: Screen::Game,
        mission: MissionId::Mansion,
        phase: Phase::Dead,
        paused: false,
        feet: Vec3::new(-1.234, 0.0, 22.5),
        notice: None,
        bark: None,
        menu_notice: None,
        journal: false,
        journal_note: None,
        quality: crate::graphics::GraphicsQuality::High,
        saves_notice: None,
    };
    assert_eq!(
        report_line(&r),
        "script: frame 42 | screen game | mission mansion | phase dead | paused no | at -1.23,0.00,22.50 | notice none | bark none | menu notice none | journal closed | journal note none | quality high | saves notice none"
    );
    r.quality = crate::graphics::GraphicsQuality::Ultra;
    r.saves_notice = Some("Alt 🗝".to_string());
    assert!(
        report_line(&r).ends_with("| quality ultra | saves notice \"Alt 🗝\""),
        "{}",
        report_line(&r)
    );
    r.quality = crate::graphics::GraphicsQuality::High;
    r.saves_notice = None;
    r.paused = true;
    assert!(report_line(&r).contains("| phase dead | paused yes | at "));
    r.notice = Some("Schön \"leise\" 🤫".to_string());
    r.bark = Some("Gerald: Wer da?".to_string());
    r.menu_notice = Some("No quicksave yet.".to_string());
    r.journal = true;
    r.journal_note = Some("Journal updated (J)".to_string());
    assert!(
        report_line(&r).ends_with(
            "| notice \"Schön \\\"leise\\\" 🤫\" | bark \"Gerald: Wer da?\" | menu notice \"No quicksave yet.\" | journal open | journal note \"Journal updated (J)\" | quality high | saves notice none"
        ),
        "{}",
        report_line(&r)
    );
}

/// A game app that plays `text` from the main menu.
fn scripted(text: &str) -> App {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ))
        .insert_resource(crate::savegame::SaveDir(crate::testing::temp_save_dir()))
        .insert_resource(StartInMenu(Some(crate::cli::MenuStart::Main)))
        .add_plugins((crate::GamePlugin, ScriptPlugin(parse_script(text).unwrap())));
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    app
}

#[test]
fn a_script_drives_the_menu_and_reports() {
    // An empty profile: the menu starts on New game, which goes straight
    // to the tutorial briefing; Confirm there starts the tutorial.
    let mut app = scripted("2 report\n3 menu confirm\n6 report\n7 menu confirm\n10 report");
    run(&mut app, 12);
    let reports = &app.world().resource::<ScriptRun>().reports;
    assert_eq!(reports.len(), 3, "{reports:?}");
    assert!(
        reports[0].starts_with("script: frame 2 | screen main menu | mission tutorial |"),
        "{}",
        reports[0]
    );
    assert!(
        reports[1].starts_with("script: frame 6 | screen briefing tutorial |"),
        "{}",
        reports[1]
    );
    assert!(
        reports[2]
            .starts_with("script: frame 10 | screen game | mission tutorial | phase playing |"),
        "{}",
        reports[2]
    );
    assert_eq!(app.world().resource::<ScriptRun>().next, 5);
}

#[test]
fn presses_last_one_frame_and_holds_until_released() {
    let mut app = game_app();
    let start = app.world().resource::<FrameCount>().0;
    let text = format!(
        "{} press quicksave\n{} hold forward\n{} release forward",
        start,
        start + 1,
        start + 3
    );
    app.insert_resource(ScriptRun {
        script: parse_script(&text).unwrap(),
        ..ScriptRun::default()
    })
    .add_systems(PreUpdate, run_script.before(ReadInput));
    let held = |app: &App| app.world().resource::<VirtualInput>().held.clone();
    run(&mut app, 1);
    assert_eq!(held(&app), [Action::QuickSave].into_iter().collect());
    run(&mut app, 1);
    assert_eq!(held(&app), [Action::Forward].into_iter().collect());
    run(&mut app, 1);
    assert_eq!(held(&app), [Action::Forward].into_iter().collect());
    run(&mut app, 1);
    assert!(held(&app).is_empty());
    let dir = app.world().resource::<crate::savegame::SaveDir>().0.clone();
    assert!(
        dir.join(crate::savegame::quicksave_name(MissionId::Tutorial))
            .is_file()
    );
}

#[test]
fn a_stopped_script_runs_no_more_steps() {
    let mut app = scripted("2 report\n5 report\n5 hold forward");
    run(&mut app, 3);
    assert_eq!(app.world().resource::<ScriptRun>().next, 1);
    app.world_mut().resource_mut::<ScriptRun>().stopped = true;
    run(&mut app, 4);
    let script = app.world().resource::<ScriptRun>();
    assert_eq!((script.next, script.reports.len()), (1, 1));
    assert!(app.world().resource::<VirtualInput>().held.is_empty());
}

#[test]
fn exit_ends_the_run_successfully() {
    let mut app = scripted("1 exit");
    run(&mut app, 3);
    let exits: Vec<AppExit> = app
        .world_mut()
        .resource_mut::<Messages<AppExit>>()
        .drain()
        .collect();
    assert_eq!(exits, vec![AppExit::Success]);
    assert_eq!(app.should_exit(), None);
}

#[test]
fn the_report_shows_a_notice_only_while_it_is_up() {
    let mut app = game_app();
    app.insert_resource(Notice {
        text: "Quicksaved.".to_string(),
        left: 1.5,
    });
    let shown = report(app.world(), 7);
    assert_eq!(shown.frame, 7);
    assert_eq!(shown.notice.as_deref(), Some("Quicksaved."));
    app.insert_resource(Notice {
        text: "Quicksaved.".to_string(),
        left: 0.0,
    });
    assert_eq!(report(app.world(), 8).notice, None);
    // The journal note, likewise.
    assert_eq!(report(app.world(), 8).journal_note, None);
    assert!(!report(app.world(), 8).journal);
    app.insert_resource(crate::journal::JournalNote {
        text: "Journal updated (J)".to_string(),
        left: 0.5,
    });
    app.insert_resource(crate::player::Overlay::Journal);
    let r = report(app.world(), 9);
    assert_eq!(r.journal_note.as_deref(), Some("Journal updated (J)"));
    assert!(r.journal);
}

#[test]
fn the_journal_command_prints_the_journal() {
    assert_eq!(
        parse_script("4 journal").unwrap().commands,
        vec![at(4, Step::Journal)]
    );
    assert_eq!(
        parse_script("4 journal now"),
        Err("line 1: journal takes no argument, got \"now\"".to_string())
    );
    let mut app = game_app();
    let start = app.world().resource::<FrameCount>().0;
    app.insert_resource(ScriptRun {
        script: parse_script(&format!("{start} journal")).unwrap(),
        ..ScriptRun::default()
    })
    .add_systems(PreUpdate, run_script.before(ReadInput));
    run(&mut app, 1);
    let lines = &app.world().resource::<ScriptRun>().reports;
    assert_eq!(
        lines[..5],
        [
            "journal: Old Benedikt's Practice Yard",
            "journal: Now: Lesson 1 of 11: Look around and walk",
            "journal: Hint: Walk with W A S D and look around with the mouse. A few steps will do.",
            "journal: Lessons, in order",
            "journal: [>] 1. Look around and walk",
        ]
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("journal: [ ] Loot: 0 of 5 crowns")
    );
}
