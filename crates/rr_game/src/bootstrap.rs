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
//! The graphics preset (`--quality`, else the profile's) is handed to
//! [`crate::graphics::GraphicsPlugin`], which puts the post-processing on
//! both cameras.
//!
//! Offscreen runs are capped at 60 frames per second. With `--offscreen`,
//! `--uncapped` lifts the cap and makes every frame wait for the GPU
//! (`add_gpu_wait`), so a timed run measures how fast the GPU draws (see
//! [`crate::cli::LaunchOptions::frame_pacing`]). In a window it changes
//! nothing.

use crate::GamePlugin;
use crate::audio::music::MusicSwitch;
use crate::autoplay::{Autoplay, AutoplayPlugin};
use crate::chests::ChestStart;
use crate::cli::{
    CaptureAction, CaptureProgress, HeldFrameWait, LaunchOptions, PipelineReading, QUIT_WAIT_CAP,
    QuitStep, QuitWait, ShotHold, capture_action, cut_short_line, fps_clock_starts, fps_report,
    merge_exit, picture_pending, quit_wait_line, quit_wait_step, screenshot_hold_line,
    screenshot_hold_step,
};
use crate::debug_overlay::{DebugOverlay, debug_shapes};
use crate::flow::{QualityFromCommandLine, StartInMenu};
use crate::guards::GuardBrain;
use crate::hud::HudShown;
use crate::input::VirtualInput;
use crate::level::NIGHT_SKY;
use crate::mission_level::SelectedMission;
use crate::player::{CursorPolicy, PlayerCamera, SpawnOverride};
use crate::savegame::{OldSaves, SaveRootState};
use crate::script::{ScriptPlugin, ScriptRun};
use crate::textures::TextureSource;
use crate::viewmodel::{EXPOSURE_EV100, ViewModelPin, viewmodel_camera};
use bevy::app::{OnAppExitSystems, RunMode, ScheduleRunnerPlugin};
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{FrameCount, FrameTimeDiagnosticsPlugin, update_frame_count};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, TextureFormat, TextureUsages};
use bevy::render::view::DebandDither;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::ui::IsDefaultUiCamera;
use bevy::window::{CursorGrabMode, CursorOptions, ExitCondition, ExitSystems, WindowResolution};
use bevy::winit::{EventLoopProxyWrapper, WinitPlugin, WinitUserEvent};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Render size in pixels (window or offscreen image).
pub const RESOLUTION: (u32, u32) = (1600, 900);
/// Vertical field of view of the player's camera on the world, in degrees.
pub const WORLD_FOV_DEGREES: f32 = 72.0;

/// The automated run, if any, and how far it got.
#[derive(Resource, Debug, Clone, Default)]
pub struct CaptureRun {
    /// Parsed command line.
    pub options: LaunchOptions,
    /// Screenshot progress.
    pub progress: CaptureProgress,
    /// Offscreen render target, when there is no window.
    pub target: Option<Handle<Image>>,
    /// The run was told to quit: no more pictures, no second verdict.
    pub ended: bool,
    /// The hold of a due screenshot while the renderer still builds
    /// pipelines (WISH-083), once the screenshot came due.
    pub shot_hold: Option<QuitWait>,
}

/// The app frame on which a picture was asked for (BUG-003).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureAsked(pub u32);

/// A quit held back until the renderer has nothing left to build and every
/// requested picture is on disk (BUG-003).
#[derive(Resource, Debug, Default)]
struct QuitHold {
    /// The exit asked for, once one was.
    exit: Option<AppExit>,
    /// How far the wait got.
    wait: QuitWait,
    /// When the quit was asked for.
    started: Option<Instant>,
    /// The exit has been passed on.
    released: bool,
}

/// The last pipeline reading of the render world, shared with the main
/// world (BUG-003). Only an app with a render world has it.
#[derive(Resource, Clone, Debug, Default)]
pub struct PipelineShare(pub Arc<Mutex<PipelineReading>>);

impl PipelineShare {
    /// The reading the render world wrote last.
    pub fn get(&self) -> PipelineReading {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stores a new reading.
    pub fn set(&self, reading: PipelineReading) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = reading;
    }
}

