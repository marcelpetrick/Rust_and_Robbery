// SPDX-License-Identifier: GPL-3.0-or-later
//! Living flames: crossed glowing cards that flicker with their light,
//! sparks rising from torches and braziers, and a wisp of smoke from a
//! freshly doused wick.
//!
//! A light's visible flame is the entity carrying [`crate::level::Flame`]
//! and a [`FlameLook`]. [`attach_flames`] gives it [`FlameTongue`] cards
//! (and [`Spark`]s for big fires); [`animate_flames`] stretches and sways
//! the tongues from the same noise that drives the light's brightness
//! ([`crate::level::flicker`] with the same seed), so flame and light
//! breathe together. Hiding the flame entity (an extinguished light)
//! hides all of it. When a light goes out, [`smoke_on_douse`] starts a
//! [`Smoke`] wisp that rises, spreads and fades for [`SMOKE_SECONDS`].

use super::geom::{card, crossed_cards};
use crate::level::blueprint::LightKind;
use crate::level::mesh::to_mesh;
use crate::level::{Flame, GameLight, flicker};
use crate::textures::make_image;
use crate::textures::noise::value_noise;
use crate::textures::patterns::{smoothstep, to_byte};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashMap;

/// Seconds a doused wick keeps smoking.
pub const SMOKE_SECONDS: f32 = 4.0;
/// Puffs in one smoke wisp.
pub const SMOKE_PUFFS: usize = 6;
/// Edge length of the generated flame, spark and smoke images.
pub const SPRITE_SIZE: u32 = 64;

/// What a flame looks like: its light kind and the light's flicker seed.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlameLook {
    /// Candle, torch or brazier.
    pub kind: LightKind,
    /// Flicker seed of the light (`id.wrapping_mul(7919)`).
    pub seed: u32,
}

impl FlameLook {
    /// The look of the flame of light `id`.
    pub fn for_light(kind: LightKind, id: u32) -> Self {
        Self {
            kind,
            seed: id.wrapping_mul(7919),
        }
    }
}

/// One tongue of fire: a crossed card cluster.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FlameTongue {
    /// Index within its flame (0 is the main tongue).
    pub index: u32,
    /// Flicker seed of the light.
    pub seed: u32,
    /// Resting size: width, height.
    pub size: Vec2,
    /// Resting position relative to the flame.
    pub base: Vec3,
}

/// A spark rising from a fire, looping.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Spark {
    /// Where it starts, relative to the flame.
    pub origin: Vec3,
    /// Phase offset in `0..1`.
    pub offset: f32,
    /// Seconds per rise.
    pub period: f32,
    /// How high it rises.
    pub rise: f32,
    /// Variation seed.
    pub seed: u32,
}

/// A wisp of smoke from a doused flame.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Smoke {
    /// Seconds since the flame went out.
    pub age: f32,
    /// Its own material, faded as it ages.
    pub material: Handle<StandardMaterial>,
}

/// One puff of a smoke wisp.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmokePuff {
    /// Index of the puff in its wisp.
    pub index: usize,
}

/// Whether each light burned on the last frame, by light id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LitMemory(pub HashMap<u32, bool>);

/// Shared meshes and materials of every flame.
#[derive(Resource, Debug, Clone)]
pub struct FlameAssets {
    /// Three crossed unit cards (1 m wide, 1 m tall, base at the origin).
    pub tongue: Handle<Mesh>,
    /// A single unit card for sparks and smoke.
    pub card: Handle<Mesh>,
    /// Additive flame material.
    pub fire: Handle<StandardMaterial>,
    /// Additive spark material.
    pub spark: Handle<StandardMaterial>,
    /// Smoke image (each wisp gets its own material for fading).
    pub smoke_image: Handle<Image>,
}

