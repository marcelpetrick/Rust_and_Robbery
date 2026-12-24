// SPDX-License-Identifier: GPL-3.0-or-later
//! Heads-up display: FPS counter, crosshair, light gem, subtitles and the
//! stance, health and equipment line.
//!
//! Styling is muted parchment and soot, no neon. The light gem shows the
//! player's visibility from the stealth rules ([`PlayerExposure`]).
//! Subtitles have two channels: the mentor's queue of lessons, and a single
//! line for guard barks that replaces the previous bark. Every string passes
//! through [`hud_safe`] on its way into a text widget.

use crate::player::PlayerState;
use crate::player::motor::{Motion, Stance};
use crate::stealth::PlayerExposure;
use crate::text::hud_safe;
use crate::vitals::PlayerHealth;
use bevy::camera::visibility::VisibilitySystems;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use rr_core::health::InjuryLevel;
use std::collections::VecDeque;

/// Whose voice a line is spoken in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceId {
    /// Old Benedikt, the mentor.
    Mentor,
    /// Gerald, the nervous trainee guard.
    Trainee,
    /// Sergeant Ottokar.
    Sergeant,
    /// No voice: a caption only.
    Caption,
}

/// One line of spoken text.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleLine {
    /// Who speaks.
    pub speaker: String,
    /// What is said.
    pub text: String,
    /// Seconds on screen.
    pub seconds: f32,
    /// Voice for the mumbled speech under the subtitle.
    pub voice: VoiceId,
}

impl SubtitleLine {
    /// A line from Benedikt, the mentor.
    pub fn mentor(text: &str, seconds: f32) -> Self {
        Self {
            speaker: "Benedikt".to_string(),
            text: text.to_string(),
            seconds,
            voice: VoiceId::Mentor,
        }
    }

    /// A line from someone else.
    pub fn new(speaker: &str, text: &str, seconds: f32, voice: VoiceId) -> Self {
        Self {
            speaker: speaker.to_string(),
            text: text.to_string(),
            seconds,
            voice,
        }
    }

    /// "Speaker: text".
    pub fn formatted(&self) -> String {
        format!("{}: {}", self.speaker, self.text)
    }
}

/// Seconds a bark stays on screen: long enough to read, at least two seconds.
pub fn reading_time(text: &str) -> f32 {
    (1.2 + crate::text::visible_len(text) as f32 * 0.055).max(2.0)
}

/// Short message for the HUD notice line ("Quicksaved.", "Took the bow").
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Notify(pub String);

/// Seconds a notice stays on screen.
pub const NOTICE_SECONDS: f32 = 3.0;

/// The notice on screen and its time left.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Notice {
    /// Text shown.
    pub text: String,
    /// Seconds left.
    pub left: f32,
}

/// Interaction prompt, for example "F: Take the bow".
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Prompt(pub Option<String>);

/// A subtitle that just appeared, for the voice to speak it.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct LineStarted(pub SubtitleLine);

/// Mentor queue and the guard bark line.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Subtitles {
    queue: VecDeque<SubtitleLine>,
    current: Option<(SubtitleLine, f32)>,
    bark: Option<(SubtitleLine, f32)>,
    /// The bark on screen is an animal's caption, which any line may replace.
    caption_showing: bool,
    started: Vec<SubtitleLine>,
}

impl Subtitles {
    /// Adds a mentor line to the end of the queue.
    pub fn push(&mut self, line: SubtitleLine) {
        self.queue.push_back(line);
    }

    /// Drops every waiting and showing mentor line (a lesson moved on).
    pub fn clear_mentor(&mut self) {
        self.queue.clear();
        self.current = None;
    }

    /// Shows a bark at once, replacing the previous one.
    pub fn bark(&mut self, line: SubtitleLine) {
        self.started.push(line.clone());
        let s = line.seconds;
        self.bark = Some((line, s));
        self.caption_showing = false;
    }

    /// Shows an animal's caption in the bark line, unless a guard's line is
    /// still showing there: a purr never hides "Who's there?". A caption
    /// that does not show is dropped, not queued.
    pub fn caption(&mut self, line: SubtitleLine) {
        if self.bark.is_some() && !self.caption_showing {
            return;
        }
        self.bark(line);
        self.caption_showing = true;
    }

