// SPDX-License-Identifier: GPL-3.0-or-later
//! Meshes of the weapons in hand and of arrows, as plain data.
//!
//! Each weapon is built around the hand that holds it: the origin is the
//! middle of the grip and the business end points along +Y. Posing a weapon
//! is therefore one rigid transform about the hand, and no part can drift
//! away from another during a blow. The bow's string side faces +Z (towards
//! the archer). Arrows point along -Z, like
//! [`crate::arrows::arrow_rotation`], and are centred on the origin.

use crate::level::mesh::MeshData;
use crate::models::Model;
use crate::models::geom::{
    compute_tangents, ellipsoid, extrude, lathe, lathe_warped, merged, rounded_box, transformed,
    tube, tube_loop,
};
use crate::textures::Mat;
use crate::textures::patterns::smoothstep;
use bevy::math::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Height of the sword's cross-guard above the hand.
pub const GUARD_Y: f32 = 0.075;
/// Length of the blade from the cross-guard to the point.
pub const BLADE_LENGTH: f32 = 0.74;
/// Height of the sword's point above the hand.
pub const SWORD_POINT: f32 = GUARD_Y + BLADE_LENGTH;
/// Half width of the blade at the guard.
pub const BLADE_HALF_WIDTH: f32 = 0.024;
/// Half thickness of the blade at the guard.
pub const BLADE_HALF_THICKNESS: f32 = 0.0034;
/// Share of the blade length where the edges start to curve into the point.
pub const POINT_START: f32 = 0.8;
/// Height of the far end of the blackjack's leather sap above the hand.
pub const SAP_END: f32 = 0.215;
/// Height of a bow limb tip above (or below) the grip.
pub const LIMB_TIP: f32 = 0.5;
/// Distance of the slack string behind the grip (the brace height).
pub const BRACE: f32 = 0.12;
/// How far the limb ends curl forward again (the recurve).
pub const RECURVE: f32 = 0.07;
/// Half the length of the bow grip.
pub const GRIP_HALF: f32 = 0.07;
/// How far the limb tips come back towards the archer at full draw.
pub const FLEX_BACK: f32 = 0.07;
/// How far the limb tips come in towards the grip at full draw.
pub const FLEX_IN: f32 = 0.035;
/// How much wider the limbs are side to side than front to back.
pub const LIMB_WIDTH: f32 = 1.45;
/// Height of the nocked arrow above the middle of the grip: it rests on
/// the shelf, where it can be seen, not inside the grip wrap.
pub const ARROW_RISE: f32 = GRIP_HALF + 0.0125;
/// How far left of the middle of the grip the nocked arrow crosses it: the
/// limb there reaches 21.5 mm to each side, the shaft 4.3 mm round its
/// middle, and about 2 mm keep them apart.
pub const ARROW_SIDE: f32 = 0.028;
/// Centre of the arrow shelf on the top left of the grip, under the shaft
/// and reaching back into the limb.
pub const SHELF: Vec3 = Vec3::new(3.0e-3 - ARROW_SIDE, GRIP_HALF + 0.004, 0.0);
/// Distance of an arrow's nock behind its centre.
pub const ARROW_HALF: f32 = 0.38;
/// Gap between an arrow's nock and the back of its fletching.
pub const VANE_GAP: f32 = 0.025;
/// Length of the fletching: short enough that it stays behind the grip
/// while the arrow is nocked on the slack string.
pub const VANE_LENGTH: f32 = 0.065;
/// Where the shaft meets the head, in front of the centre.
pub const SHAFT_FRONT: f32 = -0.33;
/// Length of an arrow head.
pub const HEAD_LENGTH: f32 = 0.075;

/// Rows along the blade (denser towards the point).
const BLADE_ROWS: u32 = 24;
/// Points along each bow limb.
const LIMB_STEPS: u32 = 14;

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn moved(data: &MeshData, offset: Vec3) -> MeshData {
    transformed(data, Mat4::from_translation(offset))
}

