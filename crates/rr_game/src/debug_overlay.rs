// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard debug overlay (F3): view cones, last known positions and each
//! guard's state as text.

use crate::bridge::vec3;
use crate::guards::{GuardBrain, GuardInfo};
use crate::hud::{HudLayer, PARCHMENT, set_text};
use crate::player::GameCommand;
use bevy::prelude::*;
use rr_core::ai::{AwarenessState, Guard};

/// Overlay shown.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DebugOverlay(pub bool);

/// Marks the overlay text.
#[derive(Component, Debug, Clone, Copy)]
pub struct DebugText;

/// Outline of a view cone on a horizontal plane: the eye, then `segments + 1`
/// points along the far arc, then the eye again.
pub fn cone_outline(
    eye: Vec3,
    facing: Vec3,
    fov_deg: f32,
    reach: f32,
    segments: usize,
) -> Vec<Vec3> {
    let flat = facing.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let half = fov_deg.to_radians() * 0.5;
    let mut out = vec![eye];
    for i in 0..=segments {
        let a = -half + 2.0 * half * i as f32 / segments.max(1) as f32;
        out.push(eye + Quat::from_rotation_y(a) * flat * reach);
    }
    out.push(eye);
    out
}

/// Colour of a state: calm green, wary amber, hunting red, down grey.
pub fn state_color(state: AwarenessState) -> Color {
    match state {
        AwarenessState::Routine | AwarenessState::Guarded => Color::srgb(0.45, 0.7, 0.45),
        AwarenessState::Suspicious | AwarenessState::Investigating => Color::srgb(0.9, 0.7, 0.3),
        AwarenessState::Alerted | AwarenessState::Pursuit | AwarenessState::Searching => {
            Color::srgb(0.9, 0.3, 0.25)
        }
        AwarenessState::Unconscious | AwarenessState::Dead => Color::srgb(0.5, 0.5, 0.5),
    }
}

/// One text line about a guard.
pub fn guard_line(name: &str, g: &Guard) -> String {
    let last = g
        .last_known
        .map_or_else(|| "-".to_string(), |p| format!("({:.1}, {:.1})", p.x, p.z));
    format!(
        "{name}: {:?} | suspicion {:.2} | last known {last}",
        g.state, g.suspicion
    )
}

/// Builds the overlay text (hidden).
pub fn spawn_debug_text(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(14.0),
        TextColor(PARCHMENT),
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            top: px(30),
            display: Display::None,
            ..default()
        },
        DebugText,
        HudLayer,
    ));
}

/// Toggles the overlay and writes the state text.
pub fn update_debug_text(
    mut cmds: MessageReader<GameCommand>,
    mut overlay: ResMut<DebugOverlay>,
    guards: Query<(&GuardBrain, &GuardInfo)>,
    mut text: Query<(&mut Text, &mut Node), With<DebugText>>,
) {
    for c in cmds.read() {
        if *c == GameCommand::ToggleDebug {
            overlay.0 = !overlay.0;
        }
    }
    let mut lines: Vec<String> = guards
        .iter()
        .map(|(b, i)| guard_line(&i.name, &b.0))
        .collect();
    lines.sort();
    let body = if overlay.0 {
        lines.join("\n")
    } else {
        String::new()
    };
    let display = if overlay.0 {
        Display::Flex
    } else {
        Display::None
    };
    for (mut t, mut n) in &mut text {
        set_text(&mut t, &body);
        if n.display != display {
            n.display = display;
        }
    }
}

/// What to draw for one guard: the view cone outline, the last known
/// position (if any) and the colour of its state.
pub fn debug_shapes(g: &Guard) -> (Vec<Vec3>, Option<Vec3>, Color) {
    (
        cone_outline(
            vec3(g.pos),
            vec3(g.facing),
            g.params.fov_deg,
            g.params.view_distance,
            16,
        ),
        g.last_known.map(vec3),
        state_color(g.state),
    )
}

