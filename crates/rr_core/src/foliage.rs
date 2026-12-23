// SPDX-License-Identifier: GPL-3.0-or-later
//! Trees and bushes: where they stand, what they hide and how they rustle.
//!
//! A [`Plant`] is static level data. Trees have a trunk that blocks
//! movement and sight like a pillar; their canopy blocks nothing. Bushes and
//! loose hedges block nothing either, but a player whose feet are inside their
//! [`Cover`] is harder to see ([`concealment`]) and rustles when moving
//! ([`rustle_loudness`]). The design note is `docs/design/foliage.md`.

use crate::light::Aabb;
use crate::math::V3;
use crate::rng::SplitMix64;
use crate::stealth::{MotionState, Stance};

/// Visibility factor for a crouched player inside foliage.
pub const CROUCHED_COVER: f32 = 0.25;
/// Visibility factor for a standing player inside foliage.
pub const STANDING_COVER: f32 = 0.6;
/// Loudness of a walking step through foliage: about a crouched walk on
/// gravel.
pub const RUSTLE_LOUDNESS: f32 = 0.375;
/// Height of the trunk collider of every tree, from its foot.
pub const TRUNK_HEIGHT: f32 = 3.0;
/// Full depth of a hedge.
pub const HEDGE_DEPTH: f32 = 0.9;
/// Height of a hedge.
pub const HEDGE_HEIGHT: f32 = 1.3;
/// Feet this far below the foot of a cover still count as inside it.
const COVER_BELOW: f32 = 0.3;

/// What a tree looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Species {
    /// A broad oak with a heavy, lumpy crown.
    Oak,
    /// A slender, pale birch.
    Birch,
    /// A dark pine of stacked, ragged tiers.
    Pine,
}

impl Species {
    /// Every species, in a stable order.
    pub const ALL: [Self; 3] = [Self::Oak, Self::Birch, Self::Pine];

    /// Radius of the trunk at chest height, in metres.
    pub fn trunk_radius(self) -> f32 {
        match self {
            Self::Oak => 0.3,
            Self::Birch => 0.16,
            Self::Pine => 0.22,
        }
    }

    /// Typical height of the whole tree, in metres.
    pub fn height(self) -> f32 {
        match self {
            Self::Oak => 7.0,
            Self::Birch => 8.0,
            Self::Pine => 9.0,
        }
    }
}

/// How big a bush is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BushSize {
    /// Knee to hip high. Hides a crouching thief.
    Small,
    /// Chest high and wide.
    Large,
}

impl BushSize {
    /// Radius of the leafy part, in metres.
    pub fn radius(self) -> f32 {
        match self {
            Self::Small => 0.75,
            Self::Large => 1.1,
        }
    }

    /// Height of the top, in metres.
    pub fn height(self) -> f32 {
        match self {
            Self::Small => 1.0,
            Self::Large => 1.4,
        }
    }
}

/// What a plant is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlantKind {
    /// A tree with a solid trunk.
    Tree(Species),
    /// A round bush you can walk into.
    Bush(BushSize),
    /// A loose hedge you can push into, `length` metres long. Clipped,
    /// solid hedges are level blockers, not plants.
    Hedge {
        /// Length along its local X axis.
        length: f32,
    },
}

/// One plant standing in a level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plant {
    /// What it is.
    pub kind: PlantKind,
    /// Foot of the plant on the ground (the middle of a hedge).
    pub pos: V3,
    /// Turn about +Y in radians (hedges run along their local X axis).
    pub yaw: f32,
}

impl Plant {
    /// A tree standing at `(x, y, z)`.
    pub fn tree(species: Species, x: f32, y: f32, z: f32) -> Self {
        Self {
            kind: PlantKind::Tree(species),
            pos: V3::new(x, y, z),
            yaw: 0.0,
        }
    }

    /// A bush standing at `(x, y, z)`.
    pub fn bush(size: BushSize, x: f32, y: f32, z: f32) -> Self {
        Self {
            kind: PlantKind::Bush(size),
            pos: V3::new(x, y, z),
            yaw: 0.0,
        }
    }

    /// A hedge centred on `(x, y, z)`, running along X turned by `yaw`.
    pub fn hedge(length: f32, x: f32, y: f32, z: f32, yaw: f32) -> Self {
        Self {
            kind: PlantKind::Hedge { length },
            pos: V3::new(x, y, z),
            yaw,
        }
    }

    /// Seed of this plant's look, from its position.
    pub fn seed(&self) -> u32 {
        seed_at(self.pos)
    }

    /// The trunk that blocks movement and sight, for trees.
    pub fn trunk(&self) -> Option<Aabb> {
        match self.shape() {
            Shape::Trunk(b) => Some(b),
            Shape::Leaves(_) => None,
        }
    }

