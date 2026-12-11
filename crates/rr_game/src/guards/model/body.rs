// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard bodies: one [`Outfit`] per moving [`Segment`], with skin, face,
//! hair, beard and the clothes of the guard's tier.
//!
//! Every segment is built for a 1.8 m body in the frame of the joint it
//! hangs from (see [`Segment::frame`]) and scaled to the guard's height at
//! the end. Girth widens the trunk, arms and thighs. Limbs are lofted
//! through rings that follow the muscles (deltoid, biceps, forearm, thigh,
//! calf) and taper at elbows, wrists, knees and ankles. The head and face
//! come from [`head`]; helmets, hoods, boots and the kit on the belt and in
//! the hands from [`super::dress`].

pub mod head;

pub use head::beard;

use super::dress;
use super::paint::Paint;
use super::shape::{Outfit, Ring, band, blob, cut_away, drape, loft, rings, sculpt, smoothstep};
use super::{ELBOW, HIP, KNEE, Limb, Look, NECK, SHOULDER, Side, WAIST, scale};
use crate::level::mesh::MeshData;
use crate::models::geom;
use crate::textures::Mat;
use bevy::math::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

/// Colour of bleached linen (shirts) in sRGB.
pub const LINEN: [f32; 3] = [0.6, 0.55, 0.45];
/// Colour of the cloth leg wraps of a watchman in sRGB.
pub const WRAPS: [f32; 3] = [0.47, 0.42, 0.34];
/// The whites of the eyes: dim, so they do not stare.
pub const EYE_WHITE: Paint = Paint::Dyed(Mat::Wax, [153, 143, 128]);
/// Colour that lips mix into the skin, in sRGB.
pub const LIP_TINT: [f32; 3] = [0.62, 0.36, 0.33];

/// Sides around arms and legs.
const LIMB_SIDES: u32 = 10;
/// Sides around the trunk.
const TORSO_SIDES: u32 = 16;
/// Sides around skirts.
const SKIRT_SIDES: u32 = 16;

/// A part of the body that moves as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Segment {
    /// Pelvis, belt, skirts and what hangs from the belt.
    Hips,
    /// Chest and shoulders; leans and breathes.
    Chest,
    /// Neck, head, face and headgear.
    Head,
    /// Shoulder to elbow.
    UpperArm(Side),
    /// Elbow to the fingertips (and the lantern).
    Forearm(Side),
    /// Hip to knee.
    Thigh(Side),
    /// Knee to the sole.
    Shin(Side),
}

/// A joint below a limb pivot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Joint {
    /// The waist, below the torso pivot.
    Chest,
    /// An elbow, below a shoulder.
    Elbow(Side),
    /// A knee, below a hip.
    Knee(Side),
}

impl Joint {
    /// Rest position of the joint relative to its limb pivot.
    pub fn rest(self, look: &Look) -> Vec3 {
        let s = scale(look);
        match self {
            Self::Chest => Vec3::new(0.0, WAIST * s, 0.0),
            Self::Elbow(_) => Vec3::new(0.0, (ELBOW - SHOULDER) * s, 0.0),
            Self::Knee(_) => Vec3::new(0.0, (KNEE - HIP) * s, 0.0),
        }
    }
}

impl Segment {
    /// Every segment, in spawn order.
    pub const ALL: [Self; 11] = [
        Self::Hips,
        Self::Chest,
        Self::Head,
        Self::UpperArm(Side::Left),
        Self::Forearm(Side::Left),
        Self::UpperArm(Side::Right),
        Self::Forearm(Side::Right),
        Self::Thigh(Side::Left),
        Self::Shin(Side::Left),
        Self::Thigh(Side::Right),
        Self::Shin(Side::Right),
    ];

    /// The limb pivot this segment hangs from.
    pub fn limb(self) -> Limb {
        match self {
            Self::Hips | Self::Chest => Limb::Torso,
            Self::Head => Limb::Head,
            Self::UpperArm(Side::Left) | Self::Forearm(Side::Left) => Limb::LeftArm,
            Self::UpperArm(Side::Right) | Self::Forearm(Side::Right) => Limb::RightArm,
            Self::Thigh(Side::Left) | Self::Shin(Side::Left) => Limb::LeftLeg,
            Self::Thigh(Side::Right) | Self::Shin(Side::Right) => Limb::RightLeg,
        }
    }

