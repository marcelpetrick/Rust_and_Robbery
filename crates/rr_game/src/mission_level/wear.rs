// SPDX-License-Identifier: GPL-3.0-or-later
//! The age of old walls (WISH-089): broad washes, damp and moss rising
//! from the foot, rain run down from caps, sills and eaves, worn corners,
//! rust run down from iron, stones of a later repair, fallen plaster,
//! missing stones, cracks along the joints, chipped caps and plinths,
//! crumbled wall tops and rubble at the foot of a wall.
//!
//! [`plan`] reads a [`Site`] (the finished boxes of a level and what
//! stands in front of its walls) and returns a separate [`Weathering`]; it
//! borrows the boxes and changes none of them. The spawner draws the
//! weathering only: no part of it collides, climbs, lights or hides
//! anyone, so the walk grid, climbing, light and sight rules stay as they
//! were. Chipped pieces replace only the drawing of boxes that never
//! collide (caps and plinths). A crumbled wall top is drawn with notches
//! at most [`NOTCH_DEPTH`] deep, high above every eye, while the wall's
//! collider stays the whole box. Stains float a few millimetres in front
//! of a wall face, clear of every box and of the props and door leaves in
//! front of it. Rubble lies on the floor in front of a wall, at most
//! [`RUBBLE_RISE`] high, away from doors, ladders, items and props.
//!
//! Missing stones, repairs and crumbled tops follow the joints of the
//! limestone scan ([`crate::textures::stones`]), so they have the size
//! and the course of the stones around them.

use super::convert::{Face, to_vec, top_below};
use super::look::Look;
use super::scene::{
    EPS, MissionScene, SceneBox, SceneProp, overlaps, overlaps_xz, subtract_all, touches_xz,
};
use crate::collision::Aabb;
use crate::level::mesh::MeshData;
use crate::textures::noise::{hash2, unit};
use crate::textures::stain::{self, CRACK_HALF_WIDTH, HOLE_RIM, Stain, Tones};
use crate::textures::stones::{self, Stone};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::PI;

/// Highest top of a rubble stone above the floor it lies on, in metres.
pub const RUBBLE_RISE: f32 = 0.08;

/// Deepest notch of a crumbled wall top, in metres.
pub const NOTCH_DEPTH: f32 = 0.2;

/// A crumbled wall's top is at least this high above the floor on both
/// sides, so a notch lies above every eye.
pub const NOTCH_ABOVE: f32 = 2.2;

/// A stain on a wall face: a quad that shows one cell of the atlas.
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
    /// Which variant of the stain.
    pub variant: u32,
    /// Shown mirrored left to right.
    pub mirror: bool,
    /// The wall it lies on, whose tone colours it.
    pub look: Look,
    /// Brightness on the wall's tone.
    pub shade: f32,
    /// Opacity.
    pub alpha: f32,
}

impl Decal {
    /// The thin box the quad fills.
    pub fn bounds(&self) -> Aabb {
        let reach = self.right.abs() + self.up.abs() + self.normal.abs() * 0.001;
        Aabb::from_center(self.center, reach)
    }

    /// Linear vertex colour and alpha of the stain on walls of `tones`:
    /// moss, rust and fallen plaster bring their own colour, a repair is a
    /// greyer stone, the rest are shades of their wall.
    pub fn colour(&self, tones: &Tones) -> [f32; 4] {
        let tone = match self.look {
            Look::Plaster => tones.plaster,
            _ => tones.stone,
        };
        let srgb = match self.stain {
            Stain::Moss | Stain::Streak | Stain::Plaster => [1.0; 3],
            Stain::Repair => {
                let grey = 0.2126 * tone[0] + 0.7152 * tone[1] + 0.0722 * tone[2];
                [0, 1, 2].map(|k| tone[k] + (grey - tone[k]) * 0.6)
            }
            _ => tone,
        };
        let c = Color::srgb(
            (srgb[0] * self.shade).min(1.0),
            (srgb[1] * self.shade).min(1.0),
            (srgb[2] * self.shade).min(1.0),
        )
        .to_linear();
        [c.red, c.green, c.blue, self.alpha]
    }
}

/// A crack drawn as a thin strip along its path on a wall face.
#[derive(Debug, Clone, PartialEq)]
pub struct Crack {
    /// Points of the path, a few millimetres in front of the face.
    pub points: Vec<Vec3>,
    /// Outward normal of the face.
    pub normal: Vec3,
    /// Which crack strip of the atlas.
    pub variant: u32,
    /// The wall it lies on.
    pub look: Look,
    /// Opacity.
    pub alpha: f32,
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

/// A box drawn in pieces, with bites taken out of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chipped {
    /// Index of the box in the site's list.
    pub index: usize,
    /// What is left of it.
    pub pieces: Vec<Aabb>,
}

/// Everything that makes the walls of a level look old.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weathering {
    /// Caps and plinths (never colliding) with chipped edges.
    pub chipped: Vec<Chipped>,
    /// Colliding walls drawn with a crumbled top; their colliders stay
    /// whole.
    pub notched: Vec<Chipped>,
    /// Stains on wall faces, in the order they are drawn.
    pub decals: Vec<Decal>,
    /// Cracks, drawn over the stains.
    pub cracks: Vec<Crack>,
    /// Loose stones on the floor.
    pub rubble: Vec<Rubble>,
}

impl Weathering {
    /// Indices of the boxes drawn in pieces (chipped or notched).
    pub fn drawn_in_pieces(&self) -> impl Iterator<Item = &Chipped> {
        self.chipped.iter().chain(&self.notched)
    }

    /// The mesh of `c`, one of the boxes drawn in pieces, its texture
    /// tiled every `tile` metres ([`pieces_mesh`]): the middle faces turn
    /// their texture when `c` is a notched wall.
    pub fn mesh_of(&self, c: &Chipped, tile: f32) -> MeshData {
        let notched = self.notched.iter().any(|n| n.index == c.index);
        pieces_mesh(&c.pieces, tile, notched)
    }
}

/// What the planner reads from a level.
#[derive(Debug, Clone, Default)]
pub struct Site<'a> {
    /// The boxes of the level.
    pub boxes: &'a [SceneBox],
    /// Footprints rubble keeps clear of: door openings with their swing,
    /// ladders, items and props.
    pub clear: Vec<Aabb>,
    /// Volumes no stain may lie in or behind: props in front of a wall,
    /// door leaves shut and swung open.
    pub covers: Vec<Aabb>,
    /// Door and window openings: their heads start cracks, their sills
    /// drip.
    pub openings: Vec<Aabb>,
}

impl<'a> Site<'a> {
    /// The site of a mission scene.
    pub fn of(scene: &'a MissionScene) -> Self {
        // Each model is built once, for its bounds.
        let mut models = HashMap::new();
        let props: Vec<Option<Aabb>> = scene
            .props
            .iter()
            .map(|p| prop_bounds(p, &mut models))
            .collect();
        let mut covers: Vec<Aabb> = props.iter().flatten().map(|b| grown(b, 0.25)).collect();
        for d in &scene.doors {
            covers.push(door_swing(&d.opening));
            for leaf in &d.leaves {
                let b = model_bounds(leaf.kind, leaf.at, leaf.yaw, &mut models);
                covers.push(grown(&b, 0.1));
            }
        }
        Self {
            boxes: &scene.boxes,
            clear: keep_clear(scene, &props),
            covers,
            openings: scene
                .doors
                .iter()
                .map(|d| d.opening)
                .chain(scene.windows.iter().map(|w| w.opening))
                .collect(),
        }
    }
}

/// The look the planner reads for a material of the yard: stone, trim
/// and plaster are walls, dark oak is timber laid on them, iron rusts
/// down them; anything else is just in the way.
pub fn look_of(mat: crate::textures::Mat) -> Look {
    use crate::textures::Mat;
    match mat {
        Mat::Limestone => Look::Stone,
        Mat::StoneTrim => Look::StoneTrim,
        Mat::Plaster => Look::Plaster,
        Mat::OakDark => Look::Timber,
        Mat::Iron | Mat::RustyIron => Look::Iron,
        Mat::Cobble => Look::Cobble,
        Mat::Ground => Look::Earth,
        Mat::Straw => Look::Straw,
        _ => Look::Oak,
    }
}

