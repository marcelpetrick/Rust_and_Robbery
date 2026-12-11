// SPDX-License-Identifier: GPL-3.0-or-later
//! What guards wear over the body and carry: helmets, hoods, the kit on
//! the belt (buckle, pouch, sword or club), plates, boots and the lantern.
//!
//! Sizes and frames are those of [`super::body`]: a 1.8 m body, each part
//! in the frame of the segment that carries it.

use super::body::{Paints, limb, lump, turned};
use super::paint::Paint;
use super::shape::{Outfit, Ring, block, clamp_height, cut_away, frontness, loft, rings, shell};
use super::{Helmet, Look, Side};
use crate::models::geom;
use crate::textures::Mat;
use bevy::math::Vec3;

/// Where the lantern's light sits in the frame of the left forearm, on a
/// 1.8 m body.
pub const LANTERN_LIGHT: Vec3 = Vec3::new(0.0, -0.44, -0.01);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn iron() -> Paint {
    Paint::Plain(Mat::Iron)
}

/// Buckle, pouch and the sword (or a watchman's club) on a belt of half
/// width `bx` whose front is at `-front`.
pub fn belt_kit(o: &mut Outfit, look: &Look, bx: f32, front: f32) {
    let fitting = if look.tier.armoured() {
        Paint::Plain(Mat::Brass)
    } else {
        iron()
    };
    o.add(
        fitting,
        &block(
            v(0.028, 0.024, 0.006),
            0.004,
            v(0.0, 0.98, -front - 0.004),
            1.0,
        ),
    );
    // A leather pouch with a darker flap on the right hip.
    let leather = Paint::Plain(Mat::Leather);
    let dark = Paint::Plain(Mat::LeatherDark);
    let pouch = v(bx * 0.72, 0.9, -front * 0.72);
    o.add(
        leather,
        &block(v(0.052, 0.06, 0.024), 0.014, pouch, leather.tile()),
    );
    o.add(
        dark,
        &block(
            v(0.055, 0.028, 0.027),
            0.01,
            pouch + v(0.0, 0.04, -0.002),
            dark.tile(),
        ),
    );
    if look.tier.sword() {
        sword(o, bx, fitting);
    } else {
        // A cudgel hanging from a thong at the right side.
        let oak = Paint::Plain(Mat::OakDark);
        o.add(
            oak,
            &limb(
                &[v(bx + 0.02, 0.97, 0.03), v(bx + 0.05, 0.5, 0.07)],
                0.018,
                0.034,
                oak.tile(),
            ),
        );
    }
}

/// A sword in its scabbard on the left hip, hilt forward and up.
fn sword(o: &mut Outfit, bx: f32, fitting: Paint) {
    let dark = Paint::Plain(Mat::LeatherDark);
    let mouth = v(-bx - 0.02, 0.97, -0.05);
    let tip = v(-bx - 0.07, 0.22, 0.24);
    o.add(dark, &limb(&[mouth, tip], 0.022, 0.014, dark.tile()));
    o.add(iron(), &lump(v(0.017, 0.03, 0.017), tip, 1.0));
    let up = (mouth - tip).normalize();
    let pommel = mouth + up * 0.2;
    o.add(
        Paint::Plain(Mat::Leather),
        &limb(&[mouth + up * 0.02, pommel], 0.014, 0.014, 1.0),
    );
    let across = up.cross(Vec3::X).normalize();
    o.add(
        iron(),
        &limb(
            &[mouth - across * 0.09, mouth + across * 0.09],
            0.009,
            0.009,
            1.0,
        ),
    );
    o.add(fitting, &lump(Vec3::splat(0.022), pommel, 1.0));
}

/// Hat, helmet, hood or nothing, by the look.
pub fn headgear(o: &mut Outfit, look: &Look, p: &Paints) {
    if look.hood {
        hood(o, look, p);
    }
    // Over a hood a helmet sits a little larger.
    let grow = if look.hood { 1.08 } else { 1.0 };
    let at = v(0.0, 0.0, 0.012);
    let size = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> {
        profile.iter().map(|&(r, y)| (r * grow, y)).collect()
    };
    match look.helmet {
        Helmet::None => {}
        Helmet::Cap => {
            let cap = [
                (0.092, 0.17),
                (0.106, 0.176),
                (0.108, 0.19),
                (0.1, 0.2),
                (0.098, 0.22),
                (0.082, 0.265),
                (0.045, 0.29),
                (0.0, 0.296),
            ];
            o.add(p.tunic, &turned(&size(&cap), at, p.tunic.tile()));
        }
        Helmet::Kettle => {
            let kettle = [
                (0.096, 0.19),
                (0.2, 0.166),
                (0.206, 0.17),
                (0.204, 0.178),
                (0.116, 0.2),
                (0.112, 0.245),
                (0.092, 0.285),
                (0.052, 0.308),
                (0.0, 0.315),
            ];
            o.add(iron(), &turned(&size(&kettle), at, iron().tile()));
        }
        Helmet::Bascinet => {
            let skull = [
                (0.106, 0.1),
                (0.112, 0.17),
                (0.108, 0.235),
                (0.085, 0.285),
                (0.045, 0.322),
                (0.0, 0.35),
            ];
            let mut b = turned(&skull, at, iron().tile());
            // Open the face from the brow down.
            clamp_height(&mut b, |q| {
                let f = frontness(q, at);
                (0.1 + 0.112 * f * f, 1.0)
            });
            o.add(iron(), &b);
            // A mail curtain over neck and shoulders, cut under the chin.
            let mut mail = shell(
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
                0.008,
                Paint::Mail.tile(),
            );
            cut_away(&mut mail, |q| frontness(q, at) > 0.6 && q.y > 0.06);
            o.add(Paint::Mail, &mail);
        }
    }
}

