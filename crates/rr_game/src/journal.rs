// SPDX-License-Identifier: GPL-3.0-or-later
//! The journal on J (requirement WISH-015): a parchment card over the game
//! with the task to do now, a hint with the player's real keys, the job's
//! tasks and extras, and the finished ones ticked. The words come from
//! [`rr_core::journal`].
//!
//! Opening the journal pauses the game the same way the pause menu does: it
//! sets [`Paused`], so the one clock rule ([`crate::player::world_may_run`])
//! stops the world. [`JournalOpen`] only says which card shows. J or Esc
//! closes it. When the journal gets news (an entry ticked), a short note
//! "Journal updated (J)" shows under the top of the screen for a few
//! seconds; it has its own line, so it never hides a pickup notice.

use crate::flow::Screen;
use crate::hud::{PARCHMENT, set_text};
use crate::input::{Action, ActionState, InputBindings};
use crate::interact::Mission;
use crate::menu::fonts::MenuFonts;
use crate::menu::{MenuArt, ink, sheet};
use crate::mission_level::SelectedMission;
use crate::player::{Paused, Phase};
use crate::tutorial::Tutorial;
use bevy::prelude::*;
use rr_core::campaign::MissionId;
use rr_core::journal::{EXTRAS, Entry, HINT, Journal, LESSONS, MOTTO, Mark, NOW, TASKS, journal};
use rr_core::mission::{MissionState, TutorialProgress};

/// Seconds the "Journal updated" note stays on screen.
pub const NOTE_SECONDS: f32 = 3.0;
/// The mark of the task to do now: a pointing hand, as in old margins.
pub const ACTIVE_MARK: &str = "\u{261E}";
/// The mark of an entry still to do.
pub const OPEN_MARK: &str = "\u{2022}";

/// The journal card is open.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JournalOpen(pub bool);

/// How many journal entries were ticked when the journal was last looked
/// at; `None` until the first look in a level (or after a load), so a fresh
/// or loaded mission is not news.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JournalSeen(pub Option<usize>);

/// The "Journal updated" note and its time left.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct JournalNote {
    /// Text shown.
    pub text: String,
    /// Seconds left.
    pub left: f32,
}

/// Marks the darkened layer behind the journal card.
#[derive(Component, Debug, Clone, Copy)]
pub struct JournalOverlay;

/// Where the journal card is drawn.
#[derive(Component, Debug, Clone, Copy)]
pub struct JournalSlot;

/// Marks the journal card.
#[derive(Component, Debug, Clone, Copy)]
pub struct JournalCard;

/// Marks the text of one journal entry, with its mark.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalEntryText(pub Mark);

/// Marks the "Journal updated" note.
#[derive(Component, Debug, Clone, Copy)]
pub struct JournalNoteText;

/// The journal of the running mission, with the player's key names.
pub fn current_journal(
    id: MissionId,
    mission: &MissionState,
    tutorial: &TutorialProgress,
    bindings: &InputBindings,
) -> Journal {
    journal(id, mission, tutorial, &|name| bindings.label_for_name(name))
}

/// The journal of the world as it is now.
pub fn journal_of(world: &World) -> Journal {
    current_journal(
        world.resource::<SelectedMission>().0,
        &world.resource::<Mission>().0,
        &world.resource::<Tutorial>().0,
        world.resource::<InputBindings>(),
    )
}

/// The note shown when the journal gets news.
pub fn note_text(bindings: &InputBindings) -> String {
    format!("Journal updated ({})", bindings.label(Action::Journal))
}

/// Key help at the bottom of the card.
pub fn close_keys(bindings: &InputBindings) -> String {
    format!(
        "{} or {}: close",
        bindings.label(Action::Journal),
        bindings.label(Action::Pause)
    )
}

/// The journal and pause state `(open, paused)` after this frame's input,
/// from the state `now`. `in_play` is true while a level is on screen and
/// the mission runs.
/// The pause key has already flipped `paused` (it closes the journal);
/// the journal key opens it from play and closes it. On the pause menu the
/// journal key belongs to the menu's Journal entry.
pub fn next_journal(now: (bool, bool), in_play: bool, pressed: bool) -> (bool, bool) {
    let (open, paused) = now;
    if !in_play {
        (false, paused)
    } else if open && (pressed || !paused) {
        (false, false)
    } else if pressed && !paused {
        (true, true)
    } else {
        (open, paused)
    }
}

/// True when `done` ticked entries are news against what was seen.
pub fn is_news(seen: Option<usize>, done: usize) -> bool {
    seen.is_some_and(|s| done > s)
}

/// True while the journal card shows.
pub fn journal_shown(open: bool, phase: Phase, screen: Screen) -> bool {
    open && phase.is_playing() && screen.is_game()
}

