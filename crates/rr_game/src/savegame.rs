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
//!
//! The save folder is chosen at start-up (WISH-081, [`startup_save_root`]):
//! `--save-dir`, an old `saves` folder while the platform folder holds no
//! save, the platform data folder, or `saves`. The platform folder is made
//! at the first write ([`save_dir_for_write`]); when it cannot be made, the
//! saves go to `saves` instead.

use crate::audio::{DoorSwings, GuardPhases};
use crate::bridge::{v3, vec3};
use crate::chests::{HeldChest, TreasureChest, restored, starting_chests};
use crate::equipment::Hands;
use crate::falls::DownGuards;
use crate::guards::{
    AlarmCalls, AttackTokens, Carried, GuardBrain, GuardInfo, GuardIntent, GuardWalk, LastSight,
    model,
};
use crate::hud::{SubtitleLine, Subtitles};
use crate::interact::{
    Door, DoorLeaf, Dummy, Mission, Notify, PlayerInventory, YardState, spawn_pickups,
    with_taken_keys,
};
use crate::level::blueprint::LevelLayout;
use crate::level::{Collider, GameLight};
use crate::map::ExploredMap;
use crate::mission_level::{MissionLevel, SelectedMission};
use crate::player::motor::{Body, Stance};
use crate::player::{GameCommand, MoveIntent, MoveTuning, Overlay, Phase, PlayerState};
use crate::screens::RestartRequest;
use crate::textures::GameMaterials;
use crate::tutorial::{LessonTracker, Tutorial};
use crate::vitals::{DeathCause, IdleRecovery, PlayerHealth};
use bevy::prelude::*;
use rr_core::ai::{Guard, GuardId};
use rr_core::campaign::{MissionId, chests};
use rr_core::chest::Chest;
use rr_core::light::LightId;
use rr_core::save::{NO_ROUND_TRIP, PlayerSave, SaveError, SaveGame, WorldState};
use rr_core::stealth;
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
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
        Self(PathBuf::from(LOCAL_SAVES))
    }
}

/// The save folder in the working folder: the only one before 0.7.0, and
/// the fallback of WISH-081.
pub const LOCAL_SAVES: &str = "saves";

/// Which rule of WISH-081 chose the save folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaveRule {
    /// `--save-dir` names the folder.
    Option,
    /// The `saves` folder in the working folder exists and the platform
    /// folder holds no save: the old folder is still used.
    Local,
    /// The platform data folder.
    Platform,
    /// No usable data folder variable: `saves` in the working folder.
    #[default]
    Default,
}

/// The save folder chosen at start-up, the rule that chose it and the
/// line the game prints about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveRoot {
    /// The folder.
    pub path: PathBuf,
    /// The rule that chose it.
    pub rule: SaveRule,
    /// What the game prints to stderr at start-up.
    pub note: String,
}

