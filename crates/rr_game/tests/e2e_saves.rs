// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-003, E2E-008, E2E-009 and E2E-011 in the built game: Continue
//! resumes the newest quicksave, a death shows its screen, a damaged save
//! is reported and kept, and the pause menu's Quit ends the game.

mod e2e_support;

use e2e_support::{Run, assert_report, fresh_dir, position, run_game, script};

/// Runs the tutorial headless with `text` as its script.
fn in_yard(dir: &std::path::Path, text: &str, extra: &[&str]) -> Run {
    let input = script(dir, text);
    let mut args = vec![
        "--headless".to_string(),
        "--mission".to_string(),
        "tutorial".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(ToString::to_string));
    run_game(&args)
}

#[test]
fn continue_resumes_the_newest_quicksave() {
    let dir = fresh_dir("continue");
    // First run: walk out of the start, quicksave, quit.
    let run = in_yard(
        &dir,
        "2 hold forward\n50 release forward\n70 press quicksave\n80 report\n90 exit\n",
        &[],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let saved = run.reports()[0];
    assert_report(saved, &["| notice \"Quicksaved.\" |"]);
    assert!(dir.join("quicksave-tutorial.json").is_file());
    // Second run: the menu starts on Continue; it loads the quicksave.
    let input = script(&dir, "5 report\n6 menu confirm\n12 report\n13 exit\n");
    let run = run_game(&[
        "--headless".to_string(),
        "--menu".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let reports = run.reports();
    assert_report(reports[0], &["| screen main menu |"]);
    assert_report(
        reports[1],
        &["| screen game | mission tutorial | phase playing |"],
    );
    let (a, b) = (position(saved), position(reports[1]));
    let gap = a
        .iter()
        .zip(b)
        .map(|(p, q)| (p - q).abs())
        .fold(0.0, f32::max);
    assert!(gap < 0.05, "saved at {a:?}, continued at {b:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_quicksave_is_reported_and_kept() {
    let dir = fresh_dir("damaged");
    let file = dir.join("quicksave-tutorial.json");
    let damaged = "{\"version\": 2, \"mission_id\": \"tutor";
    std::fs::write(&file, damaged).unwrap();
    // In the level: F9 says so, the game goes on.
    let run = in_yard(&dir, "5 press quickload\n8 report\n20 exit\n", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_report(
        run.reports()[0],
        &[
            "| phase playing |",
            "| bark \"Benedikt: That save file smells of fish.\" |",
            "| notice \"save file is damaged: EOF while parsing a string at line 1 column 35\" |",
        ],
    );
    // In the menu: Continue says so and stays in the menu.
    let input = script(&dir, "5 menu confirm\n8 report\n20 exit\n");
    let run = run_game(&[
        "--headless".to_string(),
        "--menu".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_report(
        run.reports()[0],
        &[
            "| screen main menu |",
            "| menu notice \"That save file smells of fish. (save file is damaged: EOF while parsing a string at line 1 column 35)\" |",
        ],
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), damaged);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_deadly_fall_shows_the_death_screen_until_restart() {
    let dir = fresh_dir("death");
    // Dropped from high above the yard: the landing kills. F9 without a
    // quicksave changes nothing; R restarts the run where it began.
    let run = in_yard(
        &dir,
        "240 report\n241 press quickload\n245 report\n250 press restart\n260 report\n261 exit\n",
        &["--spawn", "-4,40,-5,0"],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let reports = run.reports();
    assert_report(reports[0], &["| phase dead |"]);
    assert_report(
        reports[1],
        &[
            "| phase dead |",
            "| notice \"No quicksave yet. Press F5 to make one, ideally before the fall.\" |",
        ],
    );
    assert_report(reports[2], &["| phase playing |"]);
    assert!(position(reports[2])[1] > 30.0, "{}", reports[2]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn quit_ends_the_game_only_from_the_pause_menu() {
    let dir = fresh_dir("pause_quit");
    // No frame limit: the run must end by itself. Q while playing does
    // not quit; Esc opens the pause menu, where Q quits.
    let run = in_yard(
        &dir,
        "5 press quit\n10 report\n15 press pause\n20 report\n25 press quit\n",
        &[],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let reports = run.reports();
    assert_eq!(reports.len(), 2, "{}", run.stdout);
    assert_report(reports[0], &["| screen game |", "| paused no |"]);
    assert_report(reports[1], &["| paused yes |"]);
    let _ = std::fs::remove_dir_all(dir);
}