/// Multiplies texture coordinates so a texture repeats `u` times around
/// and `v` times along. Lathes and tubes span `0..=1` both ways, which
/// would squeeze a whole one-metre texture onto a few centimetres.
pub fn scale_uvs(data: &mut MeshData, u: f32, v: f32) {
    for uv in &mut data.uvs {
        uv[0] *= u;
        uv[1] *= v;
    }
}

/// A wrapped grip from `y0` to `y1`: a cylinder of radius `r`, closed at
/// both ends, with two spiral ridges where the strap overlaps itself.
pub fn wrapped_grip(r: f32, y0: f32, y1: f32, turns: f32) -> MeshData {
    let rows = 16;
    let mut profile = vec![p(0.0, y0), p(r, y0), p(r, y0)];
    profile.extend((1..rows).map(|i| p(r, y0 + (y1 - y0) * i as f32 / rows as f32)));
    profile.extend([p(r, y1), p(r, y1), p(0.0, y1)]);
    let mut grip = lathe_warped(&profile, 16, |angle, v| {
        let ridge = 0.5 + 0.5 * (angle * 2.0 - v * turns * TAU).sin();
        1.0 + 0.1 * ridge.powi(3)
    });
    scale_uvs(&mut grip, TAU * r, y1 - y0 + 2.0 * r);
    grip
}

/// Half width, half thickness and fuller depth (`0..=1`) of the blade at
/// `v` (0 at the guard, 1 at the point). The edges taper gently, then curve
/// into the point over the last fifth; the fuller fades out before it.
pub fn blade_section(v: f32) -> (f32, f32, f32) {
    let v = v.clamp(0.0, 1.0);
    let s = ((v - POINT_START) / (1.0 - POINT_START)).max(0.0);
    let point = 1.0 - s * s;
    let width = BLADE_HALF_WIDTH * (1.0 - 0.3 * v) * point;
    let thickness = BLADE_HALF_THICKNESS * (1.0 - 0.35 * v) * point.sqrt();
    let fuller = 1.0 - smoothstep(0.5, 0.72, v);
    (width, thickness, fuller)
}

/// Outline of the blade at `v` in the XZ plane: two edge bevels, flats and
/// the fuller groove on each face, running counter-clockwise from the right
/// edge.
pub fn blade_outline(v: f32) -> [Vec2; 12] {
    let (w, t, f) = blade_section(v);
    let groove = t * (1.0 - 0.45 * f);
    [
        p(w, 0.0),
        p(0.6 * w, t),
        p(0.22 * w, t),
        p(0.0, groove),
        p(-0.22 * w, t),
        p(-0.6 * w, t),
        p(-w, 0.0),
        p(-0.6 * w, -t),
        p(-0.22 * w, -t),
        p(0.0, -groove),
        p(0.22 * w, -t),
        p(0.6 * w, -t),
    ]
}

/// Outward normal (in XZ) of the outline edge from `a` to `b`, or `None`
/// where the outline has shrunk to the point. The outline runs
/// counter-clockwise, so the right-hand side of each edge is outside, even
/// in the fuller's groove.
fn edge_normal(a: Vec2, b: Vec2) -> Option<Vec3> {
    let e = b - a;
    Vec2::new(e.y, -e.x)
        .try_normalize()
        .map(|n| Vec3::new(n.x, 0.0, n.y))
}

/// The facets of [`blade_outline`] that make the two edge bevels.
pub const EDGE_FACETS: [usize; 4] = [0, 5, 6, 11];
/// The metal of the blade's edge bevels. It is the blade's own steel; a
/// second metal (rust, say) goes on the edges by changing only this.
pub const EDGE_METAL: Mat = Mat::Silver;
/// The metal of the sword's fittings: guard, ferrules and pommel.
pub const FITTING_METAL: Mat = Mat::Iron;