/// The boxes of a blueprint as the planner reads them: each solid with
/// the look of its material (same index), then every blocker and tree
/// trunk as a box that only collides.
pub fn blueprint_boxes(bp: &crate::level::blueprint::Blueprint) -> Vec<SceneBox> {
    use crate::level::blueprint::Stuff;
    let solids = bp.solids.iter().map(|s| SceneBox {
        center: s.center,
        half: s.half,
        rotation: s.rotation,
        look: Some(look_of(s.mat)),
        collide: s.collide,
        stuff: Stuff::of_mat(s.mat),
        casts_shadow: s.casts_shadow,
    });
    let hidden = bp
        .blockers
        .iter()
        .map(|b| (b.aabb, b.stuff))
        .chain(bp.trunks().map(|t| (t, Stuff::Wood)))
        .map(|(b, stuff)| SceneBox {
            center: b.center(),
            half: (b.max - b.min) * 0.5,
            rotation: Quat::IDENTITY,
            look: None,
            collide: true,
            stuff,
            casts_shadow: false,
        });
    solids.chain(hidden).collect()
}

/// The site of a blueprint whose boxes are `boxes` (see
/// [`blueprint_boxes`]): rubble keeps clear of its doors, ladders, props,
/// plants, item spots, targets and dummy; stains keep out from behind its
/// props, bushes, hedges and door leaves, shut or open.
pub fn blueprint_site<'a>(
    bp: &crate::level::blueprint::Blueprint,
    boxes: &'a [SceneBox],
) -> Site<'a> {
    use crate::level::blueprint::Prop;
    use rr_core::foliage::PlantKind;
    let mut models = HashMap::new();
    let around = |c: Vec3, r: f32| Aabb::from_center(c, Vec3::new(r, 2.0, r));
    let mut covers = Vec::new();
    let mut clear = Vec::new();
    let mut openings = Vec::new();
    for p in &bp.props {
        let b = match *p {
            Prop::Cylinder {
                center,
                radius,
                height,
                ..
            } => Aabb::from_center(center, Vec3::splat(radius.max(height * 0.5))),
            Prop::Ball {
                center,
                radius,
                scale,
                ..
            } => Aabb::from_center(center, scale * radius),
            Prop::Model { kind, at, yaw } => model_bounds(kind, at, yaw, &mut models),
        };
        covers.push(grown(&b, 0.25));
        clear.push(prop_clear(&b, b.center()));
    }
    for plant in &bp.plants {
        let at = crate::bridge::vec3(plant.pos);
        clear.push(around(at, 0.8));
        if !matches!(plant.kind, PlantKind::Tree(_)) {
            let kind = crate::models::foliage::prop_kind(plant);
            covers.push(grown(&model_bounds(kind, at, plant.yaw, &mut models), 0.25));
        }
    }
    for d in &bp.doors {
        let (shut, open) = (d.bounds(0.0), d.bounds(1.0));
        let leaf = Aabb {
            min: shut.min.min(open.min),
            max: shut.max.max(open.max),
        };
        covers.push(grown(&leaf, 0.1));
        covers.push(door_swing(&shut));
        clear.push(grown(&leaf, 0.5));
        openings.push(shut);
    }
    clear.extend(bp.ladders.iter().map(|l| grown(&l.volume, 0.5)));
    // The item spots, the archery targets and the training dummy.
    let layout = &bp.layout;
    let spots = layout.spots.iter().map(|s| s.1);
    let marks = spots
        .chain(layout.targets.iter().copied())
        .chain([layout.dummy]);
    clear.extend(marks.map(|p| around(p, 0.6)));
    Site {
        boxes,
        clear,
        covers,
        openings,
    }
}

/// The footprint rubble keeps clear of around a prop whose bounds are
/// `b`: the bounds grown by 0.25 m, and at least a 0.5 m square around
/// `at`.
pub fn prop_clear(b: &Aabb, at: Vec3) -> Aabb {
    let square = Aabb::from_center(at, Vec3::new(0.5, 2.0, 0.5));
    let wide = grown(b, 0.25);
    Aabb {
        min: square.min.min(wide.min),
        max: square.max.max(wide.max),
    }
}

/// `b` grown by `r` on every side but the top and bottom.
pub fn grown(b: &Aabb, r: f32) -> Aabb {
    Aabb {
        min: b.min - Vec3::new(r, 0.0, r),
        max: b.max + Vec3::new(r, 0.0, r),
    }
}

/// The room a door's leaf can take, shut or swung open flat against the
/// wall on either side and either face: the opening, one leaf's width
/// along the wall beyond it and 0.2 m out from both faces.
pub fn door_swing(opening: &Aabb) -> Aabb {
    let s = opening.max - opening.min;
    let (along, across) = if s.x >= s.z {
        (Vec3::X * (s.x + 0.1), Vec3::Z * 0.2)
    } else {
        (Vec3::Z * (s.z + 0.1), Vec3::X * 0.2)
    };
    Aabb {
        min: opening.min - along - across,
        max: opening.max + along + across,
    }
}

/// The bounds of model `kind` standing at `at`, turned by `yaw`;
/// built models are kept in `cache` by kind.
pub fn model_bounds(
    kind: crate::models::PropKind,
    at: Vec3,
    yaw: f32,
    cache: &mut HashMap<String, (Vec3, Vec3), impl std::hash::BuildHasher>,
) -> Aabb {
    let key = format!("{:?}", kind.canonical());
    let (lo, hi) = *cache
        .entry(key)
        .or_insert_with(|| crate::models::build(kind).bounds());
    turned_bounds(lo, hi, at, yaw)
}

/// The axis-aligned bounds of the box `lo`..`hi` turned by `yaw` about
/// +Y and moved to `at`.
pub fn turned_bounds(lo: Vec3, hi: Vec3, at: Vec3, yaw: f32) -> Aabb {
    let q = Quat::from_rotation_y(yaw);
    let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
    for i in 0..8 {
        let c = Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        );
        let p = at + q * c;
        min = min.min(p);
        max = max.max(p);
    }
    Aabb { min, max }
}

/// The bounds of a prop, if it can stand in front of a wall.
fn prop_bounds(
    p: &SceneProp,
    cache: &mut HashMap<String, (Vec3, Vec3), impl std::hash::BuildHasher>,
) -> Option<Aabb> {
    match *p {
        SceneProp::Model { kind, at, yaw } => Some(model_bounds(kind, at, yaw, cache)),
        SceneProp::Fabric {
            fabric, at, yaw, ..
        } => {
            let size = match fabric {
                crate::models::fixtures::Fabric::Canopy { size }
                | crate::models::fixtures::Fabric::Blanket { size, .. } => size,
            };
            let half = Vec3::new(size.x * 0.5 + 0.2, 0.0, size.z * 0.5 + 0.2);
            Some(turned_bounds(
                -half,
                half + Vec3::Y * (size.y + 0.6),
                at,
                yaw,
            ))
        }
        SceneProp::Cylinder {
            center,
            radius,
            height,
            ..
        } => Some(Aabb::from_center(
            center,
            Vec3::splat(radius.max(height * 0.5)),
        )),
        SceneProp::Ball {
            center,
            radius,
            scale,
            ..
        } => Some(Aabb::from_center(center, scale * radius)),
        SceneProp::Flame { .. } | SceneProp::Gable { .. } => None,
    }
}

/// The mesh of the pieces of one box drawn in pieces, in world space, its
/// texture tiled every `tile` metres. A face that one other piece covers
/// whole lies inside the box and is left out. Each half of a `notched`
/// wall loses the stones of its own face (see `crumbled`), so a face in
/// the middle of the wall, seen through a notch of the near half, belongs
/// to the far half: its texture runs the far face's way (U and the tangent
/// turned), and the far half's steps land on its joints.
pub fn pieces_mesh(pieces: &[Aabb], tile: f32, notched: bool) -> MeshData {
    let middle = notched.then(|| thin_axis(pieces));
    let mut out = MeshData::default();
    for (i, p) in pieces.iter().enumerate() {
        let (c, half) = (p.center(), (p.max - p.min) * 0.5);
        let piece = crate::level::mesh::box_data(half, c, tile);
        for face in 0..piece.positions.len() / 4 {
            let normal = Vec3::from_array(piece.normals[face * 4]);
            if covered(pieces, i, normal) {
                continue;
            }
            let turn = middle.is_some_and(|(k, lo, hi)| {
                let plane = piece.positions[face * 4][k] + c[k];
                normal[k].abs() > 0.5 && plane > lo + EPS && plane < hi - EPS
            });
            let base = out.positions.len() as u32;
            for v in face * 4..face * 4 + 4 {
                out.positions
                    .push((Vec3::from_array(piece.positions[v]) + c).to_array());
                out.normals.push(piece.normals[v]);
                let ([u, w], t) = (piece.uvs[v], piece.tangents[v]);
                if turn {
                    out.uvs.push([-u, w]);
                    out.tangents.push(t.map(|x| -x));
                } else {
                    out.uvs.push([u, w]);
                    out.tangents.push(t);
                }
            }
            let first = face as u32 * 4;
            out.indices.extend(
                piece.indices[face * 6..face * 6 + 6]
                    .iter()
                    .map(|i| i - first + base),
            );
        }
    }
    out
}

