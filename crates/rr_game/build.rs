// SPDX-License-Identifier: GPL-3.0-or-later
//! Embeds which build this is (WISH-025): the short commit id, whether the
//! tree had uncommitted changes, and the build profile. The values reach
//! the code as `RR_GIT_COMMIT`, `RR_GIT_DIRTY` (`1` or `0`) and
//! `RR_BUILD_PROFILE`. Without git (for example a source archive) the
//! commit is `unknown`. It also records what `rustc --version` says as
//! `RR_RUSTC_VERSION`, for the About page (WISH-028).

use std::path::Path;
use std::process::Command;

/// Runs git in the crate folder; `None` when git is missing or fails.
fn git(args: &[&str]) -> Option<String> {
    // No optional locks: `git status` must not take or rewrite the index
    // while someone runs git in the same repository.
    let out = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Asks cargo to run this script again when `path` changes. A path that
/// does not exist is skipped, because cargo would rerun on every build.
fn watch(path: &str) {
    if Path::new(path).exists() {
        println!("cargo:rerun-if-changed={path}");
    }
}

/// Watches the git file named by `name` (`HEAD`, a ref, the index).
fn watch_git(name: &str) {
    if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", name]) {
        watch(&path);
    }
}

/// The first line of `rustc --version` of the compiler cargo uses, or
/// `unknown` when it cannot be asked.
fn rustc_version() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    Command::new(rustc)
        .arg("--version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .map(str::to_string)
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn main() {
    let commit = git(&["rev-parse", "--short", "HEAD"])
        .filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_hexdigit()));
    let dirty = commit.is_some() && git(&["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "unknown".to_string());
    println!(
        "cargo:rustc-env=RR_GIT_COMMIT={}",
        commit.as_deref().unwrap_or("unknown")
    );
    println!("cargo:rustc-env=RR_GIT_DIRTY={}", u8::from(dirty));
    println!("cargo:rustc-env=RR_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=RR_RUSTC_VERSION={}", rustc_version());
    println!("cargo:rerun-if-changed=build.rs");
    // A new commit moves HEAD or the branch it points to and adds a reflog
    // line; staging changes the index.
    for name in ["HEAD", "logs/HEAD", "index", "packed-refs"] {
        watch_git(name);
    }
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch_git(&branch);
    }
    // Edits to the sources change the dirty flag.
    watch(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates"));
    watch(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"));
    watch(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"));
}
