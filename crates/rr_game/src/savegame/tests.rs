// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::blueprint::LevelLayout;
use crate::testing::{command, game_app, place, run};
use rr_core::ai::AwarenessState;
use rr_core::inventory::{ArrowKind, Equip};

/// A fresh, empty directory under the system temp dir for one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rr-save-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn atomic_writes_replace_the_old_file_and_leave_no_temp() {
    let dir = temp_dir("atomic");
    let path = write_atomic(&dir, "a.json", "first").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    write_atomic(&dir, "a.json", "second ✓").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "second ✓");
    assert!(!dir.join("a.json.tmp").exists());
    // A file where the directory should be makes the write fail cleanly.
    let blocked = dir.join("a.json");
    assert!(write_atomic(&blocked, "b.json", "x").is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reading_tells_missing_damaged_and_unreadable_apart() {
    let dir = temp_dir("read");
    assert_eq!(read_save(&dir, QUICKSAVE), Err(LoadError::Missing));
    write_atomic(&dir, QUICKSAVE, "{ \"version\": 1, \"player\": ").unwrap();
    assert!(matches!(
        read_save(&dir, QUICKSAVE),
        Err(LoadError::Bad(SaveError::Malformed(_)))
    ));
    fs::write(dir.join(QUICKSAVE), [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(read_save(&dir, QUICKSAVE), Err(LoadError::Io(_))));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn flags_list_every_change() {
    let mut yard = YardState::default();
    yard.targets_hit.insert(2);
    yard.targets_hit.insert(0);
    yard.doused_by_player = true;
    let flags = yard_flags(
        &yard,
        &[("shed".to_string(), true), ("gate".to_string(), false)],
        true,
        true,
        Some(1),
        "a0",
    );
    assert_eq!(
        flags,
        vec![
            "door:shed",
            "target:0",
            "target:2",
            "doused",
            "dummy:down",
            "spoiled",
            "carried:1",
            "map:a0"
        ]
    );
    assert_eq!(flag_value(&flags, "carried:"), Some("1"));
    assert_eq!(flag_value(&flags, "nothing:"), None);
    let quiet = yard_flags(&YardState::default(), &[], false, false, None, "");
    assert_eq!(quiet, vec!["map:"]);
}

fn save_app(name: &str) -> (App, PathBuf) {
    let dir = temp_dir(name);
    let mut app = game_app();
    app.insert_resource(SaveDir(dir.clone()));
    (app, dir)
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap()
}

#[test]
fn quicksave_and_quickload_restore_the_world() {
    let (mut app, dir) = save_app("roundtrip");
    run(&mut app, 30);
    // Change many things: position, items, a light, the door, a target,
    // the dummy, Gerald's memory, the tutorial and the mission.
    let spoon = app
        .world()
        .resource::<LevelLayout>()
        .spot("lucky_spoon")
        .unwrap();
    place(&mut app, spoon + Vec3::new(0.0, -0.7, 1.4), spoon);
    run(&mut app, 1);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 1);
    let g = gerald(&mut app);
    {
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        brain.0.suspicion = 0.45;
        brain.0.last_known = Some(rr_core::math::V3::new(1.0, 1.6, 2.0));
    }
    let gerald_feet = app.world().get::<Transform>(g).unwrap().translation;
    {
        let mut inv = app.world_mut().resource_mut::<PlayerInventory>();
        inv.0.bow = true;
        inv.0.arrows[ArrowKind::Water.index()] = 2;
        inv.0.selected = Some(Equip::Bow);
    }
    app.world_mut()
        .resource_mut::<YardState>()
        .targets_hit
        .insert(1);
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 4;
    let light_id = {
        let mut q = app.world_mut().query::<&mut GameLight>();
        let mut l = q.iter_mut(app.world_mut()).next().unwrap();
        l.lit = false;
        l.id
    };
    for mut d in app
        .world_mut()
        .query::<&mut Door>()
        .iter_mut(app.world_mut())
    {
        d.open = true;
    }
    for mut d in app
        .world_mut()
        .query::<&mut Dummy>()
        .iter_mut(app.world_mut())
    {
        d.down = true;
    }
    run(&mut app, 70);
    let here = app.world().resource::<PlayerState>().position();
    let explored = app.world().resource::<ExploredMap>().count();
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert!(dir.join(QUICKSAVE).exists());
    let saved = read_save(&dir, QUICKSAVE).unwrap();
    assert!(saved.has_flag("door:shed"));
    assert!(saved.has_flag("target:1"));
    assert!(saved.has_flag("dummy:down"));
    assert_eq!(saved.collected, vec!["lucky_spoon".to_string()]);

    // Undo it all with a restart, then load.
    app.world_mut().write_message(RestartRequest);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Tutorial>().0.step_index, 0);
    assert!(app.world().resource::<YardState>().collected.is_empty());
    let spoons = app
        .world_mut()
        .query::<&Pickup>()
        .iter(app.world())
        .filter(|p| p.id == "lucky_spoon")
        .count();
    assert_eq!(spoons, 1, "the spoon is back after a restart");
    assert!(
        !app.world_mut()
            .query::<&Door>()
            .single(app.world())
            .unwrap()
            .open
    );

    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    let state = *app.world().resource::<PlayerState>();
    assert!(state.position().distance(here) < 0.05);
    let inv = app.world().resource::<PlayerInventory>().0.clone();
    assert!(inv.bow);
    assert_eq!(inv.arrows[ArrowKind::Water.index()], 2);
    assert_eq!(inv.selected, Some(Equip::Bow));
    assert_eq!(inv.loot_total(), 5);
    let spoons = app
        .world_mut()
        .query::<&Pickup>()
        .iter(app.world())
        .filter(|p| p.id == "lucky_spoon")
        .count();
    assert_eq!(spoons, 0);
    let brain = app.world().get::<GuardBrain>(g).unwrap().0.clone();
    assert_eq!(
        brain.last_known,
        Some(rr_core::math::V3::new(1.0, 1.6, 2.0))
    );
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    assert!(feet.y.abs() < 1e-4, "feet back on the ground: {feet}");
    assert!(feet.xz().distance(gerald_feet.xz()) < 1.0);
    let lit = app
        .world_mut()
        .query::<&GameLight>()
        .iter(app.world())
        .find(|l| l.id == light_id)
        .unwrap()
        .lit;
    assert!(!lit);
    let door = app
        .world_mut()
        .query::<&Door>()
        .single(app.world())
        .unwrap()
        .clone();
    assert!(door.open);
    assert!((door.t - 1.0).abs() < f32::EPSILON);
    assert!(
        app.world_mut()
            .query::<&Dummy>()
            .single(app.world())
            .unwrap()
            .down
    );
    assert!(app.world().resource::<YardState>().targets_hit.contains(&1));
    assert_eq!(app.world().resource::<Tutorial>().0.step_index, 4);
    assert!(
        app.world()
            .resource::<Mission>()
            .0
            .objective("spoon")
            .unwrap()
            .done
    );
    assert_eq!(app.world().resource::<ExploredMap>().count(), explored);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_carried_body_is_saved_on_the_shoulder() {
    let (mut app, dir) = save_app("carried");
    let g = gerald(&mut app);
    {
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        assert!(rr_core::ai::knock_out(&mut brain.0));
    }
    app.world_mut().entity_mut(g).insert(Carried);
    app.world_mut().resource_mut::<SpeedFactor>().0 = CARRY_SPEED;
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut().entity_mut(g).remove::<Carried>();
    app.world_mut().resource_mut::<SpeedFactor>().0 = 1.0;
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(g).is_some());
    assert!((app.world().resource::<SpeedFactor>().0 - CARRY_SPEED).abs() < f32::EPSILON);
    assert_eq!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Unconscious
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_fishy_save_is_refused_without_a_crash() {
    let (mut app, dir) = save_app("fishy");
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "No quicksave yet."
    );
    write_atomic(&dir, QUICKSAVE, "🐟 not json").unwrap();
    let before = *app.world().resource::<PlayerState>();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Subtitles>().bark_text().as_deref(),
        Some("Benedikt: That save file smells of fish.")
    );
    let now = app.world().resource::<PlayerState>().position();
    assert!(
        now.distance(before.position()) < 0.01,
        "{now} vs {}",
        before.position()
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn death_can_be_undone_by_loading() {
    let (mut app, dir) = save_app("death");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quicksaved."
    );
    app.world_mut().write_message(crate::vitals::DamagePlayer {
        amount: 500.0,
        cause: rr_core::health::DamageCause::Blade,
    });
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Phase>(), Phase::Dead);
    // Saving on the death screen is refused; loading works.
    app.world_mut().resource_mut::<PendingSaveOps>().save = true;
    run(&mut app, 1);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(*app.world().resource::<Phase>(), Phase::Playing);
    assert!((app.world().resource::<PlayerHealth>().0.hp - 100.0).abs() < f32::EPSILON);
    fs::remove_dir_all(&dir).unwrap();
}
