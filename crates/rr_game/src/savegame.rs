// SPDX-License-Identifier: GPL-3.0-or-later
//! Quicksave (F5), quickload (F9) and restart.
//!
//! A save is an `rr_core` [`SaveGame`]: the mission it belongs to, the
//! player, every guard with its memory, the lights, collected items,
//! mission and tutorial, plus the world state: the doors, the straw targets
//! hit, the dummy, a carried body, the sneaking attempt, the explored
//! map, every treasure chest, the cats and dogs with their moods, the meat
//! on the floor and the animals already met. Each mission has its own quicksave file; an old shared file is
//! still read when a mission has none yet. The file is written next to a
//! temporary copy and then renamed over the old one, so a crash during the
//! write never leaves a half-written save. A damaged save, or one from
//! another mission, is refused with a line from Benedikt and the game goes
//! on. Restart loads a snapshot taken when the yard was first built.

use crate::arrows::Arrow;
use crate::audio::{DoorSwings, GuardPhases};
use crate::bridge::{v3, vec3};
use crate::chests::{HeldChest, TreasureChest, restored, starting_chests};
use crate::equipment::Hands;
use crate::falls::DownGuards;
use crate::guards::{
    AlarmCalls, Carried, CatchCooldown, GuardBrain, GuardInfo, GuardIntent, GuardWalk, model,
};
use crate::hud::{SubtitleLine, Subtitles};
use crate::interact::{
    CARRY_SPEED, Door, DoorLeaf, Dummy, Mission, Notify, Pickup, PlayerInventory, YardState,
    spawn_pickups, with_taken_keys,
};
use crate::level::blueprint::LevelLayout;
use crate::level::{Collider, GameLight};
use crate::map::ExploredMap;
use crate::mission_level::SelectedMission;
use crate::player::motor::{Body, Stance};
use crate::player::{
    GameCommand, MoveIntent, MoveTuning, Overlay, Phase, PlayerState, SpeedFactor,
};
use crate::screens::RestartRequest;
use crate::textures::GameMaterials;
use crate::tutorial::{LessonTracker, Tutorial};
use crate::vitals::{DeathCause, IdleRecovery, PlayerHealth};
use bevy::prelude::*;
use rr_core::ai::GuardId;
use rr_core::campaign::{MissionId, chests};
use rr_core::chest::Chest;
use rr_core::light::LightId;
use rr_core::save::{NO_ROUND_TRIP, PlayerSave, SaveError, SaveGame, WorldState};
use rr_core::stealth;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// File name of the quicksave shared by every mission before version 2.
pub const LEGACY_QUICKSAVE: &str = "quicksave.json";
/// What Benedikt says about a damaged save.
pub const FISHY: &str = "That save file smells of fish.";
/// What Benedikt says about a save from another mission.
pub const WRONG_JOB: &str =
    "Wrong job, lad. That save is from another house. Burgle one at a time.";

/// File name of the quicksave of `mission`.
pub fn quicksave_name(mission: MissionId) -> String {
    format!("quicksave-{mission}.json")
}

/// Directory for save files.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SaveDir(pub PathBuf);

impl Default for SaveDir {
    fn default() -> Self {
        Self(PathBuf::from("saves"))
    }
}

/// The yard as it was at the start, for restarting.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct InitialSnapshot(pub SaveGame);

/// A save or load to perform this frame.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PendingSaveOps {
    /// Write the quicksave.
    pub save: bool,
    /// Read the quicksave.
    pub load: bool,
    /// Start over.
    pub restart: bool,
}

/// Why a save could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// There is no save yet.
    Missing,
    /// The file could not be read.
    Io(String),
    /// The content is damaged or from another version.
    Bad(SaveError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("there is no save file"),
            Self::Io(e) => write!(f, "save file could not be read: {e}"),
            Self::Bad(e) => e.fmt(f),
        }
    }
}

/// Why a save is refused, as the player reads it (in the HUD font, which
/// the menu fonts also cover). The reason is logged as well.
pub fn refusal_reason(e: &LoadError) -> String {
    warn!("save refused: {e}");
    crate::text::hud_safe(&e.to_string()).into_owned()
}

/// Writes `text` to `dir/name` through a temporary file and a rename.
///
/// # Errors
/// Any error creating the directory, writing or renaming.
pub fn write_atomic(dir: &Path, name: &str, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let target = dir.join(name);
    let temp = dir.join(format!("{name}.tmp"));
    fs::write(&temp, text.as_bytes())?;
    fs::rename(&temp, &target)?;
    Ok(target)
}

