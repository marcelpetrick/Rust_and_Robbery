// SPDX-License-Identifier: GPL-3.0-or-later
//! The night sky: a dark dome, a seeded star field and the moon.
//!
//! [`SkyPlugin`] spawns a [`SkyAnchor`] that follows the player camera, so
//! the sky never shows parallax. Its children are:
//!
//! - a dome with a soft horizon glow and a faint milky band, coloured per
//!   vertex by [`sky_color`];
//! - [`TWINKLE_GROUPS`] star meshes built from [`generate_stars`], one
//!   material per group so that each group twinkles on its own;
//! - a moon disc with mare shading and a soft halo. [`align_moon`] puts it
//!   on the line the moonlight comes from, every frame.
//!
//! Everything is unlit, ignores the distance fog and casts no shadow, so the
//! sky neither lights the yard nor blocks the moonlight's shadow maps.

use crate::level::moon_direction;
use crate::player::{PlayerCamera, follow_camera};
use crate::textures::make_image;
use crate::textures::noise::fbm;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rr_core::rng::SplitMix64;

/// Radius of the sky dome in metres; inside the camera's far plane (1000 m).
pub const DOME_RADIUS: f32 = 900.0;
/// Distance of the star quads from the viewer.
pub const STAR_RADIUS: f32 = 850.0;
/// Distance of the moon disc from the viewer; in front of the stars.
pub const MOON_DISTANCE: f32 = 800.0;
/// Apparent radius of the moon in radians (about one degree).
pub const MOON_ANGULAR_RADIUS: f32 = 0.017;
/// Number of stars in the sky.
pub const STAR_COUNT: usize = 3600;
/// Seed of the star field; the same seed always gives the same sky.
pub const STAR_SEED: u64 = 0x0000_57A1_250F_1A2E;
/// Number of star groups that twinkle independently.
pub const TWINKLE_GROUPS: u32 = 8;
/// Share of the stars that crowd into the milky band.
pub const BAND_SHARE: f32 = 0.35;
/// Half width of the star band in radians.
pub const BAND_WIDTH: f32 = 0.16;
/// Stars below this height (direction y) are drawn again: the ground hides them.
pub const HORIZON_CUTOFF: f32 = -0.08;
/// Brightness of the moon disc (unlit, linear; bloom gives it a glow). Low
/// enough that the maria still show after tone mapping.
pub const MOON_GLOW: LinearRgba = LinearRgba::rgb(1.0, 1.04, 1.16);
/// Brightness of the milky band at its densest (linear, before exposure).
pub const BAND_GLOW: LinearRgba = LinearRgba::rgb(0.020, 0.022, 0.027);
/// Sectors and stacks of the dome mesh: fine enough for the band's lanes.
pub const DOME_DETAIL: (u32, u32) = (128, 64);
/// Brightness of the halo around the moon at its centre.
pub const HALO_GLOW: LinearRgba = LinearRgba::rgb(0.05, 0.06, 0.08);

/// Root of the sky; follows the player camera.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SkyAnchor;

/// The sky dome.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SkyDome;

/// One star mesh; all stars of a group twinkle together.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarGroup {
    /// Group index in `0..TWINKLE_GROUPS`.
    pub group: u32,
}

/// The moon disc.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Moon;

/// One star of the generated field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Star {
    /// Unit vector from the viewer to the star.
    pub direction: Vec3,
    /// Linear brightness; most stars are faint, a few are bright.
    pub brightness: f32,
    /// Colour temperature tint, linear RGB.
    pub color: [f32; 3],
    /// Edge length of the star sprite in metres at [`STAR_RADIUS`].
    pub size: f32,
    /// Twinkle group in `0..TWINKLE_GROUPS`.
    pub group: u32,
}

/// Normal of the great circle the milky band follows.
pub fn milky_way_axis() -> Vec3 {
    Vec3::new(0.35, 0.55, -0.76).normalize()
}

/// Brightness for a uniform random number `u` in `0..1`: a steep power law,
/// so faint stars far outnumber bright ones.
pub fn star_brightness(u: f32) -> f32 {
    0.05 + 2.2 * u.powi(16)
}

/// Sprite size in metres for a star of the given brightness.
pub fn star_size(brightness: f32) -> f32 {
    2.4 + 2.6 * brightness.min(1.0)
}

/// Colour tint for a temperature parameter `t` in `0..1`: blue-white stars
/// at 0, white in the middle, warm orange stars at 1.
pub fn temperature_tint(t: f32) -> [f32; 3] {
    const COOL: [f32; 3] = [0.72, 0.82, 1.0];
    const WARM: [f32; 3] = [1.0, 0.8, 0.6];
    let (from, to, k) = if t < 0.5 {
        (COOL, [1.0; 3], t * 2.0)
    } else {
        ([1.0; 3], WARM, (t - 0.5) * 2.0)
    };
    [
        from[0] + (to[0] - from[0]) * k,
        from[1] + (to[1] - from[1]) * k,
        from[2] + (to[2] - from[2]) * k,
    ]
}

