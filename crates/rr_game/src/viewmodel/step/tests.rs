// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the view step and the reach the player sees.

use super::*;
use crate::viewmodel::blow::{COSH_RAISE, THRUST_HOLD};
use rr_core::inventory::Equip;

const STROKES: [Stroke; 5] = [
    Stroke::Slash { from_right: true },
    Stroke::Slash { from_right: false },
    Stroke::Thrust { from_right: true },
    Stroke::Thrust { from_right: false },
    Stroke::Cosh,
];

#[test]
fn reach_and_tip_agree_within_5_cm() {
    // On level ground the far end of the weapon at contact, plus the step
    // of the view, shows the reach of the rules (combat design 4.2; S3).
    for stroke in STROKES {
        let seen = seen_reach(stroke);
        let (start, contact, end) = step_times(stroke);
        let peak = EASE_PEAK * step_length(stroke) / (contact - start).min(end - contact);
        let screen = crate::viewmodel::pose::tests::screen_point(tip(stroke)).unwrap();
        eprintln!(
            "{stroke:?}: reach {} m, far end {:.4} m, step {:.4} m, seen {:.4} m, gap {:.4} m, \
             step peak {peak:.2} m/s, far end on screen ({:.3}, {:.3})",
            reach(stroke),
            tip_reach(stroke),
            step_length(stroke),
            seen,
            reach(stroke) - seen,
            screen.x,
            screen.y
        );
        assert!(
            (seen - reach(stroke)).abs() <= 0.05,
            "{stroke:?} shows {seen} m of {} m",
            reach(stroke)
        );
        assert!(step_length(stroke) <= MOST_STEP);
    }
    // The constants the hit rules take over.
    assert_eq!([SLASH_REACH, THRUST_REACH, COSH_REACH], [1.6, 1.75, 1.5]);
    // Cuts and thrusts close the gap; only the cosh keeps a small one,
    // where comfort caps its step (Q70).
    for stroke in [
        Stroke::Slash { from_right: true },
        Stroke::Thrust { from_right: false },
    ] {
        assert!(
            (seen_reach(stroke) - reach(stroke)).abs() < 1e-4,
            "{stroke:?}"
        );
    }
    assert!((step_length(Stroke::Cosh) - longest_step(Stroke::Cosh)).abs() < 1e-6);
}

#[test]
fn the_view_step_is_gentle_and_ends_where_it_began() {
    let dt = 0.0005;
    for stroke in STROKES {
        let (start, contact, end) = step_times(stroke);
        assert_eq!(view_step(stroke, 0.0), 0.0);
        assert_eq!(view_step(stroke, start), 0.0);
        assert_eq!(view_step(stroke, end), 0.0);
        assert_eq!(view_step(stroke, end + 1.0), 0.0);
        assert!((view_step(stroke, contact) - step_length(stroke)).abs() < 1e-6);
        let mut t = 0.0;
        let mut fastest = 0.0_f32;
        while t < end {
            let speed = (view_step(stroke, t + dt) - view_step(stroke, t)).abs() / dt;
            fastest = fastest.max(speed);
            t += dt;
        }
        assert!(
            fastest <= STEP_TOP_SPEED * 1.001,
            "{stroke:?} moves at {fastest} m/s"
        );
    }
    // The cosh steps from its start, spread over raise and strike.
    assert!(view_step(Stroke::Cosh, COSH_RAISE) > 0.0);
    let (start, contact, end) = step_times(Stroke::Cosh);
    assert_eq!((start, end), (0.0, Stroke::Cosh.length()));
    assert!((contact - 0.23).abs() < 1e-6, "{contact}");
}