/// The thin axis of the box that `pieces` fill (0 for X, 2 for Z), and
/// where the box starts and ends along it.
fn thin_axis(pieces: &[Aabb]) -> (usize, f32, f32) {
    let (lo, hi) = pieces.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(p.min), hi.max(p.max))
    });
    let k = if hi.x - lo.x >= hi.z - lo.z { 2 } else { 0 };
    (k, lo[k], hi[k])
}

/// The face of `pieces[i]` that looks along the axis `normal` lies flat
/// against another piece that covers it whole.
fn covered(pieces: &[Aabb], i: usize, normal: Vec3) -> bool {
    let a = pieces[i];
    let k = if normal.x.abs() > 0.5 {
        0
    } else if normal.y.abs() > 0.5 {
        1
    } else {
        2
    };
    let up = normal[k] > 0.0;
    let plane = if up { a.max[k] } else { a.min[k] };
    pieces.iter().enumerate().any(|(j, b)| {
        let touch = if up { b.min[k] } else { b.max[k] };
        j != i
            && (touch - plane).abs() < EPS
            && (0..3)
                .filter(|&m| m != k)
                .all(|m| b.min[m] <= a.min[m] + EPS && b.max[m] >= a.max[m] - EPS)
    })
}

/// One mesh of quads for `decals` and strips for `cracks`, in the order
/// given, each showing its cell of the atlas; and the vertex colours that
/// bring each stain's tone and strength on walls of `tones`.
pub fn decal_mesh(decals: &[Decal], cracks: &[Crack], tones: &Tones) -> (MeshData, Vec<[f32; 4]>) {
    let mut m = MeshData::default();
    let mut colours = Vec::new();
    for d in decals {
        let base = m.positions.len() as u32;
        let (min, max) = d.stain.uv_rect(d.variant);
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
            colours.push(d.colour(tones));
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    for c in cracks {
        crack_strip(c, tones, &mut m, &mut colours);
    }
    (m, colours)
}

/// The strip of one crack: two vertices at every point, `CRACK_HALF_WIDTH`
/// to either side of the path, the strip's texture running along it.
fn crack_strip(c: &Crack, tones: &Tones, m: &mut MeshData, colours: &mut Vec<[f32; 4]>) {
    let (min, max) = Stain::Crack.uv_rect(c.variant);
    let length = Stain::Crack.cell_metres(c.variant).x;
    let colour = Decal {
        stain: Stain::Crack,
        center: Vec3::ZERO,
        normal: c.normal,
        right: Vec3::ZERO,
        up: Vec3::ZERO,
        variant: c.variant,
        mirror: false,
        look: c.look,
        shade: 1.0,
        alpha: c.alpha,
    }
    .colour(tones);
    let base = m.positions.len() as u32;
    let mut run = 0.0;
    let n = c.points.len();
    for (i, p) in c.points.iter().enumerate() {
        let back = if i > 0 {
            *p - c.points[i - 1]
        } else {
            Vec3::ZERO
        };
        let ahead = if i + 1 < n {
            c.points[i + 1] - *p
        } else {
            Vec3::ZERO
        };
        run += back.length();
        let dir = (back.normalize_or_zero() + ahead.normalize_or_zero()).normalize_or_zero();
        let side = c.normal.cross(dir) * CRACK_HALF_WIDTH;
        let u = min.x + (max.x - min.x) * (run / length).min(1.0);
        for (s, v) in [(-1.0, max.y), (1.0, min.y)] {
            m.positions.push((*p + side * s).to_array());
            m.normals.push(c.normal.to_array());
            m.uvs.push([u, v]);
            m.tangents.push([dir.x, dir.y, dir.z, 1.0]);
            colours.push(colour);
        }
    }
    for i in 0..n.saturating_sub(1) as u32 {
        let a = base + 2 * i;
        m.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
    }
}

/// Edge of the cells the stains of a face are split into, in metres.
pub const STAIN_CELL: f32 = 4.0;

/// The stains and cracks drawn as one mesh: indices into the lists of a
/// [`Weathering`], in the order of the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StainPiece {
    /// Indices into [`Weathering::decals`].
    pub decals: Vec<usize>,
    /// Indices into [`Weathering::cracks`].
    pub cracks: Vec<usize>,
}

/// Which piece a stain belongs to: its face (normal, and the plane in
/// millimetres along it, from a point `out` metres in front of the face)
/// and its cell of [`STAIN_CELL`] metres along the face and up.
fn piece_key(p: Vec3, normal: Vec3, out: f32) -> (i32, i32, i32, i32, i32) {
    let plane = ((p.dot(normal) - out) * 1000.0).round() as i32;
    let along = if normal.z.abs() > 0.5 { p.x } else { p.z };
    (
        normal.x.round() as i32,
        normal.z.round() as i32,
        plane,
        (along / STAIN_CELL).floor() as i32,
        (p.y / STAIN_CELL).floor() as i32,
    )
}

/// The stains and cracks of `w` split by face and by cells of
/// [`STAIN_CELL`] metres along it, each by its middle. A mesh is sorted
/// against flames and glints by the middle of its bounds, so a small
/// piece on its wall sorts about where its stains are; inside a piece the
/// stains keep the order of the plan.
pub fn stain_pieces(w: &Weathering) -> Vec<StainPiece> {
    let layer = |s: Stain| OFFSET + LAYER * f32::from(s as u8);
    let mut pieces: std::collections::BTreeMap<_, StainPiece> = std::collections::BTreeMap::new();
    for (i, d) in w.decals.iter().enumerate() {
        let key = piece_key(d.center, d.normal, layer(d.stain));
        pieces.entry(key).or_default().decals.push(i);
    }
    for (i, c) in w.cracks.iter().enumerate() {
        let mid = (c.points[0] + c.points[c.points.len() - 1]) * 0.5;
        let key = piece_key(mid, c.normal, layer(Stain::Crack));
        pieces.entry(key).or_default().cracks.push(i);
    }
    pieces.into_values().collect()
}

/// One mesh for every piece of the stains and cracks of `w` (see
/// [`stain_pieces`]), coloured for walls of `tones`.
pub fn stain_meshes(w: &Weathering, tones: &Tones) -> Vec<Mesh> {
    stain_pieces(w)
        .iter()
        .map(|p| {
            let decals: Vec<Decal> = p.decals.iter().map(|&i| w.decals[i]).collect();
            let cracks: Vec<Crack> = p.cracks.iter().map(|&i| w.cracks[i].clone()).collect();
            let (data, colours) = decal_mesh(&decals, &cracks, tones);
            let mut mesh = crate::level::mesh::to_mesh(data);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
            mesh
        })
        .collect()
}

/// The seed of a level's weathering, from its name.
pub fn seed_of(name: &str) -> u32 {
    crate::textures::wear::fnv1a(name.as_bytes())
}

/// Footprints the rubble keeps clear of: door openings, ladders, items and
/// props (their whole bounds, see [`prop_clear`]), each with room around
/// it. `props` holds the bounds of each prop of the scene, in order.
pub fn keep_clear(scene: &MissionScene, props: &[Option<Aabb>]) -> Vec<Aabb> {
    let around = |c: Vec3, r: f32| Aabb::from_center(c, Vec3::new(r, 2.0, r));
    let doors = scene.doors.iter().map(|d| {
        let s = d.opening.max - d.opening.min;
        // Room for the leaf to swing and for the player to pass.
        grown(&d.opening, 0.5 + s.x.max(s.z))
    });
    let ladders = scene.ladders.iter().map(|l| grown(l, 0.5));
    let items = scene.items.iter().map(|i| around(to_vec(i.pos), 0.6));
    let props = scene.props.iter().zip(props).filter_map(|(p, b)| {
        let at = match *p {
            SceneProp::Model { at, .. } | SceneProp::Fabric { at, .. } => at,
            SceneProp::Cylinder { center, .. } | SceneProp::Ball { center, .. } => center,
            SceneProp::Flame { .. } | SceneProp::Gable { .. } => return None,
        };
        b.map(|b| prop_clear(&b, at))
    });
    doors.chain(ladders).chain(items).chain(props).collect()
}

/// How far a stain floats in front of its face, plus [`LAYER`] per kind of
/// stain, so stains of two kinds never share a plane.
const OFFSET: f32 = 0.003;
/// Gap between the planes of two kinds of stain.
const LAYER: f32 = 0.001;
/// Length of a wall stretch that gets its own roll of the dice.
const SLOT: f32 = 1.6;
/// How far around a face the planner looks for floors and neighbours.
const REACH: f32 = 0.8;
/// How far in front of a stain a prop or a door leaf hides it.
const SHADOW: f32 = 0.4;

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
    pub const WASH: u32 = 10;
    pub const RAIN: u32 = 11;
    pub const CORNER: u32 = 12;
    pub const REPAIR: u32 = 13;
    pub const CRUMBLE: u32 = 14;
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

