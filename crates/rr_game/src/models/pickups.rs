// SPDX-License-Identifier: GPL-3.0-or-later
//! Proper models for pickups, a soft glint on the one in focus and a
//! twinkle on valuables in the light.
//!
//! The interaction code spawns each [`Pickup`] as a simple placeholder
//! mesh whose transform it uses for grabbing. [`dress_pickups`] keeps that
//! transform, drops the placeholder mesh and hangs the prop model below it
//! so the model rests where the placeholder's bottom was, upright. A
//! [`Glint`] child glows gently while the pickup is in focus: its size and
//! its emissive light breathe together, it never spins. Valuables also get
//! a [`Sparkle`] that twinkles now and then, but only where a light
//! reaches them: a goblet in the dark stays dark, so the shadows keep
//! their secrets and the light keeps its promise.

use super::flame::FlameAssets;
use super::geom::{card, ellipsoid, transformed, tube, tube_loop};
use super::{Model, ModelLibrary, PropKind, attach_model};
use crate::bridge;
use crate::graphics::GraphicsQuality;
use crate::interact::{Focus, Pickup, PickupKind};
use crate::level::flicker;
use crate::level::mesh::{MeshData, to_mesh};
use crate::stealth::{LightFieldRes, Occluders};
use crate::textures::{GameMaterials, Mat};
use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::inventory::{ArrowKind, FoodKind};

/// Loot worth at least this many crowns twinkles in the light.
pub const SPARKLE_MIN_VALUE: u32 = 40;
/// Light needed at a valuable before it twinkles, `0..=1`.
pub const SPARKLE_LIGHT: f32 = 0.3;
/// Colour of the glint and the twinkle at full strength.
pub const GLINT_EMISSIVE: [f32; 3] = [2.2, 1.8, 1.1];

/// The soft light over a pickup in focus.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glint {
    /// The pickup it belongs to.
    pub pickup: Entity,
}

/// The twinkle on a valuable pickup.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Sparkle {
    /// The pickup it belongs to.
    pub pickup: Entity,
    /// Offset of its twinkle in time, so no two twinkle together.
    pub phase: f32,
}

/// The glowing material of glints and twinkles. Only they use it, so its
/// pulse touches nothing else.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct GlintLook(pub Handle<StandardMaterial>);

impl FromWorld for GlintLook {
    fn from_world(world: &mut World) -> Self {
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        Self(materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.92, 0.72, 0.5),
            emissive: glint_emissive(glint_pulse(0.0)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }))
    }
}

/// True for pickups that twinkle: loot worth [`SPARKLE_MIN_VALUE`] or more.
pub fn sparkles(kind: &PickupKind) -> bool {
    matches!(kind, PickupKind::Loot { value, .. } if *value >= SPARKLE_MIN_VALUE)
}

/// Strength of the glint's light at time `t`, in step with [`glint_size`].
pub fn glint_pulse(t: f32) -> f32 {
    0.75 + 0.25 * (t * 2.6).sin()
}

/// The emissive colour for a strength.
pub fn glint_emissive(strength: f32) -> LinearRgba {
    let [r, g, b] = GLINT_EMISSIVE;
    LinearRgba::rgb(r * strength, g * strength, b * strength)
}

/// Size of a twinkle at time `t`: mostly nothing, now and then a brief
/// flash.
pub fn sparkle_size(t: f32, phase: f32) -> f32 {
    0.03 * (t * 1.3 + phase).sin().max(0.0).powi(16)
}

/// A twinkle shows in the light, and not while its pickup has the glint.
pub fn sparkle_visible(illumination: f32, focused: bool) -> bool {
    illumination >= SPARKLE_LIGHT && !focused
}

/// A stable small seed from a spot id.
pub fn id_seed(id: &str) -> u32 {
    id.chars()
        .fold(17_u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32))
}

/// How a pickup is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickupLook {
    /// A shared prop model.
    Prop(PropKind),
    /// A bundle of arrows, built by [`arrow_bundle`].
    Bundle {
        /// The kind of every arrow in it.
        kind: ArrowKind,
        /// How many arrows lie in it.
        count: u32,
        /// Variant.
        seed: u32,
    },
}