/// Reads and parses `dir/name`.
///
/// # Errors
/// [`LoadError::Missing`] without a file, [`LoadError::Bad`] for damaged
/// content and [`LoadError::Io`] for other read errors (including text that
/// is not UTF-8).
pub fn read_save(dir: &Path, name: &str) -> Result<SaveGame, LoadError> {
    let text = match fs::read_to_string(dir.join(name)) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(LoadError::Missing),
        Err(e) => return Err(LoadError::Io(e.to_string())),
    };
    SaveGame::from_json(&text).map_err(LoadError::Bad)
}

/// The world state for the yard's one-off changes.
pub fn yard_world(
    yard: &YardState,
    doors: &[(String, bool)],
    dummy_down: bool,
    spoiled: bool,
    carried: Option<u32>,
    map: String,
) -> WorldState {
    WorldState {
        open_doors: doors
            .iter()
            .filter(|(_, open)| *open)
            .map(|(id, _)| id.clone())
            .collect(),
        targets_hit: yard.targets_hit.clone(),
        doused_by_player: yard.doused_by_player,
        dummy_down,
        lesson_spoiled: spoiled,
        carried: carried.map(GuardId),
        explored_map: Some(map),
        chests: Vec::new(),
        meat: Vec::new(),
        encounters: rr_core::animal::FirstEncounters::default(),
    }
}

/// Reads the quicksave of `mission`, or the old shared quicksave when the
/// mission has none yet.
///
/// # Errors
/// As [`read_save`]; [`LoadError::Missing`] when neither file exists.
pub fn read_quicksave(dir: &Path, mission: MissionId) -> Result<SaveGame, LoadError> {
    match read_save(dir, &quicksave_name(mission)) {
        Err(LoadError::Missing) => read_save(dir, LEGACY_QUICKSAVE),
        other => other,
    }
}

/// Captures the whole game state.
pub fn capture(world: &mut World) -> SaveGame {
    let state = *world.resource::<PlayerState>();
    let player = PlayerSave {
        pos: v3(state.position()),
        yaw: state.yaw,
        pitch: state.pitch,
        health: world.resource::<PlayerHealth>().0.clone(),
        inventory: world.resource::<PlayerInventory>().0.clone(),
        stance: crate::bridge::stance(state.stance()),
    };
    let mut guards: Vec<(rr_core::ai::Guard, bool)> = world
        .query::<(&GuardBrain, Has<Carried>)>()
        .iter(world)
        .map(|(b, c)| (b.0.clone(), c))
        .collect();
    guards.sort_by_key(|(g, _)| g.id);
    let carried = guards.iter().find(|(_, c)| *c).map(|(g, _)| g.id.0);
    let mut lights: Vec<(LightId, bool)> = world
        .query::<&GameLight>()
        .iter(world)
        .map(|l| (LightId(l.id), l.lit))
        .collect();
    lights.sort_by_key(|(id, _)| id.0);
    let doors: Vec<(String, bool)> = world
        .query::<&Door>()
        .iter(world)
        .map(|d| (d.spec.id.clone(), d.open))
        .collect();
    let dummy_down = world.query::<&Dummy>().iter(world).any(|d| d.down);
    let mut boxes: Vec<Chest> = world
        .query::<&TreasureChest>()
        .iter(world)
        .map(|c| c.chest.clone())
        .collect();
    boxes.sort_by(|a, b| a.id.cmp(&b.id));
    let yard = world.resource::<YardState>().clone();
    let mission = world.resource::<Mission>().0.clone();
    let mut changes = yard_world(
        &yard,
        &doors,
        dummy_down,
        world.resource::<LessonTracker>().spoiled,
        carried,
        world.resource::<ExploredMap>().encode(),
    );
    changes.chests = boxes;
    changes.meat = crate::animals::capture_meat(world);
    changes.encounters = world.resource::<crate::animals::Encounters>().0;
    let animals = crate::animals::capture_animals(world);
    SaveGame::new(
        world.resource::<SelectedMission>().0,
        player,
        guards.into_iter().map(|(g, _)| g).collect(),
        lights,
        yard.collected.iter().cloned().collect(),
        mission.clone(),
        world.resource::<Tutorial>().0,
        mission.elapsed,
    )
    .with_world(changes)
    .with_animals(animals)
}

