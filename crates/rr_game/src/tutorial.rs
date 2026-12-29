// SPDX-License-Identifier: GPL-3.0-or-later
//! The tutorial: Old Benedikt's lessons in order, their checks, hints with
//! the player's real key bindings, the objectives panel, and mission
//! statistics.
//!
//! Each lesson ([`TutorialStep`]) is done when a check on the world state
//! passes ([`step_done`]). Every open lesson is checked each frame, so a
//! lesson the player does early is ticked at once (WISH-037); the hint
//! line always names the first open lesson, with its number. Sneaking past
//! Gerald counts only in its turn, and the last lesson, which ends the
//! tutorial, only when every other one is done.
//! "Unseen" means no guard is hunting the player (alerted, pursuing or
//! searching) at that moment; while sneaking is the lesson to do, the
//! attempt is also spoiled if any guard becomes alert, until the player
//! climbs back onto the rampart.

use crate::bridge::v3;
use crate::guards::{GuardBrain, GuardEvent, GuardInfo};
use crate::hud::{BRASS, HudLayer, PARCHMENT, SOOT, SubtitleLine, Subtitles};
use crate::input::InputBindings;
use crate::interact::{Dummy, Mission, PlayerInventory, YardState};
use crate::level::blueprint::LevelLayout;
use crate::mission_level::SelectedMission;
use crate::player::motor::{Motion, Stance};
use crate::player::{GameCommand, Phase, PlayerState};
use bevy::prelude::*;
use rr_core::campaign::MissionId;
use rr_core::inventory::Equip;
use rr_core::mission::{MissionState, TutorialProgress, TutorialStep};

/// Metres to walk for the first lesson.
pub const MOVE_DISTANCE: f32 = 2.5;
/// Radians to turn for the first lesson.
pub const TURN_ANGLE: f32 = 0.5;
/// Seconds of sprinting for the second lesson.
pub const SPRINT_SECONDS: f32 = 1.2;
/// Targets to hit in the archery lesson.
pub const TARGETS_NEEDED: usize = 2;
/// Seconds a mentor lesson line stays up.
pub const LESSON_SECONDS: f32 = 6.0;
/// Line when a sneak attempt is spoiled.
pub const SPOILED_LINE: &str =
    "Gerald saw you. Climb back up the ladder to the rampart and try again, quieter.";
/// Line when a spoiled attempt may start over.
pub const RETRY_LINE: &str = "Better. Now down the ladder and past Gerald again. Softly.";
/// World item id of the lucky spoon, the loot of the last lesson.
pub const SPOON_ID: &str = "lucky_spoon";
/// Line when the yard is left with the spoon.
pub const FAREWELL_LINE: &str = "Out with my spoon and not a whisker seen. I might even be proud.";
/// The mentor's hint the first time Gerald winds up at the player in a
/// visit to the yard, with the sword in hand (Q92, D23). Keys in braces
/// are filled with the player's own ([`rr_core::journal::fill_keys`]).
pub const BLOCK_HINT: &str = "Gerald's winding up. Hold {cancel} to put your sword in his way, before he swings. Not after. After is what bruises are for.";
/// The same hint with the sword not in hand: it names the key that takes
/// the sword up first.
pub const BLOCK_HINT_OTHER_HAND: &str = "Gerald's winding up, and your sword isn't in your hand. Press {slot_2} for the sword, then hold {cancel} to put it in his way before he swings.";

/// Tutorial progress.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tutorial(pub TutorialProgress);

/// Running totals the lesson checks need.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct LessonTracker {
    /// Metres walked during the current lesson.
    pub walked: f32,
    /// Radians turned during the current lesson.
    pub turned: f32,
    /// Seconds sprinted during the current lesson.
    pub sprinted: f32,
    /// Last feet position.
    pub last_pos: Option<Vec3>,
    /// Last yaw.
    pub last_yaw: Option<f32>,
    /// Step index whose line was announced.
    pub announced: Option<usize>,
    /// The sneaking attempt was spoiled.
    pub spoiled: bool,
    /// The block hint was shown in this visit. Not saved, so after a load
    /// it may come once more.
    pub block_hint_shown: bool,
}

/// Objectives panel shown.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ObjectivesShown(pub bool);

/// What the lesson checks look at.
// A flat snapshot of independent yes/no observations, one per lesson check;
// it is not a state machine, so the flags are clearer than an enum.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facts {
    /// Metres walked this lesson.
    pub walked: f32,
    /// Radians turned this lesson.
    pub turned: f32,
    /// Seconds sprinted this lesson.
    pub sprinted: f32,
    /// Feet position.
    pub feet: Vec3,
    /// Crouching.
    pub crouched: bool,
    /// Standing on something.
    pub grounded: bool,
    /// Has put out a light.
    pub doused: bool,
    /// Carries the bow.
    pub has_bow: bool,
    /// Distinct straw targets hit.
    pub targets_hit: usize,
    /// The dummy lies on the ground.
    pub dummy_down: bool,
    /// Carries the lucky spoon.
    pub has_spoon: bool,
    /// A guard is hunting the player now.
    pub hunted: bool,
    /// The sneaking attempt was spoiled.
    pub spoiled: bool,
    /// Gate exit box.
    pub exit: crate::collision::Aabb,
}

