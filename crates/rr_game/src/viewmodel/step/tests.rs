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
fn the_view_step_stays_at_or_below_4_m_per_s() {
    // D17's bound; the step keeps to its own top speed of 3 m/s, and ends
    // where it began.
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
        // Eased: the step starts, turns at the contact and ends at rest. Over
        // the first and last 2 % of each half it moves at less than a tenth of
        // its fastest; a linear step would move at two thirds of it.
        let speed = |a: f32, b: f32| (view_step(stroke, b) - view_step(stroke, a)).abs() / (b - a);
        let (rise, fall) = ((contact - start) * 0.02, (end - contact) * 0.02);
        for (a, b) in [
            (start, start + rise),
            (contact - rise, contact),
            (contact, contact + fall),
            (end - fall, end),
        ] {
            let slow = speed(a, b);
            assert!(
                slow < 0.1 * fastest,
                "{stroke:?} at {a}: {slow} of {fastest} m/s"
            );
        }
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
    let targets = [
        target(Kind::Guard, false, Vec3::X),
        target(Kind::Guard, true, Vec3::Y),
        target(Kind::Dummy, false, Vec3::Z),
        target(Kind::Dummy, true, Vec3::NEG_X),
    ];
    assert_eq!(standing_bodies(&targets), vec![Vec3::X, Vec3::Z]);
    // The direction ignores the pitch; straight down there is none.
    let down = Quat::from_rotation_x(-0.5);
    assert!(level_ahead(down).unwrap().abs_diff_eq(Vec3::NEG_Z, 1e-6));
    assert_eq!(
        level_ahead(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        None
    );
}

// --- In the game's step system -------------------------------------------

use crate::guards::model::{GERALD, Look, OTTOKAR, eye_height};
use crate::interact::{Door, Dummy};
use crate::level::blueprint::DoorSpec;
use crate::player::{PlayerState, camera_transform};
use bevy::ecs::system::RunSystemOnce;
use rr_core::ai::AwarenessState;

const FRAME: f32 = 1.0 / 60.0;

/// A camera, the player and what stands round them, for `step_view`.
struct Stage {
    world: World,
    camera: Entity,
}

impl Stage {
    fn new(pin: ViewModelPin) -> Self {
        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        world.insert_resource(Hands::default());
        world.insert_resource(pin);
        world.insert_resource(StaticWorld::default());
        world.insert_resource(PlayerState::default());
        world.insert_resource(ViewStep::default());
        world.insert_resource(crate::guards::PlayerFooting::default());
        let camera = world.spawn((PlayerCamera, Transform::default())).id();
        Self { world, camera }
    }

    /// The camera as `follow_camera` puts it, before the step.
    fn eye(&self) -> Transform {
        camera_transform(
            self.world.resource::<PlayerState>(),
            &self.world.resource::<StaticWorld>().collision,
            1.0,
        )
    }

    /// One frame with the view turned `yaw` radians from north (to the
    /// left positive) and `pitch` up: the camera's step from the eye.
    fn frame_looking(&mut self, yaw: f32, pitch: f32) -> Vec3 {
        {
            let mut state = self.world.resource_mut::<PlayerState>();
            state.yaw = yaw;
            state.pitch = pitch;
        }
        let eye = self.eye();
        *self.world.get_mut::<Transform>(self.camera).unwrap() = eye;
        self.world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(FRAME));
        self.world.run_system_once(step_view).unwrap();
        self.world
            .get::<Transform>(self.camera)
            .unwrap()
            .translation
            - eye.translation
    }

    fn frame(&mut self, yaw: f32) -> Vec3 {
        self.frame_looking(yaw, 0.0)
    }

    /// Starts a blow with `weapon` in hand.
    fn strike(&mut self, weapon: Equip) {
        self.world.resource_mut::<Hands>().blow = Blow::start(weapon, true);
    }

    /// Moves the blow in hand on by a frame, the attack let go.
    fn advance(&mut self) {
        let mut hands = self.world.resource_mut::<Hands>();
        if let Some(mut blow) = hands.blow {
            blow.advance(FRAME, false);
            hands.blow = (!blow.done()).then_some(blow);
        }
    }

    /// A whole blow with `weapon`, the view at `yaw(frame)`: the step of
    /// each frame.
    fn play(&mut self, weapon: Equip, yaw: impl Fn(usize) -> f32) -> Vec<Vec3> {
        self.strike(weapon);
        let mut steps = Vec::new();
        for i in 0..60 {
            self.advance();
            steps.push(self.frame(yaw(i)));
        }
        steps
    }

    fn dummy(&mut self, feet: Vec3, down: bool) -> Entity {
        self.world
            .spawn((
                Dummy {
                    down,
                    ..Dummy::default()
                },
                Transform::from_translation(feet),
            ))
            .id()
    }

    /// A guard of the 1.8 m reference body, whose eyes are at
    /// [`EYES`].
    fn guard(&mut self, feet: Vec3, state: AwarenessState) -> Entity {
        self.guard_of(feet, state, crate::guards::model::PROFESSIONAL)
    }

    /// A guard drawn with `body`.
    fn guard_of(&mut self, feet: Vec3, state: AwarenessState, body: Look) -> Entity {
        let mut brain = rr_core::ai::Guard::new(
            rr_core::ai::GuardId(7),
            crate::bridge::v3(feet),
            Vec::new(),
            1,
        );
        brain.state = state;
        let info = crate::guards::GuardInfo {
            name: "Kunz".to_string(),
            voice: crate::hud::VoiceId::Trainee,
            body,
            peg: None,
        };
        self.world
            .spawn((GuardBrain(brain), info, Transform::from_translation(feet)))
            .id()
    }

    fn add_box(&mut self, b: Aabb) {
        self.world
            .resource_mut::<StaticWorld>()
            .collision
            .boxes
            .push(b);
    }
}

