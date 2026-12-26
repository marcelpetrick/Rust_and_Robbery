// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::arrows::{STANDARD_HEIGHT, guard_spheres, segment_sphere};
use crate::guards::Carried;
use crate::guards::model::body::segment;
use crate::stealth::BurningArrows;
use crate::testing::{game_app, run};
use rr_core::ai::AwarenessState;

/// An arrow of `kind` flying from `at` with `vel` at full draw.
fn loose(app: &mut App, kind: ArrowKind, at: Vec3, vel: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            Arrow {
                vel,
                kind,
                stuck: false,
                age: 0.0,
                power: FULL_DRAW,
            },
            Transform::from_translation(at),
        ))
        .id()
}

/// A stuck broadhead at `at`, as one that landed there.
fn stick(app: &mut App, at: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            Arrow {
                vel: Vec3::NEG_Z,
                kind: ArrowKind::Broadhead,
                stuck: true,
                age: 0.0,
                power: FULL_DRAW,
            },
            Transform::from_translation(at),
        ))
        .id()
}

fn gerald(app: &mut App) -> (Entity, Vec3) {
    app.world_mut()
        .query::<(Entity, &GuardBrain, &Transform)>()
        .iter(app.world())
        .map(|(e, _, t)| (e, t.translation))
        .next()
        .unwrap()
}

/// Looses an arrow of `kind` from 0.6 m east of Gerald, `height` above
/// his feet and `aside` north of his middle, straight west, and lets it
/// land.
fn shoot_gerald(app: &mut App, kind: ArrowKind, height: f32, aside: f32) -> (Entity, Entity) {
    let (g, at) = gerald(app);
    let aim = at + Vec3::new(0.6, height, aside);
    let arrow = loose(app, kind, aim, Vec3::NEG_X * 30.0);
    run(app, 4);
    (g, arrow)
}

fn pose(app: &mut App, g: Entity) -> GuardPose {
    app.world_mut()
        .run_system_once(move |f: GuardFrames| f.pose(g))
        .unwrap()
        .expect("a guard with a drawn body")
}

/// How far the tip of `held` lies outside the box of the drawn part it
/// follows, in the frame of that part (0 inside), and which part.
fn outside_its_part(look: &Look, held: &HeldBy) -> (Segment, f32) {
    let seg = part_of(look, held.place, held.dir);
    let rest = pivot(look, seg.limb()) + seg.joint().map_or(Vec3::ZERO, |j| j.rest(look));
    let tip = held.place + held.dir * TIP_REACH - rest;
    let points: Vec<Vec3> = segment(look, seg)
        .pieces
        .iter()
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .collect();
    let lo = points.iter().copied().reduce(Vec3::min).unwrap();
    let hi = points.iter().copied().reduce(Vec3::max).unwrap();
    (seg, (lo - tip).max(tip - hi).max(Vec3::ZERO).length())
}

/// Shoots a fan of arrows at the hit spheres of guard `g` as he stands or
/// lies now, from eight sides, across the whole of each sphere, and seats
/// each in him. Returns how many met him and those whose tip lies more
/// than 1 cm outside the drawn part it follows.
fn fan(app: &mut App, g: Entity, lying: bool) -> (usize, Vec<(Segment, f32)>) {
    let p = pose(app, g);
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    let height = app
        .world()
        .get::<GuardInfo>(g)
        .map_or(STANDARD_HEIGHT, |i| i.body.height);
    let (mut met, mut out) = (0, Vec::new());
    for (_, c, r) in guard_spheres(g, feet, height, lying) {
        for k in 0..8 {
            let turn = k as f32 * std::f32::consts::FRAC_PI_4;
            let dir = Vec3::new(turn.cos(), -0.15, turn.sin()).normalize();
            let side = Vec3::new(-turn.sin(), 0.0, turn.cos());
            for b in [-0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9] {
                for v in [-0.6, 0.0, 0.6] {
                    let from = c - dir * 3.0 + side * b * r + Vec3::Y * v * r;
                    let Some(t) = segment_sphere(from, from + dir * 6.0, c, r) else {
                        continue;
                    };
                    met += 1;
                    let held = p.seat(g, from + dir * 6.0 * t, dir);
                    let drawn = p.place(&held).rotation * Vec3::NEG_Z;
                    assert!(drawn.dot(dir) > 0.999, "it points along its flight");
                    let (seg, off) = outside_its_part(&p.look, &held);
                    if off > 0.01 {
                        out.push((seg, off));
                    }
                }
            }
        }
    }
    (met, out)
}

