// SPDX-License-Identifier: GPL-3.0-or-later
//! Full-screen overlays in the level: the pause menu, the death screen and
//! the mission summary with its debrief.
//!
//! The pause menu is the menu's parchment card laid over the darkened
//! game (see [`crate::menu`]); game time stands still behind it. Its
//! entries can be chosen with W/S or the arrows and Enter, with the mouse,
//! or with their own keys, named in the captions: pause again to resume,
//! J for the journal (which then shows instead of the pause card), F5 and
//! F9 to save and load, R to restart, Q to quit.
//! On the death screen the quickload key loads, the restart key starts
//! over and Esc goes to the main menu. On the summary Enter or Esc goes to
//! the job board and the restart key replays the job. The reward comes
//! only from [`rr_core::mission::mission_reward`].

use crate::flow::{Debrief, DebriefInfo, FlowRequest, Screen, debrief_line};
use crate::hud::{RUST_RED, SOOT, set_text};
use crate::input::{Action, ActionState, InputBindings};
use crate::interact::Mission;
use crate::menu::fonts::MenuFonts;
use crate::menu::view::{
    LIST_KEYS, Layout, READ_KEYS, RowAction, RowView, ScreenView, Stamp, control_pairs, menu_keys,
};
use crate::menu::{MenuArt, RowClicked, RowHovered, RowOwner, Style, spawn_card};
use crate::player::{GameCommand, Overlay, Phase};
use crate::tutorial::clock;
use crate::vitals::{DeathCause, death_text};
use bevy::app::AppExit;
use bevy::input::ButtonInput;
use bevy::prelude::*;
use rr_core::menu::{MenuInput, text};
use rr_core::mission::{MissionState, mission_reward};

/// Title of the pause card.
pub const PAUSE_TITLE: &str = "Paused";
/// Line under the pause title.
pub const PAUSE_LINE: &str = "The guards will wait. They are paid by the hour.";

/// Ask to start the mission over.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartRequest;

/// A pause menu entry was chosen (clicked, picked with Enter, or with its
/// key).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuChoice(pub MenuButton);

/// A pause menu entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    /// Back to the game.
    Resume,
    /// The journal, over the paused game.
    Journal,
    /// Write the quicksave.
    QuickSave,
    /// Load the quicksave.
    QuickLoad,
    /// Start the mission over.
    Restart,
    /// Show the key bindings.
    Controls,
    /// Leave the level for the main menu.
    QuitToMenu,
    /// Leave the game.
    Quit,
}

impl MenuButton {
    /// Every entry, top to bottom.
    pub const ALL: [Self; 8] = [
        Self::Resume,
        Self::Journal,
        Self::QuickSave,
        Self::QuickLoad,
        Self::Restart,
        Self::Controls,
        Self::QuitToMenu,
        Self::Quit,
    ];

    /// The key action that picks this entry, if it has one.
    pub fn key(self) -> Option<Action> {
        match self {
            Self::Resume => Some(Action::Pause),
            Self::Journal => Some(Action::Journal),
            Self::QuickSave => Some(Action::QuickSave),
            Self::QuickLoad => Some(Action::QuickLoad),
            Self::Restart => Some(Action::Restart),
            Self::Quit => Some(Action::Quit),
            Self::Controls | Self::QuitToMenu => None,
        }
    }

    /// Entry caption.
    pub fn caption(self) -> &'static str {
        match self {
            Self::Resume => "Resume",
            Self::Journal => "Journal",
            Self::QuickSave => "Quicksave",
            Self::QuickLoad => "Quickload",
            Self::Restart => "Restart",
            Self::Controls => "Controls",
            Self::QuitToMenu => "Quit to main menu",
            Self::Quit => "Quit",
        }
    }
}

/// The pause menu's highlight and page.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PauseMenu {
    /// Index of the highlighted entry.
    pub selected: usize,
    /// The controls page is open.
    pub controls: bool,
}

/// Marks the pause overlay.
#[derive(Component, Debug, Clone, Copy)]
pub struct PauseOverlay;

/// Where the pause card is drawn.
#[derive(Component, Debug, Clone, Copy)]
pub struct PauseSlot;

