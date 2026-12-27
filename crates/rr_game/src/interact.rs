// SPDX-License-Identifier: GPL-3.0-or-later
//! Using things with the interact key: loot, food, the bow and quiver,
//! candles, the shed door, unconscious bodies and shot arrows.
//!
//! Each frame the thing under the crosshair, within reach and not behind a
//! wall or a closed door, becomes the focus, and the HUD shows a prompt
//! with the bound key. Pressing the key acts on the focus. [`YardState`]
//! records the one-off changes to the yard (door, targets hit, dummy,
//! dousing) that the tutorial and saves need.

use crate::arrows::Arrow;
use crate::arrows::stay::{HeldBy, drop_off, in_leaf, off_leaf, slip, stays};
use crate::chests::{ChestItem, TreasureChest, chest_label, item_label};
use crate::collision::Aabb;
use crate::falls::{Impact, SHOULDER_DROP_SPEED};
use crate::guards::{
    Carried, GuardBrain, GuardInfo, carried_body_point, eye_of, follow_moved_body, lying_body_point,
};
use crate::input::{Action, InputBindings};
use crate::level::blueprint::{DoorSpec, LevelLayout, LightKind, Stuff};
use crate::level::{Collider, GameLight, LevelBlueprint, StaticWorld, with_tangents};
use crate::models::{ModelLibrary, PropKind, attach_model};
use crate::player::motor::{forward_from_yaw, right_from_yaw};
use crate::player::{GameCommand, PlayerState, SpeedFactor, aim_eye, simulate_player};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{Noise, Occluders};
use crate::textures::{GameMaterials, Mat};
use crate::vitals::PlayerHealth;
use bevy::prelude::*;
use rr_core::campaign::MissionId;
use rr_core::campaign::layout::ItemRole;
use rr_core::inventory::{ARROW_STACK_LIMIT, ArrowKind, FoodKind, Inventory, ItemKind, KeyId};
use rr_core::math::V3;
use rr_core::mission::MissionState;
use rr_core::stealth::{NoiseEvent, NoiseKind};
use std::collections::BTreeSet;

/// What the HUD says when the player pockets a piece of meat.
pub const MEAT_TAKEN: &str = "Meat for the dog. Not for you. Probably not for anyone.";
/// What the HUD adds when fire arrows go into the quiver.
pub const FIRE_ARROW_HINT: &str = "Lit on the string, one shows you the dark, and the dark you.";
/// Farthest reach of a hand in metres.
pub const REACH: f32 = 2.3;
/// How far a thing's own box may differ from its collider: rounding only.
const OWN_BOX_SLACK: f32 = 1e-3;
/// Speed factor while carrying a body.
pub const CARRY_SPEED: f32 = 0.6;
/// Door swing speed (fraction of the full swing per second).
pub const DOOR_SPEED: f32 = 1.6;
/// Radius of the grab sphere of a shot arrow: small, so that an arrow is
/// taken only with the crosshair on it, and the door, chest or body it is
/// in stays usable round it (D10 of plan v0.10.0).
pub const ARROW_GRAB: f32 = 0.15;
/// How far behind its origin the grab sphere of a shot arrow sits: the
/// middle of the shaft that shows, since its front half is in what it hit.
pub const ARROW_SHOWN_MIDDLE: f32 = 0.19;
/// How far (m) the grab sphere of a shot arrow is lifted: an arrow that
/// lies flat has its middle exactly on the top of the floor, and a box that
/// holds the middle of a thing does not hide it ([`is_hidden`]). Lifted,
/// the floor hides the arrow from the room below.
pub const ARROW_LIFT: f32 = 0.01;
/// Arrows in the quiver: broadhead, water, blunt.
pub const QUIVER: [(ArrowKind, u32); 3] = [
    (ArrowKind::Broadhead, 4),
    (ArrowKind::Water, 3),
    (ArrowKind::Blunt, 3),
];

/// What a pickup gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickupKind {
    /// Valuables worth `value` coins.
    Loot {
        /// Shown name.
        name: String,
        /// Value in coins.
        value: u32,
    },
    /// A key for doors and chests.
    Key {
        /// Item id, the one a lock asks for.
        id: KeyId,
        /// Shown name.
        name: String,
    },
    /// One portion of food.
    Food(FoodKind),
    /// The bow.
    Bow,
    /// A quiver of mixed arrows.
    Quiver,
    /// A piece of meat for a dog.
    Meat,
    /// A bundle of arrows of one kind for the quiver.
    Arrows {
        /// The kind of every arrow in it.
        kind: ArrowKind,
        /// How many arrows it holds.
        count: u32,
        /// Shown name.
        name: String,
    },
}

impl PickupKind {
    /// The prompt verb and name.
    pub fn label(&self) -> String {
        match self {
            Self::Loot { name, value: 0 } | Self::Key { name, .. } => format!("Take {name}"),
            Self::Loot { name, value } => format!("Take {name} - {value} crowns"),
            Self::Food(FoodKind::Apple) => "Take the apple".to_string(),
            Self::Food(FoodKind::Bread) => "Take the bread".to_string(),
            Self::Food(_) => "Take the food".to_string(),
            Self::Bow => "Take the bow".to_string(),
            Self::Quiver => "Take the quiver".to_string(),
            Self::Meat => "Take the meat".to_string(),
            Self::Arrows { name, count: 1, .. } => format!("Take {name} - 1 arrow"),
            Self::Arrows { name, count, .. } => format!("Take {name} - {count} arrows"),
        }
    }
}

