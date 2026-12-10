// SPDX-License-Identifier: GPL-3.0-or-later
//! Heads-up display: FPS counter, crosshair, light gem, mentor subtitles,
//! stance and health line, and a pause notice.
//!
//! Styling is muted parchment and soot, no neon. The light gem is driven by
//! [`light_exposure`], a simple estimate from distance to lit lights; the
//! stealth rules will replace it later.

use crate::level::GameLight;
use crate::player::motor::{Motion, Stance};
use crate::player::{GameCommand, Paused, PlayerState};
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use std::collections::VecDeque;

/// One line of spoken text.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleLine {
    /// Who speaks.
    pub speaker: String,
    /// What is said.
    pub text: String,
    /// Seconds on screen.
    pub seconds: f32,
}

impl SubtitleLine {
    /// A line from Benedikt, the mentor.
    pub fn mentor(text: &str, seconds: f32) -> Self {
        Self {
            speaker: "Benedikt".to_string(),
            text: text.to_string(),
            seconds,
        }
    }
}

/// Queue of subtitles; one is shown at a time.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Subtitles {
    queue: VecDeque<SubtitleLine>,
    current: Option<(SubtitleLine, f32)>,
}

impl Subtitles {
    /// Adds a line to the end of the queue.
    pub fn push(&mut self, line: SubtitleLine) {
        self.queue.push_back(line);
    }

    /// Advances time; shows the next line when the current one expires.
    pub fn tick(&mut self, dt: f32) {
        if let Some((_, left)) = &mut self.current {
            *left -= dt;
            if *left > 0.0 {
                return;
            }
            self.current = None;
        }
        self.current = self.queue.pop_front().map(|l| {
            let s = l.seconds;
            (l, s)
        });
    }

    /// The line on screen, formatted as "Speaker: text".
    pub fn current_text(&self) -> Option<String> {
        self.current
            .as_ref()
            .map(|(l, _)| format!("{}: {}", l.speaker, l.text))
    }

    /// Lines still waiting.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }
}

/// The mentor's opening remarks.
pub fn opening_lines() -> Vec<SubtitleLine> {
    vec![
        SubtitleLine::mentor(
            "Evening, apprentice. Or morning. Thieves keep honest hours only by accident.",
            5.5,
        ),
        SubtitleLine::mentor(
            "Walk with W, A, S and D. Or the arrow keys, if you are the sort who reads signs.",
            5.5,
        ),
        SubtitleLine::mentor(
            "Hold Ctrl to crouch. Guards seldom look at knee height. It is beneath them.",
            5.5,
        ),
        SubtitleLine::mentor(
            "That gem at the bottom shows how lit you are. Bright gem, short career.",
            5.5,
        ),
        SubtitleLine::mentor(
            "Space jumps. Against a ledge it hauls you up, like a dignified sack of turnips.",
            6.0,
        ),
    ]
}

/// What the mentor says about features that are not in the yard yet.
pub fn command_quip(command: GameCommand) -> Option<&'static str> {
    match command {
        GameCommand::QuickSave => {
            Some("Saving? Write it on your hand. The proper ledger comes later.")
        }
        GameCommand::QuickLoad => {
            Some("Nothing to go back to yet. That is the spirit of the trade.")
        }
        GameCommand::ToggleMap => {
            Some("The map is in my other coat. Learn the yard with your feet.")
        }
        GameCommand::ToggleInventory => Some("Your pockets hold lint and ambition. Mostly lint."),
        GameCommand::Interact
        | GameCommand::Primary
        | GameCommand::Secondary
        | GameCommand::Cancel
        | GameCommand::SelectSlot(_) => None,
    }
}

/// Estimated illumination in `0..=1` at `point` from lit lights.
///
/// Each lit light adds `intensity × (1 − d / radius)²` within its radius.
pub fn light_exposure<'a>(
    lights: impl IntoIterator<Item = (Vec3, &'a GameLight)>,
    point: Vec3,
) -> f32 {
    lights
        .into_iter()
        .filter(|(_, l)| l.lit && l.radius > 0.0)
        .map(|(pos, l)| {
            let falloff = (1.0 - pos.distance(point) / l.radius).max(0.0);
            l.intensity * falloff * falloff
        })
        .sum::<f32>()
        .min(1.0)
}

/// Gem colour for an exposure: dull slate when hidden, warm amber when lit.
pub fn gem_color(exposure: f32) -> Color {
    let t = exposure.clamp(0.0, 1.0);
    let dark = [0.07, 0.08, 0.09];
    let lit = [0.93, 0.74, 0.42];
    Color::srgb(
        dark[0] + (lit[0] - dark[0]) * t,
        dark[1] + (lit[1] - dark[1]) * t,
        dark[2] + (lit[2] - dark[2]) * t,
    )
}

