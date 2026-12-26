// SPDX-License-Identifier: GPL-3.0-or-later
//! The tutorial yard: layout data, meshes and the engine spawner.
//!
//! [`LevelPlugin`] spawns the level of [`LevelBlueprint`] (by default
//! [`blueprint::practice_yard`]) at startup: textured
//! boxes and props, static [`Collider`] boxes, [`Ladder`] volumes,
//! [`SurfaceZone`] floors, candles, torches and braziers as steady
//! [`GameLight`] entities with a flickering point light as child (see
//! [`game_light`]), and cool [`Moonlight`]. It keeps a [`StaticWorld`]
//! snapshot of the collision data for the player controller and flickers
//! the flames.
//!
//! A level is built by running the [`LevelBuild`] schedule; every plugin
//! that spawns level content adds its systems there. [`build_level`] runs
//! it, tags each new root entity with [`LevelEntity`] and then runs
//! [`LevelBuilt`]. [`clear_level`] removes the tagged entities again, so
//! the game can swap levels without restarting.

pub mod blueprint;
#[cfg(test)]
mod compat_tests;
pub mod mesh;
pub mod stuff;

use crate::collision::{Aabb, CollisionWorld};
use crate::graphics::FineDetail;
use crate::mission_level::look::Look;
use crate::mission_level::{MissionWear, spawn_weathering, wear};
use crate::models::flame::FlameLook;
use crate::models::foliage::prop_kind;
use crate::models::{ModelLibrary, spawn_prop as spawn_model};
use crate::player::motor::LadderVolume;
use crate::textures::noise::value_noise;
use crate::textures::{BuildMaterials, GameMaterials, Mat};
use bevy::ecs::observer::Observer;
use bevy::ecs::resource::IsResource;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster,
};
use bevy::prelude::*;
use blueprint::{Blueprint, LightKind, Prop, Stuff, SurfaceKind, ZoneSpec};
use rr_core::foliage::{Cover, Plant};
use std::collections::HashSet;

/// A static axis-aligned collision box centred on the entity's translation.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Collider {
    /// Half size along each axis.
    pub half_extents: Vec3,
    /// What the box is made of, as an arrow meets it (D10).
    pub stuff: Stuff,
}

/// A climbable volume centred on the entity's translation.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Ladder {
    /// Half size along each axis.
    pub half_extents: Vec3,
}

/// Gameplay view of a light: where it reaches and whether it burns.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GameLight {
    /// Stable id from the level data.
    pub id: u32,
    /// Candle, torch or brazier.
    pub kind: LightKind,
    /// Gameplay reach in metres.
    pub radius: f32,
    /// Relative brightness (a brazier is 1).
    pub intensity: f32,
    /// Burning; an extinguished light gives no light.
    pub lit: bool,
}

/// A bush or loose hedge the player can hide in (see
/// [`rr_core::foliage`]). Spawned with the plant; read by `stealth` and
/// `audio`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FoliageCover(pub Cover);

/// A floor area with a footstep surface.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SurfaceZone {
    /// Surface material.
    pub surface: SurfaceKind,
    /// Covered space.
    pub aabb: Aabb,
}

/// Visible flame belonging to a light; hidden when the light is out.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flame {
    /// Id of the owning [`GameLight`].
    pub light_id: u32,
}

/// Gentle, deterministic flicker of a rendered point light.
///
/// It sits on the light child of a [`GameLight`] (see [`game_light`]) and
/// moves only that child, so the rules never see the flame dance.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Flicker {
    /// Rendered intensity in lumens when burning steadily.
    pub lumens: f32,
    /// Per-light variation.
    pub seed: u32,
}

/// A level light: the steady [`GameLight`] entity at `position`, which the
/// rules read (light field, dousing, snuffing, autoplay), with the rendered
/// [`PointLight`] as its only child. The flicker moves just the child, so
/// the player's exposure never depends on the frame clock. The lamp starts
/// without a shadow map; [`crate::graphics`] picks the shadowed lamps.
pub fn game_light(game: GameLight, position: Vec3) -> impl Bundle {
    let [r, g, b] = game.kind.color();
    (
        Transform::from_translation(position),
        Visibility::default(),
        game,
        children![(
            PointLight {
                color: Color::srgb(r, g, b),
                intensity: game.kind.lumens(),
                range: game.kind.range(),
                radius: game.kind.flame_size(),
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Flicker {
                lumens: game.kind.lumens(),
                seed: game.id.wrapping_mul(7919),
            },
        )],
    )
}

/// The moonlight: the one directional light of a level.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moonlight;

/// The level description in use.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LevelBlueprint(pub Blueprint);

impl Default for LevelBlueprint {
    fn default() -> Self {
        Self(blueprint::practice_yard())
    }
}

/// Collision data gathered from the level entities, for movement code.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct StaticWorld {
    /// Solid boxes.
    pub collision: CollisionWorld,
    /// Ladder volumes.
    pub ladders: Vec<LadderVolume>,
    /// Floor zones in spawn order.
    pub zones: Vec<ZoneSpec>,
    /// What each box of `collision` is made of, same index (D10).
    pub stuff: Vec<Stuff>,
    /// The drawn coverings over the colliders' faces (see [`stuff`]).
    pub coverings: Vec<stuff::Covering>,
}

/// Noise cells per second of the fast flame flutter. Value noise turns
/// direction at about two thirds of its cells, so 21 cells give a flutter
/// of about 7 to 9 Hz, in the 6 to 10 Hz range of a real flame.
pub const FLUTTER_RATE: f32 = 21.0;

/// Largest sideways drift of a flame's light in metres.
pub const JITTER_SIDE: f32 = 0.012;

/// Largest rise or fall of a flame's light in metres.
pub const JITTER_RISE: f32 = 0.015;

