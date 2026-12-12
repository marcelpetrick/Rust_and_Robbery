// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

const WORKSPACE_TOML: &str = include_str!("../../../../Cargo.toml");
const LOCK: &str = include_str!("../../../../Cargo.lock");
const TOOLCHAIN: &str = include_str!("../../../../rust-toolchain.toml");
const DEPENDENCY_DOC: &str = include_str!("../../../../docs/dependencies.md");

/// The non-path entries of `[workspace.dependencies]` as (name, version
/// requirement).
fn workspace_dependencies() -> Vec<(String, String)> {
    let section = WORKSPACE_TOML
        .split("[workspace.dependencies]")
        .nth(1)
        .expect("the section exists");
    section
        .lines()
        .take_while(|l| !l.starts_with('['))
        .filter(|l| !l.trim().is_empty() && !l.contains("path ="))
        .map(|l| {
            let (name, spec) = l.split_once(" = ").expect("name = spec");
            let req = spec
                .split('"')
                .nth(1)
                .expect("a quoted version requirement");
            (name.trim().to_string(), req.to_string())
        })
        .collect()
}

#[test]
fn the_rust_version_is_read_from_rustc() {
    assert_eq!(
        rust_version("rustc 1.100.1 (0123abcd 2026-11-20)"),
        "1.100.1"
    );
    assert_eq!(rust_version("rustc 1.101.0-beta.2"), "1.101.0-beta.2");
    assert_eq!(rust_version("rustc"), "unknown");
    assert_eq!(rust_version("cargo 1.100.1"), "unknown");
    assert_eq!(rust_version(""), "unknown");
}

#[test]
fn this_build_names_the_pinned_toolchain() {
    let channel = TOOLCHAIN
        .lines()
        .find_map(|l| l.strip_prefix("channel = "))
        .expect("a pinned channel")
        .trim_matches('"');
    assert_eq!(rust_version(RUSTC_VERSION_OUTPUT), channel);
    assert!(
        this_build_line().starts_with(&format!("Built with Rust {channel}, bevy 0.20.1 (")),
        "{}",
        this_build_line()
    );
}

#[test]
fn the_libraries_line_joins_the_names_like_a_sentence() {
    let dep = |name| Dependency {
        name,
        version: "1.2.3",
        license: "MIT",
    };
    assert_eq!(built_with_line("1.9.0", &[]), "Built with Rust 1.9.0.");
    assert_eq!(
        built_with_line("1.9.0", &[dep("a")]),
        "Built with Rust 1.9.0 and a 1.2.3 (MIT)."
    );
    assert_eq!(
        built_with_line("1.9.0", &[dep("a"), dep("b")]),
        "Built with Rust 1.9.0, a 1.2.3 (MIT) and b 1.2.3 (MIT)."
    );
    assert_eq!(
        built_with_line("1.100.1", &DEPENDENCIES),
        "Built with Rust 1.100.1, bevy 0.20.1 (MIT OR Apache-2.0), serde 1.0.230 \
(MIT OR Apache-2.0) and serde_json 1.0.157 (MIT OR Apache-2.0)."
    );
}

#[test]
fn the_list_matches_cargo_toml_cargo_lock_and_the_dependency_page() {
    // A dependency added, removed or updated without this list fails here.
    let declared = workspace_dependencies();
    let names: Vec<&str> = declared.iter().map(|(n, _)| n.as_str()).collect();
    // A Windows checkout can turn the line ends into CRLF.
    let lock = LOCK.replace("\r\n", "\n");
    let listed: Vec<&str> = DEPENDENCIES.iter().map(|d| d.name).collect();
    assert_eq!(listed, names);
    for (dep, (_, req)) in DEPENDENCIES.iter().zip(&declared) {
        assert!(
            dep.version.starts_with(req.as_str()),
            "{dep:?} does not fit {req}"
        );
        let locked = format!("name = \"{}\"\nversion = \"{}\"\n", dep.name, dep.version);
        assert!(lock.contains(&locked), "{dep:?} is not the locked version");
        let row = DEPENDENCY_DOC
            .lines()
            .find(|l| l.starts_with(&format!("| {} |", dep.name)))
            .unwrap_or_else(|| panic!("{} is missing in docs/dependencies.md", dep.name));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        assert_eq!(cells[3], dep.license, "{row}");
    }
}

#[test]
fn each_system_has_its_browser_command() {
    assert_eq!(
        LinkOpener::for_os("linux"),
        LinkOpener::Command {
            program: "xdg-open",
            args: &[]
        }
    );
    assert_eq!(LinkOpener::for_os("freebsd"), LinkOpener::for_os("linux"));
    assert_eq!(
        LinkOpener::for_os("macos"),
        LinkOpener::Command {
            program: "open",
            args: &[]
        }
    );
    assert_eq!(
        LinkOpener::for_os("windows"),
        LinkOpener::Command {
            program: "cmd",
            args: &["/C", "start", ""]
        }
    );
    assert_eq!(
        LinkOpener::system(),
        LinkOpener::for_os(std::env::consts::OS)
    );
    assert_eq!(LinkOpener::default(), LinkOpener::Log);
}

#[test]
fn the_log_opener_opens_nothing_and_succeeds() {
    assert!(LinkOpener::Log.open("https://example.org/ä€😀").is_ok());
}

#[test]
fn a_missing_browser_is_an_error_not_a_crash() {
    let missing = LinkOpener::Command {
        program: "rr-no-such-browser-program",
        args: &["--flag"],
    };
    let err = missing.open("https://example.org").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
}

#[cfg(unix)]
#[test]
fn a_started_program_gets_the_address_and_is_not_waited_for() {
    // `sh -c 'printf %s "$0" > file'` writes its first argument, the
    // address, into a file; the opener returns before it is reaped.
    let dir = crate::testing::temp_save_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("address.txt");
    let script: &'static str =
        Box::leak(format!("printf %s \"$0\" > '{}'", out.display()).into_boxed_str());
    let args: &'static [&'static str] = Box::leak(vec!["-c", script].into_boxed_slice());
    let opener = LinkOpener::Command {
        program: "sh",
        args,
    };
    opener.open("https://example.org/a_b").unwrap();
    let start = std::time::Instant::now();
    while std::fs::read_to_string(&out).unwrap_or_default() != "https://example.org/a_b" {
        assert!(
            start.elapsed().as_secs() < 10,
            "the program never wrote the address"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
