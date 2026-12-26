// SPDX-License-Identifier: GPL-3.0-or-later
//! Mission levels built from the campaign layouts.
//!
//! `rr_core::campaign` describes "The Merchant's Mansion" and "The Guild
//! Warehouse" as engine-free boxes and points. This module turns such a
//! layout into the same kinds of entities the tutorial yard uses:
//! textured boxes with [`Collider`]s, [`Ladder`] volumes, [`SurfaceZone`]s,
//! flickering lights with a [`GameLight`] and a [`Flame`] each, plus the
//! [`LevelLayout`](crate::level::blueprint::LevelLayout) resource with the
//! spawn point and the extraction zone.
//!
//! Characters and items are not spawned here: the systems that spawn them
//! read the level's layout. Doors are
//! [`MissionDoor`] entities; closed ones carry a [`Collider`].
//!
//! [`SelectedMission`] picks the level at startup; the tutorial stays the
//! default and is still built by [`crate::level::LevelPlugin`].

pub mod convert;
pub mod dress;
pub mod look;
pub mod roof;
pub mod scene;
pub mod wear;

use crate::collision::Aabb;
use crate::graphics::FineDetail;
use crate::level::blueprint::{Blueprint, Stuff};
use crate::level::mesh::{MeshData, box_data, to_mesh};
use crate::level::stuff::{Coverings, coverings};
use crate::level::{
    Collider, Flame, GameLight, Ladder, LevelBlueprint, LevelBuild, SpawnLevel, SurfaceZone,
    game_light, spawn_level, with_tangents,
};
use crate::models::flame::FlameLook;
use crate::models::geom::{append, transformed};
use crate::models::{ModelLibrary, spawn_prop as spawn_model};
use crate::textures::{GameMaterials, Mat};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use look::Look;
use rr_core::campaign::layout::DoorAccess;
use rr_core::campaign::{self, MissionId};
use scene::{MissionScene, SceneBox, SceneProp};
use std::collections::{HashMap, HashSet};

/// The mission whose level is built at startup.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedMission(pub MissionId);

impl Default for SelectedMission {
    fn default() -> Self {
        Self(MissionId::Tutorial)
    }
}

/// The mission level in play and its full description.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct MissionLevel {
    /// Which mission.
    pub mission: MissionId,
    /// Everything that was spawned.
    pub scene: MissionScene,
}

/// A door of a mission level, centred on its opening (closed doors: on
/// their leaf, which carries the [`Collider`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionDoor {
    /// Piece id from the layout.
    pub id: &'static str,
    /// How it can be passed.
    pub access: DoorAccess,
    /// Standing open.
    pub open: bool,
}

/// A visible part of a door, for whoever animates it later.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorLeaf {
    /// Id of the door.
    pub door: &'static str,
}

/// A window opening of a mission level.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionWindow {
    /// Piece id from the layout.
    pub id: &'static str,
}

/// Reaching this box with the required objectives done ends the mission.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ExtractionZone {
    /// The zone.
    pub aabb: Aabb,
}

/// Marks the signs of age on the walls (WISH-089). They only draw: none
/// carries a [`Collider`], [`Ladder`], [`SurfaceZone`] or [`GameLight`].
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct MissionWear;

/// Marks the rolled seams of a lead roof. They only draw, like
/// [`MissionWear`], but show on every preset.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct LeadSeams;

/// Marks every entity spawned for a mission level.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissionGeometry;

/// Builds the scene of the selected mission and hands its points of
/// interest to the level spawner in place of the tutorial yard.
pub fn select_level(
    mut commands: Commands,
    selected: Res<SelectedMission>,
    mut level: ResMut<LevelBlueprint>,
) {
    let Some(layout) = campaign::layout(selected.0) else {
        return;
    };
    let scene = convert::build_scene(dress::Theme::for_mission(selected.0), &layout);
    level.0 = Blueprint {
        solids: Vec::new(),
        blockers: Vec::new(),
        props: Vec::new(),
        lights: Vec::new(),
        ladders: Vec::new(),
        zones: Vec::new(),
        doors: Vec::new(),
        plants: rr_core::campaign::plants(selected.0),
        layout: scene.layout.clone(),
    };
    commands.insert_resource(MissionLevel {
        mission: selected.0,
        scene,
    });
}

