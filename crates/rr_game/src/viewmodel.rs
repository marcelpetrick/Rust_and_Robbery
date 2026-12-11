// SPDX-License-Identifier: GPL-3.0-or-later
//! First-person models of the bow, blackjack and sword, and arrow meshes.
//!
//! The models hang under the player camera. The bow's string is two thin
//! bars from the limb tips to the nock; the nock moves back as the draw
//! power grows, so the string visibly draws. Blows swing the blackjack and
//! sword. The bow sways more as fatigue sets in.

use crate::equipment::Hands;
use crate::interact::PlayerInventory;
use crate::player::PlayerCamera;
use crate::textures::{GameMaterials, Mat};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::inventory::{ArrowKind, Equip};

/// Where the bow grip sits in front of the camera.
pub const BOW_REST: Vec3 = Vec3::new(0.16, -0.2, -0.55);
/// Where the blackjack sits.
pub const BLACKJACK_REST: Vec3 = Vec3::new(0.3, -0.32, -0.5);
/// Where the sword sits.
pub const SWORD_REST: Vec3 = Vec3::new(0.32, -0.36, -0.55);
/// Height of a bow limb tip above or below the grip.
pub const LIMB_TIP: f32 = 0.55;
/// How far the nock moves back at full draw.
pub const DRAW_LENGTH: f32 = 0.32;

/// One held weapon model.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewModel(pub Equip);

/// One half of the bow string.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BowString {
    /// The upper half (else the lower).
    pub upper: bool,
}

/// The nocked arrow on the bow.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NockedArrow;

/// Marks an arrow entity that still needs its mesh.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrowLook;

/// Position of a limb tip relative to the bow grip.
pub fn tip(upper: bool) -> Vec3 {
    let sign = if upper { 1.0 } else { -1.0 };
    Vec3::new(0.0, sign * LIMB_TIP, 0.06)
}

/// Position of the nock relative to the grip at a draw power.
pub fn nock(power: f32) -> Vec3 {
    Vec3::new(0.0, 0.0, 0.06 + DRAW_LENGTH * power.clamp(0.0, 1.0))
}

/// Transform of a thin bar (unit length along +Y) spanning `a` to `b`.
pub fn bar_between(a: Vec3, b: Vec3) -> Transform {
    let d = b - a;
    let len = d.length().max(1e-4);
    Transform {
        translation: (a + b) * 0.5,
        rotation: Quat::from_rotation_arc(Vec3::Y, d / len),
        scale: Vec3::new(1.0, len, 1.0),
    }
}

/// Offset of a weapon during a blow: `t` runs from 1 (start) to 0 (done).
pub fn swing_pose(t: f32) -> Quat {
    let k = (t * std::f32::consts::PI).sin();
    Quat::from_rotation_x(-1.1 * k) * Quat::from_rotation_z(0.4 * k)
}

/// Sway offset of the bow at time `secs` for a sway amount.
pub fn sway_offset(secs: f32, sway: f32) -> Vec3 {
    Vec3::new((secs * 1.7).sin(), (secs * 2.3).cos(), 0.0) * sway * 0.04
}

/// Colour of an arrow's fletching by kind.
pub fn fletching(kind: ArrowKind) -> Color {
    match kind {
        ArrowKind::Broadhead => Color::srgb(0.55, 0.52, 0.46),
        ArrowKind::Water => Color::srgb(0.3, 0.42, 0.55),
        ArrowKind::Fire => Color::srgb(0.6, 0.32, 0.18),
        ArrowKind::Blunt => Color::srgb(0.42, 0.33, 0.24),
        ArrowKind::Poison => Color::srgb(0.36, 0.45, 0.3),
    }
}

