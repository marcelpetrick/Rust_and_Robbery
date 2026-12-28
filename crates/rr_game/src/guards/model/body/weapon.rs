// SPDX-License-Identifier: GPL-3.0-or-later
//! The weapons guards fight with, built in true metres in their own
//! frame: the grip at the origin and the tip along
//! [`BLADE_AXIS`] at [`grip_to_tip`]. A blade's width lies along Y, so
//! that a sword held out from a fist cuts with its edge. The part a guard
//! wears on his belt while the weapon is not in his hand is built here
//! too, with where it hangs: a sword's hilt over the mouth of its
//! scabbard, the practice sword through its frog, the cudgel from its
//! thong, at the length of the one in the hand.

use super::super::Look;
use super::super::dress::{fitting, iron, scabbard_line, thong_line};
use super::super::paint::Paint;
use super::super::pose::arm::BLADE_AXIS;
use super::super::pose::fight::Weapon;
use super::super::scale;
use super::super::shape::{Outfit, Tile, block, loft, pebble, rings};
use super::strand;
use crate::level::mesh::MeshData;
use crate::textures::Mat;
use bevy::math::{Mat4, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// How far the crossguard of a sword sits ahead of the grip, and the butt
/// of a club behind it, in metres.
pub const GUARD_AT: f32 = 0.07;

/// How far the tip of `weapon` lies from the grip, in metres (0 for none).
pub fn grip_to_tip(weapon: Weapon) -> f32 {
    match weapon {
        Weapon::Unarmed => 0.0,
        Weapon::Sword => 0.8,
        Weapon::PracticeSword => 0.78,
        Weapon::Club => 0.68,
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A part built along +Y (grip at 0, tip up) turned to point along
/// [`BLADE_AXIS`].
fn pointed(o: &Outfit) -> Outfit {
    o.moved(Mat4::from_rotation_x(-FRAC_PI_2))
}

/// A sword's hilt along +Y: a leather grip, an iron crossguard and the
/// pommel in the look's fitting.
fn sword_hilt(o: &mut Outfit, look: &Look) {
    let leather = Paint::Plain(Mat::Leather);
    o.add(
        leather,
        &strand(
            &[v(0.0, -0.078, 0.0), v(0.0, 0.058, 0.0)],
            |_| 0.014,
            6,
            1.0,
        ),
    );
    o.add_fitted(
        iron(look),
        &strand(
            &[v(0.0, GUARD_AT, -0.09), v(0.0, GUARD_AT, 0.09)],
            |t| 0.009 + 0.004 * (2.0 * t - 1.0).powi(2),
            6,
            1.0,
        ),
    );
    o.add_fitted(
        fitting(look),
        &pebble(Vec3::splat(0.022), v(0.0, -0.096, 0.0), 3, 6),
    );
}

/// A blade along +Y from the crossguard to the tip at `length`, `thick`
/// half thick and `wide` half wide at the guard, narrowing to the point.
fn blade(length: f32, thick: f32, wide: f32, tile: Tile) -> MeshData {
    let table = [
        [GUARD_AT, 0.0, 0.0, 0.0],
        [GUARD_AT, thick, wide, 0.0],
        [length - 0.16, thick * 0.85, wide * 0.8, 0.0],
        [length - 0.05, thick * 0.6, wide * 0.45, 0.0],
        [length, 0.0, 0.0, 0.0],
    ];
    loft(&rings(&table, 1.0, 0.0), 6, tile)
}

/// The whole of `weapon` for a guard of `look`; none for no weapon.
pub fn weapon_parts(look: &Look, weapon: Weapon) -> Option<Outfit> {
    let mut o = Outfit::default();
    let length = grip_to_tip(weapon);
    match weapon {
        Weapon::Unarmed => return None,
        Weapon::Sword => {
            sword_hilt(&mut o, look);
            o.add(iron(look), &blade(length, 0.004, 0.022, iron(look).tile()));
        }
        Weapon::PracticeSword => {
            let oak = Paint::Plain(Mat::Oak);
            o.add(oak, &blade(length, 0.011, 0.024, oak.tile()));
            o.add(
                oak,
                &block(
                    v(0.014, 0.012, 0.07),
                    0.005,
                    v(0.0, GUARD_AT - 0.012, 0.0),
                    1.0,
                ),
            );
            o.add(
                Paint::Plain(Mat::Leather),
                &strand(
                    &[v(0.0, -0.078, 0.0), v(0.0, 0.046, 0.0)],
                    |_| 0.015,
                    6,
                    1.0,
                ),
            );
            o.add(oak, &pebble(v(0.02, 0.018, 0.02), v(0.0, -0.09, 0.0), 3, 6));
        }
        Weapon::Club => {
            let oak = Paint::Plain(Mat::OakDark);
            o.add(
                oak,
                &strand(
                    &[
                        v(0.0, -GUARD_AT, 0.0),
                        v(0.0, 0.3, 0.0),
                        v(0.0, length, 0.0),
                    ],
                    |t| 0.016 + 0.022 * t * t,
                    8,
                    oak.tile(),
                ),
            );
        }
    }
    Some(pointed(&o))
}

/// What of `weapon` hangs on the belt while it is not in the hand: a
/// sword's hilt (its blade is in the scabbard), or the whole practice
/// sword or cudgel.
pub fn belt_parts(look: &Look, weapon: Weapon) -> Option<Outfit> {
    if weapon == Weapon::Sword {
        let mut o = Outfit::default();
        sword_hilt(&mut o, look);
        return Some(pointed(&o));
    }
    weapon_parts(look, weapon)
}

/// Where the belt part of `weapon` hangs, in the frame of the torso
/// pivot (true metres), and its turn; none for no weapon. A sword's
/// crossguard sits on the mouth of its scabbard (or of the practice
/// sword's frog); a cudgel hangs head down from its thong.
pub fn belt_place(look: &Look, weapon: Weapon) -> Option<(Vec3, Quat)> {
    let s = scale(look);
    let (at, dir, back) = match weapon {
        Weapon::Unarmed => return None,
        Weapon::Sword | Weapon::PracticeSword => {
            let (mouth, dir) = scabbard_line(look);
            (mouth, dir, GUARD_AT)
        }
        Weapon::Club => {
            let (top, dir) = thong_line(look);
            (top, dir, -GUARD_AT)
        }
    };
    Some((
        at * s - dir * back,
        Quat::from_rotation_arc(BLADE_AXIS, dir),
    ))
}

#[cfg(test)]
mod tests;
