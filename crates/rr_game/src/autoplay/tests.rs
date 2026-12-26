// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::flow::{FlowRequest, StartInMenu};
use crate::testing::run;

fn view() -> View {
    View {
        feet: Vec3::new(1.0, 0.0, 2.0),
        eye: Vec3::new(1.0, 1.6, 2.0),
        yaw: 0.0,
        pitch: 0.0,
        grounded: true,
        lesson: 3,
        guards: Vec::new(),
        focus: None,
        arrow_kind: ArrowKind::Broadhead,
        targets_hit: 0,
        lit: Vec::new(),
        notice: None,
        dummy_down: false,
        collected: Vec::new(),
        sensitivity: 0.0022,
    }
}

fn sighting(x: f32, facing_x: f32, alert: bool) -> Sighting {
    Sighting {
        feet: Vec3::new(x, 0.0, 0.0),
        facing: Vec3::new(facing_x, 0.0, 0.0),
        alert,
        calm: !alert,
    }
}

/// Walking targets of a plan on the ground (feet within 10 cm of y = 0).
fn ground_waypoints(plan: &[Task]) -> Vec<Vec3> {
    plan.iter()
        .filter_map(|task| match task {
            Task::Go { to, .. } | Task::Straight { to, .. } if to.y.abs() < 0.1 => Some(*to),
            _ => None,
        })
        .collect()
}

/// Ground legs of a plan: consecutive walking targets on the ground with
/// no climb, jump or hold between them.
fn ground_legs(plan: &[Task]) -> Vec<(Vec3, Vec3)> {
    let mut legs = Vec::new();
    let mut last: Option<Vec3> = None;
    for task in plan {
        match task {
            Task::Go { to, .. } | Task::Straight { to, .. } => {
                if let Some(from) = last.filter(|f| f.y.abs() < 0.1 && to.y.abs() < 0.1) {
                    legs.push((from, *to));
                }
                last = Some(*to);
            }
            Task::Hold { .. } | Task::Jump { .. } => last = None,
            _ => {}
        }
    }
    legs
}

#[test]
fn no_plant_stands_on_a_ground_waypoint_or_a_straight_ground_leg() {
    use rr_core::campaign::{self, plants};
    let yard = crate::level::blueprint::practice_yard().layout;
    let mut counts = Vec::new();
    for id in MissionId::ALL {
        let layout = match campaign::layout(id) {
            Some(l) => {
                let theme = crate::mission_level::dress::Theme::for_mission(id);
                crate::mission_level::convert::build_scene(theme, &l).layout
            }
            None => yard.clone(),
        };
        let plan = plan_for(id, None, &layout);
        let legs = ground_legs(&plan);
        let points = ground_waypoints(&plan);
        counts.push((legs.len(), points.len()));
        for plant in plants(id) {
            let f = plant.footprint();
            let (lo, hi) = (crate::bridge::vec3(f.min), crate::bridge::vec3(f.max));
            for p in &points {
                let inside = (lo.x - 0.8..=hi.x + 0.8).contains(&p.x)
                    && (lo.z - 0.8..=hi.z + 0.8).contains(&p.z);
                assert!(!inside, "{id}: {plant:?} is on the waypoint {p}");
            }
            for (a, b) in &legs {
                for s in 0..=50 {
                    let p = a.lerp(*b, s as f32 / 50.0);
                    let inside = (lo.x - 0.8..=hi.x + 0.8).contains(&p.x)
                        && (lo.z - 0.8..=hi.z + 0.8).contains(&p.z);
                    assert!(!inside, "{id}: {plant:?} is on the leg {a} -> {b}");
                }
            }
        }
    }
    // Every ground waypoint is checked, also the ones after a climb. A leg
    // after a climb, jump or hold starts where the move ended, which only
    // the real runs know, so only legs between two known points are
    // checked as lines; the autoplay suites walk the rest.
    assert_eq!(counts, vec![(23, 26), (1, 5), (3, 5)]);
    let plan = [
        Task::Go {
            to: Vec3::ZERO,
            gait: Gait::Walk,
        },
        Task::Straight {
            to: Vec3::X,
            gait: Gait::Walk,
        },
        Task::Jump { to: Vec3::Y },
        Task::Go {
            to: Vec3::Z,
            gait: Gait::Walk,
        },
        Task::Wait(1),
        Task::Go {
            to: Vec3::new(0.0, 3.0, 0.0),
            gait: Gait::Walk,
        },
    ];
    assert_eq!(ground_legs(&plan), vec![(Vec3::ZERO, Vec3::X)]);
    assert_eq!(ground_waypoints(&plan), vec![Vec3::ZERO, Vec3::X, Vec3::Z]);
}

