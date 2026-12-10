// SPDX-License-Identifier: GPL-3.0-or-later
//! Save games as versioned JSON.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ai::Guard;
use crate::health::Health;
use crate::inventory::Inventory;
use crate::light::LightId;
use crate::math::V3;
use crate::mission::{MissionState, TutorialProgress};
use crate::stealth::Stance;

/// Format version written by this build. Older or newer files are refused.
pub const SAVE_VERSION: u32 = 1;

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

/// Everything needed to resume a mission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveGame {
    /// Format version; see [`SAVE_VERSION`].
    pub version: u32,
    /// The player.
    pub player: PlayerSave,
    /// Every guard with its memory and brain state.
    pub guards: Vec<Guard>,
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
    /// Named one-off changes to the world that are not items, for example
    /// an open door or a straw target that has been hit. Missing in older
    /// files of the same version, so it defaults to empty.
    #[serde(default)]
    pub world_flags: Vec<String>,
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

impl SaveGame {
    /// A save of the current [`SAVE_VERSION`].
    pub fn new(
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
            player,
            guards,
            lights,
            collected,
            mission,
            tutorial,
            time,
            world_flags: Vec::new(),
        }
    }

    /// The same save with these world flags.
    #[must_use]
    pub fn with_world_flags(mut self, flags: Vec<String>) -> Self {
        self.world_flags = flags;
        self
    }

    /// True when the save records `flag`.
    pub fn has_flag(&self, flag: &str) -> bool {
        self.world_flags.iter().any(|f| f == flag)
    }

    /// Serialises to pretty-printed UTF-8 JSON.
    ///
    /// # Panics
    /// Never in practice: every field is plain data with string map keys.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("save data is always serialisable")
    }

    /// Parses a save, checking the version before the content.
    ///
    /// # Errors
    /// [`SaveError::Malformed`] for broken JSON, [`SaveError::UnsupportedVersion`]
    /// for another version, and [`SaveError::Invalid`] for missing or
    /// mistyped fields.
    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let probe: VersionProbe = serde_json::from_str(text)?;
        if probe.version != SAVE_VERSION {
            return Err(SaveError::UnsupportedVersion {
                found: probe.version,
                expected: SAVE_VERSION,
            });
        }
        Ok(serde_json::from_str(text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AwarenessState, GuardId, hit_by_arrow};
    use crate::health::DamageCause;
    use crate::inventory::{ArrowKind, FoodKind, ItemKind};
    use crate::mission::{Objective, TutorialEvent};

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
    fn world_flags_round_trip_and_default_to_empty() {
        let save =
            sample().with_world_flags(vec!["door:shed:open".to_owned(), "target:2:hit".to_owned()]);
        assert!(save.has_flag("door:shed:open"));
        assert!(!save.has_flag("door:gate:open"));
        let back = SaveGame::from_json(&save.to_json()).unwrap();
        assert_eq!(back.world_flags, save.world_flags);
        // A file written before the field existed still loads.
        let mut value: serde_json::Value = serde_json::from_str(&sample().to_json()).unwrap();
        value.as_object_mut().unwrap().remove("world_flags");
        let old = SaveGame::from_json(&value.to_string()).unwrap();
        assert_eq!(old.world_flags, Vec::<String>::new());
        assert_eq!(old, sample());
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
        let err = SaveGame::from_json(r#"{"version": 2}"#).unwrap_err();
        assert_eq!(
            err,
            SaveError::UnsupportedVersion {
                found: 2,
                expected: 1
            }
        );
        let mut save = sample();
        save.version = 0;
        assert_eq!(
            SaveGame::from_json(&save.to_json()),
            Err(SaveError::UnsupportedVersion {
                found: 0,
                expected: 1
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
        let err = SaveGame::from_json(r#"{"version": 1}"#).unwrap_err();
        assert!(matches!(err, SaveError::Invalid(_)));
        assert!(err.to_string().contains("missing field"), "{err}");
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
