// SPDX-License-Identifier: GPL-3.0-or-later
//! Scripted input for end-to-end runs: `--script <file>`.
//!
//! A script is a small text file of timed logical actions. Each line holds
//! a frame number (counted from the start of the run), a command and,
//! for most commands, one word:
//!
//! ```text
//! # Start a new game from the main menu.
//! 10 menu down
//! 20 menu confirm
//! 40 press quicksave
//! 50 hold forward
//! 110 release forward
//! 120 report
//! 130 exit
//! ```
//!
//! - `press <action>` holds an action for one frame, `hold` and `release`
//!   keep it down until released. Actions go through [`VirtualInput`], the
//!   same action layer the keyboard feeds.
//! - `menu <up|down|confirm|back>` sends one menu key, the same
//!   [`MenuNav`] message the keyboard produces on menu screens.
//! - `report` prints one line with the screen, the mission, the phase,
//!   whether the game is paused, the player's position, the notices,
//!   the spoken bark on screen and whether the journal is open (see
//!   [`report_line`]).
//! - `journal` prints the journal of the running mission, one
//!   `journal: ` line per entry, with marks `[x]` done, `[>]` now and
//!   `[ ]` open. It reads the state only, so it also works with
//!   `--autoplay`.
//! - `exit` ends the run with exit code 0. It is refused with `--autoplay`,
//!   where the scripted player's result sets the exit code.
//!
//! A leading byte order mark (U+FEFF) is skipped. Empty lines and lines
//! starting with `#` are ignored. Frames may repeat
//! but must not go down. When `--autoplay` runs too, the scripted player
//! owns the gameplay keys while a level is on screen; the script then
//! drives only the menus.

use crate::flow::{MenuNotice, Screen};
use crate::graphics::GraphicsQuality;
use crate::hud::{Notice, Subtitles};
use crate::input::{Action, ReadInput, VirtualInput};
use crate::journal::{JournalNote, journal_of};
use crate::menu::MenuNav;
use crate::menu::view::saves_notice;
use crate::mission_level::SelectedMission;
use crate::player::{Overlay, Phase, PlayerState};
use crate::savegame::{OldSaves, SaveDir, start_folder};
use bevy::app::AppExit;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_core::menu::MenuInput;
use std::time::Duration;

/// Script names of the actions, as written in a script.
pub const ACTION_NAMES: [(&str, Action); 33] = [
    ("forward", Action::Forward),
    ("back", Action::Back),
    ("left", Action::Left),
    ("right", Action::Right),
    ("jump", Action::Jump),
    ("crouch", Action::Crouch),
    ("sprint", Action::Sprint),
    ("lean-left", Action::LeanLeft),
    ("lean-right", Action::LeanRight),
    ("interact", Action::Interact),
    ("attack", Action::Primary),
    ("cancel", Action::Cancel),
    ("slot-1", Action::Slot1),
    ("slot-2", Action::Slot2),
    ("slot-3", Action::Slot3),
    ("broadhead-arrow", Action::BroadheadArrow),
    ("water-arrow", Action::WaterArrow),
    ("fire-arrow", Action::FireArrow),
    ("blunt-arrow", Action::BluntArrow),
    ("poison-arrow", Action::PoisonArrow),
    ("next-arrow", Action::NextArrow),
    ("previous-arrow", Action::PrevArrow),
    ("eat", Action::Eat),
    ("throw-meat", Action::ThrowMeat),
    ("map", Action::Map),
    ("inventory", Action::Inventory),
    ("journal", Action::Journal),
    ("quicksave", Action::QuickSave),
    ("quickload", Action::QuickLoad),
    ("restart", Action::Restart),
    ("debug-overlay", Action::DebugOverlay),
    ("pause", Action::Pause),
    ("quit", Action::Quit),
];

/// Script names of the menu keys.
pub const MENU_NAMES: [(&str, MenuInput); 4] = [
    ("up", MenuInput::Up),
    ("down", MenuInput::Down),
    ("confirm", MenuInput::Confirm),
    ("back", MenuInput::Back),
];

/// What a script line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Hold the action for one frame.
    Press(Action),
    /// Hold the action until released.
    Hold(Action),
    /// Let go of the action.
    Release(Action),
    /// Send one menu key.
    Menu(MenuInput),
    /// Print the state line.
    Report,
    /// Print the journal.
    Journal,
    /// End the run with exit code 0.
    Exit,
}

