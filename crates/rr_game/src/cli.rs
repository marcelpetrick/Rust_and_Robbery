// SPDX-License-Identifier: GPL-3.0-or-later
//! Command-line options and the frame-driven capture plan they produce.
//!
//! Supported flags:
//! - `--screenshot <path>`: wait for the scene to settle, save a PNG, exit.
//! - `--frames <n>`: exit after `n` frames (smoke test).
//! - `--spawn x,y,z,yaw[,pitch]`: start at a given feet position, yaw and
//!   optional pitch (positive looks up), both in degrees.
//! - `--offscreen`: render into an image instead of a window (for machines
//!   without a display, such as CI); combine with `--screenshot`.
//! - `--save-dir <dir>`: folder for quicksaves (default `saves`).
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
//! - `--pose <rest|swing|draw>`: hold the weapon in this pose for the whole
//!   run: at rest, mid-blow (sword or blackjack) or at full draw (bow).
//!   Needs `--equip`.
//! - `--menu [main|jobs|controls|credits|briefing|pause]`: open a menu
//!   screen even in an automated run (for menu screenshots); `pause` opens
//!   the pause menu over the level. Without automation flags the game always
//!   opens the main menu.
//! - `--open-chests`: every treasure chest starts with its lid up (for
//!   screenshots of the contents).
//! - `--script <file>`: play the timed input script in the file (see
//!   [`crate::script`]); combine with `--menu main` to start in the menu.
//! - `--version` or `-V`: print which build this is (version, commit,
//!   build profile) and exit with 0 without starting the game.
//! - `--record <dir>`: save every rendered frame (or every `n`-th with
//!   `--record-every <n>`) as `frame-NNNNNN.png` in the folder, numbered
//!   by the app frame. Meant for clips of an autoplay run.
//! - `--quality <low|medium|high|ultra>`: the graphics preset (default
//!   `high`); see [`crate::graphics`] for what each one turns on. Not
//!   with `--headless`, which draws nothing.
//! - `--uncapped`: for timed `--offscreen` runs. Lifts the cap of 60
//!   frames per second and waits for the GPU to finish each frame, so the
//!   run is as fast as the GPU draws. A window still follows the screen's
//!   refresh rate.

use crate::graphics::GraphicsQuality;
use crate::script::{Script, Step, parse_script};
use bevy::math::Vec3;
use rr_core::campaign::MissionId;
use rr_core::inventory::Equip;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

/// One-line usage summary printed after a command-line error.
pub const USAGE: &str = "usage: rust_and_robbery [--screenshot <path>] [--frames <n>] \
[--spawn x,y,z,yaw[,pitch]] [--offscreen] [--save-dir <dir>] [--autoplay] [--headless] \
[--mission tutorial|mansion|warehouse] [--equip bow|sword|blackjack] \
[--pose rest|swing|draw] [--menu [main|jobs|controls|credits|briefing|pause]] \
[--open-chests] [--script <file>] [--record <dir>] [--record-every <n>] \
[--quality low|medium|high|ultra] [--uncapped] [--version]";

/// Frame on which the screenshot is requested, so textures, shadows and
/// lights have settled.
pub const SCREENSHOT_FRAME: u32 = 90;

/// Frames to wait for a requested screenshot before giving up.
pub const SCREENSHOT_TIMEOUT: u32 = 300;

/// Frames left out of the frame rate measurement at the end of a rendered
/// run, while shaders compile and the scene settles.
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
    /// The sword or blackjack in the middle of a blow.
    Swing,
    /// The bow at full draw.
    Draw,
}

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
    /// The briefing of the next job.
    Briefing,
    /// The pause menu over the level.
    Pause,
}

