// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::blueprint::practice_yard;
use crate::text::tests::assert_font_safe;
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::FightPhase;
use rr_core::ai::fight::micros_to_secs;
use rr_core::light::{AabbOccluders, NoOcclusion};
use rr_core::stealth::NoiseKind;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Duration;

fn brain_at(pos: Vec3, facing: Vec3) -> Guard {
    let mut g = Guard::new(GuardId(9), v3(pos), vec![v3(pos)], 7);
    g.facing = v3(facing);
    g
}

fn wall(min: Vec3, max: Vec3) -> AabbOccluders {
    AabbOccluders(vec![rr_core::light::Aabb::new(v3(min), v3(max))])
}

#[test]
fn yaw_and_turning_take_the_short_way() {
    assert!(yaw_towards(Vec3::NEG_Z).abs() < 1e-6);
    assert!((yaw_towards(Vec3::NEG_X) - FRAC_PI_2).abs() < 1e-6);
    let q = Quat::from_rotation_y(yaw_towards(Vec3::X));
    assert!((q * Vec3::NEG_Z).abs_diff_eq(Vec3::X, 1e-5));
    assert!((turn_towards(0.0, 1.0, 0.25) - 0.25).abs() < 1e-6);
    assert!((turn_towards(0.0, 0.1, 0.25) - 0.1).abs() < 1e-6);
    // From just below +PI to just above -PI is a short step, not a full turn.
    let t = turn_towards(PI - 0.05, -PI + 0.05, 1.0);
    assert!((t - (PI + 0.05)).abs() < 1e-5, "{t}");
    assert!((turn_towards(0.5, 0.0, 0.2) - 0.3).abs() < 1e-6);
}

#[test]
fn sight_needs_range_cone_and_a_clear_line() {
    let g = brain_at(Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z);
    assert!(can_see(&g, V3::new(0.0, 1.6, -5.0), &NoOcclusion));
    assert!(!can_see(&g, V3::new(0.0, 1.6, 5.0), &NoOcclusion), "behind");
    assert!(
        !can_see(&g, V3::new(0.0, 1.6, -30.0), &NoOcclusion),
        "too far"
    );
    let occ = wall(Vec3::new(-2.0, 0.0, -3.0), Vec3::new(2.0, 3.0, -2.5));
    assert!(!can_see(&g, V3::new(0.0, 1.6, -5.0), &occ));
}

#[test]
fn perception_hears_quieter_from_afar_and_sees_over_low_cover() {
    let g = brain_at(Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z);
    let step = NoiseEvent::new(NoiseKind::Door, V3::new(0.0, 0.0, -4.0));
    // A crate hides the chest but not the head.
    let occ = wall(Vec3::new(-1.0, 0.0, -3.0), Vec3::new(1.0, 1.2, -2.8));
    let p = perceive(
        &g,
        V3::new(0.0, 1.6, -5.0),
        V3::new(0.0, 1.1, -5.0),
        0.4,
        &[step],
        &[V3::new(0.0, 1.6, 0.0), V3::new(3.0, 1.6, 0.0)],
        &[
            V3::new(0.0, 0.2, -3.5),
            V3::new(1.5, 0.2, -2.0),
            V3::new(0.0, 0.2, 3.0),
        ],
        &occ,
    );
    assert!(p.line_of_sight);
    assert!((p.player_visibility - 0.4).abs() < f32::EPSILON);
    assert_eq!(p.noises.len(), 1);
    assert!(p.noises[0].loudness < step.loudness);
    assert_eq!(p.allies_calling, vec![V3::new(3.0, 1.6, 0.0)], "not itself");
    // Not the one behind the crate, nor the one behind Gerald.
    assert_eq!(p.bodies_seen, vec![V3::new(1.5, 0.2, -2.0)]);
    let hidden = perceive(
        &g,
        V3::new(0.0, 0.8, -5.0),
        V3::new(0.0, 0.5, -5.0),
        0.4,
        &[],
        &[],
        &[],
        &occ,
    );
    assert!(!hidden.line_of_sight);
}

#[test]
fn paths_are_followed_in_order() {
    let mut path = vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 2.0)];
    let p = follow_path(Vec3::ZERO, &mut path, 0.5);
    assert!(p.abs_diff_eq(Vec3::new(0.5, 0.0, 0.0), 1e-6));
    assert_eq!(path.len(), 2);
    let p = follow_path(p, &mut path, 1.5);
    assert!(p.abs_diff_eq(Vec3::new(1.0, 0.0, 1.0), 1e-6));
    assert_eq!(path.len(), 1);
    let p = follow_path(p, &mut path, 5.0);
    assert!(p.abs_diff_eq(Vec3::new(1.0, 0.0, 2.0), 1e-6));
    assert_eq!(path, Vec::<Vec3>::new());
    assert_eq!(follow_path(p, &mut path, 1.0), p);
}

#[test]
fn walks_are_planned_again_on_the_timer_only_while_the_goal_is_in_reach() {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(6.0, 3.0, 6.0),
    };
    let feet = Vec3::new(1.0, 0.0, 1.0);
    let goal = Vec3::new(5.0, 0.0, 1.0);
    assert_eq!(plan_walk(None, feet, goal), (vec![goal], REPATH_SECONDS));
    let open = build_nav(yard, &[]);
    assert_eq!(
        plan_walk(Some(&open), feet, goal),
        (vec![goal], REPATH_SECONDS)
    );
    // A wall from north to south: the goal is out of reach.
    let cut = build_nav(
        yard,
        &[Aabb {
            min: Vec3::new(3.0, 0.0, 0.0),
            max: Vec3::new(3.4, 3.0, 6.0),
        }],
    );
    let (path, repath) = plan_walk(Some(&cut), feet, goal);
    assert_eq!(repath, f32::INFINITY);
    assert!(path.last().unwrap().x < 3.0, "{path:?}");
    // No walkable cell: he stands still.
    let solid = build_nav(yard, &[yard]);
    assert_eq!(
        plan_walk(Some(&solid), feet, goal),
        (Vec::new(), f32::INFINITY)
    );
}

#[test]
fn a_guard_never_walks_through_a_wall_to_a_goal_he_cannot_reach() {
    use crate::collision::Aabb;
    // A 12 m by 6 m yard, cut in two by a closed room (x 6..9) that spans
    // it from north to south: the room and the yard east of it are cut off.
    let wall = |min: Vec3, max: Vec3| Aabb { min, max };
    let room = [
        wall(Vec3::new(6.0, 0.0, 0.0), Vec3::new(9.0, 2.5, 0.2)),
        wall(Vec3::new(6.0, 0.0, 5.8), Vec3::new(9.0, 2.5, 6.0)),
        wall(Vec3::new(6.0, 0.0, 0.0), Vec3::new(6.2, 2.5, 6.0)),
        wall(Vec3::new(8.8, 0.0, 0.0), Vec3::new(9.0, 2.5, 6.0)),
    ];
    let yard = wall(Vec3::ZERO, Vec3::new(12.0, 3.0, 6.0));
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(Nav::new(build_nav(yard, &room)))
        .add_systems(Update, guard_move);
    let start = Vec3::new(2.0, 0.0, 3.0);
    let inside = Vec3::new(7.5, 0.0, 3.0);
    let g = app
        .world_mut()
        .spawn((
            GuardBrain(brain_at(start, Vec3::X)),
            GuardInfo {
                name: "Ruprecht".to_string(),
                voice: VoiceId::Sergeant,
                body: model::OTTOKAR,
                peg: None,
            },
            GuardIntent {
                goal: Some(inside),
                speed: 1.5,
                face: None,
            },
            GuardWalk::default(),
            Transform::from_translation(start),
        ))
        .id();
    let mut east = start.x;
    for _ in 0..600 {
        app.update();
        east = east.max(feet(&app, g).x);
    }
    // He walks up to the room's west wall and stops there.
    assert!(
        east < 6.0 - NAV_RADIUS + 0.01,
        "went into the wall: x = {east}"
    );
    assert!(feet(&app, g).x > 5.0, "stopped short: {}", feet(&app, g));
    // A goal out of reach is not searched for again on the timer.
    let planned = app.world().get::<GuardWalk>(g).unwrap();
    assert_eq!(planned.repath, f32::INFINITY);
    assert_eq!(planned.planned_for, Some(inside));
    // A door opens in the west wall: the grid changes and he walks in.
    let opened = [
        room[0],
        room[1],
        wall(Vec3::new(6.0, 0.0, 0.0), Vec3::new(6.2, 2.5, 2.2)),
        wall(Vec3::new(6.0, 0.0, 3.8), Vec3::new(6.2, 2.5, 6.0)),
        room[3],
    ];
    *app.world_mut().resource_mut::<Nav>().ground_mut() = build_nav(yard, &opened);
    for _ in 0..600 {
        app.update();
    }
    let now = feet(&app, g);
    assert!(now.distance(inside) < 0.3, "still outside: {now}");
}

#[test]
fn a_guard_waiting_to_replan_drops_the_old_path_as_soon_as_a_door_closes() {
    use crate::collision::Aabb;

    let bounds = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(6.0, 3.0, 6.0),
    };
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )))
        .insert_resource(Nav::new(build_nav(bounds, &[])))
        .add_systems(Update, guard_move);
    let start = Vec3::new(1.0, 0.0, 3.0);
    let goal = Vec3::new(5.0, 0.0, 3.0);
    let guards = ["Ruprecht", "Ottokar"].map(|name| {
        app.world_mut()
            .spawn((
                GuardBrain(brain_at(start, Vec3::X)),
                GuardInfo {
                    name: name.to_owned(),
                    voice: VoiceId::Sergeant,
                    body: model::OTTOKAR,
                    peg: None,
                },
                GuardIntent {
                    goal: Some(goal),
                    speed: 0.0,
                    face: None,
                },
                GuardWalk::default(),
                Transform::from_translation(start),
            ))
            .id()
    });
    crate::testing::run(&mut app, 4);
    for guard in guards {
        assert_eq!(
            app.world().get::<GuardWalk>(guard).unwrap().path,
            vec![goal]
        );
        app.world_mut().get_mut::<GuardIntent>(guard).unwrap().speed = 250.0;
    }
    let door = Aabb {
        min: Vec3::new(3.0, 0.0, 0.0),
        max: Vec3::new(3.25, 3.0, 6.0),
    };
    app.world_mut()
        .resource_mut::<Nav>()
        .ground_mut()
        .rebuild(&[door]);
    app.update();
    let waiting: Vec<_> = guards
        .into_iter()
        .filter(|&guard| {
            app.world()
                .get::<GuardWalk>(guard)
                .unwrap()
                .planned_for
                .is_none()
        })
        .collect();
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        feet(&app, waiting[0]),
        start,
        "a waiting guard followed a stale path"
    );
    assert_eq!(
        app.world().get::<GuardWalk>(waiting[0]).unwrap().path,
        [] as [Vec3; 0]
    );
    app.update();
    assert_eq!(
        app.world()
            .get::<GuardWalk>(waiting[0])
            .unwrap()
            .planned_for,
        Some(goal)
    );
    for guard in guards {
        assert!(
            feet(&app, guard).x < door.min.x,
            "a guard passed the closed door"
        );
    }
}

#[test]
fn intents_flatten_goals_to_the_ground() {
    let out = GuardOutput {
        desired_move: Some(V3::new(1.0, 1.6, 2.0)),
        speed: 1.4,
        face: Some(V3::new(0.0, 1.0, 0.0)),
        ..GuardOutput::default()
    };
    let i = intent_from(&out);
    assert_eq!(i.goal, Some(Vec3::new(1.0, 0.0, 2.0)));
    assert!((i.speed - 1.4).abs() < f32::EPSILON);
    assert_eq!(i.face, Some(Vec3::Y));
    assert_eq!(intent_from(&GuardOutput::default()), GuardIntent::default());
}

#[test]
fn gerald_starts_on_his_patrol_with_trainee_eyes() {
    let layout = practice_yard().layout;
    let (info, brain) = gerald(&layout);
    assert_eq!(info.name, "Gerald");
    assert_eq!(info.voice, VoiceId::Trainee);
    // The tutorial guard keeps both legs.
    assert_eq!(info.peg, None);
    assert_eq!(info.look(), model::GERALD);
    assert!((brain.pos.x - layout.patrol[0].x).abs() < 1e-6);
    assert!((brain.pos.y - model::eye_height(&model::GERALD)).abs() < 1e-6);
    assert_eq!(brain.patrol.len(), layout.patrol.len());
    assert!((brain.params.view_distance - 12.0).abs() < f32::EPSILON);
    assert!((brain.params.fov_deg - 100.0).abs() < f32::EPSILON);
    let line = guard_line(&info, "Hello?");
    assert_eq!(line.formatted(), "Gerald: Hello?");
    assert_font_safe(&line.formatted());
}

#[test]
fn the_head_turns_only_while_looking_around() {
    assert!(head_turn(AwarenessState::Routine, 1.0).abs() < f32::EPSILON);
    assert!(head_turn(AwarenessState::Pursuit, 1.0).abs() < f32::EPSILON);
    for s in [
        AwarenessState::Suspicious,
        AwarenessState::Investigating,
        AwarenessState::Searching,
        AwarenessState::Guarded,
    ] {
        assert!((head_turn(s, 1.0) - 1.4f32.sin() * 0.7).abs() < 1e-6);
    }
}

#[test]
fn the_yard_grid_lets_guards_walk_between_patrol_points() {
    let bp = practice_yard();
    let nav = build_nav(bp.layout.interior, &bp.colliders());
    for pair in [&bp.layout.patrol, &bp.layout.gate_patrol] {
        let path = nav.find_path(pair[0], pair[1]).expect("patrol path");
        assert!(path.last().unwrap().distance(pair[1]) < 0.3);
    }
    let path = nav
        .find_path(bp.layout.patrol[0], bp.layout.gate_patrol[0])
        .expect("archery line to gate");
    let end = *path.last().expect("at least one waypoint");
    assert!(end.distance(bp.layout.gate_patrol[0]) < 0.3, "{end}");
}

#[test]
fn every_mission_has_a_peg_legged_guard_who_walks() {
    use rr_core::campaign::{MissionId, layout};
    // Every mission but the tutorial: Gerald keeps both legs.
    for id in MissionId::ALL
        .into_iter()
        .filter(|&id| id != MissionId::Tutorial)
    {
        let level = layout(id).expect("a mission has a layout");
        let legs = mission_peg_legs(&level.guards);
        let walking: Vec<&str> = level
            .guards
            .iter()
            .zip(&legs)
            .filter(|(def, leg)| leg.is_some() && def.route.len() > 1)
            .map(|(def, _)| def.name)
            .collect();
        assert!(!walking.is_empty(), "{id:?}");
        for (i, (def, leg)) in level.guards.iter().zip(&legs).enumerate() {
            let (info, brain, _) = mission_guard(def, MISSION_GUARD_SEED + i as u64, *leg);
            assert_eq!(info.peg, *leg, "{}", def.name);
            assert_eq!(info.look().peg, leg.map(peg_side), "{}", def.name);
            assert_eq!(info.body.peg, None, "{}", def.name);
            assert_eq!(info.name, def.name);
            // The peg changes the leg, not the eyes.
            let eyes = brain.pos.y - def.route[0].y;
            assert!((eyes - model::eye_height(&info.look())).abs() < 1e-5);
        }
    }
}

#[test]
fn each_guard_gets_the_tier_of_his_role() {
    use model::Tier;
    let def = |role| GuardDef {
        id: GuardId(9),
        name: "Kaspar",
        role,
        route: vec![rr_core::math::V3::ZERO],
    };
    for (role, tier) in [
        (GuardRole::Sentry, Tier::Professional),
        (GuardRole::Patrol, Tier::Professional),
        (GuardRole::Servant, Tier::Militia),
        (GuardRole::Sleeper, Tier::Militia),
    ] {
        let (info, _, _) = mission_guard(&def(role), 7, None);
        assert_eq!(info.body.tier, tier, "{role:?}");
        assert_eq!(info.look().tier, tier, "{role:?}");
    }
    // Gerald, the yard's trainee.
    assert_eq!(gerald(&practice_yard().layout).0.body.tier, Tier::Militia);
}

#[test]
fn a_wounded_guard_gives_way_at_three_quarters_pace() {
    let mut g = Guard::new(GuardId(1), rr_core::math::V3::ZERO, Vec::new(), 7);
    assert!((give_way_pace(&g, None) - 1.4).abs() < 1e-6);
    g.points = 2;
    assert!((give_way_pace(&g, None) - 1.05).abs() < 1e-6);
    let peg = Some(PegSide::Left);
    assert!((give_way_pace(&g, peg) - peg_leg_pace(1.05, peg)).abs() < 1e-6);
    assert!(peg_leg_pace(1.05, peg) < 1.05);
    // In the game: the guard who gives way in a door (as in
    // `a_guard_who_gives_way_goes_on_after_3_s_at_most`) steps at most his
    // pace × 20 ms a frame while he gives way, and that much when free.
    for (points, pace) in [(0_u8, 1.4_f32), (2, 1.05)] {
        let mut app = passage_app(&door_wall());
        let east = Vec3::new(4.0, 0.0, DOOR_Z);
        let west = Vec3::new(-4.0, 0.0, DOOR_Z);
        walker(&mut app, 1, Vec3::new(-0.8, 0.0, DOOR_Z), east, 0.05);
        let b = walker(&mut app, 2, Vec3::new(1.5, 0.0, DOOR_Z), west, 1.4);
        app.world_mut().get_mut::<GuardBrain>(b).unwrap().0.points = points;
        let giving = |app: &App| app.world().get::<GuardWalk>(b).unwrap().give_way.is_some();
        let mut steps = Vec::new();
        for _ in 0..300 {
            let (before, was) = (feet(&app, b), giving(&app));
            app.update();
            if was && giving(&app) {
                steps.push(feet(&app, b).xz().distance(before.xz()));
            }
        }
        let longest = steps.iter().copied().fold(0.0_f32, f32::max);
        assert!(steps.len() > 100, "{points} points: he gave way");
        assert!(
            (longest - pace * 0.02).abs() < 1e-4,
            "{points} points: {longest} m a frame"
        );
    }
}

#[test]
fn mission_guards_rust_by_their_names() {
    use crate::textures::Wear;
    use rr_core::campaign::{MissionId, layout};
    let mut grades = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let level = layout(id).expect("a mission has a layout");
        for (i, def) in level.guards.iter().enumerate() {
            let (info, _, _) = mission_guard(def, MISSION_GUARD_SEED + i as u64, None);
            assert_eq!(info.body.wear, Wear::for_name(def.name), "{}", def.name);
            assert_eq!(info.look().wear, info.body.wear);
            grades.push(info.body.wear);
        }
    }
    // Not brand new gear for all: the guards of the two jobs differ.
    let kinds = Wear::ALL.iter().filter(|w| grades.contains(w)).count();
    assert!(kinds >= 3, "{grades:?}");
}

#[test]
fn a_guard_walks_for_the_peg_rule_when_his_route_has_two_points() {
    use rr_core::ai::peg::{name_seed, roll_peg_leg};
    // Names the dice give no peg leg, so only the fallback can hand one out.
    let unlucky: Vec<&str> = [
        "Anselm",
        "Berthold",
        "Cuno",
        "Dietlinde",
        "Eckhart",
        "Friedl",
        "Götz",
        "Hiltrud",
    ]
    .into_iter()
    .filter(|n| roll_peg_leg(MISSION_GUARD_SEED ^ name_seed(n)).is_none())
    .collect();
    assert!(unlucky.len() >= 3, "{unlucky:?}");
    let guard = |i: usize, points: usize| GuardDef {
        id: GuardId(i as u32),
        name: unlucky[i],
        role: GuardRole::Patrol,
        route: (0..points).map(|k| V3::new(k as f32, 0.0, 0.0)).collect(),
    };
    // One point, two points, none: only the second guard walks.
    let legs = mission_peg_legs(&[guard(0, 1), guard(1, 2), guard(2, 0)]);
    let walker = peg_legs(&[(unlucky[1], true)], MISSION_GUARD_SEED)[0];
    assert!(walker.is_some());
    assert_eq!(legs, vec![None, walker, None]);
}

#[test]
fn peg_sides_are_sides_of_the_body() {
    assert_eq!(peg_side(PegSide::Left), model::Side::Left);
    assert_eq!(peg_side(PegSide::Right), model::Side::Right);
}

#[test]
fn the_guard_info_peg_is_the_one_the_look_shows() {
    let info = |body: Look, peg| GuardInfo {
        name: "Ruprecht".to_string(),
        voice: VoiceId::Sergeant,
        body,
        peg,
    };
    let pegged_body = Look {
        peg: Some(model::Side::Left),
        ..model::OTTOKAR
    };
    // The peg comes from `peg`, never from the body's own field.
    let plain = info(pegged_body, None);
    assert_eq!(plain.peg_leg(), None);
    assert_eq!(plain.look(), model::OTTOKAR);
    let right = info(model::OTTOKAR, Some(PegSide::Right));
    assert_eq!(right.peg_leg(), Some(model::Side::Right));
    assert_eq!(
        right.look(),
        Look {
            peg: Some(model::Side::Right),
            ..model::OTTOKAR
        }
    );
    assert_eq!(info(pegged_body, Some(PegSide::Left)).look(), pegged_body);
}

// ---- Headless app tests ----

pub(crate) fn guard_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(crate::textures::TextureSettings { max_size: 8 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .add_plugins((
            crate::input::InputActionsPlugin,
            crate::textures::TexturePlugin,
            crate::level::LevelPlugin,
            crate::player::PlayerPlugin,
            crate::vitals::VitalsPlugin,
            crate::stealth::StealthPlugin,
            crate::hud::HudPlugin,
            GuardsPlugin,
        ));
    app.update();
    app
}

fn gerald_entity(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap()
}

fn brain(app: &App, e: Entity) -> Guard {
    app.world().get::<GuardBrain>(e).unwrap().0.clone()
}

fn feet(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Transform>(e).unwrap().translation
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

#[test]
fn gerald_is_built_from_limbs_and_walks_his_patrol() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let pivots = app
        .world_mut()
        .query::<&LimbPivot>()
        .iter(app.world())
        .count();
    assert_eq!(pivots, Limb::ALL.len());
    let start = feet(&app, g);
    run(&mut app, 110);
    assert_eq!(feet(&app, g), start, "waits at his first post");
    // 40 m of yard: 159 cells inset by half a cell on each side.
    assert_eq!(app.world().resource::<Nav>().ground().width(), 159);
    run(&mut app, 130);
    let now = feet(&app, g);
    // Then walks towards the second patrol point (west) at walking pace.
    let walked = start.distance(now);
    assert!(walked > 2.0 && walked < 3.0, "walked {walked}");
    assert!(now.x < start.x);
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Routine);
    assert!(b.facing.x < -0.9, "faces where he walks: {:?}", b.facing);
    let stride = app.world().get::<GuardWalk>(g).unwrap().stride;
    assert!(stride > 0.5, "{stride}");
}

#[test]
fn a_peg_legged_guard_limps_along_fifteen_percent_slower() {
    let walk = |peg: Option<PegSide>| {
        let mut app = guard_app();
        let g = gerald_entity(&mut app);
        app.world_mut().get_mut::<GuardInfo>(g).unwrap().peg = peg;
        let start = feet(&app, g);
        let mut phases = Vec::new();
        for _ in 0..240 {
            run(&mut app, 1);
            phases.push(app.world().get::<GuardWalk>(g).unwrap().phase);
        }
        let speed = app.world().get::<GuardIntent>(g).unwrap().speed;
        (start.distance(feet(&app, g)), speed, phases)
    };
    let (normal, v, even) = walk(None);
    let (pegged, w, limp) = walk(Some(PegSide::Right));
    assert!(
        (w - v * rr_core::ai::peg::PEG_LEG_PACE).abs() < 1e-5,
        "{v} {w}"
    );
    let ratio = pegged / normal;
    assert!((ratio - 0.85).abs() < 0.03, "{pegged} / {normal} = {ratio}");
    // The even walk cycle runs at an even rate; the limping one hurries
    // and lingers.
    let steps = |p: &[f32]| -> Vec<f32> {
        p.windows(2)
            .map(|w| (w[1] - w[0]).rem_euclid(std::f32::consts::TAU))
            .filter(|d| *d > 1e-4)
            .collect()
    };
    let spread = |s: &[f32]| {
        let hi = s.iter().copied().fold(0.0, f32::max);
        let lo = s.iter().copied().fold(f32::INFINITY, f32::min);
        hi / lo
    };
    assert!(spread(&steps(&even)) < 1.05, "{}", spread(&steps(&even)));
    assert!(spread(&steps(&limp)) > 2.0, "{}", spread(&steps(&limp)));
}

#[test]
fn a_footstep_noise_makes_gerald_investigate_and_then_return() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    // Freeze Gerald's patrol at his start point so only the noise matters.
    let start = feet(&app, g);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(start)];
    // Keep the player far away and out of sight in the shed.
    let noise_at = start + Vec3::new(-3.0, 0.0, 1.5);
    for _ in 0..3 {
        app.world_mut().write_message(Noise(NoiseEvent {
            pos: v3(noise_at),
            loudness: 1.8,
            kind: NoiseKind::Footstep(rr_core::stealth::Surface::Stone),
        }));
        run(&mut app, 1);
    }
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Investigating, "{b:?}");
    let lk = vec3(b.last_known.unwrap());
    assert!(lk.xz().distance(noise_at.xz()) < 1.6);
    run(&mut app, 240);
    let walked_to = feet(&app, g);
    assert!(
        walked_to.xz().distance(lk.xz()) < 0.8,
        "went to look: {walked_to} vs {lk}"
    );
    // Looks around, gives up, and walks back to the patrol point.
    run(&mut app, 60 * 12);
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Routine);
    assert!(feet(&app, g).distance(start) < 0.6);
}

/// Puts a bright lamp next to the player at `p`. The stealth systems
/// recompute the exposure every fixed step from the real lights, so a
/// player who must be seen needs a real light, not an injected exposure.
fn light_up(app: &mut App, p: Vec3) {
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
}

#[test]
fn being_seen_up_close_leads_to_a_blow_and_damage() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    // Light the player up right in front of Gerald: the low moon leaves
    // the foot of the north wall in shadow, so a lantern does it.
    let p = gf + Vec3::new(-1.2, 0.0, 0.0);
    {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        s.body.position = p;
        s.previous = p;
    }
    light_up(&mut app, p);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(gf)];
    let mut alarms = 0;
    let mut struck = false;
    // Noticed, alerted, the pursuit, a pause of up to 0.8 s and a blow of
    // 0.75 s: 7 s are plenty.
    for _ in 0..420 {
        app.world_mut().insert_resource(PlayerExposure {
            illumination: 1.0,
            visibility: 1.0,
            level: 4,
        });
        run(&mut app, 1);
        let health = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
        if health < 100.0 {
            struck = true;
            break;
        }
        if brain(&app, g).state == AwarenessState::Alerted {
            alarms += 1;
        }
    }
    assert!(alarms > 0, "was alerted first");
    assert!(struck, "state {:?}", brain(&app, g).state);
    // Gerald's practice sword takes 34 points, in the step of the contact,
    // and he recovers from his blow.
    let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    assert!(
        (hp - (100.0 - rr_core::ai::fight::PRACTICE_SWORD_DAMAGE)).abs() < 1e-4,
        "{hp}"
    );
    let fight = brain(&app, g).fight.expect("he fights");
    assert_eq!(fight.phase, FightPhase::Recovery);
}

/// Counts the alarms raised, as the mission does.
#[derive(Resource, Default)]
struct AlarmCount(usize);

fn count_alarm_events(mut events: MessageReader<GuardEvent>, mut count: ResMut<AlarmCount>) {
    count.0 += events
        .read()
        .filter(|e| matches!(e, GuardEvent::Alarm(_)))
        .count();
}

#[test]
fn a_body_carried_across_a_guards_view_is_one_alarm_and_a_chase() {
    let mut app = guard_app();
    app.init_resource::<AlarmCount>()
        .add_systems(Update, count_alarm_events);
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(gf)];
    let ahead = vec3(brain(&app, g).facing).with_y(0.0).normalize();
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let mut knocked = Guard::new(GuardId(77), v3(gf), Vec::new(), 1);
    assert!(rr_core::ai::knock_out(&mut knocked));
    app.world_mut().spawn((GuardBrain(knocked), Carried));
    let start = gf + ahead * 4.0 - side * 2.0;
    light_up(&mut app, start + side * 2.0);
    let mut chased = false;
    // Three seconds at carry pace (3.0 m/s walking x 0.6).
    for i in 0..180u16 {
        let p = start + side * (1.8 * f32::from(i) / 60.0);
        {
            let mut s = app.world_mut().resource_mut::<PlayerState>();
            s.body.position = p;
            s.previous = p;
        }
        app.world_mut().insert_resource(PlayerExposure {
            illumination: 1.0,
            visibility: 1.0,
            level: 4,
        });
        run(&mut app, 1);
        chased |= brain(&app, g).state == AwarenessState::Pursuit;
    }
    assert_eq!(app.world().resource::<AlarmCount>().0, 1);
    assert!(chased, "{:?}", brain(&app, g).state);
    assert_eq!(brain(&app, g).known_bodies.len(), 1);
}

