// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-free level layouts.
//!
//! A [`Layout`] describes a mission level as plain boxes and points, so the
//! game crate can turn it into geometry and the tests in this crate can check
//! it without an engine.
//!
//! Coordinates are metres. `x` points east, `y` up, `z` south (north is -Z).
//! Every box and walkable point sits on a 0.5 m lattice so the navigation
//! grid in [`super::nav`] sees walls and openings exactly.
//!
//! Geometry rules the game crate must follow:
//! - A [`PieceKind::Floor`] box is a slab. People walk on its top face.
//! - A [`PieceKind::Stair`] or [`PieceKind::Hatch`] cuts a hole in every floor
//!   slab whose top equals the box's top (`max.y`).
//! - A [`PieceKind::Door`] or [`PieceKind::Window`] cuts an opening in the
//!   walls it overlaps.

use crate::ai::GuardId;
use crate::inventory::ArrowKind;
use crate::light::{Aabb, LightId, LightKind};
use crate::math::V3;

/// Floor material, for footstep sounds and textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    /// Packed earth.
    Earth,
    /// Lawn and flower beds.
    Grass,
    /// Cobblestones.
    Cobble,
    /// Wooden planks.
    Wood,
    /// Stone flags.
    Stone,
    /// Carpet. Quiet, expensive, smug.
    Carpet,
    /// Lead sheets on a roof.
    Lead,
}

/// How a door can be passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DoorAccess {
    /// Unlocked. Anyone may walk through.
    Open,
    /// Locked. Passable with the key item of this id.
    Key(&'static str),
    /// Closed, barred or guarded. Passable only through the [`Link`] with
    /// the door's id, which may be one-way (a bar lifted from inside).
    Link,
}

/// What a layout box is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceKind {
    /// A floor slab of this material; its top face is walkable.
    Floor(Surface),
    /// A wall. Solid and too high to mantle.
    Wall,
    /// Furniture, crates and other solid props.
    Solid,
    /// An opening in a wall with a door leaf.
    Door(DoorAccess),
    /// A window in a wall. Crossed only through its [`Link`].
    Window,
    /// A staircase. Climbed through its [`Link`].
    Stair,
    /// A hole in a floor or roof: coal chute or skylight.
    Hatch,
    /// A tree trunk with climbable branches.
    Tree,
    /// A climbable surface: ivy, drainpipe, ladder.
    Climbable,
}

impl PieceKind {
    /// True for pieces that stop a person standing in their footprint.
    pub fn blocks(self) -> bool {
        matches!(
            self,
            Self::Floor(_) | Self::Wall | Self::Solid | Self::Stair | Self::Tree | Self::Climbable
        )
    }

    /// True for pieces that a [`Link`] may use.
    pub fn is_linkable(self) -> bool {
        matches!(
            self,
            Self::Door(DoorAccess::Link)
                | Self::Window
                | Self::Stair
                | Self::Hatch
                | Self::Tree
                | Self::Climbable
        )
    }
}

/// One box of the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Stable id, unique in the layout. Floor ids name rooms.
    pub id: &'static str,
    /// What the box is.
    pub kind: PieceKind,
    /// Smallest corner.
    pub min: V3,
    /// Largest corner.
    pub max: V3,
}

impl Piece {
    /// A piece from two corners, given as `[x, y, z]`.
    pub fn new(id: &'static str, kind: PieceKind, min: [f32; 3], max: [f32; 3]) -> Self {
        Self {
            id,
            kind,
            min: V3::new(min[0], min[1], min[2]),
            max: V3::new(max[0], max[1], max[2]),
        }
    }

    /// True when `(x, z)` lies strictly inside the footprint.
    pub fn covers_xz(&self, x: f32, z: f32) -> bool {
        self.min.x < x && x < self.max.x && self.min.z < z && z < self.max.z
    }

    /// True when the point lies strictly inside the box.
    pub fn contains(&self, p: V3) -> bool {
        self.covers_xz(p.x, p.z) && self.min.y < p.y && p.y < self.max.y
    }

