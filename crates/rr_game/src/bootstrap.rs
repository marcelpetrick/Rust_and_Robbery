// SPDX-License-Identifier: GPL-3.0-or-later
//! Window and render bootstrap.
//!
//! This module is the thin layer that needs a real GPU: it adds Bevy's
//! default plugins, the camera with its post-processing, and the
//! screenshot/frame-limit driver for automated runs, which also saves the
//! frames of a recorded run (`--record`). Everything it decides is
//! computed by tested functions in [`crate::cli`]; the code here only wires
//! them to the engine. Coverage exclusion: this file needs a GPU adapter (and
//! a display unless `--offscreen`), which headless test runs do not have; it
//! holds no game rules, only plugin, camera and screenshot wiring.
//!
//! With `--offscreen` no window is opened: the camera renders into an image
//! of the same size and the screenshot is read from that image. This lets
//! machines without a display (CI, sandboxes) produce review screenshots.
//!
//! Two cameras draw each frame. The world camera (order 0) draws the level
//! with bloom and fog but leaves the picture in linear HDR
//! (`Tonemapping::None`). The viewmodel camera (order 1, a child of the
//! world camera, see [`crate::viewmodel::camera`]) shares its target and
//! main texture, draws the weapon in hand on top with depth cleared,
//! tonemaps the whole frame once, and, as the default UI camera, draws the
//! HUD over everything. Both cameras get the offscreen image as target.

use crate::GamePlugin;
use crate::audio::music::MusicSwitch;
use crate::autoplay::{Autoplay, AutoplayPlugin};
use crate::chests::ChestStart;
use crate::cli::{CaptureAction, CaptureProgress, LaunchOptions, capture_action, cut_short_line};
use crate::debug_overlay::{DebugOverlay, debug_shapes};
use crate::flow::StartInMenu;
use crate::guards::GuardBrain;
use crate::level::NIGHT_SKY;
use crate::mission_level::SelectedMission;
use crate::player::{CursorPolicy, PlayerCamera, SpawnOverride};
use crate::savegame::SaveDir;
use crate::script::ScriptPlugin;
use crate::viewmodel::{EXPOSURE_EV100, ViewModelPin, viewmodel_camera};
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{FrameCount, FrameTimeDiagnosticsPlugin};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::DebandDither;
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
    if options.headless {
        crate::add_headless_engine(&mut app);
    } else if options.offscreen {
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
        .insert_resource(SaveDir(options.save_dir()))
        .insert_resource(SelectedMission(options.selected_mission()))
        .insert_resource(ViewModelPin::from_options(&options))
        .insert_resource(StartInMenu(options.start_menu()))
        .insert_resource(ChestStart {
            open: options.open_chests,
        })
        .insert_resource(MusicSwitch(!options.no_music))
        .add_systems(Startup, crate::version::log_version)
        // WISH-028: only a normal windowed run starts the browser.
        .insert_resource(if options.opens_links() {
            crate::about::LinkOpener::system()
        } else {
            crate::about::LinkOpener::Log
        })
        .add_systems(Last, drive_capture);
    if options.headless {
        app.world_mut().spawn((PlayerCamera, Transform::default()));
    } else {
        app.add_systems(Startup, spawn_camera)
            .add_systems(Update, draw_guard_gizmos);
    }
    if options.autoplay {
        app.add_plugins(AutoplayPlugin)
            .add_systems(Last, follow_autoplay.before(drive_capture));
    }
    if let Some(script) = options.script.clone() {
        app.add_plugins(ScriptPlugin(script));
    }
    if let Some((position, yaw, pitch)) = options.spawn {
        app.insert_resource(SpawnOverride(position, yaw, pitch));
    }
    app.insert_resource(CaptureRun {
        options,
        progress: CaptureProgress::default(),
        target: None,
    });
    app
}

