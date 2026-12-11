// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard bodies: one [`Outfit`] per moving [`Segment`], with skin, face,
//! hair, beard and the clothes of the guard's tier.
//!
//! Every segment is built for a 1.8 m body in the frame of the joint it
//! hangs from (see [`Segment::frame`]) and scaled to the guard's height at
//! the end. Girth widens the trunk, arms and thighs. Helmets, hoods and the
//! kit on the belt and in the hands come from [`super::dress`].

use super::dress;
use super::paint::Paint;
use super::shape::{Outfit, Ring, band, blob, block, clamp_height, frontness, loft, rings, shell};
use super::{Beard, ELBOW, HIP, Helmet, KNEE, Limb, Look, NECK, SHOULDER, Side, WAIST, scale};
use crate::level::mesh::MeshData;
use crate::models::geom;
use crate::textures::Mat;
use bevy::math::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

/// Colour of bleached linen (shirts) in sRGB.
pub const LINEN: [f32; 3] = [0.6, 0.55, 0.45];
/// Colour of the cloth leg wraps of a watchman in sRGB.
pub const WRAPS: [f32; 3] = [0.47, 0.42, 0.34];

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
    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let around = (TAU * r0.max(r1) / tile).round().max(1.0);
    tiled(
        geom::tube(path, |t| r0 + (r1 - r0) * t, 12, true),
        around,
        length / tile,
    )
}

/// An ellipsoid with its texture repeating about every `tile` metres.
pub fn lump(radii: Vec3, centre: Vec3, tile: f32) -> MeshData {
    let around = (TAU * radii.x.max(radii.z) / tile).round().max(1.0);
    tiled(blob(radii, centre), around, PI * radii.y / tile)
}