#[test]
fn a_guard_is_gone_when_walking_away_past_the_mark() {
    let east = Cond::GuardGoing {
        name: "Henrike",
        toward: Vec2::X,
        past: 5.0,
    };
    let mut v = view();
    // Nobody of that name in sight: gone.
    v.guards = vec![("Gerald".to_string(), sighting(0.0, -1.0, true))];
    assert!(holds(east, &v));
    let with = |s: Sighting| {
        let mut v = view();
        v.guards = vec![("Henrike".to_string(), s)];
        v
    };
    assert!(holds(east, &with(sighting(6.0, 1.0, false))));
    assert!(!holds(east, &with(sighting(4.0, 1.0, false))), "not past");
    assert!(
        !holds(east, &with(sighting(6.0, -1.0, false))),
        "coming back"
    );
    assert!(!holds(east, &with(sighting(6.0, 1.0, true))), "hunting");
    // Westwards the mark is measured along the heading: x < -5.
    let west = Cond::GuardGoing {
        name: "Henrike",
        toward: Vec2::NEG_X,
        past: 5.0,
    };
    assert!(holds(west, &with(sighting(-6.0, -1.0, false))));
    assert!(!holds(west, &with(sighting(-4.0, -1.0, false))));
}

#[test]
fn within_needs_firm_ground_inside_the_box() {
    let cond = Cond::Within {
        min: Vec3::new(0.0, -0.1, 0.0),
        max: Vec3::new(2.0, 0.1, 3.0),
    };
    let mut v = view();
    assert!(holds(cond, &v));
    v.grounded = false;
    assert!(!holds(cond, &v), "in the air");
    v.grounded = true;
    v.feet = Vec3::new(1.0, 0.5, 2.0);
    assert!(!holds(cond, &v), "too high");
    v.feet = Vec3::new(-0.5, 0.0, 2.0);
    assert!(!holds(cond, &v), "west of the box");
    v.feet = Vec3::new(1.0, 0.0, 3.5);
    assert!(!holds(cond, &v), "south of the box");
}

#[test]
fn higher_counts_the_feet_on_a_rope_as_well_as_on_ground() {
    let mut v = view();
    v.feet = Vec3::new(7.3, 6.21, -8.1);
    v.grounded = false;
    assert!(holds(Cond::Higher(6.2), &v), "hanging on the rope");
    v.grounded = true;
    assert!(holds(Cond::Higher(6.2), &v), "standing");
    v.feet.y = 6.2;
    assert!(!holds(Cond::Higher(6.2), &v), "level is not higher");
}

#[test]
fn has_looks_at_the_taken_items() {
    let mut v = view();
    assert!(!holds(Cond::Has("toll_seal"), &v));
    v.collected = vec!["office_key".to_string(), "toll_seal".to_string()];
    assert!(holds(Cond::Has("toll_seal"), &v));
}

#[test]
fn hold_keeps_the_keys_down_on_a_level_heading_until_done() {
    let task = Task::Hold {
        yaw: WEST,
        keys: &[Action::Back, Action::Crouch],
        until: Cond::Has("rope"),
    };
    let mut v = view();
    v.pitch = 0.3;
    let mut mem = Memory::default();
    let c = tick(task, &v, &mut mem, None);
    assert_eq!(c.held, vec![Action::Back, Action::Crouch]);
    assert!(!c.done);
    assert_eq!(c.look, look_delta(0.0, 0.3, WEST, 0.0, v.sensitivity));
    assert!(c.look.x < 0.0 && c.look.y > 0.0, "{}", c.look);
    v.collected = vec!["rope".to_string()];
    let c = tick(task, &v, &mut mem, None);
    assert!(c.done);
    assert_eq!(c.held, Vec::<Action>::new());
    assert_eq!(mem.frames, 2);
}