/// The sword blade: a tapering bevelled section with a fuller on each face,
/// closed at its root inside the guard and ending in a sharp point. Each
/// facet has its own vertices, so the bevels catch the light crisply.
pub fn blade() -> MeshData {
    blade_facets(|_| true, true)
}

/// The blade's flats and fullers with the root cap, without the edges.
pub fn blade_flats() -> MeshData {
    blade_facets(|k| !EDGE_FACETS.contains(&k), true)
}

/// The blade's two edge bevels alone.
pub fn blade_edges() -> MeshData {
    blade_facets(|k| EDGE_FACETS.contains(&k), false)
}

/// The facets of the blade that `keep` picks, and the root cap if `cap`.
fn blade_facets(keep: impl Fn(usize) -> bool, cap: bool) -> MeshData {
    let y0 = GUARD_Y - 0.01;
    let length = SWORD_POINT - y0;
    let rows: Vec<(f32, [Vec2; 12])> = (0..=BLADE_ROWS)
        .map(|i| {
            let a = i as f32 / BLADE_ROWS as f32;
            let v = 1.0 - (1.0 - a) * (1.0 - a);
            (y0 + v * length, blade_outline(v))
        })
        .collect();
    let mut data = MeshData::default();
    for k in (0..12).filter(|k| keep(*k)) {
        let next = (k + 1) % 12;
        let base = data.positions.len() as u32;
        let mut normal = Vec3::Z;
        for (y, outline) in &rows {
            let (a, b) = (outline[k], outline[next]);
            normal = edge_normal(a, b).unwrap_or(normal);
            for (q, u) in [(a, k as f32), (b, k as f32 + 1.0)] {
                data.positions.push([q.x, *y, q.y]);
                data.normals.push(normal.to_array());
                data.uvs.push([u * 0.012, *y]);
            }
        }
        // The ring runs counter-clockwise seen from below, so (b - a) x up
        // points inwards: wind each quad the other way.
        for r in 0..BLADE_ROWS {
            let a0 = base + 2 * r;
            let (b0, a1, b1) = (a0 + 1, a0 + 2, a0 + 3);
            data.indices.extend_from_slice(&[a0, b1, b0, a0, a1, b1]);
        }
    }
    if !cap {
        compute_tangents(&mut data);
        return data;
    }
    let centre = data.positions.len() as u32;
    data.positions.push([0.0, y0, 0.0]);
    data.normals.push([0.0, -1.0, 0.0]);
    data.uvs.push([0.0, y0]);
    for q in &rows[0].1 {
        data.positions.push([q.x, y0, q.y]);
        data.normals.push([0.0, -1.0, 0.0]);
        data.uvs.push([q.x, q.y]);
    }
    for k in 0..12 {
        let next = (k + 1) % 12;
        data.indices
            .extend_from_slice(&[centre, centre + 1 + k, centre + 1 + next]);
    }
    compute_tangents(&mut data);
    data
}

