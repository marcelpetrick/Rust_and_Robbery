// SPDX-License-Identifier: GPL-3.0-or-later
//! Gloved hands and sleeved arms on the weapons in hand (X1 of the swing
//! study, WISH-058).
//!
//! A hand is built closed round its grip, in the weapon's own frame: the
//! grip runs along +Y through the origin (see [`super::shapes`]). Each
//! finger is a chain of three bones. Every bone turns in at its joint
//! until it touches the grip, so the fingers really close round it,
//! whatever its size: the sword's round grip, the blackjack's thinner one
//! and the bow's oval. The back of the hand faces +Z, the wrist lies on
//! +X, the fingers wrap from the knuckles round -X and -Z, and the thumb
//! wraps the other way above the index finger. The left hand on the bow
//! is the same hand mirrored. The right hand on the bow string hooks it
//! with three fingers at the nock, the index finger above the arrow.
//!
//! The glove is brown leather with a dark cuff. Seams and stitches are
//! fine detail that the low preset leaves out
//! ([`crate::graphics::FineDetail`]). A sleeve runs from the cuff towards
//! the shoulder: two bars, forearm and upper arm, bent at an elbow found
//! from a fixed shoulder (see [`arm_bones`]). When a pose holds the hand
//! further out than the arm reaches, the shoulder leans forward, never
//! more than [`LEAN_FORWARD`].

use super::pose::{HeldView, VIEW_NEAR, bar_between, nock};
use crate::level::mesh::MeshData;
use crate::models::Model;
use crate::models::geom::{ellipsoid, lathe, merged, rounded_box, transformed, tube, tube_loop};
use crate::textures::Mat;
use bevy::math::{Mat3, Mat4, Quat, Vec2, Vec3};
use bevy::transform::components::Transform;
use rr_core::inventory::Equip;
use std::f32::consts::TAU;

/// Sides of a finger tube.
pub const FINGER_SIDES: u32 = 8;
/// Points along each finger bone.
const BONE_STEPS: usize = 4;

/// One finger of the glove: its height on the grip below the index
/// finger, its radius and the lengths of its three bones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    /// How far below the index finger it lies on the grip.
    pub drop: f32,
    /// Radius of the gloved finger.
    pub radius: f32,
    /// Lengths of the bones from the knuckle to the tip.
    pub bones: [f32; 3],
}

/// Index, middle, ring and little finger of a gloved hand.
pub const FINGERS: [Finger; 4] = [
    Finger {
        drop: 0.0,
        radius: 0.0093,
        bones: [0.043, 0.025, 0.021],
    },
    Finger {
        drop: 0.0195,
        radius: 0.0097,
        bones: [0.047, 0.029, 0.022],
    },
    Finger {
        drop: 0.038,
        radius: 0.0091,
        bones: [0.044, 0.027, 0.021],
    },
    Finger {
        drop: 0.0545,
        radius: 0.008,
        bones: [0.035, 0.02, 0.019],
    },
];
/// Radius of the gloved thumb.
pub const THUMB_RADIUS: f32 = 0.0105;
/// Lengths of the thumb's two outer bones.
pub const THUMB_BONES: [f32; 2] = [0.032, 0.029];
/// Thickness of the palm, back of the hand included.
pub const PALM_THICKNESS: f32 = 0.024;
/// Length of the cuff from the wrist to its mouth.
pub const CUFF_LENGTH: f32 = 0.06;

/// The outer half widths of a grip along X and Z, wrap ridges included:
/// an upright oval round +Y through the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GripSize {
    /// Half width along X.
    pub x: f32,
    /// Half width along Z.
    pub z: f32,
}

impl GripSize {
    /// The half widths as one vector (X, Z).
    pub fn half(self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}

/// How a hand sits on one grip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The grip it closes round.
    pub grip: GripSize,
    /// Height of the index finger's middle on the grip.
    pub index_y: f32,
    /// Share of the usual spacing between the fingers.
    pub spread: f32,
    /// Height of the thumb above the index finger.
    pub thumb_rise: f32,
    /// Where the forearm leaves the cuff, in the hand's frame (pointing
    /// from the wrist towards the elbow).
    pub cuff_axis: Vec3,
}