/// How a pickup is drawn.
pub fn pickup_look(kind: &PickupKind, id: &str) -> PickupLook {
    let seed = id_seed(id);
    let prop = match (kind, id) {
        (PickupKind::Arrows { kind, count, .. }, _) => {
            return PickupLook::Bundle {
                kind: *kind,
                count: *count,
                seed,
            };
        }
        (_, "silver_goblet") => PropKind::Goblet { seed },
        (_, "lucky_spoon") => PropKind::Spoon { seed },
        (_, "coin_purse") => PropKind::CoinPurse { seed },
        (PickupKind::Loot { .. } | PickupKind::Key { .. }, _) => PropKind::Jar { seed },
        (PickupKind::Food(FoodKind::Apple), _) => PropKind::Apple { seed },
        (PickupKind::Food(FoodKind::Cheese), _) => PropKind::Cheese { seed },
        (PickupKind::Food(_), _) => PropKind::Bread { seed },
        (PickupKind::Bow, _) => PropKind::Bow { seed },
        (PickupKind::Quiver, _) => PropKind::Quiver { seed },
        (PickupKind::Meat, _) => PropKind::Meat,
    };
    PickupLook::Prop(prop)
}

/// Length of an arrow in a bundle, nock to tip, in metres.
pub const BUNDLE_ARROW_LENGTH: f32 = 0.76;
/// Radius of an arrow shaft.
const SHAFT_RADIUS: f32 = 0.0045;
/// Gap between two shafts side by side at the tie.
const SHAFT_GAP: f32 = 0.011;
/// Radius of the pitch-soaked wrap behind a fire arrow's head.
const WRAP_RADIUS: f32 = 0.0085;
/// Radius of the cord of a tie.
const CORD_RADIUS: f32 = 0.0012;
/// Height of the shafts' axis over the floor where only the ties lift
/// them: a tie runs under the shafts.
const TIE_LIE: f32 = SHAFT_RADIUS + 0.0015 + CORD_RADIUS;
/// Where the smouldering end of the slow match lies (model space).
pub const MATCH_EMBER: Vec3 = Vec3::new(0.3, 0.0035, 0.075);
/// Brightness of the slow match's light at an even flicker, in lumens: a
/// sixth of a candle (160), so it warms the ground and lights nothing.
pub const MATCH_LUMENS: f32 = 25.0;
/// Reach of the slow match's light in metres.
pub const MATCH_RANGE: f32 = 1.2;
/// Colour of the slow match's glow: a dull red-orange.
pub const MATCH_COLOR: Color = Color::srgb(1.0, 0.45, 0.16);
/// Size of the warm halo over the smouldering end.
pub const MATCH_HALO: Vec3 = Vec3::new(0.02, 0.025, 0.02);
/// Size of the halo on the low preset, which draws no light: twice as
/// wide and still squat, so the ember shows from the start of the
/// warehouse, 12 m away, and does not read as a flame.
pub const MATCH_HALO_LOW: Vec3 = Vec3::new(0.04, 0.03, 0.04);

/// The warm halo over the smouldering end of a slow match.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchHalo;

/// Size of the halo for `quality`: larger where the light is not drawn.
pub fn match_halo(quality: Option<GraphicsQuality>) -> Vec3 {
    if match_light_on(quality) {
        MATCH_HALO
    } else {
        MATCH_HALO_LOW
    }
}

/// The drawn light of a slow match. It is a render light only, never a
/// `GameLight`: the light field, the light gem and the guards never see
/// it, and no save holds it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchLight {
    /// Flicker seed.
    pub seed: u32,
}

/// True when the slow match's light is drawn: on every preset but low,
/// which keeps only the glowing end and a larger halo. Without a preset the
/// default (high) holds.
pub fn match_light_on(quality: Option<GraphicsQuality>) -> bool {
    quality != Some(GraphicsQuality::Low)
}

/// Brightness of the slow match's light at time `secs`.
pub fn match_lumens(secs: f32, seed: u32) -> f32 {
    MATCH_LUMENS * flicker(secs, seed)
}

