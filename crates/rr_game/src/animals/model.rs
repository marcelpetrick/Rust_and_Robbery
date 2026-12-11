// SPDX-License-Identifier: GPL-3.0-or-later
//! Procedural bodies of cats and dogs, and the meat they want.
//!
//! Both animals are built from lofted ellipsoids, tapered tubes and lathe
//! cones, so they stay engine-free [`MeshData`] until [`spawn_body`]
//! turns them into entities. The root entity stands on the ground at the
//! feet and the animal faces -Z. Seven pivots ([`Part`]) hang under
//! the root; the game poses them with [`pose`] and moves every pivot by
//! [`body_offset`] on top of its rest position.

use crate::level::mesh::{MeshData, to_mesh};
use crate::models::geom;
use bevy::math::{Mat4, Vec2, Vec3};
use bevy::prelude::*;
use rr_core::animal::AnimalKind;
use std::f32::consts::PI;

/// A posable part of an animal body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// Torso with the back stripe.
    Body,
    /// Neck, head, ears, muzzle and eyes.
    Head,
    /// The tail.
    Tail,
    /// Front leg on the left (-X) side.
    FrontLeft,
    /// Front leg on the right (+X) side.
    FrontRight,
    /// Hind leg on the left (-X) side.
    BackLeft,
    /// Hind leg on the right (+X) side.
    BackRight,
}

impl Part {
    /// Every part, bodies first.
    pub const ALL: [Part; 7] = [
        Part::Body,
        Part::Head,
        Part::Tail,
        Part::FrontLeft,
        Part::FrontRight,
        Part::BackLeft,
        Part::BackRight,
    ];
}

/// What the body is doing, chosen by the game from the animal's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Posture {
    /// Normal.
    #[default]
    Stand,
    /// Head up, tail raised (wary cat, suspicious or barking dog).
    Alert,
    /// Cat hissing or screaming (back arched, tail bristled up); dog
    /// growling (head low and forward).
    Arched,
    /// Napping: body low on the ground, legs tucked.
    Lie,
    /// Sniffing, eating or grooming.
    HeadDown,
}

/// Marks a pivot entity under the animal root.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct PartPivot {
    /// Which part this pivot carries.
    pub part: Part,
    /// Rest position relative to the root (feet, facing -Z, +Y up).
    pub rest: Vec3,
}

/// Which of the two coat colours a piece is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    /// The main coat.
    Coat,
    /// Stripes, muzzle, nose, eyes and tail tip.
    Dark,
}

/// The shape of the ears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ears {
    /// Upright cones.
    Pointed,
    /// Hanging flaps.
    Floppy,
}

/// Number of bezier steps along a tail.
const TAIL_STEPS: usize = 12;
/// Rings and segments of every ellipsoid.
const RINGS: u32 = 8;
const SEGMENTS: u32 = 14;
/// Hip angle of a tucked leg (radians, foot swung forward).
const TUCK: f32 = 1.2;
/// Pitch of the torso per unit of stride (radians).
const BODY_PITCH: f32 = 0.02;
/// Breathing nod of the head (radians) and its speed (rad/s).
const BREATH: f32 = 0.02;
const BREATH_SPEED: f32 = 1.7;

/// All the numbers that make a cat a cat and a dog a dog. Positions of
/// parts are relative to the root; meshes are relative to their pivot.
#[derive(Debug)]
struct Spec {
    coat: [f32; 3],
    dark: [f32; 3],
    body_y: f32,
    chest: Vec3,
    chest_z: f32,
    belly: Vec3,
    haunch: Vec3,
    haunch_z: f32,
    stripe: Vec3,
    stripe_y: f32,
    head: Vec3,
    neck: Vec3,
    neck_r: f32,
    skull: Vec3,
    skull_at: Vec3,
    muzzle: Vec3,
    muzzle_at: Vec3,
    muzzle_tone: Tone,
    nose: Vec3,
    eye_r: f32,
    ears: Ears,
    ear: Vec3,
    ear_at: Vec3,
    ear_tilt: f32,
    front: Vec3,
    back: Vec3,
    leg_r: [f32; 3],
    paw: Vec3,
    bend: f32,
    tail: Vec3,
    tail_path: [Vec3; 3],
    tail_r: [f32; 2],
    tail_tip: usize,
    swing: f32,
    bob: f32,
    lie_drop: f32,
    arch_rise: f32,
    /// Head pitch per [`Posture`] (positive lifts the nose).
    head_pitch: [f32; 5],
    /// Tail pitch per posture (negative lifts the tail).
    tail_lift: [f32; 5],
    /// Tail sway amplitude (radians) and speed (rad/s) per posture.
    tail_sway: [(f32, f32); 5],
    eye_height: f32,
    radius: f32,
}

