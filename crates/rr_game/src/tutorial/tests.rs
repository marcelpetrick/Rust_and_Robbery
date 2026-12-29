// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::collision::Aabb;
use crate::testing::{game_app, place, run};
use crate::text::tests::assert_font_safe;
use rr_core::ai::AwarenessState;

fn facts() -> Facts {
    Facts {
        walked: 0.0,
        turned: 0.0,
        sprinted: 0.0,
        feet: Vec3::ZERO,
        crouched: false,
        grounded: true,
        doused: false,
        has_bow: false,
        targets_hit: 0,
        dummy_down: false,
        has_spoon: false,
        hunted: false,
        spoiled: false,
        exit: Aabb {
            min: Vec3::new(-1.8, 0.0, 13.6),
            max: Vec3::new(1.8, 3.0, 15.0),
        },
    }
}

#[test]
fn each_lesson_has_a_check_with_both_outcomes() {
    use TutorialStep as S;
    let f = facts();
    for step in TutorialStep::ALL {
        assert!(!step_done(step, &f), "{step:?} done with nothing");
    }
    let moved = Facts {
        walked: MOVE_DISTANCE,
        turned: TURN_ANGLE,
        ..f
    };
    assert!(step_done(S::LookAndMove, &moved));
    assert!(!step_done(
        S::LookAndMove,
        &Facts {
            turned: 0.1,
            ..moved
        }
    ));
    assert!(step_done(S::Sprint, &Facts { sprinted: 1.3, ..f }));
    let tunnel = Facts {
        feet: Vec3::new(-6.0, 0.0, 0.0),
        crouched: true,
        ..f
    };
    assert!(step_done(S::CrouchUnder, &tunnel));
    assert!(!step_done(
        S::CrouchUnder,
        &Facts {
            crouched: false,
            ..tunnel
        }
    ));
    let crate_top = Facts {
        feet: Vec3::new(2.5, 0.9, -7.0),
        ..f
    };
    assert!(step_done(S::JumpObstacle, &crate_top));
    assert!(!step_done(
        S::JumpObstacle,
        &Facts {
            grounded: false,
            ..crate_top
        }
    ));
    assert!(step_done(
        S::ClimbLadder,
        &Facts {
            feet: Vec3::new(18.0, 4.0, 0.0),
            ..f
        }
    ));
    assert!(step_done(S::DouseLight, &Facts { doused: true, ..f }));
    let past = Facts {
        feet: Vec3::new(15.5, 0.0, -12.5),
        ..f
    };
    assert!(step_done(S::SneakPastGuard, &past));
    assert!(!step_done(
        S::SneakPastGuard,
        &Facts {
            spoiled: true,
            ..past
        }
    ));
    assert!(!step_done(
        S::SneakPastGuard,
        &Facts {
            hunted: true,
            ..past
        }
    ));
    assert!(step_done(S::PickUpBow, &Facts { has_bow: true, ..f }));
    assert!(!step_done(
        S::ShootTarget,
        &Facts {
            targets_hit: 1,
            ..f
        }
    ));
    assert!(step_done(
        S::ShootTarget,
        &Facts {
            targets_hit: 2,
            ..f
        }
    ));
    assert!(step_done(
        S::Blackjack,
        &Facts {
            dummy_down: true,
            ..f
        }
    ));
    let out = Facts {
        feet: Vec3::new(0.0, 0.0, 14.0),
        has_spoon: true,
        ..f
    };
    assert!(step_done(S::GrabLootAndLeave, &out));
    assert!(!step_done(
        S::GrabLootAndLeave,
        &Facts {
            hunted: true,
            ..out
        }
    ));
    assert!(!step_done(
        S::GrabLootAndLeave,
        &Facts {
            has_spoon: false,
            ..out
        }
    ));
}

#[test]
fn zones_have_edges() {
    assert!(in_tunnel(Vec3::new(-6.6, 0.0, 1.6)));
    assert!(!in_tunnel(Vec3::new(-6.7, 0.0, 0.0)));
    assert!(!on_crates(Vec3::new(3.0, 0.8, -7.0)));
    assert!(!on_rampart(Vec3::new(17.5, 4.0, 0.0)));
    assert!(!past_the_guard(Vec3::new(15.0, 0.0, -10.5)));
    assert!(!past_the_guard(Vec3::new(15.0, 4.0, -12.0)));
}

