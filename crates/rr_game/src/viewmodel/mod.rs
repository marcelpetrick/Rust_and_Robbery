// SPDX-License-Identifier: GPL-3.0-or-later
//! First-person models of the bow, blackjack and sword, and arrow meshes.
//!
//! Each weapon is one rigid model whose origin is the hand ([`shapes`]);
//! its root hangs under the player camera and is posed as a whole
//! ([`pose`]), so a blow swings blade, guard and grip together. The bow's
//! string is two thin bars from the limb tips to the nock; the nock and the
//! nocked arrow move back as the draw power grows, so the string visibly
//! draws. The bow sways more as fatigue sets in.
//!
//! Everything in hand lives on its own render layer and is drawn by the
//! viewmodel camera ([`camera`]) with a fill lamp that follows the light
//! on the player. For screenshots, [`ViewModelPin`] puts a weapon in hand
//! and holds it in one pose for the whole run (`--equip`, `--pose`).

pub mod camera;
pub mod pose;
pub mod shapes;

pub use camera::{
    EXPOSURE_EV100, VIEWMODEL_LAYER, ViewModelCamera, fill_light, viewmodel_camera,
    viewmodel_layers,
};
pub use pose::{
    BLACKJACK_REST, BOW_REST, DRAW_LENGTH, SWORD_REST, arrow_seat, bar_between, fill_lumens,
    held_pose, nock, sway_offset,
};
pub use shapes::{LIMB_TIP, tip};

use crate::cli::{LaunchOptions, Pose};
use crate::equipment::{Hands, SWING_TIME};
use crate::interact::PlayerInventory;
use crate::level::mesh::to_mesh;
use crate::level::with_tangents;
use crate::models::Model;
use crate::player::PlayerCamera;
use crate::stealth::PlayerExposure;
use crate::textures::{GameMaterials, Mat};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::inventory::{ArrowKind, Equip, Inventory};

/// Radius of the bow string.
pub const STRING_RADIUS: f32 = 0.0022;

/// One held weapon model: the root that carries the pose.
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

/// The fletching of the nocked arrow, with the material of every arrow
/// kind (by [`ArrowKind::index`]) so it shows the kind that will fly.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct NockedVanes(pub Vec<Handle<StandardMaterial>>);

/// The fill lamp that lights what is in hand.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewModelLight;

/// Marks an arrow entity that still needs its mesh.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrowLook;

/// Weapon and pose fixed from the command line for screenshot runs.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewModelPin {
    /// Put this weapon in hand once at the start.
    pub equip: Option<Equip>,
    /// Hold this pose for the whole run.
    pub pose: Option<Pose>,
    /// The weapon has been handed over.
    pub granted: bool,
}

impl ViewModelPin {
    /// The pin asked for on the command line.
    pub fn from_options(options: &LaunchOptions) -> Self {
        Self {
            equip: options.equip,
            pose: options.pose,
            granted: false,
        }
    }

    /// The blow to show (1 to 0): pinned at rest or mid-arc, else `actual`.
    pub fn swing(&self, actual: f32) -> f32 {
        match self.pose {
            None => actual,
            Some(Pose::Swing) => pose::MID_SWING,
            Some(Pose::Rest | Pose::Draw) => 0.0,
        }
    }

    /// The draw power to show: pinned slack or fully drawn, else `actual`.
    pub fn power(&self, actual: f32) -> f32 {
        match self.pose {
            None => actual,
            Some(Pose::Draw) => 1.0,
            Some(Pose::Rest | Pose::Swing) => 0.0,
        }
    }
}

