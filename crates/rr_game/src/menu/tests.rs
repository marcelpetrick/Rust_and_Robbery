// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::flow::{CurrentProfile, StartInMenu};
use crate::savegame::SaveDir;
use crate::testing::{key, run, temp_save_dir};
use rr_core::campaign::Profile;
use rr_core::menu::{MenuEntry, MenuPage};

#[test]
fn small_helpers() {
    assert_eq!(art_size(800, 512), 800);
    assert_eq!(art_size(800, 1024), 800);
    assert_eq!(art_size(800, 8), 12);
    assert_eq!(art_size(64, 8), 4);
    assert_eq!(underline_percent(-1.0), 0.0);
    assert_eq!(underline_percent(UNDERLINE_SECONDS / 2.0), 50.0);
    assert_eq!(underline_percent(9.0), 100.0);
    for t in [0.0, 0.3, 1.7, 40.0] {
        let a = glow_alpha(t, 0.0);
        assert!((0.5..=0.95).contains(&a), "{a}");
        assert!(glow_alpha(t, 1.0) >= a);
    }
    assert_eq!(ink(0.5), Color::srgba(0.16, 0.11, 0.08, 0.5));
    let mut menu = rr_core::menu::MainMenu::new(&Profile::new(), false);
    assert_eq!(
        click_inputs(&mut menu, RowAction::Pick(5)),
        vec![MenuInput::Confirm]
    );
    assert_eq!(menu.selected_entry(), MenuEntry::Credits);
    assert_eq!(
        click_inputs(&mut menu, RowAction::Back),
        vec![MenuInput::Back]
    );
    let id = MissionId::Mansion;
    assert_eq!(
        briefing_request(id, MenuInput::Confirm),
        Some(FlowRequest::Start(id))
    );
    assert_eq!(
        briefing_request(id, MenuInput::Back),
        Some(FlowRequest::OpenMenu { jobs: true })
    );
    assert_eq!(briefing_request(id, MenuInput::Up), None);
    assert_eq!(briefing_request(id, MenuInput::Down), None);
}

#[test]
fn each_screen_has_its_view() {
    let menu = MenuState::default();
    let notice = MenuNotice(Some("Psst.".to_string()));
    let b = InputBindings::default();
    assert_eq!(screen_view(Screen::Game, &menu, &notice, None, &b), None);
    let main = screen_view(Screen::MainMenu, &menu, &notice, None, &b).unwrap();
    assert_eq!(main.body[0], "Psst.");
    assert_eq!(main.body.len(), 2);
    // WISH-085: the old-saves notice comes after the message.
    let main = screen_view(Screen::MainMenu, &menu, &notice, Some("Old."), &b).unwrap();
    assert_eq!(main.body[..2], ["Psst.", "Old."]);
    let brief = screen_view(
        Screen::Briefing(MissionId::Warehouse),
        &menu,
        &notice,
        Some("Old."),
        &b,
    )
    .unwrap();
    assert_eq!(brief.title, "The Guild Warehouse");
    assert!(!brief.body.iter().any(|l| l == "Old."));
}

#[derive(Resource, Default)]
struct Heard(Vec<MenuSound>, Vec<FlowRequest>, usize);

fn menu_app(profile: Profile) -> App {
    let dir = temp_save_dir();
    crate::flow::save_profile(&dir, &profile).unwrap();
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ))
        .insert_resource(SaveDir(dir))
        .insert_resource(StartInMenu(Some(crate::cli::MenuStart::Main)))
        .add_plugins(crate::GamePlugin)
        .init_resource::<Heard>()
        .add_systems(
            PostUpdate,
            |mut s: MessageReader<MenuSound>,
             mut f: MessageReader<FlowRequest>,
             mut e: MessageReader<AppExit>,
             mut h: ResMut<Heard>| {
                h.0.extend(s.read().copied());
                h.1.extend(f.read().copied());
                h.2 += e.read().count();
            },
        );
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    run(&mut app, 2);
    app
}

fn rows(app: &mut App) -> Vec<(Entity, RowButton)> {
    let mut rows: Vec<(Entity, RowButton)> = app
        .world_mut()
        .query::<(Entity, &RowButton)>()
        .iter(app.world())
        .filter(|(_, r)| r.owner == RowOwner::Menu)
        .map(|(e, r)| (e, *r))
        .collect();
    rows.sort_by_key(|(_, r)| r.index);
    rows
}