/// An arming sword held upright: a steel blade, an iron cross-guard with
/// knobbed quillons, a leather-wrapped grip with iron ferrules and a wheel
/// pommel.
pub fn sword() -> Model {
    let mut m = Model::default();
    m.add(Mat::Silver, &blade_flats());
    m.add(EDGE_METAL, &blade_edges());
    let quillons = tube(
        &crate::models::geom::bezier(
            Vec3::new(-0.105, GUARD_Y + 0.016, 0.0),
            Vec3::new(0.0, GUARD_Y - 0.014, 0.0),
            Vec3::new(0.105, GUARD_Y + 0.016, 0.0),
            14,
        ),
        |t| 0.0072 + 0.0038 * (1.0 - (2.0 * t - 1.0).abs()),
        8,
        true,
    );
    m.add_fitted(FITTING_METAL, &quillons);
    for side in [-1.0, 1.0] {
        let knob = ellipsoid(Vec3::new(0.0105, 0.0105, 0.0105), 6, 10);
        m.add_fitted(
            FITTING_METAL,
            &moved(&knob, Vec3::new(side * 0.107, GUARD_Y + 0.017, 0.0)),
        );
    }
    let block = rounded_box(
        Vec3::new(0.021, 0.011, 0.012),
        0.004,
        2,
        FITTING_METAL.world_size(),
    );
    m.add(FITTING_METAL, &moved(&block, Vec3::new(0.0, GUARD_Y, 0.0)));
    m.add(
        Mat::LeatherDark,
        &wrapped_grip(0.0145, -0.072, GUARD_Y - 0.01, 3.5),
    );
    for y in [-0.074, GUARD_Y - 0.014] {
        let ferrule = lathe(
            &[
                p(0.0, y - 0.004),
                p(0.0162, y - 0.004),
                p(0.0172, y),
                p(0.0162, y + 0.004),
                p(0.0, y + 0.004),
            ],
            14,
        );
        m.add_fitted(FITTING_METAL, &ferrule);
    }
    let wheel = lathe(
        &[
            p(0.0, -0.0095),
            p(0.010, -0.0095),
            p(0.017, -0.0075),
            p(0.0235, -0.003),
            p(0.0235, 0.003),
            p(0.017, 0.0075),
            p(0.010, 0.0095),
            p(0.0, 0.0095),
        ],
        18,
    );
    m.add_fitted(
        FITTING_METAL,
        &transformed(
            &wheel,
            Mat4::from_translation(Vec3::new(0.0, -0.098, 0.0)) * Mat4::from_rotation_z(FRAC_PI_2),
        ),
    );
    m
}

/// Profile of the blackjack's sap: a narrow neck swelling into a heavy,
/// rounded teardrop.
pub fn sap_profile() -> [Vec2; 11] {
    [
        p(0.0, 0.03),
        p(0.0115, 0.03),
        p(0.0115, 0.03),
        p(0.0125, 0.05),
        p(0.017, 0.085),
        p(0.023, 0.12),
        p(0.0275, 0.155),
        p(0.0275, 0.178),
        p(0.023, 0.198),
        p(0.0135, 0.211),
        p(0.0, SAP_END),
    ]
}

/// Squash of the sap around its axis: flatter front to back than side to
/// side, like a pouch of shot sewn from two pieces.
pub fn sap_squash(angle: f32) -> f32 {
    1.0 - 0.14 * angle.sin().powi(2)
}

/// Centre line of the sap's seam: up one side, over the end and down the
/// other, just proud of the leather.
pub fn seam_line() -> Vec<Vec3> {
    let profile = sap_profile();
    let side = &profile[3..profile.len() - 1];
    let lift = 0.0012;
    let mut line: Vec<Vec3> = side
        .iter()
        .map(|q| Vec3::new(q.x + lift, q.y, 0.0))
        .collect();
    line.push(Vec3::new(0.0, SAP_END + lift, 0.0));
    line.extend(side.iter().rev().map(|q| Vec3::new(-q.x - lift, q.y, 0.0)));
    line
}

