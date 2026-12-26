// SPDX-License-Identifier: GPL-3.0-or-later
//! Command-line options and the frame-driven capture plan they produce.
//!
//! Supported flags:
//! - `--screenshot <path>`: wait for the scene to settle, save a PNG, exit.
//!   The picture is asked for on frame [`SCREENSHOT_FRAME`], or later when
//!   the renderer still builds shader pipelines then ([`screenshot_hold_step`]).
//!   While it waits, the world clock stands still, so the picture shows the
//!   world of the frame it came due on.
//! - `--frames <n>`: exit after `n` frames (smoke test).
//! - `--spawn x,y,z,yaw[,pitch]`: start at a given feet position, yaw and
//!   optional pitch (positive looks up), both in degrees.
//! - `--offscreen`: render into an image instead of a window (for machines
//!   without a display, such as CI); combine with `--screenshot`.
//! - `--save-dir <dir>`: folder for quicksaves and the profile. Without it
//!   the game chooses the platform data folder or an old `saves` folder
//!   (WISH-081, [`crate::savegame::startup_save_root`]).
//! - `--autoplay`: a scripted player completes the tutorial, quicksaving and
//!   quickloading once on the way; the run exits with 0 when the mission is
//!   complete and with 1 on death or timeout. A run that waits in the menus
//!   for two minutes of game time without reaching a level also fails. With
//!   `--screenshot` the picture is taken at the end.
//! - `--headless`: run the game rules without a window or renderer (no GPU
//!   needed); combine with `--autoplay` or `--frames`.
//! - `--mission <tutorial|mansion|warehouse>`: the level to build at
//!   startup (default: the tutorial).
//! - `--equip <bow|sword|blackjack>`: put this weapon in hand at the start
//!   (the bow comes with one arrow if the quiver is empty). Meant for
//!   screenshots of the weapons in hand.
//! - `--pose <rest|windup|swing|thrust|cut-<left|right>-<0|25|50|75|100>|halfdraw|draw>`:
//!   hold the weapon in this pose for the whole run: at rest; wound up, at
//!   the contact of a cut or of a thrust (sword or blackjack, thrust only
//!   with the sword); a cut from the left or the right that far through its
//!   fast arc, in per cent (sword only); half or fully drawn (bow). Needs
//!   `--equip`.
//! - `--menu [main|jobs|controls|graphics|credits|about|briefing|pause|journal]`: open
//!   a menu screen even in an automated run (for menu screenshots); `pause`
//!   opens the pause menu over the level, `journal` the journal. Without
//!   automation flags the game always opens the main menu.
//! - `--open-chests`: every treasure chest starts with its lid up (for
//!   screenshots of the contents).
//! - `--script <file>`: play the timed input script in the file (see
//!   [`crate::script`]); combine with `--menu main` to start in the menu.
//! - `--no-music`: play without the harp (see [`crate::audio::music`]).
//! - `--generated-textures`: dress the level with the generated textures
//!   only, instead of the photo-scanned ones (for comparison screenshots
//!   and as a fallback).
//! - `--version` or `-V`: print which build this is (version, commit,
//!   build profile) and exit with 0 without starting the game.
//! - `--record <dir>`: save every rendered frame (or every `n`-th with
//!   `--record-every <n>`) as `frame-NNNNNN.png` in the folder, numbered
//!   by the app frame (1 on the first frame). Meant for clips of an
//!   autoplay run.
//! - `--quality <low|medium|high|ultra>`: the graphics preset of this
//!   run. It wins over the preset saved in the profile and is not saved;
//!   without it the run uses the saved preset, else `high` (WISH-084). See
//!   [`crate::graphics`] for what each one turns on. Not with
//!   `--headless`, which draws nothing.
//! - `--no-hud`: hide the overlay of the playing game (FPS counter, status
//!   line, light gem, crosshair, lesson line, objectives, notices, prompts,
//!   subtitles, journal note) for clean pictures; see
//!   [`crate::hud::HudLayer`]. Menus and the pause, journal and map pages
//!   stay, and so do the rules and the `--script` report. Works in a window
//!   too. Not with `--headless`, which draws nothing.
//! - `--uncapped`: for timed `--offscreen` runs. Lifts the cap of 60
//!   frames per second and waits for the GPU to finish each frame, so the
//!   run is as fast as the GPU draws. In a window it changes nothing: the
//!   window follows the screen's refresh rate, and no frame waits for the
//!   GPU. The frames of the exit wait (below) keep a pace of 60 per second,
//!   so the wait's cap still lasts about ten seconds. Not with
//!   `--screenshot`, whose wait for the shaders would run uncapped.
//!
//! A run that is told to quit (the end of `--frames`, a screenshot taken,
//! the bot's verdict, the menu's Quit, a closed window) quits only when the
//! renderer has built every shader pipeline it started and every picture
//! the run asked for is on disk (BUG-003, [`quit_wait_step`]), or when the
//! cap of [`QUIT_WAIT_CAP`] is reached. The frames it runs
//! while it waits are not counted and not recorded; it prints how many
//! there were to stderr. A run without a renderer (`--headless`) quits at
//! once.

use crate::graphics::GraphicsQuality;
use crate::savegame::{LOCAL_SAVES, SaveRoot, save_root};
use crate::script::{Script, Step, parse_script};
use bevy::app::AppExit;
use bevy::math::Vec3;
use rr_core::campaign::MissionId;
use rr_core::inventory::Equip;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One-line usage summary printed after a command-line error.
pub const USAGE: &str = "usage: rust_and_robbery [--screenshot <path>] [--frames <n>] \
[--spawn x,y,z,yaw[,pitch]] [--offscreen] [--save-dir <dir>] [--autoplay] [--headless] \
[--mission tutorial|mansion|warehouse] [--equip bow|sword|blackjack] \
[--pose rest|windup|swing|thrust|cut-<left|right>-<0|25|50|75|100>|halfdraw|draw] [--menu [main|jobs|controls|graphics|credits|about|briefing|pause|journal]] \
[--open-chests] [--script <file>] [--record <dir>] [--record-every <n>] [--no-music] \
[--quality low|medium|high|ultra] [--no-hud] [--uncapped] [--generated-textures] [--version]";

/// Frame on which the screenshot is requested, so textures, shadows and
/// lights have settled.
pub const SCREENSHOT_FRAME: u32 = 90;

/// Frames to wait for a requested screenshot before giving up.
pub const SCREENSHOT_TIMEOUT: u32 = 300;

/// Frames left out of the frame rate measurement at the start of a
/// rendered run, while shaders compile and the scene settles.
pub const FPS_WARMUP: u32 = 60;

/// The line a rendered automated run prints when it ends: the average
/// frame rate of the `frames` frames after the warm-up, which took
/// `seconds`.
pub fn fps_line(frames: u32, seconds: f64) -> String {
    if frames == 0 || seconds <= 0.0 {
        return format!("render: too short to measure ({frames} frames after warm-up)");
    }
    let fps = f64::from(frames) / seconds;
    format!("render: {frames} frames after warm-up in {seconds:.1} s, {fps:.1} FPS")
}

/// The frame rate clock of a rendered run starts on this frame: the end of
/// the warm-up.
pub fn fps_clock_starts(frame: u32) -> bool {
    frame == FPS_WARMUP
}

/// The line to print when a run ends on `frame`, where `seconds` is the
/// time since the clock started ([`fps_clock_starts`]), if it did.
/// `None` for a headless run, which draws nothing, and for a run that
/// ended before the warm-up was over.
pub fn fps_report(headless: bool, frame: u32, seconds: Option<f64>) -> Option<String> {
    if headless {
        return None;
    }
    seconds.map(|s| fps_line(frame.saturating_sub(FPS_WARMUP), s))
}

/// A pose to hold the weapon in for a screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// The weapon at rest.
    Rest,
    /// The sword or blackjack at the end of the wind-up.
    Windup,
    /// The sword or blackjack at the contact of a blow.
    Swing,
    /// The sword at the contact of a thrust.
    Thrust,
    /// The sword part of the way through the fast arc of a cut.
    Cut {
        /// The cut starts on the right.
        from_right: bool,
        /// How far through its fast arc.
        at: CutAt,
    },
    /// The bow half drawn.
    HalfDraw,
    /// The bow at full draw.
    Draw,
}

impl Pose {
    /// The name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Windup => "windup",
            Self::Swing => "swing",
            Self::Thrust => "thrust",
            Self::Cut { from_right, at } => CUT_NAMES[usize::from(from_right)][at as usize],
            Self::HalfDraw => "halfdraw",
            Self::Draw => "draw",
        }
    }
}

/// A moment of the fast arc of a cut, for the cut poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutAt {
    /// Its start, where the wind-up ends.
    Start,
    /// A quarter of the way through.
    Quarter,
    /// Half way: the contact.
    Half,
    /// Three quarters of the way through.
    ThreeQuarters,
    /// Its end, where the follow-through begins.
    End,
}

impl CutAt {
    /// Every moment, in order.
    pub const ALL: [Self; 5] = [
        Self::Start,
        Self::Quarter,
        Self::Half,
        Self::ThreeQuarters,
        Self::End,
    ];

    /// How far through the fast arc: 0 at its start, 1 at its end.
    pub fn phase(self) -> f32 {
        match self {
            Self::Start => 0.0,
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::ThreeQuarters => 0.75,
            Self::End => 1.0,
        }
    }
}

/// The names of the cut poses: from the left, then from the right, each
/// in the order of [`CutAt::ALL`].
const CUT_NAMES: [[&str; 5]; 2] = [
    [
        "cut-left-0",
        "cut-left-25",
        "cut-left-50",
        "cut-left-75",
        "cut-left-100",
    ],
    [
        "cut-right-0",
        "cut-right-25",
        "cut-right-50",
        "cut-right-75",
        "cut-right-100",
    ],
];

/// The menu screen a launch opens with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuStart {
    /// The main page.
    #[default]
    Main,
    /// The job board.
    Jobs,
    /// The controls page.
    Controls,
    /// The credits page.
    Credits,
    /// The About page.
    About,
    /// The Graphics page (WISH-084).
    Graphics,
    /// The briefing of the next job.
    Briefing,
    /// The pause menu over the level.
    Pause,
    /// The journal over the level.
    Journal,
}