#[test]
fn texts_use_real_keys_and_the_font() {
    let b = InputBindings::default();
    assert_eq!(
        hint_for(TutorialStep::LookAndMove, &b),
        "Walk with W A S D and look around with the mouse. A few steps will do."
    );
    assert_eq!(
        hint_for(TutorialStep::ShootTarget, &b),
        "Press 3 to take out the bow. Hold Left Mouse to draw, let go to shoot. Hit two straw targets."
    );
    assert_eq!(
        hint_line(TutorialStep::Blackjack, &b),
        "Lesson 10 of 11: Blackjack the dummy from behind. Press 1 to take out the blackjack. \
Walk up behind the dummy and press Left Mouse."
    );
    for step in TutorialStep::ALL {
        assert_font_safe(&hint_for(step, &b));
        assert_font_safe(&hint_line(step, &b));
        assert_font_safe(step.mentor_line());
        assert_font_safe(step.title());
    }
    for line in [SPOILED_LINE, RETRY_LINE, FAREWELL_LINE] {
        assert_font_safe(line);
    }
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(125.9), "2:05");
    assert_eq!(clock(-3.0), "0:00");
}

#[test]
fn the_panel_marks_done_current_and_open() {
    let mut p = TutorialProgress::new();
    p.complete(TutorialStep::LookAndMove);
    // Done early: ticked, while the sprint stays the lesson to do.
    p.complete(TutorialStep::PickUpBow);
    let mut m = crate::interact::tutorial_mission();
    m.complete("goblet");
    m.add_loot(120);
    m.elapsed = 61.0;
    let text = objectives_text(&p, &m);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "Lessons, in order");
    assert_eq!(lines[1], "[x] 1. Look around and walk");
    assert_eq!(lines[2], "[>] 2. Sprint");
    assert_eq!(lines[3], "[ ] 3. Crouch through the tunnel");
    assert_eq!(lines[8], "[x] 8. Take the bow");
    // The same lesson entries as the journal (one source, WISH-037).
    let journal =
        rr_core::journal::journal(rr_core::campaign::MissionId::Tutorial, &m, &p, &|_| {
            String::new()
        });
    let listed: Vec<String> = journal
        .lessons
        .iter()
        .map(rr_core::journal::Entry::line)
        .collect();
    assert_eq!(lines[1..12], listed);
    assert_eq!(lines[13], "The job");
    assert_eq!(lines[14], "[ ] Take Benedikt's lucky spoon");
    assert_eq!(lines[16], "Extra credit");
    assert_eq!(lines[17], "[x] Find the silver goblet on the crates");
    assert!(text.ends_with("Loot: 120 crowns | Time 1:01"));
    assert_font_safe(&text);
}

#[test]
fn early_lessons_tick_at_once_and_the_last_waits() {
    use TutorialStep as S;
    let f = facts();
    let p = TutorialProgress::new();
    // Holding the bow and standing on the crates while learning to walk.
    let early = Facts {
        has_bow: true,
        feet: Vec3::new(2.5, 0.9, -7.0),
        ..f
    };
    assert_eq!(lessons_done(&p, &early), [S::JumpObstacle, S::PickUpBow]);
    // Out through the gate with the spoon: not yet, other lessons are open.
    let out = Facts {
        feet: Vec3::new(0.0, 0.0, 14.0),
        has_spoon: true,
        ..f
    };
    assert_eq!(lessons_done(&p, &out), []);
    let mut last = TutorialProgress::new();
    for s in &S::ALL[..S::ALL.len() - 1] {
        last.complete(*s);
    }
    assert_eq!(lessons_done(&last, &out), [S::LAST]);
    // Behind the archery butts unseen before its turn: sneaking waits.
    let behind = Facts {
        feet: Vec3::new(15.5, 0.0, -12.5),
        ..f
    };
    assert_eq!(lessons_done(&p, &behind), []);
    let mut sneak = TutorialProgress::new();
    for s in &S::ALL[..6] {
        sneak.complete(*s);
    }
    assert_eq!(lessons_done(&sneak, &behind), [S::SneakPastGuard]);
    // Done lessons are not done again.
    let mut done = TutorialProgress::new();
    done.complete(S::PickUpBow);
    assert_eq!(lessons_done(&done, &early), [S::JumpObstacle]);
}