/// Builds the full game application.
pub fn build_app(options: LaunchOptions) -> App {
    let automated = options.is_automated();
    let saves = SaveRootState::from_root(options.resolved_save_root());
    // WISH-085: probed now, before the first write makes any folder.
    let old_saves = OldSaves::at_start(&saves);
    let pacing = options.frame_pacing();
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
            ScheduleRunnerPlugin {
                run_mode: RunMode::Loop {
                    wait: pacing.loop_wait,
                },
            },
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
    if pacing.wait_for_gpu {
        add_gpu_wait(&mut app);
    }
    // BUG-003: the render world reports the pipelines it still builds, so a
    // quit can wait for them; a headless app has no render world.
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        let share = PipelineShare::default();
        render_app
            .insert_resource(share.clone())
            .add_systems(Render, read_pipelines.after(RenderSystems::Render));
        app.insert_resource(share);
    }
    app.add_plugins((FrameTimeDiagnosticsPlugin::default(), GamePlugin))
        .insert_resource(CursorPolicy { grab: !automated })
        .insert_resource(saves.save_dir())
        .insert_resource(saves)
        .insert_resource(old_saves)
        .insert_resource(SelectedMission(options.selected_mission()))
        .insert_resource(ViewModelPin::from_options(&options))
        .insert_resource(StartInMenu(options.start_menu()))
        .insert_resource(options.graphics_quality())
        .insert_resource(QualityFromCommandLine(options.quality))
        .insert_resource(ChestStart {
            open: options.open_chests,
        })
        .insert_resource(TextureSource::from_flag(options.generated_textures))
        .insert_resource(MusicSwitch(!options.no_music))
        .insert_resource(HudShown(!options.no_hud))
        .add_systems(Startup, crate::version::log_version)
        // WISH-028: only a normal windowed run starts the browser.
        .insert_resource(if options.opens_links() {
            crate::about::LinkOpener::system()
        } else {
            crate::about::LinkOpener::Log
        })
        // The capture sees the count of the frame it runs in (1 on the
        // first frame), so "--frames N" runs exactly N counted frames.
        .add_systems(Last, drive_capture.after(update_frame_count))
        // After the pause rule and before the clock advances, so a held
        // screenshot stops the world from the next frame on.
        .add_systems(
            First,
            hold_clock_for_screenshot
                .after(crate::player::hold_world_clock)
                .before(bevy::time::TimeSystems),
        )
        .init_resource::<QuitHold>()
        .add_systems(
            Last,
            hold_quit
                .after(drive_capture)
                .after(ExitSystems)
                .before(OnAppExitSystems),
        )
        // Once the run has ended, a closed window has asked for the exit:
        // Bevy's check would ask again, and log "No windows are open,
        // exiting", on every held frame.
        .configure_sets(Last, ExitSystems.run_if(run_goes_on));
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
        ended: false,
        shot_hold: None,
    });
    app
}