/// In the low tunnel.
pub fn in_tunnel(p: Vec3) -> bool {
    (-6.6..=-5.4).contains(&p.x) && (-1.6..=1.6).contains(&p.z)
}

/// On top of the crate stack.
pub fn on_crates(p: Vec3) -> bool {
    (2.0..=6.2).contains(&p.x) && (-7.7..=-6.3).contains(&p.z) && p.y >= 0.85
}

/// On the rampart walk.
pub fn on_rampart(p: Vec3) -> bool {
    p.x > 17.6 && p.y > 3.9
}

/// Behind the archery butts' line, past Gerald's patrol.
pub fn past_the_guard(p: Vec3) -> bool {
    p.x > 14.5 && p.z < -11.0 && p.y < 1.0
}

/// True when the facts complete the lesson.
pub fn step_done(step: TutorialStep, f: &Facts) -> bool {
    match step {
        TutorialStep::LookAndMove => f.walked >= MOVE_DISTANCE && f.turned >= TURN_ANGLE,
        TutorialStep::Sprint => f.sprinted >= SPRINT_SECONDS,
        TutorialStep::CrouchUnder => f.crouched && in_tunnel(f.feet),
        TutorialStep::JumpObstacle => f.grounded && on_crates(f.feet),
        TutorialStep::ClimbLadder => on_rampart(f.feet),
        TutorialStep::DouseLight => f.doused,
        TutorialStep::SneakPastGuard => past_the_guard(f.feet) && !f.spoiled && !f.hunted,
        TutorialStep::PickUpBow => f.has_bow,
        TutorialStep::ShootTarget => f.targets_hit >= TARGETS_NEEDED,
        TutorialStep::Blackjack => f.dummy_down,
        TutorialStep::GrabLootAndLeave => {
            f.has_spoon && !f.hunted && f.exit.contains(f.feet + Vec3::Y * 0.5)
        }
    }
}

/// The hint for a lesson with the player's keys in it, filled the same
/// way as every journal hint ([`rr_core::journal::fill_keys`]).
pub fn hint_for(step: TutorialStep, bindings: &InputBindings) -> String {
    rr_core::journal::lesson_hint(step, &|name| bindings.label_for_name(name))
}

/// The block hint with the player's keys, for a player with the sword in
/// hand or not ([`BLOCK_HINT`], [`BLOCK_HINT_OTHER_HAND`]).
pub fn block_hint(sword_in_hand: bool, bindings: &InputBindings) -> String {
    let template = if sword_in_hand {
        BLOCK_HINT
    } else {
        BLOCK_HINT_OTHER_HAND
    };
    rr_core::journal::fill_keys(template, &|name| bindings.label_for_name(name))
}

/// Whether the block hint is due: Gerald `winds_up` at the player and it
/// was not shown yet in this visit.
pub fn block_hint_due(tracker: &LessonTracker, winds_up: bool) -> bool {
    winds_up && !tracker.block_hint_shown
}

/// The hint line: the lesson to do now, with its number, and how to do it
/// with the player's keys.
pub fn hint_line(step: TutorialStep, bindings: &InputBindings) -> String {
    rr_core::journal::lesson_line(step, &|name| bindings.label_for_name(name))
}

/// Seconds as "m:ss".
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).floor() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Lines of the objectives panel: the numbered lessons from the same list
/// as the journal ([`rr_core::journal::lesson_entries`]), then the job's
/// tasks and extras under the journal's headings.
pub fn objectives_text(progress: &TutorialProgress, mission: &MissionState) -> String {
    use rr_core::journal::{EXTRAS, Entry, LESSONS, Mark, TASKS, lesson_entries};
    let mut out = Vec::new();
    // A real job has no lessons (they start out complete there), and a
    // finished yard needs no list of them either.
    if !progress.is_complete() {
        out.push(LESSONS.to_string());
        out.extend(lesson_entries(progress).iter().map(Entry::line));
        out.push(String::new());
    }
    for (heading, optional) in [(TASKS, false), (EXTRAS, true)] {
        out.push(heading.to_string());
        for o in mission.objectives.iter().filter(|o| o.optional == optional) {
            let mark = if o.done { Mark::Done } else { Mark::Open };
            out.push(
                Entry {
                    text: o.text.clone(),
                    mark,
                }
                .line(),
            );
        }
    }
    out.push(String::new());
    out.push(format!(
        "Loot: {} crowns | Time {}",
        mission.loot_collected,
        clock(mission.elapsed)
    ));
    out.join("\n")
}

