// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::graphics::GraphicsQuality;
use crate::guards::GuardInfo;
use crate::input::{Action, VirtualInput};
use crate::level::GameLight;
use crate::level::blueprint::LevelLayout;
use crate::savegame::SaveDir;
use crate::sfx::Sfx;
use crate::testing::{game_app, key, run, temp_save_dir};
use bevy::ecs::system::RunSystemOnce;
use rr_core::campaign::layout::DoorAccess;
use rr_core::inventory::{ItemKind, KeyId};
use rr_core::menu::{MenuEntry, MenuPage};
use rr_core::settings::GraphicsPreset;

#[test]
fn a_run_starts_with_its_mission_and_lessons() {
    assert_eq!(mission_state_for(MissionId::Tutorial), tutorial_mission());
    let mansion = mission_state_for(MissionId::Mansion);
    assert_eq!(mansion, new_mission_state(MissionId::Mansion));
    assert!(mansion.objective("escape").is_some());
    assert_eq!(tutorial_for(MissionId::Tutorial), TutorialProgress::new());
    let job = tutorial_for(MissionId::Warehouse);
    assert!(job.is_complete());
    assert_eq!(job.current(), None);
    assert!(Screen::Game.is_game());
    assert!(!Screen::MainMenu.is_game());
    assert!(!Screen::Briefing(MissionId::Mansion).is_game());
}

#[test]
fn an_unreadable_profile_is_kept_as_a_backup_before_it_is_replaced() {
    // MENU-A9: the next save overwrites the profile, so a damaged or too
    // new file is copied to profile.json.bad first, byte for byte.
    let dir = temp_save_dir();
    let bad = dir.join(BAD_PROFILE_FILE);
    assert_eq!(BAD_PROFILE_FILE, "profile.json.bad");
    // No profile yet: nothing to keep.
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    assert!(!bad.exists());
    // A good profile is not copied.
    save_profile(&dir, &Profile::new()).unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    assert!(!bad.exists());
    // A profile this version refuses (a newer format) is kept.
    let newer = "{\"version\": 99, \"completed\": [], \"money\": 4500}";
    std::fs::write(dir.join(PROFILE_FILE), newer).unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), newer);
    // So is one with a best run for a job never done.
    let stray = r#"{"version": 1, "completed": [], "money": 7,
        "best": [{"mission": "mansion", "loot": 9, "seconds": 60}]}"#;
    std::fs::write(dir.join(PROFILE_FILE), stray).unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), stray);
    // Text that is not UTF-8 is kept as it is.
    let bytes = [b'{', 0xFF, 0xFE, b'}'];
    std::fs::write(dir.join(PROFILE_FILE), bytes).unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    assert_eq!(std::fs::read(&bad).unwrap(), bytes);
}

#[test]
fn the_profile_is_saved_and_loaded() {
    let dir = temp_save_dir();
    assert_eq!(load_profile(&dir), Profile::new());
    assert!(!has_quicksave(&dir));
    let mut p = Profile::new();
    p.completed.push(MissionId::Tutorial);
    p.money = 315;
    save_profile(&dir, &p).unwrap();
    assert_eq!(load_profile(&dir), p);
    std::fs::write(dir.join(PROFILE_FILE), "{ not json").unwrap();
    assert_eq!(load_profile(&dir), Profile::new());
    std::fs::write(dir.join(quicksave_name(MissionId::Mansion)), "x").unwrap();
    assert!(has_quicksave(&dir));
    // A file where the folder should be: saving fails, nothing panics.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    assert!(save_profile(&blocked, &p).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_menu_can_open_on_the_job_board() {
    let main = menu_for(&Profile::new(), false, None);
    assert_eq!(main.page(), MenuPage::Main);
    assert_eq!(main.selected_entry(), MenuEntry::NewGame);
    let jobs = menu_for(&Profile::new(), true, Some(MenuEntry::Missions));
    assert_eq!(jobs.page(), MenuPage::Missions);
    assert_eq!(jobs.selected_mission(), Some(MissionId::Tutorial));
    assert_eq!(
        MenuState::default().0,
        MainMenu::new(&Profile::new(), false)
    );
}

#[test]
fn continue_picks_the_newest_quicksave_of_any_mission() {
    let dir = temp_save_dir();
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(quicksave_files(&dir), Vec::<String>::new());
    assert_eq!(newest_quicksave(&dir), None);
    let age = |name: &str, secs: u64| {
        let f = std::fs::File::options()
            .write(true)
            .open(dir.join(name))
            .unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
            .unwrap();
    };
    let warehouse = quicksave_name(MissionId::Warehouse);
    let tutorial = quicksave_name(MissionId::Tutorial);
    for name in [LEGACY_QUICKSAVE, warehouse.as_str(), tutorial.as_str()] {
        std::fs::write(dir.join(name), "save").unwrap();
    }
    age(LEGACY_QUICKSAVE, 1_000);
    age(&tutorial, 2_000);
    age(&warehouse, 3_000);
    assert_eq!(
        quicksave_files(&dir),
        vec![
            tutorial.clone(),
            warehouse.clone(),
            LEGACY_QUICKSAVE.to_string()
        ]
    );
    assert_eq!(newest_quicksave(&dir), Some(warehouse));
    age(&tutorial, 4_000);
    assert_eq!(newest_quicksave(&dir), Some(tutorial));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_needs_the_zone_and_the_required_objectives() {
    let zone = Aabb {
        min: Vec3::new(0.0, 0.0, 0.0),
        max: Vec3::new(2.0, 2.0, 2.0),
    };
    let mut m = new_mission_state(MissionId::Mansion);
    let inside = Vec3::new(1.0, 0.0, 1.0);
    assert!(!may_leave(&m, &zone, inside), "the box is still upstairs");
    m.complete("silver_reliquary");
    assert!(may_leave(&m, &zone, inside));
    assert!(!may_leave(&m, &zone, Vec3::new(5.0, 0.0, 1.0)));
}

#[test]
fn the_debrief_quotes_the_contact() {
    let info = DebriefInfo {
        mission: MissionId::Mansion,
        outcome: Outcome::Partial,
        paid: 10,
    };
    let line = debrief_line(&info);
    assert!(line.starts_with("The Merchant's Mansion\nMother Wrenna: \"You brought the box"));
    let none = DebriefInfo {
        outcome: Outcome::Incomplete,
        ..info
    };
    assert!(debrief_line(&none).ends_with("\"You are back, which is something.\""));
}

fn menu_app() -> App {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ))
        .insert_resource(SaveDir(temp_save_dir()))
        .insert_resource(StartInMenu(Some(MenuStart::Main)))
        .add_plugins(crate::GamePlugin);
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    app.update();
    app
}