const CAT: Spec = Spec {
    coat: [0.36, 0.30, 0.24],
    dark: [0.16, 0.13, 0.11],
    body_y: 0.19,
    chest: Vec3::new(0.055, 0.062, 0.09),
    chest_z: -0.07,
    belly: Vec3::new(0.048, 0.055, 0.1),
    haunch: Vec3::new(0.058, 0.062, 0.09),
    haunch_z: 0.09,
    stripe: Vec3::new(0.012, 0.012, 0.17),
    stripe_y: 0.058,
    head: Vec3::new(0.0, 0.235, -0.13),
    neck: Vec3::new(0.0, -0.025, 0.04),
    neck_r: 0.026,
    skull: Vec3::new(0.04, 0.037, 0.042),
    skull_at: Vec3::new(0.0, 0.03, -0.07),
    muzzle: Vec3::new(0.02, 0.016, 0.024),
    muzzle_at: Vec3::new(0.0, 0.012, -0.105),
    muzzle_tone: Tone::Coat,
    nose: Vec3::new(0.009, 0.006, 0.007),
    eye_r: 0.007,
    ears: Ears::Pointed,
    ear: Vec3::new(0.02, 0.05, 0.008),
    ear_at: Vec3::new(0.026, 0.058, -0.065),
    ear_tilt: 0.25,
    front: Vec3::new(0.04, 0.18, -0.1),
    back: Vec3::new(0.045, 0.18, 0.11),
    leg_r: [0.02, 0.024, 0.011],
    paw: Vec3::new(0.014, 0.01, 0.02),
    bend: 0.02,
    tail: Vec3::new(0.0, 0.2, 0.17),
    tail_path: [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, -0.02, 0.17),
        Vec3::new(0.0, 0.06, 0.3),
    ],
    tail_r: [0.015, 0.009],
    tail_tip: 10,
    swing: 0.6,
    bob: 0.006,
    lie_drop: 0.12,
    arch_rise: 0.025,
    head_pitch: [0.0, 0.25, -0.2, -0.15, -0.6],
    tail_lift: [-0.2, -0.7, -1.3, 0.1, -0.1],
    tail_sway: [
        (0.15, 1.3),
        (0.35, 4.0),
        (0.05, 7.0),
        (0.04, 0.8),
        (0.1, 1.0),
    ],
    eye_height: 0.28,
    radius: 0.14,
};