/// Builds the weapon models under a new player camera.
pub fn spawn_viewmodels(
    mut commands: Commands,
    cameras: Query<Entity, Added<PlayerCamera>>,
    palette: Option<Res<GameMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(palette) = palette else {
        return;
    };
    for camera in &cameras {
        let oak = palette.get(Mat::Oak);
        let dark = palette.get(Mat::OakDark);
        let iron = palette.get(Mat::Iron);
        let linen = palette.get(Mat::Linen);
        let bar = meshes.add(Cylinder::new(0.004, 1.0));
        commands
            .spawn((
                ViewModel(Equip::Bow),
                Transform::from_translation(BOW_REST),
                Visibility::Hidden,
                ChildOf(camera),
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.035, 0.14, 0.04))),
                    MeshMaterial3d(linen.clone()),
                    Transform::default(),
                    NotShadowCaster,
                ));
                for upper in [true, false] {
                    let sign = if upper { 1.0 } else { -1.0 };
                    b.spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.025, LIMB_TIP, 0.03))),
                        MeshMaterial3d(oak.clone()),
                        Transform::from_xyz(0.0, sign * LIMB_TIP * 0.5, 0.03)
                            .with_rotation(Quat::from_rotation_x(sign * 0.11)),
                        NotShadowCaster,
                    ));
                    b.spawn((
                        Mesh3d(bar.clone()),
                        MeshMaterial3d(linen.clone()),
                        bar_between(tip(upper), nock(0.0)),
                        BowString { upper },
                        NotShadowCaster,
                    ));
                }
                b.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.005, 0.7))),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_xyz(-0.02, 0.0, -0.2)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                    NockedArrow,
                    NotShadowCaster,
                ));
            });
        commands
            .spawn((
                ViewModel(Equip::Blackjack),
                Transform::from_translation(BLACKJACK_REST),
                Visibility::Hidden,
                ChildOf(camera),
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(meshes.add(Capsule3d::new(0.045, 0.16))),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_xyz(0.0, 0.08, -0.06)
                        .with_rotation(Quat::from_rotation_x(-0.8)),
                    NotShadowCaster,
                ));
                b.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.018, 0.14))),
                    MeshMaterial3d(linen.clone()),
                    Transform::from_xyz(0.0, -0.05, 0.03)
                        .with_rotation(Quat::from_rotation_x(-0.8)),
                    NotShadowCaster,
                ));
            });
        commands
            .spawn((
                ViewModel(Equip::Sword),
                Transform::from_translation(SWORD_REST),
                Visibility::Hidden,
                ChildOf(camera),
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.045, 0.75, 0.008))),
                    MeshMaterial3d(iron.clone()),
                    Transform::from_xyz(0.0, 0.47, -0.2)
                        .with_rotation(Quat::from_rotation_x(-0.55)),
                    NotShadowCaster,
                ));
                b.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.2, 0.025, 0.03))),
                    MeshMaterial3d(iron),
                    Transform::from_xyz(0.0, 0.08, -0.03)
                        .with_rotation(Quat::from_rotation_x(-0.55)),
                    NotShadowCaster,
                ));
                b.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.017, 0.14))),
                    MeshMaterial3d(dark),
                    Transform::from_xyz(0.0, 0.0, 0.0).with_rotation(Quat::from_rotation_x(-0.55)),
                    NotShadowCaster,
                ));
            });
    }
}

/// Shows the model in hand, draws the string and swings blows.
#[allow(clippy::type_complexity)] // Three kinds of model parts.
pub fn pose_viewmodels(
    time: Res<Time>,
    inventory: Res<PlayerInventory>,
    hands: Res<Hands>,
    mut models: Query<(&ViewModel, &mut Transform, &mut Visibility)>,
    mut strings: Query<(&BowString, &mut Transform), Without<ViewModel>>,
    mut arrows: Query<&mut Visibility, (With<NockedArrow>, Without<ViewModel>, Without<BowString>)>,
) {
    let selected = inventory.0.selected;
    let power = hands.bow.draw_power();
    let swing = (hands.swing / crate::equipment::SWING_TIME).clamp(0.0, 1.0);
    for (model, mut t, mut vis) in &mut models {
        let shown = selected == Some(model.0);
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
        match model.0 {
            Equip::Bow => {
                t.translation = BOW_REST + sway_offset(time.elapsed_secs(), hands.bow.sway());
                t.rotation = Quat::from_rotation_z(-0.15);
            }
            Equip::Blackjack => {
                t.translation = BLACKJACK_REST;
                t.rotation = swing_pose(swing);
            }
            Equip::Sword => {
                t.translation = SWORD_REST;
                t.rotation = swing_pose(swing);
            }
        }
    }
    for (s, mut t) in &mut strings {
        *t = bar_between(tip(s.upper), nock(power));
    }
    let has_arrow = inventory.0.arrows[inventory.0.arrow_kind.index()] > 0;
    for mut vis in &mut arrows {
        let wanted = if has_arrow {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != wanted {
            *vis = wanted;
        }
    }
}

/// Gives new arrows their shaft and fletching.
pub fn dress_arrows(
    mut commands: Commands,
    arrows: Query<(Entity, &crate::arrows::Arrow), With<ArrowLook>>,
    palette: Option<Res<GameMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(palette) = palette else {
        return;
    };
    for (e, arrow) in &arrows {
        let fletch = materials.add(StandardMaterial {
            base_color: fletching(arrow.kind),
            perceptual_roughness: 0.9,
            ..default()
        });
        commands
            .entity(e)
            .remove::<ArrowLook>()
            .insert(Visibility::default())
            .with_children(|a| {
                a.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.006, 0.75))),
                    MeshMaterial3d(palette.get(Mat::OakDark)),
                    Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
                a.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.03, 0.004, 0.1))),
                    MeshMaterial3d(fletch),
                    Transform::from_xyz(0.0, 0.0, 0.3),
                ));
            });
    }
}

