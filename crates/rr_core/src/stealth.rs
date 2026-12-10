// SPDX-License-Identifier: GPL-3.0-or-later
//! Visibility and hearing rules shared by guards and the player's HUD.

use serde::{Deserialize, Serialize};

use crate::animal::AnimalSound;
use crate::light::Occlusion;
use crate::math::{V3, clamp01};

/// Distance (metres) at which a sound has lost half of its loudness.
pub const HEARING_REFERENCE_DISTANCE: f32 = 4.0;
/// Factor applied to a sound that passes through a wall or closed door.
pub const WALL_MUFFLE: f32 = 0.35;
/// Upper bound for landing noise.
pub const MAX_LANDING_LOUDNESS: f32 = 2.5;

/// Body posture of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stance {
    /// Upright. Fast, tall, obvious.
    #[default]
    Standing,
    /// Low. Slower, smaller and quieter.
    Crouched,
}

impl Stance {
    /// How much of the player a guard can see in this stance.
    pub fn visibility_factor(self) -> f32 {
        match self {
            Self::Standing => 1.0,
            Self::Crouched => 0.6,
        }
    }

    /// How loud footsteps are in this stance.
    pub fn loudness_factor(self) -> f32 {
        match self {
            Self::Standing => 1.0,
            Self::Crouched => 0.5,
        }
    }
}

/// How fast the player is moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MotionState {
    /// Not moving.
    #[default]
    Still,
    /// Walking or sneaking.
    Walking,
    /// Running.
    Running,
}

impl MotionState {
    /// Movement catches the eye; standing still hides you a little.
    pub fn visibility_factor(self) -> f32 {
        match self {
            Self::Still => 0.75,
            Self::Walking => 1.0,
            Self::Running => 1.35,
        }
    }

    /// Footstep loudness multiplier. Standing still makes no footsteps.
    pub fn loudness_factor(self) -> f32 {
        match self {
            Self::Still => 0.0,
            Self::Walking => 1.0,
            Self::Running => 1.8,
        }
    }
}

/// Floor material under a footstep or landing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Surface {
    /// Flagstones. Loud.
    Stone,
    /// Floorboards. Creaky.
    Wood,
    /// Rugs. A thief's best friend.
    Carpet,
    /// Lawn and moss. Quiet.
    Grass,
    /// Crunchy. Every step is a confession.
    Gravel,
}

impl Surface {
    /// Every surface, for tables and tests.
    pub const ALL: [Self; 5] = [
        Self::Stone,
        Self::Wood,
        Self::Carpet,
        Self::Grass,
        Self::Gravel,
    ];

    /// Loudness of a normal standing walking step on this surface.
    pub fn base_loudness(self) -> f32 {
        match self {
            Self::Carpet => 0.15,
            Self::Grass => 0.2,
            Self::Wood => 0.45,
            Self::Stone => 0.6,
            Self::Gravel => 0.75,
        }
    }
}

/// What made a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoiseKind {
    /// A footstep on a surface.
    Footstep(Surface),
    /// Landing after a jump or fall.
    Landing(Surface),
    /// An arrow hitting something.
    ArrowImpact,
    /// A door opening or closing.
    Door,
    /// A thrown object landing.
    Thrown,
    /// Someone shouting.
    Shout,
    /// A body hitting the floor.
    BodyDrop,
    /// A cat or dog making itself heard.
    Animal(AnimalSound),
}

impl NoiseKind {
    /// Typical loudness when the caller has no better value.
    pub fn default_loudness(self) -> f32 {
        match self {
            Self::Footstep(s) => footstep_loudness(s, MotionState::Walking, Stance::Standing),
            Self::Landing(s) => landing_loudness(s, 4.0),
            Self::ArrowImpact => 0.7,
            Self::Door => 0.5,
            Self::Thrown => 0.8,
            Self::Shout => 2.0,
            Self::BodyDrop => 0.9,
            Self::Animal(sound) => sound.loudness(),
        }
    }
}

