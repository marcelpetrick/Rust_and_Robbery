// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::stuff::rest_below;
use crate::viewmodel::fire::FIRE_TIP;
use crate::viewmodel::shapes::{ARROW_HALF, HEAD_LENGTH, SHAFT_FRONT};

#[test]
fn the_arrow_lengths_are_those_drawn() {
    assert!((TIP - (HEAD_LENGTH - SHAFT_FRONT)).abs() < 1e-6, "{TIP}");
    assert!((NOCK - ARROW_HALF).abs() < 1e-6, "{NOCK}");
    // The flame sits on the shaft, between the centre and the point.
    const { assert!(FIRE_TIP.x == 0.0 && FIRE_TIP.y == 0.0) };
    const { assert!(-FIRE_TIP.z > 0.0 && -FIRE_TIP.z < TIP) };
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.abs_diff_eq(b, 1e-5)
}

#[test]
fn a_dropped_arrow_lies_along_the_face_it_hit() {
    let (north, east) = (Vec3::NEG_Z, Vec3::X);
    // Off a wall whose face looks north: the flight along the face.
    let d = direction(Vec3::new(3.0, -1.0, 4.0), Some(north));
    assert!(close(d, Vec3::X), "{d}");
    let d = direction(Vec3::new(-3.0, -1.0, 4.0), Some(north));
    assert!(close(d, Vec3::NEG_X), "{d}");
    // Off a wall whose face looks east, flying west and north.
    let d = direction(Vec3::new(-4.0, 0.0, -2.0), Some(east));
    assert!(close(d, Vec3::NEG_Z), "{d}");
    // A square hit lies to the left of the face's normal, seen from
    // above, also when it leans by less than a thousandth of its speed.
    for vel in [Vec3::Z * 30.0, Vec3::new(0.02, -1.0, 30.0)] {
        let d = direction(vel, Some(north));
        assert!(close(d, Vec3::NEG_X), "{vel}: {d}");
    }
    let d = direction(Vec3::new(0.04, 0.0, 30.0), Some(north));
    assert!(close(d, Vec3::X), "{d}");
    let d = direction(Vec3::NEG_X, Some(east));
    assert!(close(d, Vec3::NEG_Z), "{d}");
    // Off a top face, a bottom face or a guard: where it flew, flat.
    for face in [Some(Vec3::Y), Some(Vec3::NEG_Y), None] {
        let d = direction(Vec3::new(3.0, -4.0, 0.0), face);
        assert!(close(d, Vec3::X), "{face:?}: {d}");
        let d = direction(Vec3::NEG_Y, face);
        assert!(close(d, Vec3::NEG_Z), "{face:?}: {d}");
    }
}

/// A room: a stone floor with its top at 0, a wall whose face looks north
/// at z 1.0 and a wall whose face looks east at x −1.0, meeting in a
/// corner; a railing (`Air`) across the room.
fn room_boxes() -> (Vec<Aabb>, Vec<Stuff>) {
    let b = |min: [f32; 3], max: [f32; 3]| Aabb {
        min: Vec3::from(min),
        max: Vec3::from(max),
    };
    (
        vec![
            b([-5.0, -1.0, -5.0], [5.0, 0.0, 5.0]),
            b([-5.0, 0.0, 1.0], [5.0, 3.0, 1.5]),
            b([-1.5, 0.0, -5.0], [-1.0, 3.0, 1.5]),
            b([0.0, 0.0, -0.05], [5.0, 1.0, 0.05]),
        ],
        vec![Stuff::Stone, Stuff::Plaster, Stuff::Stone, Stuff::Air],
    )
}

/// The point, the nock and the flame of an arrow that lies at `at` with
/// `rot`.
fn ends(at: Vec3, rot: Quat) -> [Vec3; 3] {
    [
        at + rot * (Vec3::NEG_Z * TIP),
        at + rot * (Vec3::Z * NOCK),
        at + rot * FIRE_TIP,
    ]
}