/// Brightness factor of a flame at time `t` seconds; stays in `[0.84, 1.06]`.
/// A slow swell (about 0.6 Hz) carries a fast flutter ([`FLUTTER_RATE`]).
pub fn flicker(t: f32, seed: u32) -> f32 {
    let slow = value_noise(t * 1.7, seed as f32 * 0.37, 4096, seed);
    let fast = value_noise(t * FLUTTER_RATE, 11.0, 4096, seed ^ 0xF1A);
    0.84 + 0.14 * slow + 0.08 * fast
}

/// How far a flame's light sits from its resting point at time `t`.
///
/// The light rises when the flame burns taller (the same [`flicker`]
/// value that stretches the flame cards, see [`crate::models::flame`]) and
/// drifts sideways with the flutter. The drift stays within
/// [`JITTER_SIDE`] and [`JITTER_RISE`]: enough to make shadows tremble.
/// It moves only the rendered light (see [`game_light`]); the rules never
/// see it.
pub fn flicker_offset(t: f32, seed: u32) -> Vec3 {
    let up = (flicker(t, seed) - 0.95) / 0.11;
    let x = 2.0 * value_noise(t * FLUTTER_RATE, 5.0, 4096, seed ^ 0x51DE) - 1.0;
    let z = 2.0 * value_noise(t * FLUTTER_RATE, 13.0, 4096, seed ^ 0x51DF) - 1.0;
    Vec3::new(x * JITTER_SIDE, up * JITTER_RISE, z * JITTER_SIDE)
}

/// Sky colour behind the yard.
pub const NIGHT_SKY: Color = Color::srgb(0.012, 0.016, 0.03);

/// Height of the moon above the horizon in degrees: low enough to hang in
/// view over the yard wall at eye level.
pub const MOON_ELEVATION_DEG: f32 = 22.0;

/// Compass bearing of the moon in degrees, clockwise from north (-Z):
/// the north-west.
pub const MOON_BEARING_DEG: f32 = 315.0;

/// Direction the moonlight travels: from the moon at [`MOON_BEARING_DEG`]
/// and [`MOON_ELEVATION_DEG`] down into the level.
pub fn moon_direction() -> Vec3 {
    let elevation = MOON_ELEVATION_DEG.to_radians();
    let bearing = MOON_BEARING_DEG.to_radians();
    let towards_moon = Vec3::new(
        bearing.sin() * elevation.cos(),
        elevation.sin(),
        -bearing.cos() * elevation.cos(),
    );
    -towards_moon
}

/// The material a worn piece or a fallen stone of the yard is drawn in:
/// its wall's, as [`wear::blueprint_boxes`] gave it a look.
fn wear_mat(look: Look) -> Mat {
    match look {
        Look::StoneTrim => Mat::StoneTrim,
        Look::Plaster => Mat::Plaster,
        _ => Mat::Limestone,
    }
}

/// Spawns every entity of the level.
pub fn spawn_level(
    mut commands: Commands,
    level: Res<LevelBlueprint>,
    palette: Res<GameMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut library: ResMut<ModelLibrary>,
) {
    let bp = &level.0;
    // The signs of age (WISH-089), planned like a mission's.
    let boxes = wear::blueprint_boxes(bp);
    let weathering = wear::plan(
        &wear::blueprint_site(bp, &boxes),
        wear::seed_of(&bp.layout.name),
    );
    let in_pieces: HashSet<usize> = weathering.drawn_in_pieces().map(|c| c.index).collect();
    for (i, s) in bp.solids.iter().enumerate() {
        if in_pieces.contains(&i) {
            // Drawn in pieces below; a crumbled wall still blocks whole.
            if s.collide {
                commands.spawn((
                    Transform::from_translation(s.center).with_rotation(s.rotation),
                    Collider {
                        half_extents: s.half,
                        stuff: Stuff::of_mat(s.mat),
                    },
                ));
            }
            continue;
        }
        let origin = if s.rotation == Quat::IDENTITY {
            s.center
        } else {
            Vec3::ZERO
        };
        let mesh = meshes.add(mesh::to_mesh(mesh::box_data(
            s.half,
            origin,
            s.mat.world_size(),
        )));
        let mut e = commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(palette.get(s.mat)),
            Transform::from_translation(s.center).with_rotation(s.rotation),
        ));
        if s.collide {
            e.insert(Collider {
                half_extents: s.half,
                stuff: Stuff::of_mat(s.mat),
            });
        }
        if !s.casts_shadow {
            e.insert(NotShadowCaster);
        }
        if s.fine_detail {
            e.insert(FineDetail);
        }
    }
    let paint = |look: Look| (palette.get(wear_mat(look)), wear_mat(look).world_size());
    spawn_weathering(
        &mut commands,
        &mut meshes,
        (&paint, &palette),
        (&boxes, &weathering),
        MissionWear,
    );
    for b in &bp.blockers {
        commands.spawn((
            Transform::from_translation(b.aabb.center()),
            Collider {
                half_extents: (b.aabb.max - b.aabb.min) * 0.5,
                stuff: b.stuff,
            },
        ));
    }
    for prop in &bp.props {
        spawn_prop(&mut commands, bp, &palette, &mut meshes, &mut library, prop);
    }
    for plant in &bp.plants {
        spawn_plant(&mut commands, &palette, &mut meshes, &mut library, plant);
    }
    for trunk in bp.trunks() {
        commands.spawn((
            Transform::from_translation(trunk.center()),
            Collider {
                half_extents: (trunk.max - trunk.min) * 0.5,
                stuff: Stuff::Wood,
            },
        ));
    }
    for spec in &bp.lights {
        commands.spawn(game_light(
            GameLight {
                id: spec.id,
                kind: spec.kind,
                radius: spec.kind.radius(),
                intensity: spec.kind.intensity(),
                lit: true,
            },
            spec.position,
        ));
    }
    for l in &bp.ladders {
        commands.spawn((
            Transform::from_translation(l.volume.center()),
            Ladder {
                half_extents: (l.volume.max - l.volume.min) * 0.5,
            },
        ));
    }
    for z in &bp.zones {
        commands.spawn(SurfaceZone {
            surface: z.surface,
            aabb: z.bounds,
        });
    }
    // A mission empties the blueprint and spawns its own coverings.
    let list = stuff::coverings(&boxes);
    if !list.is_empty() {
        commands.spawn(stuff::Coverings(list));
    }
    spawn_moonlight(&mut commands);
    commands.insert_resource(bp.layout.clone());
}