/// How a stain is drawn: which cell, mirrored or not, how bright on the
/// wall's tone and how strong.
#[derive(Debug, Clone, Copy)]
struct Paint {
    stain: Stain,
    variant: u32,
    mirror: bool,
    shade: f32,
    alpha: f32,
}

/// The face of a wall box that may carry stains, with what lies near it.
struct Host {
    /// Index of the box.
    index: usize,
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
    /// Timber beams and posts laid on the face.
    beams: Vec<Aabb>,
    /// Door and window openings beside the face.
    openings: Vec<Aabb>,
    /// Props and door leaves near the face.
    covers: Vec<Aabb>,
    /// What is left of the box when it is drawn in pieces.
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

    /// Where the face's texture runs: +1 when its U axis runs with `l`.
    fn sigma(&self) -> f32 {
        if self.face.along_x {
            self.face.sign
        } else {
            -self.face.sign
        }
    }

    /// The lowest height at `l` a stain on the face can start from: the
    /// floor, or the top of a plinth or panelling laid on the foot of the
    /// face.
    fn skirt(&self, l: f32, floor: f32) -> f32 {
        let p = self.face.at(l, floor.max(self.bounds.min.y) + 0.05, 0.02);
        self.near
            .iter()
            .filter(|b| b.turn.is_none() && b.bounds.contains(p))
            .map(|b| b.bounds.max.y)
            .filter(|&t| t - floor < 1.2)
            .fold(floor.max(self.bounds.min.y), f32::max)
    }

    /// Nothing lies on the face beyond its end (`end` -1: at `l0`, else at
    /// `l1`), so the corner stands free.
    fn open_end(&self, end: f32, y: f32) -> bool {
        let l = if end < 0.0 {
            self.face.l0 - 0.05
        } else {
            self.face.l1 + 0.05
        };
        let p = self.face.at(l, y, -0.02);
        !self.near.iter().any(|b| b.bounds.contains(p))
    }

    /// The thin box `b` drawn on the face is clear of every box near it,
    /// of the props and door leaves in front of it and of the bites taken
    /// out of a box drawn in pieces: its whole rectangle, 2 cm behind it,
    /// lies in the pieces.
    fn clear_at(&self, b: &Aabb) -> bool {
        let n = self.face.normal();
        let shadow = Aabb {
            min: b.min.min(b.min + n * SHADOW),
            max: b.max.max(b.max + n * SHADOW),
        };
        let whole = self.pieces.as_ref().is_none_or(|pieces| {
            let flat = (b.max - b.min) * 0.5 * (Vec3::ONE - n.abs()) + n.abs() * 0.001;
            let behind = Aabb::from_center(b.center() - n * 0.02, flat);
            subtract_all(behind, pieces).is_empty()
        });
        whole
            && !self.near.iter().any(|x| x.hits(b))
            && !self.covers.iter().any(|c| overlaps(c, &shadow))
    }

    /// A stain on the face around (`l`, `y`), if it lies wholly on the
    /// face over the same floor and nothing covers it.
    fn decal(&self, paint: Paint, at: (f32, f32), half: Vec2, floor: f32) -> Option<Decal> {
        let (l, y) = at;
        let f = &self.face;
        let on_face = l - half.x >= f.l0 + 0.02
            && l + half.x <= f.l1 - 0.02
            && y - half.y >= floor.max(self.bounds.min.y) - 1e-4
            && y + half.y <= self.bounds.max.y - 0.01;
        if !on_face
            || self.floor_at(l - half.x) != Some(floor)
            || self.floor_at(l + half.x) != Some(floor)
        {
            return None;
        }
        let normal = f.normal();
        let d = Decal {
            stain: paint.stain,
            center: f.at(l, y, OFFSET + LAYER * f32::from(paint.stain as u8)),
            normal,
            right: Vec3::Y.cross(normal) * half.x,
            up: Vec3::Y * half.y,
            variant: paint.variant % paint.stain.variants(),
            mirror: paint.mirror,
            look: self.look,
            shade: paint.shade,
            alpha: paint.alpha,
        };
        self.clear_at(&d.bounds()).then_some(d)
    }

    /// [`Host::decal`], or else the same stain smaller or moved along the
    /// face, where a beam, a post or a prop is in the way. `anchor` keeps
    /// its foot (-1), middle (0) or top (1) in place.
    fn fit(
        &self,
        paint: Paint,
        at: (f32, f32),
        half: Vec2,
        floor: f32,
        anchor: f32,
    ) -> Option<Decal> {
        [1.0, 0.7, 0.5, 0.35].into_iter().find_map(|k| {
            let small = half * k;
            let y = at.1 + anchor * (half.y - small.y);
            [0.0, -0.8, 0.8]
                .into_iter()
                .find_map(|shift| self.decal(paint, (at.0 + shift * half.x, y), small, floor))
        })
    }

    /// A crack along `path` (pairs of `l` and height) on the face, if every
    /// piece of it lies on the face and nothing covers it.
    fn crack(&self, path: &[(f32, f32)], floor: f32, variant: u32, alpha: f32) -> Option<Crack> {
        let f = &self.face;
        let length: f32 = path
            .windows(2)
            .map(|w| Vec2::new(w[1].0 - w[0].0, w[1].1 - w[0].1).length())
            .sum();
        let fits = path.len() >= 2
            && length <= Stain::Crack.cell_metres(0).x
            && path.iter().all(|&(l, y)| {
                l >= f.l0 + 0.04
                    && l <= f.l1 - 0.04
                    && y >= floor.max(self.bounds.min.y) + 0.05
                    && y <= self.bounds.max.y - 0.04
                    && self.floor_at(l) == Some(floor)
            });
        if !fits {
            return None;
        }
        let out = OFFSET + LAYER * f32::from(Stain::Crack as u8);
        let points: Vec<Vec3> = path.iter().map(|&(l, y)| f.at(l, y, out)).collect();
        let reach = Vec3::splat(CRACK_HALF_WIDTH);
        let clear = points.windows(2).all(|w| {
            let b = Aabb {
                min: w[0].min(w[1]) - reach,
                max: w[0].max(w[1]) + reach,
            };
            // The strip lies flat on the face: keep its box to the face.
            let n = f.normal().abs();
            let b = Aabb {
                min: b.min * (Vec3::ONE - n) + (w[0] - f.normal() * 0.001) * n,
                max: b.max * (Vec3::ONE - n) + (w[0] + f.normal() * 0.001) * n,
            };
            let b = Aabb {
                min: b.min.min(b.max),
                max: b.max.max(b.min),
            };
            self.clear_at(&b)
        });
        clear.then(|| Crack {
            points,
            normal: f.normal(),
            variant: variant % Stain::Crack.variants(),
            look: self.look,
            alpha,
        })
    }
}

/// The look, bounds and direction (along X?) of a stone, trim or plaster
/// box that can carry stains: unturned, at least 1 m long and 0.35 m high,
/// at most 1 m thick, or up to 3 m thick when it is a rampart taller than
/// a man. A planter or a step is no wall.
fn wall_like(b: &SceneBox) -> Option<(Look, Aabb, bool)> {
    let look = b
        .look
        .filter(|l| matches!(l, Look::Stone | Look::StoneTrim | Look::Plaster))?;
    let bounds = b.aabb();
    let s = bounds.max - bounds.min;
    let along_x = s.x >= s.z;
    let (long, thin) = if along_x { (s.x, s.z) } else { (s.z, s.x) };
    let thick_enough = thin <= 1.0 || (thin <= 3.0 && s.y >= 1.8);
    let fits = b.rotation == Quat::IDENTITY && long >= 1.0 && thick_enough && s.y >= 0.35;
    fits.then_some((look, bounds, along_x))
}