#[test]
fn the_compass_yaws_face_their_directions() {
    let ahead = |yaw: f32| Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    assert!(ahead(NORTH).distance(Vec3::NEG_Z) < 1e-6);
    assert!(ahead(SOUTH).distance(Vec3::Z) < 1e-6);
    assert!(ahead(EAST).distance(Vec3::X) < 1e-6);
    assert!(ahead(WEST).distance(Vec3::NEG_X) < 1e-6);
    for (yaw, dir) in [(EAST, Vec3::X), (WEST, Vec3::NEG_X), (NORTH, Vec3::NEG_Z)] {
        assert!(wrap(yaw_towards(dir) - yaw).abs() < 1e-6);
    }
}

#[test]
fn stages_and_lessons_are_named_for_the_log() {
    assert_eq!(stage_name(0, 7), "lesson \"Look around and walk\"");
    assert_eq!(stage_name(6, 0), "lesson \"Sneak past Gerald\"");
    assert_eq!(stage_name(TutorialStep::ALL.len(), 12), "task 12");
    assert_eq!(
        lesson_line(0, 0),
        "autoplay: frame 0 | lesson 0 \"Look around and walk\""
    );
    assert_eq!(
        lesson_line(1912, 6),
        "autoplay: frame 1912 | lesson 6 \"Sneak past Gerald\""
    );
    assert_eq!(
        lesson_line(4000, 11),
        "autoplay: frame 4000 | lesson 11 \"all lessons done\""
    );
}

#[test]
fn every_lesson_reached_or_jumped_over_gets_its_log_line() {
    // The first frame logs the lesson it sees.
    assert_eq!(lessons_to_log(None, 0), [0]);
    // The same lesson again logs nothing.
    assert_eq!(lessons_to_log(Some(4), 4), Vec::<usize>::new());
    // One step on logs that lesson.
    assert_eq!(lessons_to_log(Some(4), 5), [5]);
    // A lesson done early is jumped over, and still gets its line, in order.
    assert_eq!(lessons_to_log(Some(6), 9), [7, 8, 9]);
    // A quickload back to an earlier lesson logs the lesson it lands on.
    assert_eq!(lessons_to_log(Some(7), 5), [5]);
}

#[test]
fn result_lines_name_the_mission_and_the_outcome() {
    let mut state = crate::flow::mission_state_for(MissionId::Mansion);
    state.add_loot(305);
    state.alarms_raised = 2;
    let done = result_line(
        Outcome::Complete,
        MissionId::Mansion,
        &state,
        "task 3",
        true,
        None,
    );
    assert!(
        done.starts_with("autoplay: mission complete | mission mansion | time "),
        "{done}"
    );
    assert!(
        done.ends_with(" | loot 305 coins | reward 305 coins | alarms 2 | quickload ok"),
        "{done}"
    );
    let unseen = result_line(
        Outcome::Complete,
        MissionId::Mansion,
        &state,
        "x",
        false,
        None,
    );
    assert!(unseen.ends_with("| quickload not seen"), "{unseen}");
    let died = result_line(
        Outcome::Died,
        MissionId::Warehouse,
        &state,
        "task 9",
        false,
        None,
    );
    assert!(
        died.starts_with(
            "autoplay: FAILED | mission warehouse | the player died during task 9 at "
        ),
        "{died}"
    );
    let task = Task::Wait(3);
    let late = result_line(
        Outcome::TimedOut,
        MissionId::Tutorial,
        &state,
        "lesson \"Sprint\"",
        false,
        Some(&task),
    );
    assert_eq!(
        late,
        "autoplay: FAILED | mission tutorial | timed out during lesson \"Sprint\" on task Some(Wait(3))"
    );
}