const DOG: Spec = Spec {
    coat: [0.50, 0.38, 0.24],
    dark: [0.16, 0.12, 0.09],
    body_y: 0.42,
    chest: Vec3::new(0.14, 0.17, 0.21),
    chest_z: -0.17,
    belly: Vec3::new(0.125, 0.15, 0.26),
    haunch: Vec3::new(0.13, 0.16, 0.2),
    haunch_z: 0.2,
    stripe: Vec3::new(0.05, 0.02, 0.22),
    stripe_y: 0.14,
    head: Vec3::new(0.0, 0.58, -0.25),
    neck: Vec3::new(0.0, -0.03, 0.06),
    neck_r: 0.085,
    skull: Vec3::new(0.095, 0.09, 0.11),
    skull_at: Vec3::new(0.0, 0.04, -0.1),
    muzzle: Vec3::new(0.06, 0.055, 0.09),
    muzzle_at: Vec3::new(0.0, 0.0, -0.19),
    muzzle_tone: Tone::Dark,
    nose: Vec3::new(0.03, 0.025, 0.018),
    eye_r: 0.012,
    ears: Ears::Floppy,
    ear: Vec3::new(0.014, 0.07, 0.05),
    ear_at: Vec3::new(0.095, 0.045, -0.05),
    ear_tilt: 0.3,
    front: Vec3::new(0.09, 0.4, -0.2),
    back: Vec3::new(0.1, 0.4, 0.22),
    leg_r: [0.055, 0.065, 0.032],
    paw: Vec3::new(0.04, 0.025, 0.06),
    bend: 0.05,
    tail: Vec3::new(0.0, 0.5, 0.38),
    tail_path: [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, -0.02, 0.14),
        Vec3::new(0.0, -0.08, 0.26),
    ],
    tail_r: [0.04, 0.02],
    tail_tip: 10,
    swing: 0.5,
    bob: 0.012,
    lie_drop: 0.245,
    arch_rise: 0.01,
    head_pitch: [0.0, 0.25, -0.35, -0.1, -0.6],
    tail_lift: [-0.35, -0.8, -0.7, 0.2, -0.3],
    tail_sway: [
        (0.12, 1.2),
        (0.3, 3.0),
        (0.04, 6.0),
        (0.03, 0.7),
        (0.1, 1.0),
    ],
    eye_height: 0.65,
    radius: 0.3,
};

fn spec(kind: AnimalKind) -> &'static Spec {
    match kind {
        AnimalKind::Cat => &CAT,
        AnimalKind::Dog => &DOG,
    }
}

/// Rest position of a part's pivot relative to the root (feet, facing -Z,
/// +Y up).
pub fn pivot(kind: AnimalKind, part: Part) -> Vec3 {
    let s = spec(kind);
    let side = |p: Vec3, sign: f32| Vec3::new(sign * p.x, p.y, p.z);
    match part {
        Part::Body => Vec3::new(0.0, s.body_y, 0.0),
        Part::Head => s.head,
        Part::Tail => s.tail,
        Part::FrontLeft => side(s.front, -1.0),
        Part::FrontRight => side(s.front, 1.0),
        Part::BackLeft => side(s.back, -1.0),
        Part::BackRight => side(s.back, 1.0),
    }
}

/// An ellipsoid with these radii around `at`.
fn blob(radii: Vec3, at: Vec3) -> MeshData {
    geom::transformed(
        &geom::ellipsoid(radii, RINGS, SEGMENTS),
        Mat4::from_translation(at),
    )
}

/// A straight-ish limb: a tube along `path` whose radius runs from
/// `r0` to `r1` over the stretch `lo..hi` of the whole limb.
fn limb(path: &[Vec3], r0: f32, r1: f32, lo: f32, hi: f32) -> MeshData {
    geom::tube(path, |t| r0 + (r1 - r0) * (lo + t * (hi - lo)), 10, true)
}

/// The torso: chest, belly and haunch ellipsoids and a dark back stripe.
fn body_pieces(s: &Spec) -> Vec<(Tone, MeshData)> {
    let coat = geom::merged([
        &blob(s.chest, Vec3::new(0.0, 0.0, s.chest_z)),
        &blob(s.belly, Vec3::new(0.0, -0.005, 0.0)),
        &blob(s.haunch, Vec3::new(0.0, 0.0, s.haunch_z)),
    ]);
    vec![
        (Tone::Coat, coat),
        (Tone::Dark, blob(s.stripe, Vec3::new(0.0, s.stripe_y, 0.0))),
    ]
}

/// One ear, mirrored for `side` (-1 left, +1 right).
fn ear(s: &Spec, side: f32) -> MeshData {
    let (base, dir) = match s.ears {
        Ears::Pointed => {
            let cone = [(0.0, 0.0), (1.0, 0.0), (0.7, 0.55), (0.3, 0.85), (0.0, 1.0)];
            let profile: Vec<Vec2> = cone.iter().map(|&(r, h)| Vec2::new(r, h)).collect();
            (
                geom::transformed(&geom::lathe(&profile, 8), Mat4::from_scale(s.ear)),
                -1.0,
            )
        }
        Ears::Floppy => (geom::ellipsoid(s.ear, RINGS, SEGMENTS), 1.0),
    };
    let at = Vec3::new(side * s.ear_at.x, s.ear_at.y, s.ear_at.z);
    geom::transformed(
        &base,
        Mat4::from_translation(at) * Mat4::from_rotation_z(dir * side * s.ear_tilt),
    )
}

