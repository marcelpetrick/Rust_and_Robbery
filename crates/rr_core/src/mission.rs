// SPDX-License-Identifier: GPL-3.0-or-later
//! Mission objectives, statistics, rewards and the tutorial steps.
//!
//! Rewards depend only on loot and objectives. Kills, knockouts and alarms
//! are neutral statistics (requirement PRD-007: no morality system).

use serde::{Deserialize, Serialize};

/// Coins paid for each completed optional objective.
pub const OPTIONAL_OBJECTIVE_BONUS: u32 = 50;
/// Coins paid when every required objective is done.
pub const SUCCESS_BONUS: u32 = 100;

/// One mission goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Objective {
    /// Stable identifier, for example `"steal_ledger"`.
    pub id: String,
    /// Text shown to the player.
    pub text: String,
    /// Optional objectives are not needed for success.
    pub optional: bool,
    /// Completed.
    pub done: bool,
}

impl Objective {
    /// A new, open objective.
    pub fn new(id: &str, text: &str, optional: bool) -> Self {
        Self {
            id: id.to_owned(),
            text: text.to_owned(),
            optional,
            done: false,
        }
    }
}

/// Progress and neutral statistics of the running mission.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MissionState {
    /// All objectives.
    pub objectives: Vec<Objective>,
    /// Loot value the briefing asks for.
    pub loot_target: u32,
    /// Loot value collected so far.
    pub loot_collected: u32,
    /// Times a guard raised the alarm.
    pub alarms_raised: u32,
    /// People knocked out.
    pub knockouts: u32,
    /// People killed.
    pub kills: u32,
    /// Seconds played.
    pub elapsed: f32,
}

impl MissionState {
    /// A fresh mission with these objectives and loot target.
    pub fn new(objectives: Vec<Objective>, loot_target: u32) -> Self {
        Self {
            objectives,
            loot_target,
            ..Self::default()
        }
    }

    /// Looks up an objective.
    pub fn objective(&self, id: &str) -> Option<&Objective> {
        self.objectives.iter().find(|o| o.id == id)
    }

    /// Marks an objective done. Returns true only when it was open before.
    pub fn complete(&mut self, id: &str) -> bool {
        self.objectives
            .iter_mut()
            .find(|o| o.id == id && !o.done)
            .map(|o| o.done = true)
            .is_some()
    }

    /// True when every required (non-optional) objective is done.
    pub fn is_success(&self) -> bool {
        self.objectives
            .iter()
            .filter(|o| !o.optional)
            .all(|o| o.done)
    }

    /// True when the collected loot reaches the briefing's target.
    pub fn loot_target_met(&self) -> bool {
        self.loot_collected >= self.loot_target
    }

    /// Adds collected loot value.
    pub fn add_loot(&mut self, value: u32) {
        self.loot_collected = self.loot_collected.saturating_add(value);
    }

    /// Counts a raised alarm.
    pub fn record_alarm(&mut self) {
        self.alarms_raised = self.alarms_raised.saturating_add(1);
    }

    /// Counts a knockout.
    pub fn record_knockout(&mut self) {
        self.knockouts = self.knockouts.saturating_add(1);
    }

    /// Counts a kill.
    pub fn record_kill(&mut self) {
        self.kills = self.kills.saturating_add(1);
    }

    /// Advances the mission clock.
    pub fn tick(&mut self, dt: f32) {
        self.elapsed += dt;
    }
}

/// Coins earned for the mission: loot value, a bonus per optional objective
/// done, and a success bonus. Kills, knockouts and alarms do not count.
pub fn mission_reward(mission: &MissionState) -> u32 {
    let optional_done = mission
        .objectives
        .iter()
        .filter(|o| o.optional && o.done)
        .count() as u32;
    let success = if mission.is_success() {
        SUCCESS_BONUS
    } else {
        0
    };
    mission
        .loot_collected
        .saturating_add(optional_done.saturating_mul(OPTIONAL_OBJECTIVE_BONUS))
        .saturating_add(success)
}

