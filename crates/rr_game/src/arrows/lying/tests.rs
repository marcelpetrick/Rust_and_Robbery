// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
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
