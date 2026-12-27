// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::arrows::stay::tests::drawn_parts;
use crate::arrows::{Arrow, FULL_DRAW, guard_spheres};
use crate::falls::Impact;
use crate::guards::{Carried, GuardBody, GuardBrain, GuardInfo, yaw_towards};
use crate::level::StaticWorld;
use crate::player::GameCommand;
use crate::sfx::{Sfx, SoundId};
use crate::stealth::Noise;
use crate::testing::{command, game_app, run};
use crate::viewmodel::shapes::{ARROW_HALF, SHAFT_FRONT};
use rr_core::ai::AwarenessState;
use rr_core::inventory::ArrowKind;
use rr_core::math::V3;
use rr_core::stealth::NoiseKind;

// ---- the rule, on boxes made by hand ----

fn arrow_at(at: Vec3, dir: Vec3) -> Transform {
    Transform::from_translation(at).with_rotation(crate::arrows::arrow_rotation(dir))
}

#[test]
fn the_nock_and_the_end_of_the_shaft_count_and_the_head_does_not() {
    // Level, 0.5 m up: above.
    assert!(!below_floor(&arrow_at(Vec3::Y * 0.5, Vec3::X), 0.0));
    // Pointing up, 0.3 m up: its nock is 0.08 m under the floor.
    assert!(below_floor(&arrow_at(Vec3::Y * 0.3, Vec3::Y), 0.0));
    // Pointing down, 0.3 m up: the end of its shaft is 0.03 m under it.
    assert!(below_floor(&arrow_at(Vec3::Y * 0.3, Vec3::NEG_Y), 0.0));
    // Pointing down, 0.34 m up: only its head is under the floor.
    assert!(!below_floor(&arrow_at(Vec3::Y * 0.34, Vec3::NEG_Y), 0.0));
    // Its nock right on the floor: not under it.
    let up = arrow_at(Vec3::Y * 2.5, Vec3::Y);
    assert!(!below_floor(&up, 2.5 - ARROW_HALF));
    assert!(below_floor(&up, 2.5 - ARROW_HALF + 0.01));
    // The ends are those of the drawn arrow.
    assert!((SHAFT_AHEAD + SHAFT_FRONT).abs() < 1e-6);
    assert!((NOCK - ARROW_HALF).abs() < 1e-6);
}

#[test]
fn a_lying_guard_is_wider_than_a_standing_one() {
    use crate::guards::model::body::{Segment, segment};
    use crate::guards::model::{GERALD, pivot};
    let look = GERALD;
    let standing = Segment::ALL
        .into_iter()
        .flat_map(|seg| {
            let rest = pivot(&look, seg.limb()) + seg.joint().map_or(Vec3::ZERO, |j| j.rest(&look));
            segment(&look, seg)
                .pieces
                .into_iter()
                .flat_map(move |(_, d)| {
                    d.positions
                        .into_iter()
                        .map(move |q| (Vec3::from_array(q) + rest).x.abs())
                })
        })
        .fold(0.0, f32::max);
    let lying = half_width(&look);
    assert!(lying > standing + 0.1, "{lying} {standing}");
    assert!(lying < 0.8, "{lying}");
}

/// A floor of wood at height 2 from x 0 to 20 and z -10 to 10.
fn floor() -> Aabb {
    Aabb {
        min: Vec3::new(0.0, 1.0, -10.0),
        max: Vec3::new(20.0, 2.0, 10.0),
    }
}

fn wall(x0: f32, x1: f32, z0: f32, z1: f32) -> Aabb {
    Aabb {
        min: Vec3::new(x0, 2.0, z0),
        max: Vec3::new(x1, 4.0, z1),
    }
}

/// An arrow in a guard's head from behind, 15° down: its tip on the axis
/// of his head, in the frame of his body at rest.
fn in_the_back_of_his_head() -> HeldBy {
    let dir = Vec3::new(0.0, -0.26, -0.97).normalize();
    HeldBy {
        guard: Entity::PLACEHOLDER,
        place: Vec3::new(0.0, 1.6, 0.0) - dir * TIP_REACH,
        dir,
    }
}

fn lies(boxes: &[Aabb], root: &Transform, held: &HeldBy) -> (Vec3, Vec3) {
    let stuff = vec![Stuff::Wood; boxes.len()];
    let t = beside(boxes, &stuff, root, 0.5, held);
    (t.translation, t.rotation * Vec3::NEG_Z)
}

