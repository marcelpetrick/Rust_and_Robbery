// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-free description of a built mission level.
//!
//! [`MissionScene`] is what [`super::convert::build_scene`] makes from a
//! `rr_core` layout: textured boxes, round props, lights, ladders, floor
//! zones, doors and the spawn markers. The spawner in the parent module only
//! turns it into entities, so the tests can check the geometry directly.

use super::look::Look;
use super::roof::Seam;
use super::wear::Weathering;
use crate::collision::Aabb;
use crate::level::blueprint::{LevelLayout, LightKind, Stuff, SurfaceKind, ZoneSpec};
use crate::models::PropKind;
use crate::models::fixtures::Fabric;
use bevy::math::{Quat, Vec3};
use rr_core::campaign::layout::{AnimalDef, DoorAccess, GuardDef, ItemDef};

/// Shorthand for a vector.
pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A box from two corners, in any order.
pub fn aabb(a: Vec3, b: Vec3) -> Aabb {
    Aabb {
        min: a.min(b),
        max: a.max(b),
    }
}

/// Tolerance for comparing authored coordinates.
pub const EPS: f32 = 1e-3;

/// True when the boxes share volume (touching is not enough).
pub fn overlaps(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x - EPS
        && b.min.x < a.max.x - EPS
        && a.min.y < b.max.y - EPS
        && b.min.y < a.max.y - EPS
        && a.min.z < b.max.z - EPS
        && b.min.z < a.max.z - EPS
}

/// True when the footprints share area.
pub fn overlaps_xz(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x - EPS
        && b.min.x < a.max.x - EPS
        && a.min.z < b.max.z - EPS
        && b.min.z < a.max.z - EPS
}

/// True when the footprints overlap or touch.
pub fn touches_xz(a: &Aabb, b: &Aabb) -> bool {
    a.min.x <= b.max.x + EPS
        && b.min.x <= a.max.x + EPS
        && a.min.z <= b.max.z + EPS
        && b.min.z <= a.max.z + EPS
}

/// `a` minus `cut`: at most six boxes that fill `a` outside `cut`.
pub fn subtract(a: Aabb, cut: &Aabb) -> Vec<Aabb> {
    if !overlaps(&a, cut) {
        return vec![a];
    }
    let mut out = Vec::new();
    let mut rest = a;
    // Below and above.
    if cut.min.y > rest.min.y + EPS {
        out.push(Aabb {
            min: rest.min,
            max: v(rest.max.x, cut.min.y, rest.max.z),
        });
        rest.min.y = cut.min.y;
    }
    if cut.max.y < rest.max.y - EPS {
        out.push(Aabb {
            min: v(rest.min.x, cut.max.y, rest.min.z),
            max: rest.max,
        });
        rest.max.y = cut.max.y;
    }
    // West and east.
    if cut.min.x > rest.min.x + EPS {
        out.push(Aabb {
            min: rest.min,
            max: v(cut.min.x, rest.max.y, rest.max.z),
        });
        rest.min.x = cut.min.x;
    }
    if cut.max.x < rest.max.x - EPS {
        out.push(Aabb {
            min: v(cut.max.x, rest.min.y, rest.min.z),
            max: rest.max,
        });
        rest.max.x = cut.max.x;
    }
    // North and south.
    if cut.min.z > rest.min.z + EPS {
        out.push(Aabb {
            min: rest.min,
            max: v(rest.max.x, rest.max.y, cut.min.z),
        });
    }
    if cut.max.z < rest.max.z - EPS {
        out.push(Aabb {
            min: v(rest.min.x, rest.min.y, cut.max.z),
            max: rest.max,
        });
    }
    out
}

/// `a` minus every box of `cuts`.
pub fn subtract_all(a: Aabb, cuts: &[Aabb]) -> Vec<Aabb> {
    cuts.iter().fold(vec![a], |parts, cut| {
        parts.into_iter().flat_map(|p| subtract(p, cut)).collect()
    })
}

/// A textured box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneBox {
    /// Centre in world space.
    pub center: Vec3,
    /// Half size along each local axis.
    pub half: Vec3,
    /// Rotation about the centre; colliding boxes are never rotated.
    pub rotation: Quat,
    /// Surface, or `None` for an invisible blocker.
    pub look: Option<Look>,
    /// Blocks the player.
    pub collide: bool,
    /// What the box is made of: its look's, or for an invisible blocker
    /// what is drawn in it (D10 of plan v0.10.0).
    pub stuff: Stuff,
    /// Casts shadows; false for the fittings of a lamp (see
    /// [`Builder::fittings`]).
    pub casts_shadow: bool,
}

impl SceneBox {
    /// World bounds (exact only for unrotated boxes).
    pub fn aabb(&self) -> Aabb {
        Aabb::from_center(self.center, self.half)
    }
}