impl std::str::FromStr for MenuStart {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "main" => Self::Main,
            "jobs" => Self::Jobs,
            "controls" => Self::Controls,
            "credits" => Self::Credits,
            "briefing" => Self::Briefing,
            "pause" => Self::Pause,
            other => {
                return Err(format!(
                    "--menu: unknown screen {other:?} (expected main, jobs, controls, credits, briefing or pause)"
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
    /// Print the version line and exit (`--version`, `-V`).
    pub version: bool,
    /// Graphics preset (`--quality`); `None` means the default.
    pub quality: Option<GraphicsQuality>,
    /// Lift the offscreen frame cap and wait for the GPU every frame
    /// (`--uncapped`), so a timed run measures the GPU.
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

    /// Where to save frame `frame` of a recorded run, or `None` when the
    /// run does not record that frame.
    pub fn record_path(&self, frame: u32) -> Option<PathBuf> {
        let dir = self.record.as_ref()?;
        let every = self.record_every.unwrap_or(1);
        frame
            .is_multiple_of(every)
            .then(|| dir.join(format!("frame-{frame:06}.png")))
    }

    /// Folder for quicksaves: `--save-dir`, else `saves` in the working
    /// directory.
    pub fn save_dir(&self) -> PathBuf {
        self.save_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from("saves"))
    }

    /// The graphics preset to start with: `--quality`, else
    /// [`GraphicsQuality::High`].
    pub fn graphics_quality(&self) -> GraphicsQuality {
        self.quality.unwrap_or_default()
    }

    /// How the run paces its frames: capped at 60 per second without
    /// `--uncapped`; with it, no cap and a wait for the GPU after every
    /// frame (a headless run has no GPU to wait for).
    pub fn frame_pacing(&self) -> FramePacing {
        FramePacing {
            loop_wait: (!self.uncapped).then(|| Duration::from_secs_f64(1.0 / 60.0)),
            wait_for_gpu: self.uncapped && !self.headless,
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
        let mut value = || iter.next().ok_or_else(|| format!("{flag} needs a value"));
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
            "--uncapped" => options.uncapped = true,
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if options.headless
        && (options.offscreen
            || options.screenshot.is_some()
            || options.record.is_some()
            || options.quality.is_some())
    {
        return Err(
            "--headless cannot render: drop --screenshot, --offscreen, --record and --quality"
                .to_string(),
        );
    }
    if options.record_every.is_some() && options.record.is_none() {
        return Err("--record-every needs --record".to_string());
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
        "swing" => Ok(Pose::Swing),
        "draw" => Ok(Pose::Draw),
        _ => Err(format!(
            "--pose: unknown pose {text:?} (expected rest, swing or draw)"
        )),
    }
}

/// Checks that a pinned pose fits the weapon in hand.
///
/// # Errors
///
/// A pose needs `--equip`; only the bow draws and only the sword and the
/// blackjack swing.
pub fn check_pose(equip: Option<Equip>, pose: Option<Pose>) -> Result<(), String> {
    match (equip, pose) {
        (None, Some(_)) => Err("--pose needs --equip".to_string()),
        (Some(Equip::Bow), Some(Pose::Swing)) => {
            Err("--pose swing needs --equip sword or blackjack".to_string())
        }
        (Some(Equip::Sword | Equip::Blackjack), Some(Pose::Draw)) => {
            Err("--pose draw needs --equip bow".to_string())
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

/// Decides the capture action for `frame` (counted from 0).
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn no_arguments_is_an_interactive_run() {
        let o = parse(args(&[])).unwrap();
        assert_eq!(o, LaunchOptions::default());
        assert!(!o.is_automated());
        assert_eq!(o.save_dir(), PathBuf::from("saves"));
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
            ("credits", MenuStart::Credits),
            ("briefing", MenuStart::Briefing),
            ("pause", MenuStart::Pause),
        ] {
            let o = parse(args(&["--menu", name, "--frames", "2"])).unwrap();
            assert_eq!(o.start_menu(), Some(page));
            assert_eq!(o.frames, Some(2));
        }
        assert_eq!(MenuStart::default(), MenuStart::Main);
        assert_eq!(
            parse(args(&["--menu", "cellar"])),
            Err("--menu: unknown screen \"cellar\" (expected main, jobs, controls, credits, briefing or pause)".to_string())
        );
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
        assert_eq!(o.save_dir(), PathBuf::from("/tmp/saves ü 🗝"));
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
            "--headless cannot render: drop --screenshot, --offscreen, --record and --quality"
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
        assert_eq!(
            parse(args(&["--save-dir"])),
            Err("--save-dir needs a value".to_string())
        );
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
            "--quality",
            "--uncapped",
        ] {
            assert!(USAGE.contains(flag), "{flag}");
        }
        assert!(USAGE.contains("[--quality low|medium|high|ultra] [--uncapped] [--version]"));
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
            ("bow", "draw", Pose::Draw),
            ("sword", "rest", Pose::Rest),
            ("sword", "swing", Pose::Swing),
            ("blackjack", "swing", Pose::Swing),
        ] {
            let o = parse(args(&["--pose", pose, "--equip", weapon])).unwrap();
            assert_eq!(o.pose, Some(expected), "{weapon} {pose}");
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
            Err("--pose: unknown pose \"schwüng 🗡\" (expected rest, swing or draw)".to_string())
        );
    }

    #[test]
    fn rejects_poses_that_do_not_fit() {
        assert_eq!(
            parse(args(&["--pose", "rest"])),
            Err("--pose needs --equip".to_string())
        );
        assert_eq!(
            parse(args(&["--equip", "bow", "--pose", "swing"])),
            Err("--pose swing needs --equip sword or blackjack".to_string())
        );
        for weapon in ["sword", "blackjack"] {
            assert_eq!(
                parse(args(&["--pose", "draw", "--equip", weapon])),
                Err("--pose draw needs --equip bow".to_string())
            );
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
}