/// Neck, skull, muzzle, nose, eyes and ears.
fn head_pieces(s: &Spec) -> Vec<(Tone, MeshData)> {
    let neck = geom::tube(&[s.neck, s.skull_at], |_| s.neck_r, 10, true);
    let skull = geom::merged([&neck, &blob(s.skull, s.skull_at)]);
    let nose_at = s.muzzle_at + Vec3::new(0.0, s.muzzle.y * 0.3, -s.muzzle.z);
    let eye = |side: f32| {
        let k = Vec3::new(side * 0.6, 0.35, -0.75);
        blob(Vec3::splat(s.eye_r), s.skull_at + s.skull * k)
    };
    let ears = geom::merged([&ear(s, -1.0), &ear(s, 1.0)]);
    let dark = geom::merged([&blob(s.nose, nose_at), &eye(-1.0), &eye(1.0)]);
    vec![
        (Tone::Coat, geom::merged([&skull, &ears])),
        (s.muzzle_tone, blob(s.muzzle, s.muzzle_at)),
        (Tone::Dark, dark),
    ]
}

/// The tail: a bezier tube with a dark tip.
fn tail_pieces(s: &Spec) -> Vec<(Tone, MeshData)> {
    let [a, b, c] = s.tail_path;
    let path = geom::bezier(a, b, c, TAIL_STEPS as u32);
    let split = s.tail_tip as f32 / TAIL_STEPS as f32;
    let [r0, r1] = s.tail_r;
    vec![
        (Tone::Coat, limb(&path[..=s.tail_tip], r0, r1, 0.0, split)),
        (Tone::Dark, limb(&path[s.tail_tip..], r0, r1, split, 1.0)),
    ]
}

/// A leg hanging from its pivot to the ground, with a paw. Hind legs get a
/// thicker thigh.
fn leg_pieces(s: &Spec, part: Part) -> Vec<(Tone, MeshData)> {
    let hind = matches!(part, Part::BackLeft | Part::BackRight);
    let (top, drop) = if hind {
        (s.leg_r[1], s.back.y)
    } else {
        (s.leg_r[0], s.front.y)
    };
    let foot = Vec3::new(0.0, s.paw.y - drop, 0.0);
    let knee = Vec3::new(0.0, -drop * 0.5, if hind { s.bend } else { -s.bend * 0.5 });
    let path = geom::bezier(Vec3::ZERO, knee, foot, 6);
    let paw = blob(s.paw, foot + Vec3::new(0.0, 0.0, -s.paw.z * 0.4));
    vec![(
        Tone::Coat,
        geom::merged([&limb(&path, top, s.leg_r[2], 0.0, 1.0), &paw]),
    )]
}

/// The meshes of one part, relative to its pivot, with their tones.
pub fn pieces(kind: AnimalKind, part: Part) -> Vec<(Tone, MeshData)> {
    let s = spec(kind);
    match part {
        Part::Body => body_pieces(s),
        Part::Head => head_pieces(s),
        Part::Tail => tail_pieces(s),
        leg => leg_pieces(s, leg),
    }
}

/// The paint of a tone on this animal.
pub fn tone_color(kind: AnimalKind, tone: Tone) -> Color {
    let s = spec(kind);
    let [r, g, b] = match tone {
        Tone::Coat => s.coat,
        Tone::Dark => s.dark,
    };
    Color::srgb(r, g, b)
}