#[test]
fn every_level_has_its_own_plan() {
    let yard = crate::level::blueprint::practice_yard().layout;
    let tutorial = plan_for(MissionId::Tutorial, None, &yard);
    assert_eq!(tutorial.first(), Some(&Task::Wait(20)));
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = rr_core::campaign::layout(id).unwrap();
        let scene = crate::mission_level::convert::build_scene(
            crate::mission_level::dress::Theme::for_mission(id),
            &layout,
        );
        let plan = plan_for(id, None, &scene.layout);
        assert!(plan.len() > 20, "{id}: {}", plan.len());
        // The target is taken on the way, at its real spot.
        let target = layout
            .items
            .iter()
            .find(|i| i.role == rr_core::campaign::layout::ItemRole::Target)
            .unwrap();
        assert!(plan.contains(&Task::Until(Cond::Has(target.id))), "{id}");
        let at = scene.layout.spot(target.id).unwrap();
        assert!(
            plan.iter()
                .any(|t| matches!(t, Task::Use { at: p, .. } if *p == at)),
            "{id}"
        );
    }
}

#[test]
fn the_bot_plans_for_the_job_started_from_the_menu() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(crate::savegame::SaveDir(crate::testing::temp_save_dir()))
        .insert_resource(StartInMenu(Some(crate::cli::MenuStart::Main)))
        .add_plugins((crate::GamePlugin, AutoplayPlugin));
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    run(&mut app, 5);
    assert_eq!(*app.world().resource::<Screen>(), Screen::MainMenu);
    let frames = app.world().resource::<Autoplay>().frames;
    run(&mut app, 5);
    assert_eq!(
        app.world().resource::<Autoplay>().frames,
        frames,
        "the bot rests while the menu is open"
    );
    app.world_mut()
        .write_message(FlowRequest::Start(MissionId::Mansion));
    run(&mut app, 5);
    let world = app.world();
    let bot = world.resource::<Autoplay>();
    assert_eq!(bot.mission, Some(MissionId::Mansion));
    assert_eq!(
        bot.plan,
        plan_for(MissionId::Mansion, None, world.resource::<LevelLayout>())
    );
    assert!((1..=5).contains(&bot.frames), "{}", bot.frames);
    assert_eq!(bot.lesson, None, "no lesson log outside the tutorial");
}

#[test]
fn a_run_that_never_reaches_a_level_fails_in_time() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app)
        .insert_resource(crate::savegame::SaveDir(crate::testing::temp_save_dir()))
        .insert_resource(StartInMenu(Some(crate::cli::MenuStart::Main)))
        .add_plugins((crate::GamePlugin, AutoplayPlugin));
    app.world_mut()
        .spawn((crate::player::PlayerCamera, Transform::default()));
    run(&mut app, 3);
    let bot = app.world().resource::<Autoplay>();
    assert_eq!(bot.outcome, None);
    assert!((1..=3).contains(&bot.idle), "{}", bot.idle);
    app.world_mut().resource_mut::<Autoplay>().idle = IDLE_LIMIT - 1;
    run(&mut app, 3);
    let bot = app.world().resource::<Autoplay>();
    assert_eq!(bot.outcome, Some(Outcome::TimedOut));
    assert_eq!(bot.verdict(), Some(false));
    assert_eq!(
        bot.line.as_deref(),
        Some(
            "autoplay: FAILED | mission tutorial | timed out in the main menu before a level started"
        )
    );
}

#[test]
fn switching_arrows_taps_the_next_arrow_key() {
    let task = Task::Arrow(ArrowKind::Blunt);
    let v = view();
    let mut mem = Memory::default();
    assert_eq!(tick(task, &v, &mut mem, None).held, vec![Action::NextArrow]);
    // The key goes up for a frame so the next tap counts.
    assert_eq!(tick(task, &v, &mut mem, None).held, Vec::<Action>::new());
    assert_eq!(tick(task, &v, &mut mem, None).held, vec![Action::NextArrow]);
    let mut v = view();
    v.arrow_kind = ArrowKind::Blunt;
    assert!(tick(task, &v, &mut Memory::default(), None).done);
}

fn bot_app() -> App {
    let mut app = crate::testing::game_app();
    app.add_plugins(AutoplayPlugin);
    run(&mut app, 3);
    app
}

