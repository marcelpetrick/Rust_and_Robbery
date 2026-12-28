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
pub mod weapon;

pub use head::beard;

use super::dress;
use super::paint::Paint;
use super::pose::fight::{Weapon, weapon_of};
use super::shape::{
    Bump, Outfit, Oval, Ring, Tile, band, blob, bumped, cut_away, drape, loft, oval_at, pleat,
    quilt, repeats_round, rings, sculpt, smoothstep, wrap,
};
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
/// Sides around thighs and knees, mostly under the skirt.
const LEG_SIDES: u32 = 8;
/// Sides around a quilted sleeve: five padded channels.
const SLEEVE_SIDES: u32 = 10;
/// Columns around the trunk: twelve quilted channels on a gambeson.
pub const TORSO_COLS: u32 = 24;
/// Columns around a vest or surcoat over the trunk, and around the
/// gambeson under a surcoat (only its shoulders show).
const COAT_COLS: u32 = 12;
/// Columns around a gambeson under a surcoat.
const UNDER_COLS: u32 = 16;
/// Sides around skirts: twelve channels, six folds.
const SKIRT_SIDES: u32 = 24;
/// How far a gambeson's padded channels stand out between the seams.
pub const QUILT: f32 = 0.005;
/// Height of the waist (the belt) above the chest frame, which is the
/// waist joint.
pub const BELT_Y: f32 = 0.0;
/// Half width of the waist under the belt, for a slim body.
pub const WAIST_X: f32 = 0.158;
/// Half depth of the waist under the belt, for a slim body.
pub const WAIST_Z: f32 = 0.118;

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
    /// Helmet, plates, hilt and lantern, rusted to the look's grade.
    pub iron: Paint,
    /// Mail, rusted to the look's grade.
    pub mail: Paint,
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// The paints of a look.
pub fn paints(look: &Look) -> Paints {
    Paints {
        skin: Paint::dyed(Mat::Wax, look.skin),
        hair: Paint::dyed(Mat::Felt, look.hair),
        stubble: Paint::dyed(Mat::Wax, mix(look.skin, look.hair, 0.4)),
        hose: Paint::dyed(Mat::Wool, look.hose),
        gambeson: Paint::dyed(Mat::Quilt, look.gambeson),
        tunic: Paint::dyed(Mat::Wool, look.tunic),
        shirt: Paint::dyed(Mat::Cloth, LINEN),
        lips: Paint::dyed(Mat::Wax, mix(look.skin, LIP_TINT, 0.25)),
        brows: Paint::dyed(Mat::Felt, mix(look.hair, look.skin, 0.15)),
        iron: Paint::Iron(look.wear),
        mail: Paint::Mail(look.wear),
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
pub fn limb(path: &[Vec3], r0: f32, r1: f32, tile: impl Into<Tile>) -> MeshData {
    strand(path, |t| r0 + (r1 - r0) * t, 12, tile)
}

/// A capped tube of `sides` sides along `path` whose radius is
/// `radius(t)` (`t` from 0 at the start to 1 at the end), its texture
/// repeating about every `tile` metres. Straps, brows, a moustache.
pub fn strand(
    path: &[Vec3],
    radius: impl Fn(f32) -> f32,
    sides: u32,
    tile: impl Into<Tile>,
) -> MeshData {
    let tile = tile.into();
    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let widest = (0..=8).map(|k| radius(k as f32 / 8.0)).fold(0.0, f32::max);
    let around = repeats_round(TAU * widest, tile);
    tiled(
        geom::tube(path, radius, sides, true),
        around,
        length / tile.size,
    )
}

/// An ellipsoid with its texture repeating about every `tile` metres.
pub fn lump(radii: Vec3, centre: Vec3, tile: impl Into<Tile>) -> MeshData {
    let tile = tile.into();
    let around = repeats_round(TAU * radii.x.max(radii.z), tile);
    tiled(blob(radii, centre), around, PI * radii.y / tile.size)
}

/// A lathe of `profile` (`(radius, height)` pairs) moved by `offset`,
/// its texture repeating about every `tile` metres.
pub fn turned(profile: &[(f32, f32)], offset: Vec3, tile: impl Into<Tile>) -> MeshData {
    turned_fine(profile, offset, tile, 16)
}

/// [`turned`] with `segments` steps around, for wide round parts.
pub fn turned_fine(
    profile: &[(f32, f32)],
    offset: Vec3,
    tile: impl Into<Tile>,
    segments: u32,
) -> MeshData {
    let tile = tile.into();
    let points: Vec<bevy::math::Vec2> = profile
        .iter()
        .map(|&(r, y)| bevy::math::Vec2::new(r, y))
        .collect();
    let widest = profile.iter().map(|p| p.0).fold(0.0, f32::max);
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let around = repeats_round(TAU * widest, tile);
    let data = tiled(geom::lathe(&points, segments), around, length / tile.size);
    geom::transformed(&data, Mat4::from_translation(offset))
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The meshes of one segment of a guard, in the frame of its joint (or
/// limb pivot), scaled to the guard's height, with the weapon of his
/// look.
pub fn segment(look: &Look, seg: Segment) -> Outfit {
    segment_armed(look, seg, weapon_of(look))
}

/// [`segment`] for a guard who carries `weapon`: it decides what holds
/// the weapon on his belt and closes his right hand round it.
pub fn segment_armed(look: &Look, seg: Segment, weapon: Weapon) -> Outfit {
    let p = paints(look);
    let outfit = match seg {
        Segment::Hips => hips(look, &p, weapon),
        Segment::Chest => chest(look, &p),
        Segment::Head => head::head(look, &p),
        Segment::UpperArm(side) => upper_arm(look, &p, side),
        Segment::Forearm(side) => forearm(look, &p, side, weapon),
        Segment::Thigh(side) => thigh(look, &p, side),
        Segment::Shin(side) => shin(look, &p, side),
    };
    outfit.moved(Mat4::from_scale(Vec3::splat(scale(look))))
}

/// Half width and half depth of the belt (outside the garments).
pub fn belt_size(look: &Look) -> (f32, f32) {
    let g = look.girth;
    let cover = if look.tier.armoured() { 0.028 } else { 0.014 };
    (WAIST_X + g + cover, WAIST_Z + g * 0.6 + cover)
}

/// A plain belt between `low` and `high` with the given half width, half
/// depth and centre shift: square edges and few triangles.
pub fn belt(low: f32, high: f32, half: [f32; 2], dz: f32, tile: impl Into<Tile>) -> MeshData {
    let [x, z] = half;
    let ring = |y, open: bool| Ring {
        y,
        x: if open { x } else { 0.0 },
        z: if open { z } else { 0.0 },
        dz,
    };
    loft(
        &[
            ring(low, false),
            ring(low, true),
            ring(high, true),
            ring(high, false),
        ],
        16,
        tile,
    )
}

/// Pleats of a skirt: soft folds that grow from nothing at the belt
/// (`top`) to `deep` at the hem (`hem`), as a share of the radius.
fn skirt_folds(data: &mut MeshData, top: f32, hem: f32, deep: f32) {
    pleat(data, 6.0, 0.6, |q| deep * smoothstep(top, hem, q.y));
}

fn hips(look: &Look, p: &Paints, weapon: Weapon) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let pelvis = rings(
        &[
            [0.8, 0.0, 0.0, 0.0],
            [0.8, 0.12 + g * 0.5, 0.09, 0.0],
            [0.86, 0.15 + g * 0.7, 0.105 + g * 0.4, 0.0],
            [0.99, 0.142 + g, 0.104 + g * 0.6, -g * 0.3],
            [0.99, 0.0, 0.0, -g * 0.3],
        ],
        1.0,
        0.0,
    );
    o.add(p.hose, &loft(&pelvis, LIMB_SIDES, p.hose.tile()));
    // The belt pinches the cloth at the waist; below it the skirt flares
    // over the seat and out to the hem.
    let top = |grow: f32| Ring {
        y: 1.0,
        x: WAIST_X + g + grow,
        z: WAIST_Z + g * 0.6 + grow,
        dz: -g * 0.3,
    };
    let seat = |grow: f32| Ring {
        y: 0.9,
        x: 0.19 + g + grow,
        z: 0.145 + g * 0.6 + grow,
        dz: 0.008 - g * 0.25,
    };
    let hem = |y: f32, grow: f32| Ring {
        y,
        x: 0.225 + g + grow,
        z: 0.175 + g * 0.6 + grow,
        dz: -g * 0.2,
    };
    let hem_y = 0.74;
    if look.tier.armoured() {
        // The mail hides the gambeson skirt, the surcoat most of the mail.
        o.add(
            Paint::Mail(look.wear),
            &drape(
                &[top(0.006), hem(0.68, 0.01)],
                0.01,
                12,
                Paint::Mail(look.wear).tile(),
            ),
        );
        let mut coat = drape(
            &[top(0.014), hem(0.72, 0.03)],
            0.01,
            SKIRT_SIDES,
            p.tunic.tile(),
        );
        skirt_folds(&mut coat, 0.95, 0.72, 0.07);
        o.add(p.tunic, &coat);
    } else if look.tier.gambeson() {
        let mut skirt = drape(
            &[top(0.0), seat(0.0), hem(hem_y, 0.0)],
            0.012,
            SKIRT_SIDES,
            p.gambeson.tile(),
        );
        quilt(&mut skirt, SKIRT_SIDES, |q| {
            QUILT * smoothstep(0.98, 0.94, q.y)
        });
        skirt_folds(&mut skirt, 0.95, hem_y, 0.06);
        o.add(p.gambeson, &skirt);
    } else {
        let mut tails = drape(
            &[top(0.0), seat(-0.012), hem(0.83, -0.025)],
            0.01,
            SKIRT_SIDES,
            p.shirt.tile(),
        );
        skirt_folds(&mut tails, 0.95, 0.83, 0.05);
        o.add(p.shirt, &tails);
    }
    let (bx, bz) = belt_size(look);
    let leather = Paint::Plain(Mat::Leather);
    o.add(
        leather,
        &belt(0.955, 1.005, [bx, bz], -g * 0.3, leather.tile()),
    );
    dress::belt_kit(&mut o, look, weapon, bx, bz - g * 0.3);
    o
}

/// Rings of the trunk from the waist (y = 0, the belt) to the neck, for a
/// slim body: `[y, half width, front, back, flatness of the front]`.
/// The waist is pinched by the belt; above it the cloth puffs out, the
/// ribs widen into the chest, the shoulders slope to the neck.
const TRUNK: [[f32; 5]; 13] = [
    [0.0, WAIST_X, -WAIST_Z, WAIST_Z, 2.0],
    [0.05, 0.168, -0.124, 0.12, 2.2],
    [0.11, 0.17, -0.129, 0.118, 2.3],
    [0.2, 0.175, -0.131, 0.119, 2.4],
    [0.29, 0.187, -0.137, 0.125, 2.5],
    [0.35, 0.193, -0.136, 0.13, 2.5],
    [0.395, 0.193, -0.129, 0.129, 2.5],
    [0.425, 0.184, -0.116, 0.12, 2.4],
    [0.455, 0.158, -0.1, 0.104, 2.2],
    [0.48, 0.124, -0.083, 0.086, 2.0],
    [0.505, 0.088, -0.071, 0.073, 2.0],
    [0.525, 0.066, -0.062, 0.064, 2.0],
    [0.535, 0.0, 0.0, 0.0, 2.0],
];

/// How much girth widens each ring of [`TRUNK`]: `[width, belly,
/// back]`. A broad guard is broad in the belly and the shoulders, not
/// in the neck.
const TRUNK_GIRTH: [[f32; 3]; 13] = [
    [1.0, 0.9, 0.3],
    [1.0, 1.0, 0.3],
    [1.0, 1.1, 0.3],
    [0.95, 0.9, 0.3],
    [0.8, 0.5, 0.3],
    [0.75, 0.3, 0.25],
    [0.7, 0.2, 0.2],
    [0.65, 0.1, 0.1],
    [0.5, 0.0, 0.05],
    [0.3, 0.0, 0.0],
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0],
];

/// The chest and back pressed into the trunk: chest muscles forward,
/// shoulder blades back, the groove of the spine and the hollow of the
/// lower back.
pub const TRUNK_SHAPE: [Bump; 4] = [
    Bump::new(
        [0.075, 0.33, -0.135],
        [0.06, 0.05, 0.04],
        [0.0, 0.0, -0.012],
        true,
    ),
    Bump::new(
        [0.085, 0.37, 0.125],
        [0.055, 0.07, 0.04],
        [0.0, 0.0, 0.01],
        true,
    ),
    Bump::new(
        [0.0, 0.3, 0.13],
        [0.018, 0.16, 0.03],
        [0.0, 0.0, -0.006],
        false,
    ),
    Bump::new(
        [0.0, 0.1, 0.12],
        [0.06, 0.06, 0.04],
        [0.0, 0.0, -0.006],
        false,
    ),
];

/// The rings of the trunk for a girth.
pub fn trunk(g: f32) -> Vec<Oval> {
    TRUNK
        .iter()
        .zip(TRUNK_GIRTH)
        .map(|(&[y, x, front, back, flat], [gx, gf, gb])| {
            let x = if x > 0.0 { x + g * gx } else { 0.0 };
            Oval::at([y, x, front - g * gf, back + g * gb, flat])
        })
        .collect()
}

/// A point of the trunk surface at `angle` around (x = cos, z = sin, as
/// for [`wrap`]) and height `y`, grown outwards by `grow`. Every layer
/// (gambeson, shirt, vest, surcoat) comes from here, so layers stay
/// parallel over the chest and the shoulder blades.
pub fn trunk_point(trunk: &[Oval], angle: f32, y: f32, grow: f32) -> Vec3 {
    bumped(oval_at(trunk, y).point(angle, grow), &TRUNK_SHAPE)
}

/// The trunk from the waist up to `top` (closed there), grown by `grow`,
/// with `cols` columns around. Closed at the bottom too, under the belt.
pub fn trunk_shell(g: f32, grow: f32, top: f32, cols: u32, tile: impl Into<Tile>) -> MeshData {
    let t = trunk(g);
    let last = t[t.len() - 1].y;
    let mut heights = vec![-1.0];
    heights.extend(t.iter().map(|o| o.y).filter(|&y| y < top));
    // Below the neck the shell is cut off flat and closed; up to the neck
    // the last ring is a pole already.
    if top < last {
        heights.extend([top, 2.0]);
    }
    wrap(&heights, cols, tile, |a, y| {
        if y < 0.0 {
            Vec3::new(0.0, BELT_Y - 0.005, -g * 0.3)
        } else if y > 1.0 {
            Vec3::new(0.0, top + grow, 0.0)
        } else {
            trunk_point(&t, a, y, grow)
        }
    })
}

/// Z of the front of the (bare, unquilted) trunk at `height`, for a girth.
pub fn front_at(g: f32, height: f32) -> f32 {
    trunk_point(&trunk(g), 1.5 * PI, height, 0.0).z
}

fn chest(look: &Look, p: &Paints) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    let cols = if look.tier.armoured() {
        UNDER_COLS
    } else {
        TORSO_COLS
    };
    let mut body = trunk_shell(g, 0.0, 1.0, cols, cloth.tile());
    if look.tier.gambeson() && !look.tier.armoured() {
        // Padded channels from the belt to the shoulders.
        quilt(&mut body, TORSO_COLS, |q| {
            QUILT * smoothstep(0.0, 0.04, q.y) * smoothstep(0.48, 0.43, q.y)
        });
    }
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
            &trunk_shell(g, 0.022, 0.44, COAT_COLS, p.tunic.tile()),
        );
    } else if look.tier.gambeson() {
        // Leather toggles down the front, sitting on the padding.
        for row in 0..4 {
            let height = 0.08 + 0.1 * row as f32;
            let surface = front_at(g, height) - 0.004;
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
            &trunk_shell(g, 0.012, 0.45, COAT_COLS, p.tunic.tile()),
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
            [-0.335, 0.043, 0.042, -0.001],
            [-0.2, 0.047 + k * 0.7, 0.047 + k * 0.6, -0.005],
            [-0.11, 0.051 + k, 0.05 + k, -0.006],
            [-0.02, 0.057 + k, 0.054 + k, -0.001],
            [0.03, 0.05 + k * 0.8, 0.048 + k * 0.8, 0.002],
            [0.05, 0.028 + k * 0.4, 0.03 + k * 0.4, 0.002],
            [0.056, 0.0, 0.0, 0.002],
        ],
        1.0,
        0.0,
    )
}

