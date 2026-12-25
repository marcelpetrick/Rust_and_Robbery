// SPDX-License-Identifier: GPL-3.0-or-later
//! End to end in a headless app: the scripted player completes the
//! mansion and the warehouse with the real gameplay plugins, each along
//! its documented no-kill route, and the mansion once more along The
//! Kitchen Door.

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_game::autoplay::{Autoplay, AutoplayPlugin, AutoplayRoute, FRAME_LIMIT, Outcome};
use rr_game::interact::Mission;
use rr_game::mission_level::SelectedMission;
use rr_game::player::{Phase, PlayerCamera, PlayerState};
use rr_game::savegame::SaveDir;
use std::fmt::Write as _;
use std::time::Duration;

/// Plays `id` to the end along `route` (`None`: the quiet route); returns
/// the bot and a trace of where it was. With `diagnostics` the app also
/// measures its frame times, as the built game does (`bootstrap`).
fn play(id: MissionId, route: Option<&'static str>, diagnostics: bool) -> (App, String) {
    let dir = std::env::temp_dir().join(format!(
        "rr_autoplay_{id}_{}_{diagnostics}_{}",
        route.unwrap_or("quiet"),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    if diagnostics {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
    }
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .insert_resource(SelectedMission(id))
        .insert_resource(AutoplayRoute(route))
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

/// Plays `id` to the end and checks that it is complete with `objective`
/// done and `alarms` alarms raised; returns the bot's last line.
fn assert_complete(id: MissionId, objective: &str, alarms: u32) -> String {
    let (app, line) = assert_route(id, None, objective, alarms);
    drop(app);
    line
}

/// As [`assert_complete`], along `route`; returns the app as it ended too.
fn assert_route(
    id: MissionId,
    route: Option<&'static str>,
    objective: &str,
    alarms: u32,
) -> (App, String) {
    let (app, trace) = play(id, route, false);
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
    assert_eq!(mission.alarms_raised, alarms, "{line}\n{trace}");
    (app, line)
}

#[test]
fn autoplay_completes_the_mansion_headless() {
    assert_complete(MissionId::Mansion, "silver_reliquary", 0);
}

#[test]
fn autoplay_completes_the_warehouse_headless() {
    // One alarm: Pieter, two metres off at the end of his beat, hears the
    // last step of the climb down by the office floor, turns and sees the
    // thief at the lit desk. The bot then waits out the search on the dark
    // floor and climbs out without a second alarm.
    let line = assert_complete(MissionId::Warehouse, "toll_seal", 1);
    // The built game adds the frame time diagnostics; the scripted player
    // has a fixed place in the frame, so the run is the same frame by
    // frame and raises the same alarms.
    let (app, _) = play(MissionId::Warehouse, None, true);
    let bot = app.world().resource::<Autoplay>();
    assert_eq!(bot.line.clone().unwrap_or_default(), line);
}

#[test]
fn autoplay_walks_the_kitchen_door_into_the_mansion_and_out_again() {
    // BUG-008: The Kitchen Door, as the mission design tells it. The latch
    // brings Ottilie out to look; two blunt arrows send her to the far end
    // of the kitchen while the thief passes, once in and once out.
    let (mut app, line) = assert_route(
        MissionId::Mansion,
        Some("service_kitchen"),
        "silver_reliquary",
        0,
    );
    // The study key, the box, the inkwell and the petty cash.
    assert!(line.contains("| loot 305 coins |"), "{line}");
    // In and out through the kitchen door: the only link door he opened.
    let open = rr_game::link_doors::open_link_doors(app.world_mut());
    assert_eq!(open, ["kitchen_door".to_string()].into(), "{line}");
}