    /// Advances time; shows the next mentor line when the current one expires.
    pub fn tick(&mut self, dt: f32) {
        if let Some((_, left)) = &mut self.bark {
            *left -= dt;
            if *left <= 0.0 {
                self.bark = None;
            }
        }
        if let Some((_, left)) = &mut self.current {
            *left -= dt;
            if *left > 0.0 {
                return;
            }
            self.current = None;
        }
        self.current = self.queue.pop_front().map(|l| {
            self.started.push(l.clone());
            let s = l.seconds;
            (l, s)
        });
    }

    /// Lines that started since the last call.
    pub fn take_started(&mut self) -> Vec<SubtitleLine> {
        std::mem::take(&mut self.started)
    }

    /// The mentor line on screen, formatted as "Speaker: text".
    pub fn current_text(&self) -> Option<String> {
        self.current.as_ref().map(|(l, _)| l.formatted())
    }

    /// The bark on screen.
    pub fn bark_text(&self) -> Option<String> {
        self.bark.as_ref().map(|(l, _)| l.formatted())
    }

    /// Mentor lines still waiting.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// True while the mentor is speaking or has lines waiting.
    pub fn mentor_busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }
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

/// Gem brightness for a visibility: a little boost so a half-lit thief
/// already looks worried.
pub fn gem_level(visibility: f32) -> f32 {
    (visibility * 1.6).clamp(0.0, 1.0)
}

/// FPS label text.
pub fn format_fps(fps: Option<f64>) -> String {
    fps.map_or_else(
        || "FPS --".to_string(),
        |f| format!("FPS {:.0}", f.max(0.0)),
    )
}

/// Word for an injury level.
pub fn injury_word(level: InjuryLevel) -> &'static str {
    match level {
        InjuryLevel::Healthy => "unhurt",
        InjuryLevel::Bruised => "bruised",
        InjuryLevel::Wounded => "wounded",
        InjuryLevel::SeverelyWounded => "badly hurt",
    }
}

/// Stance, motion and health line. Plain ASCII separators only.
pub fn status_text(state: &PlayerState, health: Option<&PlayerHealth>) -> String {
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
    let health = health.map_or_else(
        || "Health: unhurt".to_string(),
        |h| {
            format!(
                "Health {:.0}/{:.0} ({})",
                h.0.hp.max(0.0).ceil(),
                h.0.max,
                injury_word(h.0.injury)
            )
        },
    );
    format!("{stance}, {motion}{blocked} | {health}")
}

/// Extra lines for the status panel (equipment, arrows), set by other systems.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusExtra(pub String);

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
/// Marks the bark line.
#[derive(Component, Debug, Clone, Copy)]
pub struct BarkText;

/// The shadow under the HUD lines that have no panel behind them, so they
/// stay readable over torch-lit stone (WISH-083).
pub const HUD_TEXT_SHADOW: TextShadow = TextShadow {
    offset: Vec2::splat(1.5),
    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
};
/// Marks the stance and health line.
#[derive(Component, Debug, Clone, Copy)]
pub struct StatusText;
/// Marks the notice line.
#[derive(Component, Debug, Clone, Copy)]
pub struct NoticeText;
/// Marks the interaction prompt.
#[derive(Component, Debug, Clone, Copy)]
pub struct PromptText;

/// Marks the root node of an overlay of the playing game: the HUD tree
/// (FPS counter, crosshair, light gem, bark line, subtitles, prompt,
/// notice, status line), the lesson line, the objectives panel, the
/// journal note and the debug text. `--no-hud` hides every one of them
/// (WISH-082). Menus and the pause, end, journal and map pages are not
/// layers and stay. A new root node of the playing game is either a layer
/// or one of those pages; a test fails for any other.
#[derive(Component, Debug, Clone, Copy)]
#[require(Visibility)]
pub struct HudLayer;

/// Whether the HUD layers are drawn; `--no-hud` turns them off.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudShown(pub bool);

impl Default for HudShown {
    fn default() -> Self {
        Self(true)
    }
}