/// The muscles of an upper arm on the `side` given: the deltoid rounds
/// the shoulder outwards, the biceps swells in front, the triceps behind.
pub fn arm_shape(side: Side) -> [Bump; 3] {
    let s = side.sign();
    [
        Bump::new(
            [s * 0.03, -0.04, 0.0],
            [0.03, 0.06, 0.05],
            [s * 0.008, 0.0, 0.0],
            false,
        ),
        Bump::new(
            [0.0, -0.16, -0.035],
            [0.04, 0.06, 0.03],
            [0.0, 0.0, -0.006],
            false,
        ),
        Bump::new(
            [0.0, -0.13, 0.04],
            [0.04, 0.07, 0.03],
            [0.0, 0.0, 0.005],
            false,
        ),
    ]
}

fn upper_arm(look: &Look, p: &Paints, side: Side) -> Outfit {
    let g = look.girth;
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    let padded = look.tier.gambeson();
    let padding = if padded { 0.006 } else { 0.0 };
    let k = g * 0.3 + padding;
    let sides = if padded { SLEEVE_SIDES } else { LIMB_SIDES };
    let mut sleeve = loft(&upper_arm_rings(k), sides, cloth.tile());
    let shape = arm_shape(side);
    sculpt(&mut sleeve, |q| bumped(q, &shape));
    if padded {
        quilt(&mut sleeve, sides, |q| {
            QUILT * 0.8 * smoothstep(-0.33, -0.29, q.y) * smoothstep(0.04, 0.0, q.y)
        });
    }
    o.add(cloth, &sleeve);
    if look.tier.armoured() {
        dress::pauldron(&mut o, look, side, 0.058 + k);
    }
    o
}