/// One timed line of a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// Frame on which the step happens, counted from 0.
    pub frame: u32,
    /// What happens.
    pub step: Step,
}

/// A parsed input script.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Script {
    /// The commands in frame order.
    pub commands: Vec<Command>,
}

/// The action with this script name.
pub fn action_named(name: &str) -> Option<Action> {
    ACTION_NAMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, a)| *a)
}

/// The menu key with this script name.
pub fn menu_key_named(name: &str) -> Option<MenuInput> {
    MENU_NAMES.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

/// Parses the step of a line from its command word and argument.
fn parse_step(command: &str, argument: Option<&str>) -> Result<Step, String> {
    let action = |make: fn(Action) -> Step| {
        let name = argument.ok_or_else(|| format!("{command} needs an action"))?;
        action_named(name)
            .map(make)
            .ok_or_else(|| format!("unknown action {name:?}"))
    };
    let bare = |step: Step| match argument {
        None => Ok(step),
        Some(extra) => Err(format!("{command} takes no argument, got {extra:?}")),
    };
    match command {
        "press" => action(Step::Press),
        "hold" => action(Step::Hold),
        "release" => action(Step::Release),
        "menu" => {
            let name = argument.ok_or("menu needs a key (up, down, confirm or back)")?;
            menu_key_named(name).map(Step::Menu).ok_or_else(|| {
                format!("unknown menu key {name:?} (expected up, down, confirm or back)")
            })
        }
        "report" => bare(Step::Report),
        "journal" => bare(Step::Journal),
        "exit" => bare(Step::Exit),
        other => Err(format!(
            "unknown command {other:?} (expected press, hold, release, menu, report, journal or exit)"
        )),
    }
}

/// Parses one non-empty, non-comment line.
fn parse_line(line: &str) -> Result<Command, String> {
    let mut words = line.split_whitespace();
    let frame_word = words.next().unwrap_or_default();
    let frame: u32 = frame_word
        .parse()
        .map_err(|_| format!("expected a frame number, got {frame_word:?}"))?;
    let command = words.next().ok_or("a frame needs a command")?;
    let argument = words.next();
    if let Some(extra) = words.next() {
        return Err(format!("unexpected {extra:?} at the end"));
    }
    Ok(Command {
        frame,
        step: parse_step(command, argument)?,
    })
}

/// Parses a script.
///
/// # Errors
///
/// A message naming the first bad line (counted from 1): a missing or
/// malformed frame, an unknown command, action or menu key, a missing or
/// extra word, or a frame lower than the one before.
pub fn parse_script(text: &str) -> Result<Script, String> {
    let mut commands: Vec<Command> = Vec::new();
    // A byte order mark that some editors write first is not text.
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = index + 1;
        let command = parse_line(line).map_err(|e| format!("line {at}: {e}"))?;
        if let Some(last) = commands.last().filter(|c| c.frame > command.frame) {
            return Err(format!(
                "line {at}: frame {} comes after frame {}",
                command.frame, last.frame
            ));
        }
        commands.push(command);
    }
    Ok(Script { commands })
}

/// Name of a screen in the report line.
pub fn screen_name(screen: Screen) -> String {
    match screen {
        Screen::MainMenu => "main menu".to_string(),
        Screen::Briefing(id) => format!("briefing {id}"),
        Screen::Game => "game".to_string(),
    }
}

/// Name of a phase in the report line.
pub fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Playing => "playing",
        Phase::Dead => "dead",
        Phase::Complete => "complete",
    }
}

/// Everything the report line shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// App frame.
    pub frame: u32,
    /// What is on screen.
    pub screen: Screen,
    /// The mission of the level.
    pub mission: MissionId,
    /// Where the mission stands.
    pub phase: Phase,
    /// The pause menu (or a menu screen) stops the level.
    pub paused: bool,
    /// The player's feet.
    pub feet: Vec3,
    /// The notice on screen in the level, if any.
    pub notice: Option<String>,
    /// The bark (a short spoken line) on screen, as "Speaker: text".
    pub bark: Option<String>,
    /// The message on the menu card, if any.
    pub menu_notice: Option<String>,
    /// The journal card is open.
    pub journal: bool,
    /// The "Journal updated" note on screen, if any.
    pub journal_note: Option<String>,
    /// The graphics preset in use (WISH-084).
    pub quality: GraphicsQuality,
    /// The old-saves notice of the main menu, if any (WISH-085).
    pub saves_notice: Option<String>,
}

