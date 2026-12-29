// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's campaign progress, kept between missions as versioned JSON.
//!
//! Rules:
//! - With free choice of jobs (WISH-036, on by default) every mission is
//!   unlocked. With it off, missions unlock in campaign order and the
//!   tutorial is always unlocked (PRD-003). The lock only decides which
//!   jobs the job board lets the player start.
//! - A finished mission always counts, pays and records its best run,
//!   whatever the free choice setting is now: a run started with free
//!   choice on and finished after switching it off is not lost.
//! - The completed list is kept in campaign order without repeats. It may
//!   have gaps, because free choice lets a later job be done first.
//! - Completing a mission credits its reward once. Replaying a completed
//!   mission is allowed but credits nothing, so money cannot be farmed.
//! - Money only comes from [`mission_reward`], which ignores kills,
//!   knockouts and alarms (PRD-007).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::mission::{MissionState, mission_reward};
use crate::settings::GraphicsPreset;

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
    /// Best result per completed mission, for the mission list of the main
    /// menu. Added after version 1 shipped, so it is optional in the file
    /// and left out while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub best: Vec<BestRun>,
    /// Free choice of jobs (WISH-036): every mission can be started from
    /// the job board. Added after version 1 shipped: a file without it
    /// means on, and it is only written when off, so older files stay
    /// byte-identical when saved again.
    #[serde(
        default = "free_choice_default",
        skip_serializing_if = "is_default_choice"
    )]
    pub free_choice: bool,
    /// The graphics preset the player chose in the menu (WISH-084). Added
    /// after version 1 shipped: a file without it means `high`, it is
    /// only written when not `high`, and a damaged value reads as `high`
    /// instead of refusing the profile.
    #[serde(
        default,
        deserialize_with = "GraphicsPreset::lenient",
        skip_serializing_if = "GraphicsPreset::is_default"
    )]
    pub graphics: GraphicsPreset,
}

/// Free choice of jobs is on unless the player switches it off.
fn free_choice_default() -> bool {
    true
}

// Serde passes the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_choice(free_choice: &bool) -> bool {
    *free_choice == free_choice_default()
}

/// The best result of one mission over all completed runs. Loot and time
/// are kept independently: the most loot of any run and the fastest run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BestRun {
    /// Which mission.
    pub mission: MissionId,
    /// Most loot value (crowns) carried out in one run.
    pub loot: u32,
    /// Fastest run in whole seconds.
    pub seconds: u32,
}

/// Mission seconds as whole seconds: rounded to the nearest second;
/// negative and NaN give 0, too large values give `u32::MAX`.
// The float-to-int `as` cast saturates and maps NaN to 0 by definition,
// which is exactly the clamping wanted here.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn whole_seconds(seconds: f32) -> u32 {
    seconds.round() as u32
}