/// Rings of a gambeson sleeve from the elbow (y = 0) down into a glove,
/// with the cloth bunched in two soft rolls below the elbow.
fn sleeve_rings() -> Vec<Ring> {
    rings(
        &[
            [-0.215, 0.0, 0.0, -0.004],
            [-0.215, 0.038, 0.034, -0.004],
            [-0.12, 0.045, 0.04, -0.002],
            [-0.07, 0.05, 0.046, 0.0],
            [-0.045, 0.046, 0.043, 0.001],
            [-0.015, 0.052, 0.049, 0.003],
            [0.03, 0.043, 0.042, 0.005],
            [0.05, 0.0, 0.0, 0.004],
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
            [-0.24, 0.029, 0.024, -0.005],
            [-0.215, 0.028, 0.024, -0.005],
            [-0.15, 0.035, 0.029, -0.003],
            [-0.07, 0.043, 0.037, 0.0],
            [0.0, 0.038, 0.036, 0.0],
            [0.0, 0.0, 0.0, 0.0],
        ],
        1.0,
        0.0,
    )
}

/// Where the fingers bend from the palm, below the elbow.
pub const KNUCKLES: f32 = -0.325;
/// Height of the wrist below the elbow.
pub const WRIST: f32 = -0.235;

/// Rings of a palm from the wrist to the knuckles at `knuckles`: thin
/// from palm to back, broad across, the heel of the hand rounding the
/// wrist.
fn palm_rings(knuckles: f32) -> Vec<Ring> {
    let mid = f32::midpoint(knuckles, WRIST);
    rings(
        &[
            [knuckles - 0.012, 0.0, 0.0, -0.004],
            [knuckles - 0.012, 0.012, 0.03, -0.004],
            [knuckles, 0.017, 0.042, -0.006],
            [mid - 0.01, 0.02, 0.044, -0.006],
            [mid + 0.02, 0.021, 0.038, -0.005],
            [WRIST, 0.019, 0.03, -0.004],
            [WRIST + 0.008, 0.0, 0.0, -0.004],
        ],
        1.0,
        0.0,
    )
}