fn menu(app: &App) -> rr_core::menu::MainMenu {
    app.world().resource::<MenuState>().0.clone()
}

fn root_display(app: &mut App) -> Display {
    app.world_mut()
        .query_filtered::<&Node, With<MenuRoot>>()
        .single(app.world())
        .unwrap()
        .display
}

#[test]
fn every_input_has_its_menu_sound() {
    // WISH-016: a knock to move, a rustle to turn a page, a clink to choose
    // and a thud to go back.
    for turned in [false, true] {
        assert_eq!(menu_sound(MenuInput::Up, turned), MenuSound::Move);
        assert_eq!(menu_sound(MenuInput::Down, turned), MenuSound::Move);
        assert_eq!(menu_sound(MenuInput::Back, turned), MenuSound::Back);
    }
    assert_eq!(menu_sound(MenuInput::Confirm, true), MenuSound::Page);
    assert_eq!(menu_sound(MenuInput::Confirm, false), MenuSound::Confirm);
    let all: std::collections::HashSet<MenuSound> = MenuSound::ALL.into_iter().collect();
    assert_eq!(all.len(), 4);
}

#[test]
fn the_tavern_menu_is_drawn_and_driven_by_keys() {
    // Free choice off, so the board has a sealed job to refuse.
    let mut app = menu_app(Profile {
        free_choice: false,
        ..Profile::new()
    });
    assert_eq!(root_display(&mut app), Display::Flex);
    let art = app.world().resource::<MenuArt>().clone();
    assert!(
        app.world()
            .resource::<Assets<Image>>()
            .get(&art.table)
            .is_some()
    );
    assert_eq!(rows(&mut app).len(), 8);
    assert_eq!(
        app.world_mut()
            .query::<&Underline>()
            .iter(app.world())
            .count(),
        1
    );
    key(&mut app, KeyCode::KeyS);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Missions);
    key(&mut app, KeyCode::ArrowUp);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::NewGame);
    // The underline grows while time passes.
    run(&mut app, 30);
    let width = app
        .world_mut()
        .query_filtered::<&Node, With<Underline>>()
        .single(app.world())
        .unwrap()
        .width;
    assert_eq!(width, percent(100));
    // Missions: the job board with three notices, the free choice tab
    // and a back tab.
    key(&mut app, KeyCode::KeyS);
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
    assert!(app.world().resource::<CandleFlare>().0 > 0.0);
    run(&mut app, 1);
    assert_eq!(rows(&mut app).len(), 5);
    // A sealed job cannot be taken.
    key(&mut app, KeyCode::ArrowDown);
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    key(&mut app, KeyCode::Escape);
    assert_eq!(menu(&app).page(), MenuPage::Main);
    let heard = &app.world().resource::<Heard>().0;
    // Move, Move, Move, Page (job board), Move, Confirm (sealed job), Back.
    assert_eq!(
        heard,
        &vec![
            MenuSound::Move,
            MenuSound::Move,
            MenuSound::Move,
            MenuSound::Page,
            MenuSound::Move,
            MenuSound::Confirm,
            MenuSound::Back,
        ]
    );
    // Esc on the main page moves to Quit; Enter quits.
    key(&mut app, KeyCode::Escape);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<Heard>().2, 1);
}

#[test]
fn the_backdrop_shows_which_build_runs() {
    let mut app = menu_app(Profile::new());
    let (text, color, node, parent) = app
        .world_mut()
        .query_filtered::<(&Text, &TextColor, &Node, &ChildOf), With<VersionTag>>()
        .single(app.world())
        .map(|(t, c, n, p)| (t.0.clone(), c.0, n.clone(), p.parent()))
        .unwrap();
    assert_eq!(text, crate::version::current());
    assert_eq!(color, VERSION_INK);
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!((node.right, node.bottom), (px(18), px(12)));
    // It belongs to the backdrop, so it hides while the level is up.
    assert!(app.world().get::<MenuRoot>(parent).is_some());
}