/// Z of shaft `i` of `count` at the tie, the bundle centred on z = 0.
fn shaft_z(i: u32, count: u32) -> f32 {
    (i as f32 - (count as f32 - 1.0) * 0.5) * SHAFT_GAP
}

/// A loop of cord round the bundle at `x`, `half_z` wide, round shafts
/// whose axis lies `lie` above the floor.
fn tie(x: f32, half_z: f32, lie: f32) -> MeshData {
    let ring: Vec<Vec3> = (0..=12)
        .map(|k| {
            let a = k as f32 / 12.0 * std::f32::consts::TAU;
            Vec3::new(
                x,
                lie + (SHAFT_RADIUS + 0.0015) * a.sin(),
                (half_z + 0.0015) * a.cos(),
            )
        })
        .collect();
    tube_loop(&ring, |_| CORD_RADIUS, 4)
}

/// A bundle of `count` arrows lying along +X, heads east, tied with cord
/// near the middle, resting on y = 0. With `fire` each head has a wrap of
/// pitch-soaked tow behind it, and a slow match runs from the front tie
/// to a small coil beside the heads, smouldering at its end
/// ([`MATCH_EMBER`]).
pub fn arrow_bundle(count: u32, fire: bool, seed: u32) -> Model {
    let mut m = Model::default();
    let half = BUNDLE_ARROW_LENGTH * 0.5;
    // The ties run under the shafts; fire arrows lie on their thicker wraps.
    let lie = if fire { WRAP_RADIUS } else { TIE_LIE };
    for i in 0..count {
        let z = shaft_z(i, count);
        // Tied at the middle, the shafts fan out a little at both ends.
        let lean = 0.004 * (rnd(seed, i) - 0.5);
        let tail = Vec3::new(-half, lie, z * 1.9 + lean);
        let knot = Vec3::new(-0.05, lie, z);
        let head = Vec3::new(half - 0.04, lie, z * 1.3 - lean);
        m.add(
            Mat::Oak,
            &tube(&[tail, knot, head], |_| SHAFT_RADIUS, 5, true),
        );
        let tip = Mat4::from_translation(head + Vec3::X * 0.022);
        m.add(
            Mat::Iron,
            &transformed(&ellipsoid(Vec3::new(0.026, 0.0022, 0.008), 3, 8), tip),
        );
        if fire {
            let wrap = Mat4::from_translation(head - Vec3::X * 0.03);
            m.add(
                Mat::LeatherDark,
                &transformed(
                    &ellipsoid(Vec3::splat(WRAP_RADIUS).with_x(0.03), 4, 8),
                    wrap,
                ),
            );
        }
        for side in [-1.0_f32, 1.0] {
            let vane =
                Mat4::from_translation(tail + Vec3::X * 0.045) * Mat4::from_rotation_x(side * 0.9);
            m.add(Mat::Linen, &transformed(&card(0.06, 0.013), vane));
        }
    }
    let half_z = shaft_z(count.saturating_sub(1), count) + SHAFT_RADIUS;
    for x in [-0.05, 0.12] {
        m.add(Mat::Cord, &tie(x, half_z, lie));
    }
    if fire {
        let coil = Vec3::new(0.24, 0.003, 0.075);
        let mut path = vec![
            Vec3::new(0.12, lie + SHAFT_RADIUS, half_z),
            coil + Vec3::new(-0.03, 0.0, -0.02),
        ];
        path.extend((0..=10).map(|k| {
            let a = k as f32 / 10.0 * std::f32::consts::TAU * 0.85 - 2.2;
            coil + Vec3::new(0.028 * a.cos(), 0.0, 0.028 * a.sin())
        }));
        path.push(MATCH_EMBER - Vec3::X * 0.012);
        m.add(Mat::Cord, &tube(&path, |_| 0.0028, 5, true));
        m.add(
            Mat::Ember,
            &transformed(
                &ellipsoid(Vec3::new(0.012, 0.0032, 0.0032), 3, 6),
                Mat4::from_translation(MATCH_EMBER),
            ),
        );
    }
    m
}