/// First-person models.
#[derive(Debug, Default)]
pub struct ViewModelPlugin;

impl Plugin for ViewModelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_viewmodels, pose_viewmodels, dress_arrows).chain(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{game_app, run};

    #[test]
    fn the_string_draws_back_with_power() {
        assert!(tip(true).abs_diff_eq(Vec3::new(0.0, LIMB_TIP, 0.06), 1e-6));
        assert!(tip(false).abs_diff_eq(Vec3::new(0.0, -LIMB_TIP, 0.06), 1e-6));
        assert!(nock(0.0).abs_diff_eq(Vec3::new(0.0, 0.0, 0.06), 1e-6));
        assert!(nock(2.0).abs_diff_eq(Vec3::new(0.0, 0.0, 0.06 + DRAW_LENGTH), 1e-6));
        let rest = bar_between(tip(true), nock(0.0));
        let drawn = bar_between(tip(true), nock(1.0));
        assert!(drawn.scale.y > rest.scale.y);
        // The bar's +Y end sits on the nock.
        let end = drawn.translation + drawn.rotation * Vec3::Y * drawn.scale.y * 0.5;
        assert!(end.abs_diff_eq(nock(1.0), 1e-5), "{end}");
        let still = bar_between(Vec3::ZERO, Vec3::ZERO);
        assert!((still.scale.y - 1e-4).abs() < 1e-9);
    }

    #[test]
    fn blows_and_sway() {
        assert!(swing_pose(0.0).abs_diff_eq(Quat::IDENTITY, 1e-6));
        assert!(swing_pose(1.0).abs_diff_eq(Quat::IDENTITY, 1e-5));
        let mid = swing_pose(0.5);
        assert!(mid.abs_diff_eq(
            Quat::from_rotation_x(-1.1) * Quat::from_rotation_z(0.4),
            1e-6
        ));
        assert_eq!(sway_offset(3.0, 0.0), Vec3::ZERO);
        assert!(sway_offset(0.0, 1.0).abs_diff_eq(Vec3::new(0.0, 0.04, 0.0), 1e-6));
        let colours: std::collections::HashSet<String> = ArrowKind::ALL
            .iter()
            .map(|k| format!("{:?}", fletching(*k)))
            .collect();
        assert_eq!(colours.len(), 5);
    }

    #[test]
    fn the_selected_model_shows_and_arrows_get_meshes() {
        let mut app = game_app();
        run(&mut app, 1);
        let count = app
            .world_mut()
            .query::<&ViewModel>()
            .iter(app.world())
            .count();
        assert_eq!(count, 3);
        app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Sword);
        run(&mut app, 1);
        let shown: Vec<Equip> = app
            .world_mut()
            .query::<(&ViewModel, &Visibility)>()
            .iter(app.world())
            .filter(|(_, v)| **v == Visibility::Inherited)
            .map(|(m, _)| m.0)
            .collect();
        assert_eq!(shown, vec![Equip::Sword]);
        let hidden_arrows = app
            .world_mut()
            .query_filtered::<&Visibility, With<NockedArrow>>()
            .iter(app.world())
            .all(|v| *v == Visibility::Hidden);
        assert!(hidden_arrows, "no arrows carried yet");
        let e = app
            .world_mut()
            .spawn((
                crate::arrows::Arrow {
                    vel: Vec3::ZERO,
                    kind: ArrowKind::Water,
                    stuck: true,
                    age: 0.0,
                },
                Transform::default(),
                ArrowLook,
            ))
            .id();
        run(&mut app, 1);
        assert!(app.world().get::<ArrowLook>(e).is_none());
        assert_eq!(app.world().get::<Children>(e).unwrap().len(), 2);
    }
}