#[test]
fn a_guard_follows_a_known_body_he_sees_move() {
    let from = V3::new(0.0, 0.25, -4.0);
    let to = V3::new(2.0, 1.2, -4.0);
    let other = V3::new(-6.0, 0.25, -4.0);
    let watcher = || {
        let mut g = brain_at(Vec3::Y * 1.6, Vec3::NEG_Z);
        g.known_bodies = vec![other, from];
        g
    };
    // Seen where it lay, or where it is now: the entry moves along.
    let mut g = watcher();
    follow_moved_body(&mut g, from, to, &NoOcclusion);
    assert_eq!(g.known_bodies, vec![other, to]);
    let behind = V3::new(0.0, 1.2, 4.0);
    let mut g = watcher();
    follow_moved_body(&mut g, from, behind, &NoOcclusion);
    assert_eq!(g.known_bodies, vec![other, behind]);
    let mut g = watcher();
    g.facing = V3::new(0.0, 0.0, 1.0);
    follow_moved_body(&mut g, from, behind, &NoOcclusion);
    assert_eq!(g.known_bodies, vec![other, behind]);
    // Behind a wall at both ends: he saw nothing move.
    let mut g = watcher();
    let screen = wall(Vec3::new(-3.0, 0.0, -2.5), Vec3::new(3.0, 3.0, -2.0));
    follow_moved_body(&mut g, from, to, &screen);
    assert_eq!(g.known_bodies, vec![other, from]);
    // A body he does not know stays news; his memory stays as it is.
    let mut g = watcher();
    let stranger = V3::new(0.0, 0.25, -9.0);
    follow_moved_body(&mut g, stranger, to, &NoOcclusion);
    assert_eq!(g.known_bodies, vec![other, from]);
    // A guard knocked out sees nothing.
    let mut g = watcher();
    assert!(rr_core::ai::knock_out(&mut g));
    follow_moved_body(&mut g, from, to, &NoOcclusion);
    assert_eq!(g.known_bodies, vec![other, from]);
}

#[test]
fn guards_see_a_body_low_on_the_floor_and_high_on_the_shoulder() {
    let at = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(lying_body_point(at), V3::new(1.0, 2.25, 3.0));
    assert_eq!(carried_body_point(at), V3::new(1.0, 3.2, 3.0));
}

/// Gerald watches the player lift a body 1.5 m away, more than the match
/// radius, carry it for half a second and put it down, then looks away.
/// Gerald has eyes for the body only. Returns his alarms, his memory of bodies and where the
/// body lies at the end.
fn watch_a_body_lifted(knows_it: bool) -> (usize, Vec<V3>, Vec3) {
    let mut app = crate::testing::game_app();
    app.init_resource::<AlarmCount>()
        .add_systems(Update, count_alarm_events);
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let ahead = vec3(brain(&app, g).facing).with_y(0.0).normalize();
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let lying = gf + ahead * 4.0;
    let info = app.world().get::<GuardInfo>(g).unwrap().clone();
    let mut knocked = Guard::new(GuardId(77), v3(lying), Vec::new(), 1);
    assert!(rr_core::ai::knock_out(&mut knocked));
    let body = app
        .world_mut()
        .spawn((
            GuardBrain(knocked),
            info,
            GuardIntent::default(),
            Transform::from_translation(lying),
        ))
        .id();
    let view = brain(&app, g).params.view_distance;
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.patrol = vec![v3(gf)];
        b.0.params.suspicion_rise = 0.0;
        b.0.params.hearing_threshold = f32::MAX;
        if knows_it {
            b.0.known_bodies = vec![lying_body_point(lying)];
        } else {
            // He looks away until the body is on the shoulder.
            b.0.params.view_distance = 0.0;
        }
    }
    crate::testing::place(&mut app, lying + side * 1.5, lying);
    run(&mut app, 2);
    crate::testing::command(&mut app, crate::player::GameCommand::Interact);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(body).is_some());
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .params
        .view_distance = view;
    run(&mut app, 29);
    assert!(app.world().get::<Carried>(body).is_some());
    crate::testing::command(&mut app, crate::player::GameCommand::Interact);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(body).is_none());
    // He saw it put down, then looks away: only that sight moves his memory.
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .params
        .view_distance = 0.0;
    run(&mut app, 29);
    (
        app.world().resource::<AlarmCount>().0,
        brain(&app, g).known_bodies,
        feet(&app, body),
    )
}

#[test]
fn a_guard_who_knows_a_body_sees_it_lifted_and_put_down_without_an_alarm() {
    let (alarms, known, lies) = watch_a_body_lifted(true);
    assert_eq!(alarms, 0);
    assert_eq!(known, vec![lying_body_point(lies)]);
}

#[test]
fn a_guard_who_does_not_know_a_body_sees_it_lifted_and_raises_the_alarm_once() {
    let (alarms, known, lies) = watch_a_body_lifted(false);
    assert_eq!(alarms, 1);
    assert_eq!(known, vec![lying_body_point(lies)]);
}

#[test]
fn a_noise_opens_a_sleepers_eyes_and_he_raises_the_alarm() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let def = GuardDef {
        id: GuardId(6),
        name: "Albrecht Fuchs",
        role: GuardRole::Sleeper,
        route: vec![v3(gf)],
    };
    let (_, sleeper, _) = mission_guard(&def, 7, None);
    assert!((sleeper.params.view_distance - SLEEPER_VIEW).abs() < f32::EPSILON);
    let facing = brain(&app, g).facing;
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0 = Guard { facing, ..sleeper };
    // A thief in full light, three metres in front of his bed.
    let ahead = vec3(facing).with_y(0.0).normalize();
    let thief = gf + ahead * 3.0;
    light_up(&mut app, thief);
    {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        s.body.position = thief;
        s.previous = thief;
    }
    run(&mut app, 60);
    let asleep = brain(&app, g);
    assert_eq!(asleep.state, AwarenessState::Routine, "{asleep:?}");
    assert!((asleep.params.view_distance - SLEEPER_VIEW).abs() < f32::EPSILON);
    app.world_mut().write_message(Noise(NoiseEvent {
        pos: v3(thief),
        loudness: 1.8,
        kind: NoiseKind::Door,
    }));
    run(&mut app, 2);
    let awake = brain(&app, g);
    assert_ne!(awake.state, AwarenessState::Routine);
    assert!((awake.params.view_distance - 18.0).abs() < f32::EPSILON);
    run(&mut app, 60);
    let b = brain(&app, g);
    assert!(b.state.is_alert(), "{b:?}");
}

#[test]
fn waking_changes_a_sleepers_eyes_only() {
    let mut trainee = brain_at(Vec3::ZERO, Vec3::X);
    trainee.params = trainee_params();
    trainee.state = AwarenessState::Investigating;
    let before = trainee.clone();
    wake(&mut trainee);
    assert_eq!(trainee, before, "a trainee keeps his short sight");
}

#[test]
fn knocked_out_guards_slump_and_stop_walking() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    let before = feet(&app, g);
    run(&mut app, 90);
    assert_eq!(feet(&app, g), before);
    let slump = app
        .world_mut()
        .query::<&GuardBody>()
        .single(app.world())
        .unwrap()
        .slump;
    assert!((slump - 1.0).abs() < 1e-6, "{slump}");
}

#[test]
fn a_paused_world_stands_still_and_resumes() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        let p = gf + Vec3::new(-1.2, 0.0, 0.0);
        s.body.position = p;
        s.previous = p;
    }
    // The low moon leaves the foot of the north wall in shadow.
    light_up(&mut app, gf + Vec3::new(-1.2, 0.0, 0.0));
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(gf)];
    let lit = PlayerExposure {
        illumination: 1.0,
        visibility: 1.0,
        level: 4,
    };
    // Let Gerald notice the player, then pause.
    while brain(&app, g).state != AwarenessState::Alerted {
        app.world_mut().insert_resource(lit);
        run(&mut app, 1);
    }
    app.insert_resource(crate::player::Overlay::Pause);
    run(&mut app, 1);
    let frozen = (brain(&app, g), feet(&app, g));
    let clock = app.world().resource::<Time<Virtual>>().elapsed();
    for _ in 0..300 {
        app.world_mut().insert_resource(lit);
        run(&mut app, 1);
    }
    assert_eq!(brain(&app, g), frozen.0, "no thinking while paused");
    assert_eq!(feet(&app, g), frozen.1, "no walking while paused");
    assert_eq!(app.world().resource::<Time<Virtual>>().elapsed(), clock);
    let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    assert!((hp - 100.0).abs() < f32::EPSILON, "{hp}");
    // Resume: the world goes on and Gerald strikes the player.
    app.insert_resource(crate::player::Overlay::None);
    let mut caught = false;
    for _ in 0..300 {
        app.world_mut().insert_resource(lit);
        run(&mut app, 1);
        if app.world().resource::<crate::vitals::PlayerHealth>().0.hp < 100.0 {
            caught = true;
            break;
        }
    }
    assert!(caught, "state {:?}", brain(&app, g).state);
}

#[derive(Resource, Default)]
struct DoorPlanning {
    goals: Vec<(Entity, Vec3)>,
    ticks: Vec<(bool, crate::nav::search_probe::Work)>,
}

fn prepare_door_tick(study: Res<DoorPlanning>, mut guards: Query<&mut GuardIntent>) {
    for &(entity, goal) in &study.goals {
        let mut intent = guards.get_mut(entity).unwrap();
        intent.goal = Some(goal);
        intent.speed = 0.0;
    }
    crate::nav::search_probe::SEARCH.set(Some(crate::nav::search_probe::Work::default()));
}

fn measure_door_tick(nav: Res<Nav>, mut study: ResMut<DoorPlanning>) {
    let work = crate::nav::search_probe::SEARCH.take().unwrap();
    study.ticks.push((nav.is_changed(), work));
}

/// Finds a free cell outside the guard's connected region. Cardinal flood
/// fill is enough: a legal diagonal has both side cells free.
fn disconnected_goal(grid: &NavGrid, feet: Vec3) -> Option<Vec3> {
    use std::collections::{HashSet, VecDeque};
    let start = grid.nearest_walkable(feet)?;
    let mut reached = HashSet::from([start]);
    let mut visit = VecDeque::from([start]);
    while let Some((x, z)) = visit.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if let (Some(x), Some(z)) = (x.checked_add_signed(dx), z.checked_add_signed(dz))
                && grid.is_walkable((x, z))
                && reached.insert((x, z))
            {
                visit.push_back((x, z));
            }
        }
    }
    (0..grid.height())
        .flat_map(|z| (0..grid.width()).map(move |x| (x, z)))
        .find(|&cell| grid.is_walkable(cell) && !reached.contains(&cell))
        .map(|cell| grid.center_of(cell))
}

fn pin_door_study_goals(app: &mut App, guard_count: usize) {
    let world = app.world_mut();
    let mut guards: Vec<_> = world
        .query::<(Entity, &GuardBrain, &Transform)>()
        .iter(world)
        .map(|(entity, brain, transform)| {
            let feet = brain
                .0
                .patrol
                .first()
                .copied()
                .map_or(transform.translation, crate::bridge::vec3);
            let goal = brain
                .0
                .patrol
                .last()
                .copied()
                .map_or(transform.translation, crate::bridge::vec3);
            (brain.0.id, entity, feet, goal)
        })
        .collect();
    assert_eq!(guards.len(), guard_count);
    guards.sort_unstable_by_key(|&(id, ..)| id);
    for &(_, entity, feet, _) in &guards {
        world.get_mut::<Transform>(entity).unwrap().translation = feet;
    }
    let grid = &world.resource::<Nav>().ground();
    let (stranded, unreachable) = guards
        .iter()
        .find_map(|&(_, entity, feet, _)| Some((entity, disconnected_goal(grid, feet)?)))
        .expect("a guard on the closed grid has a disconnected goal");
    let goals = guards
        .into_iter()
        .map(|(_, entity, _, patrol)| {
            (
                entity,
                if entity == stranded {
                    unreachable
                } else {
                    patrol
                },
            )
        })
        .collect();
    world.resource_mut::<DoorPlanning>().goals = goals;
}

fn sample_door_move(app: &mut App, label: &str, guards: usize) -> usize {
    app.world_mut().resource_mut::<DoorPlanning>().ticks.clear();
    // Includes the grid change and the rest of the yard door's visible swing.
    crate::testing::run(app, 24);
    let ticks = &app.world().resource::<DoorPlanning>().ticks;
    let changes: Vec<_> = ticks
        .iter()
        .enumerate()
        .filter(|(_, (changed, _))| *changed)
        .collect();
    assert_eq!(changes.len(), 1, "{label}: grid change frames");
    let first = changes[0].0;
    let planning = first..first + guards;
    let plans: Vec<_> = ticks[planning.clone()]
        .iter()
        .map(|(_, work)| *work)
        .collect();
    eprintln!("S3 {label}: {plans:?}");
    // Only guards whose path runs into a changed cell, or whose goal is out
    // of reach, plan again, starting on the changed frame. The others keep
    // their paths and plan on their own timers: at most one search a frame.
    assert_eq!(plans[0].runs, 1, "{label}: nobody planned on the change");
    for (tick, (_, work)) in ticks.iter().enumerate() {
        assert!(work.runs <= 1, "{label}: A* runs in tick {tick}: {work:?}");
        // One update is one rendered frame here: its whole budget.
        assert!(work.expanded <= PLAN_BUDGET, "{label}: tick {tick}");
        assert!(work.started <= PLAN_STARTS, "{label}: tick {tick}");
    }
    for work in &plans {
        if work.unreachable > 0 {
            assert!(
                work.expanded <= 1024,
                "{label}: unreachable search expanded {work:?}"
            );
        }
    }
    plans.iter().map(|work| work.unreachable).sum()
}

#[test]
fn door_events_measure_guard_plans_on_the_changed_frame() {
    use crate::interact::{Door, PlayerInventory};
    use bevy::ecs::schedule::SingleThreadedExecutor;
    use rr_core::campaign::MissionId;
    use rr_core::inventory::{ItemKind, KeyId};

    for (mission, key, guards) in [
        (MissionId::Tutorial, None, 1),
        (MissionId::Mansion, Some("service_gate_key"), 6),
        (MissionId::Warehouse, Some("loading_door_key"), 5),
    ] {
        let mut app = crate::testing::game_app();
        crate::flow::start_mission(app.world_mut(), mission);
        crate::testing::run(&mut app, 2);
        app.init_resource::<DoorPlanning>()
            .edit_schedule(FixedUpdate, |schedule| {
                schedule.set_executor(SingleThreadedExecutor::new());
            })
            .add_systems(
                FixedUpdate,
                prepare_door_tick.after(guard_think).before(guard_move),
            )
            .add_systems(FixedUpdate, measure_door_tick.after(guard_move));
        pin_door_study_goals(&mut app, guards);
        crate::testing::run(&mut app, 8);

        if let Some(key) = key {
            let key = ItemKind::Key(KeyId(key.to_owned()));
            app.world_mut()
                .resource_mut::<PlayerInventory>()
                .0
                .add(key.clone())
                .unwrap();
            sample_door_move(&mut app, &format!("{mission:?} unlock"), guards);
            app.world_mut()
                .resource_mut::<PlayerInventory>()
                .0
                .remove(&key)
                .unwrap();
            crate::flow::reset_key_doors(app.world_mut());
        } else {
            let door = app
                .world_mut()
                .query_filtered::<Entity, With<Door>>()
                .single(app.world())
                .unwrap();
            app.world_mut().get_mut::<Door>(door).unwrap().open = true;
            sample_door_move(&mut app, "Tutorial open", guards);
            app.world_mut().get_mut::<Door>(door).unwrap().open = false;
        }
        let unreachable = sample_door_move(&mut app, &format!("{mission:?} close"), guards);
        assert!(unreachable > 0, "{mission:?}: no unreachable goal");
    }
}

#[test]
fn one_long_frame_spends_only_one_planning_slot() {
    use bevy::ecs::schedule::SingleThreadedExecutor;
    use rr_core::campaign::MissionId;

    let mut app = crate::testing::game_app();
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    crate::testing::run(&mut app, 2);
    app.init_resource::<DoorPlanning>()
        .edit_schedule(FixedUpdate, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        })
        .add_systems(
            FixedUpdate,
            prepare_door_tick.after(guard_think).before(guard_move),
        )
        .add_systems(FixedUpdate, measure_door_tick.after(guard_move));
    pin_door_study_goals(&mut app, 6);
    crate::testing::run(&mut app, 8);
    let world = app.world_mut();
    world.resource_mut::<DoorPlanning>().ticks.clear();
    world.resource_mut::<Nav>().set_changed();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.update();
    let ticks = &app.world().resource::<DoorPlanning>().ticks;
    assert!(ticks.len() > 1, "the frame ran several fixed ticks");
    assert_eq!(ticks.iter().map(|(_, work)| work.runs).sum::<usize>(), 1);
}

/// Pins one guard's goal and speed after he thinks and records his feet
/// after every move.
#[derive(Resource)]
struct Pin {
    guard: Entity,
    goal: Vec3,
    speed: f32,
    steps: Vec<Vec3>,
}

fn pin_intent(pin: Res<Pin>, mut intents: Query<&mut GuardIntent>) {
    let mut intent = intents.get_mut(pin.guard).unwrap();
    intent.goal = Some(pin.goal);
    intent.speed = pin.speed;
    intent.face = None;
}

fn record_feet(mut pin: ResMut<Pin>, guards: Query<&Transform>) {
    let feet = guards.get(pin.guard).unwrap().translation;
    pin.steps.push(feet);
}

/// The yard with its door open and Gerald `out` metres in front of the
/// doorway, his goal 1.5 m behind it. Returns the app, the door, the
/// doorway's middle and the unit normal that points to Gerald's side.
fn at_the_open_yard_door(out: f32) -> (App, Entity, Vec3, Vec3) {
    use crate::interact::Door;
    use rr_core::campaign::MissionId;

    let mut app = crate::testing::game_app();
    crate::flow::start_mission(app.world_mut(), MissionId::Tutorial);
    crate::testing::run(&mut app, 2);
    let (door, spec) = app
        .world_mut()
        .query::<(Entity, &Door)>()
        .iter(app.world())
        .map(|(e, d)| (e, d.spec.clone()))
        .next()
        .unwrap();
    app.world_mut().get_mut::<Door>(door).unwrap().open = true;
    crate::testing::run(&mut app, 120);
    assert_eq!(app.world().get::<Door>(door).unwrap().t, 1.0);
    let middle = spec.center(0.0).with_y(0.0);
    let grid = &app.world().resource::<Nav>().ground();
    // The leaf lies along x when closed: the doorway's normal is z.
    let normal = [Vec3::Z, Vec3::NEG_Z]
        .into_iter()
        .find(|n| grid.walkable_at(middle + *n * out) && grid.walkable_at(middle - *n * 1.5))
        .expect("free ground on both sides of the doorway");
    let guard = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let start = middle + normal * out;
    app.world_mut()
        .get_mut::<Transform>(guard)
        .unwrap()
        .translation = start;
    *app.world_mut().get_mut::<GuardWalk>(guard).unwrap() = GuardWalk::default();
    app.insert_resource(Pin {
        guard,
        goal: middle - normal * 1.5,
        speed: 0.0,
        steps: Vec::new(),
    })
    .add_systems(
        FixedUpdate,
        (
            pin_intent.after(guard_think).before(guard_move),
            record_feet.after(guard_move),
        ),
    );
    crate::testing::run(&mut app, 3);
    assert!(
        !app.world().get::<GuardWalk>(guard).unwrap().path.is_empty(),
        "a path through the open doorway"
    );
    (app, door, middle, normal)
}

#[test]
fn a_door_closing_in_a_fixed_tick_stops_the_guard_in_the_same_frame() {
    use crate::interact::Door;
    let (mut app, door, middle, normal) = at_the_open_yard_door(1.0);
    app.world_mut().resource_mut::<Pin>().speed = 6.0;
    app.world_mut().resource_mut::<Pin>().steps.clear();
    app.world_mut().get_mut::<Door>(door).unwrap().open = false;
    // One rendered frame of twelve fixed ticks: at 6 m/s he would walk
    // 1.2 m, through the doorway, on the path planned while it was open.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    let steps = &app.world().resource::<Pin>().steps;
    assert!(
        steps.len() >= 10,
        "fixed ticks in the frame: {}",
        steps.len()
    );
    for (tick, feet) in steps.iter().enumerate() {
        let side = (*feet - middle).dot(normal);
        assert!(side > 0.3, "tick {tick}: into the closed door, {side} m");
    }
}

/// Lets Gerald walk from 1.2 m in front of the open yard door towards his
/// goal behind it until his feet are `shut_at` metres or less in front of
/// the doorway's middle, then shuts the door and runs 30 frames. Returns
/// where he stood when it shut and where he stood after each fixed tick,
/// both in metres in front of the doorway (negative: behind it).
fn shut_the_yard_door_at(shut_at: f32) -> (f32, Vec<f32>) {
    use crate::interact::Door;
    let (mut app, door, middle, normal) = at_the_open_yard_door(1.2);
    let side = move |feet: Vec3| (feet - middle).dot(normal);
    let guard = app.world().resource::<Pin>().guard;
    app.world_mut().resource_mut::<Pin>().speed = 1.5;
    let mut frames = 0;
    while side(feet(&app, guard)) > shut_at {
        app.update();
        frames += 1;
        assert!(frames < 120, "he never reached the doorway");
    }
    let shut = side(feet(&app, guard));
    app.world_mut().resource_mut::<Pin>().steps.clear();
    app.world_mut().get_mut::<Door>(door).unwrap().open = false;
    run(&mut app, 30);
    let steps = app
        .world()
        .resource::<Pin>()
        .steps
        .iter()
        .map(|f| side(*f))
        .collect();
    (shut, steps)
}

#[test]
fn a_guard_in_a_closing_doorway_steps_back_on_his_own_side() {
    // In the doorway, still in front of the leaf, the door shuts on him.
    let (shut_at, steps) = shut_the_yard_door_at(0.15);
    assert!(shut_at > 0.035, "already past the leaf: {shut_at} m");
    for (tick, side) in steps.iter().enumerate() {
        assert!(
            *side >= shut_at - 1e-3,
            "tick {tick}: a step through the closed door, {side} m"
        );
    }
    let last = *steps.last().unwrap();
    assert!(last > 0.3, "not back on his own side: {last} m");
}

#[test]
fn a_door_shutting_behind_a_guard_who_passed_the_leaf_leaves_him_on_his_side() {
    // He has passed the leaf (0.035 m thick on each side) when it shuts.
    let (shut_at, steps) = shut_the_yard_door_at(-0.15);
    assert!(shut_at < -0.035, "not past the leaf yet: {shut_at} m");
    for (tick, side) in steps.iter().enumerate() {
        assert!(
            *side <= shut_at + 1e-3,
            "tick {tick}: back through the closed door, {side} m"
        );
    }
    let last = *steps.last().unwrap();
    assert!(last < -0.3, "still in the closed doorway: {last} m");
}

#[test]
fn without_a_grid_he_walks_straight_and_on_a_solid_grid_he_stands() {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(6.0, 3.0, 6.0),
    };
    let start = Vec3::new(1.0, 0.0, 3.0);
    let goal = Vec3::new(5.0, 0.0, 3.0);
    for (nav, path, repath) in [
        (None, vec![goal], REPATH_SECONDS),
        (Some(build_nav(yard, &[yard])), Vec::new(), f32::INFINITY),
    ] {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                20,
            )))
            .add_systems(Update, guard_move);
        if let Some(nav) = nav {
            app.insert_resource(Nav::new(nav));
        }
        let g = app
            .world_mut()
            .spawn((
                GuardBrain(brain_at(start, Vec3::X)),
                GuardInfo {
                    name: "Ruprecht".to_string(),
                    voice: VoiceId::Sergeant,
                    body: model::OTTOKAR,
                    peg: None,
                },
                GuardIntent {
                    goal: Some(goal),
                    speed: 0.0,
                    face: None,
                },
                GuardWalk::default(),
                Transform::from_translation(start),
            ))
            .id();
        run(&mut app, 2);
        let walk = app.world().get::<GuardWalk>(g).unwrap();
        assert_eq!((walk.path.clone(), walk.repath), (path, repath));
        assert_eq!(walk.planned_for, Some(goal));
    }
}

#[test]
fn the_way_back_retraces_the_trail_to_free_ground() {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(6.0, 3.0, 2.0),
    };
    let door = Aabb {
        min: Vec3::new(3.0, 0.0, 0.0),
        max: Vec3::new(3.1, 3.0, 2.0),
    };
    let open = build_nav(yard, &[]);
    let shut = build_nav(yard, &[door]);
    let p = |x: f32| Vec3::new(x, 0.0, 1.0);
    let mut trail = VecDeque::new();
    // Blocked ground and points too near the last one are not kept.
    extend_trail(&shut, &mut trail, p(3.0));
    assert!(trail.is_empty());
    for x in [1.0, 1.05, 2.0, 2.75, 3.0] {
        extend_trail(&open, &mut trail, p(x));
    }
    assert_eq!(trail, [p(1.0), p(2.0), p(2.75), p(3.0)]);
    // Free feet or no trail: nothing to retrace.
    let boxes = [door];
    assert_eq!(way_back(&shut, &boxes, &trail, p(1.0)), None);
    assert_eq!(way_back(&shut, &boxes, &VecDeque::new(), p(3.05)), None);
    // In the closed doorway: back along the trail to its newest free point
    // (2.75 lies in the door's band, widened by the guard's radius).
    assert!(!shut.walkable_at(p(2.75)));
    assert_eq!(
        way_back(&shut, &boxes, &trail, p(3.05)),
        Some(vec![p(3.0), p(2.75), p(2.0)])
    );
    // No free point left on the trail: he stands.
    let walled = build_nav(yard, &[yard]);
    assert_eq!(way_back(&walled, &boxes, &trail, p(3.05)), Some(Vec::new()));
    // Past the leaf when it shut: the trail lies behind the door, so he
    // steps on to the nearest free cell on his own side instead.
    let mut passed = trail.clone();
    passed.push_back(p(3.2));
    let beyond = Vec3::new(3.25, 0.0, 1.0);
    assert_eq!(
        way_back(&shut, &boxes, &passed, beyond),
        Some(vec![Vec3::new(3.75, 0.0, 1.0)])
    );
    assert_eq!(step_off(&walled, &boxes, beyond), None);
    assert_eq!(step_off(&shut, &boxes, p(-1.0)), None, "outside the grid");
    // The trail keeps its newest points only.
    let mut long = VecDeque::new();
    for i in 0..TRAIL_POINTS + 3 {
        extend_trail(&open, &mut long, p(0.3 + 0.2 * i as f32));
    }
    assert_eq!(long.len(), TRAIL_POINTS);
    assert_eq!(long.front(), Some(&p(0.3 + 0.2 * 3.0)));
}

#[test]
fn walls_count_only_where_they_block_a_guard() {
    use crate::collision::Aabb;
    let across = |y0: f32, y1: f32| Aabb {
        min: Vec3::new(3.0, y0, 0.0),
        max: Vec3::new(3.1, y1, 2.0),
    };
    let (a, b) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(5.0, 0.0, 1.0));
    assert!(wall_between(&[across(0.0, 2.0)], a, b));
    assert!(!wall_between(
        &[across(0.0, 2.0)],
        a,
        Vec3::new(2.0, 0.0, 1.0)
    ));
    // A rug below the knees and a beam over the head do not block.
    assert!(!wall_between(&[across(0.0, 0.2), across(2.0, 2.5)], a, b));
    // Upstairs the band counts from his own feet (BUG-005): a desk on his
    // floor blocks, a crate on the floor below does not.
    let up = |p: Vec3| p + Vec3::Y * 4.0;
    assert!(wall_between(&[across(4.0, 4.8)], up(a), up(b)));
    assert!(!wall_between(&[across(0.0, 1.5)], up(a), up(b)));
    // Feet inside the leaf: he may leave it on either side.
    assert!(!wall_between(
        &[across(0.0, 2.0)],
        Vec3::new(3.05, 0.0, 1.0),
        a
    ));
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(6.0, 3.0, 2.0),
    };
    let shut = build_nav(yard, &[across(0.0, 2.0)]);
    assert!(path_clear(&shut, a, &[]));
    assert!(path_clear(
        &shut,
        a,
        &[Vec3::new(2.0, 0.0, 1.0), Vec3::new(2.0, 0.0, 0.5)]
    ));
    assert!(!path_clear(&shut, a, &[Vec3::new(2.0, 0.0, 1.0), b]));
    assert!(!path_clear(&shut, a, &[b]));
}