/// The wrapped sword grip: radius 14.5 mm with ridges 10 % higher.
pub const SWORD_FIT: Fit = Fit {
    grip: GripSize {
        x: 0.01595,
        z: 0.01595,
    },
    index_y: 0.027,
    spread: 1.0,
    thumb_rise: 0.019,
    cuff_axis: Vec3::new(0.78, -0.6, -0.17),
};
/// The blackjack's thinner handle: the fingers lie closer together.
pub const BLACKJACK_FIT: Fit = Fit {
    grip: GripSize {
        x: 0.01155,
        z: 0.01155,
    },
    index_y: -0.002,
    spread: 0.92,
    thumb_rise: 0.0185,
    cuff_axis: Vec3::new(0.78, -0.6, -0.17),
};
/// The bow grip: an oval 1.4 times wider side to side than front to back.
/// The left hand holds it low enough to leave the arrow shelf free.
pub const BOW_FIT: Fit = Fit {
    grip: GripSize {
        x: 0.0308,
        z: 0.022,
    },
    index_y: 0.035,
    spread: 1.0,
    thumb_rise: 0.019,
    cuff_axis: Vec3::new(0.9, -0.3, 0.3),
};

/// The grip each weapon's hand closes round.
pub fn fit(equip: Equip) -> Fit {
    match equip {
        Equip::Sword => SWORD_FIT,
        Equip::Blackjack => BLACKJACK_FIT,
        Equip::Bow => BOW_FIT,
    }
}

/// Where a finger's knuckle lies on a grip, in the plane across it (X, Z):
/// at the front edge of the palm, half way out to the side.
pub fn knuckle(grip: GripSize) -> Vec2 {
    Vec2::new(-0.5 * grip.x, grip.z + 0.011)
}

/// The oval that a bone's centre line must keep outside, `pad` beyond the
/// grip's surface.
fn padded(grip: GripSize, pad: f32) -> Vec2 {
    grip.half() + Vec2::splat(pad)
}

/// How far out a point lies against an oval of half widths `ac`: 1 on it.
pub fn oval_norm(q: Vec2, ac: Vec2) -> f32 {
    (q / ac).length()
}

/// Turns a direction in the plane across the grip; positive turns from +X
/// towards +Z, the way the fingers wrap.
fn turned(d: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)
}