/// Puts `equip` in hand, carrying it first if need be. The bow also gets
/// one arrow of the selected kind if that quiver slot is empty, so there
/// is something to nock.
pub fn grant(inv: &mut Inventory, equip: Equip) {
    match equip {
        Equip::Bow => inv.bow = true,
        Equip::Blackjack => inv.blackjack = true,
        Equip::Sword => inv.sword = true,
    }
    if equip == Equip::Bow && inv.arrows[inv.arrow_kind.index()] == 0 {
        inv.add_arrows(inv.arrow_kind, 1);
    }
    inv.selected = Some(equip);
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

/// Engine meshes of a model with the palette material of each piece.
pub fn model_parts(
    model: &Model,
    palette: &GameMaterials,
    meshes: &mut Assets<Mesh>,
) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
    model
        .pieces
        .iter()
        .map(|(mat, data)| (meshes.add(to_mesh(data.clone())), palette.get(*mat)))
        .collect()
}

/// Shared arrow meshes and fletching materials.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowParts {
    /// Shaft, head and nock with their materials.
    pub body: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The three vanes.
    pub vanes: Handle<Mesh>,
    /// Fletching material of every kind, by [`ArrowKind::index`].
    pub fletch: Vec<Handle<StandardMaterial>>,
}

/// Arrow meshes and materials, built once on first use and shared by the
/// nocked arrow and every arrow in flight.
#[derive(Resource, Debug, Clone, Default)]
pub struct ArrowAssets {
    parts: Option<ArrowParts>,
}

impl ArrowAssets {
    /// The shared parts, building them the first time.
    pub fn parts(
        &mut self,
        palette: &GameMaterials,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> ArrowParts {
        self.parts
            .get_or_insert_with(|| ArrowParts {
                body: model_parts(&shapes::arrow_body(), palette, meshes),
                vanes: meshes.add(to_mesh(shapes::arrow_vanes())),
                fletch: ArrowKind::ALL
                    .iter()
                    .map(|kind| {
                        materials.add(StandardMaterial {
                            base_color: fletching(*kind),
                            perceptual_roughness: 0.9,
                            ..default()
                        })
                    })
                    .collect(),
            })
            .clone()
    }
}

/// One mesh part of something in hand: on the viewmodel layer, casting no
/// shadow.
fn held_part(
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
    parent: Entity,
) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        transform,
        viewmodel_layers(),
        NotShadowCaster,
        ChildOf(parent),
    )
}

/// Builds the weapon models and the fill lamp under a new player camera.
pub fn spawn_viewmodels(
    mut commands: Commands,
    cameras: Query<Entity, Added<PlayerCamera>>,
    palette: Option<Res<GameMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut arrows: ResMut<ArrowAssets>,
) {
    let Some(palette) = palette else {
        return;
    };
    for camera in &cameras {
        let mut roots = Vec::new();
        for (equip, model) in [
            (Equip::Bow, shapes::bow()),
            (Equip::Blackjack, shapes::blackjack()),
            (Equip::Sword, shapes::sword()),
        ] {
            let root = commands
                .spawn((
                    ViewModel(equip),
                    held_pose(equip, 0.0, 0.0, 0.0),
                    Visibility::Hidden,
                    ChildOf(camera),
                ))
                .id();
            for (mesh, material) in model_parts(&model, &palette, &mut meshes) {
                commands.spawn(held_part(mesh, material, Transform::IDENTITY, root));
            }
            roots.push(root);
        }
        let bow = roots[0];
        let bar = meshes.add(with_tangents(Cylinder::new(STRING_RADIUS, 1.0).into()));
        for upper in [true, false] {
            commands.spawn((
                held_part(
                    bar.clone(),
                    palette.get(Mat::Linen),
                    bar_between(tip(upper), nock(0.0)),
                    bow,
                ),
                BowString { upper },
            ));
        }
        let parts = arrows.parts(&palette, &mut meshes, &mut materials);
        let nocked = commands
            .spawn((
                NockedArrow,
                Transform::from_translation(arrow_seat(0.0)),
                Visibility::Hidden,
                ChildOf(bow),
            ))
            .id();
        for (mesh, material) in parts.body {
            commands.spawn(held_part(mesh, material, Transform::IDENTITY, nocked));
        }
        commands.spawn((
            held_part(
                parts.vanes,
                parts.fletch[0].clone(),
                Transform::IDENTITY,
                nocked,
            ),
            NockedVanes(parts.fletch),
        ));
        commands.spawn((fill_light(), ChildOf(camera)));
    }
}

