// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust & Robbery entry point: parse the command line and run the game.

use bevy::app::AppExit;
use std::io::Write;

fn main() -> AppExit {
    let options = match rr_game::cli::parse(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("rust_and_robbery: {message}");
            eprintln!("{}", rr_game::cli::USAGE);
            return AppExit::from_code(2);
        }
    };
    // WISH-025: say which build runs before the engine logs anything.
    // A closed stdout must not stop the game, so the result is ignored.
    let _ = writeln!(std::io::stdout().lock(), "{}", rr_game::version::current());
    if options.version {
        return AppExit::Success;
    }
    if let Err(message) = rr_game::cli::prepare_record_dir(&options) {
        eprintln!("rust_and_robbery: {message}");
        return AppExit::from_code(2);
    }
    rr_game::bootstrap::build_app(options).run()
}