/// Marks the death or summary overlay.
#[derive(Component, Debug, Clone, Copy)]
pub struct EndOverlay;

/// Marks the death or summary text.
#[derive(Component, Debug, Clone, Copy)]
pub struct EndText;

/// Caption of a menu entry with its key, for example `Quit (Q)`.
pub fn menu_label(button: MenuButton, bindings: &InputBindings) -> String {
    match button.key() {
        Some(key) => format!("{} ({})", button.caption(), bindings.label(key)),
        None => button.caption().to_string(),
    }
}

/// The pause card.
pub fn pause_view(menu: &PauseMenu, bindings: &InputBindings) -> ScreenView {
    let row = |label: String, selected: bool, action: RowAction| RowView {
        label,
        detail: None,
        selected,
        enabled: true,
        stamp: Stamp::None,
        action,
    };
    if menu.controls {
        return ScreenView {
            layout: Layout::Card,
            title: text::CONTROLS.to_string(),
            body: vec![text::CONTROLS_NOTE.to_string()],
            pairs: control_pairs(bindings),
            rows: vec![row(
                crate::menu::view::BACK.to_string(),
                true,
                RowAction::Back,
            )],
            footer: READ_KEYS.to_string(),
        };
    }
    ScreenView {
        layout: Layout::Card,
        title: PAUSE_TITLE.to_string(),
        body: vec![PAUSE_LINE.to_string()],
        pairs: Vec::new(),
        rows: MenuButton::ALL
            .iter()
            .enumerate()
            .map(|(i, b)| {
                row(
                    menu_label(*b, bindings),
                    i == menu.selected,
                    RowAction::Pick(i),
                )
            })
            .collect(),
        footer: LIST_KEYS.to_string(),
    }
}

/// Every word of the pause menu (for the font check).
pub fn all_pause_text(bindings: &InputBindings) -> Vec<String> {
    let mut out = vec![PAUSE_LINE.to_string()];
    for controls in [false, true] {
        let v = pause_view(
            &PauseMenu {
                selected: 0,
                controls,
            },
            bindings,
        );
        out.extend(v.rows.into_iter().map(|r| r.label));
        out.push(v.footer);
    }
    out
}

/// Text of the death screen.
pub fn death_screen(cause: &DeathCause, bindings: &InputBindings) -> String {
    format!(
        "{}\n\n{} to load, {} to restart, {} for the main menu",
        death_text(cause.0),
        bindings.label(Action::QuickLoad),
        bindings.label(Action::Restart),
        bindings.label(Action::Pause),
    )
}

/// Text of the mission summary, with the contact's debrief once the
/// mission is recorded.
pub fn summary_screen(
    mission: &MissionState,
    debrief: Option<&DebriefInfo>,
    bindings: &InputBindings,
) -> String {
    let optional_done = mission
        .objectives
        .iter()
        .filter(|o| o.optional && o.done)
        .count();
    let said = debrief.map_or_else(String::new, |d| format!("{}\n\n", debrief_line(d)));
    let paid = match debrief {
        Some(d) if d.paid == 0 => " (a replay pays nothing)".to_string(),
        _ => String::new(),
    };
    format!(
        "Mission complete\n{said}\
         Loot value: {} crowns\nTime: {}\nOptional objectives: {}\n\
         Alarms raised: {}\nKnockouts: {}\nKills: {}\n\n\
         Reward: {} crowns{paid}\n\nEnter or {} for the next job, {} to play again",
        mission.loot_collected,
        clock(mission.elapsed),
        optional_done,
        mission.alarms_raised,
        mission.knockouts,
        mission.kills,
        mission_reward(mission),
        bindings.label(Action::Pause),
        bindings.label(Action::Restart),
    )
}