/// The tongues of a flame kind: offset from the flame centre, width and
/// height.
pub fn tongues(kind: LightKind) -> Vec<(Vec3, f32, f32)> {
    match kind {
        LightKind::Candle => vec![(Vec3::new(0.0, -0.026, 0.0), 0.024, 0.062)],
        LightKind::Torch => vec![
            (Vec3::new(0.0, -0.11, 0.0), 0.15, 0.32),
            (Vec3::new(0.035, -0.1, 0.02), 0.1, 0.22),
            (Vec3::new(-0.03, -0.1, -0.025), 0.1, 0.2),
        ],
        LightKind::Brazier => (0..5)
            .map(|k| {
                let a = k as f32 / 5.0 * std::f32::consts::TAU;
                let r = if k == 0 { 0.0 } else { 0.17 };
                let offset = Vec3::new(r * a.cos(), -0.24, r * a.sin());
                let (w, h) = if k == 0 { (0.3, 0.5) } else { (0.2, 0.34) };
                (offset, w, h)
            })
            .collect(),
    }
}

/// Number of sparks above a fire of this kind.
pub fn spark_count(kind: LightKind) -> u32 {
    match kind {
        LightKind::Candle => 0,
        LightKind::Torch => 4,
        LightKind::Brazier => 9,
    }
}

/// Stretch, sway and squeeze of tongue `index` at time `t`: returns
/// (height scale, width scale, lean about X, lean about Z). The height
/// follows the light's own flicker, so a dimmer light has a shorter flame.
pub fn tongue_pose(t: f32, seed: u32, index: u32) -> (f32, f32, f32, f32) {
    let f = (flicker(t, seed) - 0.84) / 0.22;
    let own = value_noise(t * 6.0 + index as f32 * 3.7, 2.5, 4096, seed ^ 0x70);
    let height = 0.82 + 0.3 * f + 0.12 * (own - 0.5);
    let width = 1.0 - 0.12 * (height - 1.0);
    let sway_x = 0.16 * (value_noise(t * 2.3, index as f32, 4096, seed ^ 0x5A) - 0.5);
    let sway_z = 0.16 * (value_noise(t * 2.1, index as f32 + 9.0, 4096, seed ^ 0x5B) - 0.5);
    (height, width, sway_x, sway_z)
}

/// Local transform of a spark at time `t`: it rises, drifts and shrinks.
pub fn spark_transform(spark: &Spark, t: f32) -> Transform {
    let life = (t / spark.period + spark.offset).fract();
    let drift = value_noise(t * 1.3, spark.offset * 17.0, 4096, spark.seed) - 0.5;
    let drift2 = value_noise(t * 1.1, spark.offset * 23.0, 4096, spark.seed ^ 3) - 0.5;
    let size = 0.012 * (1.0 - life);
    Transform::from_translation(
        spark.origin + Vec3::new(drift * 0.25 * life, spark.rise * life, drift2 * 0.25 * life),
    )
    .with_scale(Vec3::splat(size.max(1e-4)))
}

/// Opacity of the whole smoke wisp at `age` seconds.
pub fn smoke_alpha(age: f32) -> f32 {
    let fade_in = smoothstep(0.0, 0.25, age);
    let fade_out = 1.0 - smoothstep(SMOKE_SECONDS * 0.4, SMOKE_SECONDS, age);
    0.5 * fade_in * fade_out
}

/// Local transform of puff `index` of a wisp at `age` seconds: puffs
/// climb in turn, swell and drift with the draught.
pub fn puff_transform(index: usize, age: f32) -> Transform {
    let life = (age * 0.7 + index as f32 / SMOKE_PUFFS as f32).fract();
    let sway = (age * 1.7 + index as f32).sin() * 0.03 * life;
    let size = 0.025 + 0.11 * life;
    Transform::from_xyz(sway, 0.33 * life, sway * 0.5).with_scale(Vec3::splat(size))
}

