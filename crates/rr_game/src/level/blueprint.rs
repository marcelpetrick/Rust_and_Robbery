// SPDX-License-Identifier: GPL-3.0-or-later
//! "Old Benedikt's Practice Yard" as plain data.
//!
//! [`practice_yard`] describes every box, prop, light, ladder and floor zone
//! of the tutorial yard. The engine spawner in the parent module only turns
//! this description into entities, so tests can check the layout itself:
//! that the capsule cannot leave the yard, that the tunnel needs a crouch,
//! that ledges are within mantle reach and that patrol routes are clear.
//!
//! Coordinates: metres, +Y up. The yard interior spans x in [-20, 20] and
//! z in [-15, 15]; north is -Z. The gate is in the south wall.

use crate::collision::Aabb;
use crate::mist::MistPatch;
use crate::models::PropKind;
use crate::models::fixtures::{BUTT_FACE, BUTT_HALF, butt_boxes};
use crate::models::furniture::{fit, lengthwise, seed_at};
use crate::models::props::{CANDLE_WICK, TORCH_FLAME_DROP, TORCH_HANDLE_DROP};
use crate::textures::Mat;
use bevy::math::{Quat, Vec3};
use bevy::prelude::Resource;
use rr_core::campaign::{MissionId, plants};
use rr_core::foliage::Plant;

/// Floor material under the feet, for footstep sounds and noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfaceKind {
    /// Packed earth and grass.
    #[default]
    Earth,
    /// Cobblestones.
    Cobble,
    /// Wooden planks.
    Wood,
    /// Loose straw.
    Straw,
    /// Stone slabs.
    Stone,
    /// Lawn.
    Grass,
    /// Carpet.
    Carpet,
    /// Loose gravel.
    Gravel,
}

impl SurfaceKind {
    /// Small numeric code for compact storage and messages.
    pub fn code(self) -> u8 {
        match self {
            Self::Earth => 0,
            Self::Cobble => 1,
            Self::Wood => 2,
            Self::Straw => 3,
            Self::Stone => 4,
            Self::Grass => 5,
            Self::Carpet => 6,
            Self::Gravel => 7,
        }
    }
    /// What an arrow meets on a floor of this surface.
    pub fn stuff(self) -> Stuff {
        match self {
            Self::Earth => Stuff::Earth,
            Self::Cobble => Stuff::Cobble,
            Self::Wood => Stuff::Wood,
            Self::Straw => Stuff::Straw,
            Self::Stone => Stuff::Stone,
            Self::Grass => Stuff::Grass,
            Self::Carpet => Stuff::Carpet,
            Self::Gravel => Stuff::Gravel,
        }
    }
}

/// What a surface is made of, as an arrow meets it (D10 of plan v0.10.0):
/// every [`super::Collider`] carries one. Wood, carpet, earth, grass,
/// straw, foliage and cloth keep an arrow; the rest drop it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stuff {
    /// Boards, beams, furniture, bark, the oak wainscot.
    Wood,
    /// Carpet, rugs, tapestries and banners.
    Carpet,
    /// Packed earth.
    Earth,
    /// Lawn.
    Grass,
    /// Straw and the straw targets.
    Straw,
    /// Ivy, hedges and turnips.
    Foliage,
    /// Sacks, linen and blankets.
    Cloth,
    /// Ashlar, flags, plinths and caps.
    Stone,
    /// Lime plaster.
    Plaster,
    /// Cobbles.
    Cobble,
    /// Raked gravel.
    Gravel,
    /// Fired clay: roof tiles, slate and pots.
    Clay,
    /// Window glass.
    Glass,
    /// Lead sheet and drainpipes.
    Lead,
    /// Iron and brass.
    Metal,
    /// Harbour water.
    Water,
    /// Nothing drawn, or mostly open space: the invisible walls at the edge
    /// of a level, the quay edge, the guard beside a rope, and the boxes of
    /// the railings, the banisters and the rampart's railing. An arrow drops
    /// onto what lies below it, or is gone; a dropped arrow never lies on
    /// one.
    Air,
}

impl Stuff {
    /// Every material, in a stable order.
    pub const ALL: [Self; 17] = [
        Self::Wood,
        Self::Carpet,
        Self::Earth,
        Self::Grass,
        Self::Straw,
        Self::Foliage,
        Self::Cloth,
        Self::Stone,
        Self::Plaster,
        Self::Cobble,
        Self::Gravel,
        Self::Clay,
        Self::Glass,
        Self::Lead,
        Self::Metal,
        Self::Water,
        Self::Air,
    ];

    /// True when an arrow that hits it stays in it.
    pub fn keeps(self) -> bool {
        match self {
            Self::Wood
            | Self::Carpet
            | Self::Earth
            | Self::Grass
            | Self::Straw
            | Self::Foliage
            | Self::Cloth => true,
            Self::Stone
            | Self::Plaster
            | Self::Cobble
            | Self::Gravel
            | Self::Clay
            | Self::Glass
            | Self::Lead
            | Self::Metal
            | Self::Water
            | Self::Air => false,
        }
    }

    /// What a yard box drawn in `mat` is made of.
    pub fn of_mat(mat: Mat) -> Self {
        match mat {
            Mat::Limestone | Mat::StoneTrim => Self::Stone,
            Mat::Plaster => Self::Plaster,
            Mat::Oak | Mat::OakDark | Mat::Bark | Mat::BirchBark => Self::Wood,
            Mat::Cobble => Self::Cobble,
            Mat::Ground => Self::Earth,
            Mat::Straw => Self::Straw,
            Mat::Iron | Mat::RustyIron | Mat::Silver | Mat::Brass | Mat::Blade => Self::Metal,
            Mat::Linen
            | Mat::TargetPaint
            | Mat::Leather
            | Mat::LeatherDark
            | Mat::Quilt
            | Mat::Wool
            | Mat::Cloth
            | Mat::Felt
            | Mat::Bedding
            | Mat::Cord
            | Mat::Rope
            | Mat::Wax
            | Mat::Crust
            | Mat::Apple
            | Mat::Cheese => Self::Cloth,
            Mat::Leaves | Mat::LeavesDark | Mat::LeavesLight | Mat::Needles => Self::Foliage,
            Mat::Flame | Mat::Ember => Self::Air,
        }
    }
}

/// The kinds of light in the yard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightKind {
    /// A tallow candle.
    Candle,
    /// A pitch torch in a wall bracket.
    Torch,
    /// An iron brazier of coals.
    Brazier,
}

impl LightKind {
    /// Luminous power for rendering, in lumens.
    pub fn lumens(self) -> f32 {
        match self {
            Self::Candle => 160.0,
            Self::Torch => 1_100.0,
            Self::Brazier => 1_800.0,
        }
    }

    /// Gameplay reach in metres: beyond it the light does not reveal anyone.
    pub fn radius(self) -> f32 {
        match self {
            Self::Candle => 3.0,
            Self::Torch => 7.0,
            Self::Brazier => 9.0,
        }
    }

    /// Relative gameplay brightness; a brazier is 1.
    pub fn intensity(self) -> f32 {
        match self {
            Self::Candle => 0.35,
            Self::Torch => 0.8,
            Self::Brazier => 1.0,
        }
    }

    /// Light colour as sRGB.
    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Candle => [1.0, 0.74, 0.45],
            Self::Torch => [1.0, 0.63, 0.34],
            Self::Brazier => [1.0, 0.56, 0.29],
        }
    }

    /// Render range: twice the gameplay radius so the falloff looks soft.
    pub fn range(self) -> f32 {
        self.radius() * 2.0
    }

    /// Size of the visible flame (sphere radius before stretching).
    pub fn flame_size(self) -> f32 {
        match self {
            Self::Candle => 0.018,
            Self::Torch => 0.07,
            Self::Brazier => 0.16,
        }
    }
}

/// One light in the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSpec {
    /// Stable id, unique in the level.
    pub id: u32,
    /// What kind of light it is.
    pub kind: LightKind,
    /// Position of the light source.
    pub position: Vec3,
    /// Centre of the visible flame (below the light for braziers).
    pub flame: Vec3,
}

/// A textured box. Colliding boxes must not be rotated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    /// Centre in world space.
    pub center: Vec3,
    /// Half size along each local axis.
    pub half: Vec3,
    /// Rotation about the centre.
    pub rotation: Quat,
    /// Surface material.
    pub mat: Mat,
    /// Blocks the player.
    pub collide: bool,
    /// Casts shadows; false for the iron arm of a torch, so the lamp does
    /// not shadow the wall and ground with its own bracket (WISH-083).
    pub casts_shadow: bool,
    /// Looks-only dressing that the low preset hides (the yard kerbs; see
    /// [`crate::graphics::FineDetail`]).
    pub fine_detail: bool,
}

impl Solid {
    /// World-space bounds (only exact for unrotated boxes).
    pub fn aabb(&self) -> Aabb {
        Aabb::from_center(self.center, self.half)
    }
}

/// A round prop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prop {
    /// Upright cylinder (before rotation).
    Cylinder {
        /// Centre.
        center: Vec3,
        /// Radius.
        radius: f32,
        /// Full height.
        height: f32,
        /// Rotation about the centre.
        rotation: Quat,
        /// Material.
        mat: Mat,
    },
    /// A sphere stretched by `scale`.
    Ball {
        /// Centre.
        center: Vec3,
        /// Radius before scaling.
        radius: f32,
        /// Per-axis stretch.
        scale: Vec3,
        /// Material.
        mat: Mat,
    },
    /// A procedural model standing at `at`, turned by `yaw` about +Y.
    Model {
        /// Which model.
        kind: PropKind,
        /// Origin of the model.
        at: Vec3,
        /// Turn about +Y in radians.
        yaw: f32,
    },
}