/// Spawns the model of a tree, bush or loose hedge; bushes and hedges carry
/// their [`FoliageCover`]. Trunk colliders come from [`Blueprint::trunks`].
fn spawn_plant(
    commands: &mut Commands,
    palette: &GameMaterials,
    meshes: &mut Assets<Mesh>,
    library: &mut ModelLibrary,
    plant: &Plant,
) {
    let root = spawn_model(
        commands,
        library,
        meshes,
        palette,
        prop_kind(plant),
        crate::bridge::vec3(plant.pos),
        plant.yaw,
        (),
    );
    if let Some(cover) = plant.cover() {
        commands.entity(root).insert(FoliageCover(cover));
    }
}

fn spawn_prop(
    commands: &mut Commands,
    bp: &Blueprint,
    palette: &GameMaterials,
    meshes: &mut Assets<Mesh>,
    library: &mut ModelLibrary,
    prop: &Prop,
) {
    match *prop {
        Prop::Cylinder {
            center,
            radius,
            height,
            rotation,
            mat,
        } => {
            commands.spawn((
                Mesh3d(meshes.add(with_tangents(Cylinder::new(radius, height).into()))),
                MeshMaterial3d(palette.get(mat)),
                Transform::from_translation(center).with_rotation(rotation),
            ));
        }
        Prop::Ball {
            center,
            radius,
            scale,
            mat,
        } => {
            // The ball of a light is only a marker: the flame is drawn by
            // its tongues (see crate::models::flame).
            if let Some(light) = bp.lights.iter().find(|l| l.flame == center) {
                commands.spawn((
                    Transform::from_translation(center),
                    Flame { light_id: light.id },
                    FlameLook::for_light(light.kind, light.id),
                    NotShadowCaster,
                    Visibility::Inherited,
                ));
            } else {
                commands.spawn((
                    Mesh3d(meshes.add(with_tangents(Sphere::new(radius).into()))),
                    MeshMaterial3d(palette.get(mat)),
                    Transform::from_translation(center).with_scale(scale),
                ));
            }
        }
        Prop::Model { kind, at, yaw } => {
            spawn_model(commands, library, meshes, palette, kind, at, yaw, ());
        }
    }
}

/// Adds tangents so normal maps apply; the shader skips them otherwise.
/// Stock primitives always carry the needed normals and UVs; if generation
/// ever failed the mesh would simply render without bumps.
pub fn with_tangents(mut mesh: Mesh) -> Mesh {
    let _ = mesh.generate_tangents();
    mesh
}

/// Colour of the moonlight: a cool blue, about half way between the blue
/// of day-for-night and a grey that turned moonlit plaster green (WISH-083).
pub const MOON_COLOR: Color = Color::srgb(0.64, 0.73, 0.95);

/// Colour of the night's ambient light, indoors and out: cooler than grey,
/// half way back to the old blue, as the moonlight (WISH-083).
pub const NIGHT_AMBIENT: Color = Color::srgb(0.57, 0.63, 0.8);

/// Moonlight. The moon itself is drawn by [`crate::sky`], along this light.
fn spawn_moonlight(commands: &mut Commands) {
    let dir = moon_direction();
    commands.spawn((
        DirectionalLight {
            color: MOON_COLOR,
            illuminance: 4.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(-dir).looking_at(Vec3::ZERO, Vec3::Y),
        moon_cascades(3),
        Moonlight,
    ));
}

/// Shadow cascades of the moon: `cascades` slices (at least two) out to
/// 60 m, the first one ending 12 m from the eye.
pub fn moon_cascades(cascades: usize) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: cascades,
        maximum_distance: 60.0,
        first_cascade_far_bound: 12.0,
        ..default()
    }
    .build()
}

/// Rebuilds [`StaticWorld`] when level collision entities change.
pub fn sync_static_world(
    colliders: Query<(Ref<Collider>, Ref<Transform>)>,
    ladders: Query<(Ref<Ladder>, Ref<Transform>)>,
    zones: Query<Ref<SurfaceZone>>,
    coverings: Query<Ref<stuff::Coverings>>,
    mut removed_colliders: RemovedComponents<Collider>,
    mut world: ResMut<StaticWorld>,
) {
    let removed = removed_colliders.read().count() > 0;
    let changed = removed
        || colliders
            .iter()
            .any(|(c, t)| c.is_changed() || t.is_changed())
        || ladders
            .iter()
            .any(|(l, t)| l.is_changed() || t.is_changed())
        || zones.iter().any(|z| z.is_changed())
        || coverings.iter().any(|c| c.is_changed());
    if !changed {
        return;
    }
    world.collision = CollisionWorld::new(
        colliders
            .iter()
            .map(|(c, t)| Aabb::from_center(t.translation, c.half_extents))
            .collect(),
    );
    world.stuff = colliders.iter().map(|(c, _)| c.stuff).collect();
    world.coverings = coverings.iter().flat_map(|c| c.0.clone()).collect();
    world.ladders = ladders
        .iter()
        .map(|(l, t)| LadderVolume {
            bounds: Aabb::from_center(t.translation, l.half_extents),
        })
        .collect();
    world.zones = zones
        .iter()
        .map(|z| ZoneSpec {
            surface: z.surface,
            bounds: z.aabb,
        })
        .collect();
}