/// A lathe of `profile` (`(radius, height)` pairs) moved by `offset`,
/// its texture repeating about every `tile` metres.
pub fn turned(profile: &[(f32, f32)], offset: Vec3, tile: f32) -> MeshData {
    let points: Vec<bevy::math::Vec2> = profile
        .iter()
        .map(|&(r, y)| bevy::math::Vec2::new(r, y))
        .collect();
    let widest = profile.iter().map(|p| p.0).fold(0.0, f32::max);
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let around = (TAU * widest / tile).round().max(1.0);
    let data = tiled(geom::lathe(&points, 16), around, length / tile);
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
        Segment::Head => head(look, &p),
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
    o.add(p.hose, &loft(&pelvis, 20, p.hose.tile()));
    let top = |grow: f32| Ring {
        y: 1.0,
        x: 0.17 + g + grow,
        z: 0.125 + g * 0.6 + grow,
        dz: -g * 0.3,
    };
    let hem = |y: f32, grow: f32| Ring {
        y,
        x: 0.21 + g + grow,
        z: 0.16 + g * 0.6 + grow,
        dz: -g * 0.2,
    };
    if look.tier.gambeson() {
        o.add(
            p.gambeson,
            &shell(top(0.0), hem(0.74, 0.0), 0.012, p.gambeson.tile()),
        );
    } else {
        o.add(
            p.shirt,
            &shell(top(0.0), hem(0.83, -0.02), 0.01, p.shirt.tile()),
        );
    }
    if look.tier.armoured() {
        o.add(
            Paint::Mail,
            &shell(top(0.006), hem(0.68, 0.01), 0.01, Paint::Mail.tile()),
        );
        o.add(
            p.tunic,
            &shell(top(0.014), hem(0.72, 0.03), 0.01, p.tunic.tile()),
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

/// Rings of the chest for a girth, from the waist (y = 0) to the neck.
pub fn torso_rings(g: f32, grow: f32) -> Vec<Ring> {
    rings(
        &[
            [0.0, 0.0, 0.0, -g * 0.3],
            [0.0, 0.165 + g, 0.12 + g * 0.6, -g * 0.3],
            [0.14, 0.17 + g, 0.125 + g * 0.7, -g * 0.4],
            [0.3, 0.185 + g * 0.8, 0.13 + g * 0.4, -0.01],
            [0.42, 0.205 + g * 0.7, 0.115, 0.0],
            [0.48, 0.17 + g * 0.5, 0.095, 0.005],
            [0.52, 0.075, 0.07, 0.01],
            [0.53, 0.0, 0.0, 0.01],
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

fn chest(look: &Look, p: &Paints) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = if look.tier.gambeson() {
        p.gambeson
    } else {
        p.shirt
    };
    o.add(cloth, &loft(&torso_rings(g, 0.0), 24, cloth.tile()));
    if look.tier.gambeson() {
        // A standing collar and leather toggles down the front.
        o.add(
            cloth,
            &band(0.47, 0.56, [0.08, 0.075], 0.01, 0.01, cloth.tile()),
        );
        for row in 0..4 {
            let height = 0.08 + 0.1 * row as f32;
            let surface = front_at(&torso_rings(g, 0.0), height);
            o.add(
                Paint::Plain(Mat::LeatherDark),
                &block(
                    v(0.022, 0.007, 0.007),
                    0.003,
                    v(0.0, height, surface - 0.004),
                    1.0,
                ),
            );
        }
    } else {
        // A wool vest over the shirt, open at the neck.
        let vest: Vec<Ring> = torso_rings(g, 0.012)
            .into_iter()
            .filter(|r| r.y < 0.45)
            .collect();
        let mut vest = vest;
        let last = *vest.last().expect("vest rings");
        vest.push(Ring {
            x: 0.0,
            z: 0.0,
            ..last
        });
        o.add(p.tunic, &loft(&vest, 24, p.tunic.tile()));
    }
    if look.tier.armoured() {
        // A sleeveless surcoat over the gambeson.
        let mut coat: Vec<Ring> = torso_rings(g, 0.022)
            .into_iter()
            .filter(|r| r.y < 0.44)
            .collect();
        let last = *coat.last().expect("coat rings");
        coat.push(Ring {
            x: 0.0,
            z: 0.0,
            ..last
        });
        o.add(p.tunic, &loft(&coat, 24, p.tunic.tile()));
    }
    o
}

fn head(look: &Look, p: &Paints) -> Outfit {
    let mut o = Outfit::default();
    let skin = p.skin;
    let t = skin.tile();
    o.add(
        skin,
        &limb(&[v(0.0, -0.05, 0.005), v(0.0, 0.1, 0.012)], 0.052, 0.05, t),
    );
    o.add(skin, &lump(v(0.083, 0.11, 0.1), v(0.0, 0.185, 0.01), t));
    o.add(skin, &lump(v(0.066, 0.05, 0.07), v(0.0, 0.105, -0.02), t));
    o.add(skin, &lump(v(0.03, 0.025, 0.03), v(0.0, 0.075, -0.062), t));
    // Brow, nose and ears.
    o.add(skin, &lump(v(0.064, 0.013, 0.022), v(0.0, 0.195, -0.08), t));
    o.add(skin, &lump(v(0.014, 0.032, 0.02), v(0.0, 0.155, -0.098), t));
    o.add(
        skin,
        &lump(v(0.019, 0.012, 0.015), v(0.0, 0.129, -0.104), t),
    );
    for s in [-1.0, 1.0] {
        o.add(
            skin,
            &lump(v(0.012, 0.03, 0.019), v(s * 0.082, 0.17, 0.012), t),
        );
        o.add(
            Paint::Eye,
            &blob(v(0.011, 0.008, 0.006), v(s * 0.032, 0.18, -0.09)),
        );
    }
    o.add(
        Paint::Eye,
        &blob(v(0.022, 0.0035, 0.006), v(0.0, 0.11, -0.088)),
    );
    let covered = look.hood || look.helmet == Helmet::Bascinet;
    if !covered {
        let mut hair = lump(v(0.089, 0.114, 0.106), v(0.0, 0.188, 0.014), p.hair.tile());
        clamp_height(&mut hair, |q| {
            (0.13 + 0.075 * frontness(q, v(0.0, 0.0, 0.014)), 1.0)
        });
        o.add(p.hair, &hair);
    }
    beard(&mut o, look.beard, p);
    dress::headgear(&mut o, look, p);
    o
}

/// Adds the beard of `style` to a head.
pub fn beard(o: &mut Outfit, style: Beard, p: &Paints) {
    let centre = v(0.0, 0.0, -0.02);
    match style {
        Beard::None => {}
        Beard::Stubble => {
            let mut s = lump(v(0.069, 0.054, 0.073), v(0.0, 0.103, -0.02), 1.0);
            clamp_height(&mut s, |q| (-1.0, 0.15 - 0.045 * frontness(q, centre)));
            o.add(p.stubble, &s);
        }
        Beard::Short | Beard::Full => {
            let (radii, middle) = if style == Beard::Full {
                (v(0.078, 0.085, 0.082), v(0.0, 0.085, -0.03))
            } else {
                (v(0.071, 0.058, 0.076), v(0.0, 0.098, -0.022))
            };
            let mut b = lump(radii, middle, p.hair.tile());
            clamp_height(&mut b, |q| (-1.0, 0.16 - 0.055 * frontness(q, centre)));
            o.add(p.hair, &b);
            o.add(
                p.hair,
                &lump(v(0.032, 0.009, 0.013), v(0.0, 0.121, -0.095), 1.0),
            );
        }
    }
}

fn sleeve_paint(look: &Look, p: &Paints) -> Paint {
    if look.tier.gambeson() {
        p.gambeson
    } else {
        p.shirt
    }
}

fn upper_arm(look: &Look, p: &Paints, side: Side) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    let r = 0.06 + g * 0.3;
    o.add(
        cloth,
        &lump(
            v(r + 0.01, 0.068, r + 0.008),
            v(0.0, -0.005, 0.0),
            cloth.tile(),
        ),
    );
    o.add(
        cloth,
        &limb(
            &[v(0.0, 0.0, 0.0), v(0.0, -0.15, 0.003), v(0.0, -0.3, 0.0)],
            r,
            0.047,
            cloth.tile(),
        ),
    );
    if look.tier.armoured() {
        dress::pauldron(&mut o, side, r);
    }
    o
}

fn forearm(look: &Look, p: &Paints, side: Side) -> Outfit {
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    o.add(
        cloth,
        &lump(v(0.049, 0.05, 0.049), v(0.0, 0.0, 0.0), cloth.tile()),
    );
    if look.tier.gambeson() {
        o.add(
            cloth,
            &limb(
                &[v(0.0, 0.0, 0.0), v(0.0, -0.21, -0.005)],
                0.047,
                0.04,
                cloth.tile(),
            ),
        );
    } else {
        // Rolled-up sleeves: a fat roll of linen and a bare forearm.
        o.add(
            cloth,
            &band(-0.06, 0.02, [0.052, 0.052], 0.0, 0.012, cloth.tile()),
        );
        o.add(
            p.skin,
            &limb(
                &[v(0.0, 0.0, 0.0), v(0.0, -0.23, -0.005)],
                0.042,
                0.032,
                p.skin.tile(),
            ),
        );
    }
    let hand = if look.tier.gloves() {
        let leather = Paint::Plain(Mat::Leather);
        // A flared gauntlet cuff over the sleeve.
        o.add(
            leather,
            &loft(
                &rings(
                    &[
                        [-0.24, 0.0, 0.0, -0.005],
                        [-0.24, 0.036, 0.034, -0.005],
                        [-0.17, 0.05, 0.048, -0.004],
                        [-0.17, 0.0, 0.0, -0.004],
                    ],
                    1.0,
                    0.0,
                ),
                16,
                leather.tile(),
            ),
        );
        leather
    } else {
        p.skin
    };
    let s = side.sign();
    o.add(
        hand,
        &lump(v(0.026, 0.052, 0.034), v(0.0, -0.29, -0.008), hand.tile()),
    );
    o.add(
        hand,
        &lump(
            v(0.012, 0.026, 0.012),
            v(-s * 0.018, -0.27, -0.035),
            hand.tile(),
        ),
    );
    if look.tier.armoured() {
        dress::vambrace(&mut o);
    }
    if look.lantern && side == Side::Left {
        dress::lantern(&mut o);
    }
    o
}

fn thigh(look: &Look, p: &Paints) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    o.add(
        p.hose,
        &limb(
            &[v(0.0, 0.07, 0.0), v(0.0, -0.2, -0.006), v(0.0, -0.41, 0.0)],
            0.088 + g * 0.5,
            0.06,
            p.hose.tile(),
        ),
    );
    o
}

fn shin(look: &Look, p: &Paints) -> Outfit {
    let mut o = Outfit::default();
    o.add(
        p.hose,
        &lump(v(0.058, 0.06, 0.058), v(0.0, 0.0, 0.0), p.hose.tile()),
    );
    o.add(
        p.hose,
        &limb(
            &[v(0.0, 0.0, 0.0), v(0.0, -0.2, 0.008), v(0.0, -0.41, 0.0)],
            0.056,
            0.042,
            p.hose.tile(),
        ),
    );
    dress::footwear(&mut o, look);
    o
}

#[cfg(test)]
mod tests;