fn near(a: Vec3, b: Vec3) -> bool {
    a.abs_diff_eq(b, 1e-4)
}

#[test]
fn it_lies_beside_him_on_the_side_it_sat_along_him() {
    let root = Transform::from_xyz(10.0, 2.0, 0.0);
    let held = in_the_back_of_his_head();
    // In his middle: on his right (+X), 0.55 m out, level with his head,
    // pointing towards his feet the way it flew.
    let (at, dir) = lies(&[floor()], &root, &held);
    assert!(near(at, Vec3::new(10.55, 2.0, 1.6)), "{at}");
    assert!(near(dir, Vec3::NEG_Z), "{dir}");
    // A wall on his right: on his left.
    let (at, _) = lies(&[floor(), wall(10.3, 11.0, -10.0, 10.0)], &root, &held);
    assert!(near(at, Vec3::new(9.45, 2.0, 1.6)), "{at}");
    // His right over a drop: on his left.
    let low = Aabb {
        min: Vec3::new(10.3, -1.0, -10.0),
        max: Vec3::new(20.0, 0.0, 10.0),
    };
    let short = Aabb {
        max: Vec3::new(10.3, 2.0, 10.0),
        ..floor()
    };
    let (at, _) = lies(&[short, low], &root, &held);
    assert!(near(at, Vec3::new(9.45, 2.0, 1.6)), "{at}");
    // A rug on his right a little higher than his floor: on the rug.
    let rug = Aabb {
        min: Vec3::new(10.3, 2.0, -10.0),
        max: Vec3::new(11.0, 2.04, 10.0),
    };
    let (at, _) = lies(&[floor(), rug], &root, &held);
    assert!(near(at, Vec3::new(10.55, 2.04, 1.6)), "{at}");
    // Walls on both sides: beyond his feet, pointing away from him.
    let sides = [
        floor(),
        wall(10.3, 11.0, -10.0, 10.0),
        wall(9.0, 9.7, -10.0, 10.0),
    ];
    let (at, dir) = lies(&sides, &root, &held);
    assert!(near(at, Vec3::new(10.0, 2.0, -0.43)), "{at}");
    assert!(near(dir, Vec3::NEG_Z), "{dir}");
    // Nowhere free: at his feet, where he stood, so never in a wall and
    // always in reach.
    let mut shut = sides.to_vec();
    shut.push(wall(9.7, 10.3, -3.0, -0.2));
    let (at, dir) = lies(&shut, &root, &held);
    assert!(
        (at.x - 10.0).abs() < 1e-4 && (at.y - 2.0).abs() < 1e-4,
        "{at}"
    );
    let ends = [at + dir * 0.33, at, at - dir * 0.38];
    for p in ends.map(|p| p + Vec3::Y * 0.02) {
        assert!(!shut.iter().any(|b| b.contains(p)), "{p} is in a wall");
    }
}

#[test]
fn it_lies_on_the_left_of_a_turned_guard_when_it_sat_left_and_points_to_his_head_when_it_rose() {
    // He faces east (+X): his right is south (+Z), and he lies with his
    // head to the west. It sat in his left thigh and rose as it flew.
    let root = Transform::from_xyz(10.0, 2.0, 0.0)
        .with_rotation(Quat::from_rotation_y(yaw_towards(Vec3::X)));
    let dir = Vec3::new(0.0, 0.26, 0.97).normalize();
    let held = HeldBy {
        guard: Entity::PLACEHOLDER,
        place: Vec3::new(-0.1, 0.4, 0.0) - dir * TIP_REACH,
        dir,
    };
    let (at, dir) = lies(&[floor()], &root, &held);
    let want = root.transform_point(Vec3::new(-0.55, 0.0, 0.4));
    assert!(near(at, want), "{at} {want}");
    assert!(near(dir, root.rotation * Vec3::Z), "{dir}");
}

// ---- in the game ----

/// Arrow sounds and arrow noises heard after the shot has landed.
#[derive(Resource, Default)]
struct Heard(Vec<String>);

/// Falls (`falls::Impact`) after the shot has landed.
#[derive(Resource, Default)]
struct Fell(usize);

