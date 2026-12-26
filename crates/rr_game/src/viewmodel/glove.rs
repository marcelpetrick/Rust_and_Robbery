// SPDX-License-Identifier: GPL-3.0-or-later
//! The gloved hands, each one closed skin of leather (WISH-058).
//!
//! A hand is a distance field ([`HandField`]) over the skeleton of
//! [`super::hands`]: each finger and the thumb a chain of tapered
//! capsules along its joints, the palm several wide capsules from the
//! wrist to the knuckles with the ball of the thumb, and the wrist and a
//! flared cuff with a rolled edge. The capsules of one finger meet with a
//! plain minimum, so neighbouring fingers stay apart; each finger and the
//! cuff blend into the palm with a smooth minimum, so the roots close into
//! the palm without a seam. Creases 1 mm deep ring the finger joints. The
//! grip (or the bow string and the arrow) is cut out of the field with a
//! little room ([`CLEARANCE`], [`STRING_CLEARANCE`]), so no leather lies
//! inside it, not even the flat middle of a triangle. The cuff ends flat
//! at its mouth and is hollow there for the sleeve.
//!
//! [`super::skin`] turns the field into a mesh: at most [`FINE_BUDGET`]
//! triangles for the presets with fine detail and [`PLAIN_BUDGET`] for
//! the low preset. [`build_gloves`] builds the four hands once at
//! start-up, beside the texture step and on threads of their own, so no
//! frame in play waits for them; every level shares them. The leather is
//! a dark tan brown that can never pass for bare skin, worn lighter at the
//! knuckles, the finger tips and where the palm rubs the grip ([`wear`]),
//! and darker in the creases ([`crease_light`]), all in vertex colours;
//! its texture coordinates are a
//! blend of three projections whose weights fade to nothing where a
//! projection turns over, so there is no seam ([`blended_uv`]). Stitches
//! run along the sides of the fingers and in three lines down the back of
//! the hand: small cord dashes on the surface, fine detail like the rest
//! of the high skin.

use super::hands::{
    BLACKJACK_FIT, BOW_FIT, CUFF_LENGTH, DRAW_CUFF_AXIS, FINGERS, Fit, HOOKS, SWORD_FIT,
    THUMB_RADIUS, draw_knuckle, draw_wrist, finger_joints, finger_y, hook_joints, thumb_joints,
    thumb_root, wrist,
};
use super::pose::nocked_arrow;
#[cfg(test)]
use super::skin::polygonise_in;
use super::skin::{Cone, FAR, Field, Skin, decimate_each, join, polygonise, settle, smin, start};
use crate::guards::model::paint::mean_albedo;
use crate::level::mesh::MeshData;
use crate::models::geom::compute_tangents;
use crate::textures::{GameMaterials, Mat};
use bevy::color::{Color, ColorToComponents};
use bevy::math::{Vec2, Vec3};
use bevy::prelude::{Res, Resource};
use rr_core::inventory::Equip;
use std::sync::OnceLock;