fn screen(app: &App) -> Screen {
    *app.world().resource::<Screen>()
}

fn dir(app: &App) -> std::path::PathBuf {
    app.world().resource::<SaveDir>().0.clone()
}

#[test]
fn the_game_opens_at_the_menu_with_time_stopped() {
    let mut app = menu_app();
    run(&mut app, 1);
    assert_eq!(screen(&app), Screen::MainMenu);
    assert!(app.world().resource::<Overlay>().is_paused());
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    // Esc belongs to the menu: it does not unpause the level behind it.
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Pause, true);
    run(&mut app, 1);
    assert!(app.world().resource::<Overlay>().is_paused());
    // Fresh profile: New game is preselected; one key starts the tutorial
    // briefing, a second one the tutorial.
    assert_eq!(
        app.world().resource::<MenuState>().0.selected_entry(),
        MenuEntry::NewGame
    );
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert_eq!(screen(&app), Screen::Briefing(MissionId::Tutorial));
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert_eq!(screen(&app), Screen::Game);
    assert!(!app.world().resource::<Overlay>().is_paused());
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    assert!(
        dir(&app).join(PROFILE_FILE).is_file(),
        "new game saved the profile"
    );
    assert!(app.world().resource::<Tutorial>().0.current().is_some());
}

fn request(app: &mut App, r: FlowRequest) {
    app.world_mut().write_message(r);
    run(app, 2);
}

fn count<C: Component>(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query::<&C>().iter(world).count()
}

#[test]
fn a_new_mission_leaves_the_old_map_notice_and_smoke_behind() {
    use crate::models::flame::{Smoke, SmokePuff};
    let mut app = game_app();
    app.world_mut().resource_mut::<crate::map::MapShown>().0 = true;
    *app.world_mut().resource_mut::<crate::hud::Notice>() = crate::hud::Notice {
        text: "Quicksaved.".to_string(),
        left: 2.0,
    };
    let wisp = app
        .world_mut()
        .spawn((
            Smoke {
                age: 0.0,
                material: Handle::default(),
            },
            Transform::default(),
        ))
        .id();
    app.world_mut()
        .spawn((SmokePuff { index: 0 }, ChildOf(wisp)));
    let stepped = crate::viewmodel::step::ViewStep {
        offset: Vec3::NEG_Z * 0.4,
        seen: None,
    };
    app.insert_resource(stepped);
    start_mission(app.world_mut(), MissionId::Mansion);
    assert_eq!(
        *app.world().resource::<crate::viewmodel::step::ViewStep>(),
        crate::viewmodel::step::ViewStep::default(),
        "the view starts unstepped"
    );
    assert!(!app.world().resource::<crate::map::MapShown>().0);
    assert_eq!(
        *app.world().resource::<crate::hud::Notice>(),
        crate::hud::Notice::default()
    );
    assert_eq!(
        (count::<Smoke>(&mut app), count::<SmokePuff>(&mut app)),
        (0, 0)
    );
}

#[test]
fn starting_a_mission_swaps_the_level_and_its_rules() {
    let mut app = game_app();
    let yard_lights = count::<GameLight>(&mut app);
    // A loose arrow (not part of any level build) is swept away too.
    let arrow = app
        .world_mut()
        .spawn(crate::arrows::Arrow {
            vel: Vec3::ZERO,
            kind: rr_core::inventory::ArrowKind::Broadhead,
            stuck: true,
            age: 0.0,
            power: crate::arrows::FULL_DRAW,
        })
        .id();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    assert!(app.world().get_entity(arrow).is_err());
    let layout = rr_core::campaign::layout(MissionId::Mansion).unwrap();
    assert_eq!(
        app.world().resource::<LevelLayout>().name,
        layout.name.to_string()
    );
    assert_eq!(count::<GuardInfo>(&mut app), layout.guards.len());
    assert_eq!(count::<GameLight>(&mut app), layout.lights.len());
    // The rendered lights of the yard went with their lamps.
    assert_eq!(
        count::<crate::level::Flicker>(&mut app),
        layout.lights.len()
    );
    assert_eq!(count::<crate::interact::Dummy>(&mut app), 0);
    let mission = app.world().resource::<Mission>().0.clone();
    assert_eq!(
        mission.objectives,
        new_mission_state(MissionId::Mansion).objectives
    );
    assert_eq!(mission.loot_target, 300);
    assert!(
        app.world().resource::<Tutorial>().0.is_complete(),
        "no lessons on a job"
    );
    let pickups: Vec<String> = app
        .world_mut()
        .query::<&Pickup>()
        .iter(app.world())
        .map(|p| p.id.clone())
        .collect();
    assert!(
        pickups.contains(&"silver_reliquary".to_string()),
        "{pickups:?}"
    );
    let feet = app.world().resource::<PlayerState>().position();
    assert!(feet.distance(crate::bridge::vec3(layout.spawn)) < 0.05);
    // Back to the yard: Gerald and the lessons return.
    request(&mut app, FlowRequest::Start(MissionId::Tutorial));
    assert_eq!(count::<GameLight>(&mut app), yard_lights);
    assert_eq!(count::<crate::level::Flicker>(&mut app), yard_lights);
    assert_eq!(count::<GuardInfo>(&mut app), 1);
    assert!(app.world().get_resource::<MissionLevel>().is_none());
    assert_eq!(
        app.world().resource::<Mission>().0.objectives,
        tutorial_mission().objectives
    );
    assert_eq!(count::<crate::interact::Dummy>(&mut app), 1);
}