/// Hides every HUD layer while the HUD is off. It only hides, every
/// frame, so a layer spawned later is hidden too; the layers' own systems
/// change `Node::display`, never `Visibility`.
pub fn hide_hud_layers(shown: Res<HudShown>, mut layers: Query<&mut Visibility, With<HudLayer>>) {
    if shown.0 {
        return;
    }
    for mut visibility in &mut layers {
        visibility.set_if_neq(Visibility::Hidden);
    }
}

/// Parchment text colour.
pub const PARCHMENT: Color = Color::srgb(0.88, 0.83, 0.7);
/// Dark, translucent panel colour.
pub const SOOT: Color = Color::srgba(0.08, 0.065, 0.05, 0.74);
/// Thin border colour.
pub const BRASS: Color = Color::srgb(0.46, 0.39, 0.27);
/// Muted red for alarms and danger.
pub const RUST_RED: Color = Color::srgb(0.72, 0.36, 0.27);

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
        HudLayer,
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
                Text::new(""),
                TextFont::from_font_size(18.0),
                TextColor(RUST_RED.mix(&PARCHMENT, 0.45)),
                HUD_TEXT_SHADOW,
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(20),
                    width: percent(60),
                    bottom: px(150),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BarkText,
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
                TextFont::from_font_size(18.0),
                TextColor(PARCHMENT),
                HUD_TEXT_SHADOW,
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(30),
                    width: percent(40),
                    top: percent(56),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                PromptText,
            ),
            (
                Text::new(""),
                small.clone(),
                TextColor(PARCHMENT.with_alpha(0.9)),
                HUD_TEXT_SHADOW,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(12),
                    bottom: px(32),
                    ..default()
                },
                NoticeText,
            ),
            (
                Text::new(""),
                small,
                TextColor(PARCHMENT.with_alpha(0.75)),
                HUD_TEXT_SHADOW,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(12),
                    bottom: px(10),
                    ..default()
                },
                StatusText,
            ),
        ],
    ));
}

/// Writes `value` into a text widget if it differs, folded to the font.
pub fn set_text(text: &mut Text, value: &str) {
    let safe = hud_safe(value);
    if text.0 != *safe {
        text.0 = safe.into_owned();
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
        set_text(&mut t, &label);
    }
}

/// Colours the gem from the player's visibility.
pub fn update_light_gem(
    exposure: Res<PlayerExposure>,
    mut gem: Query<&mut BackgroundColor, With<LightGem>>,
) {
    for mut bg in &mut gem {
        bg.0 = gem_color(gem_level(exposure.visibility));
    }
}

/// Advances subtitles, announces new lines and shows the current ones.
pub fn update_subtitles(
    time: Res<Time>,
    mut subtitles: ResMut<Subtitles>,
    mut started: MessageWriter<LineStarted>,
    mut panel: Query<&mut Node, With<SubtitlePanel>>,
    mut text: Query<&mut Text, (With<SubtitleText>, Without<BarkText>)>,
    mut bark: Query<&mut Text, (With<BarkText>, Without<SubtitleText>)>,
) {
    subtitles.tick(time.delta_secs());
    started.write_batch(subtitles.take_started().into_iter().map(LineStarted));
    let current = subtitles.current_text();
    for mut node in &mut panel {
        let wanted = if current.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != wanted {
            node.display = wanted;
        }
    }
    for mut t in &mut text {
        set_text(&mut t, current.as_deref().unwrap_or_default());
    }
    let bark_line = subtitles.bark_text().unwrap_or_default();
    for mut t in &mut bark {
        set_text(&mut t, &bark_line);
    }
}

/// Updates the stance, health and equipment line.
pub fn update_status(
    state: Res<PlayerState>,
    health: Option<Res<PlayerHealth>>,
    extra: Res<StatusExtra>,
    mut status: Query<&mut Text, With<StatusText>>,
) {
    let mut line = status_text(&state, health.as_deref());
    if !extra.0.is_empty() {
        line.push_str(" | ");
        line.push_str(&extra.0);
    }
    for mut t in &mut status {
        set_text(&mut t, &line);
    }
}

