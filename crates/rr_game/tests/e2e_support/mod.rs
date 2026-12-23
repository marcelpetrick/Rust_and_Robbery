// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared helpers of the end-to-end tests: start the built game binary
//! through its normal entry point, wait for it with a wall-clock limit and
//! read what it printed and wrote.

#![allow(dead_code)] // Each test file uses its own subset of the helpers.

use rr_core::campaign::{MissionId, Profile};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The game binary that cargo built for these tests.
pub const BIN: &str = env!("CARGO_BIN_EXE_rust_and_robbery");

/// Wall-clock limit of one run. A headless journey takes seconds; a run
/// that hangs (for example a quit key that does nothing) fails here.
pub const LIMIT: Duration = Duration::from_secs(180);

/// What a finished run left behind.
#[derive(Debug)]
pub struct Run {
    /// Exit code (`None` when a signal ended it).
    pub code: Option<i32>,
    /// Everything printed to standard output.
    pub stdout: String,
    /// Everything printed to standard error.
    pub stderr: String,
}

impl Run {
    /// The last line of standard output that starts with `prefix`.
    pub fn line(&self, prefix: &str) -> &str {
        self.stdout
            .lines()
            .rev()
            .find(|l| l.starts_with(prefix))
            .unwrap_or_else(|| panic!("no line starting with {prefix:?} in:\n{}", self.stdout))
    }

    /// The `report` lines of a script, in order.
    pub fn reports(&self) -> Vec<&str> {
        self.stdout
            .lines()
            .filter(|l| l.starts_with("script: "))
            .collect()
    }
}

/// Starts the game with `args` and waits for it to exit.
///
/// # Panics
///
/// When the game does not start, or still runs after [`LIMIT`] (it is
/// killed first).
pub fn run_game<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> Run {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the game binary starts");
    let mut out = child.stdout.take().expect("piped stdout");
    let mut err = child.stderr.take().expect("piped stderr");
    let out = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let err = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("the game can be waited for") {
            break status;
        }
        if start.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            let stdout = out.join().unwrap_or_default();
            panic!("the game still ran after {LIMIT:?}; it printed:\n{stdout}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Run {
        code: status.code(),
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    }
}

/// A fresh, empty folder for one test (saves, profile, scripts). Tests run
/// in parallel, so every call gets its own folder.
pub fn fresh_dir(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rr_e2e_{name}_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary folder");
    dir
}

/// Writes an input script into `dir` and returns its path.
pub fn script(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("input script.txt");
    std::fs::write(&path, text).expect("script written");
    path
}

/// Writes a profile with these missions completed into `dir`.
pub fn seed_profile(dir: &Path, completed: &[MissionId]) {
    let mut profile = Profile::new();
    profile.completed.extend_from_slice(completed);
    std::fs::write(dir.join("profile.json"), profile.to_json()).expect("profile written");
}

/// Writes a profile with these missions completed and free choice of jobs
/// switched off (the campaign order, PRD-003) into `dir`.
pub fn seed_strict_profile(dir: &Path, completed: &[MissionId]) {
    let mut profile = Profile::new();
    profile.completed.extend_from_slice(completed);
    profile.free_choice = false;
    std::fs::write(dir.join("profile.json"), profile.to_json()).expect("profile written");
}

/// The profile the game wrote into `dir`.
pub fn profile(dir: &Path) -> Profile {
    let text = std::fs::read_to_string(dir.join("profile.json")).expect("profile.json exists");
    Profile::from_json(&text).expect("profile.json is valid")
}

/// The position `at x,y,z` of a report line.
pub fn position(report: &str) -> [f32; 3] {
    let at = report
        .split(" | ")
        .find_map(|part| part.strip_prefix("at "))
        .unwrap_or_else(|| panic!("no position in {report:?}"));
    let v: Vec<f32> = at
        .split(',')
        .map(|n| n.parse().expect("a number"))
        .collect();
    [v[0], v[1], v[2]]
}

/// Asserts that a report line contains every one of `parts`.
pub fn assert_report(report: &str, parts: &[&str]) {
    for part in parts {
        assert!(report.contains(part), "{part:?} missing in {report:?}");
    }
}