#[test]
fn a_guard_in_routine_skips_the_posts_on_other_floors() {
    let post = |x: f32, y: f32| V3::new(x, y, 0.0);
    let round = vec![
        post(0.0, 0.0),
        post(1.0, 4.0),
        post(2.0, 0.2),
        post(3.0, -3.0),
    ];
    let mut g = Guard::new(GuardId(1), V3::ZERO, round.clone(), 7);
    // On his floor (within 0.3 m): he keeps his post and his wait.
    g.patrol_index = 4;
    g.wait_timer = 1.0;
    skip_other_floors(&mut g, 0.0);
    assert_eq!((g.patrol_index, g.wait_timer), (4, 1.0));
    // Off his floor: on to the next post of his floor, a new wait.
    g.patrol_index = 1;
    skip_other_floors(&mut g, 0.0);
    assert_eq!((g.patrol_index, g.wait_timer), (2, 0.0));
    // Past the end it wraps round to the first post.
    g.patrol_index = 3;
    skip_other_floors(&mut g, 0.0);
    assert_eq!(g.patrol_index, 0);
    // Upstairs only the second post is his: he keeps to it.
    g.patrol_index = 3;
    skip_other_floors(&mut g, 4.0);
    assert_eq!(g.patrol_index, 1);
    // No post on his floor: the round stays as it is.
    g.patrol_index = 2;
    g.wait_timer = 1.0;
    skip_other_floors(&mut g, 8.0);
    assert_eq!((g.patrol_index, g.wait_timer), (2, 1.0));
    // Out of Routine his round waits, and so does his look around.
    g.state = AwarenessState::Investigating;
    skip_other_floors(&mut g, 0.0);
    assert_eq!((g.patrol_index, g.wait_timer), (2, 1.0));
    // A guard with no round has nothing to skip.
    let mut sentry = Guard::new(GuardId(2), V3::ZERO, Vec::new(), 7);
    skip_other_floors(&mut sentry, 0.0);
    assert_eq!(sentry.patrol_index, 0);
}

#[test]
fn settle_posts_moves_the_posts_of_his_floor_he_cannot_reach_to_a_cell_he_reaches() {
    // Cells of 1 m; a wall fills the third column, west and east are apart.
    let wall = Aabb {
        min: Vec3::new(2.0, 0.0, 0.0),
        max: Vec3::new(3.0, 3.0, 3.0),
    };
    let build = |boxes: &[Aabb]| {
        NavGrid::build(
            Vec2::ZERO,
            Vec2::new(4.0, 3.0),
            1.0,
            boxes,
            0.0,
            NAV_LOW,
            NAV_HIGH,
        )
    };
    let grid = build(&[wall]);
    let feet = Vec3::new(0.5, 0.0, 0.5);
    let mut patrol = vec![
        // In the wall, but on another floor: it stays.
        V3::new(2.6, 4.0, 1.5),
        // In the wall, nearer to the east cell than to the west one.
        V3::new(2.6, 0.2, 1.5),
        // Free, but on the far side of the wall: out of his reach.
        V3::new(3.5, 0.0, 0.5),
        // Free and on his side: it stays.
        V3::new(0.6, 0.0, 2.4),
    ];
    settle_posts(&grid, feet, &mut patrol);
    assert_eq!(
        patrol,
        vec![
            V3::new(2.6, 4.0, 1.5),
            V3::new(1.5, 0.2, 1.5),
            V3::new(1.5, 0.0, 0.5),
            V3::new(0.6, 0.0, 2.4),
        ]
    );
    // With no free cell at all, a post stays where it was.
    let solid = build(&[Aabb {
        min: Vec3::new(-1.0, 0.0, -1.0),
        max: Vec3::new(5.0, 3.0, 4.0),
    }]);
    let mut lost = vec![V3::new(2.6, 0.0, 1.5)];
    settle_posts(&solid, feet, &mut lost);
    assert_eq!(lost, vec![V3::new(2.6, 0.0, 1.5)]);
    // Placed east of the wall (a load behind a shut door) with no post of
    // his on that side: his round is not his pocket's, so it stays.
    let mut round = vec![V3::new(0.5, 0.0, 0.5), V3::new(1.5, 0.0, 2.5)];
    settle_posts(&grid, Vec3::new(3.5, 0.0, 1.5), &mut round);
    assert_eq!(round, vec![V3::new(0.5, 0.0, 0.5), V3::new(1.5, 0.0, 2.5)]);
    // A post on a blocked cell that he can still arrive at (the cell he
    // reaches nearest to it lies within his arrival radius) is his and
    // stays; so the post beyond the wall moves to his side.
    let mut saved = vec![V3::new(2.0, 0.0, 0.5), V3::new(3.5, 0.0, 2.5)];
    settle_posts(&grid, feet, &mut saved);
    assert_eq!(saved, vec![V3::new(2.0, 0.0, 0.5), V3::new(1.5, 0.0, 2.5)]);
    // Just beyond his arrival radius it moves.
    let mut far = vec![V3::new(0.5, 0.0, 0.5), V3::new(2.01, 0.0, 0.5)];
    settle_posts(&grid, feet, &mut far);
    assert_eq!(far, vec![V3::new(0.5, 0.0, 0.5), V3::new(1.5, 0.0, 0.5)]);
}

#[test]
fn settle_posts_moves_a_post_in_a_shut_door_whose_nearest_free_cell_lies_beyond() {
    // Quarter-metre cells in one row; a shut door's leaf fills x 2.0 to
    // 2.1. A post inside the leaf at x 2.15 lies 0.275 m from the free cell
    // on his side (x 1.875), within his arrival radius, but the free cell
    // nearest to it lies beyond the door (x 2.375). His path search aims
    // there and stops short, so the post moves to the cell on his side.
    let leaf = Aabb {
        min: Vec3::new(2.0, 0.0, -1.0),
        max: Vec3::new(2.1, 3.0, 1.0),
    };
    let grid = NavGrid::build(
        Vec2::ZERO,
        Vec2::new(4.0, 0.25),
        0.25,
        &[leaf],
        0.0,
        NAV_LOW,
        NAV_HIGH,
    );
    let feet = Vec3::new(0.375, 0.0, 0.125);
    let in_leaf = V3::new(2.15, 0.0, 0.125);
    assert_eq!(
        grid.nearest_walkable(vec3(in_leaf))
            .map(|c| grid.center_of(c).x),
        Some(2.375)
    );
    let mut round = vec![V3::new(0.375, 0.0, 0.125), in_leaf];
    settle_posts(&grid, feet, &mut round);
    assert_eq!(
        round,
        vec![V3::new(0.375, 0.0, 0.125), V3::new(1.875, 0.0, 0.125)]
    );
    // Seen from beyond the door the same post is his: it stays.
    let mut beyond = vec![V3::new(3.625, 0.0, 0.125), in_leaf];
    settle_posts(&grid, Vec3::new(3.625, 0.0, 0.125), &mut beyond);
    assert_eq!(beyond, vec![V3::new(3.625, 0.0, 0.125), in_leaf]);
}

#[test]
fn gerald_placed_in_the_shut_shed_keeps_his_round_and_walks_out_once_it_opens() {
    use crate::interact::Door;
    use rr_core::campaign::MissionId;
    let mut app = crate::testing::game_app();
    crate::flow::start_mission(app.world_mut(), MissionId::Tutorial);
    run(&mut app, 2);
    *app.world_mut().resource_mut::<crate::player::Phase>() = crate::player::Phase::Dead;
    let door = app
        .world_mut()
        .query_filtered::<Entity, With<Door>>()
        .single(app.world())
        .unwrap();
    app.world_mut().get_mut::<Door>(door).unwrap().open = false;
    run(&mut app, 120);
    let g = gerald_entity(&mut app);
    let round = brain(&app, g).patrol;
    // In the shed, behind its shut door: none of his posts is in reach.
    let inside = Vec3::new(-12.875, 0.0, -9.875);
    let grid = app.world().resource::<Nav>().ground().clone();
    assert!(grid.walkable_at(inside), "free floor in the shed");
    for post in &round {
        let at = vec3(*post);
        assert_ne!(
            grid.nearest_reachable(inside, at),
            grid.cell_of(at),
            "{post:?}"
        );
    }
    // A load puts him there: his walk starts afresh.
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = inside;
    *app.world_mut().get_mut::<GuardWalk>(g).unwrap() = GuardWalk::default();
    run(&mut app, 3);
    assert_eq!(
        brain(&app, g).patrol,
        round,
        "his posts stay out in the yard"
    );
    app.world_mut().get_mut::<Door>(door).unwrap().open = true;
    run(&mut app, 60 * 20);
    assert_eq!(brain(&app, g).patrol, round);
    // Twenty seconds on he walks his round out in the yard.
    let out = feet(&app, g);
    assert!(
        out.xz().distance(inside.xz()) > 8.0,
        "still near the shed: {out}"
    );
}

/// A 30 m square cut into a winding corridor by walls every 1.5 m, each
/// open at alternate ends: a reachable route that needs more cells than one
/// frame's budget.
fn winding_yard() -> NavGrid {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(30.0, 3.0, 30.0),
    };
    let walls: Vec<Aabb> = (1..20)
        .map(|i| {
            let z = 1.5 * i as f32;
            let (x0, x1) = if i % 2 == 0 { (2.0, 30.0) } else { (0.0, 28.0) };
            Aabb {
                min: Vec3::new(x0, 0.0, z - 0.05),
                max: Vec3::new(x1, 3.0, z + 0.05),
            }
        })
        .collect();
    build_nav(yard, &walls)
}

#[derive(Resource, Default)]
struct FrameWork(Vec<crate::nav::search_probe::Work>);

fn open_probe() {
    crate::nav::search_probe::SEARCH.set(Some(crate::nav::search_probe::Work::default()));
}

fn close_probe(mut frames: ResMut<FrameWork>) {
    frames
        .0
        .push(crate::nav::search_probe::SEARCH.take().unwrap());
}

#[test]
fn new_and_resumed_searches_share_one_budget_and_a_deferred_route_finishes_within_k_frames() {
    let grid = winding_yard();
    let from = Vec3::new(1.0, 0.0, 0.7);
    let goal = Vec3::new(29.0, 0.0, 29.3);
    open_probe();
    let alone = grid.find_path_toward(from, goal).unwrap();
    let cells = crate::nav::search_probe::SEARCH.take().unwrap().expanded;
    assert!(alone.1, "the goal is in reach");
    assert!(cells > PLAN_BUDGET, "one search needs {cells} cells");
    // Two guards want the same route; K frames give the budget for both.
    let k = (2 * cells).div_ceil(PLAN_BUDGET);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(Nav::new(grid))
        .init_resource::<FrameWork>()
        .edit_schedule(Update, |schedule| {
            schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        })
        .add_systems(Update, (open_probe, guard_move, close_probe).chain());
    let guards: Vec<Entity> = (0..2)
        .map(|i| {
            let mut brain = brain_at(from, Vec3::X);
            brain.id = GuardId(i);
            app.world_mut()
                .spawn((
                    GuardBrain(brain),
                    GuardInfo {
                        name: "Ruprecht".to_string(),
                        voice: VoiceId::Sergeant,
                        body: model::OTTOKAR,
                        peg: None,
                    },
                    GuardIntent {
                        goal: Some(goal),
                        speed: 0.0,
                        face: None,
                    },
                    GuardWalk::default(),
                    Transform::from_translation(from),
                ))
                .id()
        })
        .collect();
    let planned = |app: &App, g: Entity| app.world().get::<GuardWalk>(g).unwrap().planned_for;
    // The first update has no time step: nothing moves or plans.
    app.update();
    let idle = app.world_mut().resource_mut::<FrameWork>().0.remove(0);
    assert_eq!(idle, crate::nav::search_probe::Work::default());
    let mut done_at = [None, None];
    for frame in 1..=k + 2 {
        app.update();
        for (i, g) in guards.iter().enumerate() {
            if done_at[i].is_none() && planned(&app, *g).is_some() {
                done_at[i] = Some(frame);
            }
        }
    }
    eprintln!("S3 deferred route: {cells} cells, K = {k}, done in frames {done_at:?}");
    let work = &app.world().resource::<FrameWork>().0;
    for (frame, w) in work.iter().enumerate() {
        assert!(w.expanded <= PLAN_BUDGET, "frame {frame}: {w:?}");
        assert!(w.started <= PLAN_STARTS, "frame {frame}: {w:?}");
    }
    // Every frame until both are done spends the whole budget, the new
    // search taking what the resumed one left.
    let busy: usize = work.iter().map(|w| w.expanded).sum();
    assert_eq!(busy, 2 * cells);
    let shared = work
        .iter()
        .position(|w| w.runs == 1 && w.started == 1)
        .expect("a frame that finishes one search and starts the other");
    assert_eq!(work[shared].expanded, PLAN_BUDGET);
    assert!(
        done_at[0].unwrap() <= cells.div_ceil(PLAN_BUDGET),
        "{done_at:?}"
    );
    assert!(done_at[1].unwrap() <= k, "{done_at:?}, K = {k}");
    for g in guards {
        assert_eq!(app.world().get::<GuardWalk>(g).unwrap().path, alone.0);
    }
}

/// A bare world that runs `guard_move` every 20 ms on `grid`.
fn walking_app(grid: NavGrid) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )))
        .insert_resource(Nav::new(grid))
        .add_systems(Update, guard_move);
    app
}

/// A guard with brain id `id` at `start` who wants to walk to `goal`.
fn walker(app: &mut App, id: u32, start: Vec3, goal: Vec3, speed: f32) -> Entity {
    let mut brain = brain_at(start, Vec3::X);
    brain.id = GuardId(id);
    app.world_mut()
        .spawn((
            GuardBrain(brain),
            GuardInfo {
                name: "Ruprecht".to_string(),
                voice: VoiceId::Sergeant,
                body: model::OTTOKAR,
                peg: None,
            },
            GuardIntent {
                goal: Some(goal),
                speed,
                face: None,
            },
            GuardWalk::default(),
            Transform::from_translation(start),
        ))
        .id()
}

#[test]
fn a_quickload_drops_the_search_a_guard_had_open() {
    let grid = winding_yard();
    let from = Vec3::new(1.0, 0.0, 0.7);
    let goal = Vec3::new(29.0, 0.0, 29.3);
    let mut app = walking_app(grid.clone());
    let g = walker(&mut app, 0, from, goal, 0.0);
    // No time step yet; then a search that needs more than one frame.
    run(&mut app, 2);
    let walk = app.world().get::<GuardWalk>(g).unwrap();
    assert_eq!((walk.planned_for, walk.path.len()), (None, 0));
    // A quickload puts him two corridors further on with a fresh walk,
    // as the save code does.
    let loaded = Vec3::new(1.0, 0.0, 3.7);
    app.world_mut()
        .entity_mut(g)
        .insert((GuardWalk::default(), Transform::from_translation(loaded)));
    run(&mut app, 4);
    let walk = app.world().get::<GuardWalk>(g).unwrap();
    assert_eq!(walk.planned_for, Some(goal));
    assert_eq!(
        walk.path,
        grid.find_path_toward(loaded, goal).unwrap().0,
        "a path planned from where he stood before the load"
    );
}

#[test]
fn a_search_is_dropped_when_the_goal_moves_more_than_half_a_metre() {
    let grid = winding_yard();
    let from = Vec3::new(1.0, 0.0, 0.7);
    let goal = Vec3::new(29.0, 0.0, 29.3);
    for (moved, planned) in [(0.4, goal), (1.0, goal - Vec3::X)] {
        let mut planner = Planner::default();
        planner.tick(1, false);
        assert!(
            planner
                .plan(&grid, Entity::PLACEHOLDER, from, goal)
                .is_none()
        );
        let now = goal - Vec3::X * moved;
        let mut frame = 1;
        let ((path, _), for_goal) = loop {
            frame += 1;
            planner.tick(frame, false);
            if let Some(done) = planner.plan(&grid, Entity::PLACEHOLDER, from, now) {
                break done;
            }
            assert!(frame < 6, "no plan after {frame} frames");
        };
        assert_eq!(for_goal, planned, "goal moved {moved} m");
        assert_eq!(path.last(), Some(&planned), "goal moved {moved} m");
    }
}

#[test]
fn a_door_off_his_path_leaves_a_guard_walking_and_one_on_it_makes_him_plan_again() {
    use crate::collision::Aabb;
    let yard = Aabb {
        min: Vec3::ZERO,
        max: Vec3::new(12.0, 3.0, 6.0),
    };
    let mut app = walking_app(build_nav(yard, &[]));
    let guards = [(0, 2.0), (1, 4.0)].map(|(id, z)| {
        walker(
            &mut app,
            id,
            Vec3::new(1.0, 0.0, z),
            Vec3::new(11.0, 0.0, z),
            1.5,
        )
    });
    run(&mut app, 3);
    let walks = |app: &App| guards.map(|g| app.world().get::<GuardWalk>(g).unwrap().clone());
    let steps = |app: &App| guards.map(|g| feet(app, g));
    for walk in walks(&app) {
        assert_eq!(walk.path.len(), 1, "{walk:?}");
    }
    // A door far from both paths changes the grid.
    let far = Aabb {
        min: Vec3::new(5.0, 0.0, 5.6),
        max: Vec3::new(6.0, 3.0, 6.0),
    };
    assert!(
        app.world_mut()
            .resource_mut::<Nav>()
            .ground_mut()
            .rebuild(&[far])
    );
    let (before, paths) = (steps(&app), walks(&app).map(|w| w.path));
    app.update();
    for (i, walk) in walks(&app).iter().enumerate() {
        assert_eq!(walk.path, paths[i], "guard {i} lost his path");
        assert!(
            steps(&app)[i].x > before[i].x + 0.02,
            "guard {i} paused: {} to {}",
            before[i],
            steps(&app)[i]
        );
    }
    // A door across both paths: both plan again, one after the other.
    let across = Aabb {
        min: Vec3::new(7.0, 0.0, 1.0),
        max: Vec3::new(7.2, 3.0, 5.0),
    };
    assert!(
        app.world_mut()
            .resource_mut::<Nav>()
            .ground_mut()
            .rebuild(&[far, across])
    );
    let before = steps(&app);
    app.update();
    let waiting: Vec<usize> = (0..2)
        .filter(|&i| walks(&app)[i].planned_for.is_none())
        .collect();
    assert_eq!(waiting.len(), 1, "{:?}", walks(&app));
    assert_eq!(steps(&app)[waiting[0]], before[waiting[0]]);
    app.update();
    let grid = &app.world().resource::<Nav>().ground();
    for (i, walk) in walks(&app).iter().enumerate() {
        assert!(walk.planned_for.is_some(), "guard {i}: {walk:?}");
        let mut from = steps(&app)[i];
        for &point in &walk.path {
            assert!(grid.line_walkable(from, point), "guard {i}: {walk:?}");
            from = point;
        }
    }
}

#[test]
fn without_a_level_layout_no_grid_is_built() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.insert_resource(StaticWorld::default());
    world.run_system_once(sync_nav).unwrap();
    assert!(!world.contains_resource::<Nav>());
    // With a layout the grid appears.
    world.insert_resource(practice_yard().layout);
    world.run_system_once(sync_nav).unwrap();
    assert!(world.contains_resource::<Nav>());
}

#[test]
fn a_frame_without_time_leaves_the_guards_unmoved_by_noise() {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let before = brain(&app, g);
    app.world_mut().write_message(Noise(NoiseEvent {
        pos: before.pos,
        loudness: 1.8,
        kind: NoiseKind::Footstep(rr_core::stealth::Surface::Stone),
    }));
    app.world_mut().insert_resource(Time::<()>::default());
    app.world_mut().run_system_once(guard_think).unwrap();
    assert_eq!(brain(&app, g), before);
    // The same noise in a frame that has time is heard.
    let mut t = Time::<()>::default();
    t.advance_by(Duration::from_secs_f64(1.0 / 60.0));
    app.world_mut().insert_resource(t);
    app.world_mut().run_system_once(guard_think).unwrap();
    assert!(brain(&app, g).suspicion > before.suspicion);
}

/// Hits made in 120 frames by Gerald, fighting a lit player one metre
/// away, while the mission is in `phase`: the pause of up to 0.8 s and
/// the blow of 0.75 s fit in.
fn hits_in(phase: Phase) -> usize {
    #[derive(Resource, Default)]
    struct Hits(usize);
    let mut app = guard_app();
    app.init_resource::<Hits>().add_systems(
        Update,
        |mut events: MessageReader<GuardEvent>, mut n: ResMut<Hits>| {
            n.0 += events
                .read()
                .filter(|e| matches!(e, GuardEvent::Hit(_)))
                .count();
        },
    );
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let p = gf + Vec3::new(-1.0, 0.0, 0.0);
    {
        let mut s = app.world_mut().resource_mut::<PlayerState>();
        s.body.position = p;
        s.previous = p;
    }
    light_up(&mut app, p);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.patrol = vec![v3(gf)];
        b.0.state = AwarenessState::Pursuit;
        b.0.last_known = Some(v3(p + Vec3::Y * 1.6));
    }
    app.insert_resource(phase);
    for _ in 0..120 {
        app.world_mut().insert_resource(PlayerExposure {
            illumination: 1.0,
            visibility: 1.0,
            level: 4,
        });
        run(&mut app, 1);
    }
    app.world().resource::<Hits>().0
}

#[test]
fn a_player_out_of_play_is_never_caught() {
    assert!(hits_in(Phase::Playing) > 0);
    assert_eq!(hits_in(Phase::Dead), 0);
    assert_eq!(hits_in(Phase::Complete), 0);
}

#[test]
fn things_hung_on_a_guard_are_left_where_they_hang() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let body = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBody>>()
        .single(app.world())
        .unwrap();
    let hung = Transform::from_xyz(0.3, 1.0, 0.2);
    let on_guard = app.world_mut().spawn((hung, ChildOf(g))).id();
    let on_body = app.world_mut().spawn((hung, ChildOf(body))).id();
    // A joint of a body that is not there.
    let stray = app
        .world_mut()
        .spawn((
            model::rig::GuardJoint {
                joint: model::body::Joint::Chest,
                rest: Vec3::Y,
                body: on_guard,
            },
            hung,
        ))
        .id();
    run(&mut app, 30);
    for e in [on_guard, on_body, stray] {
        assert_eq!(*app.world().get::<Transform>(e).unwrap(), hung);
    }
}

// ---- S3 probe (scratch) -----------------------------------------------------

pub(crate) fn mission_guard_app(id: rr_core::campaign::MissionId) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(crate::textures::TextureSettings { max_size: 8 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(crate::mission_level::SelectedMission(id))
        .add_plugins((
            crate::input::InputActionsPlugin,
            crate::textures::TexturePlugin,
            crate::level::LevelPlugin,
            crate::mission_level::MissionLevelPlugin,
            crate::player::PlayerPlugin,
            crate::vitals::VitalsPlugin,
            crate::stealth::StealthPlugin,
            crate::hud::HudPlugin,
            GuardsPlugin,
        ));
    app.update();
    app.update();
    app
}

/// The study question of the guard bodies: patrols keep moving. Every guard
/// with at least two posts on the floor he starts on walks his round in
/// both missions for a minute: he reaches at least two new posts and never
/// stands still longer than his wait at a post allows. Bruno, Ottilie and
/// Lorenz also have a post on another floor; they skip it. (Bodies apart:
/// `two_guards_a_metre_apart_do_not_overlap` and the passage tests; the
/// rounds watched here never meet.)
#[test]
fn every_guard_whose_posts_share_his_floor_keeps_walking_his_round() {
    use rr_core::campaign::MissionId;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let mut app = mission_guard_app(id);
        *app.world_mut().resource_mut::<crate::player::Phase>() = crate::player::Phase::Dead;
        let mut query = app
            .world_mut()
            .query::<(Entity, &GuardBrain, &GuardInfo, &Transform)>();
        let rounds: Vec<(Entity, String)> = query
            .iter(app.world())
            .filter(|(_, b, _, t)| {
                let own = |p: &&V3| (p.y - t.translation.y).abs() < 0.05;
                b.0.patrol.iter().filter(own).count() > 1
            })
            .map(|(e, _, i, _)| (e, i.name.clone()))
            .collect();
        assert!(rounds.len() >= 3, "{id:?}: too few rounds to watch");
        for name in ["Bruno", "Ottilie", "Lorenz"] {
            let watched = rounds.iter().any(|(_, n)| n == name);
            let in_mission = match name {
                "Lorenz" => id == MissionId::Warehouse,
                _ => id == MissionId::Mansion,
            };
            assert_eq!(watched, in_mission, "{id:?}: {name}");
        }
        let mut posts = vec![0usize; rounds.len()];
        let mut index: Vec<usize> = rounds
            .iter()
            .map(|(e, _)| brain(&app, *e).patrol_index)
            .collect();
        let mut last: Vec<Vec3> = rounds.iter().map(|(e, _)| feet(&app, *e)).collect();
        let mut still = vec![0u32; rounds.len()];
        let mut longest = vec![0u32; rounds.len()];
        for _ in 0..60 * 60 {
            app.update();
            let now: Vec<Vec3> = rounds.iter().map(|(e, _)| feet(&app, *e)).collect();
            for (i, (entity, _)) in rounds.iter().enumerate() {
                let at = brain(&app, *entity).patrol_index;
                if at != index[i] {
                    posts[i] += 1;
                    index[i] = at;
                }
                still[i] = if now[i].distance(last[i]) < 1e-4 {
                    still[i] + 1
                } else {
                    0
                };
                longest[i] = longest[i].max(still[i]);
            }
            last = now;
        }
        for (i, (_, name)) in rounds.iter().enumerate() {
            assert!(posts[i] >= 2, "{id:?} {name} reached {} posts", posts[i]);
            let longest_s = longest[i] as f32 / 60.0;
            assert!(longest_s <= 3.0, "{id:?} {name} stood {longest_s} s");
        }
    }
}

// ---- BUG-005: each guard walks on his own floor ----------------------------

/// The entity of the guard called `name`.
fn guard_named(app: &mut App, name: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &GuardInfo)>()
        .iter(app.world())
        .find(|(_, i)| i.name == name)
        .map_or_else(|| panic!("no guard called {name}"), |(e, _)| e)
}

/// True when a box of the level holds a floor level with `feet` under them.
fn on_a_floor(boxes: &[Aabb], feet: Vec3) -> bool {
    boxes.iter().any(|b| {
        (b.max.y - feet.y).abs() <= 0.05
            && (b.min.x..=b.max.x).contains(&feet.x)
            && (b.min.z..=b.max.z).contains(&feet.z)
    })
}

/// Runs `frames` frames with the player out of play (nobody sees him) and
/// returns the feet of `guard` after each.
fn walk_unseen(app: &mut App, guard: Entity, frames: usize) -> Vec<Vec3> {
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    (0..frames)
        .map(|_| {
            app.update();
            feet(app, guard)
        })
        .collect()
}

#[test]
fn a_guard_upstairs_walks_round_his_own_furniture_and_never_steps_off_his_floor() {
    use rr_core::campaign::MissionId;
    let mut app = mission_guard_app(MissionId::Warehouse);
    let pieter = guard_named(&mut app, "Pieter");
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    let start = feet(&app, pieter);
    assert!(
        (start.y - 4.0).abs() < 1e-4,
        "Pieter starts upstairs: {start}"
    );
    // The office desk, upstairs. His round runs from its west end to his
    // post south-east of it: the straight line between the two crosses the
    // desk, so only the grid of his floor takes him round it.
    let desk = Aabb {
        min: Vec3::new(8.0, 4.0, -6.0),
        max: Vec3::new(10.5, 4.8, -5.0),
    };
    assert!(boxes.contains(&desk));
    let round = [Vec3::new(7.25, 4.0, -5.25), Vec3::new(10.75, 4.0, -6.75)];
    let interior = app.world().resource::<LevelLayout>().interior;
    let grid = floor_nav(interior, &boxes, 4.0);
    assert!(round.iter().all(|&p| grid.walkable_at(p)), "free posts");
    let crosses =
        crate::arrows::segment_aabb(round[0] + Vec3::Y * 0.4, round[1] + Vec3::Y * 0.4, &desk);
    assert!(crosses.is_some(), "the straight line crosses the desk");
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(pieter).unwrap();
        b.0.patrol = round.iter().map(|&p| v3(p)).collect();
        b.0.patrol_index = 0;
    }
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    let mut laps = 0;
    let mut index = brain(&app, pieter).patrol_index;
    for _ in 0..60 * 40 {
        app.update();
        let p = feet(&app, pieter);
        let nearest = Vec2::new(
            p.x.clamp(desk.min.x, desk.max.x),
            p.z.clamp(desk.min.z, desk.max.z),
        );
        let clear = p.xz().distance(nearest);
        assert!(
            clear > NAV_RADIUS - 0.05,
            "walked into his desk at {p}: {clear} m"
        );
        assert!(on_a_floor(&boxes, p), "stepped off his floor at {p}");
        let now = brain(&app, pieter).patrol_index;
        laps += usize::from(now == 0 && index != 0);
        index = now;
    }
    assert!(laps >= 2, "he keeps walking his round: {laps} laps in 40 s");
}

/// Slams a door at `at` for three frames: loud enough to wake a sleeper.
fn slam_at(app: &mut App, at: Vec3) {
    for _ in 0..3 {
        app.world_mut().write_message(Noise(NoiseEvent {
            pos: v3(at),
            loudness: 1.8,
            kind: NoiseKind::Door,
        }));
        app.update();
    }
}

/// True when `p` lies over the open hall of the mansion: between the hall
/// walls and south of the gallery, where the upper floor has no boards.
fn over_the_open_hall(p: Vec3) -> bool {
    (-3.0..=3.0).contains(&p.x) && p.z > -4.5
}