/// The largest move of the camera between two frames, in metres.
fn largest_move(steps: &[Vec3]) -> f32 {
    steps
        .windows(2)
        .map(|w| w[0].distance(w[1]))
        .fold(steps[0].length(), f32::max)
}

#[test]
fn a_turn_during_a_cosh_moves_the_camera_no_faster_than_the_top_speed() {
    // A cosh at a dummy 1.3 m ahead, the view flicked round at 720 degrees
    // per second from the raise on: the camera itself never moves faster
    // than the top speed.
    let mut stage = Stage::new(ViewModelPin::default());
    stage.dummy(Vec3::new(0.0, 0.0, -1.3), false);
    let steps = stage.play(Equip::Blackjack, |i| {
        (i.saturating_sub(4) as f32 * FRAME * 4.0 * std::f32::consts::PI).min(3.0)
    });
    let most = STEP_TOP_SPEED * FRAME;
    assert!(
        largest_move(&steps) <= most * 1.001,
        "{} m in a frame",
        largest_move(&steps)
    );
    // It did step, and it is back at the eye when the blow is over.
    assert!(steps.iter().any(|s| s.length() > 0.05), "{steps:?}");
    assert_eq!(*steps.last().unwrap(), Vec3::ZERO);
}

#[test]
fn turning_towards_a_near_wall_brings_the_view_back_gently() {
    // Stepped 0.46 m north at the cosh's contact, the view flicks 25 degrees
    // right, towards a wall 0.3 m east: the camera slides to 0.2 m short of
    // the wall at the top speed, never nearer to it. The dummy ahead stays
    // in the arc.
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Blackjack),
        pose: Some(crate::cli::Pose::Swing),
        granted: false,
    });
    let feet = Vec3::new(0.0, 0.0, -1.4);
    stage.dummy(feet, false);
    let wall = Aabb {
        min: Vec3::new(0.3, 0.0, -3.0),
        max: Vec3::new(0.5, 3.0, 3.0),
    };
    stage.add_box(wall);
    let mut steps: Vec<Vec3> = (0..20).map(|_| stage.frame(0.0)).collect();
    let cosh = step_length(Stroke::Cosh);
    assert!(
        (steps.last().unwrap().length() - cosh).abs() < 1e-4,
        "{steps:?}"
    );
    let right = -25_f32.to_radians();
    steps.extend((0..30).map(|_| stage.frame(right)));
    let most = STEP_TOP_SPEED * FRAME;
    assert!(largest_move(&steps) <= most * 1.001, "{steps:?}");
    let eye = stage.eye();
    for s in &steps {
        assert!(
            eye.translation.x + s.x <= 0.3 - STEP_CLEARANCE + 1e-5,
            "{s}"
        );
    }
    let ahead = level_ahead(eye.rotation).unwrap();
    let room = step_room(eye.translation, ahead, &[wall], &[feet]);
    assert!(room < cosh, "{room}");
    let last = *steps.last().unwrap();
    assert!(last.abs_diff_eq(ahead * room, 1e-4), "{last} {room}");
}