/// The lessons the facts complete this frame, in lesson order: every open
/// lesson whose check passes and that may count now, the one to do or one
/// that may be done early (see [`TutorialStep::can_be_done_early`]).
pub fn lessons_done(progress: &TutorialProgress, facts: &Facts) -> Vec<TutorialStep> {
    TutorialStep::ALL
        .into_iter()
        .filter(|&s| !progress.is_done(s) && step_done(s, facts))
        .filter(|&s| s.can_be_done_early() || progress.current() == Some(s))
        .collect()
}

/// Tracks the lesson totals and advances lessons.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn advance_lessons(
    time: Res<Time>,
    mut phase: ResMut<Phase>,
    state: Res<PlayerState>,
    layout: Res<LevelLayout>,
    inventory: Res<PlayerInventory>,
    yard: Res<YardState>,
    dummies: Query<&Dummy>,
    mut guards: Query<(&mut GuardBrain, &GuardInfo)>,
    mut tutorial: ResMut<Tutorial>,
    mut tracker: ResMut<LessonTracker>,
    mut mission: ResMut<Mission>,
    mut subtitles: ResMut<Subtitles>,
) {
    if !phase.is_playing() {
        return;
    }
    let dt = time.delta_secs();
    mission.0.tick(dt);
    let feet = state.position();
    if let Some(last) = tracker.last_pos {
        tracker.walked += last.xz().distance(feet.xz());
    }
    if let Some(last) = tracker.last_yaw {
        let d = (state.yaw - last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        tracker.turned += d.abs();
    }
    if state.motion() == Motion::Running {
        tracker.sprinted += dt;
    }
    tracker.last_pos = Some(feet);
    tracker.last_yaw = Some(state.yaw);
    let hunted = guards.iter().any(|(g, _)| g.0.state.is_alert());
    let Some(step) = tutorial.0.current() else {
        return;
    };
    // The spoiled and retry lines belong to sneaking while it is the
    // lesson to do.
    if step == TutorialStep::SneakPastGuard {
        if hunted && !tracker.spoiled {
            tracker.spoiled = true;
            subtitles.clear_mentor();
            subtitles.push(SubtitleLine::mentor(SPOILED_LINE, LESSON_SECONDS));
        } else if tracker.spoiled && !hunted && on_rampart(feet) {
            tracker.spoiled = false;
            subtitles.clear_mentor();
            subtitles.push(SubtitleLine::mentor(RETRY_LINE, LESSON_SECONDS));
        }
    }
    let facts = Facts {
        walked: tracker.walked,
        turned: tracker.turned,
        sprinted: tracker.sprinted,
        feet,
        crouched: state.stance() == Stance::Crouching,
        grounded: state.grounded(),
        doused: yard.doused_by_player,
        has_bow: inventory.0.bow,
        targets_hit: yard.targets_hit.len(),
        dummy_down: dummies.iter().any(|d| d.down),
        // By item id, so a renamed spoon cannot break the last lesson.
        has_spoon: yard.collected.contains(SPOON_ID),
        hunted,
        spoiled: tracker.spoiled,
        exit: layout.exit,
    };
    let done = lessons_done(&tutorial.0, &facts);
    for &lesson in &done {
        tutorial.0.complete(lesson);
    }
    if done.contains(&TutorialStep::SneakPastGuard) {
        // Lesson over: Gerald takes up his post by the gate.
        for (mut g, info) in &mut guards {
            if info.name == "Gerald" {
                g.0.patrol = layout.gate_patrol.iter().map(|p| v3(*p)).collect();
                g.0.patrol_index = 0;
                // A wait at a post of the old round does not count here.
                g.0.wait_timer = 0.0;
            }
        }
    }
    if tutorial.0.is_complete() {
        mission.0.complete("leave");
        subtitles.clear_mentor();
        subtitles.push(SubtitleLine::mentor(FAREWELL_LINE, LESSON_SECONDS));
        *phase = Phase::Complete;
    }
}

/// Announces the current lesson's line once.
pub fn announce_lesson(
    tutorial: Res<Tutorial>,
    mut tracker: ResMut<LessonTracker>,
    mut subtitles: ResMut<Subtitles>,
) {
    let index = tutorial.0.step_index;
    if tracker.announced == Some(index) {
        return;
    }
    tracker.announced = Some(index);
    if let Some(step) = tutorial.0.current() {
        subtitles.clear_mentor();
        subtitles.push(SubtitleLine::mentor(step.mentor_line(), LESSON_SECONDS));
    }
}

/// The mentor's block hint (Q92, D23): the first time in a visit to the
/// yard that Gerald begins a wind-up at the player, the line says how to
/// block, with the player's keys, and names the sword's key too when the
/// sword is not in hand. It replaces the mentor line on screen, as it
/// matters for the next 0.6 s.
pub fn hint_block(
    mut events: MessageReader<GuardEvent>,
    guards: Query<&GuardInfo>,
    selected: Res<SelectedMission>,
    inventory: Res<PlayerInventory>,
    bindings: Res<InputBindings>,
    mut tracker: ResMut<LessonTracker>,
    mut subtitles: ResMut<Subtitles>,
) {
    let gerald = |e: Entity| guards.get(e).is_ok_and(|i| i.name == "Gerald");
    let winds_up = events
        .read()
        .any(|e| matches!(*e, GuardEvent::WindUp(g) if gerald(g)));
    if selected.0 != MissionId::Tutorial || !block_hint_due(&tracker, winds_up) {
        return;
    }
    tracker.block_hint_shown = true;
    let line = block_hint(inventory.0.selected == Some(Equip::Sword), &bindings);
    subtitles.clear_mentor();
    subtitles.push(SubtitleLine::mentor(&line, LESSON_SECONDS));
}

/// Counts alarms for the mission statistics.
pub fn count_alarms(mut events: MessageReader<GuardEvent>, mut mission: ResMut<Mission>) {
    for e in events.read() {
        if matches!(e, GuardEvent::Alarm(_)) {
            mission.0.record_alarm();
        }
    }
}

/// Marks the lesson hint text.
#[derive(Component, Debug, Clone, Copy)]
pub struct HintText;

/// Marks the objectives panel.
#[derive(Component, Debug, Clone, Copy)]
pub struct ObjectivesPanel;

/// Marks the objectives text.
#[derive(Component, Debug, Clone, Copy)]
pub struct ObjectivesText;

/// Builds the hint line and the objectives panel.
pub fn spawn_tutorial_ui(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(17.0),
        TextColor(PARCHMENT.with_alpha(0.85)),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute,
            top: px(14),
            left: percent(20),
            width: percent(60),
            justify_content: JustifyContent::Center,
            ..default()
        },
        HintText,
        HudLayer,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(48),
            padding: UiRect::all(px(12)),
            border: UiRect::all(px(1)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(SOOT),
        BorderColor::all(BRASS),
        ObjectivesPanel,
        HudLayer,
        children![(
            Text::new(""),
            TextFont::from_font_size(16.0),
            TextColor(PARCHMENT),
            ObjectivesText,
        )],
    ));
}

