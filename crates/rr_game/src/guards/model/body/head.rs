// SPDX-License-Identifier: GPL-3.0-or-later
//! Heads: a sculpted skull with a face (brow, sockets, cheekbones, jaw
//! and chin), eyes set into the sockets, nose, lips, ears and brows; hair,
//! beards and the hood are grown out of the same surface, so they hug it.
//!
//! Sizes are for a 1.8 m body in the frame of the neck pivot (see
//! [`super::Segment::Head`]); the face looks along -Z.

use super::{EYE_WHITE, Paints, strand};
use crate::guards::model::dress;
use crate::guards::model::paint::Paint;
use crate::guards::model::shape::{
    Bump, Outfit, Oval, Ring, Tile, bumped, cut_away, front_dense, frontness, loft, oval_at,
    pebble, placed, smoothstep, trim, wrap,
};
use crate::guards::model::{Beard, Helmet, Look};
use crate::level::mesh::MeshData;
use crate::models::geom;
use bevy::math::{Mat4, Vec3};

/// Height of the crown above the neck pivot.
pub const CROWN: f32 = 0.3;
/// Height of the eyes above the neck pivot (see [`crate::guards::model::EYES`]).
pub const EYE_Y: f32 = 0.18;
/// Columns around the skull and everything grown from it.
pub const COLS: u32 = 18;
/// How much the columns crowd towards the face.
const WARP: f32 = 0.45;
/// How deep hair, beards and hoods dip under the skin where they end.
pub const TUCK: f32 = -0.003;

/// Rings of the neck and head from the base of the neck to the crown:
/// `[y, half width, front, back, flatness of the front]`.
pub const HEAD: [Oval; 20] = [
    Oval::at([-0.06, 0.056, -0.048, 0.052, 2.0]),
    Oval::at([0.03, 0.052, -0.047, 0.049, 2.0]),
    Oval::at([0.055, 0.053, -0.052, 0.051, 2.0]),
    Oval::at([0.066, 0.055, -0.076, 0.054, 2.0]),
    Oval::at([0.077, 0.057, -0.088, 0.058, 2.0]),
    Oval::at([0.09, 0.059, -0.092, 0.063, 2.1]),
    Oval::at([0.105, 0.064, -0.095, 0.073, 2.3]),
    Oval::at([0.12, 0.068, -0.096, 0.085, 2.5]),
    Oval::at([0.135, 0.071, -0.096, 0.095, 2.6]),
    Oval::at([0.15, 0.074, -0.096, 0.103, 2.7]),
    Oval::at([0.165, 0.076, -0.096, 0.108, 2.7]),
    Oval::at([EYE_Y, 0.077, -0.095, 0.111, 2.7]),
    Oval::at([0.195, 0.078, -0.094, 0.113, 2.6]),
    Oval::at([0.21, 0.078, -0.093, 0.113, 2.5]),
    Oval::at([0.232, 0.076, -0.089, 0.11, 2.4]),
    Oval::at([0.255, 0.071, -0.08, 0.103, 2.2]),
    Oval::at([0.275, 0.06, -0.064, 0.088, 2.1]),
    Oval::at([0.29, 0.043, -0.044, 0.064, 2.0]),
    Oval::at([0.298, 0.022, -0.022, 0.034, 2.0]),
    Oval::at([CROWN, 0.0, 0.0, 0.0, 2.0]),
];

