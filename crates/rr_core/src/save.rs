// SPDX-License-Identifier: GPL-3.0-or-later
//! Save games as versioned JSON.
//!
//! Version 2 stores the mission a save belongs to and the one-off changes
//! to the world as a typed [`WorldState`]. Version 3 adds the treasure
//! chests to the world. Version 4 adds the cats and dogs, the meat lying on
//! the floor and which animals the player has met. Version 5 counts a
//! guard's wounds in points and adds the shot arrows that stay where they
//! hit. Version 6 saves each guard's fight, the hunt's one shout and his
//! keep away with its clock and give-up mark, the guards who hold an
//! attack token, the player's block and the alarm calls
//! not yet heard. Version 1 files (the tutorial only, with the world as
//! prefixed strings) and version 2 to 5 files are migrated when read.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::{AwarenessState, Block, Guard, GuardId, KeepAway, LETHAL_POINTS};
use crate::animal::{Animal, FirstEncounters, MeatPiece};
use crate::campaign::MissionId;
use crate::chest::Chest;
use crate::health::Health;
use crate::inventory::{ArrowKind, Inventory};
use crate::light::LightId;
use crate::math::V3;
use crate::mission::{MissionState, TutorialProgress};
use crate::stealth::Stance;

/// Format version written by this build. Version 1 to 5 files are
/// migrated; other versions are refused.
pub const SAVE_VERSION: u32 = 6;

/// Wound points of one wound of a version 4 guard (plan v0.10.0, D11). A
/// guard wounded once while alert had taken one sword blow or one arrow,
/// and the file does not say which: each old wound counts as a slash
/// without mail (`ai::SLASH_POINTS`, 3), although an arrow in the body
/// gives only `ai::BODY_ARROW_POINTS` (2) since version 5.
pub const POINTS_PER_OLD_WOUND: u8 = 3;

/// The player part of a save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSave {
    /// Feet position.
    pub pos: V3,
    /// Horizontal look angle (radians).
    pub yaw: f32,
    /// Vertical look angle (radians).
    pub pitch: f32,
    /// Health and injuries.
    pub health: Health,
    /// Carried items.
    pub inventory: Inventory,
    /// Posture.
    pub stance: Stance,
}

/// What a shot arrow stays in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowHolder {
    /// The level: a wall, a floor, a door or a chest.
    World,
    /// A guard; the arrow's place and direction are then in the frame of
    /// his body as it is drawn, standing or lying.
    Guard(GuardId),
}

/// A shot arrow that stays where it hit (WISH-073). Only broadheads and
/// blunt arrows stay: water and poison are used up at impact and a fire
/// arrow when it has burnt out, so a loaded record of another kind is
/// dropped as damaged.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StuckArrow {
    /// Broadhead or blunt.
    pub kind: ArrowKind,
    /// Where its point is.
    pub pos: V3,
    /// Where it points: a unit vector to three decimals, or none (zero) in
    /// a record that does not stay.
    pub dir: V3,
    /// What it stays in.
    pub holder: ArrowHolder,
}

impl StuckArrow {
    /// A record with its place rounded to the millimetre and its direction
    /// made a unit vector and rounded to three decimals, so that no number
    /// prints longer than its digits need: an `f32` such as
    /// `-1.2345679e-7` would otherwise make one record longer than the 340
    /// bytes of plan v0.10.0 (D11). A direction of no length stays zero.
    /// Records are made only this way; a load keeps a record made here as
    /// it is and makes any other one again.
    pub fn new(kind: ArrowKind, pos: V3, dir: V3, holder: ArrowHolder) -> Self {
        Self {
            kind,
            pos: rounded(pos),
            dir: rounded(dir.normalize()),
            holder,
        }
    }

    /// Whether [`StuckArrow::new`] could have made this record: its numbers
    /// rounded, its direction a unit vector to three decimals.
    fn made(&self) -> bool {
        rounded(self.pos) == self.pos
            && rounded(self.dir) == self.dir
            && (self.dir.len() - 1.0).abs() <= UNIT_SLACK
    }

    /// Whether this record may stay in a save: a broadhead or blunt arrow
    /// with a direction of finite numbers, at a place of finite numbers no
    /// farther than [`STUCK_ARROW_REACH`] from the origin on any axis.
    /// Water and poison are used up at impact and a fire arrow when it has
    /// burnt out.
    pub fn stays(&self) -> bool {
        matches!(self.kind, ArrowKind::Broadhead | ArrowKind::Blunt)
            && self.dir != V3::ZERO
            && within(self.dir, f32::MAX)
            && within(self.pos, STUCK_ARROW_REACH)
    }
}

/// Farthest a stuck arrow may lie from the origin on any axis, in metres.
/// Rounding to the millimetre gives the same `f32` again only below
/// 8192.021 m, so a record farther out would change on every load; the
/// levels lie within a few hundred metres.
pub const STUCK_ARROW_REACH: f32 = 4096.0;

/// Whether every number of `v` lies within `limit` of zero; a number that
/// is not one never does.
fn within(v: V3, limit: f32) -> bool {
    v.to_array().iter().all(|n| n.abs() <= limit)
}

/// Most stuck arrows a save holds (plan v0.10.0, D10); a load keeps the
/// newest.
pub const MAX_STUCK_ARROWS: usize = 60;

/// Farthest the length of a direction that [`StuckArrow::new`] made may
/// lie from 1: rounding a unit vector to three decimals moves its length by
/// less than 0.001. Such a direction is not made a unit vector again, which
/// could move its last decimal and change a saved record on every load.
const UNIT_SLACK: f32 = 0.001;

/// The stuck arrows as a save with these `guards` holds them, in this
/// order: each record that [`StuckArrow::new`] did not make is made again;
/// then a record that does not stay ([`StuckArrow::stays`]) or is held by
/// a guard the save does not hold is dropped; then the newest
/// [`MAX_STUCK_ARROWS`] are kept. A damaged record is dropped alone, so it
/// never costs the save.
fn tidy(arrows: &mut Vec<StuckArrow>, guards: &[Guard]) {
    for a in arrows.iter_mut().filter(|a| !a.made()) {
        *a = StuckArrow::new(a.kind, a.pos, a.dir, a.holder);
    }
    let held = |a: &StuckArrow| match a.holder {
        ArrowHolder::World => true,
        ArrowHolder::Guard(id) => guards.iter().any(|g| g.id == id),
    };
    arrows.retain(|a| a.stays() && held(a));
    let extra = arrows.len().saturating_sub(MAX_STUCK_ARROWS);
    arrows.drain(..extra);
}

/// `v` rounded to three decimals.
fn rounded(v: V3) -> V3 {
    let r = |x: f32| (x * 1000.0).round() / 1000.0;
    V3::new(r(v.x), r(v.y), r(v.z))
}

/// One-off changes to the world that are not items.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldState {
    /// Ids of the doors standing open.
    pub open_doors: BTreeSet<String>,
    /// Indices of the straw targets already hit.
    pub targets_hit: BTreeSet<usize>,
    /// The player put out a torch.
    pub doused_by_player: bool,
    /// The training dummy has been knocked over.
    pub dummy_down: bool,
    /// The sneaking lesson was spoiled by an alert.
    pub lesson_spoiled: bool,
    /// The guard the player is carrying.
    pub carried: Option<GuardId>,
    /// The explored part of the map, encoded.
    pub explored_map: Option<String>,
    /// Every chest of the level as it is now, sorted by id. Empty in
    /// files from before chests: each chest stays as the level made it.
    pub chests: Vec<Chest>,
    /// Meat lying on the floor, half-chewed or not. Empty in files from
    /// before animals (the version 3 migration fills it in).
    pub meat: Vec<MeatPiece>,
    /// The animal kinds whose explanation the player has already seen.
    /// None in files from before animals (the version 3 migration fills it in).
    pub encounters: FirstEncounters,
    /// The shot arrows that stay where they hit, the oldest first. Empty in
    /// files from before stuck arrows (the version 4 migration fills it in).
    pub stuck_arrows: Vec<StuckArrow>,
}

impl WorldState {
    /// Reads the world flags of a version 1 save.
    ///
    /// # Errors
    /// [`SaveError::Invalid`] for an unknown flag or a flag with a bad number.
    pub fn from_v1_flags(flags: &[String]) -> Result<Self, SaveError> {
        let mut world = Self::default();
        for flag in flags {
            let bad_number = || SaveError::Invalid(format!("world flag {flag:?} has a bad number"));
            if let Some(id) = flag.strip_prefix("door:") {
                world.open_doors.insert(id.to_owned());
            } else if let Some(index) = flag.strip_prefix("target:") {
                world
                    .targets_hit
                    .insert(index.parse().map_err(|_| bad_number())?);
            } else if let Some(id) = flag.strip_prefix("carried:") {
                world.carried = Some(GuardId(id.parse().map_err(|_| bad_number())?));
            } else if let Some(map) = flag.strip_prefix("map:") {
                world.explored_map = Some(map.to_owned());
            } else {
                match flag.as_str() {
                    "doused" => world.doused_by_player = true,
                    "dummy:down" => world.dummy_down = true,
                    "spoiled" => world.lesson_spoiled = true,
                    _ => return Err(SaveError::Invalid(format!("unknown world flag {flag:?}"))),
                }
            }
        }
        Ok(world)
    }
}

/// Files written before saves named their mission came from the tutorial.
fn tutorial() -> MissionId {
    MissionId::Tutorial
}

/// Everything needed to resume a mission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveGame {
    /// Format version; see [`SAVE_VERSION`].
    pub version: u32,
    /// The mission this save belongs to. Missing in old files: the tutorial.
    #[serde(default = "tutorial")]
    pub mission_id: MissionId,
    /// The player.
    pub player: PlayerSave,
    /// Every guard with its memory and brain state.
    pub guards: Vec<Guard>,
    /// Every cat and dog with its mood and memory, sorted by id. Empty in
    /// files from before animals (the version 3 migration fills it in): each animal
    /// starts as the level made it.
    pub animals: Vec<Animal>,
    /// On/off state of each light.
    pub lights: Vec<(LightId, bool)>,
    /// Identifiers of world items already picked up.
    pub collected: Vec<String>,
    /// Mission progress.
    pub mission: MissionState,
    /// Tutorial progress.
    pub tutorial: TutorialProgress,
    /// World clock (seconds).
    pub time: f32,
    /// Open doors, hit targets, a carried body and the like.
    pub world: WorldState,
    /// The guards who hold an attack token, in the order they took it
    /// (D7 e). Loaded as written: the token function frees a token whose
    /// holder no longer fights in its first step.
    pub tokens: Vec<GuardId>,
    /// The player's block (D20).
    pub block: Block,
    /// Alarm calls shouted in the last step that the other guards hear in
    /// the next one, where each guard shouted from.
    pub alarm_calls: Vec<V3>,
}