#[test]
fn leaving_a_mission_records_it_in_the_profile() {
    let mut app = game_app();
    let mut profile = Profile::new();
    profile.completed.push(MissionId::Tutorial);
    app.insert_resource(CurrentProfile(profile));
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    let zone = app.world().resource::<MissionLevel>().scene.extraction;
    let place = |app: &mut App, feet: Vec3| {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        s.body = crate::player::motor::Body::at(feet);
        s.previous = feet;
    };
    let exit = Vec3::new(zone.center().x, zone.min.y, zone.center().z);
    place(&mut app, exit);
    run(&mut app, 3);
    assert_eq!(
        *app.world().resource::<Phase>(),
        Phase::Playing,
        "no box yet"
    );
    app.world_mut()
        .resource_mut::<Mission>()
        .0
        .complete("silver_reliquary");
    app.world_mut().resource_mut::<Mission>().0.add_loot(300);
    place(&mut app, exit);
    run(&mut app, 3);
    assert_eq!(*app.world().resource::<Phase>(), Phase::Complete);
    let m = app.world().resource::<Mission>().0.clone();
    assert!(m.objective("escape").unwrap().done);
    assert!(m.objective("no_alarm").unwrap().done);
    let debrief = app.world().resource::<Debrief>().0.unwrap();
    assert_eq!(debrief.mission, MissionId::Mansion);
    assert_eq!(debrief.outcome, Outcome::Success);
    assert!(debrief.paid > 0);
    let saved = load_profile(&dir(&app));
    assert!(saved.is_completed(MissionId::Mansion));
    assert_eq!(saved.money, debrief.paid);
    // Replaying clears the debrief.
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Debrief>().0, None);
}

#[test]
fn an_alarm_spoils_the_quiet_exit() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Warehouse));
    let zone = app.world().resource::<MissionLevel>().scene.extraction;
    {
        let mut m = app.world_mut().resource_mut::<Mission>();
        m.0.complete("toll_seal");
        m.0.record_alarm();
    }
    let feet = Vec3::new(zone.center().x, zone.min.y, zone.center().z);
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body = crate::player::motor::Body::at(feet);
    s.previous = feet;
    run(&mut app, 3);
    let m = app.world().resource::<Mission>().0.clone();
    assert!(m.objective("escape").unwrap().done);
    assert!(!m.objective("no_alarm").unwrap().done);
    // Free choice (the default): the job counts. No loot, so only the
    // success bonus is paid.
    assert_eq!(app.world().resource::<Debrief>().0.unwrap().paid, 100);
    assert!(
        app.world()
            .resource::<CurrentProfile>()
            .0
            .is_completed(MissionId::Warehouse)
    );
}

#[test]
fn with_free_choice_off_a_finished_job_still_counts() {
    // A job started from a free choice quicksave counts even after the
    // player switches free choice off: the setting only decides which jobs
    // the job board lets you start (WISH-036).
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Warehouse));
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    assert!(has_quicksave(&dir(&app)));
    request(&mut app, FlowRequest::OpenMenu { jobs: true });
    request(&mut app, FlowRequest::SetFreeChoice(false));
    assert!(!load_profile(&dir(&app)).free_choice);
    request(&mut app, FlowRequest::Continue);
    assert_eq!(screen(&app), Screen::Game);
    {
        let mut m = app.world_mut().resource_mut::<Mission>();
        m.0.complete("toll_seal");
        m.0.add_loot(40);
        m.0.elapsed = 99.6;
    }
    let zone = app.world().resource::<MissionLevel>().scene.extraction;
    let feet = Vec3::new(zone.center().x, zone.min.y, zone.center().z);
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body = crate::player::motor::Body::at(feet);
    s.previous = feet;
    run(&mut app, 3);
    // 40 crowns of loot, the success bonus and 50 for the quiet exit.
    assert!(
        app.world()
            .resource::<Mission>()
            .0
            .objective("no_alarm")
            .unwrap()
            .done
    );
    assert_eq!(app.world().resource::<Debrief>().0.unwrap().paid, 190);
    let p = app.world().resource::<CurrentProfile>().0.clone();
    assert!(!p.free_choice);
    assert_eq!(p.completed, vec![MissionId::Warehouse]);
    assert_eq!(p.money, 190);
    let best = p.best(MissionId::Warehouse).unwrap();
    assert_eq!(best.loot, 40);
    assert!((100..=101).contains(&best.seconds), "{best:?}");
    // The profile on disk says the same, so the next start keeps it.
    assert_eq!(load_profile(&dir(&app)), p);
}

