// SPDX-License-Identifier: GPL-3.0-or-later
//! Low ground mist in a few places of a level.
//!
//! Each [`MistPatch`] of the level layout becomes one Bevy [`FogVolume`]: a
//! box of fog that the renderer ray-marches only where the box covers the
//! screen. A small 3D density texture from [`density_voxels`] shapes every
//! patch: its top and its rim wander with noise and fade out softly, it
//! fades in at the ground, and lumps leave holes, so neither the box nor a
//! flat-topped cylinder shows. The patches are thin ([`DENSITY_SCALE`]), so
//! the lumps show as shades, and a patch beside a burning torch or brazier
//! scatters less light ([`mist_light`]), so it does not glow as a shape
//! (WISH-083). The moonlight and the level's torches, braziers and candles
//! scatter in the mist; the patches drift and swell slowly and thin out
//! with distance.
//!
//! [`MistPlugin`] also switches on what the fog pass needs: a
//! [`VolumetricFog`] on the player camera and a [`VolumetricLight`] on the
//! moonlight and on every point light.

use crate::level::GameLight;
use crate::level::blueprint::{LevelLayout, LightKind};
use crate::player::PlayerCamera;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{FogVolume, VolumetricFog, VolumetricLight};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::textures::noise::fbm;

/// A patch of ground mist in level data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MistPatch {
    /// Ground point at the middle of the patch.
    pub center: Vec3,
    /// Horizontal radius in metres; the mist thins out towards it.
    pub radius: f32,
    /// Thickness of the mist layer in metres.
    pub height: f32,
    /// Thickness of the mist (about 0.3 thin to 0.7 thick). The fog density
    /// at the thickest point is this times [`DENSITY_SCALE`].
    pub density: f32,
}

/// A spawned mist patch.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct MistVolume {
    /// The level data it was made from.
    pub patch: MistPatch,
    /// Per-patch variation of drift, swell and shape.
    pub seed: u32,
}

/// The shared density texture of all patches.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct MistTexture(pub Handle<Image>);

/// Density texture size: x, y (up) and z voxels.
pub const VOXELS: (u32, u32, u32) = (32, 16, 32);
/// How far the mist box reaches below the ground, so its floor is hidden.
pub const SINK: f32 = 0.2;
/// Largest drift of a patch from its place, in metres.
pub const DRIFT: f32 = 0.35;
/// Mist is at full strength up to this distance from the eye.
pub const FADE_START: f32 = 22.0;
/// Mist has faded out completely at this distance.
pub const FADE_END: f32 = 48.0;
/// Colour of the mist droplets.
pub const MIST_COLOR: Color = Color::srgb(0.78, 0.82, 0.9);
/// Boost of the light the mist scatters. The moonlight is only a few lux
/// and the night exposure is low, so without it the mist would vanish
/// against the ground; with it the patches glow softly near torches and
/// braziers and show grey in the open moonlight.
pub const MIST_LIGHT: f32 = 12.0;
/// Scale of every patch's density. The glow of a fog step is about
/// `d · exp(−d · R · 0.54)` for a density `d` and a box radius `R` of about
/// 3.7 m (Bevy's `volumetric_fog.wesl`): from `d` = 0.25 on it hardly
/// grows, so a thick patch showed as one even, glowing body with an edge.
/// Scaled, the thickest patch stays at about 0.2 or below, where the glow
/// follows the density and the lumps and the soft rim show (WISH-083).
pub const DENSITY_SCALE: f32 = 0.3;
/// Part of [`MIST_LIGHT`] left to a patch with a burning torch or brazier
/// over it or within [`LAMP_NEAR`] metres of its rim, so mist beside a
/// lamp does not glow as a bright shape.
pub const LAMP_DIM: f32 = 0.4;
/// Gap in metres between a lamp and a patch's rim up to which the patch
/// gets only [`LAMP_DIM`] of the light.
pub const LAMP_NEAR: f32 = 1.0;
/// Gap in metres from which a lamp no longer dims a patch.
pub const LAMP_FAR: f32 = 6.0;
/// Ray-march steps per pixel; low because the patches are small.
pub const STEPS: u32 = 24;