/// Most triangles of a hand at the presets with fine detail, stitches
/// included.
pub const HAND_BUDGET: usize = 2500;
/// Most triangles of the leather of a hand at the presets with fine
/// detail; the stitches take the rest of [`HAND_BUDGET`].
pub const FINE_BUDGET: usize = 2080;
/// Most triangles of a hand at the low preset, which shows no stitches.
pub const PLAIN_BUDGET: usize = 1200;
/// Size of the cubes the field is sampled on.
pub const CELL: f32 = 0.0035;
/// How far the leather keeps off the grip, the string and the arrow, so
/// that even the flat middle of a triangle stays outside them: 0.6 mm.
pub const CLEARANCE: f32 = 0.0006;
/// How far the leather keeps off the bow string: a groove wide enough
/// that a triangle across it never reaches the string: 1.2 mm.
pub const STRING_CLEARANCE: f32 = 0.0012;
/// Radius of the arrow's shaft at the nock.
pub const ARROW_SHAFT: f32 = 0.0043;
/// How far the creases let the field fall below a true distance.
const SLACK: f32 = 2.0 * CREASE_DEPTH;
/// Blend between the capsules of the palm.
const PALM_BLEND: f32 = 0.012;
/// Blend of each finger and the thumb into the palm.
const ROOT_BLEND: f32 = 0.008;
/// Blend of the cuff into the wrist.
const WRIST_BLEND: f32 = 0.012;
/// Blend of the rolled edge into the cuff.
const HEM_BLEND: f32 = 0.002;
/// Depth of the crease round a finger joint.
pub const CREASE_DEPTH: f32 = 0.001;
/// Half the width of a crease along the finger.
const CREASE_WIDTH: f32 = 0.004;
/// How much of the light the middle of a crease takes from the leather.
pub const CREASE_SHADE: f32 = 0.3;
/// Half the width of the shade of a crease along the finger: wider than
/// the crease itself, so that the few corners of the thinned skin near a
/// joint pick it up as a soft dark band.
const SHADE_WIDTH: f32 = 0.0065;
/// Share of a finger's radius left at each joint, from the knuckle to the
/// tip.
pub const TAPER: [f32; 4] = [1.0, 0.97, 0.94, 0.92];
/// Mean sRGB colour of the leather scan's colour map, as measured from
/// the scan. [`LEATHER`] and [`WORN`] are set against it; over another
/// leather texture the glove's tint ([`leather_tint`]) brings that
/// texture's mean to it.
pub const SCAN_MEAN: [f32; 3] = [0.389, 0.219, 0.159];
/// Colour of the leather (linear, times the leather scan): the scan's
/// reddish brown turned to a dark tan (sRGB about 0.27, 0.20, 0.14), so
/// the glove can never pass for bare skin.
pub const LEATHER: [f32; 3] = [0.47, 0.84, 0.8];
/// Colour of worn leather: a lighter tan (sRGB about 0.39, 0.30, 0.21).
pub const WORN: [f32; 3] = [1.0, 1.86, 1.67];
/// Leather this near a grip or the string counts as rubbing on it.
const RUB: f32 = 0.004;
/// Gap between two stitches along a seam.
pub const STITCH_GAP: f32 = 0.005;
/// Half the length of a stitch.
const STITCH_HALF: f32 = 0.0013;
/// Half the width of a stitch.
const STITCH_WIDTH: f32 = 0.00035;

/// A ring round `axis` through `at`: a torus of radii `big` and `small`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    /// Centre.
    pub at: Vec3,
    /// Unit axis.
    pub axis: Vec3,
    /// Radius of the ring's middle line.
    pub big: f32,
    /// Radius of its cross-section.
    pub small: f32,
}

impl Ring {
    /// Signed distance from `p`.
    pub fn distance(&self, p: Vec3) -> f32 {
        let d = p - self.at;
        let along = d.dot(self.axis);
        let across = (d - self.axis * along).length();
        Vec2::new(across - self.big, along).length() - self.small
    }
}

/// A shape cut out of the hand: nothing of the glove lies inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cut {
    /// A grip: an upright oval cylinder along +Y through the origin, of
    /// these half widths along X and Z.
    Grip(Vec2),
    /// A rod: a capsule.
    Rod(Cone),
    /// The mouth of the cuff: a cylinder of `radius` along `axis` from
    /// `at`, `depth` deep, open at `at`.
    Mouth {
        /// Middle of the mouth.
        at: Vec3,
        /// Unit axis, out of the cuff.
        axis: Vec3,
        /// Radius of the hole.
        radius: f32,
        /// Depth of the hole.
        depth: f32,
    },
}

impl Cut {
    /// Signed distance from `p` to the cut shape.
    pub fn distance(&self, p: Vec3) -> f32 {
        match *self {
            Self::Grip(half) => {
                let q = Vec2::new(p.x, p.z);
                let k0 = (q / half).length();
                let k1 = (q / (half * half)).length();
                if k1 <= 1e-9 {
                    -half.min_element()
                } else {
                    k0 * (k0 - 1.0) / k1
                }
            }
            Self::Rod(rod) => rod.distance(p),
            Self::Mouth {
                at,
                axis,
                radius,
                depth,
            } => {
                let d = p - at;
                let along = d.dot(axis);
                let across = (d - axis * along).length() - radius;
                let height = (-along - 0.5 * depth).abs() - 0.5 * depth;
                let out = Vec2::new(across.max(0.0), height.max(0.0)).length();
                out + across.max(height).min(0.0)
            }
        }
    }
}

/// A shallow crease round a finger joint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    /// The joint.
    pub at: Vec3,
    /// Unit direction of the finger there.
    pub axis: Vec3,
    /// The finger's radius there.
    pub radius: f32,
}

