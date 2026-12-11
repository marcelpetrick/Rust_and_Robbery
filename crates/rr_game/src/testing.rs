// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers for headless tests of the gameplay plugins.

use crate::player::{PlayerCamera, PlayerState};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

/// A headless app with every gameplay plugin, one fixed tick per update.
pub fn game_app() -> App {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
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

/// Sends one game command.
pub fn command(app: &mut App, c: crate::player::GameCommand) {
    app.world_mut().write_message(c);
}