/// Spawns the first-person camera with night-time exposure and fog, and
/// the viewmodel camera that draws the weapon in hand, tonemaps the frame
/// and draws the HUD.
fn spawn_camera(
    mut commands: Commands,
    mut run: ResMut<CaptureRun>,
    mut images: ResMut<Assets<Image>>,
) {
    let target = run.options.offscreen.then(|| {
        let mut image = Image::new_target_texture(
            RESOLUTION.0,
            RESOLUTION.1,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let handle = images.add(image);
        run.target = Some(handle.clone());
        RenderTarget::from(handle)
    });
    let mut camera = commands.spawn((
        Camera3d::default(),
        PlayerCamera,
        Projection::from(PerspectiveProjection {
            fov: 72.0_f32.to_radians(),
            near: 0.05,
            ..default()
        }),
        Hdr,
        // The viewmodel camera tonemaps the shared picture once, after the
        // weapon is drawn; tonemapping here as well would apply it twice.
        Tonemapping::None,
        // Dithering belongs to the tonemapping pass, which runs on the
        // viewmodel camera.
        DebandDither::Disabled,
        Bloom {
            intensity: 0.12,
            ..Bloom::NATURAL
        },
        Exposure {
            ev100: EXPOSURE_EV100,
        },
        DistanceFog {
            color: NIGHT_SKY.mix(&Color::srgb(0.07, 0.08, 0.11), 0.7),
            directional_light_color: Color::srgba(0.35, 0.4, 0.55, 0.25),
            directional_light_exponent: 24.0,
            falloff: FogFalloff::Exponential { density: 0.028 },
        },
        Transform::from_xyz(0.0, 1.6, 0.0),
        // The ears for positional sound ride on the head. Bevy's default ear
        // gap (4 units) is far too wide for metres; half a metre gives a
        // clear left/right without hard panning.
        SpatialListener::new(0.5),
    ));
    if let Some(target) = &target {
        camera.insert(target.clone());
    }
    let world = camera.id();
    let mut viewmodel = commands.spawn((viewmodel_camera(), IsDefaultUiCamera, ChildOf(world)));
    if let Some(target) = target {
        viewmodel.insert(target);
    }
}

/// Draws the F3 overlay shapes: each guard's view cone, a marker and a
/// line to where it last noticed something, coloured by its state.
fn draw_guard_gizmos(overlay: Res<DebugOverlay>, guards: Query<&GuardBrain>, mut gizmos: Gizmos) {
    if !overlay.0 {
        return;
    }
    for brain in &guards {
        let (cone, last_known, colour) = debug_shapes(&brain.0);
        let eye = cone[0];
        gizmos.linestrip(cone, colour);
        if let Some(p) = last_known {
            gizmos.sphere(Isometry3d::from_translation(p), 0.25, colour);
            gizmos.line(eye, p, colour.with_alpha(0.5));
        }
    }
}

/// Hands the bot's verdict to the capture plan.
fn follow_autoplay(bot: Res<Autoplay>, mut run: ResMut<CaptureRun>) {
    run.progress.finished = bot.verdict();
}

/// Takes the screenshot or stops the app when the plan says so.
fn drive_capture(
    mut commands: Commands,
    frames: Res<FrameCount>,
    mut run: ResMut<CaptureRun>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(path) = run.options.record_path(frames.0) {
        let shot = run
            .target
            .clone()
            .map_or_else(Screenshot::primary_window, Screenshot::image);
        commands.spawn(shot).observe(save_to_disk(path));
    }
    match capture_action(&run.options, run.progress, frames.0) {
        CaptureAction::Continue => {}
        CaptureAction::RequestScreenshot => {
            run.progress.requested_at = Some(frames.0);
            let path = run.options.screenshot.clone().unwrap_or_default();
            // A stale picture from an earlier run must not pass for this one.
            let _ = std::fs::remove_file(&path);
            let shot = run
                .target
                .clone()
                .map_or_else(Screenshot::primary_window, Screenshot::image);
            commands.spawn(shot).observe(
                move |captured: On<ScreenshotCaptured>, mut run: ResMut<CaptureRun>| {
                    // Saving is synchronous on native targets; it only logs
                    // errors, so check the file. If it is missing the run
                    // times out and fails.
                    let mut save = save_to_disk(path.clone());
                    save(captured);
                    run.progress.saved = path.is_file();
                },
            );
        }
        CaptureAction::Exit => {
            exit.write(AppExit::Success);
        }
        CaptureAction::Fail => {
            if run.options.autoplay && run.progress.finished.is_none() {
                println!("{}", cut_short_line(frames.0));
            } else if run.options.autoplay && run.progress.finished != Some(true) {
                error!("the automated run failed");
            } else {
                error!("the screenshot was not captured in time");
            }
            exit.write(AppExit::error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::parse;
    use std::ffi::OsString;

    /// The switch the built headless app starts with for `args`.
    fn switch_for(args: &[&str]) -> MusicSwitch {
        let options = parse(args.iter().map(OsString::from)).expect("valid options");
        *build_app(options).world().resource::<MusicSwitch>()
    }

    #[test]
    fn the_harp_plays_unless_the_command_line_says_no_music() {
        assert_eq!(switch_for(&["--headless"]), MusicSwitch(true));
        assert_eq!(
            switch_for(&["--headless", "--no-music"]),
            MusicSwitch(false)
        );
    }
}