/// What lies at a named spot of the yard; `None` for unknown ids.
pub fn pickup_for(id: &str) -> Option<PickupKind> {
    let loot = |name: &str, value| PickupKind::Loot {
        name: name.to_string(),
        value,
    };
    Some(match id {
        "coin_purse" => loot("the coin purse", 40),
        "silver_goblet" => loot("the silver goblet", 120),
        "lucky_spoon" => loot("Benedikt's lucky spoon", 5),
        "bread" => PickupKind::Food(FoodKind::Bread),
        "apple" => PickupKind::Food(FoodKind::Apple),
        "bow" => PickupKind::Bow,
        "quiver" => PickupKind::Quiver,
        _ => return mission_pickup(id),
    })
}

/// An item of a campaign mission as a pickup: meat for the dogs is meat,
/// a key is a key, a bundle of arrows goes into the quiver, everything
/// else is taken as loot worth its value (documents are worth nothing).
pub fn mission_pickup(id: &str) -> Option<PickupKind> {
    MissionId::ALL
        .into_iter()
        .filter_map(rr_core::campaign::layout)
        .find_map(|l| l.item(id).copied())
        .map(|item| match item.role {
            ItemRole::Bait => PickupKind::Meat,
            ItemRole::Key => PickupKind::Key {
                id: KeyId(item.id.to_string()),
                name: item.name.to_string(),
            },
            ItemRole::Arrows { kind, count } => PickupKind::Arrows {
                kind,
                count,
                name: item.name.to_string(),
            },
            _ => PickupKind::Loot {
                name: item.name.to_string(),
                value: item.value,
            },
        })
}

/// What the HUD adds when arrows of `kind` are taken, if anything.
pub fn arrow_hint(kind: ArrowKind) -> Option<&'static str> {
    (kind == ArrowKind::Fire).then_some(FIRE_ARROW_HINT)
}

/// Puts up to `count` arrows of `kind` into the quiver. Arrows that do not
/// fit are lost: the bundle is taken whole.
fn take_arrows(inventory: &mut Inventory, kind: ArrowKind, count: u32) -> Result<String, String> {
    let word = kind.word();
    let added = inventory.add_arrows(kind, count);
    if added == 0 {
        return Err(format!(
            "No room: you carry {ARROW_STACK_LIMIT} {word} arrows already"
        ));
    }
    let took = if added < count {
        format!("Took {added} of {count} {word} arrows; the quiver is full")
    } else if added == 1 {
        format!("Took 1 {word} arrow")
    } else {
        format!("Took {added} {word} arrows")
    };
    Ok(match arrow_hint(kind) {
        Some(hint) => format!("{took}. {hint}"),
        None => took,
    })
}

/// The prompt for a shot arrow of `kind`: a blunt arrow by its name.
pub fn arrow_label(kind: ArrowKind) -> &'static str {
    if kind == ArrowKind::Blunt {
        "Take the blunt arrow"
    } else {
        "Take the arrow"
    }
}

/// Centre of the grab sphere of a shot arrow placed at `t`.
pub fn arrow_grab_centre(t: &Transform) -> Vec3 {
    t.translation - (t.rotation * Vec3::NEG_Z) * ARROW_SHOWN_MIDDLE + Vec3::Y * ARROW_LIFT
}

/// What the player is told after shouldering `name`: `taken` arrows were
/// pulled into the quiver and `dropped` did not fit; `None` when the body
/// held none.
pub fn pull_note(name: &str, taken: u32, dropped: u32) -> Option<String> {
    let arrows = |n: u32| {
        if n == 1 {
            "1 arrow".to_string()
        } else {
            format!("{n} arrows")
        }
    };
    let drop = |n: u32| if n == 1 { "drops" } else { "drop" };
    match (taken, dropped) {
        (0, 0) => None,
        (t, 0) => Some(format!("Pulled {} out of {name}", arrows(t))),
        (0, d) => Some(format!(
            "The quiver is full: {} {} beside the body",
            arrows(d),
            drop(d)
        )),
        (t, d) => Some(format!(
            "Pulled {} out of {name}; the quiver is full, {d} {} beside the body",
            arrows(t),
            drop(d)
        )),
    }
}

/// Mission objective completed by taking the item at `id`, if any.
pub fn objective_for(id: &str) -> Option<&'static str> {
    match id {
        "lucky_spoon" => Some("spoon"),
        "silver_goblet" => Some("goblet"),
        "coin_purse" => Some("purse"),
        _ => None,
    }
}

/// The tutorial's mission: required spoon and exit, optional extra loot.
pub fn tutorial_mission() -> MissionState {
    rr_core::campaign::new_mission_state(rr_core::campaign::MissionId::Tutorial)
}

/// Adds a pickup to the inventory. Returns what to tell the player.
///
/// # Errors
/// When nothing of it fits, why not, in words for the player. The pickup
/// then stays where it is.
pub fn take(inventory: &mut Inventory, kind: &PickupKind) -> Result<String, String> {
    match kind {
        PickupKind::Loot { name, value } => {
            // Loot always fits; the pocket has no bottom.
            let _ = inventory.add(ItemKind::Loot {
                name: name.clone(),
                value: *value,
            });
            Ok(format!("Took {name} ({value} crowns)"))
        }
        PickupKind::Key { id, name } => {
            // Refused only when it is carried already, which is as good.
            let _ = inventory.add(ItemKind::Key(id.clone()));
            Ok(format!("Took {name}"))
        }
        PickupKind::Food(f) => match inventory.add(ItemKind::Food(*f)) {
            Ok(()) => Ok("Food for later".to_string()),
            Err(e) => Err(format!("No room: {e}")),
        },
        PickupKind::Bow => match inventory.add(ItemKind::Bow) {
            Ok(()) => Ok("Took the bow".to_string()),
            Err(e) => Err(format!("No: {e}")),
        },
        PickupKind::Quiver => {
            let added: u32 = QUIVER
                .iter()
                .map(|(k, n)| inventory.add_arrows(*k, *n))
                .sum();
            if added == 0 {
                Err("No room: your quiver is full".to_string())
            } else {
                let s = if added == 1 { "" } else { "s" };
                Ok(format!("Took {added} arrow{s}"))
            }
        }
        PickupKind::Meat => match inventory.add(ItemKind::Meat) {
            Ok(()) => Ok(MEAT_TAKEN.to_string()),
            Err(e) => Err(format!("No room: {e}")),
        },
        PickupKind::Arrows { kind, count, .. } => take_arrows(inventory, *kind, *count),
    }
}