/// A locked door of the mansion with a visible leaf (archways have
/// none): its entity, id and key.
fn locked_door(app: &mut App) -> (Entity, &'static str, &'static str) {
    let locked: Vec<(Entity, &'static str, &'static str)> = app
        .world_mut()
        .query_filtered::<(Entity, &MissionDoor), With<Collider>>()
        .iter(app.world())
        .filter_map(|(e, d)| match d.access {
            DoorAccess::Key(k) => Some((e, d.id, k)),
            _ => None,
        })
        .collect();
    let leaves: Vec<&'static str> = app
        .world_mut()
        .query::<&DoorLeaf>()
        .iter(app.world())
        .map(|l| l.door)
        .collect();
    *locked
        .iter()
        .find(|(_, id, _)| leaves.contains(id))
        .expect("a locked door with a leaf")
}

/// The visibility of every leaf of door `id`.
fn leaf_looks(app: &mut App, id: &str) -> Vec<Option<Visibility>> {
    app.world_mut()
        .query::<(&DoorLeaf, Option<&Visibility>)>()
        .iter(app.world())
        .filter(|(l, _)| l.door == id)
        .map(|(_, v)| v.copied())
        .collect()
}

fn take_key(app: &mut App, key: &str) {
    app.world_mut()
        .resource_mut::<YardState>()
        .collected
        .insert(key.to_string());
    let _ = app
        .world_mut()
        .resource_mut::<PlayerInventory>()
        .0
        .add(ItemKind::Key(KeyId(key.to_string())));
    run(app, 1);
}

#[test]
fn a_key_opens_its_doors() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    let (door, id, key_id) = locked_door(&mut app);
    run(&mut app, 1);
    assert!(app.world().get::<Collider>(door).is_some());
    take_key(&mut app, key_id);
    assert!(app.world().get::<Collider>(door).is_none());
    let hidden = leaf_looks(&mut app, id);
    assert_ne!(hidden.len(), 0);
    assert!(
        hidden.iter().all(|v| *v == Some(Visibility::Hidden)),
        "{hidden:?}"
    );
}

/// True when the door blocks with its first collider and every leaf
/// shows; false when it is open and every leaf is hidden.
fn door_locked(app: &mut App, door: Entity, id: &str, first: Collider) -> bool {
    let collider = app.world().get::<Collider>(door).copied();
    let looks = leaf_looks(app, id);
    if collider.is_some() {
        assert_eq!(collider, Some(first));
        assert!(
            looks.iter().all(|v| *v != Some(Visibility::Hidden)),
            "{looks:?}"
        );
        true
    } else {
        assert!(
            looks.iter().all(|v| *v == Some(Visibility::Hidden)),
            "{looks:?}"
        );
        false
    }
}

#[test]
fn restart_and_quickload_lock_a_door_again_until_its_key_is_taken() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    let (door, id, key_id) = locked_door(&mut app);
    let first = *app.world().get::<Collider>(door).unwrap();
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    take_key(&mut app, key_id);
    assert!(!door_locked(&mut app, door, id, first));
    // Restart: the key lies there again, so the door is locked again.
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert!(door_locked(&mut app, door, id, first));
    // Quickload to before the key was taken: locked as well.
    take_key(&mut app, key_id);
    assert!(!door_locked(&mut app, door, id, first));
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(door_locked(&mut app, door, id, first));
    // A save with the key taken keeps the door open.
    take_key(&mut app, key_id);
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert!(door_locked(&mut app, door, id, first));
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(!door_locked(&mut app, door, id, first));
}

#[test]
fn a_key_picked_up_in_the_level_opens_its_doors() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    run(&mut app, 2);
    let study: Vec<Entity> = app
        .world_mut()
        .query_filtered::<(Entity, &MissionDoor), With<Collider>>()
        .iter(app.world())
        .filter(|(_, d)| d.access == DoorAccess::Key("study_key"))
        .map(|(e, _)| e)
        .collect();
    assert_eq!(study.len(), 2, "the study and the linen door");
    let key = app
        .world()
        .resource::<LevelLayout>()
        .spot("study_key")
        .unwrap();
    crate::testing::place(&mut app, Vec3::new(key.x, 0.0, key.z + 1.2), key);
    run(&mut app, 2);
    crate::testing::command(&mut app, crate::player::GameCommand::Interact);
    run(&mut app, 2);
    let inventory = app.world().resource::<PlayerInventory>().0.clone();
    assert_eq!(inventory.keys, vec![KeyId("study_key".to_string())]);
    for door in study {
        assert!(app.world().get::<Collider>(door).is_none());
    }
}

#[test]
fn an_old_save_with_a_taken_key_keeps_its_door_open() {
    // Up to 0.5.2 only the collected list knew of a taken key.
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    let (door, id, key_id) = locked_door(&mut app);
    let first = *app.world().get::<Collider>(door).unwrap();
    let mut save = crate::savegame::capture(app.world_mut());
    apply(app.world_mut(), &save);
    run(&mut app, 1);
    assert!(door_locked(&mut app, door, id, first));
    save.collected.push(key_id.to_string());
    assert_eq!(save.player.inventory.keys, Vec::new());
    apply(app.world_mut(), &save);
    run(&mut app, 1);
    assert!(!door_locked(&mut app, door, id, first));
}

#[test]
fn continue_loads_the_quicksave_into_its_mission() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Warehouse));
    let feet = app.world().resource::<PlayerState>().position() + Vec3::new(0.5, 0.0, 0.0);
    app.world_mut().resource_mut::<PlayerState>().body.position = feet;
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    assert!(has_quicksave(&dir(&app)));
    request(&mut app, FlowRequest::OpenMenu { jobs: false });
    assert_eq!(
        app.world().resource::<MenuState>().0.selected_entry(),
        MenuEntry::Continue
    );
    request(&mut app, FlowRequest::Start(MissionId::Tutorial));
    request(&mut app, FlowRequest::Continue);
    assert_eq!(screen(&app), Screen::Game);
    assert_eq!(
        app.world().resource::<SelectedMission>().0,
        MissionId::Warehouse
    );
    let at = app.world().resource::<PlayerState>().position();
    assert!(at.distance(feet) < 0.05, "{at} vs {feet}");
}

