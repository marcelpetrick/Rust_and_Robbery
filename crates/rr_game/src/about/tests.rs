// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

const WORKSPACE_TOML: &str = include_str!("../../../../Cargo.toml");
const LOCK: &str = include_str!("../../../../Cargo.lock");
const TOOLCHAIN: &str = include_str!("../../../../rust-toolchain.toml");
const DEPENDENCY_DOC: &str = include_str!("../../../../docs/dependencies.md");

/// One piece of TOML text, as far as `[workspace.dependencies]` needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// A bare key or value (`bevy`, `true`, `3`).
    Word(String),
    /// A basic string, without its quotes.
    Str(String),
    /// One of `= , { } [ ]`.
    Punct(char),
}

/// Splits TOML text into tokens. Skips white space and `#` comments; a
/// `#` inside a string stays part of the string.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '#' => while chars.next_if(|&n| n != '\n').is_some() {},
            '"' => {
                let mut s = String::new();
                loop {
                    match chars.next().expect("a closed string") {
                        '"' => break,
                        '\\' => s.push(chars.next().expect("an escaped character")),
                        other => s.push(other),
                    }
                }
                out.push(Token::Str(s));
            }
            '=' | ',' | '{' | '}' | '[' | ']' => out.push(Token::Punct(c)),
            c if c.is_whitespace() => {}
            c => {
                let mut word = c.to_string();
                while let Some(n) =
                    chars.next_if(|n| !n.is_whitespace() && !"=,{}[]#\"".contains(*n))
                {
                    word.push(n);
                }
                out.push(Token::Word(word));
            }
        }
    }
    out
}

/// A TOML value: a string, a table (keys in file order) or anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Str(String),
    Table(Vec<(String, Value)>),
    Other,
}

/// The tokens still to read.
type Rest<'a> = std::iter::Peekable<std::slice::Iter<'a, Token>>;

/// Reads one value from `rest`.
fn value(rest: &mut Rest<'_>) -> Value {
    match rest.next().expect("a value") {
        Token::Str(s) => Value::Str(s.clone()),
        Token::Word(_) => Value::Other,
        Token::Punct('{') => {
            let mut table = Vec::new();
            loop {
                match rest.next().expect("a key or }") {
                    Token::Punct('}') => return Value::Table(table),
                    Token::Punct(',') => {}
                    Token::Word(key) | Token::Str(key) => {
                        assert_eq!(rest.next(), Some(&Token::Punct('=')), "{key} =");
                        table.push((key.clone(), value(rest)));
                    }
                    other @ Token::Punct(_) => panic!("unexpected {other:?} in a table"),
                }
            }
        }
        Token::Punct('[') => loop {
            match rest.peek().expect("an item or ]") {
                Token::Punct(']') => {
                    rest.next();
                    return Value::Other;
                }
                Token::Punct(',') => {
                    rest.next();
                }
                _ => {
                    value(rest);
                }
            }
        },
        other @ Token::Punct(_) => panic!("unexpected {other:?} as a value"),
    }
}