impl Crease {
    /// How far the crease pushes the surface in at `p`.
    pub fn depth(&self, p: Vec3) -> f32 {
        let d = p - self.at;
        let along = d.dot(self.axis);
        let across = (d - self.axis * along).length() - self.radius;
        // A smooth bump that is nothing beyond its width: cheap, and the
        // field far from the joint is untouched.
        let fade = |x: f32, w: f32| {
            let s = (1.0 - (x / w) * (x / w)).max(0.0);
            s * s
        };
        CREASE_DEPTH * fade(along, CREASE_WIDTH) * fade(across, 0.8 * self.radius)
    }

    /// How dark the crease makes the leather at `p`, from 0 to 1: most
    /// on the ring round the joint, fading over 6.5 mm along the finger.
    pub fn shade(&self, p: Vec3) -> f32 {
        let d = p - self.at;
        let along = d.dot(self.axis) / SHADE_WIDTH;
        let across = ((d - self.axis * along * SHADE_WIDTH).length() - self.radius) / self.radius;
        let fade = |x: f32| (1.0 - x * x).max(0.0);
        fade(along) * fade(across)
    }
}

/// The distance field of one gloved hand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HandField {
    /// Capsules of the palm, wrist and ball of the thumb, blended.
    pub palm: Vec<Cone>,
    /// Each finger and the thumb: capsules that meet plainly.
    pub fingers: Vec<Vec<Cone>>,
    /// The cuff.
    pub cuff: Vec<Cone>,
    /// The rolled edge of the cuff.
    pub hem: Vec<Ring>,
    /// The creases at the finger joints.
    pub creases: Vec<Crease>,
    /// What is cut out.
    pub cuts: Vec<Cut>,
}

impl Field for HandField {
    fn distance(&self, p: Vec3) -> f32 {
        let palm = self
            .palm
            .iter()
            .fold(FAR, |d, c| smin(d, c.distance(p), PALM_BLEND));
        let mut d = palm;
        for finger in &self.fingers {
            let f = finger.iter().fold(FAR, |d, c| d.min(c.distance(p)));
            d = d.min(smin(palm, f, ROOT_BLEND));
        }
        let cuff = self.cuff.iter().fold(FAR, |d, c| d.min(c.distance(p)));
        d = smin(d, cuff, WRIST_BLEND);
        for ring in &self.hem {
            d = smin(d, ring.distance(p), HEM_BLEND);
        }
        d += self.creases.iter().map(|c| c.depth(p)).sum::<f32>();
        self.cuts.iter().fold(d, |d, cut| d.max(-cut.distance(p)))
    }