#[test]
fn a_dropped_arrow_stays_out_of_the_wall_and_the_corner() {
    let (boxes, stuff) = room_boxes();
    let north = Vec3::NEG_Z;
    // A wall, square: it lies 0.1 m out, along the face; point, nock and
    // flame 0.1 m in front of the face (z 1.0), none moved.
    let (at, rot) = pose(
        &boxes,
        &stuff,
        Vec3::new(2.0, 0.0, 0.9),
        Vec3::Z * 30.0,
        Some(north),
    );
    assert!(close(at, Vec3::new(2.0, 0.0, 0.9)), "{at}");
    let [tip, nock, flame] = ends(at, rot);
    assert!(close(tip, Vec3::new(1.595, 0.0, 0.9)), "{tip}");
    assert!(close(nock, Vec3::new(2.38, 0.0, 0.9)), "{nock}");
    assert!(close(flame, Vec3::new(1.7, 0.0, 0.9)), "{flame}");
    // Before this rule it pointed into the wall: its point 0.305 m deep.
    let old = Vec3::new(2.0, 0.0, 0.9) + lying_rotation(Vec3::Z) * (Vec3::NEG_Z * TIP);
    assert!((old.z - 1.305).abs() < 1e-5, "{old}");
    // A wall, from the side: along the flight's way along the face.
    let (_, rot) = pose(
        &boxes,
        &stuff,
        Vec3::new(2.0, 0.0, 0.9),
        Vec3::new(10.0, -2.0, 20.0),
        Some(north),
    );
    assert!(close(rot * Vec3::NEG_Z, Vec3::X));
    // A corner: 0.2 m from the east-looking wall, pointing at it. It slides
    // back until its point is 0.01 m from that wall.
    let (at, rot) = pose(
        &boxes,
        &stuff,
        Vec3::new(-0.8, 0.0, 0.9),
        Vec3::Z * 30.0,
        Some(north),
    );
    assert!(close(at, Vec3::new(-0.585, 0.0, 0.9)), "{at}");
    let [tip, nock, flame] = ends(at, rot);
    assert!(close(tip, Vec3::new(-0.99, 0.0, 0.9)), "{tip}");
    assert!(close(nock, Vec3::new(-0.205, 0.0, 0.9)), "{nock}");
    assert!(close(flame, Vec3::new(-0.885, 0.0, 0.9)), "{flame}");
    // The same corner from the other wall: it lies along that wall and
    // slides back from the north one.
    let (at, rot) = pose(
        &boxes,
        &stuff,
        Vec3::new(-0.9, 0.0, 0.8),
        Vec3::new(-20.0, 0.0, 10.0),
        Some(Vec3::X),
    );
    assert!(close(at, Vec3::new(-0.9, 0.0, 0.585)), "{at}");
    assert!(close(rot * Vec3::NEG_Z, Vec3::Z));
    // The railing is Air: an arrow pointing into it does not slide back.
    let (at, _) = pose(&boxes, &stuff, Vec3::new(-0.2, 0.0, 0.0), Vec3::X, None);
    assert!(close(at, Vec3::new(-0.2, 0.0, 0.0)), "{at}");
}

#[test]
fn an_arrow_too_long_for_its_room_lies_in_the_middle() {
    // A niche 0.5 m wide: it sticks out of both sides alike.
    let b = |x0: f32, x1: f32| Aabb {
        min: Vec3::new(x0, 0.0, -1.0),
        max: Vec3::new(x1, 1.0, 1.0),
    };
    let boxes = [b(-1.0, 0.0), b(0.5, 1.5)];
    let stuff = [Stuff::Stone, Stuff::Stone];
    let at = fit(&boxes, &stuff, Vec3::new(0.1, 0.0, 0.0), Vec3::X);
    let (back, front) = (at.x - NOCK, at.x + TIP);
    assert!((-back - (front - 0.5)).abs() < 1e-5, "{back} {front}");
    // A box that holds the point it lies at counts as none.
    let inside = fit(&boxes, &stuff, Vec3::new(-0.5, 0.0, 0.0), Vec3::X);
    assert!((inside.x - -0.5).abs() < 1e-5, "{inside}");
    // Open on both sides: where it fell.
    assert!(close(fit(&[], &[], Vec3::ONE, Vec3::Z), Vec3::ONE));
}