/// A sound in the world.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NoiseEvent {
    /// Where the sound came from.
    pub pos: V3,
    /// Loudness at the source (or, once perceived, at the listener).
    pub loudness: f32,
    /// What made it.
    pub kind: NoiseKind,
}

impl NoiseEvent {
    /// A sound with the default loudness of its kind.
    pub fn new(kind: NoiseKind, pos: V3) -> Self {
        Self {
            pos,
            loudness: kind.default_loudness(),
            kind,
        }
    }
}

/// How visible the player is, `0.0..=1.0`.
///
/// Combines the light at the player, stance, motion and clothing contrast
/// (`0.0` = dark, matte clothes; `1.0` = a bright white shirt).
pub fn player_visibility(
    illumination: f32,
    stance: Stance,
    motion: MotionState,
    clothing_contrast: f32,
) -> f32 {
    let contrast = 0.7 + 0.6 * clamp01(clothing_contrast);
    clamp01(
        clamp01(illumination) * stance.visibility_factor() * motion.visibility_factor() * contrast,
    )
}

/// Coarse exposure level `0..=4` for the HUD light indicator.
pub fn exposure_level(visibility: f32) -> u8 {
    (clamp01(visibility) * 4.0).round() as u8
}

/// Loudness of one footstep.
pub fn footstep_loudness(surface: Surface, motion: MotionState, stance: Stance) -> f32 {
    surface.base_loudness() * motion.loudness_factor() * stance.loudness_factor()
}

/// Loudness of a landing at `impact_speed` metres per second.
pub fn landing_loudness(surface: Surface, impact_speed: f32) -> f32 {
    let speed = impact_speed.max(0.0);
    (surface.base_loudness() * (0.8 + 0.25 * speed)).min(MAX_LANDING_LOUDNESS)
}

/// Loudness of `event` as heard at `listener`.
///
/// Falls off with distance (half loudness at [`HEARING_REFERENCE_DISTANCE`])
/// and is muffled by [`WALL_MUFFLE`] when something blocks the direct path.
pub fn perceived_loudness(event: &NoiseEvent, listener: V3, occ: &impl Occlusion) -> f32 {
    perceived_loudness_dyn(event, listener, occ)
}

/// Same as [`perceived_loudness`] for a trait object.
pub fn perceived_loudness_dyn(event: &NoiseEvent, listener: V3, occ: &dyn Occlusion) -> f32 {
    let r2 = HEARING_REFERENCE_DISTANCE * HEARING_REFERENCE_DISTANCE;
    let d2 = (event.pos - listener).length_squared();
    let open = event.loudness * r2 / (r2 + d2);
    if occ.blocked(event.pos, listener) {
        open * WALL_MUFFLE
    } else {
        open
    }
}