/// A climbable ladder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LadderSpec {
    /// Space in which climbing works.
    pub volume: Aabb,
    /// Foot of the ladder, centred between the rails, against the wall.
    pub base: Vec3,
    /// Rail length.
    pub height: f32,
}

/// A hinged door leaf. Closed, it lies along +X from the hinge; opening
/// turns it about the vertical axis through the hinge.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorSpec {
    /// Stable id, used in saves.
    pub id: String,
    /// Bottom of the hinge edge.
    pub hinge: Vec3,
    /// Leaf width (along +X when closed).
    pub width: f32,
    /// Leaf height.
    pub height: f32,
    /// Leaf thickness.
    pub thickness: f32,
    /// Angle in radians when fully open (positive swings the free edge towards +Z).
    pub open_angle: f32,
}

impl DoorSpec {
    /// Rotation of the leaf for an opening fraction `t` (0 closed, 1 open).
    pub fn rotation(&self, t: f32) -> Quat {
        Quat::from_rotation_y(-self.open_angle * t.clamp(0.0, 1.0))
    }

    /// Centre of the leaf for an opening fraction `t`.
    pub fn center(&self, t: f32) -> Vec3 {
        self.hinge + self.rotation(t) * Vec3::new(self.width * 0.5, self.height * 0.5, 0.0)
    }

    /// Axis-aligned bounds of the leaf for an opening fraction `t`.
    pub fn bounds(&self, t: f32) -> Aabb {
        let r = self.rotation(t);
        let half = Vec3::new(self.width * 0.5, self.height * 0.5, self.thickness * 0.5);
        let extent = Vec3::new(
            (r * Vec3::X).abs().x * half.x + (r * Vec3::Z).abs().x * half.z,
            half.y,
            (r * Vec3::X).abs().z * half.x + (r * Vec3::Z).abs().z * half.z,
        );
        Aabb::from_center(self.center(t), extent)
    }
}

/// A floor area with a footstep material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneSpec {
    /// Material of this floor.
    pub surface: SurfaceKind,
    /// Space the zone covers; later zones win where they overlap.
    pub bounds: Aabb,
}

/// Points of interest that later systems (guards, mission, tutorial) use.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LevelLayout {
    /// Display name of the level.
    pub name: String,
    /// Player start (feet position).
    pub spawn: Vec3,
    /// Player start yaw in radians (0 looks north, -Z).
    pub spawn_yaw: f32,
    /// Training guard patrol in front of the archery range, looping.
    pub patrol: Vec<Vec3>,
    /// Training guard patrol at the gate, used for the final lesson.
    pub gate_patrol: Vec<Vec3>,
    /// Centres of the straw archery targets.
    pub targets: Vec<Vec3>,
    /// Foot of the straw training dummy; it faces south (+Z).
    pub dummy: Vec3,
    /// Named places where items lie (`"lucky_spoon"`, `"bow"`...).
    pub spots: Vec<(String, Vec3)>,
    /// Reaching this box ends the tutorial.
    pub exit: Aabb,
    /// Interior of the yard walls.
    pub interior: Aabb,
    /// Patches of low ground mist.
    pub mist: Vec<MistPatch>,
}

impl LevelLayout {
    /// Position of a named item spot.
    pub fn spot(&self, id: &str) -> Option<Vec3> {
        self.spots
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, p)| *p)
    }
}

/// An invisible collision box and what is drawn in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blocker {
    /// The box.
    pub aabb: Aabb,
    /// What the model drawn in it is made of.
    pub stuff: Stuff,
}

/// Everything needed to build a level.
#[derive(Debug, Clone, PartialEq)]
pub struct Blueprint {
    /// Boxes, decorative or solid.
    pub solids: Vec<Solid>,
    /// Invisible collision boxes and what is drawn in each.
    pub blockers: Vec<Blocker>,
    /// Round props.
    pub props: Vec<Prop>,
    /// Lights.
    pub lights: Vec<LightSpec>,
    /// Ladders.
    pub ladders: Vec<LadderSpec>,
    /// Floor zones.
    pub zones: Vec<ZoneSpec>,
    /// Hinged doors (spawned by the interaction code, which moves them).
    pub doors: Vec<DoorSpec>,
    /// Trees, bushes and hedges; tree trunks collide.
    pub plants: Vec<Plant>,
    /// Points of interest.
    pub layout: LevelLayout,
}

impl Blueprint {
    /// All collision boxes: solid boxes, invisible blockers and tree
    /// trunks.
    pub fn colliders(&self) -> Vec<Aabb> {
        self.solids
            .iter()
            .filter(|s| s.collide)
            .map(Solid::aabb)
            .chain(self.blockers.iter().map(|b| b.aabb))
            .chain(self.trunks())
            .collect()
    }

    /// Collision boxes of the tree trunks.
    pub fn trunks(&self) -> impl Iterator<Item = Aabb> + '_ {
        self.plants.iter().filter_map(Plant::trunk).map(|t| Aabb {
            min: crate::bridge::vec3(t.min),
            max: crate::bridge::vec3(t.max),
        })
    }

    /// Surface at a feet position: the last zone that contains it.
    pub fn surface_at(&self, feet: Vec3) -> SurfaceKind {
        surface_at(&self.zones, feet)
    }
}