/// An open stair as the mission levels build one: 18 full-height steps over
/// 7 m up to 3.5 m, rising to the south (+z), its west side against a
/// plaster wall whose face looks east at x −3.0.
fn walled_stair() -> (Vec<Aabb>, Vec<Stuff>) {
    let b = |min: [f32; 3], max: [f32; 3]| Aabb {
        min: Vec3::from(min),
        max: Vec3::from(max),
    };
    let mut boxes = vec![
        b([-5.0, -1.0, -8.0], [5.0, 0.0, 8.0]),
        b([-3.5, 0.0, -7.5], [-3.0, 7.0, 7.5]),
    ];
    boxes.extend((0..18u8).map(|i| {
        let (i, tread) = (f32::from(i), 7.0 / 18.0);
        b(
            [-3.0, 0.0, -4.5 + tread * i],
            [-1.0, 3.5 * (i + 1.0) / 18.0, -4.5 + tread * (i + 1.0)],
        )
    }));
    let mut stuff = vec![Stuff::Wood; boxes.len()];
    stuff[1] = Stuff::Plaster;
    (boxes, stuff)
}

#[test]
fn an_arrow_dropped_on_walled_stairs_lies_across_its_step() {
    let (boxes, stuff) = walled_stair();
    let (top, z) = (3.5 * 10.0 / 18.0, -4.5 + 9.5 * 7.0 / 18.0);
    let drop = Vec3::new(-2.9, top, z);
    // A square hit and both flights along the stair: along the face it
    // would reach out over the steps below, so it lies across the face, on
    // its own step, its point to the wall.
    for vel in [
        Vec3::NEG_X * 30.0,
        Vec3::new(-10.0, -2.0, 20.0),
        Vec3::new(-10.0, -2.0, -20.0),
    ] {
        let (at, rot) = pose(&boxes, &stuff, drop, vel, Some(Vec3::X));
        assert!(close(at, Vec3::new(-2.585, top, z)), "{vel}: {at}");
        let [tip, nock, flame] = ends(at, rot);
        assert!(close(tip, Vec3::new(-2.99, top, z)), "{vel}: {tip}");
        assert!(close(nock, Vec3::new(-2.205, top, z)), "{vel}: {nock}");
        assert!(close(flame, Vec3::new(-2.885, top, z)), "{vel}: {flame}");
        for end in [tip, nock] {
            let under = rest_below(&boxes, &stuff, end + Vec3::Y * 1e-4);
            assert!((under.unwrap().y - top).abs() < 1e-5, "{end}: {under:?}");
        }
    }
    // The same wall beyond the stair, on the flat floor: along the face.
    let flat = Vec3::new(-2.9, 0.0, 5.0);
    let (at, rot) = pose(&boxes, &stuff, flat, Vec3::NEG_X * 30.0, Some(Vec3::X));
    assert!(close(at, flat), "{at}");
    assert!(close(rot * Vec3::NEG_Z, Vec3::NEG_Z));
}

/// A wall whose face looks north at z 1.0, a floor with its top at 0 up to
/// x 2.1 and, beyond it, a floor `step` lower (`None`: nothing at all).
fn ledge(step: Option<f32>) -> (Vec<Aabb>, Vec<Stuff>) {
    let b = |min: [f32; 3], max: [f32; 3]| Aabb {
        min: Vec3::from(min),
        max: Vec3::from(max),
    };
    let mut boxes = vec![
        b([-5.0, -1.0, -5.0], [2.1, 0.0, 1.0]),
        b([-5.0, -1.0, 1.0], [5.0, 3.0, 1.5]),
    ];
    boxes.extend(step.map(|s| b([2.1, -1.0, -5.0], [5.0, -s, 1.0])));
    let stuff = vec![Stuff::Stone; boxes.len()];
    (boxes, stuff)
}