    /// The joint between the pivot and this segment, if any.
    pub fn joint(self) -> Option<Joint> {
        match self {
            Self::Chest => Some(Joint::Chest),
            Self::Forearm(side) => Some(Joint::Elbow(side)),
            Self::Shin(side) => Some(Joint::Knee(side)),
            Self::Hips | Self::Head | Self::UpperArm(_) | Self::Thigh(_) => None,
        }
    }

    /// Height of the segment's frame above the feet on a 1.8 m body.
    pub fn frame(self) -> f32 {
        match self {
            Self::Hips => 0.0,
            Self::Chest => WAIST,
            Self::Head => NECK,
            Self::UpperArm(_) => SHOULDER,
            Self::Forearm(_) => ELBOW,
            Self::Thigh(_) => HIP,
            Self::Shin(_) => KNEE,
        }
    }
}

/// The paints of one guard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paints {
    /// Face and hands.
    pub skin: Paint,
    /// Hair, beard and moustache.
    pub hair: Paint,
    /// Stubble: skin darkened towards the hair colour.
    pub stubble: Paint,
    /// Hose on the legs.
    pub hose: Paint,
    /// Quilted gambeson.
    pub gambeson: Paint,
    /// Wool vest, surcoat, hood and cap.
    pub tunic: Paint,
    /// Linen shirt.
    pub shirt: Paint,
    /// Lips: the skin, a little redder.
    pub lips: Paint,
    /// Eyebrows: the hair, a shade lighter (a hood hides the hair, never
    /// the brows).
    pub brows: Paint,
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The paints of a look.
pub fn paints(look: &Look) -> Paints {
    Paints {
        skin: Paint::dyed(Mat::Wax, look.skin),
        hair: Paint::dyed(Mat::Wool, look.hair),
        stubble: Paint::dyed(Mat::Wax, mix(look.skin, look.hair, 0.4)),
        hose: Paint::dyed(Mat::Wool, look.hose),
        gambeson: Paint::dyed(Mat::Quilt, look.gambeson),
        tunic: Paint::dyed(Mat::Wool, look.tunic),
        shirt: Paint::dyed(Mat::Cloth, LINEN),
        lips: Paint::dyed(Mat::Wax, mix(look.skin, LIP_TINT, 0.25)),
        brows: Paint::dyed(Mat::Wool, mix(look.hair, look.skin, 0.15)),
    }
}

/// Scales texture coordinates by `(ku, kv)` and rebuilds the tangents.
pub fn tiled(mut data: MeshData, ku: f32, kv: f32) -> MeshData {
    for uv in &mut data.uvs {
        uv[0] *= ku;
        uv[1] *= kv;
    }
    geom::compute_tangents(&mut data);
    data
}

/// A capped tube along `path` whose radius runs from `r0` to `r1`, its
/// texture repeating every `tile` metres.
pub fn limb(path: &[Vec3], r0: f32, r1: f32, tile: f32) -> MeshData {
    strand(path, |t| r0 + (r1 - r0) * t, 12, tile)
}

/// A capped tube of `sides` sides along `path` whose radius is
/// `radius(t)` (`t` from 0 at the start to 1 at the end), its texture
/// repeating about every `tile` metres. Straps, brows, a moustache.
pub fn strand(path: &[Vec3], radius: impl Fn(f32) -> f32, sides: u32, tile: f32) -> MeshData {
    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let widest = (0..=8).map(|k| radius(k as f32 / 8.0)).fold(0.0, f32::max);
    let around = (TAU * widest / tile).round().max(1.0);
    tiled(geom::tube(path, radius, sides, true), around, length / tile)
}