#[test]
fn an_arrow_in_a_guard_sits_in_the_part_it_follows() {
    let mut app = game_app();
    run(&mut app, 2);
    let (g, _) = gerald(&mut app);
    let (met, out) = fan(&mut app, g, false);
    assert!(met > 200, "{met}");
    assert_eq!(out, Vec::new(), "standing: {} of {met} outside", out.len());
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Dead;
    run(&mut app, 90);
    let slump = app
        .world_mut()
        .query::<&GuardBody>()
        .single(app.world())
        .unwrap()
        .slump;
    assert!(slump > 0.999, "{slump}");
    let (met, out) = fan(&mut app, g, true);
    assert!(met > 100, "{met}");
    assert_eq!(out, Vec::new(), "lying: {} of {met} outside", out.len());
}

#[test]
fn every_axis_lies_in_its_drawn_part_and_no_two_meet() {
    use crate::viewmodel::shapes::{HEAD_LENGTH, SHAFT_FRONT};
    let look = crate::guards::model::GERALD;
    for (seg, a, b) in cores(&look) {
        for end in [a, b] {
            let held = HeldBy {
                guard: Entity::PLACEHOLDER,
                place: end - Vec3::NEG_Z * TIP_REACH,
                dir: Vec3::NEG_Z,
            };
            assert_eq!(
                outside_its_part(&look, &held),
                (seg, 0.0),
                "{seg:?} at {end}"
            );
        }
    }
    let all = cores(&look);
    for (i, (s, a, b)) in all.iter().enumerate() {
        for (t, c, d) in &all[i + 1..] {
            let (p, q) = nearest_between(*a, *b, *c, *d);
            assert!(p.distance(q) >= 2.0 * CORE_GAP - 1e-4, "{s:?} meets {t:?}");
        }
    }
    // The tip reach is the drawn arrow's.
    assert!((TIP_REACH - (HEAD_LENGTH - SHAFT_FRONT)).abs() < 1e-6);
}

#[test]
fn the_nearest_points_of_two_segments() {
    let (p, q) = nearest_between(
        Vec3::ZERO,
        Vec3::X * 2.0,
        Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(1.0, 1.0, 1.0),
    );
    assert!(p.abs_diff_eq(Vec3::X, 1e-6) && q.abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-6));
    // Parallel, overlapping: any pair one apart.
    let (p, q) = nearest_between(
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(0.5, 1.0, 0.0),
        Vec3::new(3.0, 1.0, 0.0),
    );
    assert!((p.distance(q) - 1.0).abs() < 1e-6);
    // Past the ends.
    let (p, q) = nearest_between(
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(3.0, 0.0, 0.0),
        Vec3::new(4.0, 2.0, 0.0),
    );
    assert!(p.abs_diff_eq(Vec3::X, 1e-6) && q.abs_diff_eq(Vec3::new(3.0, 0.0, 0.0), 1e-6));
    // A point.
    assert_eq!(nearest_on(Vec3::ONE, Vec3::ONE, Vec3::ZERO), Vec3::ONE);
    let (p, q) = nearest_between(Vec3::ZERO, Vec3::ZERO, Vec3::Y, Vec3::Y);
    assert_eq!((p, q), (Vec3::ZERO, Vec3::Y));
}

/// The arrow held by guard `g`, if one is.
fn held(app: &App, arrow: Entity) -> Option<HeldBy> {
    app.world().get::<HeldBy>(arrow).copied()
}

