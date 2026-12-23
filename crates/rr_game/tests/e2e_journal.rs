// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-013: the journal in the built game, headless, driven by input
//! scripts. J opens the journal over the stopped game and shows the task
//! with a hint that names the real keys; J and Esc close it. With the
//! scripted player, the lessons tick off in the journal as they are done.

mod e2e_support;

use e2e_support::{assert_report, fresh_dir, position, run_game, script};

/// Runs the game headless in the tutorial with `text` as its script.
fn tutorial(dir: &std::path::Path, text: &str, extra: &[&str]) -> e2e_support::Run {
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

/// The `journal:` blocks of a run, one per `journal` script command.
fn journals(stdout: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("journal: ") {
            // Each block starts with the mission title.
            if rest == "Old Benedikt's Practice Yard" {
                out.push(Vec::new());
            }
            out.last_mut()
                .expect("a block starts with the title")
                .push(rest);
        }
    }
    out
}

#[test]
fn j_opens_the_journal_over_the_stopped_game_and_j_or_esc_close_it() {
    let dir = fresh_dir("journal_keys");
    let run = tutorial(
        &dir,
        "5 report\n6 journal\n10 press journal\n14 report\n15 hold forward\n45 release forward\n\
         46 report\n50 press journal\n54 report\n60 press journal\n64 press pause\n68 report\n\
         70 exit\n",
        &[],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let reports = run.reports();
    assert_eq!(reports.len(), 5, "{}", run.stdout);
    assert_report(reports[0], &["| paused no |", "| journal closed |"]);
    let j = &journals(&run.stdout)[0];
    assert_eq!(j[1], "Now: Lesson 1 of 11: Look around and walk");
    assert_eq!(
        j[2],
        "Hint: Walk with W A S D and look around with the mouse. A few steps will do."
    );
    assert!(j.contains(&"[>] 1. Look around and walk"), "{j:?}");
    assert!(j.contains(&"[ ] Take Benedikt's lucky spoon"), "{j:?}");
    assert!(j.contains(&"Extra credit"), "{j:?}");
    // Open: the game is paused, and walking does not move the player.
    assert_report(reports[1], &["| paused yes |", "| journal open |"]);
    assert_report(reports[2], &["| paused yes |", "| journal open |"]);
    assert_eq!(position(reports[1]), position(reports[2]));
    // J closes it, Esc too, and neither leaves the pause menu up.
    assert_report(reports[3], &["| paused no |", "| journal closed |"]);
    assert_report(reports[4], &["| paused no |", "| journal closed |"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_journal_ticks_lessons_off_as_the_scripted_player_learns_them() {
    let dir = fresh_dir("journal_progress");
    let run = tutorial(
        &dir,
        "1 journal\n900 journal\n1800 journal\n2700 journal\n",
        &["--autoplay"],
    );
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let blocks = journals(&run.stdout);
    assert_eq!(blocks.len(), 4, "{}", run.stdout);
    // The lesson the scripted player announced last, before each block.
    let mut announced: Vec<String> = Vec::new();
    let mut latest = String::new();
    for line in run.stdout.lines() {
        if let Some((_, rest)) = line.split_once(" | lesson ") {
            // `6 "Sneak past Gerald"`: the index and the title.
            let (index, name) = rest.split_once(' ').unwrap_or((rest, ""));
            let number = index.parse::<usize>().expect("lesson index") + 1;
            latest = format!("Lesson {number} of 11: {}", name.trim_matches('"'));
        } else if line == "journal: Old Benedikt's Practice Yard" {
            announced.push(latest.clone());
        }
    }
    for (block, lesson) in blocks.iter().zip(&announced) {
        assert_eq!(block[1], format!("Now: {lesson}"), "{block:?}");
    }
    let mut ticked_before = None;
    for block in &blocks {
        let start = block
            .iter()
            .position(|l| *l == "Lessons, in order")
            .expect("lessons");
        let lessons = &block[start + 1..start + 12];
        let ticked = lessons.iter().filter(|l| l.starts_with("[x] ")).count();
        // Lessons are numbered in order. Every lesson before the one to do
        // now is done; after it, lessons are open or done early.
        for (i, l) in lessons.iter().enumerate() {
            assert!(l[4..].starts_with(&format!("{}. ", i + 1)), "{block:?}");
        }
        if let Some(active) = lessons.iter().position(|l| l.starts_with("[>] ")) {
            let title = lessons[active][4..].split_once(". ").expect("number").1;
            assert_eq!(
                block[1],
                format!("Now: Lesson {} of 11: {title}", active + 1)
            );
            assert!(lessons[..active].iter().all(|l| l.starts_with("[x] ")));
            assert!(
                lessons[active + 1..]
                    .iter()
                    .all(|l| l.starts_with("[ ] ") || l.starts_with("[x] ")),
                "{block:?}"
            );
        }
        if let Some(before) = ticked_before {
            assert!(ticked > before, "{blocks:?}");
        }
        ticked_before = Some(ticked);
    }
    assert_eq!(blocks[0][1], "Now: Lesson 1 of 11: Look around and walk");
    let last = run.line("autoplay: mission complete");
    assert!(last.contains("| mission tutorial |"), "{last}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_journal_can_open_at_start_over_any_mission() {
    // `--menu journal` is how the screenshots of the journal are taken.
    for (mission, task) in [
        ("tutorial", "Now: Lesson 1 of 11: Look around and walk"),
        (
            "mansion",
            "Now: Steal the Silver Reliquary Box from the upstairs study.",
        ),
    ] {
        let dir = fresh_dir("journal_start");
        let input = script(&dir, "5 report\n6 journal\n7 exit\n");
        let run = run_game(&[
            "--headless",
            "--menu",
            "journal",
            "--mission",
            mission,
            "--save-dir",
            &dir.to_string_lossy(),
            "--script",
            &input.to_string_lossy(),
        ]);
        assert_eq!(run.code, Some(0), "{}", run.stdout);
        assert_report(
            run.reports()[0],
            &[
                "| screen game |",
                &format!("| mission {mission} |"),
                "| paused yes |",
                "| journal open |",
            ],
        );
        let lines: Vec<&str> = run
            .stdout
            .lines()
            .filter_map(|l| l.strip_prefix("journal: "))
            .collect();
        assert_eq!(lines.get(1).copied(), Some(task), "{lines:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