/// Puts the whole game into the saved state.
pub fn apply(world: &mut World, save: &SaveGame) {
    let p = &save.player;
    let stance = match p.stance {
        stealth::Stance::Standing => Stance::Standing,
        stealth::Stance::Crouched => Stance::Crouching,
    };
    let tuning = world.resource::<MoveTuning>().0;
    {
        let mut state = world.resource_mut::<PlayerState>();
        let mut body = Body::at(vec3(p.pos));
        body.stance = stance;
        state.body = body;
        state.previous = body.position;
        state.yaw = p.yaw;
        state.pitch = p.pitch;
        state.lean = 0.0;
        state.eye_height = tuning.eye_height(stance);
    }
    *world.resource_mut::<MoveIntent>() = MoveIntent {
        crouch: stance == Stance::Crouching,
        ..MoveIntent::default()
    };
    world.resource_mut::<PlayerHealth>().0 = p.health.clone();
    // The idle regeneration count is not saved; it restarts (WISH-023).
    world.insert_resource(IdleRecovery::default());
    let collected: BTreeSet<String> = save.collected.iter().cloned().collect();
    world.resource_mut::<PlayerInventory>().0 = with_taken_keys(p.inventory.clone(), &collected);
    let carried_id = save.world.carried.map(|g| g.0);
    let guard_entities: Vec<(Entity, u32)> = world
        .query::<(Entity, &GuardBrain)>()
        .iter(world)
        .map(|(e, b)| (e, b.0.id.0))
        .collect();
    for (e, id) in guard_entities {
        let Some(brain) = save.guards.iter().find(|g| g.id.0 == id) else {
            continue;
        };
        let look = world.get::<GuardInfo>(e).map(|i| i.body);
        let eye = look.as_ref().map_or(1.6, model::eye_height);
        let feet = Vec3::new(brain.pos.x, brain.pos.y - eye, brain.pos.z);
        let yaw = crate::guards::yaw_towards(vec3(brain.facing));
        let mut entity = world.entity_mut(e);
        entity.insert((
            GuardBrain(brain.clone()),
            GuardIntent::default(),
            GuardWalk::default(),
            Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)),
        ));
        if carried_id == Some(id) {
            entity.insert(Carried);
        } else {
            entity.remove::<Carried>();
        }
    }
    world.resource_mut::<SpeedFactor>().0 = if carried_id.is_some() {
        CARRY_SPEED
    } else {
        1.0
    };
    for mut light in world.query::<&mut GameLight>().iter_mut(world) {
        if let Some((_, lit)) = save.lights.iter().find(|(id, _)| id.0 == light.id) {
            light.lit = *lit;
        }
    }
    let pickups: Vec<Entity> = world
        .query_filtered::<Entity, With<Pickup>>()
        .iter(world)
        .collect();
    for e in pickups {
        world.despawn(e);
    }
    let arrows: Vec<Entity> = world
        .query_filtered::<Entity, With<Arrow>>()
        .iter(world)
        .collect();
    for e in arrows {
        world.despawn(e);
    }
    let layout = world.resource::<LevelLayout>().clone();
    world.resource_scope(|world, palette: Mut<GameMaterials>| {
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
                let mut commands = world.commands();
                spawn_pickups(
                    &mut commands,
                    &layout,
                    &collected,
                    &mut meshes,
                    &mut materials,
                    &palette,
                );
            });
        });
    });
    world.flush();
    let mut door_leaves = Vec::new();
    for (mut door, mut t, mut c) in world
        .query::<(&mut Door, &mut Transform, &mut Collider)>()
        .iter_mut(world)
    {
        door.open = save.world.open_doors.contains(&door.spec.id);
        door.t = if door.open { 1.0 } else { 0.0 };
        let b = door.spec.bounds(door.t);
        t.translation = b.center();
        c.half_extents = (b.max - b.min) * 0.5;
        door_leaves.push((
            door.spec.id.clone(),
            door.spec.center(door.t),
            door.spec.rotation(door.t),
        ));
    }
    for (leaf, mut t) in world.query::<(&DoorLeaf, &mut Transform)>().iter_mut(world) {
        if let Some((_, c, r)) = door_leaves.iter().find(|(id, ..)| *id == leaf.0) {
            t.translation = *c;
            t.rotation = *r;
        }
    }
    let defaults = starting_chests(&chests(world.resource::<SelectedMission>().0));
    for mut tc in world.query::<&mut TreasureChest>().iter_mut(world) {
        tc.chest = restored(&tc.chest, &save.world.chests, &defaults);
    }
    world.resource_mut::<HeldChest>().0 = None;
    for mut d in world.query::<&mut Dummy>().iter_mut(world) {
        *d = Dummy {
            down: save.world.dummy_down,
            ..Dummy::default()
        };
    }
    crate::flow::reset_key_doors(world);
    crate::animals::restore(
        world,
        &save.animals,
        &save.world.meat,
        save.world.encounters,
    );
    *world.resource_mut::<YardState>() = YardState {
        collected,
        targets_hit: save.world.targets_hit.clone(),
        doused_by_player: save.world.doused_by_player,
    };
    world.resource_mut::<Mission>().0 = save.mission.clone();
    world.resource_mut::<Tutorial>().0 = save.tutorial;
    // A loaded game is not news for the journal.
    world.insert_resource(crate::journal::JournalSeen::default());
    *world.resource_mut::<LessonTracker>() = LessonTracker {
        spoiled: save.world.lesson_spoiled,
        ..LessonTracker::default()
    };
    if let Some(map) = &save.world.explored_map {
        let mut explored = world.resource_mut::<ExploredMap>();
        let _ = explored.decode(map);
    }
    *world.resource_mut::<Phase>() = Phase::Playing;
    *world.resource_mut::<Overlay>() = Overlay::None;
    world.resource_mut::<DeathCause>().0 = None;
    *world.resource_mut::<Hands>() = Hands::default();
    world.resource_mut::<CatchCooldown>().0 = 0.0;
    world.resource_mut::<AlarmCalls>().0.clear();
    // What the sound watchers saw before the load is history: a guard
    // loaded lying down did not just fall, a door loaded shut did not slam.
    world.insert_resource(DownGuards::default());
    world.insert_resource(GuardPhases::default());
    world.insert_resource(DoorSwings::default());
}

