// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers for headless tests of the gameplay plugins.

use crate::player::{PlayerCamera, PlayerState};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

/// A fresh, empty save folder for one test app.
pub fn temp_save_dir() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rr_game_test_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A headless app with every gameplay plugin, one fixed tick per update,
/// saving into its own temporary folder.
pub fn game_app() -> App {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(crate::savegame::SaveDir(temp_save_dir()))
        .add_plugins(crate::GamePlugin);
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    app.update();
    app
}

/// Runs `frames` updates.
pub fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Puts the player at `feet` looking at `target`.
pub fn place(app: &mut App, feet: Vec3, target: Vec3) {
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body = crate::player::motor::Body::at(feet);
    s.previous = feet;
    let eye = feet + Vec3::Y * s.eye_height;
    let d = target - eye;
    s.yaw = (-d.x).atan2(-d.z);
    s.pitch = (d.y / d.xz().length()).atan();
}

/// The player's eyes while leaning.
#[derive(Debug, Clone, Copy)]
pub struct Leaned {
    /// The camera, leaned out.
    pub eye: Vec3,
    /// Where the camera would be upright.
    pub upright: Vec3,
    /// View direction.
    pub forward: Vec3,
    /// The view's right.
    pub right: Vec3,
}

/// Holds the lean-right key until the view has leaned all the way out.
pub fn lean_right(app: &mut App) -> Leaned {
    use crate::input::{Action, VirtualInput};
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::LeanRight, true);
    run(app, 40);
    let state = *app.world().resource::<PlayerState>();
    let world = app.world().resource::<crate::level::StaticWorld>();
    let right = crate::player::motor::right_from_yaw(state.yaw);
    let leaned = Leaned {
        eye: crate::player::camera_transform(&state, &world.collision, 1.0).translation,
        upright: state.position() + Vec3::Y * state.eye_height,
        forward: crate::interact::view_forward(state.yaw, state.pitch),
        right,
    };
    assert!(
        (leaned.eye - leaned.upright).dot(right) > 0.3,
        "the view leans: {leaned:?}"
    );
    leaned
}

/// Presses a keyboard key for one update (the menus read raw keys).
pub fn key(app: &mut App, code: KeyCode) {
    let mut keys = app
        .world_mut()
        .get_resource_or_init::<bevy::input::ButtonInput<KeyCode>>();
    keys.press(code);
    app.update();
    let mut keys = app
        .world_mut()
        .resource_mut::<bevy::input::ButtonInput<KeyCode>>();
    keys.release(code);
    keys.clear();
}

/// Sends one game command.
pub fn command(app: &mut App, c: crate::player::GameCommand) {
    app.world_mut().write_message(c);
}
