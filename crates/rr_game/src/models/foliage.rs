// SPDX-License-Identifier: GPL-3.0-or-later
//! Trees, bushes and hedges (requirement WISH-027).
//!
//! Every plant stands on its foot at the origin. A tree grows a tapered,
//! gently bent trunk with a root flare and two to four branches. Oaks and
//! birches carry a crown of overlapping, lumpy leaf clumps; pines a stack of
//! ragged, drooping tiers. A bush is a few clumps on short stems, a hedge a
//! row of clumps along X. The seed comes from the plant's position (see
//! [`rr_core::foliage::seed_at`]), so no two plants look alike. Leaf clumps
//! alternate between two leaf materials, which gives each plant some
//! colour variation. Sizes follow the rules in [`rr_core::foliage`]: the
//! bark hugs the trunk collider, and bushes and hedges stay inside the
//! cover a player can hide in.

use super::geom::{
    bezier, compute_tangents, lathe, lathe_warped, smooth_normals, sphere_profile, transformed,
    tube,
};
use super::{Model, PropKind};
use crate::level::mesh::MeshData;
use crate::textures::Mat;
use bevy::math::{Mat4, Quat, Vec2, Vec3};
use rr_core::foliage::{BushSize, HEDGE_DEPTH, HEDGE_HEIGHT, Plant, PlantKind, Species};
use rr_core::rng::SplitMix64;
use std::f32::consts::TAU;

/// Most triangles a tree may have.
pub const TREE_BUDGET: usize = 6_000;
/// Most triangles a bush may have.
pub const BUSH_BUDGET: usize = 2_500;
/// Every leaf material.
pub const LEAVES: [Mat; 4] = [Mat::Leaves, Mat::LeavesDark, Mat::LeavesLight, Mat::Needles];

/// Rings of a leaf clump from pole to pole.
const CLUMP_RINGS: u32 = 7;
/// Segments of a leaf clump around its axis.
const CLUMP_SEGMENTS: u32 = 11;
/// How far a clump's surface moves in or out, as a share of its radii.
const ROUGH: f32 = 0.18;
/// Sides of a trunk.
const TRUNK_SIDES: u32 = 10;
/// Sides of a branch, root or stem.
const TWIG_SIDES: u32 = 6;
/// Height (m) over which the root flare fades.
const FLARE_HEIGHT: f32 = 0.35;
/// Extra trunk radius at the foot, as a share of the trunk radius.
const FLARE: f32 = 0.7;

/// Smooth seeded noise on the unit sphere: the mean of a few plane waves,
/// so it stays in `-1..=1` and varies slowly from one direction to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct Lumps {
    waves: [(Vec3, f32); 4],
}

impl Lumps {
    /// New noise drawn from `rng`.
    pub fn new(rng: &mut SplitMix64) -> Self {
        let waves = std::array::from_fn(|_| {
            let k = random_dir(rng) * rng.range_f32(2.0, 4.5);
            (k, rng.range_f32(0.0, TAU))
        });
        Self { waves }
    }

    /// Noise at the unit direction `dir`, in `-1..=1`.
    pub fn at(&self, dir: Vec3) -> f32 {
        let sum: f32 = self
            .waves
            .iter()
            .map(|(k, phase)| (k.dot(dir) + phase).sin())
            .sum();
        sum / self.waves.len() as f32
    }
}

/// A random unit vector, evenly spread over the sphere.
fn random_dir(rng: &mut SplitMix64) -> Vec3 {
    let y = rng.range_f32(-1.0, 1.0);
    let a = rng.range_f32(0.0, TAU);
    let r = (1.0 - y * y).sqrt();
    Vec3::new(r * a.cos(), y, r * a.sin())
}

/// A lumpy leaf clump: an ellipsoid with `radii` around `centre`, its
/// surface pushed in and out by up to [`ROUGH`] of the radii.
fn clump(rng: &mut SplitMix64, centre: Vec3, radii: Vec3) -> MeshData {
    let lumps = Lumps::new(rng);
    let mut data = lathe(&sphere_profile(CLUMP_RINGS), CLUMP_SEGMENTS);
    for p in &mut data.positions {
        let dir = Vec3::from_array(*p);
        let k = 1.0 + ROUGH * lumps.at(dir);
        *p = (centre + dir * radii * k).to_array();
    }
    smooth_normals(&mut data);
    compute_tangents(&mut data);
    data
}

