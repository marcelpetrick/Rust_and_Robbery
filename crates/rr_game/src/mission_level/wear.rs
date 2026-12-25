// SPDX-License-Identifier: GPL-3.0-or-later
//! The age of the mission walls (WISH-089): chipped caps and plinths,
//! missing stones, cracks, damp, moss, rust run down from iron fittings,
//! patches of fallen plaster and a little rubble at the foot of a wall.
//!
//! [`plan`] reads the finished boxes of a scene and returns a separate
//! [`Weathering`]; it borrows the boxes and changes none of them. The
//! spawner draws the weathering only: no part of it collides, climbs, lights
//! or hides anyone, so the walk grid, climbing, light and sight rules stay
//! as they were. Chipped pieces replace only boxes that never collide (caps
//! and plinths); stains float a few millimetres in front of a wall face;
//! rubble lies on the floor in front of a wall, at most [`RUBBLE_RISE`]
//! high, away from doors, ladders, items and props.

use super::convert::{Face, to_vec, top_below};
use super::look::Look;
use super::scene::{
    EPS, MissionScene, SceneBox, SceneProp, overlaps, overlaps_xz, subtract_all, touches_xz,
};
use crate::collision::Aabb;
use crate::level::mesh::MeshData;
use crate::textures::noise::{hash2, unit};
use crate::textures::stain::{self, Stain};
use bevy::prelude::*;
use std::f32::consts::PI;

/// Highest top of a rubble stone above the floor it lies on, in metres.
pub const RUBBLE_RISE: f32 = 0.08;

/// A stain on a wall face: a quad that shows one variant of its atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decal {
    /// Which stain.
    pub stain: Stain,
    /// Centre of the quad, a few millimetres in front of the face.
    pub center: Vec3,
    /// Outward normal of the face.
    pub normal: Vec3,
    /// Half width: from the centre to the right edge.
    pub right: Vec3,
    /// Half height: from the centre to the top edge.
    pub up: Vec3,
    /// Which quarter of the atlas.
    pub variant: u32,
    /// Shown mirrored left to right.
    pub mirror: bool,
}

impl Decal {
    /// The thin box the quad fills.
    pub fn bounds(&self) -> Aabb {
        let reach = self.right.abs() + self.up.abs() + self.normal.abs() * 0.001;
        Aabb::from_center(self.center, reach)
    }
}

/// A loose stone at the foot of a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rubble {
    /// Centre of the stone.
    pub center: Vec3,
    /// Half size before the turn.
    pub half: Vec3,
    /// Turn about +Y in radians.
    pub yaw: f32,
    /// Surface.
    pub look: Look,
}

impl Rubble {
    /// The box the turned stone fits in.
    pub fn bounds(&self) -> Aabb {
        let r = self.half.x.hypot(self.half.z);
        Aabb::from_center(self.center, Vec3::new(r, self.half.y, r))
    }
}

/// A box drawn in pieces, with bites taken out of its edges.
#[derive(Debug, Clone, PartialEq)]
pub struct Chipped {
    /// Index of the box in the scene's list.
    pub index: usize,
    /// What is left of it.
    pub pieces: Vec<Aabb>,
}

/// Everything that makes the walls of a mission look old.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weathering {
    /// Caps and plinths with chipped edges.
    pub chipped: Vec<Chipped>,
    /// Stains on wall faces.
    pub decals: Vec<Decal>,
    /// Loose stones on the floor.
    pub rubble: Vec<Rubble>,
}