    /// Horizontal distance from `p` to the footprint (0 inside it).
    pub fn xz_distance(&self, p: V3) -> f32 {
        let dx = (self.min.x - p.x).max(p.x - self.max.x).max(0.0);
        let dz = (self.min.z - p.z).max(p.z - self.max.z).max(0.0);
        dx.hypot(dz)
    }
}

/// A way between two walkable points that the grid cannot see: stairs,
/// climbing, windows, hatches and doors opened from one side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// Id of the piece this link uses.
    pub id: &'static str,
    /// Feet position at the start.
    pub from: V3,
    /// Feet position at the end.
    pub to: V3,
    /// Only `from -> to` works (a drop, or a bar lifted from inside).
    pub one_way: bool,
}

impl Link {
    /// A two-way link.
    pub fn both(id: &'static str, from: [f32; 3], to: [f32; 3]) -> Self {
        Self {
            id,
            from: V3::new(from[0], from[1], from[2]),
            to: V3::new(to[0], to[1], to[2]),
            one_way: false,
        }
    }

    /// A one-way link.
    pub fn one_way(id: &'static str, from: [f32; 3], to: [f32; 3]) -> Self {
        Self {
            one_way: true,
            ..Self::both(id, from, to)
        }
    }
}

/// A light of the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightDef {
    /// Stable id, unique in the layout.
    pub id: LightId,
    /// Candle, torch, brazier or moon.
    pub kind: LightKind,
    /// Flame centre (for the moon: direction towards it).
    pub pos: V3,
    /// Gameplay reach in metres (0 for the moon).
    pub radius: f32,
}

/// What a person in the level does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuardRole {
    /// Stands at a post and looks about.
    Sentry,
    /// Walks a patrol route.
    Patrol,
    /// A working servant: wanders between chores, calls for help.
    Servant,
    /// Asleep. Wakes to loud noise.
    Sleeper,
}

/// A person in the level.
#[derive(Debug, Clone, PartialEq)]
pub struct GuardDef {
    /// Stable id, unique in the layout.
    pub id: GuardId,
    /// Name, for barks and the debrief.
    pub name: &'static str,
    /// What they do.
    pub role: GuardRole,
    /// Feet positions, visited in order and looping. The first is the start.
    pub route: Vec<V3>,
}

/// Animal species and id: the same types the animal rules use.
pub use crate::animal::{AnimalId, AnimalKind};

/// An animal's start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimalDef {
    /// Stable id, unique in the layout. A save matches its animals to the
    /// level by this id and the kind, so never reuse an id for another
    /// animal.
    pub id: AnimalId,
    /// Species.
    pub kind: AnimalKind,
    /// Name, because every cat has a name and an opinion.
    pub name: &'static str,
    /// Feet position.
    pub pos: V3,
}

/// What an item is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemRole {
    /// The commissioned item. Its id is a required objective id.
    Target,
    /// Valuables that count towards the loot target.
    Loot,
    /// An optional objective item. Its id is an optional objective id.
    Optional,
    /// A key. Its id is used by [`DoorAccess::Key`].
    Key,
    /// A piece of meat for a dog. Worth nothing, except to the dog.
    Bait,
    /// A bundle of `count` arrows of one kind, taken into the quiver.
    Arrows {
        /// The kind of every arrow in the bundle.
        kind: ArrowKind,
        /// How many arrows the bundle holds.
        count: u32,
    },
}

/// An item lying in the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDef {
    /// Stable id, unique in the layout.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Inventory description.
    pub blurb: &'static str,
    /// Value in crowns (0 for keys and documents).
    pub value: u32,
    /// What the item is for.
    pub role: ItemRole,
    /// Resting position (on a table, shelf or the ground).
    pub pos: V3,
}

/// A documented way through the level, checked by the navigation tests.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteDef {
    /// Stable id, unique in the layout.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Ids of the links this route may use. All others stay closed.
    pub links: Vec<&'static str>,
    /// Ids of the keys this route picks up on the way.
    pub keys: Vec<&'static str>,
    /// Can be finished without killing anyone.
    pub no_kill: bool,
    /// Can be finished without knocking anyone out.
    pub no_knockout: bool,
}