#[test]
fn a_box_that_appears_in_the_way_pushes_the_view_back_at_once() {
    // Faster than the top speed only to keep the clearance: a box put 0.4 m
    // ahead of a stepped view moves the camera 0.2 m short of it in the same
    // frame.
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Blackjack),
        pose: Some(crate::cli::Pose::Swing),
        granted: false,
    });
    stage.dummy(Vec3::new(0.0, 0.0, -1.4), false);
    for _ in 0..20 {
        stage.frame(0.0);
    }
    let eye = stage.eye().translation;
    stage.add_box(Aabb {
        min: Vec3::new(-1.0, 0.0, eye.z - 0.6),
        max: Vec3::new(1.0, 3.0, eye.z - 0.4),
    });
    let step = stage.frame(0.0);
    assert!(step.abs_diff_eq(Vec3::NEG_Z * 0.2, 1e-4), "{step}");
}

#[test]
fn a_miss_into_the_air_never_moves_the_camera() {
    for weapon in [Equip::Blackjack, Equip::Sword] {
        let mut stage = Stage::new(ViewModelPin::default());
        let steps = stage.play(weapon, |_| 0.0);
        assert!(steps.iter().all(|s| *s == Vec3::ZERO), "{weapon:?}");
    }
}

#[test]
fn only_a_body_within_the_reach_and_the_arc_lets_the_view_step() {
    // The cosh reaches 1.5 m in an arc of 30 degrees either side; the view
    // steps when a standing body lies within that.
    let stepped = |place: &dyn Fn(&mut Stage)| {
        let mut stage = Stage::new(ViewModelPin::default());
        place(&mut stage);
        let steps = stage.play(Equip::Blackjack, |_| 0.0);
        steps.iter().map(|s| s.length()).fold(0.0_f32, f32::max)
    };
    let ahead = |d: f32, degrees: f32| {
        let a = degrees.to_radians();
        Vec3::new(d * a.sin(), 0.0, -d * a.cos())
    };
    let cosh = step_length(Stroke::Cosh);
    let full = |s: f32| (s - cosh).abs() < 0.01;
    assert!(full(stepped(&|s| {
        s.dummy(ahead(1.48, 0.0), false);
    })));
    assert!(full(stepped(&|s| {
        s.dummy(ahead(1.4, 28.0), false);
    })));
    assert!(full(stepped(&|s| {
        s.guard(ahead(1.45, -20.0), AwarenessState::Routine);
    })));
    // Q72: a dummy whose centre lies 3° outside the cosh's arc reaches into
    // it with its body (13.3° at 1.3 m), so the blow lands on it and the
    // view steps all the way, without easing back on the way.
    assert!(full(stepped(&|s| {
        s.dummy(ahead(1.3, 33.0), false);
    })));
    for none in [
        &(|s: &mut Stage| {
            s.dummy(ahead(1.55, 0.0), false);
        }) as &dyn Fn(&mut Stage),
        &|s| {
            // Its body ends 1.7° outside the arc.
            s.dummy(ahead(1.3, 45.0), false);
        },
        &|s| {
            s.dummy(ahead(1.2, 0.0), true);
        },
        &|s| {
            s.guard(ahead(1.2, 0.0), AwarenessState::Unconscious);
        },
        &|s| {
            s.guard(ahead(1.2, 0.0), AwarenessState::Dead);
        },
        &|s| {
            // A guard behind a wall.
            s.guard(ahead(1.4, 0.0), AwarenessState::Routine);
            s.add_box(Aabb {
                min: Vec3::new(-2.0, 0.0, -1.0),
                max: Vec3::new(2.0, 3.0, -0.9),
            });
        },
    ] {
        assert_eq!(stepped(none), 0.0);
    }
}

#[test]
fn a_crate_top_just_below_the_crouched_eye_stops_the_step() {
    // Without the clearance in height the camera would slide over the top
    // inside the near plane and show the inside of the crate.
    let crouched = Vec3::new(0.0, 0.88, 0.0);
    let top = Aabb {
        min: Vec3::new(-0.3, 0.0, -1.0),
        max: Vec3::new(0.3, 0.86, -0.4),
    };
    let room = step_room(crouched, Vec3::NEG_Z, &[top], &[]);
    assert!((room - 0.2).abs() < 1e-5, "{room}");
}