/// The prop that draws a plant.
pub fn prop_kind(plant: &Plant) -> PropKind {
    let seed = plant.seed();
    match plant.kind {
        PlantKind::Tree(species) => PropKind::Tree { species, seed },
        PlantKind::Bush(size) => PropKind::Bush { size, seed },
        PlantKind::Hedge { length } => PropKind::Hedge { length, seed },
    }
}

/// A trunk from the foot to `top`: a tube along a gently bent path, flared
/// at the roots and tapering to `taper` of its radius `r` at the top.
fn trunk(rng: &mut SplitMix64, r: f32, top: Vec3, taper: f32) -> (Vec<Vec3>, MeshData) {
    let bend = Vec3::new(rng.range_f32(-1.0, 1.0), 0.0, rng.range_f32(-1.0, 1.0)) * r;
    let path = bezier(Vec3::ZERO, top * 0.5 + bend, top, 8);
    let height = top.y;
    let radius = move |t: f32| {
        let flare = 1.0 + FLARE * (-t * height / FLARE_HEIGHT).exp();
        r * flare * (1.0 - (1.0 - taper) * t)
    };
    let data = tube(&path, radius, TRUNK_SIDES, false);
    (path, data)
}

/// Four roots spreading from the foot of a trunk of radius `r` into the
/// soil.
fn roots(rng: &mut SplitMix64, r: f32) -> MeshData {
    let start = rng.range_f32(0.0, TAU);
    let mut out = MeshData::default();
    for i in 0..4 {
        let a = start + TAU * i as f32 / 4.0 + rng.range_f32(-0.3, 0.3);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let reach = r * rng.range_f32(2.0, 2.6);
        let path = bezier(
            dir * r * 0.4 + Vec3::Y * 0.45,
            dir * r * 1.4 + Vec3::Y * 0.08,
            dir * reach - Vec3::Y * 0.1,
            4,
        );
        let root = tube(&path, |t| r * (0.35 - 0.27 * t), TWIG_SIDES, false);
        super::geom::append(&mut out, &root);
    }
    out
}

/// A branch from `start` towards `end`, arching up a little.
fn branch(start: Vec3, end: Vec3, r0: f32) -> MeshData {
    let mid = (start + end) * 0.5 + Vec3::Y * start.distance(end) * 0.15;
    tube(
        &bezier(start, mid, end, 5),
        |t| r0 * (1.0 - 0.75 * t),
        TWIG_SIDES,
        false,
    )
}

/// The point at height share `t` along a trunk path.
fn along(path: &[Vec3], t: f32) -> Vec3 {
    let x = t.clamp(0.0, 1.0) * (path.len() - 1) as f32;
    let i = (x as usize).min(path.len() - 2);
    path[i].lerp(path[i + 1], x - i as f32)
}

/// Builds the model of a tree.
pub fn tree(species: Species, seed: u32) -> Model {
    let rng = &mut SplitMix64::new(u64::from(seed) ^ 0x7EE5_0000_0000);
    let height = species.height() * rng.range_f32(0.88, 1.12);
    let r = species.trunk_radius();
    let mut m = Model::default();
    let bark = if species == Species::Birch {
        Mat::BirchBark
    } else {
        Mat::Bark
    };
    m.add(bark, &roots(rng, r));
    match species {
        Species::Oak => broadleaf(&mut m, rng, height, r, &OAK),
        Species::Birch => broadleaf(&mut m, rng, height, r, &BIRCH),
        Species::Pine => pine(&mut m, rng, height, r),
    }
    m
}

/// Shape of a broad-leaved tree.
#[derive(Debug, Clone, Copy)]
struct Crown {
    /// Trunk height as a share of the tree's height.
    trunk: f32,
    /// Top radius of the trunk as a share of its radius.
    taper: f32,
    /// Crown radius as a share of the tree's height.
    width: f32,
    /// Crown height as a share of the tree's height.
    depth: f32,
    /// Clumps besides the top one and those at branch ends.
    extra: u32,
    /// Bark material.
    bark: Mat,
    /// The two leaf shades.
    shades: [Mat; 2],
}

/// A broad oak: short trunk, wide lumpy crown.
const OAK: Crown = Crown {
    trunk: 0.6,
    taper: 0.45,
    width: 0.4,
    depth: 0.45,
    extra: 5,
    bark: Mat::Bark,
    shades: [Mat::Leaves, Mat::LeavesDark],
};

