// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::campaign::new_mission_state;
use crate::mission::Objective;

/// The default key labels of the game, by action name.
fn keys(name: &str) -> String {
    match name {
        "move" => "W A S D",
        "forward" => "W",
        "sprint" => "Shift",
        "crouch" => "Ctrl",
        "jump" => "Space",
        "interact" => "F",
        "attack" => "Left Mouse",
        "map" => "M",
        "slot_1" => "1",
        "slot_3" => "3",
        other => return format!("<{other}>"),
    }
    .to_string()
}

/// The tutorial's mission as the game runs it: the one list in the
/// campaign data.
fn yard() -> MissionState {
    new_mission_state(MissionId::Tutorial)
}

fn at_lesson(step_index: usize) -> TutorialProgress {
    TutorialProgress {
        step_index,
        early: 0,
    }
}

/// The entries the built journal shows ticked.
fn ticked(j: &Journal) -> usize {
    j.lessons
        .iter()
        .chain(&j.tasks)
        .chain(&j.extras)
        .chain(&j.loot)
        .filter(|e| e.mark == Mark::Done)
        .count()
}

#[test]
fn ticks_count_what_the_journal_shows_ticked() {
    let mut yard_done = yard();
    yard_done.complete("spoon");
    yard_done.complete("purse");
    yard_done.add_loot(5);
    let mut job = new_mission_state(MissionId::Warehouse);
    job.complete("toll_seal");
    job.add_loot(250);
    let mut short = new_mission_state(MissionId::Mansion);
    short.add_loot(299);
    let no_target = MissionState::new(vec![Objective::new("x", "X.", false)], 0);
    let cases = [
        (MissionId::Tutorial, yard(), 0, 0),
        (MissionId::Tutorial, yard(), 4, 4),
        (MissionId::Tutorial, yard_done.clone(), 11, 14),
        // A step counter past the end ticks every lesson once.
        (MissionId::Tutorial, yard_done, 99, 14),
        // A real job ignores a stray lesson counter.
        (MissionId::Warehouse, job, 5, 2),
        (MissionId::Mansion, short, 11, 0),
        // No loot target: no loot line, so nothing to tick.
        (MissionId::Mansion, no_target, 0, 0),
    ];
    for (id, state, step, want) in cases {
        let tutorial = at_lesson(step);
        let j = journal(id, &state, &tutorial, &keys);
        assert_eq!(ticks(id, &state, &tutorial), want, "{id} {step}");
        assert_eq!(ticked(&j), want, "{id} {step}");
    }
}

#[test]
fn marks_have_plain_text_forms() {
    assert_eq!(Mark::Done.ascii(), "[x]");
    assert_eq!(Mark::Active.ascii(), "[>]");
    assert_eq!(Mark::Open.ascii(), "[ ]");
    assert_eq!(Entry::new("Sprint", Mark::Done).line(), "[x] Sprint");
}

#[test]
fn placeholders_are_filled_in_one_pass() {
    assert_eq!(fill_keys("Press {interact}.", &keys), "Press F.");
    assert_eq!(
        fill_keys("{jump}{crouch} and {map}", &keys),
        "SpaceCtrl and M"
    );
    assert_eq!(fill_keys("no keys at all", &keys), "no keys at all");
    assert_eq!(fill_keys("", &keys), "");
    // Braces around something that is not a name stay.
    assert_eq!(fill_keys("a {b c} {} {X} {", &keys), "a {b c} {} {X} {");
    assert_eq!(fill_keys("{{map}}", &keys), "{M}");
    assert_eq!(fill_keys("{slot_3}", &keys), "3");
    // A label that looks like a placeholder is not replaced again.
    let sly = |_: &str| "{map}".to_string();
    assert_eq!(fill_keys("Press {interact}", &sly), "Press {map}");
}

#[test]
fn key_labels_keep_every_visible_character() {
    // Labels with accents, combining marks, other scripts and emoji
    // sequences pass through whole, next to the text around them.
    let unicode = |name: &str| match name {
        "interact" => "e\u{301}".to_string(),
        "map" => "Карта".to_string(),
        "crouch" => "👍🏽".to_string(),
        "jump" => "🇩🇪".to_string(),
        _ => "👨‍👩‍👧".to_string(),
    };
    assert_eq!(fill_keys("[{interact}]", &unicode), "[e\u{301}]");
    assert_eq!(
        fill_keys("{map}·{crouch}·{jump}·{move}", &unicode),
        "Карта·👍🏽·🇩🇪·👨‍👩‍👧"
    );
    // Text with multi-byte characters around a placeholder.
    assert_eq!(fill_keys("Schön {map} 🤫", &unicode), "Schön Карта 🤫");
    let hint = lesson_hint(TutorialStep::Sprint, &|_| "⇧ Umschalt".to_string());
    assert_eq!(
        hint,
        "Hold ⇧ Umschalt while you walk to sprint. Fast, but loud."
    );
}

