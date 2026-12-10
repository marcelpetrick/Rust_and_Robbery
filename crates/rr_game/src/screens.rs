// SPDX-License-Identifier: GPL-3.0-or-later
//! Full-screen overlays: the pause menu (Resume, Restart, Quit), the death
//! screen and the mission summary.
//!
//! The pause menu appears while [`Paused`] is set; the cursor is released
//! by the player module. Its entries are clickable buttons, and each also
//! has a key, named in its caption: pause again to resume, restart, quit. On the death screen the quickload key loads and
//! the restart key starts over; on the summary the restart key replays.
//! The reward on the summary comes only from
//! [`rr_core::mission::mission_reward`].

use crate::hud::{BRASS, PARCHMENT, RUST_RED, SOOT, set_text};
use crate::input::{Action, ActionState, InputBindings};
use crate::interact::Mission;
use crate::player::{Paused, Phase};
use crate::tutorial::clock;
use crate::vitals::{DeathCause, death_text};
use bevy::app::AppExit;
use bevy::prelude::*;
use rr_core::mission::{MissionState, mission_reward};

/// Ask to start the tutorial over.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartRequest;

/// A pause menu entry was chosen (clicked, or picked with its key).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuChoice(pub MenuButton);

/// A pause menu button.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    /// Back to the game.
    Resume,
    /// Start over.
    Restart,
    /// Leave the game.
    Quit,
}

impl MenuButton {
    /// Every entry, top to bottom.
    pub const ALL: [Self; 3] = [Self::Resume, Self::Restart, Self::Quit];

    /// The key action that picks this entry.
    pub fn key(self) -> Action {
        match self {
            Self::Resume => Action::Pause,
            Self::Restart => Action::Restart,
            Self::Quit => Action::Quit,
        }
    }

    /// Button caption.
    pub fn caption(self) -> &'static str {
        match self {
            Self::Resume => "Resume",
            Self::Restart => "Restart",
            Self::Quit => "Quit",
        }
    }
}

/// Marks the pause overlay.
#[derive(Component, Debug, Clone, Copy)]
pub struct PauseOverlay;

/// Marks the death or summary overlay.
#[derive(Component, Debug, Clone, Copy)]
pub struct EndOverlay;

/// Marks the death or summary text.
#[derive(Component, Debug, Clone, Copy)]
pub struct EndText;

/// Caption of a menu entry with its key, for example `Quit (Q)`.
pub fn menu_label(button: MenuButton, bindings: &InputBindings) -> String {
    format!("{} ({})", button.caption(), bindings.label(button.key()))
}

/// Text of the death screen.
pub fn death_screen(cause: &DeathCause, bindings: &InputBindings) -> String {
    format!(
        "{}\n\n{} to load, {} to restart",
        death_text(cause.0),
        bindings.label(Action::QuickLoad),
        bindings.label(Action::Restart)
    )
}

/// Text of the mission summary.
pub fn summary_screen(mission: &MissionState, bindings: &InputBindings) -> String {
    let optional_done = mission
        .objectives
        .iter()
        .filter(|o| o.optional && o.done)
        .count();
    format!(
        "Mission complete\nOld Benedikt's Practice Yard\n\n\
         Loot value: {} coins\nTime: {}\nOptional objectives: {}\n\
         Alarms raised: {}\nKnockouts: {}\nKills: {}\n\n\
         Reward: {} coins\n\n{} to play again, {} to quit",
        mission.loot_collected,
        clock(mission.elapsed),
        optional_done,
        mission.alarms_raised,
        mission.knockouts,
        mission.kills,
        mission_reward(mission),
        bindings.label(Action::Restart),
        bindings.label(Action::Pause),
    )
}