/// Where a bone of length `len` from joint `p` ends when it turns in until
/// it touches the oval `ac`, wrapping in the sense `wrap` (+1 from +X
/// towards +Z). If the oval's tangent point is within reach, the bone
/// passes it and touches there; otherwise it turns in further until its
/// end rests on the oval.
pub fn next_joint(p: Vec2, len: f32, ac: Vec2, wrap: f32) -> Vec2 {
    let unit = p / ac;
    let d = unit.length().max(1.0 + 1e-4);
    let beta = unit.y.atan2(unit.x) + wrap * (1.0 / d).acos();
    let touch = Vec2::new(ac.x * beta.cos(), ac.y * beta.sin());
    let dir = (touch - p).normalize_or(Vec2::X);
    if p.distance(touch) <= len {
        return p + dir * len;
    }
    let inward = (-p).normalize_or(Vec2::X);
    let most = dir.angle_to(inward).abs();
    let (mut lo, mut hi) = (0.0_f32, most);
    for _ in 0..32 {
        let mid = f32::midpoint(lo, hi);
        if oval_norm(p + turned(dir, wrap * mid) * len, ac) > 1.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    p + turned(dir, wrap * hi) * len
}

/// The joints of a finger from its knuckle `start`, each bone turned in
/// round the oval `ac`.
pub fn wrapped_joints(start: Vec2, bones: &[f32], ac: Vec2, wrap: f32) -> Vec<Vec2> {
    let mut joints = vec![start];
    for len in bones {
        let last = joints[joints.len() - 1];
        joints.push(next_joint(last, *len, ac, wrap));
    }
    joints
}

/// Height of a finger on the grip of `fit`.
pub fn finger_y(fit: &Fit, finger: &Finger) -> f32 {
    fit.index_y - finger.drop * fit.spread
}

/// The centre line of a finger closed round the grip of `fit`, from the
/// knuckle to the tip.
pub fn finger_joints(fit: &Fit, finger: &Finger) -> Vec<Vec3> {
    let y = finger_y(fit, finger);
    wrapped_joints(
        knuckle(fit.grip),
        &finger.bones,
        padded(fit.grip, finger.radius),
        1.0,
    )
    .into_iter()
    .map(|q| Vec3::new(q.x, y, q.y))
    .collect()
}

/// Where the thumb starts, at the tip of the ball of the thumb.
pub fn thumb_root(grip: GripSize) -> Vec2 {
    Vec2::new(grip.x + 0.016, 0.6 * grip.z + 0.004)
}

/// The centre line of the thumb, wrapping the other way above the index
/// finger.
pub fn thumb_joints(fit: &Fit) -> Vec<Vec3> {
    let y = fit.index_y + fit.thumb_rise;
    wrapped_joints(
        thumb_root(fit.grip),
        &THUMB_BONES,
        padded(fit.grip, THUMB_RADIUS),
        -1.0,
    )
    .into_iter()
    .map(|q| Vec3::new(q.x, y, q.y))
    .collect()
}

/// Points along a chain of joints, `BONE_STEPS` per bone, the last two
/// drawn in to round the tip, and the length of the chain.
fn chain_points(joints: &[Vec3], radius: f32) -> (Vec<Vec3>, f32) {
    let mut points = vec![joints[0]];
    for w in joints.windows(2) {
        for k in 1..=BONE_STEPS {
            points.push(w[0].lerp(w[1], k as f32 / BONE_STEPS as f32));
        }
    }
    let n = joints.len();
    let ahead = (joints[n - 1] - joints[n - 2]).normalize_or(Vec3::Y);
    let last = points.len() - 1;
    let dome = 0.8 * radius;
    points[last - 1] = joints[n - 1] - ahead * dome * 0.4;
    let total = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    (points, total)
}

/// A gloved finger or thumb along `joints`: a little fuller at each
/// joint, tapering to a rounded tip.
pub fn finger_tube(joints: &[Vec3], radius: f32, sides: u32) -> MeshData {
    let (points, total) = chain_points(joints, radius);
    let mut bone_ends = vec![0.0];
    for w in joints.windows(2) {
        bone_ends.push(bone_ends[bone_ends.len() - 1] + w[0].distance(w[1]));
    }
    let dome = 0.8 * radius;
    let radius_at = move |t: f32| {
        let s = t * total;
        let taper = 1.0 - 0.14 * t;
        let joint = bone_ends
            .iter()
            .map(|e| (1.0 - (s - e).abs() / 0.006).max(0.0))
            .fold(0.0, f32::max);
        let to_end = (total - s).max(0.0);
        let round = if to_end < dome {
            let u = 1.0 - to_end / dome;
            (1.0 - u * u).sqrt().max(0.2)
        } else {
            1.0
        };
        radius * taper * (1.0 + 0.06 * joint) * round
    };
    tube(&points, radius_at, sides, true)
}

/// The seam along the back of a finger, just proud of the leather on the
/// side away from the grip.
pub fn seam_line(joints: &[Vec3], radius: f32) -> Vec<Vec3> {
    let (points, _) = chain_points(joints, radius);
    let n = points.len();
    points[..n - 2]
        .iter()
        .map(|p| {
            let out = Vec3::new(p.x, 0.0, p.z).normalize_or(Vec3::Z);
            *p + out * radius * 0.97
        })
        .collect()
}

/// Thin stitches across a seam, at every other point.
fn stitches(line: &[Vec3], across: Vec3) -> Vec<MeshData> {
    line.iter()
        .step_by(2)
        .map(|q| {
            tube(
                &[*q - across * 0.0028, *q + across * 0.0028],
                |_| 0.0006,
                3,
                false,
            )
        })
        .collect()
}

/// The palm and back of the hand: a rounded slab lying on the grip's +Z
/// side, from the knuckles to the heel.
pub fn palm(fit: &Fit) -> MeshData {
    let top = fit.index_y + FINGERS[0].radius * 0.6;
    let bottom = finger_y(fit, &FINGERS[3]) - FINGERS[3].radius * 0.6;
    let front = knuckle(fit.grip).x - 0.004;
    let heel = fit.grip.x + 0.045;
    let half = Vec3::new(
        0.5 * (heel - front),
        0.5 * (top - bottom),
        0.5 * PALM_THICKNESS,
    );
    let centre = Vec3::new(
        f32::midpoint(heel, front),
        f32::midpoint(top, bottom),
        fit.grip.z + 0.5 * PALM_THICKNESS,
    );
    transformed(
        &rounded_box(half, 0.008, 2, 0.1),
        Mat4::from_translation(centre),
    )
}

/// The wrist: the middle of the cuff's root at the heel of the hand.
pub fn wrist(fit: &Fit) -> Vec3 {
    let mid = fit.index_y - 0.5 * FINGERS[3].drop * fit.spread;
    Vec3::new(fit.grip.x + 0.05, mid - 0.006, fit.grip.z + 0.012)
}

/// Where the sleeve leaves the cuff: inside its mouth.
pub fn cuff_mouth(fit: &Fit) -> Vec3 {
    wrist(fit) + fit.cuff_axis.normalize() * (CUFF_LENGTH * 0.75)
}

/// A flared leather cuff from the wrist along `axis`.
fn cuff(at: Vec3, axis: Vec3, sides: u32) -> MeshData {
    let profile = [
        Vec2::new(0.0, -0.004),
        Vec2::new(0.026, -0.004),
        Vec2::new(0.028, 0.0),
        Vec2::new(0.031, CUFF_LENGTH * 0.4),
        Vec2::new(0.037, CUFF_LENGTH * 0.85),
        Vec2::new(0.04, CUFF_LENGTH),
        Vec2::new(0.036, CUFF_LENGTH),
    ];
    transformed(
        &lathe(&profile, sides),
        Mat4::from_translation(at) * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, axis)),
    )
}