fn step(app: &App) -> Option<TutorialStep> {
    app.world().resource::<Tutorial>().0.current()
}

#[test]
fn the_first_lessons_follow_the_player() {
    let mut app = game_app();
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Subtitles>().current_text().unwrap(),
        format!("Benedikt: {}", TutorialStep::LookAndMove.mentor_line())
    );
    let hint = app
        .world_mut()
        .query_filtered::<&Text, With<HintText>>()
        .single(app.world())
        .unwrap()
        .0
        .clone();
    assert_eq!(
        hint,
        "Lesson 1 of 11: Look around and walk. Walk with W A S D and look around with the mouse. A few steps will do."
    );
    // Walk out of the shed while turning.
    for i in 0..30 {
        let p = Vec3::new(-16.4, 0.0, -12.0 + i as f32 * 0.1);
        place(
            &mut app,
            p,
            p + Vec3::new((i as f32 * 0.1).sin(), 1.6, -1.0),
        );
        run(&mut app, 1);
    }
    assert_eq!(step(&app), Some(TutorialStep::Sprint));
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Subtitles>().current_text().unwrap(),
        format!("Benedikt: {}", TutorialStep::Sprint.mentor_line())
    );
    // The objectives panel opens with Tab.
    crate::testing::command(&mut app, GameCommand::ToggleInventory);
    run(&mut app, 1);
    assert!(app.world().resource::<ObjectivesShown>().0);
    let panel = app
        .world_mut()
        .query_filtered::<&Text, With<ObjectivesText>>()
        .single(app.world())
        .unwrap()
        .0
        .clone();
    assert!(panel.contains("[>] 2. Sprint"));
}

#[test]
fn sneaking_is_spoiled_by_an_alert_and_retried_from_the_rampart() {
    let mut app = game_app();
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 6;
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    {
        // Gerald lost sight of the player and starts searching.
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        brain.0.state = AwarenessState::Pursuit;
        brain.0.last_known = Some(rr_core::math::V3::new(10.0, 1.6, -9.0));
    }
    place(
        &mut app,
        Vec3::new(15.5, 0.0, -12.5),
        Vec3::new(15.5, 1.0, -14.0),
    );
    run(&mut app, 2);
    assert!(app.world().resource::<LessonTracker>().spoiled);
    assert_eq!(step(&app), Some(TutorialStep::SneakPastGuard));
    {
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        brain.0.state = AwarenessState::Routine;
        brain.0.suspicion = 0.0;
    }
    run(&mut app, 2);
    assert!(
        app.world().resource::<LessonTracker>().spoiled,
        "still spoiled down here"
    );
    place(
        &mut app,
        Vec3::new(18.5, 4.0, 0.0),
        Vec3::new(18.5, 4.0, -5.0),
    );
    run(&mut app, 2);
    assert!(!app.world().resource::<LessonTracker>().spoiled);
    place(
        &mut app,
        Vec3::new(15.5, 0.0, -12.5),
        Vec3::new(15.5, 1.0, -14.0),
    );
    run(&mut app, 2);
    assert_eq!(step(&app), Some(TutorialStep::PickUpBow));
    let patrol = app.world().get::<GuardBrain>(g).unwrap().0.patrol.clone();
    let gate = app.world().resource::<LevelLayout>().gate_patrol.clone();
    assert_eq!(patrol, gate.iter().map(|p| v3(*p)).collect::<Vec<_>>());
}