impl std::str::FromStr for MenuStart {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "main" => Self::Main,
            "jobs" => Self::Jobs,
            "controls" => Self::Controls,
            "credits" => Self::Credits,
            "about" => Self::About,
            "graphics" => Self::Graphics,
            "briefing" => Self::Briefing,
            "pause" => Self::Pause,
            "journal" => Self::Journal,
            other => {
                return Err(format!(
                    "--menu: unknown screen {other:?} (expected main, jobs, controls, graphics, credits, about, briefing, pause or journal)"
                ));
            }
        })
    }
}

/// Options parsed from the command line.
// Each flag is an independent command-line switch, not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// Save a screenshot here and exit.
    pub screenshot: Option<PathBuf>,
    /// Exit after this many frames.
    pub frames: Option<u32>,
    /// Start position (feet), yaw and pitch in radians.
    pub spawn: Option<(Vec3, f32, f32)>,
    /// Render without a window.
    pub offscreen: bool,
    /// Folder for quicksaves.
    pub save_dir: Option<PathBuf>,
    /// Let the scripted player complete the tutorial.
    pub autoplay: bool,
    /// Run without a window or renderer.
    pub headless: bool,
    /// Level to build; `None` means the tutorial.
    pub mission: Option<MissionId>,
    /// Weapon to put in hand at the start.
    pub equip: Option<Equip>,
    /// Pose to hold the weapon in for the whole run.
    pub pose: Option<Pose>,
    /// Open this menu screen even in an automated run.
    pub menu: Option<MenuStart>,
    /// Every treasure chest starts open.
    pub open_chests: bool,
    /// Timed input to play.
    pub script: Option<Script>,
    /// Folder to save rendered frames in.
    pub record: Option<PathBuf>,
    /// Save every n-th frame only (`--record-every`).
    pub record_every: Option<u32>,
    /// Play without the harp (`--no-music`).
    pub no_music: bool,
    /// Print the version line and exit (`--version`, `-V`).
    pub version: bool,
    /// The save folder chosen at start-up (WISH-081); set by the entry
    /// point, not by a flag.
    pub save_root: Option<SaveRoot>,
    /// Use only the generated textures (`--generated-textures`).
    pub generated_textures: bool,
    /// Graphics preset (`--quality`); `None` means the default.
    pub quality: Option<GraphicsQuality>,
    /// Hide the overlay of the playing game (`--no-hud`).
    pub no_hud: bool,
    /// Lift the offscreen frame cap and wait for the GPU every frame
    /// (`--uncapped`), so a timed run measures the GPU. In a window it
    /// changes nothing.
    pub uncapped: bool,
}

/// How a rendered run paces its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePacing {
    /// Least time between two frames of an offscreen run; `None` lets the
    /// next frame start at once.
    pub loop_wait: Option<Duration>,
    /// Block after each frame's submit until the GPU has drawn it.
    pub wait_for_gpu: bool,
}

/// What a held frame of the exit wait does before the next one (BUG-003,
/// [`LaunchOptions::held_frame_wait`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldFrameWait {
    /// Sleep this long.
    Pause(Duration),
    /// Sleep this long, then wake the window loop.
    WakeWindowLoop(Duration),
    /// Go on at once.
    Nothing,
}

impl LaunchOptions {
    /// True when the run is automated (screenshot, frame limit, autoplay,
    /// script or headless), so the game must not grab the mouse.
    pub fn is_automated(&self) -> bool {
        self.screenshot.is_some()
            || self.frames.is_some()
            || self.autoplay
            || self.headless
            || self.script.is_some()
    }

    /// True when the About page may start the system browser: a normal run
    /// in a window. Headless, offscreen and automated runs only write the
    /// address to standard output (WISH-028).
    pub fn opens_links(&self) -> bool {
        !(self.is_automated() || self.offscreen)
    }

    /// Where to save app frame `frame` of a recorded run, or `None` when
    /// the run does not record that frame. A run with `--frames N` counts
    /// the frames 1 to N; frame N is its last frame and is recorded like
    /// the others. The frames it runs after N while it waits to quit are
    /// not recorded (BUG-003).
    pub fn record_path(&self, frame: u32) -> Option<PathBuf> {
        let dir = self.record.as_ref()?;
        let every = self.record_every.unwrap_or(1);
        let drawn = self.frames.is_none_or(|n| frame <= n);
        (drawn && frame.is_multiple_of(every)).then(|| dir.join(format!("frame-{frame:06}.png")))
    }

    /// The save folder of this launch: the one chosen at start-up, else
    /// `--save-dir` or `saves` in the working directory, kept as given (an
    /// app built without the entry point, as in tests).
    pub fn resolved_save_root(&self) -> SaveRoot {
        self.save_root.clone().unwrap_or_else(|| {
            save_root(
                self.save_dir.as_deref(),
                None,
                Path::new(LOCAL_SAVES),
                |_| false,
                |_| false,
            )
        })
    }

    /// The graphics preset the app is built with: `--quality`, else
    /// [`GraphicsQuality::High`]. Without `--quality`, the profile's preset
    /// replaces it when the profile loads
    /// ([`crate::flow::open_start_screen`]), so the order is `--quality`,
    /// then the profile's preset, then `high` (WISH-084).
    pub fn graphics_quality(&self) -> GraphicsQuality {
        self.quality.unwrap_or_default()
    }

    /// How the run paces its frames: an offscreen run is capped at 60 per
    /// second without `--uncapped`; with it, no cap and a wait for the GPU
    /// after every frame. A window follows the screen's refresh rate, so
    /// there `--uncapped` changes nothing and nothing waits for the GPU; a
    /// headless run (never offscreen) has no GPU to wait for.
    pub fn frame_pacing(&self) -> FramePacing {
        FramePacing {
            loop_wait: (!self.uncapped).then(|| Duration::from_secs_f64(1.0 / 60.0)),
            wait_for_gpu: self.uncapped && self.offscreen,
        }
    }

    /// What a held frame of the exit wait (BUG-003) does before the next
    /// one. `window_loop`: a window loop runs the frames (a windowed run);
    /// `window_left`: a window is still open.
    ///
    /// - An uncapped `--offscreen` run has no frame cap, so it pauses a
    ///   sixtieth of a second: [`QUIT_WAIT_CAP`] frames still last about
    ///   ten seconds while shader pipelines compile.
    /// - A windowed run whose window is gone waits a sixtieth of a second
    ///   and wakes the window loop, which on Linux waits for a redraw of a
    ///   window that no longer exists.
    /// - Every other run does nothing: a capped offscreen run waits a
    ///   sixtieth anyway, an open window's redraws pace the frames, and a
    ///   headless run has no held frames.
    pub fn held_frame_wait(&self, window_loop: bool, window_left: bool) -> HeldFrameWait {
        let frame = Duration::from_secs_f64(1.0 / 60.0);
        if self.uncapped && self.offscreen {
            HeldFrameWait::Pause(frame)
        } else if window_loop && !window_left {
            HeldFrameWait::WakeWindowLoop(frame)
        } else {
            HeldFrameWait::Nothing
        }
    }

    /// The level to build at startup.
    pub fn selected_mission(&self) -> MissionId {
        self.mission.unwrap_or(MissionId::Tutorial)
    }

    /// The menu screen the game opens with: the main page for a normal
    /// launch, the one named by `--menu` otherwise. Automated runs and
    /// `--mission` start straight in the level.
    pub fn start_menu(&self) -> Option<MenuStart> {
        self.menu.or_else(|| {
            (!(self.is_automated() || self.mission.is_some())).then_some(MenuStart::Main)
        })
    }
}

/// Parses arguments (without the program name).
///
/// # Errors
///
/// Returns a readable message for an unknown flag, a missing value, a
/// value that is not a number, an unknown mission, weapon or pose, a pose
/// that does not fit the weapon (or no weapon), `--headless` combined
/// with a flag that needs the renderer, or a script with `exit` combined
/// with `--autoplay`.
pub fn parse<I>(args: I) -> Result<LaunchOptions, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut options = LaunchOptions::default();
    let mut iter = args.into_iter().peekable();
    while let Some(arg) = iter.next() {
        let flag = arg.to_string_lossy().into_owned();
        // The next word, unless it is a flag itself.
        let mut value = || {
            iter.next_if(|next| !next.to_string_lossy().starts_with("--"))
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--screenshot" => options.screenshot = Some(PathBuf::from(value()?)),
            "--frames" => {
                let raw = value()?;
                let text = raw.to_string_lossy();
                let n: u32 = text
                    .trim()
                    .parse()
                    .map_err(|_| format!("--frames expects a whole number, got {text:?}"))?;
                options.frames = Some(n);
            }
            "--spawn" => options.spawn = Some(parse_spawn(&value()?.to_string_lossy())?),
            "--offscreen" => options.offscreen = true,
            "--save-dir" => options.save_dir = Some(PathBuf::from(value()?)),
            "--autoplay" => options.autoplay = true,
            "--version" | "-V" => options.version = true,
            "--headless" => options.headless = true,
            "--open-chests" => options.open_chests = true,
            "--no-music" => options.no_music = true,
            "--generated-textures" => options.generated_textures = true,
            "--menu" => {
                let page = match iter.peek().map(|a| a.to_string_lossy().into_owned()) {
                    Some(next) if !next.starts_with("--") => {
                        iter.next();
                        next.parse()?
                    }
                    _ => MenuStart::Main,
                };
                options.menu = Some(page);
            }
            "--mission" => {
                let raw = value()?;
                let text = raw.to_string_lossy();
                let id: MissionId = text.parse().map_err(|e| format!("--mission: {e}"))?;
                options.mission = Some(id);
            }
            "--script" => options.script = Some(read_script(&PathBuf::from(value()?))?),
            "--record" => options.record = Some(PathBuf::from(value()?)),
            "--record-every" => {
                let raw = value()?;
                let text = raw.to_string_lossy();
                let n = text
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| {
                        format!("--record-every expects a whole number of at least 1, got {text:?}")
                    })?;
                options.record_every = Some(n);
            }
            "--equip" => options.equip = Some(parse_equip(&value()?.to_string_lossy())?),
            "--pose" => options.pose = Some(parse_pose(&value()?.to_string_lossy())?),
            "--quality" => {
                let text = value()?.to_string_lossy().into_owned();
                let quality: GraphicsQuality =
                    text.parse().map_err(|e| format!("--quality: {e}"))?;
                options.quality = Some(quality);
            }
            "--no-hud" => options.no_hud = true,
            "--uncapped" => options.uncapped = true,
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if options.headless
        && (options.offscreen
            || options.screenshot.is_some()
            || options.record.is_some()
            || options.quality.is_some()
            || options.no_hud)
    {
        return Err(
            "--headless cannot render: drop --screenshot, --offscreen, --record, --quality and --no-hud"
                .to_string(),
        );
    }
    if options.record_every.is_some() && options.record.is_none() {
        return Err("--record-every needs --record".to_string());
    }
    if options.uncapped && options.screenshot.is_some() {
        // The screenshot hold would spend its frames uncapped and put them
        // into the `render:` line (WISH-083).
        return Err("--uncapped is for timed runs: drop --screenshot".to_string());
    }
    let exits = |s: &Script| s.commands.iter().any(|c| c.step == Step::Exit);
    if options.autoplay && options.script.as_ref().is_some_and(exits) {
        // The exit code of an autoplay run is the scripted player's verdict.
        return Err(
            "--script: exit cannot be used with --autoplay, which ends the run itself".to_string(),
        );
    }
    check_pose(options.equip, options.pose)?;
    Ok(options)
}

