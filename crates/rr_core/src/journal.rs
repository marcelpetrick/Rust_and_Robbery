// SPDX-License-Identifier: GPL-3.0-or-later
//! The thief's journal (requirement WISH-015): what to do now, a hint that
//! names the player's real keys, the job's tasks and the extras, with the
//! finished ones ticked.
//!
//! The journal is built from the running mission state, so it shows the
//! objectives the level really has. Key names come from the caller as a
//! function from an action name (`"interact"`, `"map"`...) to the label
//! of the key bound to it; the rules never name a key themselves.

use crate::campaign::{MissionId, mission_def};
use crate::mission::{MissionState, TutorialProgress, TutorialStep};

/// Heading of the current task.
pub const NOW: &str = "Now";
/// Heading of the hint.
pub const HINT: &str = "Hint";
/// Heading of the tutorial lessons.
pub const LESSONS: &str = "Lessons, in order";
/// Heading of the required objectives.
pub const TASKS: &str = "The job";
/// Heading of the optional objectives.
pub const EXTRAS: &str = "Extra credit";
/// Line under the title.
pub const MOTTO: &str = "Written in your own hand. Nobody else can read it, which is the point.";
/// The task when nothing required is left.
pub const ALL_DONE: &str = "Nothing left to do but look innocent.";
/// Hint for an objective without its own advice.
pub const FALLBACK_HINT: &str =
    "No clever advice for this one. Look around, and press {map} for the map.";

/// How far an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Finished: ticked off.
    Done,
    /// The task to do now.
    Active,
    /// Still to do.
    Open,
}

impl Mark {
    /// Plain-text form for logs and reports.
    pub fn ascii(self) -> &'static str {
        match self {
            Self::Done => "[x]",
            Self::Active => "[>]",
            Self::Open => "[ ]",
        }
    }
}

/// One line of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What to do.
    pub text: String,
    /// How far it is.
    pub mark: Mark,
}

impl Entry {
    fn new(text: impl Into<String>, mark: Mark) -> Self {
        Self {
            text: text.into(),
            mark,
        }
    }

    /// The entry as one plain-text line, for example `[x] Sprint`.
    pub fn line(&self) -> String {
        format!("{} {}", self.mark.ascii(), self.text)
    }
}

/// Everything the journal shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    /// The mission's title.
    pub title: String,
    /// The task to do now.
    pub task: String,
    /// How to do it, with the player's keys; empty when there is no task.
    pub hint: String,
    /// The tutorial lessons (empty in a real job).
    pub lessons: Vec<Entry>,
    /// The required objectives.
    pub tasks: Vec<Entry>,
    /// The optional objectives.
    pub extras: Vec<Entry>,
    /// The loot target, when the job has one.
    pub loot: Option<Entry>,
}

impl Journal {
    /// The journal as plain text, one line each, with marks such as `[x]`.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![self.title.clone(), format!("{NOW}: {}", self.task)];
        if !self.hint.is_empty() {
            out.push(format!("{HINT}: {}", self.hint));
        }
        for (heading, entries) in [
            (LESSONS, &self.lessons),
            (TASKS, &self.tasks),
            (EXTRAS, &self.extras),
        ] {
            if !entries.is_empty() {
                out.push(heading.to_string());
                out.extend(entries.iter().map(Entry::line));
            }
        }
        out.extend(self.loot.iter().map(Entry::line));
        out
    }
}

/// True for a placeholder name: lower-case ASCII letters, digits and `_`.
fn is_key_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Replaces each `{name}` in `template` with `keys(name)`, in one pass:
/// a key label that itself contains braces is never replaced again. Braces
/// around anything that is not a name stay as they are.
pub fn fill_keys(template: &str, keys: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) if is_key_name(&after[..close]) => {
                out.push_str(&keys(&after[..close]));
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The advice for an objective of a mission, with placeholders for keys:
/// the hint stored on the objective in the mission's data. Objectives
/// without their own advice get [`FALLBACK_HINT`].
pub fn objective_hint(mission: MissionId, objective: &str) -> &'static str {
    mission_def(mission)
        .objectives
        .into_iter()
        .find(|o| o.id == objective)
        .and_then(|o| o.hint)
        .unwrap_or(FALLBACK_HINT)
}

/// The hint of a tutorial lesson with the player's keys in it.
pub fn lesson_hint(step: TutorialStep, keys: &dyn Fn(&str) -> String) -> String {
    fill_keys(step.hint(), &|name| {
        if name == "key" {
            keys(step.action())
        } else {
            keys(name)
        }
    })
}