/// Hermite smoothstep from 0 at `edge0` to 1 at `edge1`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Lowest and highest top of the mist, as parts of the box height.
pub const TOP_RANGE: (f32, f32) = (0.45, 0.92);
/// Narrowest and widest rim of the mist, in half widths of the box.
pub const RIM_RANGE: (f32, f32) = (0.6, 0.95);

/// Noise of `seed` at `x`, `z`, stretched so it spans most of `range`.
fn wander(x: f32, z: f32, seed: u32, range: (f32, f32)) -> f32 {
    let n = smoothstep(0.3, 0.7, fbm(x * 5.0, z * 5.0, 5, 2, seed));
    range.0 + (range.1 - range.0) * n
}

/// Height (in the unit box) above the ground point `x`, `z` where the mist
/// of `seed` ends: it wanders between the limits of [`TOP_RANGE`], so the
/// top is low and uneven, never the flat top of the box.
pub fn top_height(x: f32, z: f32, seed: u32) -> f32 {
    wander(x + 5.7, z + 9.3, seed ^ 0x7A, TOP_RANGE)
}

/// Distance from the middle (in half widths of the unit box) at which the
/// mist of `seed` ends near the ground point `x`, `z`: it wanders between
/// the limits of [`RIM_RANGE`], so the rim is ragged, never a circle.
pub fn rim_radius(x: f32, z: f32, seed: u32) -> f32 {
    wander(x + 13.1, z + 4.3, seed ^ 0x51, RIM_RANGE)
}

/// Height of the ground in the unit box of a patch 1 m high: the box
/// reaches [`SINK`] below the ground. Patches of 0.8 to 1.1 m put it
/// between 0.15 and 0.2; the soft fade around it covers the difference.
pub const GROUND_Y: f32 = SINK / (1.0 + SINK);
/// Half width (in the unit box) of the fade at the ground: the mist starts
/// below the ground and is full just above it, so the ground cuts no thick
/// layer in a hard line.
pub const GROUND_FADE: f32 = 0.12;
/// Where the rim fade starts, as a part of the rim radius: the mist thins
/// from near the middle on, so its edge is a wide soft band, not a line.
pub const RIM_SOFT: f32 = 0.1;
/// The noise values between which the lumps go from a hole to full mist.
/// Most noise values lie between them, so the lumps show as shades and
/// holes that break the outline.
pub const LUMP_EDGES: (f32, f32) = (0.38, 0.68);

/// The rim fade at `r` half widths from the middle, for a rim at `rim`:
/// 1 up to [`RIM_SOFT`] of the rim, falling softly to 0 at the rim.
pub fn rim_fade(r: f32, rim: f32) -> f32 {
    1.0 - smoothstep(RIM_SOFT * rim, rim, r)
}

/// The top fade at height `y` of the unit box for a top at `top`: 1 up to
/// where the ground fade ends, then falling as the square of the way up to
/// 0 at the top, so the upper part holds little mist.
pub fn top_fade(y: f32, top: f32) -> f32 {
    let low = GROUND_Y + GROUND_FADE;
    let up = ((y - low) / (top - low)).clamp(0.0, 1.0);
    (1.0 - up) * (1.0 - up)
}

/// The fade at the ground: 0 well below it, a half at [`GROUND_Y`], 1 from
/// [`GROUND_FADE`] above it.
pub fn ground_fade(y: f32) -> f32 {
    smoothstep(GROUND_Y - GROUND_FADE, GROUND_Y + GROUND_FADE, y)
}

/// The outline of the mist at a point in the unit box, without its lumps:
/// the rim fade times the top fade times the ground fade. It is 0 at the
/// rim, at the top and on the floor of the box.
pub fn shape_at(p: Vec3, seed: u32) -> f32 {
    let dx = p.x * 2.0 - 1.0;
    let dz = p.z * 2.0 - 1.0;
    let r = (dx * dx + dz * dz).sqrt();
    rim_fade(r, rim_radius(p.x, p.z, seed))
        * top_fade(p.y, top_height(p.x, p.z, seed))
        * ground_fade(p.y)
}