#[test]
fn an_end_more_than_a_little_above_what_is_under_it_turns_the_arrow() {
    let drop = Vec3::new(2.0, 0.0, 0.9);
    let north = Some(Vec3::NEG_Z);
    // Flying east its point is past the edge, flying west its nock.
    for vel in [Vec3::new(10.0, -2.0, 20.0), Vec3::new(-10.0, -2.0, 20.0)] {
        let along = direction(vel, north);
        // 0.04 m down, and nothing at all below: along the face, unmoved.
        for step in [Some(0.04), None] {
            let (boxes, stuff) = ledge(step);
            let (at, rot) = pose(&boxes, &stuff, drop, vel, north);
            assert!(close(at, drop), "{vel} {step:?}: {at}");
            assert!(close(rot * Vec3::NEG_Z, along), "{vel} {step:?}");
        }
        // 0.06 m down: across, its point 0.01 m from the face.
        let (boxes, stuff) = ledge(Some(0.06));
        let (at, rot) = pose(&boxes, &stuff, drop, vel, north);
        assert!(close(at, Vec3::new(2.0, 0.0, 0.585)), "{vel}: {at}");
        assert!(close(rot * Vec3::NEG_Z, Vec3::Z), "{vel}");
    }
}

#[test]
fn an_arrow_with_no_face_to_lie_across_keeps_its_line() {
    // The top of a narrow crate: both ends reach out over it.
    let b = |min: [f32; 3], max: [f32; 3]| Aabb {
        min: Vec3::from(min),
        max: Vec3::from(max),
    };
    let boxes = [
        b([-5.0, -2.0, -5.0], [5.0, -1.0, 5.0]),
        b([1.9, -1.0, -0.1], [2.1, 0.0, 0.1]),
    ];
    let stuff = [Stuff::Stone, Stuff::Wood];
    let drop = Vec3::new(2.0, 0.0, 0.0);
    for face in [Some(Vec3::Y), Some(Vec3::NEG_Y), None] {
        let (at, rot) = pose(&boxes, &stuff, drop, Vec3::new(30.0, -1.0, 0.0), face);
        assert!(close(at, drop), "{face:?}: {at}");
        assert!(close(rot * Vec3::NEG_Z, Vec3::X), "{face:?}");
    }
}

#[test]
fn a_step_of_just_sag_keeps_the_arrow_along_at_any_height() {
    // Tops 0.05 m apart: at 4.05 m and 4.0 m the difference reads a little
    // more than 0.05 in f32, at 0 and −0.05 m exactly 0.05. Neither turns.
    let north = Some(Vec3::NEG_Z);
    for base in [0.0, 4.05] {
        let (mut boxes, stuff) = ledge(Some(0.05));
        for b in &mut boxes {
            (b.min.y, b.max.y) = (b.min.y + base, b.max.y + base);
        }
        let drop = Vec3::new(2.0, base, 0.9);
        for vel in [Vec3::new(10.0, -2.0, 20.0), Vec3::new(-10.0, -2.0, 20.0)] {
            let (at, rot) = pose(&boxes, &stuff, drop, vel, north);
            assert!(close(at, drop), "{base} {vel}: {at}");
            assert!(
                close(rot * Vec3::NEG_Z, direction(vel, north)),
                "{base} {vel}"
            );
        }
    }
}

#[test]
fn a_lying_arrow_rests_on_its_head_and_vanes() {
    use crate::viewmodel::shapes::{arrow_body, arrow_vanes, vertices};
    let lowest = vertices(&arrow_body())
        .into_iter()
        .chain(arrow_vanes().positions.iter().map(|q| Vec3::from_array(*q)))
        .map(|p| p.y + REST)
        .fold(f32::INFINITY, f32::min);
    assert!((0.0..0.002).contains(&lowest), "{lowest}");
}

