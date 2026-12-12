// SPDX-License-Identifier: GPL-3.0-or-later
//! The viewmodel camera and its fill lamp.
//!
//! Weapons in hand are drawn by a second camera, a child of the world
//! camera, that sees only [`VIEWMODEL_LAYER`]. The world camera does not
//! see that layer, so weapons never poke into walls and get no fog.
//!
//! How the two cameras share one picture (checked against the Bevy 0.20.1
//! render code):
//! - Cameras with the same target, texture usages, format (both HDR) and
//!   MSAA share one main texture. The viewmodel camera loads it
//!   (`ClearColorConfig::None`) and clears only depth, so the weapon lands
//!   on top of the finished world.
//! - Tonemapping is a full-screen pass over that shared texture. If both
//!   cameras tonemapped, the world would be tonemapped twice, so the world
//!   camera keeps bloom and fog but uses `Tonemapping::None`, and this
//!   camera tonemaps the whole frame once with the same curve and exposure.
//! - The UI pass draws into the main texture of the UI camera before it is
//!   written out. This camera is the default UI camera, so the HUD is drawn
//!   last, over the weapon, and is tonemapped exactly as before.
//! - It writes the finished frame with a plain replace, whatever the alpha.
//!
//! World lights do not reach layer 1, so the weapon has its own fill lamp,
//! dimmed and brightened with the light on the player.

use super::ViewModelLight;
use super::pose::{FILL_FLOOR, VIEW_FAR, VIEW_FOV_DEGREES, VIEW_NEAR};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Camera3dDepthLoadOp, CameraOutputMode, ClearColorConfig, Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;

/// Render layer of everything in hand.
pub const VIEWMODEL_LAYER: usize = 1;
/// Render order of the viewmodel camera: after the world camera (0).
pub const VIEWMODEL_ORDER: isize = 1;
/// Exposure of both cameras: a moonlit night.
pub const EXPOSURE_EV100: f32 = 2.0;
/// Where the fill lamp hangs: above, left of and just behind the eye.
pub const FILL_OFFSET: Vec3 = Vec3::new(-0.3, 0.35, 0.05);
/// Reach of the fill lamp; it only has to light what is in hand.
pub const FILL_RANGE: f32 = 2.0;

/// Marks the viewmodel camera, which tonemaps and finishes the frame.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewModelCamera;

/// The render layers of everything in hand.
pub fn viewmodel_layers() -> RenderLayers {
    RenderLayers::layer(VIEWMODEL_LAYER)
}

/// Projection of the viewmodel camera: a fixed 60 degree view with a near
/// plane of one centimetre.
pub fn viewmodel_projection() -> Projection {
    Projection::from(PerspectiveProjection {
        fov: VIEW_FOV_DEGREES.to_radians(),
        near: VIEW_NEAR,
        far: VIEW_FAR,
        ..default()
    })
}

/// Components of the viewmodel camera. Spawn it as a child of the world
/// camera (identity transform) on the same render target.
pub fn viewmodel_camera() -> (
    ViewModelCamera,
    Camera3d,
    Camera,
    Projection,
    RenderLayers,
    Hdr,
    Tonemapping,
    Exposure,
    Transform,
) {
    (
        ViewModelCamera,
        Camera3d {
            depth_load_op: Camera3dDepthLoadOp::Clear(0.0),
            ..default()
        },
        Camera {
            order: VIEWMODEL_ORDER,
            clear_color: ClearColorConfig::None,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::REPLACE),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        viewmodel_projection(),
        viewmodel_layers(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Exposure {
            ev100: EXPOSURE_EV100,
        },
        Transform::IDENTITY,
    )
}

/// Components of the fill lamp, a child of the player camera. Its
/// brightness follows the light on the player (see
/// [`super::pose::fill_lumens`]); it casts no shadows.
pub fn fill_light() -> (PointLight, Transform, RenderLayers, ViewModelLight) {
    (
        PointLight {
            color: Color::srgb(1.0, 0.9, 0.78),
            intensity: FILL_FLOOR,
            range: FILL_RANGE,
            radius: 0.05,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(FILL_OFFSET),
        viewmodel_layers(),
        ViewModelLight,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_viewmodel_camera_draws_over_the_world_once() {
        let (marker, cam3d, camera, projection, layers, _, tonemapping, exposure, transform) =
            viewmodel_camera();
        assert_eq!(marker, ViewModelCamera);
        assert!(matches!(cam3d.depth_load_op, Camera3dDepthLoadOp::Clear(d) if d == 0.0));
        assert_eq!(camera.order, 1);
        assert!(matches!(camera.clear_color, ClearColorConfig::None));
        assert!(matches!(
            camera.output_mode,
            CameraOutputMode::Write {
                blend_state: Some(b),
                clear_color: ClearColorConfig::None,
            } if b == BlendState::REPLACE
        ));
        let Projection::Perspective(p) = projection else {
            panic!("perspective expected");
        };
        assert!((p.fov - 60.0_f32.to_radians()).abs() < 1e-6);
        assert!((p.near - 0.01).abs() < f32::EPSILON);
        assert!((p.far - 10.0).abs() < f32::EPSILON);
        assert_eq!(layers, RenderLayers::layer(1));
        assert!(
            !layers.intersects(&RenderLayers::default()),
            "not on the world layer"
        );
        assert_eq!(tonemapping, Tonemapping::TonyMcMapface);
        assert!((exposure.ev100 - 2.0).abs() < f32::EPSILON);
        assert_eq!(transform, Transform::IDENTITY);
    }

    #[test]
    fn the_fill_lamp_lights_only_the_hand() {
        let (light, transform, layers, _) = fill_light();
        assert!((light.intensity - FILL_FLOOR).abs() < f32::EPSILON);
        assert!((light.range - 2.0).abs() < f32::EPSILON);
        assert!(!light.shadow_maps_enabled);
        assert_eq!(transform.translation, Vec3::new(-0.3, 0.35, 0.05));
        assert_eq!(layers, viewmodel_layers());
    }
}