/// Vertices of a gable prism (no bottom face) centred on its base.
pub fn gable_data(
    half_length: f32,
    half_width: f32,
    height: f32,
    along_x: bool,
    origin: Vec3,
    tile: f32,
) -> MeshData {
    // Work in (length, y, width) and swap for ridges along Z.
    let p = |l: f32, y: f32, w: f32| {
        if along_x {
            Vec3::new(l, y, w)
        } else {
            Vec3::new(w, y, l)
        }
    };
    let (hl, hw, h) = (half_length, half_width, height);
    let mut data = MeshData::default();
    let faces: [Vec<Vec3>; 4] = [
        vec![p(-hl, 0.0, -hw), p(-hl, 0.0, hw), p(-hl, h, 0.0)],
        vec![p(hl, 0.0, -hw), p(hl, h, 0.0), p(hl, 0.0, hw)],
        vec![
            p(-hl, 0.0, -hw),
            p(-hl, h, 0.0),
            p(hl, h, 0.0),
            p(hl, 0.0, -hw),
        ],
        vec![
            p(-hl, 0.0, hw),
            p(hl, 0.0, hw),
            p(hl, h, 0.0),
            p(-hl, h, 0.0),
        ],
    ];
    for corners in faces {
        let base = data.positions.len() as u32;
        let mut n = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize();
        // Faces point away from the prism's middle.
        let middle = Vec3::new(0.0, h * 0.3, 0.0);
        let outward = n.dot(corners[0] - middle) > 0.0;
        if !outward {
            n = -n;
        }
        let u_dir = if n.y.abs() > 0.99 {
            Vec3::X
        } else {
            Vec3::Y.cross(n).normalize()
        };
        let v_dir = n.cross(u_dir);
        for c in &corners {
            let world = origin + *c;
            data.positions.push(c.to_array());
            data.normals.push(n.to_array());
            data.uvs
                .push([world.dot(u_dir) / tile, -world.dot(v_dir) / tile]);
            data.tangents.push([u_dir.x, u_dir.y, u_dir.z, 1.0]);
        }
        for i in 1..corners.len() as u32 - 1 {
            if outward {
                data.indices.extend([base, base + i, base + i + 1]);
            } else {
                data.indices.extend([base, base + i + 1, base + i]);
            }
        }
    }
    data
}

/// The materials of every look.
fn palette(
    materials: &mut Assets<StandardMaterial>,
    painted: &GameMaterials,
) -> HashMap<Look, Handle<StandardMaterial>> {
    Look::ALL
        .into_iter()
        .map(|l| (l, materials.add(look_material(l, painted))))
        .collect()
}

/// The material of a look from the whole palette: the ironwork of the
/// missions (bars, straps, brackets) is the worn outdoor iron (WISH-088),
/// every other look as [`Look::material_with`] makes it.
pub fn look_material(look: Look, painted: &GameMaterials) -> StandardMaterial {
    match look {
        Look::Iron => painted.material(Mat::RustyIron),
        _ => look.material_with(&painted.images, &painted.scans),
    }
}