/// Builds the overlays (hidden).
pub fn spawn_screens(mut commands: Commands) {
    let full = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: px(14),
        display: Display::None,
        ..default()
    };
    commands.spawn((
        full.clone(),
        BackgroundColor(Color::srgba(0.02, 0.015, 0.01, 0.78)),
        PauseOverlay,
        GlobalZIndex(10),
        children![(
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            PauseSlot,
        )],
    ));
    commands.spawn((
        full,
        BackgroundColor(Color::srgba(0.03, 0.02, 0.02, 0.8)),
        EndOverlay,
        GlobalZIndex(11),
        children![(
            Text::new(""),
            TextFont::from_font_size(26.0),
            TextColor(crate::hud::PARCHMENT),
            TextLayout::justify(Justify::Center),
            Node {
                max_width: px(1100),
                ..default()
            },
            EndText,
        )],
    ));
}

/// True while the pause menu is up: the pause overlay over a playing level.
pub fn pause_shown(overlay: Overlay, phase: Phase, screen: Screen) -> bool {
    overlay == Overlay::Pause && phase.is_playing() && screen.is_game()
}

/// Shows or hides the overlays and fills the end text.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Two overlays.
pub fn update_screens(
    overlay: Res<Overlay>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    cause: Res<DeathCause>,
    mission: Res<Mission>,
    debrief: Res<Debrief>,
    bindings: Res<InputBindings>,
    mut pause: Query<&mut Node, (With<PauseOverlay>, Without<EndOverlay>)>,
    mut end: Query<(&mut Node, &mut BackgroundColor), (With<EndOverlay>, Without<PauseOverlay>)>,
    mut text: Query<&mut Text, With<EndText>>,
) {
    let show = |on: bool| if on { Display::Flex } else { Display::None };
    for mut n in &mut pause {
        let d = show(pause_shown(*overlay, *phase, *screen));
        if n.display != d {
            n.display = d;
        }
    }
    let (line, tint) = match *phase {
        Phase::Playing => (String::new(), SOOT),
        Phase::Dead => (death_screen(&cause, &bindings), RUST_RED.with_alpha(0.35)),
        Phase::Complete => (
            summary_screen(&mission.0, debrief.0.as_ref(), &bindings),
            SOOT,
        ),
    };
    for (mut n, mut bg) in &mut end {
        let d = show(!phase.is_playing() && screen.is_game());
        if n.display != d {
            n.display = d;
        }
        if bg.0 != tint {
            bg.0 = tint;
        }
    }
    for mut t in &mut text {
        set_text(&mut t, &line);
    }
}

/// Redraws the pause card when it changed.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn redraw_pause(
    mut commands: Commands,
    time: Res<Time<Real>>,
    menu: Res<PauseMenu>,
    overlay: Res<Overlay>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    bindings: Res<InputBindings>,
    art: Res<MenuArt>,
    fonts: Res<MenuFonts>,
    slots: Query<Entity, With<PauseSlot>>,
) {
    if !(menu.is_changed() || overlay.is_changed() || phase.is_changed() || screen.is_changed()) {
        return;
    }
    let shown = pause_shown(*overlay, *phase, *screen);
    let view = pause_view(&menu, &bindings);
    let style = Style {
        art: &art,
        fonts: &fonts,
        now: time.elapsed_secs(),
        owner: RowOwner::Pause,
    };
    for slot in &slots {
        commands.entity(slot).despawn_related::<Children>();
        if shown {
            commands
                .entity(slot)
                .with_children(|p| spawn_card(p, &view, &style, 560.0, 800.0));
        }
    }
}

