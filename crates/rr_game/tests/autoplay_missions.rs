// SPDX-License-Identifier: GPL-3.0-or-later
//! End to end in a headless app: the scripted player completes the
//! mansion and the warehouse with the real gameplay plugins, each along
//! its documented no-kill route.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_game::autoplay::{Autoplay, AutoplayPlugin, FRAME_LIMIT, Outcome};
use rr_game::interact::Mission;
use rr_game::mission_level::SelectedMission;
use rr_game::player::{Phase, PlayerCamera, PlayerState};
use rr_game::savegame::SaveDir;
use std::fmt::Write as _;
use std::time::Duration;

/// Plays `id` to the end; returns the bot and a trace of where it was.
fn play(id: MissionId) -> (App, String) {
    let dir = std::env::temp_dir().join(format!("rr_autoplay_{id}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .insert_resource(SelectedMission(id))
        .add_plugins((rr_game::GamePlugin, AutoplayPlugin));
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    let mut trace = String::new();
    let mut frames = 0;
    while app.world().resource::<Autoplay>().outcome.is_none() && frames < FRAME_LIMIT + 10 {
        app.update();
        frames += 1;
        if frames % 120 == 0 {
            let bot = app.world().resource::<Autoplay>();
            let feet = app.world().resource::<PlayerState>().position();
            let alarms = app.world().resource::<Mission>().0.alarms_raised;
            let _ = writeln!(
                trace,
                "frame {frames} task {} at {feet:.2} alarms {alarms}",
                bot.index
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    let tail: Vec<&str> = trace.lines().rev().take(40).collect();
    let trace = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
    (app, trace)
}

fn assert_complete(id: MissionId, objective: &str) {
    let (app, trace) = play(id);
    let bot = app.world().resource::<Autoplay>();
    let line = bot.line.clone().unwrap_or_default();
    assert_eq!(bot.outcome, Some(Outcome::Complete), "{line}\n{trace}");
    assert!(
        line.starts_with(&format!("autoplay: mission complete | mission {id} |")),
        "{line}"
    );
    assert_eq!(*app.world().resource::<Phase>(), Phase::Complete);
    let mission = &app.world().resource::<Mission>().0;
    assert!(
        mission
            .objectives
            .iter()
            .any(|o| o.id == objective && o.done),
        "{line}"
    );
}

#[test]
fn autoplay_completes_the_mansion_headless() {
    assert_complete(MissionId::Mansion, "silver_reliquary");
}

#[test]
fn autoplay_completes_the_warehouse_headless() {
    assert_complete(MissionId::Warehouse, "toll_seal");
}