/// A whole mission level.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Display name of the place.
    pub name: &'static str,
    /// Everything of the level lies inside this box.
    pub bounds: Aabb,
    /// Boxes.
    pub pieces: Vec<Piece>,
    /// Stairs, climbs, windows, hatches and one-sided doors.
    pub links: Vec<Link>,
    /// Lights.
    pub lights: Vec<LightDef>,
    /// Guards, servants and sleepers.
    pub guards: Vec<GuardDef>,
    /// Cats and dogs.
    pub animals: Vec<AnimalDef>,
    /// Items.
    pub items: Vec<ItemDef>,
    /// Player start (feet position).
    pub spawn: V3,
    /// Player start yaw in radians (0 looks north, -Z).
    pub spawn_yaw: f32,
    /// Reaching this box with the required objectives done ends the mission.
    pub extraction: Aabb,
    /// Documented routes.
    pub routes: Vec<RouteDef>,
}

impl Layout {
    /// The piece with this id.
    pub fn piece(&self, id: &str) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.id == id)
    }

    /// The item with this id.
    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Items with this role.
    pub fn items_with(&self, role: ItemRole) -> impl Iterator<Item = &ItemDef> {
        self.items.iter().filter(move |i| i.role == role)
    }

    /// The route with this id.
    pub fn route(&self, id: &str) -> Option<&RouteDef> {
        self.routes.iter().find(|r| r.id == id)
    }

    /// Height of the floor under `p`: the top of the highest floor piece
    /// whose footprint lies within [`FLOOR_REACH`] of `p` across and whose
    /// top is at most [`FLOOR_SLACK`] above `p`. A point on a wall face or
    /// a wall top finds the floor beside the wall. None when no floor lies
    /// under `p`.
    pub fn floor_under(&self, p: V3) -> Option<f32> {
        self.pieces
            .iter()
            .filter(|f| matches!(f.kind, PieceKind::Floor(_)))
            .filter(|f| f.max.y <= p.y + FLOOR_SLACK && f.xz_distance(p) <= FLOOR_REACH)
            .map(|f| f.max.y)
            .max_by(f32::total_cmp)
    }
}

/// How far beside a floor's footprint (metres, across) a point still finds
/// that floor in [`Layout::floor_under`]: more than half of a wall 0.5 m
/// thick, so a point on a wall face or a wall top finds the floor beside it.
pub const FLOOR_REACH: f32 = 0.3;

/// How far (metres) a point may lie under a floor's top in
/// [`Layout::floor_under`] and still be on that floor: a point that hits
/// the floor can come out a hair under its top.
pub const FLOOR_SLACK: f32 = 0.05;

/// Shorthand for a point.
pub(crate) fn p(x: f32, y: f32, z: f32) -> V3 {
    V3::new(x, y, z)
}