/// FPS label text.
pub fn format_fps(fps: Option<f64>) -> String {
    fps.map_or_else(
        || "FPS --".to_string(),
        |f| format!("FPS {:.0}", f.max(0.0)),
    )
}

/// Stance, motion and health line.
pub fn status_text(state: &PlayerState) -> String {
    let stance = match state.stance() {
        Stance::Standing => "Standing",
        Stance::Crouching => "Crouching",
    };
    let motion = match state.motion() {
        Motion::Idle => "still",
        Motion::Sneaking => "sneaking",
        Motion::Walking => "walking",
        Motion::Running => "running",
        Motion::Airborne => "in the air",
        Motion::Climbing => "climbing",
        Motion::Mantling => "climbing up",
    };
    let blocked = if state.stand_blocked {
        " (no headroom)"
    } else {
        ""
    };
    format!("{stance}, {motion}{blocked} · Health: unhurt")
}

/// Current light estimate at the player's chest.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct LightExposure(pub f32);

/// Marks the FPS label.
#[derive(Component, Debug, Clone, Copy)]
pub struct FpsText;
/// Marks the light gem.
#[derive(Component, Debug, Clone, Copy)]
pub struct LightGem;
/// Marks the subtitle panel.
#[derive(Component, Debug, Clone, Copy)]
pub struct SubtitlePanel;
/// Marks the subtitle text.
#[derive(Component, Debug, Clone, Copy)]
pub struct SubtitleText;
/// Marks the stance and health line.
#[derive(Component, Debug, Clone, Copy)]
pub struct StatusText;
/// Marks the pause notice.
#[derive(Component, Debug, Clone, Copy)]
pub struct PauseNotice;

/// Parchment text colour.
pub const PARCHMENT: Color = Color::srgb(0.88, 0.83, 0.7);
/// Dark, translucent panel colour.
pub const SOOT: Color = Color::srgba(0.08, 0.065, 0.05, 0.74);
/// Thin border colour.
pub const BRASS: Color = Color::srgb(0.46, 0.39, 0.27);

/// Builds the HUD tree.
pub fn spawn_hud(mut commands: Commands) {
    let small = TextFont::from_font_size(15.0);
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        children![
            (
                Text::new(format_fps(None)),
                small.clone(),
                TextColor(PARCHMENT.with_alpha(0.8)),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(10),
                    top: px(8),
                    ..default()
                },
                FpsText,
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    top: percent(50),
                    width: px(4),
                    height: px(4),
                    margin: UiRect::new(px(-2), px(0), px(-2), px(0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(PARCHMENT.with_alpha(0.55)),
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    bottom: px(22),
                    width: px(36),
                    height: px(36),
                    margin: UiRect::left(px(-18)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BorderColor::all(BRASS),
                BackgroundColor(gem_color(0.0)),
                LightGem,
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(20),
                    width: percent(60),
                    bottom: px(70),
                    padding: UiRect::axes(px(14), px(8)),
                    border: UiRect::all(px(1)),
                    justify_content: JustifyContent::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(SOOT),
                BorderColor::all(BRASS.with_alpha(0.6)),
                SubtitlePanel,
                children![(
                    Text::new(""),
                    TextFont::from_font_size(19.0),
                    TextColor(PARCHMENT),
                    TextLayout::justify(Justify::Center),
                    SubtitleText,
                )],
            ),
            (
                Text::new(""),
                small,
                TextColor(PARCHMENT.with_alpha(0.75)),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(12),
                    bottom: px(10),
                    ..default()
                },
                StatusText,
            ),
            (
                Text::new("Paused. Click to carry on."),
                TextFont::from_font_size(26.0),
                TextColor(PARCHMENT),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(38),
                    top: percent(40),
                    display: Display::None,
                    ..default()
                },
                PauseNotice,
            ),
        ],
    ));
}

/// Queues the mentor's opening lines.
pub fn queue_opening(mut subtitles: ResMut<Subtitles>) {
    for line in opening_lines() {
        subtitles.push(line);
    }
}

/// Updates the FPS label.
pub fn update_fps(store: Option<Res<DiagnosticsStore>>, mut text: Query<&mut Text, With<FpsText>>) {
    let fps = store
        .as_deref()
        .and_then(|s| s.get(&FrameTimeDiagnosticsPlugin::FPS))
        .and_then(bevy::diagnostic::Diagnostic::smoothed);
    let label = format_fps(fps);
    for mut t in &mut text {
        if t.0 != label {
            t.0.clone_from(&label);
        }
    }
}