/// The shape of a face pressed into the skull.
pub const FACE: [Bump; 10] = [
    // Eye sockets, brow ridge and the bridge between the brows.
    Bump::new(
        [0.034, 0.181, -0.092],
        [0.02, 0.013, 0.03],
        [0.0, 0.0, 0.009],
        true,
    ),
    Bump::new(
        [0.032, 0.198, -0.094],
        [0.026, 0.008, 0.03],
        [0.0, 0.0, -0.005],
        true,
    ),
    Bump::new(
        [0.0, 0.195, -0.095],
        [0.012, 0.012, 0.03],
        [0.0, 0.0, -0.003],
        false,
    ),
    // Cheekbones, the hollows below them and the temples.
    Bump::new(
        [0.05, 0.157, -0.082],
        [0.02, 0.013, 0.03],
        [0.004, 0.0, -0.006],
        true,
    ),
    Bump::new(
        [0.048, 0.122, -0.08],
        [0.016, 0.014, 0.03],
        [-0.003, 0.0, 0.004],
        true,
    ),
    Bump::new(
        [0.07, 0.21, -0.045],
        [0.015, 0.02, 0.03],
        [-0.003, 0.0, 0.0],
        true,
    ),
    // The mouth pushed forward, the chin and the angles of the jaw.
    Bump::new(
        [0.0, 0.104, -0.094],
        [0.028, 0.02, 0.03],
        [0.0, 0.0, -0.006],
        false,
    ),
    Bump::new(
        [0.0, 0.078, -0.09],
        [0.02, 0.012, 0.03],
        [0.0, -0.002, -0.006],
        false,
    ),
    Bump::new(
        [0.058, 0.085, 0.0],
        [0.015, 0.02, 0.03],
        [0.004, -0.004, 0.0],
        true,
    ),
    Bump::new(
        [0.058, 0.085, 0.0],
        [0.02, 0.015, 0.04],
        [0.003, -0.003, 0.0],
        true,
    ),
];

/// Rings of the nose, from the bridge down to the nostrils.
const NOSE: [[f32; 4]; 7] = [
    [0.186, 0.0, 0.0, -0.086],
    [0.186, 0.007, 0.006, -0.086],
    [0.152, 0.009, 0.0115, -0.099],
    [0.134, 0.0125, 0.0135, -0.1035],
    [0.125, 0.017, 0.012, -0.1005],
    [0.119, 0.0145, 0.008, -0.0975],
    [0.116, 0.0, 0.0, -0.096],
];

/// A point of the head surface at `angle` around (see [`wrap`]) and
/// height `y`, grown outwards by `grow`.
pub fn head_point(angle: f32, y: f32, grow: f32) -> Vec3 {
    let base = oval_at(&HEAD, y).point(front_dense(angle, WARP), grow);
    bumped(base, &FACE)
}

/// Heights of the head rings between `low` and `high`.
fn rows(low: f32, high: f32) -> Vec<f32> {
    HEAD.iter()
        .map(|o| o.y)
        .filter(|&y| (low..=high).contains(&y))
        .collect()
}

/// The skin of neck, skull and face; parts a hood or helmet hides are
/// left out.
pub fn skull(look: &Look, tile: impl Into<Tile>) -> MeshData {
    let mut d = wrap(&rows(-1.0, 1.0), COLS, tile, |a, y| head_point(a, y, 0.0));
    if look.hood {
        cut_away(&mut d, |c| c.y > 0.235 || (c.y > 0.04 && opening(c) > 1.6));
    } else if look.helmet != Helmet::None {
        cut_away(&mut d, |c| c.y > 0.23);
    }
    d
}

/// Height of the hairline above `p`: high on the forehead, low on the
/// nape.
pub fn hairline(p: Vec3) -> f32 {
    let facing = -p.z / p.with_y(0.0).length().max(1e-6);
    0.172 + 0.06 * facing
}

/// How far hair stands off the scalp at `base` (a point of the bare
/// head): thin at the hairline, fuller above it, and just under the skin
/// below it, so the hairline is where hair and skin meet.
pub fn hair_depth(base: Vec3) -> f32 {
    let line = hairline(base);
    let cover = smoothstep(line - 0.004, line + 0.012, base.y);
    let thick = 0.0025 + 0.0075 * smoothstep(line, line + 0.035, base.y);
    TUCK + (thick - TUCK) * cover
}

/// Short hair grown from the scalp; under a cap or hat only the part
/// below the brim.
pub fn hair(look: &Look, tile: impl Into<Tile>) -> MeshData {
    let mut d = wrap(&rows(0.09, 1.0), COLS, tile, |a, y| {
        head_point(a, y, hair_depth(head_point(a, y, 0.0)))
    });
    let top = match look.helmet {
        Helmet::Cap => 0.18,
        Helmet::Kettle | Helmet::Bascinet => 0.218,
        Helmet::None => 1.0,
    };
    trim(&mut d, |q| q.y < hairline(q) - 0.004);
    cut_away(&mut d, |c| c.y > top);
    d
}