/// Both faces of every wall box (see [`wall_like`]), with what lies near.
fn hosts(site: &Site, all: &[Solid], w: &Weathering) -> Vec<Host> {
    let boxes = site.boxes;
    let mut out = Vec::new();
    for (index, b) in boxes.iter().enumerate() {
        let Some((look, bounds, along_x)) = wall_like(b) else {
            continue;
        };
        let grown = grown(&bounds, REACH);
        let close: Vec<usize> = (0..boxes.len())
            .filter(|&i| i != index && touches_xz(&all[i].bounds, &grown))
            .collect();
        let pick = |want: &dyn Fn(&SceneBox) -> bool| -> Vec<Aabb> {
            close
                .iter()
                .filter(|&&i| want(&boxes[i]) && boxes[i].rotation == Quat::IDENTITY)
                .map(|&i| all[i].bounds)
                .collect()
        };
        let pieces = w
            .drawn_in_pieces()
            .find(|c| c.index == index)
            .map(|c| c.pieces.clone());
        for sign in [-1.0, 1.0] {
            let face = Face::of(&bounds, along_x, sign);
            let beside = |a: &Aabb| {
                let (lo, hi, l0, l1) = if along_x {
                    (a.min.z, a.max.z, a.min.x, a.max.x)
                } else {
                    (a.min.x, a.max.x, a.min.z, a.max.z)
                };
                let gap = if sign > 0.0 {
                    lo - face.plane
                } else {
                    face.plane - hi
                };
                (-0.3..=0.3).contains(&gap) && l1 > face.l0 && l0 < face.l1
            };
            out.push(Host {
                index,
                bounds,
                pieces: pieces.clone(),
                face,
                look,
                near: close.iter().map(|&i| all[i]).collect(),
                floors: close
                    .iter()
                    .filter(|&&i| boxes[i].collide)
                    .map(|&i| all[i].bounds)
                    .collect(),
                irons: pick(&|x| x.look == Some(Look::Iron)),
                beams: pick(&|x| x.look == Some(Look::Timber))
                    .into_iter()
                    .filter(|a| beside(a))
                    .collect(),
                openings: site
                    .openings
                    .iter()
                    .copied()
                    .filter(|a| {
                        let (lo, hi, l0, l1) = if along_x {
                            (a.min.z, a.max.z, a.min.x, a.max.x)
                        } else {
                            (a.min.x, a.max.x, a.min.z, a.max.z)
                        };
                        // Through the face, or in a wall laid against it.
                        hi >= face.plane - 0.3
                            && lo <= face.plane + 0.3
                            && l1 > face.l0 - 0.1
                            && l0 < face.l1 + 0.1
                    })
                    .collect(),
                covers: site
                    .covers
                    .iter()
                    .copied()
                    .filter(|c| touches_xz(c, &grown))
                    .collect(),
            });
        }
    }
    out
}

/// Seeded choices of one face.
struct Dice {
    seed: u32,
    face: i32,
}

impl Dice {
    /// A number in `0..1` for choice `what`, the `k`th time.
    fn roll(&self, what: u32, k: i32) -> f32 {
        roll(self.seed, what, self.face, k)
    }

    /// Raw bits for choice `what`, the `k`th time.
    fn bits(&self, what: u32, k: i32) -> u32 {
        hash2(self.face, k, self.seed ^ what.wrapping_mul(0x85EB_CA77))
    }
}

/// The weathering of a site, seeded by `seed`.
pub fn plan(site: &Site, seed: u32) -> Weathering {
    let boxes = site.boxes;
    let all: Vec<Solid> = boxes.iter().map(Solid::of).collect();
    let (notched, cap_cuts, crumbles) = crumbled(boxes, &all, &site.clear, seed);
    let mut w = Weathering {
        chipped: chipped(boxes, seed, &cap_cuts),
        notched,
        ..Weathering::default()
    };
    let hosts = hosts(site, &all, &w);
    for (face, host) in (0..).zip(&hosts) {
        let dice = Dice { seed, face };
        streaks(host, &dice, &mut w.decals);
        foot(host, &dice, &mut w.decals);
        washes(host, &dice, &mut w.decals);
        rain(host, &dice, &mut w.decals);
        corners(host, &dice, &mut w.decals);
        if host.look == Look::Plaster {
            plaster(host, &dice, &mut w);
        } else {
            stones_of(host, &dice, &mut w);
        }
        rubble_of(host, &dice, &site.clear, &crumbles, &mut w.rubble);
    }
    // Stable: the stains of one kind keep the order they were laid in.
    w.decals.sort_by_key(|d| d.stain);
    w
}

/// The stretches of each face it walks, `width` metres or so long: the
/// middle `l` and the width of each.
fn slots(host: &Host, width: f32) -> impl Iterator<Item = (i32, f32, f32)> {
    let f = &host.face;
    let n = ((f.l1 - f.l0) / width).round().max(1.0);
    let w = (f.l1 - f.l0) / n;
    (0..n as i32).map(move |k| (k, f.l0 + w * (k as f32 + 0.5), w))
}

/// Rust run down the face from every iron fitting that sits on it.
fn streaks(host: &Host, dice: &Dice, out: &mut Vec<Decal>) {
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
        let length = 0.4 + 0.5 * dice.roll(salt::STREAK, k);
        let bottom = (top - length).max(floor + 0.05);
        if top - bottom < 0.12 {
            continue;
        }
        let half = Vec2::new(((l1 - l0) * 0.65).clamp(0.05, 0.22), (top - bottom) * 0.5);
        let bits = dice.bits(salt::STREAK, k);
        let paint = Paint {
            stain: Stain::Streak,
            variant: bits,
            mirror: bits & 4 != 0,
            shade: 1.0,
            alpha: 0.9,
        };
        out.extend(host.decal(paint, (l, top - half.y), half, floor));
    }
}

/// Damp rising from the floor along the foot of the face, in soft pieces
/// that overlap, with quiet gaps between runs; moss on outdoor stone.
fn foot(host: &Host, dice: &Dice, out: &mut Vec<Decal>) {
    let f = &host.face;
    let stone = host.look != Look::Plaster;
    for (stain, what, step) in [
        (Stain::Damp, salt::DAMP, 1.1),
        (Stain::Moss, salt::MOSS, 1.1),
    ] {
        let mut l = f.l0 + 0.1 + 0.6 * dice.roll(what, 0);
        let mut k = 1;
        while l < f.l1 {
            let slot = k;
            let r = |n: i32| dice.roll(what, slot * 8 + n);
            let half_w = step * (0.5 + 0.35 * r(1));
            // A quiet gap now and then.
            if r(2) < 0.22 {
                l += 1.0 + 2.0 * r(3);
                k += 1;
                continue;
            }
            let at = l + half_w;
            l += half_w * 1.6;
            k += 1;
            let Some(floor) = host.floor_at(at) else {
                continue;
            };
            if floor < host.bounds.min.y - 0.05
                || (stain == Stain::Moss && !(stone && host.outdoors(at, floor)))
            {
                continue;
            }
            let base = host.skirt(at, floor);
            let room = host.bounds.max.y - 0.02 - base;
            let (tall, shade, alpha) = if stain == Stain::Damp {
                (0.32 + 0.4 * r(4), 0.85 + 0.1 * r(5), 0.8 + 0.2 * r(6))
            } else {
                (0.14 + 0.16 * r(4), 0.9 + 0.2 * r(5), 0.75 + 0.25 * r(6))
            };
            let half = Vec2::new(half_w, tall.min(room * 0.5));
            if half.y < 0.08 {
                continue;
            }
            let bits = dice.bits(what, k);
            let paint = Paint {
                stain,
                variant: bits,
                mirror: bits & 8 != 0,
                shade,
                alpha,
            };
            out.extend(host.fit(paint, (at, base + 0.002 + half.y), half, floor, -1.0));
        }
    }
}

/// Broad, faint washes, lighter or darker, so a big face is never one tone.
fn washes(host: &Host, dice: &Dice, out: &mut Vec<Decal>) {
    for (k, l, width) in slots(host, 3.2) {
        let r = |n: i32| dice.roll(salt::WASH, k * 8 + n);
        if r(0) > 0.6 {
            continue;
        }
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let base = host.skirt(l, floor);
        let room = host.bounds.max.y - 0.02 - base;
        if room < 1.0 {
            continue;
        }
        let half = Vec2::new(
            (width * (0.35 + 0.25 * r(1))).min(1.6),
            (room * (0.25 + 0.2 * r(2))).min(1.3),
        );
        let y = base + half.y + (room - 2.0 * half.y) * r(3);
        let at = l + (r(4) - 0.5) * (width - 2.0 * half.x).max(0.0);
        let light = r(5) < 0.45;
        let paint = Paint {
            stain: Stain::Wash,
            variant: dice.bits(salt::WASH, k),
            mirror: r(6) < 0.5,
            shade: if light { 1.15 } else { 0.84 },
            alpha: 0.55 + 0.3 * r(7),
        };
        // A wash squeezed small would read as a smudge: leave it out.
        let d = host.fit(paint, (at, y), half, floor, 0.0);
        out.extend(d.filter(|d| d.right.length() >= half.x * 0.45));
    }
}