#[test]
fn a_cut_that_turns_into_a_thrust_steps_without_a_jump() {
    // Held at 60 frames per second, a cut waits wound up and turns into a
    // thrust; the step never moves more than its top speed allows in a
    // frame.
    let frame = 1.0 / 60.0;
    for held in [3_usize, 12, 30] {
        let mut blow = Blow::start(Equip::Sword, true).unwrap();
        let mut before = wanted_step(Some(&blow));
        for i in 1..60 {
            blow.advance(frame, i <= held);
            let now = if blow.done() {
                0.0
            } else {
                wanted_step(Some(&blow))
            };
            assert!(
                (now - before).abs() <= STEP_TOP_SPEED * frame * 1.01,
                "held {held}: jump {} at frame {i}",
                now - before
            );
            before = now;
        }
    }
    const { assert!(THRUST_HOLD > SLASH_WIND_UP) };
    assert_eq!(wanted_step(None), 0.0);
    // Through the wind-up no sword stroke steps yet, so the cut can still
    // turn into a thrust without any change of the step.
    for i in 0..=12 {
        let t = SLASH_WIND_UP * i as f32 / 12.0;
        for stroke in [
            Stroke::Slash { from_right: true },
            Stroke::Thrust { from_right: false },
        ] {
            assert_eq!(view_step(stroke, t), 0.0, "{stroke:?} at {t}");
        }
    }
}

#[test]
fn a_dropped_blow_eases_the_view_back() {
    let frame = 1.0 / 60.0;
    let most = STEP_TOP_SPEED * frame;
    // Dropped at its longest, the step comes back a frame at a time.
    let mut now = step_length(Stroke::Cosh);
    let mut frames = 0;
    while now > 0.0 {
        let next = approach(now, 0.0, most);
        assert!(now - next <= most + 1e-6);
        now = next;
        frames += 1;
    }
    assert!(frames >= 9, "{frames}");
    assert_eq!(approach(0.1, 0.5, 0.05), 0.15);
    assert_eq!(approach(0.1, 0.12, 0.05), 0.12);
}

