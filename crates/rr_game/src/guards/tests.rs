// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::blueprint::practice_yard;
use crate::text::tests::assert_font_safe;
use bevy::time::TimeUpdateStrategy;
use rr_core::light::{AabbOccluders, NoOcclusion};
use rr_core::stealth::NoiseKind;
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