/// Rain run down from the top of an outdoor face (under its cap or eaves)
/// and from under every sill beside the face.
fn rain(host: &Host, dice: &Dice, out: &mut Vec<Decal>) {
    let paint = |k: i32, r: f32| Paint {
        stain: Stain::Rain,
        variant: dice.bits(salt::RAIN, k),
        mirror: r < 0.5,
        shade: 0.9,
        alpha: 0.7 + 0.3 * r,
    };
    for (k, l, width) in slots(host, 2.6) {
        let r = |n: i32| dice.roll(salt::RAIN, k * 8 + n);
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        if r(0) > 0.55 || host.look == Look::Plaster || !host.outdoors(l, floor) {
            continue;
        }
        let base = host.skirt(l, floor);
        let half = Vec2::new(0.25 + 0.25 * r(1), 0.45 + 0.5 * r(2));
        let at = l + (r(3) - 0.5) * (width - 2.0 * half.x).max(0.0);
        // Just under the top, else under a cap or a beam laid over it.
        let decal = [0.01, 0.16, 0.3].into_iter().find_map(|drop| {
            let top = host.bounds.max.y - drop;
            let half = Vec2::new(half.x, half.y.min((top - base) * 0.5));
            (half.y > 0.2)
                .then(|| host.fit(paint(k, r(4)), (at, top - half.y), half, floor, 1.0))
                .flatten()
        });
        out.extend(decal);
    }
    for (k, o) in (100..).zip(&host.openings) {
        let (l0, l1) = if host.face.along_x {
            (o.min.x, o.max.x)
        } else {
            (o.min.z, o.max.z)
        };
        let l = f32::midpoint(l0, l1);
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let top = o.min.y - 0.01;
        let half = Vec2::new(
            ((l1 - l0) * 0.55).min(0.6),
            (0.35 + 0.4 * dice.roll(salt::RAIN, k)).min((top - floor) * 0.5),
        );
        // At least 0.6 m of wall under the sill: half.y is then 0.3 or more.
        if top - floor < 0.6 {
            continue;
        }
        out.extend(host.decal(
            paint(k, dice.roll(salt::RAIN, k + 1)),
            (l, top - half.y),
            half,
            floor,
        ));
    }
}

/// Lighter, worn corners at the free ends of a stone face.
fn corners(host: &Host, dice: &Dice, out: &mut Vec<Decal>) {
    if host.look == Look::Plaster {
        return;
    }
    let f = &host.face;
    for (k, end) in [(0, -1.0), (1, 1.0)] {
        let l = if end < 0.0 { f.l0 + 0.23 } else { f.l1 - 0.23 };
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let base = host.skirt(l, floor);
        let room = host.bounds.max.y - 0.02 - base;
        if room < 0.8 || !host.open_end(end, base + room * 0.5) || dice.roll(salt::CORNER, k) > 0.7
        {
            continue;
        }
        let half = Vec2::new(0.2, (room * 0.5).min(1.0));
        let paint = Paint {
            stain: Stain::Corner,
            variant: dice.bits(salt::CORNER, k),
            // The worn edge of the cell lies at its left: mirror it to the right end.
            mirror: (end > 0.0) == (host.sigma() > 0.0),
            shade: 1.14,
            alpha: 0.45 + 0.2 * dice.roll(salt::CORNER, k + 2),
        };
        out.extend(host.decal(paint, (l, base + half.y), half, floor));
    }
}

/// The `l` range of a stone on the face.
fn stone_span(host: &Host, s: &Stone) -> (f32, f32) {
    let a = s.u0 * host.sigma();
    let b = s.u1 * host.sigma();
    (a.min(b), a.max(b))
}

/// The stain that fills one stone of a stone face, a missing one (with
/// its broken rim) or a repaired one.
fn on_stone(host: &Host, s: &Stone, floor: f32, paint: Paint) -> Option<Decal> {
    let (l0, l1) = stone_span(host, s);
    let (w, h) = s.size();
    let rim = if paint.stain == Stain::Hole {
        HOLE_RIM
    } else {
        0.0
    };
    let half = Vec2::new(w * 0.5 + rim, h * 0.5 + rim);
    host.decal(
        paint,
        (f32::midpoint(l0, l1), f32::midpoint(s.y0, s.y1)),
        half,
        floor,
    )
}

/// Missing stones, patches of later repair and cracks along the joints of
/// a stone face.
fn stones_of(host: &Host, dice: &Dice, w: &mut Weathering) {
    let sigma = host.sigma();
    let limestone = host.look == Look::Stone;
    for (k, l, width) in slots(host, SLOT) {
        let r = |what: u32, n: i32| dice.roll(what, k * 16 + n);
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let base = host.skirt(l, floor);
        let top = host.bounds.max.y;
        let at = l + (r(salt::SIZE, 0) - 0.5) * (width - 0.5).max(0.0);
        if limestone && r(salt::HOLE, 0) < 0.2 {
            // High on the wall, where frost works hardest.
            let y = top - 0.12 - (top - base - 0.4).clamp(0.0, 1.2) * r(salt::HOLE, 1) * 0.6;
            let mut s = stones::stone_at(at * sigma, y);
            let count = 1 + i32::from(r(salt::HOLE, 2) < 0.4) + i32::from(r(salt::HOLE, 3) < 0.15);
            for n in 0..count {
                let size = Vec2::from(s.size());
                let paint = Paint {
                    stain: Stain::Hole,
                    variant: stain::hole_size(size) * 2 + dice.bits(salt::HOLE, k * 4 + n) % 2,
                    mirror: r(salt::HOLE, 4 + n) < 0.5,
                    shade: 1.0,
                    alpha: 1.0,
                };
                w.decals.extend(on_stone(host, &s, floor, paint));
                s = if r(salt::HOLE, 8 + n) < 0.6 {
                    stones::beside(
                        &s,
                        if r(salt::HOLE, 12 + n) < 0.5 {
                            -1.0
                        } else {
                            1.0
                        },
                    )
                } else {
                    stones::over(&s, -1.0)
                };
            }
        }
        if limestone && r(salt::REPAIR, 0) < 0.1 {
            let y = base + 0.4 + (top - base - 0.8).max(0.0) * r(salt::REPAIR, 1);
            let first = stones::stone_at(at * sigma, y);
            let shade = 0.9 + 0.12 * r(salt::REPAIR, 2);
            let count = 3 + (r(salt::REPAIR, 3) * 5.0) as i32;
            let mut s = first;
            for n in 0..count {
                let paint = Paint {
                    stain: Stain::Repair,
                    variant: dice.bits(salt::REPAIR, k * 8 + n),
                    mirror: false,
                    shade,
                    alpha: 0.9,
                };
                w.decals.extend(on_stone(host, &s, floor, paint));
                // Grow the patch along the course and down, never far.
                s = match (r(salt::REPAIR, 8 + n) * 3.0) as i32 {
                    0 => stones::beside(&s, 1.0),
                    1 => stones::beside(&s, -1.0),
                    _ => stones::over(&s, -1.0),
                };
                if (f32::midpoint(s.u0, s.u1) - f32::midpoint(first.u0, first.u1)).abs() > 0.6 {
                    s = stones::over(&first, -1.0);
                }
            }
        }
        if r(salt::CRACK, 0) < 0.07 && limestone {
            let y = (top - 0.15 - 0.6 * r(salt::CRACK, 1)).max(base + 1.0);
            let path = joint_path(host, at, y, base, |n| r(salt::CRACK, 2 + n));
            w.cracks
                .extend(host.crack(&path, floor, dice.bits(salt::CRACK, k), 0.85));
        }
    }
}

/// A crack that runs down from (`l`, `y`) along the joints: down a
/// head joint, along the bed joint to the nearest head joint of the
/// course below, and so on, no lower than 0.3 m over `base`. Six steps at
/// most: under 1.7 m of path. The head joints of two
/// courses never line up (see [`stones::COURSES`]), so every step turns.
#[allow(clippy::many_single_char_names)] // A path reads best as l, y, u, r, s.
fn joint_path(host: &Host, l: f32, y: f32, base: f32, r: impl Fn(i32) -> f32) -> Vec<(f32, f32)> {
    let sigma = host.sigma();
    let s = stones::stone_at(l * sigma, y);
    let mut u = if r(0) < 0.5 { s.u0 } else { s.u1 };
    let mut bottom = s.y0;
    let mut path = vec![(u * sigma, s.y1)];
    let steps = 3 + (r(1) * 4.0) as i32;
    for n in 0..steps {
        if bottom < base + 0.3 {
            break;
        }
        path.push((u * sigma, bottom));
        let below = stones::stone_at(u + if r(2 + n) < 0.5 { -0.01 } else { 0.01 }, bottom - 0.01);
        let next = if (below.u0 - u).abs() < (below.u1 - u).abs() {
            below.u0
        } else {
            below.u1
        };
        path.push((next * sigma, bottom));
        u = next;
        bottom = below.y0;
    }
    path
}

