// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::interact::Mission;
use crate::player::GameCommand;
use crate::testing::{command, game_app, run};

#[test]
fn the_flinch_jolts_out_fast_and_eases_back_by_a_quarter_second() {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
    assert!(near(FLINCH_TIME, 0.25));
    // Out to the full jolt in its first fifth, 0.05 s.
    assert!(near(flinch_weight(0.0), 0.0));
    assert!(near(flinch_weight(0.025), 0.5));
    assert!(near(flinch_weight(0.05), 1.0));
    // Half way back at 0.15 s, at rest at 0.25 s and after.
    assert!(near(flinch_weight(0.15), 0.5));
    assert!(near(flinch_weight(0.25), 0.0));
    assert!(near(flinch_weight(0.4), 0.0));
    assert!(near(flinch_weight(-0.1), 0.0));
    assert!(near(Flinch { age: 0.05 }.weight(), 1.0));
    // Up, then down, without a jump.
    let steps: Vec<f32> = (0..=250)
        .map(|ms| flinch_weight(ms as f32 / 1000.0))
        .collect();
    assert!(steps.windows(2).all(|w| (w[1] - w[0]).abs() < 0.05));
    assert!(steps[..50].windows(2).all(|w| w[1] >= w[0]));
    assert!(steps[50..].windows(2).all(|w| w[1] <= w[0]));
}

#[test]
fn a_flinch_ends_after_its_time_and_a_second_wound_starts_it_again() {
    let mut app = game_app();
    let guard = app.world_mut().spawn(Transform::default()).id();
    app.world_mut().write_message(Wounded(guard));
    run(&mut app, 1);
    assert_eq!(app.world().get::<Flinch>(guard), Some(&Flinch { age: 0.0 }));
    run(&mut app, 6);
    app.world_mut().write_message(Wounded(guard));
    run(&mut app, 1);
    assert_eq!(app.world().get::<Flinch>(guard), Some(&Flinch { age: 0.0 }));
    let mut frames = 0;
    while app.world().get::<Flinch>(guard).is_some() {
        run(&mut app, 1);
        frames += 1;
        assert!(frames < 30, "the flinch never ends");
    }
    // The fifteenth step of 1/60 s reaches 0.25 s and ends it.
    assert_eq!(frames, 15);
    // A wound for a body that is gone starts nothing.
    app.world_mut().despawn(guard);
    app.world_mut().write_message(Wounded(guard));
    run(&mut app, 1);
}

#[test]
fn a_load_drops_a_flinch_under_way() {
    let mut app = game_app();
    let guard = app
        .world_mut()
        .query_filtered::<Entity, With<crate::guards::GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap();
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 3);
    app.world_mut().write_message(Wounded(guard));
    run(&mut app, 1);
    assert!(app.world().get::<Flinch>(guard).is_some());
    app.world_mut().resource_mut::<Mission>().0.kills = 5;
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Mission>().0.kills, 0, "the load ran");
    assert!(app.world().get::<Flinch>(guard).is_none());
}

#[test]
fn a_wound_and_a_load_in_the_same_frame_leave_no_flinch() {
    // An arrow's wound in a fixed step and a quickload later in the same
    // frame: the flinch starts before the load, which drops it, so the
    // loaded guard does not jolt.
    let mut app = game_app();
    let guard = app
        .world_mut()
        .query_filtered::<Entity, With<crate::guards::GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap();
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 3);
    app.world_mut().resource_mut::<Mission>().0.kills = 5;
    app.world_mut().write_message(Wounded(guard));
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Mission>().0.kills, 0, "the load ran");
    assert_eq!(app.world().get::<Flinch>(guard), None);
}

#[test]
fn a_paused_game_holds_a_flinch() {
    let mut app = game_app();
    let guard = app.world_mut().spawn(Transform::default()).id();
    app.world_mut().write_message(Wounded(guard));
    run(&mut app, 4);
    let held = *app.world().get::<Flinch>(guard).unwrap();
    assert!(held.age > 0.0);
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    run(&mut app, 30);
    assert_eq!(
        app.world().get::<Flinch>(guard),
        Some(&held),
        "the flinch waits"
    );
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::None;
    run(&mut app, 30);
    assert_eq!(app.world().get::<Flinch>(guard), None, "and then ends");
}