/// Spawns the entities of the mission level, if one was selected.
pub fn spawn_mission_level(
    mut commands: Commands,
    level: Option<Res<MissionLevel>>,
    painted: Res<GameMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut library: ResMut<ModelLibrary>,
) {
    let Some(level) = level else {
        return;
    };
    let scene = &level.scene;
    let looks = palette(&mut materials, &painted);
    let in_pieces: HashSet<usize> = scene.wear.drawn_in_pieces().map(|c| c.index).collect();
    for (i, b) in scene.boxes.iter().enumerate() {
        if !in_pieces.contains(&i) {
            spawn_box(&mut commands, &mut meshes, &looks, b, MissionGeometry);
        } else if b.collide {
            // A crumbled wall is drawn in pieces; it still blocks whole.
            let bare = SceneBox { look: None, ..*b };
            spawn_box(&mut commands, &mut meshes, &looks, &bare, MissionGeometry);
        }
    }
    if !scene.seams.is_empty() {
        let rolls = roof::seams_mesh(&scene.seams, Look::Lead.tile());
        commands.spawn((
            Mesh3d(meshes.add(to_mesh(rolls))),
            MeshMaterial3d(looks[&Look::Lead].clone()),
            Transform::IDENTITY,
            NotShadowCaster,
            LeadSeams,
            MissionGeometry,
        ));
    }
    let paint = |look: Look| (looks[&look].clone(), look.tile());
    spawn_weathering(
        &mut commands,
        &mut meshes,
        (&paint, &painted),
        (&scene.boxes, &scene.wear),
        (MissionGeometry, MissionWear),
    );
    for prop in &scene.props {
        spawn_prop(
            &mut commands,
            &mut meshes,
            &looks,
            (&mut library, &painted),
            prop,
        );
    }
    for l in &scene.lights {
        commands.spawn((
            game_light(
                GameLight {
                    id: l.id,
                    kind: l.kind,
                    radius: l.radius,
                    intensity: l.intensity,
                    lit: true,
                },
                l.position,
            ),
            MissionGeometry,
        ));
    }
    for ladder in &scene.ladders {
        commands.spawn((
            Transform::from_translation(ladder.center()),
            Ladder {
                half_extents: (ladder.max - ladder.min) * 0.5,
            },
            MissionGeometry,
        ));
    }
    for z in &scene.zones {
        commands.spawn((
            SurfaceZone {
                surface: z.surface,
                aabb: z.bounds,
            },
            MissionGeometry,
        ));
    }
    for d in &scene.doors {
        let marker = MissionDoor {
            id: d.id,
            access: d.access,
            open: d.open,
        };
        let mut e = commands.spawn((marker, MissionGeometry));
        match d.blocker {
            Some(leaf) => e.insert((
                Transform::from_translation(leaf.center()),
                Collider {
                    half_extents: (leaf.max - leaf.min) * 0.5,
                    stuff: Stuff::Wood,
                },
            )),
            None => e.insert(Transform::from_translation(d.opening.center())),
        };
        for leaf in &d.leaves {
            spawn_model(
                &mut commands,
                &mut library,
                &mut meshes,
                &painted,
                leaf.kind,
                leaf.at,
                leaf.yaw,
                DoorLeaf { door: d.id },
            );
        }
    }
    commands.spawn((Coverings(coverings(&scene.boxes)), MissionGeometry));
    for w in &scene.windows {
        commands.spawn((
            MissionWindow { id: w.id },
            Transform::from_translation(w.opening.center()),
            MissionGeometry,
        ));
    }
    commands.spawn((
        ExtractionZone {
            aabb: scene.extraction,
        },
        Transform::from_translation(scene.extraction.center()),
        MissionGeometry,
    ));
}

/// Spawns the signs of age (WISH-089) of a level whose boxes are
/// `boxes`, shared by the missions and the yard: the boxes drawn in
/// pieces (chipped caps and plinths, crumbled wall tops) at every preset,
/// the stains and the rubble as [`FineDetail`]. `paint` gives the
/// material and texture tile of a look. One merged mesh per look, and one
/// for the stains and cracks of each face and few metres (see
/// [`wear::stain_pieces`]), keeps the draw calls few. None of it collides.
/// Every entity carries `tag`.
pub fn spawn_weathering(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    (paint, painted): (
        &dyn Fn(Look) -> (Handle<StandardMaterial>, f32),
        &GameMaterials,
    ),
    (boxes, wear): (&[SceneBox], &wear::Weathering),
    tag: impl Bundle + Clone,
) {
    for look in Look::ALL {
        let mut chips = MeshData::default();
        let worn: Vec<_> = wear
            .drawn_in_pieces()
            .filter(|c| boxes[c.index].look == Some(look))
            .collect();
        let mut stones = MeshData::default();
        let rubble: Vec<_> = wear.rubble.iter().filter(|r| r.look == look).collect();
        if worn.is_empty() && rubble.is_empty() {
            continue;
        }
        let (material, tile) = paint(look);
        for c in worn {
            append(&mut chips, &wear.mesh_of(c, tile));
        }
        for r in rubble {
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(r.yaw), r.center);
            append(
                &mut stones,
                &transformed(&lying(box_data(r.half, r.center, tile)), m),
            );
        }
        if !chips.indices.is_empty() {
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(chips))),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                tag.clone(),
            ));
        }
        if !stones.indices.is_empty() {
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(stones))),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                tag.clone(),
                FineDetail,
                NotShadowCaster,
            ));
        }
    }
    for stains in wear::stain_meshes(wear, &painted.tones) {
        commands.spawn((
            Mesh3d(meshes.add(stains)),
            MeshMaterial3d(painted.weathering.clone()),
            Transform::IDENTITY,
            tag.clone(),
            FineDetail,
            NotShadowCaster,
        ));
    }
}

