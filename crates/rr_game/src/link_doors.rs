// SPDX-License-Identifier: GPL-3.0-or-later
//! Doors that only a link crosses (BUG-008, owner question Q73).
//!
//! The mansion's front gate, front door, kitchen door and garden doors are
//! shut in the level data ([`DoorAccess::Link`]). The thief opens one with
//! the use key from a side its link allows (`rr_core::campaign::doors`):
//! the leaf goes, the arrows stuck in it drop to the floor on the side they
//! came from (an arrow in a guard stays in him), the door stops blocking, a
//! notice says what he did, and every guard in earshot hears a door.
//! Looking at one shows what it is, like a locked chest does. It stays
//! open until a restart, or a load of a save in which it was shut: saves
//! keep it among the open doors (`WorldState::open_doors`), which 0.8
//! releases read for the yard's swinging doors only. Guards walk through
//! it once it is open, as through a door opened with a key, because their
//! walk grids follow the colliders.

use crate::arrows::Arrow;
use crate::arrows::stay::{HeldBy, LEAF_REACH, drop_off, off_leaf};
use crate::collision::Aabb;
use crate::hud::Notify;
use crate::interact::{Candidate, Focus};
use crate::level::blueprint::Stuff;
use crate::level::{Collider, LevelBuild, SpawnLevel};
use crate::mission_level::scene::SceneDoor;
use crate::mission_level::{DoorLeaf, MissionDoor, MissionLevel};
use crate::player::{GameCommand, PlayerState};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::Noise;
use bevy::prelude::*;
use rr_core::campaign::doors::{LinkDoorUse, link_door_use, link_door_words};
use rr_core::campaign::layout::{DoorAccess, Layout, Link, Piece, PieceKind};
use rr_core::stealth::{NoiseEvent, NoiseKind};
use std::collections::BTreeSet;

/// Smallest radius of a link door's grab sphere, as for the yard's door.
const GRAB_MIN: f32 = 0.7;
/// Largest radius, so that a wide gate is not used from afar.
const GRAB_MAX: f32 = 1.0;
/// How far round a link door's shut box an arrow still sticks in its
/// leaves: an arrow stops where its tip meets the box.
pub const STUCK_REACH: f32 = LEAF_REACH;

/// True when `arrow`, at `at`, is stuck in the leaves of a link door
/// whose shut box is `blocker`: within [`STUCK_REACH`] of that box. An
/// arrow in flight is never stuck there.
pub fn stuck_in(blocker: &Aabb, arrow: &Arrow, at: Vec3) -> bool {
    let grown = Aabb {
        min: blocker.min - Vec3::splat(STUCK_REACH),
        max: blocker.max + Vec3::splat(STUCK_REACH),
    };
    arrow.stuck && grown.contains(at)
}

/// True when the thief, with his feet at `feet`, opens `door` by using
/// it: a door with the access [`DoorAccess::Link`], used from a side its
/// `link` allows.
pub fn may_open(door: &Piece, link: &Link, feet: Vec3) -> bool {
    door.kind == PieceKind::Door(DoorAccess::Link)
        && link_door_use(door, link, crate::bridge::v3(feet)) == LinkDoorUse::Opens
}

/// A door that only a link crosses, with what the game needs to open it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct LinkDoor {
    /// The door's piece in the level data.
    pub piece: Piece,
    /// The link that crosses it.
    pub link: Link,
    /// The leaf's collider while the door is shut.
    pub blocker: Aabb,
}

impl LinkDoor {
    /// The prompt for a thief whose feet are at `feet`.
    pub fn label(&self, feet: Vec3) -> &'static str {
        let words = link_door_words(self.piece.id);
        if may_open(&self.piece, &self.link, feet) {
            words.open
        } else {
            words.barred
        }
    }

    /// The grab sphere: on the shut leaf, its own box never hiding it.
    pub fn candidate(&self, entity: Entity) -> Candidate {
        let size = self.blocker.max - self.blocker.min;
        Candidate {
            entity,
            center: self.blocker.center(),
            radius: (size.x.max(size.z) * 0.5).clamp(GRAB_MIN, GRAB_MAX),
            own: Some(self.blocker),
        }
    }
}

/// The link door data of a scene door: its piece and link in the level
/// data and its shut leaf. `None` for other doors, and for a link door
/// without a link or a leaf (the layout check reports such a door).
pub fn link_door(layout: &Layout, door: &SceneDoor) -> Option<LinkDoor> {
    let piece = layout
        .piece(door.id)
        .filter(|p| p.kind == PieceKind::Door(DoorAccess::Link))?;
    let link = layout.links.iter().find(|k| k.id == door.id)?;
    door.blocker.map(|blocker| LinkDoor {
        piece: *piece,
        link: *link,
        blocker,
    })
}

