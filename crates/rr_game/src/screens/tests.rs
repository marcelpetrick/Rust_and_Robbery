// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::flow::{DebriefInfo, Screen};
use crate::menu::RowButton;
use crate::testing::{game_app, key, run};
use crate::text::tests::assert_font_safe;
use rr_core::campaign::{MissionId, Outcome};
use rr_core::health::DamageCause;

#[test]
fn screens_name_the_keys_and_the_reward() {
    let b = InputBindings::default();
    let d = death_screen(&DeathCause(Some(DamageCause::Blade)), &b);
    assert_eq!(
        d,
        "The guard's sword was, in the end, more persuasive.\nBenedikt sighs audibly.\n\nF9 to load, R to restart, Esc for the main menu"
    );
    let mut m = crate::interact::tutorial_mission();
    m.add_loot(165);
    m.complete("spoon");
    m.complete("leave");
    m.complete("goblet");
    m.record_knockout();
    m.elapsed = 312.4;
    let s = summary_screen(&m, None, &b);
    assert!(s.starts_with("Mission complete\nLoot value: 165 crowns"));
    assert!(s.contains("Loot value: 165 crowns\nTime: 5:12\nOptional objectives: 1\n"));
    assert!(s.contains("Alarms raised: 0\nKnockouts: 1\nKills: 0"));
    assert!(s.contains(&format!("Reward: {} crowns\n", mission_reward(&m))));
    assert!(s.contains("Reward: 315 crowns\n"));
    assert!(s.ends_with("Enter or Esc for the next job, R to play again"));
    let info = DebriefInfo {
        mission: MissionId::Tutorial,
        outcome: Outcome::Success,
        paid: 315,
    };
    let s = summary_screen(&m, Some(&info), &b);
    assert!(
        s.starts_with("Mission complete\nOld Benedikt's Practice Yard\nOld Benedikt: \"Not bad.")
    );
    assert!(!s.contains("replay"));
    let replay = DebriefInfo { paid: 0, ..info };
    assert!(
        summary_screen(&m, Some(&replay), &b)
            .contains("Reward: 315 crowns (a replay pays nothing)")
    );
    assert_font_safe(&d);
    assert_font_safe(&s);
}

#[test]
fn menu_captions_name_their_keys() {
    let b = InputBindings::default();
    let labels: Vec<String> = MenuButton::ALL.iter().map(|m| menu_label(*m, &b)).collect();
    assert_eq!(
        labels,
        [
            "Resume (Esc)",
            "Journal (J)",
            "Quicksave (F5)",
            "Quickload (F9)",
            "Restart (R)",
            "Controls",
            "Quit to main menu",
            "Quit (Q)",
        ]
    );
    let v = pause_view(&PauseMenu::default(), &b);
    assert_eq!(v.title, PAUSE_TITLE);
    assert_eq!(v.body, vec![PAUSE_LINE.to_string()]);
    assert_eq!(v.rows.len(), 8);
    assert!(v.rows[0].selected);
    assert_eq!(v.rows[7].action, RowAction::Pick(7));
    let c = pause_view(
        &PauseMenu {
            selected: 3,
            controls: true,
        },
        &b,
    );
    assert_eq!(c.title, "Controls");
    assert_eq!(c.pairs, control_pairs(&b));
    assert_eq!(c.rows[0].action, RowAction::Back);
    let all = all_pause_text(&b);
    assert!(all.contains(&"Back".to_string()));
    assert!(all.contains(&"Quit (Q)".to_string()));
}

fn display<C: Component>(app: &mut App) -> Display {
    app.world_mut()
        .query_filtered::<&Node, With<C>>()
        .single(app.world())
        .unwrap()
        .display
}

#[derive(Resource, Default)]
struct Seen {
    restarts: usize,
    exits: usize,
    flows: Vec<FlowRequest>,
}

fn seen_app() -> App {
    let mut app = game_app();
    app.init_resource::<Seen>().add_systems(
        PostUpdate,
        |mut r: MessageReader<RestartRequest>,
         mut e: MessageReader<AppExit>,
         mut f: MessageReader<FlowRequest>,
         mut s: ResMut<Seen>| {
            s.restarts += r.read().count();
            s.exits += e.read().count();
            s.flows.extend(f.read().copied());
        },
    );
    app
}

fn hold(app: &mut App, action: Action, down: bool) {
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(action, down);
}

fn tap(app: &mut App, action: Action) {
    hold(app, action, true);
    run(app, 1);
    hold(app, action, false);
    run(app, 1);
}