/// The event as heard at `listener`, or `None` when it is quieter than `threshold`.
///
/// The returned event carries the *perceived* loudness. This is the form the
/// guard brain expects in `Perception::noises`.
pub fn perceive(
    event: &NoiseEvent,
    listener: V3,
    threshold: f32,
    occ: &impl Occlusion,
) -> Option<NoiseEvent> {
    let loudness = perceived_loudness_dyn(event, listener, occ);
    (loudness >= threshold).then_some(NoiseEvent { loudness, ..*event })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Aabb, AabbOccluders, NoOcclusion};
    use crate::math::tests::close;

    #[test]
    fn stance_and_motion_factors() {
        close(Stance::Standing.visibility_factor(), 1.0);
        close(Stance::Crouched.visibility_factor(), 0.6);
        close(Stance::Standing.loudness_factor(), 1.0);
        close(Stance::Crouched.loudness_factor(), 0.5);
        close(MotionState::Still.visibility_factor(), 0.75);
        close(MotionState::Walking.visibility_factor(), 1.0);
        close(MotionState::Running.visibility_factor(), 1.35);
        close(MotionState::Still.loudness_factor(), 0.0);
        close(MotionState::Walking.loudness_factor(), 1.0);
        close(MotionState::Running.loudness_factor(), 1.8);
        assert_eq!(Stance::default(), Stance::Standing);
        assert_eq!(MotionState::default(), MotionState::Still);
    }

    #[test]
    fn visibility_depends_on_light() {
        let dark = player_visibility(0.05, Stance::Standing, MotionState::Walking, 0.5);
        let lit = player_visibility(0.9, Stance::Standing, MotionState::Walking, 0.5);
        close(dark, 0.05);
        close(lit, 0.9);
        close(
            player_visibility(0.0, Stance::Standing, MotionState::Running, 1.0),
            0.0,
        );
    }

    #[test]
    fn crouching_and_stillness_hide() {
        let base = player_visibility(0.5, Stance::Standing, MotionState::Walking, 0.5);
        let crouched = player_visibility(0.5, Stance::Crouched, MotionState::Walking, 0.5);
        let still = player_visibility(0.5, Stance::Standing, MotionState::Still, 0.5);
        let running = player_visibility(0.5, Stance::Standing, MotionState::Running, 0.5);
        close(base, 0.5);
        close(crouched, 0.3);
        close(still, 0.375);
        close(running, 0.675);
    }

    #[test]
    fn clothing_contrast_matters_and_is_clamped() {
        close(
            player_visibility(0.5, Stance::Standing, MotionState::Walking, 0.0),
            0.35,
        );
        close(
            player_visibility(0.5, Stance::Standing, MotionState::Walking, 1.0),
            0.65,
        );
        close(
            player_visibility(0.5, Stance::Standing, MotionState::Walking, 5.0),
            0.65,
        );
        close(
            player_visibility(0.5, Stance::Standing, MotionState::Walking, -1.0),
            0.35,
        );
    }

    #[test]
    fn visibility_is_clamped_to_one() {
        close(
            player_visibility(1.0, Stance::Standing, MotionState::Running, 1.0),
            1.0,
        );
        close(
            player_visibility(7.0, Stance::Standing, MotionState::Walking, 0.5),
            1.0,
        );
    }

    #[test]
    fn exposure_levels() {
        assert_eq!(exposure_level(0.0), 0);
        assert_eq!(exposure_level(0.1), 0);
        assert_eq!(exposure_level(0.13), 1);
        assert_eq!(exposure_level(0.5), 2);
        assert_eq!(exposure_level(0.9), 4);
        assert_eq!(exposure_level(3.0), 4);
        assert_eq!(exposure_level(-1.0), 0);
    }

    #[test]
    fn surface_order_quiet_to_loud() {
        let walk = |s| footstep_loudness(s, MotionState::Walking, Stance::Standing);
        assert!(walk(Surface::Carpet) < walk(Surface::Grass));
        assert!(walk(Surface::Grass) < walk(Surface::Wood));
        assert!(walk(Surface::Wood) < walk(Surface::Stone));
        assert!(walk(Surface::Stone) < walk(Surface::Gravel));
        let expected = [0.6, 0.45, 0.15, 0.2, 0.75];
        for (s, e) in Surface::ALL.iter().zip(expected) {
            close(s.base_loudness(), e);
        }
    }

    #[test]
    fn footsteps_follow_motion_and_stance() {
        close(
            footstep_loudness(Surface::Stone, MotionState::Still, Stance::Standing),
            0.0,
        );
        close(
            footstep_loudness(Surface::Stone, MotionState::Walking, Stance::Standing),
            0.6,
        );
        close(
            footstep_loudness(Surface::Stone, MotionState::Running, Stance::Standing),
            1.08,
        );
        close(
            footstep_loudness(Surface::Stone, MotionState::Walking, Stance::Crouched),
            0.3,
        );
        close(
            footstep_loudness(Surface::Carpet, MotionState::Walking, Stance::Crouched),
            0.075,
        );
    }

    #[test]
    fn landing_noise_grows_with_speed_and_is_capped() {
        close(landing_loudness(Surface::Wood, 0.0), 0.36);
        close(landing_loudness(Surface::Wood, -3.0), 0.36);
        close(landing_loudness(Surface::Stone, 4.0), 1.08);
        close(
            landing_loudness(Surface::Gravel, 100.0),
            MAX_LANDING_LOUDNESS,
        );
        assert!(landing_loudness(Surface::Grass, 6.0) < landing_loudness(Surface::Stone, 6.0));
    }

    #[test]
    fn default_loudness_per_kind() {
        close(NoiseKind::Footstep(Surface::Wood).default_loudness(), 0.45);
        close(NoiseKind::Landing(Surface::Stone).default_loudness(), 1.08);
        close(NoiseKind::ArrowImpact.default_loudness(), 0.7);
        close(NoiseKind::Door.default_loudness(), 0.5);
        close(NoiseKind::Thrown.default_loudness(), 0.8);
        close(NoiseKind::Shout.default_loudness(), 2.0);
        close(NoiseKind::BodyDrop.default_loudness(), 0.9);
        close(NoiseKind::Animal(AnimalSound::Hiss).default_loudness(), 0.4);
        close(
            NoiseKind::Animal(AnimalSound::Scream).default_loudness(),
            1.8,
        );
        close(
            NoiseKind::Animal(AnimalSound::Growl).default_loudness(),
            0.3,
        );
        close(NoiseKind::Animal(AnimalSound::Bark).default_loudness(), 1.5);
        let e = NoiseEvent::new(NoiseKind::Door, V3::new(1.0, 0.0, 2.0));
        assert_eq!(e.kind, NoiseKind::Door);
        assert_eq!(e.pos, V3::new(1.0, 0.0, 2.0));
        close(e.loudness, 0.5);
    }

    #[test]
    fn loudness_falls_off_with_distance() {
        let e = NoiseEvent::new(NoiseKind::Shout, V3::ZERO);
        close(perceived_loudness(&e, V3::ZERO, &NoOcclusion), 2.0);
        close(
            perceived_loudness(&e, V3::new(4.0, 0.0, 0.0), &NoOcclusion),
            1.0,
        );
        close(
            perceived_loudness(&e, V3::new(0.0, 0.0, 12.0), &NoOcclusion),
            0.2,
        );
    }

    #[test]
    fn walls_muffle_sound() {
        let wall = AabbOccluders(vec![Aabb::new(
            V3::new(1.9, -1.0, -5.0),
            V3::new(2.1, 3.0, 5.0),
        )]);
        let e = NoiseEvent::new(NoiseKind::Shout, V3::new(0.0, 1.0, 0.0));
        let listener = V3::new(4.0, 1.0, 0.0);
        close(perceived_loudness(&e, listener, &NoOcclusion), 1.0);
        close(perceived_loudness(&e, listener, &wall), 0.35);
    }

    #[test]
    fn perceive_filters_by_threshold_and_keeps_source_position() {
        let e = NoiseEvent::new(NoiseKind::Door, V3::new(4.0, 0.0, 0.0));
        let heard = perceive(&e, V3::ZERO, 0.25, &NoOcclusion).unwrap();
        close(heard.loudness, 0.25);
        assert_eq!(heard.pos, e.pos);
        assert_eq!(heard.kind, NoiseKind::Door);
        assert_eq!(perceive(&e, V3::ZERO, 0.2501, &NoOcclusion), None);
    }

    #[test]
    fn running_on_gravel_is_heard_where_sneaking_on_carpet_is_not() {
        let threshold = 0.12;
        let run = NoiseEvent {
            pos: V3::ZERO,
            loudness: footstep_loudness(Surface::Gravel, MotionState::Running, Stance::Standing),
            kind: NoiseKind::Footstep(Surface::Gravel),
        };
        let sneak = NoiseEvent {
            pos: V3::ZERO,
            loudness: footstep_loudness(Surface::Carpet, MotionState::Walking, Stance::Crouched),
            kind: NoiseKind::Footstep(Surface::Carpet),
        };
        let listener = V3::new(6.0, 0.0, 0.0);
        assert!(perceive(&run, listener, threshold, &NoOcclusion).is_some());
        assert!(perceive(&sneak, V3::new(1.0, 0.0, 0.0), threshold, &NoOcclusion).is_none());
    }
}
