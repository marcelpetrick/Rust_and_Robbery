// SPDX-License-Identifier: GPL-3.0-or-later
//! The two campaign missions start with every gameplay plugin in a headless
//! app, the same way `--mission mansion` and `--mission warehouse` start
//! the game: no panic, the player stands at the mission's spawn, time runs,
//! and a quicksave and quickload work there too.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_core::inventory::{ArrowKind, Equip};
use rr_game::guards::GuardInfo;
use rr_game::hud::Notice;
use rr_game::input::{Action, VirtualInput};
use rr_game::interact::PlayerInventory;
use rr_game::level::blueprint::LevelLayout;
use rr_game::mission_level::SelectedMission;
use rr_game::player::{Phase, PlayerCamera, PlayerState};
use rr_game::savegame::SaveDir;
use std::time::Duration;

/// Each test passes its own `name`, because the tests of this file run as
/// threads of one process and must not share a save folder.
fn mission_app(name: &str, id: MissionId) -> (App, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("rr_mission_{name}_{id}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .insert_resource(SelectedMission(id))
        .add_plugins(rr_game::GamePlugin);
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    (app, dir)
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn tap(app: &mut App, action: Action) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, true);
    run(app, 1);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, false);
    run(app, 1);
}

#[test]
fn both_missions_start_and_run_with_every_plugin() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let (mut app, dir) = mission_app("start", id);
        run(&mut app, 2);
        let layout = app.world().resource::<LevelLayout>().clone();
        let expected = rr_core::campaign::layout(id).unwrap();
        assert_eq!(layout.name, expected.name, "{id}");
        let feet = app.world().resource::<PlayerState>().position();
        assert!(feet.distance(layout.spawn) < 0.05, "{id}: {feet}");
        // The tutorial's trainee stays in the practice yard; the mission's
        // own people are on their routes.
        let world = app.world_mut();
        let names: Vec<String> = world
            .query::<&GuardInfo>()
            .iter(world)
            .map(|g| g.name.clone())
            .collect();
        assert_eq!(names.len(), expected.guards.len(), "{id}");
        assert!(!names.contains(&"Gerald".to_string()), "{id}");
        // Ten seconds of standing still at the spawn.
        run(&mut app, 600);
        assert_eq!(*app.world().resource::<Phase>(), Phase::Playing, "{id}");
        let feet = app.world().resource::<PlayerState>().position();
        assert!(feet.distance(layout.spawn) < 0.2, "{id}: drifted to {feet}");
        // Walk a little, save, walk on, load: back where the save was made.
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Forward, true);
        run(&mut app, 30);
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Forward, false);
        run(&mut app, 30);
        let saved_at = app.world().resource::<PlayerState>().position();
        tap(&mut app, Action::QuickSave);
        let name = format!("quicksave-{id}.json");
        assert!(dir.join(&name).is_file(), "{id}: no save file");
        let saved =
            rr_core::save::SaveGame::from_json(&std::fs::read_to_string(dir.join(&name)).unwrap())
                .unwrap();
        assert_eq!(saved.mission_id, id);
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Back, true);
        run(&mut app, 40);
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Back, false);
        tap(&mut app, Action::QuickLoad);
        run(&mut app, 2);
        let loaded_at = app.world().resource::<PlayerState>().position();
        assert!(
            loaded_at.distance(saved_at) < 0.05,
            "{id}: loaded at {loaded_at}, saved at {saved_at}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_job_launched_directly_puts_the_bow_in_hand_on_3() {
    // WISH-056: `--mission` skips the menu, and the gear is there anyway.
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let (mut app, dir) = mission_app("bow", id);
        run(&mut app, 2);
        assert_eq!(
            app.world().resource::<PlayerInventory>().0.selected,
            None,
            "{id}: hands empty at the start"
        );
        tap(&mut app, Action::Slot3);
        let inventory = &app.world().resource::<PlayerInventory>().0;
        assert_eq!(inventory.selected, Some(Equip::Bow), "{id}");
        assert_eq!(inventory.arrows[ArrowKind::Broadhead.index()], 20, "{id}");
        let note = &app.world().resource::<Notice>().text;
        assert!(!note.contains("Not yet"), "{id}: {note}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
