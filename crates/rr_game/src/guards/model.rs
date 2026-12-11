// SPDX-License-Identifier: GPL-3.0-or-later
//! Guard bodies built from simple shapes.
//!
//! A guard is a set of [`Part`]s grouped by [`Limb`]. Each limb turns about
//! its own pivot (hip, shoulder, neck), so walking only rotates four pivots
//! and the head. The data here is plain; the engine turns it into meshes.

use bevy::math::{Quat, Vec3};

/// Group of parts that move together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limb {
    /// Torso, belt and everything fixed to the hips.
    Torso,
    /// Head, hood or helmet; turns to look around.
    Head,
    /// Left arm; pivots at the shoulder.
    LeftArm,
    /// Right arm; pivots at the shoulder.
    RightArm,
    /// Left leg; pivots at the hip.
    LeftLeg,
    /// Right leg; pivots at the hip.
    RightLeg,
}

impl Limb {
    /// Every limb, in spawn order.
    pub const ALL: [Self; 6] = [
        Self::Torso,
        Self::Head,
        Self::LeftArm,
        Self::RightArm,
        Self::LeftLeg,
        Self::RightLeg,
    ];
}

/// A primitive shape. Sizes are in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Box with these half extents.
    Box(Vec3),
    /// Upright capsule: radius and half length of the straight middle.
    Capsule(f32, f32),
    /// Sphere with this radius.
    Ball(f32),
    /// Upright cylinder: radius and full height.
    Cylinder(f32, f32),
}

impl Shape {
    /// Half height of the shape when upright.
    pub fn half_height(self) -> f32 {
        match self {
            Self::Box(h) => h.y,
            Self::Capsule(r, half) => r + half,
            Self::Ball(r) => r,
            Self::Cylinder(_, h) => h * 0.5,
        }
    }
}

/// One coloured shape of a guard body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Limb the part belongs to.
    pub limb: Limb,
    /// Shape and size.
    pub shape: Shape,
    /// Centre relative to the limb pivot.
    pub offset: Vec3,
    /// Extra rotation of the shape.
    pub rotation: Quat,
    /// Linear-ish sRGB colour.
    pub color: [f32; 3],
}

/// What a guard wears and how tall it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Height from feet to the top of the head or helmet, in metres.
    pub height: f32,
    /// Outer tunic colour.
    pub tunic: [f32; 3],
    /// Quilted gambeson colour (shows at sleeves and hem).
    pub gambeson: [f32; 3],
    /// Trousers colour.
    pub hose: [f32; 3],
    /// Skin colour.
    pub skin: [f32; 3],
    /// A hood; otherwise a kettle helmet.
    pub hood: bool,
    /// Extra waist width (0 = slim).
    pub girth: f32,
}

/// Gerald: a tall, thin, nervous trainee in a too-big hood.
pub const GERALD: Look = Look {
    height: 1.84,
    tunic: [0.36, 0.33, 0.24],
    gambeson: [0.52, 0.47, 0.38],
    hose: [0.22, 0.2, 0.18],
    skin: [0.78, 0.6, 0.49],
    hood: true,
    girth: 0.0,
};

/// Sergeant Ottokar: short, broad, kettle helmet, faded red tunic.
pub const OTTOKAR: Look = Look {
    height: 1.68,
    tunic: [0.42, 0.19, 0.15],
    gambeson: [0.46, 0.41, 0.33],
    hose: [0.2, 0.19, 0.2],
    skin: [0.69, 0.5, 0.4],
    hood: false,
    girth: 0.05,
};

const LEATHER: [f32; 3] = [0.24, 0.16, 0.1];
const IRON: [f32; 3] = [0.34, 0.34, 0.36];

/// Where each limb pivots, relative to the feet, for a look.
pub fn pivot(look: &Look, limb: Limb) -> Vec3 {
    let s = look.height / 1.8;
    let shoulder_x = 0.23 * s + look.girth;
    match limb {
        Limb::Torso => Vec3::ZERO,
        Limb::Head => Vec3::new(0.0, 1.5 * s, 0.0),
        Limb::LeftArm => Vec3::new(-shoulder_x, 1.42 * s, 0.0),
        Limb::RightArm => Vec3::new(shoulder_x, 1.42 * s, 0.0),
        Limb::LeftLeg => Vec3::new(-0.1 * s, 0.86 * s, 0.0),
        Limb::RightLeg => Vec3::new(0.1 * s, 0.86 * s, 0.0),
    }
}