    /// Ground the plant takes up: its trunk, or the bounds of its cover.
    pub fn footprint(&self) -> Aabb {
        match self.shape() {
            Shape::Trunk(b) => b,
            Shape::Leaves(c) => c.bounds(),
        }
    }

    /// The foliage a player can hide in, for bushes and loose hedges.
    pub fn cover(&self) -> Option<Cover> {
        match self.shape() {
            Shape::Leaves(c) => Some(c),
            Shape::Trunk(_) => None,
        }
    }

    /// What of the plant matters to the rules.
    fn shape(&self) -> Shape {
        let (half_x, half_z, height, round) = match self.kind {
            PlantKind::Tree(species) => {
                let r = species.trunk_radius();
                return Shape::Trunk(Aabb::new(
                    self.pos - V3::new(r, 0.0, r),
                    self.pos + V3::new(r, TRUNK_HEIGHT, r),
                ));
            }
            PlantKind::Bush(size) => (size.radius(), size.radius(), size.height(), true),
            PlantKind::Hedge { length } => (length * 0.5, HEDGE_DEPTH * 0.5, HEDGE_HEIGHT, false),
        };
        Shape::Leaves(Cover {
            base: self.pos,
            half_x,
            half_z,
            height,
            yaw: self.yaw,
            round,
        })
    }
}

/// The part of a plant the rules care about.
enum Shape {
    /// A solid trunk.
    Trunk(Aabb),
    /// Foliage to hide in.
    Leaves(Cover),
}

/// A seed from a position on a centimetre grid: neighbouring plants look
/// different, and a level always looks the same.
pub fn seed_at(pos: V3) -> u32 {
    let cell = |v: f32| u64::from((v * 100.0).round() as i32 as u32);
    let seed = (cell(pos.x) << 42) ^ (cell(pos.y) << 21) ^ cell(pos.z);
    (SplitMix64::new(seed).next_u64() >> 32) as u32
}

/// The space inside a bush or loose hedge, standing on the ground at
/// `base`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// Middle of the foot of the cover.
    pub base: V3,
    /// Half size along the local X axis.
    pub half_x: f32,
    /// Half size along the local Z axis.
    pub half_z: f32,
    /// Height of the top above the base.
    pub height: f32,
    /// Turn about +Y in radians.
    pub yaw: f32,
    /// An upright elliptic cylinder when set, else a box.
    pub round: bool,
}

impl Cover {
    /// Axis-aligned bounds of the turned cover, from its foot to its top.
    pub fn bounds(&self) -> Aabb {
        let (sin, cos) = self.yaw.sin_cos();
        let reach_x = self.half_x * cos.abs() + self.half_z * sin.abs();
        let reach_z = self.half_x * sin.abs() + self.half_z * cos.abs();
        Aabb::new(
            self.base - V3::new(reach_x, 0.0, reach_z),
            self.base + V3::new(reach_x, self.height, reach_z),
        )
    }

    /// True when feet at `feet` stand inside the cover.
    pub fn contains(&self, feet: V3) -> bool {
        let d = feet - self.base;
        if d.y < -COVER_BELOW || d.y > self.height {
            return false;
        }
        let (sin, cos) = self.yaw.sin_cos();
        let x = (d.x * cos - d.z * sin) / self.half_x;
        let z = (d.x * sin + d.z * cos) / self.half_z;
        if self.round {
            x * x + z * z <= 1.0
        } else {
            x.abs() <= 1.0 && z.abs() <= 1.0
        }
    }
}

/// Visibility factor of a player in this stance, inside foliage or not.
pub fn concealment(stance: Stance, inside: bool) -> f32 {
    match (inside, stance) {
        (false, _) => 1.0,
        (true, Stance::Crouched) => CROUCHED_COVER,
        (true, Stance::Standing) => STANDING_COVER,
    }
}

/// Visibility factor of a player whose feet are at `feet`: the
/// [`concealment`] of the first cover that holds them, else 1.
pub fn cover_factor<'a>(
    covers: impl IntoIterator<Item = &'a Cover>,
    feet: V3,
    stance: Stance,
) -> f32 {
    concealment(stance, covers.into_iter().any(|c| c.contains(feet)))
}