/// Fallen plaster on a plaster face, bared stone or laths: under the
/// beams laid on it, beside its free ends, or anywhere; and thin cracks
/// from the corners of its door and window heads and from under its beams.
fn plaster(host: &Host, dice: &Dice, w: &mut Weathering) {
    let f = &host.face;
    let mut tries: Vec<(f32, f32, u32, bool)> = Vec::new();
    // Under a beam: the patch hangs from its underside.
    for (k, b) in (0..).zip(&host.beams) {
        let (l0, l1) = if f.along_x {
            (b.min.x, b.max.x)
        } else {
            (b.min.z, b.max.z)
        };
        if l1 - l0 > 0.8 && b.min.y > host.bounds.min.y + 1.0 && dice.roll(salt::PLASTER, k) < 0.4 {
            let l = l0 + (l1 - l0) * (0.2 + 0.6 * dice.roll(salt::PLASTER, k + 50));
            tries.push((l, b.min.y - 0.012, 0, false));
        }
    }
    // Beside a free end of the face, or beside a post laid on it.
    for (k, l, _) in slots(host, 2.4) {
        let r = |n: i32| dice.roll(salt::PLASTER, 100 + k * 8 + n);
        if r(0) < 0.18 {
            let free = 2 + dice.bits(salt::PLASTER, 100 + k) % 2;
            tries.push((l + (r(1) - 0.5) * 1.2, -1.0 - r(2), free, r(3) < 0.5));
        }
    }
    if dice.roll(salt::PLASTER, 200) < 0.4 {
        let end = if dice.roll(salt::PLASTER, 201) < 0.5 {
            -1.0
        } else {
            1.0
        };
        let l = if end < 0.0 { f.l0 } else { f.l1 };
        tries.push((
            l,
            -1.0 - dice.roll(salt::PLASTER, 202),
            1,
            (end > 0.0) == (host.sigma() > 0.0),
        ));
    }
    for (k, (l, top, variant, mirror)) in (0..).zip(tries) {
        let r = |n: i32| dice.roll(salt::PLASTER, 300 + k * 8 + n);
        let Some(floor) = host.floor_at(l.clamp(f.l0 + 0.5, f.l1 - 0.5)) else {
            continue;
        };
        let base = host.skirt(l.clamp(f.l0 + 0.5, f.l1 - 0.5), floor);
        let half_w = 0.5 + 0.3 * r(0);
        let half = Vec2::new(half_w, half_w * (0.75 + 0.25 * r(1)));
        // A patch beside an end touches that end.
        let at = match variant {
            1 if l <= f.l0 + 0.01 => f.l0 + 0.021 + half.x,
            1 => f.l1 - 0.021 - half.x,
            _ => l,
        };
        let y = if top > 0.0 {
            top - half.y
        } else {
            // Above the panelling, below the beams.
            let room = (host.bounds.max.y - 0.05 - base - 0.2).max(0.0);
            base + 0.2 + half.y + (room - 2.0 * half.y).max(0.0) * (-top - 1.0)
        };
        let paint = Paint {
            stain: Stain::Plaster,
            variant,
            mirror,
            shade: 1.0,
            alpha: 1.0,
        };
        let placed = host
            .decal(paint, (at, y), half, floor)
            .or_else(|| host.decal(paint, (at, y), half * 0.7, floor));
        // No two patches overlap.
        let fresh = placed.filter(|d| {
            !w.decals
                .iter()
                .any(|o| o.stain == Stain::Plaster && overlaps(&o.bounds(), &d.bounds()))
        });
        w.decals.extend(fresh);
    }
    plaster_cracks(host, dice, w);
}

/// Thin cracks in plaster: up and out from the corners of a door or
/// window head, down from the end of a beam.
fn plaster_cracks(host: &Host, dice: &Dice, w: &mut Weathering) {
    let f = &host.face;
    let mut starts: Vec<(f32, f32, f32, f32)> = Vec::new();
    for o in &host.openings {
        let (l0, l1) = if f.along_x {
            (o.min.x, o.max.x)
        } else {
            (o.min.z, o.max.z)
        };
        starts.push((l0, o.max.y + 0.01, -1.0, 1.0));
        starts.push((l1, o.max.y + 0.01, 1.0, 1.0));
    }
    for b in &host.beams {
        let (l0, l1) = if f.along_x {
            (b.min.x, b.max.x)
        } else {
            (b.min.z, b.max.z)
        };
        if l1 - l0 > 0.8 {
            starts.push((l0 + 0.02, b.min.y - 0.01, -1.0, -1.0));
            starts.push((l1 - 0.02, b.min.y - 0.01, 1.0, -1.0));
        }
    }
    for (k, (l, y, out, up)) in (0..).zip(starts) {
        let r = |n: i32| dice.roll(salt::CRACK, 500 + k * 16 + n);
        if r(0) > 0.45 {
            continue;
        }
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        // Just beside the corner, on the wall that carries the head.
        let mut p = (l + out * 0.05, y);
        let mut path = vec![p];
        let steps = 4 + (r(1) * 5.0) as i32;
        // Mostly up (or down), leaning away from the opening.
        let tilt = 0.3 + 0.5 * r(2);
        for n in 0..steps {
            let len = 0.07 + 0.09 * r(3 + n);
            let wobble = (r(10 + n % 6) - 0.5) * 0.9;
            let dir = Vec2::new(out * (tilt + wobble), up).normalize();
            p = (p.0 + dir.x * len, p.1 + dir.y * len);
            path.push(p);
        }
        w.cracks
            .extend(host.crack(&path, floor, dice.bits(salt::CRACK, 500 + k), 0.75));
    }
}

/// Loose stones at the foot of an outdoor stone face, more of them under
/// a crumbled top.
fn rubble_of(
    host: &Host,
    dice: &Dice,
    clear: &[Aabb],
    crumbles: &[(usize, f32, f32)],
    out: &mut Vec<Rubble>,
) {
    if host.look != Look::Stone {
        return;
    }
    let under: Vec<f32> = crumbles
        .iter()
        .filter(|c| c.0 == host.index)
        .map(|c| f32::midpoint(c.1, c.2))
        .collect();
    for (k, l, width) in slots(host, SLOT) {
        let Some(floor) = host.floor_at(l) else {
            continue;
        };
        let near_top = under.iter().find(|&&c| (c - l).abs() < width * 0.5);
        let chance = if near_top.is_some() { 1.0 } else { 0.18 };
        if floor < host.bounds.min.y - 0.05
            || !host.outdoors(l, floor)
            || dice.roll(salt::RUBBLE, k * 64) >= chance
        {
            continue;
        }
        let at = near_top.copied().unwrap_or_else(|| {
            l + (dice.roll(salt::RUBBLE, k * 64 + 9) - 0.5) * (width - 0.7).max(0.0)
        });
        rubble(host, dice, k, (at, floor), clear, out);
    }
}