    fn near(&self, centre: Vec3, reach: f32) -> Self {
        let nearest = self
            .palm
            .iter()
            .chain(self.fingers.iter().flatten())
            .chain(&self.cuff)
            .map(|c| c.distance(centre))
            .chain(self.hem.iter().map(|r| r.distance(centre)))
            .fold(FAR, f32::min);
        let limit = nearest + 2.0 * reach + 2.0 * PALM_BLEND.max(WRIST_BLEND);
        let keep = |cones: &[Cone], limit: f32| -> Vec<Cone> {
            cones
                .iter()
                .copied()
                .filter(|c| c.distance(centre) <= limit)
                .collect()
        };
        Self {
            // A far capsule of the palm can still blend with another far
            // one early in the chain of smooth minima and leave a trace in
            // the last bits; with twice the blend more the tests find the
            // same values as the whole field gives.
            palm: keep(&self.palm, limit + 2.0 * PALM_BLEND),
            fingers: self.fingers.iter().map(|f| keep(f, limit)).collect(),
            cuff: keep(&self.cuff, limit),
            hem: self
                .hem
                .iter()
                .copied()
                .filter(|r| r.distance(centre) <= limit)
                .collect(),
            creases: self
                .creases
                .iter()
                .copied()
                .filter(|c| c.at.distance(centre) <= reach + 3.0 * c.radius)
                .collect(),
            cuts: self.cuts.clone(),
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let cones = self
            .palm
            .iter()
            .chain(self.fingers.iter().flatten())
            .chain(&self.cuff)
            .map(Cone::bounds);
        let rings = self.hem.iter().map(|r| {
            let s = Vec3::splat(r.big + r.small);
            (r.at - s, r.at + s)
        });
        cones
            .chain(rings)
            .fold((Vec3::splat(FAR), Vec3::splat(-FAR)), |(lo, hi), (a, b)| {
                (lo.min(a), hi.max(b))
            })
    }
}

/// A finger along `joints`, its radius tapering from `radius` by
/// [`TAPER`]: one capsule per bone, and a crease at each inner joint.
fn finger(joints: &[Vec3], radius: f32) -> (Vec<Cone>, Vec<Crease>) {
    let r = |k: usize| radius * TAPER[k.min(TAPER.len() - 1)];
    let bones = joints
        .windows(2)
        .enumerate()
        .map(|(k, w)| Cone::new(w[0], w[1], r(k), r(k + 1)))
        .collect();
    let creases = (1..joints.len() - 1)
        .map(|k| Crease {
            at: joints[k],
            axis: (joints[k + 1] - joints[k - 1]).normalize_or(Vec3::Y),
            radius: r(k),
        })
        .collect();
    (bones, creases)
}

/// A flared cuff from the wrist `at` along `axis`, with a rolled edge
/// round its mouth and a hole in the mouth where the sleeve goes in.
fn cuff(field: &mut HandField, at: Vec3, axis: Vec3) {
    let axis = axis.normalize();
    let mouth = at + axis * CUFF_LENGTH;
    field
        .cuff
        .push(Cone::new(at - axis * 0.006, mouth, 0.027, 0.036));
    field.hem.push(Ring {
        at: mouth - axis * 0.0026,
        axis,
        big: 0.0345,
        small: 0.0026,
    });
    // The capsule's round end is cut off flat at the mouth, and the mouth
    // is hollow for the sleeve, so no closed hollow is left inside.
    field.cuts.push(Cut::Mouth {
        at: mouth + axis * 0.05,
        axis,
        radius: 0.05,
        depth: 0.05,
    });
    field.cuts.push(Cut::Mouth {
        at: mouth + axis * 0.001,
        axis,
        radius: 0.0305,
        depth: 0.011,
    });
}

/// The field of a right hand closed round the grip of `fit` (the frame of
/// [`super::hands`]: the grip along +Y, the back of the hand at +Z, the
/// wrist at +X).
pub fn fist_field(fit: &Fit) -> HandField {
    let mut field = HandField::default();
    let g = fit.grip;
    let mid = finger_y(fit, &FINGERS[0]).midpoint(finger_y(fit, &FINGERS[3]));
    for f in &FINGERS {
        let joints = finger_joints(fit, f);
        let (bones, creases) = finger(&joints, f.radius);
        field.fingers.push(bones);
        field.creases.extend(creases);
        let y = finger_y(fit, f);
        let base = Vec3::new(g.x + 0.04, mid + (y - mid) * 0.7, g.z + 0.012);
        field
            .palm
            .push(Cone::new(base, joints[0], 0.0115, f.radius * 1.05));
    }
    let thumb = thumb_joints(fit);
    let (bones, creases) = finger(&thumb, THUMB_RADIUS);
    field.fingers.push(bones);
    field.creases.extend(creases);
    let root = thumb_root(g);
    let ball = Vec3::new(g.x + 0.04, fit.index_y - 0.006, g.z + 0.014);
    field.palm.push(Cone::new(
        ball,
        Vec3::new(root.x, thumb[0].y, root.y),
        0.017,
        THUMB_RADIUS * 1.05,
    ));
    let w = wrist(fit);
    field.palm.push(Cone::new(
        Vec3::new(g.x + 0.035, mid, g.z + 0.012),
        w,
        0.019,
        0.022,
    ));
    cuff(&mut field, w, fit.cuff_axis);
    field
        .cuts
        .push(Cut::Grip(g.half() + Vec2::splat(CLEARANCE)));
    field
}

/// The direction of the nocked arrow's shaft from the nock, at half draw.
fn arrow_ahead() -> Vec3 {
    nocked_arrow(0.5).rotation * Vec3::NEG_Z
}

/// The field of the right hand on the bow string at the nock (origin):
/// three fingers hooking the string, the little finger and the thumb
/// relaxed; the string and the arrow cut out.
pub fn draw_field() -> HandField {
    let mut field = HandField::default();
    let k = draw_knuckle();
    let w = draw_wrist();
    for h in &HOOKS {
        let joints = hook_joints(h);
        let (bones, creases) = finger(&joints, h.radius);
        field.fingers.push(bones);
        field.creases.extend(creases);
        let base = w + Vec3::new(-0.004, (h.y - k.y) * 0.6 + 0.012, 0.0);
        field
            .palm
            .push(Cone::new(base, joints[0], 0.0115, h.radius * 1.05));
    }
    let thumb = [
        k + Vec3::new(-0.002, -0.034, 0.03),
        k + Vec3::new(-0.014, -0.042, 0.01),
        k + Vec3::new(-0.02, -0.036, -0.006),
    ];
    let (bones, creases) = finger(&thumb, THUMB_RADIUS);
    field.fingers.push(bones);
    field.creases.extend(creases);
    field.palm.push(Cone::new(
        w + Vec3::new(-0.006, 0.014, 0.012),
        thumb[0],
        0.016,
        THUMB_RADIUS * 1.05,
    ));
    field
        .palm
        .push(Cone::new(w + Vec3::new(0.0, 0.016, 0.0), w, 0.019, 0.022));
    cuff(&mut field, w, DRAW_CUFF_AXIS);
    let string = super::SERVING_RADIUS + STRING_CLEARANCE;
    field.cuts.push(Cut::Rod(Cone::new(
        Vec3::Y * -0.1,
        Vec3::Y * 0.1,
        string,
        string,
    )));
    let shaft = ARROW_SHAFT + CLEARANCE;
    field.cuts.push(Cut::Rod(Cone::new(
        Vec3::ZERO,
        arrow_ahead() * 0.12,
        shaft,
        shaft,
    )));
    field
}

/// A coloured, textured skin ready to become a mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Leather {
    /// Positions, normals, texture coordinates, tangents and triangles.
    pub data: MeshData,
    /// Linear vertex colours: the wear.
    pub colours: Vec<[f32; 4]>,
}