fn mist_patches(app: &mut App) -> Vec<crate::mist::MistPatch> {
    let world = app.world_mut();
    let mut patches: Vec<_> = world
        .query::<&crate::mist::MistVolume>()
        .iter(world)
        .map(|m| m.patch)
        .collect();
    patches.sort_by(|a, b| {
        a.center
            .x
            .total_cmp(&b.center.x)
            .then(a.center.z.total_cmp(&b.center.z))
    });
    patches
}

fn layout_mist(app: &App) -> Vec<crate::mist::MistPatch> {
    let mut patches = app.world().resource::<LevelLayout>().mist.clone();
    patches.sort_by(|a, b| {
        a.center
            .x
            .total_cmp(&b.center.x)
            .then(a.center.z.total_cmp(&b.center.z))
    });
    patches
}

#[test]
fn the_sky_and_the_mist_follow_a_level_swap() {
    let mut app = game_app();
    let yard = layout_mist(&app);
    assert_ne!(yard.len(), 0);
    assert_eq!(mist_patches(&mut app), yard);
    for mission in [
        MissionId::Mansion,
        MissionId::Warehouse,
        MissionId::Tutorial,
    ] {
        request(&mut app, FlowRequest::Start(mission));
        let wanted = layout_mist(&app);
        assert_eq!(mist_patches(&mut app), wanted, "{mission}");
        // One sky, one moonlight, and the moon hangs where the new
        // level's moonlight comes from.
        assert_eq!(count::<crate::sky::SkyAnchor>(&mut app), 1, "{mission}");
        assert_eq!(count::<crate::sky::SkyDome>(&mut app), 1, "{mission}");
        assert_eq!(count::<crate::sky::Moon>(&mut app), 1, "{mission}");
        assert_eq!(count::<DirectionalLight>(&mut app), 1, "{mission}");
        assert_eq!(count::<crate::level::Moonlight>(&mut app), 1, "{mission}");
        let world = app.world_mut();
        let light = world
            .query_filtered::<&Transform, With<DirectionalLight>>()
            .single(world)
            .unwrap()
            .forward()
            .as_vec3();
        let moon = *world
            .query_filtered::<&Transform, With<crate::sky::Moon>>()
            .single(world)
            .unwrap();
        let placed = crate::sky::moon_transform(light);
        assert!(
            moon.translation.distance(placed.translation) < 1e-3,
            "{mission}: {moon:?} vs {placed:?}"
        );
    }
    let mansion = {
        request(&mut app, FlowRequest::Start(MissionId::Mansion));
        layout_mist(&app)
    };
    assert_ne!(mansion, yard, "the mansion has mist of its own");
}

#[test]
fn continue_without_a_good_save_stays_in_the_menu() {
    let mut app = game_app();
    request(&mut app, FlowRequest::OpenMenu { jobs: false });
    request(&mut app, FlowRequest::Continue);
    assert_eq!(screen(&app), Screen::MainMenu);
    assert_eq!(
        app.world().resource::<MenuNotice>().0.as_deref(),
        Some("No quicksave yet.")
    );
    let d = dir(&app);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(LEGACY_QUICKSAVE), "fish").unwrap();
    request(&mut app, FlowRequest::Continue);
    assert_eq!(
        app.world().resource::<MenuNotice>().0.as_deref(),
        Some(
            "That save file smells of fish. (save file is damaged: expected ident at line 1 column 2)"
        )
    );
    // A save that cannot be read at all (here: a folder) is fishy too.
    app.insert_resource(MenuNotice::default());
    std::fs::remove_file(d.join(LEGACY_QUICKSAVE)).unwrap();
    std::fs::create_dir_all(d.join(LEGACY_QUICKSAVE)).unwrap();
    request(&mut app, FlowRequest::Continue);
    let notice = app.world().resource::<MenuNotice>().0.clone().unwrap();
    assert!(
        notice.starts_with("That save file smells of fish. (save file could not be read: "),
        "{notice}"
    );
}

#[test]
fn a_new_game_forgets_the_career() {
    let mut app = game_app();
    let d = dir(&app);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(LEGACY_QUICKSAVE), "old").unwrap();
    std::fs::write(d.join(quicksave_name(MissionId::Mansion)), "old").unwrap();
    let mut p = Profile::new();
    p.completed.push(MissionId::Tutorial);
    app.insert_resource(CurrentProfile(p));
    request(&mut app, FlowRequest::NewGame);
    assert_eq!(screen(&app), Screen::Briefing(MissionId::Tutorial));
    assert!(app.world().resource::<Overlay>().is_paused());
    assert_eq!(app.world().resource::<CurrentProfile>().0, Profile::new());
    assert!(!has_quicksave(&d));
    assert_eq!(load_profile(&d), Profile::new());
}

#[test]
fn a_new_game_keeps_the_free_choice_setting() {
    let mut app = game_app();
    let d = dir(&app);
    let p = Profile {
        free_choice: false,
        completed: vec![MissionId::Tutorial],
        graphics: GraphicsPreset::Medium,
        ..Profile::new()
    };
    app.insert_resource(CurrentProfile(p));
    request(&mut app, FlowRequest::NewGame);
    let kept = Profile {
        free_choice: false,
        graphics: GraphicsPreset::Medium,
        ..Profile::new()
    };
    assert_eq!(app.world().resource::<CurrentProfile>().0, kept);
    assert_eq!(load_profile(&d), kept);
}

