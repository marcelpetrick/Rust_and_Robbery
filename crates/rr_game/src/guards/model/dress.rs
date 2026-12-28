// SPDX-License-Identifier: GPL-3.0-or-later
//! What guards wear over the body and carry: helmets, hoods, the kit on
//! the belt (buckle, pouch, sword or club), plates, boots and the lantern.
//!
//! Sizes and frames are those of [`super::body`]: a 1.8 m body, each part
//! in the frame of the segment that carries it.

use super::body::head::{cowl, head_point};
use super::body::{Paints, strand, turned_fine};
use super::paint::Paint;
use super::pose::fight::Weapon;
use super::shape::{
    Outfit, Ring, Tile, clamp_height, cut_away, drape, frontness, loft, pebble, rings, smoothstep,
    wrap,
};
use super::{Helmet, Look, Side};
use crate::models::geom;
use crate::textures::Mat;
use bevy::math::{Mat4, Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Where the lantern's light sits in the frame of the left forearm, on a
/// 1.8 m body.
pub const LANTERN_LIGHT: Vec3 = Vec3::new(0.0, -0.44, -0.01);
/// Height of the sole below the knee.
pub const SOLE: f32 = -0.49;
/// Steps around helmets.
const HELMET_SIDES: u32 = 20;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The guard's iron, rusted to his grade (WISH-088).
pub fn iron(look: &Look) -> Paint {
    Paint::Iron(look.wear)
}

/// Buckle and pommel: brass for the armoured, else his iron.
pub fn fitting(look: &Look) -> Paint {
    if look.tier.armoured() {
        Paint::Plain(Mat::Brass)
    } else {
        iron(look)
    }
}

/// The mouth of the scabbard (or of the practice sword's frog) on the
/// left hip, and the way the blade goes down into it, on a 1.8 m body.
pub fn scabbard_line(look: &Look) -> (Vec3, Vec3) {
    let bx = super::body::belt_size(look).0;
    let mouth = v(-bx - 0.02, 0.97, -0.05);
    (mouth, (v(-bx - 0.07, 0.22, 0.24) - mouth).normalize())
}

/// Where the cudgel's thong holds its butt on the right hip, and the way
/// it hangs, on a 1.8 m body.
pub fn thong_line(look: &Look) -> (Vec3, Vec3) {
    let bx = super::body::belt_size(look).0;
    (v(bx + 0.02, 0.97, 0.03), v(0.03, -0.47, 0.04).normalize())
}

/// Buckle, pouch and what holds the weapon on a belt of half width `bx`
/// whose front is at `-front`. The weapon itself hangs there as a part
/// of its own (see [`super::body::weapon`]).
pub fn belt_kit(o: &mut Outfit, look: &Look, weapon: Weapon, bx: f32, front: f32) {
    let fitting = fitting(look);
    o.add_fitted(
        fitting,
        &pebble(v(0.028, 0.024, 0.006), v(0.0, 0.98, -front - 0.004), 3, 6),
    );
    // A leather pouch with a darker flap on the right hip.
    let leather = Paint::Plain(Mat::Leather);
    let dark = Paint::Plain(Mat::LeatherDark);
    let pouch = v(bx * 0.72, 0.9, -front * 0.72);
    o.add(leather, &pebble(v(0.05, 0.06, 0.024), pouch, 4, 6));
    o.add(
        dark,
        &pebble(v(0.054, 0.026, 0.027), pouch + v(0.0, 0.04, -0.002), 3, 6),
    );
    match weapon {
        Weapon::Unarmed => {}
        Weapon::Sword => scabbard(o, look),
        Weapon::PracticeSword => frog(o, look),
        Weapon::Club => thong(o, look),
    }
}

/// An empty leather scabbard on the left hip, as long as the blade of the
/// sword that goes in it (built in true metres, so it does not grow with
/// the body).
fn scabbard(o: &mut Outfit, look: &Look) {
    let dark = Paint::Plain(Mat::LeatherDark);
    let (mouth, dir) = scabbard_line(look);
    let blade = super::body::weapon::grip_to_tip(Weapon::Sword) - super::body::weapon::GUARD_AT;
    let tip = mouth + dir * (blade / super::scale(look) + 0.015);
    o.add(
        dark,
        &strand(&[mouth, tip], |t| 0.022 - 0.006 * t, 8, dark.tile()),
    );
}

/// A short leather frog on the left hip that the practice sword hangs
/// through.
fn frog(o: &mut Outfit, look: &Look) {
    let dark = Paint::Plain(Mat::LeatherDark);
    let (mouth, dir) = scabbard_line(look);
    o.add(
        dark,
        &strand(
            &[mouth - dir * 0.01, mouth + dir * 0.07],
            |_| 0.03,
            8,
            dark.tile(),
        ),
    );
}

/// A leather thong at the right hip that holds the cudgel's butt.
fn thong(o: &mut Outfit, look: &Look) {
    let dark = Paint::Plain(Mat::LeatherDark);
    let (top, dir) = thong_line(look);
    o.add(
        dark,
        &strand(&[top - dir * 0.03, top + dir * 0.03], |_| 0.021, 8, 1.0),
    );
}

/// Hat, helmet, hood or nothing, by the look.
pub fn headgear(o: &mut Outfit, look: &Look, p: &Paints) {
    if look.hood {
        hood(o, look, p);
    }
    // Over a hood a helmet sits a little larger.
    let grow = if look.hood { 1.1 } else { 1.0 };
    let at = v(0.0, 0.0, 0.012);
    let size = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> {
        profile.iter().map(|&(r, y)| (r * grow, y)).collect()
    };
    match look.helmet {
        Helmet::None => {}
        Helmet::Cap => o.add(p.tunic, &cap(p.tunic.tile())),
        Helmet::Kettle => {
            // A round crown and a wide brim with a rolled edge.
            let kettle = [
                (0.118, 0.212),
                (0.165, 0.197),
                (0.2, 0.188),
                (0.209, 0.192),
                (0.204, 0.198),
                (0.165, 0.207),
                (0.124, 0.222),
                (0.118, 0.255),
                (0.1, 0.29),
                (0.06, 0.32),
                (0.0, 0.333),
            ];
            o.add(
                iron(look),
                &turned_fine(&size(&kettle), at, iron(look).tile(), HELMET_SIDES),
            );
        }
        Helmet::Bascinet => {
            let skull = [
                (0.108, 0.1),
                (0.113, 0.15),
                (0.114, 0.19),
                (0.109, 0.235),
                (0.092, 0.28),
                (0.062, 0.316),
                (0.028, 0.342),
                (0.0, 0.352),
            ];
            let mut b = turned_fine(&skull, at, iron(look).tile(), HELMET_SIDES);
            // Open the face from the brow down.
            clamp_height(&mut b, |q| {
                let f = frontness(q, at);
                (0.1 + 0.112 * f * f, 1.0)
            });
            o.add(iron(look), &b);
            // A mail curtain over neck and shoulders, cut under the chin.
            let mut mail = drape(
                &[
                    Ring {
                        y: 0.15,
                        x: 0.107,
                        z: 0.113,
                        dz: 0.012,
                    },
                    Ring {
                        y: -0.08,
                        x: 0.2 + look.girth,
                        z: 0.17,
                        dz: 0.012,
                    },
                ],
                0.008,
                16,
                Paint::Mail(look.wear).tile(),
            );
            // In front the curtain drops under the chin.
            clamp_height(&mut mail, |q| {
                (-1.0, 0.158 - 0.1 * smoothstep(0.45, 0.75, frontness(q, at)))
            });
            o.add(Paint::Mail(look.wear), &mail);
        }
    }
}

/// A soft wool cap fitted to the skull, with a rolled brim.
pub fn cap(tile: impl Into<Tile>) -> crate::level::mesh::MeshData {
    let heights = [
        0.172, 0.168, 0.176, 0.19, 0.21, 0.232, 0.255, 0.275, 0.29, 0.298, 0.3,
    ];
    wrap(&heights, 16, tile, |a, y| {
        // The first ring is the inside of the roll, close to the hair.
        if y > 0.17 && y < 0.174 {
            return head_point(a, 0.168, 0.004);
        }
        let roll = 1.0 - smoothstep(0.168, 0.19, y);
        head_point(a, y, 0.011 + 0.008 * roll)
    })
}

/// A hood framing the face, with a short tail and a shoulder cape.
fn hood(o: &mut Outfit, look: &Look, p: &Paints) {
    let tile = p.tunic.tile();
    let mut c = cowl(tile);
    if look.helmet == Helmet::Kettle {
        // Under the crown of the hat nothing shows.
        cut_away(&mut c, |q| q.y > 0.225);
    }
    o.add(p.tunic, &c);
    let tail = geom::bezier(v(0.0, 0.27, 0.1), v(0.0, 0.2, 0.2), v(0.0, 0.02, 0.19), 5);
    o.add(p.tunic, &strand(&tail, |t| 0.022 - 0.014 * t, 5, tile));
    let g = look.girth;
    o.add(
        p.tunic,
        &drape(
            &[
                Ring {
                    y: 0.05,
                    x: 0.09,
                    z: 0.088,
                    dz: 0.01,
                },
                Ring {
                    y: -0.04,
                    x: 0.27 + g,
                    z: 0.15 + g * 0.5,
                    dz: 0.014,
                },
                Ring {
                    y: -0.14,
                    x: 0.31 + g,
                    z: 0.185 + g * 0.5,
                    dz: 0.016,
                },
            ],
            0.01,
            14,
            tile,
        ),
    );
}

/// An iron plate over the shoulder of an upper arm of radius `r`.
pub fn pauldron(o: &mut Outfit, look: &Look, side: Side, r: f32) {
    let mut plate = pebble(
        v(r + 0.026, 0.07, r + 0.022),
        v(side.sign() * 0.012, 0.0, 0.0),
        3,
        8,
    );
    clamp_height(&mut plate, |_| (-0.035, 1.0));
    o.add_fitted(iron(look), &plate);
}

/// An iron plate around the forearm, its edges turned.
pub fn vambrace(o: &mut Outfit, look: &Look) {
    o.add(
        iron(look),
        &loft(
            &rings(
                &[
                    [-0.17, 0.0, 0.0, -0.004],
                    [-0.17, 0.046, 0.044, -0.004],
                    [-0.06, 0.053, 0.05, -0.001],
                    [-0.04, 0.05, 0.048, -0.001],
                    [-0.04, 0.0, 0.0, -0.001],
                ],
                1.0,
                0.0,
            ),
            10,
            iron(look).tile(),
        ),
    );
}

/// A horn lantern hanging from the hand by its ring.
pub fn lantern(o: &mut Outfit, look: &Look) {
    let c = LANTERN_LIGHT;
    let base = [(0.0, -0.075), (0.07, -0.075), (0.07, -0.06), (0.0, -0.06)];
    o.add(iron(look), &turned_fine(&base, c, iron(look).tile(), 8));
    let panes = [(0.058, -0.062), (0.058, 0.062)];
    o.add(Paint::Horn, &turned_fine(&panes, c, 1.0, 8));
    let roof = [
        (0.0, 0.06),
        (0.072, 0.06),
        (0.072, 0.072),
        (0.012, 0.112),
        (0.0, 0.112),
    ];
    o.add(iron(look), &turned_fine(&roof, c, iron(look).tile(), 8));
    for k in 0..4 {
        let a = std::f32::consts::FRAC_PI_4 + FRAC_PI_2 * k as f32;
        let post = c + v(a.cos() * 0.062, 0.0, a.sin() * 0.062);
        o.add(
            iron(look),
            &strand(
                &[post - v(0.0, 0.07, 0.0), post + v(0.0, 0.066, 0.0)],
                |_| 0.006,
                3,
                iron(look).tile(),
            ),
        );
    }
    let ring = geom::bezier(
        c + v(-0.022, 0.11, 0.0),
        c + v(0.0, 0.17, 0.0),
        c + v(0.022, 0.11, 0.0),
        4,
    );
    o.add(iron(look), &strand(&ring, |_| 0.005, 3, iron(look).tile()));
}

/// Rings of a foot from the heel to the toes: `[along, half width, half
/// height, height of the middle above the sole]`.
const FOOT: [[f32; 4]; 9] = [
    [0.0, 0.0, 0.0, 0.038],
    [0.0, 0.026, 0.024, 0.038],
    [0.025, 0.038, 0.036, 0.042],
    [0.07, 0.041, 0.046, 0.05],
    [0.12, 0.044, 0.034, 0.038],
    [0.16, 0.047, 0.025, 0.029],
    [0.19, 0.044, 0.021, 0.025],
    [0.205, 0.034, 0.016, 0.021],
    [0.212, 0.0, 0.0, 0.02],
];
/// How far the heel sits behind the ankle.
const HEEL: f32 = 0.055;

/// A foot (shoe or the foot of a boot) lying on the sole, toes forward.
pub fn foot(tile: impl Into<Tile>) -> crate::level::mesh::MeshData {
    let rings: Vec<Ring> = FOOT.iter().map(|r| Ring::at(*r, 1.0)).collect();
    // The loft runs along +Y; turn it so it runs forward (-Z) and lift
    // its rings onto the sole.
    geom::transformed(
        &loft(&rings, 8, tile),
        Mat4::from_translation(v(0.0, SOLE, HEEL)) * Mat4::from_rotation_x(-FRAC_PI_2),
    )
}

/// The outline of a sole seen from below, heel at the back.
pub fn sole_outline() -> Vec<Vec2> {
    let side = [
        (0.0, 0.016),
        (0.03, 0.038),
        (0.09, 0.037),
        (0.15, 0.047),
        (0.2, 0.042),
        (0.219, 0.0),
    ];
    let mut out: Vec<Vec2> = side.iter().map(|&(a, w)| Vec2::new(w, a)).collect();
    out.extend(side.iter().rev().skip(1).map(|&(a, w)| Vec2::new(-w, a)));
    out
}

/// A leather sole `thick` metres thick under the foot.
pub fn sole(thick: f32, tile: f32) -> crate::level::mesh::MeshData {
    geom::transformed(
        &geom::extrude(&sole_outline(), thick, tile),
        Mat4::from_translation(v(0.0, SOLE + thick * 0.5, HEEL + 0.004))
            * Mat4::from_rotation_x(-FRAC_PI_2),
    )
}

/// A wooden peg below the knee (WISH-030), in the frame of a shin: a
/// leather cup round the stump, held by two straps and two buckled bands,
/// a turned oak peg with beads, and an iron ferrule whose flat tip stands
/// on the ground at [`SOLE`]. The armoured keep their knee cop.
pub fn peg_leg(o: &mut Outfit, look: &Look) {
    let leather = Paint::Plain(Mat::Leather);
    let dark = Paint::Plain(Mat::LeatherDark);
    let oak = Paint::Plain(Mat::Oak);
    let cup = [
        (0.0, -0.2),
        (0.04, -0.194),
        (0.062, -0.12),
        (0.071, -0.036),
        (0.0, -0.027),
    ];
    o.add(
        leather,
        &turned_fine(&cup, Vec3::ZERO, leather.tile(), PEG_SIDES),
    );
    o.add(dark, &strap(-0.09, 0.0685, 0.0685));
    for s in [-1.0, 1.0] {
        o.add(
            dark,
            &strand(
                &[v(s * 0.066, -0.06, 0.0), v(s * 0.064, 0.1, 0.004)],
                |_| 0.008,
                4,
                1.0,
            ),
        );
    }
    let peg = [
        (0.0, SOLE + 0.045),
        (0.0195, SOLE + 0.045),
        (0.03, SOLE + 0.155),
        (0.026, SOLE + 0.175),
        (0.036, SOLE + 0.295),
        (0.033, SOLE + 0.31),
        (0.0, SOLE + 0.34),
    ];
    o.add(
        oak,
        &turned_fine(&peg, Vec3::ZERO, oak.tile(), TURNED_SIDES),
    );
    let ferrule = [
        (0.0, SOLE),
        (0.018, SOLE),
        (0.021, SOLE + 0.05),
        (0.0, SOLE + 0.05),
    ];
    o.add(
        iron(look),
        &turned_fine(&ferrule, Vec3::ZERO, iron(look).tile(), TURNED_SIDES),
    );
    if look.tier.armoured() {
        knee_cop(o, look);
    }
}

/// Sides around the cup and the straps of a peg leg.
const PEG_SIDES: u32 = 8;
/// Sides around the turned oak and the ferrule: six, smoothly shaded.
const TURNED_SIDES: u32 = 6;

/// A flat leather strap round a leg at height `y`, `x` by `z` half
/// across, with a few sides only.
fn strap(y: f32, x: f32, z: f32) -> crate::level::mesh::MeshData {
    let dark = Paint::Plain(Mat::LeatherDark);
    loft(
        &[
            Ring {
                y: y - 0.011,
                x: 0.0,
                z: 0.0,
                dz: 0.0,
            },
            Ring {
                y: y - 0.011,
                x,
                z,
                dz: 0.0,
            },
            Ring {
                y: y + 0.011,
                x,
                z,
                dz: 0.0,
            },
            Ring {
                y: y + 0.011,
                x: 0.0,
                z: 0.0,
                dz: 0.0,
            },
        ],
        PEG_SIDES,
        dark.tile(),
    )
}

/// The leather strap round the lower thigh that holds a peg's straps, in
/// the frame of a thigh (hip at 0).
pub fn peg_strap(o: &mut Outfit) {
    o.add(
        Paint::Plain(Mat::LeatherDark),
        &strap(-0.3125, 0.068, 0.066),
    );
}

/// An iron cop over the knee, in the frame of a shin.
fn knee_cop(o: &mut Outfit, look: &Look) {
    let mut cop = pebble(v(0.052, 0.058, 0.03), v(0.0, 0.0, -0.045), 3, 8);
    clamp_height(&mut cop, |_| (-0.04, 1.0));
    o.add_fitted(iron(look), &cop);
}

/// Boots with a turned-down cuff, or shoes and cloth leg wraps, and an
/// iron knee cop for the armoured; in the frame of a shin (sole at
/// [`SOLE`]).
pub fn footwear(o: &mut Outfit, look: &Look) {
    let leather = Paint::Plain(Mat::Leather);
    let dark = Paint::Plain(Mat::LeatherDark);
    let shoe = if look.tier.boots() {
        // The shaft over the calf, flaring into a cuff at the top.
        o.add(
            leather,
            &loft(
                &rings(
                    &[
                        [-0.45, 0.0, 0.0, 0.004],
                        [-0.45, 0.036, 0.04, 0.004],
                        [-0.37, 0.04, 0.041, 0.005],
                        [-0.22, 0.055, 0.057, 0.012],
                        [-0.1, 0.062, 0.064, 0.011],
                        [-0.055, 0.067, 0.069, 0.009],
                        [-0.052, 0.06, 0.062, 0.009],
                        [-0.052, 0.0, 0.0, 0.009],
                    ],
                    1.0,
                    0.0,
                ),
                10,
                leather.tile(),
            ),
        );
        leather
    } else {
        let wraps = Paint::dyed(Mat::Cloth, super::body::WRAPS);
        o.add(
            wraps,
            &loft(
                &rings(
                    &[
                        [-0.44, 0.0, 0.0, 0.004],
                        [-0.44, 0.035, 0.038, 0.004],
                        [-0.38, 0.04, 0.041, 0.004],
                        [-0.25, 0.053, 0.055, 0.01],
                        [-0.14, 0.058, 0.06, 0.01],
                        [-0.1, 0.056, 0.058, 0.008],
                        [-0.1, 0.0, 0.0, 0.008],
                    ],
                    1.0,
                    0.0,
                ),
                10,
                wraps.tile(),
            ),
        );
        // Thongs tied round the wraps.
        for k in 0..3 {
            let y = -0.16 - 0.09 * k as f32;
            let r = 0.06 - 0.007 * k as f32;
            o.add(
                dark,
                &strand(&[v(0.0, y, 0.008), v(0.0, y - 0.012, 0.008)], |_| r, 8, 1.0),
            );
        }
        dark
    };
    o.add(shoe, &foot(shoe.tile()));
    o.add(dark, &sole(0.012, 1.0));
    if look.tier.armoured() {
        knee_cop(o, look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::model::body::paints;
    use crate::guards::model::{GERALD, MILITIA, OTTOKAR, WATCHMAN};
    use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};

    #[test]
    fn feet_lie_on_the_sole_toes_forward() {
        let f = foot(1.0);
        assert_well_formed(&f);
        assert_outward(&f);
        assert!(is_watertight(&f));
        let o = Outfit {
            pieces: vec![(Paint::Eye, f)],
        };
        let (lo, hi) = o.bounds();
        assert!(lo.y > SOLE + 0.002, "{lo}");
        assert!(lo.y < SOLE + 0.008, "{lo}");
        assert!((hi.z - HEEL).abs() < 1e-5, "{hi}");
        assert!((lo.z - (HEEL - 0.212)).abs() < 1e-5, "{lo}");
        assert!((hi.x - 0.047).abs() < 1e-4, "{hi}");
        assert!((hi.y - (SOLE + 0.096)).abs() < 3e-3, "{hi}");
        let s = sole(0.012, 1.0);
        assert_well_formed(&s);
        assert_outward(&s);
        let o = Outfit {
            pieces: vec![(Paint::Eye, s)],
        };
        let (lo, hi) = o.bounds();
        assert!((lo.y - SOLE).abs() < 1e-6, "{lo}");
        assert!((hi.y - SOLE - 0.012).abs() < 1e-6, "{hi}");
        assert!(lo.z < -0.155, "{lo}");
        assert!(hi.z > HEEL, "{hi}");
        let outline = sole_outline();
        assert_eq!(outline.len(), 11);
        assert!(geom::signed_area(&outline).abs() > 0.012);
    }

    #[test]
    fn caps_and_hoods_fit_over_the_skull() {
        let c = cap(1.0);
        assert_well_formed(&c);
        assert_outward(&c);
        let o = Outfit {
            pieces: vec![(Paint::Eye, c)],
        };
        let (lo, hi) = o.bounds();
        assert!((hi.y - 0.311).abs() < 1e-4, "{hi}");
        assert!(lo.y > 0.16, "{lo}");
        // The roll stands further out than the crown of the cap.
        let roll = head_point(std::f32::consts::FRAC_PI_8, 0.168, 0.019).x;
        assert!((hi.x - roll).abs() < 1e-5, "{hi} {roll}");
        let mut o = Outfit::default();
        headgear(&mut o, &GERALD, &paints(&GERALD));
        let mut hatted = Outfit::default();
        let kettle_hood = Look {
            hood: true,
            ..OTTOKAR
        };
        headgear(&mut hatted, &kettle_hood, &paints(&kettle_hood));
        let cloth = |o: &Outfit, look: &Look| {
            o.pieces
                .iter()
                .filter(|(paint, _)| *paint == paints(look).tunic)
                .map(|(_, d)| d.indices.len())
                .sum::<usize>()
        };
        assert!(cloth(&hatted, &kettle_hood) < cloth(&o, &GERALD));
        assert_eq!(crate::guards::model::body::head::COLS % 2, 0);
    }

    #[test]
    fn boots_wraps_and_kit_are_proper_meshes() {
        for look in [GERALD, OTTOKAR, WATCHMAN, MILITIA] {
            let mut o = Outfit::default();
            footwear(&mut o, &look);
            for weapon in [
                Weapon::Unarmed,
                Weapon::Sword,
                Weapon::PracticeSword,
                Weapon::Club,
            ] {
                belt_kit(&mut o, &look, weapon, 0.2, 0.15);
            }
            for (paint, data) in &o.pieces {
                assert_well_formed(data);
                assert_outward(data);
                assert!(!data.indices.is_empty(), "{paint:?}");
            }
        }
    }

    #[test]
    fn the_belt_holds_what_the_weapon_needs_and_never_the_weapon() {
        let look = OTTOKAR;
        let bx = 0.2;
        let kit = |weapon| {
            let mut o = Outfit::default();
            belt_kit(&mut o, &look, weapon, bx, 0.15);
            o
        };
        let s = crate::guards::model::scale(&look);
        let blade = crate::guards::model::body::weapon::grip_to_tip(Weapon::Sword)
            - crate::guards::model::body::weapon::GUARD_AT;
        for weapon in [
            Weapon::Unarmed,
            Weapon::Sword,
            Weapon::PracticeSword,
            Weapon::Club,
        ] {
            let o = kit(weapon);
            let (lo, hi) = o.bounds();
            // The weapon is a part of its own: no oak, no crossguard.
            assert!(!o.uses(Paint::Plain(Mat::OakDark)), "{weapon:?}");
            assert!(!o.uses(Paint::Plain(Mat::Oak)), "{weapon:?}");
            assert!(!o.uses(iron(&look)), "{weapon:?}");
            match weapon {
                Weapon::Unarmed => {
                    // Buckle and pouch only.
                    assert!(lo.y > 0.8 && lo.x > -bx && hi.x < bx, "{lo} {hi}");
                }
                Weapon::Sword => {
                    // A scabbard as long as the blade, down the left leg.
                    let (mouth, dir) = scabbard_line(&look);
                    let tip = mouth + dir * (blade / s + 0.015);
                    assert!((lo.y - tip.y).abs() < 0.03, "{lo} {tip}");
                    assert!(lo.x < -bx - 0.05, "{lo}");
                }
                Weapon::PracticeSword => {
                    // A short frog at the left hip.
                    assert!(lo.y > 0.8 && lo.x < -bx - 0.01, "{lo}");
                }
                Weapon::Club => {
                    // A thong at the right hip.
                    assert!(lo.y > 0.8 && hi.x > bx + 0.01, "{lo} {hi}");
                }
            }
        }
    }
}