/// The rolled hem round the cuff's mouth.
fn hem(at: Vec3, axis: Vec3, radius: f32) -> MeshData {
    let turn = Quat::from_rotation_arc(Vec3::Y, axis);
    let ring: Vec<Vec3> = (0..=20)
        .map(|k| {
            let a = k as f32 / 20.0 * TAU;
            at + turn * Vec3::new(radius * a.cos(), 0.0, radius * a.sin())
        })
        .collect();
    tube_loop(&ring, |_| 0.0016, 5)
}

/// Knuckles and the ball of the thumb, which round off the palm.
fn knuckles(fit: &Fit) -> Vec<MeshData> {
    let k = knuckle(fit.grip);
    let mut parts: Vec<MeshData> = FINGERS
        .iter()
        .map(|f| {
            transformed(
                &ellipsoid(Vec3::splat(f.radius * 1.12), 4, 8),
                Mat4::from_translation(Vec3::new(k.x, finger_y(fit, f), k.y)),
            )
        })
        .collect();
    let root = thumb_root(fit.grip);
    parts.push(transformed(
        &ellipsoid(Vec3::new(0.02, 0.017, 0.013), 5, 10),
        Mat4::from_translation(Vec3::new(
            root.x - 0.008,
            fit.index_y + 0.004,
            fit.grip.z + 0.008,
        )),
    ));
    parts
}

/// A right glove closed round the grip of `fit`, mirrored to a left glove
/// with `left`: the leather and cuff, and apart from them the seams and
/// stitches that the low preset leaves out.
pub fn glove(fit: &Fit, left: bool) -> (Model, Model) {
    let mut leather: Vec<MeshData> = FINGERS
        .iter()
        .map(|f| finger_tube(&finger_joints(fit, f), f.radius, FINGER_SIDES))
        .collect();
    leather.push(finger_tube(&thumb_joints(fit), THUMB_RADIUS, FINGER_SIDES));
    leather.push(palm(fit));
    leather.extend(knuckles(fit));
    let axis = fit.cuff_axis.normalize();
    let mut seams = Vec::new();
    let mut thread = Vec::new();
    for f in &FINGERS {
        let line = seam_line(&finger_joints(fit, f), f.radius);
        seams.push(tube(&line, |_| 0.0009, 4, false));
        thread.extend(stitches(&line, Vec3::Y));
    }
    seams.push(hem(wrist(fit) + axis * CUFF_LENGTH, axis, 0.039));
    finish(
        &merged(&leather),
        &cuff(wrist(fit), axis, 14),
        &merged(&seams),
        &merged(&thread),
        left,
    )
}