#[test]
fn a_swinging_door_leaf_stops_the_step() {
    // A door 0.3 m ahead has just been opened: its collider waits at the open
    // end, while the leaf is still a fifth of the way round. The view stops
    // 0.2 m short of the leaf. The dummy stands 40° to the right, where the
    // line to it passes the leaf's free edge (at 35°) and the rim of its
    // body lies in the arc.
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Blackjack),
        pose: Some(crate::cli::Pose::Swing),
        granted: false,
    });
    stage.dummy(ahead_at(1.3, 40.0), false);
    let spec = DoorSpec {
        id: "test door".to_string(),
        hinge: Vec3::new(-0.45, 0.0, -0.3),
        width: 0.9,
        height: 2.0,
        thickness: 0.05,
        open_angle: -std::f32::consts::FRAC_PI_2,
    };
    stage.world.spawn(Door {
        spec: spec.clone(),
        open: true,
        t: 0.2,
    });
    let step = (0..20).map(|_| stage.frame(0.0)).last().unwrap();
    // Across from the leaf, in the leaf's own frame, the camera keeps the
    // clearance; it still steps where there is room.
    let camera = stage.eye().translation + step;
    let local = spec.rotation(0.2).inverse() * (camera - spec.center(0.2));
    let across = local.z.abs() - spec.thickness * 0.5;
    assert!(across >= STEP_CLEARANCE - 1e-4, "{across} at {camera}");
    assert!(step.length() > 0.15, "{step}");
}

#[test]
fn looking_straight_down_eases_the_view_back_and_steps_no_more() {
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Blackjack),
        pose: Some(crate::cli::Pose::Swing),
        granted: false,
    });
    stage.dummy(Vec3::new(0.0, 0.0, -1.4), false);
    let mut steps: Vec<Vec3> = (0..20).map(|_| stage.frame(0.0)).collect();
    let down = -std::f32::consts::FRAC_PI_2;
    steps.extend((0..20).map(|_| stage.frame_looking(0.0, down)));
    assert!(largest_move(&steps) <= STEP_TOP_SPEED * FRAME * 1.001);
    assert_eq!(*steps.last().unwrap(), Vec3::ZERO);
}

#[test]
fn a_blow_decides_once_when_its_step_begins() {
    let cosh = Blow::at(Stroke::Cosh, 0.0);
    let asked = std::cell::Cell::new(0);
    let dummy = Entity::PLACEHOLDER;
    let at = Aim::At {
        target: dummy,
        ahead: Vec3::NEG_Z,
    };
    let yes = |_: Stroke| {
        asked.set(asked.get() + 1);
        at
    };
    let kept = |_: Stroke, _: Entity| true;
    // No blow, nothing seen; at its very start a cosh has not begun.
    assert_eq!(follow_blow(None, None, yes, kept), None);
    let first = follow_blow(None, Some(&cosh), yes, kept);
    assert_eq!(
        first,
        Some(Seen {
            t: 0.0,
            aim: Aim::Undecided
        })
    );
    assert_eq!(asked.get(), 0);
    // A frame on, it asks once and keeps the answer.
    let later = Blow::at(Stroke::Cosh, 0.05);
    let decided = follow_blow(first, Some(&later), yes, kept);
    assert_eq!(decided, Some(Seen { t: 0.05, aim: at }));
    let held = follow_blow(
        decided,
        Some(&Blow::at(Stroke::Cosh, 0.2)),
        |_| Aim::Nothing,
        kept,
    );
    assert_eq!(held, Some(Seen { t: 0.2, aim: at }));
    assert_eq!(asked.get(), 1);
    // Once its target leaves the arc the aim is lost, and stays lost even
    // if the target comes back.
    let lost = follow_blow(held, Some(&Blow::at(Stroke::Cosh, 0.25)), yes, |_, _| false);
    assert_eq!(lost.unwrap().aim, Aim::Lost);
    let still = follow_blow(lost, Some(&Blow::at(Stroke::Cosh, 0.3)), yes, kept);
    assert_eq!(still.unwrap().aim, Aim::Lost);
    let none = Seen {
        t: 0.3,
        aim: Aim::Nothing,
    };
    let nothing = follow_blow(Some(none), Some(&Blow::at(Stroke::Cosh, 0.35)), yes, kept);
    assert_eq!(nothing.unwrap().aim, Aim::Nothing);
    assert_eq!(asked.get(), 1);
    // A blow whose time runs back is a new one and asks again.
    let next = follow_blow(held, Some(&later), |_| Aim::Nothing, kept);
    assert_eq!(
        next,
        Some(Seen {
            t: 0.05,
            aim: Aim::Nothing
        })
    );
    // A cut waiting wound up has not begun its step; once it cuts, or turns
    // into a thrust, it asks with the stroke it has then.
    let wound = Blow::at(Stroke::Slash { from_right: true }, SLASH_WIND_UP);
    let waiting = follow_blow(None, Some(&wound), |_| unreachable!(), kept);
    assert_eq!(waiting.unwrap().aim, Aim::Undecided);
    let thrust = Blow::at(Stroke::Thrust { from_right: true }, SLASH_WIND_UP + 0.01);
    let mut stroke = None;
    follow_blow(
        waiting,
        Some(&thrust),
        |s| {
            stroke = Some(s);
            at
        },
        kept,
    );
    assert_eq!(stroke, Some(Stroke::Thrust { from_right: true }));
}