/// The guard debug overlay.
#[derive(Debug, Default)]
pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugOverlay>()
            .add_systems(Startup, spawn_debug_text)
            .add_systems(Update, update_debug_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{command, game_app, run};
    use crate::text::tests::assert_font_safe;
    use rr_core::ai::GuardId;
    use rr_core::math::V3;

    #[test]
    fn cones_span_the_field_of_view() {
        let pts = cone_outline(Vec3::ZERO, Vec3::NEG_Z, 90.0, 10.0, 2);
        assert_eq!(pts.len(), 5);
        assert_eq!(pts[0], Vec3::ZERO);
        assert_eq!(pts[4], Vec3::ZERO);
        assert!(pts[2].abs_diff_eq(Vec3::new(0.0, 0.0, -10.0), 1e-4));
        let s = std::f32::consts::FRAC_1_SQRT_2 * 10.0;
        assert!(
            pts[1].abs_diff_eq(Vec3::new(s, 0.0, -s), 1e-4),
            "{}",
            pts[1]
        );
        assert!(pts[3].abs_diff_eq(Vec3::new(-s, 0.0, -s), 1e-4));
        // A guard looking straight down still gets a flat cone.
        let down = cone_outline(Vec3::ZERO, Vec3::NEG_Y, 90.0, 1.0, 2);
        assert!(down[2].abs_diff_eq(Vec3::NEG_Z, 1e-4));
    }

    #[test]
    fn lines_and_colours_describe_the_state() {
        let mut g = Guard::new(GuardId(1), V3::ZERO, vec![], 1);
        g.suspicion = 0.25;
        assert_eq!(
            guard_line("Gerald", &g),
            "Gerald: Routine | suspicion 0.25 | last known -"
        );
        g.last_known = Some(V3::new(1.25, 0.0, -2.0));
        g.state = AwarenessState::Searching;
        let line = guard_line("Gerald", &g);
        assert_eq!(
            line,
            "Gerald: Searching | suspicion 0.25 | last known (1.2, -2.0)"
        );
        assert_font_safe(&line);
        let colours = [
            AwarenessState::Routine,
            AwarenessState::Suspicious,
            AwarenessState::Pursuit,
            AwarenessState::Dead,
        ]
        .map(state_color);
        for (i, a) in colours.iter().enumerate() {
            for b in &colours[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(state_color(AwarenessState::Guarded), colours[0]);
        assert_eq!(state_color(AwarenessState::Investigating), colours[1]);
        assert_eq!(state_color(AwarenessState::Alerted), colours[2]);
        assert_eq!(state_color(AwarenessState::Searching), colours[2]);
        assert_eq!(state_color(AwarenessState::Unconscious), colours[3]);
    }

    #[test]
    fn shapes_follow_the_guard() {
        let mut g = Guard::new(GuardId(1), V3::new(1.0, 1.6, 2.0), vec![], 1);
        let (cone, last, colour) = debug_shapes(&g);
        assert_eq!(cone.len(), 19);
        assert_eq!(cone[0], Vec3::new(1.0, 1.6, 2.0));
        assert_eq!(last, None);
        assert_eq!(colour, state_color(AwarenessState::Routine));
        g.last_known = Some(V3::new(3.0, 0.0, 4.0));
        assert_eq!(debug_shapes(&g).1, Some(Vec3::new(3.0, 0.0, 4.0)));
    }

    #[test]
    fn f3_shows_and_hides_the_overlay() {
        let mut app = game_app();
        command(&mut app, GameCommand::ToggleDebug);
        run(&mut app, 1);
        assert!(app.world().resource::<DebugOverlay>().0);
        let (text, display) = app
            .world_mut()
            .query_filtered::<(&Text, &Node), With<DebugText>>()
            .single(app.world())
            .map(|(t, n)| (t.0.clone(), n.display))
            .unwrap();
        assert!(text.starts_with("Gerald: Routine"), "{text}");
        assert_eq!(display, Display::Flex);
        command(&mut app, GameCommand::ToggleDebug);
        run(&mut app, 1);
        assert!(!app.world().resource::<DebugOverlay>().0);
    }
}
