// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::flow::FlowRequest;
use crate::input::{Binding, VirtualInput};
use crate::screens::PauseOverlay;
use crate::testing::{game_app, run};
use bevy::input::keyboard::KeyCode;
use rr_core::mission::TutorialStep;

#[test]
fn news_is_more_ticks_than_seen() {
    assert!(!is_news(None, 3));
    assert!(!is_news(Some(3), 3));
    assert!(!is_news(Some(4), 3));
    assert!(is_news(Some(2), 3));
}

#[test]
fn the_card_shows_only_in_a_playing_level() {
    assert!(journal_shown(
        Overlay::Journal,
        Phase::Playing,
        Screen::Game
    ));
    assert!(!journal_shown(Overlay::Pause, Phase::Playing, Screen::Game));
    assert!(!journal_shown(Overlay::None, Phase::Playing, Screen::Game));
    assert!(!journal_shown(Overlay::Journal, Phase::Dead, Screen::Game));
    assert!(!journal_shown(
        Overlay::Journal,
        Phase::Playing,
        Screen::MainMenu
    ));
}

#[test]
fn notes_keys_and_ink_follow_the_bindings() {
    let mut b = InputBindings::default();
    assert_eq!(note_text(&b), "Journal updated (J)");
    assert_eq!(close_keys(&b), "J or Esc: close");
    b.rebind(Action::Journal, Binding::Key(KeyCode::KeyB));
    b.rebind(Action::Interact, Binding::Key(KeyCode::KeyG));
    assert_eq!(note_text(&b), "Journal updated (B)");
    assert_eq!(close_keys(&b), "B or Esc: close");
    let j = current_journal(
        MissionId::Tutorial,
        &crate::interact::tutorial_mission(),
        &TutorialProgress {
            step_index: TutorialStep::ALL
                .iter()
                .position(|s| *s == TutorialStep::PickUpBow)
                .unwrap(),
            early: 0,
        },
        &b,
    );
    assert_eq!(j.hint, "Walk to the bow and press G to take it.");
    assert_eq!(j.task, "Lesson 8 of 11: Take the bow");
    assert!((entry_ink(Mark::Done) - 0.55).abs() < 1e-6);
    assert!((entry_ink(Mark::Active) - 1.0).abs() < 1e-6);
    assert!((entry_ink(Mark::Open) - 0.8).abs() < 1e-6);
}

#[test]
fn every_hint_names_real_keys_with_the_default_bindings() {
    // The HUD's lesson hints and every journal hint go through the same
    // filler; a placeholder the bindings do not know shows as `[name]`.
    let b = InputBindings::default();
    let mut hints: Vec<String> = TutorialStep::ALL
        .iter()
        .map(|s| crate::tutorial::hint_for(*s, &b))
        .collect();
    let end = TutorialProgress {
        step_index: TutorialStep::ALL.len(),
        early: 0,
    };
    for id in MissionId::ALL {
        // Each required objective becomes the task in turn.
        let mut state = crate::flow::mission_state_for(id);
        while let Some(i) = state.objectives.iter().position(|o| !o.optional && !o.done) {
            hints.push(current_journal(id, &state, &end, &b).hint);
            state.objectives[i].done = true;
        }
    }
    let odd = MissionState::new(
        vec![rr_core::mission::Objective::new("dance", "Dance.", false)],
        0,
    );
    hints.push(current_journal(MissionId::Mansion, &odd, &end, &b).hint);
    // Eleven lessons, two tasks in each of three missions, the fallback.
    assert_eq!(hints.len(), 18);
    for h in &hints {
        assert!(!h.is_empty() && !h.contains(['[', ']', '{', '}']), "{h}");
    }
    assert_eq!(
        hints[17],
        "No clever advice for this one. Look around, and press M for the map."
    );
    // Every real task has its own advice, not the fallback.
    assert!(hints[11..17].iter().all(|h| *h != hints[17]), "{hints:?}");
}

#[test]
fn every_journal_string_is_listed_for_the_font_check() {
    let all = all_journal_text(&InputBindings::default());
    for s in [
        ACTIVE_MARK,
        OPEN_MARK,
        "J or Esc: close",
        "Now: Lesson 1 of 11: Look around and walk",
        "[x] Steal the Harbour Toll Seal from the guild office.",
        "Now: Nothing left to do but look innocent.",
        "[x] 11. Take the lucky spoon and leave by the gate unseen",
    ] {
        assert!(all.iter().any(|t| t == s), "{s}");
    }
}

fn tap(app: &mut App, action: Action) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, true);
    run(app, 1);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, false);
    run(app, 1);
}

fn display<C: Component>(app: &mut App) -> Display {
    app.world_mut()
        .query_filtered::<&Node, With<C>>()
        .single(app.world())
        .unwrap()
        .display
}

fn open(app: &App) -> bool {
    *app.world().resource::<Overlay>() == Overlay::Journal
}

