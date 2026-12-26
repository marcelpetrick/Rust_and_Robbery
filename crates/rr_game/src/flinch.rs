// SPDX-License-Identifier: GPL-3.0-or-later
//! The flinch of a guard who takes a wound and stays on his feet (WISH-067;
//! combat design, section 10): his chest and head jolt back from the blow
//! and come round again over [`FLINCH_TIME`].
//!
//! It is only a look. The guard walks, sees and catches as before: nothing
//! here touches his brain or his walk, nothing of it is saved, and a load
//! drops a flinch under way ([`drop_flinches`]). The pose comes from
//! [`crate::guards::model::pose`], fed with [`Flinch::weight`].

use bevy::prelude::*;

/// Seconds a flinch lasts.
pub const FLINCH_TIME: f32 = 0.25;
/// Share of the flinch spent jolting back; the rest eases back to rest.
pub const FLINCH_JOLT: f32 = 0.2;

/// A guard took a wound and stays on his feet: he flinches.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wounded(pub Entity);

/// A flinch under way.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct Flinch {
    /// Seconds since the wound.
    pub age: f32,
}

impl Flinch {
    /// How far back the guard is jolted now, 0 to 1.
    pub fn weight(self) -> f32 {
        flinch_weight(self.age)
    }
}

/// How far back a guard is jolted `age` seconds after a wound, 0 to 1:
/// quickly out to 1 in the first [`FLINCH_JOLT`] of [`FLINCH_TIME`], then
/// slowly back to 0 at its end; 0 before and after.
pub fn flinch_weight(age: f32) -> f32 {
    let jolt = FLINCH_TIME * FLINCH_JOLT;
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    if !(0.0..FLINCH_TIME).contains(&age) {
        0.0
    } else if age < jolt {
        ease(age / jolt)
    } else {
        1.0 - ease((age - jolt) / (FLINCH_TIME - jolt))
    }
}

/// Starts a flinch for every guard wounded this frame; a second wound
/// starts it again.
pub fn start_flinches(mut wounded: MessageReader<Wounded>, mut commands: Commands) {
    for Wounded(guard) in wounded.read() {
        if let Ok(mut entity) = commands.get_entity(*guard) {
            entity.insert(Flinch::default());
        }
    }
}

/// Ages each flinch with the game clock (a paused game holds it) and ends
/// it after [`FLINCH_TIME`].
pub fn age_flinches(
    time: Res<Time>,
    mut flinches: Query<(Entity, &mut Flinch)>,
    mut commands: Commands,
) {
    for (guard, mut flinch) in &mut flinches {
        flinch.age += time.delta_secs();
        if flinch.age >= FLINCH_TIME {
            commands.entity(guard).remove::<Flinch>();
        }
    }
}

/// Drops every flinch under way: a loaded game starts from the saved
/// state, which holds none.
pub fn drop_flinches(world: &mut World) {
    let flinching: Vec<Entity> = world
        .query_filtered::<Entity, With<Flinch>>()
        .iter(world)
        .collect();
    for guard in flinching {
        world.entity_mut(guard).remove::<Flinch>();
    }
}

/// Guards flinch when wounded.
#[derive(Debug, Default)]
pub struct FlinchPlugin;

impl Plugin for FlinchPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Wounded>().add_systems(
            Update,
            (age_flinches, start_flinches)
                .chain()
                .after(crate::equipment::melee),
        );
    }
}

#[cfg(test)]
mod tests;