/// Every part of a guard. Faces -Z (the engine's forward).
pub fn parts(look: &Look) -> Vec<Part> {
    let s = look.height / 1.8;
    let g = look.girth;
    let up = Quat::IDENTITY;
    let p = |limb, shape, offset: Vec3, color| Part {
        limb,
        shape,
        offset,
        rotation: up,
        color,
    };
    let mut out = vec![
        // Gambeson body, tunic over it, skirt of the tunic, belt and pouch.
        p(
            Limb::Torso,
            Shape::Box(Vec3::new(0.2 * s + g, 0.3 * s, 0.13 * s + g * 0.6)),
            Vec3::new(0.0, 1.17 * s, 0.0),
            look.gambeson,
        ),
        p(
            Limb::Torso,
            Shape::Box(Vec3::new(0.21 * s + g, 0.26 * s, 0.14 * s + g * 0.6)),
            Vec3::new(0.0, 1.2 * s, 0.0),
            look.tunic,
        ),
        p(
            Limb::Torso,
            Shape::Box(Vec3::new(0.22 * s + g, 0.12 * s, 0.15 * s + g * 0.6)),
            Vec3::new(0.0, 0.86 * s, 0.0),
            look.tunic,
        ),
        p(
            Limb::Torso,
            Shape::Box(Vec3::new(0.225 * s + g, 0.025 * s, 0.155 * s + g * 0.6)),
            Vec3::new(0.0, 0.97 * s, 0.0),
            LEATHER,
        ),
        p(
            Limb::Torso,
            Shape::Box(Vec3::new(0.05 * s, 0.06 * s, 0.03 * s)),
            Vec3::new(0.14 * s + g, 0.9 * s, -0.16 * s - g * 0.6),
            LEATHER,
        ),
        // Neck.
        p(
            Limb::Head,
            Shape::Cylinder(0.05 * s, 0.1 * s),
            Vec3::new(0.0, 0.02 * s, 0.0),
            look.skin,
        ),
        // Head.
        p(
            Limb::Head,
            Shape::Ball(0.11 * s),
            Vec3::new(0.0, 0.17 * s, 0.0),
            look.skin,
        ),
        // Nose, so the facing reads from afar.
        p(
            Limb::Head,
            Shape::Box(Vec3::new(0.015 * s, 0.025 * s, 0.03 * s)),
            Vec3::new(0.0, 0.16 * s, -0.11 * s),
            look.skin,
        ),
    ];
    if look.hood {
        out.push(p(
            Limb::Head,
            Shape::Ball(0.135 * s),
            Vec3::new(0.0, 0.2 * s, 0.03 * s),
            look.tunic,
        ));
        out.push(p(
            Limb::Head,
            Shape::Box(Vec3::new(0.17 * s, 0.05 * s, 0.15 * s)),
            Vec3::new(0.0, -0.03 * s, 0.01 * s),
            look.tunic,
        ));
    } else {
        out.push(p(
            Limb::Head,
            Shape::Cylinder(0.12 * s, 0.09 * s),
            Vec3::new(0.0, 0.27 * s, 0.0),
            IRON,
        ));
        out.push(p(
            Limb::Head,
            Shape::Cylinder(0.2 * s, 0.015 * s),
            Vec3::new(0.0, 0.235 * s, 0.0),
            IRON,
        ));
    }
    for (arm, side) in [(Limb::LeftArm, -1.0), (Limb::RightArm, 1.0)] {
        let x = side * 0.04 * s;
        out.push(p(
            arm,
            Shape::Capsule(0.06 * s, 0.17 * s),
            Vec3::new(x, -0.2 * s, 0.0),
            look.gambeson,
        ));
        out.push(p(
            arm,
            Shape::Capsule(0.05 * s, 0.13 * s),
            Vec3::new(x, -0.53 * s, 0.0),
            look.tunic,
        ));
        out.push(p(
            arm,
            Shape::Ball(0.045 * s),
            Vec3::new(x, -0.73 * s, 0.0),
            look.skin,
        ));
    }
    for leg in [Limb::LeftLeg, Limb::RightLeg] {
        out.push(p(
            leg,
            Shape::Capsule(0.075 * s, 0.3 * s),
            Vec3::new(0.0, -0.42 * s, 0.0),
            look.hose,
        ));
        out.push(p(
            leg,
            Shape::Box(Vec3::new(0.06 * s, 0.04 * s, 0.12 * s)),
            Vec3::new(0.0, -0.82 * s, -0.04 * s),
            LEATHER,
        ));
    }
    out
}

/// Highest point of the body (feet at zero), from the parts.
pub fn top_of(look: &Look) -> f32 {
    parts(look)
        .iter()
        .map(|part| pivot(look, part.limb).y + part.offset.y + part.shape.half_height())
        .fold(0.0, f32::max)
}

/// Lowest point of the body (feet at zero), from the parts.
pub fn bottom_of(look: &Look) -> f32 {
    parts(look)
        .iter()
        .map(|part| pivot(look, part.limb).y + part.offset.y - part.shape.half_height())
        .fold(f32::INFINITY, f32::min)
}

