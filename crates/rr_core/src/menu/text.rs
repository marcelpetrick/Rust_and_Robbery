// SPDX-License-Identifier: GPL-3.0-or-later
//! Every fixed string the main menu shows, in one place, so the game can
//! check that its font has a glyph for each character (see
//! [`super::required_glyphs`]).

/// Game title, also the title of the main page.
pub const TITLE: &str = "Rust & Robbery";
/// Line under the title on the main page.
pub const TAGLINE: &str = "A quiet hand is a rich hand.";

/// Entry label: resume the newest quicksave.
pub const CONTINUE: &str = "Continue";
/// Entry label: start over at the tutorial.
pub const NEW_GAME: &str = "New game";
/// Entry label: the mission list.
pub const MISSIONS: &str = "Missions";
/// Entry label and page title: the key bindings.
pub const CONTROLS: &str = "Controls";
/// Entry label and page title: the credits.
pub const CREDITS_LABEL: &str = "Credits";
/// Entry label and page title: who made the game and with what (WISH-028).
pub const ABOUT_LABEL: &str = "About";
/// Entry label: leave the game.
pub const QUIT: &str = "Quit";
/// Entry label and page title: the graphics presets (WISH-084).
pub const GRAPHICS: &str = "Graphics";
/// Why Continue is greyed out.
pub const CONTINUE_DISABLED: &str = "Nothing to continue. You have not stolen anything yet.";

/// Title of the mission list.
pub const MISSIONS_TITLE: &str = "Jobs";
/// Line under the mission list title.
pub const MISSIONS_NOTE: &str =
    "Pick a job and press Enter to read the briefing. Wrenna pays on delivery, not on enthusiasm.";
/// Line under the controls title. The rows come from the game's bindings.
pub const CONTROLS_NOTE: &str =
    "Your fingers will learn these. Old Benedikt's did, eventually, after the incident.";
/// Title of the new-game confirmation.
pub const CONFIRM_TITLE: &str = "Start over?";
/// Body of the new-game confirmation.
pub const CONFIRM_TEXT: &str = "You already have a career. A new game sends you back to the \
practice yard and forgets every job you did. Old Benedikt will pretend he has never met you. \
He is very good at that.";
/// Confirmation answer: wipe the progress.
pub const CONFIRM_YES: &str = "Yes, start over";
/// Confirmation answer: keep the progress.
pub const CONFIRM_NO: &str = "No, keep my ill-gotten gains";

/// The free choice row of the job board while every job is open (WISH-036).
pub const FREE_CHOICE_ON: &str = "Free choice of jobs: on";
/// The free choice row while jobs open in campaign order.
pub const FREE_CHOICE_OFF: &str = "Free choice of jobs: off";
/// What free choice does while it is on.
pub const FREE_CHOICE_ON_NOTE: &str =
    "Any job, any order. Wrenna hires anyone who can carry a sack. Press Enter to switch.";
/// What free choice does while it is off.
pub const FREE_CHOICE_OFF_NOTE: &str =
    "Jobs open one at a time, in order, as Wrenna learns to trust you. Press Enter to switch.";

/// Line under the Graphics title.
pub const GRAPHICS_NOTE: &str =
    "How hard the painters work. Enter switches at once and keeps the choice for the next night.";
/// Row label of the low preset.
pub const GRAPHICS_LOW: &str = "Low";
/// Row label of the medium preset.
pub const GRAPHICS_MEDIUM: &str = "Medium";
/// Row label of the high preset.
pub const GRAPHICS_HIGH: &str = "High";
/// Row label of the ultra preset.
pub const GRAPHICS_ULTRA: &str = "Ultra";
/// What the low preset does.
pub const GRAPHICS_LOW_NOTE: &str =
    "Cheap smooth edges, no torch shadows, fewer small stones. For tired machines.";