/// Something the player did that a tutorial step may be waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TutorialEvent {
    /// Looked around and walked a few steps.
    Moved,
    /// Sprinted.
    Sprinted,
    /// Crouched through the low opening.
    CrouchedUnder,
    /// Jumped or mantled the obstacle.
    Jumped,
    /// Reached the top of the ladder.
    Climbed,
    /// Put out the practice candle.
    DousedLight,
    /// Passed the training guard unseen.
    SneakedPast,
    /// Picked up the bow.
    PickedUpBow,
    /// Hit the straw target.
    HitTarget,
    /// Knocked out the training dummy.
    KnockedOutDummy,
    /// Left the yard with the lucky spoon.
    LeftWithLoot,
}

/// Steps of the apprentice tutorial, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TutorialStep {
    /// Look around and walk.
    LookAndMove,
    /// Walk versus sprint.
    Sprint,
    /// Crouch through a low opening.
    CrouchUnder,
    /// Jump or mantle an obstacle.
    JumpObstacle,
    /// Climb a ladder.
    ClimbLadder,
    /// Put out a light and compare visibility.
    DouseLight,
    /// Get past the training guard.
    SneakPastGuard,
    /// Collect the bow.
    PickUpBow,
    /// Draw, hold and hit the straw target.
    ShootTarget,
    /// Practise the blackjack on a dummy.
    Blackjack,
    /// Take the lucky spoon and leave unseen.
    GrabLootAndLeave,
}

impl TutorialStep {
    /// All steps in order.
    pub const ALL: [Self; 11] = [
        Self::LookAndMove,
        Self::Sprint,
        Self::CrouchUnder,
        Self::JumpObstacle,
        Self::ClimbLadder,
        Self::DouseLight,
        Self::SneakPastGuard,
        Self::PickUpBow,
        Self::ShootTarget,
        Self::Blackjack,
        Self::GrabLootAndLeave,
    ];

    /// The lesson that ends the tutorial. It counts only once every other
    /// lesson is done.
    pub const LAST: Self = Self::GrabLootAndLeave;

    /// True when the lesson is ticked even if the player does it before
    /// its turn. Sneaking past Gerald counts only as the lesson to do,
    /// because its attempt (spoiled by an alert, retried from the rampart)
    /// is only watched then; the last lesson ends the tutorial.
    pub fn can_be_done_early(self) -> bool {
        !matches!(self, Self::SneakPastGuard | Self::GrabLootAndLeave)
    }