/// Uniformly distributed unit vector.
fn uniform_direction(rng: &mut SplitMix64) -> Vec3 {
    let y = rng.range_f32(-1.0, 1.0);
    let phi = rng.range_f32(0.0, std::f32::consts::TAU);
    let radius = (1.0 - y * y).sqrt();
    Vec3::new(radius * phi.cos(), y, radius * phi.sin())
}

/// Unit vector near the milky band: anywhere along the great circle, with a
/// bell-shaped spread across it.
fn band_direction(rng: &mut SplitMix64, axis: Vec3) -> Vec3 {
    let (u, v) = axis.any_orthonormal_pair();
    let along = rng.range_f32(0.0, std::f32::consts::TAU);
    let spread = rng.next_f32() + rng.next_f32() + rng.next_f32() - 1.5;
    let latitude = spread * BAND_WIDTH;
    ((u * along.cos() + v * along.sin()) * latitude.cos() + axis * latitude.sin()).normalize()
}

/// Generates `count` stars above the horizon. Equal seeds give equal skies.
pub fn generate_stars(seed: u64, count: usize) -> Vec<Star> {
    let mut rng = SplitMix64::new(seed);
    let axis = milky_way_axis();
    let mut stars = Vec::with_capacity(count);
    while stars.len() < count {
        let direction = if rng.next_f32() < BAND_SHARE {
            band_direction(&mut rng, axis)
        } else {
            uniform_direction(&mut rng)
        };
        let brightness = star_brightness(rng.next_f32());
        let color = temperature_tint(rng.next_f32());
        let group = rng.below(TWINKLE_GROUPS);
        if direction.y < HORIZON_CUTOFF {
            continue;
        }
        stars.push(Star {
            direction,
            brightness,
            color,
            size: star_size(brightness),
            group,
        });
    }
    stars
}

/// Gentle brightness factor of a star group at time `t`; stays in `[0.82, 1.18]`.
pub fn twinkle(t: f32, group: u32) -> f32 {
    let g = group as f32;
    let slow = (t * (0.7 + 0.23 * g) + g * 2.399).sin();
    let fast = (t * (2.9 + 0.61 * g) + g * 1.1).sin();
    1.0 + 0.12 * slow + 0.06 * fast
}

/// Linear sky colour seen in direction `dir`: dark blue at the zenith, a
/// little lighter towards the horizon, plus a faint milky band.
pub fn sky_color(dir: Vec3) -> LinearRgba {
    let dir = dir.normalize();
    let above = dir.y.max(0.0);
    let horizon = (1.0 - above).powi(4);
    let across = dir.dot(milky_way_axis()) / 0.22;
    let clouds = fbm(
        dir.x * 3.0 + 7.0,
        dir.z * 3.0 + dir.y * 2.0 + 7.0,
        64,
        3,
        11,
    );
    let band = (-across * across).exp() * (0.2 + 0.8 * clouds * clouds) * above.sqrt();
    LinearRgba::rgb(
        0.0007 + 0.0035 * horizon + BAND_GLOW.red * band,
        0.0009 + 0.0042 * horizon + BAND_GLOW.green * band,
        0.0022 + 0.0060 * horizon + BAND_GLOW.blue * band,
    )
}

/// Transform of the moon disc for a directional light whose light travels
/// along `light_forward`: on the opposite side, facing the viewer.
pub fn moon_transform(light_forward: Vec3) -> Transform {
    let to_moon = -light_forward.normalize();
    Transform::from_translation(to_moon * MOON_DISTANCE).looking_to(to_moon, Vec3::Y)
}