#[test]
fn a_woken_sleeper_upstairs_walks_round_his_bed_and_never_over_the_open_hall() {
    use rr_core::campaign::MissionId;
    let mut app = mission_guard_app(MissionId::Mansion);
    let fuchs = guard_named(&mut app, "Albrecht Fuchs");
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    let start = feet(&app, fuchs);
    assert!(
        (start.y - 3.5).abs() < 1e-4,
        "Fuchs sleeps upstairs: {start}"
    );
    // His bed, upstairs. A door slams behind it, between the bed and the
    // north wall: the straight line from his post crosses the bed, and the
    // library below has nothing under it where it crosses the bed, so only
    // the grid of his floor takes him round it.
    let bed = Aabb {
        min: Vec3::new(-10.0, 3.5, -6.0),
        max: Vec3::new(-8.0, 4.1, -3.0),
    };
    assert!(boxes.contains(&bed));
    let behind = Vec3::new(-9.0, 3.5, -6.75);
    let interior = app.world().resource::<LevelLayout>().interior;
    let upper = floor_nav(interior, &boxes, 3.5);
    assert!(upper.walkable_at(behind), "free behind the bed");
    assert_eq!(
        upper.nearest_reachable(start, behind),
        upper.cell_of(behind)
    );
    let crosses = crate::arrows::segment_aabb(start + Vec3::Y * 0.4, behind + Vec3::Y * 0.4, &bed);
    assert!(crosses.is_some(), "the straight line crosses the bed");
    let ground = floor_nav(interior, &boxes, 0.0);
    // Below the line across the bed the library is free; only its last
    // quarter metre runs into the reach of a shelf on the north wall.
    assert!(
        ground.line_walkable(start, start.lerp(behind, 0.95)),
        "nothing below the line"
    );
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    slam_at(&mut app, behind);
    let woken = brain(&app, fuchs);
    assert_eq!(woken.state, AwarenessState::Investigating, "{woken:?}");
    assert!(
        (woken.params.view_distance - 18.0).abs() < f32::EPSILON,
        "awake"
    );
    // He walks round the bed there and back (out through his door to the
    // gallery: `fuchs_follows_an_alarm_from_his_bedroom_to_the_gallery`). Only the grid of his floor
    // keeps him out of his bed.
    let trail = walk_unseen(&mut app, fuchs, 60 * 40);
    for &p in &trail {
        let nearest = Vec2::new(
            p.x.clamp(bed.min.x, bed.max.x),
            p.z.clamp(bed.min.z, bed.max.z),
        );
        let clear = p.xz().distance(nearest);
        assert!(
            clear > NAV_RADIUS - 0.05,
            "walked into his bed at {p}: {clear} m"
        );
        assert!(on_a_floor(&boxes, p), "stepped off his floor at {p}");
        assert!(!over_the_open_hall(p), "walked over the open hall at {p}");
    }
    // He walks to where he heard the slam, within his arrival radius; the
    // noise puts that point a little off the door.
    let heard = vec3(woken.last_known.expect("he heard the slam"));
    let near = trail
        .iter()
        .map(|p| p.xz().distance(heard.xz()))
        .fold(f32::INFINITY, f32::min);
    assert!(
        near <= rr_core::ai::ARRIVE_RADIUS + 0.05,
        "he goes to look behind the bed: {near} m from {heard}"
    );
    assert!(heard.z < bed.min.z, "he heard it behind the bed: {heard}");
    let back = brain(&app, fuchs);
    assert_eq!(back.state, AwarenessState::Routine, "{back:?}");
    let home = feet(&app, fuchs);
    assert!(home.distance(start) < 0.6, "back at his post: {home}");
}

#[test]
fn a_hall_guard_never_stands_over_the_cellar_stairs_well() {
    use rr_core::campaign::MissionId;
    let mut app = mission_guard_app(MissionId::Mansion);
    let bruno = guard_named(&mut app, "Bruno");
    // The well of the cellar stair in the hall floor.
    let well = (Vec2::new(1.5, -7.0), Vec2::new(3.0, -4.0));
    let at = feet(&app, bruno);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(bruno).unwrap();
        b.0.patrol = vec![
            v3(Vec3::new(-1.0, 0.0, -5.5)),
            v3(Vec3::new(2.25, 0.0, -5.5)),
        ];
        b.0.patrol_index = 0;
    }
    assert!(at.y.abs() < 1e-4, "Bruno walks the ground floor: {at}");
    let trail = walk_unseen(&mut app, bruno, 60 * 40);
    let near: f32 = trail
        .iter()
        .map(|p| p.xz().distance(Vec2::new(2.25, -5.5)))
        .fold(f32::INFINITY, f32::min);
    // The post lies 0.75 m inside the well's edge: he walks up to the edge.
    assert!(near < 1.25, "he goes to the post by the well: {near} m");
    // A cell counts by its centre, so his centre may reach a little more
    // than an eighth of a metre past the edge, never further.
    let margin = NAV_CELL * 0.5 + 0.01;
    for p in trail {
        let over = p.x > well.0.x + margin
            && p.x < well.1.x - margin
            && p.z > well.0.y + margin
            && p.z < well.1.y - margin;
        assert!(!over, "stood over the well at {p}");
    }
}

// ---- bodies: guards at arm's length (WISH-057) ------------------------------

/// Puts the player at `p`, standing still.
fn place_player(app: &mut App, p: Vec3) {
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body.position = p;
    s.previous = p;
}

/// Distance on the ground between guard `g` and the player.
fn ground_gap(app: &App, g: Entity) -> f32 {
    let p = app.world().resource::<PlayerState>().position();
    feet(app, g).xz().distance(p.xz())
}

fn health(app: &App) -> f32 {
    app.world().resource::<crate::vitals::PlayerHealth>().0.hp
}

#[test]
fn a_pursuing_guard_strikes_from_arms_length_and_never_closer() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let p = gf + Vec3::new(-3.0, 0.0, 0.0);
    place_player(&mut app, p);
    light_up(&mut app, p);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.patrol = vec![v3(gf)];
        b.0.state = AwarenessState::Pursuit;
        b.0.suspicion = 1.0;
        b.0.last_known = Some(v3(p));
    }
    let mut nearest = f32::INFINITY;
    let mut struck_at = None;
    for _ in 0..300 {
        let before = ground_gap(&app, g);
        run(&mut app, 1);
        nearest = nearest.min(ground_gap(&app, g));
        if health(&app) < 100.0 {
            struck_at = Some(before);
            break;
        }
    }
    // He stands off once the thief is within his reach (1.25 m), closes
    // to his stand-off in the pause and strikes from there (0.11.0).
    let struck_at = struck_at.expect("Gerald struck the player");
    let from_stand_off = rr_core::body::GUARD_STAND_OFF - 1e-3..=rr_core::body::CATCH_REACH;
    assert!(
        from_stand_off.contains(&struck_at),
        "struck from {struck_at}"
    );
    assert!(
        nearest >= rr_core::body::GUARD_STAND_OFF - 1e-3,
        "came as close as {nearest}"
    );
    assert_eq!(brain(&app, g).state, AwarenessState::Pursuit);
    // He closes to his stand-off and stands still there while he strikes
    // again.
    run(&mut app, 20);
    let gap = ground_gap(&app, g);
    assert!(
        (gap - rr_core::body::GUARD_STAND_OFF).abs() < 0.01,
        "settled at {gap}"
    );
    let here = feet(&app, g);
    // The recovery, a new pause and the next blow: at most 2.35 s.
    run(&mut app, 130);
    assert_eq!(feet(&app, g), here);
    assert_two_practice_blows(&app);
}

/// The thief's health after two blows of Gerald's practice sword (34
/// each): the idle recovery may give back up to 2 points between them.
fn assert_two_practice_blows(app: &App) {
    let hp = health(app);
    let two = 100.0 - 2.0 * rr_core::ai::fight::PRACTICE_SWORD_DAMAGE;
    assert!((two..=two + 2.0).contains(&hp), "two blows: {hp}");
}

/// Gives Gerald a patrol between `a` and `b`, starting towards `a`. He
/// sees nothing in the distance and hears nothing at all, so only a bump
/// can tell him of the player.
fn numb_patrol_between(app: &mut App, g: Entity, a: Vec3, b: Vec3) {
    let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    brain.0.patrol = vec![v3(a), v3(b)];
    brain.0.patrol_index = 0;
    brain.0.params.view_distance = 0.0;
    brain.0.params.hearing_threshold = f32::MAX;
}

/// Seconds after `start` at which Gerald first reached each state, and at
/// which the player was first hurt, over `frames` frames.
fn watch_states(
    app: &mut App,
    g: Entity,
    frames: usize,
) -> (Vec<(AwarenessState, f32)>, Option<f32>, Option<f32>) {
    let mut seen: Vec<(AwarenessState, f32)> = Vec::new();
    let mut bumped = None;
    let mut hurt = None;
    for frame in 1..=frames {
        run(app, 1);
        let t = frame as f32 / 60.0;
        let state = brain(app, g).state;
        if seen.last().is_none_or(|(s, _)| *s != state) {
            seen.push((state, t));
        }
        if bumped.is_none() && app.world().get::<GuardWalk>(g).unwrap().bump > 0.0 {
            bumped = Some(t);
        }
        if hurt.is_none() && health(app) < 100.0 {
            hurt = Some(t);
        }
    }
    (seen, bumped, hurt)
}

#[test]
fn a_guard_who_bumps_a_hidden_player_notices_him() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    let b = a + Vec3::new(-4.0, 0.0, 0.0);
    numb_patrol_between(&mut app, g, b, a);
    // In his way, in the dark, out of his (numbed) sight.
    place_player(&mut app, a + Vec3::new(-2.0, 0.0, 0.0));
    let (seen, bumped, hurt) = watch_states(&mut app, g, 60 * 6);
    let bumped = bumped.expect("he walked into the player");
    let reached = |s: AwarenessState| seen.iter().find(|(x, _)| *x == s).map(|(_, t)| t - bumped);
    eprintln!(
        "bump at {bumped:.3} s; after it: {seen:?}; hurt {:?}",
        hurt.map(|h| h - bumped)
    );
    assert!(reached(AwarenessState::Suspicious).is_some(), "{seen:?}");
    assert!(reached(AwarenessState::Pursuit).is_some(), "{seen:?}");
    // The pursuit 1.45 s after the bump, then the pause (at most 0.8 s)
    // and the blow (0.75 s).
    let hurt = hurt.expect("he struck the player") - bumped;
    assert!(hurt < 3.1, "struck {hurt} s after the bump");
}

#[test]
fn a_searching_guard_who_bumps_a_hidden_player_pursues_him() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    let p = a + Vec3::new(-3.0, 0.0, 0.0);
    numb_patrol_between(&mut app, g, a, a);
    place_player(&mut app, p);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.state = AwarenessState::Searching;
        b.0.suspicion = 1.0;
        b.0.last_known = Some(v3(p));
        b.0.search_points = vec![v3(p), v3(a)];
        b.0.search_index = 0;
    }
    let (seen, bumped, hurt) = watch_states(&mut app, g, 60 * 3);
    let bumped = bumped.expect("he ran into the player");
    eprintln!("bump at {bumped:.3} s; {seen:?}; hurt {hurt:?}");
    let pursuit = seen
        .iter()
        .find(|(s, _)| *s == AwarenessState::Pursuit)
        .map(|(_, t)| t - bumped)
        .expect("he pursues");
    assert!(
        pursuit <= 1.0 / 60.0 + 1e-4,
        "pursued {pursuit} s after the bump"
    );
    assert!(hurt.is_some(), "and catches him");
}

#[test]
fn a_bump_is_not_felt_through_a_wall() {
    // Gerald was just bumped; the player stands 0.6 m away, in the dark.
    // Only a line of sight lets the bump tell him.
    let suspicion = |walled: bool| {
        let mut app = guard_app();
        let g = gerald_entity(&mut app);
        let gf = feet(&app, g);
        numb_patrol_between(&mut app, g, gf, gf);
        place_player(&mut app, gf + Vec3::new(-0.62, 0.0, 0.0));
        if walled {
            let mut world = app.world_mut().resource_mut::<StaticWorld>();
            world.collision.boxes.push(Aabb {
                min: gf + Vec3::new(-0.315, 0.0, -2.0),
                max: gf + Vec3::new(-0.305, 3.0, 2.0),
            });
        }
        run(&mut app, 2);
        app.world_mut().get_mut::<GuardWalk>(g).unwrap().bump = BUMP_MEMORY;
        run(&mut app, 10);
        brain(&app, g).suspicion
    };
    assert!(suspicion(false) > 0.1, "felt in the open");
    assert!(suspicion(true) < 1e-6, "not through the wall");
}

#[test]
fn a_bumped_guard_standing_still_does_not_see_a_player_who_walks_away() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    numb_patrol_between(&mut app, g, gf, gf);
    // The player still touches him, in the dark; the bump was nearly a
    // second ago. Gerald stands, so the touch is no new bump.
    place_player(&mut app, gf + Vec3::new(-0.62, 0.0, 0.0));
    run(&mut app, 2);
    app.world_mut().get_mut::<GuardWalk>(g).unwrap().bump = 0.2;
    run(&mut app, 13);
    assert_eq!(app.world().get::<GuardWalk>(g).unwrap().bump, 0.0);
    let felt = brain(&app, g).suspicion;
    assert!(felt > 0.0, "he felt the player while the bump lasted");
    // The player walks away; Gerald, standing, no longer sees him.
    place_player(&mut app, gf + Vec3::new(-5.0, 0.0, 0.0));
    run(&mut app, 120);
    let later = brain(&app, g);
    assert!(later.suspicion < felt, "{felt} then {}", later.suspicion);
    assert!(!later.state.is_alert(), "{:?}", later.state);
}

#[test]
fn a_hidden_player_standing_on_a_patrol_post_does_not_stall_the_guard() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    let b = a + Vec3::new(-4.0, 0.0, 0.0);
    numb_patrol_between(&mut app, g, b, a);
    place_player(&mut app, b);
    let (seen, bumped, _) = watch_states(&mut app, g, 60 * 8);
    assert!(bumped.is_some(), "he walked up to the player");
    assert!(
        seen.iter().any(|(s, _)| s.is_alert()),
        "he notices him: {seen:?}"
    );
}

#[test]
fn a_guard_step_cut_short_into_a_wall_is_not_taken() {
    use bevy::ecs::system::RunSystemOnce;
    // A wall face at x = 0 (solid for x < 0). Gerald hugs it walking north;
    // the player stands in his way.
    let wall = Aabb {
        min: Vec3::new(-1.0, 0.0, -10.0),
        max: Vec3::new(0.0, 3.0, 10.0),
    };
    let from = Vec3::new(0.31, 0.0, 0.0);
    let goal = Vec3::new(0.31, 0.0, -5.0);
    let step = |boxes: Vec<Aabb>| {
        let mut app = guard_app();
        let g = gerald_entity(&mut app);
        place_player(&mut app, Vec3::new(0.8, 0.0, -0.45));
        app.insert_resource(StaticWorld {
            collision: crate::collision::CollisionWorld::new(boxes),
            ..StaticWorld::default()
        });
        app.world_mut().remove_resource::<Nav>();
        let mut e = app.world_mut().entity_mut(g);
        e.get_mut::<Transform>().unwrap().translation = from;
        *e.get_mut::<GuardIntent>().unwrap() = GuardIntent {
            goal: Some(goal),
            // 0.3 m in one sixtieth of a second.
            speed: 18.0,
            face: None,
        };
        let mut route = e.get_mut::<GuardWalk>().unwrap();
        route.path = vec![goal];
        route.planned_for = Some(goal);
        route.repath = 10.0;
        route.placed = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f64(1.0 / 60.0));
        app.world_mut().run_system_once(guard_move).unwrap();
        let bump = app.world().get::<GuardWalk>(g).unwrap().bump;
        (feet(&app, g), bump > 0.0)
    };
    // In the open the step slides round the player's edge, towards the wall.
    let (slid, bumped) = step(Vec::new());
    let gap = slid.xz().distance(Vec2::new(0.8, -0.45));
    assert!((gap - rr_core::body::BODY_CONTACT).abs() < 1e-4, "{gap}");
    assert!(slid.x < 0.29 && bumped, "{slid} {bumped}");
    // With the wall there, that slide would end inside it: not taken.
    let (stayed, bumped) = step(vec![wall]);
    assert_eq!(stayed, from);
    assert!(bumped, "the cut step is felt all the same");
    // A rug lower than the grid's step is no wall: he slides over it.
    let rug = Aabb {
        min: Vec3::new(-5.0, 0.0, -5.0),
        max: Vec3::new(5.0, 0.05, 5.0),
    };
    assert_eq!(step(vec![rug]).0, slid);
}

#[test]
fn a_guard_step_cut_short_over_a_hole_is_not_taken() {
    use bevy::ecs::system::RunSystemOnce;
    // West of x = 0.25 a well goes down to a cellar 3 m below; east of it
    // lies the floor. The edge lies on the half-metre lattice of the level
    // data, so it runs through the middle of a column of cells (x 0.125 to
    // 0.375). Gerald walks north 6 cm from the edge and the player stands
    // in his way, as in the wall test above.
    let well = Aabb {
        min: Vec3::new(-5.0, -3.2, -10.0),
        max: Vec3::new(0.25, -3.0, 10.0),
    };
    let floor = Aabb {
        min: Vec3::new(0.25, -0.2, -10.0),
        max: Vec3::new(5.0, 0.0, 10.0),
    };
    let interior = Aabb {
        min: Vec3::new(-5.0, -3.2, -10.0),
        max: Vec3::new(5.0, 3.0, 10.0),
    };
    let from = Vec3::new(0.31, 0.0, 0.0);
    let goal = Vec3::new(0.31, 0.0, -5.0);
    let step = |with_well: bool| {
        let boxes = if with_well {
            vec![well, floor]
        } else {
            vec![floor]
        };
        let mut app = guard_app();
        let g = gerald_entity(&mut app);
        place_player(&mut app, Vec3::new(0.8, 0.0, -0.45));
        app.insert_resource(Nav::new(floor_nav(interior, &boxes, 0.0)));
        app.insert_resource(StaticWorld {
            collision: crate::collision::CollisionWorld::new(boxes),
            ..StaticWorld::default()
        });
        let mut e = app.world_mut().entity_mut(g);
        e.get_mut::<Transform>().unwrap().translation = from;
        *e.get_mut::<GuardIntent>().unwrap() = GuardIntent {
            goal: Some(goal),
            speed: 18.0,
            face: None,
        };
        let mut route = e.get_mut::<GuardWalk>().unwrap();
        route.path = vec![goal];
        route.planned_for = Some(goal);
        route.repath = 10.0;
        route.placed = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f64(1.0 / 60.0));
        app.world_mut().run_system_once(guard_move).unwrap();
        let grid = app.world().resource::<Nav>().ground().clone();
        (feet(&app, g), grid)
    };
    // On a whole floor the step slides round the player's edge, westwards.
    let (slid, grid) = step(false);
    assert!(slid.x < 0.25 && slid.z < 0.0, "{slid}");
    assert!(grid.walkable_at(from) && grid.walkable_at(slid));
    // With the well there, that slide would end over it: not taken. The
    // cells of the column on the edge have two corners over the well, so
    // they count as the hole, though their centres lie on the edge itself.
    let (stayed, grid) = step(true);
    assert!(grid.over_hole(slid) && !grid.walkable_at(slid));
    assert!(grid.over_hole(from) && !grid.walkable_at(from));
    assert_eq!(stayed, from);
    // The next column east lies wholly on the floor and stays free.
    let east = Vec3::new(0.5, 0.0, 0.0);
    assert!(grid.walkable_at(east) && !grid.over_hole(east));
}

#[test]
fn a_guard_saved_inside_the_player_is_moved_apart_at_spawn() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let p = gf + Vec3::new(-0.2, 0.0, 0.0);
    place_player(&mut app, p);
    numb_patrol_between(&mut app, g, gf, gf);
    // As a load puts him back: his walk starts afresh.
    app.world_mut().entity_mut(g).insert(GuardWalk::default());
    run(&mut app, 1);
    let moved = feet(&app, g);
    let gap = moved.xz().distance(p.xz());
    assert!((gap - rr_core::body::BODY_CONTACT).abs() < 1e-4, "{gap}");
    // Along the line from the player through him.
    assert!(moved.x > gf.x && (moved.z - gf.z).abs() < 1e-4, "{moved}");
    // Once placed he is not moved again.
    place_player(&mut app, moved + Vec3::new(-0.1, 0.0, 0.0));
    run(&mut app, 1);
    assert_eq!(feet(&app, g), moved);
}

#[test]
fn place_apart_turns_away_from_walls_and_keeps_guards_outside_or_elsewhere() {
    let player = Vec3::new(0.0, 0.0, 0.0);
    let open = |_: Vec3| false;
    // Not inside: he stays.
    let out = Vec3::new(0.7, 0.0, 0.0);
    assert_eq!(place_apart(out, Vec3::NEG_Z, player, open), out);
    // Another floor: he stays.
    let above = Vec3::new(0.1, 2.0, 0.0);
    assert_eq!(place_apart(above, Vec3::NEG_Z, player, open), above);
    // Centres meet: behind him, against his facing (north), so south.
    let met = place_apart(player, Vec3::NEG_Z, player, open);
    assert!(met.abs_diff_eq(Vec3::new(0.0, 0.0, 0.6), 1e-5), "{met}");
    // Centres meet and he has no facing on the ground: south by default.
    let lost = place_apart(player, Vec3::Y, player, open);
    assert!(lost.abs_diff_eq(Vec3::new(0.0, 0.0, 0.6), 1e-5), "{lost}");
    // A wall east: the first free turn of the line.
    let inside = Vec3::new(0.2, 0.0, 0.0);
    let east_wall = |p: Vec3| p.x > 0.5;
    let turned = place_apart(inside, Vec3::NEG_Z, player, east_wall);
    assert!(
        (turned.xz().length() - 0.6).abs() < 1e-5 && turned.x <= 0.5,
        "{turned}"
    );
    // Walls all round: he stays.
    assert_eq!(place_apart(inside, Vec3::NEG_Z, player, |_| true), inside);
}

// ---- guard and guard ----------------------------------------------------------

/// A bare 12 m square world that runs `guard_move` every 20 ms, with
/// `walls` both in its grid and in its collision world.
fn passage_app(walls: &[Aabb]) -> App {
    let area = Aabb {
        min: Vec3::new(-6.0, 0.0, -6.0),
        max: Vec3::new(6.0, 3.0, 6.0),
    };
    let mut app = walking_app(build_nav(area, walls));
    app.insert_resource(StaticWorld {
        collision: crate::collision::CollisionWorld::new(walls.to_vec()),
        ..StaticWorld::default()
    });
    app
}

/// A wall along z at x = 0 with a 1.0 m door at z -0.5 to 0.5: its jambs
/// on the half-metre lattice, as in the levels.
fn door_wall() -> Vec<Aabb> {
    vec![
        Aabb {
            min: Vec3::new(-0.1, 0.0, -6.0),
            max: Vec3::new(0.1, 3.0, -0.5),
        },
        Aabb {
            min: Vec3::new(-0.1, 0.0, 0.5),
            max: Vec3::new(0.1, 3.0, 6.0),
        },
    ]
}

/// Two walls 1.0 m apart along x: a corridor at z -0.5 to 0.5.
fn corridor() -> Vec<Aabb> {
    vec![
        Aabb {
            min: Vec3::new(-6.0, 0.0, -0.725),
            max: Vec3::new(6.0, 3.0, -0.5),
        },
        Aabb {
            min: Vec3::new(-6.0, 0.0, 0.5),
            max: Vec3::new(6.0, 3.0, 0.725),
        },
    ]
}

const DOOR_Z: f32 = 0.0;

/// Runs `frames` steps of 20 ms; returns the nearest the two guards came
/// on the ground and, for each, the longest time in seconds he spent
/// giving way in one go.
fn watch_pair(app: &mut App, a: Entity, b: Entity, frames: usize) -> (f32, [f32; 2]) {
    let mut nearest = f32::INFINITY;
    let mut giving = [0.0_f32; 2];
    let mut longest = [0.0_f32; 2];
    for _ in 0..frames {
        app.update();
        nearest = nearest.min(feet(app, a).xz().distance(feet(app, b).xz()));
        for (i, g) in [a, b].into_iter().enumerate() {
            let gives = app.world().get::<GuardWalk>(g).unwrap().give_way.is_some();
            giving[i] = if gives { giving[i] + 0.02 } else { 0.0 };
            longest[i] = longest[i].max(giving[i]);
        }
    }
    (nearest, longest)
}

#[test]
fn a_guard_steps_round_another_guard() {
    let mut app = passage_app(&[]);
    let start = Vec3::new(-3.0, 0.0, 0.0);
    let goal = Vec3::new(3.0, 0.0, 0.0);
    let a = walker(&mut app, 1, start, goal, 1.4);
    let b = walker(&mut app, 2, Vec3::ZERO, Vec3::ZERO, 0.0);
    let (nearest, longest) = watch_pair(&mut app, a, b, 400);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    assert!(
        feet(&app, a).distance(goal) < 0.05,
        "got round: {}",
        feet(&app, a)
    );
    assert_eq!(
        feet(&app, b),
        Vec3::ZERO,
        "nobody pushes the one who stands"
    );
    assert_eq!(longest, [0.0, 0.0], "nobody gives way in the open");
}

#[test]
fn two_guards_a_metre_apart_do_not_overlap() {
    // Side by side, a metre apart, each walking to the other's side.
    let mut app = passage_app(&[]);
    let a = walker(
        &mut app,
        1,
        Vec3::new(-0.5, 0.0, -3.0),
        Vec3::new(0.5, 0.0, 3.0),
        1.4,
    );
    let b = walker(
        &mut app,
        2,
        Vec3::new(0.5, 0.0, -3.0),
        Vec3::new(-0.5, 0.0, 3.0),
        1.4,
    );
    let (nearest, _) = watch_pair(&mut app, a, b, 400);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    assert!(feet(&app, a).distance(Vec3::new(0.5, 0.0, 3.0)) < 0.05);
    assert!(feet(&app, b).distance(Vec3::new(-0.5, 0.0, 3.0)) < 0.05);
}

#[test]
fn two_patrols_meeting_in_a_one_metre_door_both_pass() {
    let mut app = passage_app(&door_wall());
    let west = Vec3::new(-4.0, 0.0, DOOR_Z);
    let east = Vec3::new(4.0, 0.0, DOOR_Z);
    let a = walker(&mut app, 1, west, east, 1.4);
    let b = walker(&mut app, 2, east, west, 1.4);
    let (nearest, longest) = watch_pair(&mut app, a, b, 1000);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    assert!(
        feet(&app, a).distance(east) < 0.05,
        "a passed: {}",
        feet(&app, a)
    );
    assert!(
        feet(&app, b).distance(west) < 0.05,
        "b passed: {}",
        feet(&app, b)
    );
    assert_eq!(longest[0], 0.0, "the lower id keeps his way");
    assert!(longest[1] > 0.0, "the higher id gave way");
}

#[test]
fn a_pursuing_guard_does_not_give_way_to_a_patrol() {
    let mut app = passage_app(&door_wall());
    let west = Vec3::new(-4.0, 0.0, DOOR_Z);
    let east = Vec3::new(4.0, 0.0, DOOR_Z);
    let patrol = walker(&mut app, 1, west, east, 1.4);
    let hunter = walker(&mut app, 2, east, west, 1.4);
    app.world_mut()
        .get_mut::<GuardBrain>(hunter)
        .unwrap()
        .0
        .state = AwarenessState::Pursuit;
    let (nearest, longest) = watch_pair(&mut app, patrol, hunter, 1000);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    assert!(longest[0] > 0.0, "the patrol gave way");
    assert_eq!(longest[1], 0.0, "the pursuer did not");
    assert!(
        feet(&app, hunter).distance(west) < 0.05,
        "{}",
        feet(&app, hunter)
    );
}

#[test]
fn a_guard_who_gives_way_goes_on_after_3_s_at_most() {
    // The other creeps through the door so slowly that he has not passed
    // after 3 s.
    let mut app = passage_app(&door_wall());
    let west = Vec3::new(-4.0, 0.0, DOOR_Z);
    let east = Vec3::new(4.0, 0.0, DOOR_Z);
    let creeper = walker(&mut app, 1, Vec3::new(-0.8, 0.0, DOOR_Z), east, 0.05);
    let b = walker(&mut app, 2, Vec3::new(1.5, 0.0, DOOR_Z), west, 1.4);
    let (nearest, longest) = watch_pair(&mut app, creeper, b, 600);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    assert!(longest[1] > 2.9, "he waited: {}", longest[1]);
    assert!(
        longest[1] <= rr_core::body::GIVE_WAY_WAIT + 0.021,
        "at most 3 s: {}",
        longest[1]
    );
}

#[test]
fn a_guard_behind_a_walking_guard_in_a_passage_follows_him() {
    let mut app = passage_app(&corridor());
    let end = Vec3::new(5.0, 0.0, DOOR_Z);
    let front = walker(&mut app, 1, Vec3::new(-3.0, 0.0, DOOR_Z), end, 0.8);
    let behind = walker(&mut app, 2, Vec3::new(-5.0, 0.0, DOOR_Z), end, 2.0);
    let mut nearest = f32::INFINITY;
    let mut caught_up = false;
    for _ in 0..300 {
        app.update();
        let gap = feet(&app, front).xz().distance(feet(&app, behind).xz());
        nearest = nearest.min(gap);
        caught_up |= gap < rr_core::body::BODY_CONTACT + 0.01;
        let walk = app.world().get::<GuardWalk>(behind).unwrap();
        assert!(walk.give_way.is_none(), "he does not give way");
        assert_eq!(walk.held_for, 0.0, "he is not held");
    }
    assert!(caught_up, "he caught up");
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    // He keeps walking behind him, a body's width back.
    let before = feet(&app, behind).x;
    run(&mut app, 50);
    let walked = feet(&app, behind).x - before;
    assert!((walked - 0.8).abs() < 0.05, "follows at his pace: {walked}");
}