/// The registry entries of `[workspace.dependencies]` in a `Cargo.toml`
/// as (name, version requirement), in file order. Entries with a `path`
/// are the workspace's own crates and are left out. Comments, inline
/// tables over several lines and feature lists do not matter. Anything
/// else in the section stops the test, so no dependency can hide in a line
/// the reader does not understand.
fn registry_dependencies(toml: &str) -> Vec<(String, String)> {
    // A dependency in its own table would be missed below.
    assert!(
        !toml.contains("[workspace.dependencies."),
        "a dependency in its own [workspace.dependencies.<name>] table"
    );
    let (_, section) = toml
        .split_once("[workspace.dependencies]")
        .expect("the section exists");
    let all = tokens(section);
    let mut rest = all.iter().peekable();
    let mut found = Vec::new();
    while let Some(token) = rest.next() {
        let name = match token {
            // The next section header.
            Token::Punct('[') => break,
            Token::Word(name) | Token::Str(name) => name.clone(),
            other @ Token::Punct(_) => panic!("unexpected {other:?} where a dependency starts"),
        };
        assert_eq!(rest.next(), Some(&Token::Punct('=')), "{name} =");
        let version = match value(&mut rest) {
            Value::Str(version) => Some(version),
            Value::Table(keys) if keys.iter().any(|(k, _)| k == "path") => None,
            Value::Table(keys) => Some(
                keys.into_iter()
                    .find_map(|(k, v)| match (k.as_str(), v) {
                        ("version", Value::Str(version)) => Some(version),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{name} has no version")),
            ),
            Value::Other => panic!("{name} has no version"),
        };
        found.extend(version.map(|v| (name, v)));
    }
    found
}

/// The registry entries of this workspace's `[workspace.dependencies]`.
fn workspace_dependencies() -> Vec<(String, String)> {
    registry_dependencies(WORKSPACE_TOML)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
        .collect()
}

#[test]
fn the_dependency_reader_skips_comments_features_and_path_crates() {
    let toml = "[workspace]\r\nmembers = [\"a\"]\r\n\r\n\
[workspace.dependencies]\r\n\
own = { path = \"crates/own\" }\r\n\
# A comment = \"9\", with { and [ in it.\r\n\
big = { version = \"0.20.1\", default-features = false, features = [\r\n\
  \"std\", # the standard library\r\n\
  \"jpeg\",\r\n\
  [\"nested\"],\r\n\
] }\r\n\
late = { features = [\"version\"], version = \"0.30.13\" } # trailing\r\n\
plain = \"1\"\r\n\
\"quoted\" = \"2.0 # not a comment \\\" \"\r\n\
nested = { version = \"3\", target = { inner = 1 } }\r\n\
\r\n\
[workspace.lints.rust]\r\n\
after = \"4\"\r\n";
    assert_eq!(
        registry_dependencies(toml),
        pairs(&[
            ("big", "0.20.1"),
            ("late", "0.30.13"),
            ("plain", "1"),
            ("quoted", "2.0 # not a comment \" "),
            ("nested", "3"),
        ])
    );
    // A last section without a following header ends at the end of the text.
    assert_eq!(
        registry_dependencies("[workspace.dependencies]\nü = \"1.0\"  # ä😀\n"),
        pairs(&[("ü", "1.0")])
    );
}

#[test]
#[should_panic(expected = "git has no version")]
fn a_dependency_without_a_version_stops_the_reader() {
    registry_dependencies("[workspace.dependencies]\ngit = { git = \"https://example.org\" }\n");
}

#[test]
#[should_panic(expected = "flag has no version")]
fn a_dependency_that_is_not_a_string_or_table_stops_the_reader() {
    registry_dependencies("[workspace.dependencies]\nflag = true\n");
}

#[test]
#[should_panic(expected = "where a dependency starts")]
fn a_line_the_reader_does_not_understand_stops_it() {
    registry_dependencies("[workspace.dependencies]\n= \"1\"\n");
}

#[test]
#[should_panic(expected = "a dependency in its own")]
fn a_dependency_in_its_own_table_stops_the_reader() {
    registry_dependencies(
        "[workspace.dependencies]\nserde = \"1\"\n\n[workspace.dependencies.hidden]\nversion = \"2\"\n",
    );
}

#[test]
#[should_panic(expected = "the section exists")]
fn a_manifest_without_the_section_stops_the_reader() {
    registry_dependencies("[workspace]\n");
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
        "Built with Rust 1.100.1, bevy 0.20.1 (MIT OR Apache-2.0), winit 0.30.13 \
(Apache-2.0), serde 1.0.230 (MIT OR Apache-2.0) and serde_json 1.0.157 (MIT OR Apache-2.0)."
    );
}

#[test]
fn the_crates_a_bevy_feature_brings_in_are_the_locked_versions() {
    // The table of docs/dependencies.md for crates that Cargo.toml does not
    // name: each row must give the version that Cargo.lock pins.
    let lock = LOCK.replace("\r\n", "\n");
    let doc = DEPENDENCY_DOC.replace("\r\n", "\n");
    let section = doc
        .split("Crates that a Bevy feature brings in")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").nth(1))
        .expect("the table of crates a Bevy feature brings in");
    let rows: Vec<Vec<&str>> = section
        .lines()
        .skip(2)
        .map(|row| row.split('|').map(str::trim).collect())
        .collect();
    let names: Vec<&str> = rows.iter().map(|cells| cells[1]).collect();
    assert_eq!(names, ["zune-jpeg", "zune-core"]);
    for cells in rows {
        let locked = format!("name = \"{}\"\nversion = \"{}\"\n", cells[1], cells[2]);
        assert!(
            lock.contains(&locked),
            "{} {} is not locked",
            cells[1],
            cells[2]
        );
        assert_eq!(cells[3], "MIT OR Apache-2.0 OR Zlib", "{}", cells[1]);
    }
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
        // Cargo.toml names the exact locked version, as AGENTS.md asks.
        assert_eq!(
            dep.version, req,
            "{dep:?} is not pinned exactly in Cargo.toml"
        );
        let locked = format!("name = \"{}\"\nversion = \"{}\"\n", dep.name, dep.version);
        assert!(lock.contains(&locked), "{dep:?} is not the locked version");
        let row = DEPENDENCY_DOC
            .lines()
            .find(|l| l.starts_with(&format!("| {} |", dep.name)))
            .unwrap_or_else(|| panic!("{} is missing in docs/dependencies.md", dep.name));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        assert_eq!(cells[2], dep.version, "{row}");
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
    let failed = LinkFailed::default();
    assert!(
        LinkOpener::Log
            .open("https://example.org/ä€😀", &failed)
            .is_ok()
    );
    assert!(!failed.take());
}

#[test]
fn a_raised_failure_is_taken_once() {
    let failed = LinkFailed::default();
    assert!(!failed.take());
    failed.raise();
    // A clone shares the flag, like the waiting thread and the menu do.
    assert!(failed.clone().take());
    assert!(!failed.take());
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_with_an_error_raises_the_failure() {
    let run = |code: &str| {
        let failed = LinkFailed::default();
        let child = Command::new("sh")
            .args(["-c", &format!("exit {code}")])
            .spawn()
            .unwrap();
        reap(child, &failed);
        failed.take()
    };
    assert!(run("3"));
    assert!(run("1"));
    assert!(!run("0"));
}

#[test]
fn a_missing_browser_is_an_error_not_a_crash() {
    let missing = LinkOpener::Command {
        program: "rr-no-such-browser-program",
        args: &["--flag"],
    };
    let failed = LinkFailed::default();
    let err = missing.open("https://example.org", &failed).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    // The error is returned at once; nothing waits for a program.
    assert!(!failed.take());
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
    let failed = LinkFailed::default();
    opener.open("https://example.org/a_b", &failed).unwrap();
    let start = std::time::Instant::now();
    while std::fs::read_to_string(&out).unwrap_or_default() != "https://example.org/a_b" {
        assert!(
            start.elapsed().as_secs() < 10,
            "the program never wrote the address"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(unix)]
#[test]
fn a_started_program_that_fails_is_reported_later() {
    // `xdg-open` with no browser set up starts fine and then exits with an
    // error; the waiting thread raises the failure for the menu.
    let opener = LinkOpener::Command {
        program: "sh",
        args: &["-c", "exit 4"],
    };
    let failed = LinkFailed::default();
    opener.open("https://example.org", &failed).unwrap();
    let start = std::time::Instant::now();
    while !failed.take() {
        assert!(start.elapsed().as_secs() < 10, "the failure never came");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