/// True when `value` is an absolute path on the system `os` (named as in
/// [`std::env::consts::OS`]), whatever system the game runs on. Windows: a
/// drive letter with a separator (`C:\`, `d:/`) or a UNC prefix
/// (`\\server\`); every other system: a leading `/`. The bytes are read
/// as they are, so a name that is not UTF-8 still counts.
pub fn is_absolute_for(os: &str, value: &OsStr) -> bool {
    let bytes = value.as_encoded_bytes();
    if os == "windows" {
        matches!(bytes, [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic())
            || matches!(bytes, [b'\\', b'\\', _, ..])
    } else {
        bytes.first() == Some(&b'/')
    }
}

/// The platform save folder of the system `os`, read through `env` (the
/// game passes [`std::env::var_os`], tests a table). Windows: `APPDATA`;
/// every other system: `XDG_DATA_HOME`, else `HOME` + `.local/share`.
/// Below it: `rust_and_robbery/saves`. A variable counts only when it is
/// set and absolute for `os` ([`is_absolute_for`]); `None` when none does.
pub fn platform_dir(os: &str, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let usable = |name: &str| {
        env(name)
            .filter(|value| is_absolute_for(os, value))
            .map(PathBuf::from)
    };
    let base = if os == "windows" {
        usable("APPDATA")
    } else {
        usable("XDG_DATA_HOME")
            .or_else(|| usable("HOME").map(|home| home.join(".local").join("share")))
    };
    base.map(|base| base.join("rust_and_robbery").join("saves"))
}

/// True when `dir` holds a save file: a quicksave of any mission, the old
/// shared quicksave, or the campaign profile.
pub fn has_saves(dir: &Path) -> bool {
    MissionId::ALL
        .iter()
        .map(|&mission| quicksave_name(mission))
        .chain([
            LEGACY_QUICKSAVE.to_string(),
            crate::flow::PROFILE_FILE.to_string(),
        ])
        .any(|name| dir.join(name).is_file())
}

/// Why the save folder is not the platform folder when no data folder
/// variable is usable.
const NO_DATA_FOLDER: &str =
    "no data folder is set: APPDATA on Windows, XDG_DATA_HOME or HOME elsewhere";

/// Chooses the save folder (WISH-081): (1) `save_dir` (`--save-dir`);
/// (2) `local_dir` when it is a folder (`is_dir`) and the platform folder
/// holds no save (`has_saves`), so an old `saves` folder is still used and
/// nothing is copied or moved; (3) the platform folder; (4) `local_dir`.
/// When both folders hold saves the platform folder wins and the note says
/// that `local_dir` is left alone.
pub fn save_root(
    save_dir: Option<&Path>,
    platform: Option<PathBuf>,
    local_dir: &Path,
    is_dir: impl Fn(&Path) -> bool,
    has_saves: impl Fn(&Path) -> bool,
) -> SaveRoot {
    let root = |path: PathBuf, rule, why: String| SaveRoot {
        note: format!("save folder {} ({why})", path.display()),
        path,
        rule,
    };
    if let Some(dir) = save_dir {
        return root(
            dir.to_path_buf(),
            SaveRule::Option,
            "from --save-dir".into(),
        );
    }
    let local = is_dir(local_dir);
    let unset = platform.is_none();
    if let Some(path) = platform
        && (!local || has_saves(&path))
    {
        let why = if local && has_saves(local_dir) {
            format!(
                "the platform data folder; the old folder {} is left alone",
                local_dir.display()
            )
        } else {
            "the platform data folder".to_string()
        };
        return root(path, SaveRule::Platform, why);
    }
    if local {
        let why = if unset {
            NO_DATA_FOLDER
        } else {
            "the platform data folder holds no save"
        };
        root(
            local_dir.to_path_buf(),
            SaveRule::Local,
            format!("the old folder in the working folder; {why}"),
        )
    } else {
        root(
            local_dir.to_path_buf(),
            SaveRule::Default,
            NO_DATA_FOLDER.into(),
        )
    }
}

/// The old folder that still holds saves while the platform folder is
/// used (WISH-085): `local_dir` when `root` follows the platform rule and
/// `has_saves` finds saves in it, else `None`. It reads the same fact as
/// the "left alone" part of the line of [`save_root`], which stays as it is.
pub fn left_alone(
    root: &SaveRoot,
    local_dir: &Path,
    has_saves: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    (root.rule == SaveRule::Platform && has_saves(local_dir)).then(|| local_dir.to_path_buf())
}

/// The old save folder left alone at start-up, if any ([`left_alone`]);
/// the main menu names it.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct OldSaves(pub Option<PathBuf>);

/// The folder the game was started from, which the relative old folder
/// `saves` is in; empty when the system cannot say.
pub fn start_folder() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

impl OldSaves {
    /// The old folder of `state` at start-up, probed with [`has_saves`]
    /// before the first write makes any folder.
    pub fn at_start(state: &SaveRootState) -> Self {
        Self(left_alone(&state.root, &state.local_dir, has_saves))
    }
}

/// The save folder at start-up: [`save_root`] with the platform folder of
/// `os` and the real probes [`Path::is_dir`] and [`has_saves`].
pub fn startup_save_root(
    save_dir: Option<&Path>,
    os: &str,
    env: impl Fn(&str) -> Option<OsString>,
    local_dir: &Path,
) -> SaveRoot {
    save_root(
        save_dir,
        platform_dir(os, env),
        local_dir,
        Path::is_dir,
        has_saves,
    )
}

/// Makes the platform folder before the first write. Only the platform
/// rule creates a folder here; when that fails, the saves go to
/// `local_dir` and the reason comes back. Every other folder is kept as it
/// is and created by the write itself.
pub fn prepare_save_root(root: &SaveRoot, local_dir: &Path) -> (PathBuf, Option<String>) {
    if root.rule != SaveRule::Platform {
        return (root.path.clone(), None);
    }
    match fs::create_dir_all(&root.path) {
        Ok(()) => (root.path.clone(), None),
        Err(e) => (
            local_dir.to_path_buf(),
            Some(format!(
                "cannot create the save folder {}: {e}; saves go to {} instead",
                root.path.display(),
                local_dir.display()
            )),
        ),
    }
}

/// The save folder chosen at start-up and whether it is ready for the
/// first write. An app that only inserts [`SaveDir`] keeps saving there.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SaveRootState {
    /// The folder chosen at start-up.
    pub root: SaveRoot,
    /// Where the saves go when the platform folder cannot be made.
    pub local_dir: PathBuf,
    /// The folder has been prepared (or needs nothing).
    pub prepared: bool,
}