#[test]
fn a_click_on_a_disabled_row_does_nothing() {
    // No quicksave: Continue is greyed out and New Game is highlighted.
    let mut menu = rr_core::menu::MainMenu::new(&Profile::new(), false);
    assert_eq!(menu.selected_entry(), MenuEntry::NewGame);
    // Esc on the main page moves the highlight to Quit.
    menu.apply(MenuInput::Back);
    assert_eq!(menu.selected_entry(), MenuEntry::Quit);
    assert_eq!(click_inputs(&mut menu, RowAction::Pick(0)), vec![]);
    assert_eq!(menu.selected_entry(), MenuEntry::Quit);
    // A click on the row that is already highlighted takes it.
    let quit = view::selected_row(&menu).expect("a list");
    assert_eq!(
        click_inputs(&mut menu, RowAction::Pick(quit)),
        vec![MenuInput::Confirm]
    );
    // The drawn Continue row takes no clicks at all; the others do.
    let mut app = menu_app(Profile::new());
    let r = rows(&mut app);
    let disabled = |app: &App, e: Entity| {
        app.world()
            .get::<bevy::ui::InteractionDisabled>(e)
            .is_some()
    };
    assert!(disabled(&app, r[0].0));
    assert!(!disabled(&app, r[1].0));
}

#[test]
fn only_a_moving_mouse_moves_the_highlight() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerMove, PointerOver};
    use bevy::picking::pointer::{Location, PointerId};
    let mut profile = Profile::new();
    profile.completed.push(MissionId::Tutorial);
    let mut app = menu_app(profile);
    // Pointer events bubble with a query that includes `Window`; a
    // headless app has no window plugin to register it.
    app.world_mut().register_component::<Window>();
    let caption = |app: &App, row: Entity| {
        let line = app.world().get::<Children>(row).unwrap()[0];
        app.world().get::<Children>(line).unwrap()[1]
    };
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
    let start = menu(&app).selected_entry();
    // A row drawn anew under a resting mouse gets `PointerOver` again; that
    // alone must not take the highlight back from the keys.
    let r = rows(&mut app);
    let over = caption(&app, r[3].0);
    app.world_mut().trigger(PointerOver {
        entity: over,
        pointer: pointer.clone(),
        hit: hit.clone(),
    });
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), start);
    // Moving the mouse over the row does.
    let moved = caption(&app, r[3].0);
    app.world_mut().trigger(PointerMove {
        entity: moved,
        pointer,
        hit,
        delta: Vec2::new(3.0, 1.0),
    });
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Controls);
}

#[test]
fn the_mouse_hovers_and_clicks_rows() {
    let mut profile = Profile::new();
    profile.completed.push(MissionId::Tutorial);
    let mut app = menu_app(profile);
    let r = rows(&mut app);
    app.world_mut().write_message(RowHovered(r[3].1));
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Controls);
    // Hovering the disabled Continue changes nothing.
    app.world_mut().write_message(RowHovered(r[0].1));
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Controls);
    // Pause rows and other screens are not the menu's business.
    let pause = RowButton {
        owner: RowOwner::Pause,
        ..r[4].1
    };
    app.world_mut().write_message(RowHovered(pause));
    app.world_mut().write_message(RowClicked(pause));
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Controls);
    // Click Missions, then the mansion notice: its briefing opens.
    let r = rows(&mut app);
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: r[2].0 });
    run(&mut app, 2);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
    let jobs = rows(&mut app);
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: jobs[1].0 });
    run(&mut app, 2);
    assert_eq!(
        *app.world().resource::<Screen>(),
        Screen::Briefing(MissionId::Mansion)
    );
    // Hovering in a briefing does nothing; Back returns to the board.
    let brief = rows(&mut app);
    assert_eq!(brief.len(), 2);
    app.world_mut().write_message(RowHovered(brief[1].1));
    key(&mut app, KeyCode::KeyS);
    run(&mut app, 1);
    assert_eq!(
        *app.world().resource::<Screen>(),
        Screen::Briefing(MissionId::Mansion)
    );
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: brief[1].0 });
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
    // Take the job from the briefing: the mansion is built and played.
    assert_eq!(menu(&app).selected_mission(), Some(MissionId::Mansion));
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    key(&mut app, KeyCode::Space);
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Screen>(), Screen::Game);
    assert_eq!(root_display(&mut app), Display::None);
    assert_eq!(rows(&mut app).len(), 0);
    assert_eq!(
        app.world()
            .resource::<crate::mission_level::SelectedMission>()
            .0,
        MissionId::Mansion
    );
    // In the level the menu keys and clicks are ignored.
    app.world_mut().write_message(MenuNav(MenuInput::Back));
    run(&mut app, 1);
    assert_eq!(*app.world().resource::<Screen>(), Screen::Game);
    assert_eq!(
        app.world().resource::<CurrentProfile>().0.completed,
        vec![MissionId::Tutorial]
    );
}