fn paused(app: &App) -> bool {
    app.world().resource::<Overlay>().is_paused()
}

fn entries(app: &mut App) -> Vec<(Mark, String)> {
    app.world_mut()
        .query::<(&JournalEntryText, &Text)>()
        .iter(app.world())
        .map(|(m, t)| (m.0, t.0.clone()))
        .collect()
}

fn note(app: &mut App) -> String {
    app.world_mut()
        .query_filtered::<&Text, With<JournalNoteText>>()
        .single(app.world())
        .unwrap()
        .0
        .clone()
}

#[test]
fn j_opens_the_card_over_the_stopped_game_and_j_or_esc_close_it() {
    let mut app = game_app();
    run(&mut app, 2);
    assert_eq!(display::<JournalOverlay>(&mut app), Display::None);
    tap(&mut app, Action::Journal);
    assert!(open(&app) && paused(&app));
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    assert_eq!(display::<JournalOverlay>(&mut app), Display::Flex);
    assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
    let shown = entries(&mut app);
    // Eleven lessons, two tasks, two extras and the loot.
    assert_eq!(shown.len(), 16, "{shown:?}");
    assert_eq!(shown.iter().filter(|(m, _)| *m == Mark::Active).count(), 1);
    assert!(shown.contains(&(Mark::Active, "1. Look around and walk".to_string())));
    let cards = app
        .world_mut()
        .query::<&JournalCard>()
        .iter(app.world())
        .count();
    assert_eq!(cards, 1);
    // The world stands still while the journal is open.
    let feet = app
        .world()
        .resource::<crate::player::PlayerState>()
        .position();
    let clock = app.world().resource::<Mission>().0.elapsed;
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Forward, true);
    run(&mut app, 30);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Forward, false);
    let state = app
        .world()
        .resource::<crate::player::PlayerState>()
        .position();
    assert!(state.distance(feet) < 1e-4, "{feet} -> {state}");
    assert!((app.world().resource::<Mission>().0.elapsed - clock).abs() < 1e-6);
    // J closes it and the game runs again.
    tap(&mut app, Action::Journal);
    assert!(!open(&app) && !paused(&app));
    assert_eq!(display::<JournalOverlay>(&mut app), Display::None);
    assert_eq!(entries(&mut app), []);
    run(&mut app, 2);
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    // Esc closes it too, without opening the pause menu.
    tap(&mut app, Action::Journal);
    assert!(open(&app));
    tap(&mut app, Action::Pause);
    assert!(!open(&app) && !paused(&app));
    assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
}

#[test]
fn the_pause_menu_entry_opens_the_journal_and_it_stays_open() {
    let mut app = game_app();
    run(&mut app, 2);
    tap(&mut app, Action::Pause);
    assert_eq!(display::<PauseOverlay>(&mut app), Display::Flex);
    // J on the pause menu picks its Journal entry.
    tap(&mut app, Action::Journal);
    assert!(open(&app) && paused(&app));
    run(&mut app, 3);
    assert!(open(&app) && paused(&app));
    assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
    assert_eq!(display::<JournalOverlay>(&mut app), Display::Flex);
    // The pause menu's keys do nothing behind the journal.
    crate::testing::key(&mut app, KeyCode::Enter);
    assert!(open(&app) && paused(&app));
    tap(&mut app, Action::Journal);
    assert!(!open(&app) && !paused(&app));
}

#[test]
fn the_journal_shuts_when_the_level_stops_playing() {
    let mut app = game_app();
    run(&mut app, 2);
    tap(&mut app, Action::Journal);
    assert!(open(&app));
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    run(&mut app, 1);
    assert!(!open(&app));
    // The world stays held; the end screen has its own keys.
    assert!(paused(&app));
    assert_eq!(display::<JournalOverlay>(&mut app), Display::None);
    // A new level starts with the journal shut.
    *app.world_mut().resource_mut::<Phase>() = Phase::Playing;
    app.insert_resource(Overlay::Journal);
    app.world_mut()
        .write_message(FlowRequest::Start(MissionId::Mansion));
    run(&mut app, 2);
    assert!(!open(&app));
}

#[test]
fn a_load_over_the_journal_leaves_no_journal_behind() {
    let mut app = game_app();
    run(&mut app, 2);
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 2);
    tap(&mut app, Action::Journal);
    assert!(open(&app));
    // A load resumes the game; there is no separate journal flag to
    // forget, so the pause key brings up the pause menu, not the journal.
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickLoad);
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::None);
    assert_eq!(display::<JournalOverlay>(&mut app), Display::None);
    tap(&mut app, Action::Pause);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Pause);
    assert_eq!(display::<PauseOverlay>(&mut app), Display::Flex);
    assert_eq!(display::<JournalOverlay>(&mut app), Display::None);
}