/// Checks that `arrow` is drawn where guard `g`'s pose holds it and that
/// its tip lies in the part it follows; returns where it is.
fn drawn_in_him(app: &mut App, g: Entity, arrow: Entity) -> Vec3 {
    let h = held(app, arrow).expect("held");
    assert_eq!(h.guard, g);
    let p = pose(app, g);
    let want = p.place(&h);
    let got = *app.world().get::<Transform>(arrow).unwrap();
    assert!(
        got.translation.abs_diff_eq(want.translation, 1e-4),
        "{got:?} {want:?}"
    );
    assert!(got.rotation.abs_diff_eq(want.rotation, 1e-4));
    let (seg, off) = outside_its_part(&p.look, &h);
    assert!(off <= 0.01, "{seg:?} {off}");
    got.translation
}

#[test]
fn an_arrow_in_a_guard_falls_with_him() {
    // In the head: a head hit kills, and the arrow goes down with him.
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    assert_eq!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Dead
    );
    let up = drawn_in_him(&mut app, g, arrow);
    assert!(up.y > 1.3, "{up}");
    run(&mut app, 120);
    let down = drawn_in_him(&mut app, g, arrow);
    let feet = gerald(&mut app).1;
    assert!(down.y - feet.y < 0.6, "it lies with him: {down}");
    assert_eq!(
        part_of(
            &pose(&mut app, g).look,
            held(&app, arrow).unwrap().place,
            held(&app, arrow).unwrap().dir
        ),
        Segment::Head
    );
}

#[test]
fn an_arrow_in_a_walking_guard_moves_with_him() {
    // In the body, a hand north of his middle: he is wounded, turns and goes
    // looking; the arrow walks and turns with him and never leaves him.
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.15, 0.12);
    assert_ne!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Dead
    );
    let start = gerald(&mut app).1;
    let turn0 = app.world().get::<Transform>(g).unwrap().rotation;
    let mut turned = 0.0_f32;
    drawn_in_him(&mut app, g, arrow);
    for frame in 0..240 {
        // He is moved on as well, so that he surely walks and turns.
        let mut t = app.world_mut().get_mut::<Transform>(g).unwrap();
        t.translation += Vec3::new(0.01, 0.0, 0.005);
        t.rotate_y(0.01);
        turned = turned.max(t.rotation.angle_between(turn0));
        run(&mut app, 1);
        if frame % 20 == 0 {
            drawn_in_him(&mut app, g, arrow);
        }
    }
    run(&mut app, 1);
    let at = drawn_in_him(&mut app, g, arrow);
    let feet = gerald(&mut app).1;
    assert!(feet.distance(start) > 2.0, "he walked: {feet} from {start}");
    assert!(turned > 1.0, "he turned: {turned}");
    let along = app.world().get::<Transform>(arrow).unwrap().rotation * Vec3::NEG_Z;
    let tip = at + along * TIP_REACH;
    assert!(
        tip.with_y(0.0).distance(feet.with_y(0.0)) < 0.25,
        "it is in him: {tip} {feet}"
    );
}

#[test]
fn an_arrow_in_a_carried_body_goes_with_it_and_stays_when_it_is_put_down() {
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    run(&mut app, 120);
    app.world_mut().entity_mut(g).insert(Carried);
    run(&mut app, 30);
    let on_shoulder = drawn_in_him(&mut app, g, arrow);
    let player = app
        .world()
        .resource::<crate::player::PlayerState>()
        .position();
    let root = app.world().get::<Transform>(g).unwrap().translation;
    assert!(
        root.distance(player) < 1.2,
        "he is on the thief's shoulder: {root} {player}"
    );
    // The arrow is in his head, as far from his root as his height.
    assert!(on_shoulder.distance(root) < 1.9, "{on_shoulder} {root}");
    app.world_mut().entity_mut(g).remove::<Carried>();
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = player + Vec3::X;
    run(&mut app, 30);
    let put_down = drawn_in_him(&mut app, g, arrow);
    assert!(put_down.distance(player + Vec3::X) < 2.0);
}

#[test]
fn an_arrow_goes_with_its_guard_and_only_with_him() {
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    let wall = stick(&mut app, Vec3::new(0.0, 1.0, 0.0));
    run(&mut app, 2);
    assert!(held(&app, arrow).is_some());
    app.world_mut().despawn(g);
    run(&mut app, 2);
    assert!(app.world().get_entity(arrow).is_err(), "his arrow");
    assert!(
        app.world().get_entity(wall).is_ok(),
        "the arrow in the world"
    );
}

