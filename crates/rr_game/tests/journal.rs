// SPDX-License-Identifier: GPL-3.0-or-later
//! WISH-015 in a headless app with every gameplay plugin: the journal text
//! follows the mission. Tutorial lessons tick off one by one as the
//! scripted player learns them; in the mansion, taking the Silver
//! Reliquary Box ticks the target and moves the task on to the cart.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_core::journal::Mark;
use rr_core::mission::TutorialStep;
use rr_game::autoplay::AutoplayPlugin;
use rr_game::hud::Notice;
use rr_game::input::{Action, VirtualInput};
use rr_game::interact::Pickup;
use rr_game::journal::{JournalNote, journal_of};
use rr_game::mission_level::SelectedMission;
use rr_game::player::PlayerCamera;
use rr_game::savegame::SaveDir;
use rr_game::tutorial::Tutorial;
use std::time::Duration;

fn app_for(id: MissionId, name: &str) -> (App, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("rr_journal_{name}_{}", std::process::id()));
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

fn ticked_lessons(app: &App) -> usize {
    journal_of(app.world())
        .lessons
        .iter()
        .filter(|e| e.mark == Mark::Done)
        .count()
}

#[test]
fn tutorial_lessons_tick_off_in_the_journal() {
    let (mut app, dir) = app_for(MissionId::Tutorial, "tutorial");
    app.add_plugins(AutoplayPlugin);
    app.update();
    let first = journal_of(app.world());
    assert_eq!(first.task, "Lesson 1 of 11: Look around and walk");
    assert_eq!(
        first.hint,
        "Walk with W A S D and look around with the mouse. A few steps will do."
    );
    let mut notes = 0;
    let mut news = 0;
    let mut last_done = 0;
    for _ in 0..6000 {
        app.update();
        let tutorial = app.world().resource::<Tutorial>().0;
        let done = tutorial.done_count();
        // The journal ticks exactly the lessons the tutorial counts done,
        // early ones included.
        assert_eq!(ticked_lessons(&app), done);
        if done > last_done {
            last_done = done;
            news += 1;
            let step = tutorial.step_index;
            let j = journal_of(app.world());
            assert_eq!(j.lessons[step].mark, Mark::Active, "{:?}", j.lessons);
            // The task is the first open lesson, with its number.
            assert_eq!(j.task, TutorialStep::ALL[step].label());
            if app.world().resource::<JournalNote>().text == "Journal updated (J)" {
                notes += 1;
            }
        }
        if tutorial.step_index >= 4 {
            break;
        }
    }
    assert_eq!(
        app.world().resource::<Tutorial>().0.step_index,
        4,
        "the scripted player got stuck"
    );
    assert_eq!(notes, news, "one note per tick");
    let j = journal_of(app.world());
    assert_eq!(j.task, "Lesson 5 of 11: Climb the ladder to the rampart");
    assert!(
        j.lines()
            .contains(&"[x] 3. Crouch through the tunnel".to_string()),
        "{:?}",
        j.lines()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn taking_the_reliquary_ticks_the_target_in_the_mansion() {
    let (mut app, dir) = app_for(MissionId::Mansion, "mansion");
    for _ in 0..3 {
        app.update();
    }
    let before = journal_of(app.world());
    assert_eq!(before.lessons, []);
    assert_eq!(before.tasks[0].mark, Mark::Active);
    assert_eq!(
        before.task,
        "Steal the Silver Reliquary Box from the upstairs study."
    );
    // Stand in the study in front of the desk and take the box.
    let target = app
        .world_mut()
        .query::<(&Pickup, &Transform)>()
        .iter(app.world())
        .find(|(p, _)| p.id == "silver_reliquary")
        .map(|(_, t)| t.translation)
        .expect("the reliquary is in the study");
    let feet = Vec3::new(target.x, 3.5, target.z + 1.1);
    {
        let mut s = app
            .world_mut()
            .resource_mut::<rr_game::player::PlayerState>();
        s.body = rr_game::player::motor::Body::at(feet);
        s.previous = feet;
        let eye = feet + Vec3::Y * s.eye_height;
        let d = target - eye;
        s.yaw = (-d.x).atan2(-d.z);
        s.pitch = (d.y / d.xz().length()).atan();
    }
    for _ in 0..3 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, true);
    app.update();
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, false);
    for _ in 0..2 {
        app.update();
    }
    let after = journal_of(app.world());
    assert_eq!(after.tasks[0].mark, Mark::Done, "{:?}", after.lines());
    assert_eq!(after.tasks[1].mark, Mark::Active);
    assert_eq!(after.task, "Get back to Mother Wrenna's turnip cart.");
    assert!(
        after
            .lines()
            .contains(&"[x] Steal the Silver Reliquary Box from the upstairs study.".to_string())
    );
    assert_eq!(
        after.loot.as_ref().map(|l| l.text.as_str()),
        Some("Loot: 200 of 300 crowns")
    );
    // The note has its own line: the pickup notice stays readable.
    assert_eq!(
        app.world().resource::<JournalNote>().text,
        "Journal updated (J)"
    );
    let notice = app.world().resource::<Notice>().text.clone();
    assert!(notice.contains("Silver Reliquary Box"), "{notice}");
    let _ = std::fs::remove_dir_all(dir);
}
