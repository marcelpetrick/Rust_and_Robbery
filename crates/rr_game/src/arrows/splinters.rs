// SPDX-License-Identifier: GPL-3.0-or-later
//! A broken arrow is seen and heard (Q85): a dry wooden snap at the hit
//! ([`SoundId::ArrowSnap`]) and a few splinters of its shaft that spring off
//! the face, fall towards the floor below (they lie on it if they reach it)
//! and are gone after
//! [`SPLINTER_SECONDS`]. Only an arrow that breaks gives them; one lost at
//! the level's edge or in water gives neither.
//!
//! No guard hears the snap: the impact's noise has sounded at the hit.
//! The splinters carry no light and are never saved. Each break is one
//! [`Splinters`] entity with [`FEWEST`] to [`MOST`] [`Splinter`] children,
//! seeded by the impact's number; at most [`BURSTS_ALIVE`] breaks show
//! their splinters at once, and a newer one removes the oldest.

use crate::sfx::{Sfx, SoundId};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rr_core::rng::SplitMix64;

/// Seconds the splinters of a break are seen.
pub const SPLINTER_SECONDS: f32 = 0.5;
/// Fewest splinters of one break.
pub const FEWEST: u32 = 4;
/// Most splinters of one break.
pub const MOST: u32 = 6;
/// Breaks whose splinters are seen at once.
pub const BURSTS_ALIVE: usize = 2;
/// Fall of a splinter in m/s².
pub const SPLINTER_FALL: f32 = 9.81;
/// Size of a splinter in metres: thickness, thickness, length.
pub const SPLINTER_SIZE: Vec3 = Vec3::new(0.006, 0.006, 0.05);
/// Colour of the pale wood inside a shaft.
pub const SPLINTER_WOOD: Color = Color::srgb(0.66, 0.53, 0.36);

/// The splinters of one break, at the point where the arrow broke.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Splinters {
    /// Outward normal of the face it broke on.
    pub normal: Vec3,
    /// Height of the floor below, from the break.
    pub floor: f32,
    /// Seed of their flight: the impact's number.
    pub seed: u32,
    /// Seconds since the break.
    pub age: f32,
}

/// One splinter, flying from where its arrow broke.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Splinter {
    /// Velocity at the break, in m/s.
    pub vel: Vec3,
    /// Spin axis times speed, in rad/s.
    pub spin: Vec3,
    /// Its length as a share of [`SPLINTER_SIZE`].
    pub length: f32,
}

/// The splinters that break `seed` throws off a face with outward normal
/// `normal`: [`FEWEST`] to [`MOST`], each off the face, upward and a little
/// to the side.
pub fn scatter(seed: u32, normal: Vec3) -> Vec<Splinter> {
    let mut rng = SplitMix64::new(u64::from(seed) ^ 0x5911_7E25);
    let side = Vec3::Y.cross(normal).try_normalize().unwrap_or(Vec3::X);
    let count = FEWEST + rng.below(MOST - FEWEST + 1);
    (0..count)
        .map(|_| {
            let vel = normal * rng.range_f32(0.6, 1.4)
                + side * rng.range_f32(-0.8, 0.8)
                + Vec3::Y * rng.range_f32(0.4, 1.4);
            let axis = Vec3::new(
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
            )
            .normalize_or(Vec3::X);
            Splinter {
                vel,
                spin: axis * rng.range_f32(10.0, 25.0),
                length: rng.range_f32(0.6, 1.4),
            }
        })
        .collect()
}

/// Seconds until a splinter that leaves with upward speed `up` lands on a
/// floor `floor` metres above (below 0: under) where it left.
pub fn landing(up: f32, floor: f32) -> f32 {
    let g = SPLINTER_FALL;
    let reach = (up * up - 2.0 * g * floor).max(0.0);
    ((up + reach.sqrt()) / g).max(0.0)
}

/// Where a splinter is `age` seconds after the break, from the break: it
/// flies and spins until it lands on the floor `floor` below, and lies
/// still there.
pub fn splinter_transform(s: &Splinter, age: f32, floor: f32) -> Transform {
    let t = age.min(landing(s.vel.y, floor));
    let at = s.vel * t - Vec3::Y * (0.5 * SPLINTER_FALL * t * t);
    Transform {
        translation: at.with_y(at.y.max(floor)),
        rotation: Quat::from_scaled_axis(s.spin * t),
        scale: Vec3::new(1.0, 1.0, s.length),
    }
}

/// Snaps an arrow that broke at `at` on a face with outward normal
/// `normal`, above a floor at height `floor`: the sound, and the splinters
/// of break `seed`.
pub fn snap(
    commands: &mut Commands,
    sfx: &mut MessageWriter<Sfx>,
    at: Vec3,
    normal: Vec3,
    floor: f32,
    seed: u32,
) {
    sfx.write(Sfx::at(SoundId::ArrowSnap, at));
    commands.spawn((
        Splinters {
            normal,
            floor: (floor - at.y).min(0.0),
            seed,
            age: 0.0,
        },
        Transform::from_translation(at),
        Visibility::default(),
    ));
}

/// The mesh and the material all splinters share.
#[derive(Resource, Debug, Clone)]
pub struct SplinterLook {
    /// A thin box of [`SPLINTER_SIZE`].
    pub mesh: Handle<Mesh>,
    /// Pale wood.
    pub material: Handle<StandardMaterial>,
}

/// Gives each new break its splinters, and removes the oldest breaks
/// beyond [`BURSTS_ALIVE`].
pub fn spring_splinters(
    mut commands: Commands,
    fresh: Query<(Entity, &Splinters), Without<Children>>,
    bursts: Query<(Entity, &Splinters)>,
    look: Option<Res<SplinterLook>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if fresh.is_empty() {
        return;
    }
    let look = look.map_or_else(
        || {
            let look = SplinterLook {
                mesh: meshes.add(Cuboid::from_size(SPLINTER_SIZE)),
                material: materials.add(StandardMaterial {
                    base_color: SPLINTER_WOOD,
                    perceptual_roughness: 0.9,
                    ..default()
                }),
            };
            commands.insert_resource(look.clone());
            look
        },
        |l| l.clone(),
    );
    for (e, burst) in &fresh {
        commands.entity(e).with_children(|b| {
            for s in scatter(burst.seed, burst.normal) {
                b.spawn((
                    Mesh3d(look.mesh.clone()),
                    MeshMaterial3d(look.material.clone()),
                    splinter_transform(&s, 0.0, burst.floor),
                    s,
                    NotShadowCaster,
                ));
            }
        });
    }
    let mut all: Vec<(Entity, Splinters)> = bursts.iter().map(|(e, s)| (e, *s)).collect();
    all.sort_by(|a, b| a.1.age.total_cmp(&b.1.age).then(b.1.seed.cmp(&a.1.seed)));
    for (e, _) in all.into_iter().skip(BURSTS_ALIVE) {
        commands.entity(e).despawn();
    }
}

/// Moves the splinters of each break, and removes the break after
/// [`SPLINTER_SECONDS`].
pub fn fly_splinters(
    mut commands: Commands,
    time: Res<Time>,
    mut bursts: Query<(Entity, &mut Splinters, &Children)>,
    mut pieces: Query<(&Splinter, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (e, mut burst, children) in &mut bursts {
        burst.age += dt;
        if burst.age >= SPLINTER_SECONDS {
            commands.entity(e).despawn();
            continue;
        }
        for child in children.iter() {
            if let Ok((s, mut t)) = pieces.get_mut(child) {
                *t = splinter_transform(s, burst.age, burst.floor);
            }
        }
    }
}

#[cfg(test)]
mod tests;