/// One gloved hand at both levels of detail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hand {
    /// The leather at the presets with fine detail.
    pub fine: Leather,
    /// The leather at the low preset.
    pub plain: Leather,
    /// The stitches, shown with the fine leather.
    pub stitches: MeshData,
    /// How many times the field was sampled to build it.
    pub samples: usize,
    /// Triangles of the skin before it was thinned.
    pub raw: usize,
}

/// How worn the leather at `p` is, from 0 to 1: most at the `spots`
/// (centre and reach: knuckles and tips) and where it rubs on one of
/// `cuts`, fading smoothly.
pub fn wear(p: Vec3, spots: &[(Vec3, f32)], cuts: &[Cut]) -> f32 {
    let fade = |d: f32, reach: f32| {
        let t = (1.0 - d / reach).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let spot = spots
        .iter()
        .map(|(c, reach)| fade(p.distance(*c), *reach))
        .fold(0.0, f32::max);
    let rub = cuts
        .iter()
        .filter(|c| !matches!(c, Cut::Mouth { .. }))
        .map(|c| 0.6 * fade(c.distance(p).max(0.0), RUB))
        .fold(0.0, f32::max);
    spot.max(rub)
}

/// The share of light the creases leave at `p`: all of it away from
/// them, `1 - CREASE_SHADE` in the middle of one.
pub fn crease_light(p: Vec3, creases: &[Crease]) -> f32 {
    let darkest = creases.iter().map(|c| c.shade(p)).fold(0.0, f32::max);
    1.0 - CREASE_SHADE * darkest
}

/// The colour of leather worn by `w` (linear, opaque).
pub fn leather_colour(w: f32) -> [f32; 4] {
    let c = Vec3::from_array(LEATHER).lerp(Vec3::from_array(WORN), w.clamp(0.0, 1.0));
    [c.x, c.y, c.z, 1.0]
}

/// Texture coordinates at `p` with normal `n`, in units of the leather's
/// texture size: three projections, along X, Y and Z, blended by the
/// fourth power of the normal. Round the upright the side projections run
/// one way (their sign follows the side they face, where their weight is
/// nothing), so they never cancel and there is no seam.
pub fn blended_uv(p: Vec3, n: Vec3) -> [f32; 2] {
    let w = n.abs().powf(4.0);
    let w = w / (w.x + w.y + w.z).max(1e-6);
    let sx = if n.x >= 0.0 { 1.0 } else { -1.0 };
    let sz = if n.z >= 0.0 { 1.0 } else { -1.0 };
    let uv = Vec2::new(sx * p.z, p.y) * w.x
        + Vec2::new(p.x, p.z) * w.y
        + Vec2::new(-sz * p.x, p.y) * w.z;
    (uv / Mat::Leather.world_size()).to_array()
}

/// A settled skin, mirrored to a left hand with `left` (a mirror also
/// turns each triangle round), as coloured, textured leather: worn by
/// `worn` and darker in the `creases`.
fn leather(
    skin: &Skin,
    left: bool,
    worn: &(dyn Fn(Vec3) -> f32 + Sync),
    creases: &[Crease],
) -> Leather {
    let side = Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0);
    let colours = skin
        .positions
        .iter()
        .map(|p| {
            let [r, g, b, a] = leather_colour(worn(*p));
            let light = crease_light(*p, creases);
            [r * light, g * light, b * light, a]
        })
        .collect();
    let positions: Vec<Vec3> = skin.positions.iter().map(|p| *p * side).collect();
    let normals: Vec<Vec3> = skin.normals.iter().map(|n| *n * side).collect();
    let mut data = MeshData {
        uvs: positions
            .iter()
            .zip(&normals)
            .map(|(p, n)| blended_uv(*p, *n))
            .collect(),
        positions: positions.iter().map(Vec3::to_array).collect(),
        normals: normals.iter().map(Vec3::to_array).collect(),
        tangents: Vec::new(),
        indices: skin
            .triangles
            .iter()
            .flat_map(|t| if left { [t[0], t[2], t[1]] } else { *t })
            .collect(),
    };
    compute_tangents(&mut data);
    Leather { data, colours }
}

