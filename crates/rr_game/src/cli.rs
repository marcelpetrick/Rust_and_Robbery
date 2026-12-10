// SPDX-License-Identifier: GPL-3.0-or-later
//! Command-line options and the frame-driven capture plan they produce.
//!
//! Supported flags:
//! - `--screenshot <path>`: wait for the scene to settle, save a PNG, exit.
//! - `--frames <n>`: exit after `n` frames (smoke test).
//! - `--spawn x,y,z,yaw`: start at a given feet position and yaw in degrees.
//! - `--offscreen`: render into an image instead of a window (for machines
//!   without a display, such as CI); combine with `--screenshot`.
//! - `--mission <tutorial|mansion|warehouse>`: the level to build at
//!   startup (default: the tutorial).

use bevy::math::Vec3;
use rr_core::campaign::MissionId;
use std::ffi::OsString;
use std::path::PathBuf;

/// Frame on which the screenshot is requested, so textures, shadows and
/// lights have settled.
pub const SCREENSHOT_FRAME: u32 = 90;

/// Frames to wait for a requested screenshot before giving up.
pub const SCREENSHOT_TIMEOUT: u32 = 300;

/// Options parsed from the command line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// Save a screenshot here and exit.
    pub screenshot: Option<PathBuf>,
    /// Exit after this many frames.
    pub frames: Option<u32>,
    /// Start position (feet) and yaw in radians.
    pub spawn: Option<(Vec3, f32)>,
    /// Render without a window.
    pub offscreen: bool,
    /// Level to build; `None` means the tutorial.
    pub mission: Option<MissionId>,
}

impl LaunchOptions {
    /// True when the run is automated (screenshot or frame limit), so the
    /// game must not grab the mouse.
    pub fn is_automated(&self) -> bool {
        self.screenshot.is_some() || self.frames.is_some()
    }

    /// The level to build at startup.
    pub fn selected_mission(&self) -> MissionId {
        self.mission.unwrap_or(MissionId::Tutorial)
    }
}

/// Parses arguments (without the program name).
///
/// # Errors
///
/// Returns a readable message for an unknown flag, a missing value, a
/// value that is not a number or an unknown mission.
pub fn parse<I>(args: I) -> Result<LaunchOptions, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut options = LaunchOptions::default();
    let mut iter = args.into_iter();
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
            "--mission" => {
                let raw = value()?;
                let text = raw.to_string_lossy();
                let id: MissionId = text.parse().map_err(|e| format!("--mission: {e}"))?;
                options.mission = Some(id);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(options)
}

/// Parses `x,y,z,yaw_degrees` into a feet position and yaw in radians.
///
/// # Errors
///
/// Returns a message unless the text holds exactly four finite numbers.
pub fn parse_spawn(text: &str) -> Result<(Vec3, f32), String> {
    let parts: Vec<f32> = text
        .split(',')
        .map(|p| p.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("--spawn expects x,y,z,yaw numbers, got {text:?}"))?;
    match parts.as_slice() {
        &[x, y, z, yaw] if parts.iter().all(|v| v.is_finite()) => {
            Ok((Vec3::new(x, y, z), yaw.to_radians()))
        }
        _ => Err(format!("--spawn expects four finite numbers, got {text:?}")),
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
}

/// Decides the capture action for `frame` (counted from 0).
pub fn capture_action(
    options: &LaunchOptions,
    progress: CaptureProgress,
    frame: u32,
) -> CaptureAction {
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
        assert_eq!(o.selected_mission(), MissionId::Tutorial);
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
            "--mission",
            "warehouse",
        ]))
        .unwrap();
        assert!(o.offscreen);
        assert_eq!(o.selected_mission(), MissionId::Warehouse);
        assert_eq!(o.screenshot, Some(PathBuf::from("/tmp/shot ö 🗡.png")));
        assert_eq!(o.frames, Some(12));
        let (p, yaw) = o.spawn.unwrap();
        assert_eq!(p, Vec3::new(1.0, 2.5, -3.0));
        assert!((yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(o.is_automated());
        assert!(parse(args(&["--frames", "3"])).unwrap().is_automated());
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
            Err("--spawn expects four finite numbers, got \"1,2,3\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,x,4"),
            Err("--spawn expects x,y,z,yaw numbers, got \"1,2,x,4\"".to_string())
        );
        assert_eq!(
            parse_spawn("1,2,inf,4"),
            Err("--spawn expects four finite numbers, got \"1,2,inf,4\"".to_string())
        );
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
            saved: false,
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
        };
        assert_eq!(capture_action(&o, done, 92), CaptureAction::Exit);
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
}