/// `inventory` with a key for every key among the `collected` items. The
/// inventory says which keys the player has, but saves up to 0.5.2 only
/// kept a taken key in the collected list, and as loot worth nothing.
pub fn with_taken_keys(mut inventory: Inventory, collected: &BTreeSet<String>) -> Inventory {
    for item in collected {
        let Some(PickupKind::Key { id, name }) = pickup_for(item) else {
            continue;
        };
        if inventory.add(ItemKind::Key(id)).is_ok() {
            // Not there in an edited save, which is fine.
            let _ = inventory.remove(&ItemKind::Loot { name, value: 0 });
        }
    }
    inventory
}

/// Distance along a ray to where it first enters a sphere, if it does.
pub fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let disc = b * b - c;
    if b > 0.0 || disc < 0.0 {
        return None;
    }
    Some(-b - disc.sqrt())
}

/// A thing that can be used.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Its entity.
    pub entity: Entity,
    /// Centre of its grab sphere.
    pub center: Vec3,
    /// Radius of its grab sphere.
    pub radius: f32,
    /// The solid box of the thing itself, which never hides it.
    pub own: Option<Aabb>,
}

/// True when a wall, a closed door or another solid box stands between the
/// eye and a thing. The hand goes straight to the thing or over an edge just
/// in front of it, so that a crouching player gets things off a shelf: the
/// thing is hidden when the lines to its centre and to the top of its grab
/// sphere are both blocked. A box around the centre does not count: a chest
/// does not hide what lies in it.
pub fn is_hidden(eye: Vec3, thing: &Candidate, boxes: &[Aabb]) -> bool {
    let own = |b: &Aabb| {
        thing.own.is_some_and(|o| {
            b.min.abs_diff_eq(o.min, OWN_BOX_SLACK) && b.max.abs_diff_eq(o.max, OWN_BOX_SLACK)
        })
    };
    let top = thing.center + Vec3::Y * thing.radius;
    [thing.center, top].into_iter().all(|to| {
        boxes.iter().any(|b| {
            crate::arrows::segment_aabb(eye, to, b).is_some()
                && !b.contains(thing.center)
                && !own(b)
        })
    })
}

/// Index of the nearest candidate hit by the view ray within reach that no
/// solid box hides.
pub fn pick_focus(
    eye: Vec3,
    forward: Vec3,
    candidates: &[Candidate],
    boxes: &[Aabb],
) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            ray_sphere(eye, forward, c.center, c.radius)
                .filter(|d| *d <= REACH && !is_hidden(eye, c, boxes))
                .map(|d| (i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// View direction for yaw and pitch.
pub fn view_forward(yaw: f32, pitch: f32) -> Vec3 {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z
}

/// A world item that can be picked up.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Pickup {
    /// Spot id from the level layout.
    pub id: String,
    /// What it gives.
    pub kind: PickupKind,
}

/// A door that swings on its hinge.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Door {
    /// Shape and hinge.
    pub spec: DoorSpec,
    /// Wanted state.
    pub open: bool,
    /// Swing `0` closed to `1` open.
    pub t: f32,
}

/// The visible leaf of a door.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct DoorLeaf(pub String);

/// The straw training dummy.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct Dummy {
    /// Knocked over.
    pub down: bool,
    /// Sword cuts taken.
    pub cuts: u32,
    /// Remaining wobble after a hit, in seconds.
    pub wobble: f32,
}

/// A straw archery target.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct StrawTarget {
    /// Index in the layout.
    pub index: usize,
    /// Centre of the painted face.
    pub center: Vec3,
}

/// The player's inventory.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct PlayerInventory(pub Inventory);

impl Default for PlayerInventory {
    /// The practice yard's kit, the same table every mission starts from.
    fn default() -> Self {
        Self(rr_core::campaign::starting_inventory(MissionId::Tutorial))
    }
}

/// Mission progress and statistics.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Mission(pub MissionState);

impl Default for Mission {
    fn default() -> Self {
        Self(tutorial_mission())
    }
}

/// One-off changes to the yard.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct YardState {
    /// Spot ids already taken, so they do not come back after a load.
    /// Which keys the player has is up to the inventory.
    pub collected: BTreeSet<String>,
    /// Straw targets hit at least once.
    pub targets_hit: BTreeSet<usize>,
    /// The player has put out a light.
    pub doused_by_player: bool,
}

/// The current focus and its prompt.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Focus {
    /// Focused entity.
    pub entity: Option<Entity>,
    /// Prompt text without the key.
    pub label: Option<String>,
}

pub use crate::hud::Notify;

