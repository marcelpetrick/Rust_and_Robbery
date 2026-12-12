// SPDX-License-Identifier: GPL-3.0-or-later
//! The campaign: mission order, briefings, objectives, levels and the
//! player's progress between missions.
//!
//! Missions are played in a fixed order (requirement PRD-003):
//! the tutorial, then "The Merchant's Mansion", then "The Guild Warehouse".
//! The design document is `docs/design/missions.md`.

mod build;
pub mod chests;
pub mod layout;
mod mansion;
pub mod nav;
mod profile;
mod warehouse;

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::mission::{MissionState, Objective};

pub use chests::{ChestDef, Content, Trinket, chests, trinket};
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

/// The objectives the tutorial yard really checks, in journal order. The
/// tutorial briefing lists [`mission_def`]'s own pair instead; aligning
/// the two is a separate change (decision 0002, WISH-015 item 4).
pub const YARD_OBJECTIVES: [ObjectiveDef; 4] = [
    required("spoon", "Take Benedikt's lucky spoon").with_hint(
        "Find Benedikt's lucky spoon and take it with {interact}. He has counted his spoons. Twice.",
    ),
    required("leave", "Leave through the gate unseen").with_hint(
        "Walk out through the gate while nobody is looking. Crouch with {crouch} to be less of a spectacle.",
    ),
    optional("goblet", "Find the silver goblet on the crates"),
    optional("purse", "Pocket the coin purse on the rampart"),
];

/// The objectives a level of mission `id` really runs: the yard's own
/// list in the tutorial, the briefing's list on a real job.
pub fn running_objectives(id: MissionId) -> Vec<ObjectiveDef> {
    match id {
        MissionId::Tutorial => YARD_OBJECTIVES.to_vec(),
        _ => mission_def(id).objectives,
    }
}

const NO_ALARM: ObjectiveDef = optional("no_alarm", "Leave without anyone raising the alarm.");

const TUTORIAL_BRIEFING: &str = "So you want to be a thief. Wonderful. Everyone does, until \
the first dog. This is my practice yard. It has a wall, a ladder, a candle, a bow, a straw \
target, a dummy with a better attitude than yours, and Ulf. Ulf is playing a guard today. Ulf \
takes it very seriously, so please do not laugh at his helmet. You will walk, run, crouch, jump \
and climb. You will pinch out a candle and learn why the dark is your best friend and a candle \
is a snitch. You will shoot a target, tap a dummy behind the ear, and lift my practice purse \
without Ulf noticing. Then you leave by the gate as if you were never here. Do it well and I \
will introduce you to Mother Wrenna, who buys stolen goods and pays in real coin. Do it badly \
and I will introduce you to the mop.";

const MANSION_BRIEFING: &str = "Sit down, dear, and stop dripping on my rug. Albrecht Fuchs, \
cloth merchant, owns half the docks and all of his own opinions. He keeps a Silver Reliquary \
Box in the upstairs study of his mansion on Linden Row. A client of mine wants it. Do not ask \
what is inside. I did, and the answer was a toe. A saint's toe, allegedly. Rich people collect \
the strangest feet. Bring the box, plus three hundred crowns of anything not nailed down, so \
my evening is worth it. Fuchs also hides love letters in his library; half the town would pay \
to read them, and so would I. The old walnut tree in the garden leans over the study balcony. \
The service gate key lives under a flowerpot, because of course it does. Or slip past Gustav \
at the front gate; Gustav is distracted by anything, including weather. There is a dog in the \
yard and a cook in the kitchen, and I am not sure which bites harder. My turnip cart waits at \
the west end of the street. Turnips wilt, so be quick.";

const WAREHOUSE_BRIEFING: &str = "Back again? Good. The Fuchs job made me popular, which is \
dangerous, so here is something quieter. The Harbour Guild keeps its Harbour Toll Seal in the \
office of the warehouse on the quay. Whoever holds that seal can stamp a toll receipt for any \
cargo in the city. The guild uses it to cheat captains. My client wants to use it to cheat the \
guild. I call that balance. The office sits on the upper floor, right under a skylight nobody \
has cleaned since the last king. A drainpipe in the alley goes all the way to the roof, if you \
trust drainpipes. Or use the loading door: old Ewald keeps its key on a nail outside his hut \
and sleeps beside it, which is the guild's entire security plan. The office has its own lock, \
and the foreman keeps that key on his desk. Bring the seal and two hundred and fifty crowns of \
cargo. There is a rumour of a second ledger, the one the guild shows nobody. Find it and I \
will be generous, by my standards. A rowing boat waits by the quay steps.";

/// The authored data of a mission.
pub fn mission_def(id: MissionId) -> MissionDef {
    match id {
        MissionId::Tutorial => MissionDef {
            id,
            title: "Old Benedikt's Practice Yard",
            contact: "Old Benedikt",
            briefing: TUTORIAL_BRIEFING,
            objectives: vec![
                required("practice_purse", "Lift Old Benedikt's practice purse."),
                required("leave_yard", "Leave the yard by the gate."),
            ],
            loot_target: 0,
            debrief_success: "Not bad. You only knocked over half my yard. Go and see \
Mother Wrenna. Tell her Benedikt sent you, then duck.",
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
                    "Climb the walnut tree in the garden to the study balcony: walk into the trunk with {forward}. Or fetch the study key from the steward's desk. Take the box with {interact}. Do not open it. It is a toe.",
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
                    "Climb the alley drainpipe to the skylight (walk into the pipe with {forward}), or borrow the loading door key from Ewald's nail. The office key is on the foreman's desk. Take the seal with {interact}.",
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
