// SPDX-License-Identifier: GPL-3.0-or-later
//! Writes the 0.7.0 quicksave fixtures of the mansion and the warehouse.
//!
//! Built and run inside an unpacked source archive of tag v0.7.0, as an
//! extra integration test of rr_game. The scripted player of 0.7.0 walks
//! its documented route; the harness adds a few real actions (in the
//! mansion the strongbox key and the study strongbox, in the warehouse the
//! toll chest, in both a blackjack blow from behind) and then quicksaves
//! through the game's own save command. The file is copied to
//! the folder named by RR_FIXTURE_OUT.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_game::autoplay::{Autoplay, AutoplayPlugin, Cond, Gait, Task};
use rr_game::guards::{GuardBrain, GuardInfo};
use rr_game::hud::Notice;
use rr_game::input::VirtualInput;
use rr_game::mission_level::SelectedMission;
use rr_game::player::{GameCommand, PlayerCamera, PlayerState};
use rr_game::savegame::{SaveDir, quicksave_name};
use std::path::PathBuf;
use std::time::Duration;

fn app_for(id: MissionId, dir: &PathBuf) -> App {
    let _ = std::fs::remove_dir_all(dir);
    let mut app = App::new();
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .insert_resource(SelectedMission(id))
        .add_plugins((rr_game::GamePlugin, AutoplayPlugin));
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    app
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn notice(app: &App) -> String {
    app.world().resource::<Notice>().text.clone()
}

/// Runs until the bot has finished the task that waits for `item`.
fn play_past(app: &mut App, item: &str, extra: &[Task]) {
    run(app, 3);
    let index = {
        let bot = app.world().resource::<Autoplay>();
        bot.plan
            .iter()
            .position(|t| *t == Task::Until(Cond::Has(leak(item))))
            .expect("task in the plan")
    };
    if !extra.is_empty() {
        let mut bot = app.world_mut().resource_mut::<Autoplay>();
        for (n, task) in extra.iter().enumerate() {
            bot.plan.insert(index + 1 + n, *task);
        }
    }
    let goal = index + 1 + extra.len();
    let mut frames = 0;
    while app.world().resource::<Autoplay>().index < goal {
        app.update();
        frames += 1;
        assert!(frames < 60 * 60 * 10, "bot stuck at task {}", app.world().resource::<Autoplay>().index);
        assert!(app.world().resource::<Autoplay>().outcome.is_none(), "bot ended early");
    }
    eprintln!("past {item} after {frames} frames, notice {:?}", notice(app));
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

/// Stops the bot and lets go of every key.
fn stop_bot(app: &mut App) {
    app.world_mut().resource_mut::<Autoplay>().stopped = true;
    *app.world_mut().resource_mut::<VirtualInput>() = VirtualInput::default();
    run(app, 2);
}

/// Steps behind the named guard and hits him with the blackjack.
fn knock_out(app: &mut App, name: &str) {
    app.world_mut().write_message(GameCommand::SelectSlot(1));
    run(app, 2);
    for attempt in 0..20 {
        let (pos, facing) = {
            let mut q = app.world_mut().query::<(&GuardBrain, &GuardInfo, &Transform)>();
            let (brain, _, t) = q
                .iter(app.world())
                .find(|(_, info, _)| info.name == name)
                .expect("guard");
            (t.translation, rr_game::bridge::vec3(brain.0.facing))
        };
        let feet = pos - facing.with_y(0.0).normalize_or_zero() * 0.9;
        {
            let mut s = app.world_mut().resource_mut::<PlayerState>();
            s.body = rr_game::player::motor::Body::at(feet);
            s.previous = feet;
            let eye = feet + Vec3::Y * s.eye_height;
            let d = (pos + Vec3::Y * 1.2) - eye;
            s.yaw = (-d.x).atan2(-d.z);
            s.pitch = (d.y / d.xz().length()).atan();
        }
        app.world_mut().write_message(GameCommand::Primary);
        app.update();
        let text = notice(app);
        eprintln!("attempt {attempt}: {text:?}");
        if text.contains("lovely nap") {
            run(app, 120);
            return;
        }
        run(app, 40);
    }
    panic!("no knockout of {name}");
}

/// Stands at `stand`, looks at `at` and holds interact for `frames`
/// frames; returns the notice that follows.
fn use_at(app: &mut App, stand: Vec3, at: Vec3, frames: usize) -> String {
    {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        s.body = rr_game::player::motor::Body::at(stand);
        s.previous = stand;
        let eye = stand + Vec3::Y * s.eye_height;
        let d = at - eye;
        s.yaw = (-d.x).atan2(-d.z);
        s.pitch = (d.y / d.xz().length()).atan();
    }
    run(app, 5);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(rr_game::input::Action::Interact, true);
    run(app, frames);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(rr_game::input::Action::Interact, false);
    run(app, 20);
    let text = notice(app);
    eprintln!("use at {at}: {text:?}");
    text
}

fn quicksave(app: &mut App, id: MissionId, dir: &PathBuf) {
    app.world_mut().write_message(GameCommand::QuickSave);
    run(app, 2);
    assert_eq!(notice(app), "Quicksaved.");
    let out = PathBuf::from(std::env::var("RR_FIXTURE_OUT").expect("RR_FIXTURE_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let name = quicksave_name(id);
    std::fs::copy(dir.join(&name), out.join(&name)).unwrap();
    eprintln!("wrote {}", out.join(&name).display());
}

fn scratch(id: MissionId) -> PathBuf {
    PathBuf::from(std::env::var("RR_FIXTURE_OUT").expect("RR_FIXTURE_OUT")).join(format!("run-{id}"))
}

#[test]
fn mansion_fixture() {
    let id = MissionId::Mansion;
    let dir = scratch(id);
    let mut app = app_for(id, &dir);
    // The bot pinches the desk candle and takes the reliquary, the
    // inkwell and the petty cash.
    play_past(&mut app, "petty_cash", &[]);
    stop_bot(&mut app);
    // The strongbox key from the slipper in the bedroom, then the study
    // strongbox eased open and the signet ring taken; then Henrike in the
    // garden.
    use_at(
        &mut app,
        Vec3::new(-7.0, 3.5, -5.75),
        Vec3::new(-8.25, 4.1, -5.75),
        1,
    );
    use_at(
        &mut app,
        Vec3::new(10.2, 3.5, -5.6),
        Vec3::new(10.2, 3.9, -6.85),
        40,
    );
    use_at(
        &mut app,
        Vec3::new(10.2, 3.5, -5.6),
        Vec3::new(10.2, 3.8, -6.85),
        40,
    );
    use_at(
        &mut app,
        Vec3::new(10.2, 3.5, -5.6),
        Vec3::new(10.2, 3.8, -6.85),
        1,
    );
    knock_out(&mut app, "Henrike");
    quicksave(&mut app, id, &dir);
}

#[test]
fn warehouse_fixture() {
    let id = MissionId::Warehouse;
    let dir = scratch(id);
    let mut app = app_for(id, &dir);
    // After the seal and the astrolabe: ease the toll chest open and take
    // what is in it.
    let chest = Vec3::new(5.5, 4.0, -10.55);
    let extra = [
        Task::Go {
            to: Vec3::new(5.5, 4.0, -9.3),
            gait: Gait::Sneak,
        },
        Task::HoldUse {
            at: chest + Vec3::Y * 0.6,
            label: "open toll",
            frames: 40,
        },
        Task::Use {
            at: chest + Vec3::Y * 0.5,
            label: "take",
        },
        Task::Wait(10),
    ];
    play_past(&mut app, "brass_astrolabe", &extra);
    stop_bot(&mut app);
    knock_out(&mut app, "Pieter");
    quicksave(&mut app, id, &dir);
}