#[test]
fn switching_free_choice_saves_the_profile_and_keeps_the_board() {
    let mut app = menu_app();
    let d = dir(&app);
    request(&mut app, FlowRequest::OpenMenu { jobs: true });
    // The board: three jobs, then the free choice row.
    for _ in 0..3 {
        key(&mut app, KeyCode::ArrowDown);
        run(&mut app, 1);
    }
    let menu = app.world().resource::<MenuState>().0.clone();
    assert!(menu.free_choice_selected());
    key(&mut app, KeyCode::Enter);
    run(&mut app, 2);
    assert_eq!(screen(&app), Screen::MainMenu);
    let menu = app.world().resource::<MenuState>().0.clone();
    assert_eq!(menu.page(), MenuPage::Missions);
    assert!(menu.free_choice_selected());
    assert!(!menu.free_choice());
    assert!(!app.world().resource::<CurrentProfile>().0.free_choice);
    assert!(!load_profile(&d).free_choice);
    assert_eq!(app.world().resource::<MenuNotice>().0, None);
    // And back on.
    request(&mut app, FlowRequest::SetFreeChoice(true));
    assert!(load_profile(&d).free_choice);
    assert!(app.world().resource::<CurrentProfile>().0.free_choice);
}

#[test]
fn a_free_choice_that_cannot_be_saved_is_reported() {
    let mut app = game_app();
    blocked_dir(&mut app);
    request(&mut app, FlowRequest::SetFreeChoice(false));
    assert!(!app.world().resource::<CurrentProfile>().0.free_choice);
    let notice = app.world().resource::<MenuNotice>().0.clone();
    assert!(
        notice
            .as_deref()
            .is_some_and(|n| n.starts_with("Could not save: ")),
        "{notice:?}"
    );
}

fn quality(app: &App) -> GraphicsQuality {
    *app.world().resource::<GraphicsQuality>()
}

#[test]
fn the_saved_preset_is_used_at_start_unless_the_command_line_names_one() {
    // WISH-084: the profile's preset counts for the run; `--quality` wins
    // for that run and leaves the saved choice alone.
    let saved = Profile {
        graphics: GraphicsPreset::Low,
        ..Profile::new()
    };
    let mut app = game_app();
    save_profile(&dir(&app), &saved).unwrap();
    assert_eq!(quality(&app), GraphicsQuality::High);
    app.world_mut().run_system_once(open_start_screen).unwrap();
    assert_eq!(quality(&app), GraphicsQuality::Low);
    let mut app = game_app();
    save_profile(&dir(&app), &saved).unwrap();
    app.insert_resource(GraphicsQuality::Ultra)
        .insert_resource(QualityFromCommandLine(Some(GraphicsQuality::Ultra)));
    app.world_mut().run_system_once(open_start_screen).unwrap();
    assert_eq!(quality(&app), GraphicsQuality::Ultra);
    assert_eq!(
        app.world().resource::<CurrentProfile>().0.graphics,
        GraphicsPreset::Low
    );
    assert_eq!(load_profile(&dir(&app)), saved);
}

#[test]
fn choosing_a_preset_in_the_menu_uses_it_at_once_and_saves_it() {
    let mut app = menu_app();
    let d = dir(&app);
    // New game is selected: Down three times to Graphics, open it; the
    // page starts on high, Down to ultra, take it.
    for code in [
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
        KeyCode::Enter,
        KeyCode::ArrowDown,
    ] {
        key(&mut app, code);
        run(&mut app, 1);
    }
    let menu = app.world().resource::<MenuState>().0.clone();
    assert_eq!(menu.page(), MenuPage::Graphics);
    assert_eq!(menu.selected_preset(), GraphicsPreset::Ultra);
    assert_eq!(quality(&app), GraphicsQuality::High);
    key(&mut app, KeyCode::Enter);
    run(&mut app, 2);
    assert_eq!(quality(&app), GraphicsQuality::Ultra);
    assert_eq!(screen(&app), Screen::MainMenu);
    let menu = app.world().resource::<MenuState>().0.clone();
    assert_eq!(menu.page(), MenuPage::Graphics);
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Ultra);
    assert_eq!(load_profile(&d).graphics, GraphicsPreset::Ultra);
    assert_eq!(
        app.world().resource::<CurrentProfile>().0.graphics,
        GraphicsPreset::Ultra
    );
    assert_eq!(app.world().resource::<MenuNotice>().0, None);
}

#[test]
fn a_preset_from_the_command_line_is_shown_in_use_and_never_saved() {
    let mut app = game_app();
    let d = dir(&app);
    app.insert_resource(GraphicsQuality::Low)
        .insert_resource(QualityFromCommandLine(Some(GraphicsQuality::Low)));
    request(&mut app, FlowRequest::OpenMenu { jobs: false });
    let menu = app.world().resource::<MenuState>().0.clone();
    assert_eq!(menu.graphics_in_use(), GraphicsPreset::Low);
    assert_eq!(menu.graphics_saved(), GraphicsPreset::High);
    // Another save of the profile keeps the saved preset.
    request(&mut app, FlowRequest::SetFreeChoice(false));
    assert_eq!(load_profile(&d).graphics, GraphicsPreset::High);
    assert_eq!(quality(&app), GraphicsQuality::Low);
    // A choice in the menu counts for the run and is saved.
    request(&mut app, FlowRequest::SetGraphics(GraphicsPreset::Medium));
    assert_eq!(quality(&app), GraphicsQuality::Medium);
    assert_eq!(load_profile(&d).graphics, GraphicsPreset::Medium);
}