/// A blackjack: a stitched sap of dark leather on a short wrapped handle,
/// a tied collar at the neck and a wrist strap looped through the butt.
pub fn blackjack() -> Model {
    let mut m = Model::default();
    let mut body = lathe_warped(&sap_profile(), 20, |angle, _| sap_squash(angle));
    scale_uvs(&mut body, 0.17, 0.2);
    m.add(Mat::LeatherDark, &body);
    let seam = seam_line();
    m.add(Mat::Leather, &tube(&seam, |_| 0.0016, 5, true));
    for q in seam.iter().step_by(2) {
        let stitch = [*q - Vec3::Z * 0.0045, *q + Vec3::Z * 0.0045];
        m.add(Mat::Cord, &tube(&stitch, |_| 0.0007, 4, true));
    }
    let collar = lathe(
        &[
            p(0.0, 0.026),
            p(0.0135, 0.026),
            p(0.0135, 0.026),
            p(0.0148, 0.038),
            p(0.0135, 0.05),
            p(0.0135, 0.05),
            p(0.0, 0.05),
        ],
        16,
    );
    m.add(Mat::Leather, &collar);
    m.add(Mat::Leather, &wrapped_grip(0.0105, -0.065, 0.03, 3.0));
    let butt = ellipsoid(Vec3::new(0.0135, 0.009, 0.0135), 6, 12);
    m.add(Mat::LeatherDark, &moved(&butt, Vec3::new(0.0, -0.067, 0.0)));
    let strap_line: Vec<Vec3> = (0..=24)
        .map(|k| {
            let a = FRAC_PI_2 + k as f32 / 24.0 * TAU;
            Vec3::new(0.0, -0.118 + 0.05 * a.sin(), 0.015 + 0.03 * a.cos())
        })
        .collect();
    let strap = tube_loop(&strap_line, |_| 0.0032, 6);
    m.add(
        Mat::Leather,
        &transformed(&strap, Mat4::from_scale(Vec3::new(2.0, 1.0, 1.0))),
    );
    m
}

/// Distance of a limb point behind the grip at `s` (0 at the grip, 1 at
/// the tip): the limb bends back towards the archer, then its end curls
/// forward again so the tip sits exactly at [`BRACE`].
pub fn limb_z(s: f32) -> f32 {
    (BRACE + RECURVE) * s * s - RECURVE * smoothstep(0.7, 1.0, s)
}

/// A point on a limb at `s` (0 at the grip, 1 at the tip) on the upper
/// (`sign` 1) or lower (-1) limb, bent by `bend` (0 braced, 1 at full
/// draw). Bending works most at the tips: they come back towards the
/// archer by [`FLEX_BACK`] and in towards the grip by [`FLEX_IN`].
pub fn limb_point(s: f32, sign: f32, bend: f32) -> Vec3 {
    let flex = bend * s * s;
    Vec3::new(
        0.0,
        sign * (GRIP_HALF + (LIMB_TIP - GRIP_HALF) * s - FLEX_IN * flex),
        limb_z(s) + FLEX_BACK * flex,
    )
}

/// Position of a limb tip (where the string is tied) bent by `bend`.
pub fn bent_tip(upper: bool, bend: f32) -> Vec3 {
    limb_point(1.0, if upper { 1.0 } else { -1.0 }, bend)
}

/// Position of a limb tip of the braced bow relative to the grip.
pub fn tip(upper: bool) -> Vec3 {
    bent_tip(upper, 0.0)
}

/// Centre line of the bow bent by `bend`, from the lower tip through the
/// grip to the upper tip.
pub fn bent_bow_line(bend: f32) -> Vec<Vec3> {
    let mut line: Vec<Vec3> = (0..=LIMB_STEPS)
        .rev()
        .map(|i| limb_point(i as f32 / LIMB_STEPS as f32, -1.0, bend))
        .collect();
    line.push(Vec3::ZERO);
    line.extend((0..=LIMB_STEPS).map(|i| limb_point(i as f32 / LIMB_STEPS as f32, 1.0, bend)));
    line
}

/// Centre line of the braced bow.
pub fn bow_line() -> Vec<Vec3> {
    bent_bow_line(0.0)
}

/// Front-to-back half thickness of the limbs at `t` along the bow line
/// (0 at the lower tip, 1 at the upper tip): thick at the grip, slender
/// at the tips. Side to side they are [`LIMB_WIDTH`] times as wide.
pub fn limb_radius(t: f32) -> f32 {
    0.0055 + 0.0105 * (1.0 - (2.0 * t - 1.0).abs()).powf(0.7)
}

