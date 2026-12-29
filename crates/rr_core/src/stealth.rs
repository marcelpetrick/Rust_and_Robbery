// SPDX-License-Identifier: GPL-3.0-or-later
//! Visibility and hearing rules shared by guards and the player's HUD.

use serde::{Deserialize, Serialize};

use crate::animal::AnimalSound;
use crate::inventory::ArrowKind;
use crate::light::Occlusion;
use crate::math::{V3, clamp01};
use crate::rng::SplitMix64;

/// Distance (metres) at which a sound has lost half of its loudness.
pub const HEARING_REFERENCE_DISTANCE: f32 = 4.0;
/// Factor applied to a sound that passes through a wall or closed door.
pub const WALL_MUFFLE: f32 = 0.35;
/// Upper bound for landing noise.
pub const MAX_LANDING_LOUDNESS: f32 = 2.5;
/// Share of steps on floorboards that make a board creak.
pub const BOARD_CREAK_CHANCE: f32 = 0.3;
/// Loudness of a board creak under a normal standing walking step.
pub const BOARD_CREAK_LOUDNESS: f32 = 0.15;
/// Loudness of a 1 kg thing hitting floorboards at 1 m/s.
pub const IMPACT_SCALE: f32 = 0.3;
/// Upper bound for the noise of anything that falls.
pub const MAX_IMPACT_LOUDNESS: f32 = 2.5;
/// Positions closer than this (m) give the same [`step_roll`].
pub const STEP_ROLL_GRID: f32 = 0.01;
/// Light a burning fire arrow on the string throws on the archer, in the
/// units of the light field: about a third of a candle.
pub const FIRE_ARROW_LIGHT: f32 = 0.12;
/// Loudness of steel on steel in a parry or a block: heard about 6 m
/// through a wall and 12 m in the open (design 6.3 and 11).
pub const CLASH_LOUDNESS: f32 = 1.2;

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
    /// Flagstones and cobbles. Loud.
    Stone,
    /// Floorboards. Creaky.
    Wood,
    /// Rugs. A thief's best friend.
    Carpet,
    /// Lawn and moss. Quiet.
    Grass,
    /// Crunchy. Every step is a confession.
    Gravel,
    /// Packed soil. Nearly as quiet as grass.
    Earth,
    /// Loose straw. Rustles, but forgives.
    Straw,
}

impl Surface {
    /// Every surface, for tables and tests.
    pub const ALL: [Self; 7] = [
        Self::Stone,
        Self::Wood,
        Self::Carpet,
        Self::Grass,
        Self::Gravel,
        Self::Earth,
        Self::Straw,
    ];

    /// Loudness of a normal standing walking step on this surface.
    pub fn base_loudness(self) -> f32 {
        match self {
            Self::Carpet => 0.15,
            Self::Grass => 0.2,
            Self::Earth => 0.22,
            Self::Straw => 0.3,
            Self::Wood => 0.45,
            Self::Stone => 0.6,
            Self::Gravel => 0.75,
        }
    }

    /// How much of a falling thing's noise this floor passes on. Hard floors
    /// ring, soft ones swallow the blow; loose gravel spreads it a little.
    pub fn impact_factor(self) -> f32 {
        match self {
            Self::Carpet => 0.35,
            Self::Straw => 0.45,
            Self::Grass => 0.5,
            Self::Earth => 0.6,
            Self::Gravel => 0.9,
            Self::Wood => 1.0,
            Self::Stone => 1.15,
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
    /// A floorboard creaking under a foot.
    Creak,
    /// A chest lid yanked open.
    ChestLid,
    /// Leaves rustling around someone moving through a bush.
    Rustle,
    /// Steel on steel: a parry or a block.
    Clash,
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
            Self::Creak => BOARD_CREAK_LOUDNESS,
            Self::ChestLid => crate::chest::CREAK_LOUDNESS,
            Self::Rustle => crate::foliage::RUSTLE_LOUDNESS,
            Self::Clash => CLASH_LOUDNESS,
        }
    }

