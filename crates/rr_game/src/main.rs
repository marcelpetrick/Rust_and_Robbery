// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust & Robbery entry point: parse the command line and run the game.

use bevy::app::AppExit;

fn main() -> AppExit {
    match rr_game::cli::parse(std::env::args_os().skip(1)) {
        Ok(options) => rr_game::bootstrap::build_app(options).run(),
        Err(message) => {
            eprintln!("rust_and_robbery: {message}");
            eprintln!(
                "usage: rust_and_robbery [--mission tutorial|mansion|warehouse] [--screenshot <path>] [--frames <n>] [--spawn x,y,z,yaw]"
            );
            AppExit::from_code(2)
        }
    }
}