/// Rings of the four fingers held together, from the knuckles at
/// `knuckles` down to the tips `length` below (before they curl).
fn finger_rings(knuckles: f32, length: f32) -> Vec<Ring> {
    rings(
        &[
            [knuckles - length, 0.0, 0.0, -0.006],
            [knuckles - length + 0.002, 0.009, 0.024, -0.006],
            [knuckles - length * 0.82, 0.012, 0.032, -0.006],
            [knuckles - length * 0.4, 0.014, 0.038, -0.006],
            [knuckles, 0.015, 0.04, -0.006],
            [knuckles + 0.01, 0.0, 0.0, -0.006],
        ],
        1.0,
        0.0,
    )
}

/// Where the knuckles are, how long the fingers and how far they curl in
/// towards the palm (radians from the knuckles to the tips): relaxed
/// fingers curl a little; a hand holding a lantern's ring is shorter in
/// the palm and closes into a fist above the lantern's roof.
pub fn finger_curl(grip: bool) -> (f32, f32, f32) {
    if grip {
        (-0.3, 0.07, 2.6)
    } else {
        (KNUCKLES, 0.095, 0.75)
    }
}

/// A hand on the `side` forearm, in the elbow frame: the palm turned to
/// the body, the four fingers together and curled in from the knuckles,
/// the thumb apart in front of the palm. A `grip` closes the fingers.
pub fn hand(o: &mut Outfit, paint: Paint, side: Side, grip: bool) {
    let s = side.sign();
    let (knuckles, length, curl) = finger_curl(grip);
    o.add(paint, &loft(&palm_rings(knuckles), 6, paint.tile()));
    let mut fingers = loft(&finger_rings(knuckles, length), 6, paint.tile());
    // The fingers bend round a centre on the palm side (towards the body,
    // -s along X) so that the tips turn `curl` radians: the palm side
    // bends tighter than the back, and nothing folds over.
    let bend = length / curl;
    let towards = -s;
    sculpt(&mut fingers, |q| {
        let d = knuckles - q.y;
        if d <= 0.0 {
            return q;
        }
        let (sin, cos) = (d / bend).sin_cos();
        let rho = bend - towards * q.x;
        Vec3::new(towards * (bend - rho * cos), knuckles - rho * sin, q.z)
    });
    o.add(paint, &fingers);
    let thumb = geom::bezier(
        v(-s * 0.008, WRIST - 0.018, -0.03),
        v(-s * 0.016, -0.285, -0.05),
        v(-s * 0.014, -0.315, -0.048),
        3,
    );
    o.add(
        paint,
        &strand(&thumb, |t| 0.0115 - 0.0035 * t, 6, paint.tile()),
    );
}

