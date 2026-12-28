// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::arrows::{STANDARD_HEIGHT, guard_spheres, segment_sphere};
use crate::guards::Carried;
use crate::guards::model::body::segment;
use crate::guards::model::rig::GuardJoint;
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

/// Turns Gerald to face -Z, so that an arrow from the east meets his right
/// side and stays in him when he falls on his back (Q86).
fn right_side_east(app: &mut App) {
    let (g, _) = gerald(app);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.facing =
        rr_core::math::V3::new(0.0, 0.0, -1.0);
    app.world_mut().get_mut::<Transform>(g).unwrap().rotation = Quat::IDENTITY;
    run(app, 1);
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

/// The frame in the world of the pivot or joint that the meshes of part
/// `seg` of guard `g` hang from, as transform propagation left it.
pub(super) fn part_frame(app: &App, g: Entity, seg: Segment) -> Affine3A {
    let world = app.world();
    let kids = |e: Entity| {
        world
            .get::<Children>(e)
            .into_iter()
            .flat_map(bevy::ecs::relationship::RelationshipTarget::iter)
    };
    let body = kids(g)
        .find(|c| world.get::<GuardBody>(*c).is_some())
        .expect("his body");
    let pivot = kids(body)
        .find(|c| {
            world
                .get::<LimbPivot>(*c)
                .is_some_and(|p| p.limb == seg.limb())
        })
        .expect("the pivot");
    let holder = match seg.joint() {
        None => pivot,
        Some(j) => kids(pivot)
            .find(|c| world.get::<GuardJoint>(*c).is_some_and(|k| k.joint == j))
            .expect("the joint"),
    };
    world.get::<GlobalTransform>(holder).unwrap().affine()
}

/// Every point of the drawn parts of guard `g` in the world, by part: the
/// mesh points of each part placed by [`part_frame`].
pub(super) fn drawn_parts(app: &App, g: Entity) -> Vec<(Segment, Vec<Vec3>)> {
    let look = app.world().get::<GuardInfo>(g).unwrap().look();
    Segment::ALL
        .into_iter()
        .map(|seg| {
            let frame = part_frame(app, g, seg);
            let points = segment(&look, seg)
                .pieces
                .iter()
                .flat_map(|(_, d)| {
                    d.positions
                        .iter()
                        .map(|q| frame.transform_point3(Vec3::from_array(*q)))
                })
                .collect();
            (seg, points)
        })
        .collect()
}

/// How far `p` (in the world) lies outside the box of part `seg` of guard
/// `g` as it is drawn, in the frame its meshes hang from (0 inside).
fn outside_drawn(app: &App, g: Entity, seg: Segment, p: Vec3) -> f32 {
    let look = app.world().get::<GuardInfo>(g).unwrap().look();
    let local = part_frame(app, g, seg).inverse().transform_point3(p);
    let points: Vec<Vec3> = segment(&look, seg)
        .pieces
        .iter()
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .collect();
    let lo = points.iter().copied().reduce(Vec3::min).unwrap();
    let hi = points.iter().copied().reduce(Vec3::max).unwrap();
    (lo - local).max(local - hi).max(Vec3::ZERO).length()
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
    // In the head, from his right: a head hit kills, and the arrow goes
    // down with him.
    let mut app = game_app();
    right_side_east(&mut app);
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
    // Two more arrows sit in his right arm, in the upper arm near the elbow
    // and in the forearm near the wrist: he draws his sword with that arm
    // and holds it ready, and each tip stays in its part as it is drawn,
    // read from the part's meshes and their propagated transform. His left
    // arm, which holds no weapon, swings as he walks.
    let mut app = game_app();
    let (g, arrow) = shoot_gerald(&mut app, ArrowKind::Broadhead, 1.15, 0.12);
    assert_ne!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Dead
    );
    let right = crate::guards::model::Side::Right;
    let arm = Segment::UpperArm(right);
    let look = pose(&mut app, g).look;
    let in_arm: Vec<(Segment, Entity)> = [arm, Segment::Forearm(right)]
        .into_iter()
        .map(|seg| {
            let (_, top, end) = cores(&look).into_iter().find(|(s, ..)| *s == seg).unwrap();
            let tip = top.lerp(end, 0.85);
            let e = stick(&mut app, Vec3::ZERO);
            app.world_mut().entity_mut(e).insert(HeldBy {
                guard: g,
                place: tip - Vec3::NEG_X * TIP_REACH,
                dir: Vec3::NEG_X,
            });
            (seg, e)
        })
        .collect();
    let tip_of = |app: &App, e: Entity| {
        let t = app.world().get::<Transform>(e).unwrap();
        t.translation + t.rotation * Vec3::NEG_Z * TIP_REACH
    };
    let swing = |app: &App| {
        let body = part_frame(app, g, Segment::Hips);
        let upper = part_frame(app, g, Segment::UpperArm(crate::guards::model::Side::Left));
        let (_, b, _) = body.to_scale_rotation_translation();
        let (_, u, _) = upper.to_scale_rotation_translation();
        b.angle_between(u)
    };
    let (mut least, mut most) = (f32::INFINITY, 0.0_f32);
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
        for (seg, e) in &in_arm {
            let off = outside_drawn(&app, g, *seg, tip_of(&app, *e));
            assert!(off <= 0.01, "frame {frame}: {off} outside his {seg:?}");
        }
        least = least.min(swing(&app));
        most = most.max(swing(&app));
    }
    assert!(most - least > 0.3, "his left arm swung: {least} to {most}");
    run(&mut app, 1);
    let at = drawn_in_him(&mut app, g, arrow);
    let feet = gerald(&mut app).1;
    assert!(feet.distance(start) > 2.0, "he walked: {feet} from {start}");
    assert!(turned > 1.0, "he turned: {turned}");
    let along = app.world().get::<Transform>(arrow).unwrap().rotation * Vec3::NEG_Z;
    let tip = at + along * TIP_REACH;
    // It sits in his left upper arm, beside his middle: he stands square
    // with his sword drawn, so the arm hangs a hand off his centre.
    let h = held(&app, arrow).unwrap();
    let part = part_of(&look, h.place, h.dir);
    assert!(
        tip.with_y(0.0).distance(feet.with_y(0.0)) < 0.3,
        "it is in him: {tip} {feet}, in his {part:?}"
    );
}