/// Builds one mesh of camera-facing star sprites at [`STAR_RADIUS`].
pub fn star_mesh(stars: &[Star]) -> Mesh {
    let mut positions = Vec::with_capacity(stars.len() * 4);
    let mut normals = Vec::with_capacity(stars.len() * 4);
    let mut uvs = Vec::with_capacity(stars.len() * 4);
    let mut colors = Vec::with_capacity(stars.len() * 4);
    let mut indices = Vec::with_capacity(stars.len() * 6);
    for star in stars {
        let (right, up) = star.direction.any_orthonormal_pair();
        let centre = star.direction * STAR_RADIUS;
        let half = star.size * 0.5;
        let base = positions.len() as u32;
        let [r, g, b] = star.color;
        let k = star.brightness;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            positions.push((centre + (right * sx + up * sy) * half).to_array());
            normals.push((-star.direction).to_array());
            uvs.push([f32::midpoint(sx, 1.0), f32::midpoint(sy, 1.0)]);
            colors.push([r * k, g * k, b * k, 1.0]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// The dome: a sphere with [`sky_color`] baked into its vertex colours.
pub fn dome_mesh() -> Mesh {
    let mut mesh = Sphere::new(DOME_RADIUS)
        .mesh()
        .uv(DOME_DETAIL.0, DOME_DETAIL.1);
    let colors: Vec<[f32; 4]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|p| p.as_float3())
        .unwrap_or_default()
        .iter()
        .map(|p| sky_color(Vec3::from_array(*p)).to_f32_array())
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Square RGBA pixels with a white, radially fading spot: `sharpness`
/// controls how quickly the alpha falls off towards the edge.
pub fn soft_spot(size: u32, sharpness: f32) -> Vec<u8> {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r2 = u * u + v * v;
            let alpha = ((-sharpness * r2).exp() * (1.0 - r2).max(0.0)).clamp(0.0, 1.0);
            px.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    px
}

/// Square sRGB pixels of the moon's face: limb darkening, dark maria and a
/// little fine grain.
pub fn moon_face(size: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let (cx, cy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let r2 = (cx * cx + cy * cy).min(1.0);
            let limb = 0.72 + 0.28 * (1.0 - r2).sqrt();
            let mare_noise = fbm(u * 3.0, v * 3.0, 3, 4, 0x3A2E);
            let mare = ((mare_noise - 0.52) / 0.16).clamp(0.0, 1.0);
            let grain = fbm(u * 24.0, v * 24.0, 24, 2, 0x6A1);
            let light = limb * (1.0 - 0.45 * mare) * (0.92 + 0.08 * grain);
            let srgb = |c: f32| (Color::linear_rgb(c, c, c).to_srgba().red * 255.0).round() as u8;
            px.extend_from_slice(&[srgb(light * 0.97), srgb(light * 0.97), srgb(light), 255]);
        }
    }
    px
}

/// Unlit material that ignores fog: the base of every sky material.
fn sky_material(color: LinearRgba) -> StandardMaterial {
    StandardMaterial {
        base_color: color.into(),
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    }
}

/// Startup system: spawns the dome, the stars and the moon under the anchor.
pub fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let dome = (
        Mesh3d(meshes.add(dome_mesh())),
        MeshMaterial3d(materials.add(sky_material(LinearRgba::WHITE))),
        SkyDome,
        NotShadowCaster,
        NotShadowReceiver,
    );
    let sprite = images.add(make_image(&soft_spot(32, 9.0), 32, false));
    let stars = generate_stars(STAR_SEED, STAR_COUNT);
    let groups: Vec<_> = (0..TWINKLE_GROUPS)
        .map(|group| {
            let members: Vec<Star> = stars.iter().copied().filter(|s| s.group == group).collect();
            let material = StandardMaterial {
                base_color_texture: Some(sprite.clone()),
                alpha_mode: AlphaMode::Add,
                ..sky_material(LinearRgba::WHITE)
            };
            (
                Mesh3d(meshes.add(star_mesh(&members))),
                MeshMaterial3d(materials.add(material)),
                StarGroup { group },
                NotShadowCaster,
                NotShadowReceiver,
            )
        })
        .collect();
    let moon_radius = MOON_DISTANCE * MOON_ANGULAR_RADIUS;
    let moon = (
        Mesh3d(meshes.add(Circle::new(moon_radius))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(make_image(&moon_face(128), 128, true))),
            ..sky_material(MOON_GLOW)
        })),
        moon_transform(moon_direction()),
        Moon,
        NotShadowCaster,
        NotShadowReceiver,
    );
    let halo = (
        Mesh3d(meshes.add(Rectangle::new(moon_radius * 14.0, moon_radius * 14.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(make_image(&soft_spot(64, 5.0), 64, false))),
            alpha_mode: AlphaMode::Add,
            ..sky_material(HALO_GLOW)
        })),
        Transform::from_xyz(0.0, 0.0, -2.0),
        NotShadowCaster,
        NotShadowReceiver,
    );
    commands
        .spawn((SkyAnchor, Transform::default(), Visibility::default()))
        .with_children(|sky| {
            sky.spawn(dome);
            for group in groups {
                sky.spawn(group);
            }
            sky.spawn(moon).with_child(halo);
        });
}

/// Keeps the sky centred on the player camera.
pub fn follow_sky(
    cameras: Query<&Transform, (With<PlayerCamera>, Without<SkyAnchor>)>,
    mut anchors: Query<&mut Transform, With<SkyAnchor>>,
) {
    let Some(eye) = cameras.iter().next() else {
        return;
    };
    for mut anchor in &mut anchors {
        anchor.translation = eye.translation;
    }
}

/// Puts the moon exactly where the moonlight comes from.
pub fn align_moon(
    lights: Query<&Transform, (With<DirectionalLight>, Without<Moon>)>,
    mut moons: Query<&mut Transform, With<Moon>>,
) {
    let Some(light) = lights.iter().next() else {
        return;
    };
    let placed = moon_transform(light.forward().as_vec3());
    for mut moon in &mut moons {
        *moon = placed;
    }
}

/// Lets each star group twinkle gently.
pub fn twinkle_stars(
    time: Res<Time>,
    groups: Query<(&StarGroup, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    for (group, handle) in &groups {
        let k = twinkle(t, group.group);
        let colour = LinearRgba::rgb(k, k, k).into();
        // Only a real change is written: a written material is sent to the
        // graphics card again.
        if let Some(mut material) = materials.get_mut(&handle.0)
            && material.base_color != colour
        {
            material.base_color = colour;
        }
    }
}

/// The night sky over every level.
#[derive(Debug, Default)]
pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_sky)
            .add_systems(Update, twinkle_stars)
            .add_systems(
                PostUpdate,
                (follow_sky, align_moon)
                    .after(follow_camera)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests;
