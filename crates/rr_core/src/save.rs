// SPDX-License-Identifier: GPL-3.0-or-later
//! Save games as versioned JSON.
//!
//! Version 2 stores the mission a save belongs to and the one-off changes
//! to the world as a typed [`WorldState`]. Version 3 adds the treasure
//! chests to the world. Version 4 adds the cats and dogs, the meat lying on
//! the floor and which animals the player has met. Version 1 files (the
//! tutorial only, with the world as prefixed strings) and version 2 and 3
//! files are migrated when read.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::{Guard, GuardId};
use crate::animal::{Animal, FirstEncounters, MeatPiece};
use crate::campaign::MissionId;
use crate::chest::Chest;
use crate::health::Health;
use crate::inventory::Inventory;
use crate::light::LightId;
use crate::math::V3;
use crate::mission::{MissionState, TutorialProgress};
use crate::stealth::Stance;

/// Format version written by this build. Version 1, 2 and 3 files are
/// migrated; other versions are refused.
pub const SAVE_VERSION: u32 = 4;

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
    value["version"] = Value::from(SAVE_VERSION);
    Ok(())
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

    /// Serialises to pretty-printed UTF-8 JSON.
    ///
    /// # Panics
    /// Never in practice: every field is plain data with string map keys.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("save data is always serialisable")
    }

    /// Parses a save, checking the version before the content and
    /// migrating version 1, 2 and 3 files.
    ///
    /// # Errors
    /// [`SaveError::Malformed`] for broken JSON, [`SaveError::UnsupportedVersion`]
    /// for another version, and [`SaveError::Invalid`] for missing or
    /// mistyped fields, broken version 1 world flags and a version 2 file
    /// without a world object.
    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let mut value: Value = serde_json::from_str(text)?;
        let probe = VersionProbe::deserialize(&value)?;
        match probe.version {
            1 => {
                migrate_v1(&mut value)?;
                migrate_v2(&mut value)?;
                migrate_v3(&mut value)?;
            }
            2 => {
                migrate_v2(&mut value)?;
                migrate_v3(&mut value)?;
            }
            3 => migrate_v3(&mut value)?,
            SAVE_VERSION => {}
            found => {
                return Err(SaveError::UnsupportedVersion {
                    found,
                    expected: SAVE_VERSION,
                });
            }
        }
        Ok(serde_json::from_value(value)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AwarenessState, GuardId, hit_by_arrow};
    use crate::animal::{AnimalId, AnimalKind, AnimalState, CatState, DogState};
    use crate::chest::{ChestState, OpenStyle};
    use crate::health::DamageCause;
    use crate::inventory::{ArrowKind, FoodKind, ItemKind};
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
        hit_by_arrow(&mut g1, ArrowKind::Poison, V3::ZERO);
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
        }
    }

    /// The world of a file from before animals were saved.
    fn before_animals(world: WorldState) -> WorldState {
        WorldState {
            meat: Vec::new(),
            encounters: FirstEncounters::default(),
            ..world
        }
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
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.insert("version".to_owned(), 1.into());
        obj.remove("mission_id");
        obj.remove("world");
        obj.remove("animals");
        obj.insert("world_flags".to_owned(), flags.to_vec().into());
        value
    }

    #[test]
    fn round_trip_preserves_everything() {
        let save = sample();
        assert_eq!(save.version, SAVE_VERSION);
        let json = save.to_json();
        assert!(json.contains("💍"));
        let back = SaveGame::from_json(&json).unwrap();
        assert_eq!(back, save);
    }

    #[test]
    fn world_state_round_trips_and_starts_empty() {
        let save = sample();
        assert_eq!(save.mission_id, MissionId::Mansion);
        let back = SaveGame::from_json(&save.to_json()).unwrap();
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
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value["version"] = 2.into();
        for field in ["chests", "meat", "encounters"] {
            value["world"].as_object_mut().unwrap().remove(field);
        }
        value.as_object_mut().unwrap().remove("animals");
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.version, 4);
        assert_eq!(old.world, world_without_chests());
        assert_eq!(
            old,
            sample()
                .with_world(world_without_chests())
                .with_animals(Vec::new())
        );
        // A version 2 file whose world is missing or not an object.
        for world in [None, Some(serde_json::json!(["door:shed"]))] {
            let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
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
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value["version"] = 3.into();
        value["world"].as_object_mut().unwrap().remove("meat");
        value["world"].as_object_mut().unwrap().remove("encounters");
        value.as_object_mut().unwrap().remove("animals");
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.version, 4);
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
            let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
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

    #[test]
    fn animals_meat_and_encounters_round_trip() {
        let back = SaveGame::from_json(&sample().to_json()).unwrap();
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
            let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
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
        let back = SaveGame::from_json(&sample().to_json()).unwrap();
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
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value["world"]["targets_hit"] = serde_json::json!(["two"]);
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value.as_object_mut().unwrap().remove("world");
        let err = SaveGame::from_json(&value.to_string()).unwrap_err();
        assert!(err.to_string().contains("missing field `world`"), "{err}");
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value["mission_id"] = serde_json::Value::String("castle".to_owned());
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
    }

    #[test]
    fn malformed_json_is_rejected() {
        let json = sample().to_json();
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
        let err = SaveGame::from_json(r#"{"version": 5}"#).unwrap_err();
        assert_eq!(
            err,
            SaveError::UnsupportedVersion {
                found: 5,
                expected: 4
            }
        );
        let mut save = sample();
        save.version = 0;
        assert_eq!(
            SaveGame::from_json(&save.to_json()),
            Err(SaveError::UnsupportedVersion {
                found: 0,
                expected: 4
            })
        );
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
        for version in [1, 2, 3, 4] {
            let err = SaveGame::from_json(&format!(r#"{{"version": {version}}}"#)).unwrap_err();
            assert!(matches!(err, SaveError::Invalid(_)));
            assert!(err.to_string().contains("missing field"), "{err}");
        }
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value["player"]["health"]["hp"] = serde_json::Value::String("lots".to_owned());
        assert!(matches!(
            SaveGame::from_json(&value.to_string()),
            Err(SaveError::Invalid(_))
        ));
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