/// Turns save, load and restart requests into pending operations.
pub fn queue_save_ops(
    mut cmds: MessageReader<GameCommand>,
    mut restart: MessageReader<RestartRequest>,
    mut ops: ResMut<PendingSaveOps>,
) {
    for c in cmds.read() {
        match c {
            GameCommand::QuickSave => ops.save = true,
            GameCommand::QuickLoad => ops.load = true,
            _ => {}
        }
    }
    if restart.read().count() > 0 {
        ops.restart = true;
    }
}

/// Takes the restart snapshot once the yard is built.
pub fn take_snapshot(world: &mut World) {
    let save = capture(world);
    world.insert_resource(InitialSnapshot(save));
}

/// The note when a quickload finds no quicksave: what happened and which
/// key makes one.
pub fn no_quicksave_note(bindings: &crate::input::InputBindings) -> String {
    format!(
        "No quicksave yet. Press {} to make one, ideally before the fall.",
        bindings.label(crate::input::Action::QuickSave)
    )
}

/// Why a quicksave was refused. A save that would not load back says so in
/// plain words, and that nothing was written; other reasons keep their text.
pub fn save_refusal(e: &SaveError) -> String {
    match e {
        SaveError::Invalid(why) if why == NO_ROUND_TRIP => {
            format!("{NO_ROUND_TRIP}. Nothing was written.")
        }
        other => other.to_string(),
    }
}

/// Performs pending saves, loads and restarts.
pub fn perform_save_ops(world: &mut World) {
    let ops = std::mem::take(&mut *world.resource_mut::<PendingSaveOps>());
    let dir = world.resource::<SaveDir>().0.clone();
    let mission = world.resource::<SelectedMission>().0;
    if ops.save && world.resource::<Phase>().is_playing() {
        // A save that would not load back is not written: the old one stays.
        let note = match capture(world)
            .to_json()
            .map_err(|e| save_refusal(&e))
            .and_then(|text| {
                write_atomic(&dir, &quicksave_name(mission), &text).map_err(|e| e.to_string())
            }) {
            Ok(_) => "Quicksaved.".to_string(),
            Err(e) => format!("Could not save: {e}"),
        };
        world.write_message(Notify(note));
    }
    if ops.load {
        match read_quicksave(&dir, mission) {
            Ok(save) if save.mission_id != mission => {
                world
                    .resource_mut::<Subtitles>()
                    .bark(SubtitleLine::mentor(WRONG_JOB, 4.0));
            }
            Ok(save) => {
                apply(world, &save);
                world.write_message(Notify("Quickloaded.".to_string()));
            }
            Err(LoadError::Missing) => {
                let note = no_quicksave_note(world.resource::<crate::input::InputBindings>());
                world.write_message(Notify(note));
            }
            Err(e) => {
                world
                    .resource_mut::<Subtitles>()
                    .bark(SubtitleLine::mentor(FISHY, 4.0));
                world.write_message(Notify(refusal_reason(&e)));
            }
        }
    }
    if ops.restart {
        let snapshot = world.resource::<InitialSnapshot>().0.clone();
        apply(world, &snapshot);
        world.resource_mut::<Subtitles>().clear_mentor();
    }
}

/// Saving and loading.
#[derive(Debug, Default)]
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SaveDir>()
            .init_resource::<PendingSaveOps>()
            .add_systems(crate::level::LevelBuilt, take_snapshot)
            // After the screens' choices, so a restart or a load picked in the
            // pause menu is done in the same frame and cannot swallow the
            // next choice.
            .add_systems(
                Update,
                (queue_save_ops, perform_save_ops)
                    .chain()
                    .after(crate::screens::pause_choices)
                    .after(crate::screens::end_input),
            );
    }
}

#[cfg(test)]
mod tests;
