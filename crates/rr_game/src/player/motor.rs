// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-free first-person movement rules.
//!
//! [`step`] advances a [`Body`] by one fixed time step from a [`MoveInput`]
//! against a [`CollisionWorld`]. It handles walking, sprinting, crouching
//! (with a safe stand-up check), gravity, jumping, step-up, mantling onto
//! ledges and ladder climbing. Nothing here touches the engine, so every rule
//! is covered by small unit tests.

use crate::collision::{Aabb, Capsule, CollisionWorld, SKIN};
use bevy::math::{Vec2, Vec3};

/// Whether the player stands or crouches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stance {
    /// Full height.
    #[default]
    Standing,
    /// Reduced height, quieter and slower.
    Crouching,
}

/// What the body is doing this step; drives noise and the HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motion {
    /// Not moving on the ground.
    #[default]
    Idle,
    /// Moving while crouched.
    Sneaking,
    /// Normal walking speed.
    Walking,
    /// Sprinting.
    Running,
    /// In the air.
    Airborne,
    /// On a ladder.
    Climbing,
    /// Pulling up onto a ledge.
    Mantling,
}

/// Tunable movement numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveParams {
    /// Capsule radius in metres.
    pub radius: f32,
    /// Standing height in metres.
    pub stand_height: f32,
    /// Crouched height in metres.
    pub crouch_height: f32,
    /// Eye height above the feet while standing.
    pub stand_eye: f32,
    /// Eye height above the feet while crouched.
    pub crouch_eye: f32,
    /// Walking speed in m/s.
    pub walk_speed: f32,
    /// Sprinting speed in m/s.
    pub sprint_speed: f32,
    /// Crouched speed in m/s.
    pub crouch_speed: f32,
    /// Ground acceleration in m/s².
    pub ground_accel: f32,
    /// Air acceleration in m/s².
    pub air_accel: f32,
    /// Gravity in m/s² (positive number, pulls down).
    pub gravity: f32,
    /// Upward speed given by a jump in m/s.
    pub jump_speed: f32,
    /// Highest step climbed without jumping.
    pub step_height: f32,
    /// Highest ledge (above the feet) that can be mantled.
    pub mantle_height: f32,
    /// Duration of a mantle in seconds.
    pub mantle_time: f32,
    /// Ladder climbing speed in m/s.
    pub climb_speed: f32,
    /// Distance below the feet within which the body snaps to the ground.
    pub snap_distance: f32,
    /// Upper bound in m/s on the body's speed where it has a hold: its
    /// ground speed on the ground and at a take-off from it, its whole
    /// speed on a ladder and the ground speed of a kick off it. In the air
    /// it is left alone, so a leap is never braked mid-flight. Infinite:
    /// no bound (a drawn bow sets one, see `crate::player::SpeedCap`).
    pub speed_cap: f32,
}

impl Default for MoveParams {
    fn default() -> Self {
        Self {
            radius: 0.3,
            stand_height: 1.75,
            crouch_height: 1.0,
            stand_eye: 1.62,
            crouch_eye: 0.88,
            walk_speed: 3.0,
            sprint_speed: 5.5,
            crouch_speed: 1.6,
            ground_accel: 30.0,
            air_accel: 6.0,
            gravity: 9.81,
            jump_speed: 4.6,
            step_height: 0.35,
            mantle_height: 1.6,
            mantle_time: 0.55,
            climb_speed: 2.0,
            snap_distance: 0.2,
            speed_cap: f32::INFINITY,
        }
    }
}

impl MoveParams {
    /// Collision capsule for a stance.
    pub fn capsule(&self, stance: Stance) -> Capsule {
        let height = match stance {
            Stance::Standing => self.stand_height,
            Stance::Crouching => self.crouch_height,
        };
        Capsule {
            radius: self.radius,
            height,
        }
    }

    /// Eye height above the feet for a stance.
    pub fn eye_height(&self, stance: Stance) -> f32 {
        match stance {
            Stance::Standing => self.stand_eye,
            Stance::Crouching => self.crouch_eye,
        }
    }
}

/// Player intent for one step, already mapped from raw input.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoveInput {
    /// Local move direction: `x` right, `y` forward, each in `-1..=1`.
    pub axis: Vec2,
    /// View yaw in radians (0 looks towards -Z, positive turns left).
    pub yaw: f32,
    /// Jump was pressed since the last step.
    pub jump: bool,
    /// The player wants to crouch.
    pub crouch: bool,
    /// Sprint is held.
    pub sprint: bool,
}

/// An in-progress mantle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mantle {
    /// Feet position when the mantle started.
    pub from: Vec3,
    /// Feet position on top of the ledge.
    pub to: Vec3,
    /// Seconds elapsed.
    pub elapsed: f32,
}

/// A ladder volume: inside it, forward/back input climbs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LadderVolume {
    /// Space in which climbing is possible.
    pub bounds: Aabb,
}

/// The simulated player body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Point under the feet.
    pub position: Vec3,
    /// Velocity in m/s.
    pub velocity: Vec3,
    /// Current stance.
    pub stance: Stance,
    /// Standing on walkable ground.
    pub grounded: bool,
    /// Holding on to a ladder.
    pub climbing: bool,
    /// Active mantle, if any.
    pub mantle: Option<Mantle>,
    /// What the body did in the last step.
    pub motion: Motion,
    /// Just put here (a level start or a load): the next step looks whether
    /// it stands on the ground, which is no landing.
    pub placed: bool,
    /// Height of the feet where the last hold on a ladder ended, until the
    /// body stands or climbs again. Coming down at most a step below it is
    /// stepping off, not a landing (BUG-007).
    pub let_go: Option<f32>,
}

impl Body {
    /// A standing body at rest.
    pub fn at(position: Vec3) -> Self {
        Self {
            position,
            velocity: Vec3::ZERO,
            stance: Stance::Standing,
            grounded: false,
            climbing: false,
            mantle: None,
            motion: Motion::Idle,
            placed: true,
            let_go: None,
        }
    }

