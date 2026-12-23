// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests across the gameplay plugins in a headless app: the real
//! player controller, stealth bridge, guards, interaction, equipment, arrows,
//! map and save game work together through their public messages and
//! resources, driven by the same input-action layer as the keyboard.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::AwarenessState;
use rr_core::inventory::ArrowKind;
use rr_game::bridge::{v3, vec3};
use rr_game::guards::{GuardBrain, GuardInfo};
use rr_game::input::{Action, VirtualInput};
use rr_game::interact::{Door, PlayerInventory, YardState};
use rr_game::level::GameLight;
use rr_game::level::blueprint::LevelLayout;
use rr_game::map::{ExploredMap, MapShown};
use rr_game::player::motor::Body;
use rr_game::player::{GameCommand, Overlay, PlayerCamera, PlayerState};
use rr_game::savegame::SaveDir;
use rr_game::stealth::{Noise, PlayerExposure};
use rr_game::vitals::{IdleRecovery, PlayerHealth};
use std::path::PathBuf;
use std::time::Duration;

/// Gerald's patrol start, from the level layout.
const GERALD_START: Vec3 = Vec3::new(13.0, 0.0, -9.0);

/// A headless game with every gameplay plugin and one fixed tick per
/// update; saves go to a fresh folder named after the test.
fn game_app(name: &str) -> (App, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rr_it_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .add_plugins(rr_game::GamePlugin);
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    app.update();
    (app, dir)
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Puts the player at `feet`, looking at `target`.
fn place(app: &mut App, feet: Vec3, target: Vec3) {
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body = Body::at(feet);
    s.previous = feet;
    let d = target - (feet + Vec3::Y * s.eye_height);
    s.yaw = (-d.x).atan2(-d.z);
    s.pitch = (d.y / d.xz().length()).atan();
}

fn hold(app: &mut App, action: Action, down: bool) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, down);
}

fn command(app: &mut App, c: GameCommand) {
    app.world_mut().write_message(c);
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query::<(Entity, &GuardInfo)>()
        .iter(app.world())
        .find(|(_, i)| i.name == "Gerald")
        .map(|(e, _)| e)
        .expect("Gerald is in the yard")
}

fn brain(app: &App, e: Entity) -> rr_core::ai::Guard {
    app.world().get::<GuardBrain>(e).unwrap().0.clone()
}

fn feet_of(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Transform>(e).unwrap().translation
}

/// Collects every noise message written during one update.
#[derive(Resource, Default)]
struct Heard(Vec<Vec3>);

fn listen(mut noises: MessageReader<Noise>, mut heard: ResMut<Heard>) {
    heard.0.extend(noises.read().map(|n| vec3(n.0.pos)));
}

/// Gerald stands still at his start, facing west, so only what the player
/// does behind his back can reach him.
fn freeze_gerald(app: &mut App) -> (Entity, Vec3) {
    let g = gerald(app);
    let start = feet_of(app, g);
    assert!(start.distance(GERALD_START) < 0.05, "{start}");
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(start)];
    (g, start)
}

/// The player sprints a few metres north behind Gerald's back.
fn sprint_behind(app: &mut App) {
    place(app, Vec3::new(16.4, 0.0, -7.0), Vec3::new(16.4, 1.6, -20.0));
    run(app, 2);
    hold(app, Action::Forward, true);
    hold(app, Action::Sprint, true);
    run(app, 60);
    hold(app, Action::Forward, false);
    hold(app, Action::Sprint, false);
}