/// A hood framing the face, with a short tail and a shoulder cape.
fn hood(o: &mut Outfit, look: &Look, p: &Paints) {
    let at = v(0.0, 0.0, 0.02);
    let mut h = lump(v(0.104, 0.126, 0.118), v(0.0, 0.18, 0.02), p.tunic.tile());
    // An oval opening for the face, from the chin to the brow.
    cut_away(&mut h, |q| {
        let f = frontness(q, at);
        f > 0.55 && q.y < 0.235 && q.y > 0.05
    });
    o.add(p.tunic, &h);
    let tail = geom::bezier(v(0.0, 0.27, 0.1), v(0.0, 0.2, 0.2), v(0.0, 0.02, 0.19), 6);
    o.add(p.tunic, &limb(&tail, 0.022, 0.008, p.tunic.tile()));
    o.add(
        p.tunic,
        &shell(
            Ring {
                y: 0.06,
                x: 0.09,
                z: 0.085,
                dz: 0.01,
            },
            Ring {
                y: -0.13,
                x: 0.25 + look.girth,
                z: 0.18 + look.girth * 0.5,
                dz: 0.015,
            },
            0.01,
            p.tunic.tile(),
        ),
    );
}

/// An iron plate over the shoulder of an upper arm of radius `r`.
pub fn pauldron(o: &mut Outfit, side: Side, r: f32) {
    let mut plate = lump(
        v(r + 0.03, 0.075, r + 0.024),
        v(side.sign() * 0.012, -0.0, 0.0),
        iron().tile(),
    );
    clamp_height(&mut plate, |_| (-0.035, 1.0));
    o.add(iron(), &plate);
}

/// An iron plate around the forearm.
pub fn vambrace(o: &mut Outfit) {
    o.add(
        iron(),
        &limb(
            &[v(0.0, -0.04, -0.001), v(0.0, -0.17, -0.004)],
            0.051,
            0.045,
            iron().tile(),
        ),
    );
}

/// A horn lantern hanging from the hand by its ring.
pub fn lantern(o: &mut Outfit) {
    let c = LANTERN_LIGHT;
    let base = [(0.0, -0.075), (0.07, -0.075), (0.07, -0.06), (0.0, -0.06)];
    o.add(iron(), &turned(&base, c, 1.0));
    let panes = [(0.0, -0.062), (0.058, -0.062), (0.058, 0.062), (0.0, 0.062)];
    o.add(Paint::Horn, &turned(&panes, c, 1.0));
    let roof = [
        (0.0, 0.06),
        (0.072, 0.06),
        (0.072, 0.072),
        (0.032, 0.1),
        (0.012, 0.112),
        (0.0, 0.112),
    ];
    o.add(iron(), &turned(&roof, c, 1.0));
    for k in 0..4 {
        let a = std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_2 * k as f32;
        let post = c + v(a.cos() * 0.062, 0.0, a.sin() * 0.062);
        o.add(
            iron(),
            &limb(
                &[post - v(0.0, 0.07, 0.0), post + v(0.0, 0.066, 0.0)],
                0.006,
                0.006,
                1.0,
            ),
        );
    }
    let ring = geom::bezier(
        c + v(-0.022, 0.11, 0.0),
        c + v(0.0, 0.17, 0.0),
        c + v(0.022, 0.11, 0.0),
        6,
    );
    o.add(iron(), &limb(&ring, 0.005, 0.005, 1.0));
}

/// Boots with turned-down cuffs, or shoes and cloth leg wraps, and an
/// iron knee cop for the armoured; in the frame of a shin (sole at
/// -0.49).
pub fn footwear(o: &mut Outfit, look: &Look) {
    let leather = Paint::Plain(Mat::Leather);
    let dark = Paint::Plain(Mat::LeatherDark);
    let shoe = if look.tier.boots() {
        o.add(
            leather,
            &limb(
                &[v(0.0, -0.1, 0.0), v(0.0, -0.25, 0.008), v(0.0, -0.44, 0.0)],
                0.062,
                0.05,
                leather.tile(),
            ),
        );
        o.add(
            dark,
            &loft(
                &rings(
                    &[
                        [-0.15, 0.0, 0.0, 0.0],
                        [-0.15, 0.062, 0.062, 0.0],
                        [-0.06, 0.075, 0.073, 0.0],
                        [-0.06, 0.0, 0.0, 0.0],
                    ],
                    1.0,
                    0.0,
                ),
                16,
                dark.tile(),
            ),
        );
        leather
    } else {
        let wraps = Paint::dyed(Mat::Cloth, super::body::WRAPS);
        o.add(
            wraps,
            &limb(
                &[v(0.0, -0.1, 0.004), v(0.0, -0.43, 0.0)],
                0.06,
                0.047,
                wraps.tile(),
            ),
        );
        for k in 0..3 {
            let y = -0.16 - 0.09 * k as f32;
            o.add(
                dark,
                &limb(
                    &[v(0.0, y, 0.0), v(0.0, y - 0.012, 0.0)],
                    0.062 - 0.004 * k as f32,
                    0.06 - 0.004 * k as f32,
                    1.0,
                ),
            );
        }
        dark
    };
    o.add(
        shoe,
        &block(
            v(0.047, 0.04, 0.115),
            0.03,
            v(0.0, -0.442, -0.045),
            shoe.tile(),
        ),
    );
    o.add(
        dark,
        &block(v(0.05, 0.008, 0.12), 0.006, v(0.0, -0.482, -0.045), 1.0),
    );
    if look.tier.armoured() {
        o.add(
            iron(),
            &lump(v(0.052, 0.058, 0.03), v(0.0, 0.0, -0.045), iron().tile()),
        );
    }
}