/// One mesh of quads for `decals`, each showing its quarter of the
/// atlas, mirrored where the decal says so.
pub fn decal_mesh(decals: &[&Decal]) -> MeshData {
    let mut m = MeshData::default();
    for d in decals {
        let base = m.positions.len() as u32;
        let (min, max) = stain::variant_rect(d.variant);
        let (u0, u1) = if d.mirror {
            (max.x, min.x)
        } else {
            (min.x, max.x)
        };
        let along = d.right.normalize_or_zero() * if d.mirror { -1.0 } else { 1.0 };
        // The painted "up" (towards -V) is w * cross(N, T).
        let w = if d.normal.cross(along).dot(d.up) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        for (sx, sy, u, v) in [
            (-1.0, -1.0, u0, max.y),
            (1.0, -1.0, u1, max.y),
            (1.0, 1.0, u1, min.y),
            (-1.0, 1.0, u0, min.y),
        ] {
            m.positions
                .push((d.center + d.right * sx + d.up * sy).to_array());
            m.normals.push(d.normal.to_array());
            m.uvs.push([u, v]);
            m.tangents.push([along.x, along.y, along.z, w]);
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    m
}

/// The seed of a level's weathering, from its name.
pub fn seed_of(name: &str) -> u32 {
    crate::textures::wear::fnv1a(name.as_bytes())
}

/// Footprints the rubble keeps clear of: door openings, ladders, items and
/// props, each with room around it.
pub fn keep_clear(scene: &MissionScene) -> Vec<Aabb> {
    let around = |c: Vec3, r: f32| Aabb::from_center(c, Vec3::new(r, 2.0, r));
    let grown = |a: &Aabb, r: f32| Aabb {
        min: a.min - Vec3::new(r, 0.0, r),
        max: a.max + Vec3::new(r, 0.0, r),
    };
    let doors = scene.doors.iter().map(|d| {
        let s = d.opening.max - d.opening.min;
        // Room for the leaf to swing and for the player to pass.
        grown(&d.opening, 0.5 + s.x.max(s.z))
    });
    let ladders = scene.ladders.iter().map(|l| grown(l, 0.5));
    let items = scene.items.iter().map(|i| around(to_vec(i.pos), 0.6));
    let props = scene.props.iter().filter_map(|p| match *p {
        SceneProp::Model { at, .. } | SceneProp::Fabric { at, .. } => Some(around(at, 0.5)),
        SceneProp::Cylinder { center, radius, .. } | SceneProp::Ball { center, radius, .. } => {
            Some(around(center, radius + 0.2))
        }
        SceneProp::Flame { .. } | SceneProp::Gable { .. } => None,
    });
    doors.chain(ladders).chain(items).chain(props).collect()
}

/// How far a stain floats in front of its face, plus [`LAYER`] per kind of
/// stain, so stains that overlap never share a plane.
const OFFSET: f32 = 0.003;
/// Gap between the planes of two kinds of stain.
const LAYER: f32 = 0.001;
/// Length of a wall stretch that gets its own roll of the dice.
const SLOT: f32 = 1.6;
/// How far around a face the planner looks for floors and neighbours.
const REACH: f32 = 0.8;

/// Salts of the separate choices.
mod salt {
    pub const DAMP: u32 = 1;
    pub const MOSS: u32 = 2;
    pub const HOLE: u32 = 3;
    pub const CRACK: u32 = 4;
    pub const PLASTER: u32 = 5;
    pub const RUBBLE: u32 = 6;
    pub const STREAK: u32 = 7;
    pub const CHIP: u32 = 8;
    pub const SIZE: u32 = 9;
}

/// A number in `0..1` for choice `what` at (`a`, `b`).
fn roll(seed: u32, what: u32, a: i32, b: i32) -> f32 {
    unit(hash2(
        a,
        b,
        seed.wrapping_add(what.wrapping_mul(0x9E37_79B9)),
    ))
}

/// A box as the planner sees it: its bounds, and its turn if it has one.
#[derive(Debug, Clone, Copy)]
struct Solid {
    /// Smallest axis-aligned box that holds it.
    bounds: Aabb,
    /// Centre, inverse turn and half size of a turned box.
    turn: Option<(Vec3, Quat, Vec3)>,
}

impl Solid {
    /// The solid of a scene box.
    fn of(b: &SceneBox) -> Self {
        if b.rotation == Quat::IDENTITY {
            return Self {
                bounds: b.aabb(),
                turn: None,
            };
        }
        let m = Mat3::from_quat(b.rotation);
        let reach =
            m.x_axis.abs() * b.half.x + m.y_axis.abs() * b.half.y + m.z_axis.abs() * b.half.z;
        Self {
            bounds: Aabb::from_center(b.center, reach),
            turn: Some((b.center, b.rotation.inverse(), b.half)),
        }
    }

    /// Shares volume with `a`. A turned box (a roof, a brace) is tested at
    /// 27 points spread over `a`, so a sloping roof does not hide the
    /// walls under it.
    fn hits(&self, a: &Aabb) -> bool {
        if !overlaps(&self.bounds, a) {
            return false;
        }
        let Some((c, inverse, half)) = self.turn else {
            return true;
        };
        let size = a.max - a.min;
        (0..27).any(|i| {
            let f = Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32) * 0.5;
            let local = inverse * (a.min + size * f - c);
            local.abs().cmplt(half - Vec3::splat(EPS)).all()
        })
    }
}

/// The face of a wall box that may carry stains, with what lies near it.
struct Host {
    /// Its bounds.
    bounds: Aabb,
    /// The face.
    face: Face,
    /// Its surface.
    look: Look,
    /// Every box near the face.
    near: Vec<Solid>,
    /// Colliders near the face (the floors in front of it among them).
    floors: Vec<Aabb>,
    /// Iron fittings near the face.
    irons: Vec<Aabb>,
    /// What is left of the box when it is drawn chipped.
    pieces: Option<Vec<Aabb>>,
}

impl Host {
    /// The floor in front of the face at `l`: the same top 0.15 m and
    /// 0.6 m out, below the middle of the face (a slab flush with its top
    /// is a ceiling, not a floor).
    fn floor_at(&self, l: f32) -> Option<f32> {
        let mid = f32::midpoint(self.bounds.min.y, self.bounds.max.y);
        let near = top_below(&self.floors, self.face.at(l, mid, 0.15))?;
        let far = top_below(&self.floors, self.face.at(l, mid, 0.6))?;
        ((near - far).abs() < EPS).then_some(near)
    }

    /// Open sky above the floor at `l`.
    fn outdoors(&self, l: f32, floor: f32) -> bool {
        let p = self.face.at(l, floor + 0.3, 0.3);
        !self
            .near
            .iter()
            .any(|b| b.bounds.contains_xz(p) && b.bounds.min.y > p.y)
    }

    /// A stain on the face around (`l`, `y`), if it lies wholly on the
    /// face over the same floor and nothing covers it.
    fn decal(
        &self,
        stain: Stain,
        at: (f32, f32),
        half: Vec2,
        floor: f32,
        bits: u32,
    ) -> Option<Decal> {
        let (l, y) = at;
        let f = &self.face;
        let on_face = l - half.x >= f.l0 + 0.03
            && l + half.x <= f.l1 - 0.03
            && y - half.y >= floor.max(self.bounds.min.y)
            && y + half.y <= self.bounds.max.y - 0.02;
        if !on_face
            || self.floor_at(l - half.x) != Some(floor)
            || self.floor_at(l + half.x) != Some(floor)
        {
            return None;
        }
        let normal = f.normal();
        let d = Decal {
            stain,
            center: f.at(l, y, OFFSET + LAYER * f32::from(stain as u8)),
            normal,
            right: Vec3::Y.cross(normal) * half.x,
            up: Vec3::Y * half.y,
            variant: bits % 4,
            mirror: bits & 4 != 0,
        };
        let bounds = d.bounds();
        // On a chipped box every corner must lie on a piece, not over a bite.
        let whole = self.pieces.as_ref().is_none_or(|pieces| {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .all(|&(sx, sy)| {
                    let corner = d.center + d.right * sx + d.up * sy - normal * 0.01;
                    pieces.iter().any(|piece| piece.contains(corner))
                })
        });
        (whole && !self.near.iter().any(|b| b.hits(&bounds))).then_some(d)
    }
}

/// The look, bounds and direction (along X?) of a stone, trim or plaster
/// box that can carry stains: unturned, at least 0.5 m long and 0.35 m
/// high, at most 1 m thick.
fn wall_like(b: &SceneBox) -> Option<(Look, Aabb, bool)> {
    let look = b
        .look
        .filter(|l| matches!(l, Look::Stone | Look::StoneTrim | Look::Plaster))?;
    let bounds = b.aabb();
    let s = bounds.max - bounds.min;
    let along_x = s.x >= s.z;
    let (long, thin) = if along_x { (s.x, s.z) } else { (s.z, s.x) };
    let fits = b.rotation == Quat::IDENTITY && long >= 0.5 && thin <= 1.0 && s.y >= 0.35;
    fits.then_some((look, bounds, along_x))
}

/// Both faces of every wall box (see [`wall_like`]), with what lies near.
fn hosts(boxes: &[SceneBox], all: &[Solid], chipped: &[Chipped]) -> Vec<Host> {
    let mut out = Vec::new();
    for (index, b) in boxes.iter().enumerate() {
        let Some((look, bounds, along_x)) = wall_like(b) else {
            continue;
        };
        let grown = Aabb {
            min: bounds.min - Vec3::new(REACH, 0.0, REACH),
            max: bounds.max + Vec3::new(REACH, 0.0, REACH),
        };
        let close: Vec<usize> = (0..boxes.len())
            .filter(|&i| i != index && touches_xz(&all[i].bounds, &grown))
            .collect();
        for sign in [-1.0, 1.0] {
            out.push(Host {
                bounds,
                pieces: chipped
                    .iter()
                    .find(|c| c.index == index)
                    .map(|c| c.pieces.clone()),
                face: Face::of(&bounds, along_x, sign),
                look,
                near: close.iter().map(|&i| all[i]).collect(),
                floors: close
                    .iter()
                    .filter(|&&i| boxes[i].collide)
                    .map(|&i| all[i].bounds)
                    .collect(),
                irons: close
                    .iter()
                    .filter(|&&i| {
                        boxes[i].look == Some(Look::Iron) && boxes[i].rotation == Quat::IDENTITY
                    })
                    .map(|&i| all[i].bounds)
                    .collect(),
            });
        }
    }
    out
}

/// Seeded choices of one stretch of a face.
struct Dice {
    seed: u32,
    face: i32,
    slot: i32,
}

impl Dice {
    /// A number in `0..1` for choice `what`, the `k`th time.
    fn roll(&self, what: u32, k: i32) -> f32 {
        roll(self.seed, what, self.face, self.slot * 64 + k)
    }

    /// Raw bits for choice `what`.
    fn bits(&self, what: u32) -> u32 {
        hash2(
            self.face,
            self.slot,
            self.seed ^ what.wrapping_mul(0x85EB_CA77),
        )
    }
}

/// The weathering of `boxes`, seeded by `seed`; rubble keeps clear of
/// `clear`.
pub fn plan(boxes: &[SceneBox], clear: &[Aabb], seed: u32) -> Weathering {
    let all: Vec<Solid> = boxes.iter().map(Solid::of).collect();
    let mut w = Weathering {
        chipped: chipped(boxes, seed),
        ..Weathering::default()
    };
    for (face_id, host) in (0..).zip(hosts(boxes, &all, &w.chipped).iter()) {
        streaks(host, seed, face_id, &mut w.decals);
        let f = &host.face;
        let slots = ((f.l1 - f.l0) / SLOT).round().max(1.0);
        let width = (f.l1 - f.l0) / slots;
        for k in 0..slots as i32 {
            let dice = Dice {
                seed,
                face: face_id,
                slot: k,
            };
            let l = f.l0 + width * (k as f32 + 0.5);
            stretch(host, &dice, l, width, clear, &mut w);
        }
    }
    w
}

/// Rust run down the face from every iron fitting that sits on it.
fn streaks(host: &Host, seed: u32, face_id: i32, out: &mut Vec<Decal>) {
    let f = &host.face;
    for (k, iron) in (0..).zip(&host.irons) {
        let (near, l0, l1) = if f.along_x {
            (
                if f.sign > 0.0 { iron.min.z } else { iron.max.z },
                iron.min.x,
                iron.max.x,
            )
        } else {
            (
                if f.sign > 0.0 { iron.min.x } else { iron.max.x },
                iron.min.z,
                iron.max.z,
            )
        };
        let l = f32::midpoint(l0, l1);
        if (near - f.plane).abs() > 0.03 || !(f.l0..=f.l1).contains(&l) {
            continue;
        }
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let top = iron.min.y - 0.003;
        let length = 0.4 + 0.5 * roll(seed, salt::STREAK, face_id, k);
        let bottom = (top - length).max(floor + 0.05);
        if top - bottom < 0.12 {
            continue;
        }
        let half = Vec2::new(((l1 - l0) * 0.65).clamp(0.05, 0.22), (top - bottom) * 0.5);
        let bits = hash2(face_id, k, seed ^ salt::STREAK);
        out.extend(host.decal(Stain::Streak, (l, top - half.y), half, floor, bits));
    }
}

/// The stains and rubble of one stretch of a face around `l`.
fn stretch(host: &Host, dice: &Dice, l: f32, width: f32, clear: &[Aabb], w: &mut Weathering) {
    let Some(floor) = host.floor_at(l) else {
        return;
    };
    let top = host.bounds.max.y;
    let foot = floor >= host.bounds.min.y - 0.05;
    let base = if foot { floor } else { host.bounds.min.y };
    let outdoors = foot && host.outdoors(l, floor);
    // Above the panelling of a room, or near the bottom of a piece of wall
    // high above the floor.
    let lift = if foot { 1.1 } else { 0.15 };
    let r = |what, k| dice.roll(what, k);
    let jitter = |what, half: f32| l + (r(what, 9) - 0.5) * (width - 2.0 * half - 0.1).max(0.0);
    let mut add = |stain, at: (f32, f32), half: Vec2, what| {
        w.decals
            .extend(host.decal(stain, at, half, floor, dice.bits(what)));
    };
    let stone = host.look != Look::Plaster;
    let damp_chance = if stone { 0.3 } else { 0.25 };
    if foot && r(salt::DAMP, 0) < damp_chance {
        let half = Vec2::new(0.3 + 0.3 * r(salt::SIZE, 0), 0.25 + 0.2 * r(salt::SIZE, 1));
        let half = Vec2::new(half.x, half.y.min((top - floor - 0.03) * 0.5));
        add(
            Stain::Damp,
            (jitter(salt::DAMP, half.x), floor + 0.002 + half.y),
            half,
            salt::DAMP,
        );
    }
    if stone && outdoors && r(salt::MOSS, 0) < 0.35 {
        let half = Vec2::new(
            0.15 + 0.17 * r(salt::SIZE, 2),
            0.1 + 0.12 * r(salt::SIZE, 3),
        );
        add(
            Stain::Moss,
            (jitter(salt::MOSS, half.x), floor + 0.002 + half.y),
            half,
            salt::MOSS,
        );
    }
    if stone && r(salt::HOLE, 0) < 0.22 {
        let hw = 0.12 + 0.08 * r(salt::SIZE, 4);
        let half = Vec2::new(hw, hw * 0.62);
        let y = top - 0.17 - half.y - 0.3 * r(salt::SIZE, 5);
        add(
            Stain::Hole,
            (jitter(salt::HOLE, half.x), y),
            half,
            salt::HOLE,
        );
    }
    let crack_chance = if stone { 0.14 } else { 0.2 };
    if r(salt::CRACK, 0) < crack_chance {
        let half = Vec2::new(
            0.12 + 0.08 * r(salt::SIZE, 6),
            0.35 + 0.25 * r(salt::SIZE, 7),
        );
        let y = base + lift + half.y + 0.6 * r(salt::SIZE, 8);
        add(
            Stain::Crack,
            (jitter(salt::CRACK, half.x), y),
            half,
            salt::CRACK,
        );
    }
    if !stone && r(salt::PLASTER, 0) < 0.3 {
        let hw = 0.22 + 0.23 * r(salt::SIZE, 10);
        let half = Vec2::new(hw, hw * (0.7 + 0.3 * r(salt::SIZE, 11)));
        let y = base + lift + half.y + 0.7 * r(salt::SIZE, 12);
        add(
            Stain::Plaster,
            (jitter(salt::PLASTER, half.x), y),
            half,
            salt::PLASTER,
        );
    }
    if host.look == Look::Stone && outdoors && r(salt::RUBBLE, 0) < 0.45 {
        rubble(
            host,
            dice,
            (jitter(salt::RUBBLE, 0.3), floor),
            clear,
            &mut w.rubble,
        );
    }
}

/// A few loose stones in front of the face around `l`, each lying flat on
/// `floor` and clear of every box and of `clear`.
fn rubble(host: &Host, dice: &Dice, (l, floor): (f32, f32), clear: &[Aabb], out: &mut Vec<Rubble>) {
    let r = |k| dice.roll(salt::RUBBLE, k);
    let count = 3 + (r(1) * 4.0) as i32;
    let reach = 0.16 + 0.25 * r(2);
    for s in 0..count {
        let k = 8 + s * 8;
        let half = Vec3::new(
            0.035 + 0.045 * r(k),
            0.012 + 0.02 * r(k + 1),
            0.03 + 0.03 * r(k + 2),
        );
        let along = l + (r(k + 3) - 0.5) * 0.6;
        let out_by = (reach + (r(k + 4) - 0.5) * 0.24).max(0.11);
        let stone = Rubble {
            center: host.face.at(along, floor + half.y, out_by),
            half,
            yaw: r(k + 5) * PI,
            look: if r(k + 6) < 0.6 {
                Look::Stone
            } else {
                Look::StoneTrim
            },
        };
        let b = stone.bounds();
        let level = [b.min.x, b.max.x]
            .into_iter()
            .flat_map(|x| [b.min.z, b.max.z].map(|z| Vec3::new(x, stone.center.y, z)))
            .all(|p| top_below(&host.floors, p).is_some_and(|t| (t - floor).abs() < 1e-4));
        let lifted = Aabb {
            min: b.min + Vec3::Y * 0.002,
            max: b.max,
        };
        if level
            && !host.near.iter().any(|x| x.hits(&lifted))
            && !clear.iter().any(|c| overlaps_xz(c, &b))
        {
            out.push(stone);
        }
    }
}

/// Caps and plinths (stone trim that never collides) with bites out of
/// their top edges; a cap sometimes loses a whole stone.
fn chipped(boxes: &[SceneBox], seed: u32) -> Vec<Chipped> {
    let colliders: Vec<Aabb> = boxes
        .iter()
        .filter(|b| b.collide)
        .map(SceneBox::aabb)
        .collect();
    let mut out = Vec::new();
    for (id, (index, b)) in (0..).zip(boxes.iter().enumerate()) {
        if b.collide
            || !b.casts_shadow
            || b.rotation != Quat::IDENTITY
            || b.look != Some(Look::StoneTrim)
        {
            continue;
        }
        let whole = b.aabb();
        let size = whole.max - whole.min;
        let along_x = size.x >= size.z;
        let (long, thin) = if along_x {
            (size.x, size.z)
        } else {
            (size.z, size.x)
        };
        if long < 1.0 || thin > 1.0 || !(0.1..=1.0).contains(&size.y) {
            continue;
        }
        let cap = size.y < 0.3;
        let slots = (long / 2.2).round().max(1.0);
        let mut bites = Vec::new();
        for k in 0..slots as i32 {
            let chance = |n: i32| roll(seed, salt::CHIP, id, k * 16 + n);
            if chance(0) >= if cap { 0.55 } else { 0.3 } {
                continue;
            }
            let open = |sign: f32| {
                let flank = Face::of(&whole, along_x, sign);
                let probe = flank.at(
                    f32::midpoint(flank.l0, flank.l1),
                    whole.max.y - size.y * 0.25,
                    0.02,
                );
                !colliders.iter().any(|solid| solid.contains(probe))
            };
            let sign = match (open(-1.0), open(1.0)) {
                (true, true) => {
                    if chance(1) < 0.5 {
                        -1.0
                    } else {
                        1.0
                    }
                }
                (false, true) => 1.0,
                (true, false) => -1.0,
                (false, false) => continue,
            };
            let face = Face::of(&whole, along_x, sign);
            let seg = long / slots;
            let len = 0.16 + 0.22 * chance(2);
            let at =
                face.l0 + seg * (k as f32 + 0.5) + (chance(3) - 0.5) * (seg - len - 0.1).max(0.0);
            let (down, depth) = if cap {
                let down = if chance(4) < 0.25 {
                    size.y
                } else {
                    0.05 + 0.06 * chance(5)
                };
                (down, (0.05 + 0.08 * chance(6)).min(thin * 0.45))
            } else {
                (
                    0.04 + 0.05 * chance(5),
                    (0.03 + 0.03 * chance(6)).min(thin * 0.75),
                )
            };
            bites.push(super::scene::aabb(
                face.at(at - len * 0.5, whole.max.y - down, -depth),
                face.at(at + len * 0.5, whole.max.y + 0.01, 0.01),
            ));
        }
        if !bites.is_empty() {
            out.push(Chipped {
                index,
                pieces: subtract_all(whole, &bites),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