/// A few loose stones in front of the face around `l`, each lying flat on
/// `floor` and clear of every box and of `clear`.
fn rubble(
    host: &Host,
    dice: &Dice,
    slot: i32,
    (l, floor): (f32, f32),
    clear: &[Aabb],
    out: &mut Vec<Rubble>,
) {
    let r = |k| dice.roll(salt::RUBBLE, slot * 64 + k);
    let count = 2 + (r(1) * 3.0) as i32;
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

/// What is left of `whole` (along X or Z) after `bites` taken from its
/// top: the box under the deepest bite in one piece, and the band above it
/// cut only where a bite lies, so a long cap with a few chips stays a few
/// boxes.
fn carve(whole: Aabb, bites: &[Aabb], along_x: bool) -> Vec<Aabb> {
    let low = bites
        .iter()
        .map(|b| b.min.y)
        .fold(whole.max.y, f32::min)
        .max(whole.min.y);
    let mut out = Vec::new();
    if low > whole.min.y + EPS {
        out.push(Aabb {
            min: whole.min,
            max: Vec3::new(whole.max.x, low, whole.max.z),
        });
    }
    let axis = |p: Vec3| if along_x { p.x } else { p.z };
    let (start, end) = (axis(whole.min), axis(whole.max));
    let mut cuts = vec![start, end];
    for b in bites {
        cuts.push(axis(b.min).clamp(start, end));
        cuts.push(axis(b.max).clamp(start, end));
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let band = |l0: f32, l1: f32| {
        let (mut min, mut max) = (Vec3::new(whole.min.x, low, whole.min.z), whole.max);
        if along_x {
            (min.x, max.x) = (l0, l1);
        } else {
            (min.z, max.z) = (l0, l1);
        }
        Aabb { min, max }
    };
    let mut free: Option<f32> = None;
    for w in cuts.windows(2) {
        let segment = band(w[0], w[1]);
        let hit: Vec<Aabb> = bites
            .iter()
            .copied()
            .filter(|b| overlaps(b, &segment))
            .collect();
        if hit.is_empty() {
            free.get_or_insert(w[0]);
            continue;
        }
        if let Some(l0) = free.take() {
            out.push(band(l0, w[0]));
        }
        out.extend(subtract_all(segment, &hit));
    }
    if let Some(l0) = free {
        out.push(band(l0, end));
    }
    out.retain(|p| (p.max - p.min).min_element() > EPS);
    merged(out)
}

/// `pieces` with every two that share a whole face joined into one box:
/// the same volume in fewer boxes, so fewer triangles.
fn merged(mut pieces: Vec<Aabb>) -> Vec<Aabb> {
    let same = |a: f32, b: f32| (a - b).abs() < EPS;
    let joins = |a: &Aabb, b: &Aabb| {
        (0..3).any(|k| {
            let flush = (0..3)
                .filter(|&m| m != k)
                .all(|m| same(a.min[m], b.min[m]) && same(a.max[m], b.max[m]));
            flush && (same(a.max[k], b.min[k]) || same(b.max[k], a.min[k]))
        })
    };
    let mut i = 0;
    while i < pieces.len() {
        match (i + 1..pieces.len()).find(|&j| joins(&pieces[i], &pieces[j])) {
            Some(j) => {
                let b = pieces.remove(j);
                pieces[i] = Aabb {
                    min: pieces[i].min.min(b.min),
                    max: pieces[i].max.max(b.max),
                };
                // The bigger box may now join one before it.
                i = 0;
            }
            None => i += 1,
        }
    }
    pieces
}

/// The colliding stone walls whose tops crumble: outdoor, at most 1 m
/// thick, under open sky, with every floor on both sides at least
/// [`NOTCH_ABOVE`] below the deepest notch. Each crumbled stretch loses the
/// stones of its top course along their joints, here and there the stone
/// below too, never deeper than [`NOTCH_DEPTH`]; the cap over the stretch
/// is gone. Returns the notched walls, the cuts out of their caps and each
/// crumbled stretch: the wall's index and where the stretch starts and
/// ends along it (the rubble lies under its middle).
#[allow(clippy::many_single_char_names, clippy::similar_names)] // Faces, spans and stones: a, b, l, n, r, s.
fn crumbled(
    boxes: &[SceneBox],
    all: &[Solid],
    clear: &[Aabb],
    seed: u32,
) -> (Vec<Chipped>, Vec<(usize, Aabb)>, Vec<(usize, f32, f32)>) {
    let colliders: Vec<Aabb> = boxes
        .iter()
        .filter(|b| b.collide)
        .map(SceneBox::aabb)
        .collect();
    let (mut notched, mut cuts, mut spots) = (Vec::new(), Vec::new(), Vec::new());
    for (id, (index, b)) in (0..).zip(boxes.iter().enumerate()) {
        if !b.collide || b.look != Some(Look::Stone) || b.rotation != Quat::IDENTITY {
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
        let top = whole.max.y;
        // A cap laid on the wall is no roof over it.
        let cap = |i: usize| !boxes[i].collide && boxes[i].look == Some(Look::StoneTrim);
        let roofed = all.iter().enumerate().any(|(i, o)| {
            i != index && !cap(i) && o.bounds.min.y >= top - EPS && overlaps_xz(&o.bounds, &whole)
        });
        if long < 3.0 || thin > 1.0 || roofed {
            continue;
        }
        let face = Face::of(&whole, along_x, 1.0);
        let lowest = top - NOTCH_DEPTH - NOTCH_ABOVE;
        let high_enough = |l: f32| {
            [-1.0, 1.0].iter().all(|&sign| {
                let side = Face::of(&whole, along_x, sign);
                [0.15, 0.6, 1.5].iter().all(|&out| {
                    top_below(&colliders, side.at(l, top - 0.01, out)).is_none_or(|t| t <= lowest)
                })
            })
        };
        let across = |lo: f32, hi: f32, y0: f32, grow: f32| {
            super::scene::aabb(
                Face::of(&whole, along_x, -1.0).at(lo, y0, grow),
                face.at(hi, top + 0.01 + grow, grow),
            )
        };
        let slots = (long / 4.0).floor().max(1.0);
        let seg = long / slots;
        let mut bites = Vec::new();
        for k in 0..slots as i32 {
            let r = |n: i32| roll(seed, salt::CRUMBLE, id, k * 1024 + n);
            if r(0) > 0.5 {
                continue;
            }
            let len = 0.9 + 1.4 * r(1);
            let mid = face.l0 + seg * (k as f32 + 0.5) + (r(2) - 0.5) * (seg - len).max(0.0);
            let (a, b) = (mid - len * 0.5, mid + len * 0.5);
            let region = across(a - 0.3, b + 0.3, 0.0, 0.5);
            let free = !clear.iter().any(|c| overlaps_xz(c, &region));
            if a < face.l0 + 0.6
                || b > face.l1 - 0.6
                || !free
                || ![a, mid, b].into_iter().all(high_enough)
            {
                continue;
            }
            // Each face loses the stones of its own top course: the texture
            // runs the other way along the back face, so its joints lie
            // elsewhere. Each bite reaches from that face to the middle.
            for (side, first) in [(1.0, 0), (-1.0, 256)] {
                let sigma = if along_x { side } else { -side };
                let span = |s: &Stone| {
                    let (p, q) = (s.u0 * sigma, s.u1 * sigma);
                    (p.min(q), p.max(q))
                };
                let half = |lo: f32, hi: f32, y0: f32| {
                    let f = Face::of(&whole, along_x, side);
                    super::scene::aabb(f.at(lo, y0, -thin * 0.5), f.at(hi, top + 0.02, 0.01))
                };
                let mut l = a;
                let mut n = first;
                while l < b - 0.02 {
                    let s = stones::stone_at((l + 0.001) * sigma, top - 0.001);
                    let (s0, s1) = span(&s);
                    let (lo, hi) = (s0.max(a), s1.min(b));
                    let inner = lo > a + 1e-3 && hi < b - 1e-3;
                    if n == first || r(8 + n * 2) > 0.2 {
                        let mut y0 = s.y0;
                        if top - y0 < 0.04 {
                            let below = stones::over(&s, -1.0);
                            if top - below.y0 <= NOTCH_DEPTH {
                                y0 = below.y0;
                            }
                        }
                        bites.push(half(lo, hi, y0));
                        if inner && r(9 + n * 2) < 0.45 {
                            let below = stones::stone_at(f32::midpoint(lo, hi) * sigma, y0 - 0.002);
                            let (b0, b1) = span(&below);
                            if top - below.y0 <= NOTCH_DEPTH {
                                bites.push(half(b0.max(a), b1.min(b), below.y0));
                            }
                        }
                    }
                    l = hi.max(l + 0.01);
                    n += 1;
                }
            }
            // The cap over the stretch fell with it.
            let gone = across(a, b, top - 0.3, 0.3);
            for (i, c) in boxes.iter().enumerate() {
                if !c.collide && c.look == Some(Look::StoneTrim) && overlaps(&c.aabb(), &gone) {
                    cuts.push((i, gone));
                }
            }
            spots.push((index, a, b));
        }
        if !bites.is_empty() {
            notched.push(Chipped {
                index,
                pieces: carve(whole, &bites, along_x),
            });
        }
    }
    (notched, cuts, spots)
}

/// Caps and plinths (stone trim that never collides) with bites out of
/// their top edges; a cap sometimes loses a whole stone, and is cut by
/// `cuts` where the wall under it crumbled.
fn chipped(boxes: &[SceneBox], seed: u32, cuts: &[(usize, Aabb)]) -> Vec<Chipped> {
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
        let mut bites: Vec<Aabb> = cuts.iter().filter(|c| c.0 == index).map(|c| c.1).collect();
        if long < 1.0 || thin > 1.0 || !(0.1..=1.0).contains(&size.y) {
            if !bites.is_empty() {
                out.push(Chipped {
                    index,
                    pieces: carve(whole, &bites, along_x),
                });
            }
            continue;
        }
        let cap = size.y < 0.3;
        let slots = (long / 2.2).round().max(1.0);
        for k in 0..slots as i32 {
            let chance = |n: i32| roll(seed, salt::CHIP, id, k * 16 + n);
            if chance(0) >= if cap { 0.35 } else { 0.2 } {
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
                pieces: carve(whole, &bites, along_x),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