/// Shorthand for a box from two corners.
pub(crate) fn aabb(min: [f32; 3], max: [f32; 3]) -> Aabb {
    Aabb::new(
        V3::new(min[0], min[1], min[2]),
        V3::new(max[0], max[1], max[2]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocking_and_linkable_kinds() {
        let blocking = [
            PieceKind::Floor(Surface::Stone),
            PieceKind::Wall,
            PieceKind::Solid,
            PieceKind::Stair,
            PieceKind::Tree,
            PieceKind::Climbable,
        ];
        let open = [
            PieceKind::Door(DoorAccess::Open),
            PieceKind::Door(DoorAccess::Key("k")),
            PieceKind::Door(DoorAccess::Link),
            PieceKind::Window,
            PieceKind::Hatch,
        ];
        assert!(blocking.iter().all(|k| k.blocks()));
        assert!(open.iter().all(|k| !k.blocks()));
        let linkable = [
            PieceKind::Door(DoorAccess::Link),
            PieceKind::Window,
            PieceKind::Stair,
            PieceKind::Hatch,
            PieceKind::Tree,
            PieceKind::Climbable,
        ];
        let not_linkable = [
            PieceKind::Floor(Surface::Grass),
            PieceKind::Wall,
            PieceKind::Solid,
            PieceKind::Door(DoorAccess::Open),
            PieceKind::Door(DoorAccess::Key("k")),
        ];
        assert!(linkable.iter().all(|k| k.is_linkable()));
        assert!(not_linkable.iter().all(|k| !k.is_linkable()));
    }

    #[test]
    fn piece_geometry() {
        let box_ = Piece::new("crate", PieceKind::Solid, [0.0, 0.0, 0.0], [2.0, 1.0, 1.0]);
        assert_eq!(box_.min, V3::new(0.0, 0.0, 0.0));
        assert_eq!(box_.max, V3::new(2.0, 1.0, 1.0));
        assert!(box_.covers_xz(1.0, 0.5));
        assert!(!box_.covers_xz(0.0, 0.5), "edges are outside");
        assert!(!box_.covers_xz(2.0, 0.5));
        assert!(!box_.covers_xz(1.0, 0.0));
        assert!(!box_.covers_xz(1.0, 1.0));
        assert!(box_.contains(p(1.0, 0.5, 0.5)));
        assert!(
            !box_.contains(p(1.0, 1.0, 0.5)),
            "resting on top is outside"
        );
        assert!(!box_.contains(p(1.0, 0.0, 0.5)));
        assert!(!box_.contains(p(3.0, 0.5, 0.5)));
        assert!(box_.xz_distance(p(1.0, 9.0, 0.5)).abs() < 1e-6);
        assert!((box_.xz_distance(p(5.0, 0.0, 0.5)) - 3.0).abs() < 1e-6);
        assert!((box_.xz_distance(p(-1.0, 0.0, 0.5)) - 1.0).abs() < 1e-6);
        assert!((box_.xz_distance(p(1.0, 0.0, -2.0)) - 2.0).abs() < 1e-6);
        assert!((box_.xz_distance(p(1.0, 0.0, 3.0)) - 2.0).abs() < 1e-6);
        assert!((box_.xz_distance(p(5.0, 0.0, 5.0)) - 5.0).abs() < 1e-6);
    }

    #[test]
    fn the_floor_under_a_point_is_the_highest_floor_top_beside_or_below_it() {
        let mansion = crate::campaign::layout(crate::campaign::MissionId::Mansion).unwrap();
        let under = |x, y, z| mansion.floor_under(p(x, y, z));
        // On the court, a hair under its cobbles, and 2.8 m up the court
        // face of the south wall: the court.
        assert_eq!(under(0.0, 0.0, 15.0), Some(0.0));
        assert_eq!(under(0.0, -0.04, 15.0), Some(0.0));
        assert_eq!(under(-10.0, 2.8, 21.5), Some(0.0));
        // On top of the south wall, 0.25 m from the court and the street.
        assert_eq!(under(-10.0, 3.5, 21.75), Some(0.0));
        // In the library under the upper floor, on the upper floor above
        // it, and in the cellar below.
        assert_eq!(under(-7.0, 2.9, -4.0), Some(0.0));
        assert_eq!(under(-7.0, 3.5, -4.0), Some(3.5));
        assert_eq!(under(-7.0, -3.0, -4.0), Some(-3.0));
        // Under the cellar floor, beyond its reach, and past the street.
        assert_eq!(under(-7.0, -3.1, -4.0), None);
        assert_eq!(under(0.0, 0.0, 30.31), None);
        assert_eq!(under(0.0, 0.0, 30.29), Some(0.0));
        close(FLOOR_REACH, 0.3);
        close(FLOOR_SLACK, 0.05);
    }

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} against {b}");
    }

    #[test]
    fn links_and_shorthands() {
        let two = Link::both("stair", [0.0, 0.0, 1.0], [0.0, 3.0, -1.0]);
        assert!(!two.one_way);
        assert_eq!(two.from, p(0.0, 0.0, 1.0));
        assert_eq!(two.to, p(0.0, 3.0, -1.0));
        let one = Link::one_way("chute", [1.0, 0.0, 0.0], [1.0, -3.0, 0.0]);
        assert!(one.one_way);
        assert_eq!(one.id, "chute");
        assert_eq!(one.to, p(1.0, -3.0, 0.0));
        let b = aabb([2.0, 3.0, 4.0], [-2.0, 0.0, 1.0]);
        assert_eq!(b.min, p(-2.0, 0.0, 1.0));
        assert_eq!(b.max, p(2.0, 3.0, 4.0));
    }
}