/// Height of the eyes above the feet.
pub fn eye_height(look: &Look) -> f32 {
    pivot(look, Limb::Head).y + 0.18 * look.height / 1.8
}

/// Rotation of a limb pivot while walking at `phase` radians, swinging
/// with `amount` (0 = still, 1 = full stride).
pub fn swing(limb: Limb, phase: f32, amount: f32) -> Quat {
    let a = phase.sin() * 0.55 * amount;
    match limb {
        Limb::LeftLeg | Limb::RightArm => Quat::from_rotation_x(a),
        Limb::RightLeg | Limb::LeftArm => Quat::from_rotation_x(-a),
        Limb::Torso | Limb::Head => Quat::IDENTITY,
    }
}

/// Vertical bob of the body while walking.
pub fn bob(phase: f32, amount: f32) -> f32 {
    (phase * 2.0).cos().abs() * 0.035 * amount
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn bodies_stand_on_their_feet_and_reach_their_height() {
        for look in [GERALD, OTTOKAR] {
            assert!(near(bottom_of(&look), 0.0, 0.03), "{}", bottom_of(&look));
            assert!(
                near(top_of(&look), look.height, 0.06),
                "{} vs {}",
                top_of(&look),
                look.height
            );
            let eye = eye_height(&look);
            assert!(eye > look.height * 0.85 && eye < look.height, "{eye}");
        }
        const { assert!(GERALD.height - OTTOKAR.height > 0.1) };
    }

    #[test]
    fn every_limb_has_parts_and_headgear_differs() {
        let g = parts(&GERALD);
        let o = parts(&OTTOKAR);
        for limb in Limb::ALL {
            assert!(g.iter().any(|p| p.limb == limb), "{limb:?}");
        }
        assert_eq!(g.len(), o.len());
        assert!(o.iter().any(|p| p.color == IRON));
        assert!(!g.iter().any(|p| p.color == IRON));
        // Muted palette: nothing saturated or bright.
        for part in g.iter().chain(&o) {
            let [r, gr, b] = part.color;
            let max = r.max(gr).max(b);
            let min = r.min(gr).min(b);
            assert!(max <= 0.8 && max - min <= 0.3, "{:?}", part.color);
        }
    }

    #[test]
    fn pivots_are_symmetric_and_broad_guards_are_wider() {
        for look in [GERALD, OTTOKAR] {
            let l = pivot(&look, Limb::LeftArm);
            let r = pivot(&look, Limb::RightArm);
            assert!(near(l.x, -r.x, 1e-6) && near(l.y, r.y, 1e-6));
            assert!(pivot(&look, Limb::Head).y > l.y);
            assert!(pivot(&look, Limb::LeftLeg).y < l.y);
            assert_eq!(pivot(&look, Limb::Torso), Vec3::ZERO);
        }
        let g = pivot(&GERALD, Limb::RightArm).x / GERALD.height;
        let o = pivot(&OTTOKAR, Limb::RightArm).x / OTTOKAR.height;
        assert!(o > g);
    }

    #[test]
    fn limbs_swing_in_opposition() {
        let phase = std::f32::consts::FRAC_PI_2;
        let l = swing(Limb::LeftLeg, phase, 1.0);
        let r = swing(Limb::RightLeg, phase, 1.0);
        assert!(l.abs_diff_eq(r.inverse(), 1e-6));
        assert!(l.abs_diff_eq(Quat::from_rotation_x(0.55), 1e-6));
        assert!(swing(Limb::RightArm, phase, 1.0).abs_diff_eq(l, 1e-6));
        assert!(swing(Limb::LeftArm, phase, 1.0).abs_diff_eq(r, 1e-6));
        assert_eq!(swing(Limb::Head, phase, 1.0), Quat::IDENTITY);
        assert_eq!(swing(Limb::Torso, phase, 1.0), Quat::IDENTITY);
        assert!(swing(Limb::LeftLeg, phase, 0.0).abs_diff_eq(Quat::IDENTITY, 1e-6));
        assert!(near(bob(0.0, 1.0), 0.035, 1e-6));
        assert!(near(bob(0.0, 0.0), 0.0, 1e-6));
    }

    #[test]
    fn shape_half_heights() {
        assert!(near(
            Shape::Box(Vec3::new(1.0, 2.0, 3.0)).half_height(),
            2.0,
            1e-6
        ));
        assert!(near(Shape::Capsule(0.1, 0.3).half_height(), 0.4, 1e-6));
        assert!(near(Shape::Ball(0.2).half_height(), 0.2, 1e-6));
        assert!(near(Shape::Cylinder(0.1, 0.5).half_height(), 0.25, 1e-6));
    }
}