/// A slender birch: tall pale trunk, narrow airy crown.
const BIRCH: Crown = Crown {
    trunk: 0.8,
    taper: 0.55,
    width: 0.2,
    depth: 0.55,
    extra: 4,
    bark: Mat::BirchBark,
    shades: [Mat::LeavesLight, Mat::Leaves],
};

/// Trunk, branches and a crown of leaf clumps.
fn broadleaf(m: &mut Model, rng: &mut SplitMix64, height: f32, r: f32, c: &Crown) {
    let lean = Vec3::new(rng.range_f32(-0.6, 0.6), 0.0, rng.range_f32(-0.6, 0.6)) * r;
    let (path, data) = trunk(rng, r, lean + Vec3::Y * height * c.trunk, c.taper);
    m.add(c.bark, &data);
    let spread = c.width * height;
    let depth = c.depth * height;
    let middle = Vec3::new(lean.x, height - depth * 0.5, lean.z);
    let first = rng.below(2) as usize;
    let mut shade = 0;
    let mut add_clump = |m: &mut Model, rng: &mut SplitMix64, centre: Vec3, radii: Vec3| {
        let mat = c.shades[(first + shade) % 2];
        shade += 1;
        m.add(mat, &clump(rng, centre, radii));
    };
    // The top clump reaches the full height.
    let top_radii = Vec3::new(spread * 0.45, depth * 0.3, spread * 0.45);
    let top = Vec3::new(lean.x, height - top_radii.y * (1.0 + ROUGH), lean.z);
    add_clump(m, rng, top, top_radii);
    // Branches fork off the upper trunk; each ends in a clump.
    let branches = 2 + rng.below(3);
    let turn = rng.range_f32(0.0, TAU);
    let clumps = branches + c.extra;
    for i in 0..clumps {
        let angle = turn + TAU * i as f32 / clumps as f32 + rng.range_f32(-0.25, 0.25);
        let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * spread * rng.range_f32(0.35, 0.5);
        let up = depth * rng.range_f32(-0.3, 0.2);
        let centre = middle + out + Vec3::Y * up;
        let radii = Vec3::new(spread, depth * 0.75, spread) * 0.4 * rng.range_f32(0.8, 1.1);
        if i < branches {
            let start = along(&path, rng.range_f32(0.6, 0.9));
            m.add(c.bark, &branch(start, start.lerp(centre, 0.85), r * 0.45));
        }
        add_clump(m, rng, centre, radii);
    }
}

/// Trunk, a few stubby branches and a stack of ragged, drooping tiers.
fn pine(m: &mut Model, rng: &mut SplitMix64, height: f32, r: f32) {
    let lean = Vec3::new(rng.range_f32(-0.6, 0.6), 0.0, rng.range_f32(-0.6, 0.6)) * r;
    let (path, data) = trunk(rng, r, lean + Vec3::Y * height * 0.95, 0.2);
    m.add(Mat::Bark, &data);
    let tiers = 6 + rng.below(3);
    // The lowest tier hangs above a standing thief's head.
    let base = height * 0.3 + 0.6;
    let step = (height - base) / tiers as f32;
    let w = 0.24 * height;
    let first = rng.below(2);
    for i in 0..tiers {
        let t = i as f32 / tiers as f32;
        let top = base + step * (i + 1) as f32;
        let droop = step * 1.8;
        let reach = w * (1.0 - t).powf(0.85) + 0.35;
        let mat = if (first + i).is_multiple_of(2) {
            Mat::Needles
        } else {
            Mat::LeavesDark
        };
        let centre = along(&path, top / (height * 0.95)) * Vec3::new(1.0, 0.0, 1.0);
        m.add(mat, &tier(rng, reach, droop, centre + Vec3::Y * top));
    }
    // Stubby branches hidden in the lower tiers.
    for _ in 0..2 + rng.below(3) {
        let start = along(&path, rng.range_f32(0.3, 0.6));
        let a = rng.range_f32(0.0, TAU);
        let end = start + Vec3::new(a.cos(), 0.25, a.sin()) * w * 0.6;
        m.add(Mat::Bark, &branch(start, end, r * 0.4));
    }
}

