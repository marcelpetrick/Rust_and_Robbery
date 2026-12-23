// SPDX-License-Identifier: GPL-3.0-or-later
//! WISH-025: the `-dirty` label of a build speaks only about the files the
//! program is built from, the same files whose edits rerun the build script.

#[path = "../build/tree.rs"]
mod tree;

use std::path::{Path, PathBuf};
use tree::{SOURCES, git, is_dirty};

/// Runs git in `dir` and stops the test when it fails.
#[track_caller]
fn must(dir: &Path, args: &[&str]) {
    assert!(git(dir, args).is_some(), "git {args:?}");
}

/// A scratch repository, removed again when the test ends or fails.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A repository with one commit: the sources and a page of documentation.
fn repository() -> Scratch {
    let root = std::env::temp_dir().join(format!("rr_build_tree_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("crates/game")).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    for name in [
        "crates/game/main.rs",
        "Cargo.toml",
        "Cargo.lock",
        "docs/a.md",
    ] {
        std::fs::write(root.join(name), "first\n").unwrap();
    }
    must(&root, &["init", "--quiet"]);
    must(&root, &["add", "."]);
    must(
        &root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "--message=first",
        ],
    );
    Scratch(root)
}

#[test]
fn only_changes_to_the_sources_make_a_build_dirty() {
    let scratch = repository();
    let root = &scratch.0;
    // The build script asks from inside the crate folder.
    let here = root.join("crates/game");
    assert_eq!(SOURCES, ["crates", "Cargo.toml", "Cargo.lock"]);
    assert!(!is_dirty(&here), "a clean checkout");
    // Files the program is not built from: an edit and a new file.
    std::fs::write(root.join("docs/a.md"), "second\n").unwrap();
    std::fs::create_dir(root.join("bins")).unwrap();
    std::fs::write(root.join("bins/größe 🏠.txt"), "x").unwrap();
    assert!(!is_dirty(&here), "only documentation and a stray file");
    // An edit of each source, and back again.
    for name in ["crates/game/main.rs", "Cargo.toml", "Cargo.lock"] {
        std::fs::write(root.join(name), "second\n").unwrap();
        assert!(is_dirty(&here), "{name} edited");
        std::fs::write(root.join(name), "first\n").unwrap();
        assert!(!is_dirty(&here), "{name} back as it was");
    }
    // A new source file, until it is removed.
    let new = here.join("new.rs");
    std::fs::write(&new, "x").unwrap();
    assert!(is_dirty(&here), "a new source file");
    std::fs::remove_file(&new).unwrap();
    assert!(!is_dirty(&here), "the new file is gone");
}

#[test]
fn a_folder_git_cannot_read_is_not_dirty() {
    let gone = std::env::temp_dir().join("rr_build_tree_no_such_folder");
    assert_eq!(git(&gone, &["status"]), None);
    assert!(!is_dirty(&gone));
    // Git runs but refuses the command.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(git(here, &["no-such-command"]), None);
}
