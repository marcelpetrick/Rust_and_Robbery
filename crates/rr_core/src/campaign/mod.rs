// SPDX-License-Identifier: GPL-3.0-or-later
//! The campaign: mission order, briefings, objectives, levels and the
//! player's progress between missions.
//!
//! The campaign order (requirement PRD-003) is the tutorial, then "The
//! Merchant's Mansion", then "The Guild Warehouse". With free choice of
//! jobs (WISH-036, on by default) any mission can be played first; with
//! it off, each one unlocks when the one before it is complete.
//! The design document is `docs/design/missions.md`.

mod build;
pub mod chests;
pub mod doors;
mod foliage;
pub mod layout;
mod mansion;
pub mod nav;
mod profile;
mod warehouse;

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::inventory::{ARROW_STACK_LIMIT, ArrowKind, Inventory};
use crate::mission::{MissionState, Objective};

pub use chests::{ChestDef, Content, Trinket, chests, trinket};
pub use foliage::plants;
pub use layout::Layout;
pub use profile::{
    BestRun, CompletionError, PROFILE_VERSION, Profile, ProfileError, whole_seconds,
};

/// A mission of the campaign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MissionId {
    /// Old Benedikt's practice yard.
    Tutorial,
    /// Mission 1: The Merchant's Mansion.
    Mansion,
    /// Mission 2: The Guild Warehouse.
    Warehouse,
}

impl MissionId {
    /// Every mission in campaign order.
    pub const ALL: [Self; 3] = [Self::Tutorial, Self::Mansion, Self::Warehouse];

    /// The mission after this one, or `None` after the last.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Tutorial => Some(Self::Mansion),
            Self::Mansion => Some(Self::Warehouse),
            Self::Warehouse => None,
        }
    }

    /// The mission before this one, or `None` for the first.
    pub fn previous(self) -> Option<Self> {
        match self {
            Self::Tutorial => None,
            Self::Mansion => Some(Self::Tutorial),
            Self::Warehouse => Some(Self::Mansion),
        }
    }

    /// Stable string id, used in saves and on the command line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tutorial => "tutorial",
            Self::Mansion => "mansion",
            Self::Warehouse => "warehouse",
        }
    }
}

impl fmt::Display for MissionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A string that is not a mission id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownMission(pub String);

impl fmt::Display for UnknownMission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown mission {:?} (expected tutorial, mansion or warehouse)",
            self.0
        )
    }
}

impl std::error::Error for UnknownMission {}

impl FromStr for MissionId {
    type Err = UnknownMission;

    /// Parses an exact, lower-case id. No trimming, no case folding.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| UnknownMission(s.to_owned()))
    }
}

/// A mission objective as authored data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectiveDef {
    /// Stable id. For item objectives it equals the item id.
    pub id: &'static str,
    /// Journal text.
    pub text: &'static str,
    /// The journal's advice while this is the task to do, with `{name}`
    /// placeholders for the player's keys (see `journal::fill_keys`).
    /// Kept next to the text so a changed route changes its advice in the
    /// same place. Optional objectives never become the task and have none.
    pub hint: Option<&'static str>,
    /// Not needed for success.
    pub optional: bool,
}

impl ObjectiveDef {
    /// The same objective with journal advice.
    #[must_use]
    pub const fn with_hint(self, hint: &'static str) -> Self {
        Self {
            hint: Some(hint),
            ..self
        }
    }

    /// The open runtime objective.
    pub fn to_objective(self) -> Objective {
        Objective::new(self.id, self.text, self.optional)
    }
}

/// How a finished (or abandoned) mission went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// A required objective is still open.
    Incomplete,
    /// Every required objective is done, but the loot target was missed.
    Partial,
    /// Every required objective is done and the loot target is met.
    Success,
}

/// Rates a mission. Only objectives and loot count (PRD-007).
pub fn outcome(state: &MissionState) -> Outcome {
    if !state.is_success() {
        Outcome::Incomplete
    } else if state.loot_target_met() {
        Outcome::Success
    } else {
        Outcome::Partial
    }
}

/// Everything the briefing and debrief screens need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionDef {
    /// Which mission.
    pub id: MissionId,
    /// Title on the loading screen.
    pub title: &'static str,
    /// Who commissions the job.
    pub contact: &'static str,
    /// Briefing text, spoken by the contact.
    pub briefing: &'static str,
    /// Objectives in journal order.
    pub objectives: Vec<ObjectiveDef>,
    /// Loot value (crowns) for a full success.
    pub loot_target: u32,
    /// What the contact says after a full success.
    pub debrief_success: &'static str,
    /// What the contact says when the loot target was missed.
    pub debrief_partial: &'static str,
}

impl MissionDef {
    /// The debrief line for an outcome; `None` while the mission is incomplete.
    pub fn debrief(&self, outcome: Outcome) -> Option<&'static str> {
        match outcome {
            Outcome::Incomplete => None,
            Outcome::Partial => Some(self.debrief_partial),
            Outcome::Success => Some(self.debrief_success),
        }
    }
}