/// Builds the visible meshes of a pickup.
fn pickup_bundle(
    kind: &PickupKind,
    id: &str,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    palette: &GameMaterials,
) -> (Handle<Mesh>, Handle<StandardMaterial>, Vec3) {
    let tint = |materials: &mut Assets<StandardMaterial>, r, g, b, metal: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            metallic: metal,
            perceptual_roughness: 0.5 + 0.4 * (1.0 - metal),
            ..default()
        })
    };
    match (kind, id) {
        (_, "silver_goblet") => (
            meshes.add(Cylinder::new(0.05, 0.16)),
            tint(materials, 0.72, 0.72, 0.74, 0.9),
            Vec3::new(0.0, 0.08, 0.0),
        ),
        (_, "lucky_spoon") => (
            meshes.add(Cuboid::new(0.04, 0.012, 0.18)),
            tint(materials, 0.66, 0.6, 0.48, 0.85),
            Vec3::new(0.0, 0.006, 0.0),
        ),
        (PickupKind::Loot { .. } | PickupKind::Key { .. }, _) => (
            meshes.add(with_tangents(Sphere::new(0.07).into())),
            palette.get(Mat::Linen),
            Vec3::new(0.0, 0.06, 0.0),
        ),
        (PickupKind::Food(FoodKind::Apple), _) => (
            meshes.add(Sphere::new(0.045)),
            tint(materials, 0.5, 0.16, 0.1, 0.0),
            Vec3::new(0.0, 0.045, 0.0),
        ),
        (PickupKind::Food(_) | PickupKind::Meat, _) => (
            meshes.add(Capsule3d::new(0.06, 0.14)),
            tint(materials, 0.62, 0.45, 0.25, 0.0),
            Vec3::new(0.0, 0.06, 0.0),
        ),
        (PickupKind::Bow, _) => (
            meshes.add(with_tangents(Cuboid::new(1.2, 0.03, 0.05).into())),
            palette.get(Mat::Oak),
            Vec3::new(0.0, 0.02, 0.0),
        ),
        (PickupKind::Quiver, _) => (
            meshes.add(Cylinder::new(0.07, 0.6)),
            tint(materials, 0.3, 0.2, 0.12, 0.0),
            Vec3::new(0.0, 0.07, 0.0),
        ),
        (PickupKind::Arrows { .. }, _) => (
            meshes.add(Cuboid::new(0.8, 0.02, 0.08)),
            tint(materials, 0.45, 0.32, 0.2, 0.0),
            Vec3::new(0.0, 0.01, 0.0),
        ),
    }
}

/// Spawns every pickup not yet collected.
pub fn spawn_pickups(
    commands: &mut Commands,
    layout: &LevelLayout,
    collected: &BTreeSet<String>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    palette: &GameMaterials,
) {
    for (id, at) in &layout.spots {
        let Some(kind) = pickup_for(id) else {
            continue;
        };
        if collected.contains(id) {
            continue;
        }
        let (mesh, material, lift) = pickup_bundle(&kind, id, meshes, materials, palette);
        let rotation = if kind == PickupKind::Quiver {
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
        } else {
            Quat::IDENTITY
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(*at + lift).with_rotation(rotation),
            Pickup {
                id: id.clone(),
                kind,
            },
        ));
    }
}