/// Why a save with a number that is not finite (or too large) is refused.
pub const NOT_FINITE: &str = "a number is not finite or too large";

/// Why a save that would not load back as itself is not written. A number
/// that is not finite is the one known cause: JSON writes it as `null`.
pub const NO_ROUND_TRIP: &str = "the save would not load back";

/// True when every number in `value` stays finite as an `f32`, the
/// game's floats. A larger one would load as infinity; no integer field
/// of a save is that large either.
fn fits_f32(value: &Value) -> bool {
    match value {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the cast is the check: serde reads an f32 the same way"
        )]
        Value::Number(n) => (n.as_f64().unwrap_or(f64::INFINITY) as f32).is_finite(),
        Value::Array(items) => items.iter().all(fits_f32),
        Value::Object(fields) => fields.values().all(fits_f32),
        _ => true,
    }
}

/// Why a save could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// Not valid JSON (truncated or garbled file).
    Malformed(String),
    /// Valid JSON, but fields are missing or have the wrong type.
    Invalid(String),
    /// Written by an incompatible version.
    UnsupportedVersion {
        /// Version in the file.
        found: u32,
        /// Version this build reads.
        expected: u32,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "save file is damaged: {e}"),
            Self::Invalid(e) => write!(f, "save file content is invalid: {e}"),
            Self::UnsupportedVersion { found, expected } => write!(
                f,
                "save file version {found} is not supported (expected {expected})"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<serde_json::Error> for SaveError {
    fn from(e: serde_json::Error) -> Self {
        if e.is_data() {
            Self::Invalid(e.to_string())
        } else {
            Self::Malformed(e.to_string())
        }
    }
}

#[derive(Deserialize)]
struct VersionProbe {
    version: u32,
}

/// Turns a version 1 save into version 2 in place: the world flags become
/// a [`WorldState`]. The missing mission id defaults to the tutorial.
fn migrate_v1(value: &mut Value) -> Result<(), SaveError> {
    let Some(fields) = value.as_object_mut() else {
        return Err(SaveError::Invalid("a save is a JSON object".to_owned()));
    };
    let flags: Vec<String> = match fields.remove("world_flags") {
        Some(f) => serde_json::from_value(f)?,
        None => Vec::new(),
    };
    let world = WorldState::from_v1_flags(&flags)?;
    fields.insert("version".to_owned(), Value::from(2));
    fields.insert(
        "world".to_owned(),
        serde_json::to_value(world).expect("the world state is plain data"),
    );
    Ok(())
}

/// Turns a version 2 save into version 3 in place: chests were not saved
/// yet, so the list is empty and every chest starts as the level made it.
fn migrate_v2(value: &mut Value) -> Result<(), SaveError> {
    let Some(world) = value.get_mut("world").and_then(Value::as_object_mut) else {
        return Err(SaveError::Invalid(
            "missing field `world` (an object in a version 2 save)".to_owned(),
        ));
    };
    world.insert("chests".to_owned(), Value::Array(Vec::new()));
    value["version"] = Value::from(3);
    Ok(())
}

/// Turns a version 3 save into version 4 in place: animals, meat and
/// first encounters were not saved yet, so they start empty.
fn migrate_v3(value: &mut Value) -> Result<(), SaveError> {
    let Some(world) = value.get_mut("world").and_then(Value::as_object_mut) else {
        return Err(SaveError::Invalid(
            "missing field `world` (an object in a version 3 save)".to_owned(),
        ));
    };
    world.insert("meat".to_owned(), Value::Array(Vec::new()));
    world.insert(
        "encounters".to_owned(),
        serde_json::to_value(FirstEncounters::default()).expect("two flags are plain data"),
    );
    value["animals"] = Value::Array(Vec::new());
    value["version"] = Value::from(4);
    Ok(())
}

/// Turns a version 4 save into version 5 in place: each guard's count of
/// wounds becomes [`POINTS_PER_OLD_WOUND`] points per wound (at most 255),
/// and the world has no stuck arrows yet. A guard that is not an object,
/// or has no count, is left for the reader to refuse.
fn migrate_v4(value: &mut Value) -> Result<(), SaveError> {
    let Some(world) = value.get_mut("world").and_then(Value::as_object_mut) else {
        return Err(SaveError::Invalid(
            "missing field `world` (an object in a version 4 save)".to_owned(),
        ));
    };
    world.insert("stuck_arrows".to_owned(), Value::Array(Vec::new()));
    let guards = value.get_mut("guards").and_then(Value::as_array_mut);
    for guard in guards
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
    {
        if let Some(wounds) = guard.remove("wounds") {
            let wounds: u8 = serde_json::from_value(wounds)?;
            let points = wounds.saturating_mul(POINTS_PER_OLD_WOUND);
            guard.insert("points".to_owned(), Value::from(points));
        }
    }
    value["version"] = Value::from(5);
    Ok(())
}

/// Turns a version 5 save into version 6 in place: no guard fights or
/// keeps away, no hunt's clock runs and no give-up mark is held, no
/// token is held, the block is down and no alarm call is pending. A guard
/// who hunts (alerted, pursuing or searching) has shouted in his hunt,
/// since version 5 did not tell the guard who shouted from one called by a
/// colleague: so a load in mid-hunt adds no alarm (D21). A guard that is
/// not an object is left for the reader to refuse.
fn migrate_v5(value: &mut Value) {
    let guards = value.get_mut("guards").and_then(Value::as_array_mut);
    for guard in guards
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
    {
        let hunting = guard
            .get("state")
            .and_then(|s| AwarenessState::deserialize(s).ok())
            .is_some_and(AwarenessState::is_alert);
        guard.insert("fight".to_owned(), Value::Null);
        guard.insert("shouted".to_owned(), Value::from(hunting));
        guard.insert(
            "away".to_owned(),
            serde_json::to_value(KeepAway::default()).expect("keep away is plain data"),
        );
    }
    value["tokens"] = Value::Array(Vec::new());
    value["block"] = serde_json::to_value(Block::default()).expect("the block is plain data");
    value["alarm_calls"] = Value::Array(Vec::new());
    value["version"] = Value::from(SAVE_VERSION);
}

impl SaveGame {
    /// A save of the current [`SAVE_VERSION`] with an untouched world.
    #[allow(clippy::too_many_arguments)] // one argument per saved part
    pub fn new(
        mission_id: MissionId,
        player: PlayerSave,
        guards: Vec<Guard>,
        lights: Vec<(LightId, bool)>,
        collected: Vec<String>,
        mission: MissionState,
        tutorial: TutorialProgress,
        time: f32,
    ) -> Self {
        Self {
            version: SAVE_VERSION,
            mission_id,
            player,
            guards,
            lights,
            collected,
            mission,
            tutorial,
            time,
            world: WorldState::default(),
            animals: Vec::new(),
            tokens: Vec::new(),
            block: Block::default(),
            alarm_calls: Vec::new(),
        }
    }

    /// The same save with these animals.
    #[must_use]
    pub fn with_animals(mut self, animals: Vec<Animal>) -> Self {
        self.animals = animals;
        self
    }

    /// The same save with this world state.
    #[must_use]
    pub fn with_world(mut self, world: WorldState) -> Self {
        self.world = world;
        self
    }

    /// Serialises to pretty-printed UTF-8 JSON, and checks that the text
    /// loads back as this very save. The stuck arrows are written as a load
    /// keeps them: a record that [`StuckArrow::new`] could not have made is
    /// made again with it (one it made stays as it is), a record that does
    /// not stay or whose guard the save does not hold is left out, and only
    /// the newest [`MAX_STUCK_ARROWS`] are written.
    ///
    /// # Errors
    /// [`SaveError::UnsupportedVersion`] for a save of another version, and
    /// [`SaveError::Invalid`] with [`NO_ROUND_TRIP`] when it would not load
    /// back as this very save: for example a number that is not finite is
    /// written as `null`, which is refused on load or, in an optional field,
    /// read back as nothing. Every number this writes fits an `f32`, so
    /// [`NOT_FINITE`] is left to [`SaveGame::from_json`].
    ///
    /// # Panics
    /// Never in practice: every field is plain data with string map keys.
    pub fn to_json(&self) -> Result<String, SaveError> {
        let mut save = self.clone();
        tidy(&mut save.world.stuck_arrows, &save.guards);
        let text = serde_json::to_string_pretty(&save).expect("save data is always serialisable");
        match Self::from_json(&text) {
            Ok(back) if back == save => Ok(text),
            Err(e @ SaveError::UnsupportedVersion { .. }) => Err(e),
            _ => Err(SaveError::Invalid(NO_ROUND_TRIP.to_string())),
        }
    }

    /// Parses a save, checking the version before the content and
    /// migrating version 1 to 5 files. Health, equipment in hand, chest
    /// lids and a living guard's wound points outside their limits are
    /// repaired; the stuck arrows are kept as [`SaveGame::to_json`] writes
    /// them.
    ///
    /// # Errors
    /// [`SaveError::Malformed`] for broken JSON, [`SaveError::UnsupportedVersion`]
    /// for another version, and [`SaveError::Invalid`] for missing or
    /// mistyped fields, broken version 1 world flags and a version 2 file
    /// without a world object.
    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let mut value: Value = serde_json::from_str(text)?;
        let probe = VersionProbe::deserialize(&value)?;
        if !(1..=SAVE_VERSION).contains(&probe.version) {
            return Err(SaveError::UnsupportedVersion {
                found: probe.version,
                expected: SAVE_VERSION,
            });
        }
        if !fits_f32(&value) {
            return Err(SaveError::Invalid(NOT_FINITE.to_string()));
        }
        if probe.version == 1 {
            migrate_v1(&mut value)?;
        }
        if probe.version <= 2 {
            migrate_v2(&mut value)?;
        }
        if probe.version <= 3 {
            migrate_v3(&mut value)?;
        }
        if probe.version <= 4 {
            migrate_v4(&mut value)?;
        }
        if probe.version <= 5 {
            migrate_v5(&mut value);
        }
        let mut save: Self = serde_json::from_value(value)?;
        save.repair();
        Ok(save)
    }

    /// Brings values that only a hand-edited or damaged file can hold back
    /// to what the rules allow: health, the equipment in hand, the lids of
    /// the chests, the points of a guard who is not dead (at most one less
    /// than [`LETHAL_POINTS`]: the game kills a guard who reaches them) and
    /// the stuck arrows (kind, direction, place, holder, rounding and
    /// number). A save the game wrote stays as it is.
    fn repair(&mut self) {
        self.player.health.repair();
        self.player.inventory.repair();
        for chest in &mut self.world.chests {
            chest.repair();
        }
        for guard in &mut self.guards {
            if guard.state != AwarenessState::Dead {
                guard.points = guard.points.min(LETHAL_POINTS - 1);
            }
        }
        tidy(&mut self.world.stuck_arrows, &self.guards);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_v0_5_1_quicksaves_round_trip() {
        let fixtures = [
            (
                MissionId::Tutorial,
                include_str!("../tests/fixtures/save-0.5.1/quicksave-tutorial.json"),
            ),
            (
                MissionId::Mansion,
                include_str!("../tests/fixtures/save-0.5.1/quicksave-mansion.json"),
            ),
            (
                MissionId::Warehouse,
                include_str!("../tests/fixtures/save-0.5.1/quicksave-warehouse.json"),
            ),
        ];
        for (mission, json) in fixtures {
            let save = SaveGame::from_json(json)
                .unwrap_or_else(|error| panic!("0.5.1 {mission:?} quicksave: {error}"));
            assert_eq!(save.mission_id, mission);
            assert_eq!(save.version, 6);
            assert_old_wounds_became_points(&save, json, mission);
            assert_eq!(SaveGame::from_json(&save.to_json().unwrap()), Ok(save));
        }
    }

    /// One 0.7.0 quicksave of each level, written by the code of tag
    /// v0.7.0 (see the fixture folder's README).
    const V0_7_0_TUTORIAL: &str =
        include_str!("../tests/fixtures/save-0.7.0/quicksave-tutorial.json");
    const V0_7_0_MANSION: &str =
        include_str!("../tests/fixtures/save-0.7.0/quicksave-mansion.json");
    const V0_7_0_WAREHOUSE: &str =
        include_str!("../tests/fixtures/save-0.7.0/quicksave-warehouse.json");

    /// One 0.8.0 quicksave of each level, written by the code of tag
    /// v0.8.0 (see the fixture folder's README).
    const V0_8_0_TUTORIAL: &str =
        include_str!("../tests/fixtures/save-0.8.0/quicksave-tutorial.json");
    const V0_8_0_MANSION: &str =
        include_str!("../tests/fixtures/save-0.8.0/quicksave-mansion.json");
    const V0_8_0_WAREHOUSE: &str =
        include_str!("../tests/fixtures/save-0.8.0/quicksave-warehouse.json");

    /// Quicksaves of the yard and of the mansion written by 0.10.0 and
    /// 0.11.0 (see the README of each fixture folder).
    const V0_10_0: [(MissionId, &str); 2] = [
        (
            MissionId::Tutorial,
            include_str!("../tests/fixtures/save-0.10.0/quicksave-tutorial.json"),
        ),
        (
            MissionId::Mansion,
            include_str!("../tests/fixtures/save-0.10.0/quicksave-mansion.json"),
        ),
    ];
    const V0_11_0: [(MissionId, &str); 3] = [
        (
            MissionId::Tutorial,
            include_str!("../tests/fixtures/save-0.11.0/quicksave-tutorial.json"),
        ),
        (
            MissionId::Mansion,
            include_str!("../tests/fixtures/save-0.11.0/quicksave-mansion.json"),
        ),
        (
            MissionId::Mansion,
            include_str!("../tests/fixtures/save-0.11.0/quicksave-mansion-fallen.json"),
        ),
    ];

    /// Each file as a save, which saves and loads back equal.
    fn loaded<const N: usize>(files: [(MissionId, &str); N]) -> [SaveGame; N] {
        files.map(|(mission, json)| {
            let save =
                SaveGame::from_json(json).unwrap_or_else(|error| panic!("{mission:?}: {error}"));
            assert_eq!(save.mission_id, mission);
            assert_eq!(save.version, SAVE_VERSION);
            assert_eq!(
                SaveGame::from_json(&save.to_json().unwrap()).as_ref(),
                Ok(&save)
            );
            save
        })
    }

    #[test]
    fn published_v0_10_0_quicksaves_load_with_no_fight_under_way() {
        for (_, json) in V0_10_0 {
            let value: Value = serde_json::from_str(json).unwrap();
            assert_eq!(value["version"], 5);
        }
        let [yard, mansion] = loaded(V0_10_0);
        // The shot arrows of version 5 stay in the straw targets.
        assert_eq!(yard.world.stuck_arrows.len(), 2);
        // Gustav hunts on with the wounds of two slashes on mail. He has
        // shouted in this hunt, but fights only from his next approach on.
        let gustav = &mansion.guards[0];
        assert_eq!(gustav.state, AwarenessState::Pursuit);
        assert_eq!(gustav.points, 2 * crate::ai::MAIL_SLASH_POINTS);
        assert!(gustav.shouted);
        for save in [&yard, &mansion] {
            assert!(save.guards.iter().all(|g| g.fight.is_none()));
            assert_eq!(save.tokens, Vec::new());
            assert_eq!(save.block, Block::default());
        }
    }

    #[test]
    fn published_v0_11_0_quicksaves_keep_the_fight() {
        use crate::ai::FightPhase;
        for (_, json) in V0_11_0 {
            // The file as it stands is the save: nothing is migrated.
            let value: Value = serde_json::from_str(json).unwrap();
            assert_eq!(value["version"], 6);
        }
        let [yard, strike, fallen] = loaded(V0_11_0);
        assert_eq!(yard.world.stuck_arrows.len(), 2);
        // Gustav in the middle of his strike, against a raised block.
        let gustav = &strike.guards[0];
        assert_eq!(gustav.state, AwarenessState::Pursuit);
        assert_eq!(gustav.points, 2 * crate::ai::MAIL_SLASH_POINTS);
        assert_eq!(gustav.fight.map(|f| f.phase), Some(FightPhase::Strike));
        assert_eq!(strike.tokens, vec![gustav.id]);
        assert!(strike.block.raised);
        // Fallen, he fights no more and gives the token back.
        let gustav = &fallen.guards[0];
        assert_eq!(gustav.state, AwarenessState::Dead);
        assert_eq!(gustav.fight, None);
        assert_eq!(fallen.tokens, Vec::new());
        assert_eq!(fallen.block, Block::default());
    }

    fn chest<'a>(save: &'a SaveGame, id: &str) -> &'a Chest {
        save.world.chests.iter().find(|c| c.id == id).unwrap()
    }

    fn lights_out(save: &SaveGame) -> Vec<LightId> {
        save.lights
            .iter()
            .filter(|(_, lit)| !lit)
            .map(|(id, _)| *id)
            .collect()
    }

    fn knocked_out(save: &SaveGame) -> Vec<GuardId> {
        save.guards
            .iter()
            .filter(|g| g.state == AwarenessState::Unconscious)
            .map(|g| g.id)
            .collect()
    }

    fn loot_names(save: &SaveGame) -> Vec<&str> {
        save.player
            .inventory
            .loot
            .iter()
            .map(|l| l.name.as_str())
            .collect()
    }

    #[test]
    fn published_v0_7_0_quicksaves_round_trip() {
        round_trip("0.7.0", [V0_7_0_TUTORIAL, V0_7_0_MANSION, V0_7_0_WAREHOUSE]);
    }

    #[test]
    fn published_v0_8_0_quicksaves_round_trip() {
        round_trip("0.8.0", [V0_8_0_TUTORIAL, V0_8_0_MANSION, V0_8_0_WAREHOUSE]);
    }

    /// `save`, loaded from the version 4 file `json`, is that file as
    /// written with these edits: each guard's old wounds become three
    /// points each, the world holds no stuck arrow, no guard fights, a
    /// guard who hunts has shouted in his hunt, no token is held, the block
    /// is down, no call is pending, and the version is 6.
    /// The expected save is read from the edited text without migration or
    /// repair, so nothing else may change on the way.
    fn assert_old_wounds_became_points(save: &SaveGame, json: &str, mission: MissionId) {
        let mut value: Value = serde_json::from_str(json).unwrap();
        assert_eq!(value["version"], 4, "{mission:?}");
        let guards = value["guards"].as_array_mut().unwrap();
        assert!(!guards.is_empty(), "{mission:?}: a level with guards");
        for guard in guards {
            let guard = guard.as_object_mut().unwrap();
            let wounds = guard.remove("wounds").unwrap().as_u64().unwrap();
            guard.insert("points".to_owned(), (wounds * 3).into());
            let state: AwarenessState = serde_json::from_value(guard["state"].clone()).unwrap();
            guard.insert("fight".to_owned(), Value::Null);
            guard.insert("shouted".to_owned(), state.is_alert().into());
            guard.insert(
                "away".to_owned(),
                serde_json::to_value(KeepAway::default()).unwrap(),
            );
        }
        value["world"]["stuck_arrows"] = Value::Array(Vec::new());
        value["tokens"] = Value::Array(Vec::new());
        value["block"] = serde_json::to_value(Block::default()).unwrap();
        value["alarm_calls"] = Value::Array(Vec::new());
        value["version"] = 6.into();
        let want: SaveGame = serde_json::from_value(value).unwrap();
        assert_eq!(*save, want, "{mission:?}");
    }

    /// The quicksaves of the yard, the mansion and the warehouse that
    /// `release` wrote (version 4) load as version 6 with every old wound
    /// as three points and no fight under way, and save and load back equal.
    fn round_trip(release: &str, [yard, mansion, warehouse]: [&str; 3]) {
        let fixtures = [
            (MissionId::Tutorial, yard),
            (MissionId::Mansion, mansion),
            (MissionId::Warehouse, warehouse),
        ];
        for (mission, json) in fixtures {
            let loaded = SaveGame::from_json(json);
            assert_eq!(
                loaded.as_ref().err(),
                None,
                "{release} {mission:?} quicksave"
            );
            let save = loaded.unwrap();
            assert_eq!(save.mission_id, mission);
            assert_eq!(save.version, 6);
            assert_old_wounds_became_points(&save, json, mission);
            // Saved again, it loads back as itself.
            let again = save.to_json().unwrap();
            assert_eq!(SaveGame::from_json(&again), Ok(save), "{mission:?}");
        }
    }

    #[test]
    fn published_v0_7_0_quicksaves_keep_what_was_done() {
        keep_what_was_done([V0_7_0_TUTORIAL, V0_7_0_MANSION, V0_7_0_WAREHOUSE]);
    }

    #[test]
    fn published_v0_8_0_quicksaves_keep_what_was_done() {
        keep_what_was_done([V0_8_0_TUTORIAL, V0_8_0_MANSION, V0_8_0_WAREHOUSE]);
    }

    /// Checks the state that the fixture makers of 0.7.0 and 0.8.0 play
    /// to (each fixture folder's README) in the yard, mansion and
    /// warehouse quicksaves.
    fn keep_what_was_done([yard, mansion, warehouse]: [&str; 3]) {
        // The yard: Benedikt's chest emptied, the shed door open, the
        // candle pinched, both targets hit, Gerald off his first post.
        let yard = SaveGame::from_json(yard).unwrap();
        assert_eq!(chest(&yard, "shed_chest").state, ChestState::Open);
        assert_eq!(chest(&yard, "shed_chest").contents, Vec::<ItemKind>::new());
        assert_eq!(yard.world.open_doors, BTreeSet::from(["shed".to_owned()]));
        assert!(yard.world.doused_by_player);
        assert_eq!(lights_out(&yard), vec![LightId(10)]);
        assert_eq!(yard.world.targets_hit, BTreeSet::from([1, 2]));
        assert_eq!(
            loot_names(&yard),
            vec!["Benedikt's Rainy-Day Coins", "the coin purse"]
        );
        assert!(yard.player.inventory.bow);
        assert_eq!(yard.guards[0].id, GuardId(1));
        assert!((yard.guards[0].pos - yard.guards[0].patrol[0]).len() > 5.0);
        // The mansion: the strongbox open with the ring taken, its key
        // carried, the desk candle out, Henrike knocked out.
        let mansion = SaveGame::from_json(mansion).unwrap();
        let strongbox = chest(&mansion, "study_strongbox");
        assert_eq!(strongbox.state, ChestState::Open);
        assert_eq!(strongbox.contents.len(), 1);
        assert_eq!(
            mansion.player.inventory.keys,
            vec![KeyId("strongbox_key".to_owned())]
        );
        assert_eq!(
            loot_names(&mansion),
            vec![
                "Silver Reliquary Box",
                "Gilded Inkwell",
                "Petty Cash Purse",
                "Signet Ring of Albrecht Fuchs"
            ]
        );
        assert_eq!(lights_out(&mansion), vec![LightId(7)]);
        assert_eq!(knocked_out(&mansion), vec![GuardId(2)]);
        assert_eq!(mansion.mission.knockouts, 1);
        assert!(mansion.world.encounters.met_cat);
        // The warehouse: the toll chest open with the tolls taken, the
        // office candle out, Pieter knocked out, the dog met.
        let warehouse = SaveGame::from_json(warehouse).unwrap();
        let toll = chest(&warehouse, "toll_chest");
        assert_eq!(toll.state, ChestState::Open);
        assert_eq!(toll.contents.len(), 1);
        assert_eq!(
            loot_names(&warehouse),
            vec!["Harbour Toll Seal", "Brass Astrolabe", "Harbour Tolls"]
        );
        assert_eq!(lights_out(&warehouse), vec![LightId(6)]);
        assert_eq!(knocked_out(&warehouse), vec![GuardId(5)]);
        assert_eq!(warehouse.mission.knockouts, 1);
        assert!(warehouse.world.encounters.met_dog);
    }

    use crate::ai::fight::openings::{Hurt, Lock};
    use crate::ai::{AwarenessState, GuardId, HitZone, hit_by_arrow};
    use crate::ai::{Fight, FightPhase};
    use crate::animal::{AnimalId, AnimalKind, AnimalState, CatState, DogState};
    use crate::chest::{ChestState, OpenStyle};
    use crate::health::{DamageCause, InjuryLevel};
    use crate::inventory::{ArrowKind, FoodKind, ItemKind, KeyId};
    use crate::mission::{Objective, TutorialEvent};
    use std::collections::BTreeSet;

    fn sample() -> SaveGame {
        let mut health = Health::default();
        health.damage(30.0, DamageCause::Fall);
        let mut inventory = Inventory::new();
        inventory.add(ItemKind::Bow).unwrap();
        inventory.add_arrows(ArrowKind::Water, 3);
        inventory.add(ItemKind::Food(FoodKind::Cheese)).unwrap();
        inventory
            .add(ItemKind::Loot {
                name: "Kaufmanns Siegelring 💍 — ein Erbstück".to_owned(),
                value: 140,
            })
            .unwrap();
        inventory.select(3).unwrap();
        let mut g1 = Guard::new(
            GuardId(1),
            V3::new(3.0, 0.0, 4.0),
            vec![V3::ZERO, V3::new(5.0, 0.0, 0.0)],
            11,
        );
        hit_by_arrow(
            &mut g1,
            ArrowKind::Poison,
            HitZone::Body,
            1.0,
            V3::ZERO,
            crate::ai::Sight::default(),
        );
        let mut g2 = Guard::new(GuardId(2), V3::ZERO, Vec::new(), 12);
        g2.state = AwarenessState::Unconscious;
        let mut mission = MissionState::new(
            vec![Objective::new(
                "ledger",
                "Stiehl das Hauptbuch. 帳簿を盗め。",
                false,
            )],
            300,
        );
        mission.add_loot(140);
        mission.record_knockout();
        let mut tutorial = TutorialProgress::new();
        tutorial.advance_if(TutorialEvent::Moved);
        SaveGame::new(
            MissionId::Mansion,
            PlayerSave {
                pos: V3::new(1.0, 0.0, -2.5),
                yaw: 1.25,
                pitch: -0.1,
                health,
                inventory,
                stance: Stance::Crouched,
            },
            vec![g1, g2],
            vec![(LightId(1), true), (LightId(2), false)],
            vec!["purse_1".to_owned(), "café_spoon_☕".to_owned()],
            mission,
            tutorial,
            42.5,
        )
        .with_world(world())
        .with_animals(animals())
    }

    /// A cat that has just hissed and a dog that gave up on some meat.
    fn animals() -> Vec<Animal> {
        let mut cat = Animal::cat(
            AnimalId(1),
            "Herzogin Schnurr 🐈",
            V3::new(2.0, 0.0, 3.0),
            7,
        );
        cat.state = AnimalState::Cat(CatState::Hissing);
        cat.agitation = 0.75;
        cat.wait_timer = 1.25;
        let mut dog = Animal::dog(AnimalId(2), "Brutus", V3::new(-4.0, 0.0, 1.0), 8);
        dog.state = AnimalState::Dog(DogState::Friendly);
        dog.ignored_meat.push(V3::new(9.0, 2.0, 1.0));
        vec![cat, dog]
    }

    fn world() -> WorldState {
        WorldState {
            open_doors: BTreeSet::from(["shed".to_owned(), "tür_süd 🚪".to_owned()]),
            targets_hit: BTreeSet::from([0, 2]),
            doused_by_player: true,
            dummy_down: true,
            lesson_spoiled: false,
            carried: Some(GuardId(2)),
            explored_map: Some("0f3a".to_owned()),
            chests: chests(),
            meat: vec![MeatPiece {
                pos: V3::new(-3.5, 0.0, 1.0),
                remaining: 2.5,
            }],
            encounters: FirstEncounters {
                met_cat: true,
                met_dog: false,
            },
            stuck_arrows: stuck_arrows(),
        }
    }

    /// A broadhead in a guard and a blunt arrow lying in the world.
    fn stuck_arrows() -> Vec<StuckArrow> {
        vec![
            StuckArrow::new(
                ArrowKind::Broadhead,
                V3::new(0.1, 1.2, -0.05),
                V3::new(0.0, 0.0, -1.0),
                ArrowHolder::Guard(GuardId(1)),
            ),
            StuckArrow::new(
                ArrowKind::Blunt,
                V3::new(-2.5, 0.02, 7.25),
                V3::new(1.0, 0.0, 0.0),
                ArrowHolder::World,
            ),
        ]
    }

    /// The world of a file from before stuck arrows were saved.
    fn before_stuck_arrows(world: WorldState) -> WorldState {
        WorldState {
            stuck_arrows: Vec::new(),
            ..world
        }
    }

    /// The world of a file from before animals were saved.
    fn before_animals(world: WorldState) -> WorldState {
        before_stuck_arrows(WorldState {
            meat: Vec::new(),
            encounters: FirstEncounters::default(),
            ..world
        })
    }

    /// One chest half open, one locked and untouched.
    fn chests() -> Vec<Chest> {
        let mut lid = Chest::new(
            "linen_chest",
            vec![ItemKind::Loot {
                name: "Nachtmütze 🧢".to_owned(),
                value: 15,
            }],
            0.8,
        );
        lid.state = ChestState::Opening {
            progress: 0.5,
            style: Some(OpenStyle::Slow),
        };
        let locked = Chest::new("study_strongbox", Vec::new(), 1.3).locked("strongbox_key");
        vec![lid, locked]
    }

    /// The world of a file from before chests were saved.
    fn world_without_chests() -> WorldState {
        before_animals(WorldState {
            chests: Vec::new(),
            ..world()
        })
    }

    /// The sample as a version 1 file: no mission id, world as flags.
    fn v1_value(flags: &[&str]) -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.insert("version".to_owned(), 1.into());
        obj.remove("mission_id");
        obj.remove("world");
        obj.remove("animals");
        obj.insert("world_flags".to_owned(), flags.to_vec().into());
        with_old_wounds(&mut value);
        value
    }

    /// Writes each guard's points of a sample value as old wounds, as a
    /// file before version 5 has them (the sample's guards have none).
    fn with_old_wounds(value: &mut Value) {
        for guard in value["guards"].as_array_mut().unwrap() {
            let guard = guard.as_object_mut().unwrap();
            let points = guard.remove("points").unwrap().as_u64().unwrap();
            guard.insert("wounds".to_owned(), (points / 3).into());
        }
    }

    #[test]
    fn numbers_that_are_not_finite_are_not_saved() {
        // Each would be written as `null`: refused on load, or (in an
        // optional field) silently read back as nothing.
        let refused = Err(SaveError::Invalid(NO_ROUND_TRIP.to_string()));
        let mut lost = sample();
        lost.guards[0].pos.x = f32::NAN;
        assert_eq!(lost.to_json(), refused);
        let mut hidden = sample();
        hidden.guards[0].poison_timer = Some(f32::INFINITY);
        assert_eq!(hidden.to_json(), refused);
        let mut late = sample();
        late.time = f32::NEG_INFINITY;
        assert_eq!(late.to_json(), refused);
        assert!(sample().to_json().is_ok());
    }

    #[test]
    fn a_save_that_would_not_load_back_says_so() {
        // An older version is written as it is but loads back migrated.
        let mut old = sample();
        old.version = 3;
        assert_eq!(
            old.to_json(),
            Err(SaveError::Invalid(
                "the save would not load back".to_string()
            ))
        );
        // A number too large for the game is named only when it is read.
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["time"] = serde_json::json!(1e39);
        assert_eq!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(
                "a number is not finite or too large".to_string()
            ))
        );
    }

    #[test]
    fn a_number_too_large_for_the_game_is_refused_on_load() {
        // `1e39` would load as infinity and then be saved as `null`.
        for big in [1e39, -1e39] {
            let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
            value["time"] = serde_json::json!(big);
            assert_eq!(
                SaveGame::from_json(&value.to_string()),
                Err(SaveError::Invalid(NOT_FINITE.to_string()))
            );
        }
        // The largest finite numbers still load.
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["time"] = serde_json::json!(f32::MAX);
        assert_eq!(
            SaveGame::from_json(&value.to_string()).unwrap().time,
            f32::MAX
        );
    }

    #[test]
    fn an_unknown_save_version_is_reported_before_an_oversize_number() {
        assert_eq!(
            SaveGame::from_json(r#"{"version":7,"time":1e39}"#),
            Err(SaveError::UnsupportedVersion {
                found: 7,
                expected: 6
            })
        );
    }

    /// The sample as a version 5 file: no fight, no hunt shout, no tokens,
    /// no block and no pending calls.
    fn v5_value() -> Value {
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["version"] = 5.into();
        for field in ["tokens", "block", "alarm_calls"] {
            value.as_object_mut().unwrap().remove(field);
        }
        for guard in value["guards"].as_array_mut().unwrap() {
            let guard = guard.as_object_mut().unwrap();
            guard.remove("fight");
            guard.remove("shouted");
            guard.remove("away");
        }
        value
    }

    #[test]
    fn a_version_5_save_loads_with_no_fight_under_way() {
        use AwarenessState as S;
        let all = [
            S::Routine,
            S::Suspicious,
            S::Investigating,
            S::Alerted,
            S::Pursuit,
            S::Searching,
            S::Guarded,
            S::Unconscious,
            S::Dead,
        ];
        for state in all {
            let mut value = v5_value();
            value["guards"][0]["state"] = serde_json::to_value(state).unwrap();
            let old = SaveGame::from_json(&value.to_string())
                .unwrap_or_else(|e| panic!("{state:?}: {e}"));
            assert_eq!(old.version, 6);
            assert_eq!(old.guards[0].state, state);
            assert_eq!(old.guards[0].fight, None);
            // A guard who hunts shouted when he was alerted: a version 5
            // save in mid-hunt adds no alarm.
            assert_eq!(old.guards[0].shouted, state.is_alert(), "{state:?}");
            // Nobody keeps away, no hunt's clock runs and no mark is held.
            assert_eq!(old.guards[0].away, KeepAway::default());
            assert_eq!(old.tokens, Vec::new());
            assert_eq!(old.block, Block::default());
            assert_eq!(old.alarm_calls, Vec::new());
            assert_eq!(SaveGame::from_json(&old.to_json().unwrap()), Ok(old));
        }
        // Apart from the new fields it is the version 5 file as written.
        let old = SaveGame::from_json(&v5_value().to_string()).unwrap();
        assert_eq!(old, sample());
    }

    #[test]
    fn a_save_in_the_middle_of_a_fight_round_trips() {
        let mut save = sample();
        for (phase, elapsed) in [
            (FightPhase::Approach, 120_000),
            (FightPhase::StandOff, 450_001),
            (FightPhase::WindUp, 299_999),
            (FightPhase::Strike, 140_000),
            (FightPhase::Recovery, 799_999),
            (FightPhase::Stagger, 1),
        ] {
            save.guards[0].state = AwarenessState::Pursuit;
            save.guards[0].shouted = true;
            save.guards[0].fight = Some(Fight {
                phase,
                elapsed,
                pause: 612_345,
                out_of_reach: 333_333,
                unseen: 1_234_567,
                hurt: Hurt {
                    flinch: 123_456,
                    stagger_owed: true,
                    lock: Lock::StrikeAfterNext,
                },
            });
            save.tokens = vec![GuardId(1)];
            save.block = Block {
                raised: true,
                age: 120_000,
                broken: false,
                no_regen: 1_500_000,
            };
            save.alarm_calls = vec![V3::new(1.5, 1.62, -7.25)];
            let back = SaveGame::from_json(&save.to_json().unwrap());
            assert_eq!(back, Ok(save.clone()), "{phase:?}");
        }
    }

    #[test]
    fn a_save_in_the_middle_of_keep_away_round_trips() {
        // Each timer of keep away part way: the second without a cell, the
        // 2 s unseen at his point, the clock of the hunt and the give-up mark.
        let mut save = sample();
        for away in [
            KeepAway {
                cut_off: 500_001,
                ..KeepAway::default()
            },
            KeepAway {
                point: Some(V3::new(-3.25, 1.62, 7.5)),
                unseen: 1_234_567,
                clock: Some(6_543_210),
                lost_said: true,
                ..KeepAway::default()
            },
            KeepAway {
                clock: Some(19_999_999),
                lost_said: true,
                ..KeepAway::default()
            },
            KeepAway {
                mark: Some(4_321_000),
                ..KeepAway::default()
            },
        ] {
            save.guards[0].state = AwarenessState::Pursuit;
            save.guards[0].shouted = true;
            save.guards[0].away = away;
            let back = SaveGame::from_json(&save.to_json().unwrap());
            assert_eq!(back, Ok(save.clone()), "{away:?}");
        }
    }

    #[test]
    fn version_6_saves_whose_token_holder_no_longer_fights_load_as_written() {
        // Guard 2 of the sample lies knocked out; guard 9 is not in the save.
        for (holder, state, carried) in [
            (GuardId(2), AwarenessState::Unconscious, None),
            (GuardId(2), AwarenessState::Dead, None),
            (GuardId(2), AwarenessState::Unconscious, Some(GuardId(2))),
            (GuardId(9), AwarenessState::Unconscious, None),
        ] {
            let mut save = sample();
            save.guards[1].state = state;
            save.world.carried = carried;
            save.tokens = vec![holder];
            let back = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
            assert_eq!(back.tokens, vec![holder]);
            assert_eq!(back, save);
        }
    }

    #[test]
    fn round_trip_preserves_everything() {
        let save = sample();
        assert_eq!(save.version, SAVE_VERSION);
        let json = save.to_json().unwrap();
        assert!(json.contains("💍"));
        let back = SaveGame::from_json(&json).unwrap();
        assert_eq!(back, save);
    }

    #[test]
    fn world_state_round_trips_and_starts_empty() {
        let save = sample();
        assert_eq!(save.mission_id, MissionId::Mansion);
        let back = SaveGame::from_json(&save.to_json().unwrap()).unwrap();
        assert_eq!(back.world, world());
        assert_eq!(back.mission_id, MissionId::Mansion);
        let fresh = SaveGame::new(
            MissionId::Tutorial,
            save.player.clone(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            save.mission.clone(),
            save.tutorial,
            0.0,
        );
        assert_eq!(fresh.world, WorldState::default());
        assert_eq!(fresh.world.carried, None);
        assert_eq!(fresh.world.explored_map, None);
    }

    #[test]
    fn version_1_files_are_migrated() {
        let flags = [
            "door:shed",
            "door:tür_süd 🚪",
            "target:2",
            "target:0",
            "doused",
            "dummy:down",
            "carried:2",
            "map:0f3a",
        ];
        let old = SaveGame::from_json(&v1_value(&flags).to_string()).unwrap();
        assert_eq!(old.version, SAVE_VERSION);
        // Old files did not say which mission they were from: the tutorial.
        assert_eq!(old.mission_id, MissionId::Tutorial);
        assert_eq!(old.world, world_without_chests());
        assert_eq!(
            SaveGame {
                mission_id: MissionId::Mansion,
                ..old
            },
            sample()
                .with_world(world_without_chests())
                .with_animals(Vec::new())
        );
        let spoiled = SaveGame::from_json(&v1_value(&["spoiled"]).to_string()).unwrap();
        assert_eq!(
            spoiled.world,
            WorldState {
                lesson_spoiled: true,
                ..WorldState::default()
            }
        );
        // A door id may itself hold a colon.
        let colon = SaveGame::from_json(&v1_value(&["door:a:b"]).to_string()).unwrap();
        assert_eq!(colon.world.open_doors, BTreeSet::from(["a:b".to_owned()]));
        // Even older files had no flags at all.
        let mut bare = v1_value(&[]);
        bare.as_object_mut().unwrap().remove("world_flags");
        let bare = SaveGame::from_json(&bare.to_string()).unwrap();
        assert_eq!(bare.world, WorldState::default());
    }

    #[test]
    fn version_2_files_get_an_empty_chest_list() {
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["version"] = 2.into();
        for field in ["chests", "meat", "encounters", "stuck_arrows"] {
            value["world"].as_object_mut().unwrap().remove(field);
        }
        value.as_object_mut().unwrap().remove("animals");
        with_old_wounds(&mut value);
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.version, 6);
        assert_eq!(old.world, world_without_chests());
        assert_eq!(
            old,
            sample()
                .with_world(world_without_chests())
                .with_animals(Vec::new())
        );
        // A version 2 file whose world is missing or not an object.
        for world in [None, Some(serde_json::json!(["door:shed"]))] {
            let mut value: serde_json::Value =
                serde_json::from_str(&sample().to_json().unwrap()).unwrap();
            value["version"] = 2.into();
            match world {
                Some(w) => value["world"] = w,
                None => {
                    value.as_object_mut().unwrap().remove("world");
                }
            }
            assert_eq!(
                SaveGame::from_json(&value.to_string()),
                Err(SaveError::Invalid(
                    "missing field `world` (an object in a version 2 save)".to_owned()
                ))
            );
        }
    }

    #[test]
    fn version_3_files_start_without_animals_meat_or_encounters() {
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["version"] = 3.into();
        value["world"].as_object_mut().unwrap().remove("meat");
        value["world"].as_object_mut().unwrap().remove("encounters");
        value["world"]
            .as_object_mut()
            .unwrap()
            .remove("stuck_arrows");
        value.as_object_mut().unwrap().remove("animals");
        with_old_wounds(&mut value);
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.version, 6);
        assert_eq!(old.animals, Vec::new());
        assert_eq!(old.world, before_animals(world()));
        assert_eq!(
            old,
            sample()
                .with_world(before_animals(world()))
                .with_animals(Vec::new())
        );
        // A version 3 file whose world is missing or not an object.
        for world in [None, Some(serde_json::json!(42))] {
            let mut value: serde_json::Value =
                serde_json::from_str(&sample().to_json().unwrap()).unwrap();
            value["version"] = 3.into();
            match world {
                Some(w) => value["world"] = w,
                None => {
                    value.as_object_mut().unwrap().remove("world");
                }
            }
            assert_eq!(
                SaveGame::from_json(&value.to_string()),
                Err(SaveError::Invalid(
                    "missing field `world` (an object in a version 3 save)".to_owned()
                ))
            );
        }
    }

    /// The sample as a version 4 file with these old wounds, one per guard.
    fn v4_value(wounds: [u64; 2]) -> Value {
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["version"] = 4.into();
        value["world"]
            .as_object_mut()
            .unwrap()
            .remove("stuck_arrows");
        with_old_wounds(&mut value);
        for (guard, w) in value["guards"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(wounds)
        {
            guard["wounds"] = w.into();
        }
        value
    }

    #[test]
    fn a_version_4_save_loads_with_old_wounds_as_points() {
        // A guard wounded once while alert (0.9.0 and before), and one
        // with a wound count no build wrote: it saturates at 255, and a
        // guard on his feet keeps one point less than kills him.
        let mut value = v4_value([1, 200]);
        value["guards"][1]["state"] = "Pursuit".into();
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.version, 6);
        assert_eq!(old.guards[0].points, 3);
        assert_eq!(old.guards[1].points, 5);
        assert_eq!(old.guards[1].state, AwarenessState::Pursuit);
        assert_eq!(old.world, before_stuck_arrows(world()));
        let mut want = sample().with_world(before_stuck_arrows(world()));
        want.guards[0].points = 3;
        want.guards[1].points = 5;
        want.guards[1].state = AwarenessState::Pursuit;
        // A guard in pursuit has shouted in his hunt (version 6, D21).
        want.guards[1].shouted = true;
        assert_eq!(old, want);
        // It saves as version 6 and loads back as itself.
        assert_eq!(SaveGame::from_json(&old.to_json().unwrap()), Ok(old));
        // A dead guard keeps all 255.
        let mut value = v4_value([1, 200]);
        value["guards"][1]["state"] = "Dead".into();
        let dead = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(dead.guards[1].points, u8::MAX);
        // Unwounded guards keep no points.
        let calm = SaveGame::from_json(&v4_value([0, 0]).to_string()).unwrap();
        assert_eq!(
            calm.guards.iter().map(|g| g.points).collect::<Vec<_>>(),
            [0, 0]
        );
    }

    #[test]
    fn a_damaged_version_4_file_is_refused() {
        let refused = |edit: &dyn Fn(&mut Value)| {
            let mut value = v4_value([1, 0]);
            edit(&mut value);
            SaveGame::from_json(&value.to_string())
        };
        // No world object.
        for world in [None, Some(serde_json::json!("door:shed"))] {
            assert_eq!(
                refused(&|v| match &world {
                    Some(w) => v["world"] = w.clone(),
                    None => {
                        v.as_object_mut().unwrap().remove("world");
                    }
                }),
                Err(SaveError::Invalid(
                    "missing field `world` (an object in a version 4 save)".to_owned()
                ))
            );
        }
        // A wound count that is not a small whole number.
        for bad in [
            serde_json::json!("one"),
            serde_json::json!(-1),
            serde_json::json!(256),
        ] {
            let err = refused(&|v| v["guards"][0]["wounds"] = bad.clone()).unwrap_err();
            assert!(matches!(err, SaveError::Invalid(_)), "{bad}: {err}");
        }
        // A guard without a wound count, a guard that is no object and no
        // guard list are damaged as serde finds them.
        let err = refused(&|v| {
            v["guards"][0].as_object_mut().unwrap().remove("wounds");
        });
        assert_eq!(
            err,
            Err(SaveError::Invalid("missing field `points`".to_owned()))
        );
        let err = refused(&|v| v["guards"][0] = 7.into()).unwrap_err();
        assert!(matches!(err, SaveError::Invalid(_)), "{err}");
        let err = refused(&|v| {
            v.as_object_mut().unwrap().remove("guards");
        });
        assert_eq!(
            err,
            Err(SaveError::Invalid("missing field `guards`".to_owned()))
        );
    }

    #[test]
    fn stuck_arrows_round_trip_and_a_version_5_file_needs_them() {
        let back = SaveGame::from_json(&sample().to_json().unwrap()).unwrap();
        assert_eq!(back.world.stuck_arrows, stuck_arrows());
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["world"]
            .as_object_mut()
            .unwrap()
            .remove("stuck_arrows");
        assert_eq!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(
                "missing field `stuck_arrows`".to_owned()
            ))
        );
    }

    #[test]
    fn a_stuck_arrow_of_another_kind_is_dropped_as_damaged() {
        for kind in [ArrowKind::Water, ArrowKind::Fire, ArrowKind::Poison] {
            let mut damaged = sample();
            damaged.world.stuck_arrows.insert(
                1,
                StuckArrow {
                    kind,
                    ..stuck_arrows()[0]
                },
            );
            let text = serde_json::to_string(&damaged).unwrap();
            let save = SaveGame::from_json(&text).unwrap();
            assert_eq!(save.world.stuck_arrows, stuck_arrows(), "{kind:?}");
            // A save that holds one is written without it.
            let written = SaveGame::from_json(&damaged.to_json().unwrap()).unwrap();
            assert_eq!(written, sample(), "{kind:?}");
        }
    }

    #[test]
    fn a_stuck_arrow_keeps_its_place_in_millimetres_and_its_direction_in_three_decimals() {
        let arrow = StuckArrow::new(
            ArrowKind::Blunt,
            V3::new(-12.345_678, 1.234_567_9e-7, 0.000_5),
            V3::new(-0.707_106_77, 0.707_106_77, -1.234_567_9e-7),
            ArrowHolder::World,
        );
        assert_eq!(arrow.kind, ArrowKind::Blunt);
        assert_eq!(arrow.holder, ArrowHolder::World);
        assert_eq!(arrow.pos, V3::new(-12.346, 0.0, 0.001));
        assert_eq!(arrow.dir, V3::new(-0.707, 0.707, 0.0));
        let text = serde_json::to_string(&arrow).unwrap();
        assert_eq!(
            text,
            r#"{"kind":"Blunt","pos":{"x":-12.346,"y":0.0,"z":0.001},"dir":{"x":-0.707,"y":0.707,"z":-0.0},"holder":"World"}"#
        );
    }

    #[test]
    fn one_stuck_arrow_record_adds_at_most_340_bytes() {
        // Numbers that an f32 prints longest (nine digits, a sign and an
        // exponent) and others that keep their digits after rounding, a
        // guard with the longest id, and a record that is not the first in
        // its list (it adds a comma too).
        let worst = [
            (
                V3::new(-1.234_567_9e-6, -1.234_567_9e-7, -1.234_567_9e-8),
                V3::new(-1.234_567_9e-6, -1.234_567_9e-7, -1.234_567_9e-8),
            ),
            (
                V3::new(-1_234.567_9, -123.456_79, -98.765_434),
                V3::new(-0.577_350_3, -0.577_350_3, -0.577_350_3),
            ),
        ];
        for (pos, dir) in worst {
            let arrow = StuckArrow::new(
                ArrowKind::Broadhead,
                pos,
                dir,
                ArrowHolder::Guard(GuardId(u32::MAX)),
            );
            let size = |n: usize| {
                let mut save = sample();
                save.guards
                    .push(Guard::new(GuardId(u32::MAX), V3::ZERO, Vec::new(), 13));
                save.world.stuck_arrows = vec![arrow; n];
                let text = save.to_json().unwrap();
                // Every record is written: none is dropped as damaged.
                let back = SaveGame::from_json(&text).unwrap();
                assert_eq!(back.world.stuck_arrows.len(), n);
                text.len()
            };
            let first = size(1) - size(0);
            let next = size(2) - size(1);
            let sixty = size(60) - size(0);
            println!("one record: {first} bytes, the next {next}, sixty {sixty}");
            assert!(first <= 340 && next <= 340, "{first} and {next} bytes");
            // Sixty of them stay within the 20 KiB of plan v0.10.0 (D10).
            assert!(sixty <= 20 * 1024, "{sixty}");
        }
    }

    #[test]
    fn a_save_with_a_sword_bark_pending_round_trips() {
        // A guard cut just before the save says his sword line after the
        // load (D9).
        let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["guards"][0]["pending_bark"] = serde_json::json!({"Cut": 2});
        let save = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(save.guards[0].pending_bark, Some(crate::ai::Bark::Cut(2)));
        let text = save.to_json().unwrap();
        assert!(text.contains("\"Cut\": 2"), "{text}");
        assert_eq!(SaveGame::from_json(&text), Ok(save));
    }

    #[test]
    fn a_version_4_save_with_a_hurt_bark_pending_loads() {
        // `Hurt` keeps its name and shape, so a hurt line that waited in a
        // version 4 save is still said (D9).
        let mut value = v4_value([1, 0]);
        value["guards"][0]["pending_bark"] = serde_json::json!({"Hurt": 1});
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.guards[0].pending_bark, Some(crate::ai::Bark::Hurt(1)));
        assert_eq!(SaveGame::from_json(&old.to_json().unwrap()), Ok(old));
    }

    #[test]
    fn a_guard_on_his_feet_never_loads_with_points_that_kill_him() {
        // Hand-edited: each guard of the sample in turn at 6 and at 255
        // points. One who stands or lies knocked out keeps five; a dead one
        // keeps them all.
        for (state, points, kept) in [
            (AwarenessState::Routine, 6, 5),
            (AwarenessState::Pursuit, 255, 5),
            (AwarenessState::Unconscious, 6, 5),
            (AwarenessState::Dead, 6, 6),
            (AwarenessState::Dead, 255, 255),
            (AwarenessState::Alerted, 5, 5),
            (AwarenessState::Alerted, 0, 0),
        ] {
            let mut value: Value = serde_json::from_str(&sample().to_json().unwrap()).unwrap();
            value["guards"][1]["state"] = serde_json::to_value(state).unwrap();
            value["guards"][1]["points"] = points.into();
            let save = SaveGame::from_json(&value.to_string()).unwrap();
            assert_eq!(save.guards[1].points, kept, "{state:?} {points}");
            assert_eq!(save.guards[1].state, state);
        }
    }

    /// A record as a hand-edited or damaged file can hold it: the numbers
    /// as they are, not made through `StuckArrow::new`.
    fn raw_arrow(kind: ArrowKind, pos: V3, dir: V3) -> StuckArrow {
        StuckArrow {
            kind,
            pos,
            dir,
            holder: ArrowHolder::World,
        }
    }

    #[test]
    fn stuck_arrows_load_as_the_newest_sixty_in_millimetres_with_unit_directions() {
        // 64 records, the oldest first: each place a little off the
        // millimetre, each direction three times too long; the second a
        // water arrow, the third without a direction and the 41st with one
        // too short to have a way (made again, it is none: the drop must
        // come after the remake).
        let raw: Vec<StuckArrow> = (0..64_u8)
            .map(|i| {
                let kind = match i {
                    1 => ArrowKind::Water,
                    _ if i % 2 == 0 => ArrowKind::Broadhead,
                    _ => ArrowKind::Blunt,
                };
                let dir = match i {
                    2 => V3::ZERO,
                    40 => V3::new(1.0e-7, 0.0, 0.0),
                    _ => V3::new(0.0, -1.8, 2.4),
                };
                raw_arrow(kind, V3::new(f32::from(i) + 0.123_456, 1.0, -0.000_4), dir)
            })
            .collect();
        let mut damaged = sample();
        damaged.world.stuck_arrows = raw.clone();
        let text = serde_json::to_string_pretty(&damaged).unwrap();
        let save = SaveGame::from_json(&text).unwrap();
        // Four dropped (water, no direction, a direction too short, the
        // oldest that is left), the last 60 kept in their order.
        let arrows = &save.world.stuck_arrows;
        assert_eq!(arrows.len(), MAX_STUCK_ARROWS);
        assert_eq!(MAX_STUCK_ARROWS, 60);
        assert_eq!(arrows[0].pos, V3::new(3.123, 1.0, 0.0));
        assert_eq!(arrows[59].pos, V3::new(63.123, 1.0, 0.0));
        let kept: Vec<StuckArrow> = raw[3..]
            .iter()
            .filter(|a| a.dir != V3::new(1.0e-7, 0.0, 0.0))
            .copied()
            .collect();
        assert_eq!(kept.len(), MAX_STUCK_ARROWS);
        for (got, was) in arrows.iter().zip(&kept) {
            assert_eq!(got.kind, was.kind);
            assert_eq!(got.holder, was.holder);
            assert_eq!(got.dir, V3::new(0.0, -0.6, 0.8));
            assert_eq!(
                *got,
                StuckArrow::new(was.kind, was.pos, was.dir, was.holder)
            );
        }
        // Sixty records that need no change load as they are.
        let mut fine = sample();
        fine.world.stuck_arrows = save.world.stuck_arrows.clone();
        let text = serde_json::to_string_pretty(&fine).unwrap();
        assert_eq!(SaveGame::from_json(&text), Ok(fine));
    }

    #[test]
    fn a_stuck_arrow_is_made_with_a_unit_direction_or_none() {
        // A direction that is not a unit vector is made one; a direction
        // of no length stays none, and such a record does not stay.
        let long = StuckArrow::new(
            ArrowKind::Broadhead,
            V3::ZERO,
            V3::new(0.0, 0.0, -5.0),
            ArrowHolder::World,
        );
        assert_eq!(long.dir, V3::new(0.0, 0.0, -1.0));
        let short = StuckArrow::new(
            ArrowKind::Broadhead,
            V3::ZERO,
            V3::new(0.003, 0.004, 0.0),
            ArrowHolder::World,
        );
        assert_eq!(short.dir, V3::new(0.6, 0.8, 0.0));
        let none = StuckArrow::new(ArrowKind::Blunt, V3::ZERO, V3::ZERO, ArrowHolder::World);
        assert_eq!(none.dir, V3::ZERO);
        assert!(long.stays() && short.stays());
        assert!(!none.stays());
        // A unit vector that rounding left a little short or long keeps
        // its rounded numbers.
        let rounded = V3::new(0.577, 0.577, 0.577);
        let kept = StuckArrow::new(ArrowKind::Blunt, V3::ZERO, rounded, ArrowHolder::World);
        assert_eq!(kept.dir, rounded);
        // Kinds that never stay.
        for kind in [ArrowKind::Water, ArrowKind::Fire, ArrowKind::Poison] {
            assert!(!StuckArrow { kind, ..long }.stays(), "{kind:?}");
        }
    }

    #[test]
    fn a_stuck_arrow_made_by_the_game_loads_unchanged() {
        // What a load does to a record the game made must change nothing,
        // or the save would not load back as itself.
        let mut rng = crate::rng::SplitMix64::new(73);
        let mut v = || {
            V3::new(
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
            )
        };
        let made: Vec<StuckArrow> = (0..20_000)
            .map(|_| {
                StuckArrow::new(
                    ArrowKind::Broadhead,
                    v().scale(80.0),
                    v(),
                    ArrowHolder::World,
                )
            })
            .collect();
        for a in &made {
            assert!(a.made(), "{a:?}");
            assert!((a.dir.len() - 1.0).abs() < 0.001, "{a:?}");
        }
        let mut loaded = made.clone();
        loaded.truncate(MAX_STUCK_ARROWS);
        let first = loaded.clone();
        tidy(&mut loaded, &[]);
        assert_eq!(loaded, first);
        for chunk in made.chunks(MAX_STUCK_ARROWS) {
            let mut loaded = chunk.to_vec();
            tidy(&mut loaded, &[]);
            assert_eq!(loaded, chunk);
        }
        // A record no build made is made again.
        let raw = raw_arrow(ArrowKind::Blunt, V3::ZERO, V3::new(0.6, 0.8, 0.1));
        assert!(!raw.made());
        assert!(
            !raw_arrow(
                ArrowKind::Blunt,
                V3::new(0.0004, 0.0, 0.0),
                V3::new(1.0, 0.0, 0.0)
            )
            .made()
        );
        assert!(!raw_arrow(ArrowKind::Blunt, V3::ZERO, V3::new(0.6004, 0.8, 0.0)).made());
        assert!(raw_arrow(ArrowKind::Blunt, V3::ZERO, V3::new(0.6, 0.8, 0.0)).made());
    }

    #[test]
    fn a_save_writes_only_the_stuck_arrows_a_load_would_keep() {
        // Sixty-one records of the game and one water arrow among them: the
        // save is written without the water arrow and the oldest, and loads
        // back as written.
        let mut busy = sample();
        busy.world.stuck_arrows = (0..61_u8)
            .map(|i| {
                StuckArrow::new(
                    ArrowKind::Blunt,
                    V3::new(f32::from(i), 0.0, 0.0),
                    V3::new(1.0, 0.0, 0.0),
                    ArrowHolder::World,
                )
            })
            .collect();
        busy.world.stuck_arrows.insert(
            30,
            StuckArrow {
                kind: ArrowKind::Water,
                ..busy.world.stuck_arrows[0]
            },
        );
        let text = busy.to_json().unwrap();
        let back = SaveGame::from_json(&text).unwrap();
        let mut want = busy.world.stuck_arrows.clone();
        want.remove(30);
        want.remove(0);
        assert_eq!(back.world.stuck_arrows, want);
        assert_eq!(back.world.stuck_arrows.len(), 60);
        assert_eq!(back.to_json(), Ok(text));
        // A save with nothing to drop writes its list unchanged.
        let back = SaveGame::from_json(&sample().to_json().unwrap()).unwrap();
        assert_eq!(back, sample());
    }

    /// A record of the game whose place is `pos` and direction `dir`, as
    /// `StuckArrow::new` makes it; it lies in the world.
    fn arrow_at(pos: V3, dir: V3) -> StuckArrow {
        StuckArrow::new(ArrowKind::Broadhead, pos, dir, ArrowHolder::World)
    }

    #[test]
    fn a_stuck_arrow_far_away_or_not_a_number_is_dropped() {
        // More than 4096 m from the origin on an axis, or not a number: the
        // record is dropped on load and before writing, and the rest of the
        // save is kept. Rounding to the millimetre gives the same number
        // again only below 8192.021 m.
        let east = V3::new(1.0, 0.0, 0.0);
        let edge = [
            arrow_at(V3::new(4096.0, -4096.0, 4096.0), east),
            arrow_at(V3::new(-4096.0, 4096.0, -4096.0), east),
        ];
        let far = [
            raw_arrow(ArrowKind::Broadhead, V3::new(1.0e36, 0.0, 0.0), east),
            raw_arrow(ArrowKind::Broadhead, V3::new(0.0, 8244.025, 0.0), east),
            raw_arrow(ArrowKind::Blunt, V3::new(0.0, 0.0, -4096.001), east),
            raw_arrow(ArrowKind::Blunt, V3::new(4096.001, 0.0, 0.0), east),
        ];
        // From a file: only numbers that fit an f32 can be read at all.
        let mut damaged = sample();
        damaged.world.stuck_arrows = far.iter().chain(&edge).copied().collect();
        let text = serde_json::to_string_pretty(&damaged).unwrap();
        let save = SaveGame::from_json(&text).unwrap();
        assert_eq!(save.world.stuck_arrows, edge);
        assert_eq!(
            save.to_json().map(|t| SaveGame::from_json(&t)),
            Ok(Ok(save))
        );
        // From the game: numbers that a file cannot hold, too.
        let nan = [
            raw_arrow(ArrowKind::Broadhead, V3::new(f32::NAN, 1.0, 1.0), east),
            raw_arrow(
                ArrowKind::Broadhead,
                V3::new(1.0, 1.0, 1.0),
                V3::new(0.0, f32::NAN, 1.0),
            ),
            raw_arrow(ArrowKind::Blunt, V3::new(f32::INFINITY, 1.0, 1.0), east),
            raw_arrow(
                ArrowKind::Blunt,
                V3::new(1.0, 1.0, 1.0),
                V3::new(0.0, 0.0, f32::NEG_INFINITY),
            ),
            arrow_at(V3::new(1.0e36, 0.0, 0.0), east),
            arrow_at(V3::new(0.0, 0.0, -8244.025), east),
        ];
        let mut game = sample();
        game.world.stuck_arrows = nan.iter().chain(&far).chain(&edge).copied().collect();
        let written = SaveGame::from_json(&game.to_json().unwrap()).unwrap();
        assert_eq!(written.world.stuck_arrows, edge);
        assert_eq!(
            written,
            sample().with_world(WorldState {
                stuck_arrows: edge.to_vec(),
                ..world()
            })
        );
    }

    #[test]
    fn a_stuck_arrow_in_a_guard_who_is_not_in_the_save_is_dropped() {
        // Sixty-one records: one in a guard the save does not hold. It is
        // dropped before the oldest would be, on load and before writing,
        // so the other sixty stay.
        let east = V3::new(1.0, 0.0, 0.0);
        let mut lost = sample();
        lost.world.stuck_arrows = (0..61_u8)
            .map(|i| {
                let holder = match i {
                    20 => ArrowHolder::Guard(GuardId(9999)),
                    _ if i % 2 == 0 => ArrowHolder::Guard(GuardId(2)),
                    _ => ArrowHolder::World,
                };
                StuckArrow::new(
                    ArrowKind::Broadhead,
                    V3::new(f32::from(i), 0.0, 0.0),
                    east,
                    holder,
                )
            })
            .collect();
        let mut want = lost.world.stuck_arrows.clone();
        want.remove(20);
        let text = serde_json::to_string_pretty(&lost).unwrap();
        let loaded = SaveGame::from_json(&text).unwrap();
        assert_eq!(loaded.world.stuck_arrows, want);
        let written = SaveGame::from_json(&lost.to_json().unwrap()).unwrap();
        assert_eq!(written, loaded);
        assert_eq!(written.world.stuck_arrows.len(), 60);
    }

    /// A number for the sweep: one of the awkward ones, or a plain one in
    /// the level or in a direction.
    fn awkward(rng: &mut crate::rng::SplitMix64) -> f32 {
        const ODD: [f32; 18] = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            f32::MIN,
            1.0e36,
            -8244.025,
            8192.021,
            4096.0,
            -4096.0,
            4096.001,
            0.0,
            -0.0,
            1.0e-7,
            -1.0e-7,
            f32::MIN_POSITIVE,
            1.0e-45,
            0.000_5,
        ];
        match rng.below(4) {
            0 => ODD[rng.below(18) as usize],
            1 => rng.range_f32(-5000.0, 5000.0),
            _ => rng.range_f32(-1.0, 1.0),
        }
    }

    #[test]
    fn any_stuck_arrows_are_written_and_load_back_as_written() {
        // Whatever stuck arrows a save holds, it is written, and it loads
        // back as the very text that was written.
        let mut rng = crate::rng::SplitMix64::new(4096);
        let holders = [
            ArrowHolder::World,
            ArrowHolder::Guard(GuardId(1)),
            ArrowHolder::Guard(GuardId(2)),
            ArrowHolder::Guard(GuardId(3)),
            ArrowHolder::Guard(GuardId(u32::MAX)),
        ];
        let mut written = 0;
        for round in 0..2_000 {
            let count = rng.below(80) as usize;
            let arrows: Vec<StuckArrow> = (0..count)
                .map(|_| {
                    let mut v = || V3::new(awkward(&mut rng), awkward(&mut rng), awkward(&mut rng));
                    let (pos, dir) = (v(), v());
                    let kind = ArrowKind::ALL[rng.below(5) as usize];
                    let holder = holders[rng.below(5) as usize];
                    if rng.below(2) == 0 {
                        StuckArrow::new(kind, pos, dir, holder)
                    } else {
                        StuckArrow {
                            kind,
                            pos,
                            dir,
                            holder,
                        }
                    }
                })
                .collect();
            let mut save = sample();
            save.world.stuck_arrows = arrows;
            let text = save
                .to_json()
                .unwrap_or_else(|e| panic!("round {round}: {e}: {:?}", save.world.stuck_arrows));
            let back = SaveGame::from_json(&text).unwrap();
            assert_eq!(back.to_json().as_ref(), Ok(&text), "round {round}");
            let kept = &back.world.stuck_arrows;
            assert!(kept.len() <= MAX_STUCK_ARROWS, "round {round}");
            written += kept.len();
            assert!(
                kept.iter().all(|a| a.made() && a.stays()),
                "round {round}: {kept:?}"
            );
        }
        // The sweep writes records, not only empty lists: about one in ten
        // of the 79,000 it makes stays (seed 4096).
        assert_eq!(written, 8_060);
    }

    #[test]
    fn animals_meat_and_encounters_round_trip() {
        let back = SaveGame::from_json(&sample().to_json().unwrap()).unwrap();
        assert_eq!(back.animals, animals());
        assert_eq!(back.animals[0].name, "Herzogin Schnurr 🐈");
        assert_eq!(back.animals[0].state, AnimalState::Cat(CatState::Hissing));
        assert_eq!(back.world.meat.len(), 1);
        assert!((back.world.meat[0].remaining - 2.5).abs() < 1e-6);
        assert!(back.world.encounters.has_met(AnimalKind::Cat));
        assert!(!back.world.encounters.has_met(AnimalKind::Dog));
        // Only the migration fills them in for old files: a version 4 file
        // without one of them is damaged, like one without its chests.
        for (path, field) in [
            (None, "animals"),
            (Some("world"), "meat"),
            (Some("world"), "encounters"),
        ] {
            let mut value: serde_json::Value =
                serde_json::from_str(&sample().to_json().unwrap()).unwrap();
            let holder = match path {
                Some(p) => &mut value[p],
                None => &mut value,
            };
            holder.as_object_mut().unwrap().remove(field);
            assert_eq!(
                SaveGame::from_json(&value.to_string()),
                Err(SaveError::Invalid(format!("missing field `{field}`"))),
                "{field}"
            );
        }
    }

    #[test]
    fn chests_round_trip_in_the_world() {
        let back = SaveGame::from_json(&sample().to_json().unwrap()).unwrap();
        assert_eq!(back.world.chests, chests());
        assert!((back.world.chests[0].state.lid() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn broken_version_1_flags_are_refused() {
        for (flag, why) in [
            ("carried:abc", "world flag \"carried:abc\" has a bad number"),
            ("target:-1", "world flag \"target:-1\" has a bad number"),
            ("target:", "world flag \"target:\" has a bad number"),
            ("doused:yes", "unknown world flag \"doused:yes\""),
            ("dummy:up", "unknown world flag \"dummy:up\""),
            ("spoiled:", "unknown world flag \"spoiled:\""),
            ("ghost", "unknown world flag \"ghost\""),
        ] {
            assert_eq!(
                SaveGame::from_json(&v1_value(&[flag]).to_string()),
                Err(SaveError::Invalid(why.to_owned())),
                "{flag}"
            );
        }
        assert_eq!(
            SaveGame::from_json("[1]"),
            Err(SaveError::Invalid("a save is a JSON object".to_owned()))
        );
        let mut value = v1_value(&[]);
        value["world_flags"] = serde_json::Value::String("door:shed".to_owned());
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn corrupt_world_state_is_invalid() {
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["world"]["targets_hit"] = serde_json::json!(["two"]);
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("world");
        let err = SaveGame::from_json(&value.to_string()).unwrap_err();
        assert!(err.to_string().contains("missing field `world`"), "{err}");
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["mission_id"] = serde_json::Value::String("castle".to_owned());
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn malformed_json_is_rejected() {
        let json = sample().to_json().unwrap();
        // Cut by characters, not bytes: the save contains multi-byte text.
        let truncated: String = json.chars().take(json.chars().count() / 2).collect();
        assert!(matches!(
            SaveGame::from_json(&truncated),
            Err(SaveError::Malformed(_))
        ));
        assert!(matches!(
            SaveGame::from_json("not json at all"),
            Err(SaveError::Malformed(_))
        ));
        assert!(matches!(
            SaveGame::from_json(""),
            Err(SaveError::Malformed(_))
        ));
    }

    #[test]
    fn wrong_version_is_rejected_before_content() {
        let err = SaveGame::from_json(r#"{"version": 7}"#).unwrap_err();
        assert_eq!(
            err,
            SaveError::UnsupportedVersion {
                found: 7,
                expected: 6
            }
        );
        // A number beyond f32 does not hide the wrong version.
        assert_eq!(
            SaveGame::from_json(r#"{"version":7,"time":1e39}"#),
            Err(SaveError::UnsupportedVersion {
                found: 7,
                expected: 6
            })
        );
        let mut save = sample();
        save.version = 0;
        let version_0 = SaveError::UnsupportedVersion {
            found: 0,
            expected: 6,
        };
        assert_eq!(
            SaveGame::from_json(&serde_json::to_string(&save).unwrap()),
            Err(version_0.clone())
        );
        // Such a save is not written either.
        assert_eq!(save.to_json(), Err(version_0));
    }

    #[test]
    fn missing_or_mistyped_fields_are_invalid() {
        assert!(matches!(
            SaveGame::from_json("{}"),
            Err(SaveError::Invalid(_))
        ));
        assert!(matches!(
            SaveGame::from_json(r#"{"version": "one"}"#),
            Err(SaveError::Invalid(_))
        ));
        for version in [1, 2, 3, 4, 5] {
            let err = SaveGame::from_json(&format!(r#"{{"version": {version}}}"#)).unwrap_err();
            assert!(matches!(err, SaveError::Invalid(_)));
            assert!(err.to_string().contains("missing field"), "{err}");
        }
        let mut value: serde_json::Value =
            serde_json::from_str(&sample().to_json().unwrap()).unwrap();
        value["player"]["health"]["hp"] = serde_json::Value::String("lots".to_owned());
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    /// The sample save after `edit` changed its JSON by hand, loaded.
    fn loaded_after(edit: impl Fn(&mut serde_json::Value)) -> SaveGame {
        let mut value = serde_json::to_value(sample()).unwrap();
        edit(&mut value);
        SaveGame::from_json(&value.to_string()).unwrap()
    }

    #[test]
    fn a_damaged_inventory_drops_unowned_equipment_in_hand() {
        let save = loaded_after(|v| {
            v["player"]["inventory"]["bow"] = false.into();
        });
        assert_eq!(save.player.inventory.selected, None);
        assert_eq!(
            save.player.inventory.arrows,
            sample().player.inventory.arrows
        );
        assert_eq!(loaded_after(|_| {}), sample(), "a good save is unchanged");
    }

    #[test]
    fn damaged_health_is_brought_back_into_its_limits() {
        let health = |hp: f32, max: f32, stamina: f32| {
            loaded_after(|v| {
                let h = &mut v["player"]["health"];
                h["hp"] = hp.into();
                h["max"] = max.into();
                h["stamina"] = stamina.into();
            })
            .player
            .health
        };
        // The sample is bruised: its stamina cap is 0.9.
        assert_eq!(sample().player.health.injury, InjuryLevel::Bruised);
        for (hp, max, stamina, want) in [
            (150.0, 100.0, 0.5, (100.0, 100.0, 0.5)),
            (-5.0, 100.0, 7.0, (0.0, 100.0, 0.9)),
            (5.0, 0.0, -1.0, (5.0, 100.0, 0.0)),
            (5.0, -3.0, 0.9, (5.0, 100.0, 0.9)),
            (40.0, 50.0, 0.0, (40.0, 50.0, 0.0)),
        ] {
            let h = health(hp, max, stamina);
            assert_eq!((h.hp, h.max, h.stamina), want, "{hp} of {max}, {stamina}");
        }
    }

    #[test]
    fn a_damaged_chest_lid_stays_between_shut_and_open() {
        for (progress, want) in [(-2.0, 0.0), (0.25, 0.25), (7.5, 1.0)] {
            let mut damaged = sample();
            damaged.world.chests = vec![Chest {
                state: ChestState::Opening {
                    progress,
                    style: Some(OpenStyle::Slow),
                },
                ..Chest::new("lid", Vec::new(), 1.0)
            }];
            let text = serde_json::to_string(&damaged).unwrap();
            let save = SaveGame::from_json(&text).unwrap();
            assert_eq!(
                save.world.chests[0].state,
                ChestState::Opening {
                    progress: want,
                    style: Some(OpenStyle::Slow)
                },
                "{progress}"
            );
        }
    }

    #[test]
    fn error_messages() {
        assert_eq!(
            SaveError::Malformed("eof".to_owned()).to_string(),
            "save file is damaged: eof"
        );
        assert_eq!(
            SaveError::Invalid("missing field `player`".to_owned()).to_string(),
            "save file content is invalid: missing field `player`"
        );
        assert_eq!(
            SaveError::UnsupportedVersion {
                found: 9,
                expected: 1
            }
            .to_string(),
            "save file version 9 is not supported (expected 1)"
        );
    }
}