/// The one-line state report, for example
/// `script: frame 120 | screen game | mission tutorial | phase playing |
/// paused no | at -16.40,0.00,-10.40 | notice "Quicksaved." | bark none |
/// menu notice none | journal closed | journal note none | quality high |
/// saves notice none`.
pub fn report_line(r: &Report) -> String {
    let quoted = |t: &Option<String>| t.as_ref().map_or("none".to_string(), |t| format!("{t:?}"));
    format!(
        "script: frame {} | screen {} | mission {} | phase {} | paused {} | at {:.2},{:.2},{:.2} | notice {} | bark {} | menu notice {} | journal {} | journal note {} | quality {} | saves notice {}",
        r.frame,
        screen_name(r.screen),
        r.mission,
        phase_name(r.phase),
        if r.paused { "yes" } else { "no" },
        r.feet.x,
        r.feet.y,
        r.feet.z,
        quoted(&r.notice),
        quoted(&r.bark),
        quoted(&r.menu_notice),
        if r.journal { "open" } else { "closed" },
        quoted(&r.journal_note),
        r.quality.name(),
        quoted(&r.saves_notice),
    )
}

/// The script being played and how far it got.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptRun {
    /// The script.
    pub script: Script,
    /// Index of the next command.
    pub next: usize,
    /// Actions pressed last frame, released on this one.
    pub release: Vec<Action>,
    /// Lines printed by `report`, in order.
    pub reports: Vec<String>,
    /// The run was told to quit: no more steps (BUG-003).
    pub stopped: bool,
}

/// Collects the report of this frame.
pub fn report(world: &World, frame: u32) -> Report {
    Report {
        frame,
        screen: *world.resource::<Screen>(),
        mission: world.resource::<SelectedMission>().0,
        phase: *world.resource::<Phase>(),
        paused: world.resource::<Overlay>().is_paused(),
        feet: world.resource::<PlayerState>().position(),
        notice: world
            .get_resource::<Notice>()
            .filter(|n| n.left > 0.0)
            .map(|n| n.text.clone()),
        bark: world.resource::<Subtitles>().bark_text(),
        menu_notice: world.resource::<MenuNotice>().0.clone(),
        journal: *world.resource::<Overlay>() == Overlay::Journal,
        journal_note: world
            .get_resource::<JournalNote>()
            .filter(|n| n.left > 0.0)
            .map(|n| n.text.clone()),
        quality: *world.resource::<GraphicsQuality>(),
        saves_notice: saves_notice(
            &world.resource::<SaveDir>().0,
            world.resource::<OldSaves>().0.as_deref(),
            &start_folder(),
        ),
    }
}

/// Carries out the commands due on this frame.
pub fn run_script(world: &mut World) {
    let frame = world.resource::<FrameCount>().0;
    world.resource_scope(|world, mut run: Mut<ScriptRun>| {
        if run.stopped {
            return;
        }
        for action in std::mem::take(&mut run.release) {
            world.resource_mut::<VirtualInput>().set(action, false);
        }
        while let Some(command) = run.script.commands.get(run.next).copied() {
            if command.frame > frame {
                break;
            }
            run.next += 1;
            match command.step {
                Step::Press(action) => {
                    world.resource_mut::<VirtualInput>().set(action, true);
                    run.release.push(action);
                }
                Step::Hold(action) => world.resource_mut::<VirtualInput>().set(action, true),
                Step::Release(action) => world.resource_mut::<VirtualInput>().set(action, false),
                Step::Menu(key) => {
                    world.write_message(MenuNav(key));
                }
                Step::Report => {
                    let line = report_line(&report(world, frame));
                    crate::cli::stdout_line(&line);
                    run.reports.push(line);
                }
                Step::Journal => {
                    for line in journal_of(world).lines() {
                        let line = format!("journal: {line}");
                        crate::cli::stdout_line(&line);
                        run.reports.push(line);
                    }
                }
                Step::Exit => {
                    world.write_message(AppExit::Success);
                }
            }
        }
    });
}

/// Plays a script from the first frame on. Game time advances by exactly
/// one 60th of a second per frame, so frame numbers mean the same game
/// time however fast the machine runs.
#[derive(Debug, Clone, Default)]
pub struct ScriptPlugin(pub Script);

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ScriptRun {
            script: self.0.clone(),
            ..ScriptRun::default()
        })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .add_systems(PreUpdate, run_script.before(ReadInput));
    }
}

#[cfg(test)]
mod tests;
