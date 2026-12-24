// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-020 and the run limits of E2E-001: the built game refuses bad
//! command lines with exit code 2 and the usage line, and ends frame-limited
//! runs with the right code. E2E-025 (WISH-081): without `--save-dir` the
//! saves go to the platform data folder, an old `saves` folder in the
//! working folder is still used, and a platform folder that cannot be made
//! falls back to `saves` with the reason on stderr, and a closed stderr
//! or stdout does not stop the game. E2E-027 (WISH-085): the main menu
//! names an old `saves` folder that the platform folder leaves alone. Every run gets its own home and data folder
//! (`run_game`).

mod e2e_support;

use e2e_support::{
    Run, assert_report, data_env, fresh_dir, platform_saves, position, run_game, run_game_in,
    run_game_with_closed_stderr, run_game_with_closed_stdout, script, seed_profile,
};
use rr_core::campaign::MissionId;
use rr_game::cli::USAGE;
use rr_game::version::{BUILD, UNKNOWN_COMMIT, current};
use std::ffi::OsString;
use std::path::Path;

#[test]
fn bad_arguments_exit_with_code_2_and_the_usage_line() {
    let dir = fresh_dir("cli");
    let bad_script = script(&dir, "5 press fly");
    let bad = bad_script.to_string_lossy().into_owned();
    let missing = dir
        .join("kein Skript 🙈.txt")
        .to_string_lossy()
        .into_owned();
    let cases: Vec<(Vec<&str>, String)> = vec![
        (
            vec!["--frames", "abc"],
            "--frames expects a whole number, got \"abc\"".to_string(),
        ),
        (
            vec!["--mission", "häuschen 🏠"],
            "--mission: unknown mission \"häuschen 🏠\" (expected tutorial, mansion or warehouse)"
                .to_string(),
        ),
        (
            vec!["--headless", "--screenshot", "a.png"],
            "--headless cannot render: drop --screenshot, --offscreen, --record, --quality and --no-hud"
                .to_string(),
        ),
        (
            vec!["--headless", "--no-hud"],
            "--headless cannot render: drop --screenshot, --offscreen, --record, --quality and --no-hud"
                .to_string(),
        ),
        (vec!["--fly"], "unknown argument \"--fly\"".to_string()),
        (
            vec!["--record", "clips", "--record-every", "0"],
            "--record-every expects a whole number of at least 1, got \"0\"".to_string(),
        ),
        (
            vec!["--script", &bad],
            format!("--script {bad:?}: line 1: unknown action \"fly\""),
        ),
    ];
    for (args, message) in cases {
        let run = run_game(&args);
        assert_eq!(run.code, Some(2), "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{args:?}");
        assert_eq!(
            run.stderr,
            format!("rust_and_robbery: {message}\n{USAGE}\n"),
            "{args:?}"
        );
    }
    let run = run_game(&["--script", &missing]);
    assert_eq!(run.code, Some(2));
    assert!(
        run.stderr.starts_with(&format!(
            "rust_and_robbery: --script: cannot read {missing:?}: "
        )),
        "{}",
        run.stderr
    );
    assert!(run.stderr.ends_with(&format!("{USAGE}\n")));
    // A frame folder that cannot be made stops the run before it starts.
    let blocked = bad_script.join("frames").to_string_lossy().into_owned();
    let run = run_game(&["--offscreen", "--record", &blocked]);
    assert_eq!(run.code, Some(2), "{}", run.stderr);
    assert!(
        run.stderr.starts_with(&format!(
            "rust_and_robbery: --record: cannot create {blocked:?}: "
        )),
        "{}",
        run.stderr
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_frame_limited_headless_run_exits_cleanly() {
    let dir = fresh_dir("frames");
    let saves = dir.to_string_lossy().into_owned();
    let run = run_game(&["--headless", "--frames", "30", "--save-dir", &saves]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    // WISH-025: the version line comes first, before anything else.
    assert_eq!(run.stdout, format!("{}\n", current()));
    // BUG-003: without a render world the run quits at once; it never
    // waits for pipelines, so it prints no line of the exit wait.
    assert!(!run.stderr.contains("quit wait"), "{}", run.stderr);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_autoplay_run_cut_short_fails_with_code_1() {
    let dir = fresh_dir("cut_short");
    let saves = dir.to_string_lossy().into_owned();
    let run = run_game(&[
        "--headless",
        "--autoplay",
        "--frames",
        "30",
        "--save-dir",
        &saves,
    ]);
    assert_eq!(run.code, Some(1), "{}", run.stdout);
    assert_eq!(
        run.stdout.lines().last(),
        Some("autoplay: FAILED | stopped by --frames after 30 frames")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// E2E-022 (WISH-025): `--version` and `-V` print which build runs and
/// exit with 0 without starting the game.
#[test]
fn the_version_flag_prints_the_build_and_exits() {
    for flag in ["--version", "-V"] {
        let run = run_game(&[flag]);
        assert_eq!(run.code, Some(0), "{flag}: {}", run.stderr);
        assert_eq!(run.stdout, format!("{}\n", current()), "{flag}");
        assert_eq!(run.stderr, "", "{flag}");
    }
    let line = current();
    assert!(
        line.starts_with(&format!("Rust & Robbery {} (", env!("CARGO_PKG_VERSION"))),
        "{line}"
    );
    // The profile in the line is the one the binary was built with.
    let profile = if cfg!(debug_assertions) {
        ", debug)"
    } else {
        ", release)"
    };
    assert!(line.ends_with(profile), "{line}");
    // The commit is the one git reports for this checkout, when git is here.
    let head = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    match head {
        Some(head) => assert_eq!(BUILD.commit, head, "{line}"),
        None => assert_eq!(BUILD.commit, UNKNOWN_COMMIT, "{line}"),
    }
}

/// The script of a short tutorial run: walk, quicksave, report, quit.
const QUICKSAVE: &str =
    "2 hold forward\n50 release forward\n70 press quicksave\n80 report\n90 exit\n";

/// Runs the tutorial headless without `--save-dir` in the working folder
/// `cwd` with `env`, playing `text`.
fn in_yard(cwd: &Path, env: &[(&str, OsString)], text: &str) -> Run {
    let input = script(cwd, text);
    let input = input.to_string_lossy().into_owned();
    run_game_in(
        &["--headless", "--mission", "tutorial", "--script", &input],
        Some(cwd),
        env,
    )
}

/// The start-up line that names the save folder.
fn note(folder: &Path, why: &str) -> String {
    format!(
        "rust_and_robbery: save folder {} ({why})\n",
        folder.display()
    )
}

/// E2E-025 (WISH-081): a run in a fresh working folder saves into the
/// platform data folder, and a second run from another folder shows
/// Continue and resumes from that save.
#[test]
fn without_save_dir_the_platform_folder_keeps_the_save_for_the_next_run() {
    let home = fresh_dir("platform_home");
    let data = home.join("Daten ü 🗝");
    let env = data_env(&home, &data);
    let platform = platform_saves(&data);
    let first = fresh_dir("platform_first");
    let run = in_yard(&first, &env, QUICKSAVE);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let saved = run.reports()[0];
    assert_report(saved, &["| notice \"Quicksaved.\" |"]);
    assert!(platform.join("quicksave-tutorial.json").is_file());
    assert!(
        !first.join("saves").exists(),
        "nothing in the working folder"
    );
    assert!(
        run.stderr
            .contains(&note(&platform, "the platform data folder")),
        "{}",
        run.stderr
    );
    // A second run from another fresh folder finds the save.
    let second = fresh_dir("platform_second");
    let input = script(&second, "5 report\n6 menu confirm\n12 report\n13 exit\n");
    let input = input.to_string_lossy().into_owned();
    let run = run_game_in(
        &["--headless", "--menu", "--script", &input],
        Some(&second),
        &env,
    );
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
    assert!(!second.join("saves").exists());
    for dir in [home, first, second] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// E2E-025 (WISH-081): an old `saves` folder in the working folder is still
/// used while the platform folder is empty; nothing is copied or moved.
#[test]
fn an_old_saves_folder_is_used_while_the_platform_folder_is_empty() {
    let home = fresh_dir("old_home");
    let data = home.join("data");
    let saves = platform_saves(&data);
    std::fs::create_dir_all(&saves).expect("an empty platform folder");
    let cwd = fresh_dir("old_cwd");
    let old = cwd.join("saves");
    std::fs::create_dir_all(&old).expect("the old folder");
    seed_profile(&old, &[MissionId::Tutorial]);
    let run = in_yard(&cwd, &data_env(&home, &data), QUICKSAVE);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_report(run.reports()[0], &["| notice \"Quicksaved.\" |"]);
    assert!(old.join("quicksave-tutorial.json").is_file());
    assert!(old.join("profile.json").is_file());
    let left = std::fs::read_dir(&saves).expect("platform folder").count();
    assert_eq!(left, 0, "the platform folder stays empty");
    let why = "the old folder in the working folder; the platform data folder holds no save";
    assert!(
        run.stderr.contains(&note(Path::new("saves"), why)),
        "{}",
        run.stderr
    );
    for dir in [home, cwd] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// E2E-027 (WISH-085): when the platform folder is used and an old `saves`
/// folder still holds saves, the main menu says which folder is used and
/// which is left alone; with nothing left behind it says nothing.
#[test]
fn the_menu_names_an_old_saves_folder_left_alone() {
    let home = fresh_dir("notice_home");
    let data = home.join("Daten ü 🗝");
    let platform = platform_saves(&data);
    std::fs::create_dir_all(&platform).expect("the platform folder");
    seed_profile(&platform, &[]);
    let cwd = fresh_dir("notice_cwd");
    let input = script(&cwd, "5 report\n6 exit\n");
    let input = input.to_string_lossy().into_owned();
    let env = data_env(&home, &data);
    let args = ["--headless", "--menu", "--script", input.as_str()];
    // Nothing in the working folder: no notice.
    let run = run_game_in(&args, Some(&cwd), &env);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_report(
        run.reports()[0],
        &["| screen main menu |", "| saves notice none"],
    );
    // An old folder with a profile: the notice names both folders.
    let old = cwd.join("saves");
    std::fs::create_dir_all(&old).expect("the old folder");
    seed_profile(&old, &[MissionId::Tutorial]);
    let run = run_game_in(&args, Some(&cwd), &env);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let used = rr_game::menu::view::short_path(&platform, rr_game::menu::view::SAVES_PATH_MAX);
    assert!(used.starts_with("..."), "a long folder is cut: {used}");
    // The old folder is named from the working folder on (as the game
    // reads it, links resolved), so a start from a launcher can find it.
    let start = cwd.canonicalize().expect("the working folder");
    let old_shown =
        rr_game::menu::view::short_path(&start.join("saves"), rr_game::menu::view::SAVES_PATH_MAX);
    assert!(old_shown.ends_with("saves") && old_shown.len() > "saves".len());
    let notice = format!(
        "Your saves now live in {used}. The old ones in {old_shown} are left alone; nobody has touched them."
    );
    // The report quotes the notice as Rust does, so a Windows path shows
    // each backslash twice.
    let line = format!("| saves notice {notice:?}");
    assert_report(run.reports()[0], &["| screen main menu |", &line]);
    // The old folder is still left alone.
    assert_eq!(
        e2e_support::profile(&old).completed,
        vec![MissionId::Tutorial]
    );
    for dir in [home, cwd] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// E2E-025 (WISH-081): a platform folder that cannot be made (a file stands
/// in its way) sends the save to `saves` in the working folder and says why
/// on stderr.
#[test]
fn a_platform_folder_that_cannot_be_made_falls_back_to_saves() {
    let home = fresh_dir("blocked_home");
    let file = home.join("a file");
    std::fs::write(&file, "in the way").expect("the blocking file");
    let data = file.join("data");
    let cwd = fresh_dir("blocked_cwd");
    let run = in_yard(&cwd, &data_env(&home, &data), QUICKSAVE);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_report(run.reports()[0], &["| notice \"Quicksaved.\" |"]);
    assert!(cwd.join("saves").join("quicksave-tutorial.json").is_file());
    let reason = format!(
        "rust_and_robbery: cannot create the save folder {}: ",
        platform_saves(&data).display()
    );
    assert!(run.stderr.contains(&reason), "{}", run.stderr);
    assert!(
        run.stderr.contains("; saves go to saves instead\n"),
        "{}",
        run.stderr
    );
    for dir in [home, cwd] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// E2E-025 (WISH-081): a closed standard error does not stop the game. The
/// reading end of the pipe is closed before the game starts, so the note
/// about the save folder at start-up and the reason of a platform folder
/// that cannot be made both fail to print; the runs still end with 0 and
/// the save still lands in `saves`.
#[test]
fn a_closed_stderr_does_not_stop_the_game() {
    let dir = fresh_dir("closed_stderr");
    let saves = dir.join("given ü 🗝").to_string_lossy().into_owned();
    let home = dir.join("home");
    let env = data_env(&home, &home.join("data"));
    let run = run_game_with_closed_stderr(
        &["--headless", "--frames", "30", "--save-dir", &saves],
        None,
        &env,
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_eq!(run.stdout, format!("{}\n", current()));
    assert_eq!(run.stderr, "");
    // The platform folder cannot be made: the reason cannot be printed.
    let file = dir.join("a file");
    std::fs::write(&file, "in the way").expect("the blocking file");
    let cwd = dir.join("cwd");
    std::fs::create_dir_all(&cwd).expect("the working folder");
    let input = script(&cwd, QUICKSAVE);
    let input = input.to_string_lossy().into_owned();
    let run = run_game_with_closed_stderr(
        &["--headless", "--mission", "tutorial", "--script", &input],
        Some(&cwd),
        &data_env(&home, &file.join("data")),
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert_report(run.reports()[0], &["| notice \"Quicksaved.\" |"]);
    assert!(cwd.join("saves").join("quicksave-tutorial.json").is_file());
    let _ = std::fs::remove_dir_all(dir);
}

/// E2E-025: a closed standard output does not stop the game either. The
/// reading end of the pipe is closed before the game starts, so the
/// version line, the verdict of a cut-short bot and the reports of a script
/// all fail to print; each run still ends with its own exit code, not with
/// the 101 of a panic, and the script's quicksave still lands.
#[test]
fn a_closed_stdout_does_not_stop_the_game() {
    let dir = fresh_dir("closed_stdout");
    let home = dir.join("home");
    let env = data_env(&home, &home.join("data"));
    let saves = dir.join("given ü 🗝");
    let given = saves.to_string_lossy().into_owned();
    let run = run_game_with_closed_stdout(
        &[
            "--headless",
            "--autoplay",
            "--frames",
            "30",
            "--save-dir",
            &given,
        ],
        None,
        &env,
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert_eq!(run.stdout, "");
    assert!(!run.stderr.contains("panicked"), "{}", run.stderr);
    let input = script(&dir, QUICKSAVE);
    let input = input.to_string_lossy().into_owned();
    let run = run_game_with_closed_stdout(
        &[
            "--headless",
            "--mission",
            "tutorial",
            "--script",
            &input,
            "--save-dir",
            &given,
        ],
        None,
        &env,
    );
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(!run.stderr.contains("panicked"), "{}", run.stderr);
    assert!(saves.join("quicksave-tutorial.json").is_file());
    let _ = std::fs::remove_dir_all(dir);
}