#[test]
fn the_step_keeps_a_target_only_inside_the_arc() {
    let eye = Vec3::new(0.0, 1.62, 0.0);
    let north = Quat::IDENTITY;
    let cosh = Stroke::Cosh;
    // The cosh's arc is 30 degrees either side, and a body counts while
    // any part of it lies in the arc (Q72): at 1.0 m it reaches 17.46°
    // beyond its centre, at 3.0 m 5.74°.
    assert!(in_arc(cosh, eye, north, ahead_at(1.0, 47.4)));
    assert!(in_arc(cosh, eye, north, ahead_at(1.0, -47.4)));
    assert!(!in_arc(cosh, eye, north, ahead_at(1.0, 47.5)));
    assert!(!in_arc(cosh, eye, north, ahead_at(1.0, -47.5)));
    assert!(in_arc(cosh, eye, north, ahead_at(3.0, 35.7)));
    assert!(!in_arc(cosh, eye, north, ahead_at(3.0, 35.8)));
    assert!(!in_arc(cosh, eye, north, ahead_at(1.0, 180.0)));
    // The thrust's arc is 15 degrees; the slash's 50.
    let thrust = Stroke::Thrust { from_right: true };
    assert!(in_arc(thrust, eye, north, ahead_at(1.0, 32.4)));
    assert!(!in_arc(thrust, eye, north, ahead_at(1.0, 32.5)));
    let slash = Stroke::Slash { from_right: true };
    assert!(in_arc(slash, eye, north, ahead_at(1.0, 67.4)));
    assert!(!in_arc(slash, eye, north, ahead_at(1.0, 67.5)));
    // Feet right under the eye count as ahead; a view straight down keeps
    // nothing.
    assert!(in_arc(cosh, eye, north, Vec3::ZERO));
    let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    assert!(!in_arc(cosh, eye, down, ahead_at(1.0, 0.0)));
    // The decision names the target the blow would hit and the level view,
    // or nothing: no body in the arc, or a view straight down.
    let free = |_: rr_core::math::V3, _: rr_core::math::V3| true;
    let near = Entity::from_raw_u32(3).unwrap();
    let targets = [
        (
            Entity::PLACEHOLDER,
            target(Kind::Dummy, false, ahead_at(1.4, 10.0)),
        ),
        (near, target(Kind::Guard, false, ahead_at(1.2, -10.0))),
    ];
    let turned = Quat::from_rotation_x(0.3);
    assert_eq!(
        decide(cosh, eye, 0.0, turned, &targets, &free),
        Aim::At {
            target: near,
            ahead: Vec3::NEG_Z
        }
    );
    assert_eq!(decide(cosh, eye, 0.0, down, &targets, &free), Aim::Nothing);
    let behind = Quat::from_rotation_y(std::f32::consts::PI);
    assert_eq!(
        decide(cosh, eye, 0.0, behind, &targets, &free),
        Aim::Nothing
    );
}

#[test]
fn a_target_that_vanishes_mid_blow_lets_the_step_ease_back() {
    let mut stage = Stage::new(ViewModelPin::default());
    let dummy = stage.dummy(ahead_at(1.3, 0.0), false);
    stage.strike(Equip::Blackjack);
    let mut steps = Vec::new();
    for i in 0..60 {
        if i == 8 {
            stage.world.despawn(dummy);
        }
        stage.advance();
        steps.push(stage.frame(0.0));
    }
    assert!(steps[7].length() > 0.0, "{steps:?}");
    for w in steps[8..].windows(2) {
        assert!(w[1].length() <= w[0].length() + 1e-6, "{steps:?}");
    }
    assert_eq!(*steps.last().unwrap(), Vec3::ZERO);
}

#[test]
fn only_the_boxes_of_swinging_doors_give_way_to_their_leaves() {
    let spec = DoorSpec {
        id: "door".to_string(),
        hinge: Vec3::new(-0.45, 0.0, -1.0),
        width: 0.9,
        height: 2.0,
        thickness: 0.05,
        open_angle: -std::f32::consts::FRAC_PI_2,
    };
    let wall = Aabb::from_center(Vec3::new(3.0, 1.0, 0.0), Vec3::ONE);
    let door = |open: bool, t: f32| Door {
        spec: spec.clone(),
        open,
        t,
    };
    let (shut, opened) = (spec.bounds(0.0), spec.bounds(1.0));
    let boxes = [wall, shut, opened];
    // Opening, its box waits at the open end; closing, at the shut end.
    let opening = door(true, 0.4);
    assert_eq!(settled_boxes(&boxes, &[&opening]), vec![wall, shut]);
    let closing = door(false, 0.4);
    assert_eq!(settled_boxes(&boxes, &[&closing]), vec![wall, opened]);
    // At rest, open or shut, its box counts.
    for still in [door(true, 1.0), door(false, 0.0)] {
        assert_eq!(settled_boxes(&boxes, &[&still]), boxes.to_vec());
    }
}