#[test]
fn an_arrow_in_a_carried_body_goes_with_it_and_stays_when_it_is_put_down() {
    let mut app = game_app();
    right_side_east(&mut app);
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
    // Put down: in that very frame the arrow is drawn in him where he lies
    // (review of B3b, #4), and so it stays.
    crate::testing::command(&mut app, crate::player::GameCommand::Interact);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(g).is_none(), "put down");
    let root = app.world().get::<Transform>(g).unwrap().translation;
    let put_down = drawn_in_him(&mut app, g, arrow);
    assert!(put_down.distance(root) < 1.9, "{put_down} {root}");
    run(&mut app, 30);
    drawn_in_him(&mut app, g, arrow);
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

#[test]
fn records_list_an_arrow_without_a_number_last_and_skip_a_holder_that_is_no_guard() {
    // An arrow that has no number yet came to rest last: it is the newest
    // (review of B3b, #6). An arrow held by a body that is no guard is not
    // saved.
    let mut app = game_app();
    run(&mut app, 2);
    let (fresh, old, stray) = (
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(3.0, 1.0, 0.0),
    );
    stick(&mut app, fresh);
    let e = stick(&mut app, old);
    app.world_mut().entity_mut(e).insert(Rested(7));
    let nobody = app.world_mut().spawn_empty().id();
    let e = stick(&mut app, stray);
    app.world_mut().entity_mut(e).insert((
        Rested(3),
        HeldBy {
            guard: nobody,
            place: stray,
            dir: Vec3::NEG_Z,
        },
    ));
    let saved: Vec<Vec3> = records(app.world_mut())
        .iter()
        .map(|r| vec3(r.pos))
        .collect();
    assert_eq!(saved, vec![old, fresh]);
}

#[test]
fn a_record_held_by_a_guard_not_in_this_level_is_left_out() {
    let mut app = game_app();
    run(&mut app, 2);
    let record =
        |holder| StuckArrow::new(ArrowKind::Broadhead, v3(Vec3::Y), v3(Vec3::NEG_Z), holder);
    let saved = [
        record(ArrowHolder::Guard(rr_core::ai::GuardId(9_999))),
        record(ArrowHolder::World),
    ];
    restore(app.world_mut(), &saved, ());
    let found: Vec<(u64, Vec3)> = app
        .world_mut()
        .query::<(&Rested, &Transform)>()
        .iter(app.world())
        .map(|(r, t)| (r.0, t.translation))
        .collect();
    assert_eq!(found, vec![(0, Vec3::Y)]);
    assert_eq!(app.world().resource::<RestCount>().0, 1);
}

#[test]
fn an_arrow_straight_down_in_a_leaf_goes_out_the_nearest_way_from_its_middle() {
    // B6: seen from above it points nowhere, so it leaves the leaf the way
    // from the leaf's middle to it; from the very middle, towards +X.
    let world = StaticWorld {
        collision: crate::collision::CollisionWorld {
            boxes: vec![Aabb {
                min: Vec3::new(-5.0, -1.0, -5.0),
                max: Vec3::new(5.0, 0.0, 5.0),
            }],
        },
        stuff: vec![crate::level::blueprint::Stuff::Wood],
        ..StaticWorld::default()
    };
    let leaf = Aabb {
        min: Vec3::new(0.0, 0.5, 0.0),
        max: Vec3::new(1.0, 1.5, 0.1),
    };
    let down = |x: f32| off_leaf(&world, &leaf, Vec3::new(x, 1.0, 0.05), Vec3::NEG_Y);
    let (west, middle) = (down(0.2).unwrap(), down(0.5).unwrap());
    assert!(
        west.abs_diff_eq(Vec3::new(-DROP_OUT, 0.0, 0.05), 1e-5),
        "{west}"
    );
    assert!(
        middle.abs_diff_eq(Vec3::new(1.0 + DROP_OUT, 0.0, 0.05), 1e-5),
        "{middle}"
    );
}

#[test]
fn an_arrow_with_nowhere_to_lie_is_removed() {
    let mut app = game_app();
    run(&mut app, 2);
    let arrow = stick(&mut app, Vec3::Y);
    app.world_mut()
        .run_system_once(
            move |mut c: Commands, mut q: Query<&mut Transform, With<Arrow>>| {
                let mut t = q.get_mut(arrow).unwrap();
                drop_off(&mut c, arrow, &mut t, None);
            },
        )
        .unwrap();
    assert!(app.world().get_entity(arrow).is_err());
}