#[test]
fn lesson_hints_name_the_lesson_key_and_the_attack_key() {
    assert_eq!(
        lesson_hint(TutorialStep::LookAndMove, &keys),
        "Walk with W A S D and look around with the mouse. A few steps will do."
    );
    assert_eq!(
        lesson_hint(TutorialStep::ShootTarget, &keys),
        "Press 3 to take out the bow. Hold Left Mouse to draw, let go to shoot. Hit two straw targets."
    );
    assert_eq!(
        lesson_hint(TutorialStep::ClimbLadder, &keys),
        "Walk into the ladder with W and keep walking to climb up."
    );
    assert_eq!(
        lesson_line(TutorialStep::JumpObstacle, &keys),
        "Lesson 4 of 11: Jump onto the crates. Press Space to jump onto the crates."
    );
    for step in TutorialStep::ALL {
        let hint = lesson_hint(step, &keys);
        assert!(!hint.contains(['{', '}', '<']), "{step:?}: {hint}");
    }
}

#[test]
fn every_required_objective_has_its_own_advice() {
    let ids = |id: MissionId, state: &MissionState| -> Vec<String> {
        state
            .objectives
            .iter()
            .filter(|o| !o.optional)
            .map(|o| {
                let hint = objective_hint(id, &o.id);
                assert_ne!(hint, FALLBACK_HINT, "{id} {}", o.id);
                let filled = fill_keys(hint, &keys);
                assert!(!filled.contains(['{', '}', '<']), "{filled}");
                o.id.clone()
            })
            .collect()
    };
    assert_eq!(ids(MissionId::Tutorial, &yard()), ["spoon", "leave"]);
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        assert_eq!(ids(id, &new_mission_state(id)).len(), 2);
    }
    // The same id gets the advice of its own mission.
    assert_ne!(
        objective_hint(MissionId::Mansion, "escape"),
        objective_hint(MissionId::Warehouse, "escape")
    );
    assert_eq!(objective_hint(MissionId::Mansion, "spoon"), FALLBACK_HINT);
    assert_eq!(
        fill_keys(
            objective_hint(MissionId::Mansion, "silver_reliquary"),
            &keys
        ),
        "Take the box with F. To reach the study, walk into the walnut tree in the garden with W and climb to the balcony, or fetch the study key from the steward's desk. Do not open the box. It is a toe."
    );
}

#[test]
fn the_tutorial_starts_at_the_first_lesson() {
    let j = journal(
        MissionId::Tutorial,
        &yard(),
        &TutorialProgress::new(),
        &keys,
    );
    assert_eq!(j.title, "Old Benedikt's Practice Yard");
    assert_eq!(j.task, "Lesson 1 of 11: Look around and walk");
    assert_eq!(
        j.hint,
        "Walk with W A S D and look around with the mouse. A few steps will do."
    );
    assert_eq!(j.lessons.len(), 11);
    assert_eq!(
        j.lessons[0],
        Entry::new("1. Look around and walk", Mark::Active)
    );
    assert_eq!(j.lessons, lesson_entries(&TutorialProgress::new()));
    assert!(j.lessons[1..].iter().all(|e| e.mark == Mark::Open));
    // While a lesson runs, no objective is the task.
    assert_eq!(
        j.tasks,
        [
            Entry::new("Take Benedikt's lucky spoon", Mark::Open),
            Entry::new(
                "Leave through the gate unseen, once every lesson is done",
                Mark::Open
            ),
        ]
    );
    assert_eq!(j.extras.len(), 2);
    assert_eq!(j.loot, Some(Entry::new("Loot: 0 of 5 crowns", Mark::Open)));
    assert_eq!(ticked(&j), 0);
    assert_eq!(
        ticks(MissionId::Tutorial, &yard(), &TutorialProgress::new()),
        0
    );
    assert_eq!(
        j.lines()[..5],
        [
            "Old Benedikt's Practice Yard",
            "Now: Lesson 1 of 11: Look around and walk",
            "Hint: Walk with W A S D and look around with the mouse. A few steps will do.",
            "Lessons, in order",
            "[>] 1. Look around and walk",
        ]
    );
}