#[test]
fn the_arc_decides_whether_a_blow_has_aim() {
    let eye = Vec3::new(0.0, 1.62, 0.0);
    let free = |_: rr_core::math::V3, _: rr_core::math::V3| true;
    let aim = |stroke: Stroke, feet: Vec3| {
        aimed_at(
            stroke,
            eye,
            0.0,
            Vec3::NEG_Z,
            &[target(Kind::Guard, false, feet)],
            &free,
        )
        .is_some()
    };
    // A slash reaches 1.6 m in 50 degrees either side.
    let slash = Stroke::Slash { from_right: false };
    let at = |d: f32, degrees: f32| {
        let a = degrees.to_radians();
        Vec3::new(d * a.sin(), 0.0, -d * a.cos())
    };
    // A body counts while any part of it lies in the arc (Q72): at 1.0 m
    // it reaches 17.46° beyond its centre.
    assert!(aim(slash, at(1.59, 48.0)));
    assert!(aim(slash, at(1.0, -48.0)));
    assert!(!aim(slash, at(1.61, 0.0)));
    assert!(aim(slash, at(1.0, 52.0)));
    assert!(aim(slash, at(1.0, -67.0)));
    assert!(!aim(slash, at(1.0, 68.0)));
    assert!(!aim(slash, at(1.0, 180.0)));
    // A thrust reaches 1.75 m in 15 degrees either side.
    let thrust = Stroke::Thrust { from_right: true };
    assert!(aim(thrust, at(1.74, 14.0)));
    assert!(!aim(thrust, at(1.76, 0.0)));
    assert!(aim(thrust, at(1.0, 32.0)));
    assert!(!aim(thrust, at(1.0, 33.0)));
    // A wall in the line, nothing to hit.
    let walled = aimed_at(
        thrust,
        eye,
        0.0,
        Vec3::NEG_Z,
        &[target(Kind::Guard, false, at(1.5, 0.0))],
        &|_, _| false,
    );
    assert_eq!(walled, None);
}

#[test]
fn a_step_moves_at_its_top_speed_and_faster_only_to_keep_clear() {
    let open = |_: Vec3| f32::MAX;
    // Towards the target by at most the top speed, then there.
    let half = next_offset(Vec3::ZERO, Vec3::NEG_Z * 0.4, 0.05, open);
    assert!(half.abs_diff_eq(Vec3::NEG_Z * 0.05, 1e-6), "{half}");
    let there = next_offset(Vec3::NEG_Z * 0.38, Vec3::NEG_Z * 0.4, 0.05, open);
    assert!(there.abs_diff_eq(Vec3::NEG_Z * 0.4, 1e-6), "{there}");
    // A step that would leave the room is cut to it at once.
    let walled = next_offset(Vec3::NEG_Z * 0.4, Vec3::NEG_Z * 0.4, 0.05, |_| 0.1);
    assert!(walled.abs_diff_eq(Vec3::NEG_Z * 0.1, 1e-6), "{walled}");
    // Back at the eye it stays there.
    assert_eq!(
        next_offset(Vec3::NEG_Z * 0.01, Vec3::ZERO, 0.05, open),
        Vec3::ZERO
    );
    assert_eq!(
        next_offset(Vec3::ZERO, Vec3::ZERO, 0.05, |_| unreachable!()),
        Vec3::ZERO
    );
}

#[test]
fn without_a_camera_the_step_does_nothing() {
    let mut stage = Stage::new(ViewModelPin::default());
    stage.world.despawn(stage.camera);
    stage.strike(Equip::Blackjack);
    stage.world.run_system_once(step_view).unwrap();
    assert_eq!(*stage.world.resource::<ViewStep>(), ViewStep::default());
}

// --- Second swing review --------------------------------------------------

/// Where a body stands `d` metres from the eye of a player at the origin
/// looking north, `degrees` to the right.
fn ahead_at(d: f32, degrees: f32) -> Vec3 {
    let a = degrees.to_radians();
    Vec3::new(d * a.sin(), 0.0, -d * a.cos())
}

