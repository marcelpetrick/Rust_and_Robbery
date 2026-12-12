// SPDX-License-Identifier: GPL-3.0-or-later
//! E2E-006 and E2E-007: the scripted player completes the mansion and the
//! warehouse in the built game, headless, along their documented no-kill
//! routes; the profile records each job. Failure path: leaving without
//! the target completes nothing. With free choice of jobs off, a job
//! started out of campaign order (here from the command line) still
//! counts once finished: the setting only seals jobs on the job board.

mod e2e_support;

use e2e_support::{
    assert_report, fresh_dir, profile, run_game, script, seed_profile, seed_strict_profile,
};
use rr_core::campaign::MissionId;

/// Plays `id` with the scripted player on a profile with `done` completed.
fn autoplay(id: MissionId, done: &[MissionId]) -> (e2e_support::Run, std::path::PathBuf) {
    let dir = fresh_dir(&format!("mission_{id}"));
    seed_profile(&dir, done);
    let run = run_game(&[
        "--headless".to_string(),
        "--autoplay".to_string(),
        "--mission".to_string(),
        id.to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
    ]);
    (run, dir)
}

fn assert_completed(id: MissionId, done: &[MissionId]) {
    let (run, dir) = autoplay(id, done);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let last = run.stdout.lines().last().unwrap_or_default();
    assert!(
        last.starts_with(&format!(
            "autoplay: mission complete | mission {id} | time "
        )),
        "{last}"
    );
    assert!(last.contains(" coins | reward "), "{last}");
    let p = profile(&dir);
    let mut expected = done.to_vec();
    expected.push(id);
    assert_eq!(p.completed, expected);
    assert!(p.best(id).is_some_and(|b| b.loot > 0), "{p:?}");
    assert!(p.money > 0, "{p:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_scripted_player_completes_the_mansion() {
    assert_completed(MissionId::Mansion, &[MissionId::Tutorial]);
}

#[test]
fn the_scripted_player_completes_the_warehouse() {
    assert_completed(
        MissionId::Warehouse,
        &[MissionId::Tutorial, MissionId::Mansion],
    );
}

#[test]
fn with_free_choice_off_a_finished_job_out_of_campaign_order_still_counts() {
    // The board seals the warehouse on a strict profile that only has the
    // tutorial, but a finished run counts all the same (WISH-036).
    let dir = fresh_dir("mission_out_of_order");
    seed_strict_profile(&dir, &[MissionId::Tutorial]);
    let run = run_game(&[
        "--headless".to_string(),
        "--autoplay".to_string(),
        "--mission".to_string(),
        "warehouse".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let last = run.stdout.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("autoplay: mission complete | mission warehouse | time "),
        "{last}"
    );
    let p = profile(&dir);
    assert_eq!(p.completed, vec![MissionId::Tutorial, MissionId::Warehouse]);
    assert!(
        p.best(MissionId::Warehouse).is_some_and(|b| b.loot > 0),
        "{p:?}"
    );
    assert!(p.money > 0, "{p:?}");
    assert!(!p.free_choice);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn with_free_choice_a_job_out_of_campaign_order_is_recorded() {
    // WISH-036: the default profile takes the warehouse right after the
    // tutorial; the completed list stays in campaign order.
    assert_completed(MissionId::Warehouse, &[MissionId::Tutorial]);
}

#[test]
fn reaching_the_cart_without_the_box_completes_nothing() {
    let dir = fresh_dir("mansion_empty_handed");
    // The turnip cart is a few steps west of the start.
    let input = script(
        &dir,
        "1 hold left\n150 release left\n160 report\n170 exit\n",
    );
    let run = run_game(&[
        "--headless".to_string(),
        "--mission".to_string(),
        "mansion".to_string(),
        "--save-dir".to_string(),
        dir.to_string_lossy().into_owned(),
        "--script".to_string(),
        input.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let report = run.reports()[0];
    assert_report(report, &["| mission mansion | phase playing |"]);
    let x = e2e_support::position(report)[0];
    assert!(x < -23.0, "not at the cart: {report}");
    let _ = std::fs::remove_dir_all(dir);
}