/// Makes every frame wait for the GPU (`--uncapped --offscreen`). Right after the
/// frame's submit, the render thread blocks until the GPU has finished
/// all submitted work. Without the wait an uncapped run can measure how
/// fast the CPU hands out frames, because nothing limits queued work.
/// Call it after the default plugins, which create the render app.
///
/// # Panics
///
/// When there is no render app (no GPU adapter): an uncapped run without
/// a renderer would measure nothing, so it stops at the start.
fn add_gpu_wait(app: &mut App) {
    fn wait_for_gpu(device: Res<bevy::render::renderer::RenderDevice>) {
        let wait = bevy::render::render_resource::PollType::wait_indefinitely();
        if let Err(error) = device.poll(wait) {
            error!("waiting for the GPU failed: {error}");
        }
    }
    app.get_sub_app_mut(bevy::render::RenderApp)
        .expect("--uncapped needs the renderer, but there is no render app")
        .add_systems(
            bevy::render::Render,
            wait_for_gpu.after(bevy::render::renderer::render_system),
        );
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
            fov: WORLD_FOV_DEGREES.to_radians(),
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

/// Takes the screenshot or stops the app when the plan says so. It acts
/// once: after the run was told to quit, [`hold_quit`] runs the frames
/// that are not counted. A rendered run prints its average frame rate
/// after the warm-up when it ends (see [`fps_report`]); the frames of the
/// exit wait come after that line, so they are not in it. A due screenshot
/// waits until the renderer has built its pipelines
/// ([`screenshot_hold_step`]), so the first run of a preset does not save
/// a black picture; the frames go on counting while it waits, and the
/// world clock stands still ([`hold_clock_for_screenshot`]).
fn drive_capture(
    mut commands: Commands,
    frames: Res<FrameCount>,
    mut run: ResMut<CaptureRun>,
    mut exit: MessageWriter<AppExit>,
    mut clock: Local<Option<Instant>>,
    share: Option<Res<PipelineShare>>,
) {
    if run.ended {
        return;
    }
    if fps_clock_starts(frames.0) {
        *clock = Some(Instant::now());
    }
    if let Some(path) = run.options.record_path(frames.0) {
        let shot = run
            .target
            .clone()
            .map_or_else(Screenshot::primary_window, Screenshot::image);
        commands
            .spawn((shot, PictureAsked(frames.0)))
            .observe(save_to_disk(path));
    }
    match capture_action(&run.options, run.progress, frames.0) {
        CaptureAction::Continue => {}
        CaptureAction::RequestScreenshot => {
            let due = run.shot_hold.unwrap_or_else(|| QuitWait::new(frames.0));
            let reading = share.as_ref().map_or(PipelineReading::START, |s| s.get());
            let (hold, step) = screenshot_hold_step(share.is_some(), due, reading);
            run.shot_hold = Some(hold);
            if let Some(line) = screenshot_hold_line(share.is_some(), step, hold, reading) {
                crate::cli::stderr_line(&line);
            }
            if step == ShotHold::Hold {
                return;
            }
            run.progress.requested_at = Some(frames.0);
            let path = run.options.screenshot.clone().unwrap_or_default();
            // A stale picture from an earlier run must not pass for this one.
            let _ = std::fs::remove_file(&path);
            let shot = run
                .target
                .clone()
                .map_or_else(Screenshot::primary_window, Screenshot::image);
            commands.spawn((shot, PictureAsked(frames.0))).observe(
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
            let seconds = clock.map(|start| start.elapsed().as_secs_f64());
            if let Some(line) = fps_report(run.options.headless, frames.0, seconds) {
                // A closed stdout must not stop the exit (`stdout_line`).
                crate::cli::stdout_line(&line);
            }
            run.ended = true;
            exit.write(AppExit::Success);
        }
        CaptureAction::Fail => {
            run.ended = true;
            if run.options.autoplay && run.progress.finished.is_none() {
                crate::cli::stdout_line(&cut_short_line(frames.0));
            } else if run.options.autoplay && run.progress.finished != Some(true) {
                error!("the automated run failed");
            } else {
                error!("the screenshot was not captured in time");
            }
            exit.write(AppExit::error());
        }
    }
}

/// True while a due screenshot waits for the renderer and is not yet
/// asked for.
fn screenshot_held(run: &CaptureRun) -> bool {
    run.shot_hold.is_some() && run.progress.requested_at.is_none()
}

/// Stops the world clock while a due screenshot is held, so guards, flames
/// and mist stay as on the frame the picture came due on, however long the
/// renderer takes. The picture then does not depend on the shader cache
/// (WISH-083). The pause rule of [`crate::player::hold_world_clock`]
/// starts the clock again once the picture is asked for.
fn hold_clock_for_screenshot(run: Res<CaptureRun>, mut time: ResMut<Time<Virtual>>) {
    if screenshot_held(&run) {
        time.pause();
    }
}

/// True until the run was told to quit.
fn run_goes_on(run: Res<CaptureRun>) -> bool {
    !run.ended
}

/// Render world: stores the render frame and the number of pipelines still
/// waiting after this frame's queue pass, for the main world's exit wait.
fn read_pipelines(cache: Res<PipelineCache>, frame: Res<FrameCount>, share: Res<PipelineShare>) {
    share.set(PipelineReading {
        render_frame: frame.0,
        waiting: cache.waiting_pipelines().count(),
    });
}

/// Holds back every quit (the frame limit, the menu, a closed window, a
/// script) until [`quit_wait_step`] lets it go, then passes it on with the
/// first error asked for. Without a render world it passes it on at once.
/// From the first held frame on, [`drive_capture`], the script and the
/// bot do nothing more, and no scripted key stays down.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
fn hold_quit(
    mut messages: ResMut<Messages<AppExit>>,
    mut hold: ResMut<QuitHold>,
    frames: Res<FrameCount>,
    share: Option<Res<PipelineShare>>,
    pictures: Query<(&Screenshot, &PictureAsked)>,
    windows: Query<(), With<Window>>,
    proxy: Option<Res<EventLoopProxyWrapper>>,
    mut run: ResMut<CaptureRun>,
    mut keys: ResMut<VirtualInput>,
    script: Option<ResMut<ScriptRun>>,
    bot: Option<ResMut<Autoplay>>,
) {
    if hold.released {
        return;
    }
    for asked in messages.drain() {
        hold.exit = Some(merge_exit(hold.exit.take(), asked));
    }
    let Some(exit) = hold.exit.clone() else {
        return;
    };
    if hold.started.is_none() {
        hold.started = Some(Instant::now());
        hold.wait = QuitWait::new(frames.0);
        run.ended = true;
        keys.release_all();
        if let Some(mut script) = script {
            script.stopped = true;
        }
        if let Some(mut bot) = bot {
            bot.stopped = true;
        }
    }
    let has_renderer = share.is_some();
    let reading = share.map_or(PipelineReading::START, |s| s.get());
    let window_left = !windows.is_empty();
    let pending = pictures
        .iter()
        .filter(|(shot, asked)| {
            let at_window = matches!(shot.0, RenderTarget::Window(_));
            picture_pending(asked.0, frames.0, at_window, window_left)
        })
        .count();
    let (wait, step) = quit_wait_step(has_renderer, hold.wait, reading, pending, QUIT_WAIT_CAP);
    hold.wait = wait;
    let took = hold.started.map_or(Duration::ZERO, |t| t.elapsed());
    if let Some(line) = quit_wait_line(has_renderer, step, wait, reading, pending, took) {
        crate::cli::stderr_line(&line);
    }
    if step == QuitStep::Continue {
        // The choice is `held_frame_wait` in `cli.rs`. A window that is
        // left but gets no redraw (minimised or hidden) stalls the held
        // frames as it stalls the game: while a window exists, winit runs an
        // update only after a redraw (bevy_winit state.rs,
        // `ran_update_since_last_redraw`), and a wake-up does not pass that
        // check, so it would not help.
        match run.options.held_frame_wait(proxy.is_some(), window_left) {
            HeldFrameWait::Pause(pause) => std::thread::sleep(pause),
            HeldFrameWait::WakeWindowLoop(pause) => {
                std::thread::sleep(pause);
                if let Some(proxy) = proxy {
                    let _ = proxy.send_event(WinitUserEvent::WakeUp);
                }
            }
            HeldFrameWait::Nothing => {}
        }
    } else {
        hold.released = true;
        messages.write(exit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::parse;
    use crate::input::{Action, VirtualInput};
    use crate::script::ScriptRun;
    use std::ffi::OsString;

    /// The switch the built headless app starts with for `args`.
    fn switch_for(args: &[&str]) -> MusicSwitch {
        let options = parse(args.iter().map(OsString::from)).expect("valid options");
        *build_app(options).world().resource::<MusicSwitch>()
    }

    /// A headless app built from `args` with a fresh save folder.
    fn headless_app(name: &str, args: &[&str]) -> App {
        let dir = std::env::temp_dir().join(format!("rr_bootstrap_{name}_{}", std::process::id()));
        let mut all = vec!["--headless", "--no-music", "--save-dir"];
        let saves = dir.to_string_lossy().into_owned();
        all.push(&saves);
        all.extend_from_slice(args);
        let options = parse(all.iter().map(OsString::from)).expect("valid options");
        build_app(options)
    }

    /// A headless app that is to take a screenshot. `--screenshot` is
    /// refused with `--headless`, so it is set here.
    fn screenshot_app(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("rr_bootstrap_{name}_{}", std::process::id()));
        let saves = dir.to_string_lossy().into_owned();
        let args = ["--headless", "--no-music", "--save-dir", &saves];
        let mut options = parse(args.iter().map(OsString::from)).expect("valid options");
        options.screenshot = Some(dir.join("shot.png"));
        build_app(options)
    }

    fn pictures_asked(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&PictureAsked>().iter(world).count()
    }

    #[test]
    fn a_due_screenshot_waits_for_the_pipelines_while_the_frames_count_on() {
        use crate::cli::SCREENSHOT_FRAME;
        let mut app = screenshot_app("shot_hold");
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        for _ in 0..SCREENSHOT_FRAME {
            app.update();
        }
        // Due now, but the renderer has not reported yet: no picture.
        let run = app.world().resource::<CaptureRun>();
        assert_eq!(run.progress.requested_at, None);
        assert_eq!(
            run.shot_hold.map(|h| h.last_counted),
            Some(SCREENSHOT_FRAME)
        );
        assert_eq!(pictures_asked(&mut app), 0);
        nothing_waiting(&share, SCREENSHOT_FRAME);
        app.update();
        assert_eq!(
            pictures_asked(&mut app),
            0,
            "one quiet reading is not enough"
        );
        nothing_waiting(&share, SCREENSHOT_FRAME + 1);
        app.update();
        assert_eq!(pictures_asked(&mut app), 1);
        let run = app.world().resource::<CaptureRun>();
        assert_eq!(run.progress.requested_at, Some(SCREENSHOT_FRAME + 2));
        assert_eq!(run.shot_hold.map(|h| h.waited), Some(2));
    }

    #[test]
    fn the_world_clock_stands_still_while_a_screenshot_is_held() {
        use crate::cli::SCREENSHOT_FRAME;
        use bevy::time::TimeUpdateStrategy;
        let mut app = screenshot_app("shot_clock");
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        let clock = |app: &App| app.world().resource::<Time<Virtual>>().elapsed();
        for _ in 0..SCREENSHOT_FRAME {
            app.update();
        }
        let due = clock(&app);
        assert!(due > Duration::ZERO);
        // The renderer is busy: the frames count on, the world does not, so
        // the picture shows the world of the frame it came due on.
        for frame in SCREENSHOT_FRAME..SCREENSHOT_FRAME + 5 {
            share.set(PipelineReading {
                render_frame: frame,
                waiting: 2,
            });
            app.update();
            assert_eq!(clock(&app), due, "frame {frame}");
        }
        nothing_waiting(&share, SCREENSHOT_FRAME + 5);
        app.update();
        nothing_waiting(&share, SCREENSHOT_FRAME + 6);
        app.update();
        assert_eq!(pictures_asked(&mut app), 1);
        assert_eq!(clock(&app), due);
        // Once the picture is asked for, the world runs on.
        app.update();
        assert!(clock(&app) > due);
    }

    #[test]
    fn a_screenshot_held_by_a_busy_renderer_is_asked_for_at_the_cap() {
        use crate::cli::{SCREENSHOT_FRAME, SCREENSHOT_HOLD_CAP};
        let mut app = screenshot_app("shot_cap");
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        share.set(PipelineReading {
            render_frame: SCREENSHOT_FRAME,
            waiting: 3,
        });
        // The frame it came due plus the cap minus one: still held.
        for _ in 0..SCREENSHOT_FRAME + SCREENSHOT_HOLD_CAP - 1 {
            app.update();
        }
        assert_eq!(pictures_asked(&mut app), 0);
        assert_eq!(
            app.world().resource::<CaptureRun>().progress.requested_at,
            None
        );
        app.update();
        assert_eq!(pictures_asked(&mut app), 1);
        let run = app.world().resource::<CaptureRun>();
        assert_eq!(
            run.progress.requested_at,
            Some(SCREENSHOT_FRAME + SCREENSHOT_HOLD_CAP)
        );
        assert_eq!(run.shot_hold.map(|h| h.waited), Some(SCREENSHOT_HOLD_CAP));
    }

    #[test]
    fn a_screenshot_without_a_render_world_is_asked_for_when_due() {
        use crate::cli::SCREENSHOT_FRAME;
        let mut app = screenshot_app("shot_now");
        for _ in 0..SCREENSHOT_FRAME {
            app.update();
        }
        let run = app.world().resource::<CaptureRun>();
        assert_eq!(run.progress.requested_at, Some(SCREENSHOT_FRAME));
        assert_eq!(pictures_asked(&mut app), 1);
    }

    /// Updates `app` until it asks to exit; returns the number of updates
    /// and the exit.
    fn updates_until_exit(app: &mut App) -> (u32, AppExit) {
        for n in 1..=200 {
            app.update();
            if let Some(exit) = app.should_exit() {
                return (n, exit);
            }
        }
        panic!("the app did not ask to exit within 200 updates");
    }

    #[test]
    fn a_frame_limited_run_quits_after_exactly_its_frames() {
        let mut app = headless_app("frames", &["--frames", "3"]);
        assert_eq!(updates_until_exit(&mut app), (3, AppExit::Success));
    }

    #[test]
    fn a_quit_waits_until_the_renderer_reports_no_waiting_pipeline() {
        let mut app = headless_app("wait", &["--frames", "3"]);
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        for _ in 0..3 {
            app.update();
        }
        // Frame 3 is the last counted frame: the quit is held.
        assert_eq!(app.should_exit(), None);
        for (frame, waiting) in [(3, 2), (4, 0), (4, 0)] {
            share.set(PipelineReading {
                render_frame: frame,
                waiting,
            });
            app.update();
            assert_eq!(app.should_exit(), None, "render frame {frame}");
        }
        share.set(PipelineReading {
            render_frame: 5,
            waiting: 0,
        });
        app.update();
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn a_quit_is_held_the_same_at_every_quality_and_uncapped() {
        use crate::graphics::GraphicsQuality;
        for quality in GraphicsQuality::ALL {
            for uncapped in [false, true] {
                let case = format!("{quality:?}, uncapped {uncapped}");
                let saves = std::env::temp_dir().join(format!(
                    "rr_bootstrap_quality_{}_{}",
                    quality.name(),
                    std::process::id()
                ));
                let saves = saves.to_string_lossy().into_owned();
                let mut args = vec!["--headless", "--no-music", "--save-dir", &saves];
                args.extend(["--frames", "3"]);
                if uncapped {
                    args.push("--uncapped");
                }
                let mut options = parse(args.iter().map(OsString::from)).expect("valid options");
                // `--quality` is refused with `--headless`, so set it here.
                options.quality = Some(quality);
                let mut app = build_app(options);
                assert_eq!(*app.world().resource::<GraphicsQuality>(), quality);
                let share = PipelineShare::default();
                app.insert_resource(share.clone());
                for _ in 0..3 {
                    app.update();
                }
                // The last counted frame asked for the quit: it is held.
                assert_eq!(app.should_exit(), None, "{case}");
                for (frame, waiting) in [(3, 2), (4, 0), (4, 0)] {
                    share.set(PipelineReading {
                        render_frame: frame,
                        waiting,
                    });
                    app.update();
                    assert_eq!(app.should_exit(), None, "{case}, render frame {frame}");
                }
                nothing_waiting(&share, 5);
                app.update();
                assert_eq!(app.should_exit(), Some(AppExit::Success), "{case}");
            }
        }
    }

    #[test]
    fn the_command_line_preset_wins_over_the_saved_one_and_without_it_the_saved_one_is_used() {
        // WISH-084: `--quality` wins for the run; without it the profile's
        // preset is used. The saved preset always differs from the named one.
        use crate::graphics::GraphicsQuality;
        use rr_core::campaign::Profile;
        for (i, quality) in GraphicsQuality::ALL.into_iter().enumerate() {
            let saved = GraphicsQuality::ALL[(i + 1) % GraphicsQuality::ALL.len()];
            let dir = std::env::temp_dir().join(format!(
                "rr_bootstrap_saved_quality_{}_{}",
                quality.name(),
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).expect("save folder");
            let profile = Profile {
                graphics: saved.preset(),
                ..Profile::new()
            };
            crate::flow::save_profile(&dir, &profile).expect("profile saved");
            let folder = dir.to_string_lossy().into_owned();
            for named in [Some(quality), None] {
                let args = ["--headless", "--no-music", "--save-dir", &folder];
                let mut options = parse(args.iter().map(OsString::from)).expect("valid options");
                // `--quality` is refused with `--headless`, so set it here.
                options.quality = named;
                let mut app = build_app(options);
                app.update();
                app.update();
                let used = *app.world().resource::<GraphicsQuality>();
                assert_eq!(used, named.unwrap_or(saved), "{quality:?}, named {named:?}");
            }
            // The run did not save the named preset.
            assert_eq!(crate::flow::load_profile(&dir).graphics, saved.preset());
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_quit_from_the_game_is_held_too_and_keeps_its_code() {
        let mut app = headless_app("player", &[]);
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        app.update();
        // As the menu's Quit or a closed window would ask.
        app.world_mut().write_message(AppExit::from_code(3));
        app.update();
        assert_eq!(app.should_exit(), None);
        // The frames of the wait are not counted: no picture, no verdict.
        assert!(app.world().resource::<CaptureRun>().ended);
        for frame in [2, 3] {
            share.set(PipelineReading {
                render_frame: frame,
                waiting: 0,
            });
            app.update();
        }
        assert_eq!(app.should_exit(), Some(AppExit::from_code(3)));
    }

    #[test]
    fn a_player_quit_waits_for_slow_pipelines_up_to_the_one_cap() {
        let (mut app, share) = app_with_reading("cold", &[]);
        {
            // A player's run: no option of an automated run is left.
            let mut run = app.world_mut().resource_mut::<CaptureRun>();
            run.options.headless = false;
            assert!(!run.options.is_automated() && !run.options.offscreen);
        }
        app.update();
        // The player quits while the first shader pipelines still build.
        app.world_mut().write_message(AppExit::from_code(3));
        let mut held = 0;
        loop {
            share.set(PipelineReading {
                render_frame: 2 + held,
                waiting: 5,
            });
            app.update();
            held += 1;
            if app.should_exit().is_some() || held > QUIT_WAIT_CAP {
                break;
            }
        }
        // Far more than 60 held frames: the wait goes on as long as for an
        // automated run and ends at the same cap, with the player's code.
        assert_eq!(held, QUIT_WAIT_CAP + 1);
        assert_eq!(app.should_exit(), Some(AppExit::from_code(3)));
    }

    /// Sets the render world's reading to "nothing waiting" on `frame`.
    fn nothing_waiting(share: &PipelineShare, frame: u32) {
        share.set(PipelineReading {
            render_frame: frame,
            waiting: 0,
        });
    }

    /// A headless app from `args` with a render world's reading set by hand.
    fn app_with_reading(name: &str, args: &[&str]) -> (App, PipelineShare) {
        let mut app = headless_app(name, args);
        let share = PipelineShare::default();
        app.insert_resource(share.clone());
        (app, share)
    }

    #[test]
    fn a_run_cut_short_lets_go_of_every_key() {
        let (mut app, share) = app_with_reading("keys", &["--autoplay", "--frames", "3"]);
        // As the bot would: walk on every frame until the run ends.
        app.add_systems(
            Last,
            (|mut keys: ResMut<VirtualInput>, run: Res<CaptureRun>| {
                if !run.ended {
                    keys.set(Action::Forward, true);
                }
            })
            .before(drive_capture),
        );
        for _ in 0..3 {
            app.update();
        }
        // Frame 3 cut the bot short: the quit is held, and no key stays down.
        assert_eq!(app.should_exit(), None);
        assert!(app.world().resource::<VirtualInput>().held.is_empty());
        nothing_waiting(&share, 3);
        app.update();
        assert!(app.world().resource::<VirtualInput>().held.is_empty());
    }

    #[test]
    fn the_bot_stops_at_any_quit() {
        let (mut app, _share) = app_with_reading("bot", &["--autoplay"]);
        // The real bot looks around, then walks to its first goal.
        let walks = (1..=120).find(|_| {
            app.update();
            !app.world().resource::<VirtualInput>().held.is_empty()
        });
        assert!(walks.is_some(), "the bot pressed no key in 120 frames");
        // As Ctrl-C or a closed window would ask.
        app.world_mut().write_message(AppExit::from_code(130));
        app.update();
        let played = app.world().resource::<Autoplay>().frames;
        app.update();
        assert!(app.world().resource::<VirtualInput>().held.is_empty());
        // A death during the wait would end the run with a verdict.
        app.insert_resource(crate::player::Phase::Dead);
        app.update();
        assert_eq!(app.should_exit(), None);
        let bot = app.world().resource::<Autoplay>();
        assert_eq!(
            (bot.frames, bot.outcome, bot.line.as_deref()),
            (played, None, None)
        );
        assert!(app.world().resource::<VirtualInput>().held.is_empty());
    }

    #[test]
    fn a_script_stops_at_the_quit() {
        let dir = std::env::temp_dir().join(format!("rr_bootstrap_script_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp folder");
        let path = dir.join("quit.txt");
        std::fs::write(&path, "2 hold forward\n2 exit\n3 report\n3 hold back\n").expect("script");
        let (mut app, _share) = app_with_reading("script", &["--script", &path.to_string_lossy()]);
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(app.should_exit(), None);
        let script = app.world().resource::<ScriptRun>();
        assert_eq!((script.next, script.reports.len()), (2, 0));
        assert!(app.world().resource::<VirtualInput>().held.is_empty());
    }

    #[test]
    fn a_picture_that_cannot_arrive_does_not_hold_the_exit() {
        for (at_window, exits) in [(false, None), (true, Some(AppExit::Success))] {
            let (mut app, share) = app_with_reading("picture", &["--frames", "2"]);
            app.update();
            app.update();
            // A picture asked for on the last frame: of an image it can
            // still arrive; of a window it cannot, as this app has none.
            let shot = if at_window {
                Screenshot::primary_window()
            } else {
                Screenshot::image(Handle::default())
            };
            app.world_mut().spawn((shot, PictureAsked(2)));
            for frame in [2, 3] {
                nothing_waiting(&share, frame);
                app.update();
            }
            assert_eq!(app.should_exit(), exits, "of a window: {at_window}");
        }
    }

    #[derive(Resource, Default)]
    struct ExitsAsked(usize);

    fn count_exits(messages: Res<Messages<AppExit>>, mut asked: ResMut<ExitsAsked>) {
        asked.0 += messages.len();
    }

    #[test]
    fn a_closed_window_asks_for_the_exit_once() {
        let (mut app, _share) = app_with_reading("closed", &[]);
        // As a windowed run whose window was closed: no window is left.
        app.init_resource::<ExitsAsked>().add_systems(
            Last,
            (
                bevy::window::exit_on_all_closed.in_set(ExitSystems),
                count_exits.after(ExitSystems).before(hold_quit),
            ),
        );
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(app.should_exit(), None);
        assert_eq!(app.world().resource::<ExitsAsked>().0, 1);
    }

    #[test]
    fn the_hud_shows_unless_the_command_line_says_no_hud() {
        let shown = |no_hud: bool| {
            let mut options = parse(["--headless"].map(OsString::from)).expect("valid options");
            // `--no-hud` is refused with `--headless`, so set it here.
            options.no_hud = no_hud;
            *build_app(options).world().resource::<HudShown>()
        };
        assert_eq!(shown(false), HudShown(true));
        assert_eq!(shown(true), HudShown(false));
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