/// Opens and closes the journal with its key; closes it when the pause key
/// resumed the game or the level is no longer playing.
pub fn journal_input(
    actions: Res<ActionState>,
    phase: Res<Phase>,
    screen: Option<Res<Screen>>,
    mut paused: ResMut<Paused>,
    mut open: ResMut<JournalOpen>,
) {
    let in_play = phase.is_playing() && screen.is_none_or(|s| s.is_game());
    let (now_open, now_paused) = next_journal(
        (open.0, paused.0),
        in_play,
        actions.just_pressed(Action::Journal),
    );
    if now_open != open.0 {
        open.0 = now_open;
    }
    if now_paused != paused.0 {
        paused.0 = now_paused;
    }
}

/// Counts the ticked entries and shows the note when there is news.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn watch_journal(
    time: Res<Time>,
    phase: Res<Phase>,
    selected: Res<SelectedMission>,
    mission: Res<Mission>,
    tutorial: Res<Tutorial>,
    bindings: Res<InputBindings>,
    mut seen: ResMut<JournalSeen>,
    mut note: ResMut<JournalNote>,
    mut text: Query<&mut Text, With<JournalNoteText>>,
) {
    let done = current_journal(selected.0, &mission.0, &tutorial.0, &bindings).done_count();
    if is_news(seen.0, done) && phase.is_playing() {
        note.text = note_text(&bindings);
        note.left = NOTE_SECONDS;
    } else if note.left > 0.0 {
        note.left -= time.delta_secs();
        if note.left <= 0.0 {
            note.text.clear();
        }
    }
    if seen.0 != Some(done) {
        seen.0 = Some(done);
    }
    for mut t in &mut text {
        set_text(&mut t, &note.text);
    }
}

/// Builds the hidden journal layer and the note line.
pub fn spawn_journal_ui(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.015, 0.01, 0.78)),
        JournalOverlay,
        GlobalZIndex(10),
        children![(Node::default(), JournalSlot)],
    ));
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(18.0),
        TextColor(PARCHMENT.with_alpha(0.9)),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            // Below the tutorial hint line, which can wrap to two lines.
            top: px(76),
            left: percent(30),
            width: percent(40),
            justify_content: JustifyContent::Center,
            ..default()
        },
        JournalNoteText,
    ));
}

/// Shows or hides the journal and draws its card when it opens.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn redraw_journal(
    mut commands: Commands,
    open: Res<JournalOpen>,
    phase: Res<Phase>,
    screen: Res<Screen>,
    selected: Res<SelectedMission>,
    mission: Res<Mission>,
    tutorial: Res<Tutorial>,
    bindings: Res<InputBindings>,
    art: Res<MenuArt>,
    fonts: Res<MenuFonts>,
    mut overlays: Query<&mut Node, With<JournalOverlay>>,
    slots: Query<Entity, With<JournalSlot>>,
) {
    if !(open.is_changed() || phase.is_changed() || screen.is_changed() || bindings.is_changed()) {
        return;
    }
    let shown = journal_shown(open.0, *phase, *screen);
    let display = if shown { Display::Flex } else { Display::None };
    for mut n in &mut overlays {
        if n.display != display {
            n.display = display;
        }
    }
    let j = current_journal(selected.0, &mission.0, &tutorial.0, &bindings);
    let close = close_keys(&bindings);
    for slot in &slots {
        commands.entity(slot).despawn_related::<Children>();
        if shown {
            commands
                .entity(slot)
                .with_children(|p| spawn_journal_card(p, &j, &close, &art, &fonts));
        }
    }
}

/// Ink strength of an entry's text: done entries fade, the task stands out.
pub fn entry_ink(mark: Mark) -> f32 {
    match mark {
        Mark::Done => 0.55,
        Mark::Active => 1.0,
        Mark::Open => 0.8,
    }
}

fn heading(p: &mut ChildSpawnerCommands, fonts: &MenuFonts, text: &str) {
    p.spawn((
        Text::new(text),
        fonts.body(21.0),
        TextColor(ink(0.95)),
        Node {
            margin: UiRect::top(px(8)),
            ..default()
        },
    ));
}

fn entry_row(p: &mut ChildSpawnerCommands, e: &Entry, art: &MenuArt, fonts: &MenuFonts) {
    p.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    })
    .with_children(|r| {
        let mark = Node {
            width: px(22),
            height: px(22),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            ..default()
        };
        match e.mark {
            Mark::Done => {
                r.spawn((ImageNode::new(art.tick.clone()), mark));
            }
            Mark::Active => {
                r.spawn((
                    Text::new(ACTIVE_MARK),
                    fonts.body(19.0),
                    TextColor(ink(1.0)),
                    mark,
                ));
            }
            Mark::Open => {
                r.spawn((
                    Text::new(OPEN_MARK),
                    fonts.body(17.0),
                    TextColor(ink(0.6)),
                    mark,
                ));
            }
        }
        r.spawn((
            Text::new(e.text.clone()),
            fonts.body(17.0),
            TextColor(ink(entry_ink(e.mark))),
            JournalEntryText(e.mark),
        ));
    });
}