/// A box mesh without its bottom face, for a stone that lies on the floor.
fn lying(mut b: MeshData) -> MeshData {
    // The bottom is the last of the six faces: four corners, two triangles.
    let keep = b.positions.len() - 4;
    b.positions.truncate(keep);
    b.normals.truncate(keep);
    b.uvs.truncate(keep);
    b.tangents.truncate(keep);
    b.indices.truncate(b.indices.len() - 6);
    b
}

/// Spawns one box: a mesh unless invisible, a collider if it blocks.
fn spawn_box(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    looks: &HashMap<Look, Handle<StandardMaterial>>,
    b: &SceneBox,
    tag: impl Component,
) {
    let mut e = commands.spawn((
        Transform::from_translation(b.center).with_rotation(b.rotation),
        tag,
    ));
    if let Some(look) = b.look {
        let origin = if b.rotation == Quat::IDENTITY {
            b.center
        } else {
            Vec3::ZERO
        };
        e.insert((
            Mesh3d(meshes.add(to_mesh(box_data(b.half, origin, look.tile())))),
            MeshMaterial3d(looks[&look].clone()),
        ));
    }
    if b.collide {
        e.insert(Collider {
            half_extents: b.half,
            stuff: b.stuff,
        });
    }
    if !b.casts_shadow {
        e.insert(NotShadowCaster);
    }
}

/// Spawns a prop mesh; models come from the shared library.
fn spawn_prop(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    looks: &HashMap<Look, Handle<StandardMaterial>>,
    (library, painted): (&mut ModelLibrary, &GameMaterials),
    prop: &SceneProp,
) {
    match *prop {
        SceneProp::Cylinder {
            center,
            radius,
            height,
            rotation,
            look,
            casts_shadow,
        } => {
            let mut e = commands.spawn((
                Mesh3d(meshes.add(with_tangents(Cylinder::new(radius, height).into()))),
                MeshMaterial3d(looks[&look].clone()),
                Transform::from_translation(center).with_rotation(rotation),
                MissionGeometry,
            ));
            if !casts_shadow {
                e.insert(NotShadowCaster);
            }
        }
        SceneProp::Ball {
            center,
            radius,
            scale,
            look,
        } => {
            commands.spawn((
                Mesh3d(meshes.add(with_tangents(Sphere::new(radius).into()))),
                MeshMaterial3d(looks[&look].clone()),
                Transform::from_translation(center).with_scale(scale),
                MissionGeometry,
            ));
        }
        SceneProp::Flame {
            light_id,
            kind,
            center,
            radius: _,
        } => {
            // Drawn by its tongues (see crate::models::flame).
            commands.spawn((
                Transform::from_translation(center),
                Flame { light_id },
                FlameLook::for_light(kind, light_id),
                NotShadowCaster,
                Visibility::Inherited,
                MissionGeometry,
            ));
        }
        SceneProp::Model { kind, at, yaw } => {
            spawn_model(
                commands,
                library,
                meshes,
                painted,
                kind,
                at,
                yaw,
                MissionGeometry,
            );
        }
        SceneProp::Fabric {
            fabric,
            at,
            yaw,
            look,
        } => {
            commands.spawn((
                Mesh3d(library.fabric(fabric, look.tile(), meshes)),
                MeshMaterial3d(looks[&look].clone()),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
                MissionGeometry,
            ));
        }
        SceneProp::Gable {
            base,
            along_x,
            half_length,
            half_width,
            height,
            look,
        } => {
            let data = gable_data(half_length, half_width, height, along_x, base, look.tile());
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(data))),
                MeshMaterial3d(looks[&look].clone()),
                Transform::from_translation(base),
                MissionGeometry,
            ));
        }
    }
}

/// Builds the selected mission level at startup.
#[derive(Debug, Default)]
pub struct MissionLevelPlugin;

impl Plugin for MissionLevelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedMission>()
            .init_resource::<ModelLibrary>()
            .add_systems(
                LevelBuild,
                (
                    select_level.before(spawn_level),
                    spawn_mission_level.in_set(SpawnLevel).after(select_level),
                ),
            );
    }
}

#[cfg(test)]
mod tests;