#[test]
fn leaving_with_the_spoon_completes_the_mission() {
    let mut app = game_app();
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 10;
    // The last lesson checks the spoon by its item id.
    app.world_mut()
        .resource_mut::<YardState>()
        .collected
        .insert(SPOON_ID.to_string());
    // An alarm is counted, but does not change the reward.
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(GuardEvent::Alarm(g));
    place(
        &mut app,
        Vec3::new(0.0, 0.0, 14.3),
        Vec3::new(0.0, 1.0, 20.0),
    );
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Phase>(), Phase::Complete);
    let m = app.world().resource::<Mission>().0.clone();
    assert!(m.objective("leave").unwrap().done);
    assert_eq!(m.alarms_raised, 1);
    assert!(app.world().resource::<Tutorial>().0.is_complete());
    let elapsed = m.elapsed;
    run(&mut app, 10);
    assert!(
        (app.world().resource::<Mission>().0.elapsed - elapsed).abs() < f32::EPSILON,
        "clock stops"
    );
}

#[test]
fn the_mission_clock_stops_while_paused() {
    let mut app = game_app();
    run(&mut app, 30);
    let started = app.world().resource::<Mission>().0.elapsed;
    assert!(started > 0.4, "{started}");
    app.insert_resource(crate::player::Overlay::Pause);
    run(&mut app, 1);
    let paused_at = app.world().resource::<Mission>().0.elapsed;
    run(&mut app, 120);
    assert!(
        (app.world().resource::<Mission>().0.elapsed - paused_at).abs() < f32::EPSILON,
        "the clock ran on while paused"
    );
    app.insert_resource(crate::player::Overlay::None);
    run(&mut app, 61);
    let resumed = app.world().resource::<Mission>().0.elapsed - paused_at;
    assert!((resumed - 1.0).abs() < 0.02, "{resumed}");
}

#[test]
fn a_job_panel_has_no_lessons() {
    let mut p = TutorialProgress::new();
    p.step_index = TutorialStep::ALL.len();
    let m = crate::interact::tutorial_mission();
    let text = objectives_text(&p, &m);
    assert!(text.starts_with("The job\n"), "{text}");
    assert!(!text.contains("Lessons"));
}

#[test]
fn the_last_lesson_and_the_required_objectives_match_the_level_data() {
    // WISH-037: the yard really has the spoon the last lesson and the
    // `spoon` objective ask for, and the gate exit the check uses.
    let layout = crate::level::blueprint::practice_yard().layout;
    let spoon = layout.spot(SPOON_ID).expect("the yard has the lucky spoon");
    assert_eq!(crate::interact::objective_for(SPOON_ID), Some("spoon"));
    let required: Vec<String> = crate::interact::tutorial_mission()
        .objectives
        .iter()
        .filter(|o| !o.optional)
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(required, ["spoon", "leave"]);
    // The spoon lies near the gate, as its hint says.
    assert!(spoon.distance(layout.exit.center()) < 8.0, "{spoon}");
    let mut last = TutorialProgress::new();
    for s in &TutorialStep::ALL[..TutorialStep::ALL.len() - 1] {
        last.complete(*s);
    }
    let at_gate = Facts {
        feet: Vec3::new(
            layout.exit.center().x,
            layout.exit.min.y,
            layout.exit.center().z,
        ),
        has_spoon: true,
        exit: layout.exit,
        ..facts()
    };
    assert_eq!(lessons_done(&last, &at_gate), [TutorialStep::LAST]);
}

#[test]
fn only_gerald_moves_to_the_gate_when_the_sneaking_is_done() {
    let mut app = game_app();
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 6;
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let mut brain = app.world().get::<GuardBrain>(g).unwrap().clone();
    let mut info = app.world().get::<GuardInfo>(g).unwrap().clone();
    let post = vec![rr_core::math::V3::new(1.0, 1.6, 2.0)];
    brain.0.patrol.clone_from(&post);
    info.name = "Edwin".to_string();
    let edwin = app.world_mut().spawn((brain, info)).id();
    place(
        &mut app,
        Vec3::new(15.5, 0.0, -12.5),
        Vec3::new(15.5, 1.0, -14.0),
    );
    run(&mut app, 2);
    assert_eq!(step(&app), Some(TutorialStep::PickUpBow));
    let gate = app.world().resource::<LevelLayout>().gate_patrol.clone();
    let gate: Vec<_> = gate.iter().map(|p| v3(*p)).collect();
    assert_eq!(app.world().get::<GuardBrain>(g).unwrap().0.patrol, gate);
    assert_eq!(app.world().get::<GuardBrain>(edwin).unwrap().0.patrol, post);
}