/// Builds the overlays (hidden).
pub fn spawn_screens(mut commands: Commands, bindings: Res<InputBindings>) {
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
    commands
        .spawn((
            full.clone(),
            BackgroundColor(Color::srgba(0.02, 0.02, 0.03, 0.72)),
            PauseOverlay,
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("Paused"),
                TextFont::from_font_size(40.0),
                TextColor(PARCHMENT),
            ));
            for b in MenuButton::ALL {
                p.spawn((
                    b,
                    bevy::ui_widgets::Button,
                    Node {
                        width: px(220),
                        padding: UiRect::axes(px(16), px(8)),
                        border: UiRect::all(px(1)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(SOOT),
                    BorderColor::all(BRASS),
                    children![(
                        Text::new(menu_label(b, &bindings)),
                        TextFont::from_font_size(22.0),
                        TextColor(PARCHMENT),
                    )],
                ));
            }
        });
    commands.spawn((
        full,
        BackgroundColor(Color::srgba(0.03, 0.02, 0.02, 0.8)),
        EndOverlay,
        GlobalZIndex(11),
        children![(
            Text::new(""),
            TextFont::from_font_size(26.0),
            TextColor(PARCHMENT),
            TextLayout::justify(Justify::Center),
            EndText,
        )],
    ));
}