/// RGBA of the flame sprite at texture coordinate `(u, v)` (`v` down):
/// a teardrop, white-hot at the root, orange in the body, dull red at the
/// tip, with a hint of blue right at the bottom.
pub fn flame_texel(u: f32, v: f32) -> [f32; 4] {
    let side = (u - 0.5).abs();
    let height = 1.0 - v;
    let radius = if height < 0.25 {
        0.42 * (height / 0.25).max(0.0).sqrt()
    } else {
        0.42 * ((1.0 - height) / 0.75).max(0.0).powf(1.3)
    };
    let dist = side / radius.max(1e-4);
    let body = 1.0 - smoothstep(0.45, 1.0, dist);
    let alpha = body * smoothstep(0.0, 0.06, height) * (1.0 - smoothstep(0.9, 1.0, height));
    let core = (1.0 - smoothstep(0.0, 0.55, dist)) * (1.0 - smoothstep(0.15, 0.55, height));
    let hot = [1.0, 0.93, 0.75];
    let orange = [1.0, 0.58, 0.2];
    let tip = [0.8, 0.26, 0.08];
    let up = smoothstep(0.35, 0.95, height);
    let mut rgb = [0.0; 3];
    for k in 0..3 {
        let warm = orange[k] + (tip[k] - orange[k]) * up;
        rgb[k] = warm + (hot[k] - warm) * core;
    }
    let blue = (1.0 - smoothstep(0.0, 0.12, height)) * (1.0 - smoothstep(0.0, 0.6, dist));
    rgb[2] += 0.35 * blue;
    [rgb[0], rgb[1], rgb[2].min(1.0), alpha.clamp(0.0, 1.0)]
}

/// RGBA of a soft round dot (sparks).
pub fn dot_texel(u: f32, v: f32) -> [f32; 4] {
    let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
    [1.0, 0.7, 0.35, 1.0 - smoothstep(0.2, 1.0, d)]
}

/// RGBA of a smoke puff: grey, soft and a little ragged.
pub fn smoke_texel(u: f32, v: f32) -> [f32; 4] {
    let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
    let rag = value_noise(u * 8.0, v * 8.0, 8, 0x5307);
    let a = (1.0 - smoothstep(0.3 + 0.3 * rag, 1.0, d)) * (0.6 + 0.4 * rag);
    [0.46, 0.45, 0.44, a.clamp(0.0, 1.0)]
}

/// Paints a sprite of `size` pixels into RGBA bytes.
pub fn sprite(size: u32, texel: impl Fn(f32, f32) -> [f32; 4]) -> Vec<u8> {
    let n = size as usize;
    let mut out = Vec::with_capacity(n * n * 4);
    for i in 0..n * n {
        let u = ((i % n) as f32 + 0.5) / size as f32;
        let v = ((i / n) as f32 + 0.5) / size as f32;
        out.extend(texel(u, v).map(to_byte));
    }
    out
}

/// An unlit, additive material over `image`; `glow` scales the colour
/// above 1 so it blooms.
pub fn glow_material(image: Handle<Image>, glow: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::rgb(glow, glow, glow)),
        base_color_texture: Some(image),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    }
}

/// The material of one smoke wisp (starts invisible, see [`smoke_alpha`]).
pub fn smoke_material(image: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.5, 0.49, 0.48, 0.0),
        base_color_texture: Some(image),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.0,
        ..default()
    }
}

/// Startup: paints the sprites and builds the shared flame assets.
pub fn build_flame_assets(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let fire = images.add(make_image(
        &sprite(SPRITE_SIZE, flame_texel),
        SPRITE_SIZE,
        true,
    ));
    let dot = images.add(make_image(
        &sprite(SPRITE_SIZE, dot_texel),
        SPRITE_SIZE,
        true,
    ));
    let smoke = images.add(make_image(
        &sprite(SPRITE_SIZE, smoke_texel),
        SPRITE_SIZE,
        true,
    ));
    commands.insert_resource(FlameAssets {
        tongue: meshes.add(to_mesh(crossed_cards(1.0, 1.0, 3))),
        card: meshes.add(to_mesh(card(1.0, 1.0))),
        fire: materials.add(glow_material(fire, 2.4)),
        spark: materials.add(glow_material(dot, 3.0)),
        smoke_image: smoke,
    });
}