/// Loudness of one step through foliage, or `None` when standing still.
pub fn rustle_loudness(motion: MotionState) -> Option<f32> {
    let loudness = RUSTLE_LOUDNESS * motion.loudness_factor();
    (loudness > 0.0).then_some(loudness)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::tests::{close, close_v};
    use crate::stealth::{Surface, footstep_loudness};

    fn round_cover() -> Cover {
        Cover {
            base: V3::new(2.0, 0.0, 3.0),
            half_x: 1.0,
            half_z: 0.5,
            height: 1.2,
            yaw: 0.0,
            round: true,
        }
    }

    #[test]
    fn hiding_in_foliage_scales_visibility_by_stance() {
        close(concealment(Stance::Crouched, true), 0.25);
        close(concealment(Stance::Standing, true), 0.6);
        close(concealment(Stance::Crouched, false), 1.0);
        close(concealment(Stance::Standing, false), 1.0);
        close(CROUCHED_COVER, 0.25);
        close(STANDING_COVER, 0.6);
    }

    #[test]
    fn a_round_cover_holds_feet_inside_its_ellipse_and_height() {
        let c = round_cover();
        assert!(c.contains(V3::new(2.0, 0.0, 3.0)));
        assert!(c.contains(V3::new(2.99, 0.0, 3.0)));
        assert!(!c.contains(V3::new(3.01, 0.0, 3.0)));
        assert!(c.contains(V3::new(2.0, 0.0, 3.49)));
        assert!(!c.contains(V3::new(2.0, 0.0, 3.51)));
        // The corner of the bounding box is outside the ellipse.
        assert!(!c.contains(V3::new(2.9, 0.0, 3.45)));
        // Height: a little below the ground still counts, above the top not.
        assert!(c.contains(V3::new(2.0, -0.29, 3.0)));
        assert!(!c.contains(V3::new(2.0, -0.31, 3.0)));
        assert!(c.contains(V3::new(2.0, 1.19, 3.0)));
        assert!(!c.contains(V3::new(2.0, 1.21, 3.0)));
    }

    #[test]
    fn a_box_cover_turns_with_its_yaw() {
        let straight = Cover {
            round: false,
            ..round_cover()
        };
        // The corner of the box is inside a box cover.
        assert!(straight.contains(V3::new(2.95, 0.0, 3.45)));
        assert!(!straight.contains(V3::new(3.05, 0.0, 3.0)));
        assert!(!straight.contains(V3::new(2.0, 0.0, 3.55)));
        // Turned a quarter, the long side runs along Z.
        let turned = Cover {
            yaw: std::f32::consts::FRAC_PI_2,
            ..straight
        };
        assert!(turned.contains(V3::new(2.0, 0.0, 3.95)));
        assert!(turned.contains(V3::new(2.0, 0.0, 2.05)));
        assert!(!turned.contains(V3::new(2.0, 0.0, 4.05)));
        assert!(turned.contains(V3::new(2.45, 0.0, 3.0)));
        assert!(!turned.contains(V3::new(2.55, 0.0, 3.0)));
        assert!(!turned.contains(V3::new(2.95, 0.0, 3.0)));
        // An eighth of a turn tells the two directions apart: a positive
        // yaw takes +X towards -Z, as the renderer turns the model.
        let hedge = Plant::hedge(4.0, 0.0, 0.0, 0.0, std::f32::consts::FRAC_PI_4);
        let slanted = hedge.cover().unwrap();
        assert!(slanted.contains(V3::new(1.0, 0.0, -1.0)));
        assert!(!slanted.contains(V3::new(1.0, 0.0, 1.0)));
    }

    #[test]
    fn the_foliage_factor_comes_from_the_cover_the_feet_are_in() {
        let near = round_cover();
        let far = Cover {
            base: V3::new(-10.0, 0.0, 0.0),
            ..near
        };
        let covers = [far, near];
        let inside = V3::new(2.0, 0.0, 3.0);
        let outside = V3::new(0.0, 0.0, 0.0);
        close(cover_factor(&covers, inside, Stance::Crouched), 0.25);
        close(cover_factor(&covers, inside, Stance::Standing), 0.6);
        close(cover_factor(&covers, outside, Stance::Crouched), 1.0);
        close(cover_factor(&[], inside, Stance::Crouched), 1.0);
    }

    #[test]
    fn moving_through_a_bush_rustles_and_standing_still_is_silent() {
        assert_eq!(rustle_loudness(MotionState::Still), None);
        close(rustle_loudness(MotionState::Walking).unwrap(), 0.375);
        close(rustle_loudness(MotionState::Running).unwrap(), 0.375 * 1.8);
        // About as loud as a crouched walk on gravel.
        close(
            RUSTLE_LOUDNESS,
            footstep_loudness(Surface::Gravel, MotionState::Walking, Stance::Crouched),
        );
    }

    #[test]
    fn species_and_sizes_have_fixed_measures() {
        let trunks = Species::ALL.map(Species::trunk_radius);
        assert_eq!(trunks, [0.3, 0.16, 0.22]);
        let heights = Species::ALL.map(Species::height);
        assert_eq!(heights, [7.0, 8.0, 9.0]);
        assert_eq!(BushSize::Small.radius(), 0.75);
        assert_eq!(BushSize::Large.radius(), 1.1);
        assert_eq!(BushSize::Small.height(), 1.0);
        assert_eq!(BushSize::Large.height(), 1.4);
    }

    #[test]
    fn a_tree_has_a_trunk_and_no_cover() {
        let oak = Plant::tree(Species::Oak, 4.0, 0.5, -2.0);
        assert_eq!(oak.kind, PlantKind::Tree(Species::Oak));
        assert_eq!(oak.pos, V3::new(4.0, 0.5, -2.0));
        close(oak.yaw, 0.0);
        let trunk = oak.trunk().unwrap();
        close_v(trunk.min, V3::new(3.7, 0.5, -2.3));
        close_v(trunk.max, V3::new(4.3, 0.5 + TRUNK_HEIGHT, -1.7));
        assert_eq!(oak.cover(), None);
    }

    #[test]
    fn a_bush_has_a_round_cover_and_no_trunk() {
        let bush = Plant::bush(BushSize::Large, -1.0, 0.0, 6.0);
        assert_eq!(bush.trunk(), None);
        let c = bush.cover().unwrap();
        assert_eq!(
            c,
            Cover {
                base: V3::new(-1.0, 0.0, 6.0),
                half_x: 1.1,
                half_z: 1.1,
                height: 1.4,
                yaw: 0.0,
                round: true,
            }
        );
    }

    #[test]
    fn a_hedge_has_a_long_box_cover_along_its_yaw() {
        let hedge = Plant::hedge(5.0, 1.0, 0.0, 2.0, 0.5);
        assert_eq!(hedge.kind, PlantKind::Hedge { length: 5.0 });
        assert_eq!(hedge.trunk(), None);
        close(hedge.yaw, 0.5);
        let c = hedge.cover().unwrap();
        assert_eq!(
            c,
            Cover {
                base: V3::new(1.0, 0.0, 2.0),
                half_x: 2.5,
                half_z: HEDGE_DEPTH * 0.5,
                height: HEDGE_HEIGHT,
                yaw: 0.5,
                round: false,
            }
        );
    }

    #[test]
    fn footprints_cover_the_trunk_or_the_turned_cover() {
        let oak = Plant::tree(Species::Oak, 4.0, 0.5, -2.0);
        assert_eq!(oak.footprint(), oak.trunk().unwrap());
        let bush = Plant::bush(BushSize::Small, 1.0, 0.0, 2.0);
        let b = bush.footprint();
        close_v(b.min, V3::new(0.25, 0.0, 1.25));
        close_v(b.max, V3::new(1.75, 1.0, 2.75));
        let hedge = Plant::hedge(4.0, 0.0, 0.0, 0.0, std::f32::consts::FRAC_PI_2);
        let h = hedge.footprint();
        close_v(h.min, V3::new(-0.45, 0.0, -2.0));
        close_v(h.max, V3::new(0.45, HEDGE_HEIGHT, 2.0));
        let slanted = Plant::hedge(2.0, 0.0, 0.0, 0.0, std::f32::consts::FRAC_PI_4).footprint();
        let reach = (1.0 + 0.45) * std::f32::consts::FRAC_1_SQRT_2;
        close_v(slanted.max, V3::new(reach, HEDGE_HEIGHT, reach));
        close_v(slanted.min, V3::new(-reach, 0.0, -reach));
    }

    #[test]
    fn seeds_come_from_the_position() {
        let here = Plant::bush(BushSize::Small, 1.0, 0.0, 2.0);
        let bigger = Plant::bush(BushSize::Large, 1.0, 0.0, 2.0);
        let east = Plant::bush(BushSize::Small, 1.01, 0.0, 2.0);
        let south = Plant::bush(BushSize::Small, 1.0, 0.0, 2.01);
        let up = Plant::bush(BushSize::Small, 1.0, 0.01, 2.0);
        assert_eq!(here.seed(), bigger.seed());
        assert_eq!(here.seed(), seed_at(V3::new(1.0, 0.0, 2.0)));
        assert_ne!(here.seed(), east.seed());
        assert_ne!(here.seed(), south.seed());
        assert_ne!(here.seed(), up.seed());
        assert_ne!(seed_at(V3::new(-1.0, 0.0, 2.0)), here.seed());
        // Below a centimetre the seed stays.
        assert_eq!(seed_at(V3::new(1.001, 0.0, 2.0)), here.seed());
        // x = 100 cm and z = 200 cm on the grid.
        let expected = (SplitMix64::new((0x64 << 42) ^ 0xC8).next_u64() >> 32) as u32;
        assert_eq!(seed_at(V3::new(1.0, 0.0, 2.0)), expected);
    }
}