/// Creates the `--record` folder, so a folder that cannot be made fails
/// the run at the start instead of showing up later as missing frames.
///
/// # Errors
///
/// A message naming the folder and the reason it cannot be created.
pub fn prepare_record_dir(options: &LaunchOptions) -> Result<(), String> {
    let Some(dir) = &options.record else {
        return Ok(());
    };
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "--record: cannot create {:?}: {e}",
            dir.display().to_string()
        )
    })
}

/// Reads and parses the input script at `path`.
///
/// # Errors
///
/// A message naming the file when it cannot be read as UTF-8 text, or the
/// script's first bad line.
pub fn read_script(path: &std::path::Path) -> Result<Script, String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "--script: cannot read {:?}: {e}",
            path.display().to_string()
        )
    })?;
    parse_script(&text).map_err(|e| format!("--script {:?}: {e}", path.display().to_string()))
}

/// Parses a weapon name for `--equip`.
///
/// # Errors
///
/// Returns a message naming the accepted weapons for anything else.
pub fn parse_equip(text: &str) -> Result<Equip, String> {
    match text {
        "bow" => Ok(Equip::Bow),
        "sword" => Ok(Equip::Sword),
        "blackjack" => Ok(Equip::Blackjack),
        _ => Err(format!(
            "--equip: unknown weapon {text:?} (expected bow, sword or blackjack)"
        )),
    }
}

/// Parses a pose name for `--pose`.
///
/// # Errors
///
/// Returns a message naming the accepted poses for anything else.
pub fn parse_pose(text: &str) -> Result<Pose, String> {
    match text {
        "rest" => Ok(Pose::Rest),
        "windup" => Ok(Pose::Windup),
        "swing" => Ok(Pose::Swing),
        "thrust" => Ok(Pose::Thrust),
        "halfdraw" => Ok(Pose::HalfDraw),
        "draw" => Ok(Pose::Draw),
        _ => [false, true]
            .into_iter()
            .flat_map(|from_right| CutAt::ALL.map(|at| Pose::Cut { from_right, at }))
            .find(|pose| pose.name() == text)
            .ok_or_else(|| {
                format!(
                    "--pose: unknown pose {text:?} (expected rest, windup, swing, thrust, \
                     cut-left-0 to cut-right-100, halfdraw or draw)"
                )
            }),
    }
}

/// Checks that a pinned pose fits the weapon in hand.
///
/// # Errors
///
/// A pose needs `--equip`; only the bow draws, only the sword and the
/// blackjack wind up and swing, and only the sword thrusts and holds a
/// moment of a cut.
pub fn check_pose(equip: Option<Equip>, pose: Option<Pose>) -> Result<(), String> {
    match (equip, pose) {
        (None, Some(_)) => Err("--pose needs --equip".to_string()),
        (Some(Equip::Bow), Some(p @ (Pose::Swing | Pose::Windup))) => Err(format!(
            "--pose {} needs --equip sword or blackjack",
            p.name()
        )),
        (Some(Equip::Bow | Equip::Blackjack), Some(p @ (Pose::Thrust | Pose::Cut { .. }))) => {
            Err(format!("--pose {} needs --equip sword", p.name()))
        }
        (Some(Equip::Sword | Equip::Blackjack), Some(p @ (Pose::HalfDraw | Pose::Draw))) => {
            Err(format!("--pose {} needs --equip bow", p.name()))
        }
        _ => Ok(()),
    }
}

/// Parses `x,y,z,yaw_degrees[,pitch_degrees]` into a feet position, a yaw
/// and a pitch in radians. Without a pitch the view is level.
///
/// # Errors
///
/// Returns a message unless the text holds four or five finite numbers.
pub fn parse_spawn(text: &str) -> Result<(Vec3, f32, f32), String> {
    let parts: Vec<f32> = text
        .split(',')
        .map(|p| p.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("--spawn expects x,y,z,yaw[,pitch] numbers, got {text:?}"))?;
    if !parts.iter().all(|v| v.is_finite()) {
        return Err(format!(
            "--spawn expects four or five finite numbers, got {text:?}"
        ));
    }
    match *parts.as_slice() {
        [x, y, z, yaw] => Ok((Vec3::new(x, y, z), yaw.to_radians(), 0.0)),
        [x, y, z, yaw, pitch] => Ok((Vec3::new(x, y, z), yaw.to_radians(), pitch.to_radians())),
        _ => Err(format!(
            "--spawn expects four or five finite numbers, got {text:?}"
        )),
    }
}

/// What the capture driver should do on a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureAction {
    /// Keep running.
    Continue,
    /// Ask the renderer for a screenshot now.
    RequestScreenshot,
    /// Quit successfully.
    Exit,
    /// Quit with an error: the screenshot never arrived.
    Fail,
}

/// Progress of an automated run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CaptureProgress {
    /// Frame on which a screenshot was requested.
    pub requested_at: Option<u32>,
    /// The screenshot file has been written.
    pub saved: bool,
    /// How the autoplay run ended: `Some(true)` complete, `Some(false)` failed.
    pub finished: Option<bool>,
}

/// The one-line result of an autoplay run that `--frames` stopped before
/// the scripted player finished.
pub fn cut_short_line(frame: u32) -> String {
    format!("autoplay: FAILED | stopped by --frames after {frame} frames")
}

/// Decides the capture action for app frame `frame` (the frame count, 1
/// on the first frame, so `--frames N` ends on frame N).
///
/// With `--autoplay` the run waits for the scripted player: a failure fails
/// the run, success takes the screenshot (if asked for) and exits. A frame
/// limit reached before the end counts as a timeout.
pub fn capture_action(
    options: &LaunchOptions,
    progress: CaptureProgress,
    frame: u32,
) -> CaptureAction {
    if options.autoplay {
        return match progress.finished {
            None => match options.frames {
                Some(n) if frame >= n => CaptureAction::Fail,
                _ => CaptureAction::Continue,
            },
            Some(false) => CaptureAction::Fail,
            Some(true) if options.screenshot.is_none() || progress.saved => CaptureAction::Exit,
            Some(true) => match progress.requested_at {
                None => CaptureAction::RequestScreenshot,
                Some(at) if frame >= at + SCREENSHOT_TIMEOUT => CaptureAction::Fail,
                Some(_) => CaptureAction::Continue,
            },
        };
    }
    if options.screenshot.is_some() {
        if progress.saved {
            return CaptureAction::Exit;
        }
        return match progress.requested_at {
            None if frame >= SCREENSHOT_FRAME => CaptureAction::RequestScreenshot,
            Some(at) if frame >= at + SCREENSHOT_TIMEOUT => CaptureAction::Fail,
            _ => CaptureAction::Continue,
        };
    }
    match options.frames {
        Some(n) if frame >= n => CaptureAction::Exit,
        _ => CaptureAction::Continue,
    }
}

/// Uncounted frames any quit waits at most (BUG-003): an automated run, an
/// offscreen run and a player's quit alike. That is ten seconds at 60
/// frames per second; while the first shader pipelines build, frames come
/// slower. A player who quits in the first seconds after a cold start waits
/// as long as the pipelines need, because quitting before they are built can
/// crash the game (BUG-004).
pub const QUIT_WAIT_CAP: u32 = 600;

/// Whether a picture asked for on app frame `asked` still holds the exit
/// on frame `frame` (BUG-003). `at_window` says the picture is of a window,
/// `window_left` that the app still has one. A picture that can no longer
/// arrive does not hold it: one older than [`SCREENSHOT_TIMEOUT`] (the run
/// has given up on it), or one of a window when none is left (Bevy skips it).
pub fn picture_pending(asked: u32, frame: u32, at_window: bool, window_left: bool) -> bool {
    (window_left || !at_window) && frame < asked.saturating_add(SCREENSHOT_TIMEOUT)
}

/// What the render world saw last: the frame it drew and how many shader
/// pipelines were still waiting to be built after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineReading {
    /// The frame count the render world drew (the main world's count).
    pub render_frame: u32,
    /// Pipelines still queued or compiling.
    pub waiting: usize,
}

impl PipelineReading {
    /// The value before the render world has drawn a frame.
    pub const START: Self = Self {
        render_frame: 0,
        waiting: usize::MAX,
    };
}

impl Default for PipelineReading {
    fn default() -> Self {
        Self::START
    }
}

/// How far the wait before the exit got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuitWait {
    /// The frame count on which the run was told to quit (the last counted frame).
    pub last_counted: u32,
    /// Uncounted frames run since then.
    pub waited: u32,
    /// The render frame of the last reading that counted.
    pub last_render_frame_seen: Option<u32>,
    /// Readings in a row that showed no waiting pipeline.
    pub zeros_in_a_row: u32,
}

impl QuitWait {
    /// The wait of a run told to quit on frame count `frame`.
    pub fn new(frame: u32) -> Self {
        Self {
            last_counted: frame,
            ..Self::default()
        }
    }
}