/// Startup: pickups, the shed door, the dummy and the target faces.
pub fn spawn_interactables(
    mut commands: Commands,
    level: Res<LevelBlueprint>,
    palette: Res<GameMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut library: ResMut<ModelLibrary>,
) {
    let layout = &level.0.layout;
    spawn_pickups(
        &mut commands,
        layout,
        &BTreeSet::new(),
        &mut meshes,
        &mut materials,
        &palette,
    );
    for spec in &level.0.doors {
        let b = spec.bounds(0.0);
        commands.spawn((
            Door {
                spec: spec.clone(),
                open: false,
                t: 0.0,
            },
            Transform::from_translation(b.center()),
            Collider {
                half_extents: (b.max - b.min) * 0.5,
                stuff: Stuff::Wood,
            },
        ));
        // The leaf turns about its centre's entity; its plank model hangs
        // from it, hinged on the leaf's -X edge like the spec.
        let leaf = commands
            .spawn((
                Transform::from_translation(spec.center(0.0)).with_rotation(spec.rotation(0.0)),
                Visibility::default(),
                DoorLeaf(spec.id.clone()),
            ))
            .id();
        attach_model(
            &mut commands,
            &mut library,
            &mut meshes,
            &palette,
            leaf,
            PropKind::DoorLeaf {
                size: Vec3::new(spec.width, spec.height, spec.thickness),
                double: false,
                seed: 5,
            },
            Transform::from_xyz(0.0, -spec.height * 0.5, 0.0),
        );
    }
    for (index, center) in layout.targets.iter().enumerate() {
        commands.spawn((
            StrawTarget {
                index,
                center: *center,
            },
            Transform::from_translation(*center),
        ));
    }
    commands.init_resource::<YardState>();
    // The training dummy stands with the archery targets, in the yard only.
    if layout.targets.is_empty() {
        return;
    }
    let straw = palette.get(Mat::Straw);
    let sack = palette.get(Mat::Linen);
    let post = palette.get(Mat::OakDark);
    commands
        .spawn((
            Dummy::default(),
            Transform::from_translation(layout.dummy),
            Visibility::default(),
        ))
        .with_children(|d| {
            d.spawn((
                Mesh3d(meshes.add(with_tangents(Cylinder::new(0.05, 1.7).into()))),
                MeshMaterial3d(post),
                Transform::from_xyz(0.0, 0.85, 0.0),
            ));
            d.spawn((
                Mesh3d(meshes.add(with_tangents(Capsule3d::new(0.22, 0.55).into()))),
                MeshMaterial3d(straw.clone()),
                Transform::from_xyz(0.0, 1.15, 0.0),
            ));
            d.spawn((
                Mesh3d(meshes.add(with_tangents(Cylinder::new(0.06, 0.9).into()))),
                MeshMaterial3d(straw),
                Transform::from_xyz(0.0, 1.35, 0.0)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
            d.spawn((
                Mesh3d(meshes.add(with_tangents(Sphere::new(0.15).into()))),
                MeshMaterial3d(sack),
                Transform::from_xyz(0.0, 1.68, 0.0),
            ));
        });
}

/// Things that can be used right now and their grab spheres.
#[allow(clippy::type_complexity)] // Read-only views of four kinds of things.
fn candidates(
    pickups: &Query<(Entity, &Transform, &Pickup)>,
    lights: &Query<(Entity, &Transform, &GameLight)>,
    doors: &Query<(Entity, &Door)>,
    bodies: &Query<(Entity, &Transform, &GuardBrain, &GuardInfo), Without<Carried>>,
) -> Vec<(Candidate, String)> {
    let mut out = Vec::new();
    for (e, t, p) in pickups {
        out.push((
            Candidate {
                entity: e,
                center: t.translation,
                radius: 0.3,
                own: None,
            },
            p.kind.label(),
        ));
    }
    for (e, t, l) in lights {
        if l.lit && l.kind == LightKind::Candle {
            out.push((
                Candidate {
                    entity: e,
                    center: t.translation,
                    radius: 0.3,
                    own: None,
                },
                "Pinch out the candle".to_string(),
            ));
        }
    }
    for (e, d) in doors {
        let verb = if d.open { "Close" } else { "Open" };
        out.push((
            Candidate {
                entity: e,
                center: d.spec.center(d.t),
                radius: 0.7,
                // The collider waits at the end of the swing.
                own: Some(d.spec.bounds(if d.open { 1.0 } else { 0.0 })),
            },
            format!("{verb} the door"),
        ));
    }
    for (e, t, b, info) in bodies {
        if b.0.state.is_incapacitated() {
            out.push((
                Candidate {
                    entity: e,
                    center: t.translation + Vec3::Y * 0.3,
                    radius: 0.6,
                    own: None,
                },
                format!("Pick up {}", info.name),
            ));
        }
    }
    out
}

/// Shot arrows that can be taken and their grab spheres: broadheads and
/// blunt arrows at rest in the world, or in a guard who is down. Nothing is
/// taken from a guard who stands, as nothing else is; a fire arrow is used
/// up when it has burnt out, water and poison arrows at impact.
#[allow(clippy::type_complexity)] // Read-only views of arrows and bodies.
pub fn arrow_candidates(
    arrows: &Query<(Entity, &Transform, &Arrow, Option<&HeldBy>)>,
    bodies: &Query<(Entity, &Transform, &GuardBrain, &GuardInfo), Without<Carried>>,
) -> Vec<(Candidate, String)> {
    let down = |guard: Entity| {
        bodies
            .get(guard)
            .is_ok_and(|(_, _, b, _)| b.0.state.is_incapacitated())
    };
    arrows
        .iter()
        .filter(|(_, _, a, held)| a.stuck && stays(a.kind) && held.is_none_or(|h| down(h.guard)))
        .map(|(e, t, a, _)| {
            (
                Candidate {
                    entity: e,
                    center: arrow_grab_centre(t),
                    radius: ARROW_GRAB,
                    own: None,
                },
                arrow_label(a.kind).to_string(),
            )
        })
        .collect()
}

/// True when the player's body overlaps `b`.
pub fn player_overlaps(feet: Vec3, b: &Aabb) -> bool {
    let body = Aabb {
        min: feet + Vec3::new(-0.3, 0.05, -0.3),
        max: feet + Vec3::new(0.3, 1.7, 0.3),
    };
    body.min.x < b.max.x
        && body.max.x > b.min.x
        && body.min.y < b.max.y
        && body.max.y > b.min.y
        && body.min.z < b.max.z
        && body.max.z > b.min.z
}

/// Chests that can be used and their grab spheres. A chest whose lid is
/// moving offers nothing.
pub fn chest_candidates(
    chests: &Query<(Entity, &Transform, &TreasureChest)>,
) -> Vec<(Candidate, String)> {
    chests
        .iter()
        .filter_map(|(e, t, c)| {
            chest_label(c.name, &c.chest).map(|label| {
                (
                    Candidate {
                        entity: e,
                        center: t.translation,
                        radius: (c.size.x * 0.5).min(0.6),
                        own: None,
                    },
                    label,
                )
            })
        })
        .collect()
}

/// Things lying in open chests and their grab spheres.
pub fn chest_item_candidates(
    chests: &Query<(Entity, &Transform, &TreasureChest)>,
    items: &Query<(Entity, &GlobalTransform, &ChestItem)>,
) -> Vec<(Candidate, String)> {
    chests
        .iter()
        .filter(|(_, _, c)| c.chest.state == rr_core::chest::ChestState::Open)
        .flat_map(|(chest, _, c)| {
            items
                .iter()
                .filter(move |(_, _, i)| i.chest == chest)
                .filter_map(move |(e, t, i)| {
                    c.chest.contents.get(i.index).map(|thing| {
                        (
                            Candidate {
                                entity: e,
                                center: t.transform_point(i.centre),
                                radius: i.radius,
                                own: None,
                            },
                            format!("Take {}", item_label(thing)),
                        )
                    })
                })
        })
        .collect()
}

/// The nearest candidate on the view ray: things in open chests and shot
/// arrows first, because they lie inside the grab sphere of the chest,
/// door or body they are in.
pub fn pick_with_priority(
    eye: Vec3,
    forward: Vec3,
    first: &[(Candidate, String)],
    rest: &[(Candidate, String)],
    boxes: &[Aabb],
) -> Option<(Entity, String)> {
    [first, rest].into_iter().find_map(|list| {
        let spheres: Vec<Candidate> = list.iter().map(|(c, _)| c.clone()).collect();
        pick_focus(eye, forward, &spheres, boxes).map(|i| (list[i].0.entity, list[i].1.clone()))
    })
}

/// Finds what the player looks at, for the prompt.
#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Read-only views of seven kinds of things.
pub fn update_focus(
    state: Res<PlayerState>,
    world: Res<StaticWorld>,
    carrying: Query<(), With<Carried>>,
    pickups: Query<(Entity, &Transform, &Pickup)>,
    lights: Query<(Entity, &Transform, &GameLight)>,
    doors: Query<(Entity, &Door)>,
    bodies: Query<(Entity, &Transform, &GuardBrain, &GuardInfo), Without<Carried>>,
    chests: Query<(Entity, &Transform, &TreasureChest)>,
    chest_items: Query<(Entity, &GlobalTransform, &ChestItem)>,
    link_doors: Query<(Entity, &crate::link_doors::LinkDoor), With<Collider>>,
    arrows: Query<(Entity, &Transform, &Arrow, Option<&HeldBy>)>,
    mut focus: ResMut<Focus>,
) {
    if !carrying.is_empty() {
        *focus = Focus {
            entity: None,
            label: Some("Put the body down".to_string()),
        };
        return;
    }
    let eye = aim_eye(&state, &world.collision);
    let forward = view_forward(state.yaw, state.pitch);
    let mut all = candidates(&pickups, &lights, &doors, &bodies);
    all.extend(chest_candidates(&chests));
    all.extend(crate::link_doors::link_door_candidates(
        &link_doors,
        state.position(),
    ));
    let mut first = chest_item_candidates(&chests, &chest_items);
    first.extend(arrow_candidates(&arrows, &bodies));
    let next = pick_with_priority(eye, forward, &first, &all, &world.collision.boxes);
    let new = Focus {
        entity: next.as_ref().map(|n| n.0),
        label: next.map(|n| n.1),
    };
    if *focus != new {
        *focus = new;
    }
}

/// Text of the interaction prompt, for example "F: Take the bow".
pub fn prompt_text(focus: &Focus, bindings: &InputBindings) -> Option<String> {
    focus
        .label
        .as_ref()
        .map(|l| format!("{}: {l}", bindings.label(Action::Interact)))
}

/// Writes the prompt for the HUD.
pub fn show_prompt(
    focus: Res<Focus>,
    bindings: Res<InputBindings>,
    mut prompt: ResMut<crate::hud::Prompt>,
) {
    let text = prompt_text(&focus, &bindings);
    if prompt.0 != text {
        prompt.0 = text;
    }
}

/// How far in front of the feet a carried body is put down, in metres.
pub const DROP_REACH: f32 = 0.7;
/// Room kept between a body put down and the wall in front of it.
pub const DROP_CLEARANCE: f32 = 0.15;
/// Height above the feet of the line a body is put down along: above
/// floors and doorsteps, through walls and door leaves.
const DROP_HEIGHT: f32 = 0.4;

/// Where a carried body is put down: [`DROP_REACH`] in front of the feet,
/// or short of the first wall or closed door in the way, never behind it.
pub fn drop_point(boxes: &[Aabb], feet: Vec3, forward: Vec3) -> Vec3 {
    let reach = DROP_REACH + DROP_CLEARANCE;
    let from = feet + Vec3::Y * DROP_HEIGHT;
    let to = from + forward * reach;
    let free = boxes
        .iter()
        .filter_map(|b| crate::arrows::segment_aabb(from, to, b))
        .fold(1.0, f32::min)
        * reach;
    feet + forward * (free - DROP_CLEARANCE).clamp(0.0, DROP_REACH)
}

/// Acts on the focus when the interact key is pressed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // One system, many things to use.
pub fn interact(
    mut commands: Commands,
    mut cmds: MessageReader<GameCommand>,
    focus: Res<Focus>,
    state: Res<PlayerState>,
    pickups: Query<(Entity, &Transform, &Pickup)>,
    mut lights: Query<(&Transform, &mut GameLight)>,
    mut doors: Query<&mut Door>,
    mut carried: Query<
        (Entity, &mut Transform, &mut GuardBrain, &GuardInfo),
        (With<Carried>, Without<Pickup>, Without<GameLight>),
    >,
    mut inventory: ResMut<PlayerInventory>,
    mut mission: ResMut<Mission>,
    mut yard: ResMut<YardState>,
    mut notify: MessageWriter<Notify>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
    (mut impacts, mut people, world, occ, arrows, names): (
        MessageWriter<Impact>,
        Query<(&mut GuardBrain, &Transform), Without<Carried>>,
        Res<StaticWorld>,
        Res<Occluders>,
        Query<(Entity, &Arrow, &Transform, Option<&HeldBy>), Without<Carried>>,
        Query<&GuardInfo>,
    ),
) {
    let pressed = cmds.read().filter(|c| **c == GameCommand::Interact).count() > 0;
    if !pressed {
        return;
    }
    let feet = state.position();
    if let Ok((body, mut t, mut brain, info)) = carried.single_mut() {
        t.translation = drop_point(&world.collision.boxes, feet, forward_from_yaw(state.yaw));
        // A save keeps his place from his mind. His next tick brings that up
        // to date, which is too late for a save of this frame.
        brain.0.pos = crate::bridge::v3(eye_of(t.translation, info));
        brain.0.facing = crate::bridge::v3(t.rotation * Vec3::NEG_Z);
        let to = lying_body_point(t.translation);
        watch_body_move(&mut people, carried_body_point(feet), to, &occ);
        commands.entity(body).remove::<Carried>();
        impacts.write(Impact::body(
            t.translation,
            SHOULDER_DROP_SPEED,
            state.surface,
        ));
        return;
    }
    let Some(target) = focus.entity else {
        return;
    };
    if let Ok((e, a, t, _)) = arrows.get(target) {
        match take_arrows(&mut inventory.0, a.kind, 1) {
            Ok(line) => {
                sfx.write(Sfx::at(SoundId::Pickup, t.translation));
                commands.entity(e).despawn();
                notify.write(Notify(line));
            }
            Err(refusal) => {
                notify.write(Notify(refusal));
            }
        }
        return;
    }
    if let Ok((e, t, p)) = pickups.get(target) {
        match take(&mut inventory.0, &p.kind) {
            Ok(line) => notify.write(Notify(line)),
            Err(refusal) => {
                notify.write(Notify(refusal));
                return;
            }
        };
        if let PickupKind::Loot { value, .. } = p.kind {
            mission.0.add_loot(value);
        }
        // Keys jingle like coins.
        let sound = match p.kind {
            PickupKind::Loot { .. } | PickupKind::Key { .. } => SoundId::CoinJingle,
            _ => SoundId::Pickup,
        };
        sfx.write(Sfx::at(sound, t.translation));
        if let Some(objective) = objective_for(&p.id) {
            mission.0.complete(objective);
        }
        // Campaign items complete the objective that shares their id.
        mission.0.complete(&p.id);
        yard.collected.insert(p.id.clone());
        commands.entity(e).despawn();
        return;
    }
    if let Ok((t, mut light)) = lights.get_mut(target) {
        light.lit = false;
        yard.doused_by_player = true;
        sfx.write(Sfx::at(SoundId::Hiss, t.translation));
        notify.write(Notify("Psst. Out it goes.".to_string()));
        return;
    }
    if let Ok(mut door) = doors.get_mut(target) {
        let wanted = !door.open;
        let blocking = door.spec.bounds(if wanted { 1.0 } else { 0.0 });
        if player_overlaps(feet, &blocking) {
            notify.write(Notify("Step back first.".to_string()));
            return;
        }
        door.open = wanted;
        let hinge = door.spec.hinge;
        noise.write(Noise(NoiseEvent::new(
            NoiseKind::Door,
            crate::bridge::v3(hinge),
        )));
        sfx.write(Sfx::at(SoundId::DoorCreak, hinge));
        return;
    }
    // Chests answer the same press in their own system.
    let body = people.get(target).ok().zip(names.get(target).ok());
    let Some(((_, root), info)) = body.filter(|_| carried.is_empty()) else {
        return;
    };
    let root = *root;
    let from = lying_body_point(root.translation);
    watch_body_move(&mut people, from, carried_body_point(feet), &occ);
    commands.entity(target).insert(Carried);
    let (taken, dropped) = pull_arrows(
        &mut commands,
        &mut inventory.0,
        &arrows,
        &world,
        target,
        (&root, slip::half_width(&info.look())),
    );
    if taken > 0 {
        sfx.write(Sfx::at(SoundId::Pickup, root.translation));
    }
    if let Some(line) = pull_note(&info.name, taken, dropped) {
        notify.write(Notify(line));
    }
}

/// Pulls the arrows out of the body `guard`, who lies at `root`, `width`
/// wide on each side of his middle: each that fits goes into the quiver, the
/// rest lie beside him where one that slips out of him would lie
/// ([`slip::beside`]). Returns how many were taken and how many did not fit.
#[allow(clippy::type_complexity)] // The arrows, read only.
fn pull_arrows(
    commands: &mut Commands,
    inventory: &mut Inventory,
    arrows: &Query<(Entity, &Arrow, &Transform, Option<&HeldBy>), Without<Carried>>,
    world: &StaticWorld,
    guard: Entity,
    (root, width): (&Transform, f32),
) -> (u32, u32) {
    let (mut taken, mut dropped) = (0, 0);
    let held = arrows
        .iter()
        .filter_map(|(e, a, _, h)| Some((e, a, h.filter(|h| h.guard == guard)?)));
    for (e, a, held) in held {
        if inventory.add_arrows(a.kind, 1) == 1 {
            taken += 1;
            commands.entity(e).despawn();
            continue;
        }
        dropped += 1;
        // His hold and the place in one command, so no system sees the one
        // without the other.
        let lies = slip::beside(&world.collision.boxes, &world.stuff, root, width, held);
        commands.entity(e).remove::<HeldBy>().try_insert(lies);
    }
    (taken, dropped)
}

/// Every guard who watched a body move from `from` to `to` keeps it as the
/// same body ([`follow_moved_body`]).
fn watch_body_move(
    people: &mut Query<(&mut GuardBrain, &Transform), Without<Carried>>,
    from: V3,
    to: V3,
    occ: &Occluders,
) {
    for (mut brain, _) in people {
        follow_moved_body(&mut brain.0, from, to, &occ.0);
    }
}

/// Drops the arrows stuck in the box a door is about to leave. A press says
/// at once where the door goes, and [`swing_doors`] moves the leaf in the
/// next tick; a save in between would keep the arrows in a leaf that a load
/// puts at its new end.
#[allow(clippy::type_complexity)] // Doors and arrows, kept apart.
pub fn clear_turning_leaves(
    mut commands: Commands,
    world: Res<StaticWorld>,
    doors: Query<(&Door, &Transform, &Collider)>,
    mut arrows: Query<(Entity, &Arrow, &mut Transform), (Without<Door>, Without<HeldBy>)>,
) {
    for (door, t, collider) in &doors {
        if let Some(leaf) = box_left_behind(door, t, collider) {
            drop_leaf_arrows(&mut commands, &world, &leaf, arrows.iter_mut());
        }
    }
}

/// The box a door still has at the end it is leaving, when its collider is
/// not yet at the end it goes to.
fn box_left_behind(door: &Door, t: &Transform, collider: &Collider) -> Option<Aabb> {
    let target = if door.open { 1.0 } else { 0.0 };
    let b = door.spec.bounds(target);
    let there = collider.half_extents == (b.max - b.min) * 0.5 && t.translation == b.center();
    (!there).then(|| door.spec.bounds(1.0 - target))
}

/// Drops the arrows stuck in `leaf` to the ground on the side they came
/// from. One that lies at its foot has dropped already.
fn drop_leaf_arrows<'a>(
    commands: &mut Commands,
    world: &StaticWorld,
    leaf: &Aabb,
    arrows: impl Iterator<Item = (Entity, &'a Arrow, Mut<'a, Transform>)>,
) {
    for (arrow, a, mut at) in arrows {
        let above_ground = at.translation.y > leaf.min.y + 0.01;
        if a.stuck && above_ground && in_leaf(leaf, at.translation) {
            let lies = off_leaf(world, leaf, at.translation, at.rotation * Vec3::NEG_Z);
            drop_off(commands, arrow, &mut at, lies);
        }
    }
}

/// Swings doors and moves their collision box at the ends of the swing.
/// When the box jumps to the end the door swings to, the arrows stuck in
/// the box it leaves drop to the ground on the side they came from: as a
/// leaf starts to swing from an end, and as a door turns back half way
/// (D10 of plan v0.10.0).
#[allow(clippy::type_complexity)] // Doors, leaves and arrows, kept apart.
pub fn swing_doors(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<StaticWorld>,
    mut doors: Query<(&mut Door, &mut Transform, &mut Collider)>,
    mut leaves: Query<(&DoorLeaf, &mut Transform), (Without<Door>, Without<Arrow>)>,
    mut arrows: Query<
        (Entity, &Arrow, &mut Transform),
        (Without<Door>, Without<DoorLeaf>, Without<HeldBy>),
    >,
) {
    let dt = time.delta_secs();
    for (mut door, mut t, mut collider) in &mut doors {
        let target = if door.open { 1.0 } else { 0.0 };
        let step = (target - door.t).clamp(-DOOR_SPEED * dt, DOOR_SPEED * dt);
        if step == 0.0 {
            continue;
        }
        door.t += step;
        // The blocking box jumps to the end state at once, so nothing can
        // walk through the half-open door's sweep.
        if let Some(leaf) = box_left_behind(&door, &t, &collider) {
            drop_leaf_arrows(&mut commands, &world, &leaf, arrows.iter_mut());
            let b = door.spec.bounds(target);
            collider.half_extents = (b.max - b.min) * 0.5;
            t.translation = b.center();
        }
        for (leaf, mut lt) in &mut leaves {
            if leaf.0 == door.spec.id {
                lt.translation = door.spec.center(door.t);
                lt.rotation = door.spec.rotation(door.t);
            }
        }
    }
}

/// Sets the player's speed factor, the only place that does: injuries slow
/// the player, and so does a body on the shoulder.
pub fn set_speed_factor(
    health: Res<PlayerHealth>,
    carried: Query<(), With<Carried>>,
    mut speed: ResMut<SpeedFactor>,
) {
    let load = if carried.is_empty() { 1.0 } else { CARRY_SPEED };
    speed.0 = health.0.speed_multiplier() * load;
}

/// Keeps a carried body on the player's shoulder.
pub fn carry_body(state: Res<PlayerState>, mut carried: Query<&mut Transform, With<Carried>>) {
    for mut t in &mut carried {
        let right = right_from_yaw(state.yaw);
        t.translation = state.position() + right * 0.25 + Vec3::Y * 1.05;
        t.rotation = Quat::from_rotation_y(state.yaw + std::f32::consts::FRAC_PI_2);
    }
}

/// Wobbles and tips the dummy.
pub fn animate_dummy(time: Res<Time>, mut dummies: Query<(&mut Dummy, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut d, mut t) in &mut dummies {
        d.wobble = (d.wobble - dt).max(0.0);
        let lean = if d.down {
            1.35
        } else {
            (d.wobble * 18.0).sin() * d.wobble * 0.3
        };
        t.rotation = Quat::from_rotation_x(-lean);
    }
}

/// Using things in the yard.
#[derive(Debug, Default)]
pub struct InteractPlugin;

impl Plugin for InteractPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerInventory>()
            .init_resource::<ModelLibrary>()
            .init_resource::<Mission>()
            .init_resource::<YardState>()
            .init_resource::<Focus>()
            .add_message::<Sfx>()
            .add_message::<Noise>()
            .add_message::<Impact>()
            .add_systems(
                crate::level::LevelBuild,
                spawn_interactables.after(crate::level::SpawnLevel),
            )
            // A pickup shows on the status line in the frame it is taken. A
            // save or load of the same frame comes after it, with its
            // commands done: an arrow is saved in the quiver or in the
            // world, never in both.
            .add_systems(
                Update,
                (
                    update_focus,
                    show_prompt,
                    interact,
                    clear_turning_leaves,
                    animate_dummy,
                )
                    .chain()
                    .before(crate::equipment::show_equipment)
                    .before(crate::savegame::queue_save_ops),
            )
            // The slow match of a fire-arrow bundle: a pickup's look, kept
            // here with the pickups it belongs to.
            .add_systems(Update, crate::models::pickups::glow_slow_matches)
            .add_systems(
                FixedUpdate,
                (
                    set_speed_factor.before(simulate_player),
                    (swing_doors, carry_body).after(simulate_player),
                ),
            )
            // A door that moves in a fixed tick blocks the walk grid before
            // the guards move in the same tick (D11).
            .add_systems(
                FixedUpdate,
                crate::level::sync_static_world
                    .after(swing_doors)
                    .before(crate::guards::GuardUpdate),
            );
    }
}

#[cfg(test)]
mod tests;
