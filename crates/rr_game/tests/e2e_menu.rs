// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-002, E2E-004, E2E-005 and E2E-023: the main menu of the built
//! game, driven by an input script: a new game plays the tutorial, the job
//! board starts only unlocked jobs, New game asks before wiping progress,
//! Quit ends the game, and the About page opens the project page.

mod e2e_support;

use e2e_support::{assert_report, fresh_dir, profile, run_game, script, seed_profile};
use rr_core::campaign::MissionId;

/// Runs the game headless from the main menu with `text` as its script.
fn from_menu(dir: &std::path::Path, text: &str, extra: &[&str]) -> e2e_support::Run {
    let input = script(dir, text);
    let mut args = vec![
        "--headless".to_string(),
        "--menu".to_string(),
        "main".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(ToString::to_string));
    run_game(&args)
}

#[test]
fn new_game_from_the_main_menu_plays_the_tutorial() {
    let dir = fresh_dir("menu_new_game");
    // An empty profile: New game is preselected and starts without asking;
    // Confirm on the briefing starts the tutorial; the bot takes over.
    let run = from_menu(
        &dir,
        "5 report\n10 menu confirm\n15 report\n20 menu confirm\n",
        &["--autoplay"],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let reports = run.reports();
    assert_report(reports[0], &["| screen main menu |", "| paused yes |"]);
    assert_report(reports[1], &["| screen briefing tutorial |"]);
    assert!(
        run.line("autoplay: mission complete")
            .starts_with("autoplay: mission complete | mission tutorial |")
    );
    assert_eq!(profile(&dir).completed, vec![MissionId::Tutorial]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_job_board_starts_only_unlocked_jobs() {
    // From the main page (New game selected): Down to Missions, open it.
    // The list starts on the next job; Down moves on, Confirm takes a job.
    let board = "5 menu down\n6 menu confirm\n";
    let cases: [(&[MissionId], &str, &str); 3] = [
        // Nothing done: the mansion after the tutorial is sealed.
        (
            &[],
            "10 menu down\n11 menu confirm\n15 report\n16 exit\n",
            "main menu",
        ),
        // Tutorial done: the list starts on the mansion, which opens.
        (
            &[MissionId::Tutorial],
            "10 menu confirm\n15 report\n16 exit\n",
            "briefing mansion",
        ),
        // Tutorial done: the warehouse after it is still sealed.
        (
            &[MissionId::Tutorial],
            "10 menu down\n11 menu confirm\n15 report\n16 exit\n",
            "main menu",
        ),
    ];
    for (done, steps, screen) in cases {
        let dir = fresh_dir("menu_jobs");
        seed_profile(&dir, done);
        let run = from_menu(&dir, &format!("{board}{steps}"), &["--frames", "600"]);
        assert_eq!(run.code, Some(0), "{}", run.stdout);
        assert_report(run.reports()[0], &[&format!("| screen {screen} |")]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn new_game_asks_before_wiping_progress() {
    let dir = fresh_dir("menu_start_over");
    seed_profile(&dir, &[MissionId::Tutorial]);
    // New game asks "Start over?" with No selected: No keeps the profile.
    let run = from_menu(
        &dir,
        "5 menu confirm\n6 menu confirm\n10 report\n11 exit\n",
        &["--frames", "600"],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_report(run.reports()[0], &["| screen main menu |"]);
    assert_eq!(profile(&dir).completed, vec![MissionId::Tutorial]);
    // Back on the question also keeps it.
    let run = from_menu(
        &dir,
        "5 menu confirm\n6 menu back\n10 report\n11 exit\n",
        &["--frames", "600"],
    );
    assert_report(run.reports()[0], &["| screen main menu |"]);
    assert_eq!(profile(&dir).completed, vec![MissionId::Tutorial]);
    // Yes wipes the progress and briefs the tutorial.
    let run = from_menu(
        &dir,
        "5 menu confirm\n6 menu down\n7 menu confirm\n10 report\n11 exit\n",
        &["--frames", "600"],
    );
    assert_report(run.reports()[0], &["| screen briefing tutorial |"]);
    assert_eq!(profile(&dir).completed, Vec::<MissionId>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn back_then_confirm_quits_from_the_main_menu() {
    let dir = fresh_dir("menu_quit");
    // No frame limit: only the Quit entry can end this run in time.
    let run = from_menu(&dir, "5 menu back\n6 report\n7 menu confirm\n", &[]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.reports().len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// The line the headless run prints instead of starting a browser.
const LINK_LINE: &str =
    "link: not opened in this run: https://github.com/marcelpetrick/Rust_and_Robbery";

#[test]
fn the_about_page_is_reached_by_keys_and_opens_the_project_page() {
    let dir = fresh_dir("menu_about");
    // E2E-023 (WISH-028): from New game four steps down reach About; Enter
    // opens the page, Enter again opens the project page (a headless run
    // only prints the address), Esc goes back, Esc selects Quit and Enter
    // quits. No frame limit: only Quit can end this run in time.
    let run = from_menu(
        &dir,
        "5 menu down\n6 menu down\n7 menu down\n8 menu down\n9 menu confirm\n\
10 menu confirm\n11 report\n12 menu back\n13 menu back\n14 menu confirm\n",
        &[],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.line("link: "), LINK_LINE);
    assert_eq!(run.stdout.matches("link: ").count(), 1, "{}", run.stdout);
    // The link opened nothing, so no note and no crash.
    assert_report(
        run.reports()[0],
        &["| screen main menu |", "| menu notice none"],
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_about_page_opens_from_the_command_line() {
    let dir = fresh_dir("menu_about_cli");
    // E2E-023: --menu about starts on the About page, where Enter opens
    // the project page at once.
    let input = script(&dir, "5 menu confirm\n6 report\n7 exit\n");
    let run = run_game(&[
        "--headless".to_string(),
        "--menu".to_string(),
        "about".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.line("link: "), LINK_LINE);
    assert_report(run.reports()[0], &["| screen main menu |"]);
    let _ = std::fs::remove_dir_all(dir);
}