/// Spawns a sentry who stands at `at` (id `id`) and sees and hears nothing.
fn sentry(app: &mut App, id: u32, at: Vec3) -> Entity {
    let mut brain = brain_at(at + Vec3::Y * 1.6, Vec3::X);
    brain.id = GuardId(id);
    brain.patrol = vec![v3(at)];
    brain.params.view_distance = 0.0;
    brain.params.hearing_threshold = f32::MAX;
    app.world_mut()
        .spawn((
            GuardBrain(brain),
            GuardInfo {
                name: "Ruprecht".to_string(),
                voice: VoiceId::Sergeant,
                body: model::OTTOKAR,
                peg: None,
            },
            GuardIntent::default(),
            GuardWalk::default(),
            Transform::from_translation(at),
        ))
        .id()
}

/// Runs Gerald's patrol for `frames` frames with the player out of play;
/// returns the frame on which his patrol index first changed from 0, and
/// the nearest he came to `other` on the ground.
fn patrol_past(app: &mut App, g: Entity, other: Entity, frames: usize) -> (Option<usize>, f32) {
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    let mut turned = None;
    let mut nearest = f32::INFINITY;
    for frame in 1..=frames {
        run(app, 1);
        nearest = nearest.min(feet(app, g).xz().distance(feet(app, other).xz()));
        if turned.is_none() && brain(app, g).patrol_index != 0 {
            turned = Some(frame);
        }
    }
    (turned, nearest)
}

#[test]
fn a_sentry_on_a_patrol_post_does_not_stall_the_patrol() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    let b = a + Vec3::new(-4.0, 0.0, 0.0);
    numb_patrol_between(&mut app, g, b, a);
    let s = sentry(&mut app, 7, b);
    let (turned, nearest) = patrol_past(&mut app, g, s, 60 * 10);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    // About 2.9 s to the sentry, then the 2 s wait at the post.
    let turned = turned.expect("he counted the post as reached") as f32 / 60.0;
    assert!(turned < 6.0, "turned after {turned} s");
}

#[test]
fn a_guard_does_not_wait_for_ever_in_a_one_metre_passage() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    // A wall 2 m west of him across his way, with a 1.0 m door centred on
    // a cell of the grid, and a sentry standing in the door.
    let grid = build_nav(
        app.world().resource::<LevelLayout>().interior,
        &app.world().resource::<StaticWorld>().collision.boxes,
    );
    let door_z = grid.center_of(grid.cell_of(a).unwrap()).z;
    let wall_x = a.x - 2.0;
    {
        let mut world = app.world_mut().resource_mut::<StaticWorld>();
        world.collision.boxes.push(Aabb {
            min: Vec3::new(wall_x - 0.1, 0.0, door_z - 3.0),
            max: Vec3::new(wall_x + 0.1, 3.0, door_z - 0.5),
        });
        world.collision.boxes.push(Aabb {
            min: Vec3::new(wall_x - 0.1, 0.0, door_z + 0.5),
            max: Vec3::new(wall_x + 0.1, 3.0, door_z + 3.0),
        });
    }
    let start = Vec3::new(a.x, 0.0, door_z);
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = start;
    numb_patrol_between(&mut app, g, Vec3::new(wall_x - 2.0, 0.0, door_z), start);
    let post = sentry(&mut app, 7, Vec3::new(wall_x, 0.0, door_z));
    let (turned, nearest) = patrol_past(&mut app, g, post, 60 * 12);
    assert!(nearest >= rr_core::body::BODY_CONTACT - 1e-3, "{nearest}");
    let turned = turned.expect("he gave the post up") as f32 / 60.0;
    // About 1.1 s to the door, 3 s held there, then the 2 s wait.
    assert!(turned < 7.5, "turned after {turned} s");
    assert!(feet(&app, g).x > wall_x, "he never got past the sentry");
    run(&mut app, 60 * 4);
    assert!(
        feet(&app, g).xz().distance(start.xz()) < 0.6,
        "and walked back"
    );
}

/// Each post of the level data on a guard's own floor is one he can
/// arrive at from his first post (see [`settle_posts`]), so the start
/// moves no post without a word. Since BUG-006 that holds for Bruno's
/// library post too.
#[test]
fn every_guard_post_on_his_own_floor_is_reachable_on_its_grid() {
    use rr_core::campaign::MissionId;
    let mut offenders = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = rr_core::campaign::layout(id).unwrap();
        let mut app = mission_guard_app(id);
        run(&mut app, 2);
        let nav = app.world().resource::<Nav>().clone();
        for def in &layout.guards {
            let home = vec3(def.route[0]);
            let grid = nav.at(home.y).expect("a grid for each guard's floor");
            for post in def.route.iter().filter(|p| (p.y - home.y).abs() < 0.3) {
                let at = vec3(*post);
                let cell = grid.nearest_reachable(home, at);
                let reached = cell.map(|c| grid.center_of(c));
                let off = reached.map_or(f32::INFINITY, |c| c.xz().distance(at.xz()));
                // His path search aims at the free cell nearest to the post:
                // it must be one he can reach.
                let aimed = grid.nearest_walkable(at);
                if off > rr_core::ai::ARRIVE_RADIUS || aimed != cell {
                    offenders.push(format!("{id:?} {} {post:?}", def.name));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
}

#[test]
fn each_floor_a_conscious_guard_stands_on_gets_its_own_grid() {
    use bevy::ecs::system::RunSystemOnce;
    // Ground everywhere; an upper floor at 3.5 m over the west half, with a
    // desk on it.
    let ground = Aabb {
        min: Vec3::new(-4.0, -0.2, -4.0),
        max: Vec3::new(4.0, 0.0, 4.0),
    };
    let upper = Aabb {
        min: Vec3::new(-4.0, 3.0, -4.0),
        max: Vec3::new(0.0, 3.5, 4.0),
    };
    let desk = Aabb {
        min: Vec3::new(-3.0, 3.5, -1.0),
        max: Vec3::new(-2.0, 4.3, 1.0),
    };
    let mut layout = practice_yard().layout;
    layout.interior = Aabb {
        min: Vec3::new(-4.0, 0.0, -4.0),
        max: Vec3::new(4.0, 3.0, 4.0),
    };
    let mut app = App::new();
    app.insert_resource(layout).insert_resource(StaticWorld {
        collision: crate::collision::CollisionWorld::new(vec![ground, upper]),
        ..StaticWorld::default()
    });
    let guard_at = |app: &mut App, feet: Vec3, state: AwarenessState| {
        let mut brain = brain_at(feet + Vec3::Y * 1.6, Vec3::X);
        brain.state = state;
        app.world_mut()
            .spawn((GuardBrain(brain), Transform::from_translation(feet)));
    };
    guard_at(&mut app, Vec3::new(2.0, 0.0, 0.0), AwarenessState::Routine);
    guard_at(&mut app, Vec3::new(-1.0, 3.5, 0.0), AwarenessState::Routine);
    guard_at(&mut app, Vec3::new(-1.5, 3.5, 2.0), AwarenessState::Pursuit);
    // A guard knocked out on a beam: nobody walks there.
    guard_at(
        &mut app,
        Vec3::new(1.0, 7.0, 0.0),
        AwarenessState::Unconscious,
    );
    app.world_mut().run_system_once(sync_nav).unwrap();
    let nav = app.world().resource::<Nav>().clone();
    assert_eq!(nav.ground().floor(), Some(0.0));
    assert_eq!(nav.at(0.1).and_then(NavGrid::floor), Some(0.0));
    let up = nav.at(3.5).expect("a grid for the upper floor");
    assert_eq!(up.floor(), Some(3.5));
    assert_eq!(nav.at(3.7).and_then(NavGrid::floor), Some(3.5), "a step up");
    assert!(nav.at(7.0).is_none() && nav.at(1.8).is_none());
    // Upstairs: the floor and the desk count; the open east half is a hole
    // over the ground floor.
    assert!(up.walkable_at(Vec3::new(-1.0, 3.5, 0.0)));
    assert!(up.walkable_at(Vec3::new(-2.5, 3.5, 2.5)));
    assert!(!up.walkable_at(Vec3::new(2.0, 3.5, 0.0)));
    // The guard on the beam wakes: his floor gets a grid too, and nobody
    // is made to plan again for it.
    let mut woken = app
        .world_mut()
        .query::<&mut GuardBrain>()
        .iter_mut(app.world_mut())
        .find(|b| b.0.state == AwarenessState::Unconscious)
        .unwrap();
    woken.0.state = AwarenessState::Routine;
    app.world_mut().run_system_once(sync_nav).unwrap();
    let nav = app.world().resource::<Nav>();
    assert_eq!(nav.at(7.0).and_then(NavGrid::floor), Some(7.0));
    // A desk put on the upper floor changes its grid.
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(desk);
    app.world_mut().run_system_once(sync_nav).unwrap();
    let nav = app.world().resource::<Nav>();
    assert!(!nav.at(3.5).unwrap().walkable_at(Vec3::new(-2.5, 3.5, 0.0)));
    assert!(nav.ground().walkable_at(Vec3::new(-2.5, 0.0, 0.0)));
}

#[test]
fn a_guard_who_gives_way_goes_on_when_the_other_is_gone_or_has_stopped() {
    let mut walk = GuardWalk {
        path: vec![Vec3::new(3.0, 0.0, 0.0)],
        planned_for: Some(Vec3::new(-3.0, 0.0, 0.0)),
        give_way: Some(GiveWay {
            other: Entity::PLACEHOLDER,
            ahead: Vec3::NEG_X,
            waited: 0.0,
        }),
        ..GuardWalk::default()
    };
    let feet = Vec3::new(1.0, 0.0, 0.0);
    // The other is gone (knocked out or carried off).
    keep_giving_way(&mut walk, feet, &[], 0.02);
    assert_eq!((walk.give_way, walk.planned_for), (None, None));
    assert_eq!(walk.path.len(), 0, "{:?}", walk.path);
    // The other stands still now.
    let other = Walker {
        entity: Entity::PLACEHOLDER,
        id: GuardId(1),
        feet: Vec3::new(-1.0, 0.0, 0.0),
        heading: Vec3::ZERO,
        hunting: false,
    };
    walk.give_way = Some(GiveWay {
        other: Entity::PLACEHOLDER,
        ahead: Vec3::NEG_X,
        waited: 0.0,
    });
    keep_giving_way(&mut walk, feet, &[other], 0.02);
    assert_eq!(walk.give_way, None);
    // Walking, not yet past, and he stands beside the other's path: he
    // stops backing and waits.
    let walking = Walker {
        heading: Vec3::X,
        feet: Vec3::new(-1.0, 0.0, 0.7),
        ..other
    };
    walk.give_way = Some(GiveWay {
        other: Entity::PLACEHOLDER,
        ahead: Vec3::NEG_X,
        waited: 0.0,
    });
    walk.path = vec![Vec3::new(3.0, 0.0, 0.0)];
    keep_giving_way(&mut walk, feet, &[walking], 0.02);
    assert!(walk.path.is_empty(), "waits where he stands");
    assert!(
        walk.give_way
            .is_some_and(|g| (g.waited - 0.02).abs() < 1e-6)
    );
    // Still on the other's path: he backs on.
    let on_path = Walker {
        feet: Vec3::new(-1.0, 0.0, 0.0),
        ..walking
    };
    walk.path = vec![Vec3::new(3.0, 0.0, 0.0)];
    keep_giving_way(&mut walk, feet, &[on_path], 0.02);
    assert_eq!(walk.path, vec![Vec3::new(3.0, 0.0, 0.0)]);
}

#[test]
fn a_guard_who_cannot_follow_in_a_passage_stands() {
    // A walker straight ahead walks the same way; a free step would end in
    // a wall either way, so he stands and is not held.
    let me = Walker {
        entity: Entity::from_raw_u32(1).unwrap(),
        id: GuardId(2),
        feet: Vec3::ZERO,
        heading: Vec3::X,
        hunting: false,
    };
    let ahead = Walker {
        entity: Entity::from_raw_u32(2).unwrap(),
        id: GuardId(1),
        feet: Vec3::new(0.65, 0.0, 0.0),
        ..me
    };
    let stepped = body_step(&me, Vec3::new(0.1, 0.0, 0.0), None, &[me, ahead], |_| true);
    assert_eq!(
        stepped,
        Stepped {
            end: Vec3::ZERO,
            bumped: false,
            held: false,
            gives_way_to: None,
        }
    );
    // In the open he steps round the one who walks his way, unheld.
    let open = body_step(&me, Vec3::new(0.1, 0.0, 0.0), None, &[ahead], |_| false);
    assert!(!open.held && open.end != Vec3::ZERO, "{open:?}");
}

#[test]
fn a_step_that_two_guards_cut_keeps_clear_of_all_of_them() {
    // A guard ahead cuts the step to a fifth of its way, so he steps round
    // him, and the step round swings it into a guard beside the path,
    // whichever way it turns: both cut the step, and the end keeps clear of
    // every guard.
    let me = Walker {
        entity: Entity::from_raw_u32(1).unwrap(),
        id: GuardId(1),
        feet: Vec3::ZERO,
        heading: Vec3::X,
        hunting: false,
    };
    let at = |n: u32, x: f32, z: f32| Walker {
        entity: Entity::from_raw_u32(n).unwrap(),
        id: GuardId(n),
        feet: Vec3::new(x, 0.0, z),
        heading: Vec3::ZERO,
        hunting: false,
    };
    let others = [me, at(2, 0.62, 0.0), at(3, 0.1, 0.62), at(4, 0.1, -0.62)];
    let walked = Vec3::new(0.1, 0.0, 0.0);
    let round_one = body_step(&me, walked, None, &others[..2], |_| false);
    assert!(
        round_one.end.z.abs() > 0.05,
        "steps round guard 2: {round_one:?}"
    );
    let stepped = body_step(&me, walked, None, &others, |_| false);
    assert_ne!(stepped.end, round_one.end, "a second guard cut the step");
    assert!(stepped.held, "a guard who stands holds him: {stepped:?}");
    assert_eq!(stepped.gives_way_to, None);
    for other in &others[1..] {
        let gap = stepped.end.xz().distance(other.feet.xz());
        assert!(
            gap >= rr_core::body::BODY_CONTACT - 1e-3,
            "{gap} from {other:?}"
        );
    }
}

// ---- the raised arm and the blow at arm's length (WISH-057, R1) -------------

/// Gerald pursuing a lit player who stands `gap` metres west of him on
/// level ground.
fn chase_from(gap: f32) -> (App, Entity) {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let gf = feet(&app, g);
    let p = gf + Vec3::new(-gap, 0.0, 0.0);
    place_player(&mut app, p);
    light_up(&mut app, p);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.patrol = vec![v3(gf)];
        b.0.state = AwarenessState::Pursuit;
        b.0.suspicion = 1.0;
        b.0.last_known = Some(v3(p));
    }
    (app, g)
}

/// The weapon guard `g` holds as the rig drew it in the last frame.
fn drawn(app: &App, g: Entity) -> model::rig::draw::GuardDraw {
    let world = app.world();
    let body = world
        .get::<Children>(g)
        .unwrap()
        .iter()
        .find(|c| world.get::<GuardBody>(*c).is_some())
        .unwrap();
    *world.get::<model::rig::draw::GuardDraw>(body).unwrap()
}

#[test]
fn the_weapon_is_in_hand_through_the_blow_and_its_damage_lands_at_contact() {
    let (mut app, g) = chase_from(1.0);
    let mut wind_up = None;
    let mut contact = None;
    for frame in 1..=180_usize {
        run(&mut app, 1);
        match brain(&app, g).fight.map(|f| f.phase) {
            Some(FightPhase::WindUp | FightPhase::Strike) => {
                wind_up.get_or_insert(frame);
                assert!(drawn(&app, g).in_hand(), "frame {frame}: in his hand");
                assert!(
                    (health(&app) - 100.0).abs() < 1e-4,
                    "frame {frame}: no blow yet"
                );
            }
            Some(FightPhase::Recovery) => {
                contact = Some(frame);
                assert!(drawn(&app, g).in_hand(), "in his hand at the contact");
                break;
            }
            _ => {}
        }
    }
    let wind_up = wind_up.expect("he winds up");
    let contact = contact.expect("his blow lands");
    // The wind-up of 0.6 s and the strike of 0.15 s are 45 steps.
    assert!(
        (44..=46).contains(&(contact - wind_up)),
        "wind-up at {wind_up}, contact at {contact}"
    );
    // The damage lands in the step of the contact.
    assert!((health(&app) - (100.0 - rr_core::ai::fight::PRACTICE_SWORD_DAMAGE)).abs() < 1e-4);
}

// ---- the parry and the stagger as the rig draws them (WISH-068, F3) -------

/// Gerald in his stand-off before a player 1.0 m west, his weapon fully
/// drawn.
fn drawn_stand_off() -> (App, Entity) {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::StandOff);
    for _ in 0..120 {
        if (drawn(&app, g).drawn - 1.0).abs() < 1e-6 {
            break;
        }
        run(&mut app, 1);
    }
    assert!((drawn(&app, g).drawn - 1.0).abs() < 1e-6, "drawn");
    // He holds his stand-off while the pose is read.
    app.world_mut()
        .get_mut::<GuardBrain>(g)
        .unwrap()
        .0
        .fight
        .as_mut()
        .unwrap()
        .pause = rr_core::ai::fight::PAUSE_MAX * 10;
    (app, g)
}

#[test]
fn a_parry_shows_the_parry_pose() {
    use model::pose::arm::{PARRY, READY};
    use model::pose::fight::PARRY_TIME;
    let (mut app, g) = drawn_stand_off();
    run(&mut app, 1);
    let ready = drawn(&app, g).blade.unwrap();
    assert!((ready.angle - READY.blade).abs() < 1e-5, "{ready:?}");
    // The parry was half its pose ago when the next step ends: the pose
    // is at its height, and the aim at the reach is gone.
    let step = 1.0 / 60.0;
    app.world_mut().get_mut::<GuardWalk>(g).unwrap().parry = Some(PARRY_TIME * 0.5 - step);
    run(&mut app, 1);
    let parry = drawn(&app, g).blade.unwrap();
    assert!((parry.angle - PARRY.blade).abs() < 1e-4, "{parry:?}");
    assert!(parry.aim.abs() < 1e-6, "{parry:?}");
    // Each step ages it: after the rest of the pose he is ready again.
    let since = app.world().get::<GuardWalk>(g).unwrap().parry.unwrap();
    assert!((since - PARRY_TIME * 0.5).abs() < 1e-5, "{since}");
    run(&mut app, 11);
    let after = drawn(&app, g).blade.unwrap();
    assert!((after.angle - READY.blade).abs() < 1e-5, "{after:?}");
}

/// Cuts Gerald, in his recovery before a player 1.0 m west, from the
/// front: he staggers (design 6.3). Returns where his feet stood.
fn cut_in_his_recovery(app: &mut App, g: Entity) -> Vec3 {
    let before = feet(app, g);
    let from = v3(before + Vec3::new(-1.0, 1.6, 0.0));
    let outcome = {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        rr_core::ai::hit_by_sword(
            &mut b.0,
            rr_core::ai::SwordBlow::Slash,
            rr_core::ai::Tier::Militia,
            from,
            Sight {
                strength: 1.0,
                bumped: false,
            },
        )
    };
    assert_eq!(outcome, rr_core::ai::HitOutcome::Wounded);
    before
}

#[test]
fn a_staggered_guard_shows_the_stagger_pose() {
    use model::pose::arm::STAGGER;
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::Recovery);
    let before = cut_in_his_recovery(&mut app, g);
    run(&mut app, 3);
    assert_eq!(
        brain(&app, g).fight.map(|f| f.phase),
        Some(FightPhase::Stagger)
    );
    let pose = drawn(&app, g).blade.unwrap();
    assert!((pose.angle - STAGGER.blade).abs() < 1e-4, "{pose:?}");
    // He slides straight back from the cut, 0.5 m over the stagger.
    run_until_phase(&mut app, g, FightPhase::Approach);
    let back = feet(&app, g) - before;
    let slide = rr_core::ai::fight::openings::STAGGER_SLIDE;
    assert!((back.length() - slide).abs() < 0.01, "{back}");
    assert!(back.x > slide - 0.01, "straight back: {back}");
}

#[test]
fn a_staggered_guard_stops_at_a_wall_behind_him() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::Recovery);
    // A wall 0.3 m behind his body, across the way of his slide.
    let gf = feet(&app, g);
    let wall = gf.x + NAV_RADIUS + 0.3;
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(Aabb {
            min: Vec3::new(wall, gf.y, gf.z - 4.0),
            max: Vec3::new(wall + 0.1, gf.y + 3.0, gf.z + 4.0),
        });
    cut_in_his_recovery(&mut app, g);
    run_until_phase(&mut app, g, FightPhase::Approach);
    let now = feet(&app, g);
    let collision = &app.world().resource::<StaticWorld>().collision;
    assert!(
        !collision.overlaps(now + Vec3::Y * NAV_LOW, GUARD_CAPSULE),
        "in the wall: {now}"
    );
    // He slides up to it, one step short of it at most. The last step of
    // the slide goes straight back too, and ends on the face of the wall
    // within the rounding of f32.
    let back = now.x - gf.x;
    assert!(back > 0.25 && back <= 0.3 + 1e-4, "{back}");
}

#[test]
fn neither_a_peg_leg_nor_giving_way_shortens_the_stagger_slide() {
    let slide = rr_core::ai::fight::openings::STAGGER_SLIDE;
    for case in ["peg leg", "giving way"] {
        let (mut app, g) = rooted_fight(1.0);
        if case == "peg leg" {
            app.world_mut().get_mut::<GuardInfo>(g).unwrap().peg = Some(PegSide::Left);
        }
        run_until_phase(&mut app, g, FightPhase::Recovery);
        let before = cut_in_his_recovery(&mut app, g);
        for _ in 0..300 {
            if case == "giving way" {
                // He gives way to himself: it holds as long as he walks.
                app.world_mut().get_mut::<GuardWalk>(g).unwrap().give_way = Some(GiveWay {
                    other: g,
                    ahead: Vec3::X,
                    waited: 0.0,
                });
            }
            run(&mut app, 1);
            if brain(&app, g)
                .fight
                .is_some_and(|f| f.phase == FightPhase::Approach)
            {
                break;
            }
        }
        let back = feet(&app, g) - before;
        assert!((back.length() - slide).abs() < 0.01, "{case}: {back}");
        assert!(back.x > slide - 0.01, "{case}: straight back: {back}");
    }
}

#[test]
fn a_clash_is_heard_by_a_guard_in_the_next_room() {
    // Gerald stands on his round; a wall runs 1 m west of him, and the
    // clash rings on its far side, as in the next room.
    let heard = |metres: f32| {
        let mut app = guard_app();
        let g = gerald_entity(&mut app);
        let gf = feet(&app, g);
        app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![v3(gf)];
        place_player(&mut app, gf + Vec3::new(-30.0, 0.0, 0.0));
        app.world_mut()
            .resource_mut::<StaticWorld>()
            .collision
            .boxes
            .push(Aabb {
                min: gf + Vec3::new(-1.05, 0.0, -4.0),
                max: gf + Vec3::new(-0.95, 3.0, 4.0),
            });
        run(&mut app, 2);
        let at = gf + Vec3::new(-metres, 1.2, 0.0);
        app.world_mut()
            .write_message(Noise(NoiseEvent::new(NoiseKind::Clash, v3(at))));
        run(&mut app, 2);
        brain(&app, g).state
    };
    assert_eq!(heard(5.0), AwarenessState::Suspicious);
    assert_eq!(heard(7.0), AwarenessState::Routine);
}

#[test]
fn role_and_job_give_the_tier_weapon_and_damage_of_the_table() {
    use model::{Tier, Weapon};
    use rr_core::health::DamageCause;
    let def = |role| GuardDef {
        id: GuardId(9),
        name: "Kaspar",
        role,
        route: vec![rr_core::math::V3::ZERO],
    };
    for (role, tier, weapon) in [
        (GuardRole::Sentry, Tier::Professional, Weapon::Sword),
        (GuardRole::Patrol, Tier::Professional, Weapon::Sword),
        (GuardRole::Servant, Tier::Militia, Weapon::Unarmed),
        (GuardRole::Sleeper, Tier::Militia, Weapon::Unarmed),
    ] {
        let (info, _, _) = mission_guard(&def(role), 7, None);
        assert_eq!(
            (info.body.tier, info.body.weapon),
            (tier, weapon),
            "{role:?}"
        );
    }
    let yard = gerald(&practice_yard().layout).0.body;
    assert_eq!(
        (yard.tier, yard.weapon),
        (Tier::Militia, Weapon::PracticeSword)
    );
    assert_eq!(model::WATCHMAN.weapon, Weapon::Club);
    assert_eq!(model::OTTOKAR.weapon, Weapon::Sword);
    // A hired guard carries a sword where his tier wears one, else a club.
    for tier in Tier::ALL {
        let want = if tier.sword() {
            Weapon::Sword
        } else {
            Weapon::Club
        };
        assert_eq!(model::look_for(tier, 3).weapon, want, "{tier:?}");
    }
    let blows = Weapon::ALL.map(|w| w.blow().map(|b| (b.damage, b.cause)));
    assert_eq!(
        blows,
        [
            None,
            Some((50.0, DamageCause::Blade)),
            Some((34.0, DamageCause::Blunt)),
            Some((34.0, DamageCause::Blunt)),
        ]
    );
}

/// The fight events of each step, in order.
#[derive(Resource, Default)]
struct FightEvents(Vec<(usize, &'static str)>);

/// Gerald fighting a lit player `gap` metres west of him, rooted (no
/// walk, no run), with his fight events recorded.
fn rooted_fight(gap: f32) -> (App, Entity) {
    let (mut app, g) = chase_from(gap);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
    }
    app.init_resource::<FightEvents>().add_systems(
        Update,
        |mut events: MessageReader<GuardEvent>,
         mut log: ResMut<FightEvents>,
         mut frame: Local<usize>| {
            *frame += 1;
            for e in events.read() {
                let name = match e {
                    GuardEvent::Alarm(_) => "alarm",
                    GuardEvent::WindUp(_) => "wind-up",
                    GuardEvent::Strike(_) => "strike",
                    GuardEvent::Hit(_) => "hit",
                };
                log.0.push((*frame, name));
            }
        },
    );
    (app, g)
}

/// The names of the fight events recorded so far.
fn fight_events(app: &App) -> Vec<&'static str> {
    app.world()
        .resource::<FightEvents>()
        .0
        .iter()
        .map(|(_, e)| *e)
        .collect()
}

/// Runs `app` until Gerald is in `phase`, at most 300 steps.
fn run_until_phase(app: &mut App, g: Entity, phase: FightPhase) {
    for _ in 0..300 {
        if brain(app, g).fight.is_some_and(|f| f.phase == phase) {
            return;
        }
        run(app, 1);
    }
    panic!("Gerald never reached {phase:?}");
}

#[test]
fn the_step_of_his_grant_keeps_its_moment_for_a_cut_in_it() {
    // A cut later in the step of his grant finds him in his wind-up
    // (`openings::cut`): the walk keeps the moment of the grant.
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::WindUp);
    let walk = app.world().get::<GuardWalk>(g).unwrap().clone();
    let begun = brain(&app, g).fight.unwrap().elapsed;
    let step = rr_core::ai::fight::secs_to_micros(1.0 / 60.0);
    assert_eq!(walk.step_start.map(|f| f.phase), Some(FightPhase::StandOff));
    assert_eq!(walk.step_grant.map(|at| at + begun), Some(step));
    run(&mut app, 1);
    let walk = app.world().get::<GuardWalk>(g).unwrap();
    assert_eq!(walk.step_grant, None, "the next step has none");
}

#[test]
fn a_blow_writes_its_wind_up_strike_and_hit_events_once() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::Recovery);
    // One shout at the first stand-off (D21), then one of each per blow.
    assert_eq!(fight_events(&app), ["alarm", "wind-up", "strike", "hit"]);
    let log = &app.world().resource::<FightEvents>().0;
    let at = |name| log.iter().find(|(_, e)| *e == name).unwrap().0;
    // The wind-up of 0.6 s is 36 steps, the strike 9.
    assert!(
        (35..=37).contains(&(at("strike") - at("wind-up"))),
        "{log:?}"
    );
    assert!((8..=10).contains(&(at("hit") - at("strike"))), "{log:?}");
    // The next blow comes after the recovery and a new pause, again once.
    run_until_phase(&mut app, g, FightPhase::WindUp);
    run_until_phase(&mut app, g, FightPhase::Recovery);
    assert_eq!(
        fight_events(&app),
        [
            "alarm", "wind-up", "strike", "hit", "wind-up", "strike", "hit"
        ]
    );
    assert_two_practice_blows(&app);
}

#[test]
fn no_guard_winds_up_over_a_dead_player() {
    // Review of F1b, finding 1: the 2 s of sight in a fight count only while
    // the player is in play. He dies in Gerald's stand-off; in the next 2 s
    // no blow begins.
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::StandOff);
    let before = fight_events(&app).len();
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    run(&mut app, 120);
    let after = &fight_events(&app)[before..];
    assert!(!after.contains(&"wind-up"), "{after:?}");
}