fn listening() -> App {
    let mut app = game_app();
    app.init_resource::<Heard>()
        .init_resource::<Fell>()
        .add_systems(
            Last,
            |mut n: MessageReader<Noise>,
             mut s: MessageReader<Sfx>,
             mut i: MessageReader<Impact>,
             mut h: ResMut<Heard>,
             mut f: ResMut<Fell>| {
                h.0.extend(
                    n.read()
                        .filter(|n| n.0.kind == NoiseKind::ArrowImpact)
                        .map(|n| format!("{:?}", n.0)),
                );
                h.0.extend(
                    s.read()
                        .filter(|s| matches!(s.sound, SoundId::ArrowImpact | SoundId::ArrowSnap))
                        .map(|s| format!("{s:?}")),
                );
                f.0 += i.read().count();
            },
        );
    run(&mut app, 2);
    app
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap()
}

fn feet(app: &App, g: Entity) -> Vec3 {
    app.world().get::<Transform>(g).unwrap().translation
}

/// Stands guard `g` at `at`, facing `facing`.
fn stand(app: &mut App, g: Entity, at: Vec3, facing: Vec3) {
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.facing = V3::new(facing.x, 0.0, facing.z);
    let mut t = app.world_mut().get_mut::<Transform>(g).unwrap();
    t.translation = at;
    t.rotation = Quat::from_rotation_y(yaw_towards(facing));
    run(app, 1);
}

/// Looses a broadhead from `from` with `vel`.
fn loose(app: &mut App, from: Vec3, vel: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            Arrow {
                vel,
                kind: ArrowKind::Broadhead,
                stuck: false,
                age: 0.0,
                power: FULL_DRAW,
            },
            Transform::from_translation(from),
        ))
        .id()
}

/// Shoots guard `g` in the head from 0.6 m east, straight west, lets the
/// arrow land and clears what was heard of it.
fn shoot_head(app: &mut App, g: Entity) -> Entity {
    let height = app.world().get::<GuardInfo>(g).unwrap().body.height;
    let head = guard_spheres(g, feet(app, g), height, false)[1].1;
    let arrow = loose(app, head + Vec3::X * 0.6, Vec3::NEG_X * 30.0);
    run(app, 4);
    assert_eq!(
        app.world().get::<GuardBrain>(g).unwrap().0.state,
        AwarenessState::Dead
    );
    assert_eq!(app.world().get::<HeldBy>(arrow).map(|h| h.guard), Some(g));
    app.world_mut().resource_mut::<Heard>().0.clear();
    app.world_mut().resource_mut::<Fell>().0 = 0;
    arrow
}

fn slump(app: &App, g: Entity) -> f32 {
    let body = app
        .world()
        .get::<Children>(g)
        .unwrap()
        .iter()
        .find(|c| app.world().get::<GuardBody>(*c).is_some())
        .unwrap();
    app.world().get::<GuardBody>(body).unwrap().slump
}

/// The lowest point of an arrow's nock and shaft as it is drawn.
fn lowest(app: &App, arrow: Entity) -> f32 {
    let t = app
        .world()
        .get::<Transform>(arrow)
        .expect("the arrow is kept");
    let along = t.rotation * Vec3::NEG_Z;
    (t.translation - along * ARROW_HALF)
        .y
        .min((t.translation - along * SHAFT_FRONT).y)
}

/// Runs `frames` frames, one by one, checking that the arrow is never
/// drawn under the floor guard `g` lies on and that, once out of him, it
/// stays out. Returns his slump in the frame it slipped out after it was
/// seen in him, if it did.
fn fall(app: &mut App, g: Entity, arrow: Entity, frames: usize) -> Option<f32> {
    let floor = feet(app, g).y;
    let mut was = app.world().get::<HeldBy>(arrow).is_some();
    let mut slipped = None;
    for frame in 0..frames {
        run(app, 1);
        let low = lowest(app, arrow);
        assert!(
            low >= floor - 1e-4,
            "frame {frame}: under his floor, {low} < {floor}"
        );
        let held = app.world().get::<HeldBy>(arrow).is_some();
        assert!(!(slipped.is_some() && held), "frame {frame}: back in him");
        if was && !held {
            slipped = Some(slump(app, g));
        }
        was = held;
    }
    slipped
}

/// The distance seen from above between segment `a`→`b` and `p`.
fn flat_distance(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let (a, b, p) = (a.with_y(0.0), b.with_y(0.0), p.with_y(0.0));
    crate::arrows::stay::nearest_on(a, b, p).distance(p)
}

