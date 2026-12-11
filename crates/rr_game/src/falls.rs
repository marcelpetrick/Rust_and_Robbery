// SPDX-License-Identifier: GPL-3.0-or-later
//! Falling things: bodies, dropped items and thrown meat hitting the floor.
//!
//! Anything that falls sends an [`Impact`]. [`FallsPlugin`] turns every
//! impact into a [`Noise`] that guards hear, as loud as the thing's mass,
//! speed and the floor it hits allow (`rr_core::stealth::impact_loudness`).
//! The audio plugin reads the same message and plays the matching sound.
//!
//! The plugin also notices a guard going down (knocked out, killed or
//! poisoned, whatever did it) and sends the collapse as an impact.

use crate::bridge;
use crate::guards::GuardBrain;
use crate::level::StaticWorld;
use crate::level::blueprint::{SurfaceKind, surface_at};
use crate::stealth::Noise;
use bevy::prelude::*;
use rr_core::stealth::{NoiseEvent, NoiseKind, impact_loudness};
use std::collections::HashMap;

/// Mass of a guard in his gear, in kilograms.
pub const BODY_MASS_KG: f32 = 80.0;
/// Speed (m/s) at which a collapsing guard meets the floor.
pub const COLLAPSE_SPEED: f32 = 3.0;
/// Speed (m/s) at which a body let go from the shoulder meets the floor.
pub const SHOULDER_DROP_SPEED: f32 = 4.0;

/// What hit the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImpactKind {
    /// A person: a guard collapsing or a body put down.
    Body,
    /// A small hard thing: a purse, a tool, an arrow.
    Item,
    /// A lump of meat.
    Meat,
}

/// Something hit the floor.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    /// Where it landed.
    pub position: Vec3,
    /// What it was.
    pub kind: ImpactKind,
    /// Its mass in kilograms.
    pub mass_kg: f32,
    /// Its speed when it hit, in m/s.
    pub speed: f32,
    /// The floor it hit.
    pub surface: SurfaceKind,
}

impl Impact {
    /// A body of [`BODY_MASS_KG`] hitting the floor at `speed`.
    pub fn body(position: Vec3, speed: f32, surface: SurfaceKind) -> Self {
        Self {
            position,
            kind: ImpactKind::Body,
            mass_kg: BODY_MASS_KG,
            speed,
            surface,
        }
    }

    /// Loudness of the impact on the rules' scale.
    pub fn loudness(&self) -> f32 {
        impact_loudness(self.mass_kg, self.speed, bridge::surface(self.surface))
    }
}

/// The noise guards hear from an impact.
pub fn impact_noise(impact: &Impact) -> NoiseEvent {
    let kind = match impact.kind {
        ImpactKind::Body => NoiseKind::BodyDrop,
        ImpactKind::Item | ImpactKind::Meat => NoiseKind::Thrown,
    };
    NoiseEvent {
        pos: bridge::v3(impact.position),
        loudness: impact.loudness(),
        kind,
    }
}

/// Turns impacts into noise.
pub fn emit_impact_noise(mut impacts: MessageReader<Impact>, mut noise: MessageWriter<Noise>) {
    for impact in impacts.read() {
        noise.write(Noise(impact_noise(impact)));
    }
}

/// Whether each guard was down when last seen.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct DownGuards(pub HashMap<Entity, bool>);

/// Sends an impact when a guard that was seen standing is now down. Guards
/// seen for the first time (a level or a save just loaded) only get noted.
pub fn watch_collapses(
    world: Option<Res<StaticWorld>>,
    guards: Query<(Entity, &GuardBrain, &Transform)>,
    mut known: ResMut<DownGuards>,
    mut impacts: MessageWriter<Impact>,
) {
    let mut seen = HashMap::new();
    for (e, brain, t) in &guards {
        let down = brain.0.state.is_incapacitated();
        if down && known.0.get(&e) == Some(&false) {
            let surface = world.as_ref().map_or(SurfaceKind::default(), |w| {
                surface_at(&w.zones, t.translation)
            });
            impacts.write(Impact::body(t.translation, COLLAPSE_SPEED, surface));
        }
        seen.insert(e, down);
    }
    known.0 = seen;
}

/// Noise for everything that falls.
#[derive(Debug, Default)]
pub struct FallsPlugin;

impl Plugin for FallsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DownGuards>()
            .add_message::<Impact>()
            .add_message::<Noise>()
            .add_systems(Update, (watch_collapses, emit_impact_noise).chain());
    }
}

#[cfg(test)]
mod tests;