/// Gives new flames their tongues and sparks.
pub fn attach_flames(
    mut commands: Commands,
    assets: Option<Res<FlameAssets>>,
    flames: Query<(Entity, &FlameLook), Added<FlameLook>>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (e, look) in &flames {
        let shape = tongues(look.kind);
        for (index, (base, w, h)) in shape.iter().copied().enumerate() {
            commands.spawn((
                Mesh3d(assets.tongue.clone()),
                MeshMaterial3d(assets.fire.clone()),
                Transform::from_translation(base).with_scale(Vec3::new(w, h, w)),
                FlameTongue {
                    index: index as u32,
                    seed: look.seed,
                    size: Vec2::new(w, h),
                    base,
                },
                NotShadowCaster,
                ChildOf(e),
            ));
        }
        let sparks = spark_count(look.kind);
        for k in 0..sparks {
            let spark = Spark {
                origin: shape[0].0,
                offset: k as f32 / sparks as f32,
                period: 0.9 + 0.13 * (k % 4) as f32,
                rise: 0.5 + 0.08 * (k % 3) as f32,
                seed: look.seed ^ k,
            };
            commands.spawn((
                Mesh3d(assets.card.clone()),
                MeshMaterial3d(assets.spark.clone()),
                spark_transform(&spark, 0.0),
                spark,
                NotShadowCaster,
                ChildOf(e),
            ));
        }
    }
}

/// Flickers tongues and lifts sparks.
pub fn animate_flames(
    time: Res<Time>,
    mut tongues: Query<(&FlameTongue, &mut Transform), Without<Spark>>,
    mut sparks: Query<(&Spark, &mut Transform), Without<FlameTongue>>,
) {
    let t = time.elapsed_secs();
    for (tongue, mut tr) in &mut tongues {
        let (h, w, sx, sz) = tongue_pose(t, tongue.seed, tongue.index);
        tr.translation = tongue.base;
        tr.scale = Vec3::new(tongue.size.x * w, tongue.size.y * h, tongue.size.x * w);
        tr.rotation = Quat::from_euler(EulerRot::XYZ, sx, 0.0, sz);
    }
    for (spark, mut tr) in &mut sparks {
        *tr = spark_transform(spark, t);
    }
}

/// Starts a smoke wisp where a flame has just gone out.
pub fn smoke_on_douse(
    mut commands: Commands,
    assets: Option<Res<FlameAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lights: Query<&GameLight>,
    flames: Query<(&Flame, &GlobalTransform)>,
    mut was_lit: Local<LitMemory>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (flame, at) in &flames {
        let lit = lights.iter().any(|l| l.id == flame.light_id && l.lit);
        let before = was_lit.0.insert(flame.light_id, lit);
        if before == Some(true) && !lit {
            let material = materials.add(smoke_material(assets.smoke_image.clone()));
            let wisp = commands
                .spawn((
                    Smoke {
                        age: 0.0,
                        material: material.clone(),
                    },
                    Transform::from_translation(at.translation() - Vec3::Y * 0.02),
                    Visibility::default(),
                ))
                .id();
            for index in 0..SMOKE_PUFFS {
                commands.spawn((
                    Mesh3d(assets.card.clone()),
                    MeshMaterial3d(material.clone()),
                    puff_transform(index, 0.0),
                    SmokePuff { index },
                    NotShadowCaster,
                    ChildOf(wisp),
                ));
            }
        }
    }
}

/// Ages smoke wisps: puffs climb and the wisp fades, then goes away.
pub fn animate_smoke(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wisps: Query<(Entity, &mut Smoke, &Children)>,
    mut puffs: Query<(&SmokePuff, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (e, mut smoke, children) in &mut wisps {
        smoke.age += dt;
        if smoke.age >= SMOKE_SECONDS {
            commands.entity(e).despawn();
            continue;
        }
        if let Some(mut m) = materials.get_mut(&smoke.material) {
            m.base_color.set_alpha(smoke_alpha(smoke.age));
        }
        for child in children.iter() {
            if let Ok((puff, mut t)) = puffs.get_mut(child) {
                *t = puff_transform(puff.index, smoke.age);
            }
        }
    }
}

/// Flames, sparks and smoke.
#[derive(Debug, Default)]
pub struct FlamePlugin;

impl Plugin for FlamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, build_flame_assets).add_systems(
            Update,
            (attach_flames, animate_flames, smoke_on_douse, animate_smoke).chain(),
        );
    }
}

#[cfg(test)]
mod tests;
