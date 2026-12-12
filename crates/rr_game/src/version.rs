// SPDX-License-Identifier: GPL-3.0-or-later
//! Which build is running (WISH-025): the game version, the commit the
//! binary was built from and the build profile, as one line. The build
//! script `build.rs` embeds the commit and the profile.

use bevy::log::info;

/// The game's name at the start of the line.
pub const GAME_NAME: &str = "Rust & Robbery";
/// The commit when the build had no git (for example a source archive).
pub const UNKNOWN_COMMIT: &str = "unknown";

/// What the build script recorded about this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildInfo {
    /// The package version, `MAJOR.MINOR.PATCH`.
    pub version: &'static str,
    /// The short commit id, or [`UNKNOWN_COMMIT`].
    pub commit: &'static str,
    /// The working tree had uncommitted changes.
    pub dirty: bool,
    /// `debug` or `release`.
    pub profile: &'static str,
}

/// This binary.
pub const BUILD: BuildInfo = BuildInfo {
    version: env!("CARGO_PKG_VERSION"),
    commit: env!("RR_GIT_COMMIT"),
    dirty: matches!(env!("RR_GIT_DIRTY").as_bytes(), [b'1']),
    profile: env!("RR_BUILD_PROFILE"),
};

impl BuildInfo {
    /// The version line, for example
    /// `Rust & Robbery 0.2.0 (7edf218, debug)`. A build with uncommitted
    /// changes adds `-dirty` to the commit; an unknown commit stays
    /// `unknown`.
    pub fn line(&self) -> String {
        let dirty = if self.dirty && self.commit != UNKNOWN_COMMIT {
            "-dirty"
        } else {
            ""
        };
        format!(
            "{GAME_NAME} {} ({}{dirty}, {})",
            self.version, self.commit, self.profile
        )
    }
}

/// The version line of this binary.
pub fn current() -> String {
    BUILD.line()
}

/// Writes the version line to the log at startup.
pub fn log_version() {
    info!("{}", current());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(commit: &'static str, dirty: bool, profile: &'static str) -> BuildInfo {
        BuildInfo {
            version: "0.2.0",
            commit,
            dirty,
            profile,
        }
    }

    #[test]
    fn the_line_names_version_commit_and_profile() {
        assert_eq!(
            info("7edf218", false, "debug").line(),
            "Rust & Robbery 0.2.0 (7edf218, debug)"
        );
        assert_eq!(
            info("a1b2c3d", false, "release").line(),
            "Rust & Robbery 0.2.0 (a1b2c3d, release)"
        );
    }

    #[test]
    fn uncommitted_changes_mark_the_commit_dirty() {
        assert_eq!(
            info("7edf218", true, "debug").line(),
            "Rust & Robbery 0.2.0 (7edf218-dirty, debug)"
        );
    }

    #[test]
    fn a_build_without_git_says_unknown() {
        assert_eq!(
            info(UNKNOWN_COMMIT, false, "release").line(),
            "Rust & Robbery 0.2.0 (unknown, release)"
        );
        // Without git nothing can be dirty; the flag does not add a suffix.
        assert_eq!(
            info(UNKNOWN_COMMIT, true, "release").line(),
            "Rust & Robbery 0.2.0 (unknown, release)"
        );
    }

    #[test]
    fn this_build_carries_real_values() {
        assert_eq!(BUILD.version, env!("CARGO_PKG_VERSION"));
        assert!(
            BUILD.commit == UNKNOWN_COMMIT
                || (BUILD.commit.len() >= 7 && BUILD.commit.chars().all(|c| c.is_ascii_hexdigit())),
            "{}",
            BUILD.commit
        );
        assert!(
            ["debug", "release"].contains(&BUILD.profile),
            "{}",
            BUILD.profile
        );
        let line = current();
        assert!(
            line.starts_with(&format!("{GAME_NAME} {} (", BUILD.version)),
            "{line}"
        );
        assert!(line.contains(BUILD.commit), "{line}");
        assert!(line.ends_with(&format!(", {})", BUILD.profile)), "{line}");
        assert_eq!(line, BUILD.line());
    }

    #[test]
    fn the_line_is_logged_at_startup() {
        let mut app = bevy::app::App::new();
        app.add_systems(bevy::app::Startup, log_version);
        app.update();
    }
}