/// Shows or hides the overlays and fills the end text.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Two overlays.
pub fn update_screens(
    paused: Res<Paused>,
    phase: Res<Phase>,
    cause: Res<DeathCause>,
    mission: Res<Mission>,
    bindings: Res<InputBindings>,
    mut pause: Query<&mut Node, (With<PauseOverlay>, Without<EndOverlay>)>,
    mut end: Query<(&mut Node, &mut BackgroundColor), (With<EndOverlay>, Without<PauseOverlay>)>,
    mut text: Query<&mut Text, With<EndText>>,
) {
    let show = |on: bool| if on { Display::Flex } else { Display::None };
    for mut n in &mut pause {
        let d = show(paused.0 && phase.is_playing());
        if n.display != d {
            n.display = d;
        }
    }
    let (line, tint) = match *phase {
        Phase::Playing => (String::new(), SOOT),
        Phase::Dead => (death_screen(&cause, &bindings), RUST_RED.with_alpha(0.35)),
        Phase::Complete => (summary_screen(&mission.0, &bindings), SOOT),
    };
    for (mut n, mut bg) in &mut end {
        let d = show(!phase.is_playing());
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

/// Turns a clicked menu button into a [`MenuChoice`]. The button widget
/// sends [`Activate`](bevy::ui_widgets::Activate) when it is clicked.
pub fn activate_menu(
    activate: On<bevy::ui_widgets::Activate>,
    buttons: Query<&MenuButton>,
    mut choices: MessageWriter<MenuChoice>,
) {
    if let Ok(button) = buttons.get(activate.entity) {
        choices.write(MenuChoice(*button));
    }
}

/// Handles menu choices and the end-screen keys. While paused the restart
/// and quit keys work too, so the menu needs no mouse; the pause key itself
/// resumes (handled by the player module).
pub fn screen_input(
    actions: Res<ActionState>,
    phase: Res<Phase>,
    mut paused: ResMut<Paused>,
    mut choices: MessageReader<MenuChoice>,
    mut restart: MessageWriter<RestartRequest>,
    mut exit: MessageWriter<AppExit>,
) {
    let keyed = [MenuButton::Restart, MenuButton::Quit]
        .into_iter()
        .filter(|b| paused.0 && actions.just_pressed(b.key()));
    let picked: Vec<MenuButton> = choices.read().map(|c| c.0).chain(keyed).collect();
    for button in picked {
        if !paused.0 {
            continue;
        }
        match button {
            MenuButton::Resume => paused.0 = false,
            MenuButton::Restart => {
                paused.0 = false;
                restart.write(RestartRequest);
            }
            MenuButton::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
    if phase.is_playing() {
        return;
    }
    if actions.just_pressed(Action::Restart) {
        restart.write(RestartRequest);
    }
    if *phase == Phase::Complete && actions.just_pressed(Action::Pause) {
        exit.write(AppExit::Success);
    }
}

/// Overlays and their input.
#[derive(Debug, Default)]
pub struct ScreensPlugin;

impl Plugin for ScreensPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<RestartRequest>()
            .add_message::<MenuChoice>()
            .add_message::<AppExit>()
            .add_observer(activate_menu)
            .add_systems(Startup, spawn_screens)
            .add_systems(Update, (screen_input, update_screens).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{game_app, run};
    use crate::text::tests::assert_font_safe;
    use rr_core::health::DamageCause;

    #[test]
    fn screens_name_the_keys_and_the_reward() {
        let b = InputBindings::default();
        let d = death_screen(&DeathCause(Some(DamageCause::Blade)), &b);
        assert_eq!(
            d,
            "The guard's sword was, in the end, more persuasive.\nBenedikt sighs audibly.\n\nF9 to load, R to restart"
        );
        let mut m = crate::interact::tutorial_mission();
        m.add_loot(165);
        m.complete("spoon");
        m.complete("leave");
        m.complete("goblet");
        m.record_knockout();
        m.elapsed = 312.4;
        let s = summary_screen(&m, &b);
        assert!(s.starts_with("Mission complete\nOld Benedikt's Practice Yard"));
        assert!(s.contains("Loot value: 165 coins\nTime: 5:12\nOptional objectives: 1\n"));
        assert!(s.contains("Alarms raised: 0\nKnockouts: 1\nKills: 0"));
        assert!(s.contains(&format!("Reward: {} coins", mission_reward(&m))));
        assert!(s.contains("Reward: 315 coins"));
        assert!(s.ends_with("R to play again, Esc to quit"));
        assert_font_safe(&d);
        assert_font_safe(&s);
        for b in MenuButton::ALL {
            assert_font_safe(b.caption());
        }
    }

    fn display<C: Component>(app: &mut App) -> Display {
        app.world_mut()
            .query_filtered::<&Node, With<C>>()
            .single(app.world())
            .unwrap()
            .display
    }

    #[derive(Resource, Default)]
    struct Seen(usize, usize);

    fn press_button(app: &mut App, which: MenuButton) {
        app.world_mut().write_message(MenuChoice(which));
    }

    #[test]
    fn the_pause_menu_resumes_restarts_and_quits() {
        let mut app = game_app();
        app.init_resource::<Seen>().add_systems(
            Last,
            |mut r: MessageReader<RestartRequest>,
             mut e: MessageReader<AppExit>,
             mut s: ResMut<Seen>| {
                s.0 += r.read().count();
                s.1 += e.read().count();
            },
        );
        run(&mut app, 1);
        assert_eq!(display::<PauseOverlay>(&mut app), Display::None);
        app.insert_resource(Paused(true));
        run(&mut app, 1);
        assert_eq!(display::<PauseOverlay>(&mut app), Display::Flex);
        press_button(&mut app, MenuButton::Resume);
        run(&mut app, 1);
        assert!(!app.world().resource::<Paused>().0);
        app.insert_resource(Paused(true));
        press_button(&mut app, MenuButton::Restart);
        run(&mut app, 1);
        assert!(!app.world().resource::<Paused>().0);
        assert_eq!(app.world().resource::<Seen>().0, 1);
        // Not paused: a stray click does nothing.
        press_button(&mut app, MenuButton::Quit);
        run(&mut app, 1);
        assert_eq!(app.world().resource::<Seen>().1, 0);
        // The restart key works in the menu.
        app.insert_resource(Paused(true));
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Restart, true);
        run(&mut app, 1);
        assert_eq!(app.world().resource::<Seen>().0, 2);
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Restart, false);
        app.insert_resource(Paused(true));
        press_button(&mut app, MenuButton::Quit);
        run(&mut app, 1);
        assert_eq!(app.world().resource::<Seen>().1, 1);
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

    fn seen_app() -> App {
        let mut app = game_app();
        app.init_resource::<Seen>().add_systems(
            Last,
            |mut r: MessageReader<RestartRequest>,
             mut e: MessageReader<AppExit>,
             mut s: ResMut<Seen>| {
                s.0 += r.read().count();
                s.1 += e.read().count();
            },
        );
        app
    }

    #[test]
    fn menu_captions_name_their_keys() {
        let b = InputBindings::default();
        assert_eq!(menu_label(MenuButton::Resume, &b), "Resume (Esc)");
        assert_eq!(menu_label(MenuButton::Restart, &b), "Restart (R)");
        assert_eq!(menu_label(MenuButton::Quit, &b), "Quit (Q)");
        for button in MenuButton::ALL {
            assert_font_safe(&menu_label(button, &b));
        }
        let mut app = game_app();
        let captions: Vec<String> = app
            .world_mut()
            .query_filtered::<&Children, With<bevy::ui_widgets::Button>>()
            .iter(app.world())
            .flat_map(|c| c.iter().collect::<Vec<_>>())
            .filter_map(|e| app.world().get::<Text>(e).map(|t| t.0.clone()))
            .collect();
        assert_eq!(captions, vec!["Resume (Esc)", "Restart (R)", "Quit (Q)"]);
    }

    #[test]
    fn the_quit_key_leaves_only_from_the_menu() {
        let mut app = seen_app();
        run(&mut app, 1);
        // While playing, Q leans; it never quits.
        tap(&mut app, Action::Quit);
        assert_eq!(app.world().resource::<Seen>().1, 0);
        tap(&mut app, Action::Pause);
        assert!(app.world().resource::<Paused>().0);
        tap(&mut app, Action::Quit);
        assert_eq!(app.world().resource::<Seen>().1, 1);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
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
        assert!(app.world().resource::<Paused>().0);
        assert_eq!(app.should_exit(), None);
        let quit = app
            .world_mut()
            .query::<(Entity, &MenuButton)>()
            .iter(app.world())
            .find(|(_, b)| **b == MenuButton::Quit)
            .map(|(e, _)| e)
            .unwrap();
        // The pointer lands on the caption; the events bubble to the button.
        let caption = app.world().get::<Children>(quit).unwrap()[0];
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
        // Button down on one frame, up (click, then release) on a later one.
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

    #[test]
    fn clicked_menu_buttons_act() {
        let mut app = seen_app();
        let button = |app: &mut App, which: MenuButton| {
            app.world_mut()
                .query::<(Entity, &MenuButton)>()
                .iter(app.world())
                .find(|(_, b)| **b == which)
                .map(|(e, _)| e)
                .unwrap()
        };
        let click = |app: &mut App, entity: Entity| {
            app.world_mut()
                .trigger(bevy::ui_widgets::Activate { entity });
            run(app, 1);
        };
        app.insert_resource(Paused(true));
        let resume = button(&mut app, MenuButton::Resume);
        click(&mut app, resume);
        assert!(!app.world().resource::<Paused>().0);
        app.insert_resource(Paused(true));
        let quit = button(&mut app, MenuButton::Quit);
        click(&mut app, quit);
        assert_eq!(app.world().resource::<Seen>().1, 1);
        // Activating something that is not a menu button does nothing.
        let other = app.world_mut().spawn_empty().id();
        click(&mut app, other);
        assert_eq!(app.world().resource::<Seen>().1, 1);
    }

    #[test]
    fn end_screens_show_with_their_text() {
        let mut app = game_app();
        app.init_resource::<Seen>().add_systems(
            Last,
            |mut r: MessageReader<RestartRequest>, mut s: ResMut<Seen>| {
                s.0 += r.read().count();
            },
        );
        app.insert_resource(Phase::Dead);
        app.insert_resource(DeathCause(Some(DamageCause::Fall)));
        run(&mut app, 1);
        assert_eq!(display::<EndOverlay>(&mut app), Display::Flex);
        let text = app
            .world_mut()
            .query_filtered::<&Text, With<EndText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert!(text.starts_with("Gravity remains undefeated.\nBenedikt sighs audibly."));
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Restart, true);
        run(&mut app, 1);
        assert_eq!(app.world().resource::<Seen>().0, 1);
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Restart, false);
        run(&mut app, 2);
        assert_eq!(
            *app.world().resource::<Phase>(),
            Phase::Playing,
            "restarted"
        );
        app.insert_resource(Phase::Complete);
        run(&mut app, 1);
        let text = app
            .world_mut()
            .query_filtered::<&Text, With<EndText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert!(text.starts_with("Mission complete"));
        // On the summary the pause key leaves the game.
        assert_eq!(app.should_exit(), None);
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Pause, true);
        run(&mut app, 1);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(Action::Pause, false);
        app.insert_resource(Phase::Playing);
        run(&mut app, 1);
        assert_eq!(display::<EndOverlay>(&mut app), Display::None);
    }
}