impl Default for SaveRootState {
    fn default() -> Self {
        Self {
            root: SaveRoot {
                path: PathBuf::from(LOCAL_SAVES),
                rule: SaveRule::Default,
                note: String::new(),
            },
            local_dir: PathBuf::from(LOCAL_SAVES),
            prepared: true,
        }
    }
}

impl SaveRootState {
    /// The state for a folder chosen at start-up: only the platform folder
    /// waits to be made at the first write.
    pub fn from_root(root: SaveRoot) -> Self {
        Self {
            prepared: root.rule != SaveRule::Platform,
            root,
            local_dir: PathBuf::from(LOCAL_SAVES),
        }
    }

    /// The save folder readers and writers start from.
    pub fn save_dir(&self) -> SaveDir {
        SaveDir(self.root.path.clone())
    }
}

/// The folder to write a save into. At the first write it makes the
/// platform folder ([`prepare_save_root`]); when that fails, `dir` moves to
/// the local folder for good and the reason goes to stderr (a headless run
/// has no log output) with [`crate::cli::stderr_line`], which ignores a
/// closed stderr.
pub fn save_dir_for_write(state: &mut SaveRootState, dir: &mut SaveDir) -> PathBuf {
    if !state.prepared {
        state.prepared = true;
        let (path, reason) = prepare_save_root(&state.root, &state.local_dir);
        if let Some(reason) = reason {
            crate::cli::stderr_line(&format!("rust_and_robbery: {reason}"));
            dir.0 = path;
        }
    }
    dir.0.clone()
}

