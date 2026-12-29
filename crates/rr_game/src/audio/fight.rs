// SPDX-License-Identifier: GPL-3.0-or-later
//! The sounds of a guard's blow (WISH-068, D12): the fight rules write a
//! [`GuardEvent`] at the start of each wind-up, at each strike and at each
//! hit on the player, once per blow, and [`request_fight_sounds`] turns
//! each into its sound request in the same frame. The grunt comes from the
//! guard's mouth, the whoosh from where his blade passes and the thud from
//! inside the player's head (see [`crate::sfx`]). The clang of a parry is
//! asked for by `crate::equipment`, that of a block by
//! `crate::vitals::block`.

use crate::guards::{GuardBrain, GuardEvent};
use crate::player::PlayerState;
use crate::sfx::{Sfx, guard_grunt, guard_whoosh, player_thud};
use bevy::prelude::*;

/// The guard of a fight event.
pub fn guard_of(event: GuardEvent) -> Entity {
    let (GuardEvent::Alarm(guard)
    | GuardEvent::WindUp(guard)
    | GuardEvent::Strike(guard)
    | GuardEvent::Hit(guard)) = event;
    guard
}

/// The sound of `event` for a guard whose feet stand at `feet` (none when
/// he is gone) and a player whose feet stand at `player`: a grunt at the
/// start of a wind-up, a whoosh at a strike and a thud for a hit. A hit is
/// felt in the body, so it thuds even when the guard is gone; the alarm
/// has its own horn.
pub fn fight_sound(event: GuardEvent, feet: Option<Vec3>, player: Vec3) -> Option<Sfx> {
    match event {
        GuardEvent::WindUp(_) => feet.map(guard_grunt),
        GuardEvent::Strike(_) => feet.map(|f| guard_whoosh(f, player)),
        GuardEvent::Hit(_) => Some(player_thud()),
        GuardEvent::Alarm(_) => None,
    }
}

/// Asks for the sound of every fight event of the guards: each event is
/// read once, so each blow grunts, whooshes and, when it lands, thuds once.
/// Without a player the whoosh plays above the guard's feet.
pub fn request_fight_sounds(
    mut events: MessageReader<GuardEvent>,
    guards: Query<&Transform, With<GuardBrain>>,
    player: Option<Res<PlayerState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    for event in events.read() {
        let feet = guards.get(guard_of(*event)).ok().map(|t| t.translation);
        let target = player
            .as_deref()
            .map_or(feet.unwrap_or_default(), PlayerState::position);
        if let Some(sound) = fight_sound(*event, feet, target) {
            sfx.write(sound);
        }
    }
}

#[cfg(test)]
mod tests;