#[test]
fn a_lying_arrow_is_drawn_on_what_covers_the_floor() {
    let cover = |min: Vec3, max: Vec3| Covering {
        aabb: Aabb { min, max },
        stuff: Stuff::Straw,
    };
    let straw = cover(Vec3::ZERO, Vec3::new(1.0, 0.03, 1.0));
    let rug = cover(Vec3::ZERO, Vec3::new(1.0, 0.016, 1.0));
    let board = cover(Vec3::ZERO, Vec3::new(1.0, 1.2, 1.0));
    let shelf = cover(Vec3::Y * 0.1, Vec3::new(1.0, 0.12, 1.0));
    let at = Vec3::new(0.5, 0.0, 0.5);
    let up = |list: &[Covering], p: Vec3| rise(list, p, Vec3::X * 0.01);
    assert!((up(&[], at) - REST).abs() < 1e-6, "bare floor");
    assert!((up(&[rug, straw], at) - REST - 0.03).abs() < 1e-6, "straw");
    assert!(
        (up(&[straw], at + Vec3::X) - REST).abs() < 1e-6,
        "beside it"
    );
    assert!((up(&[board], at) - REST).abs() < 1e-6, "a tall board");
    assert!((up(&[shelf], at) - REST).abs() < 1e-6, "not on the floor");
    let above = at + Vec3::Y * 0.5;
    assert!(
        (up(&[straw], above) - REST).abs() < 1e-6,
        "on a box in the straw"
    );
    // Its point or its nock reaches over the edge of the straw: on the
    // straw. Over a flower bed it does not climb, so it never floats high.
    let edge = Vec3::new(-0.2, 0.0, 0.5);
    for dir in [Vec3::X, Vec3::NEG_X] {
        assert!((rise(&[straw], edge, dir) - REST - 0.03).abs() < 1e-6);
    }
    assert!((rise(&[straw], edge, Vec3::Z) - REST).abs() < 1e-6);
    let bed = cover(Vec3::ZERO, Vec3::new(1.0, 0.12, 1.0));
    assert!((rise(&[bed], at, Vec3::X) - REST - 0.12).abs() < 1e-6);
    assert!((rise(&[bed], edge, Vec3::X) - REST).abs() < 1e-6);
}

#[test]
fn only_an_arrow_that_lies_flat_is_drawn_higher() {
    use crate::testing::{game_app, run};
    use crate::viewmodel::ArrowLook;
    use rr_core::inventory::ArrowKind;
    let mut app = game_app();
    let mut drawn = |at: Vec3, dir: Vec3, stuck: bool, kind: ArrowKind| {
        let arrow = app
            .world_mut()
            .spawn((
                Arrow {
                    vel: dir,
                    kind,
                    stuck,
                    age: 0.0,
                    power: crate::arrows::FULL_DRAW,
                },
                Transform::from_translation(at).with_rotation(arrow_rotation(dir)),
                ArrowLook,
            ))
            .id();
        run(&mut app, 2);
        let parts = app.world().get::<Children>(arrow).expect("it is dressed");
        let heights: Vec<f32> = parts
            .iter()
            .map(|p| app.world().get::<Transform>(p).unwrap().translation.y)
            .collect();
        assert!(heights.len() >= 2, "a body and vanes");
        assert!(
            heights.iter().all(|h| (h - heights[0]).abs() < 1e-6),
            "{heights:?}"
        );
        heights[0]
    };
    // The straw in front of the targets is 3 cm thick; the yard is bare.
    let straw = Vec3::new(10.0, 0.0, -11.0);
    let bare = Vec3::new(4.5, 0.0, -13.5);
    assert!((drawn(straw, Vec3::X, true, ArrowKind::Blunt) - REST - 0.03).abs() < 1e-5);
    assert!((drawn(bare, Vec3::X, true, ArrowKind::Blunt) - REST).abs() < 1e-5);
    // Stuck at a slant, or still in flight: where it is.
    let down = Vec3::new(1.0, -0.5, 0.0).normalize();
    assert!(drawn(bare, down, true, ArrowKind::Blunt).abs() < 1e-6);
    assert!(drawn(bare + Vec3::Y * 1.5, Vec3::X, false, ArrowKind::Blunt).abs() < 1e-6);
    // The flame of a fire arrow goes up with its shaft.
    assert!((drawn(straw, Vec3::X, true, ArrowKind::Fire) - REST - 0.03).abs() < 1e-5);
}