/// The glove's pieces as models, mirrored for a left hand.
fn finish(
    leather: &MeshData,
    cuff: &MeshData,
    seams: &MeshData,
    thread: &MeshData,
    left: bool,
) -> (Model, Model) {
    let side = Mat4::from_scale(Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0));
    // A mirroring transform also turns every triangle round, so the left
    // glove still faces outwards.
    let place = |d: &MeshData| transformed(d, side);
    let mut base = Model::default();
    base.add_fitted(Mat::Leather, &place(leather));
    base.add_fitted(Mat::LeatherDark, &place(cuff));
    let mut fine = Model::default();
    fine.add(Mat::LeatherDark, &place(seams));
    fine.add(Mat::Cord, &place(thread));
    (base, fine)
}

/// One finger of the draw hand: its height on the string, its radius,
/// bones and how far its three joints bend (radians).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hook {
    /// Height of the finger on the string, from the nock.
    pub y: f32,
    /// Radius of the gloved finger.
    pub radius: f32,
    /// Lengths of the bones from the knuckle to the tip.
    pub bones: [f32; 3],
    /// Bend at the knuckle, the middle joint and the last joint.
    pub bend: [f32; 3],
    /// The string lies in the crease of the last joint.
    pub on_string: bool,
}

/// The draw: the index finger above the arrow, middle and ring finger
/// below, each hooking the string in the crease of its last joint; the
/// little finger curls into the palm.
pub const HOOKS: [Hook; 4] = [
    Hook {
        y: 0.0145,
        radius: 0.0091,
        bones: [0.043, 0.025, 0.021],
        bend: [0.26, 1.2, 1.05],
        on_string: true,
    },
    Hook {
        y: -0.0135,
        radius: 0.0095,
        bones: [0.047, 0.029, 0.022],
        bend: [0.26, 1.2, 1.05],
        on_string: true,
    },
    Hook {
        y: -0.032,
        radius: 0.0089,
        bones: [0.044, 0.027, 0.021],
        bend: [0.26, 1.2, 1.05],
        on_string: true,
    },
    Hook {
        y: -0.0485,
        radius: 0.0078,
        bones: [0.035, 0.02, 0.019],
        bend: [0.9, 1.5, 1.2],
        on_string: false,
    },
];

/// The joints of a draw finger in the plane across the string (X right, Z
/// back towards the archer), from the knuckle at the origin, the first
/// bone pointing forward and a little left and every joint bending
/// towards the palm.
pub fn hook_chain(hook: &Hook) -> Vec<Vec2> {
    let mut dir = Vec2::new(-0.26, -0.966).normalize();
    let mut at = Vec2::ZERO;
    let mut out = vec![at];
    for (len, bend) in hook.bones.iter().zip(hook.bend) {
        dir = turned(dir, -bend);
        at += dir * *len;
        out.push(at);
    }
    out
}

/// Where the string lies against a draw finger whose knuckle is at the
/// origin: in the crease of its last joint, touching the glove on both
/// bones beside it.
pub fn crease(hook: &Hook) -> Vec2 {
    let chain = hook_chain(hook);
    let (a, b, c) = (chain[1], chain[2], chain[3]);
    let (back, on) = ((a - b).normalize(), (c - b).normalize());
    let inside = (back + on).normalize();
    let half = back.angle_to(on).abs() * 0.5;
    b + inside * ((hook.radius + super::STRING_RADIUS) / half.sin())
}

/// Where a draw finger's knuckle sits so the string lies in its crease;
/// the little finger, off the string, sits with the middle finger.
fn hook_offset(hook: &Hook) -> Vec2 {
    if hook.on_string {
        -crease(hook)
    } else {
        -crease(&HOOKS[1])
    }
}