fn pause_rows(app: &mut App) -> Vec<(Entity, RowButton)> {
    let mut rows: Vec<(Entity, RowButton)> = app
        .world_mut()
        .query::<(Entity, &RowButton)>()
        .iter(app.world())
        .filter(|(_, r)| r.owner == RowOwner::Pause)
        .map(|(e, r)| (e, *r))
        .collect();
    rows.sort_by_key(|(_, r)| r.index);
    rows
}

#[test]
fn the_pause_card_shows_over_the_stopped_game() {
    let mut app = seen_app();
    run(&mut app, 1);
    assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
    tap(&mut app, Action::Pause);
    assert!(app.world().resource::<Overlay>().is_paused());
    assert_eq!(display::<PauseOverlay>(&mut app), Display::Flex);
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    assert_eq!(pause_rows(&mut app).len(), 8);
    // W/S and the arrows move the highlight, wrapping around.
    key(&mut app, KeyCode::KeyS);
    key(&mut app, KeyCode::ArrowDown);
    assert_eq!(app.world().resource::<PauseMenu>().selected, 2);
    key(&mut app, KeyCode::KeyW);
    key(&mut app, KeyCode::ArrowUp);
    key(&mut app, KeyCode::ArrowUp);
    assert_eq!(app.world().resource::<PauseMenu>().selected, 7);
    key(&mut app, KeyCode::ArrowDown);
    // Enter on Resume resumes; the card resets.
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert!(!app.world().resource::<Overlay>().is_paused());
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    assert_eq!(*app.world().resource::<PauseMenu>(), PauseMenu::default());
}

#[test]
fn pause_entries_do_what_they_say() {
    let mut app = seen_app();
    let choose = |app: &mut App, b: MenuButton| {
        app.insert_resource(Overlay::Pause);
        app.world_mut().write_message(MenuChoice(b));
        run(app, 1);
    };
    choose(&mut app, MenuButton::Journal);
    // The journal takes the pause card's place; the game stays paused.
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Journal);
    assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
    choose(&mut app, MenuButton::QuickSave);
    run(&mut app, 1);
    let dir = app.world().resource::<crate::savegame::SaveDir>().0.clone();
    assert!(
        dir.join(crate::savegame::quicksave_name(
            rr_core::campaign::MissionId::Tutorial
        ))
        .is_file()
    );
    assert!(
        app.world().resource::<Overlay>().is_paused(),
        "saving keeps the menu up"
    );
    choose(&mut app, MenuButton::QuickLoad);
    run(&mut app, 1);
    assert!(
        !app.world().resource::<Overlay>().is_paused(),
        "loading resumes"
    );
    choose(&mut app, MenuButton::Restart);
    assert!(!app.world().resource::<Overlay>().is_paused());
    assert_eq!(app.world().resource::<Seen>().restarts, 1);
    choose(&mut app, MenuButton::Controls);
    assert!(app.world().resource::<PauseMenu>().controls);
    // Enter on the controls page goes back to the list.
    key(&mut app, KeyCode::Enter);
    assert!(!app.world().resource::<PauseMenu>().controls);
    choose(&mut app, MenuButton::QuitToMenu);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert_eq!(
        app.world().resource::<Seen>().flows,
        vec![FlowRequest::OpenMenu { jobs: false }]
    );
    // Not paused: a stray choice does nothing.
    app.insert_resource(Overlay::None);
    app.insert_resource(Screen::Game);
    app.world_mut().write_message(MenuChoice(MenuButton::Quit));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Seen>().exits, 0);
    choose(&mut app, MenuButton::Quit);
    assert_eq!(app.world().resource::<Seen>().exits, 1);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn a_restart_from_the_pause_menu_is_done_in_the_same_frame() {
    // The save operations run after the pause menu's choices, so a restart
    // never lands one frame late and swallows the next choice.
    let mut app = seen_app();
    run(&mut app, 1);
    app.world_mut()
        .resource_mut::<crate::tutorial::Tutorial>()
        .0
        .step_index = 3;
    app.insert_resource(Overlay::Pause);
    app.world_mut()
        .write_message(MenuChoice(MenuButton::Restart));
    run(&mut app, 1);
    assert_eq!(
        app.world()
            .resource::<crate::tutorial::Tutorial>()
            .0
            .step_index,
        0
    );
    assert!(
        !app.world()
            .resource::<crate::savegame::PendingSaveOps>()
            .restart
    );
    app.insert_resource(Overlay::Pause);
    app.world_mut()
        .write_message(MenuChoice(MenuButton::Controls));
    run(&mut app, 1);
    assert!(app.world().resource::<PauseMenu>().controls);
}