/// Moves the highlight and picks entries of the pause menu: keys, entry
/// keys, hovers and clicks. Outside the pause menu it resets the card.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn pause_input(
    actions: Res<ActionState>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    overlay: Res<Overlay>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    mut menu: ResMut<PauseMenu>,
    mut clicks: MessageReader<RowClicked>,
    mut hovers: MessageReader<RowHovered>,
    mut choices: MessageWriter<MenuChoice>,
) {
    let clicked: Vec<RowAction> = clicks
        .read()
        .filter(|c| c.0.owner == RowOwner::Pause)
        .map(|c| c.0.action)
        .collect();
    let hovered: Vec<RowAction> = hovers
        .read()
        .filter(|h| h.0.owner == RowOwner::Pause)
        .map(|h| h.0.action)
        .collect();
    if !pause_shown(*overlay, *phase, *screen) {
        if *menu != PauseMenu::default() {
            *menu = PauseMenu::default();
        }
        return;
    }
    let mut next = *menu;
    let n = MenuButton::ALL.len();
    // The controls page lists the keys; there they pick no entry, and the
    // pause key (like Esc and Enter) goes back to the list.
    let mut picked: Vec<MenuButton> = MenuButton::ALL
        .into_iter()
        .filter(|b| {
            !next.controls
                && b.key()
                    .is_some_and(|k| k != Action::Pause && actions.just_pressed(k))
        })
        .collect();
    if actions.just_pressed(Action::Pause) {
        next.controls = false;
    }
    for input in keys.map_or_else(Vec::new, |k| menu_keys(&k)) {
        match (input, menu.controls) {
            (MenuInput::Up, false) => next.selected = (next.selected + n - 1) % n,
            (MenuInput::Down, false) => next.selected = (next.selected + 1) % n,
            (MenuInput::Confirm, false) => picked.push(MenuButton::ALL[next.selected]),
            (MenuInput::Confirm | MenuInput::Back, true) => next.controls = false,
            _ => {}
        }
    }
    for action in hovered {
        if let RowAction::Pick(i) = action {
            next.selected = i;
        }
    }
    for action in clicked {
        match action {
            RowAction::Pick(i) => {
                next.selected = i;
                picked.push(MenuButton::ALL[i]);
            }
            RowAction::Back => next.controls = false,
        }
    }
    choices.write_batch(picked.into_iter().map(MenuChoice));
    if next != *menu {
        *menu = next;
    }
}

/// Carries out chosen pause entries.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn pause_choices(
    mut choices: MessageReader<MenuChoice>,
    mut overlay: ResMut<Overlay>,
    mut menu: ResMut<PauseMenu>,
    mut commands_out: MessageWriter<GameCommand>,
    mut restart: MessageWriter<RestartRequest>,
    mut flow: MessageWriter<FlowRequest>,
    mut exit: MessageWriter<AppExit>,
) {
    for choice in choices.read() {
        if !overlay.is_paused() {
            continue;
        }
        match choice.0 {
            MenuButton::Resume => *overlay = Overlay::None,
            // The game stays paused; the journal card takes the pause
            // card's place until J or Esc closes it.
            MenuButton::Journal => *overlay = Overlay::Journal,
            MenuButton::QuickSave => {
                commands_out.write(GameCommand::QuickSave);
            }
            MenuButton::QuickLoad => {
                commands_out.write(GameCommand::QuickLoad);
            }
            MenuButton::Restart => {
                *overlay = Overlay::None;
                restart.write(RestartRequest);
            }
            MenuButton::Controls => menu.controls = true,
            MenuButton::QuitToMenu => {
                flow.write(FlowRequest::OpenMenu { jobs: false });
            }
            MenuButton::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// The keys of the death and summary screens.
pub fn end_input(
    actions: Res<ActionState>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    mut restart: MessageWriter<RestartRequest>,
    mut flow: MessageWriter<FlowRequest>,
) {
    if phase.is_playing() || !screen.is_game() {
        return;
    }
    if actions.just_pressed(Action::Restart) {
        restart.write(RestartRequest);
        return;
    }
    let confirm = keys.is_some_and(|k| menu_keys(&k).contains(&MenuInput::Confirm));
    let leave = actions.just_pressed(Action::Pause) || (confirm && *phase == Phase::Complete);
    if leave {
        flow.write(FlowRequest::OpenMenu {
            jobs: *phase == Phase::Complete,
        });
    }
}

/// Overlays and their input.
#[derive(Debug, Default)]
pub struct ScreensPlugin;

impl Plugin for ScreensPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PauseMenu>()
            .add_message::<RestartRequest>()
            .add_message::<MenuChoice>()
            .add_message::<GameCommand>()
            .add_message::<FlowRequest>()
            .add_message::<AppExit>()
            .add_systems(Startup, spawn_screens)
            .add_systems(
                Update,
                (
                    pause_input,
                    pause_choices,
                    end_input,
                    update_screens,
                    redraw_pause,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests;