/// An ellipsoid with its texture repeating about every `tile` metres.
pub fn lump(radii: Vec3, centre: Vec3, tile: f32) -> MeshData {
    let around = (TAU * radii.x.max(radii.z) / tile).round().max(1.0);
    tiled(blob(radii, centre), around, PI * radii.y / tile)
}

/// A lathe of `profile` (`(radius, height)` pairs) moved by `offset`,
/// its texture repeating about every `tile` metres.
pub fn turned(profile: &[(f32, f32)], offset: Vec3, tile: f32) -> MeshData {
    turned_fine(profile, offset, tile, 16)
}

/// [`turned`] with `segments` steps around, for wide round parts.
pub fn turned_fine(profile: &[(f32, f32)], offset: Vec3, tile: f32, segments: u32) -> MeshData {
    let points: Vec<bevy::math::Vec2> = profile
        .iter()
        .map(|&(r, y)| bevy::math::Vec2::new(r, y))
        .collect();
    let widest = profile.iter().map(|p| p.0).fold(0.0, f32::max);
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let around = (TAU * widest / tile).round().max(1.0);
    let data = tiled(geom::lathe(&points, segments), around, length / tile);
    geom::transformed(&data, Mat4::from_translation(offset))
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The meshes of one segment of a guard, in the frame of its joint (or
/// limb pivot), scaled to the guard's height.
pub fn segment(look: &Look, seg: Segment) -> Outfit {
    let p = paints(look);
    let outfit = match seg {
        Segment::Hips => hips(look, &p),
        Segment::Chest => chest(look, &p),
        Segment::Head => head::head(look, &p),
        Segment::UpperArm(side) => upper_arm(look, &p, side),
        Segment::Forearm(side) => forearm(look, &p, side),
        Segment::Thigh(_) => thigh(look, &p),
        Segment::Shin(_) => shin(look, &p),
    };
    outfit.moved(Mat4::from_scale(Vec3::splat(scale(look))))
}

/// Half width and half depth of the belt (outside the garments).
pub fn belt_size(look: &Look) -> (f32, f32) {
    let g = look.girth;
    let cover = if look.tier.armoured() { 0.028 } else { 0.014 };
    (0.17 + g + cover, 0.125 + g * 0.6 + cover)
}

fn hips(look: &Look, p: &Paints) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let pelvis = rings(
        &[
            [0.8, 0.0, 0.0, 0.0],
            [0.8, 0.12 + g * 0.5, 0.09, 0.0],
            [0.86, 0.155 + g * 0.7, 0.11 + g * 0.4, 0.0],
            [0.99, 0.15 + g, 0.11 + g * 0.6, -g * 0.3],
            [0.99, 0.0, 0.0, -g * 0.3],
        ],
        1.0,
        0.0,
    );
    o.add(p.hose, &loft(&pelvis, LIMB_SIDES, p.hose.tile()));
    let top = |grow: f32| Ring {
        y: 1.0,
        x: 0.17 + g + grow,
        z: 0.125 + g * 0.6 + grow,
        dz: -g * 0.3,
    };
    // Over the seat the cloth stands out a little behind.
    let seat = |grow: f32| Ring {
        y: 0.9,
        x: 0.2 + g + grow,
        z: 0.15 + g * 0.6 + grow,
        dz: 0.006 - g * 0.25,
    };
    let hem = |y: f32, grow: f32| Ring {
        y,
        x: 0.21 + g + grow,
        z: 0.16 + g * 0.6 + grow,
        dz: -g * 0.2,
    };
    if look.tier.armoured() {
        // The mail hides the gambeson skirt, the surcoat most of the mail.
        o.add(
            Paint::Mail,
            &drape(&[top(0.006), hem(0.68, 0.01)], 0.01, 10, Paint::Mail.tile()),
        );
        o.add(
            p.tunic,
            &drape(
                &[top(0.014), hem(0.72, 0.03)],
                0.01,
                SKIRT_SIDES,
                p.tunic.tile(),
            ),
        );
    } else if look.tier.gambeson() {
        o.add(
            p.gambeson,
            &drape(
                &[top(0.0), seat(0.0), hem(0.74, 0.0)],
                0.012,
                SKIRT_SIDES,
                p.gambeson.tile(),
            ),
        );
    } else {
        o.add(
            p.shirt,
            &drape(
                &[top(0.0), seat(-0.012), hem(0.83, -0.02)],
                0.01,
                SKIRT_SIDES,
                p.shirt.tile(),
            ),
        );
    }
    let (bx, bz) = belt_size(look);
    let leather = Paint::Plain(Mat::Leather);
    o.add(
        leather,
        &band(0.955, 1.005, [bx, bz], -g * 0.3, 0.004, leather.tile()),
    );
    dress::belt_kit(&mut o, look, bx, bz - g * 0.3);
    o
}

/// Rings of the chest for a girth, from the waist (y = 0) to the neck:
/// chest, rounded shoulders and the slope of the neck muscles.
pub fn torso_rings(g: f32, grow: f32) -> Vec<Ring> {
    rings(
        &[
            [0.0, 0.0, 0.0, -g * 0.3],
            [0.0, 0.165 + g, 0.12 + g * 0.6, -g * 0.3],
            [0.14, 0.17 + g, 0.125 + g * 0.7, -g * 0.4],
            [0.3, 0.185 + g * 0.8, 0.13 + g * 0.4, -0.01],
            [0.38, 0.2 + g * 0.75, 0.124 + g * 0.2, -0.005],
            [0.42, 0.205 + g * 0.7, 0.115, 0.0],
            [0.455, 0.19 + g * 0.6, 0.104, 0.003],
            [0.485, 0.155 + g * 0.4, 0.09, 0.006],
            [0.51, 0.1, 0.076, 0.01],
            [0.525, 0.068, 0.066, 0.012],
            [0.535, 0.0, 0.0, 0.012],
        ],
        1.0,
        grow,
    )
}

/// Z of the front of a loft at `height`, between its open rings (0
/// outside them).
pub fn front_at(rings: &[Ring], height: f32) -> f32 {
    rings
        .windows(2)
        .filter(|w| w[0].z > 0.0 && w[1].z > 0.0 && w[0].y <= height && height <= w[1].y)
        .map(|w| {
            let t = (height - w[0].y) / (w[1].y - w[0].y).max(1e-6);
            let (a, b) = (w[0].dz - w[0].z, w[1].dz - w[1].z);
            a + (b - a) * t
        })
        .next()
        .unwrap_or(0.0)
}

/// The torso rings up to `top`, closed there: a vest or a surcoat.
fn over_torso(g: f32, grow: f32, top: f32) -> Vec<Ring> {
    let mut coat: Vec<Ring> = torso_rings(g, grow)
        .into_iter()
        .filter(|r| r.y < top)
        .collect();
    let last = coat.last().copied().unwrap_or_default();
    coat.push(Ring {
        x: 0.0,
        z: 0.0,
        ..last
    });
    coat
}

fn chest(look: &Look, p: &Paints) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    let mut body = loft(&torso_rings(g, 0.0), TORSO_SIDES, cloth.tile());
    if look.tier.armoured() || !look.tier.gambeson() {
        // A vest or a surcoat hides the lower chest.
        cut_away(&mut body, |c| c.y < 0.36);
    }
    o.add(cloth, &body);
    if look.tier.gambeson() {
        // A standing collar.
        o.add(
            cloth,
            &band(0.47, 0.56, [0.08, 0.075], 0.01, 0.01, cloth.tile()),
        );
    }
    if look.tier.armoured() {
        // A sleeveless surcoat over the gambeson.
        o.add(
            p.tunic,
            &loft(&over_torso(g, 0.022, 0.44), TORSO_SIDES, p.tunic.tile()),
        );
    } else if look.tier.gambeson() {
        // Leather toggles down the front.
        for row in 0..4 {
            let height = 0.08 + 0.1 * row as f32;
            let surface = front_at(&torso_rings(g, 0.0), height) - 0.004;
            o.add(
                Paint::Plain(Mat::LeatherDark),
                &strand(
                    &[v(-0.022, height, surface), v(0.022, height, surface)],
                    |_| 0.0065,
                    6,
                    1.0,
                ),
            );
        }
    } else {
        // A wool vest over the shirt, open at the neck.
        o.add(
            p.tunic,
            &loft(&over_torso(g, 0.012, 0.45), TORSO_SIDES, p.tunic.tile()),
        );
    }
    o
}