fn forearm(look: &Look, p: &Paints, side: Side, weapon: Weapon) -> Outfit {
    let mut o = Outfit::default();
    let cloth = sleeve_paint(look, p);
    if look.tier.gambeson() {
        let mut sleeve = loft(&sleeve_rings(), SLEEVE_SIDES, cloth.tile());
        quilt(&mut sleeve, SLEEVE_SIDES, |q| {
            QUILT * 0.7 * smoothstep(-0.21, -0.18, q.y) * smoothstep(0.04, 0.0, q.y)
        });
        o.add(cloth, &sleeve);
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
                        [WRIST - 0.008, 0.0, 0.0, -0.005],
                        [WRIST - 0.008, 0.026, 0.034, -0.005],
                        [-0.2, 0.045, 0.043, -0.004],
                        [-0.165, 0.052, 0.05, -0.004],
                        [-0.165, 0.0, 0.0, -0.004],
                    ],
                    1.0,
                    0.0,
                ),
                8,
                leather.tile(),
            ),
        );
        leather
    } else {
        p.skin
    };
    let lantern = look.lantern && side == Side::Left;
    let sword_hand = weapon != Weapon::Unarmed && side == Side::Right;
    hand(&mut o, skin, side, lantern || sword_hand);
    if look.tier.armoured() {
        dress::vambrace(&mut o, look);
    }
    if lantern {
        dress::lantern(&mut o, look);
    }
    o
}

fn thigh(look: &Look, p: &Paints, side: Side) -> Outfit {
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
    o.add(p.hose, &loft(&thigh, LEG_SIDES, p.hose.tile()));
    if look.peg == Some(side) {
        dress::peg_strap(&mut o);
    }
    o
}

fn shin(look: &Look, p: &Paints, side: Side) -> Outfit {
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
    o.add(p.hose, &loft(&knee, LEG_SIDES, p.hose.tile()));
    if look.peg == Some(side) {
        dress::peg_leg(&mut o, look);
    } else {
        dress::footwear(&mut o, look);
    }
    o
}

#[cfg(test)]
mod tests;
