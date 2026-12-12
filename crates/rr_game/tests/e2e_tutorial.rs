// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-001 and E2E-010: the scripted player completes the tutorial in the
//! built game, headless, quicksaving and quickloading once on the way.

mod e2e_support;

use e2e_support::{fresh_dir, profile, run_game};
use rr_core::campaign::MissionId;

#[test]
fn the_scripted_player_completes_the_tutorial() {
    let dir = fresh_dir("tutorial");
    let saves = dir.to_string_lossy().into_owned();
    let run = run_game(&["--headless", "--autoplay", "--save-dir", &saves]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let last = run.stdout.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("autoplay: mission complete | mission tutorial | time "),
        "{last}"
    );
    assert!(last.ends_with("| alarms 0 | quickload ok"), "{last}");
    // One log line per lesson, in order. A lesson done early is jumped
    // over and logged in the same frame as the next one, so frame numbers
    // never fall but may repeat.
    let lessons: Vec<&str> = run
        .stdout
        .lines()
        .filter(|l| l.contains(" | lesson "))
        .collect();
    assert_eq!(lessons.len(), 11, "{}", run.stdout);
    assert!(lessons[0].ends_with("| lesson 0 \"Look around and walk\""));
    assert!(lessons[6].ends_with("| lesson 6 \"Sneak past Gerald\""));
    assert!(
        lessons[10].ends_with("| lesson 10 \"Take the lucky spoon and leave by the gate unseen\"")
    );
    let frames: Vec<u32> = lessons
        .iter()
        .map(|l| {
            l.strip_prefix("autoplay: frame ")
                .and_then(|rest| rest.split(' ').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("no frame in {l:?}"))
        })
        .collect();
    assert!(frames.windows(2).all(|w| w[0] <= w[1]), "{frames:?}");
    assert!(frames[0] < frames[10], "{frames:?}");
    // The quicksave and the profile are on disk.
    assert!(dir.join("quicksave-tutorial.json").is_file());
    let p = profile(&dir);
    assert_eq!(p.completed, vec![MissionId::Tutorial]);
    let best = p.best(MissionId::Tutorial).expect("a best run");
    assert!(best.loot > 0 && best.seconds > 0, "{best:?}");
    let _ = std::fs::remove_dir_all(dir);
}