#[test]
fn stepping_back_during_the_wind_up_avoids_the_blow() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::WindUp);
    run(&mut app, 6);
    // 0.1 s into the wind-up the thief, facing him (east), walks back west.
    app.world_mut().resource_mut::<PlayerState>().yaw = -FRAC_PI_2;
    let back = |app: &mut App, held: bool| {
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(crate::input::Action::Back, held);
    };
    // A short step: walked on, he would be beyond 2.5 m and pursued.
    back(&mut app, true);
    run(&mut app, 10);
    back(&mut app, false);
    run_until_phase(&mut app, g, FightPhase::Recovery);
    assert!(
        ground_gap(&app, g) > 1.25,
        "out of his reach: {}",
        ground_gap(&app, g)
    );
    assert!((health(&app) - 100.0).abs() < 1e-4, "{}", health(&app));
    assert_eq!(fight_events(&app), ["alarm", "wind-up", "strike"], "a miss");
}

#[test]
fn a_blow_through_a_wall_misses() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::WindUp);
    // A wall drops between them in his wind-up. In a fight he counts the
    // thief as seen for 2 s, so the blow is struck, and it misses: nothing
    // reaches through the wall. Then he searches.
    let gf = feet(&app, g);
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(Aabb {
            min: gf + Vec3::new(-0.6, 0.0, -2.0),
            max: gf + Vec3::new(-0.5, 3.0, 2.0),
        });
    run(&mut app, 60);
    assert!((health(&app) - 100.0).abs() < 1e-4, "{}", health(&app));
    assert_eq!(fight_events(&app), ["alarm", "wind-up", "strike"]);
    let fighting = brain(&app, g);
    assert_eq!(fighting.state, AwarenessState::Pursuit);
    assert_eq!(fighting.fight.map(|f| f.phase), Some(FightPhase::Recovery));
    run(&mut app, 70);
    assert!((health(&app) - 100.0).abs() < 1e-4, "{}", health(&app));
    assert!(!fight_events(&app).contains(&"hit"));
    let after = brain(&app, g);
    assert_eq!(
        (after.state, after.fight),
        (AwarenessState::Searching, None)
    );
}

/// The yaw of guard `g`'s body.
fn yaw_of(app: &App, g: Entity) -> f32 {
    app.world()
        .get::<Transform>(g)
        .unwrap()
        .rotation
        .to_euler(EulerRot::YXZ)
        .0
}

#[test]
fn a_winding_up_guard_turns_at_most_1_5_rad_per_s() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::WindUp);
    // The thief steps to his side, a quarter turn from where he faces.
    let gf = feet(&app, g);
    place_player(&mut app, gf + Vec3::new(0.0, 0.0, -1.0));
    let yaw = yaw_of(&app, g);
    let start = brain(&app, g).fight.unwrap().elapsed;
    run(&mut app, 24);
    let fight = brain(&app, g).fight.unwrap();
    assert_eq!(fight.phase, FightPhase::WindUp);
    let secs = micros_to_secs(fight.elapsed - start);
    let turned = (yaw_of(&app, g) - yaw).abs();
    assert!(secs > 0.35, "{secs} s");
    assert!(turned <= 1.5 * secs + 1e-3, "{turned} rad in {secs} s");
    assert!(turned >= 1.5 * secs - 0.03, "{turned} rad in {secs} s");
    // In his recovery he turns at his usual rate again.
    run_until_phase(&mut app, g, FightPhase::Recovery);
    place_player(&mut app, gf + Vec3::new(1.0, 0.0, 0.0));
    let yaw = yaw_of(&app, g);
    run(&mut app, 6);
    assert!((yaw_of(&app, g) - yaw).abs() > 0.3, "{}", yaw_of(&app, g));
}

#[test]
fn a_player_who_sprints_round_the_wind_up_is_not_hit() {
    let (mut app, g) = rooted_fight(1.0);
    run_until_phase(&mut app, g, FightPhase::WindUp);
    // 0.25 s to see it coming, then he sprints round him on 1.0 m at
    // 5.5 m/s; at 1.5 rad/s the guard falls behind and his strike meets
    // nobody within 60 degrees.
    run(&mut app, 15);
    let gf = feet(&app, g);
    let mut angle = PI;
    let mut frames = 0;
    while !brain(&app, g)
        .fight
        .is_some_and(|f| f.phase == FightPhase::Recovery)
    {
        angle += 5.5 / 60.0;
        place_player(&mut app, gf + Vec3::new(angle.cos(), 0.0, angle.sin()));
        run(&mut app, 1);
        frames += 1;
        assert!(frames < 60, "the strike never came");
    }
    assert_eq!(fight_events(&app), ["alarm", "wind-up", "strike"], "a miss");
    assert!((health(&app) - 100.0).abs() < 1e-4, "{}", health(&app));
    assert_eq!(brain(&app, g).state, AwarenessState::Pursuit);
}

#[test]
fn a_guard_strikes_at_1_25_m_standing_and_crouched_but_not_at_1_4_m() {
    // Gerald pursues but cannot take a step, so the gap stays as set.
    let struck = |gap: f32, crouched: bool| {
        let (mut app, g) = chase_from(gap);
        {
            let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
            b.0.params.run_speed = 0.0;
            b.0.params.walk_speed = 0.0;
        }
        if crouched {
            app.world_mut()
                .resource_mut::<crate::input::VirtualInput>()
                .set(crate::input::Action::Crouch, true);
        }
        // A pause of up to 0.8 s and a blow of 0.75 s: 2 s are plenty.
        run(&mut app, 120);
        let gap_now = ground_gap(&app, g);
        assert!((gap_now - gap).abs() < 1e-4, "{gap} became {gap_now}");
        let crouching = app.world().resource::<PlayerState>().stance()
            == crate::player::motor::Stance::Crouching;
        assert_eq!(crouching, crouched);
        assert_eq!(brain(&app, g).state, AwarenessState::Pursuit, "{gap}");
        health(&app) < 100.0
    };
    for crouched in [false, true] {
        assert!(struck(1.25, crouched), "1.25 m, crouched {crouched}");
        assert!(!struck(1.4, crouched), "1.4 m, crouched {crouched}");
        assert!(!struck(1.6, crouched), "1.6 m, crouched {crouched}");
    }
}

#[test]
fn a_bumped_hidden_player_is_struck_after_the_pause_and_the_blow() {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    let a = feet(&app, g);
    let b = a + Vec3::new(-4.0, 0.0, 0.0);
    numb_patrol_between(&mut app, g, b, a);
    place_player(&mut app, a + Vec3::new(-2.0, 0.0, 0.0));
    let frame = 1.0 / 60.0;
    let (mut bumped, mut pursuit, mut stand_off, mut hurt) = (None, None, None, None);
    for step in 1..=300_u16 {
        run(&mut app, 1);
        let t = f32::from(step) * frame;
        let now = brain(&app, g);
        if bumped.is_none() && app.world().get::<GuardWalk>(g).unwrap().bump > 0.0 {
            bumped = Some(t);
        }
        if pursuit.is_none() && now.state == AwarenessState::Pursuit {
            pursuit = Some(t);
        }
        if let Some(f) = now.fight.filter(|f| f.phase == FightPhase::StandOff) {
            stand_off.get_or_insert((t, rr_core::ai::fight::micros_to_secs(f.pause)));
        }
        if health(&app) < 100.0 {
            hurt = Some(t);
            break;
        }
    }
    let bumped = bumped.expect("he walked into the player");
    let pursuit = pursuit.expect("he pursues");
    let (stand_off, pause) = stand_off.expect("he stands off");
    let hurt = hurt.expect("he struck");
    // Design: pursuit 1.43 s after the bump; he stands off on his next
    // step, pauses (0.4 to 0.8 s, seeded), winds up for 0.6 s and strikes
    // for 0.15 s; each within two frames.
    assert!((0.4..=0.8).contains(&pause), "{pause}");
    assert!(
        stand_off - pursuit <= 2.0 * frame + 1e-4,
        "pursuit {pursuit}, stand-off {stand_off}"
    );
    let blow = pause + 0.75;
    assert!(
        (hurt - stand_off - blow).abs() <= 2.0 * frame + 1e-4,
        "stand-off {stand_off}, pause {pause}, hurt {hurt}"
    );
    assert!(
        (hurt - bumped - 1.43 - blow).abs() <= 3.0 * frame + 1e-4,
        "{} s after the bump",
        hurt - bumped
    );
}

// ---- the thief's body (WISH-057, R2) ----------------------------------------

/// Puts the player at `p`, facing east (+x) and walking forward.
fn walk_east_from(app: &mut App, p: Vec3) {
    place_player(app, p);
    app.world_mut().resource_mut::<PlayerState>().yaw = -FRAC_PI_2;
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(crate::input::Action::Forward, true);
}

/// Gerald standing still at his feet, seeing and hearing nothing; returns
/// him and his feet.
fn still_gerald(app: &mut App) -> (Entity, Vec3) {
    let g = gerald_entity(app);
    let gf = feet(app, g);
    numb_patrol_between(app, g, gf, gf);
    (g, gf)
}

#[test]
fn the_player_cannot_walk_through_a_standing_guard() {
    let mut app = guard_app();
    let (g, gf) = still_gerald(&mut app);
    walk_east_from(&mut app, gf + Vec3::new(-2.0, 0.0, 0.0));
    let mut nearest = f32::INFINITY;
    for _ in 0..240 {
        run(&mut app, 1);
        nearest = nearest.min(ground_gap(&app, g));
    }
    assert!(
        nearest >= rr_core::body::BODY_CONTACT - 0.005,
        "came as close as {nearest}"
    );
    let gap = ground_gap(&app, g);
    assert!(
        (gap - rr_core::body::BODY_CONTACT).abs() <= 0.005,
        "walked up to him: {gap}"
    );
    assert_eq!(feet(&app, g), gf, "nobody pushes Gerald");
}

#[test]
fn guards_lying_down_carried_or_on_another_floor_do_not_block() {
    let through = |setup: fn(&mut App, Entity)| {
        let mut app = guard_app();
        let (g, gf) = still_gerald(&mut app);
        setup(&mut app, g);
        walk_east_from(&mut app, gf + Vec3::new(-2.0, 0.0, 0.0));
        run(&mut app, 240);
        app.world().resource::<PlayerState>().position().x - gf.x
    };
    let blocked = through(|_, _| {});
    assert!(blocked < -0.5, "a standing guard blocks: {blocked}");
    let knocked_out = through(|app, g| {
        assert!(rr_core::ai::knock_out(
            &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
        ));
    });
    assert!(knocked_out > 0.5, "walked over him: {knocked_out}");
    let carried = through(|app, g| {
        app.world_mut().entity_mut(g).insert(Carried);
    });
    assert!(carried > 0.5, "walked past the carried body: {carried}");
    let upstairs = through(|app, g| {
        let lift = rr_core::animal::FLOOR_GAP + 0.2;
        app.world_mut()
            .get_mut::<Transform>(g)
            .unwrap()
            .translation
            .y += lift;
    });
    assert!(upstairs > 0.5, "walked under the floor above: {upstairs}");
}

#[test]
fn a_step_cut_short_into_a_wall_is_not_taken() {
    use bevy::ecs::system::RunSystemOnce;
    // A wall face at x = 0 (solid for x < 0). The player hugs it, walking
    // north; Gerald stands a little off the wall, in the way.
    let wall = Aabb {
        min: Vec3::new(-1.0, 0.0, -10.0),
        max: Vec3::new(0.0, 3.0, 10.0),
    };
    let from = Vec3::new(0.31, 0.0, 0.0);
    let to = Vec3::new(0.31, 0.0, -0.3);
    let step = |boxes: Vec<Aabb>, to: Vec3| {
        let mut app = App::new();
        app.insert_resource(StaticWorld {
            collision: crate::collision::CollisionWorld::new(boxes),
            ..StaticWorld::default()
        })
        .init_resource::<crate::player::MoveTuning>()
        .init_resource::<PlayerFooting>();
        let mut body = crate::player::motor::Body::at(to);
        body.grounded = true;
        app.insert_resource(PlayerState {
            previous: from,
            body,
            ..PlayerState::default()
        });
        app.world_mut().spawn((
            GuardBrain(brain_at(Vec3::new(0.8, 1.6, -0.45), Vec3::Z)),
            Transform::from_xyz(0.8, 0.0, -0.45),
        ));
        app.world_mut().run_system_once(keep_player_clear).unwrap();
        app.world().resource::<PlayerState>().position()
    };
    // In the open the step slides round Gerald's edge, towards the wall.
    let slid = step(Vec::new(), to);
    let gap = slid.xz().distance(Vec2::new(0.8, -0.45));
    assert!((gap - rr_core::body::BODY_CONTACT).abs() < 1e-4, "{gap}");
    assert!(slid.x < 0.29, "{slid}");
    // With the wall there, that slide would end inside it: not taken.
    assert_eq!(step(vec![wall], to), from);
    // A step that misses Gerald is taken as it is.
    let away = Vec3::new(0.31, 0.0, 0.05);
    assert_eq!(step(vec![wall], away), away);
}

#[test]
fn a_sprint_jump_does_not_pass_through_a_standing_guard() {
    // A sprint jump keeps the feet above 1.0 m for 1.39 m of its travel,
    // more than the 1.2 m across a guard's body; the thief counts at the
    // height of his last ground contact, so the body still stops him.
    for take_off in [2.2_f32, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8] {
        let mut app = guard_app();
        let (g, gf) = still_gerald(&mut app);
        walk_east_from(&mut app, gf + Vec3::new(-5.0, 0.0, 0.0));
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(crate::input::Action::Sprint, true);
        let mut jumped = false;
        let mut highest = 0.0_f32;
        let mut nearest = f32::INFINITY;
        for _ in 0..180 {
            if !jumped && ground_gap(&app, g) <= take_off {
                app.world_mut()
                    .resource_mut::<crate::player::MoveIntent>()
                    .jump = true;
                jumped = true;
            }
            run(&mut app, 1);
            let p = app.world().resource::<PlayerState>().position();
            highest = highest.max(p.y - gf.y);
            nearest = nearest.min(ground_gap(&app, g));
        }
        assert!(
            jumped && highest > 1.0,
            "{take_off}: jumped {highest} m high"
        );
        assert!(
            nearest >= rr_core::body::BODY_CONTACT - 0.005,
            "{take_off}: came as close as {nearest}"
        );
        let x = app.world().resource::<PlayerState>().position().x;
        assert!(x < gf.x, "{take_off}: passed him to {x}");
    }
}

#[test]
fn a_jump_does_not_change_the_reach() {
    // Gerald pursues but cannot step; the thief stands 1.4 m away on level
    // ground, out of his reach (1.25 m), and jumps again and again. His
    // feet rise above 0.3 m, where the reach would be 1.6 m, but he counts
    // at the height of his last ground contact.
    let (mut app, g) = chase_from(1.4);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
    }
    let mut highest = 0.0_f32;
    let gf = feet(&app, g);
    for _ in 0..180 {
        if app.world().resource::<PlayerState>().grounded() {
            app.world_mut()
                .resource_mut::<crate::player::MoveIntent>()
                .jump = true;
        }
        run(&mut app, 1);
        let p = app.world().resource::<PlayerState>().position();
        highest = highest.max(p.y - gf.y);
    }
    assert!(highest > 0.9, "he jumped {highest} m high");
    assert_eq!(brain(&app, g).state, AwarenessState::Pursuit);
    assert!(
        (health(&app) - 100.0).abs() < 1e-4,
        "struck: {}",
        health(&app)
    );
}

/// The thief steps off something `height` metres up, 0.05 m west of
/// Gerald's centre, drifting east at 0.5 m/s, and lands on him; `walls`
/// stand in the world. Returns where the thief ends, and Gerald's feet.
fn drop_onto_gerald(height: f32, walls: &[Aabb]) -> (Vec3, Vec3) {
    let mut app = guard_app();
    let (_, gf) = still_gerald(&mut app);
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .extend_from_slice(walls);
    let start = gf + Vec3::new(-0.05, height, 0.0);
    place_player(&mut app, start);
    app.world_mut().resource_mut::<PlayerState>().body.velocity = Vec3::new(0.5, 0.0, 0.0);
    let mut landed = None;
    for _ in 0..120 {
        run(&mut app, 1);
        let s = *app.world().resource::<PlayerState>();
        if landed.is_none() && s.grounded() {
            landed = Some(s.position());
        }
    }
    let landed = landed.expect("he lands");
    assert!(
        (landed.y - gf.y).abs() < 0.05,
        "on Gerald's floor: {landed}"
    );
    (app.world().resource::<PlayerState>().position(), gf)
}

#[test]
fn a_player_who_drops_onto_a_guard_ends_outside_him() {
    let (end, gf) = drop_onto_gerald(1.1, &[]);
    let gap = (end - gf).xz().length();
    assert!(
        (gap - rr_core::body::BODY_CONTACT).abs() <= 0.005,
        "ends {gap} from him"
    );
    // He tried the way he came first: west of Gerald.
    assert!((end.z - gf.z).abs() < 0.01 && end.x < gf.x, "{end}");
}

#[test]
fn a_player_who_drops_onto_a_guard_0_4_m_from_a_crate_ends_on_the_free_side() {
    // A crate 1.1 m high whose east face stands 0.4 m west of Gerald.
    let crate_box = |gf: Vec3| Aabb {
        min: gf + Vec3::new(-2.0, 0.0, -1.0),
        max: gf + Vec3::new(-0.4, 1.1, 1.0),
    };
    let gerald = guard_app_gerald_feet();
    let (end, gf) = drop_onto_gerald(1.1, &[crate_box(gerald)]);
    assert_eq!(gf, gerald);
    let gap = (end - gf).xz().length();
    assert!(
        (gap - rr_core::body::BODY_CONTACT).abs() <= 0.005,
        "ends {gap} from him"
    );
    // The way he came lies inside the crate; he stands clear of it.
    let tuning = crate::player::MoveTuning::default();
    let capsule = tuning.0.capsule(crate::player::motor::Stance::Standing);
    let world = crate::collision::CollisionWorld::new(vec![crate_box(gf)]);
    assert!(!world.overlaps(end, capsule), "inside the crate at {end}");
    assert!(end.x - (gf.x - 0.4) >= 0.3 - 0.005, "{end}");
}

/// Gerald's feet as a fresh guard app spawns him.
fn guard_app_gerald_feet() -> Vec3 {
    let mut app = guard_app();
    let g = gerald_entity(&mut app);
    feet(&app, g)
}

#[test]
fn land_apart_tries_the_way_he_came_then_turns_and_otherwise_stays() {
    let guard = Vec3::new(1.0, 0.0, 1.0);
    let feet = Vec3::new(1.1, 0.0, 1.0);
    let free = |_: Vec3| true;
    // The way he came: west of the guard, at the touch of the bodies.
    let west = land_apart(feet, Vec3::new(-3.0, 1.5, 1.0), guard, free);
    assert!(west.abs_diff_eq(Vec3::new(0.4, 0.0, 1.0), 1e-5), "{west}");
    // Straight down onto him: on the line from the guard through his feet.
    let east = land_apart(feet, Vec3::new(1.1, 1.5, 1.0), guard, free);
    assert!(east.abs_diff_eq(Vec3::new(1.6, 0.0, 1.0), 1e-5), "{east}");
    // Centre on centre, from straight above: the first spot lies along +Z.
    let along_z = land_apart(guard, guard + Vec3::Y, guard, free);
    assert!(
        along_z.abs_diff_eq(guard + Vec3::Z * 0.6, 1e-5),
        "{along_z}"
    );
    // West is blocked: the nearest free spot 15 degrees round.
    let turned = land_apart(feet, Vec3::new(-3.0, 1.5, 1.0), guard, |p: Vec3| p.x > 0.41);
    assert!(((turned - guard).xz().length() - 0.6).abs() < 1e-5);
    let angle = (turned - guard).xz().angle_to(Vec2::NEG_X).abs();
    assert!((angle - 15f32.to_radians()).abs() < 1e-4, "{angle}");
    // Nowhere free: he stays where he landed.
    assert_eq!(land_apart(feet, Vec3::ZERO, guard, |_| false), feet);
}

/// Gerald pursuing a thief who stands on a tread built as a box: its top
/// `up` metres above Gerald's feet, the thief `away` metres west of him
/// on the ground. Gerald cannot step. True when he strikes within 2 s
/// (a pause of up to 0.8 s and a blow of 0.75 s).
fn struck_on_a_tread(up: f32, away: f32) -> bool {
    let (mut app, g) = chase_from(away);
    let gf = feet(&app, g);
    let at = gf + Vec3::new(-away, 0.0, 0.0);
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(Aabb {
            min: at + Vec3::new(-0.5, 0.0, -0.5),
            max: at + Vec3::new(0.5, up, 0.5),
        });
    place_player(&mut app, at + Vec3::Y * up);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
        b.0.last_known = Some(v3(at + Vec3::Y * (up + 1.6)));
    }
    run(&mut app, 120);
    let p = app.world().resource::<PlayerState>().position();
    assert!((p.y - gf.y - up).abs() < 0.01, "stands on the tread: {p}");
    assert!((ground_gap(&app, g) - away).abs() < 1e-4, "{away}");
    // A guard who loses sight of him searches: still pursuing, he sees him,
    // so only the reach decides.
    let state = brain(&app, g).state;
    assert_eq!(
        state,
        AwarenessState::Pursuit,
        "sees him {up} m up, {away} m away"
    );
    health(&app) < 100.0
}

#[test]
fn a_guard_at_the_foot_of_a_stair_strikes_up_to_1_6_m_away_and_1_6_m_up() {
    // In the height band (feet 0.3 to 1.6 m apart) his blow reaches 1.6 m.
    assert!(struck_on_a_tread(0.6, 1.59), "0.6 m up, 1.59 m away");
    assert!(!struck_on_a_tread(0.6, 1.61), "0.6 m up, 1.61 m away");
    assert!(struck_on_a_tread(1.59, 1.59), "1.59 m up, 1.59 m away");
    // Higher than 1.6 m is out of every reach, also where he sees him and
    // 1.59 m up would be struck.
    assert!(!struck_on_a_tread(1.7, 1.59), "1.7 m up, 1.59 m away");
    // Below the band (a first tread) his own reach of 1.25 m holds.
    assert!(!struck_on_a_tread(0.2, 1.4), "0.2 m up, 1.4 m away");
    assert!(struck_on_a_tread(0.2, 1.2), "0.2 m up, 1.2 m away");
}

/// The thief climbs a ladder `away` metres west of Gerald until his feet
/// are `up` metres high and hangs there; then Gerald, who cannot step,
/// pursues him. Returns whether Gerald strikes within 1 s, and how high
/// above Gerald's feet the thief counts for the bodies and the reach.
fn struck_on_a_ladder(up: f32, away: f32) -> (bool, f32) {
    let mut app = guard_app();
    let (g, gf) = still_gerald(&mut app);
    let foot = gf + Vec3::new(-away, 0.0, 0.0);
    {
        let mut world = app.world_mut().resource_mut::<StaticWorld>();
        // The wall the ladder leans on, just west of the thief's body.
        world.collision.boxes.push(Aabb {
            min: foot + Vec3::new(-0.81, 0.0, -1.0),
            max: foot + Vec3::new(-0.31, 4.0, 1.0),
        });
        world.ladders.push(crate::player::motor::LadderVolume {
            bounds: Aabb {
                min: foot + Vec3::new(-0.6, 0.0, -0.5),
                max: foot + Vec3::new(0.3, 3.5, 0.5),
            },
        });
    }
    place_player(&mut app, foot);
    light_up(&mut app, foot + Vec3::Y * up);
    app.world_mut().resource_mut::<PlayerState>().yaw = FRAC_PI_2;
    let hold = |app: &mut App, held: bool| {
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(crate::input::Action::Forward, held);
    };
    hold(&mut app, true);
    let mut frames = 0;
    while app.world().resource::<PlayerState>().position().y - gf.y < up {
        run(&mut app, 1);
        frames += 1;
        assert!(frames < 300, "climbed to {up} m");
    }
    hold(&mut app, false);
    run(&mut app, 2);
    let held_at = app.world().resource::<PlayerState>().position();
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
        b.0.params.view_distance = 20.0;
        b.0.state = AwarenessState::Pursuit;
        b.0.suspicion = 1.0;
        b.0.last_known = Some(v3(held_at + Vec3::Y * 1.6));
    }
    // A pause of up to 0.8 s and a blow of 0.75 s.
    run(&mut app, 120);
    let p = app.world().resource::<PlayerState>().position();
    assert!(app.world().resource::<PlayerState>().body.climbing, "{p}");
    assert!(
        (p.y - held_at.y).abs() < 0.05,
        "hangs at {held_at}, now {p}"
    );
    let counts = app.world().resource::<PlayerFooting>().body(p).y - gf.y;
    (health(&app) < 100.0, counts)
}

#[test]
fn a_player_on_a_ladder_counts_where_he_hangs() {
    // A ladder is no jump: on it the thief counts at his own feet. Low on
    // it he is in the height band; above 1.6 m he is out of reach, though
    // on the ground 1.2 m would be within it.
    let (low, low_counts) = struck_on_a_ladder(1.0, 1.2);
    assert!((low_counts - 1.0).abs() < 0.1, "counts {low_counts} m up");
    assert!(low, "1.0 m up the ladder");
    let (high, high_counts) = struck_on_a_ladder(1.7, 1.2);
    assert!((high_counts - 1.7).abs() < 0.1, "counts {high_counts} m up");
    assert!(!high, "1.7 m up the ladder");
}

#[test]
fn a_player_who_climbs_down_onto_a_guard_lands_beside_him() {
    // The foot of a ladder lies 0.3 m west of Gerald, inside his body. On
    // the way down the thief hangs above him; when he lets go of the
    // ladder at its foot, the landing rule puts him beside Gerald.
    let mut app = guard_app();
    let (g, gf) = still_gerald(&mut app);
    let foot = gf + Vec3::new(-0.3, 0.0, 0.0);
    {
        let mut world = app.world_mut().resource_mut::<StaticWorld>();
        // The wall the ladder leans on, just west of the thief's body.
        world.collision.boxes.push(Aabb {
            min: foot + Vec3::new(-0.81, 0.0, -1.0),
            max: foot + Vec3::new(-0.31, 4.0, 1.0),
        });
        world.ladders.push(crate::player::motor::LadderVolume {
            bounds: Aabb {
                min: foot + Vec3::new(-0.6, 0.0, -0.5),
                max: foot + Vec3::new(0.3, 3.5, 0.5),
            },
        });
    }
    place_player(&mut app, foot + Vec3::Y * 2.0);
    app.world_mut().resource_mut::<PlayerState>().yaw = FRAC_PI_2;
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(crate::input::Action::Back, true);
    run(&mut app, 1);
    assert!(app.world().resource::<PlayerState>().body.climbing);
    let mut frames = 0;
    while app.world().resource::<PlayerState>().body.climbing {
        run(&mut app, 1);
        frames += 1;
        assert!(frames < 300, "still on the ladder");
    }
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(crate::input::Action::Back, false);
    run(&mut app, 2);
    let p = app.world().resource::<PlayerState>().position();
    assert!((p.y - gf.y).abs() < 0.02, "on the ground: {p}");
    let gap = ground_gap(&app, g);
    assert!(
        (gap - BODY_CONTACT).abs() <= 0.005,
        "inside Gerald: {gap} m at {p}"
    );
    // Straight west of Gerald lies in the wall; he lands on a turned spot.
    let tuning = crate::player::MoveTuning::default();
    let capsule = tuning.0.capsule(crate::player::motor::Stance::Standing);
    let world = &app.world().resource::<StaticWorld>().collision;
    assert!(!world.overlaps(p, capsule), "in the wall at {p}");
}

#[test]
fn the_footing_keeps_the_last_ground_contact_and_tells_a_landing() {
    let mut f = PlayerFooting::default();
    let at = Vec3::new(2.0, 0.0, 3.0);
    // Put down by the game on the ground: no landing; he counts there.
    assert_eq!(f.step(at, at, true, false), None);
    assert_eq!(f.contact, at);
    f.seen = at;
    // A jump: in the air he counts at the ground he left.
    let up = at + Vec3::new(0.3, 0.8, 0.0);
    assert_eq!(f.step(at, up, false, false), None);
    assert_eq!(f.body(up), Vec3::new(2.3, 0.0, 3.0));
    f.seen = up;
    // The landing tells where he last stood, then counts the new ground.
    let down = at + Vec3::new(0.6, 0.0, 0.0);
    assert_eq!(f.step(up, down, true, false), Some(at));
    assert_eq!(f.contact, down);
    f.seen = down;
    // Walking on is no landing.
    assert_eq!(f.step(down, down + Vec3::X * 0.05, true, false), None);
    // Loaded in the air: he counts at his feet at the load until he lands.
    let loaded = Vec3::new(9.0, 1.5, 9.0);
    assert_eq!(f.step(loaded, loaded - Vec3::Y * 0.01, false, false), None);
    assert_eq!(f.contact, loaded);
    f.seen = loaded - Vec3::Y * 0.01;
    let landed = Vec3::new(9.0, 0.0, 9.0);
    assert_eq!(f.step(f.seen, landed, true, false), Some(loaded));
    f.seen = landed;
    // Onto a ladder from the ground, and holding it: no landing; he counts
    // where he hangs.
    let rung = landed + Vec3::Y * 0.05;
    assert_eq!(f.step(landed, rung, false, true), None);
    assert_eq!(f.contact, rung);
    f.seen = rung;
    let higher = rung + Vec3::Y * 0.05;
    assert_eq!(f.step(rung, higher, false, true), None);
    f.seen = higher;
    // Letting go of the ladder onto the ground is a landing from the rung.
    let off = landed + Vec3::Z * 0.01;
    assert_eq!(f.step(higher, off, true, false), Some(higher));
    assert_eq!(f.contact, off);
    assert!(!f.climbing);
    // Put on a ladder by the game, then put on the ground: no landing.
    let hung = Vec3::new(4.0, 2.0, 4.0);
    assert_eq!(f.step(hung, hung, false, true), None);
    let put = Vec3::new(6.0, 0.0, 6.0);
    assert_eq!(f.step(put, put, true, false), None);
    f.seen = put;
    // A jump off the ladder: no landing in the air, the usual one below.
    let hold = put + Vec3::Y * 1.0;
    assert_eq!(f.step(put, hold, false, true), None);
    f.seen = hold;
    let kicked = hold + Vec3::Z * 0.1;
    assert_eq!(f.step(hold, kicked, false, false), None);
    f.seen = kicked;
    assert_eq!(f.step(kicked, put, true, false), Some(hold));
}