#[test]
fn a_preset_that_cannot_be_saved_is_used_and_reported() {
    let mut app = game_app();
    blocked_dir(&mut app);
    request(&mut app, FlowRequest::SetGraphics(GraphicsPreset::Low));
    assert_eq!(quality(&app), GraphicsQuality::Low);
    assert_eq!(
        app.world().resource::<CurrentProfile>().0.graphics,
        GraphicsPreset::Low
    );
    let notice = app.world().resource::<MenuNotice>().0.clone();
    assert!(
        notice
            .as_deref()
            .is_some_and(|n| n.starts_with("Could not save: ")),
        "{notice:?}"
    );
}

#[test]
fn each_start_screen_has_its_request() {
    let mut p = Profile::new();
    assert_eq!(
        start_request(MenuStart::Main, &p),
        Some(FlowRequest::OpenMenu { jobs: false })
    );
    assert_eq!(
        start_request(MenuStart::Jobs, &p),
        Some(FlowRequest::OpenMenu { jobs: true })
    );
    assert_eq!(
        start_request(MenuStart::Controls, &p),
        Some(FlowRequest::OpenPage(MenuEntry::Controls))
    );
    assert_eq!(
        start_request(MenuStart::Credits, &p),
        Some(FlowRequest::OpenPage(MenuEntry::Credits))
    );
    assert_eq!(
        start_request(MenuStart::About, &p),
        Some(FlowRequest::OpenPage(MenuEntry::About))
    );
    assert_eq!(
        start_request(MenuStart::Graphics, &p),
        Some(FlowRequest::OpenPage(MenuEntry::Graphics))
    );
    assert_eq!(
        start_request(MenuStart::Briefing, &p),
        Some(FlowRequest::Brief(MissionId::Tutorial))
    );
    p.completed = MissionId::ALL.to_vec();
    assert_eq!(
        start_request(MenuStart::Briefing, &p),
        Some(FlowRequest::Brief(MissionId::Tutorial))
    );
    p.completed = vec![MissionId::Tutorial];
    assert_eq!(
        start_request(MenuStart::Briefing, &p),
        Some(FlowRequest::Brief(MissionId::Mansion))
    );
    assert_eq!(start_request(MenuStart::Pause, &p), None);
    assert_eq!(start_request(MenuStart::Journal, &p), None);
}

#[test]
fn a_launch_can_open_a_page_or_the_pause_menu() {
    for (start, page) in [
        (MenuStart::Controls, MenuPage::Controls),
        (MenuStart::Credits, MenuPage::Credits),
        (MenuStart::About, MenuPage::About),
        (MenuStart::Graphics, MenuPage::Graphics),
        (MenuStart::Jobs, MenuPage::Missions),
    ] {
        let mut app = game_app();
        app.insert_resource(StartInMenu(Some(start)));
        app.world_mut().run_system_once(open_start_screen).unwrap();
        run(&mut app, 1);
        assert_eq!(screen(&app), Screen::MainMenu);
        assert_eq!(app.world().resource::<MenuState>().0.page(), page);
    }
    let mut app = game_app();
    app.insert_resource(StartInMenu(Some(MenuStart::Pause)));
    app.world_mut().run_system_once(open_start_screen).unwrap();
    run(&mut app, 1);
    assert_eq!(screen(&app), Screen::Game);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Pause);
    // The journal opens over the paused level instead of the pause card.
    let mut app = game_app();
    app.insert_resource(StartInMenu(Some(MenuStart::Journal)));
    app.world_mut().run_system_once(open_start_screen).unwrap();
    run(&mut app, 1);
    assert_eq!(screen(&app), Screen::Game);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Journal);
}

/// A save folder that cannot be created: a file stands in its way.
fn blocked_dir(app: &mut App) -> std::path::PathBuf {
    let d = dir(app);
    std::fs::create_dir_all(&d).unwrap();
    let blocked = d.join("blocked");
    std::fs::write(&blocked, "in the way").unwrap();
    app.insert_resource(SaveDir(blocked.clone()));
    blocked
}

#[test]
fn a_profile_that_cannot_be_saved_after_a_job_is_reported() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Tutorial));
    let blocked = blocked_dir(&mut app);
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    run(&mut app, 2);
    assert!(app.world().resource::<Debrief>().0.is_some());
    let notice = app.world().resource::<crate::hud::Notice>().text.clone();
    assert!(notice.starts_with("Could not save: "), "{notice}");
    assert!(!blocked.join(PROFILE_FILE).exists());
}

#[test]
fn a_new_game_that_cannot_be_saved_is_reported() {
    let mut app = game_app();
    blocked_dir(&mut app);
    request(&mut app, FlowRequest::NewGame);
    assert_eq!(screen(&app), Screen::Briefing(MissionId::Tutorial));
    let notice = app.world().resource::<MenuNotice>().0.clone();
    assert!(
        notice
            .as_deref()
            .is_some_and(|n| n.starts_with("Could not save: ")),
        "{notice:?}"
    );
}

fn broadheads(app: &App) -> u32 {
    app.world().resource::<PlayerInventory>().0.arrows
        [rr_core::inventory::ArrowKind::Broadhead.index()]
}