const fn required(id: &'static str, text: &'static str) -> ObjectiveDef {
    ObjectiveDef {
        id,
        text,
        hint: None,
        optional: false,
    }
}

const fn optional(id: &'static str, text: &'static str) -> ObjectiveDef {
    ObjectiveDef {
        id,
        text,
        hint: None,
        optional: true,
    }
}

/// The tutorial's objectives, in journal order. The yard's own checks
/// complete them: taking the lucky spoon (item `lucky_spoon`) ticks
/// `spoon`, and finishing the last lesson, which is leaving through the
/// gate unseen with the spoon, ticks `leave`.
pub const YARD_OBJECTIVES: [ObjectiveDef; 4] = [
    required("spoon", "Take Benedikt's lucky spoon").with_hint(
        "The lucky spoon lies in the yard near the gate. Take it with {interact}. Benedikt has counted his spoons. Twice.",
    ),
    required("leave", "Leave through the gate unseen, once every lesson is done").with_hint(
        "When the other ten lessons are ticked, walk out through the gate while no guard is after you. Hold {crouch} to crouch and be less of a spectacle.",
    ),
    optional("goblet", "Find the silver goblet on the crates"),
    optional("purse", "Pocket the coin purse on the rampart"),
];

const NO_ALARM: ObjectiveDef = optional("no_alarm", "Leave without anyone raising the alarm.");

/// Briefings may name keys as `{action}` placeholders (see
/// `journal::fill_keys`); the briefing card fills in the player's keys.
const TUTORIAL_BRIEFING: &str = "So you want to be a thief. Wonderful. Everyone does, until \
the first dog. This is my practice yard, and this is how it works. You learn eleven lessons, \
in order. The line at the top of the screen always names the next one and the key it needs, so \
read it. Press {inventory} for the list of lessons, or {journal} for your journal and a proper \
hint. Do a lesson early by accident and I tick it anyway, except sneaking past Gerald and the \
last one. Those I only count in their turn. You will walk, sprint, crouch, jump and climb. You \
will pinch out a candle and learn why the dark is your friend and a candle is a snitch. You \
will sneak past Gerald, who is playing a guard today and takes it very seriously, so please do \
not laugh at his helmet. Then the bow, the straw targets and the dummy. Last of all, take my \
lucky spoon and leave by the gate unseen. Do it well and I will introduce you to Mother \
Wrenna, who pays in real coin. Do it badly and I will introduce you to the mop.";

const MANSION_BRIEFING: &str = "Sit down, dear, and stop dripping on my rug. The job: steal \
the Silver Reliquary Box from the upstairs study of Albrecht Fuchs, cloth merchant, in his \
mansion on Linden Row. Bring three hundred crowns of anything not nailed down as well, so my \
evening is worth it. Do not ask what is inside the box. I did, and the answer was a toe. A \
saint's toe, allegedly. Two ways into the study: the old walnut tree in the garden leans over \
the study balcony, so walk into the trunk with {forward} to climb it; or take the study key \
from the steward's desk. The service gate key lives under a flowerpot, because of course it \
does. Or slip past Gustav at the front gate; Gustav is distracted by anything, including \
weather. There is a dog in the yard and a cook in the kitchen, and I am not sure which bites \
harder. Fuchs also hides love letters in his library. Half the town would pay to read them, \
and so would I. Then come back to my turnip cart at the west end of the street. Turnips \
wilt, so be quick.";

const WAREHOUSE_BRIEFING: &str = "Back again? Good. The job: steal the Harbour Toll Seal from \
the guild office in the warehouse on the quay, plus two hundred and fifty crowns of cargo. \
Whoever holds that seal can stamp a toll receipt for any cargo in the city. The guild uses it \
to cheat captains. My client wants to use it to cheat the guild. I call that balance. The \
office is on the upper floor, under a skylight nobody has cleaned since the last king. A \
drainpipe in the alley goes all the way to the roof: walk into it with {forward} to climb, \
if you trust drainpipes. Or use the loading door: old Ewald keeps its key on a nail outside \
his hut and sleeps beside it, which is the guild's entire security plan. The office has its \
own lock, and the foreman keeps that key on his desk. There is a rumour of a second ledger, \
the one the guild shows nobody. Find it and I will be generous, by my standards. When you \
are done, a rowing boat waits by the quay steps.";

