// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::blueprint::practice_yard;
use crate::text::tests::assert_font_safe;
use bevy::time::TimeUpdateStrategy;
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
        .insert_resource(Nav(build_nav(yard, &room)))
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
    app.world_mut().resource_mut::<Nav>().0 = build_nav(yard, &opened);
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
        .insert_resource(Nav(build_nav(bounds, &[])))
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
    app.world_mut().resource_mut::<Nav>().0.rebuild(&[door]);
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
    for l in CAUGHT_LINES {
        assert_font_safe(l);
    }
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
    assert_eq!(app.world().resource::<Nav>().0.width(), 160);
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
fn being_seen_up_close_leads_to_a_catch_and_damage() {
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
    let mut caught = false;
    for _ in 0..300 {
        app.world_mut().insert_resource(PlayerExposure {
            illumination: 1.0,
            visibility: 1.0,
            level: 4,
        });
        run(&mut app, 1);
        let health = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
        if health < 100.0 {
            caught = true;
            break;
        }
        if brain(&app, g).state == AwarenessState::Alerted {
            alarms += 1;
        }
    }
    assert!(alarms > 0, "was alerted first");
    assert!(caught, "state {:?}", brain(&app, g).state);
    assert!((app.world().resource::<CatchCooldown>().0 - CATCH_COOLDOWN).abs() < 0.05);
    let bark = app.world().resource::<Subtitles>().bark_text().unwrap();
    assert_eq!(bark, format!("Gerald: {}", CAUGHT_LINES[0]));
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
    // Resume: the world goes on and Gerald catches the player.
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
    let grid = &world.resource::<Nav>().0;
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
    let grid = &app.world().resource::<Nav>().0;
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
            app.insert_resource(Nav(nav));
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
    for x in [1.0, 1.05, 2.0, 2.5, 3.0] {
        extend_trail(&open, &mut trail, p(x));
    }
    assert_eq!(trail, [p(1.0), p(2.0), p(2.5), p(3.0)]);
    // Free feet or no trail: nothing to retrace.
    let boxes = [door];
    assert_eq!(way_back(&shut, &boxes, &trail, p(1.0)), None);
    assert_eq!(way_back(&shut, &boxes, &VecDeque::new(), p(3.05)), None);
    // In the closed doorway: back along the trail to its newest free point
    // (2.5 lies in the door's band, widened by the guard's radius).
    assert!(!shut.walkable_at(p(2.5)));
    assert_eq!(
        way_back(&shut, &boxes, &trail, p(3.05)),
        Some(vec![p(3.0), p(2.5), p(2.0)])
    );
    // No free point left on the trail: he stands.
    let walled = build_nav(yard, &[yard]);
    assert_eq!(way_back(&walled, &boxes, &trail, p(3.05)), Some(Vec::new()));
    // Past the leaf when it shut: the trail lies behind the door, so he
    // steps on to the nearest free cell on his own side instead.
    let mut passed = trail.clone();
    passed.push_back(p(3.2));
    let beyond = Vec3::new(3.25, 0.0, 1.125);
    assert_eq!(
        way_back(&shut, &boxes, &passed, beyond),
        Some(vec![Vec3::new(3.625, 0.0, 1.125)])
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
        .insert_resource(Nav(grid))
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
        .insert_resource(Nav(grid))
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
    assert!(app.world_mut().resource_mut::<Nav>().0.rebuild(&[far]));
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
            .0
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
    let grid = &app.world().resource::<Nav>().0;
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

/// Catches made in 120 frames by Gerald, chasing a lit player one metre
/// away, while the mission is in `phase`.
fn catches_in(phase: Phase) -> usize {
    #[derive(Resource, Default)]
    struct Catches(usize);
    let mut app = guard_app();
    app.init_resource::<Catches>().add_systems(
        Update,
        |mut events: MessageReader<GuardEvent>, mut n: ResMut<Catches>| {
            n.0 += events
                .read()
                .filter(|e| matches!(e, GuardEvent::Caught(_)))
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
    app.world().resource::<Catches>().0
}

#[test]
fn a_player_out_of_play_is_never_caught() {
    assert!(catches_in(Phase::Playing) > 0);
    assert_eq!(catches_in(Phase::Dead), 0);
    assert_eq!(catches_in(Phase::Complete), 0);
}

#[test]
fn a_catch_by_a_guard_who_is_gone_hurts_without_a_line() {
    let mut app = guard_app();
    run(&mut app, 1);
    let gone = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(gone);
    app.world_mut().write_message(GuardEvent::Caught(gone));
    run(&mut app, 5);
    let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    assert!((hp - (100.0 - CATCH_DAMAGE)).abs() < 1e-4, "{hp}");
    assert_eq!(app.world().resource::<Subtitles>().bark_text(), None);
    assert_eq!(app.world().resource::<CaughtLineIndex>().0, 0);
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
