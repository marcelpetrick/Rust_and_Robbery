// SPDX-License-Identifier: GPL-3.0-or-later
//! The save folder rule of WISH-081 (plan v0.7.0-look D65): every branch by
//! its parameters, so the Windows and the Linux rule are both checked on
//! every system, and the folders are made only under the temporary folder.

use super::*;
use crate::flow::{FlowRequest, PROFILE_FILE};
use crate::testing::{command, game_app, run, temp_save_dir};

/// A table of environment variables, as `std::env::var_os` would read them.
fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| OsString::from(v))
    }
}

/// The platform save folder below `base`, built with `Path::join`.
fn below(base: &str) -> PathBuf {
    Path::new(base).join("rust_and_robbery").join("saves")
}

/// A fresh folder for one test, created.
fn fresh() -> PathBuf {
    let dir = temp_save_dir();
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A path that cannot be made into a folder: a file stands in its way.
fn under_a_file(base: &Path) -> PathBuf {
    let file = base.join("a file");
    fs::write(&file, "in the way").unwrap();
    file.join("data 🗝")
}

#[test]
fn absolute_is_judged_for_the_named_system_not_the_host() {
    let windows = [
        (r"C:\Users\Jörg", true),
        ("d:/Spiele", true),
        // Only a letter makes a drive.
        (r"1:\Spiele", false),
        (r"ä:\Spiele", false),
        (r"\\server\share", true),
        ("C:", false),
        ("C:relative", false),
        (r"\\", false),
        (r"AppData\Roaming", false),
        ("/home/jörg", false),
        ("", false),
    ];
    for (value, absolute) in windows {
        assert_eq!(
            is_absolute_for("windows", OsStr::new(value)),
            absolute,
            "windows {value:?}"
        );
    }
    let other = [
        ("/home/jörg", true),
        ("/", true),
        ("home/jörg", false),
        (r"C:\Users", false),
        ("~/data", false),
        ("", false),
    ];
    for os in ["linux", "macos", "freebsd"] {
        for (value, absolute) in other {
            assert_eq!(
                is_absolute_for(os, OsStr::new(value)),
                absolute,
                "{os} {value:?}"
            );
        }
    }
}

#[test]
fn windows_saves_below_appdata_and_ignores_the_unix_variables() {
    for appdata in [
        r"C:\Users\Zoë\AppData\Roaming",
        "d:/Spiele 🗝",
        r"\\server\Häuser",
    ] {
        let vars = [
            ("APPDATA", appdata),
            ("XDG_DATA_HOME", "/xdg"),
            ("HOME", "/home/x"),
        ];
        assert_eq!(platform_dir("windows", env(&vars)), Some(below(appdata)));
    }
    // APPDATA unset, empty, relative or a Unix path: no platform folder,
    // whatever XDG_DATA_HOME and HOME say.
    let unix = [("XDG_DATA_HOME", "/xdg"), ("HOME", "/home/x")];
    assert_eq!(platform_dir("windows", env(&unix)), None);
    for appdata in ["", r"AppData\Roaming", "/home/x/AppData"] {
        let vars = [
            ("APPDATA", appdata),
            ("XDG_DATA_HOME", "/xdg"),
            ("HOME", "/home/x"),
        ];
        assert_eq!(platform_dir("windows", env(&vars)), None, "{appdata:?}");
    }
}

#[test]
fn linux_saves_below_xdg_data_home_then_home() {
    let vars = [
        ("XDG_DATA_HOME", "/home/ünï/.data 🗝"),
        ("HOME", "/home/ünï"),
        ("APPDATA", r"C:\AppData"),
    ];
    assert_eq!(
        platform_dir("linux", env(&vars)),
        Some(below("/home/ünï/.data 🗝"))
    );
    // XDG_DATA_HOME unset, empty, relative or a Windows path: HOME.
    let home = Path::new("/home/ünï 🗝").join(".local").join("share");
    let expected = Some(home.join("rust_and_robbery").join("saves"));
    assert_eq!(
        platform_dir("linux", env(&[("HOME", "/home/ünï 🗝")])),
        expected
    );
    for xdg in ["", ".data", r"C:\data"] {
        let vars = [("XDG_DATA_HOME", xdg), ("HOME", "/home/ünï 🗝")];
        assert_eq!(platform_dir("linux", env(&vars)), expected, "{xdg:?}");
    }
    // HOME unset, empty or relative too: no platform folder.
    assert_eq!(
        platform_dir("linux", env(&[("APPDATA", r"C:\AppData")])),
        None
    );
    for home in ["", "home/x", r"C:\Users\x"] {
        let vars = [("XDG_DATA_HOME", ""), ("HOME", home)];
        assert_eq!(platform_dir("linux", env(&vars)), None, "{home:?}");
    }
}

#[test]
fn every_other_system_gets_the_linux_rule() {
    let vars = [("HOME", "/Users/zoë"), ("APPDATA", r"C:\AppData")];
    let expected = Path::new("/Users/zoë")
        .join(".local")
        .join("share")
        .join("rust_and_robbery")
        .join("saves");
    for os in ["macos", "freebsd", ""] {
        assert_eq!(
            platform_dir(os, env(&vars)),
            Some(expected.clone()),
            "{os:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_data_folder_that_is_not_utf8_still_counts() {
    use std::os::unix::ffi::OsStringExt;
    let raw = OsString::from_vec(b"/home/j\xf6rg".to_vec());
    let lookup = |name: &str| (name == "XDG_DATA_HOME").then(|| raw.clone());
    assert_eq!(
        platform_dir("linux", lookup),
        Some(
            PathBuf::from(raw.clone())
                .join("rust_and_robbery")
                .join("saves")
        )
    );
}

#[test]
fn a_folder_has_saves_only_with_a_quicksave_or_the_profile() {
    let dir = fresh();
    assert!(!has_saves(&dir.join("missing")), "a missing folder");
    assert!(!has_saves(&dir), "an empty folder");
    for other in [
        "notes 🗝.txt",
        "profile.json.bad",
        "quicksave-tutorial.json.tmp",
    ] {
        fs::write(dir.join(other), "x").unwrap();
    }
    // A folder named like a save is no save.
    fs::create_dir_all(dir.join(PROFILE_FILE)).unwrap();
    assert!(!has_saves(&dir), "other files only");
    let mut names: Vec<String> = MissionId::ALL.iter().map(|&m| quicksave_name(m)).collect();
    names.push(LEGACY_QUICKSAVE.to_string());
    for name in names {
        let one = fresh();
        fs::write(one.join(&name), "{}").unwrap();
        assert!(has_saves(&one), "{name}");
        fs::remove_dir_all(one).unwrap();
    }
    let profile = fresh();
    fs::write(profile.join(PROFILE_FILE), "{}").unwrap();
    assert!(has_saves(&profile), "only the profile");
    fs::remove_dir_all(profile).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

/// A probe that must not be asked.
fn never(path: &Path) -> bool {
    panic!("probe asked for {}", path.display())
}

#[test]
fn the_save_dir_option_wins_over_every_other_folder() {
    let option = Path::new("/spiele/räuber 🗝");
    let root = save_root(
        Some(option),
        Some(below("/data")),
        Path::new("saves"),
        never,
        never,
    );
    assert_eq!(root.path, option);
    assert_eq!(root.rule, SaveRule::Option);
    assert_eq!(
        root.note,
        format!("save folder {} (from --save-dir)", option.display())
    );
}

#[test]
fn an_old_saves_folder_is_used_while_the_platform_folder_holds_no_save() {
    let local = Path::new("alte Spielstände 🗝");
    // An empty platform folder counts as no platform folder.
    let root = save_root(None, Some(below("/data")), local, |p| p == local, |_| false);
    assert_eq!(root.path, local);
    assert_eq!(root.rule, SaveRule::Local);
    assert_eq!(
        root.note,
        format!(
            "save folder {} (the old folder in the working folder; the platform data folder holds no save)",
            local.display()
        )
    );
    // No data folder is set: the note says so, not that a folder is empty.
    let root = save_root(None, None, local, |p| p == local, never);
    assert_eq!(root.path, local);
    assert_eq!(root.rule, SaveRule::Local);
    assert_eq!(
        root.note,
        format!(
            "save folder {} (the old folder in the working folder; no data folder is set: APPDATA on Windows, XDG_DATA_HOME or HOME elsewhere)",
            local.display()
        )
    );
}

#[test]
fn the_platform_folder_wins_when_it_holds_saves_or_there_is_no_old_folder() {
    let local = Path::new("saves");
    let platform = below("/home/zoë/.local/share");
    let plain = format!(
        "save folder {} (the platform data folder)",
        platform.display()
    );
    // No old folder: the platform folder, its content is not asked.
    let root = save_root(None, Some(platform.clone()), local, |_| false, never);
    assert_eq!(
        (root.path, root.rule, root.note),
        (platform.clone(), SaveRule::Platform, plain.clone())
    );
    // Both hold saves: the platform folder, and the old one is named.
    let root = save_root(None, Some(platform.clone()), local, |_| true, |_| true);
    assert_eq!(root.rule, SaveRule::Platform);
    assert_eq!(root.path, platform);
    assert_eq!(
        root.note,
        format!(
            "save folder {} (the platform data folder; the old folder {} is left alone)",
            platform.display(),
            local.display()
        )
    );
    // The platform folder holds saves, the old folder is empty.
    let root = save_root(
        None,
        Some(platform.clone()),
        local,
        |_| true,
        |p| p != local,
    );
    assert_eq!((root.rule, root.note), (SaveRule::Platform, plain));
}

#[test]
fn without_any_folder_the_saves_go_to_the_working_folder() {
    let local = Path::new("saves");
    let root = save_root(None, None, local, |_| false, never);
    assert_eq!(root.path, local);
    assert_eq!(root.rule, SaveRule::Default);
    assert_eq!(
        root.note,
        "save folder saves (no data folder is set: APPDATA on Windows, XDG_DATA_HOME or HOME elsewhere)"
    );
}

#[test]
fn start_up_probes_the_real_folders() {
    let base = fresh();
    let data = base.join("data ü 🗝");
    let data_text = data.to_string_lossy().into_owned();
    // The temporary folder is absolute for the host's own system only, so
    // the real-probe cases name the host system; both variables point to it.
    let (host, other) = if cfg!(windows) {
        ("windows", "linux")
    } else {
        ("linux", "windows")
    };
    let vars = [
        ("APPDATA", data_text.as_str()),
        ("XDG_DATA_HOME", data_text.as_str()),
    ];
    let platform = data.join("rust_and_robbery").join("saves");
    let local = base.join("saves");
    // Nothing on disk: the platform folder, not made yet.
    let root = startup_save_root(None, host, env(&vars), &local);
    assert_eq!(
        (root.path.clone(), root.rule),
        (platform.clone(), SaveRule::Platform)
    );
    assert!(!platform.exists(), "choosing makes no folder");
    // The other system does not take the host's path as absolute.
    assert_eq!(
        startup_save_root(None, other, env(&vars), &local).rule,
        SaveRule::Default
    );
    // An empty old folder and an empty platform folder: the old folder.
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&platform).unwrap();
    let root = startup_save_root(None, host, env(&vars), &local);
    assert_eq!((root.path, root.rule), (local.clone(), SaveRule::Local));
    // A filled old folder and an empty platform folder: the old folder.
    fs::write(local.join(PROFILE_FILE), "{}").unwrap();
    assert_eq!(
        startup_save_root(None, host, env(&vars), &local).rule,
        SaveRule::Local
    );
    // Both filled: the platform folder, the old one named.
    fs::write(platform.join(quicksave_name(MissionId::Mansion)), "{}").unwrap();
    let root = startup_save_root(None, host, env(&vars), &local);
    assert_eq!(root.rule, SaveRule::Platform);
    assert!(root.note.ends_with("is left alone)"), "{}", root.note);
    // No variable: the old folder, as it exists.
    assert_eq!(
        startup_save_root(None, host, env(&[]), &local).rule,
        SaveRule::Local
    );
    fs::remove_dir_all(&local).unwrap();
    assert_eq!(
        startup_save_root(None, host, env(&[]), &local).rule,
        SaveRule::Default
    );
    // --save-dir wins.
    let option = base.join("eigene");
    let root = startup_save_root(Some(&option), host, env(&vars), &local);
    assert_eq!((root.path, root.rule), (option, SaveRule::Option));
    fs::remove_dir_all(base).unwrap();
}

/// A root with `rule` at `path`.
fn root_at(path: &Path, rule: SaveRule) -> SaveRoot {
    SaveRoot {
        path: path.to_path_buf(),
        rule,
        note: String::new(),
    }
}

#[test]
fn the_old_folder_is_named_only_when_the_platform_folder_wins_over_its_saves() {
    // WISH-085: the fact behind the menu notice, beside the unchanged rule.
    let local = Path::new("alte Spielstände 🗝");
    let platform = below("/home/zoë/.local/share");
    for rule in [SaveRule::Option, SaveRule::Local, SaveRule::Default] {
        assert_eq!(left_alone(&root_at(local, rule), local, never), None);
    }
    let root = root_at(&platform, SaveRule::Platform);
    assert_eq!(
        left_alone(&root, local, |p| p == local),
        Some(local.to_path_buf())
    );
    assert_eq!(left_alone(&root, local, |p| p != local), None);
    // It agrees with the line `save_root` prints.
    for old_has_saves in [false, true] {
        let chosen = save_root(
            None,
            Some(platform.clone()),
            local,
            |_| true,
            |p| p != local || old_has_saves,
        );
        let named = chosen.note.contains("is left alone");
        assert_eq!(named, old_has_saves);
        assert_eq!(
            left_alone(&chosen, local, |p| p != local || old_has_saves).is_some(),
            named
        );
    }
}

#[test]
fn the_start_folder_is_the_working_folder() {
    assert_eq!(start_folder(), std::env::current_dir().unwrap());
    assert!(start_folder().is_absolute());
}

#[test]
fn at_start_the_old_folder_is_named_only_while_it_holds_saves_and_the_platform_rule_wins() {
    // WISH-085: the real probe, read once before the first write.
    let local = fresh();
    let platform = fresh().join("rust_and_robbery").join("saves");
    let state = |rule| SaveRootState {
        root: root_at(&platform, rule),
        local_dir: local.clone(),
        prepared: false,
    };
    // An empty old folder: nothing to name.
    assert_eq!(
        OldSaves::at_start(&state(SaveRule::Platform)),
        OldSaves(None)
    );
    fs::write(local.join(PROFILE_FILE), "{}").unwrap();
    assert_eq!(
        OldSaves::at_start(&state(SaveRule::Platform)),
        OldSaves(Some(local.clone()))
    );
    // Any other rule already uses the old folder or a chosen one.
    for rule in [SaveRule::Option, SaveRule::Local, SaveRule::Default] {
        assert_eq!(OldSaves::at_start(&state(rule)), OldSaves(None), "{rule:?}");
    }
    // Probing made no folder.
    assert!(!platform.exists());
    let _ = fs::remove_dir_all(local);
}

#[test]
fn only_the_platform_folder_is_made_before_the_first_write() {
    let base = fresh();
    let local = base.join("saves");
    let platform = base.join("data").join("rust_and_robbery").join("saves");
    let root = root_at(&platform, SaveRule::Platform);
    assert_eq!(prepare_save_root(&root, &local), (platform.clone(), None));
    assert!(platform.is_dir(), "the platform folder is made");
    assert!(!local.exists());
    // The other folders are kept and not made here, even one that cannot
    // be made: the write reports it ("Could not save").
    let blocked = under_a_file(&base);
    for rule in [SaveRule::Option, SaveRule::Local, SaveRule::Default] {
        for path in [&local, &blocked] {
            assert_eq!(
                prepare_save_root(&root_at(path, rule), &local),
                (path.clone(), None)
            );
            assert!(!path.exists(), "{rule:?} {}", path.display());
        }
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_platform_folder_that_cannot_be_made_falls_back_with_the_reason() {
    let base = fresh();
    let local = base.join("saves");
    let blocked = under_a_file(&base);
    let (path, reason) = prepare_save_root(&root_at(&blocked, SaveRule::Platform), &local);
    assert_eq!(path, local);
    let reason = reason.expect("a reason");
    let head = format!("cannot create the save folder {}: ", blocked.display());
    let tail = format!("; saves go to {} instead", local.display());
    assert!(
        reason.starts_with(&head) && reason.ends_with(&tail),
        "{reason}"
    );
    assert!(
        reason.len() > head.len() + tail.len(),
        "the system's reason: {reason}"
    );
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn the_state_waits_only_for_the_platform_folder() {
    let state = SaveRootState::default();
    assert_eq!(state.root.path, Path::new("saves"));
    assert_eq!(state.root.rule, SaveRule::Default);
    assert_eq!(state.local_dir, Path::new("saves"));
    assert!(state.prepared);
    assert_eq!(state.save_dir(), SaveDir::default());
    for (rule, prepared) in [
        (SaveRule::Option, true),
        (SaveRule::Local, true),
        (SaveRule::Platform, false),
        (SaveRule::Default, true),
    ] {
        let path = Path::new("/data/räuber 🗝");
        let state = SaveRootState::from_root(root_at(path, rule));
        assert_eq!(state.prepared, prepared, "{rule:?}");
        assert_eq!(state.local_dir, Path::new("saves"));
        assert_eq!(state.root.rule, rule);
        assert_eq!(state.save_dir(), SaveDir(path.to_path_buf()));
    }
}

/// A state for `root` that falls back to `local`.
fn state_for(root: SaveRoot, local: &Path) -> SaveRootState {
    SaveRootState {
        local_dir: local.to_path_buf(),
        ..SaveRootState::from_root(root)
    }
}

#[test]
fn the_write_folder_is_prepared_once() {
    let base = fresh();
    let local = base.join("saves");
    // Prepared already: the folder in SaveDir, nothing made.
    let mut state = SaveRootState::default();
    let mut dir = SaveDir(base.join("given"));
    assert_eq!(save_dir_for_write(&mut state, &mut dir), base.join("given"));
    assert!(!base.join("given").exists());
    // The platform folder is made at the first write and kept.
    let platform = base.join("data");
    let mut state = state_for(root_at(&platform, SaveRule::Platform), &local);
    let mut dir = state.save_dir();
    assert_eq!(save_dir_for_write(&mut state, &mut dir), platform);
    assert!(platform.is_dir() && state.prepared);
    assert_eq!(dir.0, platform);
    // A platform folder that cannot be made: the local folder, for good.
    let blocked = under_a_file(&base);
    let mut state = state_for(root_at(&blocked, SaveRule::Platform), &local);
    let mut dir = state.save_dir();
    assert_eq!(save_dir_for_write(&mut state, &mut dir), local);
    assert_eq!((dir.0.clone(), state.prepared), (local.clone(), true));
    dir.0 = base.join("moved by a test");
    assert_eq!(
        save_dir_for_write(&mut state, &mut dir),
        base.join("moved by a test")
    );
    fs::remove_dir_all(base).unwrap();
}

/// The notices of this frame.
fn notices(app: &mut App) -> Vec<String> {
    app.world_mut()
        .resource_mut::<Messages<Notify>>()
        .drain()
        .map(|n| n.0)
        .collect()
}

/// A game app whose platform folder cannot be made; saves fall back to
/// `local`.
fn blocked_app(base: &Path, local: &Path) -> App {
    let blocked = under_a_file(base);
    let mut app = game_app();
    let state = state_for(root_at(&blocked, SaveRule::Platform), local);
    app.insert_resource(state.save_dir()).insert_resource(state);
    app
}

#[test]
fn an_app_with_only_a_save_dir_saves_there() {
    let mut app = game_app();
    assert_eq!(
        *app.world().resource::<SaveRootState>(),
        SaveRootState::default()
    );
    let dir = app.world().resource::<SaveDir>().0.clone();
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert!(dir.join(quicksave_name(MissionId::Tutorial)).is_file());
    assert_eq!(app.world().resource::<SaveDir>().0, dir);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quicksave_then_quickload_in_one_frame_find_the_fallback_folder() {
    let base = fresh();
    let local = base.join("saves");
    let mut app = blocked_app(&base, &local);
    notices(&mut app);
    command(&mut app, GameCommand::QuickSave);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(notices(&mut app), ["Quicksaved.", "Quickloaded."]);
    assert!(local.join(quicksave_name(MissionId::Tutorial)).is_file());
    assert_eq!(app.world().resource::<SaveDir>().0, local);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn the_profile_written_first_lands_in_the_fallback_folder() {
    let base = fresh();
    let local = base.join("saves");
    let mut app = blocked_app(&base, &local);
    app.world_mut()
        .write_message(FlowRequest::SetFreeChoice(false));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<crate::flow::MenuNotice>().0, None);
    assert!(local.join(PROFILE_FILE).is_file());
    assert_eq!(app.world().resource::<SaveDir>().0, local);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_new_game_after_a_fallback_clears_the_quicksaves_it_finds() {
    let base = fresh();
    let local = base.join("saves");
    fs::create_dir_all(&local).unwrap();
    let old = local.join(quicksave_name(MissionId::Mansion));
    fs::write(&old, "{}").unwrap();
    let mut app = blocked_app(&base, &local);
    app.world_mut().write_message(FlowRequest::NewGame);
    run(&mut app, 1);
    assert!(local.join(PROFILE_FILE).is_file());
    assert!(
        !old.exists(),
        "the quicksave in the fallback folder is gone"
    );
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_save_dir_that_cannot_be_used_is_kept_not_replaced() {
    let base = fresh();
    let blocked = under_a_file(&base);
    let root = save_root(Some(&blocked), None, &base.join("saves"), never, never);
    let state = SaveRootState::from_root(root);
    let mut app = game_app();
    app.insert_resource(state.save_dir()).insert_resource(state);
    notices(&mut app);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let said = notices(&mut app);
    assert!(said[0].starts_with("Could not save: "), "{said:?}");
    assert_eq!(app.world().resource::<SaveDir>().0, blocked);
    assert!(!base.join("saves").exists());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_finished_job_records_the_profile_in_the_fallback_folder() {
    let base = fresh();
    let local = base.join("saves");
    let mut app = blocked_app(&base, &local);
    app.world_mut()
        .write_message(FlowRequest::Start(MissionId::Tutorial));
    run(&mut app, 1);
    *app.world_mut().resource_mut::<crate::player::Phase>() = crate::player::Phase::Complete;
    run(&mut app, 2);
    assert!(app.world().resource::<crate::flow::Debrief>().0.is_some());
    let notice = app.world().resource::<crate::hud::Notice>().text.clone();
    assert!(!notice.starts_with("Could not save"), "{notice}");
    assert!(local.join(PROFILE_FILE).is_file());
    assert_eq!(app.world().resource::<SaveDir>().0, local);
    fs::remove_dir_all(base).unwrap();
}