/// How far a lesson is: done (in order or early), the one to do now, or
/// still to do.
pub fn lesson_mark(step: TutorialStep, tutorial: &TutorialProgress) -> Mark {
    if tutorial.is_done(step) {
        Mark::Done
    } else if tutorial.current() == Some(step) {
        Mark::Active
    } else {
        Mark::Open
    }
}

/// Every lesson, numbered in the one lesson order ([`TutorialStep::ALL`]),
/// with its mark. The journal and the objectives panel both show these.
pub fn lesson_entries(tutorial: &TutorialProgress) -> Vec<Entry> {
    TutorialStep::ALL
        .iter()
        .map(|&step| Entry::new(step.list_entry(), lesson_mark(step, tutorial)))
        .collect()
}

/// The line that says what to learn now, with the player's keys, for
/// example "Lesson 4 of 11: Jump onto the crates. Press Space to jump
/// onto the crates." The tutorial's hint line shows it.
pub fn lesson_line(step: TutorialStep, keys: &dyn Fn(&str) -> String) -> String {
    format!("{}. {}", step.label(), lesson_hint(step, keys))
}

/// Number of entries the journal of mission `id` shows ticked: lessons
/// learned (tutorial only), objectives done and a met loot target. It grows
/// when the journal gets news. Counted straight from the state, without
/// building the journal's strings.
pub fn ticks(id: MissionId, mission: &MissionState, tutorial: &TutorialProgress) -> usize {
    let lessons = if id == MissionId::Tutorial {
        tutorial.done_count()
    } else {
        0
    };
    let objectives = mission.objectives.iter().filter(|o| o.done).count();
    let loot = usize::from(mission.loot_target > 0 && mission.loot_target_met());
    lessons + objectives + loot
}

/// Builds the journal of mission `id` from its running state. In the
/// tutorial the first open lesson is the task, with its number; after the
/// last lesson, and in a real job, the first open required objective is.
/// `keys` names the key bound to an action name.
pub fn journal(
    id: MissionId,
    mission: &MissionState,
    tutorial: &TutorialProgress,
    keys: &dyn Fn(&str) -> String,
) -> Journal {
    let lessons: Vec<Entry> = if id == MissionId::Tutorial {
        lesson_entries(tutorial)
    } else {
        Vec::new()
    };
    let lesson = tutorial.current().filter(|_| id == MissionId::Tutorial);
    let focus = mission
        .objectives
        .iter()
        .find(|o| !o.optional && !o.done)
        .filter(|_| lesson.is_none());
    let (task, hint) = match (lesson, focus) {
        (Some(step), _) => (step.label(), lesson_hint(step, keys)),
        (None, Some(o)) => (o.text.clone(), fill_keys(objective_hint(id, &o.id), keys)),
        (None, None) => (ALL_DONE.to_string(), String::new()),
    };
    let mark = |o: &crate::mission::Objective| {
        if o.done {
            Mark::Done
        } else if focus.is_some_and(|f| f.id == o.id) {
            Mark::Active
        } else {
            Mark::Open
        }
    };
    let pick = |optional: bool| -> Vec<Entry> {
        mission
            .objectives
            .iter()
            .filter(|o| o.optional == optional)
            .map(|o| Entry::new(o.text.clone(), mark(o)))
            .collect()
    };
    let loot = (mission.loot_target > 0).then(|| {
        Entry::new(
            format!(
                "Loot: {} of {} crowns",
                mission.loot_collected, mission.loot_target
            ),
            if mission.loot_target_met() {
                Mark::Done
            } else {
                Mark::Open
            },
        )
    });
    Journal {
        title: mission_def(id).title.to_string(),
        task,
        hint,
        lessons,
        tasks: pick(false),
        extras: pick(true),
        loot,
    }
}

/// Every fixed string the journal shows (for the font check).
pub fn static_text() -> Vec<&'static str> {
    let mut out = vec![
        NOW,
        HINT,
        LESSONS,
        TASKS,
        EXTRAS,
        MOTTO,
        ALL_DONE,
        FALLBACK_HINT,
    ];
    for id in MissionId::ALL {
        out.extend(
            mission_def(id)
                .objectives
                .into_iter()
                .filter_map(|o| o.hint),
        );
    }
    out.extend(TutorialStep::ALL.map(TutorialStep::title));
    out.extend(TutorialStep::ALL.map(TutorialStep::hint));
    out.extend(TutorialStep::ALL.map(TutorialStep::mentor_line));
    out
}

#[cfg(test)]
mod tests;