#[test]
fn a_body_just_beyond_the_reach_gives_no_step() {
    // Review 2, #2: a miss is silent, so a step for a body the blow cannot
    // reach would tell the player that someone stands in the dark. The cosh
    // reaches 1.5 m: a dummy at 1.55 m gives no step, one at 1.45 m does.
    let most = |feet: Vec3| {
        let mut stage = Stage::new(ViewModelPin::default());
        stage.dummy(feet, false);
        let steps = stage.play(Equip::Blackjack, |_| 0.0);
        steps.iter().map(|s| s.length()).fold(0.0_f32, f32::max)
    };
    assert_eq!(most(ahead_at(1.55, 0.0)), 0.0);
    assert!((most(ahead_at(1.45, 0.0)) - step_length(Stroke::Cosh)).abs() < 0.01);
}

#[test]
fn the_aim_counts_the_feet_where_they_last_stood() {
    // Review 2, #3: in a jump the arc's rule measures heights from the last
    // ground contact. A thrust reaches 1.75 m on level ground but only 1.6 m
    // in the height band; a guard on the ground 1.7 m ahead of a player 0.4 m
    // up in a jump stands on the player's level by the last contact.
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Sword),
        pose: Some(crate::cli::Pose::Thrust),
        granted: false,
    });
    stage.guard(ahead_at(1.7, 0.0), AwarenessState::Routine);
    {
        let mut player = stage.world.resource_mut::<PlayerState>();
        player.body.position.y = 0.4;
        player.previous.y = 0.4;
    }
    let step = (0..20).map(|_| stage.frame(0.0)).last().unwrap();
    let thrust = step_length(Stroke::Thrust { from_right: true });
    assert!((step.length() - thrust).abs() < 1e-4, "{step}");
}

#[test]
fn a_flick_away_from_the_target_eases_the_step_back_along_its_own_line() {
    // Review 2, #4: the step keeps the direction it was decided in, and once
    // the target leaves the arc it eases back; it never lurches at nothing.
    let mut stage = Stage::new(ViewModelPin::default());
    stage.dummy(ahead_at(1.3, 0.0), false);
    let turn = |i: usize| (i.saturating_sub(6) as f32 * 0.3).min(std::f32::consts::PI);
    let steps = stage.play(Equip::Blackjack, turn);
    let most = STEP_TOP_SPEED * FRAME;
    assert!(largest_move(&steps) <= most * 1.001, "{steps:?}");
    for s in &steps {
        assert!(s.x.abs() < 1e-5 && s.z <= 0.0, "{s} leaves its line");
    }
    // The cosh's arc is 30 degrees either side, and the dummy's body at
    // 1.3 m reaches 13.34° beyond its centre (Q72): from the frame the view
    // has turned that far, the step only comes back.
    let gone = (0..60)
        .find(|i| turn(*i) > (30.0_f32 + 13.34).to_radians())
        .unwrap();
    assert!(steps[gone - 1].length() > 0.0, "{steps:?}");
    for w in steps[gone..].windows(2) {
        assert!(w[1].length() <= w[0].length() + 1e-6, "{steps:?}");
    }
    assert_eq!(*steps.last().unwrap(), Vec3::ZERO);
}

#[test]
fn a_door_that_swings_shut_limits_the_step_by_its_leaf_not_its_collider() {
    // Review 2, #5: a door's collider jumps to the end of its swing at once.
    // A door 0.4 m ahead has just begun to close: its collider already
    // blocks the way, its leaf still stands open to the left. The view
    // steps as far as the leaf allows.
    let mut stage = Stage::new(ViewModelPin {
        equip: Some(Equip::Blackjack),
        pose: Some(crate::cli::Pose::Swing),
        granted: false,
    });
    stage.dummy(ahead_at(1.45, 28.0), false);
    let spec = DoorSpec {
        id: "closing door".to_string(),
        hinge: Vec3::new(-0.9, 0.0, -0.4),
        width: 0.9,
        height: 2.0,
        thickness: 0.05,
        open_angle: -std::f32::consts::FRAC_PI_2,
    };
    let shut = spec.bounds(0.0);
    stage.world.spawn((
        Door {
            spec: spec.clone(),
            open: false,
            t: 0.9,
        },
        crate::level::Collider {
            half_extents: (shut.max - shut.min) * 0.5,
            stuff: crate::level::blueprint::Stuff::Wood,
        },
        Transform::from_translation(shut.center()),
    ));
    stage.add_box(Aabb::from_center(
        shut.center(),
        (shut.max - shut.min) * 0.5,
    ));
    let step = (0..20).map(|_| stage.frame(0.0)).last().unwrap();
    let cosh = step_length(Stroke::Cosh);
    assert!((step.length() - cosh).abs() < 1e-4, "{step}");
    // Once the door has shut, its collider limits the step again.
    stage
        .world
        .query::<&mut Door>()
        .single_mut(&mut stage.world)
        .unwrap()
        .t = 0.0;
    let step = stage.frame(0.0);
    assert!(
        (step.length() - (0.4 - 0.025 - STEP_CLEARANCE)).abs() < 1e-4,
        "{step}"
    );
}