    /// A sound that a sentry leaves his post to look at (Q74): an arrow
    /// that lands, a thrown or dropped thing, a door. Steps, voices, bodies,
    /// animals and chest lids are not.
    pub fn is_lure(self) -> bool {
        matches!(self, Self::ArrowImpact | Self::Thrown | Self::Door)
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

/// Light the archer carries with an arrow on the string: a fire arrow
/// burns, every other kind is dark.
pub fn carried_light(nocked: Option<ArrowKind>) -> f32 {
    match nocked {
        Some(ArrowKind::Fire) => FIRE_ARROW_LIGHT,
        _ => 0.0,
    }
}

/// Light at the player with the light they carry added, `0..=1`.
pub fn with_carried_light(illumination: f32, carried: f32) -> f32 {
    clamp01(illumination + carried.max(0.0))
}

/// Coarse exposure level `0..=4` for the HUD light indicator.
pub fn exposure_level(visibility: f32) -> u8 {
    (clamp01(visibility) * 4.0).round() as u8
}

/// Loudness of one footstep.
pub fn footstep_loudness(surface: Surface, motion: MotionState, stance: Stance) -> f32 {
    surface.base_loudness() * motion.loudness_factor() * stance.loudness_factor()
}

/// A repeatable roll in `0.0..1.0` for a step at `pos`.
///
/// The step's position is the seed, so every system that sees the same step
/// (the noise for guards and the sound for the player) rolls the same
/// number without sharing state.
pub fn step_roll(pos: V3) -> f32 {
    let cell = |v: f32| u64::from((v / STEP_ROLL_GRID).round() as i32 as u32);
    let seed = (cell(pos.x) << 42) ^ (cell(pos.y) << 21) ^ cell(pos.z);
    SplitMix64::new(seed).next_f32()
}

/// Extra loudness of a floorboard creak, or `None` when the step is silent
/// or this board holds its peace. `roll` is in `0.0..1.0`, see [`step_roll`].
pub fn board_creak(
    surface: Surface,
    motion: MotionState,
    stance: Stance,
    roll: f32,
) -> Option<f32> {
    let loudness = BOARD_CREAK_LOUDNESS * motion.loudness_factor() * stance.loudness_factor();
    (surface == Surface::Wood && loudness > 0.0 && roll < BOARD_CREAK_CHANCE).then_some(loudness)
}

/// Loudness of something of `mass_kg` hitting `surface` at `speed` m/s.
///
/// Grows with the cube root of the mass (a body is louder than a purse, but
/// not a hundred times louder) and with the speed of the hit.
pub fn impact_loudness(mass_kg: f32, speed: f32, surface: Surface) -> f32 {
    let weight = mass_kg.max(0.0).cbrt();
    let blow = 0.6 + 0.1 * speed.max(0.0);
    (IMPACT_SCALE * weight * blow * surface.impact_factor()).min(MAX_IMPACT_LOUDNESS)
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
    fn only_a_nocked_fire_arrow_lights_the_archer() {
        close(carried_light(None), 0.0);
        close(carried_light(Some(ArrowKind::Fire)), FIRE_ARROW_LIGHT);
        for kind in [
            ArrowKind::Broadhead,
            ArrowKind::Water,
            ArrowKind::Blunt,
            ArrowKind::Poison,
        ] {
            close(carried_light(Some(kind)), 0.0);
        }
        // A small light: about a third of a candle (0.35).
        close(FIRE_ARROW_LIGHT, 0.12);
    }

    #[test]
    fn carried_light_adds_to_the_light_around_but_never_past_full() {
        close(with_carried_light(0.03, 0.0), 0.03);
        close(with_carried_light(0.03, FIRE_ARROW_LIGHT), 0.15);
        close(with_carried_light(0.95, FIRE_ARROW_LIGHT), 1.0);
        close(with_carried_light(0.4, -1.0), 0.4);
        // In the dark a crouched, still archer with a burning arrow is
        // easier to see than without it, and still hard to see.
        let dark = player_visibility(0.03, Stance::Crouched, MotionState::Still, 0.3);
        let glowing = player_visibility(
            with_carried_light(0.03, FIRE_ARROW_LIGHT),
            Stance::Crouched,
            MotionState::Still,
            0.3,
        );
        assert!(glowing > dark * 4.0, "{glowing} vs {dark}");
        assert_eq!(exposure_level(glowing), 0);
    }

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

    /// Quiet to loud, as the owner ordered it.
    const QUIET_TO_LOUD: [Surface; 7] = [
        Surface::Carpet,
        Surface::Grass,
        Surface::Earth,
        Surface::Straw,
        Surface::Wood,
        Surface::Stone,
        Surface::Gravel,
    ];

    #[test]
    fn surface_order_quiet_to_loud() {
        let walk = |s| footstep_loudness(s, MotionState::Walking, Stance::Standing);
        assert!(walk(Surface::Carpet) < walk(Surface::Grass));
        assert!(walk(Surface::Grass) < walk(Surface::Wood));
        assert!(walk(Surface::Wood) < walk(Surface::Stone));
        assert!(walk(Surface::Stone) < walk(Surface::Gravel));
        let expected = [0.6, 0.45, 0.15, 0.2, 0.75, 0.22, 0.3];
        assert_eq!(Surface::ALL.len(), expected.len());
        for (s, e) in Surface::ALL.iter().zip(expected) {
            close(s.base_loudness(), e);
        }
        let mut seen = Vec::new();
        for s in QUIET_TO_LOUD {
            assert!(Surface::ALL.contains(&s), "{s:?}");
            assert!(!seen.contains(&s), "{s:?}");
            seen.push(s);
        }
    }

    #[test]
    fn surface_order_holds_for_every_gait() {
        let gaits = [
            (MotionState::Walking, Stance::Standing),
            (MotionState::Walking, Stance::Crouched),
            (MotionState::Running, Stance::Standing),
            (MotionState::Running, Stance::Crouched),
        ];
        for (motion, stance) in gaits {
            for pair in QUIET_TO_LOUD.windows(2) {
                let quiet = footstep_loudness(pair[0], motion, stance);
                let loud = footstep_loudness(pair[1], motion, stance);
                assert!(quiet < loud, "{pair:?} {motion:?} {stance:?}");
            }
        }
        for s in Surface::ALL {
            let walk = footstep_loudness(s, MotionState::Walking, Stance::Standing);
            let run = footstep_loudness(s, MotionState::Running, Stance::Standing);
            let crouch = footstep_loudness(s, MotionState::Walking, Stance::Crouched);
            assert!(crouch < walk, "{s:?}");
            assert!(walk < run, "{s:?}");
            close(
                footstep_loudness(s, MotionState::Still, Stance::Standing),
                0.0,
            );
        }
    }

    #[test]
    fn step_rolls_are_repeatable_spread_and_in_range() {
        let a = V3::new(1.234, 0.0, -7.5);
        assert_eq!(step_roll(a), step_roll(a));
        // Below the grid the roll stays the same; one cell further it changes.
        assert_eq!(step_roll(a), step_roll(V3::new(1.2341, 0.0, -7.5)));
        assert_ne!(step_roll(a), step_roll(V3::new(1.244, 0.0, -7.5)));
        assert_ne!(step_roll(a), step_roll(V3::new(1.234, 0.01, -7.5)));
        assert_ne!(step_roll(a), step_roll(V3::new(1.234, 0.0, -7.49)));
        assert_ne!(step_roll(a), step_roll(V3::new(-1.234, 0.0, -7.5)));
        close(step_roll(V3::ZERO), SplitMix64::new(0).next_f32());
        let rolls: Vec<f32> = (0..400)
            .map(|i| step_roll(V3::new(i as f32 * 0.37, 0.0, i as f32 * -0.61)))
            .collect();
        assert!(rolls.iter().all(|r| (0.0..1.0).contains(r)));
        let creaky = rolls.iter().filter(|r| **r < BOARD_CREAK_CHANCE).count();
        assert!((90..150).contains(&creaky), "{creaky} of 400 steps creak");
    }

    #[test]
    fn only_moving_feet_on_boards_creak_and_crouching_softens_it() {
        let walk = (MotionState::Walking, Stance::Standing);
        assert_eq!(
            board_creak(Surface::Wood, walk.0, walk.1, 0.0),
            Some(BOARD_CREAK_LOUDNESS)
        );
        let just_below = BOARD_CREAK_CHANCE - 1e-4;
        assert!(board_creak(Surface::Wood, walk.0, walk.1, just_below).is_some());
        assert_eq!(
            board_creak(Surface::Wood, walk.0, walk.1, BOARD_CREAK_CHANCE),
            None
        );
        for s in Surface::ALL.into_iter().filter(|s| *s != Surface::Wood) {
            assert_eq!(board_creak(s, walk.0, walk.1, 0.0), None, "{s:?}");
        }
        assert_eq!(
            board_creak(Surface::Wood, MotionState::Still, Stance::Standing, 0.0),
            None
        );
        let crouched = board_creak(Surface::Wood, MotionState::Walking, Stance::Crouched, 0.1);
        close(crouched.unwrap(), BOARD_CREAK_LOUDNESS * 0.5);
        let run = board_creak(Surface::Wood, MotionState::Running, Stance::Standing, 0.1);
        close(run.unwrap(), BOARD_CREAK_LOUDNESS * 1.8);
        // A creak is a small extra next to the step itself.
        assert!(BOARD_CREAK_LOUDNESS < Surface::Wood.base_loudness() / 2.0);
    }

    #[test]
    fn falling_things_are_louder_when_heavier_faster_and_on_hard_floors() {
        close(impact_loudness(1.0, 4.0, Surface::Wood), 0.3);
        close(impact_loudness(8.0, 4.0, Surface::Wood), 0.6);
        close(impact_loudness(1.0, 0.0, Surface::Wood), 0.18);
        close(impact_loudness(1.0, -5.0, Surface::Wood), 0.18);
        close(impact_loudness(-3.0, 4.0, Surface::Stone), 0.0);
        close(impact_loudness(1.0, 4.0, Surface::Stone), 0.345);
        close(
            impact_loudness(10_000.0, 30.0, Surface::Stone),
            MAX_IMPACT_LOUDNESS,
        );
        let expected = [1.15, 1.0, 0.35, 0.5, 0.9, 0.6, 0.45];
        for (s, e) in Surface::ALL.iter().zip(expected) {
            close(s.impact_factor(), e);
        }
        // A body dropped on boards is heard further than a purse on a rug.
        let body = impact_loudness(75.0, 3.0, Surface::Wood);
        let purse = impact_loudness(0.3, 3.0, Surface::Carpet);
        assert!(body > 1.0, "{body}");
        assert!(purse < 0.1, "{purse}");
        for pair in [
            Surface::Carpet,
            Surface::Straw,
            Surface::Grass,
            Surface::Earth,
        ]
        .windows(2)
        {
            assert!(
                pair[0].impact_factor() < pair[1].impact_factor(),
                "{pair:?}"
            );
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
    fn only_an_arrow_a_thrown_thing_and_a_door_lure() {
        let lures = [NoiseKind::ArrowImpact, NoiseKind::Thrown, NoiseKind::Door];
        for kind in lures {
            assert!(kind.is_lure(), "{kind:?}");
        }
        for kind in [
            NoiseKind::Footstep(Surface::Stone),
            NoiseKind::Landing(Surface::Stone),
            NoiseKind::Shout,
            NoiseKind::BodyDrop,
            NoiseKind::Animal(AnimalSound::Bark),
            NoiseKind::Creak,
            NoiseKind::ChestLid,
            NoiseKind::Rustle,
            NoiseKind::Clash,
        ] {
            assert!(!kind.is_lure(), "{kind:?}");
        }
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
        close(NoiseKind::Creak.default_loudness(), BOARD_CREAK_LOUDNESS);
        close(NoiseKind::ChestLid.default_loudness(), 1.0);
        close(NoiseKind::Rustle.default_loudness(), 0.375);
        close(NoiseKind::Clash.default_loudness(), 1.2);
        close(NoiseKind::Footstep(Surface::Straw).default_loudness(), 0.3);
        close(NoiseKind::Footstep(Surface::Earth).default_loudness(), 0.22);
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