#[test]
fn a_fire_arrow_that_hits_a_guard_is_used_up() {
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Fire, 1.15, 0.0);
    assert_ne!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Routine
    );
    assert!(app.world().get_entity(arrow).is_err());
    run(&mut app, 2);
    assert_eq!(
        app.world().resource::<BurningArrows>().0.len(),
        0,
        "no light goes with him"
    );
    assert_eq!(
        app.world_mut().query::<&HeldBy>().iter(app.world()).count(),
        0
    );
}

fn arrows(app: &mut App) -> usize {
    app.world_mut().query::<&Arrow>().iter(app.world()).count()
}

#[test]
fn the_sixty_first_arrow_removes_the_oldest() {
    let mut app = game_app();
    run(&mut app, 2);
    let mut stuck = Vec::new();
    for i in 0..61 {
        stuck.push(stick(&mut app, Vec3::new(i as f32 * 0.1, 1.0, 0.0)));
        run(&mut app, 1);
    }
    run(&mut app, 2);
    assert_eq!(arrows(&mut app), MAX_STUCK_ARROWS);
    assert!(app.world().get_entity(stuck[0]).is_err(), "the oldest");
    assert!(app.world().get_entity(stuck[1]).is_ok(), "the next");
    assert!(app.world().get_entity(stuck[60]).is_ok(), "the newest");
    let orders: Vec<u64> = stuck[1..]
        .iter()
        .map(|e| app.world().get::<Rested>(*e).unwrap().0)
        .collect();
    assert_eq!(orders, (1..61).collect::<Vec<u64>>());
}

#[test]
fn sixty_stuck_arrows_stay_within_their_limits() {
    let mut app = game_app();
    run(&mut app, 2);
    let none = crate::savegame::capture(app.world_mut())
        .to_json()
        .unwrap()
        .len();
    let (g, _) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    for i in 0..70 {
        if i % 10 == 0 {
            shoot_gerald(&mut app, ArrowKind::Broadhead, 0.25, 0.0);
        } else {
            stick(
                &mut app,
                Vec3::new(-1234.567 + i as f32 * 0.1, 1.234_567, -987.654_3),
            );
        }
    }
    run(&mut app, 3);
    assert_eq!(arrows(&mut app), MAX_STUCK_ARROWS);
    let save = crate::savegame::capture(app.world_mut());
    assert_eq!(save.world.stuck_arrows.len(), MAX_STUCK_ARROWS);
    assert!(save.world.stuck_arrows.iter().any(|a| a.holder == ArrowHolder::Guard(app.world().get::<GuardBrain>(g).unwrap().0.id)));
    let sixty = save.to_json().unwrap().len();
    assert!(sixty - none <= 20 * 1024, "{} bytes more", sixty - none);
}

#[test]
fn a_new_mission_and_a_restart_clear_the_arrows_that_stay() {
    // A mission change clears every arrow, those in guards too, and starts
    // the count of arrows at rest again; so does a restart, which applies
    // the snapshot of the start.
    let mut app = game_app();
    run(&mut app, 2);
    let start = crate::savegame::capture(app.world_mut());
    shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    stick(&mut app, Vec3::new(0.0, 1.0, 0.0));
    run(&mut app, 2);
    assert_eq!(arrows(&mut app), 2);
    assert_eq!(app.world().resource::<RestCount>().0, 2);
    crate::savegame::apply(app.world_mut(), &start);
    run(&mut app, 2);
    assert_eq!(arrows(&mut app), 0, "a restart");
    assert_eq!(app.world().resource::<RestCount>().0, 0);
    shoot_gerald(&mut app, ArrowKind::Broadhead, 1.65, 0.0);
    run(&mut app, 2);
    assert_eq!(arrows(&mut app), 1);
    crate::flow::start_mission(app.world_mut(), rr_core::campaign::MissionId::Mansion);
    run(&mut app, 2);
    assert_eq!(arrows(&mut app), 0, "a new mission");
    assert_eq!(app.world().resource::<RestCount>().0, 0);
}