#[test]
fn a_death_ends_the_run_once() {
    let mut app = bot_app();
    assert_eq!(app.world().resource::<Autoplay>().verdict(), None);
    app.insert_resource(Phase::Dead);
    run(&mut app, 1);
    let bot = app.world().resource::<Autoplay>().clone();
    assert_eq!(bot.outcome, Some(Outcome::Died));
    assert_eq!(bot.verdict(), Some(false));
    let line = bot.line.clone().unwrap();
    assert!(
        line.starts_with("autoplay: FAILED | mission tutorial | the player died during lesson "),
        "{line}"
    );
    // Over is over: even back on its feet the bot does not play on.
    app.insert_resource(Phase::Playing);
    run(&mut app, 3);
    assert_eq!(*app.world().resource::<Autoplay>(), bot);
}

#[test]
fn the_frame_limit_ends_the_run() {
    let mut app = bot_app();
    app.world_mut().resource_mut::<Autoplay>().frames = FRAME_LIMIT;
    run(&mut app, 1);
    let bot = app.world().resource::<Autoplay>();
    assert_eq!(bot.outcome, Some(Outcome::TimedOut));
    assert_eq!(bot.verdict(), Some(false));
    assert!(
        bot.line
            .as_deref()
            .unwrap()
            .contains("| timed out during lesson "),
        "{:?}",
        bot.line
    );
}

#[test]
fn only_a_complete_mission_is_a_pass() {
    let mut bot = Autoplay::default();
    assert_eq!(bot.verdict(), None);
    bot.outcome = Some(Outcome::Complete);
    assert_eq!(bot.verdict(), Some(true));
}

#[test]
fn use_presses_only_when_aimed_and_offered() {
    let mut v = view();
    let at = v.eye + Vec3::new(0.0, 0.0, -3.0);
    let task = Task::Use { at, label: "bow" };
    let mut mem = Memory::default();
    // Aimed at the spot, but the game offers nothing: wait.
    let c = tick(task, &v, &mut mem, None);
    assert_eq!(c.held, Vec::<Action>::new());
    assert!(!c.done);
    // Offered something else: still wait.
    v.focus = Some("F: Take the spoon".to_string());
    assert_eq!(tick(task, &v, &mut mem, None).held, Vec::<Action>::new());
    // The prompt names the label (in any case): press once, then done.
    v.focus = Some("F: Take the BOW".to_string());
    assert_eq!(tick(task, &v, &mut mem, None).held, vec![Action::Interact]);
    assert!(tick(task, &v, &mut mem, None).done);
}

#[test]
fn throw_turns_to_the_spot_then_throws_once() {
    let v = view();
    let mut mem = Memory::default();
    // Off to the side: turn, throw nothing yet.
    let aside = Task::Throw {
        at: v.eye + Vec3::new(3.0, 0.0, 0.0),
    };
    let c = tick(aside, &v, &mut mem, None);
    assert_eq!(c.held, Vec::<Action>::new());
    assert_ne!(c.look, Vec2::ZERO);
    assert!(!c.done);
    // Straight ahead: throw for one frame, then done.
    let ahead = Task::Throw {
        at: v.eye + Vec3::new(0.0, 0.0, -3.0),
    };
    assert_eq!(
        tick(ahead, &v, &mut mem, None).held,
        vec![Action::ThrowMeat]
    );
    assert!(tick(ahead, &v, &mut mem, None).done);
}

#[test]
fn the_warehouse_plan_feeds_the_dog_first() {
    let id = MissionId::Warehouse;
    let scene = crate::mission_level::convert::build_scene(
        crate::mission_level::dress::Theme::for_mission(id),
        &rr_core::campaign::layout(id).unwrap(),
    );
    let plan = plan_for(id, None, &scene.layout);
    assert!(
        matches!(plan[0], Task::Use { label: "meat", .. }),
        "{:?}",
        plan[0]
    );
    assert!(
        matches!(plan[1], Task::Until(Cond::Has("salt_beef"))),
        "{:?}",
        plan[1]
    );
    assert_eq!(
        plan[2],
        Task::Throw {
            at: Vec3::new(12.75, 0.0, 16.25)
        }
    );
}