/// Gives every shut link door of a mission level its [`LinkDoor`].
pub fn tag_link_doors(
    mut commands: Commands,
    level: Option<Res<MissionLevel>>,
    doors: Query<(Entity, &MissionDoor)>,
) {
    let Some(level) = level else {
        return;
    };
    // A mission level always has a layout: it was built from one.
    let layout = rr_core::campaign::layout(level.mission);
    let tags: Vec<(&'static str, LinkDoor)> = layout
        .iter()
        .flat_map(|layout| {
            level
                .scene
                .doors
                .iter()
                .filter_map(|s| link_door(layout, s).map(|t| (s.id, t)))
        })
        .collect();
    for (e, d) in &doors {
        if let Some((_, tag)) = tags.iter().find(|(id, _)| *id == d.id) {
            commands.entity(e).insert(*tag);
        }
    }
}

/// The shut link doors and their prompts for a thief at `feet`.
pub fn link_door_candidates(
    doors: &Query<(Entity, &LinkDoor), With<Collider>>,
    feet: Vec3,
) -> Vec<(Candidate, String)> {
    doors
        .iter()
        .map(|(e, d)| (d.candidate(e), d.label(feet).to_string()))
        .collect()
}

/// Opens or refuses the focused link door when the use key is pressed.
#[allow(clippy::too_many_arguments)] // One system, every output a press can make.
pub fn use_link_doors(
    mut commands: Commands,
    mut cmds: MessageReader<GameCommand>,
    focus: Res<Focus>,
    state: Res<PlayerState>,
    mut doors: Query<(&mut MissionDoor, &LinkDoor), With<Collider>>,
    leaves: Query<(Entity, &DoorLeaf)>,
    mut arrows: Query<(Entity, &Arrow, &mut Transform), Without<HeldBy>>,
    world: Res<crate::level::StaticWorld>,
    mut notify: MessageWriter<Notify>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = cmds.read().filter(|c| **c == GameCommand::Interact).count() > 0;
    let Some(target) = focus.entity.filter(|_| pressed) else {
        return;
    };
    let Ok((mut door, tag)) = doors.get_mut(target) else {
        return;
    };
    let words = link_door_words(door.id);
    let at = tag.blocker.center();
    if !may_open(&tag.piece, &tag.link, state.position()) {
        notify.write(Notify(words.refused.to_string()));
        sfx.write(Sfx::at(SoundId::LockRattle, at));
        return;
    }
    door.open = true;
    commands.entity(target).remove::<Collider>();
    // Inserted, not changed: Hidden overwrites the Visibility the leaf
    // root was spawned with.
    for (leaf, _) in leaves.iter().filter(|(_, l)| l.door == door.id) {
        commands.entity(leaf).insert(Visibility::Hidden);
    }
    // The arrows stuck in the leaves drop to the floor in front of them, a
    // burning one with its light (D10 of plan v0.10.0).
    for (arrow, a, mut t) in &mut arrows {
        if stuck_in(&tag.blocker, a, t.translation) {
            let lies = off_leaf(
                &world,
                &tag.blocker,
                t.translation,
                t.rotation * Vec3::NEG_Z,
            );
            drop_off(&mut commands, arrow, &mut t, lies);
        }
    }
    notify.write(Notify(words.opened.to_string()));
    noise.write(Noise(NoiseEvent::new(
        NoiseKind::Door,
        crate::bridge::v3(at),
    )));
    sfx.write(Sfx::at(SoundId::DoorCreak, at));
}

/// Ids of the link doors standing open, for a save.
pub fn open_link_doors(world: &mut World) -> BTreeSet<String> {
    world
        .query::<(&MissionDoor, &LinkDoor)>()
        .iter(world)
        .filter(|(d, _)| d.open)
        .map(|(d, _)| d.id.to_string())
        .collect()
}

/// Puts every link door as a save says, after a restart or a load: open
/// when its id is among `open`, else shut, blocking and with its leaves
/// showing. A save from before 0.9.0 names none, so all of them are shut,
/// as they always were then.
pub fn restore_link_doors(world: &mut World, open: &BTreeSet<String>) {
    let mut doors: Vec<(Entity, &'static str, bool, Aabb)> = Vec::new();
    for (e, mut d, l) in world
        .query::<(Entity, &mut MissionDoor, &LinkDoor)>()
        .iter_mut(world)
    {
        d.open = open.contains(d.id);
        doors.push((e, d.id, d.open, l.blocker));
    }
    let leaves: Vec<(Entity, &'static str)> = world
        .query::<(Entity, &DoorLeaf)>()
        .iter(world)
        .map(|(e, l)| (e, l.door))
        .collect();
    for (e, id, opened, blocker) in doors {
        let mut door = world.entity_mut(e);
        if opened {
            door.remove::<Collider>();
        } else {
            door.insert(Collider {
                half_extents: (blocker.max - blocker.min) * 0.5,
                stuff: Stuff::Wood,
            });
        }
        let look = if opened {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        for (leaf, _) in leaves.iter().filter(|(_, d)| *d == id) {
            world.entity_mut(*leaf).insert(look);
        }
    }
}

/// Link doors: tagged when a mission level is built, opened by the use
/// key.
#[derive(Debug, Default)]
pub struct LinkDoorsPlugin;

impl Plugin for LinkDoorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(LevelBuild, tag_link_doors.after(SpawnLevel))
            .add_systems(
                Update,
                // Before a save or load of the same frame, which would see
                // the door half open.
                use_link_doors
                    .after(crate::interact::update_focus)
                    .before(crate::savegame::queue_save_ops),
            );
    }
}

#[cfg(test)]
mod tests;