/// The centre line of a draw finger, the string through the nock at the
/// origin.
pub fn hook_joints(hook: &Hook) -> Vec<Vec3> {
    let shift = hook_offset(hook);
    hook_chain(hook)
        .into_iter()
        .map(|q| Vec3::new(q.x + shift.x, hook.y, q.y + shift.y))
        .collect()
}

/// The middle of the draw hand's knuckles.
pub fn draw_knuckle() -> Vec3 {
    let k = hook_offset(&HOOKS[1]);
    Vec3::new(k.x, -0.012, k.y)
}

/// The draw hand's wrist: low and back, under the jaw at full draw.
pub fn draw_wrist() -> Vec3 {
    draw_knuckle() + Vec3::new(0.008, -0.07, 0.04)
}

/// Direction from the draw hand's wrist towards the elbow.
pub const DRAW_CUFF_AXIS: Vec3 = Vec3::new(0.3, -0.9, 0.32);

/// Where the draw arm's sleeve leaves the cuff.
pub fn draw_cuff_mouth() -> Vec3 {
    draw_wrist() + DRAW_CUFF_AXIS.normalize() * (CUFF_LENGTH * 0.75)
}

/// The right glove hooking the string at the nock (origin): fingers,
/// palm, curled thumb, cuff; and the seams and stitches apart.
pub fn draw_glove() -> (Model, Model) {
    let mut leather: Vec<MeshData> = HOOKS
        .iter()
        .map(|h| finger_tube(&hook_joints(h), h.radius, FINGER_SIDES))
        .collect();
    let k = draw_knuckle();
    let w = draw_wrist();
    let half = Vec3::new(0.012, 0.5 * k.distance(w) + 0.006, 0.037);
    let turn = Quat::from_rotation_arc(Vec3::Y, (w - k).normalize());
    leather.push(transformed(
        &rounded_box(half, 0.008, 2, 0.1),
        Mat4::from_translation((k + w) * 0.5 + Vec3::X * 0.004) * Mat4::from_quat(turn),
    ));
    let thumb = [
        k + Vec3::new(-0.002, -0.034, 0.03),
        k + Vec3::new(-0.016, -0.04, 0.008),
        k + Vec3::new(-0.024, -0.03, -0.006),
    ];
    leather.push(finger_tube(&thumb, THUMB_RADIUS, FINGER_SIDES));
    let axis = DRAW_CUFF_AXIS.normalize();
    let mut seams = Vec::new();
    let mut thread = Vec::new();
    for h in &HOOKS {
        let line = seam_line(&hook_joints(h), h.radius);
        seams.push(tube(&line, |_| 0.0009, 4, false));
        thread.extend(stitches(&line, Vec3::Y));
    }
    seams.push(hem(w + axis * CUFF_LENGTH, axis, 0.039));
    finish(
        &merged(&leather),
        &cuff(w, axis, 14),
        &merged(&seams),
        &merged(&thread),
        false,
    )
}

/// The draw hand's pose on the bow at a draw power: the nock between its
/// fingers on the string's nocking point.
pub fn draw_hand(power: f32) -> Transform {
    Transform::from_translation(nock(power))
}

/// Length of the upper arm, shoulder to elbow.
pub const UPPER_ARM: f32 = 0.3;
/// Length of the forearm from the elbow to where the sleeve meets the
/// cuff.
pub const FOREARM: f32 = 0.24;
/// The right shoulder joint, from the eye: out to the side, below and a
/// little behind it.
pub const RIGHT_SHOULDER: Vec3 = Vec3::new(0.19, -0.24, 0.03);
/// Most the shoulder may lean forward with the body to stretch the arm.
pub const LEAN_FORWARD: f32 = 0.2;
/// Nothing of an arm comes nearer to the eye than this, 3 times the near
/// plane of the viewmodel camera.
pub const ARM_NEAR: f32 = 3.0 * VIEW_NEAR;

/// The shoulder of one side.
pub fn shoulder(left: bool) -> Vec3 {
    mirror(RIGHT_SHOULDER, left)
}