#[test]
fn every_body_the_step_aims_at_it_keeps() {
    // Review 3, #2: the decision and the keeping judge the arc alike, with
    // the body's margin of the rule (Q72). A body found only by its rim is
    // kept, so the step does not turn back on the next frame.
    let eye = Vec3::new(0.0, 1.62, 0.0);
    let free = |_: rr_core::math::V3, _: rr_core::math::V3| true;
    let mut rim = 0;
    for stroke in STROKES {
        let half = strike(stroke).half_arc();
        for ground in [0.4, 0.7, 1.0, 1.3, 1.45] {
            for tenth in -900..=900 {
                let degrees = tenth as f32 / 10.0;
                let feet = ahead_at(ground, degrees);
                let body = [target(Kind::Guard, false, feet)];
                let aimed = aimed_at(stroke, eye, 0.0, Vec3::NEG_Z, &body, &free).is_some();
                let kept = in_arc(stroke, eye, Quat::IDENTITY, feet);
                assert_eq!(aimed, kept, "{stroke:?} at {ground} m, {degrees}°");
                rim += usize::from(aimed && degrees.abs() > half);
            }
        }
    }
    assert!(rim > 0, "some bodies are found only by their rim");
}

#[test]
fn a_leaf_still_opening_hides_what_stands_behind_it() {
    // Final review, #3: the line of the blow meets a door leaf where it is
    // drawn. A door 0.3 m ahead is a fifth of the way open, its collider
    // already at the open end: the dummy straight behind the leaf is out of
    // the blow's line, so the view does not step. With the leaf all the way
    // open, it steps.
    for (t, steps) in [(0.2, false), (1.0, true)] {
        let mut stage = Stage::new(ViewModelPin {
            equip: Some(Equip::Blackjack),
            pose: Some(crate::cli::Pose::Swing),
            granted: false,
        });
        stage.dummy(Vec3::new(0.0, 0.0, -1.4), false);
        let spec = DoorSpec {
            id: "opening door".to_string(),
            hinge: Vec3::new(-0.45, 0.0, -0.3),
            width: 0.9,
            height: 2.0,
            thickness: 0.05,
            open_angle: -std::f32::consts::FRAC_PI_2,
        };
        let open = spec.bounds(1.0);
        stage.world.spawn((
            Door {
                spec,
                open: true,
                t,
            },
            crate::level::Collider {
                half_extents: (open.max - open.min) * 0.5,
                stuff: crate::level::blueprint::Stuff::Wood,
            },
            Transform::from_translation(open.center()),
        ));
        stage.add_box(open);
        let step = (0..20).map(|_| stage.frame(0.0)).last().unwrap();
        assert_eq!(step.length() > 0.1, steps, "open {t}: {step}");
    }
}

#[test]
fn the_step_sees_each_guard_from_his_own_eyes() {
    // Final review, #2: the blow judges the line to a guard's own eyes
    // (`guards::eye_of`), and so does the step. A wall 0.1 m thick before a
    // guard 1.4 m ahead ends between the line to his eyes and the line to
    // the eyes of the 1.8 m reference body: it hides short Ottokar, whose
    // eyes are lower, and leaves tall Gerald's free, whose eyes are higher.
    for (body, seen) in [(OTTOKAR, false), (GERALD, true)] {
        let mut stage = Stage::new(ViewModelPin::default());
        stage.guard_of(Vec3::new(0.0, 0.0, -1.4), AwarenessState::Routine, body);
        let eye = stage.eye().translation.y;
        let at_wall = |height: f32| eye + (height - eye) * (1.3 / 1.4);
        let top = f32::midpoint(at_wall(eye_height(&body)), at_wall(EYES));
        stage.add_box(Aabb {
            min: Vec3::new(-1.0, 0.0, -1.35),
            max: Vec3::new(1.0, top, -1.25),
        });
        let steps = stage.play(Equip::Blackjack, |_| 0.0);
        let most = steps.iter().map(|s| s.length()).fold(0.0_f32, f32::max);
        assert_eq!(most > 0.0, seen, "height {}: {most}", body.height);
    }
}