#[test]
fn lessons_tick_off_as_the_tutorial_goes_on() {
    let mut state = yard();
    state.complete("goblet");
    state.add_loot(7);
    let j = journal(MissionId::Tutorial, &state, &at_lesson(3), &keys);
    assert_eq!(j.task, "Lesson 4 of 11: Jump onto the crates");
    assert_eq!(j.hint, "Press Space to jump onto the crates.");
    let marks: Vec<Mark> = j.lessons.iter().map(|e| e.mark).collect();
    assert_eq!(
        marks[..5],
        [Mark::Done, Mark::Done, Mark::Done, Mark::Active, Mark::Open]
    );
    assert_eq!(
        j.extras[0],
        Entry::new("Find the silver goblet on the crates", Mark::Done)
    );
    assert_eq!(j.loot, Some(Entry::new("Loot: 7 of 5 crowns", Mark::Done)));
    // Three lessons, the goblet and the loot.
    assert_eq!(ticked(&j), 5);
    assert_eq!(ticks(MissionId::Tutorial, &state, &at_lesson(3)), 5);
    let lines = j.lines();
    assert!(lines.contains(&"[x] 2. Sprint".to_string()), "{lines:?}");
    assert!(lines.contains(&"Extra credit".to_string()));
    assert_eq!(
        lines.last().map(String::as_str),
        Some("[x] Loot: 7 of 5 crowns")
    );
}

#[test]
fn after_the_last_lesson_the_objectives_lead() {
    let mut state = yard();
    state.complete("spoon");
    let j = journal(MissionId::Tutorial, &state, &at_lesson(11), &keys);
    assert!(j.lessons.iter().all(|e| e.mark == Mark::Done));
    assert_eq!(
        j.task,
        "Leave through the gate unseen, once every lesson is done"
    );
    assert_eq!(
        j.hint,
        "When the other ten lessons are ticked, walk out through the gate while no guard is after you. Hold Ctrl to crouch and be less of a spectacle."
    );
    assert_eq!(
        j.tasks,
        [
            Entry::new("Take Benedikt's lucky spoon", Mark::Done),
            Entry::new(
                "Leave through the gate unseen, once every lesson is done",
                Mark::Active
            ),
        ]
    );
    state.complete("leave");
    let j = journal(MissionId::Tutorial, &state, &at_lesson(11), &keys);
    assert_eq!(j.task, ALL_DONE);
    assert_eq!(j.hint, "");
    assert!(!j.lines().iter().any(|l| l.starts_with("Hint")));
}

#[test]
fn the_mansion_ticks_the_box_and_moves_on_to_the_cart() {
    let mut state = new_mission_state(MissionId::Mansion);
    // A real job ignores the lesson counter, whatever it says.
    let j = journal(MissionId::Mansion, &state, &at_lesson(2), &keys);
    assert_eq!(j.title, "The Merchant's Mansion");
    assert_eq!(j.lessons, []);
    assert_eq!(
        j.task,
        "Steal the Silver Reliquary Box from the upstairs study."
    );
    assert!(
        j.hint
            .contains("walk into the walnut tree in the garden with W"),
        "{}",
        j.hint
    );
    assert_eq!(j.tasks[0].mark, Mark::Active);
    assert_eq!(j.tasks[1].mark, Mark::Open);
    assert_eq!(
        j.extras,
        [
            Entry::new(
                "Find the Embarrassing Love Letters hidden in the library.",
                Mark::Open
            ),
            Entry::new("Leave without anyone raising the alarm.", Mark::Open),
        ]
    );
    assert_eq!(
        j.loot,
        Some(Entry::new("Loot: 0 of 300 crowns", Mark::Open))
    );
    assert!(!j.lines().contains(&LESSONS.to_string()));
    state.complete("silver_reliquary");
    state.complete("love_letters");
    state.add_loot(120);
    let j = journal(MissionId::Mansion, &state, &TutorialProgress::new(), &keys);
    assert_eq!(
        j.tasks,
        [
            Entry::new(
                "Steal the Silver Reliquary Box from the upstairs study.",
                Mark::Done
            ),
            Entry::new("Get back to Mother Wrenna's turnip cart.", Mark::Active),
        ]
    );
    assert_eq!(j.task, "Get back to Mother Wrenna's turnip cart.");
    assert_eq!(
        j.hint,
        "Walk to Mother Wrenna's turnip cart at the west end of the street. Press M if the street has moved."
    );
    assert_eq!(j.extras[0].mark, Mark::Done);
    assert_eq!(
        j.loot,
        Some(Entry::new("Loot: 120 of 300 crowns", Mark::Open))
    );
    assert_eq!(ticked(&j), 2);
    assert!(
        j.lines()
            .contains(&"[x] Steal the Silver Reliquary Box from the upstairs study.".to_string())
    );
}