/// Flickers the rendered light of every burning [`GameLight`], lets it
/// dance around the steady light, and switches extinguished ones off. Only
/// the light child moves; the [`GameLight`] itself never does.
pub fn animate_lights(
    time: Res<Time>,
    lights: Query<(&GameLight, &Children)>,
    mut rendered: Query<(&mut PointLight, &mut Transform, &Flicker)>,
) {
    let t = time.elapsed_secs();
    for (game, children) in &lights {
        let mut lamps = rendered.iter_many_mut(children).matched();
        while let Some((mut light, mut transform, f)) = lamps.fetch_next() {
            let (intensity, offset) = if game.lit {
                (f.lumens * flicker(t, f.seed), flicker_offset(t, f.seed))
            } else {
                (0.0, Vec3::ZERO)
            };
            light.intensity = intensity;
            transform.translation = offset;
        }
    }
}

/// Hides the flame mesh of extinguished lights.
pub fn show_flames(lights: Query<&GameLight>, mut flames: Query<(&Flame, &mut Visibility)>) {
    for (flame, mut visibility) in &mut flames {
        let lit = lights.iter().any(|l| l.id == flame.light_id && l.lit);
        let wanted = if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// System set of [`LevelBuild`] that spawns the level geometry. Systems
/// that place things in the level run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpawnLevel;

/// Schedule that spawns one level from the current resources: at startup
/// and again whenever the game swaps levels.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LevelBuild;

/// Schedule that runs after [`LevelBuild`], once its commands are applied:
/// for systems that need the finished level.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LevelBuilt;

/// Marks every root entity that a level build spawned.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LevelEntity;

/// Entities that are neither children, resources nor observers.
type Roots = (Without<ChildOf>, Without<IsResource>, Without<Observer>);

/// The root entities in the order the world holds them, which is the same
/// on every run.
fn roots(world: &mut World) -> Vec<Entity> {
    world
        .query_filtered::<Entity, Roots>()
        .iter(world)
        .collect()
}

/// Runs [`LevelBuild`], tags the new root entities with [`LevelEntity`]
/// and runs [`LevelBuilt`]. Tagging moves each root to new storage, so
/// the roots are tagged in the order the world holds them: entities of one
/// kind stay in spawn order, queries list colliders and floor zones the
/// same way on every run, and the later of two overlapping zones is the
/// floor. All zones are of one kind; colliders are not (doors carry more),
/// so only colliders of one kind are in spawn order.
pub fn build_level(world: &mut World) {
    let before: HashSet<Entity> = roots(world).into_iter().collect();
    world.run_schedule(LevelBuild);
    let spawned: Vec<Entity> = roots(world)
        .into_iter()
        .filter(|e| !before.contains(e))
        .collect();
    for entity in spawned {
        world.entity_mut(entity).insert(LevelEntity);
    }
    world.run_schedule(LevelBuilt);
}

/// Despawns every [`LevelEntity`] with its children.
pub fn clear_level(world: &mut World) {
    let tagged: Vec<Entity> = world
        .query_filtered::<Entity, With<LevelEntity>>()
        .iter(world)
        .collect();
    for entity in tagged {
        world.despawn(entity);
    }
}

/// Spawns the practice yard and keeps its collision snapshot current.
#[derive(Debug, Default)]
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LevelBlueprint>()
            .init_resource::<StaticWorld>()
            .init_resource::<ModelLibrary>()
            .insert_resource(GlobalAmbientLight {
                color: NIGHT_AMBIENT,
                brightness: 3.0,
                affects_lightmapped_meshes: true,
            })
            .insert_resource(ClearColor(NIGHT_SKY))
            .init_schedule(LevelBuild)
            .init_schedule(LevelBuilt)
            .add_systems(LevelBuild, spawn_level.in_set(SpawnLevel))
            .add_systems(Startup, build_level.after(BuildMaterials))
            .add_systems(PreUpdate, sync_static_world)
            .add_systems(Update, (animate_lights, show_flames));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::{TexturePlugin, TextureSettings};
    use blueprint::LevelLayout;

    /// The solids of `bp` that the weathering draws in pieces.
    fn in_pieces(bp: &blueprint::Blueprint) -> HashSet<usize> {
        let boxes = wear::blueprint_boxes(bp);
        let w = wear::plan(
            &wear::blueprint_site(bp, &boxes),
            wear::seed_of(&bp.layout.name),
        );
        w.drawn_in_pieces().map(|c| c.index).collect()
    }

    #[test]
    fn the_yard_draws_its_worn_pieces_in_their_walls_materials() {
        assert_eq!(wear_mat(Look::StoneTrim), Mat::StoneTrim);
        assert_eq!(wear_mat(Look::Plaster), Mat::Plaster);
        assert_eq!(wear_mat(Look::Stone), Mat::Limestone);
        // Every worn box and fallen stone of the yard is one of these.
        let bp = practice_yard_copy();
        let boxes = wear::blueprint_boxes(&bp);
        let w = wear::plan(
            &wear::blueprint_site(&bp, &boxes),
            wear::seed_of(&bp.layout.name),
        );
        let looks = w
            .drawn_in_pieces()
            .filter_map(|c| boxes[c.index].look)
            .chain(w.rubble.iter().map(|r| r.look));
        for look in looks {
            assert!(matches!(look, Look::Stone | Look::StoneTrim), "{look:?}");
        }
    }

    fn headless() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(TextureSettings { max_size: 8 })
            .add_plugins((TexturePlugin, LevelPlugin));
        app
    }

    #[test]
    fn flicker_stays_gentle() {
        for i in 0..500 {
            let f = flicker(i as f32 * 0.037, 7);
            assert!((0.84..=1.06).contains(&f), "{f}");
        }
        assert!((flicker(1.0, 3) - flicker(1.0, 3)).abs() < f32::EPSILON);
        assert!((flicker(1.0, 3) - flicker(1.0, 4)).abs() > 1e-4);
    }

    /// Dominant frequency of `f` over `seconds`: direction changes per
    /// second, halved (one rise and one fall make one cycle).
    fn dominant_hz(f: impl Fn(f32) -> f32, seconds: f32) -> f32 {
        let rate = 600.0;
        let steps = (seconds * rate) as u32;
        let mut reversals = 0_u32;
        let mut previous = f(0.0);
        // 0 before the first move, then +1 rising or -1 falling.
        let mut direction = 0_i8;
        for i in 1..=steps {
            let value = f(i as f32 / rate);
            let delta = value - previous;
            if delta.abs() > 1e-6 {
                let now = if delta > 0.0 { 1 } else { -1 };
                if direction != 0 && now != direction {
                    reversals += 1;
                }
                direction = now;
            }
            previous = value;
        }
        reversals as f32 / 2.0 / seconds
    }

    #[test]
    fn flicker_has_six_to_ten_hertz_content() {
        for seed in [7, 7919, 31_337] {
            let hz = dominant_hz(|t| flicker(t, seed), 20.0);
            assert!((6.0..=10.0).contains(&hz), "seed {seed}: {hz} Hz");
        }
    }

    #[test]
    fn flicker_offset_is_tiny_deterministic_and_follows_the_flame() {
        let mut moved = false;
        for i in 0..2000 {
            let t = i as f32 * 0.013;
            let o = flicker_offset(t, 7);
            assert!(o.x.abs() <= JITTER_SIDE && o.z.abs() <= JITTER_SIDE, "{o}");
            assert!(o.y.abs() <= JITTER_RISE, "{o}");
            // A taller flame (a brighter moment) lifts the light.
            let expected_y = (flicker(t, 7) - 0.95) / 0.11 * JITTER_RISE;
            assert!((o.y - expected_y).abs() < 1e-6, "{} vs {expected_y}", o.y);
            assert_eq!(o, flicker_offset(t, 7));
            moved |= o.x.abs() > JITTER_SIDE * 0.5 && o.z.abs() > JITTER_SIDE * 0.5;
        }
        assert!(moved, "the light drifts sideways in both directions");
        assert_ne!(flicker_offset(1.0, 7), flicker_offset(1.0, 8));
        assert!((JITTER_SIDE - 0.012).abs() < f32::EPSILON);
        assert!((JITTER_RISE - 0.015).abs() < f32::EPSILON);
        for seed in [7, 7919] {
            let hz = dominant_hz(|t| flicker_offset(t, seed).x, 20.0);
            assert!((6.0..=10.0).contains(&hz), "sideways {seed}: {hz} Hz");
        }
    }

    #[test]
    fn moon_cascades_reach_sixty_metres() {
        for n in [2, 3, 4] {
            let c = moon_cascades(n);
            assert_eq!(c.bounds.len(), n);
            assert!((c.bounds[0] - 12.0).abs() < 1e-3, "{:?}", c.bounds);
            assert!((c.bounds[n - 1] - 60.0).abs() < 1e-3, "{:?}", c.bounds);
        }
    }

    #[test]
    fn round_props_get_tangents() {
        let mesh = with_tangents(Cylinder::new(0.3, 1.0).into());
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        let ball = with_tangents(Sphere::new(0.2).into());
        assert!(ball.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }

    #[test]
    fn moon_hangs_low_in_the_north_west() {
        let d = moon_direction();
        assert!((d.length() - 1.0).abs() < 1e-5);
        let towards_moon = -d;
        // 22 degrees up: between 20 and 25 degrees, inside the view at eye level.
        let elevation = towards_moon.y.asin().to_degrees();
        assert!((elevation - 22.0).abs() < 1e-3, "{elevation}");
        assert!((20.0..=25.0).contains(&elevation));
        // North-west: west (-X) and north (-Z) in equal parts.
        assert!((towards_moon.x - towards_moon.z).abs() < 1e-5);
        assert!(towards_moon.x < -0.6);
        let flat = Vec3::new(towards_moon.x, 0.0, towards_moon.z).normalize();
        assert!(flat.abs_diff_eq(Vec3::new(-1.0, 0.0, -1.0).normalize(), 1e-5));
    }

    #[test]
    fn spawns_the_whole_yard_and_snapshots_collision() {
        let mut app = headless();
        app.update();
        app.update();
        let bp = practice_yard_copy();
        let world = app.world_mut();
        let lights = world.query::<&GameLight>().iter(world).count();
        assert_eq!(lights, bp.lights.len());
        let flames = world.query::<&Flame>().iter(world).count();
        assert_eq!(flames, bp.lights.len());
        let colliders = world.query::<&Collider>().iter(world).count();
        assert_eq!(colliders, bp.colliders().len());
        let covers: Vec<FoliageCover> = world
            .query::<&FoliageCover>()
            .iter(world)
            .copied()
            .collect();
        let expected: Vec<FoliageCover> = bp
            .plants
            .iter()
            .filter_map(Plant::cover)
            .map(FoliageCover)
            .collect();
        assert_eq!(covers.len(), 5);
        for c in &expected {
            assert!(covers.contains(c), "{c:?} was not spawned");
        }
        let snapshot = world.resource::<StaticWorld>();
        assert_eq!(snapshot.collision.boxes.len(), bp.colliders().len());
        // Every straight colliding solid blocks as its whole box, the walls
        // the weathering draws in pieces too.
        let pieces = in_pieces(&bp);
        let mut whole_walls = 0;
        for (i, s) in bp.solids.iter().enumerate() {
            if !s.collide || s.rotation != Quat::IDENTITY {
                continue;
            }
            let b = s.aabb();
            assert!(
                snapshot
                    .collision
                    .boxes
                    .iter()
                    .any(|c| c.min.abs_diff_eq(b.min, 1e-5) && c.max.abs_diff_eq(b.max, 1e-5)),
                "{s:?} lost its collider"
            );
            whole_walls += usize::from(pieces.contains(&i));
        }
        assert!(whole_walls > 0, "a weathered wall is among them");
        assert_eq!(snapshot.ladders.len(), 1);
        // The later of two overlapping zones is the floor: blueprint order.
        assert_eq!(snapshot.zones, bp.zones);
        let ladder = snapshot.ladders[0].bounds;
        assert!(ladder.min.abs_diff_eq(bp.ladders[0].volume.min, 1e-5));
        assert!(ladder.max.abs_diff_eq(bp.ladders[0].volume.max, 1e-5));
        assert_eq!(
            world.resource::<LevelLayout>().name,
            "Old Benedikt's Practice Yard"
        );
        let point_lights = world.query::<&PointLight>().iter(world).count();
        assert_eq!(point_lights, bp.lights.len());
        let shadowed = world
            .query::<&PointLight>()
            .iter(world)
            .filter(|p| p.shadow_maps_enabled)
            .count();
        // Lamps start without shadow maps; the graphics preset picks the
        // nearest ones once a camera renders.
        assert_eq!(shadowed, 0);
        assert_eq!(world.query::<&DirectionalLight>().iter(world).count(), 1);
        // The graphics preset finds the moon by its marker.
        let moons = world
            .query_filtered::<(), (With<DirectionalLight>, With<Moonlight>)>()
            .iter(world)
            .count();
        assert_eq!(moons, 1);
    }

    /// Linear luminance and blue/red ratio of a colour.
    fn luminance_and_blue_ratio(c: Color) -> (f32, f32) {
        let l = c.to_linear();
        (
            0.2126 * l.red + 0.7152 * l.green + 0.0722 * l.blue,
            l.blue / l.red,
        )
    }

    #[test]
    fn moon_and_ambient_are_cool_but_not_day_for_night() {
        // Each light: its colour now, in 0.6.1 (day-for-night blue) and in
        // the first tuning (`257461e`, greenish grey on plaster and stone).
        for (now, blue, grey) in [
            (
                MOON_COLOR,
                Color::srgb(0.62, 0.72, 1.0),
                Color::srgb(0.66, 0.73, 0.9),
            ),
            (
                NIGHT_AMBIENT,
                Color::srgb(0.55, 0.62, 0.85),
                Color::srgb(0.59, 0.63, 0.75),
            ),
        ] {
            let (lum, ratio) = luminance_and_blue_ratio(now);
            let (blue_lum, blue_ratio) = luminance_and_blue_ratio(blue);
            let (grey_lum, grey_ratio) = luminance_and_blue_ratio(grey);
            // As bright as the first tuning and within 3 % of 0.6.1, so the
            // night is no lighter or darker.
            assert!(
                (lum / grey_lum - 1.0).abs() <= 0.01,
                "{lum} against {grey_lum}"
            );
            assert!(
                (lum / blue_lum - 1.0).abs() <= 0.03,
                "{lum} against {blue_lum}"
            );
            // About half way back from the grey to the old blue, so cold
            // moonlight and warm fire still part clearly.
            let way = (ratio - grey_ratio) / (blue_ratio - grey_ratio);
            assert!(
                (0.4..=0.6).contains(&way),
                "blue/red {ratio}, {way} of the way"
            );
        }
        assert_eq!(MOON_COLOR, Color::srgb(0.64, 0.73, 0.95));
        assert_eq!(NIGHT_AMBIENT, Color::srgb(0.57, 0.63, 0.8));
        let mut app = headless();
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.resource::<GlobalAmbientLight>().color, NIGHT_AMBIENT);
        let moon = world
            .query_filtered::<&DirectionalLight, With<Moonlight>>()
            .single(world)
            .unwrap();
        assert_eq!(moon.color, MOON_COLOR);
    }

    #[test]
    fn spawned_lights_keep_the_values_the_rules_read() {
        let mut app = headless();
        app.update();
        app.update();
        let bp = practice_yard_copy();
        let world = app.world_mut();
        let mut spawned: Vec<(GameLight, Vec3)> = world
            .query::<(&GameLight, &Transform)>()
            .iter(world)
            .map(|(g, t)| (*g, t.translation))
            .collect();
        spawned.sort_by_key(|(g, _)| g.id);
        assert_eq!(spawned.len(), bp.lights.len());
        for ((game, at), spec) in spawned.iter().zip(&bp.lights) {
            let expected = GameLight {
                id: spec.id,
                kind: spec.kind,
                radius: spec.kind.radius(),
                intensity: spec.kind.intensity(),
                lit: true,
            };
            assert_eq!(*game, expected);
            assert_eq!(*at, spec.position);
        }
        let count = |kind: LightKind| bp.lights.iter().filter(|l| l.kind == kind).count();
        assert_eq!((count(LightKind::Torch), count(LightKind::Brazier)), (6, 3));
    }

    #[test]
    fn solids_that_hold_a_lamp_spawn_without_shadow() {
        let mut app = headless();
        app.update();
        app.update();
        let bp = practice_yard_copy();
        let world = app.world_mut();
        let spawned: Vec<(Vec3, bool)> = world
            .query_filtered::<(&Transform, Has<NotShadowCaster>), (With<Mesh3d>, Without<ChildOf>)>(
            )
            .iter(world)
            .map(|(t, flag)| (t.translation, flag))
            .collect();
        let fittings = bp.solids.iter().filter(|s| !s.casts_shadow).count();
        assert!(fittings > 0);
        let pieces = in_pieces(&bp);
        assert!(!pieces.is_empty(), "some yard walls are weathered");
        for (i, s) in bp.solids.iter().enumerate() {
            if pieces.contains(&i) {
                // Drawn in pieces by the weathering, which keeps the shadow.
                assert!(s.casts_shadow, "{s:?}");
                assert!(
                    !spawned.iter().any(|(at, _)| *at == s.center),
                    "{s:?} drawn whole"
                );
                continue;
            }
            assert!(
                spawned.contains(&(s.center, !s.casts_shadow)),
                "{s:?} spawned with the wrong shadow flag"
            );
        }
    }

    #[test]
    fn kerb_stones_spawn_as_fine_detail_and_nothing_else_does() {
        let mut app = headless();
        app.update();
        app.update();
        let bp = practice_yard_copy();
        let world = app.world_mut();
        let spawned: Vec<(Vec3, bool)> = world
            .query_filtered::<(&Transform, Has<FineDetail>), (
                With<Mesh3d>,
                Without<ChildOf>,
                Without<MissionWear>,
            )>()
            .iter(world)
            .map(|(t, flag)| (t.translation, flag))
            .collect();
        let fine: Vec<&blueprint::Solid> = bp.solids.iter().filter(|s| s.fine_detail).collect();
        assert_eq!(fine.len(), 18, "the yard's kerb stones");
        assert_eq!(spawned.iter().filter(|(_, flag)| *flag).count(), fine.len());
        // The stains and the fallen stones are fine detail too.
        let wear: Vec<bool> = world
            .query_filtered::<Has<FineDetail>, (With<Mesh3d>, With<MissionWear>)>()
            .iter(world)
            .collect();
        assert!(wear.iter().filter(|f| **f).count() >= 1, "{wear:?}");
        assert!(
            wear.iter().any(|f| !f),
            "the pieces of a worn wall: {wear:?}"
        );
        let pieces = in_pieces(&bp);
        for (i, s) in bp.solids.iter().enumerate() {
            if pieces.contains(&i) {
                assert!(!s.fine_detail, "{s:?}");
                continue;
            }
            assert!(
                spawned.contains(&(s.center, s.fine_detail)),
                "{s:?} spawned with the wrong detail flag"
            );
        }
    }

    fn practice_yard_copy() -> Blueprint {
        blueprint::practice_yard()
    }

    #[test]
    fn snapshot_follows_removed_and_moved_colliders() {
        let mut app = headless();
        app.update();
        let before = app.world().resource::<StaticWorld>().collision.boxes.len();
        let first = app
            .world_mut()
            .query_filtered::<Entity, With<Collider>>()
            .iter(app.world())
            .next()
            .unwrap();
        app.world_mut().entity_mut(first).despawn();
        app.update();
        assert_eq!(
            app.world().resource::<StaticWorld>().collision.boxes.len(),
            before - 1
        );
        // A frame without changes keeps the snapshot.
        app.world_mut()
            .resource_mut::<StaticWorld>()
            .collision
            .boxes
            .clear();
        app.update();
        assert_eq!(
            app.world().resource::<StaticWorld>().collision.boxes,
            Vec::<Aabb>::new()
        );
        // Moving a ladder triggers a rebuild.
        let mut q = app.world_mut().query::<(&Ladder, &mut Transform)>();
        for (_, mut t) in q.iter_mut(app.world_mut()) {
            t.translation.y += 1.0;
        }
        app.update();
        assert_eq!(
            app.world().resource::<StaticWorld>().collision.boxes.len(),
            before - 1
        );
    }

    #[test]
    fn a_build_tags_its_roots_and_a_clear_removes_them() {
        #[derive(Resource, Default)]
        struct Built(usize);
        let mut app = headless();
        app.init_resource::<Built>()
            .add_systems(LevelBuilt, |mut b: ResMut<Built>| b.0 += 1);
        let keep = app.world_mut().spawn(Transform::default()).id();
        app.update();
        assert_eq!(app.world().resource::<Built>().0, 1);
        let world = app.world_mut();
        let tagged = world.query::<&LevelEntity>().iter(world).count();
        let lights = world.query::<&GameLight>().iter(world).count();
        assert!(tagged > lights, "{tagged} tagged, {lights} lights");
        assert!(world.get::<LevelEntity>(keep).is_none());
        // Every light is a tagged root.
        let untagged_lights = world
            .query_filtered::<&GameLight, Without<LevelEntity>>()
            .iter(world)
            .count();
        assert_eq!(untagged_lights, 0);
        // Bushes and trunk colliders are level entities too.
        let untagged_covers = world
            .query_filtered::<&FoliageCover, Without<LevelEntity>>()
            .iter(world)
            .count();
        assert_eq!(untagged_covers, 0);
        assert_eq!(world.query::<&FoliageCover>().iter(world).count(), 5);
        clear_level(world);
        assert_eq!(world.query::<&GameLight>().iter(world).count(), 0);
        assert_eq!(world.query::<&FoliageCover>().iter(world).count(), 0);
        assert_eq!(world.query::<&Collider>().iter(world).count(), 0);
        assert_eq!(world.query::<&LevelEntity>().iter(world).count(), 0);
        assert!(world.get_entity(keep).is_ok());
        // Resources live on: the layout of the cleared level is still there.
        assert!(world.get_resource::<LevelLayout>().is_some());
        build_level(world);
        assert_eq!(world.resource::<Built>().0, 2);
        assert_eq!(world.query::<&GameLight>().iter(world).count(), lights);
    }

    #[test]
    fn a_build_keeps_its_zones_and_colliders_in_spawn_order() {
        // Later zones win where they overlap, and the player slides along
        // the boxes in their order: both lists must be the same on every
        // build, the first and one after a clear.
        const N: usize = 40;
        let cell = |i: usize| Vec3::new(i as f32, 100.0, 0.0);
        let stuff_of = |i: usize| Stuff::ALL[i % Stuff::ALL.len()];
        let mut app = headless();
        app.add_systems(LevelBuild, move |mut commands: Commands| {
            for i in 0..N {
                commands.spawn(SurfaceZone {
                    surface: SurfaceKind::Wood,
                    aabb: Aabb::from_center(cell(i), Vec3::splat(0.5)),
                });
                commands.spawn((
                    Transform::from_translation(cell(i)),
                    Collider {
                        half_extents: Vec3::splat(0.5),
                        stuff: stuff_of(i),
                    },
                ));
            }
        });
        let spawned: Vec<Vec3> = (0..N).map(cell).collect();
        let order = |world: &World| {
            let w = world.resource::<StaticWorld>();
            let zones: Vec<Vec3> = w
                .zones
                .iter()
                .map(|z| z.bounds.center())
                .filter(|c| c.y > 50.0)
                .collect();
            // Each box keeps its material at its own index.
            let boxes: Vec<(Vec3, Stuff)> = w
                .collision
                .boxes
                .iter()
                .map(Aabb::center)
                .zip(w.stuff.iter().copied())
                .filter(|(c, _)| c.y > 50.0)
                .collect();
            (zones, boxes)
        };
        let made: Vec<(Vec3, Stuff)> = (0..N).map(|i| (cell(i), stuff_of(i))).collect();
        app.update();
        assert_eq!(order(app.world()), (spawned.clone(), made.clone()));
        clear_level(app.world_mut());
        build_level(app.world_mut());
        app.update();
        assert_eq!(order(app.world()), (spawned, made));
    }

    #[test]
    fn a_ball_that_is_no_flame_is_drawn_as_a_ball() {
        let mut app = headless();
        let mut bp = blueprint::practice_yard();
        let center = Vec3::new(1.5, 0.4, 2.5);
        let scale = Vec3::new(1.0, 0.6, 1.0);
        bp.props.push(blueprint::Prop::Ball {
            center,
            radius: 0.4,
            scale,
            mat: crate::textures::Mat::StoneTrim,
        });
        let lights = bp.lights.len();
        app.insert_resource(LevelBlueprint(bp));
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&Flame>().iter(world).count(), lights);
        let balls = world
            .query_filtered::<&Transform, With<Mesh3d>>()
            .iter(world)
            .filter(|t| t.translation == center && t.scale == scale)
            .count();
        assert_eq!(balls, 1);
    }

    #[test]
    fn a_ladder_that_changes_size_is_snapshotted_again() {
        let mut app = headless();
        app.update();
        app.world_mut()
            .resource_mut::<StaticWorld>()
            .ladders
            .clear();
        let mut q = app.world_mut().query::<(&mut Ladder, &Transform)>();
        let (mut ladder, t) = q.iter_mut(app.world_mut()).next().unwrap();
        ladder.half_extents.y += 1.0;
        let wanted = Aabb::from_center(t.translation, ladder.half_extents);
        app.update();
        let ladders = &app.world().resource::<StaticWorld>().ladders;
        assert_eq!(ladders.len(), 1);
        assert_eq!(ladders[0].bounds, wanted);
    }

    #[test]
    fn a_covering_change_triggers_a_rebuild() {
        let mut app = headless();
        app.update();
        let built = app.world().resource::<StaticWorld>().coverings.clone();
        assert!(!built.is_empty(), "the yard has coverings");
        app.world_mut()
            .resource_mut::<StaticWorld>()
            .coverings
            .clear();
        let mut q = app.world_mut().query::<&mut stuff::Coverings>();
        let mut list = q.single_mut(app.world_mut()).unwrap();
        list.0.truncate(1);
        app.update();
        assert_eq!(app.world().resource::<StaticWorld>().coverings, built[..1]);
    }

    #[test]
    fn zone_change_triggers_a_rebuild() {
        let mut app = headless();
        app.update();
        app.world_mut().resource_mut::<StaticWorld>().zones.clear();
        let mut q = app.world_mut().query::<&mut SurfaceZone>();
        let mut zone = q.iter_mut(app.world_mut()).next().unwrap();
        zone.surface = SurfaceKind::Straw;
        app.update();
        let zones = &app.world().resource::<StaticWorld>().zones;
        assert_eq!(zones.len(), blueprint::practice_yard().zones.len());
        assert_eq!(zones[0].surface, SurfaceKind::Straw);
    }

    #[test]
    fn extinguished_lights_go_dark_and_hide_their_flame() {
        let mut app = headless();
        app.update();
        let mut q = app.world_mut().query::<&mut GameLight>();
        for mut l in q.iter_mut(app.world_mut()) {
            if l.id == 1 {
                l.lit = false;
            }
        }
        app.update();
        let t = app.world().resource::<Time>().elapsed_secs();
        let world = app.world_mut();
        let spec = blueprint::practice_yard();
        let mut q = world.query::<(&GameLight, &Transform, &Children)>();
        let lights: Vec<(GameLight, Vec3, Vec<Entity>)> = q
            .iter(world)
            .map(|(g, t, c)| (*g, t.translation, c.to_vec()))
            .collect();
        assert_eq!(lights.len(), spec.lights.len());
        for (game, steady, children) in lights {
            let spot = spec.lights.iter().find(|l| l.id == game.id).unwrap();
            // The light the rules read never moves.
            assert_eq!(steady, spot.position);
            assert_eq!(children.len(), 1, "one rendered light per lamp");
            let child = world.entity(children[0]);
            let light = child.get::<PointLight>().unwrap();
            let offset = child.get::<Transform>().unwrap().translation;
            let f = child.get::<Flicker>().unwrap();
            assert_eq!(f.seed, game.id.wrapping_mul(7919));
            assert!((f.lumens - game.kind.lumens()).abs() < f32::EPSILON);
            if game.id == 1 {
                assert!(light.intensity.abs() < f32::EPSILON);
                // A dead flame does not dance.
                assert_eq!(offset, Vec3::ZERO);
            } else {
                assert!((light.intensity - f.lumens * flicker(t, f.seed)).abs() < 1e-3);
                assert_eq!(offset, flicker_offset(t, f.seed));
            }
        }
        for (flame, vis) in world.query::<(&Flame, &Visibility)>().iter(world) {
            let expected = if flame.light_id == 1 {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
            assert_eq!(*vis, expected);
        }
    }
}
