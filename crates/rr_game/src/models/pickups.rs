// SPDX-License-Identifier: GPL-3.0-or-later
//! Proper models for pickups, and a soft glint on the one in focus.
//!
//! The interaction code spawns each [`Pickup`] as a simple placeholder
//! mesh whose transform it uses for grabbing. [`dress_pickups`] keeps that
//! transform, drops the placeholder mesh and hangs the prop model below it
//! so the model rests where the placeholder's bottom was, upright. A
//! [`Glint`] child glows gently while the pickup is in focus.

use super::flame::FlameAssets;
use super::{ModelLibrary, PropKind, attach_model};
use crate::interact::{Focus, Pickup, PickupKind};
use crate::textures::GameMaterials;
use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::inventory::FoodKind;

/// The soft light over a pickup in focus.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glint {
    /// The pickup it belongs to.
    pub pickup: Entity,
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
        (PickupKind::Loot { .. }, _) => PropKind::Jar { seed },
        (PickupKind::Food(FoodKind::Apple), _) => PropKind::Apple { seed },
        (PickupKind::Food(FoodKind::Cheese), _) => PropKind::Cheese { seed },
        (PickupKind::Food(_), _) => PropKind::Bread { seed },
        (PickupKind::Bow, _) => PropKind::Bow { seed },
        (PickupKind::Quiver, _) => PropKind::Quiver { seed },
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
    mut library: ResMut<ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    pickups: Query<(Entity, &Pickup, &Transform, Option<&Mesh3d>), Added<Pickup>>,
) {
    let (Some(palette), Some(flames)) = (palette, flames) else {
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
        commands.spawn((
            Mesh3d(flames.tongue.clone()),
            MeshMaterial3d(flames.spark.clone()),
            Transform::from_xyz(0.0, glint_height(top), 0.0).with_scale(Vec3::ZERO),
            Visibility::Hidden,
            Glint { pickup: e },
            NotShadowCaster,
            ChildOf(holder),
        ));
    }
}

/// Size of the glint at time `t` seconds: a slow, small breath.
pub fn glint_size(t: f32) -> f32 {
    0.035 + 0.012 * (t * 2.6).sin()
}

/// Shows the glint of the focused pickup and lets it breathe.
pub fn show_glint(
    time: Res<Time>,
    focus: Option<Res<Focus>>,
    mut glints: Query<(&Glint, &mut Transform, &mut Visibility)>,
) {
    let focused = focus.and_then(|f| f.entity);
    let size = glint_size(time.elapsed_secs());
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
        t.scale = Vec3::splat(size);
    }
}

#[cfg(test)]
mod tests;