/// A small, stable number in `0..1` for part `k` of a model with `seed`.
fn rnd(seed: u32, k: u32) -> f32 {
    (id_seed(&format!("{seed}:{k}")) % 1000) as f32 / 1000.0
}

/// Lowest point of a placeholder of these local bounds, measured straight
/// down in the world after `rotation`.
pub fn resting_offset(min: Vec3, max: Vec3, rotation: Quat) -> f32 {
    let mut low = f32::INFINITY;
    for x in [min.x, max.x] {
        for y in [min.y, max.y] {
            for z in [min.z, max.z] {
                low = low.min((rotation * Vec3::new(x, y, z)).y);
            }
        }
    }
    low
}

/// Local transform that stands a model upright on the placeholder's
/// bottom, under a parent turned by `rotation`.
pub fn upright_under(rotation: Quat, bottom: f32) -> Transform {
    let undo = rotation.inverse();
    Transform::from_translation(undo * (Vec3::Y * bottom)).with_rotation(undo)
}

/// Height of the glint above the model's base for model bounds.
pub fn glint_height(model_top: f32) -> f32 {
    (model_top * 0.7).max(0.02)
}

/// Swaps the placeholder of new pickups for their model and a glint.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn dress_pickups(
    mut commands: Commands,
    palette: Option<Res<GameMaterials>>,
    flames: Option<Res<FlameAssets>>,
    look: Option<Res<GlintLook>>,
    mut library: ResMut<ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    pickups: Query<(Entity, &Pickup, &Transform, Option<&Mesh3d>), Added<Pickup>>,
) {
    let (Some(palette), Some(flames), Some(look)) = (palette, flames, look) else {
        return;
    };
    for (e, pickup, t, placeholder) in &pickups {
        let bounds = placeholder
            .and_then(|m| meshes.get(&m.0))
            .and_then(MeshAabb::get_aabb)
            .map_or(0.0, |b| {
                resting_offset(Vec3::from(b.min()), Vec3::from(b.max()), t.rotation)
            });
        commands
            .entity(e)
            .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>()
            .insert(Visibility::default());
        let holder = commands
            .spawn((
                upright_under(t.rotation, bounds),
                Visibility::default(),
                ChildOf(e),
            ))
            .id();
        let top = match pickup_look(&pickup.kind, &pickup.id) {
            PickupLook::Prop(kind) => {
                attach_model(
                    &mut commands,
                    &mut library,
                    &mut meshes,
                    &palette,
                    holder,
                    kind,
                    Transform::IDENTITY,
                );
                library.bounds(kind, &mut meshes).1.y
            }
            PickupLook::Bundle { kind, count, seed } => {
                let model = arrow_bundle(count, kind == ArrowKind::Fire, seed);
                attach_bundle(
                    &mut commands,
                    &mut meshes,
                    &palette,
                    &flames,
                    holder,
                    &model,
                    seed,
                )
            }
        };
        let at = Transform::from_xyz(0.0, glint_height(top), 0.0).with_scale(Vec3::ZERO);
        commands.spawn((
            Mesh3d(flames.tongue.clone()),
            MeshMaterial3d(look.0.clone()),
            at,
            Visibility::Hidden,
            Glint { pickup: e },
            NotShadowCaster,
            ChildOf(holder),
        ));
        if sparkles(&pickup.kind) {
            commands.spawn((
                Mesh3d(flames.card.clone()),
                MeshMaterial3d(look.0.clone()),
                at,
                Visibility::Hidden,
                Sparkle {
                    pickup: e,
                    phase: (id_seed(&pickup.id) % 628) as f32 / 100.0,
                },
                NotShadowCaster,
                ChildOf(holder),
            ));
        }
    }
}