#[test]
fn a_pointer_moving_over_a_row_reports_it() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerId};
    let mut app = menu_app(Profile::new());
    app.world_mut().register_component::<Window>();
    let r = rows(&mut app);
    let pointer = bevy::picking::events::Pointer::new(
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
    app.world_mut().trigger(PointerMove {
        entity: r[7].0,
        pointer: pointer.clone(),
        hit: hit.clone(),
        delta: Vec2::X,
    });
    let other = app.world_mut().spawn_empty().id();
    app.world_mut().trigger(PointerMove {
        entity: other,
        pointer,
        hit,
        delta: Vec2::X,
    });
    run(&mut app, 1);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::Quit);
}

#[test]
fn the_about_page_is_reached_by_keys_and_opens_the_project_page() {
    // WISH-028: five steps down from New game, Enter opens the page.
    let mut app = menu_app(Profile::new());
    assert_eq!(*app.world().resource::<LinkOpener>(), LinkOpener::Log);
    for _ in 0..5 {
        key(&mut app, KeyCode::ArrowDown);
    }
    assert_eq!(menu(&app).selected_entry(), MenuEntry::About);
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::About);
    run(&mut app, 1);
    assert_eq!(rows(&mut app).len(), 2);
    // The log opener opens nothing and succeeds: no note.
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::About);
    assert_eq!(menu(&app).about_note(), None);
    // A browser that cannot start leaves a note on the page, not a crash.
    app.insert_resource(LinkOpener::Command {
        program: "rr-no-such-browser-program",
        args: &[],
    });
    key(&mut app, KeyCode::Space);
    assert_eq!(
        menu(&app).about_note(),
        Some(rr_core::menu::text::OPEN_FAILED)
    );
    run(&mut app, 1);
    let shown: Vec<String> = app
        .world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect();
    assert!(
        shown.iter().any(|t| t == rr_core::menu::text::OPEN_FAILED),
        "{shown:?}"
    );
    // Esc goes back to the main page, on the About entry.
    key(&mut app, KeyCode::Escape);
    assert_eq!(menu(&app).page(), MenuPage::Main);
    assert_eq!(menu(&app).selected_entry(), MenuEntry::About);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    let heard = &app.world().resource::<Heard>().0;
    assert_eq!(
        heard[5..],
        [
            MenuSound::Page,
            MenuSound::Confirm,
            MenuSound::Confirm,
            MenuSound::Back
        ]
    );
    // Opening the project page never leaves the menu: the only request
    // is the one that opened the menu at startup.
    assert_eq!(
        app.world().resource::<Heard>().1,
        vec![FlowRequest::OpenMenu { jobs: false }]
    );
}

#[cfg(unix)]
#[test]
fn a_browser_program_that_fails_later_shows_the_note() {
    // WISH-028: the program starts, then ends with an error (xdg-open with
    // no browser set up). The waiting thread reports it and the page shows
    // the note a few frames later.
    let mut app = menu_app(Profile::new());
    app.insert_resource(LinkOpener::Command {
        program: "sh",
        args: &["-c", "exit 3"],
    });
    for _ in 0..5 {
        key(&mut app, KeyCode::ArrowDown);
    }
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::About);
    key(&mut app, KeyCode::Enter);
    let start = std::time::Instant::now();
    while menu(&app).about_note().is_none() {
        assert!(start.elapsed().as_secs() < 10, "the note never came");
        std::thread::sleep(std::time::Duration::from_millis(10));
        run(&mut app, 1);
    }
    assert_eq!(
        menu(&app).about_note(),
        Some(rr_core::menu::text::OPEN_FAILED)
    );
    // The failure was taken: leaving and coming back shows no note.
    key(&mut app, KeyCode::Escape);
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::About);
    run(&mut app, 1);
    assert_eq!(menu(&app).about_note(), None);
    assert!(!app.world().resource::<LinkFailed>().take());
}