/// A round or custom-shaped prop. None of them collide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SceneProp {
    /// An upright cylinder before rotation.
    Cylinder {
        /// Centre.
        center: Vec3,
        /// Radius.
        radius: f32,
        /// Full height.
        height: f32,
        /// Rotation about the centre.
        rotation: Quat,
        /// Surface.
        look: Look,
        /// Casts shadows; false for the fittings of a lamp.
        casts_shadow: bool,
    },
    /// A sphere stretched by `scale`.
    Ball {
        /// Centre.
        center: Vec3,
        /// Radius before scaling.
        radius: f32,
        /// Per-axis stretch.
        scale: Vec3,
        /// Surface.
        look: Look,
    },
    /// The visible flame of a light.
    Flame {
        /// Id of the light it belongs to.
        light_id: u32,
        /// Kind of the light, for the shape of the flame.
        kind: LightKind,
        /// Centre.
        center: Vec3,
        /// Radius before stretching.
        radius: f32,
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
    /// Cloth coloured by a level look, placed like a model.
    Fabric {
        /// Which piece of cloth.
        fabric: Fabric,
        /// Origin of the cloth.
        at: Vec3,
        /// Turn about +Y in radians.
        yaw: f32,
        /// Surface.
        look: Look,
    },
    /// A gable: a triangular prism with its base on `base`.
    Gable {
        /// Centre of the base rectangle.
        base: Vec3,
        /// The ridge runs along X (else along Z).
        along_x: bool,
        /// Half length along the ridge.
        half_length: f32,
        /// Half width across the ridge at the base.
        half_width: f32,
        /// Height of the ridge above the base.
        height: f32,
        /// Surface.
        look: Look,
    },
}

/// A light of the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLight {
    /// Stable id from the layout.
    pub id: u32,
    /// Kind, for colour, brightness and flame size.
    pub kind: LightKind,
    /// Where the light shines from: the flame centre, or the mouth of a
    /// hearth whose fire burns deeper (see `Builder::light_with_flame`).
    pub position: Vec3,
    /// Gameplay reach in metres.
    pub radius: f32,
    /// Relative gameplay brightness.
    pub intensity: f32,
}

/// A door leaf model standing at `at`, turned by `yaw` about +Y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLeaf {
    /// The leaf model.
    pub kind: PropKind,
    /// Origin of the model: the middle of the leaf's foot.
    pub at: Vec3,
    /// Turn about +Y in radians.
    pub yaw: f32,
}

/// A door of the level.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneDoor {
    /// Piece id from the layout.
    pub id: &'static str,
    /// How it can be passed.
    pub access: DoorAccess,
    /// Standing open (unlocked doors) or closed.
    pub open: bool,
    /// The opening in the wall.
    pub opening: Aabb,
    /// Collision box of the closed leaves; `None` when open.
    pub blocker: Option<Aabb>,
    /// Visible leaves (none for an archway).
    pub leaves: Vec<SceneLeaf>,
}

/// A window of the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneWindow {
    /// Piece id from the layout.
    pub id: &'static str,
    /// The opening in the wall.
    pub opening: Aabb,
}

/// Everything needed to spawn a mission level.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionScene {
    /// Textured boxes and invisible blockers.
    pub boxes: Vec<SceneBox>,
    /// Props that never collide.
    pub props: Vec<SceneProp>,
    /// Lights.
    pub lights: Vec<SceneLight>,
    /// Climbable volumes.
    pub ladders: Vec<Aabb>,
    /// Floor zones; later zones win.
    pub zones: Vec<ZoneSpec>,
    /// Doors.
    pub doors: Vec<SceneDoor>,
    /// Windows.
    pub windows: Vec<SceneWindow>,
    /// Item spawns.
    pub items: Vec<ItemDef>,
    /// Guard spawns and routes.
    pub guards: Vec<GuardDef>,
    /// Animal spawns.
    pub animals: Vec<AnimalDef>,
    /// Reaching this box ends the mission.
    pub extraction: Aabb,
    /// Points of interest for the rest of the game.
    pub layout: LevelLayout,
    /// Signs of age on the walls; drawn only (WISH-089).
    pub wear: Weathering,
    /// Rolled seams of the lead roofs; drawn only.
    pub seams: Vec<Seam>,
}

impl MissionScene {
    /// Every collision box of the scenery: colliding boxes plus closed
    /// door leaves, without plants. Tree trunks collide too, but they come
    /// from `rr_core::campaign::plants` through `Blueprint::trunks`, so the
    /// full collision set of a mission is this list plus those trunks.
    pub fn colliders(&self) -> Vec<Aabb> {
        self.boxes
            .iter()
            .filter(|b| b.collide)
            .map(SceneBox::aabb)
            .chain(self.doors.iter().filter_map(|d| d.blocker))
            .collect()
    }
}