#[test]
fn the_quit_key_leaves_only_from_the_menu() {
    let mut app = seen_app();
    run(&mut app, 1);
    // While playing, Q leans; it never quits.
    tap(&mut app, Action::Quit);
    assert_eq!(app.world().resource::<Seen>().exits, 0);
    tap(&mut app, Action::Pause);
    assert!(app.world().resource::<Overlay>().is_paused());
    tap(&mut app, Action::Quit);
    assert_eq!(app.world().resource::<Seen>().exits, 1);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn the_controls_page_ignores_the_entry_keys_and_esc_goes_back() {
    let mut app = seen_app();
    tap(&mut app, Action::Pause);
    app.world_mut()
        .write_message(MenuChoice(MenuButton::Controls));
    run(&mut app, 1);
    assert!(app.world().resource::<PauseMenu>().controls);
    // Q (also "Lean left" on this page), R, F9, F5 and J do nothing here.
    for action in [
        Action::Quit,
        Action::Restart,
        Action::QuickLoad,
        Action::QuickSave,
        Action::Journal,
    ] {
        tap(&mut app, action);
        assert!(app.world().resource::<PauseMenu>().controls, "{action:?}");
        assert_eq!(*app.world().resource::<Overlay>(), Overlay::Pause);
    }
    let seen = app.world().resource::<Seen>();
    assert_eq!((seen.exits, seen.restarts), (0, 0));
    // The pause key goes back to the list and keeps the game paused.
    tap(&mut app, Action::Pause);
    assert!(!app.world().resource::<PauseMenu>().controls);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Pause);
    // So does Esc read as a menu key, even when the pause key is elsewhere.
    app.world_mut()
        .resource_mut::<InputBindings>()
        .rebind(Action::Pause, crate::input::Binding::Key(KeyCode::KeyP));
    app.world_mut().resource_mut::<PauseMenu>().controls = true;
    key(&mut app, KeyCode::Escape);
    assert!(!app.world().resource::<PauseMenu>().controls);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::Pause);
    // On the list, the pause key resumes as before.
    key(&mut app, KeyCode::KeyP);
    assert_eq!(*app.world().resource::<Overlay>(), Overlay::None);
}

#[test]
fn hovered_and_clicked_rows_act() {
    let mut app = seen_app();
    tap(&mut app, Action::Pause);
    let rows = pause_rows(&mut app);
    app.world_mut()
        .write_message(crate::menu::RowHovered(rows[5].1));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<PauseMenu>().selected, 5);
    // The card was redrawn with the new highlight.
    let rows = pause_rows(&mut app);
    // Clicking Controls opens the page; its Back row closes it.
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: rows[5].0 });
    run(&mut app, 1);
    assert!(app.world().resource::<PauseMenu>().controls);
    let back = pause_rows(&mut app);
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].1.action, RowAction::Back);
    // On the controls page hovering Back and W/S change nothing; Enter
    // closes it like a click on Back.
    app.world_mut()
        .write_message(crate::menu::RowHovered(back[0].1));
    key(&mut app, KeyCode::KeyS);
    let seen = *app.world().resource::<PauseMenu>();
    assert!(seen.controls);
    assert_eq!(seen.selected, 5);
    key(&mut app, KeyCode::Enter);
    assert!(!app.world().resource::<PauseMenu>().controls);
    app.world_mut().resource_mut::<PauseMenu>().controls = true;
    run(&mut app, 1);
    let back = pause_rows(&mut app);
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: back[0].0 });
    run(&mut app, 1);
    assert!(!app.world().resource::<PauseMenu>().controls);
    // A click on Resume resumes; a click on something else does nothing.
    let rows = pause_rows(&mut app);
    let other = app.world_mut().spawn_empty().id();
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: other });
    run(&mut app, 1);
    assert!(app.world().resource::<Overlay>().is_paused());
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: rows[0].0 });
    run(&mut app, 1);
    assert!(!app.world().resource::<Overlay>().is_paused());
}

