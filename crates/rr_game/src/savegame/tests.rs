// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::arrows::Arrow;
use crate::guards::{Nav, build_nav, guard_move, guard_think};
use crate::interact::{CARRY_SPEED, Pickup};
use crate::level::blueprint::LevelLayout;
use crate::player::SpeedFactor;
use crate::testing::{command, game_app, place, run};
use crate::text::tests::assert_font_safe;
use rr_core::ai::{AwarenessState, GuardId};
use rr_core::campaign::MissionId;
use rr_core::inventory::{ArrowKind, Equip, ItemKind, KeyId};
use rr_core::save::WorldState;

/// A fresh, empty directory under the system temp dir for one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rr-save-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn load_errors_name_their_reason_in_plain_letters() {
    assert_eq!(LoadError::Missing.to_string(), "there is no save file");
    assert_eq!(
        LoadError::Io("Zugriff verweigert".to_string()).to_string(),
        "save file could not be read: Zugriff verweigert"
    );
    assert_eq!(
        LoadError::Bad(SaveError::UnsupportedVersion {
            found: 9,
            expected: 6
        })
        .to_string(),
        "save file version 9 is not supported (expected 6)"
    );
    // An operating system's message may not be plain ASCII.
    let reason = refusal_reason(&LoadError::Io("Accès refusé 🐟".to_string()));
    assert_eq!(reason, "save file could not be read: Acces refuse ?");
    assert_font_safe(&reason);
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
    // So does a directory where the temporary file should be ...
    fs::create_dir_all(dir.join("c.json.tmp")).unwrap();
    assert!(write_atomic(&dir, "c.json", "x").is_err());
    // ... or where the save itself should be.
    fs::create_dir_all(dir.join("d.json").join("full")).unwrap();
    assert!(write_atomic(&dir, "d.json", "x").is_err());
    assert_eq!(fs::read_to_string(dir.join("d.json.tmp")).unwrap(), "x");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reading_tells_missing_damaged_and_unreadable_apart() {
    let dir = temp_dir("read");
    let name = quicksave_name(MissionId::Tutorial);
    assert_eq!(read_save(&dir, &name), Err(LoadError::Missing));
    write_atomic(&dir, &name, "{ \"version\": 1, \"player\": ").unwrap();
    assert!(matches!(
        read_save(&dir, &name),
        Err(LoadError::Bad(SaveError::Malformed(_)))
    ));
    fs::write(dir.join(&name), [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(read_save(&dir, &name), Err(LoadError::Io(_))));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn every_mission_has_its_own_quicksave_file() {
    assert_eq!(
        quicksave_name(MissionId::Tutorial),
        "quicksave-tutorial.json"
    );
    assert_eq!(quicksave_name(MissionId::Mansion), "quicksave-mansion.json");
    assert_eq!(
        quicksave_name(MissionId::Warehouse),
        "quicksave-warehouse.json"
    );
}

#[test]
fn quicksaves_fall_back_to_the_old_shared_file() {
    let dir = temp_dir("legacy");
    let mansion = quicksave_name(MissionId::Mansion);
    assert_eq!(
        read_quicksave(&dir, MissionId::Mansion),
        Err(LoadError::Missing)
    );
    write_atomic(&dir, LEGACY_QUICKSAVE, "🐟").unwrap();
    assert!(matches!(
        read_quicksave(&dir, MissionId::Mansion),
        Err(LoadError::Bad(SaveError::Malformed(_)))
    ));
    write_atomic(&dir, &mansion, "{}").unwrap();
    assert!(matches!(
        read_quicksave(&dir, MissionId::Mansion),
        Err(LoadError::Bad(SaveError::Invalid(_)))
    ));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_world_state_lists_every_change() {
    let mut yard = YardState::default();
    yard.targets_hit.insert(2);
    yard.targets_hit.insert(0);
    yard.doused_by_player = true;
    let world = yard_world(
        &yard,
        &[("shed".to_string(), true), ("gate".to_string(), false)],
        true,
        true,
        Some(1),
        "a0".to_string(),
    );
    assert_eq!(
        world,
        WorldState {
            open_doors: ["shed".to_string()].into(),
            targets_hit: [0, 2].into(),
            doused_by_player: true,
            dummy_down: true,
            lesson_spoiled: true,
            carried: Some(GuardId(1)),
            explored_map: Some("a0".to_string()),
            chests: Vec::new(),
            meat: Vec::new(),
            encounters: rr_core::animal::FirstEncounters::default(),
            stuck_arrows: Vec::new(),
        }
    );
    let quiet = yard_world(
        &YardState::default(),
        &[],
        false,
        false,
        None,
        String::new(),
    );
    assert_eq!(
        quiet,
        WorldState {
            explored_map: Some(String::new()),
            ..WorldState::default()
        }
    );
}

fn save_app(name: &str) -> (App, PathBuf) {
    let dir = temp_dir(name);
    let mut app = game_app();
    app.insert_resource(SaveDir(dir.clone()));
    (app, dir)
}

/// A 60 m square cut into a winding corridor by walls every 1.5 m, each
/// open at alternate ends: a route that needs more cells than several
/// frames' planning budget.
fn winding_yard() -> crate::nav::NavGrid {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(60.0, 3.0, 60.0),
    };
    let walls: Vec<Aabb> = (1..40)
        .map(|i| {
            let z = 1.5 * i as f32;
            let (x0, x1) = if i % 2 == 0 { (2.0, 60.0) } else { (0.0, 58.0) };
            Aabb {
                min: Vec3::new(x0, 0.0, z - 0.05),
                max: Vec3::new(x1, 3.0, z + 0.05),
            }
        })
        .collect();
    build_nav(yard, &walls)
}

/// A guard whose walking goal stays put whatever he thinks.
#[derive(Resource)]
struct PinnedGoal(Entity, Vec3);

fn pin_goal(pin: Res<PinnedGoal>, mut intents: Query<&mut GuardIntent>) {
    intents.get_mut(pin.0).unwrap().goal = Some(pin.1);
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap()
}

#[test]
fn every_mission_quicksaves_after_some_play() {
    // Each save is loaded back before it is written; a real game must
    // pass that check in every level.
    let (mut app, dir) = save_app("every_mission");
    for mission in MissionId::ALL {
        crate::flow::start_mission(app.world_mut(), mission);
        run(&mut app, 120);
        command(&mut app, GameCommand::QuickSave);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<crate::hud::Notice>().text,
            "Quicksaved.",
            "{mission:?}"
        );
        assert!(dir.join(quicksave_name(mission)).is_file(), "{mission:?}");
        // The save loads back: the player returns to where he saved.
        let saved = app.world().resource::<PlayerState>().position();
        let away = saved + Vec3::new(1.5, 0.0, -2.0);
        place(&mut app, away, away + Vec3::NEG_Z);
        run(&mut app, 1);
        let moved = app.world().resource::<PlayerState>().position();
        assert!(moved.distance(saved) > 2.0, "{mission:?}: moved to {moved}");
        command(&mut app, GameCommand::QuickLoad);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<crate::hud::Notice>().text,
            "Quickloaded.",
            "{mission:?}"
        );
        let back = app.world().resource::<PlayerState>().position();
        assert!(
            back.distance(saved) < 1e-3,
            "{mission:?}: saved at {saved}, back at {back}"
        );
    }
    fs::remove_dir_all(&dir).unwrap();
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
    let name = quicksave_name(MissionId::Tutorial);
    assert!(dir.join(&name).exists());
    assert!(!dir.join(LEGACY_QUICKSAVE).exists());
    let saved = read_save(&dir, &name).unwrap();
    assert_eq!(saved.mission_id, MissionId::Tutorial);
    assert!(saved.world.open_doors.contains("shed"));
    assert!(saved.world.targets_hit.contains(&1));
    assert!(saved.world.dummy_down);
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

    // An open path search and a trail from before the load (R4B-6):
    // Gerald stands at the start of a winding yard whose route needs more
    // cells than the next frames may expand, his goal pinned to its far end.
    // One frame first, so the restart's level no longer rebuilds the grid.
    run(&mut app, 1);
    app.insert_resource(Nav::new(winding_yard()));
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = Vec3::new(1.0, 0.0, 0.7);
    app.insert_resource(PinnedGoal(g, Vec3::new(59.0, 0.0, 59.3)))
        .add_systems(FixedUpdate, pin_goal.after(guard_think).before(guard_move));
    run(&mut app, 1);
    {
        let mut walk = app.world_mut().get_mut::<GuardWalk>(g).unwrap();
        assert!(walk.searching, "the planner holds his search before F9");
        assert!(walk.path.is_empty(), "he waits while it runs");
        walk.trail.push_back(Vec3::new(9.0, 0.0, 9.0));
    }

    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    for walk in app.world_mut().query::<&GuardWalk>().iter(app.world()) {
        assert!(!walk.searching, "a load drops the open path search");
        assert!(walk.trail.is_empty(), "a load forgets the old trail");
    }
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
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut().entity_mut(g).remove::<Carried>();
    run(&mut app, 1);
    assert!((app.world().resource::<SpeedFactor>().0 - 1.0).abs() < f32::EPSILON);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(app.world().get::<Carried>(g).is_some());
    assert!((app.world().resource::<SpeedFactor>().0 - CARRY_SPEED).abs() < f32::EPSILON);
    assert_eq!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Unconscious
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_that_would_not_load_keeps_the_old_quicksave() {
    let (mut app, dir) = save_app("not_finite");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let file = dir.join(quicksave_name(MissionId::Tutorial));
    let good = fs::read(&file).unwrap();
    // A guard somewhere no number can say.
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap();
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .wait_timer = f32::NAN;
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Could not save: the save would not load back. Nothing was written."
    );
    assert!(
        fs::read(&file).unwrap() == good,
        "the old quicksave is kept"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn other_save_refusals_keep_their_reason() {
    assert_eq!(
        save_refusal(&SaveError::Invalid(NO_ROUND_TRIP.to_string())),
        "the save would not load back. Nothing was written."
    );
    assert_eq!(
        save_refusal(&SaveError::UnsupportedVersion {
            found: 3,
            expected: 6
        }),
        "save file version 3 is not supported (expected 6)"
    );
    assert_eq!(
        save_refusal(&SaveError::Invalid("no player".to_string())),
        "save file content is invalid: no player"
    );
}

#[test]
fn a_fishy_save_is_refused_without_a_crash() {
    let (mut app, dir) = save_app("fishy");
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "No quicksave yet. Press F5 to make one, ideally before the fall."
    );
    write_atomic(&dir, &quicksave_name(MissionId::Tutorial), "🐟 not json").unwrap();
    let before = *app.world().resource::<PlayerState>();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Subtitles>().bark_text().as_deref(),
        Some("Benedikt: That save file smells of fish.")
    );
    // The note says why, in the words of the manual.
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "save file is damaged: expected value at line 1 column 1"
    );
    let now = app.world().resource::<PlayerState>().position();
    assert!(
        now.distance(before.position()) < 0.01,
        "{now} vs {}",
        before.position()
    );
    // A save from a newer build names its version.
    write_atomic(
        &dir,
        &quicksave_name(MissionId::Tutorial),
        r#"{"version": 99}"#,
    )
    .unwrap();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "save file version 99 is not supported (expected 6)"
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