/// A point of a right hand mirrored to the left with `left`.
pub fn mirror(p: Vec3, left: bool) -> Vec3 {
    if left {
        p * Vec3::new(-1.0, 1.0, 1.0)
    } else {
        p
    }
}

/// How far the shoulder must lean forward for the arm to reach `hand`
/// (the sleeve's end at the cuff) from `shoulder`; zero within reach.
pub fn lean_needed(shoulder: Vec3, hand: Vec3) -> f32 {
    let reach = UPPER_ARM + FOREARM;
    let d = hand - shoulder;
    let side = Vec2::new(d.x, d.y).length_squared();
    if d.length_squared() <= reach * reach || side >= reach * reach {
        return 0.0;
    }
    // Moving the shoulder forward (towards -Z) shortens the gap along Z.
    (-d.z - (reach * reach - side).sqrt()).max(0.0)
}

/// Shoulder, elbow and sleeve end of an arm reaching `hand` from the
/// shoulder of one side, the elbow bent towards `pole`. The shoulder leans
/// forward as far as the reach needs, up to [`LEAN_FORWARD`]; beyond that
/// the arm stays straight.
pub fn arm_bones(left: bool, hand: Vec3, pole: Vec3) -> [Vec3; 3] {
    let rest = shoulder(left);
    let lean = lean_needed(rest, hand).min(LEAN_FORWARD);
    let top = rest - Vec3::Z * lean;
    let span = hand - top;
    let reach = span.length().clamp(1e-4, UPPER_ARM + FOREARM);
    let along = span.normalize_or(Vec3::NEG_Z);
    // The elbow lies `ahead` along the arm and `out` towards the pole.
    let ahead = (UPPER_ARM.powi(2) - FOREARM.powi(2) + reach * reach) / (2.0 * reach);
    let out = (UPPER_ARM.powi(2) - ahead * ahead).max(0.0).sqrt();
    let side = (pole - along * pole.dot(along)).normalize_or(Vec3::Y);
    [top, top + along * ahead + side * out, hand]
}

/// The end of a bar of `radius` from `from` towards `to`, cut where its
/// surface would come nearer to the eye than [`ARM_NEAR`].
pub fn cut_at_eye(from: Vec3, to: Vec3, radius: f32) -> Vec3 {
    let limit = -(ARM_NEAR + radius);
    if to.z <= limit || from.z >= to.z {
        return to;
    }
    let t = ((limit - from.z) / (to.z - from.z)).clamp(0.0, 1.0);
    from.lerp(to, t)
}

/// A unit sleeve bar along +Y from -0.5 to 0.5, `r0` at the bottom and
/// `r1` at the top, in rings so its surface can be checked.
pub fn sleeve(r0: f32, r1: f32, sides: u32) -> MeshData {
    let path: Vec<Vec3> = (0..=8).map(|k| Vec3::Y * (k as f32 / 8.0 - 0.5)).collect();
    tube(&path, move |t| r0 + (r1 - r0) * t, sides, true)
}

/// Radius of the forearm's sleeve at the cuff and at the elbow.
pub const FOREARM_RADII: (f32, f32) = (0.031, 0.04);
/// Radius of the upper arm's sleeve at the elbow and towards the shoulder.
pub const UPPER_RADII: (f32, f32) = (0.042, 0.05);

/// Where an arm holding a weapon bends its elbow: out and down.
pub fn pole(left: bool) -> Vec3 {
    mirror(Vec3::new(1.0, -1.0, 0.2), left)
}

/// Where the draw arm's elbow goes at the slack string: down and a little
/// out.
pub const DRAW_POLE_SLACK: Vec3 = Vec3::new(0.4, -1.0, 0.3);
/// Where it goes at full draw: level and back, behind the head.
pub const DRAW_POLE_FULL: Vec3 = Vec3::new(0.5, 0.0, 1.0);

/// Where the draw arm bends its elbow at a draw power.
pub fn draw_pole(power: f32) -> Vec3 {
    DRAW_POLE_SLACK.lerp(DRAW_POLE_FULL, power.clamp(0.0, 1.0))
}