// ---- BUG-006: guards pass doorways 1.0 m wide -------------------------------

/// The shortest horizontal distance from `p` to a box of `boxes` that
/// blocks a guard with his feet at `p` (from [`NAV_LOW`] to [`NAV_HIGH`]
/// above them), or infinity when none does.
fn clearance(boxes: &[Aabb], p: Vec3) -> f32 {
    let (low, high) = (p.y + NAV_LOW, p.y + NAV_HIGH);
    boxes
        .iter()
        .filter(|b| b.max.y > low && b.min.y < high)
        .map(|b| {
            let nearest = Vec2::new(p.x.clamp(b.min.x, b.max.x), p.z.clamp(b.min.z, b.max.z));
            p.xz().distance(nearest)
        })
        .fold(f32::INFINITY, f32::min)
}

/// Points along `path` from `from`, at most 0.05 m apart.
fn along(from: Vec3, path: &[Vec3]) -> Vec<Vec3> {
    let mut points = vec![from];
    let mut prev = from;
    for &next in path {
        let steps = ((prev.distance(next) / 0.05).ceil() as usize).max(1);
        points.extend((1..=steps).map(|s| prev.lerp(next, s as f32 / steps as f32)));
        prev = next;
    }
    points
}

/// The length of the walk from `from` along `path`.
fn walk_length(from: Vec3, path: &[Vec3]) -> f32 {
    std::iter::once(from)
        .chain(path.iter().copied())
        .zip(path)
        .map(|(a, b)| a.distance(*b))
        .sum()
}

#[test]
fn the_cells_of_a_floor_grid_are_centred_on_the_quarter_metre_lattice() {
    let room = Aabb {
        min: Vec3::new(-4.0, 0.0, -3.0),
        max: Vec3::new(4.0, 3.0, 3.0),
    };
    let grid = floor_nav(room, &[], 0.0);
    // Inset by half a cell on every side: 31 by 23 cells inside the room.
    assert_eq!((grid.width(), grid.height()), (31, 23));
    assert_eq!(grid.center_of((0, 0)), Vec3::new(-3.75, 0.0, -2.75));
    assert_eq!(grid.center_of((30, 22)), Vec3::new(3.75, 0.0, 2.75));
    assert_eq!(grid.cell_of(Vec3::new(0.0, 0.0, 0.0)), Some((15, 11)));
    assert_eq!(grid.center_of((15, 11)), Vec3::ZERO);
    // A room whose corner lies off the lattice still gets centres on it.
    let odd = Aabb {
        min: Vec3::new(-3.1, 0.0, 0.3),
        max: Vec3::new(1.1, 3.0, 2.6),
    };
    let grid = floor_nav(odd, &[], 0.0);
    assert_eq!(grid.center_of((0, 0)), Vec3::new(-2.75, 0.0, 0.75));
    assert_eq!((grid.width(), grid.height()), (15, 7));
    assert_eq!(grid.center_of((14, 6)), Vec3::new(0.75, 0.0, 2.25));
}

#[test]
fn a_guard_walks_through_a_doorway_a_metre_wide_both_ways_and_keeps_off_its_jambs() {
    // A wall along x with a doorway from x = -0.5 to 0.5.
    let jambs = [
        Aabb {
            min: Vec3::new(-4.0, 0.0, -0.25),
            max: Vec3::new(-0.5, 2.5, 0.25),
        },
        Aabb {
            min: Vec3::new(0.5, 0.0, -0.25),
            max: Vec3::new(4.0, 2.5, 0.25),
        },
    ];
    let room = Aabb {
        min: Vec3::new(-4.0, 0.0, -3.0),
        max: Vec3::new(4.0, 3.0, 3.0),
    };
    let grid = floor_nav(room, &jambs, 0.0);
    let (north, south) = (Vec3::new(0.0, 0.0, -1.5), Vec3::new(0.0, 0.0, 1.5));
    for (a, b) in [(north, south), (south, north)] {
        let (path, reached) = grid.find_path_toward(a, b).unwrap();
        assert!(reached, "from {a} to {b}: {path:?}");
        assert!((walk_length(a, &path) - 3.0).abs() < 1e-4, "{path:?}");
        for p in along(a, &path) {
            assert!(clearance(&jambs, p) >= NAV_RADIUS - 1e-4, "at {p}");
        }
    }
    // Every free cell keeps the guard's radius from both jambs, wherever in
    // the cell he stands.
    for row in 0..grid.height() {
        for col in 0..grid.width() {
            if !grid.is_walkable((col, row)) {
                continue;
            }
            let c = grid.center_of((col, row));
            let h = NAV_CELL * 0.5;
            for corner in [(-h, -h), (-h, h), (h, -h), (h, h)] {
                let p = c + Vec3::new(corner.0, 0.0, corner.1);
                assert!(
                    clearance(&jambs, p) >= NAV_RADIUS - 1e-4,
                    "cell {col},{row}"
                );
            }
        }
    }
}

/// Takes the leaf out of every locked door of the level, as the key does,
/// and lets the walk grids follow.
fn unlock_every_door(app: &mut App) {
    use crate::mission_level::MissionDoor;
    use rr_core::campaign::layout::DoorAccess;
    let locked: Vec<Entity> = app
        .world_mut()
        .query_filtered::<(Entity, &MissionDoor), With<crate::level::Collider>>()
        .iter(app.world())
        .filter(|(_, d)| matches!(d.access, DoorAccess::Key(_)))
        .map(|(e, _)| e)
        .collect();
    for e in locked {
        app.world_mut()
            .entity_mut(e)
            .remove::<crate::level::Collider>();
    }
    run(app, 2);
}

/// Checks that a guard on `grid` walks through the doorway `opening` in
/// both directions, straight through it and clear of every box; returns
/// the problems found.
fn doorway_problems(name: &str, grid: &NavGrid, boxes: &[Aabb], opening: Aabb) -> Vec<String> {
    let along_x = (opening.max.x - opening.min.x) >= (opening.max.z - opening.min.z);
    let across = if along_x { Vec3::Z } else { Vec3::X } * 0.9;
    let centre = opening.center().with_y(opening.min.y);
    let (a, b) = (centre - across, centre + across);
    let mut problems = Vec::new();
    for (from, to) in [(a, b), (b, a)] {
        if !grid.walkable_at(from) {
            problems.push(format!("{name}: no free cell at {from}"));
            continue;
        }
        let (path, reached) = grid.find_path_toward(from, to).unwrap();
        if !reached {
            problems.push(format!("{name}: no way from {from} to {to}"));
            continue;
        }
        // Straight through this doorway, not round through another. The
        // waypoints lie at y = 0.
        let length = walk_length(from.with_y(0.0), &path);
        if length > 2.4 {
            problems.push(format!("{name}: {length} m from {from} to {to}"));
        }
        let points: Vec<Vec3> = along(from, &path)
            .into_iter()
            .map(|p| p.with_y(from.y))
            .collect();
        if let Some(p) = points
            .iter()
            .find(|&&p| clearance(boxes, p) < NAV_RADIUS - 1e-3)
        {
            problems.push(format!("{name}: into a box at {p}"));
        }
    }
    problems
}

#[test]
fn every_open_doorway_of_every_level_lets_a_guard_through_both_ways() {
    use crate::mission_level::MissionLevel;
    use rr_core::campaign::MissionId;
    use rr_core::campaign::layout::DoorAccess;
    let mut problems = Vec::new();
    let mut checked = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let mut app = mission_guard_app(id);
        unlock_every_door(&mut app);
        let boxes = app
            .world()
            .resource::<StaticWorld>()
            .collision
            .boxes
            .clone();
        let interior = app.world().resource::<LevelLayout>().interior;
        let doors = app.world().resource::<MissionLevel>().scene.doors.clone();
        for door in &doors {
            let floor = door.opening.min.y;
            let grid = floor_nav(interior, &boxes, floor);
            match door.access {
                // A linked door stays shut until the thief opens it
                // (BUG-008); then guards walk through it, as through a door
                // opened with a key.
                DoorAccess::Link => {
                    let o = door.opening;
                    let centre = o.center().with_y(floor);
                    assert!(!grid.walkable_at(centre), "{id:?} {} is shut", door.id);
                    let leaf = door.blocker.unwrap();
                    let open: Vec<Aabb> = boxes.iter().copied().filter(|b| *b != leaf).collect();
                    assert_eq!(open.len() + 1, boxes.len(), "{id:?} {}", door.id);
                    let grid = floor_nav(interior, &open, floor);
                    let name = format!("{id:?} {} (opened)", door.id);
                    checked.push(name.clone());
                    problems.extend(doorway_problems(&name, &grid, &open, door.opening));
                }
                DoorAccess::Open | DoorAccess::Key(_) => {
                    checked.push(format!("{id:?} {}", door.id));
                    let name = format!("{id:?} {}", door.id);
                    problems.extend(doorway_problems(&name, &grid, &boxes, door.opening));
                }
            }
        }
    }
    // The shed of the practice yard, its door open.
    let yard = practice_yard();
    let spec = &yard.doors[0];
    let mut boxes = yard.colliders();
    boxes.push(spec.bounds(1.0));
    let grid = floor_nav(yard.layout.interior, &boxes, 0.0);
    let shed = Aabb {
        min: spec.hinge,
        max: spec.hinge + Vec3::new(spec.width, spec.height, 0.2),
    };
    checked.push("Tutorial shed".to_string());
    problems.extend(doorway_problems("Tutorial shed", &grid, &boxes, shed));
    assert!(problems.is_empty(), "{problems:#?}");
    assert_eq!(
        checked,
        [
            "Mansion front_gate (opened)",
            "Mansion service_gate",
            "Mansion yard_arch",
            "Mansion library_door",
            "Mansion dining_door",
            "Mansion steward_door",
            "Mansion kitchen_hall_door",
            "Mansion pantry_door",
            "Mansion front_door (opened)",
            "Mansion kitchen_door (opened)",
            "Mansion garden_doors (opened)",
            "Mansion bedroom_door",
            "Mansion guest_door",
            "Mansion study_door",
            "Mansion linen_door",
            "Warehouse loading_door",
            "Warehouse office_door",
            "Tutorial shed",
        ]
    );
}

#[test]
fn bruno_walks_his_round_into_the_library_and_reaches_his_post_there() {
    use rr_core::campaign::MissionId;
    let mut app = mission_guard_app(MissionId::Mansion);
    let bruno = guard_named(&mut app, "Bruno");
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    let post = Vec3::new(-7.25, 0.0, -3.25);
    // His post stays where the level puts it, in the library.
    let round: Vec<Vec3> = brain(&app, bruno).patrol.iter().map(|p| vec3(*p)).collect();
    assert!(round.contains(&post), "{round:?}");
    let trail = walk_unseen(&mut app, bruno, 60 * 60);
    let near = trail
        .iter()
        .map(|p| p.xz().distance(post.xz()))
        .fold(f32::INFINITY, f32::min);
    assert!(
        near <= rr_core::ai::ARRIVE_RADIUS + 0.05,
        "he reaches his library post: {near} m"
    );
    for &p in &trail {
        let clear = clearance(&boxes, p);
        assert!(
            clear > NAV_RADIUS - 0.05,
            "walked into a box at {p}: {clear} m"
        );
        assert!(on_a_floor(&boxes, p), "stepped off his floor at {p}");
    }
}

#[test]
fn fuchs_follows_an_alarm_from_his_bedroom_to_the_gallery() {
    use rr_core::campaign::MissionId;
    let mut app = mission_guard_app(MissionId::Mansion);
    let fuchs = guard_named(&mut app, "Albrecht Fuchs");
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    // Bruno shouts in the gallery, north of the open hall.
    let gallery = Vec3::new(0.0, 3.5, -6.0);
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    app.world_mut().resource_mut::<AlarmCalls>().0 = vec![v3(gallery + Vec3::Y * 1.6)];
    app.update();
    let heard = brain(&app, fuchs);
    assert_ne!(heard.state, AwarenessState::Routine, "{heard:?}");
    let trail = walk_unseen(&mut app, fuchs, 60 * 30);
    let near = trail
        .iter()
        .map(|p| p.xz().distance(gallery.xz()))
        .fold(f32::INFINITY, f32::min);
    assert!(near < 1.0, "he walks out to the gallery: {near} m");
    for &p in &trail {
        let clear = clearance(&boxes, p);
        assert!(
            clear > NAV_RADIUS - 0.05,
            "walked into a box at {p}: {clear} m"
        );
        assert!(on_a_floor(&boxes, p), "stepped off his floor at {p}");
        assert!(!over_the_open_hall(p), "walked over the open hall at {p}");
    }
}

/// The free cells of `grid` that a guard standing at `start` can reach.
fn reachable_cells(grid: &NavGrid, start: Vec3) -> Vec<(usize, usize)> {
    let Some(first) = grid.nearest_walkable(start) else {
        return Vec::new();
    };
    let (w, h) = (grid.width(), grid.height());
    let mut seen = vec![false; w * h];
    seen[first.1 * w + first.0] = true;
    let mut todo = vec![first];
    let mut cells = Vec::new();
    while let Some((x, z)) = todo.pop() {
        cells.push((x, z));
        for (a, b) in [
            (x.wrapping_sub(1), z),
            (x + 1, z),
            (x, z.wrapping_sub(1)),
            (x, z + 1),
        ] {
            if grid.is_walkable((a, b)) && !seen[b * w + a] {
                seen[b * w + a] = true;
                todo.push((a, b));
            }
        }
    }
    cells
}

#[test]
fn every_cell_a_guard_can_reach_keeps_his_radius_from_every_box_and_lies_on_his_floor() {
    use rr_core::campaign::MissionId;
    let mut checked = 0;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = rr_core::campaign::layout(id).unwrap();
        let mut app = mission_guard_app(id);
        unlock_every_door(&mut app);
        let boxes = app
            .world()
            .resource::<StaticWorld>()
            .collision
            .boxes
            .clone();
        let interior = app.world().resource::<LevelLayout>().interior;
        let mut floors: Vec<f32> = layout.guards.iter().map(|g| g.route[0].y).collect();
        floors.sort_by(f32::total_cmp);
        floors.dedup();
        for floor in floors {
            let grid = floor_nav(interior, &boxes, floor);
            let (low, high) = (floor + NAV_LOW, floor + NAV_HIGH);
            let solid: Vec<&Aabb> = boxes
                .iter()
                .filter(|b| b.max.y > low && b.min.y < high)
                .collect();
            let mut cells: Vec<(usize, usize)> = layout
                .guards
                .iter()
                .filter(|g| (g.route[0].y - floor).abs() < 1e-3)
                .flat_map(|g| reachable_cells(&grid, vec3(g.route[0])))
                .collect();
            cells.sort_unstable();
            cells.dedup();
            let h = NAV_CELL * 0.5;
            for cell in cells {
                let c = grid.center_of(cell).with_y(floor);
                // Wherever in the cell he stands, there is floor under him:
                // under each corner, 1 mm inside the cell.
                let inset = h - 0.001;
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let corner = c + Vec3::new(dx * inset, 0.0, dz * inset);
                    assert!(
                        on_a_floor(&boxes, corner),
                        "{id:?}: cell at {c} reaches off the floor at {corner}"
                    );
                }
                // Wherever in the cell he stands, every box stays at least
                // his radius away on x or on z.
                for b in &solid {
                    let dx = (b.min.x - (c.x + h)).max(c.x - h - b.max.x);
                    let dz = (b.min.z - (c.z + h)).max(c.z - h - b.max.z);
                    assert!(
                        dx >= NAV_RADIUS - 1e-3 || dz >= NAV_RADIUS - 1e-3,
                        "{id:?}: cell at {c} reaches into {b:?}"
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 10_000, "{checked} cells");
}

#[test]
fn a_lure_is_heard_in_the_open_at_or_above_the_threshold() {
    // Q74: a blunt arrow that lands 9 m off is heard at 0.18, a lure.
    let g = brain_at(Vec3::new(0.0, 1.6, 0.0), Vec3::NEG_Z);
    let arrow = |z: f32| NoiseEvent {
        pos: V3::new(0.0, 0.0, z),
        loudness: crate::arrows::BLUNT_LOUDNESS,
        kind: NoiseKind::ArrowImpact,
    };
    assert_eq!(
        heard_lure(&g, &[arrow(-9.0)], &NoOcclusion),
        Some(V3::new(0.0, 0.0, -9.0))
    );
    // 12 m off it is heard at 0.11, below his threshold of 0.12.
    assert_eq!(heard_lure(&g, &[arrow(-12.0)], &NoOcclusion), None);
    // 4 m off beyond a wall it is muffled to 0.18: heard, but no lure.
    let occ = wall(Vec3::new(-2.0, 0.0, -3.0), Vec3::new(2.0, 3.0, -2.5));
    let p = perceive(
        &g,
        V3::new(0.0, 1.6, -5.0),
        V3::new(0.0, 1.1, -5.0),
        0.0,
        &[arrow(-4.0)],
        &[],
        &[],
        &occ,
    );
    assert_eq!(p.lure, None);
    assert!(p.noises[0].loudness >= g.params.hearing_threshold);
    assert!(!p.sentry, "the game marks a sentry, not the senses");
    let open = perceive(
        &g,
        V3::new(0.0, 1.6, -5.0),
        V3::new(0.0, 1.1, -5.0),
        0.0,
        &[arrow(-4.0)],
        &[],
        &[],
        &NoOcclusion,
    );
    assert_eq!(open.lure, Some(V3::new(0.0, 0.0, -4.0)));
    // A loud step is no lure.
    let step = NoiseEvent::new(
        NoiseKind::Footstep(rr_core::stealth::Surface::Stone),
        V3::new(0.0, 0.0, -1.0),
    );
    assert_eq!(heard_lure(&g, &[step], &NoOcclusion), None);
    // Of two lures the louder one: a thrown thing 5.8 m off (0.24) over
    // the arrow 9 m off (0.18), in either order.
    let thrown = NoiseEvent::new(NoiseKind::Thrown, V3::new(3.0, 0.0, -5.0));
    for noises in [[arrow(-9.0), thrown], [thrown, arrow(-9.0)]] {
        assert_eq!(heard_lure(&g, &noises, &NoOcclusion), Some(thrown.pos));
    }
}

#[test]
fn the_floor_under_a_lure_comes_from_the_mission_level() {
    // 2.8 m up the court face of the mansion's south wall: on the court.
    let on_wall = V3::new(-10.0, 2.8, 21.5);
    assert_eq!(lure_floor(None, Some(on_wall)), None, "no mission");
    let mut app = crate::testing::game_app();
    crate::flow::start_mission(app.world_mut(), rr_core::campaign::MissionId::Mansion);
    crate::testing::run(&mut app, 1);
    let level = app.world().resource::<crate::mission_level::MissionLevel>();
    assert_eq!(lure_floor(Some(level), None), None, "no lure");
    assert_eq!(lure_floor(Some(level), Some(on_wall)), Some(0.0));
    let past_the_street = V3::new(0.0, 0.0, 31.0);
    assert_eq!(lure_floor(Some(level), Some(past_the_street)), None);
}

#[test]
fn a_blunt_arrow_on_the_warehouse_roof_draws_matthias_over() {
    // Final review, #6: the floor under a lure comes from the level being
    // played. A blunt arrow lands on the warehouse roof, 8 m up, near
    // Matthias on his round there: it lies on his floor and he walks over to
    // look. Judged by the mansion's floors, the same spot would lie on a
    // floor far below the roof (the mansion has floors under it), and he
    // would only turn.
    let spot = V3::new(-1.0, 8.0, -2.0);
    let mansion = rr_core::campaign::layout(rr_core::campaign::MissionId::Mansion).unwrap();
    let below = mansion
        .floor_under(spot)
        .expect("a mansion floor under the spot");
    assert!(below < 6.0, "{below}");
    let mut app = crate::testing::game_app();
    crate::flow::start_mission(app.world_mut(), rr_core::campaign::MissionId::Warehouse);
    crate::testing::run(&mut app, 2);
    let level = app.world().resource::<crate::mission_level::MissionLevel>();
    assert_eq!(lure_floor(Some(level), Some(spot)), Some(8.0));
    let matthias = |app: &mut App| {
        app.world_mut()
            .query::<(&GuardBrain, &GuardInfo)>()
            .iter(app.world())
            .find(|(_, i)| i.name == "Matthias")
            .map(|(b, _)| b.0.state)
            .unwrap()
    };
    assert_eq!(matthias(&mut app), AwarenessState::Routine);
    app.world_mut().spawn((
        crate::arrows::Arrow {
            vel: Vec3::new(0.0, -6.0, 0.0),
            kind: rr_core::inventory::ArrowKind::Blunt,
            stuck: false,
            age: 0.0,
            power: crate::arrows::FULL_DRAW,
        },
        Transform::from_translation(crate::bridge::vec3(spot) + Vec3::Y * 0.6),
    ));
    let mut seen = Vec::new();
    for _ in 0..300 {
        crate::testing::run(&mut app, 1);
        let state = matthias(&mut app);
        if seen.last() != Some(&state) {
            seen.push(state);
        }
    }
    assert!(
        seen.contains(&AwarenessState::Investigating),
        "he only turned: {seen:?}"
    );
}

#[test]
fn the_sentries_of_the_campaign_are_gustav_and_matthias() {
    for (mission, names) in [
        (rr_core::campaign::MissionId::Mansion, ["Gustav"]),
        (rr_core::campaign::MissionId::Warehouse, ["Matthias"]),
    ] {
        let mut app = crate::testing::game_app();
        crate::flow::start_mission(app.world_mut(), mission);
        crate::testing::run(&mut app, 2);
        let sentries: Vec<String> = app
            .world_mut()
            .query_filtered::<&GuardInfo, With<Sentry>>()
            .iter(app.world())
            .map(|i| i.name.clone())
            .collect();
        assert_eq!(sentries, names, "{mission:?}");
        // The role comes from the level, so a load keeps it.
        crate::testing::command(&mut app, crate::player::GameCommand::QuickSave);
        crate::testing::run(&mut app, 1);
        crate::testing::command(&mut app, crate::player::GameCommand::QuickLoad);
        crate::testing::run(&mut app, 3);
        let loaded = app
            .world_mut()
            .query_filtered::<&GuardInfo, With<Sentry>>()
            .iter(app.world())
            .count();
        assert_eq!(loaded, 1, "{mission:?} after a load");
        let guards = app
            .world_mut()
            .query::<&GuardInfo>()
            .iter(app.world())
            .count();
        assert!(guards > 1, "{mission:?}: {guards}");
    }
}

/// A room 10 by 10 m with one box 3 by 3 m and 1.5 m high in its middle
/// (the calibration of study S7), and a wall that cuts off a strip in the
/// east (x 3.5 to 5), whose cells form a part of their own.
fn reach_room() -> NavGrid {
    let room = Aabb {
        min: Vec3::new(-5.0, -0.5, -5.0),
        max: Vec3::new(5.0, 3.0, 5.0),
    };
    let boxes = [
        Aabb {
            min: Vec3::new(-1.5, 0.0, -1.5),
            max: Vec3::new(1.5, 1.5, 1.5),
        },
        Aabb {
            min: Vec3::new(3.0, 0.0, -5.0),
            max: Vec3::new(3.25, 3.0, 5.0),
        },
    ];
    floor_nav(room, &boxes, 0.0)
}

/// The cells the floor query must give, found the slow way: every free cell
/// of the grid joined to the guard's own, whose centre lies within `reach`
/// of the player on the ground.
fn every_cell_in_reach(grid: &NavGrid, feet: Vec3, player: Vec3, reach: f32) -> Vec<Cell> {
    let home = reachable_cells(grid, feet);
    let mut cells: Vec<Cell> = home
        .into_iter()
        .filter(|c| {
            let centre = grid.center_of(*c);
            Vec2::new(centre.x - player.x, centre.z - player.z).length() <= reach
        })
        .collect();
    cells.sort_unstable();
    cells
}

fn query(grid: &NavGrid, feet: Vec3, player: Vec3) -> Vec<Cell> {
    let mut cells: Vec<Cell> = cells_in_reach(grid, feet, player).collect();
    cells.sort_unstable();
    cells
}

#[test]
fn the_floor_query_finds_the_cells_from_which_the_player_is_within_reach() {
    let grid = reach_room();
    let feet = Vec3::new(-4.0, 0.0, -4.0);
    // On level ground the blow reaches 1.25 m from a cell's centre.
    let level = Vec3::new(-3.0, 0.0, 3.0);
    let near = query(&grid, feet, level);
    assert_eq!(near, every_cell_in_reach(&grid, feet, level, 1.25));
    // A lattice point: the 81 cell centres of the Gauss circle of radius 5.
    assert_eq!(near.len(), 81);
    // On the box (1.5 m up, in the band) it reaches 1.6 m: from its middle no
    // free cell centre is near enough (the nearest lie 2.0 m off), from a
    // point 0.4 m inside its edge the row of cells beside it is.
    assert_eq!(query(&grid, feet, Vec3::new(0.0, 1.5, 0.0)), Vec::new());
    let edge = Vec3::new(-1.1, 1.5, 0.0);
    let beside = query(&grid, feet, edge);
    assert_eq!(beside, every_cell_in_reach(&grid, feet, edge, 1.6));
    // Three rows of 11, 9 and 7 cells, 0.9 to 1.4 m off in x.
    assert_eq!(beside.len(), 27);
    // Feet 1.6 m apart still count, 1.61 m do not.
    let top = Vec3::new(-3.0, 1.6, 3.0);
    assert_eq!(
        query(&grid, feet, top),
        every_cell_in_reach(&grid, feet, top, 1.6)
    );
    assert_eq!(query(&grid, feet, Vec3::new(-3.0, 1.61, 3.0)), Vec::new());
    // Cells behind the wall are not his, though they lie within reach.
    let at_wall = Vec3::new(2.5, 0.0, 0.0);
    let his = query(&grid, feet, at_wall);
    assert_eq!(his, every_cell_in_reach(&grid, feet, at_wall, 1.25));
    assert!(his.iter().all(|c| grid.center_of(*c).x < 3.0), "{his:?}");
    let beyond = Vec3::new(4.0, 0.0, 0.0);
    assert_ne!(query(&grid, beyond, at_wall), Vec::new());
    assert!(
        query(&grid, beyond, at_wall)
            .iter()
            .all(|c| grid.center_of(*c).x > 3.25)
    );
    // A player outside the grid is reached only from its edge.
    let outside = Vec3::new(-5.5, 0.0, 0.0);
    let from_edge = query(&grid, feet, outside);
    assert_eq!(from_edge, every_cell_in_reach(&grid, feet, outside, 1.25));
    assert_ne!(from_edge, Vec::new());
}

/// The places round a player whose back touches a wall 0.25 m thick that
/// runs along x from -3 to 3 at z 2.0 to 2.25, in a room 10 by 10 m, for
/// guards who come at him from the north. Round its ends the cells behind
/// it are joined to the guards' own, and some lie within reach.
fn places_at_a_wall(fighters: &[(GuardId, Vec3)]) -> (Vec3, Vec<(GuardId, Vec3)>, NavGrid) {
    let room = Aabb {
        min: Vec3::new(-5.0, -0.5, -5.0),
        max: Vec3::new(5.0, 3.0, 5.0),
    };
    let wall = Aabb {
        min: Vec3::new(-3.0, 0.0, 2.0),
        max: Vec3::new(3.0, 3.0, 2.25),
    };
    let grid = floor_nav(room, &[wall], 0.0);
    let player = Vec3::new(0.0, 0.0, 1.7);
    let nav = Nav::new(grid.clone());
    let clear = |_: GuardId, at: Vec3| {
        !AabbOccluders(vec![rr_core::light::Aabb::new(v3(wall.min), v3(wall.max))])
            .blocked(v3(at + Vec3::Y * 1.6), v3(player + Vec3::Y * 1.6))
    };
    (
        player,
        fight_places(Some(&nav), player, fighters, &clear),
        grid,
    )
}

#[test]
fn a_wall_behind_the_player_moves_the_places_to_his_sides() {
    let first = (GuardId(1), Vec3::new(0.0, 0.0, 0.5));
    let second = (GuardId(2), Vec3::new(0.5, 0.0, 0.6));
    let third = (GuardId(3), Vec3::new(-0.5, 0.0, 0.6));
    let place = |out: &[(GuardId, Vec3)], id: u32| out.iter().find(|(g, _)| g.0 == id).unwrap().1;
    // Two guards: the first, in reach, strikes from where he stands and
    // has no place; the second, whose place opposite lies in the wall,
    // stands at the player's side.
    let (player, two, grid) = places_at_a_wall(&[second, first]);
    assert_eq!(two.len(), 1, "{two:?}");
    // Of the two sides he takes the one nearer to him.
    assert_eq!(place(&two, 2), Vec3::new(1.0, 0.0, 1.5));
    // Three: the two behind him go to his two sides.
    let (_, three, _) = places_at_a_wall(&[first, second, third]);
    let mut sides: Vec<f32> = [2, 3].iter().map(|id| place(&three, *id).x).collect();
    sides.sort_by(f32::total_cmp);
    assert_eq!(sides, [-1.0, 1.0], "{three:?}");
    for (_, at) in two.iter().chain(&three) {
        // Each place is a free cell in reach, outside the stand-off.
        let gap = at.xz().distance(player.xz());
        assert!(
            (rr_core::body::GUARD_STAND_OFF..=1.25).contains(&gap),
            "{at} {gap}"
        );
        assert!(grid.walkable_at(*at), "{at}");
        assert!(at.z < 2.0 - NAV_RADIUS, "{at}");
    }
    // A guard who fights alone has no place to make for.
    assert_eq!(places_at_a_wall(&[first]).1, Vec::new());
    // A place behind the wall, though joined round its end and within
    // reach, has no free line: it is not taken.
    let behind = cells_in_reach(&grid, first.1, player).filter(|c| grid.center_of(*c).z > 2.25);
    assert!(behind.count() > 0);
    assert!(
        three.iter().chain(&two).all(|(_, at)| at.z < 2.0),
        "{three:?}"
    );
    // With no cell in reach (the thief on the middle of a box 1.5 m high),
    // there is no place on a grid.
    let boxed = fight_places(
        Some(&Nav::new(reach_room())),
        Vec3::new(0.0, 1.5, 0.0),
        &[
            (GuardId(1), Vec3::new(-2.5, 0.0, 0.0)),
            (GuardId(2), Vec3::new(0.0, 0.0, -2.5)),
        ],
        &|_, _| true,
    );
    assert_eq!(boxed, Vec::new());
    // Without a grid the place is the point on the circle.
    let bare = fight_places(None, player, &[first, second], &|_, _| true);
    assert!(place(&bare, 2).xz().distance(Vec2::new(0.0, 2.7)) < 1e-5);
}

/// A guard with a sword at `at` who hunts the player standing at
/// `player` and has shouted in this hunt.
fn armed_hunter(app: &mut App, id: u32, at: Vec3, player: Vec3) -> Entity {
    let info = GuardInfo {
        name: "Ruprecht".to_string(),
        voice: VoiceId::Sergeant,
        body: model::OTTOKAR,
        peg: None,
    };
    let mut brain = brain_at(eye_of(at, &info), (player - at).with_y(0.0).normalize());
    brain.id = GuardId(id);
    brain.patrol = vec![v3(at)];
    brain.state = AwarenessState::Pursuit;
    brain.suspicion = 1.0;
    brain.shouted = true;
    brain.last_known = Some(v3(player));
    app.world_mut()
        .spawn((
            GuardBrain(brain),
            info,
            GuardIntent::default(),
            GuardWalk::default(),
            Transform::from_translation(at),
        ))
        .id()
}

/// The place this step gives guard `g`, worked out as `guard_think` does.
fn place_of(app: &mut App, g: Entity) -> Vec3 {
    let body = app.world().resource::<PlayerState>().position();
    let fighters: Vec<(GuardId, Vec3)> = app
        .world_mut()
        .query::<(&GuardBrain, &Transform)>()
        .iter(app.world())
        .filter(|(b, _)| b.0.fight.is_some())
        .map(|(b, t)| (b.0.id, t.translation))
        .collect();
    let id = brain(app, g).id;
    let nav = app.world().get_resource::<Nav>();
    let occ = app
        .world()
        .resource::<crate::stealth::Occluders>()
        .0
        .clone();
    let state = app.world().resource::<PlayerState>();
    let (eye, chest_at) = (
        v3(state.position() + Vec3::Y * state.eye_height),
        v3(crate::stealth::chest(state)),
    );
    let lift = brain(app, g).pos.y - feet(app, g).y;
    let clear = |_: GuardId, at: Vec3| {
        let from = v3(at + Vec3::Y * lift);
        !occ.blocked(from, eye) || !occ.blocked(from, chest_at)
    };
    fight_places(nav, body, &fighters, &clear)
        .into_iter()
        .find(|(i, _)| *i == id)
        .unwrap()
        .1
}

#[test]
fn a_guard_on_the_grid_reaches_his_place_within_0_3_m() {
    let (mut app, gerald) = chase_from(1.5);
    let player = app.world().resource::<PlayerState>().position();
    let hunter = armed_hunter(&mut app, 2, player + Vec3::new(1.2, 0.0, 0.6), player);
    let mut wound_up = None;
    for frame in 0..300 {
        run(&mut app, 1);
        if brain(&app, hunter)
            .fight
            .is_some_and(|f| f.phase == FightPhase::WindUp)
        {
            wound_up = Some(frame);
            break;
        }
    }
    let frame = wound_up.expect("the second guard winds up");
    let at = feet(&app, hunter);
    let place = place_of(&mut app, hunter);
    assert!(
        at.xz().distance(place.xz()) <= 0.3,
        "{at} {place} frame {frame}"
    );
    // His place lies opposite Gerald's: he walked round the player.
    let to_gerald = (feet(&app, gerald) - player).xz().normalize();
    let to_him = (at - player).xz().normalize();
    assert!(to_gerald.dot(to_him) < -0.8, "{to_gerald} {to_him}");
}

#[test]
fn a_guard_who_sees_a_fight_joins_it() {
    /// The alarm shouts so far: who shouted, and his fight phase then.
    #[derive(Resource, Default)]
    struct Shouts(Vec<(Entity, Option<FightPhase>)>);
    let (mut app, gerald) = chase_from(1.0);
    let player = app.world().resource::<PlayerState>().position();
    let gf = feet(&app, gerald);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(gerald).unwrap();
        b.0.fight = Some(Fight {
            pause: 5_000_000,
            ..Fight::new(FightPhase::StandOff)
        });
        b.0.shouted = true;
    }
    // A guard on his round 6 m north of Gerald, who looks at him; his narrow
    // eyes do not see the player, 1.0 m west of Gerald.
    let seer_at = gf + Vec3::new(0.0, 0.0, -6.0);
    let seer = sentry(&mut app, 2, seer_at);
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(seer).unwrap();
        b.0.facing = V3::new(0.0, 0.0, 1.0);
        b.0.params.view_distance = 18.0;
        b.0.params.fov_deg = 4.0;
        b.0.params.hearing_threshold = f32::MAX;
    }
    // A guard 6 m south of Gerald who already searches, and looks at him
    // too: a seen fight is a call, which a searching guard does not heed
    // (AI-004).
    let searcher = sentry(&mut app, 3, gf + Vec3::new(0.0, 0.0, 6.0));
    let searching_points = vec![v3(gf + Vec3::new(4.0, 0.0, 6.0)); 3];
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(searcher).unwrap();
        b.0.facing = V3::new(0.0, 0.0, -1.0);
        b.0.params.view_distance = 18.0;
        b.0.params.fov_deg = 4.0;
        b.0.params.hearing_threshold = f32::MAX;
        b.0.state = AwarenessState::Searching;
        b.0.search_points.clone_from(&searching_points);
    }
    app.init_resource::<Shouts>().add_systems(
        Update,
        |mut events: MessageReader<GuardEvent>,
         mut log: ResMut<Shouts>,
         brains: Query<&GuardBrain>| {
            for e in events.read() {
                if let GuardEvent::Alarm(g) = e {
                    let phase = brains.get(*g).ok().and_then(|b| b.0.fight).map(|f| f.phase);
                    log.0.push((*g, phase));
                }
            }
        },
    );
    let eye = brain(&app, gerald).pos;
    run(&mut app, 1);
    let looked = brain(&app, searcher);
    assert_eq!(looked.state, AwarenessState::Searching);
    assert_eq!(looked.search_points, searching_points);
    let joined = brain(&app, seer);
    assert_eq!(joined.state, AwarenessState::Alerted);
    assert!(
        !joined.shouted,
        "he has not shouted, so his first stand-off calls"
    );
    let lk = joined.last_known.unwrap();
    assert!(lk.distance(eye) < 0.2, "{lk:?} {eye:?}");
    let eyes = Perception {
        player_pos: v3(player + Vec3::Y * 1.6),
        player_visibility: 1.0,
        line_of_sight: true,
        ..Perception::default()
    };
    assert_eq!(sees_player(&joined, &eyes).to_bits(), 0.0_f32.to_bits());
    // Then he sees the thief. Gerald's fight calls him again in every step,
    // which only a calm guard heeds: he gives chase, joins the fight and
    // shouts once, at his first stand-off (D21).
    app.world_mut()
        .get_mut::<GuardBrain>(seer)
        .unwrap()
        .0
        .params
        .fov_deg = 110.0;
    run(&mut app, 300);
    let shouts: Vec<Option<FightPhase>> = app
        .world()
        .resource::<Shouts>()
        .0
        .iter()
        .filter(|(g, _)| *g == seer)
        .map(|(_, phase)| *phase)
        .collect();
    assert_eq!(shouts, [Some(FightPhase::StandOff)]);
    let fought = brain(&app, seer);
    assert_eq!(fought.state, AwarenessState::Pursuit);
    assert!(fought.fight.is_some() && fought.shouted, "{fought:?}");
    // A guard who sees Gerald on his round, not in a fight, stays calm.
    let (mut calm_app, calm_gerald) = chase_from(1.0);
    {
        let mut b = calm_app
            .world_mut()
            .get_mut::<GuardBrain>(calm_gerald)
            .unwrap();
        b.0.state = AwarenessState::Routine;
        b.0.params.view_distance = 0.0;
    }
    let calm_at = feet(&calm_app, calm_gerald) + Vec3::new(6.0, 0.0, 0.0);
    let calm_seer = sentry(&mut calm_app, 2, calm_at);
    {
        let mut b = calm_app
            .world_mut()
            .get_mut::<GuardBrain>(calm_seer)
            .unwrap();
        b.0.facing = V3::new(-1.0, 0.0, 0.0);
        b.0.params.view_distance = 18.0;
        b.0.params.fov_deg = 4.0;
    }
    run(&mut calm_app, 1);
    assert_eq!(brain(&calm_app, calm_seer).state, AwarenessState::Routine);
}

