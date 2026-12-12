// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page of the main menu (WISH-028): what the game is built with,
//! and opening the project page in the system browser.
//!
//! The fixed lines (makers, author, address, license, fonts, art) live in
//! [`rr_core::menu::text`]. This module adds the line with the Rust version
//! and the direct dependencies, and the [`LinkOpener`] that starts the
//! browser. The opener is plain data, so tests never start a browser: the
//! default only writes the address to standard output, and the launcher
//! installs the system browser only for a normal, windowed run. A browser
//! program that starts and then ends with an error raises [`LinkFailed`],
//! which the menu reads.

use bevy::prelude::Resource;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Key help on the About page.
pub const ABOUT_KEYS: &str = "Enter: open the page   Esc: back";

/// Start of the line that lists the libraries.
pub const BUILT_WITH: &str = "Built with";

/// One direct dependency of the game, as shown on the About page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dependency {
    /// The crate name.
    pub name: &'static str,
    /// The exact version in `Cargo.lock`.
    pub version: &'static str,
    /// Its license (SPDX expression).
    pub license: &'static str,
}

/// The direct dependencies of the workspace (`[workspace.dependencies]`
/// in `Cargo.toml`, without the workspace's own crates). A unit test
/// compares this list with `Cargo.toml`, `Cargo.lock` and
/// `docs/dependencies.md`, so an update that forgets it fails the tests.
pub const DEPENDENCIES: [Dependency; 4] = [
    Dependency {
        name: "bevy",
        version: "0.20.1",
        license: "MIT OR Apache-2.0",
    },
    Dependency {
        name: "winit",
        version: "0.30.13",
        license: "Apache-2.0",
    },
    Dependency {
        name: "serde",
        version: "1.0.230",
        license: "MIT OR Apache-2.0",
    },
    Dependency {
        name: "serde_json",
        version: "1.0.157",
        license: "MIT OR Apache-2.0",
    },
];

/// What `rustc --version` said when this binary was built (set by
/// `build.rs`), for example `rustc 1.100.1 (0123abcd 2026-11-20)`.
pub const RUSTC_VERSION_OUTPUT: &str = env!("RR_RUSTC_VERSION");

/// The version number in the output of `rustc --version`, or `unknown`.
pub fn rust_version(output: &str) -> &str {
    let mut words = output.split_whitespace();
    match (words.next(), words.next()) {
        (Some("rustc"), Some(version)) => version,
        _ => "unknown",
    }
}

/// The line that lists the Rust version and the dependencies with their
/// versions and licenses, for example
/// `Built with Rust 1.100.1, bevy 0.20.1 (MIT OR Apache-2.0) and ...`.
pub fn built_with_line(rust: &str, dependencies: &[Dependency]) -> String {
    let compiler = format!("Rust {rust}");
    let named: Vec<String> = dependencies
        .iter()
        .map(|d| format!("{} {} ({})", d.name, d.version, d.license))
        .collect();
    match named.split_last() {
        None => format!("{BUILT_WITH} {compiler}."),
        Some((last, others)) => {
            let head: Vec<&str> = std::iter::once(compiler.as_str())
                .chain(others.iter().map(String::as_str))
                .collect();
            format!("{BUILT_WITH} {} and {last}.", head.join(", "))
        }
    }
}

/// The libraries line of this build.
pub fn this_build_line() -> String {
    built_with_line(rust_version(RUSTC_VERSION_OUTPUT), &DEPENDENCIES)
}

/// Set when a started browser program ended with an error, for example
/// `xdg-open` with no browser set up. Clones share the flag: the thread
/// that waits for the program raises it, the menu takes it.
#[derive(Resource, Debug, Clone, Default)]
pub struct LinkFailed(Arc<AtomicBool>);

impl LinkFailed {
    /// Records a failure.
    fn raise(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// True once after a failure; the flag is lowered again.
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}

/// Waits for a started browser program and raises `failed` when it ends
/// with an error, or when it cannot be waited for. Reaping also keeps the
/// process from staying a zombie.
fn reap(mut child: Child, failed: &LinkFailed) {
    if !child.wait().is_ok_and(|status| status.success()) {
        failed.raise();
    }
}

/// How the game opens a web address.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkOpener {
    /// Write the address to standard output and open nothing (headless,
    /// offscreen, automated runs and tests).
    #[default]
    Log,
    /// Start this program with these arguments and the address after them.
    Command {
        /// The program, for example `xdg-open`.
        program: &'static str,
        /// Arguments before the address.
        args: &'static [&'static str],
    },
}

impl LinkOpener {
    /// The system browser opener for an operating system name as in
    /// [`std::env::consts::OS`]: `open` on macOS, `cmd /C start` on
    /// Windows and `xdg-open` everywhere else.
    pub fn for_os(os: &str) -> Self {
        match os {
            "macos" => Self::Command {
                program: "open",
                args: &[],
            },
            // The empty argument is the window title; without it `start`
            // would take a quoted address for the title.
            "windows" => Self::Command {
                program: "cmd",
                args: &["/C", "start", ""],
            },
            _ => Self::Command {
                program: "xdg-open",
                args: &[],
            },
        }
    }

    /// The system browser opener of this computer.
    pub fn system() -> Self {
        Self::for_os(std::env::consts::OS)
    }

    /// Opens `url`. A command is started without waiting for it, with no
    /// input and its output dropped, so a browser that stays open does not
    /// stop the game. A thread waits for it and raises `failed` when it
    /// ends with an error.
    ///
    /// # Errors
    ///
    /// When the program cannot be started (for example `xdg-open` is not
    /// installed).
    pub fn open(&self, url: &str, failed: &LinkFailed) -> std::io::Result<()> {
        match self {
            Self::Log => {
                // A closed stdout must not stop the game.
                let _ = writeln!(
                    std::io::stdout().lock(),
                    "link: not opened in this run: {url}"
                );
                Ok(())
            }
            Self::Command { program, args } => {
                let child = Command::new(program)
                    .args(*args)
                    .arg(url)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()?;
                let failed = failed.clone();
                std::thread::spawn(move || reap(child, &failed));
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