fn sleeve_paint(look: &Look, p: &Paints) -> Paint {
    if look.tier.gambeson() {
        p.gambeson
    } else {
        p.shirt
    }
}

/// Rings of an upper arm from the top of the shoulder to below the
/// elbow: a round deltoid, the biceps forward, tapering to the elbow.
/// `k` thickens the arm (girth and padding).
pub fn upper_arm_rings(k: f32) -> Vec<Ring> {
    rings(
        &[
            [-0.335, 0.0, 0.0, 0.0],
            [-0.335, 0.04, 0.04, 0.0],
            [-0.29, 0.045, 0.044, 0.0],
            [-0.2, 0.048 + k * 0.7, 0.047 + k * 0.6, -0.004],
            [-0.11, 0.052 + k, 0.05 + k, -0.005],
            [-0.03, 0.057 + k, 0.053 + k, -0.002],
            [0.02, 0.056 + k, 0.053 + k, 0.0],
            [0.045, 0.036 + k * 0.5, 0.036 + k * 0.5, 0.0],
            [0.05, 0.0, 0.0, 0.0],
        ],
        1.0,
        0.0,
    )
}

fn upper_arm(look: &Look, p: &Paints, side: Side) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    let padding = if look.tier.gambeson() { 0.006 } else { 0.0 };
    let k = g * 0.3 + padding;
    o.add(cloth, &loft(&upper_arm_rings(k), LIMB_SIDES, cloth.tile()));
    if look.tier.armoured() {
        dress::pauldron(&mut o, side, 0.057 + k);
    }
    o
}