/// The journal card: the mission title, the task and its hint on the
/// left, the lessons, tasks, extras and loot on the right, with the coat
/// of arms and the wax seal of the menu card.
pub fn spawn_journal_card(
    p: &mut ChildSpawnerCommands,
    j: &Journal,
    close: &str,
    art: &MenuArt,
    fonts: &MenuFonts,
) {
    p.spawn((
        sheet(&art.parchment),
        Node {
            width: px(1040),
            height: px(860),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(80), px(52)),
            row_gap: px(4),
            ..default()
        },
        JournalCard,
    ))
    .with_children(|c| {
        c.spawn((
            ImageNode::new(art.arms.clone()),
            Node {
                position_type: PositionType::Absolute,
                left: px(26),
                top: px(26),
                width: px(64),
                height: px(64),
                ..default()
            },
        ));
        c.spawn((
            ImageNode::new(art.seal.clone()),
            Node {
                position_type: PositionType::Absolute,
                right: px(-34),
                bottom: px(-30),
                width: px(132),
                height: px(132),
                ..default()
            },
        ));
        c.spawn((
            Text::new(j.title.clone()),
            fonts.title(46.0),
            TextColor(ink(0.95)),
        ));
        c.spawn((Text::new(MOTTO), fonts.body(16.0), TextColor(ink(0.7))));
        c.spawn(Node {
            width: percent(100),
            column_gap: px(40),
            margin: UiRect::top(px(10)),
            ..default()
        })
        .with_children(|cols| {
            cols.spawn(Node {
                width: percent(40),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|left| {
                heading(left, fonts, NOW);
                left.spawn((
                    Text::new(j.task.clone()),
                    fonts.body(20.0),
                    TextColor(ink(1.0)),
                ));
                if !j.hint.is_empty() {
                    heading(left, fonts, HINT);
                    left.spawn((
                        Text::new(j.hint.clone()),
                        fonts.body(17.0),
                        TextColor(ink(0.82)),
                    ));
                }
            });
            cols.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            })
            .with_children(|right| {
                for (title, entries) in [
                    (LESSONS, &j.lessons),
                    (TASKS, &j.tasks),
                    (EXTRAS, &j.extras),
                ] {
                    if entries.is_empty() {
                        continue;
                    }
                    heading(right, fonts, title);
                    for e in entries {
                        entry_row(right, e, art, fonts);
                    }
                }
                if let Some(loot) = &j.loot {
                    right.spawn(Node {
                        height: px(8),
                        ..default()
                    });
                    entry_row(right, loot, art, fonts);
                }
            });
        });
        c.spawn((
            Text::new(close),
            fonts.body(15.0),
            TextColor(ink(0.6)),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(26),
                ..default()
            },
        ));
    });
}

/// Every word the journal can show (for the font check): each mission's
/// journal at its start and with everything done, and the marks.
pub fn all_journal_text(bindings: &InputBindings) -> Vec<String> {
    let mut out: Vec<String> = rr_core::journal::static_text()
        .into_iter()
        .map(str::to_string)
        .collect();
    out.extend([ACTIVE_MARK, OPEN_MARK].map(str::to_string));
    out.push(close_keys(bindings));
    for id in MissionId::ALL {
        let mut state = crate::flow::mission_state_for(id);
        let start = TutorialProgress::new();
        out.extend(current_journal(id, &state, &start, bindings).lines());
        for o in &mut state.objectives {
            o.done = true;
        }
        let end = TutorialProgress {
            step_index: rr_core::mission::TutorialStep::ALL.len(),
        };
        out.extend(current_journal(id, &state, &end, bindings).lines());
    }
    out
}

/// The journal, its key and its note.
#[derive(Debug, Default)]
pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<JournalOpen>()
            .init_resource::<JournalSeen>()
            .init_resource::<JournalNote>()
            .add_systems(Startup, spawn_journal_ui)
            .add_systems(
                PreUpdate,
                journal_input
                    .after(crate::player::pause_and_cursor)
                    .before(crate::player::gather_intent),
            )
            .add_systems(
                Update,
                (
                    watch_journal,
                    redraw_journal.after(crate::screens::pause_choices),
                ),
            );
    }
}

#[cfg(test)]
mod tests;