/// One pine tier: a skirt of needles hanging from its apex at `apex`,
/// `reach` wide and `droop` deep, its rim ragged.
fn tier(rng: &mut SplitMix64, reach: f32, droop: f32, apex: Vec3) -> MeshData {
    let p = Vec2::new;
    let (w, h) = (reach / (1.0 + 0.22), droop);
    let profile = [
        p(0.0, -h * 0.55),
        p(w * 0.3, -h * 0.75),
        p(w * 0.8, -h - 0.12),
        p(w, -h),
        p(w * 0.75, -h * 0.7),
        p(w * 0.35, -h * 0.25),
        p(0.0, 0.0),
    ];
    let (k1, k2) = (rng.range_f32(0.0, TAU), rng.range_f32(0.0, TAU));
    let jag =
        move |a: f32, _v: f32| 1.0 + 0.14 * (7.0 * a + k1).sin() + 0.08 * (12.0 * a + k2).sin();
    let skirt = lathe_warped(&profile, 14, jag);
    let tilt = Quat::from_rotation_x(rng.range_f32(-0.06, 0.06))
        * Quat::from_rotation_z(rng.range_f32(-0.06, 0.06))
        * Quat::from_rotation_y(rng.range_f32(0.0, TAU));
    transformed(&skirt, Mat4::from_rotation_translation(tilt, apex))
}

/// Builds the model of a bush: lumpy clumps on short stems, all inside its
/// round cover.
pub fn bush(size: BushSize, seed: u32) -> Model {
    let rng = &mut SplitMix64::new(u64::from(seed) ^ 0xB054_0000_0000);
    let (r, h) = (size.radius(), size.height());
    let mut m = Model::default();
    for i in 0..3 {
        let angle = TAU * i as f32 / 3.0 + rng.range_f32(-0.4, 0.4);
        let tip = Vec3::new(angle.cos() * r * 0.3, h * 0.45, angle.sin() * r * 0.3);
        let stem = tube(
            &bezier(Vec3::new(0.0, -0.05, 0.0), tip * 0.5, tip, 3),
            |t| 0.035 - 0.02 * t,
            TWIG_SIDES,
            false,
        );
        m.add(Mat::Bark, &stem);
    }
    let shades = [Mat::Leaves, Mat::LeavesDark];
    let first = rng.below(2) as usize;
    m.add(
        shades[first],
        &clump(
            rng,
            Vec3::Y * h * 0.55,
            Vec3::new(0.55 * r, 0.38 * h, 0.55 * r),
        ),
    );
    let count = match size {
        BushSize::Small => 4,
        BushSize::Large => 6,
    };
    let turn = rng.range_f32(0.0, TAU);
    for i in 0..count {
        let angle = turn + TAU * i as f32 / count as f32 + rng.range_f32(-0.2, 0.2);
        let dist = r * rng.range_f32(0.42, 0.5);
        let centre = Vec3::new(
            angle.cos() * dist,
            h * rng.range_f32(0.3, 0.42),
            angle.sin() * dist,
        );
        let rx = r * rng.range_f32(0.36, 0.42);
        let radii = Vec3::new(
            rx,
            h * rng.range_f32(0.28, 0.36),
            rx * rng.range_f32(0.95, 1.0),
        );
        m.add(shades[(first + 1 + i) % 2], &clump(rng, centre, radii));
    }
    m
}

/// Builds the model of a hedge `length` metres long along X: a row of
/// clumps and a ragged row of smaller ones on top, inside its box cover.
pub fn hedge(length: f32, seed: u32) -> Model {
    let rng = &mut SplitMix64::new(u64::from(seed) ^ 0x4ED6_0000_0000);
    let (half, h) = (length * 0.5, HEDGE_HEIGHT);
    let n = ((length / 0.6).ceil() as usize).max(2);
    let rx = 0.75 * length / n as f32;
    let first = (half - rx * (1.0 + ROUGH)).max(0.0);
    let rz = HEDGE_DEPTH * 0.5 / (1.0 + ROUGH);
    let shades = [Mat::Leaves, Mat::LeavesDark];
    let mut m = Model::default();
    let x_at = |i: f32| -first + 2.0 * first * i / (n - 1) as f32;
    for i in 0..n {
        let centre = Vec3::new(x_at(i as f32), 0.42 * h, 0.0);
        let radii = Vec3::new(rx, 0.42 * h / (1.0 + ROUGH), rz * rng.range_f32(0.85, 1.0));
        m.add(shades[i % 2], &clump(rng, centre, radii));
    }
    for i in 0..n - 1 {
        let centre = Vec3::new(x_at(i as f32 + 0.5), 0.72 * h, 0.0);
        let radii = Vec3::new(rx, 0.23 * h, rz * 0.8);
        m.add(shades[(i + 1) % 2], &clump(rng, centre, radii));
    }
    m
}

#[cfg(test)]
mod tests;