/// Height up to which a beard grows at `p`: up to the ears on the
/// sides, to the cheeks in front.
pub fn beard_line(p: Vec3) -> f32 {
    0.17 - 0.05 * frontness(p, Vec3::ZERO)
}

/// How much of the mouth is at `p`: 1 on the lips, fading off.
fn mouth(p: Vec3) -> f32 {
    let round = (-(p.x / 0.022).powi(2) - ((p.y - 0.1) / 0.011).powi(2)).exp();
    round * smoothstep(-0.05, -0.08, p.z)
}

/// How far a beard `thick` metres thick stands off the skin at `base`
/// (a point of the bare head): full on jaw, chin and cheeks, just under
/// the skin past its edges and on the lips.
pub fn beard_depth(base: Vec3, thick: f32) -> f32 {
    let below = smoothstep(-0.004, 0.012, beard_line(base) - base.y);
    let front = smoothstep(0.03, 0.012, base.z);
    let neck = smoothstep(0.04, 0.056, base.y);
    TUCK + (thick - TUCK) * below * front * neck * (1.0 - mouth(base))
}

/// A beard `thick` metres thick on jaw, chin and cheeks; under a hood
/// only the part in its opening.
pub fn beard_shell(thick: f32, tile: impl Into<Tile>, hooded: bool) -> MeshData {
    let mut d = wrap(&rows(0.03, 0.18), COLS, tile, |a, y| {
        head_point(a, y, beard_depth(head_point(a, y, 0.0), thick))
    });
    trim(&mut d, |q| beard_depth(q, thick) < TUCK + 1e-4);
    if hooded {
        cut_away(&mut d, |c| opening(c) > 1.5);
    }
    d
}

/// Adds the beard of the look to a head.
pub fn beard(o: &mut Outfit, look: &Look, p: &Paints) {
    let tile = p.hair.tile();
    let style = look.beard;
    match style {
        Beard::None => {}
        Beard::Stubble => o.add(p.stubble, &beard_shell(0.0018, 1.0, look.hood)),
        Beard::Short | Beard::Full => {
            let full = style == Beard::Full;
            let thick = if full { 0.011 } else { 0.006 };
            o.add(p.hair, &beard_shell(thick, tile, look.hood));
            let tash = geom::bezier(
                Vec3::new(-0.027, 0.095, -0.094),
                Vec3::new(0.0, 0.116, -0.114),
                Vec3::new(0.027, 0.095, -0.094),
                4,
            );
            let r = if full { 0.0055 } else { 0.0045 };
            o.add(
                p.hair,
                &strand(
                    &tash,
                    |t| r * (1.0 - 0.55 * (2.0 * t - 1.0).powi(2)),
                    5,
                    tile,
                ),
            );
            if full {
                o.add(
                    p.hair,
                    &pebble(
                        Vec3::new(0.05, 0.045, 0.04),
                        Vec3::new(0.0, 0.055, -0.068),
                        3,
                        8,
                    ),
                );
            }
        }
    }
}

/// Eyes set in their sockets, brows above them.
fn eyes(o: &mut Outfit, p: &Paints) {
    for s in [-1.0, 1.0] {
        let x = s * 0.033;
        o.add(
            EYE_WHITE,
            &pebble(
                Vec3::new(0.0105, 0.0058, 0.004),
                Vec3::new(x, EYE_Y, -0.0855),
                3,
                6,
            ),
        );
        o.add(
            Paint::Eye,
            &pebble(
                Vec3::new(0.005, 0.005, 0.002),
                Vec3::new(x, EYE_Y, -0.0893),
                3,
                6,
            ),
        );
        let brow = geom::bezier(
            Vec3::new(s * 0.016, 0.197, -0.1),
            Vec3::new(s * 0.034, 0.2035, -0.0995),
            Vec3::new(s * 0.052, 0.1975, -0.092),
            2,
        );
        o.add(p.brows, &strand(&brow, |t| 0.0033 - 0.0011 * t, 5, 1.0));
    }
}