/// Estimates exposure and colours the gem.
pub fn update_light_gem(
    state: Res<PlayerState>,
    lights: Query<(&Transform, &GameLight)>,
    mut exposure: ResMut<LightExposure>,
    mut gem: Query<&mut BackgroundColor, With<LightGem>>,
) {
    let chest = state.position() + Vec3::Y * (state.eye_height * 0.7);
    exposure.0 = light_exposure(lights.iter().map(|(t, l)| (t.translation, l)), chest);
    for mut bg in &mut gem {
        bg.0 = gem_color(exposure.0);
    }
}

/// Advances subtitles and shows the current line.
pub fn update_subtitles(
    time: Res<Time>,
    mut subtitles: ResMut<Subtitles>,
    mut commands_in: MessageReader<GameCommand>,
    mut panel: Query<&mut Node, With<SubtitlePanel>>,
    mut text: Query<&mut Text, With<SubtitleText>>,
) {
    for quip in commands_in.read().filter_map(|c| command_quip(*c)) {
        subtitles.push(SubtitleLine::mentor(quip, 4.0));
    }
    subtitles.tick(time.delta_secs());
    let current = subtitles.current_text();
    for mut node in &mut panel {
        node.display = if current.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut t in &mut text {
        t.0 = current.clone().unwrap_or_default();
    }
}

/// Updates the stance line and the pause notice.
pub fn update_status(
    state: Res<PlayerState>,
    paused: Res<Paused>,
    mut status: Query<&mut Text, With<StatusText>>,
    mut notice: Query<&mut Node, With<PauseNotice>>,
) {
    let line = status_text(&state);
    for mut t in &mut status {
        if t.0 != line {
            t.0.clone_from(&line);
        }
    }
    for mut node in &mut notice {
        node.display = if paused.0 {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Draws and updates the HUD.
#[derive(Debug, Default)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Subtitles>()
            .init_resource::<LightExposure>()
            .add_systems(Startup, (spawn_hud, queue_opening))
            .add_systems(
                Update,
                (
                    update_fps,
                    update_light_gem,
                    update_subtitles,
                    update_status,
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::Diagnostic;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn lamp(radius: f32, intensity: f32, lit: bool) -> GameLight {
        GameLight {
            id: 1,
            radius,
            intensity,
            lit,
        }
    }

    #[test]
    fn subtitles_play_in_order_and_expire() {
        let mut s = Subtitles::default();
        assert_eq!(s.current_text(), None);
        s.push(SubtitleLine::mentor("One.", 1.0));
        s.push(SubtitleLine {
            speaker: "Guard".to_string(),
            text: "Ünd zwei? 🤔".to_string(),
            seconds: 0.5,
        });
        assert_eq!(s.pending(), 2);
        s.tick(0.1);
        assert_eq!(s.current_text().as_deref(), Some("Benedikt: One."));
        s.tick(0.5);
        assert_eq!(s.current_text().as_deref(), Some("Benedikt: One."));
        s.tick(0.5);
        assert_eq!(s.current_text().as_deref(), Some("Guard: Ünd zwei? 🤔"));
        s.tick(0.6);
        assert_eq!(s.current_text(), None);
        assert_eq!(s.pending(), 0);
    }

    #[test]
    fn opening_lines_are_from_the_mentor() {
        let lines = opening_lines();
        assert_eq!(lines.len(), 5);
        assert!(
            lines
                .iter()
                .all(|l| l.speaker == "Benedikt" && l.seconds >= 5.0)
        );
        assert!(lines[2].text.contains("crouch"));
    }

    #[test]
    fn quips_only_for_unwired_features() {
        assert!(command_quip(GameCommand::QuickSave).is_some());
        assert!(command_quip(GameCommand::QuickLoad).is_some());
        assert!(command_quip(GameCommand::ToggleMap).is_some());
        assert!(command_quip(GameCommand::ToggleInventory).is_some());
        assert_eq!(command_quip(GameCommand::Interact), None);
        assert_eq!(command_quip(GameCommand::SelectSlot(2)), None);
    }

    #[test]
    fn exposure_falls_off_and_ignores_dark_lights() {
        let l = lamp(4.0, 0.8, true);
        let at = Vec3::ZERO;
        assert!((light_exposure([(at, &l)], at) - 0.8).abs() < 1e-6);
        // Half way: 0.8 × 0.25.
        assert!((light_exposure([(at, &l)], Vec3::X * 2.0) - 0.2).abs() < 1e-6);
        assert!(light_exposure([(at, &l)], Vec3::X * 5.0).abs() < 1e-6);
        let out = lamp(4.0, 0.8, false);
        assert!(light_exposure([(at, &out)], at).abs() < 1e-6);
        let zero = lamp(0.0, 1.0, true);
        assert!(light_exposure([(at, &zero)], at).abs() < 1e-6);
        // Several lights add up but cap at 1.
        assert!((light_exposure([(at, &l), (at, &l)], at) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn gem_colour_and_labels() {
        assert_eq!(gem_color(0.0), Color::srgb(0.07, 0.08, 0.09));
        assert_eq!(gem_color(2.0), Color::srgb(0.93, 0.74, 0.42));
        assert_eq!(format_fps(None), "FPS --");
        assert_eq!(format_fps(Some(59.6)), "FPS 60");
        assert_eq!(format_fps(Some(-3.0)), "FPS 0");
    }

    #[test]
    fn status_line_names_stance_motion_and_headroom() {
        let mut s = PlayerState::default();
        assert_eq!(status_text(&s), "Standing, still · Health: unhurt");
        s.body.stance = Stance::Crouching;
        s.stand_blocked = true;
        for (motion, word) in [
            (Motion::Sneaking, "sneaking"),
            (Motion::Walking, "walking"),
            (Motion::Running, "running"),
            (Motion::Airborne, "in the air"),
            (Motion::Climbing, "climbing"),
            (Motion::Mantling, "climbing up"),
        ] {
            s.body.motion = motion;
            assert_eq!(
                status_text(&s),
                format!("Crouching, {word} (no headroom) · Health: unhurt")
            );
        }
    }

    fn hud_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .init_resource::<PlayerState>()
            .init_resource::<Paused>()
            .add_message::<GameCommand>()
            .add_plugins(HudPlugin);
        app
    }

    fn text_of<C: Component>(app: &mut App) -> String {
        app.world_mut()
            .query_filtered::<&Text, With<C>>()
            .single(app.world())
            .unwrap()
            .0
            .clone()
    }

    fn display_of<C: Component>(app: &mut App) -> Display {
        app.world_mut()
            .query_filtered::<&Node, With<C>>()
            .single(app.world())
            .unwrap()
            .display
    }

    #[test]
    fn hud_shows_status_subtitles_and_pause() {
        let mut app = hud_app();
        app.update();
        app.update();
        assert_eq!(text_of::<FpsText>(&mut app), "FPS --");
        assert_eq!(
            text_of::<StatusText>(&mut app),
            "Standing, still · Health: unhurt"
        );
        assert!(text_of::<SubtitleText>(&mut app).starts_with("Benedikt: Evening"));
        assert_eq!(display_of::<SubtitlePanel>(&mut app), Display::Flex);
        assert_eq!(display_of::<PauseNotice>(&mut app), Display::None);
        app.insert_resource(Paused(true));
        app.update();
        assert_eq!(display_of::<PauseNotice>(&mut app), Display::Flex);
        // All five lines run out after about 28 s.
        for _ in 0..300 {
            app.update();
        }
        assert_eq!(display_of::<SubtitlePanel>(&mut app), Display::None);
        assert_eq!(text_of::<SubtitleText>(&mut app), "");
        app.world_mut().write_message(GameCommand::ToggleMap);
        app.update();
        assert!(text_of::<SubtitleText>(&mut app).contains("other coat"));
    }

    #[test]
    fn fps_label_reads_the_diagnostic() {
        let mut app = hud_app();
        let mut store = DiagnosticsStore::default();
        let mut d = Diagnostic::new(FrameTimeDiagnosticsPlugin::FPS).with_smoothing_factor(0.0);
        d.add_measurement(bevy::diagnostic::DiagnosticMeasurement {
            time: bevy::platform::time::Instant::now(),
            value: 42.0,
        });
        store.add(d);
        app.insert_resource(store);
        app.update();
        assert_eq!(text_of::<FpsText>(&mut app), "FPS 42");
    }

    #[test]
    fn gem_lights_up_next_to_a_lamp() {
        let mut app = hud_app();
        app.world_mut()
            .spawn((Transform::from_xyz(0.0, 1.1, 0.0), lamp(5.0, 1.0, true)));
        app.update();
        let exposure = app.world().resource::<LightExposure>().0;
        assert!(exposure > 0.95, "{exposure}");
        let bg = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<LightGem>>()
            .single(app.world())
            .unwrap()
            .0;
        assert_eq!(bg, gem_color(exposure));
    }
}