/// Collects the parts of a scene.
#[derive(Debug, Default)]
pub struct Builder {
    /// Boxes so far.
    pub boxes: Vec<SceneBox>,
    /// Props so far.
    pub props: Vec<SceneProp>,
    /// Lights so far.
    pub lights: Vec<SceneLight>,
    /// Ladders so far.
    pub ladders: Vec<Aabb>,
    /// Zones so far.
    pub zones: Vec<ZoneSpec>,
    /// Doors so far.
    pub doors: Vec<SceneDoor>,
    /// Windows so far.
    pub windows: Vec<SceneWindow>,
    /// Boxes and cylinders added now are lamp fittings (see
    /// [`Builder::fittings`]).
    fitting: bool,
}

impl Builder {
    fn push(&mut self, a: Vec3, b: Vec3, look: Option<Look>, collide: bool, stuff: Stuff) {
        let bounds = aabb(a, b);
        self.boxes.push(SceneBox {
            center: bounds.center(),
            half: (bounds.max - bounds.min) * 0.5,
            rotation: Quat::IDENTITY,
            look,
            collide,
            stuff,
            casts_shadow: !self.fitting,
        });
    }

    /// Adds what `add` builds as the fittings of a lamp: its boxes and
    /// cylinders cast no shadow, so a lamp does not shadow the wall and
    /// floor with its own bracket or pole (WISH-083).
    pub fn fittings(&mut self, add: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.fitting, true);
        add(self);
        self.fitting = outer;
    }

    /// A visible box that blocks the player.
    pub fn solid(&mut self, a: Vec3, b: Vec3, look: Look) {
        self.push(a, b, Some(look), true, look.stuff());
    }

    /// A visible box that does not block.
    pub fn deco(&mut self, a: Vec3, b: Vec3, look: Look) {
        self.push(a, b, Some(look), false, look.stuff());
    }

    /// An invisible box that blocks; `stuff` is what is drawn in it, or
    /// `Air` where that is mostly open space (a railing).
    pub fn blocker(&mut self, a: Vec3, b: Vec3, stuff: Stuff) {
        self.push(a, b, None, true, stuff);
    }

    /// A rotated decorative box.
    pub fn deco_rotated(&mut self, center: Vec3, half: Vec3, rotation: Quat, look: Look) {
        self.boxes.push(SceneBox {
            center,
            half,
            rotation,
            look: Some(look),
            collide: false,
            stuff: look.stuff(),
            casts_shadow: !self.fitting,
        });
    }

    /// A decorative beam of square section `size` from `a` to `b`.
    pub fn beam(&mut self, a: Vec3, b: Vec3, size: f32, look: Look) {
        let d = b - a;
        let rotation = Quat::from_rotation_arc(Vec3::Z, d.normalize());
        self.deco_rotated(
            (a + b) * 0.5,
            v(size * 0.5, size * 0.5, d.length() * 0.5),
            rotation,
            look,
        );
    }

    /// An upright cylinder standing on `ground`.
    pub fn post(&mut self, ground: Vec3, radius: f32, height: f32, look: Look) {
        self.props.push(SceneProp::Cylinder {
            center: ground + v(0.0, height * 0.5, 0.0),
            radius,
            height,
            rotation: Quat::IDENTITY,
            look,
            casts_shadow: !self.fitting,
        });
    }

    /// A cylinder from `a` to `b`.
    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, look: Look) {
        let d = b - a;
        self.props.push(SceneProp::Cylinder {
            center: (a + b) * 0.5,
            radius,
            height: d.length(),
            rotation: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            look,
            casts_shadow: !self.fitting,
        });
    }

    /// A stretched sphere.
    pub fn ball(&mut self, center: Vec3, radius: f32, scale: Vec3, look: Look) {
        self.props.push(SceneProp::Ball {
            center,
            radius,
            scale,
            look,
        });
    }

    /// A procedural model at `at`, turned by `yaw` about +Y.
    pub fn model(&mut self, kind: PropKind, at: Vec3, yaw: f32) {
        self.props.push(SceneProp::Model { kind, at, yaw });
    }

    /// A floor zone.
    pub fn zone(&mut self, surface: SurfaceKind, a: Vec3, b: Vec3) {
        self.zones.push(ZoneSpec {
            surface,
            bounds: aabb(a, b),
        });
    }

    /// A light with its flame.
    pub fn light(&mut self, light: SceneLight) {
        self.light_with_flame(light, light.position);
    }

    /// A light whose flame shows at `flame`: a fire deep in a hearth
    /// lights the room from the hearth's mouth.
    pub fn light_with_flame(&mut self, light: SceneLight, flame: Vec3) {
        self.props.push(SceneProp::Flame {
            light_id: light.id,
            kind: light.kind,
            center: flame,
            radius: light.kind.flame_size(),
        });
        self.lights.push(light);
    }

    /// Every colliding box so far, door leaves included, without plants
    /// (see [`MissionScene::colliders`]).
    pub fn colliders(&self) -> Vec<Aabb> {
        self.boxes
            .iter()
            .filter(|b| b.collide)
            .map(SceneBox::aabb)
            .chain(self.doors.iter().filter_map(|d| d.blocker))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(b: &Aabb) -> f32 {
        let s = b.max - b.min;
        s.x * s.y * s.z
    }

    #[test]
    fn subtraction_fills_the_rest_exactly() {
        let a = aabb(v(0.0, 0.0, 0.0), v(4.0, 3.0, 1.0));
        let hole = aabb(v(1.0, 0.0, -1.0), v(2.0, 2.0, 2.0));
        let parts = subtract(a, &hole);
        let total: f32 = parts.iter().map(volume).sum();
        assert!((total - (12.0 - 2.0)).abs() < 1e-4, "{parts:?}");
        for p in &parts {
            assert!(!overlaps(p, &hole));
        }
        // A cut in the middle of every axis leaves six parts.
        let inner = aabb(v(1.0, 1.0, 0.25), v(2.0, 2.0, 0.75));
        assert_eq!(subtract(a, &inner).len(), 6);
        // A miss leaves the box alone.
        let far = aabb(v(10.0, 0.0, 0.0), v(11.0, 1.0, 1.0));
        assert_eq!(subtract(a, &far), vec![a]);
        // Cutting everything leaves nothing.
        assert_eq!(
            subtract(a, &aabb(v(-1.0, -1.0, -1.0), v(5.0, 5.0, 5.0))),
            Vec::<Aabb>::new()
        );
        let two = subtract_all(a, &[hole, aabb(v(3.0, 0.0, 0.0), v(4.0, 3.0, 1.0))]);
        let rest: f32 = two.iter().map(volume).sum();
        assert!((rest - 7.0).abs() < 1e-4);
    }

    #[test]
    fn overlap_and_touch_tests() {
        let a = aabb(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0));
        let b = aabb(v(1.0, 0.0, 0.0), v(2.0, 1.0, 1.0));
        assert!(!overlaps(&a, &b));
        assert!(!overlaps_xz(&a, &b));
        assert!(touches_xz(&a, &b));
        let c = aabb(v(0.5, 5.0, 0.5), v(0.7, 6.0, 0.7));
        assert!(overlaps_xz(&a, &c));
        assert!(!overlaps(&a, &c));
        assert!(!touches_xz(&a, &aabb(v(3.0, 0.0, 0.0), v(4.0, 1.0, 1.0))));
    }

    #[test]
    fn builder_collects_parts() {
        let mut b = Builder::default();
        b.solid(v(1.0, 1.0, 1.0), v(0.0, 0.0, 0.0), Look::Stone);
        b.deco(v(0.0, 1.0, 0.0), v(1.0, 1.1, 1.0), Look::Oak);
        b.blocker(v(5.0, 0.0, 0.0), v(6.0, 1.0, 1.0), Stuff::Air);
        b.beam(v(0.0, 0.0, 0.0), v(0.0, 3.0, 4.0), 0.2, Look::Timber);
        b.post(Vec3::ZERO, 0.1, 2.0, Look::Iron);
        b.rod(Vec3::ZERO, v(1.0, 0.0, 0.0), 0.1, Look::Iron);
        b.ball(Vec3::ONE, 0.5, Vec3::ONE, Look::Foliage);
        b.model(PropKind::Apple { seed: 2 }, Vec3::X, 0.5);
        b.zone(SurfaceKind::Wood, Vec3::ONE, Vec3::ZERO);
        b.light(SceneLight {
            id: 4,
            kind: LightKind::Candle,
            position: Vec3::ONE,
            radius: 3.5,
            intensity: 0.5,
        });
        assert_eq!(b.colliders().len(), 2);
        let stuff: Vec<Stuff> = b.boxes.iter().map(|x| x.stuff).collect();
        assert_eq!(stuff, [Stuff::Stone, Stuff::Wood, Stuff::Air, Stuff::Wood]);
        assert_eq!(b.boxes[0].aabb().min, Vec3::ZERO);
        assert!((b.boxes[3].half.z - 2.5).abs() < 1e-5);
        assert_eq!(b.props.len(), 5);
        assert_eq!(b.zones[0].bounds.min, Vec3::ZERO);
        assert_eq!(
            b.props[3],
            SceneProp::Model {
                kind: PropKind::Apple { seed: 2 },
                at: Vec3::X,
                yaw: 0.5
            }
        );
        assert!(matches!(
            b.props[4],
            SceneProp::Flame {
                light_id: 4,
                kind: LightKind::Candle,
                ..
            }
        ));
    }
}