/// Hands the pinned weapon over once.
pub fn apply_pin(mut pin: ResMut<ViewModelPin>, mut inventory: ResMut<PlayerInventory>) {
    let Some(equip) = pin.equip.filter(|_| !pin.granted) else {
        return;
    };
    grant(&mut inventory.0, equip);
    pin.granted = true;
}

fn set_visible(vis: &mut Mut<Visibility>, shown: bool) {
    let wanted = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **vis != wanted {
        **vis = wanted;
    }
}

/// Shows the model in hand, draws the string and swings blows.
#[allow(clippy::type_complexity)] // Four kinds of model parts.
pub fn pose_viewmodels(
    time: Res<Time>,
    inventory: Res<PlayerInventory>,
    hands: Res<Hands>,
    pin: Res<ViewModelPin>,
    mut models: Query<(&ViewModel, &mut Transform, &mut Visibility)>,
    mut strings: Query<(&BowString, &mut Transform), Without<ViewModel>>,
    mut arrows: Query<
        (&mut Transform, &mut Visibility),
        (With<NockedArrow>, Without<ViewModel>, Without<BowString>),
    >,
    mut vanes: Query<(&NockedVanes, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let selected = inventory.0.selected;
    let power = pin.power(hands.bow.draw_power());
    let swing = pin.swing((hands.swing / SWING_TIME).clamp(0.0, 1.0));
    for (model, mut t, mut vis) in &mut models {
        set_visible(&mut vis, selected == Some(model.0));
        *t = held_pose(model.0, swing, time.elapsed_secs(), hands.bow.sway());
    }
    for (s, mut t) in &mut strings {
        *t = bar_between(tip(s.upper), nock(power));
    }
    let kind = inventory.0.arrow_kind;
    let has_arrow = inventory.0.arrows[kind.index()] > 0;
    for (mut t, mut vis) in &mut arrows {
        t.translation = arrow_seat(power);
        set_visible(&mut vis, has_arrow);
    }
    for (all, mut material) in &mut vanes {
        let wanted = &all.0[kind.index()];
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// Dims and brightens the fill lamp with the light on the player.
pub fn light_viewmodels(
    exposure: Res<PlayerExposure>,
    mut lights: Query<&mut PointLight, With<ViewModelLight>>,
) {
    let lumens = fill_lumens(exposure.illumination);
    for mut light in &mut lights {
        light.intensity = lumens;
    }
}

/// Gives new arrows their shaft, head and fletching.
pub fn dress_arrows(
    mut commands: Commands,
    arrows: Query<(Entity, &crate::arrows::Arrow), With<ArrowLook>>,
    palette: Option<Res<GameMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut assets: ResMut<ArrowAssets>,
) {
    let Some(palette) = palette else {
        return;
    };
    for (e, arrow) in &arrows {
        let parts = assets.parts(&palette, &mut meshes, &mut materials);
        let fletch = parts.fletch[arrow.kind.index()].clone();
        commands
            .entity(e)
            .remove::<ArrowLook>()
            .insert(Visibility::default())
            .with_children(|a| {
                for (mesh, material) in parts.body {
                    a.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::IDENTITY));
                }
                a.spawn((
                    Mesh3d(parts.vanes),
                    MeshMaterial3d(fletch),
                    Transform::IDENTITY,
                ));
            });
    }
}

/// First-person models.
#[derive(Debug, Default)]
pub struct ViewModelPlugin;

impl Plugin for ViewModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArrowAssets>()
            .init_resource::<ViewModelPin>()
            .add_systems(
                Update,
                (
                    apply_pin,
                    spawn_viewmodels,
                    pose_viewmodels,
                    light_viewmodels,
                    dress_arrows,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests;