/// Nose, lips and the line of the mouth.
fn features(o: &mut Outfit, p: &Paints) {
    let nose: Vec<Ring> = NOSE.iter().map(|v| Ring::at(*v, 1.0)).collect();
    o.add(p.skin, &loft(&nose, 8, p.skin.tile()));
    o.add(
        p.lips,
        &pebble(
            Vec3::new(0.0175, 0.004, 0.0055),
            Vec3::new(0.0, 0.1045, -0.0972),
            3,
            6,
        ),
    );
    o.add(
        p.lips,
        &pebble(
            Vec3::new(0.016, 0.005, 0.006),
            Vec3::new(0.0, 0.0948, -0.0962),
            3,
            6,
        ),
    );
    o.add(
        Paint::Eye,
        &pebble(
            Vec3::new(0.0165, 0.001, 0.002),
            Vec3::new(0.0, 0.0997, -0.102),
            3,
            6,
        ),
    );
}

/// Ears, tilted back a little.
fn ears(o: &mut Outfit, p: &Paints) {
    for s in [-1.0, 1.0] {
        let ear = geom::ellipsoid(Vec3::new(0.011, 0.03, 0.019), 3, 8);
        o.add(
            p.skin,
            &placed(
                &ear,
                Mat4::from_translation(Vec3::new(s * 0.079, 0.158, 0.012))
                    * Mat4::from_rotation_x(0.25),
            ),
        );
    }
}

/// How far `p` lies from the middle of a hood's face opening: below 1
/// inside it.
pub fn opening(p: Vec3) -> f32 {
    let facing = (-p.z / p.with_y(0.0).length().max(1e-6)).clamp(-1.0, 1.0);
    (facing.acos() / 1.05).powi(2) + ((p.y - 0.148) / 0.088).powi(2)
}

/// The cowl of a hood: loose over the skull, tucked under the skin round
/// the face so the opening has a soft edge, and wide round the neck.
pub fn cowl(tile: impl Into<Tile>) -> MeshData {
    let heights = [
        0.0, 0.04, 0.075, 0.11, 0.145, 0.18, 0.215, 0.25, 0.275, 0.292, CROWN,
    ];
    wrap(&heights, 16, tile, |a, y| {
        let base = head_point(a, y, 0.0);
        let loose = 0.008 * base.z.max(0.0) / 0.11;
        let open = -0.012 + 0.028 * smoothstep(0.8, 1.25, opening(base)) + loose;
        let grow = if y < 0.06 {
            open.max(0.02 + (0.06 - y) * 0.5)
        } else {
            open
        };
        head_point(a, y, grow)
    })
}

