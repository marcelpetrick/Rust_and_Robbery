// SPDX-License-Identifier: GPL-3.0-or-later
//! The glow of a fire arrow.
//!
//! A fire arrow carries an oil-soaked wrap behind its head that burns: an
//! emissive tip, a small point light that flickers like the level's torches
//! ([`crate::level::flicker`]) and a few embers that rise off the wrap and
//! fade. The nocked arrow shows it while a fire arrow is on the string;
//! arrows in flight get it when they are dressed ([`ArrowFire`]), and it
//! moves with them. When a loosed arrow stops burning (it has stuck long
//! enough or water put it out, see [`crate::arrows::arrow_burns`]),
//! [`quench_arrow_fires`] takes the glow away. The light casts no shadows:
//! a moving point light with shadows redraws six shadow maps every frame,
//! and there is no graphics preset yet that could pay for them.

use super::camera::VIEWMODEL_LAYER;
use super::shapes::SHAFT_FRONT;
use crate::arrows::{Arrow, Doused, arrow_burns};
use crate::level::flicker;
use crate::level::mesh::to_mesh;
use crate::models::geom::ellipsoid;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Brightness of the fire arrow's light at an even flicker, in lumens:
/// more than a candle (160), well below a torch (1100).
pub const FIRE_LUMENS: f32 = 420.0;
/// Reach of the fire arrow's light in metres.
pub const FIRE_RANGE: f32 = 4.0;
/// Colour of the fire arrow's light.
pub const FIRE_COLOR: Color = Color::srgb(1.0, 0.56, 0.22);
/// Centre of the burning wrap, just behind the arrow head (arrow space).
pub const FIRE_TIP: Vec3 = Vec3::new(0.0, 0.0, SHAFT_FRONT + 0.03);
/// How high above the wrap the light hangs.
pub const LIGHT_LIFT: f32 = 0.03;
/// Emissive strength of the wrap.
pub const WRAP_GLOW: f32 = 6.0;
/// Emissive strength of an ember.
pub const EMBER_GLOW: f32 = 9.0;
/// Embers rising off one fire arrow.
pub const EMBERS: usize = 4;
/// Seconds an ember lives.
pub const EMBER_PERIOD: f32 = 0.8;
/// How high an ember rises before it is gone.
pub const EMBER_RISE: f32 = 0.1;
/// Flicker seed of the fire arrow's light.
pub const FIRE_SEED: u32 = 0x0F1E;

/// Brightness of the fire arrow's light at time `secs`.
pub fn fire_lumens(secs: f32) -> f32 {
    FIRE_LUMENS * flicker(secs, FIRE_SEED)
}

/// Where ember `index` is at time `secs` (arrow space): it starts on
/// the wrap, rises and drifts out, and shrinks away, then starts again.
/// The embers are spread evenly over one life.
pub fn ember_transform(index: usize, secs: f32) -> Transform {
    let life = (secs / EMBER_PERIOD + index as f32 / EMBERS as f32).rem_euclid(1.0);
    let angle = index as f32 * 2.4;
    let spread = 0.004 + 0.014 * life;
    let at = FIRE_TIP
        + Vec3::new(
            spread * angle.cos(),
            EMBER_RISE * life,
            spread * angle.sin(),
        );
    Transform::from_translation(at).with_scale(Vec3::splat(1.0 - life))
}

/// A glowing material: dark where unlit, burning orange in itself.
pub fn ember_material(glow: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(0.2, 0.08, 0.03),
        emissive: LinearRgba::rgb(glow, glow * 0.42, glow * 0.1),
        perceptual_roughness: 1.0,
        ..default()
    }
}

/// The light of a fire arrow.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FireLight;

/// The glow of a loosed fire arrow, as opposed to the one on the string.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrowFire;

/// One ember of a fire arrow.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ember(pub usize);

/// Shared meshes and materials of the fire glow.
#[derive(Debug, Clone, PartialEq)]
pub struct FireParts {
    /// The burning wrap.
    pub wrap: Handle<Mesh>,
    /// One ember.
    pub ember: Handle<Mesh>,
    /// Material of the wrap.
    pub wrap_glow: Handle<StandardMaterial>,
    /// Material of the embers.
    pub ember_glow: Handle<StandardMaterial>,
}

/// The fire glow's parts, built once on first use.
#[derive(Resource, Debug, Clone, Default)]
pub struct FireAssets {
    parts: Option<FireParts>,
}