#[test]
fn a_save_from_another_mission_is_refused() {
    let (mut app, dir) = save_app("wrong-job");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let name = quicksave_name(MissionId::Tutorial);
    let mut save = read_save(&dir, &name).unwrap();
    save.mission_id = MissionId::Warehouse;
    save.player.health.hp = 7.0;
    save.player.pos = rr_core::math::V3::new(40.0, 0.0, 40.0);
    write_atomic(&dir, &name, &save.to_json().unwrap()).unwrap();
    let before = *app.world().resource::<PlayerState>();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Subtitles>().bark_text(),
        Some(format!("Benedikt: {WRONG_JOB}"))
    );
    let now = app.world().resource::<PlayerState>().position();
    assert!(now.distance(before.position()) < 0.01, "{now}");
    assert!((app.world().resource::<PlayerHealth>().0.hp - 100.0).abs() < f32::EPSILON);
    assert_ne!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quickloaded."
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_old_shared_quicksave_still_loads_in_the_tutorial() {
    let (mut app, dir) = save_app("legacy-load");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let name = quicksave_name(MissionId::Tutorial);
    // Turn the new file into a version 1 file under the old name.
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join(&name)).unwrap()).unwrap();
    let fields = value.as_object_mut().unwrap();
    fields.insert("version".to_owned(), 1.into());
    fields.remove("mission_id");
    fields.remove("world");
    fields.insert("world_flags".to_owned(), vec!["dummy:down"].into());
    fs::remove_file(dir.join(&name)).unwrap();
    write_atomic(&dir, LEGACY_QUICKSAVE, &value.to_string()).unwrap();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quickloaded."
    );
    assert!(
        app.world_mut()
            .query::<&Dummy>()
            .single(app.world())
            .unwrap()
            .down
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn loading_keeps_what_the_save_does_not_mention() {
    let (mut app, dir) = save_app("partial");
    run(&mut app, 2);
    let g = gerald(&mut app);
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .suspicion = 0.3;
    let stray = app
        .world_mut()
        .spawn((
            DoorLeaf("no such door".to_string()),
            Transform::from_xyz(1.0, 2.0, 3.0),
        ))
        .id();
    // A second guard with a lower id is saved first.
    app.world_mut().spawn(GuardBrain(rr_core::ai::Guard::new(
        GuardId(0),
        rr_core::math::V3::new(0.0, 1.6, 0.0),
        Vec::new(),
        3,
    )));
    let mut save = capture(app.world_mut());
    let ids: Vec<u32> = save.guards.iter().map(|g| g.id.0).collect();
    assert_eq!(ids, vec![0, 1]);
    save.player.stance = stealth::Stance::Crouched;
    save.guards.clear();
    save.lights.clear();
    for mut l in app
        .world_mut()
        .query::<&mut GameLight>()
        .iter_mut(app.world_mut())
    {
        l.lit = false;
    }
    apply(app.world_mut(), &save);
    assert_eq!(
        app.world().resource::<PlayerState>().stance(),
        Stance::Crouching
    );
    assert!(app.world().resource::<MoveIntent>().crouch);
    let suspicion = app.world().get::<GuardBrain>(g).unwrap().0.suspicion;
    assert!((suspicion - 0.3).abs() < f32::EPSILON, "{suspicion}");
    assert!(
        app.world_mut()
            .query::<&GameLight>()
            .iter(app.world())
            .all(|l| !l.lit)
    );
    assert_eq!(
        app.world().get::<Transform>(stray).unwrap().translation,
        Vec3::new(1.0, 2.0, 3.0)
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn keys_of_an_old_save_move_into_the_inventory() {
    // Up to 0.5.2 a taken key was only in the collected list, and in the
    // inventory it was loot worth nothing.
    let (mut app, dir) = save_app("old-keys");
    run(&mut app, 2);
    let mut save = capture(app.world_mut());
    let old_key = ItemKind::Loot {
        name: "Strongbox Key".to_owned(),
        value: 0,
    };
    let letters = ItemKind::Loot {
        name: "Embarrassing Love Letters".to_owned(),
        value: 0,
    };
    save.player.inventory.add(old_key.clone()).unwrap();
    save.player.inventory.add(letters.clone()).unwrap();
    save.collected = vec!["love_letters".to_owned(), "strongbox_key".to_owned()];
    let key = KeyId("strongbox_key".to_owned());
    apply(app.world_mut(), &save);
    let inv = app.world().resource::<PlayerInventory>().0.clone();
    assert_eq!(inv.keys, vec![key.clone()]);
    assert_eq!(inv.count(&old_key), 0);
    assert_eq!(inv.count(&letters), 1);
    // Saved and loaded again, nothing changes any more.
    let again = capture(app.world_mut());
    assert_eq!(again.player.inventory, inv);
    apply(app.world_mut(), &again);
    assert_eq!(app.world().resource::<PlayerInventory>().0, inv);
    // Without the key in the collected list there is no key.
    save.collected.pop();
    apply(app.world_mut(), &save);
    assert!(!app.world().resource::<PlayerInventory>().0.has_key(&key));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_failed_write_is_reported() {
    let dir = temp_dir("blocked");
    fs::create_dir_all(&dir).unwrap();
    let blocked = dir.join("not-a-dir");
    fs::write(&blocked, "in the way").unwrap();
    let mut app = game_app();
    app.insert_resource(SaveDir(blocked));
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let notice = app.world().resource::<crate::hud::Notice>().text.clone();
    assert!(notice.starts_with("Could not save: "), "{notice}");
    fs::remove_dir_all(&dir).unwrap();
}

/// Drops every impact, noise and sound cue sent so far.
fn forget_sounds(app: &mut App) {
    app.world_mut()
        .resource_mut::<Messages<crate::falls::Impact>>()
        .drain()
        .count();
    app.world_mut()
        .resource_mut::<Messages<crate::stealth::Noise>>()
        .drain()
        .count();
    app.world_mut()
        .resource_mut::<Messages<crate::audio::Cue>>()
        .drain()
        .count();
}

/// Runs `frames` updates and returns the impacts, body-drop noises and
/// door slams they sent.
fn sounds_after(app: &mut App, frames: usize) -> (usize, usize, usize) {
    let (mut impacts, mut drops, mut slams) = (0, 0, 0);
    for _ in 0..frames {
        run(app, 1);
        let world = app.world_mut();
        impacts += world
            .resource_mut::<Messages<crate::falls::Impact>>()
            .drain()
            .count();
        drops += world
            .resource_mut::<Messages<crate::stealth::Noise>>()
            .drain()
            .filter(|n| n.0.kind == rr_core::stealth::NoiseKind::BodyDrop)
            .count();
        slams += world
            .resource_mut::<Messages<crate::audio::Cue>>()
            .drain()
            .filter(|c| c.sfx == crate::audio::synth::Sfx::DoorThud)
            .count();
    }
    (impacts, drops, slams)
}

#[test]
fn loading_a_downed_guard_makes_no_noise() {
    let (mut app, dir) = save_app("downed");
    let g = gerald(&mut app);
    {
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        assert!(rr_core::ai::knock_out(&mut brain.0));
    }
    // Going down for real is heard once.
    assert_eq!(sounds_after(&mut app, 2).1, 1);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut().write_message(RestartRequest);
    run(&mut app, 2);
    assert!(
        !app.world()
            .get::<GuardBrain>(g)
            .unwrap()
            .0
            .state
            .is_incapacitated()
    );
    forget_sounds(&mut app);
    command(&mut app, GameCommand::QuickLoad);
    let (impacts, drops, _) = sounds_after(&mut app, 3);
    assert!(
        app.world()
            .get::<GuardBrain>(g)
            .unwrap()
            .0
            .state
            .is_incapacitated()
    );
    assert_eq!((impacts, drops), (0, 0), "a loaded body does not fall");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn loading_a_closed_door_makes_no_slam() {
    let (mut app, dir) = save_app("slam");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    for mut d in app
        .world_mut()
        .query::<&mut Door>()
        .iter_mut(app.world_mut())
    {
        d.open = true;
        d.t = 1.0;
    }
    run(&mut app, 2);
    forget_sounds(&mut app);
    command(&mut app, GameCommand::QuickLoad);
    let (_, _, slams) = sounds_after(&mut app, 3);
    assert_eq!(slams, 0, "a loaded door does not slam");
    let door = app
        .world_mut()
        .query::<&Door>()
        .single(app.world())
        .unwrap()
        .clone();
    assert!(!door.open);
    fs::remove_dir_all(&dir).ok();
}

/// Runs `frames` updates and returns how often the player landed.
fn landings_after(app: &mut App, frames: usize) -> usize {
    let mut count = 0;
    for _ in 0..frames {
        run(app, 1);
        count += app
            .world_mut()
            .resource_mut::<Messages<crate::player::LandedMessage>>()
            .drain()
            .count();
    }
    count
}

#[test]
fn a_mission_start_and_a_quickload_make_no_landing() {
    let (mut app, dir) = save_app("no_landing");
    for mission in MissionId::ALL {
        crate::flow::start_mission(app.world_mut(), mission);
        assert_eq!(landings_after(&mut app, 5), 0, "start of {mission:?}");
        assert!(app.world().resource::<PlayerState>().grounded());
        command(&mut app, GameCommand::QuickSave);
        run(&mut app, 1);
        command(&mut app, GameCommand::QuickLoad);
        assert_eq!(landings_after(&mut app, 5), 0, "load in {mission:?}");
        assert!(app.world().resource::<PlayerState>().grounded());
    }
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_quickload_drops_a_blow_in_progress() {
    let (mut app, dir) = save_app("blow");
    let dummy = app.world().resource::<LevelLayout>().dummy;
    {
        let mut inv = app.world_mut().resource_mut::<PlayerInventory>();
        inv.0.sword = true;
        inv.0.selected = Some(Equip::Sword);
    }
    place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, 1.2),
        dummy + Vec3::Y * 1.2,
    );
    run(&mut app, 1);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 3);
    assert!(app.world().resource::<Hands>().blow.is_some());
    // The view stands stepped forward; the load puts it back at the eye at
    // once.
    app.insert_resource(crate::viewmodel::step::ViewStep {
        offset: Vec3::NEG_Z * 0.4,
        seen: None,
    });
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world()
            .resource::<crate::viewmodel::step::ViewStep>()
            .offset,
        Vec3::ZERO
    );
    // Past the cut's contact (0.195 s after the press).
    run(&mut app, 21);
    assert!(app.world().resource::<Hands>().blow.is_none());
    let cuts = app
        .world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap()
        .cuts;
    assert_eq!(cuts, 0, "the cut from before the load never lands");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_load_in_mid_air_still_lands_once() {
    let mut app = game_app();
    let mut save = capture(app.world_mut());
    save.player.pos = rr_core::math::V3::new(10.0, 1.5, 8.0);
    apply(app.world_mut(), &save);
    assert_eq!(landings_after(&mut app, 5), 0, "still falling");
    assert!(!app.world().resource::<PlayerState>().grounded());
    assert_eq!(landings_after(&mut app, 60), 1);
    assert!(app.world().resource::<PlayerState>().grounded());
}

#[test]
fn smoke_and_flying_arrows_do_not_outlive_a_load() {
    let mut app = game_app();
    let save = capture(app.world_mut());
    let smoke = crate::models::flame::Smoke {
        age: 0.0,
        material: Handle::default(),
    };
    app.world_mut().spawn((smoke, Transform::default()));
    let arrow = Arrow {
        vel: Vec3::X,
        kind: ArrowKind::Water,
        stuck: false,
        age: 0.0,
        power: crate::arrows::FULL_DRAW,
    };
    app.world_mut().spawn((arrow, Transform::default()));
    let world = app.world_mut();
    let pickups = world.query::<&Pickup>().iter(world).count();
    assert!(pickups > 0);
    apply(world, &save);
    let mut smoke = world.query::<&crate::models::flame::Smoke>();
    assert_eq!(smoke.iter(world).count(), 0);
    assert_eq!(world.query::<&Arrow>().iter(world).count(), 0);
    assert_eq!(world.query::<&Pickup>().iter(world).count(), pickups);
}

#[test]
fn a_map_that_does_not_fit_loads_unexplored() {
    let mut app = game_app();
    run(&mut app, 2);
    let mut save = capture(app.world_mut());
    assert!(app.world().resource::<ExploredMap>().count() > 0);
    save.world.explored_map = Some("f".to_string());
    apply(app.world_mut(), &save);
    assert_eq!(app.world().resource::<ExploredMap>().count(), 0);
}

/// The 0.7.0 fixtures of `rr_core`, written by the code of tag v0.7.0.
const V0_7_0_QUICKSAVES: [(MissionId, &str); 3] = [
    (
        MissionId::Tutorial,
        include_str!("../../../rr_core/tests/fixtures/save-0.7.0/quicksave-tutorial.json"),
    ),
    (
        MissionId::Mansion,
        include_str!("../../../rr_core/tests/fixtures/save-0.7.0/quicksave-mansion.json"),
    ),
    (
        MissionId::Warehouse,
        include_str!("../../../rr_core/tests/fixtures/save-0.7.0/quicksave-warehouse.json"),
    ),
];
const V0_7_0_PROFILE: &str =
    include_str!("../../../rr_core/tests/fixtures/save-0.7.0/profile.json");

/// The 0.8.0 fixtures of `rr_core`, written by the code of tag v0.8.0.
const V0_8_0_QUICKSAVES: [(MissionId, &str); 3] = [
    (
        MissionId::Tutorial,
        include_str!("../../../rr_core/tests/fixtures/save-0.8.0/quicksave-tutorial.json"),
    ),
    (
        MissionId::Mansion,
        include_str!("../../../rr_core/tests/fixtures/save-0.8.0/quicksave-mansion.json"),
    ),
    (
        MissionId::Warehouse,
        include_str!("../../../rr_core/tests/fixtures/save-0.8.0/quicksave-warehouse.json"),
    ),
];
const V0_8_0_PROFILE: &str =
    include_str!("../../../rr_core/tests/fixtures/save-0.8.0/profile.json");

/// The 0.10.0 and 0.11.0 fixtures of `rr_core` (WISH-081).
const V0_10_0_QUICKSAVES: [(MissionId, &str); 2] = [
    (
        MissionId::Tutorial,
        include_str!("../../../rr_core/tests/fixtures/save-0.10.0/quicksave-tutorial.json"),
    ),
    (
        MissionId::Mansion,
        include_str!("../../../rr_core/tests/fixtures/save-0.10.0/quicksave-mansion.json"),
    ),
];
const V0_11_0_QUICKSAVES: [(MissionId, &str); 3] = [
    (
        MissionId::Tutorial,
        include_str!("../../../rr_core/tests/fixtures/save-0.11.0/quicksave-tutorial.json"),
    ),
    (
        MissionId::Mansion,
        include_str!("../../../rr_core/tests/fixtures/save-0.11.0/quicksave-mansion.json"),
    ),
    (
        MissionId::Mansion,
        include_str!("../../../rr_core/tests/fixtures/save-0.11.0/quicksave-mansion-fallen.json"),
    ),
];

#[test]
fn published_v0_10_0_saves_load_in_the_game_and_play_goes_on() {
    published_saves_load_in_the_game(
        "v0_10_0",
        V0_10_0_QUICKSAVES,
        include_str!("../../../rr_core/tests/fixtures/save-0.10.0/profile.json"),
    );
}

#[test]
fn published_v0_11_0_saves_load_in_the_game_and_play_goes_on() {
    published_saves_load_in_the_game(
        "v0_11_0",
        V0_11_0_QUICKSAVES,
        include_str!("../../../rr_core/tests/fixtures/save-0.11.0/profile.json"),
    );
}

#[test]
fn published_v0_7_0_saves_load_in_the_game_and_play_goes_on() {
    // WISH-081, D9 of plan v0.8.0: a player who comes from 0.7.0 keeps
    // the career and each quickload, and the game runs on from there.
    published_saves_load_in_the_game("v0_7_0", V0_7_0_QUICKSAVES, V0_7_0_PROFILE);
}

#[test]
fn published_v0_8_0_saves_load_in_the_game_and_play_goes_on() {
    // WISH-081, C3 of plan v0.9.0: the same for a player who comes from
    // 0.8.0.
    published_saves_load_in_the_game("v0_8_0", V0_8_0_QUICKSAVES, V0_8_0_PROFILE);
}

/// Loads each quicksave of a published release with its profile, in the
/// game, and plays five seconds on from there.
fn published_saves_load_in_the_game<const N: usize>(
    tag: &str,
    quicksaves: [(MissionId, &str); N],
    profile: &str,
) {
    for (mission, json) in quicksaves {
        let (mut app, dir) = save_app(&format!("{tag}_{mission}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(quicksave_name(mission)), json).unwrap();
        fs::write(dir.join(crate::flow::PROFILE_FILE), profile).unwrap();
        assert_eq!(
            crate::flow::load_profile(&dir),
            rr_core::campaign::Profile::from_json(profile).unwrap()
        );
        assert!(!dir.join(crate::flow::BAD_PROFILE_FILE).exists());
        crate::flow::start_mission(app.world_mut(), mission);
        run(&mut app, 2);
        command(&mut app, GameCommand::QuickLoad);
        run(&mut app, 1);
        assert_eq!(
            app.world().resource::<crate::hud::Notice>().text,
            "Quickloaded.",
            "{mission:?}"
        );
        let saved = SaveGame::from_json(json).unwrap();
        let back = app.world().resource::<PlayerState>().position();
        assert!(
            back.distance(vec3(saved.player.pos)) < 1e-3,
            "{mission:?}: saved at {:?}, back at {back}",
            saved.player.pos
        );
        let now = capture(app.world_mut());
        assert_eq!(now.player.inventory, saved.player.inventory, "{mission:?}");
        assert_eq!(now.world.chests, saved.world.chests, "{mission:?}");
        assert_eq!(now.world.open_doors, saved.world.open_doors, "{mission:?}");
        assert_eq!(now.lights, saved.lights, "{mission:?}");
        let states = |s: &SaveGame| s.guards.iter().map(|g| (g.id, g.state)).collect::<Vec<_>>();
        assert_eq!(states(&now), states(&saved), "{mission:?}");
        // Five seconds of play from the loaded state, in the same level.
        run(&mut app, 300);
        assert_eq!(app.world().resource::<SelectedMission>().0, mission);
        let later = capture(app.world_mut());
        assert!(
            (later.player.pos - saved.player.pos).len() < 0.1,
            "{mission:?}: the player did not stay on his floor"
        );
        assert!(
            now.guards
                .iter()
                .zip(&later.guards)
                .any(|(a, b)| (a.pos - b.pos).len() > 0.5),
            "{mission:?}: no guard walked on"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}

/// The tutorial with Gerald fighting a lit player one metre west of him.
fn gerald_fights(app: &mut App) -> Entity {
    let g = gerald(app);
    let gf = app.world().get::<Transform>(g).unwrap().translation;
    let p = gf + Vec3::new(-1.0, 0.0, 0.0);
    place(app, p, gf + Vec3::Y * 1.6);
    app.world_mut().spawn((
        Transform::from_translation(p + Vec3::new(0.0, 1.2, 0.5)),
        crate::level::GameLight {
            id: 99,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    b.0.patrol = vec![rr_core::math::V3::new(gf.x, gf.y, gf.z)];
    b.0.state = AwarenessState::Pursuit;
    b.0.suspicion = 1.0;
    b.0.last_known = Some(rr_core::math::V3::new(p.x, p.y, p.z));
    g
}

#[test]
fn a_quicksave_in_the_middle_of_a_fight_goes_on_as_without_the_load() {
    use rr_core::ai::FightPhase;
    // Saved in the middle of the pause, the wind-up, the strike and the
    // recovery, the game goes on step by step as it did without the load:
    // the same phases, the same blow at the same step, the same damage.
    for phase in [
        FightPhase::StandOff,
        FightPhase::WindUp,
        FightPhase::Strike,
        FightPhase::Recovery,
    ] {
        let mut app = game_app();
        let g = gerald_fights(&mut app);
        let fight = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.fight;
        let mut steps = 0;
        while !fight(&app).is_some_and(|f| f.phase == phase && f.elapsed > 0) {
            run(&mut app, 1);
            steps += 1;
            assert!(steps < 300, "{phase:?} never came");
        }
        let save = capture(app.world_mut());
        assert_eq!(save.guards[0].fight, fight(&app), "{phase:?}");
        let watch = |app: &mut App| {
            let hp = |app: &App| app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
            (0..90)
                .map(|_| {
                    let before = hp(app);
                    run(app, 1);
                    // A blow is a drop of more than a point: the idle
                    // recovery restarts at a load (WISH-023), so the health
                    // itself may differ by its small gains. The time since
                    // his last parry is a look that a load drops (D22), so
                    // it is left out.
                    (
                        fight(app),
                        before - hp(app) > 1.0,
                        app.world()
                            .resource::<crate::guards::AttackTokens>()
                            .0
                            .clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let without = watch(&mut app);
        assert!(
            without.iter().any(|(.., hit, _)| *hit) || phase == FightPhase::Recovery,
            "{phase:?}: a blow lands in 1.5 s"
        );
        apply(app.world_mut(), &save);
        let with = watch(&mut app);
        assert_eq!(with, without, "{phase:?}");
    }
}

#[test]
fn a_quicksave_in_the_middle_of_the_sight_memory_goes_on_as_without_the_load() {
    use rr_core::ai::FightPhase;
    // The thief goes dark in the stand-off, so Gerald sees nothing of him.
    // Saved 0.5 s into the 2 s in which a fight still counts him as seen,
    // the game goes on step by step as it did without the load: the same
    // fight, then the search at the same step.
    let mut app = game_app();
    let g = gerald_fights(&mut app);
    let brain = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.clone();
    let mut steps = 0;
    while !brain(&app)
        .fight
        .is_some_and(|f| f.phase == FightPhase::StandOff)
    {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 300, "no stand-off");
    }
    app.add_systems(
        FixedUpdate,
        (|mut exposure: ResMut<crate::stealth::PlayerExposure>| exposure.visibility = 0.0)
            .after(crate::stealth::StealthUpdate)
            .before(crate::guards::GuardUpdate),
    );
    while brain(&app).fight.is_none_or(|f| f.unseen <= 500_000) {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 400, "he still sees him");
    }
    let save = capture(app.world_mut());
    assert_eq!(save.guards[0].fight, brain(&app).fight);
    let watch = |app: &mut App| {
        (0..120)
            .map(|_| {
                run(app, 1);
                let b = brain(app);
                (b.state, b.fight)
            })
            .collect::<Vec<_>>()
    };
    let without = watch(&mut app);
    assert!(
        without
            .iter()
            .any(|(state, fight)| *state == AwarenessState::Searching && fight.is_none()),
        "the search comes within 2 s"
    );
    // Through the file, as a quickload reads it.
    let file = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
    apply(app.world_mut(), &file);
    let with = watch(&mut app);
    assert_eq!(with, without);
}

#[test]
fn a_loaded_token_holder_who_no_longer_fights_frees_the_token() {
    let mut app = game_app();
    let g = gerald_fights(&mut app);
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    let mut save = capture(app.world_mut());
    // A save whose token holder has stopped fighting (an edited file).
    save.tokens = vec![id];
    save.guards[0].fight = None;
    save.guards[0].state = AwarenessState::Routine;
    apply(app.world_mut(), &save);
    assert_eq!(
        app.world().resource::<crate::guards::AttackTokens>().0,
        vec![id]
    );
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::guards::AttackTokens>().0,
        Vec::new(),
        "freed in the first step"
    );
}

#[test]
fn a_load_that_does_not_hold_a_fighting_guard_ends_his_fight() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights(&mut app);
    let fight = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.fight;
    let mut steps = 0;
    while !fight(&app).is_some_and(|f| f.phase == FightPhase::WindUp) {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 300, "no wind-up");
    }
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    let mut save = capture(app.world_mut());
    assert_eq!(save.tokens, vec![id], "he holds the token in his wind-up");
    // A save without him: he keeps his state, but his blow is over.
    save.guards.clear();
    apply(app.world_mut(), &save);
    assert_eq!(fight(&app), None);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::guards::AttackTokens>().0,
        Vec::new(),
        "the token is free after the first step"
    );
}

#[test]
fn the_block_and_the_alarm_calls_are_saved_and_loaded() {
    let mut app = game_app();
    let block = rr_core::ai::Block {
        raised: true,
        age: 120_000,
        broken: false,
        no_regen: 0,
    };
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerBlock>()
        .0 = block;
    let call = rr_core::math::V3::new(1.0, 1.6, -2.0);
    app.world_mut()
        .resource_mut::<crate::guards::AlarmCalls>()
        .0 = vec![call];
    let save = capture(app.world_mut());
    assert_eq!(save.block, block);
    assert_eq!(save.alarm_calls, vec![call]);
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerBlock>()
        .0 = rr_core::ai::Block::default();
    app.world_mut()
        .resource_mut::<crate::guards::AlarmCalls>()
        .0
        .clear();
    apply(app.world_mut(), &save);
    assert_eq!(
        app.world().resource::<crate::vitals::PlayerBlock>().0,
        block
    );
    assert_eq!(
        app.world().resource::<crate::guards::AlarmCalls>().0,
        vec![call]
    );
}

#[test]
fn pieter_loaded_from_0_7_0_walks_the_round_of_the_level() {
    // The 0.7.0 warehouse save holds Pieter's first post as 0.7.0 had it,
    // at (10.75, 4, −4.75) between his desk and the walls, where the grid
    // of his floor has no free cell. A load takes his round from the level
    // data, whose first post is (10.75, 4, −6.75); awake, he walks it.
    let (mission, json) = V0_7_0_QUICKSAVES[2];
    let mut save = SaveGame::from_json(json).unwrap();
    let pieter = save.guards.iter_mut().find(|g| g.id == GuardId(5)).unwrap();
    assert_eq!(pieter.state, AwarenessState::Unconscious);
    pieter.state = AwarenessState::Routine;
    pieter.suspicion = 0.0;
    let old = pieter.patrol[0];
    assert_eq!(old, rr_core::math::V3::new(10.75, 4.0, -4.75));
    assert_eq!(pieter.patrol_index, 0);
    let (mut app, dir) = save_app("v0_7_0_pieter");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(quicksave_name(mission)), save.to_json().unwrap()).unwrap();
    crate::flow::start_mission(app.world_mut(), mission);
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    *app.world_mut().resource_mut::<crate::player::Phase>() = crate::player::Phase::Dead;
    run(&mut app, 3);
    let e = guard_with_id(&mut app, GuardId(5));
    let feet = app.world().get::<Transform>(e).unwrap().translation;
    assert!((feet.y - 4.0).abs() < 1e-3, "upstairs: {feet}");
    let grid = app.world().resource::<Nav>().at(feet.y).unwrap().clone();
    assert!(!grid.walkable_at(vec3(old)), "no free cell at the old post");
    let brain = &app.world().get::<GuardBrain>(e).unwrap().0;
    assert_eq!(
        brain.patrol,
        vec![
            rr_core::math::V3::new(10.75, 4.0, -6.75),
            rr_core::math::V3::new(5.25, 4.0, -9.75)
        ]
    );
    assert_eq!(brain.patrol_index, 0);
    let mut passed = false;
    for _ in 0..60 * 30 {
        run(&mut app, 1);
        if app.world().get::<GuardBrain>(e).unwrap().0.patrol_index == 1 {
            passed = true;
            break;
        }
    }
    assert!(passed, "he passes his first post within 30 s");
    fs::remove_dir_all(&dir).unwrap();
}

/// The entity of the guard with `id`.
fn guard_with_id(app: &mut App, id: GuardId) -> Entity {
    app.world_mut()
        .query::<(Entity, &GuardBrain)>()
        .iter(app.world())
        .find(|(_, b)| b.0.id == id)
        .map(|(e, _)| e)
        .unwrap()
}

#[test]
fn a_v0_8_0_mansion_save_still_sends_bruno_to_his_library_post() {
    // G1 of plan v0.9.0: the walk grid of 0.8.0 had no free cell in the
    // library door, so it moved Bruno's library post into the hall beside
    // that door, and a 0.8.0 save keeps it there. A load takes his round
    // from the level data, and he walks into the library again.
    let (mission, json) = V0_8_0_QUICKSAVES[1];
    let saved = SaveGame::from_json(json).unwrap();
    let library = rr_core::math::V3::new(-7.25, 0.0, -3.25);
    let bruno = saved.guards.iter().find(|g| g.id == GuardId(4)).unwrap();
    assert_eq!(bruno.patrol[2], rr_core::math::V3::new(-2.375, 0.0, -5.125));
    let (mut app, dir) = save_app("v0_8_0_bruno");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(quicksave_name(mission)), json).unwrap();
    crate::flow::start_mission(app.world_mut(), mission);
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    *app.world_mut().resource_mut::<crate::player::Phase>() = crate::player::Phase::Dead;
    run(&mut app, 3);
    let e = guard_with_id(&mut app, GuardId(4));
    let brain = &app.world().get::<GuardBrain>(e).unwrap().0;
    assert_eq!(brain.patrol[2], library, "the post of the level data");
    assert_eq!(brain.patrol_index, bruno.patrol_index);
    assert_eq!(brain.state, bruno.state);
    // He arrives there: the free cell nearest to the post lies 0.48 m from
    // it (the shelves keep their clearance), within his arrival radius, as
    // in `guards::tests::bruno_walks_his_round_into_the_library_and_reaches_his_post_there`.
    // The hall post of the save lies 5.2 m away.
    let mut nearest = f32::MAX;
    for _ in 0..60 * 90 {
        run(&mut app, 1);
        let feet = app.world().get::<Transform>(e).unwrap().translation;
        nearest = nearest.min(feet.xz().distance(vec3(library).xz()));
        if nearest <= rr_core::ai::ARRIVE_RADIUS {
            break;
        }
    }
    assert!(
        nearest <= rr_core::ai::ARRIVE_RADIUS,
        "Bruno came no nearer than {nearest} m"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_load_takes_each_mission_guards_round_from_the_level_by_his_id() {
    // A save whose rounds differ from the level data: Bruno's third post
    // in the hall, Henrike's round cut to one post. After the load each
    // walks the round of the level with his id, from the post he was
    // walking to; the rest of what the save holds stays.
    let (mut app, _dir) = save_app("round_by_id");
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    run(&mut app, 2);
    let layout = rr_core::campaign::layout(MissionId::Mansion).unwrap();
    let level = |id: GuardId| {
        layout
            .guards
            .iter()
            .find(|g| g.id == id)
            .unwrap()
            .route
            .clone()
    };
    let mut save = capture(app.world_mut());
    for g in &mut save.guards {
        if g.id == GuardId(4) {
            g.patrol[2] = rr_core::math::V3::new(-2.375, 0.0, -5.125);
            g.patrol_index = 2;
        }
        if g.id == GuardId(2) {
            g.patrol.truncate(1);
            g.suspicion = 0.4;
        }
    }
    apply(app.world_mut(), &save);
    for g in &save.guards {
        let e = guard_with_id(&mut app, g.id);
        let brain = &app.world().get::<GuardBrain>(e).unwrap().0;
        assert_eq!(brain.patrol, level(g.id), "{:?}", g.id);
        assert_eq!(brain.patrol_index, g.patrol_index, "{:?}", g.id);
        assert_eq!(brain.suspicion, g.suspicion, "{:?}", g.id);
        assert_eq!(brain.pos, g.pos, "{:?}", g.id);
    }
}

#[test]
fn a_guard_with_no_round_in_the_level_data_keeps_the_round_of_the_save() {
    // In the yard Gerald's round changes with the lessons (the gate post
    // after the sneaking lesson); the yard has no mission level data, so
    // a load keeps the round that the save holds.
    let mut app = game_app();
    let g = gerald(&mut app);
    let gate: Vec<rr_core::math::V3> = app
        .world()
        .resource::<LevelLayout>()
        .gate_patrol
        .iter()
        .map(|p| rr_core::math::V3::new(p.x, p.y, p.z))
        .collect();
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = gate.clone();
    let save = capture(app.world_mut());
    let first: Vec<rr_core::math::V3> = app
        .world()
        .resource::<LevelLayout>()
        .patrol
        .iter()
        .map(|p| rr_core::math::V3::new(p.x, p.y, p.z))
        .collect();
    // The two rounds differ, so the load shows which one he keeps.
    assert_ne!(gate, first);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = first;
    apply(app.world_mut(), &save);
    assert_eq!(app.world().get::<GuardBrain>(g).unwrap().0.patrol, gate);
}

/// Ids of the pickups lying in the level.
fn pickups_lying(app: &mut App) -> BTreeSet<String> {
    app.world_mut()
        .query::<&Pickup>()
        .iter(app.world())
        .map(|p| p.id.clone())
        .collect()
}

#[test]
fn a_v0_8_0_warehouse_save_loads_with_the_fire_arrows_in_place() {
    // S4 and F1 of plan v0.9.0: 0.8.0 had no fire arrows in the warehouse,
    // so its save names neither bundle; after the load both lie where the
    // level puts them, and the thief carries the fire arrows of the save.
    let (mission, json) = V0_8_0_QUICKSAVES[2];
    let saved = SaveGame::from_json(json).unwrap();
    assert_eq!(saved.player.inventory.arrows[ArrowKind::Fire.index()], 0);
    let (mut app, dir) = save_app("v0_8_0_fire_arrows");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(quicksave_name(mission)), json).unwrap();
    crate::flow::start_mission(app.world_mut(), mission);
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    let lying = pickups_lying(&mut app);
    for id in ["signal_arrows", "lookouts_arrows"] {
        assert!(lying.contains(id), "{id} in {lying:?}");
        assert!(!saved.collected.iter().any(|c| c == id), "{id}");
    }
    let carried = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(carried.arrows, saved.player.inventory.arrows);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_taken_fire_arrow_bundle_stays_taken_through_a_quicksave() {
    let (mut app, dir) = save_app("fire_arrows_taken");
    crate::flow::start_mission(app.world_mut(), MissionId::Warehouse);
    run(&mut app, 2);
    let at = app
        .world_mut()
        .query::<(&Pickup, &Transform)>()
        .iter(app.world())
        .find(|(p, _)| p.id == "signal_arrows")
        .map(|(_, t)| t.translation)
        .unwrap();
    place(&mut app, Vec3::new(19.25, 0.0, 9.6), at);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(!pickups_lying(&mut app).contains("signal_arrows"));
    // Its glow went with it: only the lookout's slow match still smoulders.
    let matches = app
        .world_mut()
        .query::<&crate::models::pickups::MatchLight>()
        .iter(app.world())
        .count();
    assert_eq!(matches, 1);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 2);
    let saved = read_quicksave(&dir, MissionId::Warehouse).unwrap();
    assert_eq!(saved.collected, vec!["signal_arrows".to_string()]);
    assert_eq!(saved.player.inventory.arrows[ArrowKind::Fire.index()], 3);
    // Version 5 since 0.10.0 (wound points and stuck arrows).
    assert_eq!(saved.version, rr_core::save::SAVE_VERSION);
    assert_eq!(rr_core::save::SAVE_VERSION, 6);
    assert_eq!(saved.world.stuck_arrows, Vec::new());
    // The arrows are spent and the bundle taken when the save is loaded.
    app.world_mut().resource_mut::<PlayerInventory>().0.arrows[ArrowKind::Fire.index()] = 0;
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    let lying = pickups_lying(&mut app);
    assert!(!lying.contains("signal_arrows"), "{lying:?}");
    assert!(lying.contains("lookouts_arrows"), "{lying:?}");
    let carried = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(carried.arrows[ArrowKind::Fire.index()], 3);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_v0_8_0_mansion_save_loads_with_every_link_door_shut() {
    // BUG-008: saves keep an opened link door among the open doors. A save
    // of 0.8.0 names none, so a load shuts every link door again, as they
    // always were in 0.8.0, whatever the thief had opened before the load.
    let (mission, json) = V0_8_0_QUICKSAVES[1];
    let saved = SaveGame::from_json(json).unwrap();
    assert_eq!(saved.world.open_doors, BTreeSet::new());
    let (mut app, dir) = save_app("v0_8_0_link_doors");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(quicksave_name(mission)), json).unwrap();
    crate::flow::start_mission(app.world_mut(), mission);
    run(&mut app, 2);
    let all: BTreeSet<String> = ["front_gate", "front_door", "kitchen_door", "garden_doors"]
        .map(String::from)
        .into();
    crate::link_doors::restore_link_doors(app.world_mut(), &all);
    assert_eq!(crate::link_doors::open_link_doors(app.world_mut()), all);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    assert_eq!(
        crate::link_doors::open_link_doors(app.world_mut()),
        BTreeSet::new()
    );
    let shut = app
        .world_mut()
        .query_filtered::<&crate::link_doors::LinkDoor, With<Collider>>()
        .iter(app.world())
        .count();
    assert_eq!(shut, 4);
    // The thief stands where the save put him, clear of every shut leaf.
    let feet = app.world().resource::<PlayerState>().position();
    assert!(feet.distance(vec3(saved.player.pos)) < 0.05, "{feet}");
    let body = crate::collision::Aabb::from_center(feet + Vec3::Y * 0.9, Vec3::new(0.3, 0.85, 0.3));
    for leaf in app
        .world_mut()
        .query::<&crate::link_doors::LinkDoor>()
        .iter(app.world())
    {
        let b = leaf.blocker;
        let apart = body.max.cmplt(b.min).any() || body.min.cmpgt(b.max).any();
        assert!(apart, "{} at {feet}", leaf.piece.id);
    }
}

/// Keeps the player lit at visibility 0.5 for the guards' eyes.
fn lit_player(mut exposure: ResMut<crate::stealth::PlayerExposure>) {
    exposure.visibility = 0.5;
}

#[test]
fn a_quicksave_while_a_guard_sees_the_player_loads_back() {
    // What a guard saw on his last tick is not saved: a quicksave while he
    // sees the player is written, because it loads back equal.
    let (mut app, dir) = save_app("seen");
    app.add_systems(
        FixedUpdate,
        lit_player
            .after(crate::stealth::StealthUpdate)
            .before(crate::guards::GuardUpdate),
    );
    let g = gerald(&mut app);
    let brain = app.world().get::<GuardBrain>(g).unwrap().0.clone();
    let eye = vec3(brain.pos);
    let facing = vec3(brain.facing).with_y(0.0).normalize();
    let feet = Vec3::new(eye.x, 0.0, eye.z) + facing * 3.0;
    place(&mut app, feet, eye);
    run(&mut app, 3);
    let seen = app.world().get::<crate::guards::LastSight>(g).unwrap().0;
    assert!(seen.strength > 0.5 && !seen.bumped, "{seen:?}");
    let save = crate::savegame::capture(app.world_mut());
    let json = save.to_json().expect("written");
    assert_eq!(rr_core::save::SaveGame::from_json(&json).unwrap(), save);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quicksaved."
    );
    fs::remove_dir_all(&dir).ok();
}

/// Looses a broadhead at guard `g` from 0.6 m east of him, `height`
/// above his feet, and lets it land.
fn shoot_guard(app: &mut App, g: Entity, height: f32) -> Entity {
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    let arrow = app
        .world_mut()
        .spawn((
            Arrow {
                vel: Vec3::NEG_X * 30.0,
                kind: ArrowKind::Broadhead,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(feet + Vec3::new(0.6, height, 0.0)),
        ))
        .id();
    run(app, 4);
    arrow
}

/// An arrow of `kind` at rest at `at`, pointing `dir`.
fn lay_arrow(app: &mut App, kind: ArrowKind, at: Vec3, dir: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            Arrow {
                vel: dir,
                kind,
                stuck: true,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(at).with_rotation(crate::arrows::arrow_rotation(dir)),
        ))
        .id()
}

fn first_guard(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap()
}

/// Every arrow: its kind, where it is drawn, whether it still waits for
/// its mesh, and the guard that holds it.
fn arrows_now(app: &mut App) -> Vec<(ArrowKind, Transform, bool, Option<Entity>)> {
    app.world_mut()
        .query::<(
            &Arrow,
            &Transform,
            Has<crate::viewmodel::ArrowLook>,
            Option<&crate::arrows::stay::HeldBy>,
        )>()
        .iter(app.world())
        .map(|(a, t, look, h)| (a.kind, *t, look, h.map(|h| h.guard)))
        .collect()
}

#[test]
fn stuck_arrows_survive_save_and_load() {
    use rr_core::save::ArrowHolder;
    let mut app = game_app();
    run(&mut app, 2);
    let g = first_guard(&mut app);
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    // Killed by an arrow in the right side of his head; he lies with it.
    // (An arrow from behind would slip out of him as he falls, Q86.)
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.facing =
        rr_core::math::V3::new(0.0, 0.0, -1.0);
    app.world_mut().get_mut::<Transform>(g).unwrap().rotation = Quat::IDENTITY;
    run(&mut app, 1);
    let in_him = shoot_guard(&mut app, g, 1.65);
    run(&mut app, 120);
    let oblique = Vec3::new(0.37, -0.21, -0.9).normalize();
    let wall = lay_arrow(
        &mut app,
        ArrowKind::Broadhead,
        Vec3::new(3.25, 1.618, -2.75),
        oblique,
    );
    let flat = lay_arrow(
        &mut app,
        ArrowKind::Blunt,
        Vec3::new(-2.0, 0.0, 1.5),
        Vec3::X,
    );
    run(&mut app, 1);
    let lying = *app.world().get::<Transform>(in_him).unwrap();
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    assert!(
        lying.translation.y - feet.y < 0.6,
        "on his lying body: {lying:?}"
    );
    let save = capture(app.world_mut());
    let list = &save.world.stuck_arrows;
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(list[0].holder, ArrowHolder::Guard(id), "the oldest first");
    assert_eq!(list[1].holder, ArrowHolder::World);
    assert_eq!(list[1].kind, ArrowKind::Broadhead);
    assert_eq!(list[1].pos, rr_core::math::V3::new(3.25, 1.618, -2.75));
    assert_eq!(
        (list[2].kind, list[2].holder),
        (ArrowKind::Blunt, ArrowHolder::World)
    );
    let back = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
    assert_eq!(back.world.stuck_arrows, save.world.stuck_arrows);
    // Loaded over the live world, with one more arrow in flight: the old
    // arrows go, the saved ones come back once each.
    let flying = app
        .world_mut()
        .spawn((
            Arrow {
                vel: Vec3::Y * 30.0,
                kind: ArrowKind::Broadhead,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_xyz(0.0, 40.0, 0.0),
        ))
        .id();
    apply(app.world_mut(), &back);
    for e in [in_him, wall, flat, flying] {
        assert!(app.world().get_entity(e).is_err(), "{e:?} is gone");
    }
    let now = arrows_now(&mut app);
    assert_eq!(now.len(), 3, "{now:?}");
    assert!(
        now.iter().all(|(_, _, look, _)| *look),
        "each gets its mesh"
    );
    let held: Vec<_> = now.iter().filter(|a| a.3 == Some(g)).collect();
    assert_eq!(held.len(), 1);
    assert!(
        held[0].1.translation.distance(lying.translation) < 0.01,
        "{:?} {lying:?}",
        held[0].1
    );
    let w = now
        .iter()
        .find(|a| a.0 == ArrowKind::Broadhead && a.3.is_none())
        .unwrap();
    assert!(
        w.1.translation
            .abs_diff_eq(Vec3::new(3.25, 1.618, -2.75), 1e-5)
    );
    assert!((w.1.rotation * Vec3::NEG_Z).dot(oblique) > 0.9999);
    run(&mut app, 2);
    let again = capture(app.world_mut());
    assert_eq!(
        again.world.stuck_arrows, save.world.stuck_arrows,
        "save, load, save"
    );
    // An arrow that comes to rest after the load is the newest.
    lay_arrow(
        &mut app,
        ArrowKind::Blunt,
        Vec3::new(1.0, 0.0, -1.0),
        Vec3::Z,
    );
    run(&mut app, 1);
    let more = capture(app.world_mut()).world.stuck_arrows;
    assert_eq!(more.len(), 4, "{more:?}");
    assert_eq!(more[..3], save.world.stuck_arrows[..]);
    assert_eq!(more[3].pos, rr_core::math::V3::new(1.0, 0.0, -1.0));
    // In a fresh game the guard is a new entity: the arrow finds his body
    // and lies on it once he has slumped.
    let mut fresh = game_app();
    run(&mut fresh, 2);
    apply(fresh.world_mut(), &back);
    run(&mut fresh, 120);
    let g2 = first_guard(&mut fresh);
    let feet = fresh.world().get::<Transform>(g2).unwrap().translation;
    let now = arrows_now(&mut fresh);
    let held: Vec<_> = now.iter().filter(|a| a.3 == Some(g2)).collect();
    assert_eq!(held.len(), 1, "{now:?}");
    assert!(
        held[0].1.translation.y - feet.y < 0.6,
        "on his lying body: {:?}",
        held[0].1
    );
    assert!(held[0].1.translation.distance(lying.translation) < 0.05);
    assert_eq!(
        capture(fresh.world_mut()).world.stuck_arrows,
        save.world.stuck_arrows
    );
}

#[test]
fn a_burning_fire_arrow_is_not_saved() {
    let mut app = game_app();
    run(&mut app, 2);
    let burning = lay_arrow(&mut app, ArrowKind::Fire, Vec3::new(0.0, 1.0, 0.0), Vec3::X);
    lay_arrow(
        &mut app,
        ArrowKind::Water,
        Vec3::new(0.5, 1.0, 0.0),
        Vec3::X,
    );
    lay_arrow(
        &mut app,
        ArrowKind::Poison,
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::X,
    );
    let kept = lay_arrow(
        &mut app,
        ArrowKind::Broadhead,
        Vec3::new(1.5, 1.0, 0.0),
        Vec3::X,
    );
    run(&mut app, 1);
    assert!(app.world().get_entity(burning).is_ok());
    let save = capture(app.world_mut());
    let kinds: Vec<ArrowKind> = save.world.stuck_arrows.iter().map(|a| a.kind).collect();
    assert_eq!(kinds, vec![ArrowKind::Broadhead]);
    apply(app.world_mut(), &save);
    run(&mut app, 1);
    assert!(app.world().get_entity(burning).is_err(), "a load drops it");
    assert!(
        app.world().get_entity(kept).is_err(),
        "the saved one comes back as a new arrow"
    );
    let now = arrows_now(&mut app);
    assert_eq!(now.len(), 1, "{now:?}");
    assert_eq!(
        app.world()
            .resource::<crate::stealth::BurningArrows>()
            .0
            .len(),
        0
    );
}

#[test]
fn a_quicksave_in_the_middle_of_the_second_out_of_reach_goes_on_as_without_the_load() {
    use rr_core::ai::FightPhase;
    // Gerald stands rooted in his stand-off; the thief steps out of his
    // reach, still within 2.5 m. Saved 0.5 s into the 1.0 s after which he
    // approaches again, the game goes on step by step as without the load.
    let mut app = game_app();
    let g = gerald_fights(&mut app);
    let brain = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.clone();
    let mut steps = 0;
    while !brain(&app)
        .fight
        .is_some_and(|f| f.phase == FightPhase::StandOff)
    {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 300, "no stand-off");
    }
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
        // A long pause, so he does not wind up first.
        b.0.fight.as_mut().unwrap().pause = 5_000_000;
    }
    let gf = app.world().get::<Transform>(g).unwrap().translation;
    let p = gf + Vec3::new(-1.6, 0.0, 0.0);
    place(&mut app, p, gf + Vec3::Y * 1.6);
    while brain(&app).fight.is_none_or(|f| f.out_of_reach <= 500_000) {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 400, "still in reach");
    }
    let save = capture(app.world_mut());
    assert_eq!(save.guards[0].fight, brain(&app).fight);
    let watch = |app: &mut App| {
        (0..60)
            .map(|_| {
                run(app, 1);
                brain(app).fight
            })
            .collect::<Vec<_>>()
    };
    let without = watch(&mut app);
    assert!(
        without
            .iter()
            .any(|f| f.is_some_and(|f| f.phase == FightPhase::Approach)),
        "he approaches again within 1 s: {without:?}"
    );
    let file = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
    apply(app.world_mut(), &file);
    let with = watch(&mut app);
    assert_eq!(with, without);
}

#[test]
fn a_quicksave_with_a_flinch_an_owed_stagger_and_a_lock_goes_on_as_without_the_load() {
    use rr_core::ai::fight::openings::Hurt;
    use rr_core::ai::{FightPhase, Sight, SwordBlow, Tier, hit_by_sword};
    // Cut from his side in the pause he flinches, in the wind-up he owes a
    // stagger; either way he is locked against the next cut (design 6.3).
    // Saved a few steps later and loaded through the file, the game goes on
    // step by step as without the load.
    for (phase, after) in [(FightPhase::StandOff, 5), (FightPhase::WindUp, 3)] {
        let mut app = game_app();
        let g = gerald_fights(&mut app);
        let brain = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.clone();
        let mut steps = 0;
        while !brain(&app)
            .fight
            .is_some_and(|f| f.phase == phase && f.elapsed > 0)
        {
            run(&mut app, 1);
            steps += 1;
            assert!(steps < 300, "{phase:?} never came");
        }
        let gf = app.world().get::<Transform>(g).unwrap().translation;
        let side = rr_core::math::V3::new(gf.x, gf.y + 1.6, gf.z - 1.0);
        let seen = Sight {
            strength: 1.0,
            bumped: false,
        };
        {
            let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
            let outcome = hit_by_sword(&mut b.0, SwordBlow::Slash, Tier::Militia, side, seen);
            assert_eq!(outcome, rr_core::ai::HitOutcome::Wounded, "{phase:?}");
        }
        run(&mut app, after);
        let save = capture(app.world_mut());
        let saved = save.guards[0].fight.expect("he fights");
        assert_eq!(Some(saved), brain(&app).fight, "{phase:?}");
        assert_ne!(saved.hurt, Hurt::default(), "{phase:?}");
        let watch = |app: &mut App| {
            let hp = |app: &App| app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
            (0..90)
                .map(|_| {
                    let before = hp(app);
                    run(app, 1);
                    (brain(app).fight, before - hp(app) > 1.0)
                })
                .collect::<Vec<_>>()
        };
        let without = watch(&mut app);
        let file = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
        apply(app.world_mut(), &file);
        let with = watch(&mut app);
        assert_eq!(with, without, "{phase:?}");
    }
}

/// A guard with a sword, id `id`, at `at`, who hunts the player at `p`.
fn swordsman(app: &mut App, id: u32, at: Vec3, p: Vec3) -> Entity {
    use rr_core::math::V3;
    let info = crate::guards::GuardInfo {
        name: "Ruprecht".to_string(),
        voice: crate::hud::VoiceId::Sergeant,
        body: crate::guards::model::OTTOKAR,
        peg: None,
    };
    let eye = crate::guards::eye_of(at, &info);
    let mut brain = rr_core::ai::Guard::new(
        rr_core::ai::GuardId(id),
        V3::new(eye.x, eye.y, eye.z),
        vec![V3::new(at.x, at.y, at.z)],
        0x5EED_0000 + u64::from(id),
    );
    let to = (p - at).with_y(0.0).normalize();
    brain.facing = V3::new(to.x, 0.0, to.z);
    brain.state = AwarenessState::Pursuit;
    brain.suspicion = 1.0;
    brain.shouted = true;
    brain.last_known = Some(V3::new(p.x, p.y, p.z));
    app.world_mut()
        .spawn((
            GuardBrain(brain),
            info,
            crate::guards::GuardIntent::default(),
            GuardWalk::default(),
            Transform::from_translation(at),
        ))
        .id()
}

#[test]
fn a_quicksave_with_two_tokens_held_loads_back_equal() {
    // Gerald and two swordsmen fight the thief: from three guards on there
    // are two tokens. Saved while both are held, the list of holders loads
    // as it was and the game goes on as without the load.
    let mut app = game_app();
    let g = gerald_fights(&mut app);
    let gf = app.world().get::<Transform>(g).unwrap().translation;
    let p = gf + Vec3::new(-1.0, 0.0, 0.0);
    let others = [
        swordsman(&mut app, 7, p + Vec3::new(-0.8, 0.0, 0.6), p),
        swordsman(&mut app, 8, p + Vec3::new(-0.8, 0.0, -0.6), p),
    ];
    let tokens = |app: &App| {
        app.world()
            .resource::<crate::guards::AttackTokens>()
            .0
            .clone()
    };
    let mut steps = 0;
    while tokens(&app).len() < 2 {
        run(&mut app, 1);
        steps += 1;
        assert!(steps < 600, "never two blows at once");
    }
    let save = capture(app.world_mut());
    assert_eq!(save.tokens, tokens(&app));
    assert_eq!(save.tokens.len(), 2);
    let file = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
    assert_eq!(file.tokens, save.tokens);
    let fights = |app: &App| {
        [g, others[0], others[1]].map(|e| app.world().get::<GuardBrain>(e).unwrap().0.fight)
    };
    let watch = |app: &mut App| {
        (0..60)
            .map(|_| {
                run(app, 1);
                (fights(app), tokens(app))
            })
            .collect::<Vec<_>>()
    };
    let without = watch(&mut app);
    apply(app.world_mut(), &file);
    assert_eq!(tokens(&app), save.tokens);
    let with = watch(&mut app);
    assert_eq!(with, without);
}

/// Gerald fights a lit player who holds the sword with `stamina`.
fn gerald_fights_a_swordsman(app: &mut App, stamina: f32) -> Entity {
    let g = gerald_fights(app);
    let mut inv = rr_core::inventory::Inventory::new();
    inv.sword = true;
    inv.selected = Some(rr_core::inventory::Equip::Sword);
    app.world_mut()
        .resource_mut::<crate::interact::PlayerInventory>()
        .0 = inv;
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .stamina = stamina;
    g
}

fn hold_cancel(app: &mut App, on: bool) {
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(crate::input::Action::Cancel, on);
}

/// Runs until Gerald is in `phase` and past its start.
fn run_into(app: &mut App, g: Entity, phase: rr_core::ai::FightPhase) {
    for _ in 0..400 {
        let fight = app.world().get::<GuardBrain>(g).unwrap().0.fight;
        if fight.is_some_and(|f| f.phase == phase && f.elapsed > 0) {
            return;
        }
        run(app, 1);
    }
    panic!("{phase:?} never came");
}

/// What the next 90 steps bring, step by step: Gerald's fight, whether a
/// blow of more than a point landed, and the block.
fn watch_the_block(
    app: &mut App,
    g: Entity,
) -> Vec<(Option<rr_core::ai::Fight>, bool, rr_core::ai::Block)> {
    let hp = |app: &App| app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    (0..90)
        .map(|_| {
            let before = hp(app);
            run(app, 1);
            (
                app.world().get::<GuardBrain>(g).unwrap().0.fight,
                before - hp(app) > 1.0,
                app.world().resource::<crate::vitals::PlayerBlock>().0,
            )
        })
        .collect()
}

/// Fails at the first step where `with` and `without` differ.
fn same_steps<T: PartialEq + std::fmt::Debug>(with: &[T], without: &[T]) {
    assert_eq!(with.len(), without.len());
    let first = with.iter().zip(without).position(|(a, b)| a != b);
    assert_eq!(first, None, "{:?}", first.map(|i| (&with[i], &without[i])));
}

#[test]
fn a_quicksave_with_the_block_raised_in_a_wind_up_stops_the_blow() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights_a_swordsman(&mut app, 1.0);
    run_into(&mut app, g, FightPhase::WindUp);
    hold_cancel(&mut app, true);
    run(&mut app, 3);
    assert!(
        app.world()
            .resource::<crate::vitals::PlayerBlock>()
            .0
            .raised
    );
    let save = capture(app.world_mut());
    let without = watch_the_block(&mut app, g);
    assert!(without.iter().all(|(_, hit, _)| !hit), "the block stops it");
    assert!(
        without
            .iter()
            .any(|(f, ..)| f.is_some_and(|f| f.phase == FightPhase::Recovery))
    );
    apply(app.world_mut(), &save);
    let with = watch_the_block(&mut app, g);
    same_steps(&with, &without);
}

#[test]
fn a_quicksave_inside_the_strike_keeps_a_late_block_late() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights_a_swordsman(&mut app, 1.0);
    run_into(&mut app, g, FightPhase::Strike);
    hold_cancel(&mut app, true);
    run(&mut app, 1);
    let save = capture(app.world_mut());
    assert!(save.block.raised, "raised inside the strike");
    let without = watch_the_block(&mut app, g);
    assert!(
        without.iter().any(|(_, hit, _)| *hit),
        "too late: the blow lands"
    );
    apply(app.world_mut(), &save);
    let with = watch_the_block(&mut app, g);
    same_steps(&with, &without);
}

#[test]
fn a_block_pressed_during_a_cut_does_not_rise_after_a_load() {
    use rr_core::ai::FightPhase;
    let raised = |app: &App| {
        app.world()
            .resource::<crate::vitals::PlayerBlock>()
            .0
            .raised
    };
    let mut app = game_app();
    let g = gerald_fights_a_swordsman(&mut app, 1.0);
    run_into(&mut app, g, FightPhase::WindUp);
    let attack = |app: &mut App, on| {
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(crate::input::Action::Primary, on);
    };
    attack(&mut app, true);
    run(&mut app, 2);
    attack(&mut app, false);
    hold_cancel(&mut app, true);
    run(&mut app, 2);
    assert!(app.world().resource::<Hands>().blow.is_some() && !raised(&app));
    // The load drops the cut, and the block that waited for its end goes
    // with it (D20): the button must be pressed again.
    let save = capture(app.world_mut());
    apply(app.world_mut(), &save);
    for _ in 0..30 {
        run(&mut app, 1);
        assert!(!raised(&app), "no press since the load");
    }
    hold_cancel(&mut app, false);
    run(&mut app, 1);
    hold_cancel(&mut app, true);
    run(&mut app, 2);
    assert!(raised(&app), "a fresh press raises it");
}

#[test]
fn a_quicksave_after_a_broken_block_keeps_it_down() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights_a_swordsman(&mut app, 1.0);
    run_into(&mut app, g, FightPhase::WindUp);
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .stamina = 0.26;
    hold_cancel(&mut app, true);
    run_into(&mut app, g, FightPhase::Recovery);
    // Saved once Gerald has heard the clash of the broken block: a noise
    // still in flight at a save is not saved, and it moves his draws.
    run(&mut app, 2);
    let save = capture(app.world_mut());
    assert!(save.block.broken && !save.block.raised, "{:?}", save.block);
    // Held across the load, the button raises nothing until pressed again.
    let without = watch_the_block(&mut app, g);
    assert!(without.iter().all(|(.., b)| !b.raised));
    apply(app.world_mut(), &save);
    let with = watch_the_block(&mut app, g);
    same_steps(&with, &without);
    hold_cancel(&mut app, false);
    run(&mut app, 1);
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .stamina = 1.0;
    hold_cancel(&mut app, true);
    run(&mut app, 2);
    assert!(
        app.world()
            .resource::<crate::vitals::PlayerBlock>()
            .0
            .raised
    );
}