/// Spawns the visible body under `root`: one pivot per [`Part`] with the
/// meshes as its children.
pub fn spawn_body(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    root: Entity,
    kind: AnimalKind,
) {
    let mut paint = |tone| {
        materials.add(StandardMaterial {
            base_color: tone_color(kind, tone),
            perceptual_roughness: 0.95,
            ..default()
        })
    };
    let coat = paint(Tone::Coat);
    let dark = paint(Tone::Dark);
    for part in Part::ALL {
        let rest = pivot(kind, part);
        let holder = commands
            .spawn((
                PartPivot { part, rest },
                Transform::from_translation(rest),
                Visibility::default(),
                ChildOf(root),
            ))
            .id();
        for (tone, data) in pieces(kind, part) {
            let material = match tone {
                Tone::Coat => coat.clone(),
                Tone::Dark => dark.clone(),
            };
            commands.spawn((
                Mesh3d(meshes.add(to_mesh(data))),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                ChildOf(holder),
            ));
        }
    }
}

/// Local rotation of a part's pivot for the posture, the walk phase
/// (radians, one stride per TAU), the stride amount 0..=1 (0 standing) and
/// a free-running time in seconds (tail sway, breathing).
///
/// Diagonal legs (front left with back right, front right with back left)
/// swing together and opposite to the other pair.
pub fn pose(
    kind: AnimalKind,
    part: Part,
    posture: Posture,
    phase: f32,
    stride: f32,
    time: f32,
) -> Quat {
    let s = spec(kind);
    let p = posture as usize;
    let leg = |sign: f32| {
        if posture == Posture::Lie {
            Quat::from_rotation_x(TUCK)
        } else {
            Quat::from_rotation_x(sign * s.swing * stride * phase.sin())
        }
    };
    match part {
        Part::Body => Quat::from_rotation_x(BODY_PITCH * stride * (2.0 * phase).sin()),
        Part::Head => Quat::from_rotation_x(s.head_pitch[p] + BREATH * (time * BREATH_SPEED).sin()),
        Part::Tail => {
            let (amp, speed) = s.tail_sway[p];
            Quat::from_rotation_y(amp * (time * speed).sin())
                * Quat::from_rotation_x(s.tail_lift[p])
        }
        Part::FrontLeft | Part::BackRight => leg(1.0),
        Part::FrontRight | Part::BackLeft => leg(-1.0),
    }
}

/// Offset of the whole body (the Body pivot's translation minus its rest)
/// for walk bob and posture. Apply it to every pivot: lying lowers the
/// animal, an arched back rises a little, walking bobs twice per stride.
pub fn body_offset(kind: AnimalKind, posture: Posture, phase: f32, stride: f32) -> Vec3 {
    let s = spec(kind);
    let y = match posture {
        Posture::Lie => -s.lie_drop,
        Posture::Arched => s.arch_rise + s.bob * stride * (2.0 * phase).cos(),
        _ => s.bob * stride * (2.0 * phase).cos(),
    };
    Vec3::new(0.0, y, 0.0)
}

/// Eye height above the feet, for line-of-sight tests.
pub fn eye_height(kind: AnimalKind) -> f32 {
    spec(kind).eye_height
}

/// Body radius for bumping into the animal.
pub fn body_radius(kind: AnimalKind) -> f32 {
    spec(kind).radius
}

/// Mesh of a piece of meat, a lumpy ham hock with a bone end, lying along
/// X and resting on y = 0.
pub fn meat_mesh() -> MeshData {
    let knuckle = [
        (0.0, 0.0),
        (0.045, 0.012),
        (0.065, 0.05),
        (0.062, 0.09),
        (0.04, 0.13),
        (0.016, 0.16),
        (0.013, 0.175),
        (0.02, 0.185),
        (0.022, 0.196),
        (0.012, 0.2),
        (0.0, 0.2),
    ];
    let profile: Vec<Vec2> = knuckle.iter().map(|&(r, h)| Vec2::new(r, h)).collect();
    let lumpy = geom::lathe_warped(&profile, 16, |angle, v| {
        1.0 + 0.12 * (3.0 * angle + 6.0 * v).sin() * (1.0 - v)
    });
    let lying = geom::transformed(&lumpy, Mat4::from_rotation_z(-PI / 2.0));
    let lowest = lying
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    geom::transformed(&lying, Mat4::from_translation(Vec3::new(0.0, -lowest, 0.0)))
}

/// The colour of cooked meat.
pub fn meat_color() -> Color {
    Color::srgb(0.55, 0.28, 0.2)
}

#[cfg(test)]
mod tests;
