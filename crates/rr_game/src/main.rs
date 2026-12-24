// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust & Robbery entry point: parse the command line, choose the save
//! folder and run the game.

#![deny(clippy::print_stdout, clippy::print_stderr)]

use bevy::app::AppExit;
use rr_game::cli::{stderr_line, stdout_line};

fn main() -> AppExit {
    let options = match rr_game::cli::parse(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            stderr_line(&format!(
                "rust_and_robbery: {message}\n{}",
                rr_game::cli::USAGE
            ));
            return AppExit::from_code(2);
        }
    };
    // WISH-025: say which build runs before the engine logs anything.
    // A closed stdout must not stop the game (`stdout_line`).
    stdout_line(&rr_game::version::current());
    if options.version {
        return AppExit::Success;
    }
    if let Err(message) = rr_game::cli::prepare_record_dir(&options) {
        stderr_line(&format!("rust_and_robbery: {message}"));
        return AppExit::from_code(2);
    }
    // WISH-081: choose the save folder and say which one, on stderr, as
    // stdout carries the version line and the run's reports. A closed
    // stderr must not stop the game either (`stderr_line`).
    let root = rr_game::savegame::startup_save_root(
        options.save_dir.as_deref(),
        std::env::consts::OS,
        |name: &str| std::env::var_os(name),
        std::path::Path::new(rr_game::savegame::LOCAL_SAVES),
    );
    stderr_line(&format!("rust_and_robbery: {}", root.note));
    rr_game::bootstrap::build_app(rr_game::cli::LaunchOptions {
        save_root: Some(root),
        ..options
    })
    .run()
}