#[test]
fn footstep_noise_reaches_the_guard() {
    let (mut app, dir) = game_app("footsteps");
    app.init_resource::<Heard>().add_systems(Update, listen);
    let (g, _) = freeze_gerald(&mut app);
    assert_eq!(brain(&app, g).state, AwarenessState::Routine);
    assert_eq!(brain(&app, g).last_known, None);
    sprint_behind(&mut app);
    let heard = app.world().resource::<Heard>().0.clone();
    // Two running steps in this second; being put there makes no noise.
    assert_eq!(heard.len(), 2, "footsteps: {heard:?}");
    let player = app.world().resource::<PlayerState>().position();
    assert!(heard.iter().all(|p| p.x > 16.0 && p.x < 16.8), "{heard:?}");
    let b = brain(&app, g);
    assert_ne!(b.state, AwarenessState::Routine, "{b:?}");
    let lk = vec3(b.last_known.expect("Gerald heard where"));
    assert!(lk.xz().distance(player.xz()) < 3.0, "{lk} vs {player}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn guard_investigates_a_noise_and_returns_to_routine() {
    let (mut app, dir) = game_app("investigate");
    let (g, start) = freeze_gerald(&mut app);
    sprint_behind(&mut app);
    // The thief slips away into the dark shed, far out of sight.
    let layout = app.world().resource::<LevelLayout>().clone();
    place(
        &mut app,
        layout.spawn,
        layout.spawn + Vec3::new(0.0, 1.6, -5.0),
    );
    // After a short reaction delay he goes to have a look.
    let mut waited = 0;
    while brain(&app, g).state != AwarenessState::Investigating && waited < 120 {
        app.update();
        waited += 1;
    }
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Investigating, "{b:?}");
    let lk = vec3(b.last_known.unwrap());
    let mut closest = f32::MAX;
    let mut back_at = None;
    for frame in 0..60 * 40 {
        app.update();
        closest = closest.min(feet_of(&app, g).xz().distance(lk.xz()));
        if brain(&app, g).state == AwarenessState::Routine && feet_of(&app, g).distance(start) < 0.6
        {
            back_at = Some(frame);
            break;
        }
    }
    assert!(closest < 1.0, "went to look: closest {closest} to {lk}");
    assert!(back_at.is_some(), "{:?}", brain(&app, g));
    let b = brain(&app, g);
    assert!(b.suspicion < 0.5, "{b:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn dousing_a_light_lowers_player_visibility() {
    let (mut app, dir) = game_app("douse");
    let candle = Vec3::new(19.2, 4.5, -6.0);
    place(&mut app, Vec3::new(18.4, 4.0, -5.6), candle);
    run(&mut app, 3);
    let before = *app.world().resource::<PlayerExposure>();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    let after = *app.world().resource::<PlayerExposure>();
    assert!(
        after.illumination < before.illumination - 0.1,
        "{before:?} -> {after:?}"
    );
    assert!(
        after.visibility < before.visibility,
        "{before:?} -> {after:?}"
    );
    assert!(after.level <= before.level);
    let lit: Vec<bool> = app
        .world_mut()
        .query::<(&Transform, &GameLight)>()
        .iter(app.world())
        .filter(|(t, _)| t.translation.distance(candle) < 0.3)
        .map(|(_, l)| l.lit)
        .collect();
    assert_eq!(lit, vec![false]);
    assert!(app.world().resource::<YardState>().doused_by_player);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_loosed_arrow_hits_the_straw_target() {
    let (mut app, dir) = game_app("arrow");
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    {
        let mut inv = app.world_mut().resource_mut::<PlayerInventory>();
        inv.0.bow = true;
        inv.0.arrows[ArrowKind::Broadhead.index()] = 2;
        inv.0.arrow_kind = ArrowKind::Broadhead;
    }
    hold(&mut app, Action::Slot3, true);
    run(&mut app, 1);
    hold(&mut app, Action::Slot3, false);
    hold(&mut app, Action::Primary, true);
    run(&mut app, 50);
    hold(&mut app, Action::Primary, false);
    run(&mut app, 90);
    assert_eq!(
        app.world().resource::<YardState>().targets_hit,
        [0].into_iter().collect()
    );
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()],
        1
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn set_door(app: &mut App, open: bool) {
    app.world_mut()
        .query::<&mut Door>()
        .single_mut(app.world_mut())
        .unwrap()
        .open = open;
}

fn door_open(app: &mut App) -> bool {
    app.world_mut()
        .query::<&Door>()
        .single(app.world())
        .unwrap()
        .open
}

#[test]
fn quicksave_and_quickload_round_trip_the_world() {
    let (mut app, dir) = game_app("save");
    // Pocket the purse, pinch the candle on the rampart, open the shed door
    // and plant a memory in Gerald's head.
    let layout = app.world().resource::<LevelLayout>().clone();
    let purse = layout.spot("coin_purse").unwrap();
    place(&mut app, Vec3::new(18.3, 4.0, -6.2), purse);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    let candle = Vec3::new(19.2, 4.5, -6.0);
    place(&mut app, Vec3::new(18.4, 4.0, -5.6), candle);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    set_door(&mut app, true);
    let g = gerald(&mut app);
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .last_known = Some(v3(Vec3::new(1.0, 1.6, 2.0)));
    run(&mut app, 60);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let text =
        std::fs::read_to_string(dir.join("quicksave-tutorial.json")).expect("quicksave written");
    let file = rr_core::save::SaveGame::from_json(&text).expect("valid save");
    let saved_yard = app.world().resource::<YardState>().clone();
    let saved_feet = app.world().resource::<PlayerState>().position();
    let saved_map = app.world().resource::<ExploredMap>().encode();
    assert!(
        saved_yard.collected.contains("coin_purse"),
        "{saved_yard:?}"
    );
    assert!(saved_yard.doused_by_player);
    assert_eq!(file.guards, vec![brain(&app, g)]);
    assert_eq!(
        file.guards[0].last_known,
        Some(v3(Vec3::new(1.0, 1.6, 2.0)))
    );
    assert!(file.collected.contains(&"coin_purse".to_string()));

    // Wander off, shut the door, and let Gerald forget everything.
    place(
        &mut app,
        layout.spawn,
        layout.spawn + Vec3::new(0.0, 1.6, -5.0),
    );
    set_door(&mut app, false);
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .last_known = None;
    run(&mut app, 30);
    assert!(!door_open(&mut app));
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);

    let feet = app.world().resource::<PlayerState>().position();
    assert!(feet.distance(saved_feet) < 0.05, "{feet} vs {saved_feet}");
    assert_eq!(*app.world().resource::<YardState>(), saved_yard);
    assert!(door_open(&mut app));
    assert_eq!(vec![brain(&app, g)], file.guards);
    let lit: Vec<bool> = app
        .world_mut()
        .query::<(&Transform, &GameLight)>()
        .iter(app.world())
        .filter(|(t, _)| t.translation.distance(candle) < 0.3)
        .map(|(_, l)| l.lit)
        .collect();
    assert_eq!(lit, vec![false]);
    assert_eq!(app.world().resource::<ExploredMap>().encode(), saved_map);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn walking_reveals_the_map() {
    let (mut app, dir) = game_app("map");
    place(
        &mut app,
        Vec3::new(-8.0, 0.0, -7.5),
        Vec3::new(10.0, 1.6, -7.5),
    );
    run(&mut app, 2);
    let at_start = app.world().resource::<ExploredMap>().clone();
    let ahead = Vec3::new(-2.0, 0.0, -7.5);
    let ahead_cell = at_start.fraction_of(ahead);
    hold(&mut app, Action::Forward, true);
    run(&mut app, 150);
    hold(&mut app, Action::Forward, false);
    let walked = app.world().resource::<PlayerState>().position();
    assert!(walked.x > -2.0, "{walked}");
    let explored = app.world().resource::<ExploredMap>().clone();
    assert!(
        explored.count() > at_start.count() + 10,
        "{} -> {}",
        at_start.count(),
        explored.count()
    );
    let col = (ahead_cell.x * explored.width() as f32) as usize;
    let row = (ahead_cell.y * explored.height() as f32) as usize;
    assert!(!at_start.is_seen(col, row));
    assert!(explored.is_seen(col, row));
    assert!(!app.world().resource::<MapShown>().0);
    hold(&mut app, Action::Map, true);
    run(&mut app, 1);
    hold(&mut app, Action::Map, false);
    run(&mut app, 1);
    assert!(app.world().resource::<MapShown>().0);
    let _ = std::fs::remove_dir_all(dir);
}

fn hp(app: &App) -> f32 {
    app.world().resource::<PlayerHealth>().0.hp
}

/// Sets the hit points and restarts the idle count.
fn hurt_to(app: &mut App, hp: f32) {
    app.world_mut().resource_mut::<PlayerHealth>().0.hp = hp;
    app.world_mut().insert_resource(IdleRecovery::default());
}

#[test]
fn standing_still_heals_but_walking_and_pausing_do_not() {
    // WISH-023: 1 health every 2 seconds of standing still.
    let (mut app, dir) = game_app("regen");
    place(
        &mut app,
        Vec3::new(-8.0, 0.0, -7.5),
        Vec3::new(10.0, 1.6, -7.5),
    );
    run(&mut app, 30);
    hurt_to(&mut app, 50.0);
    run(&mut app, 600);
    assert!((hp(&app) - 55.0).abs() < 1e-3, "idle: {}", hp(&app));

    hurt_to(&mut app, 50.0);
    *app.world_mut().resource_mut::<Overlay>() = Overlay::Pause;
    run(&mut app, 600);
    assert!((hp(&app) - 50.0).abs() < 1e-3, "paused: {}", hp(&app));
    *app.world_mut().resource_mut::<Overlay>() = Overlay::None;
    run(&mut app, 130);
    assert!((hp(&app) - 51.0).abs() < 1e-3, "resumed: {}", hp(&app));
    hurt_to(&mut app, 50.0);
    hold(&mut app, Action::Forward, true);
    run(&mut app, 150);
    hold(&mut app, Action::Forward, false);
    assert!((hp(&app) - 50.0).abs() < 1e-3, "walking: {}", hp(&app));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_quickload_restarts_the_idle_count() {
    let (mut app, dir) = game_app("regen_load");
    run(&mut app, 30);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    run(&mut app, 60);
    assert!(app.world().resource::<IdleRecovery>().0.idle_secs > 0.5);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    let left = app.world().resource::<IdleRecovery>().0.idle_secs;
    assert!(left < 0.05, "{left}");
    let _ = std::fs::remove_dir_all(dir);
}