/// Checks that `arrow` lies flat on the floor guard `g` lies on, beside
/// his drawn body and clear of it, out of every wall, and is not held.
fn lies_beside(app: &mut App, g: Entity, arrow: Entity) -> Transform {
    assert!(app.world().get::<HeldBy>(arrow).is_none(), "out of him");
    assert!(app.world().get::<Arrow>(arrow).unwrap().stuck, "at rest");
    let t = *app.world().get::<Transform>(arrow).unwrap();
    let along = t.rotation * Vec3::NEG_Z;
    assert!(along.y.abs() < 1e-5, "flat: {along}");
    let floor = feet(app, g).y;
    let world = app.world().resource::<StaticWorld>();
    let top = crate::level::stuff::rest_below(
        &world.collision.boxes,
        &world.stuff,
        t.translation + Vec3::Y * 0.05,
    );
    assert_eq!(top, Some(t.translation), "on the floor");
    assert!(
        (t.translation.y - floor).abs() < 0.01,
        "on his floor: {} {floor}",
        t.translation.y
    );
    let (nock, tip) = (
        t.translation - along * ARROW_HALF,
        t.translation + along * TIP_REACH,
    );
    let gap = drawn_parts(app, g)
        .into_iter()
        .flat_map(|(_, points)| points)
        .map(|p| flat_distance(nock, tip, p))
        .fold(f32::INFINITY, f32::min);
    assert!(gap > 0.02, "clear of him: {gap}");
    assert!(gap < 0.45, "beside him: {gap}");
    let world = app.world().resource::<StaticWorld>();
    for p in [nock, t.translation, tip] {
        let inside = world
            .collision
            .boxes
            .iter()
            .zip(&world.stuff)
            .any(|(b, s)| *s != Stuff::Air && b.contains(p + Vec3::Y * 0.01));
        assert!(!inside, "out of the walls: {p}");
    }
    t
}

#[test]
fn an_arrow_in_his_back_slips_out_as_he_falls_and_one_in_his_front_or_side_stays() {
    // Killed by a head shot from behind, from the front and from either
    // side. Only the arrow from behind would go under the floor: it slips
    // out in the frame its nock reaches the floor, part way down, and lies
    // beside him, silent and whole.
    for (facing, out) in [
        (Vec3::NEG_X, true),
        (Vec3::X, false),
        (Vec3::Z, false),
        (Vec3::NEG_Z, false),
    ] {
        let mut app = listening();
        let g = gerald(&mut app);
        let at = feet(&app, g);
        stand(&mut app, g, at, facing);
        let arrow = shoot_head(&mut app, g);
        let slipped = fall(&mut app, g, arrow, 90);
        assert!(slump(&app, g) > 0.999, "{facing}: he lies");
        if out {
            let s = slipped.expect("it slipped out");
            assert!(s > 0.4 && s < 0.95, "{facing}: part way down: {s}");
            lies_beside(&mut app, g, arrow);
        } else {
            assert_eq!(slipped, None, "{facing}: it stays in him");
            assert_eq!(app.world().get::<HeldBy>(arrow).map(|h| h.guard), Some(g));
        }
        assert_eq!(
            app.world().resource::<Heard>().0,
            Vec::<String>::new(),
            "{facing}: silent"
        );
        assert_eq!(app.world().resource::<Fell>().0, 0, "{facing}: no fall");
    }
}

#[test]
fn on_an_upper_floor_it_lies_on_that_floor() {
    // In the mansion's guest room upstairs, a guard shot from behind, from
    // the front and from either side: the arrow from behind lies on that
    // floor beside him; the others stay in him.
    for (facing, out) in [
        (Vec3::NEG_X, true),
        (Vec3::X, false),
        (Vec3::Z, false),
        (Vec3::NEG_Z, false),
    ] {
        let mut app = listening();
        crate::flow::start_mission(app.world_mut(), rr_core::campaign::MissionId::Mansion);
        run(&mut app, 3);
        let g = gerald(&mut app);
        stand(&mut app, g, UPSTAIRS, facing);
        let arrow = shoot_head(&mut app, g);
        let slipped = fall(&mut app, g, arrow, 90);
        assert!(slump(&app, g) > 0.999, "{facing}: he lies");
        if out {
            assert!(slipped.is_some(), "{facing}: it slipped out");
            let t = lies_beside(&mut app, g, arrow);
            assert!((t.translation.y - UPSTAIRS.y).abs() < 1e-4, "{t:?}");
        } else {
            assert_eq!(slipped, None, "{facing}: it stays in him");
            assert_eq!(app.world().get::<HeldBy>(arrow).map(|h| h.guard), Some(g));
        }
        assert_eq!(
            app.world().resource::<Heard>().0,
            Vec::<String>::new(),
            "{facing}: silent"
        );
    }
}

