// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's campaign progress, kept between missions as versioned JSON.
//!
//! Rules:
//! - Missions unlock in campaign order. The tutorial is always unlocked.
//! - Completing a mission credits its reward once. Replaying a completed
//!   mission is allowed but credits nothing, so money cannot be farmed.
//! - Money only comes from [`mission_reward`], which ignores kills,
//!   knockouts and alarms (PRD-007).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::mission::{MissionState, mission_reward};

use super::{MissionId, Outcome, outcome};

/// Format version written by this build. Older or newer files are refused.
pub const PROFILE_VERSION: u32 = 1;

/// Campaign progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Format version; see [`PROFILE_VERSION`].
    pub version: u32,
    /// Completed missions, in campaign order.
    pub completed: Vec<MissionId>,
    /// Crowns earned and not yet spent.
    pub money: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a mission could not be recorded as completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionError {
    /// The previous mission is not completed yet.
    Locked(MissionId),
    /// A required objective is still open.
    Unfinished(MissionId),
}

impl fmt::Display for CompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Locked(id) => write!(f, "mission {id} is not unlocked yet"),
            Self::Unfinished(id) => write!(f, "mission {id} has open required objectives"),
        }
    }
}

impl std::error::Error for CompletionError {}

/// Why a profile could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// Not valid JSON (truncated or garbled file).
    Malformed(String),
    /// Valid JSON, but fields are missing, mistyped or unknown mission ids.
    Invalid(String),
    /// Written by an incompatible version.
    UnsupportedVersion {
        /// Version in the file.
        found: u32,
        /// Version this build reads.
        expected: u32,
    },
    /// The completed missions are not a prefix of the campaign order.
    OutOfOrder,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "profile is damaged: {e}"),
            Self::Invalid(e) => write!(f, "profile content is invalid: {e}"),
            Self::UnsupportedVersion { found, expected } => write!(
                f,
                "profile version {found} is not supported (expected {expected})"
            ),
            Self::OutOfOrder => f.write_str("profile lists completed missions out of order"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<serde_json::Error> for ProfileError {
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

impl Profile {
    /// A new campaign: nothing completed, no money.
    pub fn new() -> Self {
        Self {
            version: PROFILE_VERSION,
            completed: Vec::new(),
            money: 0,
        }
    }

    /// True when the mission was completed.
    pub fn is_completed(&self, id: MissionId) -> bool {
        self.completed.contains(&id)
    }

    /// True when the mission may be played: the first mission always, later
    /// ones once the previous mission is completed.
    pub fn unlocked(&self, id: MissionId) -> bool {
        id.previous().is_none_or(|prev| self.is_completed(prev))
    }

    /// The first mission not yet completed, or `None` when the campaign is done.
    pub fn next_mission(&self) -> Option<MissionId> {
        MissionId::ALL.into_iter().find(|&m| !self.is_completed(m))
    }

    /// Records a completed mission and credits `reward` crowns. Returns the
    /// crowns credited: `reward` the first time, 0 for a replay.
    ///
    /// # Errors
    /// [`CompletionError::Locked`] when the mission is not unlocked.
    pub fn record_completion(
        &mut self,
        id: MissionId,
        reward: u32,
    ) -> Result<u32, CompletionError> {
        if !self.unlocked(id) {
            return Err(CompletionError::Locked(id));
        }
        if self.is_completed(id) {
            return Ok(0);
        }
        self.completed.push(id);
        self.money = self.money.saturating_add(reward);
        Ok(reward)
    }

    /// Records a mission from its final state, paying [`mission_reward`].
    /// A partial success (loot target missed) still counts as completed.
    ///
    /// # Errors
    /// [`CompletionError::Unfinished`] while a required objective is open,
    /// [`CompletionError::Locked`] when the mission is not unlocked.
    pub fn finish_mission(
        &mut self,
        id: MissionId,
        state: &MissionState,
    ) -> Result<u32, CompletionError> {
        if outcome(state) == Outcome::Incomplete {
            return Err(CompletionError::Unfinished(id));
        }
        self.record_completion(id, mission_reward(state))
    }

    /// Serialises to pretty-printed UTF-8 JSON.
    ///
    /// # Panics
    /// Never in practice: every field is plain data.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("profile data is always serialisable")
    }

    /// Parses a profile, checking the version before the content and the
    /// mission order after it.
    ///
    /// # Errors
    /// [`ProfileError::Malformed`] for broken JSON,
    /// [`ProfileError::UnsupportedVersion`] for another version,
    /// [`ProfileError::Invalid`] for missing or mistyped fields, and
    /// [`ProfileError::OutOfOrder`] when the completed list skips, repeats
    /// or reorders missions.
    pub fn from_json(text: &str) -> Result<Self, ProfileError> {
        let probe: VersionProbe = serde_json::from_str(text)?;
        if probe.version != PROFILE_VERSION {
            return Err(ProfileError::UnsupportedVersion {
                found: probe.version,
                expected: PROFILE_VERSION,
            });
        }
        let profile: Self = serde_json::from_str(text)?;
        let in_order = MissionId::ALL
            .get(..profile.completed.len())
            .is_some_and(|prefix| prefix == profile.completed.as_slice());
        if in_order {
            Ok(profile)
        } else {
            Err(ProfileError::OutOfOrder)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::new_mission_state;

    fn finished(id: MissionId, loot: u32) -> MissionState {
        let mut state = new_mission_state(id);
        let required: Vec<String> = state
            .objectives
            .iter()
            .filter(|o| !o.optional)
            .map(|o| o.id.clone())
            .collect();
        for o in required {
            state.complete(&o);
        }
        state.add_loot(loot);
        state
    }

    #[test]
    fn new_profile_starts_at_the_tutorial() {
        let p = Profile::new();
        assert_eq!(p, Profile::default());
        assert_eq!(p.version, PROFILE_VERSION);
        assert_eq!(p.money, 0);
        assert_eq!(p.next_mission(), Some(MissionId::Tutorial));
        assert!(p.unlocked(MissionId::Tutorial));
        assert!(!p.unlocked(MissionId::Mansion));
        assert!(!p.unlocked(MissionId::Warehouse));
        assert!(!p.is_completed(MissionId::Tutorial));
    }

    #[test]
    fn missions_unlock_in_order() {
        let mut p = Profile::new();
        assert_eq!(
            p.record_completion(MissionId::Mansion, 500),
            Err(CompletionError::Locked(MissionId::Mansion))
        );
        assert_eq!(p.money, 0);
        assert_eq!(p.record_completion(MissionId::Tutorial, 20), Ok(20));
        assert_eq!(p.next_mission(), Some(MissionId::Mansion));
        assert!(p.unlocked(MissionId::Mansion));
        assert!(!p.unlocked(MissionId::Warehouse));
        assert_eq!(p.record_completion(MissionId::Mansion, 450), Ok(450));
        assert_eq!(p.next_mission(), Some(MissionId::Warehouse));
        assert_eq!(p.record_completion(MissionId::Warehouse, 400), Ok(400));
        assert_eq!(p.next_mission(), None);
        assert_eq!(
            p.completed,
            vec![
                MissionId::Tutorial,
                MissionId::Mansion,
                MissionId::Warehouse
            ]
        );
        assert_eq!(p.money, 870);
    }

    #[test]
    fn replays_credit_nothing() {
        let mut p = Profile::new();
        p.record_completion(MissionId::Tutorial, 20).unwrap();
        assert_eq!(p.record_completion(MissionId::Tutorial, 999), Ok(0));
        assert_eq!(p.money, 20);
        assert_eq!(p.completed, vec![MissionId::Tutorial]);
    }

    #[test]
    fn money_saturates() {
        let mut p = Profile::new();
        p.money = u32::MAX - 5;
        assert_eq!(p.record_completion(MissionId::Tutorial, 10), Ok(10));
        assert_eq!(p.money, u32::MAX);
    }

    #[test]
    fn finish_mission_pays_the_mission_reward() {
        let mut p = Profile::new();
        let open = new_mission_state(MissionId::Tutorial);
        assert_eq!(
            p.finish_mission(MissionId::Tutorial, &open),
            Err(CompletionError::Unfinished(MissionId::Tutorial))
        );
        assert_eq!(p.money, 0);
        assert_eq!(p.completed, Vec::<MissionId>::new());
        // Tutorial: 15 crowns of loot plus the success bonus.
        assert_eq!(
            p.finish_mission(MissionId::Tutorial, &finished(MissionId::Tutorial, 15)),
            Ok(115)
        );
        // Mansion, partial: loot below 300 still completes the mission.
        let mut partial = finished(MissionId::Mansion, 250);
        partial.complete("love_letters");
        assert_eq!(p.finish_mission(MissionId::Mansion, &partial), Ok(400));
        assert_eq!(p.money, 515);
        // Locked check still applies to a finished state.
        let mut fresh = Profile::new();
        assert_eq!(
            fresh.finish_mission(MissionId::Warehouse, &finished(MissionId::Warehouse, 300)),
            Err(CompletionError::Locked(MissionId::Warehouse))
        );
    }

    #[test]
    fn kills_and_knockouts_do_not_change_the_money() {
        // PRD-007 at campaign level.
        let quiet = finished(MissionId::Tutorial, 40);
        let mut loud = quiet.clone();
        loud.record_kill();
        loud.record_knockout();
        loud.record_alarm();
        let mut a = Profile::new();
        let mut b = Profile::new();
        assert_eq!(
            a.finish_mission(MissionId::Tutorial, &quiet),
            b.finish_mission(MissionId::Tutorial, &loud)
        );
        assert_eq!(a, b);
    }

    #[test]
    fn json_round_trip_uses_stable_ids() {
        let mut p = Profile::new();
        p.record_completion(MissionId::Tutorial, 120).unwrap();
        p.record_completion(MissionId::Mansion, 7).unwrap();
        let json = p.to_json();
        assert_eq!(
            json,
            "{\n  \"version\": 1,\n  \"completed\": [\n    \"tutorial\",\n    \"mansion\"\n  ],\n  \"money\": 127\n}"
        );
        assert_eq!(Profile::from_json(&json), Ok(p));
        assert_eq!(
            Profile::from_json(&Profile::new().to_json()),
            Ok(Profile::new())
        );
    }

    #[test]
    fn broken_json_is_malformed() {
        let json = Profile::new().to_json();
        let half: String = json.chars().take(json.chars().count() / 2).collect();
        assert!(matches!(
            Profile::from_json(&half),
            Err(ProfileError::Malformed(_))
        ));
        assert!(matches!(
            Profile::from_json("Fortschritt 🗝️"),
            Err(ProfileError::Malformed(_))
        ));
    }

    #[test]
    fn version_is_checked_before_content() {
        assert_eq!(
            Profile::from_json(r#"{"version": 2, "completed": "nonsense"}"#),
            Err(ProfileError::UnsupportedVersion {
                found: 2,
                expected: 1
            })
        );
        assert_eq!(
            Profile::from_json(r#"{"version": 0}"#),
            Err(ProfileError::UnsupportedVersion {
                found: 0,
                expected: 1
            })
        );
    }

    #[test]
    fn missing_mistyped_or_unknown_fields_are_invalid() {
        for text in [
            "{}",
            r#"{"version": "eins"}"#,
            r#"{"version": 1}"#,
            r#"{"version": 1, "completed": ["Tutorial"], "money": 0}"#,
            r#"{"version": 1, "completed": ["tutorial "], "money": 0}"#,
            r#"{"version": 1, "completed": [], "money": -5}"#,
        ] {
            assert!(
                matches!(Profile::from_json(text), Err(ProfileError::Invalid(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn completed_missions_must_follow_campaign_order() {
        for list in [
            r#"["mansion"]"#,
            r#"["tutorial", "tutorial"]"#,
            r#"["tutorial", "warehouse"]"#,
            r#"["mansion", "tutorial"]"#,
            r#"["tutorial", "mansion", "warehouse", "tutorial"]"#,
        ] {
            let text = format!(r#"{{"version": 1, "completed": {list}, "money": 3}}"#);
            assert_eq!(
                Profile::from_json(&text),
                Err(ProfileError::OutOfOrder),
                "{list}"
            );
        }
        let all =
            r#"{"version": 1, "completed": ["tutorial", "mansion", "warehouse"], "money": 3}"#;
        assert_eq!(Profile::from_json(all).unwrap().next_mission(), None);
    }

    #[test]
    fn error_messages() {
        assert_eq!(
            ProfileError::Malformed("eof".to_owned()).to_string(),
            "profile is damaged: eof"
        );
        assert_eq!(
            ProfileError::Invalid("missing field `money`".to_owned()).to_string(),
            "profile content is invalid: missing field `money`"
        );
        assert_eq!(
            ProfileError::UnsupportedVersion {
                found: 3,
                expected: 1
            }
            .to_string(),
            "profile version 3 is not supported (expected 1)"
        );
        assert_eq!(
            ProfileError::OutOfOrder.to_string(),
            "profile lists completed missions out of order"
        );
        assert_eq!(
            CompletionError::Locked(MissionId::Warehouse).to_string(),
            "mission warehouse is not unlocked yet"
        );
        assert_eq!(
            CompletionError::Unfinished(MissionId::Mansion).to_string(),
            "mission mansion has open required objectives"
        );
    }
}