/// The lumps of the mist at a point in the unit box, from 0 (a hole) to 1.
pub fn lumps_at(p: Vec3, seed: u32) -> f32 {
    let n = fbm(p.x * 4.0, p.z * 4.0 + p.y * 2.5, 4, 3, seed);
    smoothstep(LUMP_EDGES.0, LUMP_EDGES.1, n)
}

/// Density of the mist texture at a point in the unit box (`0..1` on each
/// axis, y up): thick in the middle just above the ground, zero on every
/// face of the box and above its uneven top, with lumps and holes.
pub fn density_at(p: Vec3, seed: u32) -> f32 {
    shape_at(p, seed) * lumps_at(p, seed)
}

/// Voxels of the density texture, x fastest, then y, then z, one byte each.
pub fn density_voxels(size: (u32, u32, u32), seed: u32) -> Vec<u8> {
    let (w, h, d) = size;
    let mut data = Vec::with_capacity((w * h * d) as usize);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let p = Vec3::new(
                    x as f32 / (w - 1) as f32,
                    y as f32 / (h - 1) as f32,
                    z as f32 / (d - 1) as f32,
                );
                data.push((density_at(p, seed) * 255.0).round() as u8);
            }
        }
    }
    data
}

/// The density texture as a 3D image with clamped, filtered sampling.
pub fn density_image(size: (u32, u32, u32), seed: u32) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: size.2,
        },
        TextureDimension::D3,
        density_voxels(size, seed),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Slow wander of a patch around its place, at most [`DRIFT`] metres.
pub fn drift_offset(t: f32, seed: u32) -> Vec3 {
    let phase = (seed % 360) as f32 * 0.017_453_3;
    let a = t * 0.05 + phase;
    let b = t * 0.031 + phase * 1.7;
    Vec3::new(a.sin(), 0.0, b.cos()) * (DRIFT * std::f32::consts::FRAC_1_SQRT_2)
}

/// Slow swelling of a patch's density; stays in `[0.8, 1.0]`.
pub fn swell(t: f32, seed: u32) -> f32 {
    let phase = (seed % 97) as f32 * 0.31;
    0.9 + 0.1 * (t * 0.09 + phase).sin()
}

/// Fade with distance from the eye: 1 up to [`FADE_START`], 0 from
/// [`FADE_END`] on.
pub fn distance_fade(distance: f32) -> f32 {
    1.0 - smoothstep(FADE_START, FADE_END, distance)
}

/// Density of a patch at time `t`, seen from `distance` metres.
pub fn patch_density(patch: &MistPatch, t: f32, seed: u32, distance: f32) -> f32 {
    patch.density * DENSITY_SCALE * swell(t, seed) * distance_fade(distance)
}

/// The light a patch scatters: [`MIST_LIGHT`], dimmed to [`LAMP_DIM`] of it
/// by the nearest burning torch or brazier of `lamps` (with their
/// positions) and rising softly to the full light from [`LAMP_NEAR`] to
/// [`LAMP_FAR`] metres between the lamp and the patch's rim. Height does
/// not count. Candles are too weak to make the mist glow.
pub fn mist_light<'a>(
    patch: &MistPatch,
    lamps: impl IntoIterator<Item = (&'a GameLight, Vec3)>,
) -> f32 {
    let centre = patch.center.xz();
    let dim = lamps
        .into_iter()
        .filter(|(lamp, _)| lamp.lit && matches!(lamp.kind, LightKind::Torch | LightKind::Brazier))
        .map(|(_, at)| {
            let gap = (at.xz().distance(centre) - patch.radius).max(0.0);
            LAMP_DIM + (1.0 - LAMP_DIM) * smoothstep(LAMP_NEAR, LAMP_FAR, gap)
        })
        .fold(1.0, f32::min);
    MIST_LIGHT * dim
}

/// Seed of the `index`-th patch of a level.
pub fn patch_seed(index: usize) -> u32 {
    (index as u32).wrapping_add(1).wrapping_mul(0x9E37_79B9)
}