/// [`save_dir_for_write`] on the resources of `world`.
pub fn prepared_save_dir(world: &mut World) -> PathBuf {
    world.resource_scope(|world, mut state: Mut<SaveRootState>| {
        save_dir_for_write(&mut state, &mut world.resource_mut::<SaveDir>())
    })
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
        stuck_arrows: Vec::new(),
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
    changes
        .open_doors
        .extend(crate::link_doors::open_link_doors(world));
    changes.meat = crate::animals::capture_meat(world);
    changes.encounters = world.resource::<crate::animals::Encounters>().0;
    changes.stuck_arrows = crate::arrows::stay::records(world);
    let animals = crate::animals::capture_animals(world);
    let tokens = world.resource::<AttackTokens>().0.clone();
    let block = world.resource::<crate::vitals::PlayerBlock>().0;
    let alarm_calls = world.resource::<AlarmCalls>().0.clone();
    let mut save = SaveGame::new(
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
    .with_animals(animals);
    save.tokens = tokens;
    save.block = block;
    save.alarm_calls = alarm_calls;
    save
}

/// The round a guard of a save walks after the load. In a mission it is
/// the round of the level data with his id: a save keeps the round as it
/// was when it was written, with each post that the walk grid of that
/// release moved (0.8.0 moved Bruno's library post into the hall, because
/// its grid had no free cell in the library door). `guards::settle_posts`
/// then fits the level's round to the grid of this release when he is
/// placed. A guard with no round in the level data (Gerald in the yard,
/// whose round changes with the lessons) keeps the round of the save.
/// Which post he walks to next stays as saved.
pub fn loaded_round(
    level: &[rr_core::campaign::layout::GuardDef],
    saved: &Guard,
) -> Vec<rr_core::math::V3> {
    level
        .iter()
        .find(|d| d.id == saved.id)
        .map_or_else(|| saved.patrol.clone(), |d| d.route.clone())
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
    let level_guards = world
        .get_resource::<MissionLevel>()
        .map_or_else(Vec::new, |l| l.scene.guards.clone());
    let guard_entities: Vec<(Entity, u32)> = world
        .query::<(Entity, &GuardBrain)>()
        .iter(world)
        .map(|(e, b)| (e, b.0.id.0))
        .collect();
    for (e, id) in guard_entities {
        let Some(brain) = save.guards.iter().find(|g| g.id.0 == id) else {
            // A guard the save does not know keeps his state, but no fight
            // of the game before the load goes on.
            if let Some(mut b) = world.get_mut::<GuardBrain>(e) {
                b.0.fight = None;
            }
            continue;
        };
        let look = world.get::<GuardInfo>(e).map(|i| i.body);
        let eye = look.as_ref().map_or(1.6, model::eye_height);
        let feet = Vec3::new(brain.pos.x, brain.pos.y - eye, brain.pos.z);
        let yaw = crate::guards::yaw_towards(vec3(brain.facing));
        let mut entity = world.entity_mut(e);
        entity.insert((
            GuardBrain(Guard {
                patrol: loaded_round(&level_guards, brain),
                ..brain.clone()
            }),
            GuardIntent::default(),
            GuardWalk::default(),
            // What he saw before the load is gone; his next tick looks again.
            LastSight::default(),
            Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)),
        ));
        if carried_id == Some(id) {
            entity.insert(Carried);
        } else {
            entity.remove::<Carried>();
        }
    }
    for mut light in world.query::<&mut GameLight>().iter_mut(world) {
        if let Some((_, lit)) = save.lights.iter().find(|(id, _)| id.0 == light.id) {
            light.lit = *lit;
        }
    }
    crate::flow::clear_loose(world);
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
    crate::link_doors::restore_link_doors(world, &save.world.open_doors);
    // After the doors, so no leaf drops an arrow the save put there.
    crate::arrows::stay::restore(world, &save.world.stuck_arrows, crate::viewmodel::ArrowLook);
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
        if let Err(e) = explored.decode(map) {
            warn!("the saved map does not fit this level, it starts unexplored: {e:?}");
            explored.forget();
        }
    }
    *world.resource_mut::<Phase>() = Phase::Playing;
    *world.resource_mut::<Overlay>() = Overlay::None;
    world.resource_mut::<DeathCause>().0 = None;
    *world.resource_mut::<Hands>() = Hands::default();
    world.insert_resource(crate::equipment::AttackButton::default());
    // A block button held across the load comes in as held, not as a
    // press, so a broken block stays down until pressed again (D20). A
    // block that was down in the save waited for the end of a cut at most;
    // the load drops the cut and the block with it, so there too only a
    // fresh press raises one.
    let mut button =
        crate::equipment::BlockButton::held_now(world.get_resource::<crate::input::ActionState>());
    button.held &= save.block.raised || save.block.broken;
    world.insert_resource(button);
    world.insert_resource(crate::equipment::SwordGate::default());
    world.insert_resource(crate::viewmodel::step::ViewStep::default());
    crate::flinch::drop_flinches(world);
    // The fight goes on as saved: who holds the attack token, the raised
    // block and the alarm calls the guards have not heard yet (version 6).
    world
        .resource_mut::<AttackTokens>()
        .0
        .clone_from(&save.tokens);
    world.resource_mut::<crate::vitals::PlayerBlock>().0 = save.block;
    world
        .resource_mut::<AlarmCalls>()
        .0
        .clone_from(&save.alarm_calls);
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
    let mission = world.resource::<SelectedMission>().0;
    if ops.save && world.resource::<Phase>().is_playing() {
        // A save that would not load back is not written: the old one stays.
        let note = match capture(world)
            .to_json()
            .map_err(|e| save_refusal(&e))
            .and_then(|text| {
                let dir = prepared_save_dir(world);
                write_atomic(&dir, &quicksave_name(mission), &text).map_err(|e| e.to_string())
            }) {
            Ok(_) => "Quicksaved.".to_string(),
            Err(e) => format!("Could not save: {e}"),
        };
        world.write_message(Notify(note));
    }
    if ops.load {
        // Read after the save: a fallback in this pass moved the folder.
        let dir = world.resource::<SaveDir>().0.clone();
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
            .init_resource::<SaveRootState>()
            .init_resource::<OldSaves>()
            .init_resource::<PendingSaveOps>()
            .add_systems(crate::level::LevelBuilt, take_snapshot)
            // After the screens' choices, so a restart or a load picked in the
            // pause menu is done in the same frame and cannot swallow the
            // next choice. After this frame's flinches have started, so a
            // load drops them all (a wound and a load in one frame).
            .add_systems(
                Update,
                (queue_save_ops, perform_save_ops)
                    .chain()
                    .after(crate::screens::pause_choices)
                    .after(crate::screens::end_input)
                    .after(crate::flinch::start_flinches),
            );
    }
}

#[cfg(test)]
mod root_tests;
#[cfg(test)]
mod tests;