#[test]
fn a_mouse_click_on_quit_exits_the_app() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick, PointerPress, PointerRelease};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use std::time::Duration;
    let mut app = game_app();
    // The real button widget turns press and click into `Activate`.
    app.add_plugins(bevy::ui_widgets::ButtonPlugin);
    // Pointer events bubble with a query that includes `Window`; a
    // headless app has no window plugin to register it.
    app.world_mut().register_component::<Window>();
    tap(&mut app, Action::Pause);
    assert!(app.world().resource::<Overlay>().is_paused());
    assert_eq!(app.should_exit(), None);
    let quit = pause_rows(&mut app)[7].0;
    // The pointer lands on the caption; the events bubble to the row.
    let line = app.world().get::<Children>(quit).unwrap()[0];
    let caption = app.world().get::<Children>(line).unwrap()[1];
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1600,
                height: 900,
            },
            position: Vec2::new(800.0, 450.0),
        },
    );
    let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity: caption,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit.clone(),
        count: 1,
    });
    run(&mut app, 1);
    assert!(app.world().get::<bevy::ui::Pressed>(quit).is_some());
    assert_eq!(app.should_exit(), None);
    let world = app.world_mut();
    world.trigger(PointerClick {
        entity: caption,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit.clone(),
        duration: Duration::from_millis(90),
        count: 1,
    });
    world.trigger(PointerRelease {
        entity: caption,
        pointer,
        button: PointerButton::Primary,
        hit,
    });
    run(&mut app, 1);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

fn end_text(app: &mut App) -> String {
    app.world_mut()
        .query_filtered::<&Text, With<EndText>>()
        .single(app.world())
        .unwrap()
        .0
        .clone()
}

#[test]
fn end_screens_show_with_their_text() {
    let mut app = seen_app();
    app.insert_resource(Phase::Dead);
    app.insert_resource(DeathCause(Some(DamageCause::Fall)));
    run(&mut app, 1);
    assert_eq!(display::<EndOverlay>(&mut app), Display::Flex);
    assert!(end_text(&mut app).starts_with("Gravity remains undefeated.\nBenedikt sighs audibly."));
    tap(&mut app, Action::Restart);
    assert_eq!(app.world().resource::<Seen>().restarts, 1);
    run(&mut app, 1);
    assert_eq!(
        *app.world().resource::<Phase>(),
        Phase::Playing,
        "restarted"
    );
    // Esc on the death screen goes to the main menu.
    app.insert_resource(Phase::Dead);
    tap(&mut app, Action::Pause);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert_eq!(
        display::<EndOverlay>(&mut app),
        Display::None,
        "the menu covers it"
    );
    app.insert_resource(Screen::Game);
    app.insert_resource(Overlay::None);
    app.insert_resource(Phase::Complete);
    run(&mut app, 2);
    assert!(end_text(&mut app).starts_with("Mission complete\nOld Benedikt's Practice Yard"));
    // Enter on the summary opens the job board.
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert_eq!(
        app.world().resource::<Seen>().flows.last(),
        Some(&FlowRequest::OpenMenu { jobs: true })
    );
    assert_eq!(
        app.world().resource::<crate::flow::MenuState>().0.page(),
        rr_core::menu::MenuPage::Missions
    );
    // Enter on the death screen does nothing; the level stays.
    app.insert_resource(Screen::Game);
    app.insert_resource(Phase::Dead);
    let before = app.world().resource::<Seen>().flows.len();
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<Seen>().flows.len(), before);
    app.insert_resource(Phase::Playing);
    run(&mut app, 1);
    assert_eq!(display::<EndOverlay>(&mut app), Display::None);
}

#[test]
fn a_screen_change_alone_redraws_the_pause_card() {
    let mut app = seen_app();
    run(&mut app, 1);
    tap(&mut app, Action::Pause);
    let before: Vec<Entity> = pause_rows(&mut app).iter().map(|(e, _)| *e).collect();
    assert_eq!(before.len(), 8);
    // Touch only the screen: the card is drawn anew, with the same rows.
    *app.world_mut().resource_mut::<Screen>() = Screen::Game;
    run(&mut app, 1);
    let after: Vec<Entity> = pause_rows(&mut app).iter().map(|(e, _)| *e).collect();
    assert_eq!(after.len(), 8);
    assert_ne!(before, after);
}

#[test]
fn a_pause_card_left_with_a_moved_highlight_starts_fresh() {
    let mut app = seen_app();
    run(&mut app, 1);
    tap(&mut app, Action::Pause);
    key(&mut app, KeyCode::KeyS);
    key(&mut app, KeyCode::KeyS);
    assert_eq!(app.world().resource::<PauseMenu>().selected, 2);
    // The card closes some other way than Resume (here: the overlay goes).
    *app.world_mut().resource_mut::<Overlay>() = Overlay::None;
    run(&mut app, 1);
    assert_eq!(*app.world().resource::<PauseMenu>(), PauseMenu::default());
    // Opened again, the highlight is back on the first entry.
    tap(&mut app, Action::Pause);
    assert!(app.world().resource::<Overlay>().is_paused());
    assert_eq!(app.world().resource::<PauseMenu>().selected, 0);
}