    /// Short name of the lesson, for the journal and the logs.
    pub fn title(self) -> &'static str {
        match self {
            Self::LookAndMove => "Look around and walk",
            Self::Sprint => "Sprint",
            Self::CrouchUnder => "Crouch through the tunnel",
            Self::JumpObstacle => "Jump onto the crates",
            Self::ClimbLadder => "Climb the ladder to the rampart",
            Self::DouseLight => "Pinch out the candle",
            Self::SneakPastGuard => "Sneak past Gerald",
            Self::PickUpBow => "Take the bow",
            Self::ShootTarget => "Hit two straw targets",
            Self::Blackjack => "Blackjack the dummy from behind",
            Self::GrabLootAndLeave => "Take the lucky spoon and leave by the gate unseen",
        }
    }

    /// The lesson's number, 1 to 11: its place in [`Self::ALL`], the one
    /// order every list of lessons uses.
    pub fn number(self) -> usize {
        Self::ALL
            .iter()
            .position(|&s| s == self)
            .map_or(0, |i| i + 1)
    }

    /// The lesson with its number, for the hint line and the journal's
    /// task, for example "Lesson 4 of 11: Jump onto the crates".
    pub fn label(self) -> String {
        format!(
            "Lesson {} of {}: {}",
            self.number(),
            Self::ALL.len(),
            self.title()
        )
    }

    /// The lesson as a list entry, for example "4. Jump onto the crates".
    pub fn list_entry(self) -> String {
        format!("{}. {}", self.number(), self.title())
    }

    /// What Old Benedikt, the mentor, says at the start of the step.
    pub fn mentor_line(self) -> &'static str {
        match self {
            Self::LookAndMove => {
                "Right, apprentice. Eleven lessons, in order, and the line at the top always names the next one. First: look about, walk about, try not to trip over your own ambitions."
            }
            Self::Sprint => {
                "Now run. Running is for emergencies, cowards and the late. You are all three."
            }
            Self::CrouchUnder => "Crouch. Lower. No, lower. Think like a disappointed cat.",
            Self::JumpObstacle => {
                "Up onto the crates. Jump it. Don't scale it like a toddler conquering a sofa."
            }
            Self::ClimbLadder => {
                "Up the ladder to the rampart. The rungs are the flat bits. Hands and feet, ideally both."
            }
            Self::DouseLight => {
                "See that candle? It's a snitch. Pinch it out and watch your light gem go dim. Dim gem, happy thief."
            }
            Self::SneakPastGuard => {
                "That's Gerald. Gerald is a guard today and takes it very seriously. Get past him to the archery butts without being seen."
            }
            Self::PickUpBow => {
                "Take the bow. Pointy end away from you. That is the whole safety course."
            }
            Self::ShootTarget => {
                "Draw, hold, loose. Hold too long and your arms will file a complaint."
            }
            Self::Blackjack => {
                "The blackjack. One tap behind the ear and the dummy has a lovely nap. Never the front."
            }
            Self::GrabLootAndLeave => {
                "Last one. Take my lucky spoon and slip out through the gate. A good thief leaves nothing behind but confusion."
            }
        }
    }

    /// Short instruction with a `{key}` placeholder for the bound key of
    /// [`Self::action`] and, where needed, `{attack}` for the attack key.
    pub fn hint(self) -> &'static str {
        match self {
            Self::LookAndMove => {
                "Walk with {key} and look around with the mouse. A few steps will do."
            }
            Self::Sprint => "Hold {key} while you walk to sprint. Fast, but loud.",
            Self::CrouchUnder => {
                "Hold {key} to crouch, then walk under the low beam into the tunnel."
            }
            Self::JumpObstacle => "Press {key} to jump onto the crates.",
            Self::ClimbLadder => "Walk into the ladder with {key} and keep walking to climb up.",
            Self::DouseLight => {
                "Stand next to the candle and press {key} to pinch it out. Watch your light gem go dim."
            }
            Self::SneakPastGuard => {
                "Go down the ladder and get behind the archery butts unseen. Hold {key} to crouch and keep to the dark."
            }
            Self::PickUpBow => "Walk to the bow and press {key} to take it.",
            Self::ShootTarget => {
                "Press {key} to take out the bow. Hold {attack} to draw, let go to shoot. Hit two straw targets."
            }
            Self::Blackjack => {
                "Press {key} to take out the blackjack. Walk up behind the dummy and press {attack}."
            }
            Self::GrabLootAndLeave => {
                "Take the lucky spoon with {key}, then walk out through the gate while no guard is after you."
            }
        }
    }

    /// Name of the input action whose key fills the `{key}` placeholder.
    pub fn action(self) -> &'static str {
        match self {
            Self::LookAndMove => "move",
            Self::ClimbLadder => "forward",
            Self::Sprint => "sprint",
            Self::CrouchUnder | Self::SneakPastGuard => "crouch",
            Self::JumpObstacle => "jump",
            Self::DouseLight | Self::PickUpBow | Self::GrabLootAndLeave => "interact",
            Self::ShootTarget => "slot_3",
            Self::Blackjack => "slot_1",
        }
    }

    /// The player action that completes this step.
    pub fn completed_by(self) -> TutorialEvent {
        match self {
            Self::LookAndMove => TutorialEvent::Moved,
            Self::Sprint => TutorialEvent::Sprinted,
            Self::CrouchUnder => TutorialEvent::CrouchedUnder,
            Self::JumpObstacle => TutorialEvent::Jumped,
            Self::ClimbLadder => TutorialEvent::Climbed,
            Self::DouseLight => TutorialEvent::DousedLight,
            Self::SneakPastGuard => TutorialEvent::SneakedPast,
            Self::PickUpBow => TutorialEvent::PickedUpBow,
            Self::ShootTarget => TutorialEvent::HitTarget,
            Self::Blackjack => TutorialEvent::KnockedOutDummy,
            Self::GrabLootAndLeave => TutorialEvent::LeftWithLoot,
        }
    }
}

