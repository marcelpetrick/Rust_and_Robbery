// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-020 and the run limits of E2E-001: the built game refuses bad
//! command lines with exit code 2 and the usage line, and ends frame-limited
//! runs with the right code.

mod e2e_support;

use e2e_support::{fresh_dir, run_game, script};
use rr_game::cli::USAGE;
use rr_game::version::{BUILD, UNKNOWN_COMMIT, current};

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
            "--headless cannot render: drop --screenshot, --offscreen, --record and --quality"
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