#[test]
fn only_alarms_count_as_alarms() {
    let mut app = game_app();
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(GuardEvent::Hit(g));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Mission>().0.alarms_raised, 0);
    app.world_mut().write_message(GuardEvent::Alarm(g));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Mission>().0.alarms_raised, 1);
}

#[test]
fn gerald_waiting_at_a_post_when_the_lesson_ends_walks_to_the_first_gate_post() {
    let mut app = game_app();
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 6;
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    // He has waited at a post of his round for a second.
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .wait_timer = 1.0;
    place(
        &mut app,
        Vec3::new(15.5, 0.0, -12.5),
        Vec3::new(15.5, 1.0, -14.0),
    );
    run(&mut app, 2);
    assert_eq!(step(&app), Some(TutorialStep::PickUpBow));
    let gate = app.world().resource::<LevelLayout>().gate_patrol[0];
    let brain = &app.world().get::<GuardBrain>(g).unwrap().0;
    let away = Vec3::new(brain.pos.x - gate.x, 0.0, brain.pos.z - gate.z).length();
    assert!(away > 1.0, "far from it: {away} m");
    // His wait was for the old post: he walks to the gate's first post.
    assert_eq!(brain.patrol_index, 0);
    assert_eq!(brain.wait_timer, 0.0);
    let intent = app.world().get::<crate::guards::GuardIntent>(g).unwrap();
    assert_eq!(intent.goal, Some(gate));
}

#[test]
fn the_block_hint_names_the_players_keys() {
    let mut b = InputBindings::default();
    assert_eq!(
        block_hint(true, &b),
        "Gerald's winding up. Hold Right Mouse to put your sword in his way, before he swings. \
Not after. After is what bruises are for."
    );
    assert_eq!(
        block_hint(false, &b),
        "Gerald's winding up, and your sword isn't in your hand. Press 2 for the sword, then hold \
Right Mouse to put it in his way before he swings."
    );
    b.rebind(
        crate::input::Action::Cancel,
        crate::input::Binding::Key(KeyCode::KeyQ),
    );
    b.rebind(
        crate::input::Action::Slot2,
        crate::input::Binding::Key(KeyCode::KeyX),
    );
    assert!(block_hint(true, &b).contains("Hold Q to put"));
    assert!(block_hint(false, &b).contains("Press X for the sword, then hold Q to put"));
    for line in [BLOCK_HINT, BLOCK_HINT_OTHER_HAND] {
        assert_font_safe(line);
    }
    for sword in [true, false] {
        assert_font_safe(&block_hint(sword, &b));
    }
}

#[test]
fn the_block_hint_is_due_once_when_gerald_winds_up() {
    let mut tracker = LessonTracker::default();
    assert!(!tracker.block_hint_shown, "each visit starts without it");
    assert!(!block_hint_due(&tracker, false));
    assert!(block_hint_due(&tracker, true));
    tracker.block_hint_shown = true;
    assert!(!block_hint_due(&tracker, true));
    assert!(!block_hint_due(&tracker, false));
}