#[test]
fn the_view_step_never_passes_a_collision_box() {
    // A wall, a door and a crate 0.4 m ahead of the eye: the view stops
    // 0.2 m short of each, whatever the blow wants.
    let ahead = Vec3::NEG_Z;
    let standing = Vec3::new(0.0, 1.62, 0.0);
    let crouched = Vec3::new(0.0, 0.88, 0.0);
    let wall = Aabb::from_center(Vec3::new(0.0, 1.5, -0.4 - 0.1), Vec3::new(3.0, 1.5, 0.1));
    let door = Aabb::from_center(
        Vec3::new(0.0, 1.0, -0.4 - 0.025),
        Vec3::new(0.5, 1.0, 0.025),
    );
    let crate_box = Aabb::from_center(Vec3::new(0.0, 0.5, -0.4 - 0.3), Vec3::new(0.3, 0.5, 0.3));
    for (eye, b) in [(standing, wall), (standing, door), (crouched, crate_box)] {
        let room = step_room(eye, ahead, &[b], &[]);
        assert!((room - 0.2).abs() < 1e-5, "{room}");
        for stroke in STROKES {
            let stepped = eye + ahead * step_length(stroke).min(room);
            let free = enters_box(stepped, ahead, &b).unwrap();
            assert!(free >= STEP_CLEARANCE - 1e-5, "{stroke:?} {free}");
        }
    }
    // A standing player's eye passes over the crate.
    assert!(step_room(standing, ahead, &[crate_box], &[]) > MOST_STEP);
    // Pressed against the wall, the view does not step at all.
    let pressed = Vec3::new(0.0, 1.62, -0.35);
    assert_eq!(step_room(pressed, ahead, &[wall], &[]), 0.0);
    let inside = Vec3::new(0.0, 1.62, -0.45);
    assert_eq!(enters_box(inside, ahead, &wall), Some(0.0));
    assert_eq!(step_room(inside, ahead, &[wall], &[]), 0.0);
    // Looking away, the wall is no limit.
    assert_eq!(enters_box(standing, Vec3::Z, &wall), None);
    assert_eq!(enters_box(standing, Vec3::X, &wall), None);
    // A guard's body in front: the view stops 0.2 m short of it. Bodies
    // behind or beside the ray are no limit; standing inside one, the
    // view does not step.
    let guard = Vec3::new(0.0, 0.0, -0.6);
    let room = step_room(standing, ahead, &[], &[guard]);
    assert!((room - 0.1).abs() < 1e-5, "{room}");
    assert_eq!(enters_body(standing, ahead, Vec3::new(0.0, 0.0, 0.6)), None);
    assert_eq!(
        enters_body(standing, ahead, Vec3::new(0.6, 0.0, -1.0)),
        None
    );
    // One whose side comes within 0.2 m of the path counts.
    let near_side = enters_body(standing, ahead, Vec3::new(0.4, 0.0, -1.0)).unwrap();
    assert!((near_side - (1.0 - 0.3)).abs() < 1e-5, "{near_side}");
    assert_eq!(
        enters_body(standing, ahead, Vec3::new(0.1, 0.0, 0.1)),
        Some(0.0)
    );
    // Looking at the wall at a slant, the view still stops 0.2 m across
    // from it.
    for angle in [0.3_f32, 0.8, 1.2, 1.45] {
        let slant = Vec3::new(angle.sin(), 0.0, -angle.cos());
        let room = step_room(standing, slant, &[wall], &[]);
        let stopped = standing + slant * room.min(MOST_STEP);
        assert!(
            stopped.z - wall.max.z >= STEP_CLEARANCE - 1e-5,
            "{angle}: {stopped}"
        );
    }
    // A crate whose corner lies 5 cm beside the path: the view stops 0.2 m
    // short of the corner too.
    let beside = Aabb::from_center(Vec3::new(0.35, 0.5, -0.9), Vec3::new(0.3, 0.5, 0.3));
    let low = Vec3::new(0.0, 0.88, 0.0);
    let room = step_room(low, ahead, &[beside], &[]);
    assert!((room - 0.4).abs() < 1e-5, "{room}");
    // Every box on a grid of places around the path: where the view stops,
    // it is at least 0.2 m across from the box.
    for i in -6..=6 {
        for j in 1..=8 {
            let centre = Vec3::new(i as f32 * 0.1, 1.5, -(j as f32) * 0.1 - 0.15);
            let small = Aabb::from_center(centre, Vec3::new(0.05, 1.0, 0.05));
            for angle in [-0.6_f32, 0.0, 0.4] {
                let dir = Vec3::new(angle.sin(), 0.0, -angle.cos());
                let room = step_room(standing, dir, &[small], &[]);
                let at = standing + dir * room.min(MOST_STEP);
                let dx = (small.min.x - at.x).max(at.x - small.max.x).max(0.0);
                let dz = (small.min.z - at.z).max(at.z - small.max.z).max(0.0);
                assert!(
                    dx.max(dz) >= STEP_CLEARANCE - 1e-4,
                    "box at {centre}, looking {angle}: {at}"
                );
            }
        }
    }
    // Only bodies that stand count.
    let feet = [(false, Vec3::X), (true, Vec3::Y), (false, Vec3::Z)];
    assert_eq!(standing_bodies(feet), vec![Vec3::X, Vec3::Z]);
    // The direction ignores the pitch; straight down there is none.
    let down = Quat::from_rotation_x(-0.5);
    assert!(level_ahead(down).unwrap().abs_diff_eq(Vec3::NEG_Z, 1e-6));
    assert_eq!(
        level_ahead(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        None
    );
}

#[test]
fn a_camera_looking_straight_down_does_not_step() {
    use crate::cli::Pose;
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.insert_resource(Time::<()>::default());
    world.insert_resource(Hands::default());
    world.insert_resource(ViewModelPin {
        equip: Some(Equip::Sword),
        pose: Some(Pose::Thrust),
        granted: false,
    });
    world.insert_resource(StaticWorld::default());
    world.insert_resource(ViewStep(0.3));
    let down = Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    let camera = world.spawn((PlayerCamera, down)).id();
    world.run_system_once(step_view).unwrap();
    assert_eq!(*world.get::<Transform>(camera).unwrap(), down);
    assert_eq!(world.resource::<ViewStep>().0, 0.0);
}