#[test]
fn keeping_low_adds_crouch_except_when_sprinting() {
    let walk = vec![Action::Forward];
    assert_eq!(with_stance(walk.clone(), false), walk);
    assert_eq!(
        with_stance(walk, true),
        vec![Action::Forward, Action::Crouch]
    );
    let sprint = vec![Action::Forward, Action::Sprint];
    assert_eq!(with_stance(sprint.clone(), true), sprint);
    let sneak = vec![Action::Forward, Action::Crouch];
    assert_eq!(with_stance(sneak.clone(), true), sneak);
}

#[test]
fn a_walk_without_a_grid_heads_straight_for_the_goal() {
    let to = Vec3::new(5.0, 0.0, 2.0);
    let task = Task::Go {
        to,
        gait: Gait::Sneak,
    };
    let v = view();
    let mut mem = Memory::default();
    let c = tick(task, &v, &mut mem, None);
    assert_eq!(mem.path, Some(vec![to]));
    assert_eq!(c.held, vec![Action::Forward, Action::Crouch]);
    assert_eq!(c.look, head_for(&v, to));
    assert!(!c.done);
    let mut there = view();
    there.feet = to + Vec3::new(0.1, 0.0, 0.0);
    assert!(tick(task, &there, &mut mem, None).done);
}

#[test]
fn calm_waits_for_a_guard_back_on_his_round() {
    let mut v = view();
    let calm = Cond::Calm("Ottilie");
    assert!(holds(calm, &v), "a guard the bot cannot see is calm");
    let mut looking = sighting(1.0, 1.0, false);
    looking.calm = false;
    v.guards = vec![("Ottilie".to_string(), looking)];
    assert!(!holds(calm, &v), "investigating");
    v.guards[0].1.calm = true;
    assert!(holds(calm, &v));
    // Only the named guard counts.
    v.guards
        .push(("Konrad".to_string(), sighting(0.0, 1.0, true)));
    assert!(holds(calm, &v));
    assert!(!holds(Cond::Calm("Konrad"), &v));
}

#[test]
fn looking_waits_for_a_guard_who_heard_something_but_hunts_nobody() {
    let mut v = view();
    let looking = Cond::Looking("Ottilie");
    assert!(
        !holds(looking, &v),
        "a guard the bot cannot see looks for nothing"
    );
    let mut ottilie = sighting(1.0, 1.0, false);
    v.guards = vec![("Ottilie".to_string(), ottilie)];
    assert!(!holds(looking, &v), "on her round");
    ottilie.calm = false;
    v.guards[0].1 = ottilie;
    assert!(holds(looking, &v), "investigating");
    v.guards[0].1.alert = true;
    assert!(!holds(looking, &v), "hunting");
    // Only the named guard counts.
    v.guards.push(("Konrad".to_string(), ottilie));
    assert!(!holds(looking, &v));
    assert!(holds(Cond::Looking("Konrad"), &v));
}

#[test]
fn the_yard_stop_leaves_the_cosh_a_tenth_of_a_metre() {
    // Combat design 4.2 and Q61: the bot coshes the dummy from where it
    // stops, give or take `ARRIVE`. Even the farthest of those spots lies
    // 0.1 m inside the cosh's 1.5 m, twice the tolerance of its tip.
    let yard = crate::level::blueprint::practice_yard().layout;
    let plan = plan_for(MissionId::Tutorial, None, &yard);
    let melee = plan
        .iter()
        .position(|task| matches!(task, Task::Melee { .. }))
        .expect("the tutorial coshes the dummy");
    let Task::Go { to, .. } = plan[melee - 1] else {
        panic!("the bot walks to the dummy first: {:?}", plan[melee - 1]);
    };
    let farthest = to.xz().distance(yard.dummy.xz()) + ARRIVE;
    assert!((farthest - 1.4).abs() < 1e-4, "{farthest}");
    // It stands behind the dummy, which faces south.
    assert!(to.z < yard.dummy.z);
    assert!((to.x - yard.dummy.x).abs() < 1e-4);
}