/// The authored data of a mission.
pub fn mission_def(id: MissionId) -> MissionDef {
    match id {
        MissionId::Tutorial => MissionDef {
            id,
            title: "Old Benedikt's Practice Yard",
            contact: "Old Benedikt",
            briefing: TUTORIAL_BRIEFING,
            objectives: YARD_OBJECTIVES.to_vec(),
            // The spoon is worth five crowns.
            loot_target: 5,
            debrief_success: "Not bad. You only knocked over half my yard. Go and see \
Mother Wrenna; her jobs are on the job board. Tell her Benedikt sent you, then duck.",
            debrief_partial: "You finished, which is more than the last apprentice did. He \
bakes bread now. Happier, too.",
        },
        MissionId::Mansion => MissionDef {
            id,
            title: "The Merchant's Mansion",
            contact: "Mother Wrenna",
            briefing: MANSION_BRIEFING,
            objectives: vec![
                required(
                    "silver_reliquary",
                    "Steal the Silver Reliquary Box from the upstairs study.",
                )
                .with_hint(
                    "Take the box with {interact}. To reach the study, walk into the walnut tree in the garden with {forward} and climb to the balcony, or fetch the study key from the steward's desk. Do not open the box. It is a toe.",
                ),
                required("escape", "Get back to Mother Wrenna's turnip cart.").with_hint(
                    "Walk to Mother Wrenna's turnip cart at the west end of the street. Press {map} if the street has moved.",
                ),
                optional(
                    "love_letters",
                    "Find the Embarrassing Love Letters hidden in the library.",
                ),
                NO_ALARM,
            ],
            loot_target: 300,
            debrief_success: "The box! And the toe is still in it, how lovely. Fuchs will \
wake up poorer and, for once, quieter. Your share is counted. Do not spend it on a hat.",
            debrief_partial: "You brought the box, so the client is happy. You did not bring \
enough loot, so I am not. Next time fill your pockets. That is what pockets are for.",
        },
        MissionId::Warehouse => MissionDef {
            id,
            title: "The Guild Warehouse",
            contact: "Mother Wrenna",
            briefing: WAREHOUSE_BRIEFING,
            objectives: vec![
                required(
                    "toll_seal",
                    "Steal the Harbour Toll Seal from the guild office.",
                )
                .with_hint(
                    "Take the seal with {interact}. To get in, walk into the alley drainpipe with {forward} and climb to the skylight, or borrow the loading door key from Ewald's nail. The office key is on the foreman's desk.",
                ),
                required("escape", "Reach the rowing boat at the quay steps.").with_hint(
                    "Get down to the rowing boat at the quay steps. Press {map} for the way. The water is not the way.",
                ),
                optional(
                    "smuggling_ledger",
                    "Find the guild's second ledger, the one nobody shows the tax men.",
                ),
                NO_ALARM,
            ],
            loot_target: 250,
            debrief_success: "The seal, and the cargo too. The guild will be stamping \
apologies for a month. You are getting good at this, which worries me in the nicest way.",
            debrief_partial: "The seal, splendid. The cargo, less splendid. I cannot feed my \
cats with a seal, dear. Well, I could. They would complain.",
        },
    }
}

/// A fresh runtime state for a mission: its objectives, all open, and its
/// loot target.
pub fn new_mission_state(id: MissionId) -> MissionState {
    let def = mission_def(id);
    MissionState::new(
        def.objectives.iter().map(|o| o.to_objective()).collect(),
        def.loot_target,
    )
}

/// The kit the player carries when mission `id` starts (WISH-056).
///
/// The practice yard starts with the blackjack and the sword; its bow and
/// quiver lie in the yard, because the yard teaches the bow. Every job
/// after it starts with all three weapons and 20 broadhead, 20 water and
/// 20 blunt arrows. No food, no meat, nothing in hand.
pub fn starting_inventory(id: MissionId) -> Inventory {
    let mut kit = Inventory::new();
    kit.blackjack = true;
    kit.sword = true;
    match id {
        MissionId::Tutorial => {}
        MissionId::Mansion | MissionId::Warehouse => {
            kit.bow = true;
            for kind in [ArrowKind::Broadhead, ArrowKind::Water, ArrowKind::Blunt] {
                kit.arrows[kind.index()] = ARROW_STACK_LIMIT;
            }
        }
    }
    kit
}

/// The level layout of a mission. The tutorial yard is built by the game
/// crate's own blueprint, so it has none here.
pub fn layout(id: MissionId) -> Option<Layout> {
    match id {
        MissionId::Tutorial => None,
        MissionId::Mansion => Some(mansion::layout()),
        MissionId::Warehouse => Some(warehouse::layout()),
    }
}

/// Benedikt's yard cat. She is the only one in the practice yard who has
/// never been caught.
pub const YARD_CAT: layout::AnimalDef = layout::AnimalDef {
    id: layout::AnimalId(1),
    kind: layout::AnimalKind::Cat,
    name: "Grimalkin",
    pos: crate::math::V3::new(14.75, 0.0, 9.25),
};

/// The cats and dogs of a mission's level: the yard cat in the tutorial,
/// the layout's animals in the missions.
pub fn animals(id: MissionId) -> Vec<layout::AnimalDef> {
    layout(id).map_or_else(|| vec![YARD_CAT], |l| l.animals)
}

#[cfg(test)]
mod tests;