#[test]
fn a_job_starts_with_its_gear_and_the_yard_without_it() {
    // WISH-056: the jobs start with the bow and a full quiver; nothing a
    // run picked up carries over into the next one.
    assert_eq!(
        PlayerInventory::default().0,
        starting_inventory(MissionId::Tutorial)
    );
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Warehouse));
    let kit = app.world().resource::<PlayerInventory>().0.clone();
    assert!(kit.bow, "the Warehouse starts with the bow");
    assert_eq!(kit, starting_inventory(MissionId::Warehouse));
    app.world_mut()
        .resource_mut::<PlayerInventory>()
        .0
        .loot
        .push(rr_core::inventory::LootItem {
            name: "Pewter jug".to_string(),
            value: 7,
        });
    request(&mut app, FlowRequest::Start(MissionId::Tutorial));
    let yard = app.world().resource::<PlayerInventory>().0.clone();
    assert!(!yard.bow, "the yard keeps its bow lesson");
    assert_eq!(yard.arrows, [0; 5]);
    assert_eq!(yard.loot, Vec::<rr_core::inventory::LootItem>::new());
    assert_eq!(yard, starting_inventory(MissionId::Tutorial));
}

#[test]
fn a_restart_gives_the_starting_gear_back() {
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    assert_eq!(broadheads(&app), 20);
    for _ in 0..3 {
        let shot = app
            .world_mut()
            .resource_mut::<PlayerInventory>()
            .0
            .take_arrow();
        assert_eq!(shot, Some(rr_core::inventory::ArrowKind::Broadhead));
    }
    assert_eq!(broadheads(&app), 17);
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert_eq!(broadheads(&app), 20);
    assert!(app.world().resource::<PlayerInventory>().0.bow);
}

#[test]
fn a_continued_save_keeps_its_own_arrows() {
    // The saved inventory wins over the starting gear: Continue builds the
    // job (gear set) and then applies the save.
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Warehouse));
    assert_eq!(broadheads(&app), 20);
    app.world_mut().resource_mut::<PlayerInventory>().0.arrows
        [rr_core::inventory::ArrowKind::Broadhead.index()] = 5;
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    request(&mut app, FlowRequest::Start(MissionId::Tutorial));
    assert_eq!(broadheads(&app), 0);
    request(&mut app, FlowRequest::Continue);
    assert_eq!(
        app.world().resource::<SelectedMission>().0,
        MissionId::Warehouse
    );
    assert_eq!(broadheads(&app), 5);
    assert!(app.world().resource::<PlayerInventory>().0.bow);
}

/// The box of a door's leaf as the world sees it.
fn door_box(app: &App, door: Entity) -> crate::collision::Aabb {
    let t = app.world().get::<Transform>(door).unwrap();
    let c = app.world().get::<Collider>(door).unwrap();
    crate::collision::Aabb::from_center(t.translation, c.half_extents)
}

#[test]
fn an_arrow_in_a_key_door_drops_when_it_opens() {
    // D10 of plan v0.10.0: the key hides the leaf, and an arrow stuck in it
    // lies on the floor in front of it, on the side it came from.
    let mut app = game_app();
    request(&mut app, FlowRequest::Start(MissionId::Mansion));
    let (door, _, key_id) = locked_door(&mut app);
    run(&mut app, 1);
    let leaf = door_box(&app, door);
    let size = leaf.max - leaf.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let half = thin.dot(size) * 0.5;
    let face = leaf.center() + thin * half;
    let arrow = app
        .world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: -thin,
                kind: rr_core::inventory::ArrowKind::Broadhead,
                stuck: true,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(face).with_rotation(crate::arrows::arrow_rotation(-thin)),
        ))
        .id();
    run(&mut app, 1);
    take_key(&mut app, key_id);
    run(&mut app, 1);
    let t = *app.world().get::<Transform>(arrow).expect("it lies there");
    let out = (t.translation - leaf.center()).dot(thin);
    assert!(
        (out - (half + 0.1)).abs() < 1e-4,
        "on its side, 0.1 m out: {out}"
    );
    assert!(t.translation.y < leaf.min.y + 0.3, "on the floor: {t:?}");
    let world = app.world().resource::<crate::level::StaticWorld>().clone();
    let floor = crate::level::stuff::rest_below(
        &world.collision.boxes,
        &world.stuff,
        t.translation + Vec3::Y * 0.01,
    );
    assert_eq!(floor, Some(t.translation));
}

/// Breaks an arrow in front of the player and stops time, as the pause menu
/// does while the splinters are still in the air.
fn break_an_arrow_and_pause(app: &mut App) {
    use crate::arrows::splinters::{self, Splinter, Splinters};
    let at = app.world().resource::<PlayerState>().position() + Vec3::X;
    app.world_mut()
        .run_system_once(move |mut commands: Commands, mut sfx: MessageWriter<Sfx>| {
            splinters::snap(&mut commands, &mut sfx, at, Vec3::NEG_X, 0.0, 7);
        })
        .unwrap();
    run(app, 1);
    *app.world_mut().resource_mut::<Overlay>() = Overlay::Pause;
    run(app, 2);
    assert_eq!(count::<Splinters>(app), 1);
    assert!(count::<Splinter>(app) >= 4);
}

#[test]
fn a_load_or_a_mission_start_takes_the_splinters_away() {
    use crate::arrows::splinters::{Splinter, Splinters};
    let mut app = game_app();
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 1);
    break_an_arrow_and_pause(&mut app);
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickLoad);
    run(&mut app, 2);
    assert_eq!(
        (count::<Splinters>(&mut app), count::<Splinter>(&mut app)),
        (0, 0),
        "after a load"
    );
    break_an_arrow_and_pause(&mut app);
    start_mission(app.world_mut(), MissionId::Mansion);
    assert_eq!(
        (count::<Splinters>(&mut app), count::<Splinter>(&mut app)),
        (0, 0),
        "after a mission start"
    );
}