/// Stitches every [`STITCH_GAP`] along each of `seams` (polylines near
/// the surface): small flat dashes along the seam, each laid on the
/// surface of `field` and lifted a little off it.
fn stitches(field: &HandField, seams: &[Vec<Vec3>], left: bool) -> MeshData {
    let side = Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0);
    let mut data = MeshData::default();
    for seam in seams {
        let mut carried = 0.5 * STITCH_GAP;
        for w in seam.windows(2) {
            let length = w[0].distance(w[1]);
            while carried < length {
                let q = w[0].lerp(w[1], carried / length);
                stitch(&mut data, field, q, (w[1] - w[0]) / length, side);
                carried += STITCH_GAP;
            }
            carried -= length;
        }
    }
    if left {
        for t in data.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
    }
    data
}

/// One stitch near `q` along `along`, laid on the surface.
fn stitch(data: &mut MeshData, field: &HandField, q: Vec3, along: Vec3, side: Vec3) {
    let local = field.near(q, CELL);
    let mut at = q;
    for _ in 0..3 {
        let g = super::skin::gradient(&local, at, CELL * 0.1);
        at -= g * (local.distance(at) / g.length_squared().max(1e-6));
    }
    let n = super::skin::gradient(&local, at, CELL * 0.1).normalize_or(Vec3::Y);
    let t = (along - n * along.dot(n)).normalize_or(n.any_orthonormal_vector());
    let b = n.cross(t);
    let lift = at + n * 0.0003;
    let quad = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(u, v)| (u, v, lift + t * (u * STITCH_HALF) + b * (v * STITCH_WIDTH)));
    // A stitch that would sink into the leather (between two fingers
    // pressed together) is hidden anyway: leave it out.
    if quad.iter().any(|(_, _, p)| field.distance(*p) < -0.0002) {
        return;
    }
    let base = u32::try_from(data.positions.len()).unwrap_or(u32::MAX);
    for (u, v, p) in quad {
        data.positions.push((p * side).to_array());
        data.normals.push((n * side).to_array());
        data.uvs.push([u * 0.5 + 0.5, v * 0.5 + 0.5]);
        data.tangents.push([t.x * side.x, t.y, t.z, 1.0]);
    }
    data.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The seams of a hand: along both sides of each finger in `chains`
/// (each a centre line and its radius; the fingers lie across +Y, so
/// their sides face up and down), and in lines down the back of the hand
/// from between the knuckles towards the wrist (`backs`).
fn seams(chains: &[(Vec<Vec3>, f32)], backs: &[(Vec3, Vec3)]) -> Vec<Vec<Vec3>> {
    let mut out = Vec::new();
    for (joints, radius) in chains {
        for up in [1.0, -1.0] {
            out.push(
                joints
                    .iter()
                    .map(|j| *j + Vec3::Y * (up * radius * 0.95))
                    .collect(),
            );
        }
    }
    for (from, to) in backs {
        out.push(vec![*from, *to]);
    }
    out
}