/// The stderr line of the exit wait, printed once when it ends. A run
/// without a renderer does not wait and prints nothing.
pub fn quit_wait_line(
    has_renderer: bool,
    step: QuitStep,
    wait: QuitWait,
    reading: PipelineReading,
    pending_pictures: usize,
    took: std::time::Duration,
) -> Option<String> {
    if !has_renderer {
        return None;
    }
    let tail = format!(
        "{} uncounted frames, {:.2} s",
        wait.waited,
        took.as_secs_f64()
    );
    match step {
        QuitStep::Continue => None,
        QuitStep::Exit => Some(format!("quit wait: {tail}")),
        QuitStep::CapReached => {
            let pipelines = if reading == PipelineReading::START {
                "no reading from the renderer".to_string()
            } else {
                format!("{} pipelines waiting", reading.waiting)
            };
            Some(format!(
                "quit wait: cap reached, {pipelines}, {pending_pictures} pictures pending, {tail}"
            ))
        }
    }
}

/// The exit code a held quit ends with: the first error asked for wins
/// over success, so a failed run cannot end with 0.
pub fn merge_exit(held: Option<AppExit>, new: AppExit) -> AppExit {
    match held {
        Some(first) if first.is_error() => first,
        _ => new,
    }
}

/// What the exit wait does on a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitStep {
    /// Run one more uncounted frame.
    Continue,
    /// Quit now: nothing is left to wait for.
    Exit,
    /// Quit now although something is still pending: the cap was reached.
    CapReached,
}

/// Decides whether a run that was told to quit may end on this frame
/// (BUG-003). Without a renderer it ends at once. With one it ends when two
/// readings from different render frames at or after the last counted
/// frame showed no waiting pipeline and no picture is pending; a reading
/// seen again counts once. After `cap` uncounted frames it ends anyway.
pub fn quit_wait_step(
    has_renderer: bool,
    wait: QuitWait,
    reading: PipelineReading,
    pending_pictures: usize,
    cap: u32,
) -> (QuitWait, QuitStep) {
    if !has_renderer {
        return (wait, QuitStep::Exit);
    }
    let mut next = wait;
    let counts = reading.render_frame >= wait.last_counted
        && wait.last_render_frame_seen != Some(reading.render_frame);
    if counts {
        next.last_render_frame_seen = Some(reading.render_frame);
        next.zeros_in_a_row = if reading.waiting == 0 {
            wait.zeros_in_a_row + 1
        } else {
            0
        };
    }
    if next.zeros_in_a_row >= 2 && pending_pictures == 0 {
        return (next, QuitStep::Exit);
    }
    if wait.waited >= cap {
        return (next, QuitStep::CapReached);
    }
    next.waited += 1;
    (next, QuitStep::Continue)
}

/// Uncounted frames a due screenshot waits at most for the renderer to
/// build its shader pipelines: ten seconds at 60 frames per second.
pub const SCREENSHOT_HOLD_CAP: u32 = 600;

/// What a due screenshot does on a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotHold {
    /// Wait: the renderer may still build pipelines, so the picture could
    /// come out black.
    Hold,
    /// Ask for the picture now.
    Take,
    /// Ask for it now although pipelines are still waiting: the cap was
    /// reached.
    TakeAtCap,
}

/// Decides whether a screenshot that came due on frame `wait.last_counted`
/// may be asked for now. It follows the rule of the held quit
/// ([`quit_wait_step`]): two readings from different render frames at or
/// after the due frame with no waiting pipeline, or [`SCREENSHOT_HOLD_CAP`]
/// frames. A run without a renderer never waits.
pub fn screenshot_hold_step(
    has_renderer: bool,
    wait: QuitWait,
    reading: PipelineReading,
) -> (QuitWait, ShotHold) {
    let (next, step) = quit_wait_step(has_renderer, wait, reading, 0, SCREENSHOT_HOLD_CAP);
    let hold = match step {
        QuitStep::Continue => ShotHold::Hold,
        QuitStep::Exit => ShotHold::Take,
        QuitStep::CapReached => ShotHold::TakeAtCap,
    };
    (next, hold)
}

/// The stderr line of a screenshot hold, printed once when the picture is
/// asked for. A run without a renderer prints nothing.
pub fn screenshot_hold_line(
    has_renderer: bool,
    step: ShotHold,
    wait: QuitWait,
    reading: PipelineReading,
) -> Option<String> {
    if !has_renderer {
        return None;
    }
    match step {
        ShotHold::Hold => None,
        ShotHold::Take => Some(format!("screenshot hold: {} frames", wait.waited)),
        ShotHold::TakeAtCap => {
            let pipelines = if reading == PipelineReading::START {
                "no reading from the renderer".to_string()
            } else {
                format!("{} pipelines waiting", reading.waiting)
            };
            Some(format!(
                "screenshot hold: cap reached, {pipelines}, {} frames",
                wait.waited
            ))
        }
    }
}

/// Writes `line` and a line break to `out`. A write that fails, for
/// example into a pipe whose reader is gone, is ignored: a message must
/// never stop the game.
pub fn write_line(mut out: impl Write, line: &str) {
    let _ = writeln!(out, "{line}");
}

/// Writes `line` to stderr with [`write_line`]. `eprintln!` would panic on
/// a closed stderr and end the game with exit code 101.
pub fn stderr_line(line: &str) {
    write_line(std::io::stderr().lock(), line);
}