impl Default for Profile {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a mission could not be recorded as completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionError {
    /// A required objective is still open.
    Unfinished(MissionId),
}

impl fmt::Display for CompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
    /// The completed missions repeat or leave the campaign order.
    OutOfOrder,
    /// The best runs repeat a mission or name one that is not completed.
    BadBestRuns,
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
            Self::BadBestRuns => {
                f.write_str("profile lists a best run twice or for a mission never completed")
            }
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
            best: Vec::new(),
            free_choice: free_choice_default(),
            graphics: GraphicsPreset::default(),
        }
    }

    /// True when the mission was completed.
    pub fn is_completed(&self, id: MissionId) -> bool {
        self.completed.contains(&id)
    }

    /// True when the mission may be played: every mission with free choice
    /// of jobs; otherwise the first mission always, a completed one for a
    /// replay, and later ones once the previous mission is completed.
    pub fn unlocked(&self, id: MissionId) -> bool {
        self.free_choice
            || self.is_completed(id)
            || id.previous().is_none_or(|prev| self.is_completed(prev))
    }

    /// The first mission not yet completed, or `None` when the campaign is done.
    pub fn next_mission(&self) -> Option<MissionId> {
        MissionId::ALL.into_iter().find(|&m| !self.is_completed(m))
    }

    /// The best run of a mission, or `None` before its first completion.
    pub fn best(&self, id: MissionId) -> Option<BestRun> {
        self.best.iter().find(|b| b.mission == id).copied()
    }

    /// Merges a finished run into the best runs: keeps the higher loot and
    /// the lower time.
    pub fn record_best(&mut self, id: MissionId, loot: u32, seconds: u32) {
        if let Some(best) = self.best.iter_mut().find(|b| b.mission == id) {
            best.loot = best.loot.max(loot);
            best.seconds = best.seconds.min(seconds);
        } else {
            self.best.push(BestRun {
                mission: id,
                loot,
                seconds,
            });
        }
    }

    /// Records a completed mission and credits `reward` crowns. Returns the
    /// crowns credited: `reward` the first time, 0 for a replay. The lock
    /// is not checked: a finished job always counts (see the module rules).
    /// The mission goes into its campaign place in the completed list.
    pub fn record_completion(&mut self, id: MissionId, reward: u32) -> u32 {
        if self.is_completed(id) {
            return 0;
        }
        let at = self.completed.partition_point(|&done| done < id);
        self.completed.insert(at, id);
        self.money = self.money.saturating_add(reward);
        reward
    }

    /// Records a mission from its final state, paying [`mission_reward`].
    /// A partial success (loot target missed) still counts as completed.
    /// Every accepted run, replays included, updates the best run.
    ///
    /// # Errors
    /// [`CompletionError::Unfinished`] while a required objective is open.
    pub fn finish_mission(
        &mut self,
        id: MissionId,
        state: &MissionState,
    ) -> Result<u32, CompletionError> {
        if outcome(state) == Outcome::Incomplete {
            return Err(CompletionError::Unfinished(id));
        }
        let paid = self.record_completion(id, mission_reward(state));
        self.record_best(id, state.loot_collected, whole_seconds(state.elapsed));
        Ok(paid)
    }

    /// Serialises to pretty-printed UTF-8 JSON.
    ///
    /// # Panics
    /// Never in practice: every field is plain data.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("profile data is always serialisable")
    }

    /// Parses a profile, checking the version before the content and the
    /// mission order and the best runs after it.
    ///
    /// # Errors
    /// [`ProfileError::Malformed`] for broken JSON,
    /// [`ProfileError::UnsupportedVersion`] for another version,
    /// [`ProfileError::Invalid`] for missing or mistyped fields,
    /// [`ProfileError::OutOfOrder`] when the completed list repeats or
    /// reorders missions (gaps are allowed: free choice of jobs), and
    /// [`ProfileError::BadBestRuns`] when a best run is repeated or
    /// belongs to a mission that is not completed.
    pub fn from_json(text: &str) -> Result<Self, ProfileError> {
        let probe: VersionProbe = serde_json::from_str(text)?;
        if probe.version != PROFILE_VERSION {
            return Err(ProfileError::UnsupportedVersion {
                found: probe.version,
                expected: PROFILE_VERSION,
            });
        }
        let profile: Self = serde_json::from_str(text)?;
        if !profile.completed.windows(2).all(|w| w[0] < w[1]) {
            return Err(ProfileError::OutOfOrder);
        }
        if !profile.best_runs_are_sound() {
            return Err(ProfileError::BadBestRuns);
        }
        Ok(profile)
    }

    /// True when every best run belongs to a completed mission and no
    /// mission has two.
    fn best_runs_are_sound(&self) -> bool {
        self.best.iter().enumerate().all(|(i, run)| {
            self.is_completed(run.mission)
                && self.best[..i].iter().all(|b| b.mission != run.mission)
        })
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

    /// A profile with free choice of jobs switched off: the campaign order.
    fn in_order() -> Profile {
        Profile {
            free_choice: false,
            ..Profile::new()
        }
    }

    #[test]
    fn new_profile_starts_at_the_tutorial() {
        let p = Profile::new();
        assert_eq!(p, Profile::default());
        assert_eq!(p.version, PROFILE_VERSION);
        assert_eq!(p.money, 0);
        assert_eq!(p.next_mission(), Some(MissionId::Tutorial));
        assert!(!p.is_completed(MissionId::Tutorial));
        // WISH-036: free choice of jobs is on by default.
        assert!(p.free_choice);
        let p = in_order();
        assert!(p.unlocked(MissionId::Tutorial));
        assert!(!p.unlocked(MissionId::Mansion));
        assert!(!p.unlocked(MissionId::Warehouse));
    }

    #[test]
    fn free_choice_opens_every_job_and_keeps_the_list_in_campaign_order() {
        let mut p = Profile::new();
        for id in MissionId::ALL {
            assert!(p.unlocked(id), "{id}");
        }
        assert_eq!(p.record_completion(MissionId::Warehouse, 400), 400);
        assert_eq!(p.completed, vec![MissionId::Warehouse]);
        assert_eq!(p.next_mission(), Some(MissionId::Tutorial));
        assert_eq!(p.record_completion(MissionId::Tutorial, 20), 20);
        assert_eq!(p.completed, vec![MissionId::Tutorial, MissionId::Warehouse]);
        assert_eq!(p.next_mission(), Some(MissionId::Mansion));
        assert_eq!(p.record_completion(MissionId::Warehouse, 400), 0);
        assert_eq!(p.money, 420);
        // The list stays valid when the setting is switched off later.
        p.free_choice = false;
        assert_eq!(Profile::from_json(&p.to_json()), Ok(p.clone()));
        assert!(p.unlocked(MissionId::Mansion));
        // A job done out of order can be replayed with the setting off.
        assert!(p.unlocked(MissionId::Warehouse));
        assert_eq!(p.record_completion(MissionId::Warehouse, 400), 0);
        p.completed = vec![MissionId::Warehouse];
        assert!(!p.unlocked(MissionId::Mansion));
        assert!(p.unlocked(MissionId::Tutorial));
    }

    #[test]
    fn free_choice_records_the_best_run_of_a_job_out_of_order() {
        let mut p = Profile::new();
        let mut run = finished(MissionId::Warehouse, 260);
        run.elapsed = 300.2;
        assert_eq!(p.finish_mission(MissionId::Warehouse, &run), Ok(360));
        assert_eq!(
            p.best(MissionId::Warehouse),
            Some(BestRun {
                mission: MissionId::Warehouse,
                loot: 260,
                seconds: 300
            })
        );
        // With free choice off the finished job counts all the same: the
        // setting only decides what the job board lets you start.
        let mut strict = in_order();
        assert!(!strict.unlocked(MissionId::Warehouse));
        assert_eq!(strict.finish_mission(MissionId::Warehouse, &run), Ok(360));
        assert_eq!(strict.money, 360);
        assert_eq!(strict.completed, vec![MissionId::Warehouse]);
        assert_eq!(
            strict.best(MissionId::Warehouse),
            p.best(MissionId::Warehouse)
        );
        // The gap is kept, the list stays in campaign order, the file loads,
        // and the board still seals the mansion.
        assert_eq!(Profile::from_json(&strict.to_json()), Ok(strict.clone()));
        assert!(!strict.unlocked(MissionId::Mansion));
        assert_eq!(
            strict.finish_mission(MissionId::Tutorial, &finished(MissionId::Tutorial, 15)),
            Ok(115)
        );
        assert_eq!(
            strict.completed,
            vec![MissionId::Tutorial, MissionId::Warehouse]
        );
        assert!(strict.unlocked(MissionId::Mansion));
    }

    #[test]
    fn missions_unlock_in_order() {
        let mut p = in_order();
        assert!(!p.unlocked(MissionId::Mansion));
        assert_eq!(p.money, 0);
        assert_eq!(p.record_completion(MissionId::Tutorial, 20), 20);
        assert_eq!(p.next_mission(), Some(MissionId::Mansion));
        assert!(p.unlocked(MissionId::Mansion));
        assert!(!p.unlocked(MissionId::Warehouse));
        assert_eq!(p.record_completion(MissionId::Mansion, 450), 450);
        assert_eq!(p.next_mission(), Some(MissionId::Warehouse));
        assert_eq!(p.record_completion(MissionId::Warehouse, 400), 400);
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
        p.record_completion(MissionId::Tutorial, 20);
        assert_eq!(p.record_completion(MissionId::Tutorial, 999), 0);
        assert_eq!(p.money, 20);
        assert_eq!(p.completed, vec![MissionId::Tutorial]);
    }

    #[test]
    fn money_saturates() {
        let mut p = Profile::new();
        p.money = u32::MAX - 5;
        assert_eq!(p.record_completion(MissionId::Tutorial, 10), 10);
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
        // A finished job pays even where the board would seal it.
        let mut fresh = in_order();
        assert_eq!(
            fresh.finish_mission(MissionId::Warehouse, &finished(MissionId::Warehouse, 300)),
            Ok(400)
        );
        assert_eq!(fresh.money, 400);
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
        p.record_completion(MissionId::Tutorial, 120);
        p.record_completion(MissionId::Mansion, 7);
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
    fn completed_missions_must_be_distinct_and_in_campaign_order() {
        for list in [
            r#"["tutorial", "tutorial"]"#,
            r#"["mansion", "tutorial"]"#,
            r#"["warehouse", "mansion"]"#,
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
        // Gaps are fine: with free choice a later job may be done first.
        for (list, next) in [
            (r#"["mansion"]"#, Some(MissionId::Tutorial)),
            (r#"["tutorial", "warehouse"]"#, Some(MissionId::Mansion)),
        ] {
            let text = format!(r#"{{"version": 1, "completed": {list}, "money": 3}}"#);
            assert_eq!(
                Profile::from_json(&text).unwrap().next_mission(),
                next,
                "{list}"
            );
        }
    }

    #[test]
    fn best_runs_must_be_distinct_and_completed() {
        let load = |completed: &str, best: &[&str]| {
            let runs: Vec<String> = best
                .iter()
                .map(|m| format!(r#"{{"mission": "{m}", "loot": 9, "seconds": 60}}"#))
                .collect();
            Profile::from_json(&format!(
                r#"{{"version": 1, "completed": [{completed}], "money": 3, "best": [{}]}}"#,
                runs.join(", ")
            ))
        };
        let both = r#""tutorial", "mansion""#;
        assert_eq!(
            load(both, &["tutorial", "tutorial"]),
            Err(ProfileError::BadBestRuns),
            "repeated"
        );
        assert_eq!(
            load(both, &["tutorial", "warehouse"]),
            Err(ProfileError::BadBestRuns),
            "never done"
        );
        // Their order is free (they are listed as they were first set), and
        // a completed job may have none (profiles from before best runs).
        let ok = load(both, &["mansion", "tutorial"]).unwrap();
        assert_eq!(ok.best.len(), 2);
        assert_eq!(load(both, &["mansion"]).unwrap().best.len(), 1);
    }

    #[test]
    fn a_0_3_0_profile_loads_with_free_choice_on() {
        // Written by v0.3.0, which knew nothing of free choice.
        let old = r#"{
  "version": 1,
  "completed": [
    "tutorial"
  ],
  "money": 115,
  "best": [
    {
      "mission": "tutorial",
      "loot": 15,
      "seconds": 61
    }
  ]
}"#;
        let p = Profile::from_json(old).unwrap();
        assert!(p.free_choice);
        assert_eq!(p.completed, vec![MissionId::Tutorial]);
        assert_eq!(p.money, 115);
        // Saved again unchanged, it is the same file: on is not written.
        assert_eq!(p.to_json(), old);
    }

    #[test]
    fn free_choice_off_is_written_and_read_back() {
        let p = in_order();
        let json = p.to_json();
        assert_eq!(
            json,
            "{\n  \"version\": 1,\n  \"completed\": [],\n  \"money\": 0,\n  \"free_choice\": false\n}"
        );
        assert_eq!(Profile::from_json(&json), Ok(p));
        let on = Profile::from_json(
            r#"{"version": 1, "completed": [], "money": 0, "free_choice": true}"#,
        )
        .unwrap();
        assert!(on.free_choice);
        assert!(matches!(
            Profile::from_json(
                r#"{"version": 1, "completed": [], "money": 0, "free_choice": "ja"}"#
            ),
            Err(ProfileError::Invalid(_))
        ));
    }

    #[test]
    fn a_0_7_0_profile_loads_with_the_high_preset_and_stays_the_same_file() {
        // WISH-084: written by v0.7.0, which kept no graphics preset.
        let old = "{\n  \"version\": 1,\n  \"completed\": [],\n  \"money\": 0,\n  \"free_choice\": false\n}";
        let p = Profile::from_json(old).unwrap();
        assert_eq!(p.graphics, GraphicsPreset::High);
        assert_eq!(p.to_json(), old);
    }

    #[test]
    fn a_published_v0_7_0_profile_loads_unchanged_with_the_high_preset() {
        // Written by v0.7.0 after its scripted player finished the yard
        // (see the fixture folder's README); 0.7.0 kept no preset.
        let old = include_str!("../../tests/fixtures/save-0.7.0/profile.json");
        let p = Profile::from_json(old).unwrap();
        assert_eq!(p.completed, vec![MissionId::Tutorial]);
        assert_eq!(p.money, 203);
        assert_eq!(
            p.best,
            vec![BestRun {
                mission: MissionId::Tutorial,
                loot: 53,
                seconds: 85
            }]
        );
        assert!(p.free_choice);
        assert_eq!(p.graphics, GraphicsPreset::High);
        // Saved again, it is the same file, byte for byte.
        assert_eq!(p.to_json(), old);
    }

    #[test]
    fn a_published_v0_8_0_profile_loads_unchanged_with_the_high_preset() {
        // Written by v0.8.0 after its scripted player finished the yard
        // (see the fixture folder's README). 0.8.0 writes a preset only
        // once the player has chosen one; this player never did.
        let old = include_str!("../../tests/fixtures/save-0.8.0/profile.json");
        let p = Profile::from_json(old).unwrap();
        assert_eq!(p.completed, vec![MissionId::Tutorial]);
        assert_eq!(p.money, 203);
        assert_eq!(
            p.best,
            vec![BestRun {
                mission: MissionId::Tutorial,
                loot: 53,
                seconds: 87
            }]
        );
        assert!(p.free_choice);
        assert_eq!(p.graphics, GraphicsPreset::High);
        // Saved again, it is the same file, byte for byte.
        assert_eq!(p.to_json(), old);
    }

    #[test]
    fn published_v0_10_0_and_v0_11_0_profiles_load_unchanged() {
        // Written after the scripted player finished the yard (see the
        // README of each fixture folder).
        for old in [
            include_str!("../../tests/fixtures/save-0.10.0/profile.json"),
            include_str!("../../tests/fixtures/save-0.11.0/profile.json"),
        ] {
            let p = Profile::from_json(old).unwrap();
            assert_eq!(p.completed, vec![MissionId::Tutorial]);
            assert_eq!(p.money, 203);
            assert_eq!(p.to_json(), old);
        }
    }

    #[test]
    fn a_chosen_preset_is_written_and_read_back() {
        let p = Profile {
            graphics: GraphicsPreset::Low,
            ..Profile::new()
        };
        let json = p.to_json();
        assert_eq!(
            json,
            "{\n  \"version\": 1,\n  \"completed\": [],\n  \"money\": 0,\n  \"graphics\": \"low\"\n}"
        );
        assert_eq!(Profile::from_json(&json), Ok(p));
        for preset in GraphicsPreset::ALL {
            let p = Profile {
                graphics: preset,
                ..Profile::new()
            };
            assert_eq!(Profile::from_json(&p.to_json()).unwrap().graphics, preset);
        }
    }

    #[test]
    fn a_damaged_preset_falls_back_to_high_and_keeps_the_career() {
        // WISH-084: a bad preset must not cost money and progress.
        for value in [
            r#""Ultra""#,
            r#""überhoch 🔥""#,
            r#""""#,
            "3",
            "null",
            "true",
            "[\"low\"]",
            r#"{"preset": "low"}"#,
        ] {
            let text = format!(
                r#"{{"version": 1, "completed": ["tutorial"], "money": 115, "graphics": {value}}}"#
            );
            let p = Profile::from_json(&text).unwrap_or_else(|e| panic!("{value}: {e}"));
            assert_eq!(p.graphics, GraphicsPreset::High, "{value}");
            assert_eq!(p.completed, vec![MissionId::Tutorial], "{value}");
            assert_eq!(p.money, 115, "{value}");
        }
        // Broken JSON around the value is still a damaged file.
        assert!(matches!(
            Profile::from_json(r#"{"version": 1, "completed": [], "money": 0, "graphics": }"#),
            Err(ProfileError::Malformed(_))
        ));
    }

    #[test]
    fn whole_seconds_rounds_and_clamps() {
        assert_eq!(whole_seconds(0.0), 0);
        assert_eq!(whole_seconds(61.4), 61);
        assert_eq!(whole_seconds(61.5), 62);
        assert_eq!(whole_seconds(-3.0), 0);
        assert_eq!(whole_seconds(f32::NAN), 0);
        assert_eq!(whole_seconds(1.0e12), u32::MAX);
        assert_eq!(whole_seconds(f32::INFINITY), u32::MAX);
    }

    #[test]
    fn best_keeps_most_loot_and_fastest_time_independently() {
        let mut p = Profile::new();
        assert_eq!(p.best(MissionId::Tutorial), None);
        p.record_best(MissionId::Tutorial, 40, 300);
        let first = BestRun {
            mission: MissionId::Tutorial,
            loot: 40,
            seconds: 300,
        };
        assert_eq!(p.best(MissionId::Tutorial), Some(first));
        assert_eq!(p.best(MissionId::Mansion), None);
        // Equal values change nothing.
        p.record_best(MissionId::Tutorial, 40, 300);
        assert_eq!(p.best(MissionId::Tutorial), Some(first));
        // More loot but slower: loot rises, time stays.
        p.record_best(MissionId::Tutorial, 41, 301);
        assert_eq!(
            p.best(MissionId::Tutorial),
            Some(BestRun { loot: 41, ..first })
        );
        // Less loot but faster: time falls, loot stays.
        p.record_best(MissionId::Tutorial, 39, 299);
        assert_eq!(
            p.best(MissionId::Tutorial),
            Some(BestRun {
                mission: MissionId::Tutorial,
                loot: 41,
                seconds: 299
            })
        );
        p.record_best(MissionId::Mansion, 7, 9);
        assert_eq!(p.best.len(), 2);
        assert_eq!(
            p.best(MissionId::Mansion),
            Some(BestRun {
                mission: MissionId::Mansion,
                loot: 7,
                seconds: 9
            })
        );
    }

    #[test]
    fn finishing_records_the_best_run_also_on_replays() {
        let mut p = Profile::new();
        let mut run = finished(MissionId::Tutorial, 15);
        run.elapsed = 125.6;
        p.finish_mission(MissionId::Tutorial, &run).unwrap();
        assert_eq!(
            p.best(MissionId::Tutorial),
            Some(BestRun {
                mission: MissionId::Tutorial,
                loot: 15,
                seconds: 126
            })
        );
        let mut replay = finished(MissionId::Tutorial, 30);
        replay.elapsed = 200.0;
        assert_eq!(p.finish_mission(MissionId::Tutorial, &replay), Ok(0));
        assert_eq!(
            p.best(MissionId::Tutorial),
            Some(BestRun {
                mission: MissionId::Tutorial,
                loot: 30,
                seconds: 126
            })
        );
    }

    #[test]
    fn failed_finishes_record_no_best_run() {
        let mut p = in_order();
        let mut open = new_mission_state(MissionId::Mansion);
        open.add_loot(500);
        assert_eq!(
            p.finish_mission(MissionId::Mansion, &open),
            Err(CompletionError::Unfinished(MissionId::Mansion))
        );
        assert_eq!(p.best, Vec::<BestRun>::new());
        assert_eq!(p.completed, Vec::<MissionId>::new());
        assert_eq!(p.money, 0);
    }

    #[test]
    fn best_runs_round_trip_and_old_files_still_load() {
        let mut p = Profile::new();
        p.record_completion(MissionId::Tutorial, 5);
        p.record_best(MissionId::Tutorial, 15, 61);
        let json = p.to_json();
        assert_eq!(
            json,
            r#"{
  "version": 1,
  "completed": [
    "tutorial"
  ],
  "money": 5,
  "best": [
    {
      "mission": "tutorial",
      "loot": 15,
      "seconds": 61
    }
  ]
}"#
        );
        assert_eq!(Profile::from_json(&json), Ok(p));
        // A file from before best runs existed has no "best" field.
        let old =
            Profile::from_json(r#"{"version": 1, "completed": ["tutorial"], "money": 5}"#).unwrap();
        assert_eq!(old.best, Vec::<BestRun>::new());
        assert_eq!(old.best(MissionId::Tutorial), None);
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
            ProfileError::BadBestRuns.to_string(),
            "profile lists a best run twice or for a mission never completed"
        );
        assert_eq!(
            CompletionError::Unfinished(MissionId::Mansion).to_string(),
            "mission mansion has open required objectives"
        );
    }
}
