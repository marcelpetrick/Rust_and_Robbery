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
use super::{ModelLibrary, PropKind, attach_model};
use crate::bridge;
use crate::interact::{Focus, Pickup, PickupKind};
use crate::stealth::{LightFieldRes, Occluders};
use crate::textures::GameMaterials;
use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::inventory::FoodKind;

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

/// The prop that shows a pickup.
pub fn pickup_prop(kind: &PickupKind, id: &str) -> PropKind {
    let seed = id_seed(id);
    match (kind, id) {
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
    }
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
        let kind = pickup_prop(&pickup.kind, &pickup.id);
        attach_model(
            &mut commands,
            &mut library,
            &mut meshes,
            &palette,
            holder,
            kind,
            Transform::IDENTITY,
        );
        let top = library.bounds(kind, &mut meshes).1.y;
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