    /// Horizontal speed in m/s.
    pub fn horizontal_speed(&self) -> f32 {
        Vec2::new(self.velocity.x, self.velocity.z).length()
    }
}

/// Things that happened during a step, for noise and feedback.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StepEvents {
    /// The body left the ground by jumping.
    pub jumped: bool,
    /// The body touched down; value is the downward speed at impact.
    pub landed: Option<f32>,
    /// A mantle started.
    pub mantled: bool,
    /// A stand-up was requested but blocked by an obstruction.
    pub stand_blocked: bool,
}

/// Forward direction on the ground plane for a yaw angle.
pub fn forward_from_yaw(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// Right direction on the ground plane for a yaw angle.
pub fn right_from_yaw(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, -yaw.sin())
}

/// Moves `current` towards `target` by at most `max_delta`.
pub fn approach(current: Vec3, target: Vec3, max_delta: f32) -> Vec3 {
    let diff = target - current;
    let len = diff.length();
    if len <= max_delta {
        target
    } else {
        current + diff / len * max_delta
    }
}

/// `v` with its part over the ground at most `cap` long; its height part
/// stays.
pub fn cap_ground(v: Vec3, cap: f32) -> Vec3 {
    let ground = Vec2::new(v.x, v.z).clamp_length_max(cap);
    Vec3::new(ground.x, v.y, ground.y)
}

/// Classifies motion from the body's state and horizontal speed.
pub fn classify_motion(body: &Body, sprinting: bool) -> Motion {
    if body.mantle.is_some() {
        Motion::Mantling
    } else if body.climbing {
        Motion::Climbing
    } else if !body.grounded {
        Motion::Airborne
    } else if body.horizontal_speed() < 0.2 {
        Motion::Idle
    } else if body.stance == Stance::Crouching {
        Motion::Sneaking
    } else if sprinting {
        Motion::Running
    } else {
        Motion::Walking
    }
}

/// Resolves the wanted stance, refusing to stand where there is no headroom.
/// Returns the stance and whether a stand-up was blocked.
pub fn resolve_stance(
    world: &CollisionWorld,
    params: &MoveParams,
    position: Vec3,
    current: Stance,
    want_crouch: bool,
) -> (Stance, bool) {
    if want_crouch {
        return (Stance::Crouching, false);
    }
    if current == Stance::Standing {
        return (Stance::Standing, false);
    }
    if world.overlaps(position, params.capsule(Stance::Standing)) {
        (Stance::Crouching, true)
    } else {
        (Stance::Standing, false)
    }
}

/// The ladder whose volume holds the body's centre, if any.
pub fn ladder_at(ladders: &[LadderVolume], center: Vec3) -> Option<&LadderVolume> {
    ladders.iter().find(|l| l.bounds.contains(center))
}

/// True when `center` lies above the top of a ladder volume whose footprint
/// holds it: the body left that ladder at its top, not off its side.
fn above_a_ladder_top(ladders: &[LadderVolume], center: Vec3) -> bool {
    ladders
        .iter()
        .any(|l| l.bounds.contains_xz(center) && center.y > l.bounds.max.y)
}

/// Advances the body by one fixed step.
pub fn step(
    body: &mut Body,
    input: &MoveInput,
    world: &CollisionWorld,
    ladders: &[LadderVolume],
    params: &MoveParams,
    dt: f32,
) -> StepEvents {
    let mut events = StepEvents::default();

    if let Some(mut mantle) = body.mantle {
        advance_mantle(body, &mut mantle, params, dt);
        body.motion = classify_motion(body, false);
        return events;
    }

    let (stance, blocked) = resolve_stance(world, params, body.position, body.stance, input.crouch);
    body.stance = stance;
    events.stand_blocked = blocked;
    let capsule = params.capsule(body.stance);
    if std::mem::take(&mut body.placed) {
        body.grounded = world
            .ground_gap(body.position, capsule, SKIN * 4.0)
            .is_some();
    }

    let forward = forward_from_yaw(input.yaw);
    let right = right_from_yaw(input.yaw);
    let axis = input.axis.clamp_length_max(1.0);
    let wish = right * axis.x + forward * axis.y;

    let center = body.position + Vec3::Y * (capsule.height * 0.5);
    let ladder = ladder_at(ladders, center);
    let was_grounded = body.grounded;
    let was_climbing = body.climbing;
    if body.grounded {
        // The cap holds at once where he stands, and so for a take-off
        // from there too; in the air his speed is left alone.
        body.velocity = cap_ground(body.velocity, params.speed_cap);
    }

    if input.jump
        && (body.grounded || ladder.is_some())
        && let Some(target) = world.find_ledge(
            body.position,
            capsule,
            forward,
            params.step_height,
            params.mantle_height,
        )
    {
        body.mantle = Some(Mantle {
            from: body.position,
            to: target,
            elapsed: 0.0,
        });
        body.velocity = Vec3::ZERO;
        body.grounded = false;
        body.climbing = false;
        body.motion = Motion::Mantling;
        events.mantled = true;
        return events;
    }

    body.climbing = ladder.is_some() && !(input.jump || (was_grounded && axis.y <= 0.0));
    if body.climbing {
        // Forward climbs (and leans into the rungs so the body steps off on
        // top), back descends straight down; sideways input still nudges.
        let push = forward * axis.y.max(0.0) + right * axis.x;
        let horizontal = push * (params.crouch_speed * 0.5);
        body.velocity = Vec3::new(horizontal.x, axis.y * params.climb_speed, horizontal.z)
            .clamp_length_max(params.speed_cap);
    } else {
        let max_speed = match (body.stance, input.sprint) {
            (Stance::Crouching, _) => params.crouch_speed,
            (Stance::Standing, true) => params.sprint_speed,
            (Stance::Standing, false) => params.walk_speed,
        };
        let target = wish * max_speed;
        let accel = if body.grounded {
            params.ground_accel
        } else {
            params.air_accel
        };
        // At the top of a climb he steps off at his own pace; off its side
        // the air only slowly changes his speed.
        let horizontal =
            if was_climbing && body.velocity.y > 0.0 && above_a_ladder_top(ladders, center) {
                target
            } else {
                approach(
                    Vec3::new(body.velocity.x, 0.0, body.velocity.z),
                    target,
                    accel * dt,
                )
            };
        body.velocity.x = horizontal.x;
        body.velocity.z = horizontal.z;
        if input.jump && body.grounded {
            body.velocity.y = params.jump_speed;
            body.grounded = false;
            events.jumped = true;
        } else if ladder.is_some() && input.jump {
            // Kick away from the ladder.
            body.velocity = cap_ground(-forward * 2.0, params.speed_cap) + Vec3::Y * 1.5;
        } else {
            if was_climbing {
                // The hold ends (at the top, or off the side): the climb's
                // speed does not throw him up (BUG-007).
                body.velocity.y = body.velocity.y.min(0.0);
                body.let_go = Some(body.position.y);
            }
            body.velocity.y -= params.gravity * dt;
        }
    }

    let fall_speed = -body.velocity.y;
    let start = body.position;
    let slide = world.move_and_slide(start, capsule, body.velocity, dt);
    let mut position = slide.position;
    let mut velocity = slide.velocity;

    if was_grounded && slide.wall_normal.is_some() && !events.jumped {
        let delta = Vec3::new(body.velocity.x, 0.0, body.velocity.z) * dt;
        let plain = Vec3::new(position.x - start.x, 0.0, position.z - start.z).length();
        if let Some(stepped) = world.try_step_up(start, capsule, delta, params.step_height, plain) {
            position = stepped;
            velocity = Vec3::new(body.velocity.x, 0.0, body.velocity.z);
        }
    }

    let mut grounded = slide.hit_floor && velocity.y <= 0.0;
    if !grounded && was_grounded && !events.jumped && !body.climbing && velocity.y <= 0.0 {
        // Stay glued to the ground when walking down small steps.
        if let Some(gap) = world.ground_gap(position, capsule, params.snap_distance) {
            position.y -= gap - SKIN;
            grounded = true;
        }
    }
    if !grounded && velocity.y <= 0.0 {
        grounded = world.ground_gap(position, capsule, SKIN * 4.0).is_some();
    }
    if grounded {
        velocity.y = 0.0;
        let stepped_off = body
            .let_go
            .is_some_and(|y| y - position.y <= params.step_height);
        if !was_grounded && !body.climbing && !stepped_off {
            events.landed = Some(fall_speed.max(0.0));
        }
    }

    if grounded || body.climbing {
        body.let_go = None;
    }
    body.position = position;
    body.velocity = velocity;
    body.grounded = grounded;
    body.motion = classify_motion(body, input.sprint);
    events
}