/// Builds the skins of a hand from its field: the fine and the plain
/// leather, worn by `worn`, and the stitches along `seams`. The stitches
/// are laid while the field is sampled, and each thinned skin is settled
/// while the thinning goes on, each on a thread of its own.
fn build(
    field: &HandField,
    left: bool,
    worn: &(dyn Fn(Vec3) -> f32 + Sync),
    seams: &[Vec<Vec3>],
) -> Hand {
    std::thread::scope(|s| {
        let stitching = start(s, || stitches(field, seams, left));
        let (shell, samples) = polygonise(field, CELL, SLACK);
        let stitched = join(stitching);
        let fine_budget = HAND_BUDGET - stitched.indices.len() / 3;
        // Where the leather lies on the grip, the string or the arrow, its
        // corners stay as sampled, so no flat triangle cuts across the curve.
        let touching = |p: Vec3| {
            field
                .cuts
                .iter()
                .any(|c| !matches!(c, Cut::Mouth { .. }) && c.distance(p).abs() < 0.3 * CELL)
        };
        let mut skins = Vec::new();
        decimate_each(
            &shell,
            &[fine_budget.min(FINE_BUDGET), PLAIN_BUDGET],
            &touching,
            |thin| {
                skins.push(start(s, move || {
                    leather(&settle(field, &thin, CELL), left, worn, &field.creases)
                }));
            },
        );
        let mut skins = skins.into_iter().map(join);
        Hand {
            fine: skins.next().unwrap_or_default(),
            plain: skins.next().unwrap_or_default(),
            stitches: stitched,
            samples,
            raw: shell.triangles.len(),
        }
    })
}

/// The wear spots of a finger along `joints`: its knuckle, middle joint
/// and tip, each as far as a little beyond its radius.
fn worn_spots(joints: &[Vec3], radius: f32) -> Vec<(Vec3, f32)> {
    let n = joints.len();
    let tip = joints[n - 1] + (joints[n - 1] - joints[n - 2]).normalize_or(Vec3::Y) * radius * 0.6;
    [joints[0], joints[1], tip]
        .into_iter()
        .map(|c| (c, radius * 1.6))
        .collect()
}

/// A glove closed round the grip of `fit`, a right glove or, with
/// `left`, the right one mirrored.
pub fn glove(fit: &Fit, left: bool) -> Hand {
    let field = fist_field(fit);
    let mut chains: Vec<(Vec<Vec3>, f32)> = FINGERS
        .iter()
        .map(|f| (finger_joints(fit, f), f.radius))
        .collect();
    let mut spots: Vec<(Vec3, f32)> = chains.iter().flat_map(|(j, r)| worn_spots(j, *r)).collect();
    let thumb = thumb_joints(fit);
    spots.extend(worn_spots(&thumb, THUMB_RADIUS));
    chains.push((thumb, THUMB_RADIUS));
    let knuckles: Vec<Vec3> = chains[..4].iter().map(|(j, _)| j[0]).collect();
    let up = Vec3::Z * 0.009;
    let backs: Vec<(Vec3, Vec3)> = knuckles
        .windows(2)
        .map(|k| {
            let from = k[0].lerp(k[1], 0.5) + up + Vec3::X * 0.008;
            (from, from + Vec3::X * 0.045)
        })
        .collect();
    let cuts = field.cuts.clone();
    let worn = move |p: Vec3| wear(p, &spots, &cuts);
    build(&field, left, &worn, &seams(&chains, &backs))
}

/// The right glove hooking the bow string at the nock (origin).
pub fn draw_glove() -> Hand {
    let field = draw_field();
    let chains: Vec<(Vec<Vec3>, f32)> = HOOKS.iter().map(|h| (hook_joints(h), h.radius)).collect();
    let spots: Vec<(Vec3, f32)> = chains.iter().flat_map(|(j, r)| worn_spots(j, *r)).collect();
    let knuckles: Vec<Vec3> = chains.iter().map(|(j, _)| j[0]).collect();
    let back = (draw_wrist() - draw_knuckle()).normalize();
    let backs: Vec<(Vec3, Vec3)> = knuckles
        .windows(2)
        .map(|k| {
            let from = k[0].lerp(k[1], 0.5) + Vec3::Z * 0.009;
            (from, from + back * 0.04)
        })
        .collect();
    let cuts = field.cuts.clone();
    let worn = move |p: Vec3| wear(p, &spots, &cuts);
    build(&field, false, &worn, &seams(&chains, &backs))
}

/// The four gloved hands in view: on the sword, the blackjack and the bow
/// (a left hand), and the draw hand on the bow string.
#[derive(Debug, Clone, PartialEq)]
pub struct Gloves {
    /// The right hand round the sword's grip.
    pub sword: Hand,
    /// The right hand round the blackjack's grip.
    pub blackjack: Hand,
    /// The left hand round the bow's grip.
    pub bow: Hand,
    /// The right hand drawing the bow string.
    pub draw: Hand,
}