/// Shows the latest notice for a few seconds.
pub fn update_notice(
    time: Res<Time>,
    mut messages: MessageReader<Notify>,
    mut notice: ResMut<Notice>,
    mut text: Query<&mut Text, With<NoticeText>>,
) {
    if let Some(last) = messages.read().last() {
        notice.text.clone_from(&last.0);
        notice.left = NOTICE_SECONDS;
    } else if notice.left > 0.0 {
        notice.left -= time.delta_secs();
        if notice.left <= 0.0 {
            notice.text.clear();
        }
    }
    for mut t in &mut text {
        set_text(&mut t, &notice.text);
    }
}

/// Shows the interaction prompt.
pub fn update_prompt(prompt: Res<Prompt>, mut text: Query<&mut Text, With<PromptText>>) {
    let line = prompt.0.as_deref().unwrap_or_default();
    for mut t in &mut text {
        set_text(&mut t, line);
    }
}

/// Draws and updates the HUD.
#[derive(Debug, Default)]
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Subtitles>()
            .init_resource::<StatusExtra>()
            .init_resource::<PlayerExposure>()
            .init_resource::<Notice>()
            .init_resource::<Prompt>()
            .init_resource::<HudShown>()
            .add_message::<LineStarted>()
            .add_message::<Notify>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    update_fps,
                    update_light_gem,
                    update_subtitles,
                    update_status,
                    update_prompt,
                ),
            )
            // Notices come from Update systems; show them the same frame.
            .add_systems(PostUpdate, update_notice)
            // Before the visibility of the frame is worked out.
            .add_systems(
                PostUpdate,
                hide_hud_layers.before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::assert_font_safe;
    use bevy::diagnostic::Diagnostic;
    use bevy::time::TimeUpdateStrategy;
    use rr_core::health::{DamageCause, Health};
    use std::time::Duration;

    #[test]
    fn subtitles_play_in_order_and_expire() {
        let mut s = Subtitles::default();
        assert_eq!(s.current_text(), None);
        assert!(!s.mentor_busy());
        s.push(SubtitleLine::mentor("One.", 1.0));
        s.push(SubtitleLine::new(
            "Guard",
            "Ünd zwei? 🤔",
            0.5,
            VoiceId::Caption,
        ));
        assert_eq!(s.pending(), 2);
        assert!(s.mentor_busy());
        s.tick(0.1);
        assert_eq!(s.current_text().as_deref(), Some("Benedikt: One."));
        assert_eq!(s.take_started().len(), 1);
        assert_eq!(s.take_started(), Vec::new());
        s.tick(0.5);
        assert_eq!(s.current_text().as_deref(), Some("Benedikt: One."));
        s.tick(0.5);
        assert_eq!(s.current_text().as_deref(), Some("Guard: Ünd zwei? 🤔"));
        s.tick(0.6);
        assert_eq!(s.current_text(), None);
        assert_eq!(s.pending(), 0);
        assert!(!s.mentor_busy());
    }

    #[test]
    fn barks_replace_each_other_and_expire() {
        let mut s = Subtitles::default();
        s.push(SubtitleLine::mentor("Lesson.", 5.0));
        s.tick(0.1);
        s.bark(SubtitleLine::new("Gerald", "Hello?", 1.0, VoiceId::Trainee));
        s.bark(SubtitleLine::new("Gerald", "Rats.", 1.0, VoiceId::Trainee));
        assert_eq!(s.bark_text().as_deref(), Some("Gerald: Rats."));
        // The mentor keeps talking under the bark.
        assert_eq!(s.current_text().as_deref(), Some("Benedikt: Lesson."));
        assert_eq!(s.take_started().len(), 3);
        s.tick(0.5);
        assert!(s.bark_text().is_some());
        s.tick(0.6);
        assert_eq!(s.bark_text(), None);
        s.clear_mentor();
        assert_eq!(s.current_text(), None);
        assert!(!s.mentor_busy());
    }

    #[test]
    fn animal_captions_never_cover_a_guard_line() {
        let guard = || SubtitleLine::new("Gerald", "Who's there?", 1.0, VoiceId::Trainee);
        let purr = |n: &str| SubtitleLine::new(n, "*purrs*", 1.0, VoiceId::Caption);
        let mut s = Subtitles::default();
        // Nothing showing: the caption shows and starts.
        s.caption(purr("Grimalkin"));
        assert_eq!(s.bark_text().as_deref(), Some("Grimalkin: *purrs*"));
        // A caption replaces a caption.
        s.caption(purr("Duchess"));
        assert_eq!(s.bark_text().as_deref(), Some("Duchess: *purrs*"));
        // A guard line replaces a caption.
        s.bark(guard());
        assert_eq!(s.bark_text().as_deref(), Some("Gerald: Who's there?"));
        assert_eq!(s.take_started().len(), 3);
        // A caption does not replace a guard line still showing, and is
        // not spoken either.
        s.caption(purr("Grimalkin"));
        assert_eq!(s.bark_text().as_deref(), Some("Gerald: Who's there?"));
        assert_eq!(s.take_started(), Vec::new());
        // Once the guard line is gone, the caption shows again.
        s.tick(1.1);
        assert_eq!(s.bark_text(), None);
        s.caption(purr("Grimalkin"));
        assert_eq!(s.bark_text().as_deref(), Some("Grimalkin: *purrs*"));
        assert_eq!(s.take_started(), vec![purr("Grimalkin")]);
    }

    #[test]
    fn reading_time_grows_with_visible_length() {
        assert!((reading_time("Ow!") - 2.0).abs() < f32::EPSILON);
        let long = "Come out! I promise to only arrest you a little!";
        assert!((reading_time(long) - (1.2 + 48.0 * 0.055)).abs() < 1e-4);
        // Long enough to clear the two second floor, so counting bytes or
        // code points instead of visible characters would show.
        for letter in ["e", "é", "e\u{0301}", "帳", "👩\u{200D}👧"] {
            let seconds = reading_time(&letter.repeat(40));
            assert!((seconds - 3.4).abs() < 1e-4, "{letter}: {seconds}");
        }
    }

    #[test]
    fn gem_colour_and_labels() {
        assert_eq!(gem_color(0.0), Color::srgb(0.07, 0.08, 0.09));
        assert_eq!(gem_color(2.0), Color::srgb(0.93, 0.74, 0.42));
        assert!((gem_level(0.25) - 0.4).abs() < 1e-6);
        assert!((gem_level(0.9) - 1.0).abs() < f32::EPSILON);
        assert!(gem_level(-1.0).abs() < f32::EPSILON);
        assert_eq!(format_fps(None), "FPS --");
        assert_eq!(format_fps(Some(59.6)), "FPS 60");
        assert_eq!(format_fps(Some(-3.0)), "FPS 0");
    }

    #[test]
    fn status_line_names_stance_motion_health_and_headroom() {
        let mut s = PlayerState::default();
        assert_eq!(status_text(&s, None), "Standing, still | Health: unhurt");
        let mut h = PlayerHealth(Health::default());
        assert_eq!(
            status_text(&s, Some(&h)),
            "Standing, still | Health 100/100 (unhurt)"
        );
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
            let line = status_text(&s, None);
            assert_eq!(
                line,
                format!("Crouching, {word} (no headroom) | Health: unhurt")
            );
            assert_font_safe(&line);
        }
        h.0.damage(30.5, DamageCause::Blade);
        assert!(status_text(&s, Some(&h)).ends_with("Health 70/100 (bruised)"));
        h.0.damage(100.0, DamageCause::Blade);
        assert!(status_text(&s, Some(&h)).ends_with("Health 0/100 (badly hurt)"));
        assert_eq!(injury_word(InjuryLevel::Wounded), "wounded");
    }

    fn hud_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .init_resource::<PlayerState>()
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

    fn shadow_of<C: Component>(app: &mut App) -> Option<TextShadow> {
        app.world_mut()
            .query_filtered::<Option<&TextShadow>, With<C>>()
            .single(app.world())
            .unwrap()
            .copied()
    }

    #[test]
    fn bare_hud_lines_carry_a_dark_shadow() {
        let mut app = hud_app();
        app.update();
        for shadow in [
            shadow_of::<BarkText>(&mut app),
            shadow_of::<StatusText>(&mut app),
            shadow_of::<NoticeText>(&mut app),
            shadow_of::<PromptText>(&mut app),
        ] {
            assert_eq!(shadow, Some(HUD_TEXT_SHADOW));
        }
        assert_eq!(HUD_TEXT_SHADOW.offset, Vec2::splat(1.5));
        assert_eq!(HUD_TEXT_SHADOW.color, Color::srgba(0.0, 0.0, 0.0, 0.85));
        // The subtitles sit on their own dark panel and need none.
        assert_eq!(shadow_of::<SubtitleText>(&mut app), None);
    }

    #[derive(Resource, Default)]
    struct Heard(Vec<String>);

    #[test]
    fn hud_shows_status_subtitles_and_barks() {
        let mut app = hud_app();
        app.init_resource::<Heard>().add_systems(
            Update,
            (|mut r: MessageReader<LineStarted>, mut h: ResMut<Heard>| {
                h.0.extend(r.read().map(|l| l.0.text.clone()));
            })
            .after(update_subtitles),
        );
        app.update();
        assert_eq!(text_of::<FpsText>(&mut app), "FPS --");
        assert_eq!(
            text_of::<StatusText>(&mut app),
            "Standing, still | Health: unhurt"
        );
        assert_eq!(display_of::<SubtitlePanel>(&mut app), Display::None);
        app.world_mut()
            .resource_mut::<Subtitles>()
            .push(SubtitleLine::mentor("Mind the gap — and the spoon.", 1.0));
        app.world_mut()
            .resource_mut::<Subtitles>()
            .bark(SubtitleLine::new(
                "Gerald",
                "Oi— oh.",
                1.0,
                VoiceId::Trainee,
            ));
        app.insert_resource(StatusExtra("Bow: Water x3".to_string()));
        app.insert_resource(PlayerHealth(Health::default()));
        app.update();
        assert_eq!(display_of::<SubtitlePanel>(&mut app), Display::Flex);
        assert_eq!(
            text_of::<SubtitleText>(&mut app),
            "Benedikt: Mind the gap -- and the spoon."
        );
        assert_eq!(text_of::<BarkText>(&mut app), "Gerald: Oi-- oh.");
        assert_eq!(
            text_of::<StatusText>(&mut app),
            "Standing, still | Health 100/100 (unhurt) | Bow: Water x3"
        );
        assert_eq!(app.world().resource::<Heard>().0.len(), 2);
        for _ in 0..15 {
            app.update();
        }
        assert_eq!(display_of::<SubtitlePanel>(&mut app), Display::None);
        assert_eq!(text_of::<SubtitleText>(&mut app), "");
        assert_eq!(text_of::<BarkText>(&mut app), "");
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
    fn notices_fade_and_prompts_show() {
        let mut app = hud_app();
        app.world_mut()
            .write_message(Notify("Quicksaved.".to_string()));
        app.insert_resource(Prompt(Some("F: Take the bow".to_string())));
        app.update();
        assert_eq!(text_of::<NoticeText>(&mut app), "Quicksaved.");
        assert_eq!(text_of::<PromptText>(&mut app), "F: Take the bow");
        for _ in 0..29 {
            app.update();
        }
        assert_eq!(text_of::<NoticeText>(&mut app), "Quicksaved.");
        app.update();
        app.update();
        assert_eq!(text_of::<NoticeText>(&mut app), "");
        app.insert_resource(Prompt(None));
        app.update();
        assert_eq!(text_of::<PromptText>(&mut app), "");
    }

    #[test]
    fn gem_follows_the_exposure() {
        let mut app = hud_app();
        app.insert_resource(PlayerExposure {
            illumination: 0.8,
            visibility: 0.5,
            level: 2,
        });
        app.update();
        let bg = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<LightGem>>()
            .single(app.world())
            .unwrap()
            .0;
        assert_eq!(bg, gem_color(0.8));
    }

    /// The UI roots of a playing game: whether each is a HUD layer, a page
    /// that stays, and whether it is hidden.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct Roots {
        layers: usize,
        pages: usize,
        hidden_layers: usize,
        hidden_pages: usize,
        others: Vec<String>,
    }

    /// Sorts every UI root (a node without a parent) of `app`. A page is
    /// a menu or a full-screen page that `--no-hud` leaves alone.
    fn roots(app: &mut App) -> Roots {
        use crate::journal::JournalOverlay;
        use crate::map::MapOverlay;
        use crate::menu::MenuRoot;
        use crate::screens::{EndOverlay, PauseOverlay};
        let world = app.world_mut();
        let mut query = world.query_filtered::<(
            Entity,
            &Visibility,
            Has<HudLayer>,
            Has<MenuRoot>,
            Has<PauseOverlay>,
            Has<EndOverlay>,
            Has<JournalOverlay>,
            Has<MapOverlay>,
        ), (With<Node>, Without<ChildOf>)>();
        let mut sorted = Roots::default();
        for (entity, visibility, layer, menu, pause, end, journal, map) in query.iter(world) {
            let hidden = *visibility == Visibility::Hidden;
            if layer {
                sorted.layers += 1;
                sorted.hidden_layers += usize::from(hidden);
            } else if menu || pause || end || journal || map {
                sorted.pages += 1;
                sorted.hidden_pages += usize::from(hidden);
            } else {
                sorted.others.push(format!("{entity}"));
            }
        }
        sorted
    }

    /// A playing tutorial level, with the HUD on or off.
    fn playing(shown: bool) -> App {
        let mut app = crate::testing::game_app();
        app.insert_resource(HudShown(shown));
        crate::testing::run(&mut app, 3);
        app
    }

    #[test]
    fn every_ui_root_is_a_hud_layer_or_a_page() {
        // The HUD tree, the lesson line, the objectives panel, the journal
        // note and the debug text are layers; the menu, the pause, end,
        // journal and map pages stay. A new root must be one or the other.
        let roots = roots(&mut playing(true));
        assert_eq!(
            roots.others,
            Vec::<String>::new(),
            "a UI root that is neither"
        );
        assert_eq!((roots.layers, roots.pages), (5, 5));
        assert_eq!((roots.hidden_layers, roots.hidden_pages), (0, 0));
    }

    #[test]
    fn no_hud_hides_every_layer_and_no_page() {
        assert_eq!(HudShown::default(), HudShown(true));
        let roots = roots(&mut playing(false));
        assert_eq!(roots.others, Vec::<String>::new());
        assert_eq!((roots.layers, roots.pages), (5, 5));
        assert_eq!((roots.hidden_layers, roots.hidden_pages), (5, 0));
    }

    #[test]
    fn no_hud_hides_a_layer_spawned_later_with_all_its_children() {
        let shown = |on: bool| {
            let mut app = playing(on);
            let child = app.world_mut().spawn(Node::default()).id();
            let root = app
                .world_mut()
                .spawn((Node::default(), HudLayer))
                .add_child(child)
                .id();
            app.update();
            [root, child].map(|e| *app.world().get::<Visibility>(e).expect("a node"))
        };
        assert_eq!(shown(false), [Visibility::Hidden, Visibility::Inherited]);
        assert_eq!(shown(true), [Visibility::Inherited, Visibility::Inherited]);
    }

    #[test]
    fn no_hud_leaves_the_script_report_alone() {
        let line = |shown: bool| {
            let mut app = playing(shown);
            app.world_mut()
                .write_message(Notify("Psst. Out it goes.".to_string()));
            app.world_mut()
                .resource_mut::<Subtitles>()
                .bark(SubtitleLine::new(
                    "Gerald",
                    "Wer da? 👀",
                    2.0,
                    VoiceId::Trainee,
                ));
            app.update();
            crate::script::report_line(&crate::script::report(app.world(), 7))
        };
        let hidden = line(false);
        assert!(hidden.contains("notice \"Psst. Out it goes.\""), "{hidden}");
        assert!(hidden.contains("bark \"Gerald: Wer da? 👀\""), "{hidden}");
        assert_eq!(hidden, line(true));
    }
}