#[test]
fn continue_in_the_menu_asks_the_flow() {
    let mut app = menu_app(Profile::new());
    // A quicksave makes Continue the first choice.
    let menu = crate::flow::menu_for(&Profile::new(), true, None);
    assert_eq!(menu.selected_entry(), MenuEntry::Continue);
    app.insert_resource(MenuState(menu));
    run(&mut app, 1);
    key(&mut app, KeyCode::Enter);
    run(&mut app, 1);
    assert!(
        app.world()
            .resource::<Heard>()
            .1
            .contains(&FlowRequest::Continue)
    );
    // No real save is on disk, so the menu stays with a notice.
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert!(app.world().resource::<MenuNotice>().0.is_some());
}

#[test]
fn inputs_after_a_command_count_only_while_the_menu_stays_open() {
    let mut app = menu_app(Profile::new());
    let send = |app: &mut App, inputs: &[MenuInput]| {
        for input in inputs {
            app.world_mut().write_message(MenuNav(*input));
        }
        run(app, 1);
    };
    send(&mut app, &[MenuInput::Down, MenuInput::Confirm]);
    send(&mut app, &[MenuInput::Up]);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
    assert!(menu(&app).free_choice_selected());
    // The switch keeps the board open, so the next input in the same frame
    // still moves the highlight.
    send(&mut app, &[MenuInput::Confirm, MenuInput::Down]);
    assert!(!menu(&app).free_choice());
    assert_eq!(menu(&app).selected_mission(), Some(MissionId::Tutorial));
    // Starting a job leaves the menu: the input after it goes nowhere.
    send(&mut app, &[MenuInput::Confirm, MenuInput::Down]);
    assert_eq!(menu(&app).selected_mission(), Some(MissionId::Tutorial));
    assert_eq!(
        app.world().resource::<Heard>().1.last(),
        Some(&FlowRequest::Brief(MissionId::Tutorial))
    );
    // So does the choice on the briefing.
    assert_eq!(
        *app.world().resource::<Screen>(),
        Screen::Briefing(MissionId::Tutorial)
    );
    send(&mut app, &[MenuInput::Back, MenuInput::Confirm]);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
}

#[test]
fn a_board_tab_with_a_note_wraps_inside_its_parchment() {
    // The free choice note is long: its tab gets a fixed width and wide
    // padding so the text wraps inside the torn edge of the strip.
    let mut app = menu_app(Profile::new());
    key(&mut app, KeyCode::KeyS);
    key(&mut app, KeyCode::Enter);
    assert_eq!(menu(&app).page(), MenuPage::Missions);
    let view = crate::menu::view::menu_view(&menu(&app), &InputBindings::default(), None);
    let index = view
        .rows
        .iter()
        .position(|r| r.label == rr_core::menu::text::FREE_CHOICE_ON)
        .expect("free choice row");
    let button = rows(&mut app)
        .into_iter()
        .find(|(_, r)| r.index == index)
        .map(|(e, _)| e)
        .expect("free choice button");
    let tab = app.world().get::<ChildOf>(button).unwrap().parent();
    let node = app.world().get::<Node>(tab).unwrap();
    let Val::Px(width) = node.width else {
        panic!("the tab needs a fixed width, got {:?}", node.width);
    };
    assert!(width <= 1020.0, "{width} is wider than the board");
    let Val::Px(side) = node.padding.left else {
        panic!("{:?}", node.padding.left)
    };
    assert!(side >= 36.0, "{side} px leaves the text on the torn edge");
}

#[test]
fn a_click_takes_the_job_of_a_briefing_opened_from_a_fresh_menu() {
    let mut app = menu_app(Profile::new());
    assert_eq!(menu(&app).selected_entry(), MenuEntry::NewGame);
    key(&mut app, KeyCode::Enter);
    run(&mut app, 2);
    assert_eq!(
        *app.world().resource::<Screen>(),
        Screen::Briefing(MissionId::Tutorial)
    );
    let before = menu(&app);
    let brief = rows(&mut app);
    // One row takes the job, the other goes back.
    assert_eq!(
        brief.iter().map(|r| r.1.action).collect::<Vec<_>>(),
        vec![RowAction::Pick(0), RowAction::Back]
    );
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: brief[0].0 });
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Screen>(), Screen::Game);
    assert_eq!(
        app.world().resource::<Heard>().1,
        vec![
            FlowRequest::OpenMenu { jobs: false },
            FlowRequest::NewGame,
            FlowRequest::Start(MissionId::Tutorial)
        ]
    );
    // The main menu behind the briefing keeps its highlight.
    assert_eq!(menu(&app), before);
}