/// How far the player got in the tutorial. The lessons go in order: the
/// first open one is the one to do. A lesson the player happens to do
/// early is ticked at once (WISH-037), except the last, which ends the
/// tutorial and so waits for all the others, and sneaking past Gerald,
/// which counts only in its turn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedProgress")]
pub struct TutorialProgress {
    /// Index into [`TutorialStep::ALL`] of the first open lesson. Every
    /// lesson before it is done.
    pub step_index: usize,
    /// Lessons after `step_index` done early, one bit per index. Added
    /// after save version 3 shipped: missing means none, and none is not
    /// written, so older saves load and stay the same.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub early: u16,
}

// Serde passes the field by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(bits: &u16) -> bool {
    *bits == 0
}

/// The bit of lesson `index` in [`TutorialProgress::early`]; none for an
/// index past the bit field.
fn bit(index: usize) -> u16 {
    u32::try_from(index)
        .ok()
        .and_then(|i| 1u16.checked_shl(i))
        .unwrap_or(0)
}

/// Tutorial progress as a save file holds it, before it is checked.
#[derive(Deserialize)]
struct SavedProgress {
    step_index: usize,
    #[serde(default)]
    early: u16,
}

impl From<SavedProgress> for TutorialProgress {
    /// Keeps only the early bits the game itself can set: lessons after
    /// the one to do that may be done early. A hand-edited or damaged file
    /// cannot skip the lesson to do, Gerald or the last lesson, and cannot
    /// set bits past the last lesson.
    fn from(saved: SavedProgress) -> Self {
        let allowed = TutorialStep::ALL
            .iter()
            .enumerate()
            .filter(|&(i, step)| i > saved.step_index && step.can_be_done_early())
            .fold(0, |bits, (i, _)| bits | bit(i));
        Self {
            step_index: saved.step_index,
            early: saved.early & allowed,
        }
    }
}

impl TutorialProgress {
    /// Starts at the first step.
    pub fn new() -> Self {
        Self::default()
    }

    /// The step in progress (the first open one), or `None` when the
    /// tutorial is finished.
    pub fn current(&self) -> Option<TutorialStep> {
        TutorialStep::ALL.get(self.step_index).copied()
    }

    /// True when the lesson is done, in order or early.
    pub fn is_done(&self, step: TutorialStep) -> bool {
        let index = step.number() - 1;
        index < self.step_index || self.early & bit(index) != 0
    }

    /// Number of lessons done.
    pub fn done_count(&self) -> usize {
        self.step_index.min(TutorialStep::ALL.len()) + self.early.count_ones() as usize
    }

    /// Ticks a lesson off. The first open lesson moves the tutorial on,
    /// past any lessons already done early; a later one is remembered as
    /// done early when it may be (see [`TutorialStep::can_be_done_early`]).
    /// Returns true when the lesson was open and is now done.
    pub fn complete(&mut self, step: TutorialStep) -> bool {
        let index = step.number() - 1;
        let its_turn = self.current() == Some(step);
        if self.is_done(step) || !(its_turn || step.can_be_done_early()) {
            return false;
        }
        if index == self.step_index {
            self.step_index += 1;
            while self.early & bit(self.step_index) != 0 {
                self.early &= !bit(self.step_index);
                self.step_index += 1;
            }
        } else {
            self.early |= bit(index);
        }
        true
    }