/// Writes `line` to stdout with [`write_line`]. `println!` would panic on
/// a closed stdout and end the game with exit code 101.
pub fn stdout_line(line: &str) {
    write_line(std::io::stdout().lock(), line);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_save_root_keeps_the_save_dir_option_without_a_start_up_choice() {
        use crate::savegame::SaveRule;
        // Built without the entry point: --save-dir as given, not prepared.
        let o = parse(args(&["--save-dir", "/tmp/spür 🗝"])).unwrap();
        let root = o.resolved_save_root();
        assert_eq!(root.path, PathBuf::from("/tmp/spür 🗝"));
        assert_eq!(root.rule, SaveRule::Option);
        // No --save-dir: `saves`, as before WISH-081.
        let root = LaunchOptions::default().resolved_save_root();
        assert_eq!(root.path, PathBuf::from("saves"));
        assert_eq!(root.rule, SaveRule::Default);
        // The choice of the entry point wins.
        let chosen = SaveRoot {
            path: PathBuf::from("/data/rust_and_robbery/saves"),
            rule: SaveRule::Platform,
            note: "save folder (the platform data folder)".to_string(),
        };
        let o = LaunchOptions {
            save_root: Some(chosen.clone()),
            ..o
        };
        assert_eq!(o.resolved_save_root(), chosen);
    }

    #[test]
    fn a_picture_counts_as_pending_until_it_can_no_longer_arrive() {
        // Of an image: until the screenshot timeout has passed.
        assert!(picture_pending(10, 10, false, false));
        assert!(picture_pending(
            10,
            10 + SCREENSHOT_TIMEOUT - 1,
            false,
            false
        ));
        assert!(!picture_pending(10, 10 + SCREENSHOT_TIMEOUT, false, false));
        assert!(!picture_pending(u32::MAX, u32::MAX, false, false));
        // Of a window: the same while one is left, never once none is.
        assert!(picture_pending(10, 11, true, true));
        assert!(!picture_pending(10, 10 + SCREENSHOT_TIMEOUT, true, true));
        assert!(!picture_pending(10, 11, true, false));
    }

    #[test]
    fn no_arguments_is_an_interactive_run() {
        let o = parse(args(&[])).unwrap();
        assert_eq!(o, LaunchOptions::default());
        assert!(!o.is_automated());
        assert_eq!(o.resolved_save_root().path, PathBuf::from("saves"));
        assert_eq!(o.selected_mission(), MissionId::Tutorial);
    }

    #[test]
    fn the_menu_opens_for_normal_launches_and_on_request() {
        assert_eq!(
            parse(args(&[])).unwrap().start_menu(),
            Some(MenuStart::Main)
        );
        let o = parse(args(&["--menu"])).unwrap();
        assert_eq!(o.menu, Some(MenuStart::Main));
        for flags in [
            &["--mission", "mansion"][..],
            &["--autoplay"],
            &["--headless"],
            &["--frames", "3"],
            &["--screenshot", "a.png"],
        ] {
            let o = parse(args(flags)).unwrap();
            assert_eq!(o.start_menu(), None, "{flags:?}");
            let mut forced = flags.to_vec();
            forced.push("--menu");
            let o = parse(args(&forced)).unwrap();
            assert_eq!(o.start_menu(), Some(MenuStart::Main), "{flags:?}");
        }
        for (name, page) in [
            ("main", MenuStart::Main),
            ("jobs", MenuStart::Jobs),
            ("controls", MenuStart::Controls),
            ("graphics", MenuStart::Graphics),
            ("credits", MenuStart::Credits),
            ("about", MenuStart::About),
            ("briefing", MenuStart::Briefing),
            ("pause", MenuStart::Pause),
            ("journal", MenuStart::Journal),
        ] {
            let o = parse(args(&["--menu", name, "--frames", "2"])).unwrap();
            assert_eq!(o.start_menu(), Some(page));
            assert_eq!(o.frames, Some(2));
        }
        assert_eq!(MenuStart::default(), MenuStart::Main);
        assert_eq!(
            parse(args(&["--menu", "cellar"])),
            Err("--menu: unknown screen \"cellar\" (expected main, jobs, controls, graphics, credits, about, briefing, pause or journal)".to_string())
        );
    }

    #[test]
    fn only_a_normal_windowed_run_opens_the_browser() {
        assert!(parse(args(&[])).unwrap().opens_links());
        assert!(parse(args(&["--menu", "about"])).unwrap().opens_links());
        for flags in [
            &["--headless"][..],
            &["--offscreen"],
            &["--frames", "3"],
            &["--screenshot", "a.png"],
            &["--autoplay"],
        ] {
            assert!(!parse(args(flags)).unwrap().opens_links(), "{flags:?}");
        }
    }

    #[test]
    fn parses_the_mission() {
        for (text, id) in [
            ("tutorial", MissionId::Tutorial),
            ("mansion", MissionId::Mansion),
            ("warehouse", MissionId::Warehouse),
        ] {
            let o = parse(args(&["--mission", text])).unwrap();
            assert_eq!(o.mission, Some(id));
            assert_eq!(o.selected_mission(), id);
            assert!(!o.is_automated());
        }
        assert_eq!(
            parse(args(&["--mission"])),
            Err("--mission needs a value".to_string())
        );
        assert_eq!(
            parse(args(&["--mission", "Mansion"])),
            Err(
                "--mission: unknown mission \"Mansion\" (expected tutorial, mansion or warehouse)"
                    .to_string()
            )
        );
        assert_eq!(
            parse(args(&["--mission", "häuschen 🏠"])),
            Err(
                "--mission: unknown mission \"häuschen 🏠\" (expected tutorial, mansion or warehouse)"
                    .to_string()
            )
        );
    }

    #[test]
    fn parses_every_flag() {
        let o = parse(args(&[
            "--screenshot",
            "/tmp/shot ö 🗡.png",
            "--frames",
            " 12 ",
            "--spawn",
            "1, 2.5,-3,90",
            "--offscreen",
            "--save-dir",
            "/tmp/saves ü 🗝",
            "--autoplay",
            "--mission",
            "warehouse",
            "--open-chests",
        ]))
        .unwrap();
        assert!(o.open_chests);
        assert!(!parse(args(&["--autoplay"])).unwrap().open_chests);
        assert!(o.offscreen);
        assert!(o.autoplay);
        assert!(!o.headless);
        assert_eq!(o.resolved_save_root().path, PathBuf::from("/tmp/saves ü 🗝"));
        assert_eq!(o.selected_mission(), MissionId::Warehouse);
        assert_eq!(o.screenshot, Some(PathBuf::from("/tmp/shot ö 🗡.png")));
        assert_eq!(o.frames, Some(12));
        let (p, yaw, pitch) = o.spawn.unwrap();
        assert_eq!(p, Vec3::new(1.0, 2.5, -3.0));
        assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(pitch, 0.0);
        assert!(o.is_automated());
        assert!(parse(args(&["--frames", "3"])).unwrap().is_automated());
        assert!(parse(args(&["--autoplay"])).unwrap().is_automated());
        let headless = parse(args(&["--headless"])).unwrap();
        assert!(headless.headless);
        assert!(headless.is_automated());
        assert!(!parse(args(&["--save-dir", "x"])).unwrap().is_automated());
    }

    #[test]
    fn parses_the_graphics_quality() {
        assert_eq!(parse(args(&[])).unwrap().quality, None);
        for (text, quality) in [
            ("low", GraphicsQuality::Low),
            ("medium", GraphicsQuality::Medium),
            ("high", GraphicsQuality::High),
            ("ultra", GraphicsQuality::Ultra),
        ] {
            let o = parse(args(&["--quality", text, "--frames", "2"])).unwrap();
            assert_eq!(o.quality, Some(quality));
            assert_eq!(o.frames, Some(2));
            assert_eq!(o.graphics_quality(), quality);
        }
        assert_eq!(
            LaunchOptions::default().graphics_quality(),
            GraphicsQuality::High
        );
        assert_eq!(
            parse(args(&["--quality"])),
            Err("--quality needs a value".to_string())
        );
        assert_eq!(
            parse(args(&["--quality", "Ultra"])),
            Err(
                "--quality: unknown quality \"Ultra\" (expected low, medium, high or ultra)"
                    .to_string()
            )
        );
        assert_eq!(
            parse(args(&["--quality", "überhoch 🔥"])),
            Err(
                "--quality: unknown quality \"überhoch 🔥\" (expected low, medium, high or ultra)"
                    .to_string()
            )
        );
    }

    #[test]
    fn uncapped_lifts_the_frame_cap_and_waits_for_the_gpu() {
        let capped = FramePacing {
            loop_wait: Some(Duration::from_secs_f64(1.0 / 60.0)),
            wait_for_gpu: false,
        };
        // Without the option nothing changes: 60 frames per second at most.
        assert!(!LaunchOptions::default().uncapped);
        assert_eq!(LaunchOptions::default().frame_pacing(), capped);
        let o = parse(args(&["--offscreen", "--frames", "2"])).unwrap();
        assert!(!o.uncapped);
        assert_eq!(o.frame_pacing(), capped);
        // With it: no cap, and every frame waits for the GPU.
        let o = parse(args(&["--offscreen", "--uncapped", "--frames", "2"])).unwrap();
        assert!(o.uncapped);
        assert!(o.offscreen);
        assert_eq!(o.frames, Some(2));
        assert_eq!(
            o.frame_pacing(),
            FramePacing {
                loop_wait: None,
                wait_for_gpu: true,
            }
        );
        // A headless run draws nothing, so there is no GPU to wait for.
        let o = parse(args(&["--uncapped", "--headless", "--frames", "2"])).unwrap();
        assert!(o.uncapped);
        assert_eq!(
            o.frame_pacing(),
            FramePacing {
                loop_wait: None,
                wait_for_gpu: false,
            }
        );
    }

    #[test]
    fn uncapped_refuses_a_screenshot() {
        // A screenshot waits for the shaders with frames that an uncapped
        // run would spend in about a second, and those frames would go
        // into its `render:` line, so a timed run takes no picture.
        let message = Err("--uncapped is for timed runs: drop --screenshot".to_string());
        assert_eq!(
            parse(args(&[
                "--offscreen",
                "--uncapped",
                "--screenshot",
                "a.png"
            ])),
            message
        );
        assert_eq!(
            parse(args(&["--screenshot", "a.png", "--uncapped"])),
            message
        );
        // Each alone is fine, and a timed run may still record frames.
        assert!(parse(args(&["--offscreen", "--screenshot", "a.png"])).is_ok());
        let timed = [
            "--offscreen",
            "--uncapped",
            "--record",
            "clips",
            "--frames",
            "2",
        ];
        assert!(parse(args(&timed)).is_ok());
    }

    #[test]
    fn uncapped_waits_for_the_gpu_only_in_offscreen_runs() {
        // A window follows the screen's refresh rate, so `--uncapped`
        // changes nothing there: no frame cap to lift and no GPU wait.
        let windowed = parse(args(&["--uncapped", "--frames", "2"])).unwrap();
        assert!(windowed.uncapped);
        assert!(!windowed.offscreen);
        assert!(!windowed.frame_pacing().wait_for_gpu);
        let offscreen = parse(args(&["--uncapped", "--offscreen", "--frames", "2"])).unwrap();
        assert!(offscreen.frame_pacing().wait_for_gpu);
    }

    #[test]
    fn the_exit_wait_of_an_uncapped_offscreen_run_keeps_sixty_frames_a_second() {
        // Without a pause, an uncapped run would spin through the 600 frames
        // of QUIT_WAIT_CAP in well under ten seconds on a fast GPU and quit
        // while shader pipelines still compile (BUG-003).
        let sixtieth = Duration::from_secs_f64(1.0 / 60.0);
        let uncapped = parse(args(&["--offscreen", "--uncapped", "--frames", "1"])).unwrap();
        assert_eq!(
            uncapped.held_frame_wait(false, false),
            HeldFrameWait::Pause(sixtieth)
        );
        // The pause comes first, whatever the window loop reports.
        assert_eq!(
            uncapped.held_frame_wait(true, false),
            HeldFrameWait::Pause(sixtieth)
        );
        assert_eq!(
            uncapped.held_frame_wait(true, true),
            HeldFrameWait::Pause(sixtieth)
        );
        // A capped offscreen run already waits a sixtieth between frames.
        let capped = parse(args(&["--offscreen", "--frames", "1"])).unwrap();
        assert_eq!(capped.held_frame_wait(false, false), HeldFrameWait::Nothing);
        // A headless run has no renderer and quits without held frames.
        let headless = parse(args(&["--headless", "--uncapped", "--frames", "1"])).unwrap();
        assert_eq!(
            headless.held_frame_wait(false, false),
            HeldFrameWait::Nothing
        );
    }

    #[test]
    fn a_held_frame_wakes_the_window_loop_only_when_no_window_is_left() {
        let sixtieth = Duration::from_secs_f64(1.0 / 60.0);
        for flags in [&["--frames", "1"][..], &["--frames", "1", "--uncapped"][..]] {
            let windowed = parse(args(flags)).unwrap();
            // The window is gone: the loop would wait for a redraw that
            // never comes, so the held frame waits a frame's time and wakes it.
            assert_eq!(
                windowed.held_frame_wait(true, false),
                HeldFrameWait::WakeWindowLoop(sixtieth),
                "{flags:?}"
            );
            // A window is left: its redraws pace the held frames.
            assert_eq!(
                windowed.held_frame_wait(true, true),
                HeldFrameWait::Nothing,
                "{flags:?}"
            );
            // No window loop to wake.
            assert_eq!(
                windowed.held_frame_wait(false, false),
                HeldFrameWait::Nothing,
                "{flags:?}"
            );
        }
    }

    #[test]
    fn the_fps_clock_starts_after_the_warm_up_and_reports_only_drawn_runs() {
        assert!(!fps_clock_starts(0));
        assert!(!fps_clock_starts(FPS_WARMUP - 1));
        assert!(fps_clock_starts(FPS_WARMUP));
        assert!(!fps_clock_starts(FPS_WARMUP + 1));
        // A drawn run that outlived the warm-up reports the frames since.
        assert_eq!(
            fps_report(false, 600, Some(20.0)),
            Some("render: 540 frames after warm-up in 20.0 s, 27.0 FPS".to_string())
        );
        // It ended on the very frame the clock started.
        assert_eq!(
            fps_report(false, FPS_WARMUP, Some(0.0)),
            Some("render: too short to measure (0 frames after warm-up)".to_string())
        );
        // It ended before the warm-up: the clock never started.
        assert_eq!(fps_report(false, 30, None), None);
        // A headless run draws nothing, so it has no frame rate to report.
        assert_eq!(fps_report(true, 600, Some(20.0)), None);
        assert_eq!(fps_report(true, 30, None), None);
    }

    #[test]
    fn the_fps_line_reports_the_average_after_the_warm_up() {
        assert_eq!(FPS_WARMUP, 60);
        assert_eq!(
            fps_line(540, 20.0),
            "render: 540 frames after warm-up in 20.0 s, 27.0 FPS"
        );
        assert_eq!(
            fps_line(3, 0.5),
            "render: 3 frames after warm-up in 0.5 s, 6.0 FPS"
        );
        assert_eq!(
            fps_line(0, 0.0),
            "render: too short to measure (0 frames after warm-up)"
        );
        assert_eq!(
            fps_line(5, 0.0),
            "render: too short to measure (5 frames after warm-up)"
        );
    }

    #[test]
    fn headless_refuses_render_flags() {
        let message = Err(
            "--headless cannot render: drop --screenshot, --offscreen, --record, --quality and --no-hud"
                .to_string(),
        );
        assert_eq!(parse(args(&["--headless", "--offscreen"])), message);
        assert_eq!(
            parse(args(&["--screenshot", "a.png", "--headless"])),
            message
        );
        assert_eq!(parse(args(&["--headless", "--record", "clips"])), message);
        assert_eq!(parse(args(&["--headless", "--quality", "low"])), message);
        assert_eq!(parse(args(&["--quality", "ultra", "--headless"])), message);
        // A headless run draws nothing, so there is no overlay to hide.
        assert_eq!(parse(args(&["--headless", "--no-hud"])), message);
        assert_eq!(parse(args(&["--no-hud", "--headless"])), message);
        assert_eq!(
            parse(args(&["--save-dir"])),
            Err("--save-dir needs a value".to_string())
        );
    }

    #[test]
    fn no_hud_hides_the_overlay_in_any_rendered_run() {
        assert!(!LaunchOptions::default().no_hud);
        for extra in [
            &[][..],
            &["--offscreen", "--screenshot", "bild ü.png"][..],
            &["--offscreen", "--record", "clips", "--quality", "ultra"][..],
        ] {
            let mut all = vec!["--no-hud"];
            all.extend_from_slice(extra);
            let o = parse(args(&all)).unwrap();
            assert!(o.no_hud, "{all:?}");
        }
        let window = parse(args(&["--no-hud"])).unwrap();
        assert!(!window.is_automated(), "it is an option for players too");
        assert!(window.opens_links());
        assert!(!parse(args(&["--offscreen"])).unwrap().no_hud);
    }

    #[test]
    fn no_music_turns_the_harp_off() {
        let silent = parse(args(&["--no-music"])).unwrap();
        assert!(silent.no_music);
        assert!(!silent.is_automated(), "it is an option for players");
        assert!(!parse(args(&["--headless"])).unwrap().no_music);
    }

    #[test]
    fn a_flag_is_not_taken_as_the_value_of_the_flag_before_it() {
        for flag in [
            "--screenshot",
            "--frames",
            "--spawn",
            "--save-dir",
            "--mission",
            "--script",
            "--record",
            "--record-every",
            "--equip",
            "--pose",
            "--quality",
        ] {
            assert_eq!(
                parse(args(&[flag, "--offscreen"])),
                Err(format!("{flag} needs a value"))
            );
        }
        // One dash is fine: a negative position, or a name with a dash.
        let o = parse(args(&["--spawn", "-1,0,-2.5,90", "--save-dir", "-saves"])).unwrap();
        assert_eq!(o.spawn.unwrap().0, Vec3::new(-1.0, 0.0, -2.5));
        assert_eq!(o.resolved_save_root().path, PathBuf::from("-saves"));
    }

    #[test]
    fn usage_names_every_flag() {
        for flag in [
            "--screenshot",
            "--frames",
            "--spawn",
            "--offscreen",
            "--save-dir",
            "--autoplay",
            "--headless",
            "--mission",
            "--equip",
            "--pose",
            "--open-chests",
            "--menu",
            "--script",
            "--record",
            "--record-every",
            "--no-music",
            "--generated-textures",
            "--quality",
            "--no-hud",
            "--uncapped",
        ] {
            assert!(USAGE.contains(flag), "{flag}");
        }
        assert!(USAGE.contains(
            "[--quality low|medium|high|ultra] [--no-hud] [--uncapped] [--generated-textures] [--version]"
        ));
        assert!(USAGE.starts_with("usage: rust_and_robbery ["));
        assert!(!USAGE.contains('\n'));
    }

    #[test]
    fn parses_the_weapon_and_pose() {
        for (text, equip) in [
            ("bow", Equip::Bow),
            ("sword", Equip::Sword),
            ("blackjack", Equip::Blackjack),
        ] {
            let o = parse(args(&["--equip", text])).unwrap();
            assert_eq!(o.equip, Some(equip));
            assert_eq!(o.pose, None);
            assert!(!o.is_automated());
        }
        for (weapon, pose, expected) in [
            ("bow", "rest", Pose::Rest),
            ("bow", "halfdraw", Pose::HalfDraw),
            ("bow", "draw", Pose::Draw),
            ("sword", "rest", Pose::Rest),
            ("sword", "windup", Pose::Windup),
            ("sword", "swing", Pose::Swing),
            ("sword", "thrust", Pose::Thrust),
            ("blackjack", "windup", Pose::Windup),
            ("blackjack", "swing", Pose::Swing),
        ] {
            let o = parse(args(&["--pose", pose, "--equip", weapon])).unwrap();
            assert_eq!(o.pose, Some(expected), "{weapon} {pose}");
            assert_eq!(expected.name(), pose);
        }
        // A cut from either side at five moments of its fast arc.
        for (side, from_right) in [("left", false), ("right", true)] {
            for (percent, at) in [0, 25, 50, 75, 100].into_iter().zip(CutAt::ALL) {
                let name = format!("cut-{side}-{percent}");
                let o = parse(args(&["--equip", "sword", "--pose", &name])).unwrap();
                assert_eq!(o.pose, Some(Pose::Cut { from_right, at }), "{name}");
                assert_eq!(o.pose.unwrap().name(), name);
                assert!(
                    (at.phase() - f32::from(u8::try_from(percent).unwrap()) / 100.0).abs() < 1e-6
                );
            }
        }
    }

    #[test]
    fn rejects_unknown_weapons_and_poses() {
        assert_eq!(
            parse(args(&["--equip"])),
            Err("--equip needs a value".to_string())
        );
        assert_eq!(
            parse(args(&["--pose"])),
            Err("--pose needs a value".to_string())
        );
        assert_eq!(
            parse(args(&["--equip", "Bow"])),
            Err("--equip: unknown weapon \"Bow\" (expected bow, sword or blackjack)".to_string())
        );
        assert_eq!(
            parse(args(&["--equip", "bögen 🏹"])),
            Err(
                "--equip: unknown weapon \"bögen 🏹\" (expected bow, sword or blackjack)"
                    .to_string()
            )
        );
        assert_eq!(
            parse(args(&["--equip", "sword", "--pose", "schwüng 🗡"])),
            Err(
                "--pose: unknown pose \"schwüng 🗡\" (expected rest, windup, swing, thrust, \
                 cut-left-0 to cut-right-100, halfdraw or draw)"
                    .to_string()
            )
        );
        assert!(parse(args(&["--equip", "sword", "--pose", "cut-right-30"])).is_err());
    }

    #[test]
    fn rejects_poses_that_do_not_fit() {
        assert_eq!(
            parse(args(&["--pose", "rest"])),
            Err("--pose needs --equip".to_string())
        );
        for pose in ["swing", "windup"] {
            assert_eq!(
                parse(args(&["--equip", "bow", "--pose", pose])),
                Err(format!("--pose {pose} needs --equip sword or blackjack"))
            );
        }
        for weapon in ["bow", "blackjack"] {
            for pose in ["thrust", "cut-left-100"] {
                assert_eq!(
                    parse(args(&["--equip", weapon, "--pose", pose])),
                    Err(format!("--pose {pose} needs --equip sword"))
                );
            }
        }
        for weapon in ["sword", "blackjack"] {
            for pose in ["halfdraw", "draw"] {
                assert_eq!(
                    parse(args(&["--pose", pose, "--equip", weapon])),
                    Err(format!("--pose {pose} needs --equip bow"))
                );
            }
        }
        assert_eq!(check_pose(None, None), Ok(()));
        assert_eq!(check_pose(Some(Equip::Bow), None), Ok(()));
    }

    #[test]
    fn reports_bad_input() {
        assert_eq!(
            parse(args(&["--frames"])),
            Err("--frames needs a value".to_string())
        );
        assert_eq!(
            parse(args(&["--frames", "lots"])),
            Err("--frames expects a whole number, got \"lots\"".to_string())
        );
        assert_eq!(
            parse(args(&["--fly"])),
            Err("unknown argument \"--fly\"".to_string())
        );
        assert_eq!(
            parse(args(&["--spawn", "1,2,3"])),
            Err("--spawn expects four or five finite numbers, got \"1,2,3\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,3,4,5,6"),
            Err("--spawn expects four or five finite numbers, got \"1,2,3,4,5,6\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,x,4"),
            Err("--spawn expects x,y,z,yaw[,pitch] numbers, got \"1,2,x,4\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,inf,4"),
            Err("--spawn expects four or five finite numbers, got \"1,2,inf,4\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,3,4,NaN"),
            Err("--spawn expects four or five finite numbers, got \"1,2,3,4,NaN\"".to_string())
        );
    }

    #[test]
    fn spawn_takes_an_optional_pitch_in_degrees() {
        let (p, yaw, pitch) = parse_spawn("0, 0, 6, -35, 20").unwrap();
        assert_eq!(p, Vec3::new(0.0, 0.0, 6.0));
        assert!((yaw - (-35.0_f32).to_radians()).abs() < 1e-6);
        assert!((pitch - 20.0_f32.to_radians()).abs() < 1e-6);
        let (_, _, down) = parse_spawn("1,2,3,4,-12.5").unwrap();
        assert!((down - (-12.5_f32).to_radians()).abs() < 1e-6);
        let (_, _, level) = parse_spawn("1,2,3,4").unwrap();
        assert_eq!(level, 0.0);
        let o = parse(args(&["--spawn", "1,2,3,90,45"])).unwrap();
        assert!((o.spawn.unwrap().2 - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    }

    fn shot() -> LaunchOptions {
        LaunchOptions {
            screenshot: Some(PathBuf::from("a.png")),
            ..LaunchOptions::default()
        }
    }

    #[test]
    fn screenshot_runs_wait_request_and_exit() {
        let o = shot();
        let fresh = CaptureProgress::default();
        assert_eq!(capture_action(&o, fresh, 0), CaptureAction::Continue);
        assert_eq!(
            capture_action(&o, fresh, SCREENSHOT_FRAME - 1),
            CaptureAction::Continue
        );
        assert_eq!(
            capture_action(&o, fresh, SCREENSHOT_FRAME),
            CaptureAction::RequestScreenshot
        );
        let waiting = CaptureProgress {
            requested_at: Some(90),
            ..CaptureProgress::default()
        };
        assert_eq!(capture_action(&o, waiting, 91), CaptureAction::Continue);
        assert_eq!(
            capture_action(&o, waiting, 90 + SCREENSHOT_TIMEOUT - 1),
            CaptureAction::Continue
        );
        assert_eq!(
            capture_action(&o, waiting, 90 + SCREENSHOT_TIMEOUT),
            CaptureAction::Fail
        );
        let done = CaptureProgress {
            requested_at: Some(90),
            saved: true,
            finished: None,
        };
        assert_eq!(capture_action(&o, done, 92), CaptureAction::Exit);
    }

    #[test]
    fn autoplay_runs_wait_for_the_bot() {
        let o = LaunchOptions {
            autoplay: true,
            ..LaunchOptions::default()
        };
        let p = CaptureProgress::default();
        assert_eq!(capture_action(&o, p, 1_000_000), CaptureAction::Continue);
        let won = CaptureProgress {
            finished: Some(true),
            ..p
        };
        let lost = CaptureProgress {
            finished: Some(false),
            ..p
        };
        assert_eq!(capture_action(&o, won, 5), CaptureAction::Exit);
        assert_eq!(capture_action(&o, lost, 5), CaptureAction::Fail);
        let limited = LaunchOptions {
            frames: Some(10),
            ..o.clone()
        };
        assert_eq!(capture_action(&limited, p, 9), CaptureAction::Continue);
        assert_eq!(capture_action(&limited, p, 10), CaptureAction::Fail);
        assert_eq!(capture_action(&limited, won, 10), CaptureAction::Exit);
    }

    #[test]
    fn a_cut_short_run_says_so() {
        assert_eq!(
            cut_short_line(600),
            "autoplay: FAILED | stopped by --frames after 600 frames"
        );
    }

    #[test]
    fn autoplay_screenshot_is_taken_at_the_end() {
        let o = LaunchOptions {
            autoplay: true,
            ..shot()
        };
        let playing = CaptureProgress::default();
        assert_eq!(capture_action(&o, playing, 500), CaptureAction::Continue);
        let won = CaptureProgress {
            finished: Some(true),
            ..playing
        };
        assert_eq!(
            capture_action(&o, won, 500),
            CaptureAction::RequestScreenshot
        );
        let waiting = CaptureProgress {
            requested_at: Some(500),
            ..won
        };
        assert_eq!(capture_action(&o, waiting, 501), CaptureAction::Continue);
        assert_eq!(
            capture_action(&o, waiting, 500 + SCREENSHOT_TIMEOUT - 1),
            CaptureAction::Continue
        );
        assert_eq!(
            capture_action(&o, waiting, 500 + SCREENSHOT_TIMEOUT),
            CaptureAction::Fail
        );
        let saved = CaptureProgress {
            saved: true,
            ..waiting
        };
        assert_eq!(capture_action(&o, saved, 502), CaptureAction::Exit);
    }

    #[test]
    fn frame_limited_and_interactive_runs() {
        let o = LaunchOptions {
            frames: Some(5),
            ..LaunchOptions::default()
        };
        let p = CaptureProgress::default();
        assert_eq!(capture_action(&o, p, 4), CaptureAction::Continue);
        assert_eq!(capture_action(&o, p, 5), CaptureAction::Exit);
        let free = LaunchOptions::default();
        assert_eq!(capture_action(&free, p, 1_000_000), CaptureAction::Continue);
    }

    fn script_file(text: &str) -> PathBuf {
        let dir = crate::testing::temp_save_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("script ü 🗝.txt");
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn reads_the_script_file() {
        let path = script_file("# hi\n3 menu confirm\n9 exit\n");
        let o = parse(vec![
            OsString::from("--script"),
            path.clone().into_os_string(),
        ])
        .unwrap();
        let script = o.script.clone().unwrap();
        assert_eq!(script.commands.len(), 2);
        assert_eq!(script.commands[1].frame, 9);
        assert!(o.is_automated());
        assert_eq!(o.start_menu(), None);
        let menu = parse(vec![
            OsString::from("--menu"),
            OsString::from("--script"),
            path.clone().into_os_string(),
        ])
        .unwrap();
        assert_eq!(menu.start_menu(), Some(MenuStart::Main));
        assert_eq!(menu.script, Some(script));
        assert_eq!(
            parse(args(&["--script"])),
            Err("--script needs a value".to_string())
        );
    }

    #[test]
    fn autoplay_refuses_a_script_that_exits() {
        let with = |text: &str, extra: &[&str]| {
            let mut list = vec![
                OsString::from("--script"),
                script_file(text).into_os_string(),
            ];
            list.extend(extra.iter().map(OsString::from));
            parse(list)
        };
        assert_eq!(
            with("3 menu confirm\n9 exit\n", &["--autoplay"]),
            Err(
                "--script: exit cannot be used with --autoplay, which ends the run itself"
                    .to_string()
            )
        );
        assert!(with("3 menu confirm\n9 exit\n", &[]).is_ok());
        assert!(with("3 menu confirm\n", &["--autoplay"]).is_ok());
    }

    #[test]
    fn a_bad_script_names_the_file_and_the_line() {
        let path = script_file("1 press fly");
        let shown = format!("{:?}", path.display().to_string());
        assert_eq!(
            parse(vec![
                OsString::from("--script"),
                path.clone().into_os_string()
            ]),
            Err(format!("--script {shown}: line 1: unknown action \"fly\""))
        );
        let missing = path.with_file_name("nicht da 🙈.txt");
        let err = read_script(&missing).unwrap_err();
        let shown = format!("{:?}", missing.display().to_string());
        assert!(
            err.starts_with(&format!("--script: cannot read {shown}: ")),
            "{err}"
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_record_folder_is_made_or_the_run_fails() {
        let root = crate::testing::temp_save_dir();
        let dir = root.join("clips ü 🎞");
        let mut o = LaunchOptions::default();
        assert_eq!(prepare_record_dir(&o), Ok(()));
        o.record = Some(dir.clone());
        assert_eq!(prepare_record_dir(&o), Ok(()));
        assert!(dir.is_dir());
        let file = root.join("plain.txt");
        std::fs::write(&file, "x").unwrap();
        let blocked = file.join("frames");
        o.record = Some(blocked.clone());
        let err = prepare_record_dir(&o).unwrap_err();
        let shown = format!("{:?}", blocked.display().to_string());
        assert!(
            err.starts_with(&format!("--record: cannot create {shown}: ")),
            "{err}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_generated_textures_flag_switches_back() {
        let o = parse(args(&["--generated-textures", "--frames", "3"])).unwrap();
        assert!(o.generated_textures);
        assert_eq!(o.frames, Some(3));
        assert!(!parse(args(&[])).unwrap().generated_textures);
        assert!(USAGE.contains("[--generated-textures]"), "{USAGE}");
    }

    #[test]
    fn version_flags_ask_for_the_version_line() {
        for flag in ["--version", "-V"] {
            let o = parse(args(&[flag])).unwrap();
            assert!(o.version, "{flag}");
            assert!(!o.is_automated());
        }
        let o = parse(args(&["--save-dir", "spür 🗝", "-V"])).unwrap();
        assert!(o.version);
        assert!(!parse(args(&[])).unwrap().version);
        assert!(USAGE.contains("[--version]"), "{USAGE}");
        assert_eq!(
            parse(args(&["-v"])),
            Err("unknown argument \"-v\"".to_string())
        );
    }

    #[test]
    fn records_every_nth_frame() {
        let o = parse(args(&["--record", "clips ö", "--record-every", " 6 "])).unwrap();
        assert_eq!(o.record, Some(PathBuf::from("clips ö")));
        assert_eq!(o.record_every, Some(6));
        assert!(!o.is_automated());
        assert_eq!(
            o.record_path(12),
            Some(PathBuf::from("clips ö").join("frame-000012.png"))
        );
        assert_eq!(
            o.record_path(0),
            Some(PathBuf::from("clips ö/frame-000000.png"))
        );
        assert_eq!(o.record_path(13), None);
        let every = parse(args(&["--record", "c"])).unwrap();
        assert_eq!(every.record_every, None);
        assert_eq!(
            every.record_path(7),
            Some(PathBuf::from("c/frame-000007.png"))
        );
        assert_eq!(
            every.record_path(1_234_567),
            Some(PathBuf::from("c/frame-1234567.png"))
        );
        assert_eq!(LaunchOptions::default().record_path(0), None);
    }

    #[test]
    fn rejects_bad_recording_flags() {
        for bad in ["0", "-2", "oft", "sechs 6️⃣"] {
            assert_eq!(
                parse(args(&["--record", "c", "--record-every", bad])),
                Err(format!(
                    "--record-every expects a whole number of at least 1, got {bad:?}"
                ))
            );
        }
        assert_eq!(
            parse(args(&["--record-every", "6"])),
            Err("--record-every needs --record".to_string())
        );
        assert_eq!(
            parse(args(&["--record"])),
            Err("--record needs a value".to_string())
        );
    }
    /// A reading of render frame `frame` with `waiting` pipelines.
    fn seen(frame: u32, waiting: usize) -> PipelineReading {
        PipelineReading {
            render_frame: frame,
            waiting,
        }
    }

    /// Runs the wait of a run told to quit on frame 30 over `readings`,
    /// one per frame, with no picture pending; returns every step.
    fn steps(readings: &[PipelineReading]) -> Vec<QuitStep> {
        let mut wait = QuitWait::new(30);
        readings
            .iter()
            .map(|r| {
                let (next, step) = quit_wait_step(true, wait, *r, 0, QUIT_WAIT_CAP);
                wait = next;
                step
            })
            .collect()
    }

    #[test]
    fn without_a_renderer_the_run_quits_at_once() {
        let wait = QuitWait::new(30);
        assert_eq!(
            quit_wait_step(false, wait, PipelineReading::START, 3, QUIT_WAIT_CAP),
            (wait, QuitStep::Exit)
        );
    }

    #[test]
    fn the_start_value_is_no_reading() {
        assert_eq!(PipelineReading::default(), seen(0, usize::MAX));
        let (wait, step) = quit_wait_step(
            true,
            QuitWait::new(1),
            PipelineReading::START,
            0,
            QUIT_WAIT_CAP,
        );
        assert_eq!(step, QuitStep::Continue);
        assert_eq!(wait.zeros_in_a_row, 0);
        assert_eq!(wait.waited, 1);
    }

    #[test]
    fn one_zero_is_not_enough_two_from_two_frames_are() {
        assert_eq!(
            steps(&[seen(30, 0), seen(31, 0)]),
            vec![QuitStep::Continue, QuitStep::Exit]
        );
        // Render frames may be skipped between readings.
        assert_eq!(
            steps(&[seen(31, 0), seen(33, 0)]),
            vec![QuitStep::Continue, QuitStep::Exit]
        );
    }

    #[test]
    fn the_same_reading_seen_twice_counts_once() {
        assert_eq!(
            steps(&[seen(30, 0), seen(30, 0), seen(30, 0), seen(31, 0)]),
            vec![
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Exit
            ]
        );
    }

    #[test]
    fn readings_from_before_the_last_counted_frame_do_not_count() {
        assert_eq!(
            steps(&[seen(28, 0), seen(29, 0), seen(30, 0), seen(31, 0)]),
            vec![
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Exit
            ]
        );
    }

    #[test]
    fn a_waiting_pipeline_starts_the_count_again() {
        assert_eq!(
            steps(&[seen(30, 0), seen(31, 2), seen(32, 0), seen(33, 0)]),
            vec![
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Continue,
                QuitStep::Exit
            ]
        );
    }

    #[test]
    fn a_pending_picture_holds_the_exit() {
        let ready = QuitWait {
            last_counted: 30,
            waited: 2,
            last_render_frame_seen: Some(31),
            zeros_in_a_row: 2,
        };
        let (wait, step) = quit_wait_step(true, ready, seen(31, 0), 1, QUIT_WAIT_CAP);
        assert_eq!(step, QuitStep::Continue);
        assert_eq!(wait.waited, 3);
        assert_eq!(wait.zeros_in_a_row, 2);
        assert_eq!(
            quit_wait_step(true, wait, seen(32, 0), 0, QUIT_WAIT_CAP),
            (
                QuitWait {
                    waited: 3,
                    last_render_frame_seen: Some(32),
                    zeros_in_a_row: 3,
                    ..ready
                },
                QuitStep::Exit
            )
        );
    }

    #[test]
    fn the_cap_ends_the_wait() {
        let long = QuitWait {
            waited: QUIT_WAIT_CAP - 1,
            ..QuitWait::new(30)
        };
        let (wait, step) = quit_wait_step(true, long, seen(40, 1), 0, QUIT_WAIT_CAP);
        assert_eq!((wait.waited, step), (QUIT_WAIT_CAP, QuitStep::Continue));
        let (last, step) = quit_wait_step(true, wait, seen(41, 1), 0, QUIT_WAIT_CAP);
        assert_eq!((last.waited, step), (QUIT_WAIT_CAP, QuitStep::CapReached));
        // A pending picture alone also runs into the cap.
        let ready = QuitWait {
            zeros_in_a_row: 2,
            last_render_frame_seen: Some(41),
            ..wait
        };
        assert_eq!(
            quit_wait_step(true, ready, seen(41, 0), 1, QUIT_WAIT_CAP).1,
            QuitStep::CapReached
        );
        // Everything done on the cap frame: the run quits cleanly.
        assert_eq!(
            quit_wait_step(true, ready, seen(41, 0), 0, QUIT_WAIT_CAP).1,
            QuitStep::Exit
        );
        // One cap for every quit (BUG-004).
        assert_eq!(QUIT_WAIT_CAP, 600);
    }
    #[test]
    fn a_frame_limited_run_records_only_its_own_frames() {
        // --frames 150 counts the frames 1 to 150; 150 is its last frame.
        let o = parse(args(&[
            "--offscreen",
            "--frames",
            "150",
            "--record",
            "r",
            "--record-every",
            "30",
        ]))
        .unwrap();
        assert_eq!(
            o.record_path(120),
            Some(PathBuf::from("r/frame-000120.png"))
        );
        assert_eq!(o.record_path(149), None);
        assert_eq!(
            o.record_path(150),
            Some(PathBuf::from("r/frame-000150.png"))
        );
        assert_eq!(o.record_path(180), None);
        let every = parse(args(&["--frames", "5", "--record", "r"])).unwrap();
        assert_eq!(
            every.record_path(5),
            Some(PathBuf::from("r/frame-000005.png"))
        );
        assert_eq!(every.record_path(6), None);
    }

    #[test]
    fn the_wait_prints_one_line_when_it_ends() {
        let took = std::time::Duration::from_millis(1234);
        let wait = QuitWait {
            waited: 42,
            ..QuitWait::new(30)
        };
        assert_eq!(
            quit_wait_line(true, QuitStep::Exit, wait, seen(71, 0), 0, took),
            Some("quit wait: 42 uncounted frames, 1.23 s".to_string())
        );
        assert_eq!(
            quit_wait_line(true, QuitStep::CapReached, wait, seen(71, 3), 1, took),
            Some(
                "quit wait: cap reached, 3 pipelines waiting, 1 pictures pending, 42 uncounted frames, 1.23 s"
                    .to_string()
            )
        );
        assert_eq!(
            quit_wait_line(
                true,
                QuitStep::CapReached,
                wait,
                PipelineReading::START,
                0,
                took
            ),
            Some(
                "quit wait: cap reached, no reading from the renderer, 0 pictures pending, 42 uncounted frames, 1.23 s"
                    .to_string()
            )
        );
        assert_eq!(
            quit_wait_line(true, QuitStep::Continue, wait, seen(71, 0), 0, took),
            None
        );
        assert_eq!(
            quit_wait_line(false, QuitStep::Exit, wait, seen(71, 0), 0, took),
            None
        );
    }

    #[test]
    fn a_held_quit_keeps_the_first_error() {
        let failed = AppExit::error();
        let other = AppExit::from_code(7);
        assert_eq!(merge_exit(None, AppExit::Success), AppExit::Success);
        assert_eq!(merge_exit(None, failed.clone()), failed);
        assert_eq!(merge_exit(Some(AppExit::Success), failed.clone()), failed);
        assert_eq!(merge_exit(Some(failed.clone()), AppExit::Success), failed);
        assert_eq!(merge_exit(Some(failed.clone()), other), failed);
        assert_eq!(
            merge_exit(Some(AppExit::Success), AppExit::Success),
            AppExit::Success
        );
    }

    #[test]
    fn a_due_screenshot_waits_for_two_quiet_readings() {
        let due = QuitWait::new(90);
        // No reading yet: hold, and count the frame.
        let (wait, step) = screenshot_hold_step(true, due, PipelineReading::START);
        assert_eq!(step, ShotHold::Hold);
        assert_eq!(wait.waited, 1);
        // A reading from before the due frame does not count.
        let (wait, step) = screenshot_hold_step(true, wait, seen(89, 0));
        assert_eq!(step, ShotHold::Hold);
        assert_eq!(wait.zeros_in_a_row, 0);
        // One quiet reading is not enough; the same render frame again
        // counts once; a busy reading starts again.
        let (wait, step) = screenshot_hold_step(true, wait, seen(90, 0));
        assert_eq!((step, wait.zeros_in_a_row), (ShotHold::Hold, 1));
        let (wait, step) = screenshot_hold_step(true, wait, seen(90, 0));
        assert_eq!((step, wait.zeros_in_a_row), (ShotHold::Hold, 1));
        let (wait, step) = screenshot_hold_step(true, wait, seen(91, 3));
        assert_eq!((step, wait.zeros_in_a_row), (ShotHold::Hold, 0));
        let (wait, step) = screenshot_hold_step(true, wait, seen(92, 0));
        assert_eq!(step, ShotHold::Hold);
        let (wait, step) = screenshot_hold_step(true, wait, seen(93, 0));
        assert_eq!(step, ShotHold::Take);
        assert_eq!(wait.waited, 6);
        assert_eq!(
            screenshot_hold_line(true, step, wait, seen(93, 0)).as_deref(),
            Some("screenshot hold: 6 frames")
        );
        // Nothing is printed while it holds.
        assert_eq!(
            screenshot_hold_line(true, ShotHold::Hold, wait, seen(93, 0)),
            None
        );
    }

    #[test]
    fn a_screenshot_hold_ends_at_its_cap() {
        let long = QuitWait {
            waited: SCREENSHOT_HOLD_CAP,
            ..QuitWait::new(90)
        };
        let (wait, step) = screenshot_hold_step(true, long, seen(400, 2));
        assert_eq!(step, ShotHold::TakeAtCap);
        assert_eq!(SCREENSHOT_HOLD_CAP, 600);
        assert_eq!(
            screenshot_hold_line(true, step, wait, seen(400, 2)).as_deref(),
            Some("screenshot hold: cap reached, 2 pipelines waiting, 600 frames")
        );
        assert_eq!(
            screenshot_hold_line(true, step, wait, PipelineReading::START).as_deref(),
            Some("screenshot hold: cap reached, no reading from the renderer, 600 frames")
        );
        // One frame short of the cap it still holds.
        let short = QuitWait {
            waited: SCREENSHOT_HOLD_CAP - 1,
            ..QuitWait::new(90)
        };
        assert_eq!(
            screenshot_hold_step(true, short, seen(400, 2)).1,
            ShotHold::Hold
        );
    }

    #[test]
    fn a_run_without_a_renderer_takes_its_screenshot_at_once() {
        let due = QuitWait::new(90);
        let (wait, step) = screenshot_hold_step(false, due, PipelineReading::START);
        assert_eq!(step, ShotHold::Take);
        assert_eq!(wait, due);
        assert_eq!(
            screenshot_hold_line(false, step, wait, PipelineReading::START),
            None
        );
    }

    /// A writer whose every write fails as a closed pipe does.
    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn a_line_is_written_whole_and_a_failed_write_is_ignored() {
        let mut out = Vec::new();
        write_line(&mut out, "Spielstand ü 🗝 gespeichert");
        assert_eq!(out, "Spielstand ü 🗝 gespeichert\n".as_bytes());
        // A closed pipe: no panic, nothing to report.
        let mut closed = ClosedPipe;
        assert!(writeln!(closed, "x").is_err());
        assert!(closed.flush().is_err());
        write_line(closed, "rust_and_robbery: lost");
        stderr_line("rust_and_robbery: a line of the unit tests on stderr");
        stdout_line("rust_and_robbery: a line of the unit tests on stdout");
    }
}