#[test]
fn news_shows_a_short_note_once() {
    let mut app = game_app();
    run(&mut app, 2);
    assert_eq!(app.world().resource::<JournalSeen>().0, Some(0));
    assert_eq!(note(&mut app), "");
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 1;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "Journal updated (J)");
    assert_eq!(app.world().resource::<JournalSeen>().0, Some(1));
    // It stays for a few seconds of game time, then goes.
    run(&mut app, 60);
    assert_eq!(note(&mut app), "Journal updated (J)");
    run(&mut app, 150);
    assert_eq!(note(&mut app), "");
    assert_eq!(app.world().resource::<JournalNote>().text, "");
    // Going back (a restart or a load) is not news, and neither is a
    // finished mission.
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 0;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "");
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 2;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "");
    // Outside play nothing is counted.
    assert_eq!(app.world().resource::<JournalSeen>().0, Some(0));
}

#[test]
fn opening_the_journal_clears_the_note() {
    let mut app = game_app();
    run(&mut app, 2);
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 1;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "Journal updated (J)");
    // The player reads the news: the note goes, and stays gone after the
    // journal closes, although no game time passed meanwhile.
    tap(&mut app, Action::Journal);
    assert!(open(&app));
    assert_eq!(note(&mut app), "");
    tap(&mut app, Action::Journal);
    assert!(!open(&app));
    assert_eq!(note(&mut app), "");
    assert_eq!(app.world().resource::<JournalNote>().left, 0.0);
}

#[test]
fn the_note_goes_when_the_level_stops_playing() {
    let mut app = game_app();
    run(&mut app, 2);
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 1;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "Journal updated (J)");
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    run(&mut app, 1);
    assert_eq!(note(&mut app), "");
    assert_eq!(app.world().resource::<JournalNote>().left, 0.0);
}

#[test]
fn a_loaded_game_is_not_news() {
    let mut app = game_app();
    run(&mut app, 2);
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 4;
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickSave);
    run(&mut app, 2);
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 0;
    run(&mut app, 220);
    assert_eq!(note(&mut app), "");
    app.world_mut()
        .write_message(crate::player::GameCommand::QuickLoad);
    run(&mut app, 3);
    assert_eq!(
        app.world()
            .resource::<crate::tutorial::Tutorial>()
            .0
            .step_index,
        4
    );
    assert_eq!(note(&mut app), "");
}

#[test]
fn the_card_lists_the_mission_once_the_lessons_are_over() {
    let mut app = game_app();
    app.world_mut()
        .write_message(FlowRequest::Start(MissionId::Mansion));
    run(&mut app, 3);
    tap(&mut app, Action::Journal);
    let shown = entries(&mut app);
    assert_eq!(
        shown,
        [
            (
                Mark::Active,
                "Steal the Silver Reliquary Box from the upstairs study.".to_string()
            ),
            (
                Mark::Open,
                "Get back to Mother Wrenna's turnip cart.".to_string()
            ),
            (
                Mark::Open,
                "Find the Embarrassing Love Letters hidden in the library.".to_string()
            ),
            (
                Mark::Open,
                "Leave without anyone raising the alarm.".to_string()
            ),
            (Mark::Open, "Loot: 0 of 300 crowns".to_string()),
        ]
    );
    // A rebinding while it is open redraws it.
    app.world_mut()
        .resource_mut::<InputBindings>()
        .rebind(Action::Forward, Binding::Key(KeyCode::KeyZ));
    run(&mut app, 1);
    let hints: Vec<String> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .filter(|t| t.0.starts_with("Take the box with"))
        .map(|t| t.0.clone())
        .collect();
    assert_eq!(hints.len(), 1, "{hints:?}");
    assert!(
        hints[0].contains("walk into the walnut tree in the garden with Z"),
        "{}",
        hints[0]
    );
}

#[test]
fn a_finished_mission_has_no_hint_on_the_card() {
    let mut app = game_app();
    run(&mut app, 2);
    {
        let mut mission = app.world_mut().resource_mut::<Mission>();
        for o in &mut mission.0.objectives {
            o.done = true;
        }
        mission.0.add_loot(5);
    }
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = TutorialStep::ALL.len();
    app.insert_resource(Overlay::Journal);
    run(&mut app, 1);
    let texts: Vec<String> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(texts.contains(&rr_core::journal::ALL_DONE.to_string()));
    assert!(!texts.contains(&HINT.to_string()));
    assert!(entries(&mut app).iter().all(|(m, _)| *m == Mark::Done));
}

#[test]
fn a_job_without_a_loot_target_has_no_loot_line() {
    let mut app = game_app();
    run(&mut app, 2);
    app.world_mut().resource_mut::<Mission>().0.loot_target = 0;
    tap(&mut app, Action::Journal);
    let shown = entries(&mut app);
    // Eleven lessons, two tasks and two extras; no loot.
    assert_eq!(shown.len(), 15, "{shown:?}");
    assert!(
        !shown.iter().any(|(_, t)| t.starts_with("Loot")),
        "{shown:?}"
    );
}