/// Where the fog box of a patch is at time `t`: it covers the patch
/// footprint, reaches [`SINK`] below the ground and `height` above it, and
/// turns by a per-patch angle so the patches do not look alike.
pub fn volume_transform(patch: &MistPatch, t: f32, seed: u32) -> Transform {
    let size = Vec3::new(patch.radius * 2.0, patch.height + SINK, patch.radius * 2.0);
    let middle = patch.center + Vec3::Y * ((patch.height - SINK) * 0.5);
    let yaw = (seed % 628) as f32 * 0.01;
    Transform::from_translation(middle + drift_offset(t, seed))
        .with_rotation(Quat::from_rotation_y(yaw))
        .with_scale(size)
}

/// The fog settings of a patch.
pub fn fog_volume(texture: Handle<Image>, density: f32) -> FogVolume {
    FogVolume {
        fog_color: MIST_COLOR,
        density_factor: density,
        density_texture: Some(texture),
        absorption: 0.04,
        scattering: 0.5,
        scattering_asymmetry: 0.25,
        light_intensity: MIST_LIGHT,
        ..default()
    }
}

/// Camera settings for the fog pass. The fog pass adds the ambient term
/// over the whole box regardless of density, so ambient must stay at zero
/// or the box outline would show.
pub fn camera_fog() -> VolumetricFog {
    VolumetricFog {
        ambient_color: Color::BLACK,
        ambient_intensity: 0.0,
        jitter: 0.0,
        step_count: STEPS,
    }
}

/// Startup system: builds the shared density texture.
pub fn create_mist_texture(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let handle = images.add(density_image(VOXELS, 0x0005_7EA3));
    commands.insert_resource(MistTexture(handle));
}

/// Replaces all mist patches with those of the current level layout.
pub fn spawn_mist(
    mut commands: Commands,
    layout: Res<LevelLayout>,
    texture: Res<MistTexture>,
    old: Query<Entity, With<MistVolume>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    for (index, patch) in layout.mist.iter().enumerate() {
        let seed = patch_seed(index);
        commands.spawn((
            MistVolume {
                patch: *patch,
                seed,
            },
            fog_volume(texture.0.clone(), patch_density(patch, 0.0, seed, 0.0)),
            volume_transform(patch, 0.0, seed),
        ));
    }
}

/// Lets the patches drift and swell, thins them with distance and dims
/// their light near burning torches and braziers ([`mist_light`]).
pub fn animate_mist(
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<PlayerCamera>>,
    lamps: Query<(&GameLight, &GlobalTransform)>,
    mut volumes: Query<(&MistVolume, &mut Transform, &mut FogVolume)>,
) {
    let t = time.elapsed_secs();
    let eye = cameras.iter().next().map(GlobalTransform::translation);
    for (mist, mut transform, mut fog) in &mut volumes {
        *transform = volume_transform(&mist.patch, t, mist.seed);
        let distance = eye.map_or(0.0, |e| e.distance(mist.patch.center));
        fog.density_factor = patch_density(&mist.patch, t, mist.seed, distance);
        fog.light_intensity =
            mist_light(&mist.patch, lamps.iter().map(|(l, g)| (l, g.translation())));
    }
}

/// Gives the player camera the fog pass and lets the moonlight and the
/// point lights light the mist.
pub fn enable_volumetrics(
    mut commands: Commands,
    cameras: Query<Entity, (With<PlayerCamera>, Without<VolumetricFog>)>,
    lights: Query<
        Entity,
        (
            Or<(With<DirectionalLight>, With<PointLight>)>,
            Without<VolumetricLight>,
        ),
    >,
) {
    for camera in &cameras {
        commands.entity(camera).insert(camera_fog());
    }
    for light in &lights {
        commands.entity(light).insert(VolumetricLight);
    }
}

/// Spawns the mist patches of the level and keeps them moving.
#[derive(Debug, Default)]
pub struct MistPlugin;

impl Plugin for MistPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create_mist_texture).add_systems(
            Update,
            (
                enable_volumetrics,
                spawn_mist.run_if(resource_exists_and_changed::<LevelLayout>),
                animate_mist,
            )
                .chain(),
        );
    }
}

#[cfg(test)]
mod tests;