#[test]
fn the_sneak_retry_finds_gerald_on_his_round_after_he_kept_away() {
    // The sneak is spoiled and the player climbs to the rampart, as the
    // mentor says. No cell of Gerald's floor reaches him 4 m up, so Gerald
    // keeps away until the clock of his hunt runs out, goes back on guard
    // with the give-up mark, and the retry line comes (combat design 6.4).
    let mut app = game_app();
    app.world_mut().resource_mut::<Tutorial>().0.step_index = 6;
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let rampart = Vec3::new(18.5, 4.0, 0.0);
    let below = Vec3::new(14.0, 0.0, 0.0);
    place(&mut app, rampart, below + Vec3::Y * 1.6);
    app.world_mut().spawn((
        Transform::from_translation(rampart + Vec3::new(0.0, 1.2, 0.5)),
        crate::level::GameLight {
            id: 97,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    let eye = {
        let b = &app.world().get::<GuardBrain>(g).unwrap().0;
        b.pos.y - app.world().get::<Transform>(g).unwrap().translation.y
    };
    *app.world_mut().get_mut::<Transform>(g).unwrap() = Transform::from_translation(below)
        .with_rotation(Quat::from_rotation_y(crate::guards::yaw_towards(Vec3::X)));
    {
        let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        brain.0.pos = v3(below + Vec3::Y * eye);
        brain.0.facing = rr_core::math::V3::new(1.0, 0.0, 0.0);
        brain.0.state = AwarenessState::Pursuit;
        brain.0.suspicion = 1.0;
        brain.0.shouted = true;
        brain.0.last_known = Some(v3(rampart + Vec3::Y * 1.6));
    }
    run(&mut app, 2);
    assert!(app.world().resource::<LessonTracker>().spoiled);
    let brain = |app: &App| app.world().get::<GuardBrain>(g).unwrap().0.clone();
    let mut kept = false;
    let retried = (0..60 * 45).find(|_| {
        run(&mut app, 1);
        kept |= brain(&app).away.keeping();
        !app.world().resource::<LessonTracker>().spoiled
    });
    assert!(kept, "Gerald keeps away");
    assert!(retried.is_some(), "the retry line comes: {:?}", brain(&app));
    assert_eq!(
        app.world().resource::<Subtitles>().current_text().unwrap(),
        format!("Benedikt: {RETRY_LINE}")
    );
    let back = brain(&app);
    assert!(!back.state.is_alert(), "{:?}", back.state);
    assert!(back.away.mark.is_some());
    // He does not hunt the player on the rampart again meanwhile.
    for _ in 0..60 * 20 {
        run(&mut app, 1);
        assert!(!brain(&app).state.is_alert(), "{:?}", brain(&app));
    }
    assert_eq!(step(&app), Some(TutorialStep::SneakPastGuard));
}

/// Gerald fights a lit player one metre west of him in the yard, who
/// holds `selected`.
fn gerald_fights(app: &mut App, selected: Option<rr_core::inventory::Equip>) -> Entity {
    let mut inv = rr_core::inventory::Inventory::new();
    inv.sword = true;
    inv.selected = selected;
    app.world_mut().resource_mut::<PlayerInventory>().0 = inv;
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let gf = app.world().get::<Transform>(g).unwrap().translation;
    let p = gf + Vec3::new(-1.0, 0.0, 0.0);
    place(app, p, gf + Vec3::Y * 1.6);
    app.world_mut().spawn((
        Transform::from_translation(p + Vec3::new(0.0, 1.2, 0.5)),
        crate::level::GameLight {
            id: 99,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    b.0.patrol = vec![rr_core::math::V3::new(gf.x, gf.y, gf.z)];
    b.0.state = AwarenessState::Pursuit;
    b.0.suspicion = 1.0;
    b.0.last_known = Some(rr_core::math::V3::new(p.x, p.y, p.z));
    g
}

/// Runs until Gerald is in `phase`, and one frame more for the lines.
fn run_to(app: &mut App, g: Entity, phase: rr_core::ai::FightPhase) {
    for _ in 0..400 {
        let fight = app.world().get::<GuardBrain>(g).unwrap().0.fight;
        if fight.is_some_and(|f| f.phase == phase) {
            run(app, 1);
            return;
        }
        run(app, 1);
    }
    panic!("{phase:?} never came");
}

fn mentor(app: &App) -> Option<String> {
    app.world().resource::<Subtitles>().current_text()
}

/// The hint as the subtitle shows it, with the mentor's name.
fn hint(app: &App, sword: bool) -> String {
    let line = block_hint(sword, app.world().resource::<InputBindings>());
    format!("Benedikt: {line}")
}

#[test]
fn the_yard_tells_you_how_to_block_when_gerald_winds_up() {
    let mut app = game_app();
    let g = gerald_fights(&mut app, Some(rr_core::inventory::Equip::Sword));
    run_to(&mut app, g, rr_core::ai::FightPhase::StandOff);
    assert_ne!(
        mentor(&app),
        Some(hint(&app, true)),
        "not before he winds up"
    );
    run_to(&mut app, g, rr_core::ai::FightPhase::WindUp);
    assert_eq!(mentor(&app), Some(hint(&app, true)));
    assert!(mentor(&app).unwrap().contains("Hold Right Mouse"));
    assert!(app.world().resource::<LessonTracker>().block_hint_shown);
}

#[test]
fn the_block_hint_names_the_sword_key_without_the_sword_in_hand() {
    use rr_core::inventory::Equip;
    // Also with another weapon out, so the line never speaks of empty hands.
    for selected in [None, Some(Equip::Blackjack)] {
        let mut app = game_app();
        let g = gerald_fights(&mut app, selected);
        run_to(&mut app, g, rr_core::ai::FightPhase::WindUp);
        let line = mentor(&app).unwrap();
        assert_eq!(line, hint(&app, false));
        assert!(line.contains("your sword isn't in your hand"), "{line}");
        assert!(line.contains("Press 2 for the sword"), "{line}");
    }
}

#[test]
fn the_block_hint_shows_once_per_visit() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights(&mut app, Some(rr_core::inventory::Equip::Sword));
    run_to(&mut app, g, FightPhase::WindUp);
    assert_eq!(mentor(&app), Some(hint(&app, true)));
    app.world_mut().resource_mut::<Subtitles>().clear_mentor();
    // His next blow: the recovery, the pause and another wind-up.
    run_to(&mut app, g, FightPhase::Recovery);
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .hp = 100.0;
    for _ in 0..240 {
        run(&mut app, 1);
        assert_ne!(mentor(&app), Some(hint(&app, true)));
    }
    let fight = app.world().get::<GuardBrain>(g).unwrap().0.fight;
    assert!(fight.is_some(), "he fought on");
}

#[test]
fn the_block_hint_is_not_saved() {
    use rr_core::ai::FightPhase;
    let mut app = game_app();
    let g = gerald_fights(&mut app, Some(rr_core::inventory::Equip::Sword));
    run_to(&mut app, g, FightPhase::WindUp);
    assert!(app.world().resource::<LessonTracker>().block_hint_shown);
    let save = crate::savegame::capture(app.world_mut());
    crate::savegame::apply(app.world_mut(), &save);
    assert!(
        !app.world().resource::<LessonTracker>().block_hint_shown,
        "a load forgets it"
    );
    app.world_mut().resource_mut::<Subtitles>().clear_mentor();
    // So his next wind-up brings it once more.
    run_to(&mut app, g, FightPhase::Recovery);
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .hp = 100.0;
    run_to(&mut app, g, FightPhase::WindUp);
    assert_eq!(mentor(&app), Some(hint(&app, true)));
}

#[test]
fn the_block_hint_waits_for_gerald_in_the_yard() {
    use rr_core::ai::FightPhase;
    // Another guard of the yard winds up: no hint.
    let mut app = game_app();
    let g = gerald_fights(&mut app, Some(rr_core::inventory::Equip::Sword));
    app.world_mut().get_mut::<GuardInfo>(g).unwrap().name = "Dieter".into();
    run_to(&mut app, g, FightPhase::WindUp);
    assert!(!app.world().resource::<LessonTracker>().block_hint_shown);
    // Gerald, but the selected mission is not the yard: no hint.
    let mut app = game_app();
    let g = gerald_fights(&mut app, Some(rr_core::inventory::Equip::Sword));
    app.insert_resource(SelectedMission(MissionId::Warehouse));
    run_to(&mut app, g, FightPhase::WindUp);
    assert!(!app.world().resource::<LessonTracker>().block_hint_shown);
    assert_ne!(mentor(&app), Some(hint(&app, true)));
}