/// Surface at a feet position: the last zone containing it, else earth.
pub fn surface_at(zones: &[ZoneSpec], feet: Vec3) -> SurfaceKind {
    zones
        .iter()
        .rev()
        .find(|z| z.bounds.contains(feet))
        .map_or(SurfaceKind::Earth, |z| z.surface)
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Box from two corners.
fn corners(min: Vec3, max: Vec3) -> (Vec3, Vec3) {
    ((min + max) * 0.5, (max - min) * 0.5)
}

/// Collects level pieces.
#[derive(Debug, Default)]
struct Builder {
    solids: Vec<Solid>,
    blockers: Vec<Blocker>,
    props: Vec<Prop>,
    lights: Vec<LightSpec>,
    ladders: Vec<LadderSpec>,
    zones: Vec<ZoneSpec>,
}

impl Builder {
    /// An invisible box that blocks; `stuff` is what is drawn in it, or
    /// `Air` where that is mostly open space (a railing).
    fn blocker(&mut self, min: Vec3, max: Vec3, stuff: Stuff) {
        self.blockers.push(Blocker {
            aabb: Aabb { min, max },
            stuff,
        });
    }

    fn block(&mut self, min: Vec3, max: Vec3, mat: Mat) {
        let (center, half) = corners(min, max);
        self.solids.push(Solid {
            center,
            half,
            rotation: Quat::IDENTITY,
            mat,
            collide: true,
            casts_shadow: true,
            fine_detail: false,
        });
    }

    fn deco(&mut self, min: Vec3, max: Vec3, mat: Mat) {
        let (center, half) = corners(min, max);
        self.solids.push(Solid {
            center,
            half,
            rotation: Quat::IDENTITY,
            mat,
            collide: false,
            casts_shadow: true,
            fine_detail: false,
        });
    }

    /// Kerb stones where the yard's paths meet the lawn: looks only, with
    /// no collider and no floor zone of their own (WISH-083).
    fn kerbs(&mut self, trunks: impl Iterator<Item = Aabb>) {
        let paving: Vec<Aabb> = YARD_PAVING
            .iter()
            .map(|(lo, hi)| Aabb { min: *lo, max: *hi })
            .collect();
        let obstacles: Vec<Aabb> = self
            .solids
            .iter()
            .map(Solid::aabb)
            .chain(self.blockers.iter().map(|b| b.aabb))
            .chain(trunks)
            .collect();
        for k in kerb_strips(&paving, &obstacles, YARD_INTERIOR) {
            let (center, half) = corners(k.min, k.max);
            self.solids.push(Solid {
                center,
                half,
                rotation: Quat::IDENTITY,
                mat: Mat::StoneTrim,
                collide: false,
                casts_shadow: true,
                fine_detail: true,
            });
        }
    }

    /// A decorative box that holds a lamp and so casts no shadow.
    fn fitting(&mut self, min: Vec3, max: Vec3, mat: Mat) {
        let (center, half) = corners(min, max);
        self.solids.push(Solid {
            center,
            half,
            rotation: Quat::IDENTITY,
            mat,
            collide: false,
            casts_shadow: false,
            fine_detail: false,
        });
    }

    fn deco_rotated(&mut self, center: Vec3, half: Vec3, rotation: Quat, mat: Mat) {
        self.solids.push(Solid {
            center,
            half,
            rotation,
            mat,
            collide: false,
            casts_shadow: true,
            fine_detail: false,
        });
    }

    fn lying_cylinder(&mut self, center: Vec3, radius: f32, length: f32, rotation: Quat, mat: Mat) {
        self.props.push(Prop::Cylinder {
            center,
            radius,
            height: length,
            rotation,
            mat,
        });
    }

    fn ball(&mut self, center: Vec3, radius: f32, scale: Vec3, mat: Mat) {
        self.props.push(Prop::Ball {
            center,
            radius,
            scale,
            mat,
        });
    }

    fn zone(&mut self, surface: SurfaceKind, min: Vec3, max: Vec3) {
        self.zones.push(ZoneSpec {
            surface,
            bounds: Aabb { min, max },
        });
    }

    fn light(&mut self, kind: LightKind, position: Vec3) {
        self.light_over_flame(kind, position, position);
    }

    /// A light whose visible flame sits at `flame`, below the light itself.
    fn light_over_flame(&mut self, kind: LightKind, position: Vec3, flame: Vec3) {
        let id = self.lights.len() as u32 + 1;
        self.lights.push(LightSpec {
            id,
            kind,
            position,
            flame,
        });
        let s = kind.flame_size();
        self.ball(flame, s, v(1.0, 1.9, 1.0), Mat::Flame);
    }

    /// A stone wall with a plinth and a cap that overhang on both faces.
    fn wall(&mut self, min: Vec3, max: Vec3) {
        self.block(min, max, Mat::Limestone);
        let along_x = (max.x - min.x) > (max.z - min.z);
        let grow = if along_x {
            v(0.0, 0.0, 0.1)
        } else {
            v(0.1, 0.0, 0.0)
        };
        self.block(
            min - grow,
            v(max.x, min.y + 0.5, max.z) + grow,
            Mat::StoneTrim,
        );
        self.deco(
            v(min.x, max.y, min.z) - grow,
            v(max.x, max.y + 0.22, max.z) + grow,
            Mat::StoneTrim,
        );
    }

    /// Shallow buttress against a wall face, `facing` is the inward normal.
    fn buttress(&mut self, at: Vec3, facing: Vec3, height: f32) {
        let depth = 0.38;
        let width = 0.3;
        let sideways = v(facing.z.abs(), 0.0, facing.x.abs()) * width;
        let out = facing * depth;
        let lo = at - sideways + out.min(Vec3::ZERO);
        let hi = at + sideways + out.max(Vec3::ZERO) + v(0.0, height, 0.0);
        self.block(lo, hi, Mat::Limestone);
        self.deco(
            lo + v(0.0, height, 0.0) - sideways * 0.15 + out.min(Vec3::ZERO) * 0.1,
            hi + v(0.0, 0.18, 0.0) + sideways * 0.15 + out.max(Vec3::ZERO) * 0.1,
            Mat::StoneTrim,
        );
    }

    fn model(&mut self, kind: PropKind, at: Vec3, yaw: f32) {
        self.props.push(Prop::Model { kind, at, yaw });
    }

    fn torch(&mut self, wall_point: Vec3, facing: Vec3) {
        // An iron arm from the wall face out to the handle's axis, within
        // the height of the torch's socket.
        let axis = wall_point + facing * 0.2;
        let sideways = v(facing.z.abs(), 0.0, facing.x.abs()) * 0.04;
        self.fitting(
            wall_point.min(axis) - sideways - v(0.0, 0.04, 0.0),
            wall_point.max(axis) + sideways,
            Mat::Iron,
        );
        let handle = axis + v(0.0, 0.08, 0.0);
        let flame = handle + v(0.0, TORCH_HANDLE_DROP, 0.0);
        let seed = self.lights.len() as u32;
        self.model(
            PropKind::Torch { seed },
            flame - v(0.0, TORCH_FLAME_DROP, 0.0),
            0.0,
        );
        self.light(LightKind::Torch, flame);
    }

    fn brazier(&mut self, ground: Vec3) {
        let seed = self.lights.len() as u32;
        self.model(PropKind::Brazier { height: 0.98, seed }, ground, 0.0);
        self.blocker(
            ground + v(-0.42, 0.0, -0.42),
            ground + v(0.42, 1.0, 0.42),
            Stuff::Metal,
        );
        // The light sits above the rim and the flame stays on the coals. The
        // bowl casts no shadow (PropKind::casts_shadow): from this light it
        // would throw a dark disc of about 1.3 m radius on the ground.
        self.light_over_flame(
            LightKind::Brazier,
            ground + v(0.0, 1.42, 0.0),
            ground + v(0.0, 1.22, 0.0),
        );
    }

    fn candle(&mut self, surface: Vec3) {
        let seed = self.lights.len() as u32;
        let height = CANDLE_WICK;
        self.model(PropKind::Candle { height, seed }, surface, seed as f32);
        self.light(LightKind::Candle, surface + v(0.0, height + 0.02, 0.0));
    }

    /// Furniture filling `min..max`: an invisible blocker and the model
    /// `kind` (made from the local size) facing `front`.
    fn furniture(&mut self, min: Vec3, max: Vec3, front: Vec3, kind: impl Fn(Vec3) -> PropKind) {
        self.blocker(min, max, Stuff::Wood);
        let (size, origin, yaw) = fit(min, max, front);
        self.model(kind(size), origin, yaw);
    }

    fn wooden_crate(&mut self, min: Vec3, max: Vec3, dark: bool) {
        let seed = seed_at(min);
        self.furniture(min, max, lengthwise(min, max), |size| PropKind::Crate {
            size,
            dark,
            seed,
        });
    }

    fn barrel(&mut self, ground: Vec3) {
        let seed = seed_at(ground);
        self.model(
            PropKind::Barrel {
                radius: 0.33,
                height: 0.9,
                seed,
            },
            ground,
            seed as f32,
        );
        self.blocker(
            ground + v(-0.33, 0.0, -0.33),
            ground + v(0.33, 0.9, 0.33),
            Stuff::Wood,
        );
    }

    /// A straw archery butt whose painted face is `z_front` at `x`;
    /// returns the centre of the face.
    fn target(&mut self, x: f32, z_front: f32) -> Vec3 {
        let foot = v(x, 0.0, z_front - BUTT_HALF.z);
        for (lo, hi) in butt_boxes() {
            self.blocker(foot + lo, foot + hi, Stuff::Straw);
        }
        self.model(PropKind::ArcheryButt { seed: x as u32 }, foot, 0.0);
        foot + BUTT_FACE
    }
}

/// Builds the tutorial yard.
pub fn practice_yard() -> Blueprint {
    let mut b = Builder::default();
    ground_and_paths(&mut b);
    outer_walls(&mut b);
    hideout(&mut b);
    tunnel(&mut b);
    let crate_loot = crates(&mut b);
    rampart(&mut b);
    let targets = archery(&mut b);
    let dummy = yard_dressing(&mut b);
    let yard_plants = plants(MissionId::Tutorial);
    b.kerbs(yard_plants.iter().filter_map(Plant::trunk).map(|t| Aabb {
        min: crate::bridge::vec3(t.min),
        max: crate::bridge::vec3(t.max),
    }));

    let layout = LevelLayout {
        name: "Old Benedikt's Practice Yard".to_string(),
        spawn: v(-16.4, 0.0, -12.0),
        spawn_yaw: std::f32::consts::PI,
        patrol: vec![v(13.0, 0.0, -9.0), v(1.5, 0.0, -9.5)],
        gate_patrol: vec![v(-0.5, 0.0, 11.5), v(7.5, 0.0, 8.5)],
        targets,
        dummy,
        spots: [
            ("coin_purse", v(18.4, 4.0, -7.4)),
            ("silver_goblet", crate_loot),
            ("bread", v(-18.6, 0.8, -12.0)),
            ("apple", v(-19.3, 0.6, -10.2)),
            ("bow", v(15.4, 0.35, -14.0)),
            ("quiver", v(15.8, 0.35, -13.75)),
            ("lucky_spoon", v(-4.8, 0.7, 12.4)),
        ]
        .into_iter()
        .map(|(id, p)| (id.to_string(), p))
        .collect(),
        exit: Aabb {
            min: v(-1.8, 0.0, 13.6),
            max: v(1.8, 3.0, 15.0),
        },
        interior: YARD_INTERIOR,
        mist: yard_mist(),
    };
    Blueprint {
        solids: b.solids,
        blockers: b.blockers,
        props: b.props,
        lights: b.lights,
        ladders: b.ladders,
        zones: b.zones,
        doors: vec![DoorSpec {
            id: "shed".to_string(),
            hinge: v(-17.0, 0.0, -8.96),
            width: 1.2,
            height: 2.15,
            thickness: 0.07,
            open_angle: 1.75,
        }],
        plants: yard_plants,
        layout,
    }
}

/// Mist by the water trough and in three quiet corners of the yard.
fn yard_mist() -> Vec<MistPatch> {
    let patch = |x: f32, z: f32, radius: f32, height: f32, density: f32| MistPatch {
        center: v(x, 0.0, z),
        radius,
        height,
        density,
    };
    vec![
        patch(-4.8, 10.8, 2.6, 1.1, 0.55),
        patch(0.0, 12.0, 2.6, 1.0, 0.5),
        patch(-17.0, 11.8, 3.2, 1.0, 0.45),
        patch(16.0, 11.5, 3.0, 0.9, 0.4),
        patch(17.0, -12.0, 2.4, 0.8, 0.35),
    ]
}

/// The cobbled paths of the yard, as ground rectangles.
const YARD_PAVING: [(Vec3, Vec3); 5] = [
    (v(-6.0, 0.0, -1.0), v(6.0, 0.0, 9.0)),
    (v(-1.8, 0.0, 9.0), v(1.8, 0.0, 15.0)),
    (v(-8.0, 0.0, -9.0), v(-6.0, 0.0, -1.0)),
    (v(-17.4, 0.0, -9.0), v(-8.0, 0.0, -7.0)),
    (v(6.0, 0.0, 1.0), v(17.6, 0.0, 3.0)),
];

/// The open ground inside the yard walls.
const YARD_INTERIOR: Aabb = Aabb {
    min: v(-20.0, 0.0, -15.0),
    max: v(20.0, 6.0, 15.0),
};

/// Height of a kerb stone above the lawn, in metres.
pub const KERB_HEIGHT: f32 = 0.05;
/// Width of a kerb stone, in metres.
pub const KERB_WIDTH: f32 = 0.14;
/// Kerb pieces shorter than this (m) are left out.
pub const KERB_MIN_LENGTH: f32 = 0.2;

/// `span` (from, to) minus every interval of `cuts`, in order along the
/// line. Intervals that only touch the span do not cut it.
pub fn subtract_spans(span: (f32, f32), cuts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut cuts: Vec<(f32, f32)> = cuts
        .iter()
        .copied()
        .filter(|(a, b)| *b > span.0 && *a < span.1)
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = Vec::new();
    let mut from = span.0;
    for (a, b) in cuts {
        if a > from {
            left.push((from, a));
        }
        from = from.max(b);
    }
    if from < span.1 {
        left.push((from, span.1));
    }
    left
}

/// The kerb stones where the `paving` rectangles (on the ground, y = 0)
/// meet open ground: a box [`KERB_WIDTH`] wide and [`KERB_HEIGHT`] high
/// just outside each edge, cut where it would leave `interior` or overlap
/// a paving, a box of `obstacles` or a kerb laid before. The kerbs along
/// the x axis reach past the corners, so the corners are closed. Pieces
/// shorter than [`KERB_MIN_LENGTH`] are left out.
pub fn kerb_strips(paving: &[Aabb], obstacles: &[Aabb], interior: Aabb) -> Vec<Aabb> {
    // A paving blocks a kerb at any height.
    let raised: Vec<Aabb> = paving
        .iter()
        .map(|p| Aabb {
            min: v(p.min.x, 0.0, p.min.z),
            max: v(p.max.x, KERB_HEIGHT, p.max.z),
        })
        .collect();
    let mut kerbs: Vec<Aabb> = Vec::new();
    for p in paving {
        for (strip, along_x) in edge_strips(p) {
            let blockers: Vec<Aabb> = raised
                .iter()
                .chain(obstacles)
                .chain(&kerbs)
                .copied()
                .collect();
            kerbs.extend(cut_strip(strip, along_x, &blockers, interior));
        }
    }
    kerbs
}

/// The four whole kerb strips around a paving rectangle, each with whether
/// it runs along the x axis: south, north, west, east. The south and north
/// strips reach past the corners.
fn edge_strips(p: &Aabb) -> [(Aabb, bool); 4] {
    let (w, h) = (KERB_WIDTH, KERB_HEIGHT);
    let strip = |min: Vec3, max: Vec3| Aabb { min, max };
    [
        (
            strip(v(p.min.x - w, 0.0, p.min.z - w), v(p.max.x + w, h, p.min.z)),
            true,
        ),
        (
            strip(v(p.min.x - w, 0.0, p.max.z), v(p.max.x + w, h, p.max.z + w)),
            true,
        ),
        (
            strip(v(p.min.x - w, 0.0, p.min.z), v(p.min.x, h, p.max.z)),
            false,
        ),
        (
            strip(v(p.max.x, 0.0, p.min.z), v(p.max.x + w, h, p.max.z)),
            false,
        ),
    ]
}

/// The pieces of `strip` left where it stays inside `interior` and overlaps
/// none of `blockers` (touching does not count), each at least
/// [`KERB_MIN_LENGTH`] long.
fn cut_strip(strip: Aabb, along_x: bool, blockers: &[Aabb], interior: Aabb) -> Vec<Aabb> {
    let (axis, cross) = if along_x { (0, 2) } else { (2, 0) };
    if strip.min[cross] < interior.min[cross] || strip.max[cross] > interior.max[cross] {
        return Vec::new();
    }
    let mut cuts = vec![
        (f32::NEG_INFINITY, interior.min[axis]),
        (interior.max[axis], f32::INFINITY),
    ];
    for b in blockers {
        let across = b.min[cross] < strip.max[cross] && b.max[cross] > strip.min[cross];
        let height = b.min.y < strip.max.y && b.max.y > strip.min.y;
        if across && height {
            cuts.push((b.min[axis], b.max[axis]));
        }
    }
    subtract_spans((strip.min[axis], strip.max[axis]), &cuts)
        .into_iter()
        .filter(|(a, b)| b - a >= KERB_MIN_LENGTH)
        .map(|(a, b)| {
            let mut piece = strip;
            piece.min[axis] = a;
            piece.max[axis] = b;
            piece
        })
        .collect()
}

fn ground_and_paths(b: &mut Builder) {
    // The ground is one big slab; cobbles are thin visual layers on top.
    b.block(v(-24.0, -0.5, -19.0), v(24.0, 0.0, 19.0), Mat::Ground);
    for (lo, hi) in YARD_PAVING {
        b.deco(lo, hi + v(0.0, 0.015, 0.0), Mat::Cobble);
        b.zone(
            SurfaceKind::Cobble,
            lo - v(0.0, 0.1, 0.0),
            hi + v(0.0, 0.3, 0.0),
        );
    }
}

fn outer_walls(b: &mut Builder) {
    // North and west walls are 5 m; the east wall carries the rampart and is
    // taller. The south wall is split by the gate.
    b.wall(v(-20.8, 0.0, -15.8), v(20.8, 5.0, -15.0));
    b.wall(v(-20.8, 0.0, -15.0), v(-20.0, 5.0, 15.0));
    b.wall(v(20.0, 0.0, -15.8), v(20.8, 6.2, 15.8));
    b.wall(v(-20.8, 0.0, 15.0), v(-1.8, 5.0, 15.8));
    b.wall(v(1.8, 0.0, 15.0), v(20.0, 5.0, 15.8));
    // Gate: stone lintel, posts and two closed oak leaves with iron straps.
    b.block(v(-2.2, 3.4, 14.9), v(2.2, 5.0, 15.9), Mat::StoneTrim);
    b.block(v(-2.2, 0.0, 14.85), v(-1.8, 3.4, 15.9), Mat::StoneTrim);
    b.block(v(1.8, 0.0, 14.85), v(2.2, 3.4, 15.9), Mat::StoneTrim);
    b.block(v(-1.8, 0.0, 15.3), v(0.0, 3.4, 15.45), Mat::Oak);
    b.block(v(0.0, 0.0, 15.3), v(1.8, 3.4, 15.45), Mat::Oak);
    for y in [0.5, 1.6, 2.7] {
        b.deco(v(-1.75, y, 15.27), v(1.75, y + 0.1, 15.3), Mat::Iron);
    }
    // Buttresses break up the long faces.
    for x in [-12.0, -4.0, 4.0, 12.0] {
        b.buttress(v(x, 0.0, -15.0), Vec3::Z, 4.2);
    }
    for z in [6.0, 12.0] {
        b.buttress(v(-20.0, 0.0, z), Vec3::X, 4.2);
    }
    for x in [-14.0, -8.0, 8.0, 14.0] {
        b.buttress(v(x, 0.0, 15.0), Vec3::NEG_Z, 4.2);
    }
    for z in [8.0, 12.5] {
        b.buttress(v(20.0, 0.0, z), Vec3::NEG_X, 5.0);
    }
    b.torch(v(-8.0, 2.7, -15.0), Vec3::Z);
    b.torch(v(6.0, 2.7, -15.0), Vec3::Z);
    b.torch(v(-2.6, 2.6, 15.0), Vec3::NEG_Z);
    b.torch(v(2.6, 2.6, 15.0), Vec3::NEG_Z);
    b.torch(v(-20.0, 2.7, 9.0), Vec3::X);
}

fn hideout(b: &mut Builder) {
    // Timber-framed shed in the north-west corner, using the yard walls as
    // its back walls. Door and window face south.
    let (x0, x1, z0, z1, h) = (-20.0, -12.0, -15.0, -9.0, 3.0);
    b.block(v(x1 - 0.2, 0.0, z0), v(x1, h, z1), Mat::Plaster);
    let south = |b: &mut Builder, xa: f32, xb: f32, ya: f32, yb: f32| {
        b.block(v(xa, ya, z1 - 0.2), v(xb, yb, z1), Mat::Plaster);
    };
    south(b, x0, -17.0, 0.0, h);
    south(b, -17.0, -15.8, 2.2, h);
    south(b, -15.8, -14.4, 0.0, h);
    south(b, -14.4, -13.4, 0.0, 1.1);
    south(b, -14.4, -13.4, 1.9, h);
    south(b, -13.4, x1, 0.0, h);
    // Oak frame posts and beams, proud of the plaster.
    for x in [x0 + 0.1, -17.1, -15.7, -14.5, -13.3, x1 - 0.1] {
        b.deco(
            v(x - 0.09, 0.0, z1 - 0.24),
            v(x + 0.09, h, z1 + 0.05),
            Mat::OakDark,
        );
    }
    for z in [z0 + 0.1, -12.0, z1 - 0.1] {
        b.deco(
            v(x1 - 0.24, 0.0, z - 0.09),
            v(x1 + 0.05, h, z + 0.09),
            Mat::OakDark,
        );
    }
    b.deco(
        v(x0, h - 0.18, z1 - 0.25),
        v(x1 + 0.05, h, z1 + 0.06),
        Mat::OakDark,
    );
    b.deco(
        v(x1 - 0.25, h - 0.18, z0),
        v(x1 + 0.06, h, z1),
        Mat::OakDark,
    );
    b.deco(
        v(x0, 0.95, z1 - 0.25),
        v(-17.0, 1.08, z1 + 0.05),
        Mat::OakDark,
    );
    // Window sill with a candle that shows from the yard.
    b.deco(
        v(-14.45, 1.06, z1 - 0.3),
        v(-13.35, 1.12, z1 + 0.1),
        Mat::Oak,
    );
    b.candle(v(-13.9, 1.12, z1 - 0.1));
    // Sloping plank roof, high at the north wall.
    let rise: f32 = 0.7;
    let run = z1 - z0 + 0.7;
    let angle = (rise / run).atan();
    b.deco_rotated(
        v(
            f32::midpoint(x0, x1),
            h + rise * 0.5 + 0.1,
            f32::midpoint(z0, z1) + 0.35,
        ),
        v(
            (x1 - x0) * 0.5 + 0.35,
            0.07,
            (run * run + rise * rise).sqrt() * 0.5,
        ),
        Quat::from_rotation_x(angle),
        Mat::OakDark,
    );
    b.blocker(v(x0, h, z0), v(x1, h + 0.3, z1), Stuff::Wood);
    // Interior: plank floor, table with a candle, bench, chest, straw bed.
    b.deco(v(x0, 0.0, z0), v(x1 - 0.2, 0.02, z1 - 0.2), Mat::Oak);
    b.zone(SurfaceKind::Wood, v(x0, -0.1, z0), v(x1, 0.5, z1));
    let (min, max) = (v(-19.1, 0.0, -13.7), v(-18.1, 0.8, -11.9));
    b.furniture(min, max, lengthwise(min, max), |size| PropKind::Table {
        size,
        seed: 3,
    });
    b.candle(v(-18.6, 0.8, -12.4));
    let (min, max) = (v(-17.75, 0.0, -13.5), v(-17.45, 0.45, -12.1));
    b.furniture(min, max, lengthwise(min, max), |size| PropKind::Bench {
        size,
        back: 0.0,
        seed: 1,
    });
    b.wooden_crate(v(-19.75, 0.0, -10.75), v(-18.85, 0.6, -9.65), true);
    let (min, max) = (v(-14.0, 0.0, -14.95), v(-12.25, 0.3, -13.0));
    b.furniture(min, max, Vec3::Z, |size| PropKind::StrawPallet {
        size,
        seed: 4,
    });
    b.zone(
        SurfaceKind::Straw,
        v(-14.0, 0.2, -14.95),
        v(-12.25, 0.6, -13.0),
    );
}

fn tunnel(b: &mut Builder) {
    // A collapsed cellar passage: 1.1 m of headroom, crouch to pass.
    b.block(v(-7.2, 0.0, -1.6), v(-6.6, 1.6, 1.6), Mat::Limestone);
    b.block(v(-5.4, 0.0, -1.6), v(-4.8, 1.6, 1.6), Mat::Limestone);
    b.block(v(-7.3, 1.1, -1.6), v(-4.7, 1.45, 1.6), Mat::StoneTrim);
    b.block(v(-7.6, 1.45, -0.05), v(-4.4, 1.71, 0.21), Mat::OakDark);
    b.deco(v(-6.6, 0.0, -1.6), v(-5.4, 0.02, 1.6), Mat::StoneTrim);
    b.zone(SurfaceKind::Stone, v(-6.6, -0.1, -1.6), v(-5.4, 0.5, 1.6));
}

/// Crate stack for jumping and mantling. Returns the loot spot on top.
fn crates(b: &mut Builder) -> Vec3 {
    b.wooden_crate(v(2.05, 0.0, -7.45), v(2.95, 0.9, -6.55), false);
    b.wooden_crate(v(3.55, 0.0, -7.65), v(4.45, 0.9, -6.75), true);
    b.wooden_crate(v(3.7, 0.9, -7.5), v(4.3, 1.5, -6.9), false);
    b.wooden_crate(v(4.9, 0.0, -7.6), v(6.1, 1.2, -6.4), false);
    b.wooden_crate(v(5.1, 1.2, -7.4), v(5.9, 2.0, -6.6), true);
    b.zone(SurfaceKind::Wood, v(2.0, 0.7, -7.7), v(6.2, 2.4, -6.3));
    b.candle(v(2.5, 0.9, -7.1));
    b.barrel(v(7.0, 0.0, -7.5));
    b.barrel(v(7.6, 0.0, -6.6));
    v(5.5, 2.0, -7.0)
}

fn rampart(b: &mut Builder) {
    // Raised wall walk along the east wall, reached by a ladder.
    b.block(v(17.6, 0.0, -8.0), v(20.0, 3.75, 4.0), Mat::Limestone);
    b.block(v(17.6, 3.75, -8.0), v(20.0, 4.0, 4.0), Mat::Oak);
    b.deco(v(17.58, 3.62, -8.02), v(17.64, 3.75, 4.02), Mat::OakDark);
    b.zone(SurfaceKind::Wood, v(17.6, 3.8, -8.0), v(20.0, 4.6, 4.0));
    // Railing with a gap at the ladder head.
    for (za, zb) in [(-8.0, -0.6), (0.6, 4.0)] {
        b.block(v(17.62, 4.85, za), v(17.72, 4.95, zb), Mat::OakDark);
        // Air: five posts over 7.4 m, so an arrow drops at the foot.
        b.blocker(v(17.62, 4.0, za), v(17.72, 4.85, zb), Stuff::Air);
        let mut z = za;
        while z <= zb + 1e-3 {
            b.deco(
                v(17.62, 4.0, z - 0.05),
                v(17.72, 4.85, z + 0.05),
                Mat::OakDark,
            );
            z += (zb - za) / 4.0;
        }
    }
    // Ladder against the rampart face, its rails 0.56 m apart along Z.
    let base = v(17.5, 0.0, 0.0);
    let height = 4.9;
    b.model(
        PropKind::Ladder {
            height,
            width: 0.56,
            seed: 2,
        },
        v(17.43, 0.0, 0.0),
        -std::f32::consts::FRAC_PI_2,
    );
    b.ladders.push(LadderSpec {
        volume: Aabb {
            min: v(16.95, 0.0, -0.5),
            max: v(17.6, 5.0, 0.5),
        },
        base,
        height,
    });
    b.torch(v(20.0, 5.4, 2.5), Vec3::NEG_X);
    // A practice candle on a crate at the dark end of the walk.
    b.wooden_crate(v(18.9, 4.0, -6.3), v(19.5, 4.5, -5.7), true);
    b.candle(v(19.2, 4.5, -6.0));
}

/// Straw archery butts along the north wall. Returns the target centres.
fn archery(b: &mut Builder) -> Vec<Vec3> {
    b.deco(v(7.0, 0.0, -14.9), v(16.5, 0.03, -10.5), Mat::Straw);
    b.zone(SurfaceKind::Straw, v(7.0, -0.1, -14.9), v(16.5, 0.5, -10.5));
    let targets = vec![
        b.target(8.5, -12.3),
        b.target(11.5, -12.3),
        b.target(14.5, -12.3),
    ];
    b.block(v(15.2, 0.0, -14.4), v(16.0, 0.35, -13.6), Mat::OakDark);
    targets
}

/// Braziers, the woodpile, a barrel and the trough. Returns the foot of the
/// training dummy, which the interaction code spawns (it can be knocked over).
fn yard_dressing(b: &mut Builder) -> Vec3 {
    b.brazier(v(0.0, 0.0, 4.0));
    b.brazier(v(11.5, 0.0, -1.5));
    b.brazier(v(-12.5, 0.0, 6.0));
    let dummy = v(5.0, 0.0, -12.0);
    // Woodpile against the hideout's east wall.
    let along_z = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for (i, (y, x)) in [
        (0.14, -11.65),
        (0.14, -11.35),
        (0.14, -11.05),
        (0.4, -11.5),
        (0.4, -11.2),
    ]
    .into_iter()
    .enumerate()
    {
        let shift = if i % 2 == 0 { 0.0 } else { 0.08 };
        b.lying_cylinder(v(x, y, -12.0 + shift), 0.13, 2.2, along_z, Mat::OakDark);
    }
    b.blocker(v(-11.8, 0.0, -13.1), v(-10.9, 0.55, -10.9), Stuff::Wood);
    b.barrel(v(-10.6, 0.0, -8.0));
    // Water trough by the gate.
    b.block(v(-6.0, 0.0, 12.2), v(-3.6, 0.7, 13.2), Mat::StoneTrim);
    b.deco(v(-5.85, 0.6, 12.35), v(-3.75, 0.66, 13.05), Mat::Iron);
    dummy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::{CollisionWorld, SKIN};
    use crate::player::motor::{Body, LadderVolume, MoveInput, MoveParams, Stance, step};
    use bevy::math::Vec2;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn fixtures_keep_the_old_places_and_colliders() {
        let bp = practice_yard();
        let colliders = bp.colliders();
        let has = |min: Vec3, max: Vec3| {
            colliders
                .iter()
                .any(|c| c.min.abs_diff_eq(min, 1e-5) && c.max.abs_diff_eq(max, 1e-5))
        };
        for (i, x) in [8.5_f32, 11.5, 14.5].into_iter().enumerate() {
            let (front, half) = (-12.3_f32, 0.35_f32);
            let zc = front - half;
            assert!(bp.layout.targets[i].abs_diff_eq(v(x, 0.95, front + 0.03), 1e-5));
            assert!(has(v(x - 0.6, 0.0, zc - half), v(x + 0.6, 0.7, zc + half)));
            assert!(has(
                v(x - 0.55, 0.7, zc - half),
                v(x + 0.55, 1.4, zc + half)
            ));
        }
        assert!(has(v(-14.0, 0.0, -14.95), v(-12.25, 0.3, -13.0)));
        let kinds: Vec<PropKind> = bp
            .props
            .iter()
            .filter_map(|p| match *p {
                Prop::Model { kind, .. } => Some(kind),
                _ => None,
            })
            .collect();
        let count = |f: fn(&PropKind) -> bool| kinds.iter().filter(|k| f(k)).count();
        assert_eq!(count(|k| matches!(k, PropKind::ArcheryButt { .. })), 3);
        assert_eq!(count(|k| matches!(k, PropKind::StrawPallet { .. })), 1);
        assert_eq!(
            count(|k| matches!(k, PropKind::Ladder { height, .. } if (*height - 4.9).abs() < 1e-6)),
            1
        );
    }

    fn world(bp: &Blueprint) -> CollisionWorld {
        CollisionWorld::new(bp.colliders())
    }

    fn ladders(bp: &Blueprint) -> Vec<LadderVolume> {
        bp.ladders
            .iter()
            .map(|l| LadderVolume { bounds: l.volume })
            .collect()
    }

    /// Yaw (radians) that faces from `from` towards `to` on the ground plane.
    fn yaw_towards(from: Vec3, to: Vec3) -> f32 {
        let d = to - from;
        (-d.x).atan2(-d.z)
    }

    fn walk(
        bp: &Blueprint,
        start: Vec3,
        input: MoveInput,
        seconds: f32,
        stop: impl Fn(&Body) -> bool,
    ) -> Body {
        let w = world(bp);
        let l = ladders(bp);
        let p = MoveParams::default();
        let mut body = Body::at(start);
        let steps = (seconds / DT) as usize;
        for i in 0..steps {
            let mut this = input;
            // Jump only on the very first step of the run.
            this.jump = input.jump && i == 2;
            step(&mut body, &this, &w, &l, &p, DT);
            if stop(&body) {
                break;
            }
        }
        body
    }

    #[test]
    fn surface_codes_and_lights_are_distinct() {
        let codes: Vec<u8> = [
            SurfaceKind::Earth,
            SurfaceKind::Cobble,
            SurfaceKind::Wood,
            SurfaceKind::Straw,
            SurfaceKind::Stone,
            SurfaceKind::Grass,
            SurfaceKind::Carpet,
            SurfaceKind::Gravel,
        ]
        .iter()
        .map(|s| s.code())
        .collect();
        assert_eq!(codes, vec![0, 1, 2, 3, 4, 5, 6, 7]);
        for kind in [LightKind::Candle, LightKind::Torch, LightKind::Brazier] {
            assert!((kind.range() - kind.radius() * 2.0).abs() < f32::EPSILON);
            assert!(kind.color()[0] >= kind.color()[1] && kind.color()[1] >= kind.color()[2]);
        }
        assert!(LightKind::Candle.lumens() < LightKind::Torch.lumens());
        assert!(LightKind::Torch.lumens() < LightKind::Brazier.lumens());
        assert!((LightKind::Candle.intensity() - 0.35).abs() < f32::EPSILON);
        assert!((LightKind::Torch.intensity() - 0.8).abs() < f32::EPSILON);
        assert!((LightKind::Brazier.intensity() - 1.0).abs() < f32::EPSILON);
        assert!((LightKind::Candle.radius() - 3.0).abs() < f32::EPSILON);
        assert!((LightKind::Torch.radius() - 7.0).abs() < f32::EPSILON);
        assert!((LightKind::Brazier.radius() - 9.0).abs() < f32::EPSILON);
        assert!((LightKind::Candle.flame_size() - 0.018).abs() < f32::EPSILON);
        assert!((LightKind::Torch.flame_size() - 0.07).abs() < f32::EPSILON);
        assert!((LightKind::Brazier.flame_size() - 0.16).abs() < f32::EPSILON);
    }

    #[test]
    fn layout_has_the_tutorial_points_of_interest() {
        let bp = practice_yard();
        let l = &bp.layout;
        assert_eq!(l.name, "Old Benedikt's Practice Yard");
        assert_eq!(l.targets.len(), 3);
        assert_eq!(l.spots.len(), 7);
        assert_eq!(l.spot("lucky_spoon"), Some(v(-4.8, 0.7, 12.4)));
        assert_eq!(l.spot("teapot"), None);
        assert_eq!(l.patrol.len(), 2);
        assert_eq!(l.gate_patrol.len(), 2);
        assert_eq!(l.dummy, v(5.0, 0.0, -12.0));
        assert_eq!(bp.doors.len(), 1);
        assert_eq!(bp.doors[0].id, "shed");
        assert!(l.interior.contains(l.spawn));
        let size = l.interior.max - l.interior.min;
        assert!((size.x - 40.0).abs() < 1e-3 && (size.z - 30.0).abs() < 1e-3);
        assert!(l.interior.contains_xz(l.exit.center()));
        // A handful of each light kind; light ids are unique and start at 1.
        let ids: Vec<u32> = bp.lights.iter().map(|s| s.id).collect();
        assert_eq!(ids, (1..=bp.lights.len() as u32).collect::<Vec<_>>());
        let count = |k| bp.lights.iter().filter(|s| s.kind == k).count();
        assert_eq!(count(LightKind::Candle), 4);
        assert_eq!(count(LightKind::Torch), 6);
        assert_eq!(count(LightKind::Brazier), 3);
    }

    #[test]
    fn every_torch_sits_in_its_bracket() {
        use crate::models::props::TORCH_SOCKET;
        let bp = practice_yard();
        let torches: Vec<Vec3> = bp
            .props
            .iter()
            .filter_map(|p| match p {
                Prop::Model {
                    kind: PropKind::Torch { .. },
                    at,
                    ..
                } => Some(*at),
                _ => None,
            })
            .collect();
        assert_eq!(torches.len(), 6);
        for at in torches {
            let flame = bp
                .lights
                .iter()
                .find(|l| l.kind == LightKind::Torch && l.position.distance(at) < 0.2)
                .unwrap();
            assert!((flame.position - at).abs_diff_eq(v(0.0, TORCH_FLAME_DROP, 0.0), 1e-5));
            let (low, high) = (at.y + TORCH_SOCKET[0], at.y + TORCH_SOCKET[1]);
            // An iron arm reaches the handle's axis, overlaps the socket and
            // starts at a wall.
            let held = bp.solids.iter().any(|s| {
                let b = s.aabb();
                s.mat == Mat::Iron
                    && !s.collide
                    && b.min.x - 1e-4 <= at.x
                    && at.x <= b.max.x + 1e-4
                    && b.min.z - 1e-4 <= at.z
                    && at.z <= b.max.z + 1e-4
                    && low - 1e-4 <= b.min.y
                    && b.max.y <= high + 1e-4
                    && bp.solids.iter().any(|w| {
                        let c = w.aabb();
                        w.collide
                            && (c.min - 1e-4).cmple(b.max).all()
                            && b.min.cmple(c.max + 1e-4).all()
                    })
            });
            assert!(held, "no bracket at the socket of the torch at {at}");
        }
    }

    #[test]
    fn spans_lose_what_cuts_cover_and_keep_what_cuts_only_touch() {
        assert_eq!(subtract_spans((0.0, 4.0), &[]), vec![(0.0, 4.0)]);
        assert_eq!(
            subtract_spans((0.0, 4.0), &[(3.0, 3.5), (1.0, 2.0)]),
            vec![(0.0, 1.0), (2.0, 3.0), (3.5, 4.0)]
        );
        // Overlapping cuts and cuts past the ends.
        assert_eq!(
            subtract_spans(
                (0.0, 4.0),
                &[(-1.0, 0.5), (1.0, 2.5), (2.0, 3.0), (3.9, 9.0)]
            ),
            vec![(0.5, 1.0), (3.0, 3.9)]
        );
        // Touching cuts change nothing; a full cut leaves nothing.
        assert_eq!(
            subtract_spans((0.0, 4.0), &[(-2.0, 0.0), (4.0, 5.0)]),
            vec![(0.0, 4.0)]
        );
        assert_eq!(subtract_spans((0.0, 4.0), &[(-1.0, 5.0)]), []);
    }

    fn rect(x0: f32, z0: f32, x1: f32, z1: f32) -> Aabb {
        Aabb {
            min: v(x0, 0.0, z0),
            max: v(x1, 0.0, z1),
        }
    }

    fn overlap(a: &Aabb, b: &Aabb) -> f32 {
        let d = a.max.min(b.max) - a.min.max(b.min);
        d.x.max(0.0) * d.z.max(0.0)
    }

    const OPEN: Aabb = Aabb {
        min: v(-50.0, 0.0, -50.0),
        max: v(50.0, 6.0, 50.0),
    };

    #[test]
    fn a_lone_path_gets_a_closed_kerb_ring() {
        let w = KERB_WIDTH;
        let kerbs = kerb_strips(&[rect(0.0, 0.0, 4.0, 2.0)], &[], OPEN);
        assert_eq!(kerbs.len(), 4);
        let area: f32 = kerbs.iter().map(|k| overlap(k, k)).sum();
        let ring = (4.0 + 2.0 * w) * (2.0 + 2.0 * w) - 8.0;
        assert!((area - ring).abs() < 1e-4, "{area} {ring}");
        for (i, a) in kerbs.iter().enumerate() {
            assert!((a.min.y).abs() < 1e-6 && (a.max.y - KERB_HEIGHT).abs() < 1e-6);
            assert!(overlap(a, &rect(0.0, 0.0, 4.0, 2.0)) < 1e-6);
            for b in &kerbs[i + 1..] {
                assert!(overlap(a, b) < 1e-6, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn kerbs_stop_at_joined_paths_walls_and_the_yard_edge() {
        let w = KERB_WIDTH;
        // Two paths that share the edge x = 4 from z = 0 to 2.
        let paths = [rect(0.0, 0.0, 4.0, 2.0), rect(4.0, -1.0, 6.0, 3.0)];
        let kerbs = kerb_strips(&paths, &[], OPEN);
        let shared = Aabb {
            min: v(4.0 - w, 0.0, 0.0),
            max: v(4.0 + w, KERB_HEIGHT, 2.0),
        };
        for k in &kerbs {
            assert!(overlap(k, &shared) < 1e-6, "{k:?}");
            for p in &paths {
                assert!(overlap(k, p) < 1e-6, "{k:?}");
            }
        }
        // A wall along the south side takes that kerb away.
        let wall = Aabb {
            min: v(-1.0, 0.0, -1.0),
            max: v(5.0, 3.0, 0.0),
        };
        let walled = kerb_strips(&[rect(0.0, 0.0, 4.0, 2.0)], &[wall], OPEN);
        assert_eq!(walled.len(), 3);
        assert!(walled.iter().all(|k| overlap(k, &wall) < 1e-6));
        // A box above the kerb height (a lintel) does not.
        let lintel = Aabb {
            min: v(-1.0, 2.0, -1.0),
            max: v(5.0, 3.0, 0.0),
        };
        assert_eq!(
            kerb_strips(&[rect(0.0, 0.0, 4.0, 2.0)], &[lintel], OPEN).len(),
            4
        );
        // At the edge of the yard, and where too little is left, no kerb.
        let yard = Aabb {
            min: v(-10.0, 0.0, -10.0),
            max: v(10.0, 6.0, 2.0),
        };
        let edged = kerb_strips(&[rect(0.0, 0.0, 4.0, 2.0)], &[], yard);
        assert_eq!(edged.len(), 3);
        assert!(edged.iter().all(|k| k.max.z <= 2.0 + 1e-6));
        let post = Aabb {
            min: v(0.0, 0.0, -1.0),
            max: v(4.0 - KERB_MIN_LENGTH * 0.5, 1.0, 0.0),
        };
        let cut = kerb_strips(&[rect(0.0, 0.0, 4.0, 2.0)], &[post], OPEN);
        assert_eq!(cut.len(), 4);
        assert!(cut.iter().all(|k| overlap(k, &post) < 1e-6));
        let tiny = kerb_strips(&[rect(0.0, 0.0, 0.1, 2.0)], &[], OPEN);
        assert_eq!(tiny.len(), 4);
        let short = kerb_strips(&[rect(0.0, 0.0, 4.0, 0.1)], &[], OPEN);
        assert_eq!(short.len(), 2, "the 0.1 m ends are left out");
    }

    #[test]
    fn the_yard_paths_are_edged_with_kerb_stones_that_change_no_rule() {
        let bp = practice_yard();
        let kerbs: Vec<&Solid> = bp
            .solids
            .iter()
            .filter(|s| {
                let b = s.aabb();
                s.mat == Mat::StoneTrim
                    && b.min.y.abs() < 1e-6
                    && (b.max.y - KERB_HEIGHT).abs() < 1e-6
            })
            .collect();
        assert!((8..=40).contains(&kerbs.len()), "{}", kerbs.len());
        // Only the kerbs are fine detail, so `low` draws what it drew before.
        let fine = bp.solids.iter().filter(|s| s.fine_detail).count();
        assert_eq!(fine, kerbs.len());
        let paving: Vec<Aabb> = YARD_PAVING
            .iter()
            .map(|(lo, hi)| Aabb { min: *lo, max: *hi })
            .collect();
        for k in &kerbs {
            // Looks only: no collider, and a step on it sounds like the
            // ground beside the path, not like the cobbles.
            assert!(!k.collide && k.casts_shadow && k.fine_detail);
            assert_ne!(surface_at(&bp.zones, k.center), SurfaceKind::Cobble);
            let b = k.aabb();
            assert!(YARD_INTERIOR.contains_xz(b.min) && YARD_INTERIOR.contains_xz(b.max));
            // A box keeps its corners only to float rounding (centre and
            // half size), hence the small allowance.
            for p in &paving {
                assert!(overlap(&b, p) < 1e-4, "{b:?} on {p:?}");
            }
            for c in bp.colliders() {
                if c.max.y > 0.0 && c.min.y < KERB_HEIGHT {
                    assert!(overlap(&b, &c) < 1e-4, "{b:?} in {c:?}");
                }
            }
        }
        // Every edge point of a path that faces open lawn has a kerb.
        let open = |p: Vec3| {
            YARD_INTERIOR.contains_xz(p)
                && !paving.iter().any(|q| q.contains_xz(p))
                && !bp.solids.iter().any(|s| {
                    let b = s.aabb();
                    !kerbs.iter().any(|k| std::ptr::eq(*k, s))
                        && b.max.y > 0.0
                        && b.min.y < KERB_HEIGHT
                        && b.contains_xz(p)
                })
                && !bp.blockers.iter().any(|b| b.aabb.contains_xz(p))
                && !bp.trunks().any(|t| t.contains_xz(p))
        };
        let mut checked = 0;
        for p in &paving {
            let edges = [
                (
                    p.min,
                    v(1.0, 0.0, 0.0),
                    p.max.x - p.min.x,
                    v(0.0, 0.0, -1.0),
                ),
                (
                    v(p.min.x, 0.0, p.max.z),
                    v(1.0, 0.0, 0.0),
                    p.max.x - p.min.x,
                    v(0.0, 0.0, 1.0),
                ),
                (
                    p.min,
                    v(0.0, 0.0, 1.0),
                    p.max.z - p.min.z,
                    v(-1.0, 0.0, 0.0),
                ),
                (
                    v(p.max.x, 0.0, p.min.z),
                    v(0.0, 0.0, 1.0),
                    p.max.z - p.min.z,
                    v(1.0, 0.0, 0.0),
                ),
            ];
            for (start, along, length, out) in edges {
                let steps = (length / 0.25) as i32;
                for i in 1..steps {
                    let probe = start + along * (i as f32 * 0.25) + out * (KERB_WIDTH * 0.5);
                    // Leave out points near a cut, where a short piece may end.
                    let near_cut = |q: Vec3| !open(q);
                    if !open(probe)
                        || near_cut(probe + along * 0.3)
                        || near_cut(probe - along * 0.3)
                    {
                        continue;
                    }
                    checked += 1;
                    assert!(
                        kerbs.iter().any(|k| k.aabb().contains_xz(probe)),
                        "no kerb at {probe}"
                    );
                }
            }
        }
        assert!(checked > 100, "{checked}");
    }

    #[test]
    fn torch_arms_cast_no_shadow_and_every_other_box_does() {
        let bp = practice_yard();
        let torches: Vec<Vec3> = bp
            .lights
            .iter()
            .filter(|l| l.kind == LightKind::Torch)
            .map(|l| l.position)
            .collect();
        let near_a_torch = |s: &Solid| {
            let b = s.aabb();
            torches
                .iter()
                .any(|t| t.clamp(b.min, b.max).distance(*t) < 0.5)
        };
        let mut arms = 0;
        for s in &bp.solids {
            if s.mat == Mat::Iron && near_a_torch(s) {
                assert!(!s.casts_shadow, "{s:?}");
                arms += 1;
            } else {
                assert!(s.casts_shadow, "{s:?}");
            }
        }
        assert_eq!(arms, torches.len());
    }

    #[test]
    fn colliding_boxes_are_axis_aligned_and_non_degenerate() {
        let bp = practice_yard();
        for s in bp.solids.iter().filter(|s| s.collide) {
            assert_eq!(s.rotation, Quat::IDENTITY);
        }
        for s in &bp.solids {
            assert!(s.half.min_element() > 0.0, "{s:?}");
        }
        for a in bp.colliders() {
            assert!((a.max - a.min).min_element() > 0.0, "{a:?}");
        }
    }

    #[test]
    fn surfaces_match_the_floors() {
        let bp = practice_yard();
        assert_eq!(bp.surface_at(v(0.0, 0.0, 12.0)), SurfaceKind::Cobble);
        assert_eq!(bp.surface_at(v(-16.0, 0.0, -11.0)), SurfaceKind::Wood);
        assert_eq!(bp.surface_at(v(-13.0, 0.3, -14.0)), SurfaceKind::Straw);
        assert_eq!(bp.surface_at(v(-6.0, 0.0, 0.0)), SurfaceKind::Stone);
        assert_eq!(bp.surface_at(v(10.0, 0.0, -11.0)), SurfaceKind::Straw);
        assert_eq!(bp.surface_at(v(19.0, 4.0, -2.0)), SurfaceKind::Wood);
        assert_eq!(bp.surface_at(v(5.5, 2.0, -7.0)), SurfaceKind::Wood);
        assert_eq!(bp.surface_at(v(12.0, 0.0, 8.0)), SurfaceKind::Earth);
        assert_eq!(surface_at(&[], Vec3::ZERO), SurfaceKind::Earth);
    }

    #[test]
    fn spawn_loot_and_patrol_points_are_clear_of_colliders() {
        let bp = practice_yard();
        let w = world(&bp);
        let p = MoveParams::default();
        let standing = p.capsule(Stance::Standing);
        let lift = Vec3::Y * (SKIN * 4.0);
        assert!(!w.overlaps(bp.layout.spawn + lift, standing));
        let routes = bp.layout.patrol.iter().chain(bp.layout.gate_patrol.iter());
        for point in routes.chain(std::iter::once(&bp.layout.dummy)) {
            assert!(!w.overlaps(*point + lift, standing), "blocked at {point}");
        }
        for (name, p) in &bp.layout.spots {
            let inside = w.boxes.iter().any(|b| b.contains(*p + Vec3::Y * 0.02));
            assert!(!inside, "{name} is buried at {p}");
            assert!(bp.layout.interior.contains_xz(*p), "{name}");
        }
    }

    /// Horizontal distance from `p` to the segment `a`..`b`.
    fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
        let flat = Vec3::new(1.0, 0.0, 1.0);
        let (ab, ap) = ((b - a) * flat, (p - a) * flat);
        let t = (ap.dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (ap - ab * t).length()
    }

    #[test]
    fn the_yard_grows_trees_and_bushes_out_of_the_way() {
        let bp = practice_yard();
        assert_eq!(bp.plants, plants(MissionId::Tutorial));
        let trunks: Vec<Aabb> = bp.trunks().collect();
        assert_eq!(trunks.len(), 2);
        let colliders = bp.colliders();
        for t in &trunks {
            assert!(colliders.contains(t), "{t:?} does not collide");
        }
        let others: Vec<&Aabb> = colliders
            .iter()
            .filter(|b| !trunks.contains(b) && b.max.y > 0.05)
            .collect();
        let near = |p: &Plant, by: f32| {
            let f = p.footprint();
            Aabb {
                min: crate::bridge::vec3(f.min) - v(by, 0.0, by),
                max: crate::bridge::vec3(f.max) + v(by, 0.0, by),
            }
        };
        let l = &bp.layout;
        let points: Vec<Vec3> = l
            .spots
            .iter()
            .map(|(_, p)| *p)
            .chain(l.patrol.iter().copied())
            .chain(l.gate_patrol.iter().copied())
            .chain(l.targets.iter().copied())
            .chain([l.spawn, l.dummy])
            .collect();
        for plant in &bp.plants {
            let foot = near(plant, 0.0);
            for b in &others {
                let hit = b.min.cmplt(foot.max).all() && b.max.cmpgt(foot.min).all();
                assert!(!hit, "{plant:?} runs into {b:?}");
            }
            let room = near(plant, 1.0);
            for p in &points {
                assert!(!room.contains_xz(*p), "{plant:?} is in the way at {p}");
            }
            assert!(
                !room.contains_xz(l.exit.center()),
                "{plant:?} blocks the exit"
            );
            assert!(l.interior.contains_xz(foot.min) && l.interior.contains_xz(foot.max));
            for d in &bp.doors {
                let swing = d.bounds(1.0);
                assert!(!room.contains_xz(swing.center()), "{plant:?} by the door");
            }
        }
        // Trunks stay off both beats; a bush waits near the gate guard.
        for route in [&l.patrol, &l.gate_patrol] {
            for plant in bp.plants.iter().filter(|p| p.trunk().is_some()) {
                let pos = crate::bridge::vec3(plant.pos);
                for i in 0..route.len() {
                    let gap = to_segment(pos, route[i], route[(i + 1) % route.len()]);
                    assert!(gap > 1.3, "{plant:?} on a beat");
                }
            }
        }
        let hide = bp
            .plants
            .iter()
            .filter(|p| p.cover().is_some())
            .map(|p| {
                to_segment(
                    crate::bridge::vec3(p.pos),
                    l.gate_patrol[0],
                    l.gate_patrol[1],
                )
            })
            .fold(f32::INFINITY, f32::min);
        assert!(hide < 5.0, "nearest bush is {hide} m from the gate beat");
        assert!(
            (to_segment(v(1.0, 9.0, 1.0), v(0.0, 0.0, 0.0), v(4.0, 0.0, 0.0)) - 1.0).abs() < 1e-6
        );
        assert!((to_segment(v(-3.0, 0.0, 4.0), Vec3::ZERO, Vec3::ZERO) - 5.0).abs() < 1e-6);
    }

    #[test]
    fn no_light_sits_inside_a_collider() {
        let bp = practice_yard();
        let boxes = bp.colliders();
        for l in &bp.lights {
            let inside = boxes.iter().find(|b| b.contains(l.position));
            assert_eq!(inside, None, "light {} at {}", l.id, l.position);
        }
    }

    #[test]
    fn door_swings_about_its_hinge() {
        let door = DoorSpec {
            id: "d".to_string(),
            hinge: Vec3::ZERO,
            width: 1.0,
            height: 2.0,
            thickness: 0.1,
            open_angle: std::f32::consts::FRAC_PI_2,
        };
        let closed = door.bounds(0.0);
        assert!(
            closed.min.abs_diff_eq(v(0.0, 0.0, -0.05), 1e-5),
            "{closed:?}"
        );
        assert!(
            closed.max.abs_diff_eq(v(1.0, 2.0, 0.05), 1e-5),
            "{closed:?}"
        );
        // Fully open, the free edge points along +Z.
        let open = door.bounds(1.0);
        assert!(open.min.abs_diff_eq(v(-0.05, 0.0, 0.0), 1e-5), "{open:?}");
        assert!(open.max.abs_diff_eq(v(0.05, 2.0, 1.0), 1e-5), "{open:?}");
        assert!(door.center(1.0).abs_diff_eq(v(0.0, 1.0, 0.5), 1e-5));
        // Fractions outside 0..=1 are clamped.
        assert_eq!(door.bounds(2.0), open);
        assert_eq!(door.rotation(-1.0), Quat::IDENTITY);
    }

    #[test]
    fn the_shed_door_fills_its_opening_when_closed() {
        let bp = practice_yard();
        let d = &bp.doors[0];
        let closed = d.bounds(0.0);
        assert!((closed.min.x + 17.0).abs() < 1e-4);
        assert!((closed.max.x + 15.8).abs() < 1e-4);
        let w = CollisionWorld::new(bp.colliders());
        // The open leaf stays clear of the hut wall.
        let open = d.bounds(1.0);
        let hits = w.boxes.iter().filter(|b| {
            b.min.cmplt(open.max).all() && b.max.cmpgt(open.min).all() && b.max.y > 0.1
        });
        assert_eq!(hits.count(), 0, "{open:?}");
    }

    #[test]
    fn patrol_route_segments_are_walkable() {
        let bp = practice_yard();
        let w = world(&bp);
        let guard = MoveParams::default().capsule(Stance::Standing);
        let route = &bp.layout.patrol;
        for i in 0..route.len() {
            let a = route[i];
            let b = route[(i + 1) % route.len()];
            for s in 0..=40 {
                let p = a.lerp(b, s as f32 / 40.0) + Vec3::Y * 0.01;
                assert!(!w.overlaps(p, guard), "segment {i} blocked at {p}");
            }
        }
    }

    #[test]
    fn walls_keep_the_player_inside() {
        let bp = practice_yard();
        let start = v(0.0, 0.0, 0.0);
        for yaw_deg in [0.0_f32, 90.0, 180.0, 270.0, 45.0, 225.0] {
            let input = MoveInput {
                axis: Vec2::Y,
                yaw: yaw_deg.to_radians(),
                sprint: true,
                ..MoveInput::default()
            };
            let body = walk(&bp, start, input, 12.0, |_| false);
            assert!(
                bp.layout.interior.contains_xz(body.position),
                "escaped at {}",
                body.position
            );
        }
    }

    #[test]
    fn the_tunnel_needs_a_crouch() {
        let bp = practice_yard();
        let start = v(-6.0, 0.0, 3.0);
        let north = MoveInput {
            axis: Vec2::Y,
            ..MoveInput::default()
        };
        let standing = walk(&bp, start, north, 4.0, |_| false);
        assert!(
            standing.position.z > 1.6,
            "walked in standing: {}",
            standing.position
        );
        let crouched = MoveInput {
            crouch: true,
            ..north
        };
        let sneaking = walk(&bp, start, crouched, 5.0, |b| b.position.z < -2.5);
        assert!(sneaking.position.z < -2.5, "stuck at {}", sneaking.position);
        assert_eq!(sneaking.stance, Stance::Crouching);
    }

    #[test]
    fn the_crate_stack_can_be_mantled() {
        let bp = practice_yard();
        // Right in front of the 1.5 m stack, facing north.
        let start = v(4.0, 0.0, -6.4);
        let input = MoveInput {
            axis: Vec2::Y,
            jump: true,
            ..MoveInput::default()
        };
        let body = walk(&bp, start, input, 2.0, |b| b.grounded && b.position.y > 1.4);
        assert!((body.position.y - 1.5).abs() < 0.05, "{}", body.position);
    }

    #[test]
    fn the_low_crate_can_be_jumped_onto() {
        let bp = practice_yard();
        let start = v(2.5, 0.0, -5.6);
        let input = MoveInput {
            axis: Vec2::Y,
            jump: true,
            ..MoveInput::default()
        };
        let body = walk(&bp, start, input, 2.0, |b| b.grounded && b.position.y > 0.8);
        assert!((body.position.y - 0.9).abs() < 0.05, "{}", body.position);
    }

    #[test]
    fn the_ladder_reaches_the_rampart() {
        let bp = practice_yard();
        let start = v(16.6, 0.0, 0.0);
        let east = MoveInput {
            axis: Vec2::Y,
            yaw: -std::f32::consts::FRAC_PI_2,
            ..MoveInput::default()
        };
        // BUG-007: stepping off the top does not throw him up.
        let peak = std::cell::Cell::new(f32::MIN);
        let body = walk(&bp, start, east, 8.0, |b| {
            peak.set(peak.get().max(b.position.y));
            b.grounded && b.position.y > 3.9 && b.position.x > 18.0
        });
        assert!((body.position.y - 4.0).abs() < 0.05, "{}", body.position);
        assert!(body.position.x > 18.0);
        assert!(peak.get() < 4.2, "rose to {}", peak.get());
    }

    #[test]
    fn the_hideout_door_lets_the_player_out() {
        let bp = practice_yard();
        let input = MoveInput {
            axis: Vec2::Y,
            yaw: bp.layout.spawn_yaw,
            ..MoveInput::default()
        };
        let body = walk(&bp, bp.layout.spawn, input, 6.0, |b| b.position.z > -8.0);
        assert!(body.position.z > -8.0, "stuck at {}", body.position);
    }

    #[test]
    fn yaw_helper_matches_motor_convention() {
        let yaw = yaw_towards(Vec3::ZERO, v(1.0, 0.0, 0.0));
        let f = crate::player::motor::forward_from_yaw(yaw);
        assert!(f.abs_diff_eq(Vec3::X, 1e-6));
    }
}