impl FireAssets {
    /// The shared parts, building them the first time.
    pub fn parts(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> FireParts {
        self.parts
            .get_or_insert_with(|| FireParts {
                wrap: meshes.add(to_mesh(ellipsoid(Vec3::new(0.0085, 0.0085, 0.024), 4, 8))),
                ember: meshes.add(to_mesh(ellipsoid(Vec3::splat(0.0022), 2, 4))),
                wrap_glow: materials.add(ember_material(WRAP_GLOW)),
                ember_glow: materials.add(ember_material(EMBER_GLOW)),
            })
            .clone()
    }
}

/// The layers the light of a nocked fire arrow lights: the world around
/// the player and the bow in hand.
pub fn nocked_light_layers() -> RenderLayers {
    RenderLayers::from_layers(&[0, VIEWMODEL_LAYER])
}

/// Spawns the glow under `parent` (an arrow): the burning wrap and the
/// embers on `layers`, and the light, lighting `light_layers`. Returns
/// the entity that holds all of it, so it can be shown and hidden at once.
pub fn spawn_fire(
    commands: &mut Commands,
    parts: &FireParts,
    parent: Entity,
    layers: &RenderLayers,
    light_layers: RenderLayers,
) -> Entity {
    let holder = commands
        .spawn((Transform::IDENTITY, Visibility::default(), ChildOf(parent)))
        .id();
    commands.spawn((
        Mesh3d(parts.wrap.clone()),
        MeshMaterial3d(parts.wrap_glow.clone()),
        Transform::from_translation(FIRE_TIP),
        layers.clone(),
        NotShadowCaster,
        ChildOf(holder),
    ));
    for index in 0..EMBERS {
        commands.spawn((
            Mesh3d(parts.ember.clone()),
            MeshMaterial3d(parts.ember_glow.clone()),
            ember_transform(index, 0.0),
            Ember(index),
            layers.clone(),
            NotShadowCaster,
            ChildOf(holder),
        ));
    }
    commands.spawn((
        PointLight {
            color: FIRE_COLOR,
            intensity: fire_lumens(0.0),
            range: FIRE_RANGE,
            radius: 0.02,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(FIRE_TIP + Vec3::Y * LIGHT_LIFT),
        light_layers,
        FireLight,
        ChildOf(holder),
    ));
    holder
}

/// Flickers every fire arrow's light and moves its embers.
pub fn animate_fire(
    time: Res<Time>,
    mut lights: Query<&mut PointLight, With<FireLight>>,
    mut embers: Query<(&Ember, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for mut light in &mut lights {
        light.intensity = fire_lumens(t);
    }
    for (ember, mut tr) in &mut embers {
        *tr = ember_transform(ember.0, t);
    }
}

/// Takes the glow off loosed arrows that no longer burn.
pub fn quench_arrow_fires(
    mut commands: Commands,
    fires: Query<(Entity, &ChildOf), With<ArrowFire>>,
    arrows: Query<(&Arrow, Has<Doused>)>,
) {
    for (glow, parent) in &fires {
        if arrows
            .get(parent.parent())
            .is_ok_and(|(arrow, doused)| !arrow_burns(arrow, doused))
        {
            commands.entity(glow).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fire_arrow_flickers_between_a_candle_and_a_torch() {
        for k in 0..400 {
            let lumens = fire_lumens(k as f32 * 0.05);
            assert!(
                (FIRE_LUMENS * 0.84..=FIRE_LUMENS * 1.06).contains(&lumens),
                "{lumens}"
            );
            assert!(lumens > 160.0, "{lumens}");
            assert!(lumens < 1100.0, "{lumens}");
        }
        let all: Vec<f32> = (0..100).map(|k| fire_lumens(k as f32 * 0.1)).collect();
        let spread = all.iter().copied().fold(f32::MIN, f32::max)
            - all.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread > FIRE_LUMENS * 0.05, "it flickers: {spread}");
        assert_eq!(fire_lumens(1.3), FIRE_LUMENS * flicker(1.3, FIRE_SEED));
    }

    #[test]
    fn embers_rise_off_the_wrap_shrink_and_start_again() {
        let born = ember_transform(0, 0.0);
        assert!(
            born.translation
                .abs_diff_eq(FIRE_TIP + Vec3::new(0.004, 0.0, 0.0), 1e-6)
        );
        assert_eq!(born.scale, Vec3::ONE);
        let half = ember_transform(0, EMBER_PERIOD * 0.5);
        assert!((half.translation.y - EMBER_RISE * 0.5).abs() < 1e-5);
        assert!((half.scale.x - 0.5).abs() < 1e-5);
        let late = ember_transform(0, EMBER_PERIOD * 0.99);
        assert!(late.translation.y > half.translation.y);
        assert!(late.scale.x < 0.02);
        let again = ember_transform(0, EMBER_PERIOD);
        assert!(again.translation.abs_diff_eq(born.translation, 1e-5));
        // Spread over one life, each on its own side; never below the wrap,
        // even for times before the start.
        let heights: Vec<f32> = (0..EMBERS)
            .map(|i| ember_transform(i, 0.0).translation.y)
            .collect();
        for (i, h) in heights.iter().enumerate() {
            assert!(
                (h - EMBER_RISE * i as f32 / EMBERS as f32).abs() < 1e-5,
                "{i}: {h}"
            );
        }
        for k in -20..20 {
            for i in 0..EMBERS {
                let t = ember_transform(i, k as f32 * 0.13);
                assert!(t.translation.y >= FIRE_TIP.y - 1e-6);
                assert!(t.translation.y < EMBER_RISE);
                assert!(t.scale.x > 0.0);
                assert!(t.scale.x <= 1.0);
            }
        }
    }

    #[test]
    fn the_wrap_and_the_embers_burn() {
        let m = ember_material(WRAP_GLOW);
        assert_eq!(m.emissive, LinearRgba::rgb(6.0, 6.0 * 0.42, 0.6));
        assert!(m.emissive.red > m.emissive.green);
        assert!(m.emissive.green > m.emissive.blue);
        const { assert!(EMBER_GLOW > WRAP_GLOW) };
        assert_eq!(
            nocked_light_layers(),
            RenderLayers::layer(0).with(VIEWMODEL_LAYER)
        );
        const { assert!(FIRE_TIP.z > SHAFT_FRONT, "behind the head") };
        // Like a level light, it is drawn twice as far as guards reckon it.
        assert!((FIRE_RANGE - 2.0 * crate::arrows::FIRE_ARROW_REACH).abs() < f32::EPSILON);
    }
}