/// A free spot on the floor of the mansion's guest room upstairs.
const UPSTAIRS: Vec3 = Vec3::new(-7.0, 3.5, 5.5);

#[test]
fn a_body_put_down_lets_the_arrow_slip_out_in_that_frame() {
    // Shouldered before the arrow from behind reached the floor, he keeps
    // it on the thief's shoulder; put down, it slips out in that frame.
    let mut app = listening();
    let g = gerald(&mut app);
    let at = feet(&app, g);
    stand(&mut app, g, at, Vec3::NEG_X);
    let arrow = shoot_head(&mut app, g);
    run(&mut app, 3);
    assert!(app.world().get::<HeldBy>(arrow).is_some());
    app.world_mut().entity_mut(g).insert(Carried);
    run(&mut app, 60);
    assert!(
        app.world().get::<HeldBy>(arrow).is_some(),
        "on the shoulder"
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(g).is_none(), "put down");
    lies_beside(&mut app, g, arrow);
    assert_eq!(
        app.world().resource::<Heard>().0,
        Vec::<String>::new(),
        "silent"
    );
    assert_eq!(app.world().resource::<Fell>().0, 1, "only the body's");
}

#[test]
fn after_a_load_the_arrow_slips_out_as_he_falls_or_lies_where_it_lay() {
    // Saved while he falls, before the arrow from behind slipped out: in a
    // fresh game he falls again and it slips out as before. Saved after
    // it slipped out: it loads where it lay, an arrow of the world.
    let mut app = listening();
    let g = gerald(&mut app);
    let at = feet(&app, g);
    stand(&mut app, g, at, Vec3::NEG_X);
    let arrow = shoot_head(&mut app, g);
    run(&mut app, 4);
    assert!(app.world().get::<HeldBy>(arrow).is_some());
    let falling = crate::savegame::capture(app.world_mut());
    assert!(fall(&mut app, g, arrow, 60).is_some());
    let lay = lies_beside(&mut app, g, arrow);
    let lying = crate::savegame::capture(app.world_mut());
    for (save, slips) in [(falling, true), (lying, false)] {
        let mut app = listening();
        crate::savegame::apply(app.world_mut(), &save);
        let g = gerald(&mut app);
        let arrow = app
            .world_mut()
            .query_filtered::<Entity, With<Arrow>>()
            .single(app.world())
            .unwrap();
        assert_eq!(app.world().get::<HeldBy>(arrow).is_some(), slips);
        assert_eq!(fall(&mut app, g, arrow, 90).is_some(), slips);
        let t = lies_beside(&mut app, g, arrow);
        if !slips {
            assert!(
                t.translation.abs_diff_eq(lay.translation, 2e-3),
                "{t:?} {lay:?}"
            );
        }
    }
}

#[test]
fn a_lying_guard_keeps_an_arrow_above_the_floor_and_lets_one_below_it_slip_out_at_once() {
    let mut app = listening();
    let g = gerald(&mut app);
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = AwarenessState::Dead;
    run(&mut app, 60);
    let height = app.world().get::<GuardInfo>(g).unwrap().body.height;
    let centre = guard_spheres(g, feet(&app, g), height, true)[0].1;
    // Level, from the east: it stays in him.
    let level = loose(&mut app, centre + Vec3::X * 0.6, Vec3::NEG_X * 30.0);
    assert_eq!(fall(&mut app, g, level, 6), None);
    assert_eq!(app.world().get::<HeldBy>(level).map(|h| h.guard), Some(g));
    // Rising 15° from low in the east: its nock would be under the floor.
    // Never drawn in him: it slips out in the frame it hits him.
    let rising = loose(
        &mut app,
        centre + Vec3::new(0.8, -0.12, 0.0),
        Vec3::new(-29.0, 7.8, 0.0),
    );
    assert_eq!(fall(&mut app, g, rising, 6), None);
    lies_beside(&mut app, g, rising);
}
