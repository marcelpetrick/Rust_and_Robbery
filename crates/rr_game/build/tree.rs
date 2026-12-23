// SPDX-License-Identifier: GPL-3.0-or-later
//! What the build script asks git about the source tree. A file of its own,
//! so that `tests/build_tree.rs` can run it on a small repository.

use std::path::Path;
use std::process::Command;

/// The parts of the repository the program is built from, relative to its
/// root. Cargo reruns the build script when one of them changes, and the
/// dirty flag looks at the same list, so the two always agree.
pub const SOURCES: [&str; 3] = ["crates", "Cargo.toml", "Cargo.lock"];

/// Runs git in `dir`; `None` when git is missing or fails.
pub fn git(dir: &Path, args: &[&str]) -> Option<String> {
    // No optional locks: `git status` must not take or rewrite the index
    // while someone runs git in the same repository.
    let out = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// True when [`SOURCES`] differ from the last commit, new files included.
/// `dir` is any folder of the repository. False without git.
pub fn is_dirty(dir: &Path) -> bool {
    // `:/` counts from the root of the repository.
    let paths = SOURCES.map(|source| format!(":/{source}"));
    let mut args = vec!["status", "--porcelain", "--"];
    args.extend(paths.iter().map(String::as_str));
    git(dir, &args).is_some_and(|s| !s.is_empty())
}
