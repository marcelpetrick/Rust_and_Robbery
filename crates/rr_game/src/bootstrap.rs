// SPDX-License-Identifier: GPL-3.0-or-later
//! Window and render bootstrap.
//!
//! This module is the thin layer that needs a real GPU: it adds Bevy's
//! default plugins, the camera with its post-processing, and the
//! screenshot/frame-limit driver for automated runs. Everything it decides is
//! computed by tested functions in [`crate::cli`]; the code here only wires
//! them to the engine. Coverage exclusion: this file needs a GPU adapter (and
//! a display unless `--offscreen`), which headless test runs do not have; it
//! holds no game rules, only plugin, camera and screenshot wiring.
//!
//! With `--offscreen` no window is opened: the camera renders into an image
//! of the same size and the screenshot is read from that image. This lets
//! machines without a display (CI, sandboxes) produce review screenshots.

use crate::GamePlugin;
use crate::cli::{CaptureAction, CaptureProgress, LaunchOptions, capture_action};
use crate::level::NIGHT_SKY;
use crate::mission_level::SelectedMission;
use crate::player::{CursorPolicy, PlayerCamera, SpawnOverride};
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{FrameCount, FrameTimeDiagnosticsPlugin};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::ui::IsDefaultUiCamera;
use bevy::window::{CursorGrabMode, CursorOptions, ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use std::time::Duration;

/// Render size in pixels (window or offscreen image).
pub const RESOLUTION: (u32, u32) = (1600, 900);

/// The automated run, if any, and how far it got.
#[derive(Resource, Debug, Clone, Default)]
pub struct CaptureRun {
    /// Parsed command line.
    pub options: LaunchOptions,
    /// Screenshot progress.
    pub progress: CaptureProgress,
    /// Offscreen render target, when there is no window.
    pub target: Option<Handle<Image>>,
}

/// Builds the full game application.
pub fn build_app(options: LaunchOptions) -> App {
    let automated = options.is_automated();
    let mut app = App::new();
    if options.offscreen {
        app.add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    primary_cursor_options: None,
                    exit_condition: ExitCondition::DontExit,
                    close_when_requested: false,
                })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)),
        ));
    } else {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Rust & Robbery".to_string(),
                resolution: WindowResolution::new(RESOLUTION.0, RESOLUTION.1),
                ..default()
            }),
            primary_cursor_options: Some(CursorOptions {
                visible: automated,
                grab_mode: if automated {
                    CursorGrabMode::None
                } else {
                    CursorGrabMode::Locked
                },
                ..default()
            }),
            ..default()
        }));
    }
    app.add_plugins((FrameTimeDiagnosticsPlugin::default(), GamePlugin))
        .insert_resource(CursorPolicy { grab: !automated })
        .insert_resource(SelectedMission(options.selected_mission()))
        .add_systems(Startup, spawn_camera)
        .add_systems(Last, drive_capture);
    if let Some((position, yaw)) = options.spawn {
        app.insert_resource(SpawnOverride(position, yaw));
    }
    app.insert_resource(CaptureRun {
        options,
        progress: CaptureProgress::default(),
        target: None,
    });
    app
}

/// Spawns the first-person camera with night-time exposure and fog.
fn spawn_camera(
    mut commands: Commands,
    mut run: ResMut<CaptureRun>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        PlayerCamera,
        IsDefaultUiCamera,
        Projection::from(PerspectiveProjection {
            fov: 72.0_f32.to_radians(),
            near: 0.05,
            ..default()
        }),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        Exposure { ev100: 2.0 },
        DistanceFog {
            color: NIGHT_SKY.mix(&Color::srgb(0.07, 0.08, 0.11), 0.7),
            directional_light_color: Color::srgba(0.35, 0.4, 0.55, 0.25),
            directional_light_exponent: 24.0,
            falloff: FogFalloff::Exponential { density: 0.028 },
        },
        Transform::from_xyz(0.0, 1.6, 0.0),
    ));
    if run.options.offscreen {
        let mut image = Image::new_target_texture(
            RESOLUTION.0,
            RESOLUTION.1,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let handle = images.add(image);
        camera.insert(RenderTarget::from(handle.clone()));
        run.target = Some(handle);
    }
}

/// Takes the screenshot or stops the app when the plan says so.
fn drive_capture(
    mut commands: Commands,
    frames: Res<FrameCount>,
    mut run: ResMut<CaptureRun>,
    mut exit: MessageWriter<AppExit>,
) {
    match capture_action(&run.options, run.progress, frames.0) {
        CaptureAction::Continue => {}
        CaptureAction::RequestScreenshot => {
            run.progress.requested_at = Some(frames.0);
            let path = run.options.screenshot.clone().unwrap_or_default();
            let shot = run
                .target
                .clone()
                .map_or_else(Screenshot::primary_window, Screenshot::image);
            commands.spawn(shot).observe(
                move |captured: On<ScreenshotCaptured>, mut run: ResMut<CaptureRun>| {
                    let mut save = save_to_disk(path.clone());
                    save(captured);
                    run.progress.saved = true;
                },
            );
        }
        CaptureAction::Exit => {
            exit.write(AppExit::Success);
        }
        CaptureAction::Fail => {
            error!("the screenshot was not captured in time");
            exit.write(AppExit::error());
        }
    }
}