/// Rings of a gambeson sleeve from the elbow (y = 0) down into a glove.
fn sleeve_rings() -> Vec<Ring> {
    rings(
        &[
            [-0.215, 0.0, 0.0, -0.004],
            [-0.215, 0.038, 0.034, -0.004],
            [-0.14, 0.043, 0.039, -0.003],
            [-0.06, 0.049, 0.044, 0.0],
            [0.0, 0.049, 0.046, 0.004],
            [0.035, 0.04, 0.04, 0.005],
            [0.045, 0.0, 0.0, 0.004],
        ],
        1.0,
        0.0,
    )
}

/// Rings of a bare forearm below a rolled-up sleeve: the muscle under the
/// elbow, thinning to the wrist.
fn bare_forearm_rings() -> Vec<Ring> {
    rings(
        &[
            [-0.24, 0.0, 0.0, -0.005],
            [-0.24, 0.031, 0.026, -0.005],
            [-0.215, 0.03, 0.025, -0.005],
            [-0.15, 0.036, 0.03, -0.003],
            [-0.07, 0.043, 0.037, 0.0],
            [0.0, 0.038, 0.036, 0.0],
            [0.0, 0.0, 0.0, 0.0],
        ],
        1.0,
        0.0,
    )
}

/// Rings of a hand hanging from the wrist: thin from palm to back, broad
/// across the knuckles, narrowing to the fingertips.
fn hand_rings() -> Vec<Ring> {
    rings(
        &[
            [-0.36, 0.0, 0.0, -0.003],
            [-0.352, 0.012, 0.025, -0.003],
            [-0.335, 0.015, 0.034, -0.005],
            [-0.29, 0.019, 0.041, -0.008],
            [-0.25, 0.02, 0.036, -0.007],
            [-0.228, 0.018, 0.026, -0.006],
            [-0.228, 0.0, 0.0, -0.006],
        ],
        1.0,
        0.0,
    )
}