/// The head of a guard: skin and face, then hair, beard and headgear.
pub fn head(look: &Look, p: &Paints) -> Outfit {
    let mut o = Outfit::default();
    o.add(p.skin, &skull(look, p.skin.tile()));
    eyes(&mut o, p);
    features(&mut o, p);
    let covered = look.hood || look.helmet == Helmet::Bascinet;
    if !covered {
        ears(&mut o, p);
        o.add(p.hair, &hair(look, p.hair.tile()));
    }
    beard(&mut o, look, p);
    dress::headgear(&mut o, look, p);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::model::body::paints;
    use crate::guards::model::{GERALD, MILITIA, OTTOKAR, PROFESSIONAL, WATCHMAN};
    use crate::models::geom::tests::{assert_outward, assert_well_formed};

    fn points(d: &MeshData) -> Vec<Vec3> {
        d.positions.iter().map(|p| Vec3::from_array(*p)).collect()
    }

    #[test]
    fn the_skull_is_a_closed_symmetric_head_with_a_face() {
        let bare = Look {
            hood: false,
            helmet: Helmet::None,
            ..MILITIA
        };
        let d = skull(&bare, 1.0);
        assert_well_formed(&d);
        assert_outward(&d);
        assert_eq!(d.indices.len() / 3, 19 * COLS as usize * 2);
        let pts = points(&d);
        // Mirror symmetric: every point has a twin across the middle.
        for q in pts.iter().step_by(7) {
            let twin = Vec3::new(-q.x, q.y, q.z);
            assert!(pts.iter().any(|r| r.distance(twin) < 2e-3), "{q}");
        }
        let top = pts.iter().map(|q| q.y).fold(f32::MIN, f32::max);
        assert!((top - CROWN).abs() < 1e-6, "{top}");
        // The brow stands out over the sockets, the chin under the mouth
        // corners, the cheekbones over the hollows below them.
        let front = |x: f32, y: f32| head_point(1.5 * std::f32::consts::PI + x, y, 0.0).z;
        assert!(front(0.0, 0.198) < front(0.0, 0.18), "brow over the bridge");
        assert!(
            oval_at(&HEAD, 0.2).x > oval_at(&HEAD, 0.09).x + 0.015,
            "jaw"
        );
        let socket = FACE[0].at(Vec3::new(0.034, 0.181, -0.092));
        assert!(socket.z > 0.008, "{socket}");
        assert!(FACE[1].at(Vec3::new(0.032, 0.198, -0.094)).z < -0.004);
    }

    #[test]
    fn hoods_and_helmets_leave_out_hidden_skin() {
        let full = |look: Look| skull(&look, 1.0).indices.len() / 3;
        let bare = full(Look {
            hood: false,
            helmet: Helmet::None,
            ..MILITIA
        });
        let hatted = full(Look {
            hood: false,
            ..MILITIA
        });
        let hooded = full(GERALD);
        assert!(hatted < bare, "{bare} {hatted}");
        assert!(hooded < hatted, "{hatted} {hooded}");
        let d = skull(&GERALD, 1.0);
        for tri in d.indices.chunks(3) {
            let c = tri
                .iter()
                .map(|&i| Vec3::from_array(d.positions[i as usize]))
                .sum::<Vec3>()
                / 3.0;
            assert!(c.y <= 0.235, "{c}");
            if c.y > 0.04 {
                assert!(opening(c) <= 1.6, "{c}");
            }
        }
    }

    #[test]
    fn hair_hugs_the_scalp_above_the_hairline() {
        let bare = Look {
            hood: false,
            helmet: Helmet::None,
            ..MILITIA
        };
        let h = hair(&bare, 1.0);
        assert_well_formed(&h);
        assert_outward(&h);
        let top = points(&h).iter().map(|q| q.y).fold(f32::MIN, f32::max);
        assert!((top - (CROWN + 0.01)).abs() < 1e-4, "{top}");
        // Full on the crown, thin at the hairline, under the skin below.
        assert!((hair_depth(Vec3::new(0.0, CROWN, 0.0)) - 0.01).abs() < 1e-6);
        let line = hairline(Vec3::new(0.0, 0.0, -1.0));
        assert!((hair_depth(Vec3::new(0.0, line + 0.012, -0.09)) - 0.004_54).abs() < 1e-4);
        assert!((hair_depth(Vec3::new(0.0, line - 0.01, -0.09)) - TUCK).abs() < 1e-6);
        // The hairline is high on the forehead and low on the nape.
        assert!((line - 0.232).abs() < 1e-6);
        assert!((hairline(Vec3::new(0.0, 0.0, 1.0)) - 0.112).abs() < 1e-6);
        assert!((hairline(Vec3::new(1.0, 0.0, 0.0)) - 0.172).abs() < 1e-6);
        assert!((hairline(Vec3::ZERO) - 0.172).abs() < 1e-6);
        // Under a hat or a cap only the hair below the brim is left.
        for (helmet, brim) in [
            (Helmet::Kettle, 0.218),
            (Helmet::Cap, 0.18),
            (Helmet::Bascinet, 0.218),
        ] {
            let hatted = hair(&Look { helmet, ..bare }, 1.0);
            assert!(hatted.indices.len() < h.indices.len(), "{helmet:?}");
            for tri in hatted.indices.chunks(3) {
                let c = tri
                    .iter()
                    .map(|&i| Vec3::from_array(hatted.positions[i as usize]))
                    .sum::<Vec3>()
                    / 3.0;
                assert!(c.y <= brim, "{helmet:?} {c}");
                // Every triangle left reaches above the edge of the hair.
                assert!(
                    tri.iter().any(|&i| {
                        let q = Vec3::from_array(hatted.positions[i as usize]);
                        q.y >= hairline(q) - 0.004
                    }),
                    "{helmet:?} {c}"
                );
            }
        }
    }

    #[test]
    fn beards_cover_jaw_and_cheeks_but_not_the_mouth() {
        let d = beard_shell(0.006, 1.0, false);
        assert_well_formed(&d);
        assert_outward(&d);
        // Full on the chin, under the skin on the lips, above the cheeks,
        // behind the ears and down the neck.
        assert!((beard_depth(Vec3::new(0.03, 0.075, -0.08), 0.006) - 0.006).abs() < 1e-4);
        for p in [
            Vec3::new(0.0, 0.1, -0.1),
            Vec3::new(0.0, 0.16, -0.09),
            Vec3::new(0.07, 0.1, 0.05),
            Vec3::new(0.0, 0.03, -0.04),
        ] {
            assert!((beard_depth(p, 0.006) - TUCK).abs() < 1e-4, "{p}");
        }
        assert!(mouth(Vec3::new(0.0, 0.1, -0.1)) > 0.99);
        assert!(mouth(Vec3::new(0.0, 0.1, 0.0)) < 1e-6);
        assert!(mouth(Vec3::new(0.05, 0.1, -0.1)) < 0.01);
        assert!((beard_line(Vec3::new(0.0, 0.0, -1.0)) - 0.12).abs() < 1e-6);
        assert!((beard_line(Vec3::new(1.0, 0.0, 0.0)) - 0.17).abs() < 1e-6);
        // A thicker beard stands further out on the chin.
        let chin = |d: &MeshData| points(d).iter().map(|q| q.z).fold(f32::MAX, f32::min);
        assert!(chin(&beard_shell(0.011, 1.0, false)) < chin(&d) - 0.003);
        // Under a hood only the part in the opening is left.
        let hooded = beard_shell(0.006, 1.0, true);
        assert!(hooded.indices.len() < d.indices.len());
        assert!(hooded.indices.len() > 30, "{}", hooded.indices.len());
    }

    #[test]
    fn hood_openings_frame_the_face() {
        assert!(opening(Vec3::new(0.0, 0.148, -0.1)) < 1e-6);
        assert!(opening(Vec3::new(0.0, 0.148, 0.1)) > 8.0);
        assert!(opening(Vec3::new(0.1, 0.148, 0.0)) > 2.0);
        assert!(opening(Vec3::new(0.0, 0.3, -0.05)) > 2.0);
        assert!(opening(Vec3::new(0.0, 0.3, 0.0)) > 2.0);
        let c = cowl(1.0);
        assert_well_formed(&c);
        assert_outward(&c);
        // Over the crown the hood stands off the skull; in the opening it
        // dips under the skin.
        let pts = points(&c);
        let top = pts.iter().map(|q| q.y).fold(f32::MIN, f32::max);
        assert!((top - (CROWN + 0.016)).abs() < 1e-4, "{top}");
        let face = pts
            .iter()
            .filter(|q| q.x.abs() < 0.02 && (q.y - 0.145).abs() < 1e-4)
            .map(|q| q.z)
            .fold(f32::MAX, f32::min);
        assert!(
            face > head_point(1.5 * std::f32::consts::PI, 0.145, 0.0).z,
            "{face}"
        );
        let neck = pts
            .iter()
            .filter(|q| q.y.abs() < 1e-6)
            .map(|q| q.x)
            .fold(f32::MIN, f32::max);
        assert!(neck > 0.09, "{neck}");
    }

    #[test]
    fn every_head_part_is_a_proper_mesh() {
        for look in [GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL] {
            let o = head(&look, &paints(&look));
            for (paint, data) in &o.pieces {
                assert_well_formed(data);
                assert_outward(data);
                assert!(!data.indices.is_empty(), "{paint:?}");
            }
            assert!(o.uses(EYE_WHITE));
            assert!(o.uses(paints(&look).lips));
            assert!(o.uses(paints(&look).brows));
        }
    }
}