/// The four hands, built the first time they are asked for, side by side
/// on four threads, and shared from then on: every level and every test
/// gets the same meshes.
pub fn gloves() -> &'static Gloves {
    BUILT.get_or_init(build_all)
}

/// The hands of this process. Every game in it (tests start many) shares
/// the one build.
static BUILT: OnceLock<Gloves> = OnceLock::new();

/// Start-up system: builds the four hands. It asks for nothing the
/// texture step writes, so the scheduler can run it beside that step, and
/// no frame in play waits for the hands.
pub fn build_gloves(source: Res<GloveSource>) {
    source.0.get_or_init(build_all);
}

/// Where the built hands appear.
#[derive(Resource, Debug, Clone, Copy)]
pub struct GloveSource(pub &'static OnceLock<Gloves>);

impl Default for GloveSource {
    fn default() -> Self {
        Self(&BUILT)
    }
}

/// Builds the four hands side by side on four threads.
pub fn build_all() -> Gloves {
    std::thread::scope(|s| {
        let sword = start(s, || glove(&SWORD_FIT, false));
        let blackjack = start(s, || glove(&BLACKJACK_FIT, false));
        let bow = start(s, || glove(&BOW_FIT, true));
        let draw = draw_glove();
        Gloves {
            sword: join(sword),
            blackjack: join(blackjack),
            bow: join(bow),
            draw,
        }
    })
}

/// The glove that holds `equip`.
pub fn held_glove(equip: Equip) -> &'static Hand {
    let all = gloves();
    match equip {
        Equip::Sword => &all.sword,
        Equip::Blackjack => &all.blackjack,
        Equip::Bow => &all.bow,
    }
}

/// The mean sRGB colour of the leather texture in use: the scan's when
/// it is loaded, else the painted leather's (`--generated-textures`, or a
/// scan that failed to decode).
pub fn leather_mean(palette: &GameMaterials) -> [f32; 3] {
    palette
        .scan_mean(Mat::Leather)
        .unwrap_or_else(|| mean_albedo(Mat::Leather))
}

/// The glove's tint over a leather texture whose mean colour is `mean`
/// (sRGB): in linear light, channel by channel, what brings that mean to
/// [`SCAN_MEAN`]. So the vertex colours give the same tan over the scan
/// (a tint of about 1) and over the painted leather.
pub fn leather_tint(mean: [f32; 3]) -> Color {
    let linear = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]).to_linear().to_vec3();
    let tint = linear(SCAN_MEAN) / linear(mean).max(Vec3::splat(1e-4));
    Color::linear_rgb(tint.x, tint.y, tint.z)
}

/// The glove's leather: the leather texture and normal map in use,
/// coloured by the vertex colours over the tint for the texture's mean
/// colour `mean` ([`leather_tint`]), with a flat roughness of 0.7
/// instead of the texture's roughness map, so it shows a soft sheen rather
/// than a shine, and no metal.
pub fn glove_material(
    leather: &bevy::pbr::StandardMaterial,
    mean: [f32; 3],
) -> bevy::pbr::StandardMaterial {
    bevy::pbr::StandardMaterial {
        base_color: leather_tint(mean),
        metallic_roughness_texture: None,
        perceptual_roughness: 0.7,
        metallic: 0.0,
        reflectance: 0.3,
        ..leather.clone()
    }
}

/// The leather as an engine mesh with its vertex colours.
pub fn leather_mesh(leather: &Leather) -> bevy::mesh::Mesh {
    crate::level::mesh::to_mesh(leather.data.clone())
        .with_inserted_attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR, leather.colours.clone())
}

/// The colour of new and of worn leather as the eye sees it in sRGB: the
/// mean colour `mean` (sRGB) of the leather texture under `material`,
/// times the material's tint and each vertex colour.
pub fn seen_colours(
    mean: [f32; 3],
    material: &bevy::pbr::StandardMaterial,
) -> ([f32; 3], [f32; 3]) {
    let tint = material.base_color.to_linear().to_vec3();
    let lin = Color::srgb(mean[0], mean[1], mean[2]).to_linear().to_vec3() * tint;
    let shown = |c: [f32; 3]| {
        let l = lin * Vec3::from_array(c);
        Color::linear_rgb(l.x, l.y, l.z)
            .to_srgba()
            .to_f32_array_no_alpha()
    };
    (shown(LEATHER), shown(WORN))
}

#[cfg(test)]
mod tests;