/// One arm as two bars in viewmodel camera space, forearm then upper arm,
/// each from its lower end (-0.5 of a [`sleeve`]) to its upper end, both
/// cut short before the eye. The elbow bends towards `pole`.
pub fn arm_bars(left: bool, pole: Vec3, sleeve_end: Vec3) -> [Transform; 2] {
    let [s, elbow, hand] = arm_bones(left, sleeve_end, pole);
    // Both bars meet at the elbow, so it keeps the wider sleeve's margin.
    let elbow_seen = cut_at_eye(hand, elbow, UPPER_RADII.1);
    let top = cut_at_eye(elbow_seen, s, UPPER_RADII.1);
    // An upper arm cut away whole folds to nothing instead of a flat disc.
    let upper = if elbow_seen.distance(top) < 1e-3 {
        Transform::from_translation(elbow_seen).with_scale(Vec3::ZERO)
    } else {
        bar_between(elbow_seen, top)
    };
    [bar_between(hand, elbow_seen), upper]
}

/// Where the sleeve of the arm holding `equip` meets its cuff, in the
/// weapon's frame: the glove is built there.
pub fn weapon_cuff_mouth(equip: Equip) -> Vec3 {
    mirror(cuff_mouth(&fit(equip)), equip == Equip::Bow)
}

/// Every arm in sight for a weapon posed at `weapon_pose`: the arm that
/// holds it (the left arm for the bow), and for the bow also the right
/// arm drawing the string. Each comes with whether it is a left arm and
/// the transforms of its two bars.
pub fn arms(equip: Equip, weapon_pose: Transform, view: &HeldView) -> Vec<(bool, [Transform; 2])> {
    let left = equip == Equip::Bow;
    let mouth = weapon_pose.transform_point(weapon_cuff_mouth(equip));
    let mut out = vec![(left, arm_bars(left, pole(left), mouth))];
    if equip == Equip::Bow {
        let draw = weapon_pose * draw_hand(view.power);
        let end = draw.transform_point(draw_cuff_mouth());
        out.push((false, arm_bars(false, draw_pole(view.power), end)));
    }
    out
}

/// Points where the finger pads touch the grip, one on each bone (every
/// bone rests on the grip, as the closing test checks), in the frame of a
/// right hand.
pub fn pad_points(fit: &Fit) -> Vec<Vec3> {
    let mut out = Vec::new();
    for f in &FINGERS {
        let joints = finger_joints(fit, f);
        let ac = padded(fit.grip, f.radius);
        for w in joints.windows(2) {
            let flat = |p: Vec3| oval_norm(Vec2::new(p.x, p.z), ac);
            let best = (0..=20)
                .map(|k| w[0].lerp(w[1], k as f32 / 20.0))
                .min_by(|a, b| flat(*a).total_cmp(&flat(*b)))
                .unwrap_or(w[0]);
            let on = Vec2::new(best.x, best.z) / flat(best) * (fit.grip.half() / ac);
            out.push(Vec3::new(on.x, best.y, on.y));
        }
    }
    out
}

/// The middle of the channel the closed fist leaves for the grip, in the
/// frame of a right hand: the pads are scaled so the grip's oval becomes
/// a circle, the centre of the circle that fits them best is found, and
/// scaled back; its height is the pads' mean height.
pub fn fist_centre(fit: &Fit) -> Vec3 {
    let pads = pad_points(fit);
    let n = pads.len() as f32;
    let half = fit.grip.half();
    // Least squares for x^2 + z^2 + D x + E z + F = 0.
    let mut m = Mat3::ZERO;
    let mut rhs = Vec3::ZERO;
    let mut height = 0.0;
    for p in &pads {
        let (x, z) = (p.x / half.x, p.z / half.y);
        let row = Vec3::new(x, z, 1.0);
        m += Mat3::from_cols(row * row.x, row * row.y, row * row.z);
        rhs += row * -(x * x + z * z);
        height += p.y;
    }
    let sol = m.inverse() * rhs;
    Vec3::new(-0.5 * sol.x * half.x, height / n, -0.5 * sol.y * half.y)
}

#[cfg(test)]
mod tests;