/// What the medium preset does.
pub const GRAPHICS_MEDIUM_NOTE: &str =
    "Smooth edges and soft moon shadows; the two nearest torches cast shadows.";
/// What the high preset does.
pub const GRAPHICS_HIGH_NOTE: &str =
    "Shaded corners, clean edges, three torch shadows. The house recommends it.";
/// What the ultra preset does.
pub const GRAPHICS_ULTRA_NOTE: &str =
    "Everything: steady edges, six torch shadows, contact shadows. Bring a strong machine.";
/// Mark after the label of the preset on screen now.
pub const GRAPHICS_IN_USE: &str = "(in use)";
/// Mark after the label of the saved preset while another one is in use.
pub const GRAPHICS_SAVED: &str = "(saved)";
/// Shown while the command line chose another preset than the saved one.
pub const GRAPHICS_OVERRIDE: &str =
    "This run uses the preset from the command line. The saved one returns at the next start.";

/// Detail of a playable mission that is not completed.
pub const MISSION_OPEN: &str = "Not done yet. The job is waiting.";
/// Detail of a completed mission without a recorded best run.
pub const MISSION_DONE_NO_RECORD: &str = "Done. Nobody wrote down the numbers.";
/// Start of a best-run detail: "Best haul: 340 crowns. Fastest: 12:05."
pub const BEST_LOOT: &str = "Best haul:";
/// Middle of a best-run detail, between the loot and the time.
pub const BEST_CROWNS: &str = "crowns. Fastest:";

/// Why the tutorial would be locked. It never is.
pub const LOCKED_TUTORIAL: &str =
    "The practice yard is never locked. Old Benedikt lost the key years ago.";
/// Why the mansion is locked before the tutorial is done.
pub const LOCKED_MANSION: &str = "Wrenna does not hire strangers. Finish the practice yard first.";
/// Why the warehouse is locked before the mansion is done.
pub const LOCKED_WAREHOUSE: &str = "The Harbour Guild only fears thieves with a reputation. \
Rob the merchant's mansion first.";

/// The credits page, one line each.
pub const CREDITS: [&str; 7] = [
    "A game about taking things that are not yours, written in a language that makes you \
return what you borrow.",
    "Levels, sounds, jokes and most textures are made by the project, in code, plus CC0 textures from ambientCG.",
    "Built with Rust and the Bevy engine.",
    "Free software under the GNU GPL, version 3 or later. Steal this game. Legally.",
    "Gerald, the practice guard, appears courtesy of himself.",
    "No dogs were bribed during development. Several were offered meat.",
    "Thank you for playing. Please return anything you stole on the way out.",
];

/// The project page that the About page opens in the browser.
pub const PROJECT_URL: &str = "https://github.com/marcelpetrick/Rust_and_Robbery";
/// The author's mail address, as shown on the About page.
pub const AUTHOR_MAIL: &str = "mail@marcelpetrick.it";

/// The fixed lines of the About page, one line each. The game adds the
/// version line before them and the libraries it is built with after them.
pub const ABOUT: [&str; 6] = [
    "Made by Garlic Buddies. The guards can smell us coming, which is why we make games instead.",
    "Author: Marcel Petrick, mail@marcelpetrick.it",
    "Project page: https://github.com/marcelpetrick/Rust_and_Robbery",
    "License: GPL-3.0-or-later. Copy it, change it, share it. The silverware stays.",
    "Fonts: IM Fell English and UnifrakturMaguntia, under the SIL Open Font License.",
    "Art and sound: made by the game, in code, plus CC0 textures from ambientCG.",
];
/// The row on the About page that opens the project page.
pub const OPEN_PROJECT_PAGE: &str = "Open the project page";
/// Shown on the About page when no browser could be started.
pub const OPEN_FAILED: &str = "Could not open the browser. The address is shown above.";

/// Characters that numbers in dynamic text can add (loot and clock).
pub const NUMBER_GLYPHS: &str = "0123456789:";