/// One fight of the wall case of Q79 (plan v0.11.0, D15): a still, lit
/// thief with his back to a wall, against `count` swordsmen who come at
/// him from the front, their pauses drawn from `seed`. Returns the step of
/// 1/60 s of his death (none within 10 s) and, for each wind-up, the angle
/// in degrees between the thief's front (north, away from the wall) and the
/// guard who began it.
fn wall_fight(count: u32, seed: u64) -> (Option<usize>, Vec<f32>) {
    let mut app = guard_app();
    let gerald = gerald_entity(&mut app);
    let p = feet(&app, gerald) + Vec3::new(-2.0, 0.0, 0.0);
    app.world_mut().despawn(gerald);
    let wall = Aabb {
        min: p + Vec3::new(-3.0, 0.0, 0.3),
        max: p + Vec3::new(3.0, 3.0, 0.8),
    };
    {
        let mut world = app.world_mut().resource_mut::<StaticWorld>();
        let mut boxes = world.collision.boxes.clone();
        boxes.push(wall);
        world.collision = crate::collision::CollisionWorld::new(boxes);
    }
    place_player(&mut app, p);
    light_up(&mut app, p);
    let starts = [
        Vec3::new(0.0, 0.0, -2.0),
        Vec3::new(1.2, 0.0, -1.6),
        Vec3::new(-1.2, 0.0, -1.6),
    ];
    let guards: Vec<Entity> = (0..count)
        .map(|i| {
            let g = armed_hunter(&mut app, i + 2, p + starts[i as usize], p);
            app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.rng =
                rr_core::rng::SplitMix64::new(seed * 31 + u64::from(i));
            g
        })
        .collect();
    let mut angles = Vec::new();
    for frame in 1..=600 {
        let before: Vec<bool> = guards
            .iter()
            .map(|g| {
                brain(&app, *g)
                    .fight
                    .is_some_and(|f| f.phase == FightPhase::WindUp)
            })
            .collect();
        run(&mut app, 1);
        for (g, was) in guards.iter().zip(before) {
            let now = brain(&app, *g)
                .fight
                .is_some_and(|f| f.phase == FightPhase::WindUp);
            if now && !was {
                let to = (feet(&app, *g) - p).xz().normalize();
                angles.push(
                    to.dot(Vec2::NEG_Y)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees()
                        .round(),
                );
            }
        }
        if health(&app) <= 0.0 {
            return (Some(frame), angles);
        }
    }
    (None, angles)
}

#[test]
fn with_his_back_to_a_wall_two_and_three_guards_strike_from_his_sides() {
    // Q79 (D15): the places move from behind the thief to his sides. A still
    // thief dies as the table of design 12 says, plus the walk to the
    // places; the blows from more than 45° off his front need the grunt.
    for (count, expected) in [(2, WALL_CASE_TWO), (3, WALL_CASE_THREE)] {
        let runs: Vec<(Option<usize>, Vec<f32>)> =
            (1..=5).map(|seed| wall_fight(count, seed)).collect();
        for (dead, angles) in &runs {
            assert!(dead.is_some(), "{count}: {runs:?}");
            // Nobody stands behind him in the wall: every blow comes from
            // the front half.
            assert!(angles.iter().all(|a| *a <= 100.0), "{count}: {angles:?}");
        }
        let blows: usize = runs.iter().map(|(_, a)| a.len()).sum();
        let aside: usize = runs
            .iter()
            .map(|(_, a)| a.iter().filter(|x| **x > 45.0).count())
            .sum();
        let deaths: Vec<usize> = runs.iter().map(|(d, _)| d.unwrap()).collect();
        assert_eq!(
            (blows, aside, deaths),
            (expected.0, expected.1, expected.2.to_vec()),
            "{count} guards: {runs:?}"
        );
    }
}

/// The measured wall case with two guards: wind-ups, those from more than
/// 45° off the front, and the step (1/60 s) of death of each of the five
/// fights.
const WALL_CASE_TWO: (usize, usize, [usize; 5]) = (10, 5, [150, 153, 144, 144, 147]);
/// The same with three guards.
const WALL_CASE_THREE: (usize, usize, [usize; 5]) = (15, 10, [123, 116, 121, 121, 119]);

// ---- places a guard can walk to round the thief (review of F2) -------------

/// A box from `min` to `max`.
fn block(min: Vec3, max: Vec3) -> Aabb {
    Aabb { min, max }
}

/// The two walls of a corridor 1.0 m wide along z round a thief at the
/// origin, from 3 m north of him (-z) to `south` metres south of him; the
/// walls stand on the half-metre lattice, as the levels' do.
fn corridor_round(south: f32) -> Vec<Aabb> {
    vec![
        block(Vec3::new(-0.75, 0.0, -3.0), Vec3::new(-0.5, 3.0, south)),
        block(Vec3::new(0.5, 0.0, -3.0), Vec3::new(0.75, 3.0, south)),
    ]
}

/// The corridor of [`corridor_round`] closed 0.5 m behind the thief.
fn dead_end_round() -> Vec<Aabb> {
    let mut walls = corridor_round(0.75);
    walls.push(block(
        Vec3::new(-0.75, 0.0, 0.5),
        Vec3::new(0.75, 3.0, 0.75),
    ));
    walls
}

/// A wall along x through a thief at the origin, with a door 1.0 m wide in
/// which he stands.
fn doorway_round() -> Vec<Aabb> {
    vec![
        block(Vec3::new(-4.0, 0.0, -0.1), Vec3::new(-0.5, 3.0, 0.1)),
        block(Vec3::new(0.5, 0.0, -0.1), Vec3::new(4.0, 3.0, 0.1)),
    ]
}

/// What a crowd fight shows: the wind-ups of each guard in the order
/// given, the hits the thief took and the most attack tokens held at once.
#[derive(Debug)]
struct Crowd {
    wind_ups: Vec<usize>,
    hits: usize,
    most_tokens: usize,
}

fn winding_up(app: &App, g: Entity) -> bool {
    brain(app, g)
        .fight
        .is_some_and(|f| f.phase == FightPhase::WindUp)
}

/// A fight in the yard of a still, lit thief 2 m west of Gerald's start,
/// moved to the half-metre lattice, whose health is filled again after
/// each step of 1/60 s; with the boxes `walls` (round him) added to the
/// level and swordsmen with the ids and starts (round him) of `guards`.
/// Runs `frames` steps.
fn crowd_fight(walls: &[Aabb], guards: &[(u32, Vec3)], frames: usize) -> Crowd {
    let mut app = guard_app();
    let gerald = gerald_entity(&mut app);
    let at = feet(&app, gerald) + Vec3::new(-2.0, 0.0, 0.0);
    let p = Vec3::new((at.x * 2.0).round() / 2.0, at.y, (at.z * 2.0).round() / 2.0);
    app.world_mut().despawn(gerald);
    {
        let mut world = app.world_mut().resource_mut::<StaticWorld>();
        let mut boxes = world.collision.boxes.clone();
        boxes.extend(walls.iter().map(|w| block(p + w.min, p + w.max)));
        world.collision = crate::collision::CollisionWorld::new(boxes);
    }
    place_player(&mut app, p);
    light_up(&mut app, p);
    let fighters: Vec<Entity> = guards
        .iter()
        .map(|&(id, start)| armed_hunter(&mut app, id, p + start, p))
        .collect();
    let full = health(&app);
    let mut crowd = Crowd {
        wind_ups: vec![0; fighters.len()],
        hits: 0,
        most_tokens: 0,
    };
    for _ in 0..frames {
        let before: Vec<bool> = fighters.iter().map(|g| winding_up(&app, *g)).collect();
        run(&mut app, 1);
        for (count, (g, was)) in crowd.wind_ups.iter_mut().zip(fighters.iter().zip(before)) {
            *count += usize::from(winding_up(&app, *g) && !was);
        }
        if health(&app) < full {
            crowd.hits += 1;
            app.world_mut()
                .resource_mut::<crate::vitals::PlayerHealth>()
                .0
                .hp = full;
        }
        crowd.most_tokens = crowd
            .most_tokens
            .max(app.world().resource::<AttackTokens>().0.len());
    }
    crowd
}

#[test]
fn two_guards_in_a_corridor_strike_a_still_thief_from_the_front() {
    // The lower id comes behind his colleague: he never gets within reach;
    // the front guard strikes, and again, whether the corridor goes on
    // behind the thief or ends there.
    for (case, walls) in [
        ("open behind him", corridor_round(3.0)),
        ("dead end", dead_end_round()),
    ] {
        let crowd = crowd_fight(
            &walls,
            &[
                (2, Vec3::new(0.0, 0.0, -1.95)),
                (3, Vec3::new(0.0, 0.0, -1.3)),
            ],
            600,
        );
        assert!(crowd.hits >= 2, "{case}: {crowd:?}");
        assert_eq!(crowd.wind_ups[0], 0, "{case}: {crowd:?}");
        assert!(crowd.wind_ups[1] >= crowd.hits, "{case}: {crowd:?}");
    }
}

#[test]
fn three_guards_at_a_doorway_use_the_second_token_when_two_reach_him() {
    let crowd = crowd_fight(
        &doorway_round(),
        &[
            (2, Vec3::new(0.0, 0.0, -1.6)),
            (3, Vec3::new(0.9, 0.0, -1.6)),
            (4, Vec3::new(-0.9, 0.0, -1.6)),
        ],
        600,
    );
    assert_eq!(crowd.most_tokens, 2, "{crowd:?}");
    assert!(
        crowd.wind_ups.iter().filter(|n| **n > 0).count() >= 2,
        "{crowd:?}"
    );
}

#[test]
fn three_guards_from_one_side_in_the_open_all_strike() {
    let crowd = crowd_fight(
        &[],
        &[
            (2, Vec3::new(0.0, 0.0, -1.5)),
            (3, Vec3::new(0.7, 0.0, -1.8)),
            (4, Vec3::new(-0.7, 0.0, -1.8)),
        ],
        600,
    );
    assert!(crowd.wind_ups.iter().all(|n| *n > 0), "{crowd:?}");
    assert_eq!(crowd.most_tokens, 2, "{crowd:?}");
}

#[test]
fn a_guard_held_behind_a_colleague_does_not_stop_the_others() {
    // Single file in the open, the lowest id at the back: he comes round
    // and strikes from where he arrives, and the two who stood in front of
    // him, one of them boxed in, still strike, two blows under way at once.
    let crowd = crowd_fight(
        &[],
        &[
            (2, Vec3::new(0.0, 0.0, -2.6)),
            (3, Vec3::new(0.0, 0.0, -1.95)),
            (4, Vec3::new(0.0, 0.0, -1.3)),
        ],
        600,
    );
    assert!(crowd.wind_ups[2] >= 2, "{crowd:?}");
    assert!(crowd.wind_ups.iter().all(|n| *n > 0), "{crowd:?}");
    assert_eq!(crowd.most_tokens, 2, "{crowd:?}");
}

#[test]
fn a_guard_boxed_in_by_colleagues_strikes_from_where_he_stands() {
    // As a single file ended in the yard: guard 2 came round and strikes
    // from 1.2 m; guard 3 stands at 0.95 m between the thief and the bodies
    // of 2 and 4, so no cell round the thief is open to him.
    let player = Vec3::ZERO;
    let (out, _) = places_among(
        &[],
        player,
        &[
            (GuardId(2), Vec3::new(-1.09, 0.0, -0.51)),
            (GuardId(3), Vec3::new(-0.56, 0.0, -0.78)),
            (GuardId(4), Vec3::new(-1.06, 0.0, -1.11)),
        ],
    );
    assert!(out.iter().all(|(id, _)| id.0 == 4), "{out:?}");
    assert_eq!(out.len(), 1, "{out:?}");
}

/// The places for `fighters` round a thief at `player` in a room of 10 by
/// 10 m with the boxes `walls`, each also a box for the free line, and how
/// often the free line was asked.
fn places_among(
    walls: &[Aabb],
    player: Vec3,
    fighters: &[(GuardId, Vec3)],
) -> (Vec<(GuardId, Vec3)>, usize) {
    let room = Aabb {
        min: Vec3::new(-5.0, -0.5, -5.0),
        max: Vec3::new(5.0, 3.0, 5.0),
    };
    let nav = Nav::new(floor_nav(room, walls, 0.0));
    let occ = AabbOccluders(
        walls
            .iter()
            .map(|w| rr_core::light::Aabb::new(v3(w.min), v3(w.max)))
            .collect(),
    );
    let asked = std::cell::Cell::new(0);
    let clear = |_: GuardId, at: Vec3| {
        asked.set(asked.get() + 1);
        !occ.blocked(v3(at + Vec3::Y * 1.6), v3(player + Vec3::Y * 1.6))
    };
    let out = fight_places(Some(&nav), player, fighters, &clear);
    (out, asked.get())
}

#[test]
fn places_lie_only_where_a_guard_can_walk_round_the_thief() {
    let player = Vec3::new(0.06, 0.0, -0.04);
    let front = (GuardId(3), player + Vec3::new(0.0, 0.0, -1.0));
    let behind = (GuardId(2), player + Vec3::new(0.0, 0.0, -1.6));
    // In a corridor the cells beyond the thief lie past his body: the
    // front guard strikes from where he stands, the one behind has nowhere
    // to go.
    let (out, _) = places_among(&corridor_round(3.0), player, &[behind, front]);
    assert_eq!(out, Vec::new());
    // In the open the one behind walks round to the far side.
    let (out, _) = places_among(&[], player, &[behind, front]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].0, GuardId(2));
    let far = player + Vec3::new(0.0, 0.0, 1.0);
    assert!(out[0].1.xz().distance(far.xz()) <= 0.18, "{out:?}");
    // A guard who stands right at the stand-off, his own cell inside it,
    // still walks out and round: here to the side away from the first.
    let east = (GuardId(2), player + Vec3::new(1.0, 0.0, 0.0));
    let close = (GuardId(3), player + Vec3::new(0.0, 0.0, -0.97));
    let (out, _) = places_among(&[], player, &[east, close]);
    assert_eq!(out.len(), 1, "{out:?}");
    let west = player + Vec3::new(-1.0, 0.0, 0.0);
    assert!(out[0].1.xz().distance(west.xz()) <= 0.18, "{out:?}");
    // A guard who walked in to 0.6 m before his fight began steps straight
    // out and round to the side that the wall behind the thief leaves.
    let wall = [block(Vec3::new(-3.0, 0.0, 0.3), Vec3::new(3.0, 3.0, 0.8))];
    let first = (GuardId(2), Vec3::new(-0.16, 0.0, -0.99));
    let inside = (GuardId(3), Vec3::new(0.25, 0.0, -0.55));
    let (out, _) = places_among(&wall, Vec3::ZERO, &[first, inside]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].0, GuardId(3));
    assert!(out[0].1.x >= 0.9 && out[0].1.z.abs() <= 0.3, "{out:?}");
    // Standing 0.98 m off, his own cell already keeps the stand-off; he
    // walks round from it.
    let near = (GuardId(3), player + Vec3::new(0.0, 0.0, -0.98));
    let (out, _) = places_among(&[], player, &[east, near]);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].1.xz().distance(west.xz()) <= 0.18, "{out:?}");
    // Pressed against the edge of the grid, his step out ends off it and
    // no cell round the thief is open to him.
    let edge = Vec3::new(0.0, 0.0, -4.6);
    let (out, _) = places_among(
        &[],
        edge,
        &[
            (GuardId(2), edge + Vec3::new(1.0, 0.0, 0.0)),
            (GuardId(3), edge + Vec3::new(0.0, 0.0, -0.3)),
        ],
    );
    assert_eq!(out, Vec::new());
    // On a floor with no free cell nobody gets a place.
    let filled = [block(Vec3::new(-6.0, 0.0, -6.0), Vec3::new(6.0, 3.0, 6.0))];
    let (out, _) = places_among(&filled, player, &[behind, front]);
    assert_eq!(out, Vec::new());
    // A thief above every reach gives no place on a grid.
    let high = player + Vec3::new(0.0, 1.7, 0.0);
    let (out, _) = places_among(&[], high, &[behind, front]);
    assert_eq!(out, Vec::new());
}

#[test]
fn the_free_line_is_asked_only_until_a_place_is_found() {
    let player = Vec3::new(0.06, 0.0, -0.04);
    let (out, asked) = places_among(
        &[],
        player,
        &[
            (GuardId(2), player + Vec3::new(0.0, 0.0, -1.0)),
            (GuardId(3), player + Vec3::new(0.0, 0.0, -1.6)),
        ],
    );
    assert_eq!(out.len(), 1, "{out:?}");
    // Once for the guard in reach, once for the first cell of the other.
    assert_eq!(asked, 2);
}

#[test]
fn whenever_a_guard_reaches_the_thief_one_who_reaches_him_has_no_place() {
    // The reason no guard waits for ever: a guard in reach without a place
    // is ready after his pause, as a lone guard is.
    let layouts = [
        Vec::new(),
        corridor_round(3.0),
        dead_end_round(),
        doorway_round(),
        vec![block(Vec3::new(-3.0, 0.0, 0.3), Vec3::new(3.0, 3.0, 0.55))],
    ];
    let spots = [
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, 0.0, -1.6),
        Vec3::new(0.7, 0.0, -0.8),
        Vec3::new(-0.7, 0.0, -0.8),
        Vec3::new(1.1, 0.0, 0.0),
    ];
    let orders: [[u32; 3]; 6] = [
        [1, 2, 3],
        [1, 3, 2],
        [2, 1, 3],
        [2, 3, 1],
        [3, 1, 2],
        [3, 2, 1],
    ];
    let mut checked = 0;
    for walls in &layouts {
        let room = Aabb {
            min: Vec3::new(-5.0, -0.5, -5.0),
            max: Vec3::new(5.0, 3.0, 5.0),
        };
        let grid = floor_nav(room, walls, 0.0);
        for player in [Vec3::ZERO, Vec3::new(0.06, 0.0, -0.04)] {
            let free: Vec<Vec3> = spots
                .iter()
                .map(|s| player + *s)
                .filter(|at| grid.walkable_at(*at))
                .collect();
            for set in free.windows(3).chain(free.windows(2)) {
                for order in &orders {
                    let fighters: Vec<(GuardId, Vec3)> = set
                        .iter()
                        .zip(order.iter().filter(|id| **id <= 3))
                        .map(|(at, id)| (GuardId(*id), *at))
                        .collect();
                    let (out, _) = places_among(walls, player, &fighters);
                    let striking: Vec<GuardId> = fighters
                        .iter()
                        .filter(|(_, at)| at.xz().distance(player.xz()) <= 1.25)
                        .map(|(id, _)| *id)
                        .collect();
                    if striking.is_empty() {
                        continue;
                    }
                    checked += 1;
                    assert!(
                        striking.iter().any(|id| out.iter().all(|(o, _)| o != id)),
                        "{walls:?} {player} {fighters:?} {out:?}"
                    );
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
}