/// Moves a mantle forward: first straight up, then over the ledge.
fn advance_mantle(body: &mut Body, mantle: &mut Mantle, params: &MoveParams, dt: f32) {
    mantle.elapsed += dt;
    let t = (mantle.elapsed / params.mantle_time).min(1.0);
    let lift_share = 0.6;
    let raised = Vec3::new(mantle.from.x, mantle.to.y, mantle.from.z);
    body.position = if t < lift_share {
        mantle.from.lerp(raised, t / lift_share)
    } else {
        raised.lerp(mantle.to, (t - lift_share) / (1.0 - lift_share))
    };
    body.velocity = Vec3::ZERO;
    if t >= 1.0 {
        body.mantle = None;
        body.grounded = true;
    } else {
        body.mantle = Some(*mantle);
    }
}

/// Seconds between footsteps for a motion, or `None` when silent.
pub fn footstep_interval(motion: Motion) -> Option<f32> {
    match motion {
        Motion::Sneaking => Some(0.75),
        Motion::Walking => Some(0.55),
        Motion::Running => Some(0.34),
        Motion::Climbing => Some(0.6),
        Motion::Idle | Motion::Airborne | Motion::Mantling => None,
    }
}

/// Advances the footstep timer. Returns the new timer and whether a step
/// sounded during this tick.
pub fn advance_footsteps(timer: f32, motion: Motion, dt: f32) -> (f32, bool) {
    match footstep_interval(motion) {
        None => (0.0, false),
        Some(interval) => {
            let t = timer + dt;
            if t >= interval {
                (t - interval, true)
            } else {
                (t, false)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn floor() -> Aabb {
        Aabb::from_center(Vec3::new(0.0, -0.5, 0.0), Vec3::new(30.0, 0.5, 30.0))
    }

    fn flat_world() -> CollisionWorld {
        CollisionWorld::new(vec![floor()])
    }

    fn near(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() < tol
    }

    fn settle(body: &mut Body, world: &CollisionWorld, input: &MoveInput, steps: usize) {
        let p = MoveParams::default();
        for _ in 0..steps {
            step(body, input, world, &[], &p, DT);
        }
    }

    fn forward_input() -> MoveInput {
        MoveInput {
            axis: Vec2::Y,
            ..MoveInput::default()
        }
    }

    #[test]
    fn params_map_stances() {
        let p = MoveParams::default();
        assert!(near(p.capsule(Stance::Standing).height, 1.75, 1e-6));
        assert!(near(p.capsule(Stance::Crouching).height, 1.0, 1e-6));
        assert!(near(p.capsule(Stance::Crouching).radius, 0.3, 1e-6));
        assert!(near(p.eye_height(Stance::Standing), 1.62, 1e-6));
        assert!(near(p.eye_height(Stance::Crouching), 0.88, 1e-6));
        // Crouched body fits the 1.1 m tunnel of the practice yard.
        assert!(p.crouch_height < 1.1);
    }

    #[test]
    fn yaw_directions() {
        assert!(forward_from_yaw(0.0).abs_diff_eq(Vec3::NEG_Z, 1e-6));
        assert!(right_from_yaw(0.0).abs_diff_eq(Vec3::X, 1e-6));
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(forward_from_yaw(quarter).abs_diff_eq(Vec3::NEG_X, 1e-6));
        assert!(right_from_yaw(quarter).abs_diff_eq(Vec3::NEG_Z, 1e-6));
    }

    #[test]
    fn approach_clamps_the_change() {
        assert_eq!(approach(Vec3::ZERO, Vec3::X * 2.0, 0.5), Vec3::X * 0.5);
        assert_eq!(approach(Vec3::ZERO, Vec3::X * 0.2, 0.5), Vec3::X * 0.2);
    }

    #[test]
    fn body_basics() {
        let mut b = Body::at(Vec3::ONE);
        assert_eq!(b.position, Vec3::ONE);
        assert_eq!(b.stance, Stance::Standing);
        assert!(!b.grounded);
        b.velocity = Vec3::new(3.0, 9.0, 4.0);
        assert!(near(b.horizontal_speed(), 5.0, 1e-6));
    }

    #[test]
    fn motion_classification_covers_every_state() {
        let mut b = Body::at(Vec3::ZERO);
        assert_eq!(classify_motion(&b, false), Motion::Airborne);
        b.grounded = true;
        assert_eq!(classify_motion(&b, false), Motion::Idle);
        b.velocity = Vec3::X * 2.0;
        assert_eq!(classify_motion(&b, false), Motion::Walking);
        assert_eq!(classify_motion(&b, true), Motion::Running);
        b.stance = Stance::Crouching;
        assert_eq!(classify_motion(&b, true), Motion::Sneaking);
        b.climbing = true;
        assert_eq!(classify_motion(&b, false), Motion::Climbing);
        b.mantle = Some(Mantle {
            from: Vec3::ZERO,
            to: Vec3::Y,
            elapsed: 0.0,
        });
        assert_eq!(classify_motion(&b, false), Motion::Mantling);
    }

    #[test]
    fn a_body_put_on_the_ground_stands_there_without_landing() {
        let world = flat_world();
        let p = MoveParams::default();
        // On the floor, and a hair above it as saves may round it.
        for y in [0.0, SKIN, SKIN * 3.0] {
            let mut body = Body::at(Vec3::new(0.0, y, 0.0));
            let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
            assert_eq!(e.landed, None, "{y}");
            assert!(body.grounded, "{y}");
            let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
            assert_eq!(e.landed, None, "{y}, second step");
        }
    }

    #[test]
    fn falls_and_lands_with_impact_speed() {
        let world = flat_world();
        let mut body = Body::at(Vec3::new(0.0, 1.0, 0.0));
        let p = MoveParams::default();
        let mut landed = None;
        for _ in 0..120 {
            let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
            if e.landed.is_some() {
                landed = e.landed;
                break;
            }
        }
        let impact = landed.expect("should land");
        // v = sqrt(2 g h) ≈ 4.43 m/s for a 1 m drop.
        assert!(near(impact, 4.43, 0.25), "{impact}");
        assert!(body.grounded);
        assert!(near(body.position.y, 0.0, 0.01));
        assert_eq!(body.velocity.y, 0.0);
        assert_eq!(body.motion, Motion::Idle);
    }

    #[test]
    fn walking_reaches_walk_speed_and_sprinting_is_faster() {
        let world = flat_world();
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &forward_input(), 60);
        assert!(near(body.horizontal_speed(), 3.0, 1e-3));
        assert!(body.velocity.z < 0.0);
        assert_eq!(body.motion, Motion::Walking);
        let sprint = MoveInput {
            sprint: true,
            ..forward_input()
        };
        settle(&mut body, &world, &sprint, 60);
        assert!(near(body.horizontal_speed(), 5.5, 1e-3));
        assert_eq!(body.motion, Motion::Running);
    }

    #[test]
    fn diagonal_input_is_not_faster() {
        let world = flat_world();
        let mut body = Body::at(Vec3::ZERO);
        let diag = MoveInput {
            axis: Vec2::new(1.0, 1.0),
            ..MoveInput::default()
        };
        settle(&mut body, &world, &diag, 60);
        assert!(near(body.horizontal_speed(), 3.0, 1e-3));
    }

    #[test]
    fn movement_is_frame_rate_independent() {
        let world = flat_world();
        let p = MoveParams::default();
        let mut a = Body::at(Vec3::ZERO);
        let mut b = Body::at(Vec3::ZERO);
        for _ in 0..60 {
            step(&mut a, &forward_input(), &world, &[], &p, 1.0 / 60.0);
        }
        for _ in 0..120 {
            step(&mut b, &forward_input(), &world, &[], &p, 1.0 / 120.0);
        }
        assert!(
            a.position.distance(b.position) < 0.03,
            "{} vs {}",
            a.position,
            b.position
        );
    }

    #[test]
    fn jump_rises_and_lands() {
        let world = flat_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &MoveInput::default(), 2);
        assert!(body.grounded);
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        let e = step(&mut body, &jump, &world, &[], &p, DT);
        assert!(e.jumped);
        assert!(!body.grounded);
        assert_eq!(body.motion, Motion::Airborne);
        let mut peak: f32 = 0.0;
        let mut landed = false;
        for _ in 0..120 {
            let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
            peak = peak.max(body.position.y);
            if e.landed.is_some() {
                landed = true;
                break;
            }
        }
        assert!(landed);
        // h = v² / 2g ≈ 1.08 m
        assert!(near(peak, 1.08, 0.06), "{peak}");
    }

    #[test]
    fn cannot_jump_in_the_air() {
        let world = flat_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 3.0, 0.0));
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        let e = step(&mut body, &jump, &world, &[], &p, DT);
        assert!(!e.jumped);
        assert!(body.velocity.y < 0.0);
    }

    fn tunnel_world() -> CollisionWorld {
        // A roof slab with 1.1 m clearance over the origin.
        let roof = Aabb::from_center(Vec3::new(0.0, 1.3, 0.0), Vec3::new(1.0, 0.2, 1.0));
        CollisionWorld::new(vec![floor(), roof])
    }

    #[test]
    fn crouching_is_always_allowed_and_slower() {
        let world = flat_world();
        let mut body = Body::at(Vec3::ZERO);
        let crouch_walk = MoveInput {
            crouch: true,
            sprint: true,
            ..forward_input()
        };
        settle(&mut body, &world, &crouch_walk, 60);
        assert_eq!(body.stance, Stance::Crouching);
        assert!(near(body.horizontal_speed(), 1.6, 1e-3));
        assert_eq!(body.motion, Motion::Sneaking);
    }

    #[test]
    fn standing_up_under_a_low_roof_is_refused() {
        let world = tunnel_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::ZERO);
        body.stance = Stance::Crouching;
        body.grounded = true;
        let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
        assert!(e.stand_blocked);
        assert_eq!(body.stance, Stance::Crouching);
        // Out from under the roof, standing works again.
        body.position = Vec3::new(3.0, 0.0, 0.0);
        let e = step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
        assert!(!e.stand_blocked);
        assert_eq!(body.stance, Stance::Standing);
    }

    #[test]
    fn resolve_stance_cases() {
        let world = tunnel_world();
        let p = MoveParams::default();
        assert_eq!(
            resolve_stance(&world, &p, Vec3::ZERO, Stance::Standing, true),
            (Stance::Crouching, false)
        );
        assert_eq!(
            resolve_stance(
                &world,
                &p,
                Vec3::new(5.0, 0.0, 0.0),
                Stance::Standing,
                false
            ),
            (Stance::Standing, false)
        );
        assert_eq!(
            resolve_stance(&world, &p, Vec3::ZERO, Stance::Crouching, false),
            (Stance::Crouching, true)
        );
    }

    #[test]
    fn a_standing_body_cannot_walk_into_the_tunnel_but_a_crouched_one_can() {
        let world = tunnel_world();
        let p = MoveParams::default();
        let start = Vec3::new(2.0, 0.0, 0.0);
        let walk_west = MoveInput {
            axis: Vec2::Y,
            yaw: std::f32::consts::FRAC_PI_2,
            ..MoveInput::default()
        };
        let mut standing = Body::at(start);
        for _ in 0..120 {
            step(&mut standing, &walk_west, &world, &[], &p, DT);
        }
        assert!(standing.position.x > 1.0 + 0.29, "{}", standing.position.x);
        let crouched = MoveInput {
            crouch: true,
            ..walk_west
        };
        let mut sneaking = Body::at(start);
        for _ in 0..120 {
            step(&mut sneaking, &crouched, &world, &[], &p, DT);
        }
        assert!(sneaking.position.x < 0.0, "{}", sneaking.position.x);
        assert!(near(sneaking.position.y, 0.0, 0.01));
    }

    #[test]
    fn walks_up_a_small_step() {
        let step_box = Aabb::from_center(Vec3::new(0.0, 0.15, -2.0), Vec3::new(2.0, 0.15, 1.0));
        let world = CollisionWorld::new(vec![floor(), step_box]);
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &forward_input(), 60);
        assert!(body.position.z < -1.2, "{}", body.position.z);
        assert!(near(body.position.y, 0.3, 0.01), "{}", body.position.y);
        assert!(body.grounded);
    }

    #[test]
    fn a_jump_against_a_low_step_is_not_lost_to_the_step_up() {
        let step_box = Aabb::from_center(Vec3::new(0.0, 0.15, -2.0), Vec3::new(2.0, 0.15, 1.0));
        let world = CollisionWorld::new(vec![floor(), step_box]);
        let p = MoveParams::default();
        // Two centimetres from the step, walking at it.
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.68));
        settle(&mut body, &world, &MoveInput::default(), 2);
        assert!(body.grounded);
        body.velocity = Vec3::new(0.0, 0.0, -3.0);
        let jump = MoveInput {
            jump: true,
            ..forward_input()
        };
        let e = step(&mut body, &jump, &world, &[], &p, DT);
        assert!(e.jumped);
        assert!(!e.mantled);
        // Rising from the floor, not set onto the step with the jump gone.
        assert!(body.velocity.y > 4.0, "{}", body.velocity.y);
        assert!(body.position.y < 0.2, "{}", body.position.y);
    }

    #[test]
    fn a_wall_too_tall_to_step_blocks_walking() {
        let wall = Aabb::from_center(Vec3::new(0.0, 1.0, -2.0), Vec3::new(2.0, 1.0, 0.5));
        let world = CollisionWorld::new(vec![floor(), wall]);
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &forward_input(), 90);
        assert!(
            near(body.position.z, -1.5 + 0.3, 0.01),
            "{}",
            body.position.z
        );
        assert!(near(body.position.y, 0.0, 0.01));
    }

    #[test]
    fn walking_down_a_small_step_stays_grounded() {
        let high = Aabb::from_center(Vec3::new(0.0, -0.1, 0.0), Vec3::new(1.0, 0.1, 1.0));
        let low = Aabb::from_center(Vec3::new(0.0, -0.6, 0.0), Vec3::new(30.0, 0.4, 30.0));
        let world = CollisionWorld::new(vec![high, low]);
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &MoveInput::default(), 2);
        assert!(body.grounded);
        let mut always_grounded = true;
        for _ in 0..60 {
            let e = step(&mut body, &forward_input(), &world, &[], &p, DT);
            always_grounded &= body.grounded;
            assert_eq!(e.landed, None);
        }
        assert!(always_grounded);
        assert!(near(body.position.y, -0.2, 0.01), "{}", body.position.y);
    }

    fn crate_world(top: f32) -> CollisionWorld {
        let crate_box = Aabb::from_center(
            Vec3::new(0.0, top * 0.5, -1.0),
            Vec3::new(1.0, top * 0.5, 0.5),
        );
        CollisionWorld::new(vec![floor(), crate_box])
    }

    #[test]
    fn jump_against_a_ledge_mantles_onto_it() {
        let world = crate_world(1.5);
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.15));
        settle(&mut body, &world, &MoveInput::default(), 2);
        let jump = MoveInput {
            jump: true,
            ..forward_input()
        };
        let e = step(&mut body, &jump, &world, &[], &p, DT);
        assert!(e.mantled);
        assert!(!e.jumped);
        assert_eq!(body.motion, Motion::Mantling);
        let mut mid_seen = false;
        for _ in 0..60 {
            step(&mut body, &MoveInput::default(), &world, &[], &p, DT);
            if body.mantle.is_some() {
                mid_seen = true;
                assert_eq!(body.motion, Motion::Mantling);
            }
        }
        assert!(mid_seen);
        assert!(body.mantle.is_none());
        assert!(near(body.position.y, 1.5, 0.02), "{}", body.position.y);
        assert!(body.position.z < -0.6);
        assert!(body.grounded);
    }

    #[test]
    fn jump_without_a_ledge_is_a_plain_jump() {
        let world = crate_world(2.5);
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.15));
        settle(&mut body, &world, &MoveInput::default(), 2);
        let jump = MoveInput {
            jump: true,
            ..forward_input()
        };
        let e = step(&mut body, &jump, &world, &[], &p, DT);
        assert!(e.jumped);
        assert!(!e.mantled);
    }

    fn ladder_world() -> (CollisionWorld, Vec<LadderVolume>) {
        // Platform 4 m high to the north, ladder volume in front of it.
        let platform = Aabb::from_center(Vec3::new(0.0, 2.0, -2.0), Vec3::new(2.0, 2.0, 1.0));
        let ladder = LadderVolume {
            bounds: Aabb::from_center(Vec3::new(0.0, 2.5, -0.7), Vec3::new(0.5, 2.5, 0.35)),
        };
        (CollisionWorld::new(vec![floor(), platform]), vec![ladder])
    }

    #[test]
    fn ladder_lookup() {
        let (_, ladders) = ladder_world();
        assert!(ladder_at(&ladders, Vec3::new(0.0, 1.0, -0.7)).is_some());
        assert!(ladder_at(&ladders, Vec3::new(3.0, 1.0, -0.7)).is_none());
    }

    #[test]
    fn climbs_a_ladder_and_steps_off_on_top() {
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.69));
        let mut climbed = false;
        for _ in 0..240 {
            step(&mut body, &forward_input(), &world, &ladders, &p, DT);
            climbed |= body.motion == Motion::Climbing;
            if body.grounded && body.position.y > 3.9 && body.position.z < -1.2 {
                break;
            }
        }
        assert!(climbed);
        assert!(near(body.position.y, 4.0, 0.02), "{}", body.position);
        assert!(body.position.z < -1.2, "{}", body.position);
        assert!(body.grounded);
    }

    #[test]
    fn a_climb_that_ends_on_top_steps_off_without_a_landing() {
        // BUG-007: the hold ends when the body's centre leaves the top of
        // the ladder, 0.125 m above the platform, after a last climbing
        // step of at most 2 m/s for 1/60 s. The climb's speed does not
        // carry on upwards: he steps onto the platform without a landing.
        // (Before the fix he rose to 4.33 m and landed at 2.58 m/s.)
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.69));
        let mut landings = Vec::new();
        let mut peak = f32::MIN;
        for _ in 0..240 {
            let e = step(&mut body, &forward_input(), &world, &ladders, &p, DT);
            landings.extend(e.landed);
            peak = peak.max(body.position.y);
            if body.grounded && body.position.z < -1.2 {
                break;
            }
        }
        assert_eq!(landings, Vec::<f32>::new());
        assert!(peak < 4.125 + 2.0 * DT, "rose to {peak}");
        assert!(near(body.position.y, 4.0, 0.02), "{}", body.position);
        assert!(body.grounded && body.position.z < -1.2, "{}", body.position);
    }

    #[test]
    fn a_hold_let_go_high_above_the_ground_still_lands() {
        // Sideways off the ladder 2 m up: nothing to step onto, so he
        // falls and lands at the speed of a 2 m fall.
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 2.0, -0.69));
        step(&mut body, &MoveInput::default(), &world, &ladders, &p, DT);
        assert!(body.climbing);
        let right = MoveInput {
            axis: Vec2::X,
            ..MoveInput::default()
        };
        let mut landings = Vec::new();
        for _ in 0..240 {
            let e = step(&mut body, &right, &world, &ladders, &p, DT);
            landings.extend(e.landed);
            if body.grounded {
                break;
            }
        }
        assert_eq!(landings.len(), 1, "{landings:?}");
        let fall = (2.0 * p.gravity * 2.0_f32).sqrt();
        assert!(
            (landings[0] - fall).abs() < 0.3,
            "{} against {fall}",
            landings[0]
        );
        assert!(near(body.position.y, 0.0, 0.02), "{}", body.position);
    }

    #[test]
    fn a_hold_let_go_sideways_lands_only_from_above_a_step() {
        // Off the side of the ladder 0.3 m up he comes down less than a
        // step (0.35 m): he steps off, no landing. 0.8 m up he lands once.
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let right = MoveInput {
            axis: Vec2::X,
            ..MoveInput::default()
        };
        let landings = |y: f32| {
            let mut body = Body::at(Vec3::new(0.0, y, -0.69));
            step(&mut body, &MoveInput::default(), &world, &ladders, &p, DT);
            assert!(body.climbing, "{y}");
            let mut out = Vec::new();
            for _ in 0..240 {
                out.extend(step(&mut body, &right, &world, &ladders, &p, DT).landed);
                if body.grounded {
                    break;
                }
            }
            assert!(body.grounded && !body.climbing, "{y}: {}", body.position);
            assert!(near(body.position.y, 0.0, 0.02), "{y}: {}", body.position);
            out.len()
        };
        assert_eq!(landings(0.3), 0);
        assert_eq!(landings(0.8), 1);
    }

    #[test]
    fn only_the_top_of_a_climb_lets_him_step_off_at_his_own_pace() {
        // Climbing up with forward and right held, he leaves the ladder off
        // its side in mid-climb: his speed across starts from the climb's
        // 0.8 m/s and grows at the air acceleration only. At the top he
        // steps off at his walking pace.
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let up_right = MoveInput {
            axis: Vec2::new(1.0, 1.0),
            ..MoveInput::default()
        };
        let mut body = Body::at(Vec3::new(0.0, 1.0, -0.69));
        let mut speed = None;
        for _ in 0..240 {
            step(&mut body, &up_right, &world, &ladders, &p, DT);
            if !body.climbing {
                speed = Some(body.horizontal_speed());
                break;
            }
        }
        let speed = speed.expect("he left the ladder");
        assert!(body.position.y < 3.0, "off the side: {}", body.position);
        let most = p.crouch_speed * 0.5 + p.air_accel * DT;
        assert!(speed <= most + 1e-3, "{speed} against {most}");
        let mut body = Body::at(Vec3::new(0.0, 0.0, -0.69));
        let mut was_climbing = false;
        let mut top_speed = None;
        for _ in 0..240 {
            step(&mut body, &forward_input(), &world, &ladders, &p, DT);
            if was_climbing && !body.climbing {
                top_speed = Some(body.horizontal_speed());
                break;
            }
            was_climbing = body.climbing;
        }
        let top_speed = top_speed.expect("he left the ladder");
        assert!(body.position.y > 4.0, "at the top: {}", body.position);
        assert!(near(top_speed, p.walk_speed, 1e-3), "{top_speed}");
    }

    #[test]
    fn other_ladders_count_only_from_above_their_own_top() {
        // Final review, #7: off the side of the ladder in mid-climb, he
        // keeps the climb's slow speed across, also with other ladders near:
        // a lower one 3 m to the west, whose top (1 m) he is above but not
        // over, and a higher one right beside, whose footprint he leaves
        // into but whose foot (4 m) lies above him. Each would let him step
        // off at his walking pace if only half of the test held.
        let (world, mut ladders) = ladder_world();
        ladders.push(LadderVolume {
            bounds: Aabb::from_center(Vec3::new(-3.0, 0.5, -0.7), Vec3::new(0.5, 0.5, 0.35)),
        });
        ladders.push(LadderVolume {
            bounds: Aabb::from_center(Vec3::new(1.5, 5.0, -0.7), Vec3::new(1.0, 1.0, 0.35)),
        });
        let p = MoveParams::default();
        let up_right = MoveInput {
            axis: Vec2::new(1.0, 1.0),
            ..MoveInput::default()
        };
        let mut body = Body::at(Vec3::new(0.0, 1.0, -0.69));
        let mut speed = None;
        for _ in 0..240 {
            step(&mut body, &up_right, &world, &ladders, &p, DT);
            if !body.climbing {
                speed = Some(body.horizontal_speed());
                break;
            }
        }
        let speed = speed.expect("he left the ladder");
        let center = body.position.y + p.capsule(Stance::Standing).height * 0.5;
        assert!(center > 1.0 && center < 4.0, "between the tops: {center}");
        assert!(
            ladders[2].bounds.contains_xz(body.position),
            "{}",
            body.position
        );
        let most = p.crouch_speed * 0.5 + p.air_accel * DT;
        assert!(speed <= most + 1e-3, "{speed} against {most}");
    }

    #[test]
    fn climbing_down_reaches_the_ground_and_stops_climbing() {
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 2.0, -0.69));
        let back = MoveInput {
            axis: Vec2::NEG_Y,
            ..MoveInput::default()
        };
        step(&mut body, &back, &world, &ladders, &p, DT);
        assert_eq!(body.motion, Motion::Climbing);
        assert!(body.velocity.y < 0.0);
        // Descending does not drift backwards off the ladder.
        assert!(near(body.velocity.z, 0.0, 1e-6));
        for _ in 0..200 {
            step(&mut body, &back, &world, &ladders, &p, DT);
        }
        assert!(near(body.position.y, 0.0, 0.02));
        assert!(!body.climbing);
    }

    #[test]
    fn idle_on_a_ladder_holds_position() {
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 2.0, -0.69));
        for _ in 0..30 {
            step(&mut body, &MoveInput::default(), &world, &ladders, &p, DT);
        }
        assert!(near(body.position.y, 2.0, 1e-3));
        assert!(body.climbing);
    }

    #[test]
    fn jumping_off_a_ladder_kicks_away() {
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        let mut body = Body::at(Vec3::new(0.0, 2.0, -0.69));
        step(&mut body, &MoveInput::default(), &world, &ladders, &p, DT);
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        let e = step(&mut body, &jump, &world, &ladders, &p, DT);
        assert!(!e.mantled);
        assert!(!body.climbing);
        assert!(body.velocity.z > 0.0);
        assert!(body.velocity.y > 0.0);
    }

    #[test]
    fn jump_from_ladder_top_mantles_onto_the_platform() {
        let (world, ladders) = ladder_world();
        let p = MoveParams::default();
        // Feet 3 m up: the 4 m platform edge is within mantle reach.
        let mut body = Body::at(Vec3::new(0.0, 3.0, -0.69));
        let jump = MoveInput {
            jump: true,
            ..forward_input()
        };
        let e = step(&mut body, &jump, &world, &ladders, &p, DT);
        assert!(e.mantled);
    }

    /// The default tuning with every speed held to `cap`, as a drawn bow
    /// holds it.
    fn capped(cap: f32) -> MoveParams {
        let p = MoveParams::default();
        MoveParams {
            walk_speed: p.walk_speed.min(cap),
            sprint_speed: p.sprint_speed.min(cap),
            crouch_speed: p.crouch_speed.min(cap),
            climb_speed: p.climb_speed.min(cap),
            speed_cap: cap,
            ..p
        }
    }

    fn ground_speed(v: Vec3) -> f32 {
        Vec2::new(v.x, v.z).length()
    }

    #[test]
    fn a_speed_cap_holds_at_once_where_the_body_has_a_hold() {
        assert_eq!(MoveParams::default().speed_cap, f32::INFINITY);
        let world = flat_world();
        let cap = capped(1.6);
        let sprint = MoveInput {
            sprint: true,
            ..forward_input()
        };
        // On the ground the sprint of 5.5 m/s falls to 1.6 in one step.
        let mut body = Body::at(Vec3::ZERO);
        settle(&mut body, &world, &sprint, 60);
        let before = body.position;
        step(&mut body, &sprint, &world, &[], &cap, DT);
        assert!(near(body.horizontal_speed(), 1.6, 1e-4), "{body:?}");
        assert!(near(ground_speed(body.position - before) / DT, 1.6, 1e-3));
        // A take-off from a sprint leaves at 1.6 m/s, with the full jump.
        settle(&mut body, &world, &sprint, 60);
        let leap = MoveInput {
            jump: true,
            ..sprint
        };
        let e = step(&mut body, &leap, &world, &[], &cap, DT);
        assert!(e.jumped);
        assert!(near(body.horizontal_speed(), 1.6, 1e-4), "{body:?}");
        assert!(body.velocity.y > 4.4);
        // In the air nothing brakes: a sprint leap taken without the cap
        // keeps its speed but for the air's slow pull (6 m/s² x 1/60 s).
        settle(&mut body, &world, &sprint, 60);
        step(&mut body, &leap, &world, &[], &MoveParams::default(), DT);
        assert!(!body.grounded);
        step(&mut body, &sprint, &world, &[], &cap, DT);
        assert!(!body.grounded);
        assert!(near(body.horizontal_speed(), 5.4, 1e-4), "{body:?}");
        // Without a cap, nothing changes: the sprint stays 5.5 m/s.
        let mut free = Body::at(Vec3::ZERO);
        settle(&mut free, &world, &sprint, 60);
        assert!(near(free.horizontal_speed(), 5.5, 1e-4));
    }

    /// Metres per second the body moves in one step with `input`.
    fn moved(
        body: &mut Body,
        input: &MoveInput,
        world: &CollisionWorld,
        ladders: &[LadderVolume],
        params: &MoveParams,
    ) -> Vec3 {
        let before = body.position;
        step(body, input, world, ladders, params, DT);
        (body.position - before) / DT
    }

    #[test]
    fn a_speed_cap_holds_the_whole_speed_on_a_ladder_and_its_kick() {
        let cap = capped(1.6);
        let uncapped = MoveParams {
            speed_cap: f32::INFINITY,
            ..cap
        };
        // Climbing leans into the rungs at half the crouch speed. On a
        // ladder with nothing behind it, and climb and crouch speed held to
        // 1.6, that makes 1.79 m/s (0.8 forwards, 1.6 up); the cap holds
        // the whole of it to 1.6.
        let open = vec![LadderVolume {
            bounds: Aabb::from_center(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.5, 3.0, 0.5)),
        }];
        let world = flat_world();
        let lean = 1.6_f32.hypot(0.8);
        let mut free = Body::at(Vec3::new(0.0, 2.0, 0.0));
        let v = moved(&mut free, &forward_input(), &world, &open, &uncapped);
        assert!(free.climbing);
        assert!(near(v.length(), lean, 1e-3), "{v}");
        let mut body = Body::at(Vec3::new(0.0, 2.0, 0.0));
        let v = moved(&mut body, &forward_input(), &world, &open, &cap);
        assert!(body.climbing);
        assert!(near(v.length(), 1.6, 1e-3), "{v}");
        assert!(near(v.y, 1.6 * 1.6 / lean, 1e-3), "{v}");
        // Sideways and up at once is no faster.
        let up_right = MoveInput {
            axis: Vec2::new(1.0, 1.0),
            ..MoveInput::default()
        };
        let v = moved(&mut body, &up_right, &world, &open, &cap);
        assert!(body.climbing);
        assert!(v.length() <= 1.6 + 1e-3, "{v}");
        // Against a wall the lean goes into the wall, and he rises at
        // 1.43 m/s instead of 1.6.
        let (world, ladders) = ladder_world();
        let mut body = Body::at(Vec3::new(0.0, 2.0, -0.69));
        step(&mut body, &MoveInput::default(), &world, &ladders, &cap, DT);
        let v = moved(&mut body, &forward_input(), &world, &ladders, &cap);
        assert!(body.climbing);
        assert!(near(v.y, 1.6 * 1.6 / lean, 1e-3), "{v}");
        // The kick away leaves at 1.6 m/s over the ground, not 2.0.
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        step(&mut body, &MoveInput::default(), &world, &ladders, &cap, DT);
        step(&mut body, &jump, &world, &ladders, &cap, DT);
        assert!(!body.climbing);
        assert!(near(ground_speed(body.velocity), 1.6, 1e-4), "{body:?}");
        assert!(body.velocity.z > 0.0 && body.velocity.y > 0.0);
    }

    #[test]
    fn footstep_intervals_and_timer() {
        assert_eq!(footstep_interval(Motion::Idle), None);
        assert_eq!(footstep_interval(Motion::Airborne), None);
        assert_eq!(footstep_interval(Motion::Mantling), None);
        assert_eq!(footstep_interval(Motion::Sneaking), Some(0.75));
        assert_eq!(footstep_interval(Motion::Walking), Some(0.55));
        assert_eq!(footstep_interval(Motion::Running), Some(0.34));
        assert_eq!(footstep_interval(Motion::Climbing), Some(0.6));
        assert_eq!(advance_footsteps(0.3, Motion::Idle, 0.1), (0.0, false));
        let (t, fired) = advance_footsteps(0.5, Motion::Walking, 0.1);
        assert!(fired);
        assert!(near(t, 0.05, 1e-6));
        let (t, fired) = advance_footsteps(0.1, Motion::Walking, 0.1);
        assert!(!fired);
        assert!(near(t, 0.2, 1e-6));
    }
}