#[test]
fn the_warehouse_has_its_own_advice() {
    let mut state = new_mission_state(MissionId::Warehouse);
    let j = journal(MissionId::Warehouse, &state, &at_lesson(11), &keys);
    assert_eq!(j.title, "The Guild Warehouse");
    assert_eq!(j.task, "Steal the Harbour Toll Seal from the guild office.");
    assert!(j.hint.starts_with("Take the seal with F."), "{}", j.hint);
    assert!(j.hint.contains("walk into the alley drainpipe with W"));
    state.complete("toll_seal");
    let j = journal(MissionId::Warehouse, &state, &at_lesson(11), &keys);
    assert_eq!(
        j.hint,
        "Get down to the rowing boat at the quay steps. Press M for the way. The water is not the way."
    );
}

#[test]
fn unknown_objectives_get_the_fallback_and_no_target_means_no_loot_line() {
    let state = MissionState::new(vec![Objective::new("dance", "Dance a jig.", false)], 0);
    let j = journal(MissionId::Warehouse, &state, &at_lesson(11), &keys);
    assert_eq!(j.task, "Dance a jig.");
    assert_eq!(
        j.hint,
        "No clever advice for this one. Look around, and press M for the map."
    );
    assert_eq!(j.loot, None);
    assert_eq!(j.extras, []);
    assert_eq!(
        j.lines(),
        [
            "The Guild Warehouse",
            "Now: Dance a jig.",
            "Hint: No clever advice for this one. Look around, and press M for the map.",
            "The job",
            "[>] Dance a jig.",
        ]
    );
}

#[test]
fn static_text_lists_headings_hints_and_lessons() {
    let all = static_text();
    for s in [
        NOW,
        HINT,
        LESSONS,
        TASKS,
        EXTRAS,
        MOTTO,
        ALL_DONE,
        FALLBACK_HINT,
    ] {
        assert!(all.contains(&s), "{s}");
    }
    assert!(all.contains(&objective_hint(MissionId::Tutorial, "spoon")));
    assert!(all.contains(&objective_hint(MissionId::Warehouse, "toll_seal")));
    assert!(all.contains(&"Sneak past Gerald"));
}

#[test]
fn a_lesson_done_early_is_ticked_and_the_next_open_one_is_the_task() {
    let mut tutorial = TutorialProgress::new();
    tutorial.complete(TutorialStep::LookAndMove);
    // The bow is taken before the sprint lesson.
    tutorial.complete(TutorialStep::PickUpBow);
    let j = journal(MissionId::Tutorial, &yard(), &tutorial, &keys);
    assert_eq!(j.task, "Lesson 2 of 11: Sprint");
    assert_eq!(
        j.hint,
        "Hold Shift while you walk to sprint. Fast, but loud."
    );
    let marks: Vec<Mark> = j.lessons.iter().map(|e| e.mark).collect();
    assert_eq!(marks[..3], [Mark::Done, Mark::Active, Mark::Open]);
    assert_eq!(j.lessons[7], Entry::new("8. Take the bow", Mark::Done));
    assert_eq!(j.lessons[8].mark, Mark::Open);
    assert_eq!(ticks(MissionId::Tutorial, &yard(), &tutorial), 2);
    assert_eq!(ticked(&j), 2);
    assert_eq!(lesson_mark(TutorialStep::Sprint, &tutorial), Mark::Active);
}

#[test]
fn lesson_entries_follow_the_one_lesson_order() {
    let entries = lesson_entries(&at_lesson(11));
    let texts: Vec<String> = entries.iter().map(|e| e.text.clone()).collect();
    let expected: Vec<String> = TutorialStep::ALL
        .iter()
        .map(|s| format!("{}. {}", s.number(), s.title()))
        .collect();
    assert_eq!(texts, expected);
    assert!(entries.iter().all(|e| e.mark == Mark::Done));
}