    /// Moves to the next step when `event` completes the current one.
    /// Returns true when it advanced. Events for other steps are ignored.
    pub fn advance_if(&mut self, event: TutorialEvent) -> bool {
        match self.current() {
            Some(step) if step.completed_by() == event => self.complete(step),
            _ => false,
        }
    }

    /// True when every step is done.
    pub fn is_complete(&self) -> bool {
        self.current().is_none()
    }

    /// Starts over, for replaying the tutorial.
    pub fn restart(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mansion() -> MissionState {
        MissionState::new(
            vec![
                Objective::new("ledger", "Steal the merchant's ledger.", false),
                Objective::new("escape", "Leave the grounds.", false),
                Objective::new(
                    "portrait",
                    "Take the ugly portrait. Optional, regrettably.",
                    true,
                ),
            ],
            500,
        )
    }

    #[test]
    fn objective_completion() {
        let mut m = mansion();
        assert!(!m.is_success());
        assert!(m.complete("ledger"));
        assert!(!m.complete("ledger"));
        assert!(!m.complete("nonexistent"));
        assert!(m.objective("ledger").unwrap().done);
        assert!(!m.objective("escape").unwrap().done);
        assert!(m.objective("nope").is_none());
        assert!(!m.is_success());
        assert!(m.complete("escape"));
        assert!(m.is_success());
    }

    #[test]
    fn optional_objectives_are_not_required() {
        let mut m = mansion();
        m.complete("portrait");
        assert!(!m.is_success());
        let no_required = MissionState::new(vec![Objective::new("x", "x", true)], 0);
        assert!(no_required.is_success());
    }

    #[test]
    fn loot_and_statistics() {
        let mut m = mansion();
        assert!(!m.loot_target_met());
        m.add_loot(499);
        assert!(!m.loot_target_met());
        m.add_loot(1);
        assert!(m.loot_target_met());
        m.add_loot(u32::MAX);
        assert_eq!(m.loot_collected, u32::MAX);
        m.record_alarm();
        m.record_knockout();
        m.record_knockout();
        m.record_kill();
        m.tick(1.5);
        m.tick(0.5);
        assert_eq!((m.alarms_raised, m.knockouts, m.kills), (1, 2, 1));
        assert!((m.elapsed - 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn reward_counts_loot_objectives_and_success() {
        let mut m = mansion();
        m.add_loot(320);
        assert_eq!(mission_reward(&m), 320);
        m.complete("portrait");
        assert_eq!(mission_reward(&m), 370);
        m.complete("ledger");
        m.complete("escape");
        assert_eq!(mission_reward(&m), 470);
    }

    #[test]
    fn reward_and_counters_saturate() {
        let mut m = mansion();
        m.loot_collected = u32::MAX - 10;
        m.complete("portrait");
        m.complete("ledger");
        m.complete("escape");
        assert_eq!(mission_reward(&m), u32::MAX);
        m.kills = u32::MAX;
        m.knockouts = u32::MAX;
        m.alarms_raised = u32::MAX;
        m.record_kill();
        m.record_knockout();
        m.record_alarm();
        assert_eq!(
            (m.kills, m.knockouts, m.alarms_raised),
            (u32::MAX, u32::MAX, u32::MAX)
        );
    }

    #[test]
    fn reward_ignores_kills_knockouts_and_alarms() {
        // PRD-007: same loot and objectives, different violence, identical reward.
        let mut pacifist = mansion();
        pacifist.add_loot(640);
        pacifist.complete("ledger");
        pacifist.complete("escape");
        let mut brute = pacifist.clone();
        for _ in 0..7 {
            brute.record_kill();
            brute.record_knockout();
            brute.record_alarm();
        }
        let mut ghost_with_naps = pacifist.clone();
        ghost_with_naps.knockouts = 12;
        assert_eq!(mission_reward(&pacifist), 740);
        assert_eq!(mission_reward(&brute), mission_reward(&pacifist));
        assert_eq!(mission_reward(&ghost_with_naps), mission_reward(&pacifist));
    }

    #[test]
    fn tutorial_steps_have_text_and_placeholders() {
        let mut lines = Vec::new();
        for step in TutorialStep::ALL {
            let line = step.mentor_line();
            assert!(line.chars().count() > 20, "{step:?}");
            lines.push(line);
            assert!(step.hint().contains("{key}"), "{step:?}");
            let filled = crate::journal::lesson_hint(step, &|_| "X".to_string());
            assert!(!filled.contains('{') && !filled.contains('}'), "{filled}");
            assert_ne!(step.action(), "");
        }
        lines.sort_unstable();
        lines.dedup();
        assert_eq!(lines.len(), TutorialStep::ALL.len());
        assert_eq!(
            TutorialStep::CrouchUnder.mentor_line(),
            "Crouch. Lower. No, lower. Think like a disappointed cat."
        );
        // The first line says how the lessons work.
        assert!(
            TutorialStep::LookAndMove
                .mentor_line()
                .contains("Eleven lessons, in order")
        );
    }

    #[test]
    fn hints_use_actual_bindings_including_unicode() {
        // Key labels as a German keyboard layout names them.
        let keys = |name: &str| -> String {
            match name {
                "sprint" => "⇧ Shift",
                "move" => "W A S D / ↑ ← ↓ →",
                "crouch" => "Strg",
                "slot_1" => "1",
                "slot_3" => "3",
                "attack" => "Maus links 🖱",
                "interact" => "F",
                other => other,
            }
            .to_string()
        };
        let hint = |step| crate::journal::lesson_hint(step, &keys);
        assert_eq!(
            hint(TutorialStep::Sprint),
            "Hold ⇧ Shift while you walk to sprint. Fast, but loud."
        );
        assert_eq!(
            hint(TutorialStep::LookAndMove),
            "Walk with W A S D / ↑ ← ↓ → and look around with the mouse. A few steps will do."
        );
        assert_eq!(
            hint(TutorialStep::CrouchUnder),
            "Hold Strg to crouch, then walk under the low beam into the tunnel."
        );
        assert_eq!(
            hint(TutorialStep::ShootTarget),
            "Press 3 to take out the bow. Hold Maus links 🖱 to draw, let go to shoot. Hit two straw targets."
        );
        assert_eq!(
            hint(TutorialStep::Blackjack),
            "Press 1 to take out the blackjack. Walk up behind the dummy and press Maus links 🖱."
        );
        assert_eq!(
            hint(TutorialStep::DouseLight),
            "Stand next to the candle and press F to pinch it out. Watch your light gem go dim."
        );
        assert!(TutorialStep::DouseLight.mentor_line().contains("gem"));
    }

    #[test]
    fn every_crouch_hint_says_hold_because_crouch_is_held() {
        // Crouch is held by default; a player who presses and lets go
        // stands up again before the beam.
        let crouching: Vec<TutorialStep> = TutorialStep::ALL
            .into_iter()
            .filter(|s| s.action() == "crouch")
            .collect();
        assert_eq!(
            crouching,
            [TutorialStep::CrouchUnder, TutorialStep::SneakPastGuard]
        );
        for step in crouching {
            assert!(step.hint().contains("Hold {key} to crouch"), "{step:?}");
            assert!(!step.hint().contains("Press {key}"), "{step:?}");
        }
    }

    #[test]
    fn every_lesson_has_its_own_short_title() {
        let mut titles: Vec<&str> = TutorialStep::ALL.iter().map(|s| s.title()).collect();
        assert_eq!(
            titles,
            [
                "Look around and walk",
                "Sprint",
                "Crouch through the tunnel",
                "Jump onto the crates",
                "Climb the ladder to the rampart",
                "Pinch out the candle",
                "Sneak past Gerald",
                "Take the bow",
                "Hit two straw targets",
                "Blackjack the dummy from behind",
                "Take the lucky spoon and leave by the gate unseen",
            ]
        );
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(titles.len(), TutorialStep::ALL.len());
    }

    #[test]
    fn lessons_are_numbered_from_the_one_order() {
        // WISH-037: the number comes from the position in ALL, nowhere else.
        for (i, step) in TutorialStep::ALL.iter().enumerate() {
            assert_eq!(step.number(), i + 1);
        }
        assert_eq!(TutorialStep::LAST, TutorialStep::GrabLootAndLeave);
        assert_eq!(
            TutorialStep::JumpObstacle.label(),
            "Lesson 4 of 11: Jump onto the crates"
        );
        assert_eq!(
            TutorialStep::LookAndMove.list_entry(),
            "1. Look around and walk"
        );
        assert_eq!(
            TutorialStep::GrabLootAndLeave.list_entry(),
            "11. Take the lucky spoon and leave by the gate unseen"
        );
    }

    #[test]
    fn actions_map_to_bindings() {
        let actions: Vec<&str> = TutorialStep::ALL.iter().map(|s| s.action()).collect();
        assert_eq!(
            actions,
            vec![
                "move", "sprint", "crouch", "jump", "forward", "interact", "crouch", "interact",
                "slot_3", "slot_1", "interact"
            ]
        );
    }

    #[test]
    fn every_step_has_its_own_completion_event() {
        let events: std::collections::HashSet<TutorialEvent> =
            TutorialStep::ALL.iter().map(|s| s.completed_by()).collect();
        assert_eq!(events.len(), TutorialStep::ALL.len());
        assert_eq!(
            TutorialStep::ShootTarget.completed_by(),
            TutorialEvent::HitTarget
        );
    }

    #[test]
    fn progress_advances_only_on_the_right_event() {
        let mut t = TutorialProgress::new();
        assert_eq!(t.current(), Some(TutorialStep::LookAndMove));
        assert!(!t.advance_if(TutorialEvent::Sprinted));
        assert_eq!(t.step_index, 0);
        assert!(!t.is_done(TutorialStep::Sprint));
        assert!(t.advance_if(TutorialEvent::Moved));
        assert_eq!(t.current(), Some(TutorialStep::Sprint));
        for step in &TutorialStep::ALL[1..] {
            assert!(!t.is_complete());
            assert!(t.advance_if(step.completed_by()));
        }
        assert!(t.is_complete());
        assert_eq!(t.current(), None);
        assert_eq!(t.done_count(), TutorialStep::ALL.len());
        assert!(!t.advance_if(TutorialEvent::LeftWithLoot));
        assert_eq!(t.step_index, TutorialStep::ALL.len());
        t.restart();
        assert_eq!(t.current(), Some(TutorialStep::LookAndMove));
        assert_eq!(t.done_count(), 0);
    }

    #[test]
    fn a_lesson_done_early_is_ticked_and_the_next_open_one_leads() {
        use TutorialStep as S;
        let mut t = TutorialProgress::new();
        // The bow is taken while the first lesson is still open.
        assert!(t.complete(S::PickUpBow));
        assert!(!t.complete(S::PickUpBow), "only once");
        assert!(t.is_done(S::PickUpBow));
        assert_eq!(t.current(), Some(S::LookAndMove));
        assert_eq!(t.step_index, 0);
        assert_eq!(t.done_count(), 1);
        assert!(t.complete(S::Sprint));
        assert_eq!(t.done_count(), 2);
        // The first lesson is done: the early sprint is skipped over.
        assert!(t.complete(S::LookAndMove));
        assert_eq!(t.current(), Some(S::CrouchUnder));
        assert_eq!(t.step_index, 2);
        assert_eq!(t.done_count(), 3);
        for s in [
            S::CrouchUnder,
            S::JumpObstacle,
            S::ClimbLadder,
            S::DouseLight,
        ] {
            assert!(t.complete(s));
        }
        assert!(t.complete(S::SneakPastGuard));
        // Lesson 8 was done early, so lesson 9 is next.
        assert_eq!(t.current(), Some(S::ShootTarget));
        assert_eq!(t.done_count(), 8);
        assert!(t.is_done(S::PickUpBow));
        assert!(!t.is_done(S::ShootTarget));
    }

    #[test]
    fn the_last_lesson_waits_for_all_the_others() {
        use TutorialStep as S;
        let early: Vec<S> = S::ALL
            .into_iter()
            .filter(|s| !s.can_be_done_early())
            .collect();
        assert_eq!(early, [S::SneakPastGuard, S::LAST]);
        let mut t = TutorialProgress::new();
        assert!(!t.complete(S::LAST));
        assert!(!t.is_done(S::LAST));
        assert!(!t.complete(S::SneakPastGuard));
        assert!(!t.is_done(S::SneakPastGuard));
        assert_eq!(t.done_count(), 0);
        for s in &S::ALL[..S::ALL.len() - 1] {
            assert!(t.complete(*s));
        }
        assert_eq!(t.current(), Some(S::LAST));
        assert!(t.complete(S::LAST));
        assert!(t.is_complete());
        assert!(!t.complete(S::LAST));
    }

    #[test]
    fn a_damaged_early_field_is_cleaned_when_loaded() {
        let load = |json: &str| serde_json::from_str::<TutorialProgress>(json).unwrap();
        // Lesson 7 is the one to do: its own bit would skip it for good.
        let stuck = load(r#"{"step_index":6,"early":64}"#);
        assert_eq!(stuck.early, 0);
        assert_eq!(stuck.current(), Some(TutorialStep::SneakPastGuard));
        // Bits past the last lesson are dropped, so the skip never runs
        // off the end of the bit field.
        let mut past = load(r#"{"step_index":10,"early":63488}"#);
        assert_eq!(past.early, 0);
        assert!(past.complete(TutorialStep::LAST));
        assert!(past.is_complete());
        // Gerald and the last lesson never count early, not even from a file.
        let only_in_turn = load(r#"{"step_index":5,"early":1088}"#);
        assert_eq!(only_in_turn.early, 0);
        // Bits for lessons already passed are dropped; real early ones stay.
        let mixed = load(r#"{"step_index":2,"early":387}"#);
        assert_eq!(mixed.early, 384);
        assert_eq!(mixed.done_count(), 4);
        // A step index past the end reads as finished and keeps no bits.
        let over = load(r#"{"step_index":99,"early":2}"#);
        assert_eq!(over.early, 0);
        assert!(over.is_complete());
        assert_eq!(over.done_count(), TutorialStep::ALL.len());
    }

    #[test]
    fn a_bit_past_the_field_is_none() {
        assert_eq!(bit(0), 1);
        assert_eq!(bit(15), 0x8000);
        assert_eq!(bit(16), 0);
        assert_eq!(bit(usize::MAX), 0);
    }

    #[test]
    fn early_lessons_round_trip_and_old_progress_still_loads() {
        let mut t = TutorialProgress::new();
        t.complete(TutorialStep::Sprint);
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(json, r#"{"step_index":0,"early":2}"#);
        assert_eq!(serde_json::from_str::<TutorialProgress>(&json).unwrap(), t);
        // Saves from before early lessons have no "early" field.
        let old: TutorialProgress = serde_json::from_str(r#"{"step_index":3}"#).unwrap();
        assert_eq!(old.current(), Some(TutorialStep::JumpObstacle));
        assert_eq!(old.done_count(), 3);
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"step_index":3}"#);
    }
}