/// Hangs a bundle's model below `holder`; where it has a slow match (an
/// ember), also the warm halo and the drawn light of its smouldering end.
/// Returns the model's top.
fn attach_bundle(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &GameMaterials,
    flames: &FlameAssets,
    holder: Entity,
    model: &Model,
    seed: u32,
) -> f32 {
    for (mat, data) in &model.pieces {
        commands.spawn((
            Mesh3d(meshes.add(to_mesh(data.clone()))),
            MeshMaterial3d(palette.get(*mat)),
            Transform::IDENTITY,
            NotShadowCaster,
            ChildOf(holder),
        ));
    }
    if model.uses(Mat::Ember) {
        commands.spawn((
            Mesh3d(flames.tongue.clone()),
            MeshMaterial3d(flames.fire.clone()),
            Transform::from_translation(MATCH_EMBER).with_scale(MATCH_HALO),
            Visibility::Inherited,
            NotShadowCaster,
            MatchHalo,
            ChildOf(holder),
        ));
        commands.spawn((
            PointLight {
                color: MATCH_COLOR,
                intensity: MATCH_LUMENS,
                range: MATCH_RANGE,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(MATCH_EMBER + Vec3::Y * 0.03),
            Visibility::Hidden,
            MatchLight { seed },
            ChildOf(holder),
        ));
    }
    model.bounds().1.y
}

/// Lets the drawn light of each slow match smoulder, and puts it out on
/// the low preset, where the halo grows instead, also when the preset
/// changes during play.
pub fn glow_slow_matches(
    time: Res<Time>,
    quality: Option<Res<GraphicsQuality>>,
    mut lights: Query<(&MatchLight, &mut PointLight, &mut Visibility)>,
    mut halos: Query<&mut Transform, With<MatchHalo>>,
) {
    let quality = quality.map(|q| *q);
    let size = match_halo(quality);
    for mut t in &mut halos {
        if t.scale != size {
            t.scale = size;
        }
    }
    let on = match_light_on(quality);
    let wanted = if on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let t = time.elapsed_secs();
    for (m, mut light, mut vis) in &mut lights {
        if *vis != wanted {
            *vis = wanted;
        }
        if on {
            light.intensity = match_lumens(t, m.seed);
        }
    }
}

/// Size of the glint at time `t` seconds: a slow, small breath.
pub fn glint_size(t: f32) -> f32 {
    0.035 + 0.012 * (t * 2.6).sin()
}

/// Shows the glint of the focused pickup and lets its size and light
/// breathe. The material all glints share is touched only while one
/// shows, so it is not re-uploaded every frame for nothing.
pub fn show_glint(
    time: Res<Time>,
    focus: Option<Res<Focus>>,
    look: Option<Res<GlintLook>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut glints: Query<(&Glint, &mut Transform, &mut Visibility)>,
) {
    let focused = focus.and_then(|f| f.entity);
    let t = time.elapsed_secs();
    let size = glint_size(t);
    let mut shown = false;
    for (glint, mut t, mut vis) in &mut glints {
        let on = focused == Some(glint.pickup);
        let wanted = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
        if on {
            t.scale = Vec3::splat(size);
            shown = true;
        }
    }
    if !shown {
        return;
    }
    let material = look.and_then(|l| materials.as_mut().and_then(|m| m.get_mut(&l.0)));
    if let Some(mut m) = material {
        m.emissive = glint_emissive(glint_pulse(t));
    }
}

/// Lets valuables twinkle where a light reaches them.
pub fn show_sparkles(
    time: Res<Time>,
    focus: Option<Res<Focus>>,
    field: Option<Res<LightFieldRes>>,
    occluders: Option<Res<Occluders>>,
    mut sparkles: Query<(&Sparkle, &GlobalTransform, &mut Transform, &mut Visibility)>,
) {
    let (Some(field), Some(occluders)) = (field, occluders) else {
        return;
    };
    let focused = focus.and_then(|f| f.entity);
    let t = time.elapsed_secs();
    for (sparkle, global, mut local, mut vis) in &mut sparkles {
        let light = field
            .0
            .illumination_dyn(bridge::v3(global.translation()), &occluders.0);
        let wanted = if sparkle_visible(light, focused == Some(sparkle.pickup)) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
        local.scale = Vec3::splat(sparkle_size(t, sparkle.phase));
    }
}

#[cfg(test)]
mod tests;