/// A hand on the `side` forearm, in the elbow frame: palm towards the
/// body, fingers curled in, the thumb forward.
pub fn hand(o: &mut Outfit, paint: Paint, side: Side) {
    let s = side.sign();
    let mut mitten = loft(&hand_rings(), 8, paint.tile());
    sculpt(&mut mitten, |q| {
        let curl = smoothstep(-0.28, -0.36, q.y);
        q - Vec3::X * (s * 0.012 * curl)
    });
    o.add(paint, &mitten);
    let thumb = geom::bezier(
        v(-s * 0.006, -0.245, -0.028),
        v(-s * 0.014, -0.272, -0.044),
        v(-s * 0.012, -0.3, -0.04),
        2,
    );
    o.add(
        paint,
        &strand(&thumb, |t| 0.011 - 0.003 * t, 5, paint.tile()),
    );
}

fn forearm(look: &Look, p: &Paints, side: Side) -> Outfit {
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    if look.tier.gambeson() {
        o.add(cloth, &loft(&sleeve_rings(), LIMB_SIDES, cloth.tile()));
    } else {
        // Rolled-up sleeves: a fat roll of linen over the elbow and a bare
        // forearm.
        o.add(
            cloth,
            &band(-0.06, 0.02, [0.052, 0.052], 0.0, 0.012, cloth.tile()),
        );
        o.add(
            p.skin,
            &loft(&bare_forearm_rings(), LIMB_SIDES, p.skin.tile()),
        );
    }
    let skin = if look.tier.gloves() {
        let leather = Paint::Plain(Mat::Leather);
        // A flared gauntlet cuff over the sleeve, with a rolled rim.
        o.add(
            leather,
            &loft(
                &rings(
                    &[
                        [-0.24, 0.0, 0.0, -0.005],
                        [-0.24, 0.036, 0.034, -0.005],
                        [-0.2, 0.045, 0.043, -0.004],
                        [-0.168, 0.052, 0.05, -0.004],
                        [-0.163, 0.049, 0.047, -0.004],
                        [-0.163, 0.0, 0.0, -0.004],
                    ],
                    1.0,
                    0.0,
                ),
                LIMB_SIDES,
                leather.tile(),
            ),
        );
        leather
    } else {
        p.skin
    };
    hand(&mut o, skin, side);
    if look.tier.armoured() {
        dress::vambrace(&mut o);
    }
    if look.lantern && side == Side::Left {
        dress::lantern(&mut o);
    }
    o
}

fn thigh(look: &Look, p: &Paints) -> Outfit {
    let k = look.girth * 0.5;
    let mut o = Outfit::default();
    let thigh = rings(
        &[
            [-0.44, 0.0, 0.0, 0.0],
            [-0.44, 0.05, 0.05, 0.0],
            [-0.38, 0.055, 0.054, -0.002],
            [-0.28, 0.065 + k * 0.4, 0.062, -0.006],
            [-0.17, 0.076 + k * 0.7, 0.072 + k * 0.3, -0.01],
            [-0.06, 0.085 + k, 0.08 + k * 0.5, -0.012],
            [0.03, 0.087 + k, 0.081 + k * 0.6, -0.004],
            [0.075, 0.07 + k, 0.068 + k * 0.6, 0.0],
            [0.08, 0.0, 0.0, 0.0],
        ],
        1.0,
        0.0,
    );
    o.add(p.hose, &loft(&thigh, LIMB_SIDES, p.hose.tile()));
    o
}

fn shin(look: &Look, p: &Paints) -> Outfit {
    let mut o = Outfit::default();
    // The knee and the top of the calf; boots or wraps cover the rest.
    let knee = rings(
        &[
            [-0.13, 0.0, 0.0, 0.01],
            [-0.13, 0.054, 0.056, 0.01],
            [-0.06, 0.053, 0.054, 0.006],
            [0.0, 0.054, 0.052, -0.003],
            [0.04, 0.045, 0.044, -0.001],
            [0.05, 0.0, 0.0, 0.0],
        ],
        1.0,
        0.0,
    );
    o.add(p.hose, &loft(&knee, LIMB_SIDES, p.hose.tile()));
    dress::footwear(&mut o, look);
    o
}

#[cfg(test)]
mod tests;