/// The oak limbs bent by `bend`: flat and wide, thick at the grip and
/// slender at the tips. Rebuilt while the string is drawn.
pub fn bow_limbs(bend: f32) -> MeshData {
    let mut limbs = tube(&bent_bow_line(bend), limb_radius, 10, true);
    scale_uvs(&mut limbs, 0.1, 0.8);
    transformed(&limbs, Mat4::from_scale(Vec3::new(LIMB_WIDTH, 1.0, 1.0)))
}

/// A dark horn nock for a limb tip, centred on the origin.
pub fn horn() -> MeshData {
    ellipsoid(Vec3::new(0.0075, 0.016, 0.0075), 6, 10)
}

/// The parts of the bow that never bend: the leather grip wrap and the
/// arrow shelf on its top left, where the nocked arrow rests.
pub fn bow_grip() -> Model {
    let mut m = Model::default();
    let grip = wrapped_grip(0.02, -GRIP_HALF, GRIP_HALF, 5.0);
    m.add(
        Mat::Leather,
        &transformed(&grip, Mat4::from_scale(Vec3::new(1.4, 1.0, 1.0))),
    );
    let shelf = rounded_box(Vec3::new(0.012, 0.004, 0.022), 0.003, 2, 0.05);
    m.add(Mat::LeatherDark, &moved(&shelf, SHELF));
    m
}

/// A recurve bow held upright and braced: oak limbs, a leather grip wrap
/// with an arrow shelf and dark horn nocks.
pub fn bow() -> Model {
    let mut m = bow_grip();
    m.add(Mat::Oak, &bow_limbs(0.0));
    for upper in [true, false] {
        m.add(Mat::OakDark, &moved(&horn(), tip(upper)));
    }
    m
}

/// An arrow without its fletching: an oak shaft, a square iron bodkin head
/// and a dark nock, centred on the origin and pointing along -Z.
pub fn arrow_body() -> Model {
    let mut m = Model::default();
    let tail = Vec3::Z * ARROW_HALF;
    let front = Vec3::Z * SHAFT_FRONT;
    let mut shaft = tube(
        &[tail, (tail + front) * 0.5, front],
        |t| 0.0043 - 0.0005 * t,
        6,
        true,
    );
    scale_uvs(&mut shaft, 0.03, 0.5);
    m.add(Mat::Oak, &shaft);
    let head = lathe(
        &[
            p(0.0, 0.0),
            p(0.0052, 0.0),
            p(0.0052, 0.0),
            p(0.0052, 0.02),
            p(0.0088, 0.028),
            p(0.0, HEAD_LENGTH),
        ],
        4,
    );
    m.add_fitted(
        Mat::Iron,
        &transformed(
            &head,
            Mat4::from_translation(front) * Mat4::from_rotation_x(-FRAC_PI_2),
        ),
    );
    let nock = ellipsoid(Vec3::new(0.0055, 0.0055, 0.009), 4, 8);
    m.add(Mat::OakDark, &moved(&nock, tail));
    m
}

/// The three fletching vanes of an arrow, a third of a turn apart, near
/// its nock. They get the colour of the arrow kind.
pub fn arrow_vanes() -> MeshData {
    let back = ARROW_HALF - VANE_GAP;
    let front = back - VANE_LENGTH;
    let outline = [
        p(front, 0.003),
        p(back, 0.003),
        p(back, 0.0125),
        p(back - 0.02, 0.0165),
        p(front + 0.015, 0.009),
    ];
    let vane = extrude(&outline, 0.0008, 0.05);
    let parts: Vec<MeshData> = (0..3)
        .map(|k| {
            transformed(
                &vane,
                Mat4::from_rotation_z(k as f32 * TAU / 3.0) * Mat4::from_rotation_y(-FRAC_PI_2),
            )
        })
        .collect();
    merged(&parts)
}

/// Every vertex of a model, for placement checks.
pub fn vertices(model: &Model) -> Vec<Vec3> {
    model
        .pieces
        .iter()
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .collect()
}

#[cfg(test)]
mod tests;