/// Updates the hint and the objectives panel.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // UI reads many things.
pub fn update_tutorial_ui(
    mut cmds: MessageReader<GameCommand>,
    mut shown: ResMut<ObjectivesShown>,
    tutorial: Res<Tutorial>,
    mission: Res<Mission>,
    bindings: Res<InputBindings>,
    mut hint: Query<&mut Text, (With<HintText>, Without<ObjectivesText>)>,
    mut panel: Query<&mut Node, With<ObjectivesPanel>>,
    mut list: Query<&mut Text, (With<ObjectivesText>, Without<HintText>)>,
) {
    for c in cmds.read() {
        if *c == GameCommand::ToggleInventory {
            shown.0 = !shown.0;
        }
    }
    let line = tutorial
        .0
        .current()
        .map_or_else(String::new, |s| hint_line(s, &bindings));
    for mut t in &mut hint {
        crate::hud::set_text(&mut t, &line);
    }
    let display = if shown.0 {
        Display::Flex
    } else {
        Display::None
    };
    for mut n in &mut panel {
        if n.display != display {
            n.display = display;
        }
    }
    if shown.0 {
        let text = objectives_text(&tutorial.0, &mission.0);
        for mut t in &mut list {
            crate::hud::set_text(&mut t, &text);
        }
    }
}

/// System set of the lesson checks in `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct TutorialUpdate;

/// The tutorial.
#[derive(Debug, Default)]
pub struct TutorialPlugin;

impl Plugin for TutorialPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tutorial>()
            .init_resource::<LessonTracker>()
            .init_resource::<ObjectivesShown>()
            .add_systems(Startup, spawn_tutorial_ui)
            .add_systems(
                FixedUpdate,
                (count_alarms, advance_lessons, hint_block)
                    .chain()
                    .in_set(TutorialUpdate)
                    .after(crate::guards::GuardUpdate),
            )
            .add_systems(
                Update,
                (
                    announce_lesson.before(crate::hud::update_subtitles),
                    update_tutorial_ui,
                ),
            );
    }
}

#[cfg(test)]
mod tests;
