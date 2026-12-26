// SPDX-License-Identifier: GPL-3.0-or-later
//! Small props and tableware: candles, torches, braziers, food, silver,
//! the coin purse, the lucky spoon, the bow and the quiver.
//!
//! Every builder returns a [`Model`] standing on the origin (Y up) unless
//! its documentation says otherwise. Seeds vary proportions, drips and
//! lumps, so neighbouring candles or loaves never look stamped out.

use super::Model;
use super::geom::{
    bezier, circle, ellipsoid, extrude, faceted, lathe, lathe_warped, sphere_profile, transformed,
    tube, tube_loop,
};
use crate::level::mesh::MeshData;
use crate::textures::Mat;
use crate::textures::noise::{hash2, unit, value_noise};
use crate::textures::patterns::smoothstep;
use bevy::math::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Seeded number in `0..1` for the `k`-th choice of a prop.
pub fn rnd(seed: u32, k: i32) -> f32 {
    unit(hash2(k, 0x0B1E, seed))
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn moved(data: &MeshData, offset: Vec3) -> MeshData {
    transformed(data, Mat4::from_translation(offset))
}

/// Smooth, closed noise around a circle: `angle` in radians.
fn ring_noise(angle: f32, bumps: i32, seed: u32) -> f32 {
    value_noise(angle / TAU * bumps as f32, 0.5, bumps, seed)
}

/// Height of the wick top above the dish of a candle on its default
/// holder: the flame of a blueprint candle starts here.
pub const CANDLE_WICK: f32 = 0.18;
/// Drop from the flame of a torch (its light) to the torch origin.
pub const TORCH_FLAME_DROP: f32 = 0.1;
/// Drop from the flame of a torch to the point on its handle from which
/// the level builders place their wall brackets.
pub const TORCH_HANDLE_DROP: f32 = 0.36;
/// Lowest and highest point of the iron socket of a torch, relative to its
/// origin. Wall brackets must overlap this span to hold the torch.
pub const TORCH_SOCKET: [f32; 2] = [-0.412, -0.31];
/// Height of the candle dish (the wax starts here).
pub const DISH_TOP: f32 = 0.012;

/// A tallow candle in an iron or brass dish. `height` is the top of the
/// wick above the base; the wax body has an irregular melted top, a well
/// around the wick and two to four drips running down its side.
pub fn candle(height: f32, seed: u32) -> Model {
    let height = height.max(0.06);
    let brass = rnd(seed, 0) > 0.5;
    let metal = if brass { Mat::Brass } else { Mat::Iron };
    let mut model = Model::default();
    // Dish: flat foot, raised rim, shallow floor, socket for the candle.
    let dish = lathe(
        &[
            p(0.0, 0.0),
            p(0.052, 0.0),
            p(0.052, 0.0),
            p(0.058, 0.01),
            p(0.056, 0.014),
            p(0.051, 0.012),
            p(0.046, 0.005),
            p(0.027, 0.005),
            p(0.027, 0.005),
            p(0.027, 0.03),
            p(0.024, 0.032),
            p(0.021, DISH_TOP),
            p(0.0, DISH_TOP),
        ],
        20,
    );
    model.add_fitted(metal, &dish);
    if brass {
        // A finger ring on the side of a chamberstick.
        let ring: Vec<Vec3> = (0..=16)
            .map(|k| {
                let a = k as f32 / 16.0 * TAU;
                Vec3::new(0.07 + 0.014 * a.cos(), 0.018 + 0.014 * a.sin(), 0.0)
            })
            .collect();
        model.add_fitted_loop(metal, &tube_loop(&ring, |_| 0.0035, 6));
    } else {
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU + 0.4;
            let foot = ellipsoid(Vec3::new(0.008, 0.004, 0.008), 4, 6);
            model.add_fitted(
                metal,
                &moved(&foot, Vec3::new(0.04 * a.cos(), 0.0, 0.04 * a.sin())),
            );
        }
    }
    let radius = 0.018 + 0.004 * rnd(seed, 1);
    let rim = height - 0.012;
    let well = rim - 0.005;
    let body_profile = [
        p(0.0, DISH_TOP),
        p(radius, DISH_TOP),
        p(radius, DISH_TOP),
        p(radius, DISH_TOP + (rim - DISH_TOP) * 0.5),
        p(radius * 0.97, rim - 0.008),
        p(radius * 0.99, rim),
        p(radius * 0.8, rim - 0.002),
        p(radius * 0.35, well),
        p(0.0, well),
    ];
    let mut body = lathe_warped(&body_profile, 18, |a, v| {
        1.0 + smoothstep(0.55, 0.75, v) * 0.12 * (ring_noise(a, 5, seed) - 0.5)
    });
    // A rim that has burnt down unevenly.
    for (pos, uv) in body.positions.iter_mut().zip(&body.uvs) {
        let lift = smoothstep(0.5, 0.62, uv[1]) * (1.0 - smoothstep(0.7, 0.9, uv[1]));
        pos[1] += lift * 0.006 * (ring_noise(uv[0] * TAU, 3, seed ^ 0x51) - 0.5);
    }
    super::geom::smooth_normals(&mut body);
    super::geom::compute_tangents(&mut body);
    model.add(Mat::Wax, &body);
    let drips = 2 + (rnd(seed, 2) * 3.0) as i32;
    for d in 0..drips {
        let a = rnd(seed, 10 + d) * TAU;
        let len = 0.02 + 0.06 * rnd(seed, 20 + d);
        let wander = (rnd(seed, 30 + d) - 0.5) * 0.25;
        let path: Vec<Vec3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let y = rim - 0.002 - len * t;
                let ang = a + wander * t;
                let out = radius + 0.0012 + 0.0015 * (t * PI).sin();
                Vec3::new(out * ang.cos(), y, out * ang.sin())
            })
            .collect();
        let drip = tube(
            &path,
            |t| 0.0032 * (1.0 - 0.45 * t) + 0.0022 * smoothstep(0.75, 1.0, t),
            6,
            true,
        );
        model.add(Mat::Wax, &drip);
    }
    let wick = tube(
        &[
            Vec3::new(0.0, well - 0.002, 0.0),
            Vec3::new(0.0004, well + 0.006, 0.0),
            Vec3::new(0.0016, height, 0.0004),
        ],
        |_| 0.0011,
        5,
        true,
    );
    model.add(Mat::LeatherDark, &wick);
    model
}

/// An iron floor stand: a moulded round foot, a turned rod with two knops
/// and a drip pan whose flat top is at `height`.
pub fn candle_stand(height: f32) -> Model {
    let mut m = Model::default();
    let foot = lathe(
        &[
            p(0.0, 0.0),
            p(0.14, 0.0),
            p(0.14, 0.0),
            p(0.139, 0.008),
            p(0.128, 0.016),
            p(0.09, 0.026),
            p(0.05, 0.038),
            p(0.03, 0.05),
            p(0.024, 0.062),
            p(0.0, 0.066),
        ],
        24,
    );
    m.add_fitted(Mat::Iron, &foot);
    // The rod swells into a knop at a third and at two thirds of its run.
    let (y0, y1) = (0.058, height - 0.026);
    let span = y1 - y0;
    let mut rod = vec![p(0.0, y0), p(0.012, y0)];
    for (at, r) in [
        (0.3, 0.012),
        (0.33, 0.021),
        (0.36, 0.012),
        (0.64, 0.011),
        (0.67, 0.018),
        (0.7, 0.011),
    ] {
        rod.push(p(r, y0 + span * at));
    }
    rod.extend([p(0.01, y1 - 0.01), p(0.016, y1), p(0.0, y1)]);
    m.add_fitted(Mat::Iron, &lathe(&rod, 12));
    let pan = lathe(
        &[
            p(0.0, height - 0.03),
            p(0.016, height - 0.03),
            p(0.03, height - 0.021),
            p(0.056, height - 0.011),
            p(0.068, height - 0.004),
            p(0.068, height),
            p(0.068, height),
            p(0.0, height),
        ],
        24,
    );
    m.add_fitted(Mat::Iron, &pan);
    m
}

/// Radius of a torch head at height `y`: it swells from the collar at
/// -0.15 and rounds off into a blunt, charred dome at 0.
fn torch_head_radius(y: f32) -> f32 {
    let t = ((y + 0.15) / 0.15).clamp(0.0, 1.0);
    let dome = ((t - 0.72).max(0.0) / 0.28).min(1.0);
    (0.03 + 0.018 * (t * 2.2).min(1.0)) * (1.0 - dome * dome).sqrt()
}

/// A pitch torch. Its origin is the top of the burning head (the base of
/// the flame); the handle hangs about half a metre below. A rough handle
/// with a rounded butt, an iron socket where the wall bracket holds it, a
/// lumpy pitch-soaked head bound with an iron collar and a wound rag, and
/// embers glowing in the charred top.
pub fn torch(seed: u32) -> Model {
    let mut m = Model::default();
    let handle = lathe_warped(
        &[
            p(0.0, -0.5),
            p(0.012, -0.5),
            p(0.019, -0.494),
            p(0.0215, -0.47),
            p(0.024, -0.32),
            p(0.027, -0.18),
            p(0.029, -0.13),
            p(0.0, -0.13),
        ],
        12,
        |a, v| 1.0 + 0.07 * (ring_noise(a + v * 4.0, 5, seed ^ 0x77) - 0.5),
    );
    m.add(Mat::OakDark, &handle);
    // The socket of the bracket arm: a short iron sleeve round the handle.
    let [low, high] = TORCH_SOCKET;
    let socket = lathe(
        &[
            p(0.022, low),
            p(0.031, low + 0.002),
            p(0.033, low + 0.012),
            p(0.033, high - 0.012),
            p(0.031, high - 0.002),
            p(0.024, high),
        ],
        16,
    );
    m.add_fitted(Mat::RustyIron, &socket);
    let mut outline = vec![p(0.0, -0.15)];
    outline.extend((0..=10).map(|k| {
        let y = -0.15 + 0.15 * k as f32 / 10.0;
        p(torch_head_radius(y), y)
    }));
    let head = lathe_warped(&outline, 16, |a, v| {
        1.0 + 0.16 * (ring_noise(a + v * 5.0, 6, seed) - 0.5)
    });
    m.add(Mat::LeatherDark, &head);
    let collar = lathe(
        &[
            p(0.028, -0.152),
            p(0.036, -0.15),
            p(0.039, -0.143),
            p(0.039, -0.127),
            p(0.036, -0.12),
            p(0.03, -0.118),
        ],
        16,
    );
    m.add_fitted(Mat::RustyIron, &collar);
    // A pitch-soaked rag wound round the head: a sleeve whose radius steps
    // out along a spiral, so each turn overlaps the one below.
    let rag_profile: Vec<Vec2> = (0..=6)
        .map(|k| {
            let y = -0.118 + 0.08 * k as f32 / 6.0;
            p(torch_head_radius(y) * 1.05 + 0.002, y)
        })
        .collect();
    let rag = lathe_warped(&rag_profile, 18, |a, v| {
        let turn = (a / TAU + v * 2.6 + rnd(seed, 50)).fract();
        1.0 + 0.07 * turn + 0.04 * (ring_noise(a + v * 3.0, 5, seed ^ 0x2A) - 0.5)
    });
    m.add(Mat::Leather, &rag);
    for k in 0..6 {
        let a = rnd(seed, k) * TAU;
        let y = -0.008 - 0.03 * rnd(seed, 40 + k);
        let r = torch_head_radius(y) * 0.9;
        let coal = ellipsoid(Vec3::new(0.008, 0.004, 0.007), 3, 5);
        m.add(
            Mat::Ember,
            &transformed(
                &coal,
                Mat4::from_rotation_translation(
                    Quat::from_rotation_y(-a),
                    Vec3::new(r * a.cos(), y, r * a.sin()),
                ),
            ),
        );
    }
    m
}

/// One lump of charcoal: an irregular, flattened and faceted ball of
/// `size` turned by `spin` and placed at `at`.
fn coal_lump(size: f32, spin: Quat, at: Vec3, seed: u32) -> MeshData {
    let lump = lathe_warped(&sphere_profile(3), 5, |a, v| {
        1.0 + 0.6 * (ring_noise(a + v * 2.0, 3, seed) - 0.5)
    });
    faceted(&transformed(
        &lump,
        Mat4::from_scale_rotation_translation(Vec3::new(size, size * 0.62, size * 0.85), spin, at),
    ))
}

/// Path of a brazier leg at `angle` round the bowl whose bottom is at
/// `bottom`: from under the bowl out to a knee and in to its foot.
fn brazier_leg(angle: f32, bottom: f32) -> Vec<Vec3> {
    let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
    bezier(
        dir * 0.27 + Vec3::Y * (bottom + 0.03),
        dir * 0.5 + Vec3::Y * (bottom * 0.55),
        dir * 0.37 + Vec3::Y * 0.024,
        14,
    )
}

/// An iron brazier, `height` the rim above the ground: a hammered bowl
/// with its rim rolled over a rod, three sturdy curved legs on ball feet
/// held by a ring, and a heap of dark charcoal on a glowing bed that shows
/// only in the gaps between the lumps.
pub fn brazier(height: f32, seed: u32) -> Model {
    let height = height.max(0.4);
    let mut m = Model::default();
    let bottom = height - 0.24;
    let bowl = lathe_warped(
        &[
            p(0.0, bottom - 0.014),
            p(0.1, bottom - 0.012),
            p(0.22, bottom + 0.018),
            p(0.33, bottom + 0.078),
            p(0.4, bottom + 0.16),
            p(0.424, height - 0.014),
            p(0.408, height - 0.012),
            p(0.39, height - 0.04),
            p(0.31, bottom + 0.1),
            p(0.2, bottom + 0.06),
            p(0.0, bottom + 0.05),
        ],
        32,
        |a, v| 1.0 + 0.012 * (ring_noise(a + v * 6.0, 7, seed ^ 0xB0) - 0.5),
    );
    m.add_fitted(Mat::RustyIron, &bowl);
    m.add_fitted_loop(
        Mat::RustyIron,
        &tube_loop(&circle(0.428, height - 0.012, 40), |_| 0.016, 8),
    );
    // Three legs, held by a ring where they pass its height.
    let ring_y = bottom * 0.42;
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + FRAC_PI_2;
        let path = brazier_leg(a, bottom);
        m.add_fitted(Mat::RustyIron, &tube(&path, |t| 0.026 - 0.007 * t, 8, true));
        m.add_fitted(
            Mat::RustyIron,
            &moved(
                &ellipsoid(Vec3::new(0.038, 0.03, 0.038), 4, 10),
                path[path.len() - 1],
            ),
        );
    }
    let reach = brazier_leg(0.0, bottom)
        .into_iter()
        .min_by(|x, y| (x.y - ring_y).abs().total_cmp(&(y.y - ring_y).abs()))
        .map_or(0.0, |q| q.x);
    m.add_fitted_loop(
        Mat::RustyIron,
        &tube_loop(&circle(reach, ring_y, 36), |_| 0.011, 6),
    );
    // The glowing bed: a low dome in the middle of the bowl, under the
    // lumps, so it shows only in the gaps between them.
    let bed = lathe(
        &[
            p(0.25, height - 0.062),
            p(0.17, height - 0.041),
            p(0.09, height - 0.029),
            p(0.0, height - 0.024),
        ],
        24,
    );
    m.add(Mat::Ember, &bed);
    // The heap rises from the edge of the bowl to its middle.
    let heap = |d: f32| height - 0.022 - 0.05 * (d / 0.33).powi(2);
    for k in 0..48 {
        let a = rnd(seed, k) * TAU;
        let d = 0.33 * rnd(seed, 100 + k).powf(0.6);
        let size = 0.052 + 0.03 * rnd(seed, 200 + k);
        let spin =
            Quat::from_rotation_y(a) * Quat::from_rotation_x(0.5 * (rnd(seed, 300 + k) - 0.5));
        let at = Vec3::new(d * a.cos(), heap(d) + size * 0.1, d * a.sin());
        m.add(
            Mat::LeatherDark,
            &coal_lump(size, spin, at, seed ^ k as u32),
        );
    }
    // A few small embers glowing on top of the heap.
    for k in 0..4 {
        let a = rnd(seed, 400 + k) * TAU;
        let d = 0.25 * rnd(seed, 500 + k);
        let at = Vec3::new(d * a.cos(), heap(d) + 0.04, d * a.sin());
        m.add(
            Mat::Ember,
            &coal_lump(0.02, Quat::from_rotation_y(a), at, seed ^ 0xE0 ^ k as u32),
        );
    }
    m
}

/// A round-topped loaf with three diagonal cuts showing pale crumb.
pub fn bread(seed: u32) -> Model {
    let mut m = Model::default();
    let len = 0.11 + 0.02 * rnd(seed, 0);
    let wide = 0.065 + 0.01 * rnd(seed, 1);
    let tall = 0.07 + 0.012 * rnd(seed, 2);
    let profile = [
        p(0.0, 0.0),
        p(0.85, 0.0),
        p(0.97, 0.08),
        p(1.0, 0.25),
        p(0.9, 0.6),
        p(0.62, 0.88),
        p(0.3, 0.99),
        p(0.0, 1.0),
    ];
    let dome = lathe_warped(&profile, 20, |a, v| {
        1.0 + 0.06 * (ring_noise(a, 5, seed) - 0.5) * (0.4 + v)
    });
    m.add(
        Mat::Crust,
        &transformed(&dome, Mat4::from_scale(Vec3::new(len, tall, wide))),
    );
    // A slash is a thin lens of crumb that follows the top of the dome.
    let lens: Vec<Vec2> = (0..12)
        .map(|k| {
            let a = k as f32 / 12.0 * TAU;
            p(0.03 * a.cos(), 0.006 * a.sin())
        })
        .collect();
    let slit = extrude(&lens, 0.004, 0.05);
    for k in 0..3 {
        let x = (k as f32 - 1.0) * len * 0.5;
        // Height of the dome surface above the cut's centre.
        let rel = (x / len).abs();
        let top = tall * (1.0 - rel * rel).max(0.0).sqrt() * 0.98;
        let tilt = -(x / len) * 0.9;
        let cut = transformed(
            &slit,
            Mat4::from_scale_rotation_translation(
                Vec3::ONE,
                Quat::from_rotation_z(tilt)
                    * Quat::from_rotation_y(0.7)
                    * Quat::from_rotation_x(-FRAC_PI_2),
                Vec3::new(x, top - 0.0015, 0.0),
            ),
        );
        m.add(Mat::Linen, &cut);
    }
    m
}

/// An apple with a dimpled top and a short stem.
pub fn apple(seed: u32) -> Model {
    let mut m = Model::default();
    let s = 0.9 + 0.2 * rnd(seed, 0);
    let body = lathe_warped(
        &[
            p(0.0, 0.008),
            p(0.014, 0.0),
            p(0.032, 0.008),
            p(0.042, 0.03),
            p(0.04, 0.055),
            p(0.03, 0.068),
            p(0.012, 0.064),
            p(0.0, 0.056),
        ],
        18,
        |a, _| 1.0 + 0.05 * (ring_noise(a, 5, seed) - 0.5),
    );
    m.add(
        Mat::Apple,
        &transformed(&body, Mat4::from_scale(Vec3::splat(s))),
    );
    let stem = tube(
        &bezier(
            Vec3::new(0.0, 0.054 * s, 0.0),
            Vec3::new(0.0, 0.07 * s, 0.002),
            Vec3::new(0.006, 0.078 * s, 0.004),
            4,
        ),
        |t| 0.0022 - 0.0008 * t,
        5,
        true,
    );
    m.add(Mat::OakDark, &stem);
    m
}

/// A wedge cut from a round cheese, standing on its flat side.
pub fn cheese(seed: u32) -> Model {
    let mut m = Model::default();
    let angle = 0.7 + 0.3 * rnd(seed, 0);
    let radius = 0.11;
    let rind = 0.006;
    let arc = |r: f32| -> Vec<Vec2> {
        (0..=16)
            .map(|k| {
                let a = -angle * 0.5 + angle * k as f32 / 16.0;
                p(r * a.cos(), r * a.sin())
            })
            .collect()
    };
    let height = 0.06;
    let stand = Mat4::from_translation(Vec3::new(-radius * 0.5, height * 0.5, 0.0))
        * Mat4::from_rotation_x(-FRAC_PI_2);
    let mut outline = vec![p(0.0, 0.0)];
    outline.extend(arc(radius - rind));
    m.add(
        Mat::Cheese,
        &transformed(&extrude(&outline, height, 0.2), stand),
    );
    // The rind: a curved band around the outside of the wheel.
    let mut band = arc(radius);
    band.extend(arc(radius - rind).into_iter().rev());
    m.add(
        Mat::Crust,
        &transformed(&extrude(&band, height, 0.2), stand),
    );
    m
}

/// A silver goblet: a stepped foot, a stem with a knop and a flared cup.
pub fn goblet(seed: u32) -> Model {
    goblet_turned(seed, 24)
}

/// A goblet turned with `segments` sides (fewer for one far back on a
/// shelf).
pub fn goblet_turned(seed: u32, segments: u32) -> Model {
    let tall = 1.0 + 0.1 * rnd(seed, 0);
    let profile: Vec<Vec2> = [
        p(0.0, 0.0),
        p(0.036, 0.0),
        p(0.036, 0.0),
        p(0.037, 0.004),
        p(0.03, 0.009),
        p(0.013, 0.015),
        p(0.008, 0.03),
        p(0.014, 0.044),
        p(0.008, 0.058),
        p(0.011, 0.07),
        p(0.03, 0.085),
        p(0.04, 0.11),
        p(0.042, 0.148),
        p(0.0405, 0.152),
        p(0.039, 0.148),
        p(0.037, 0.11),
        p(0.028, 0.09),
        p(0.0, 0.083),
    ]
    .iter()
    .map(|q| p(q.x, q.y * tall))
    .collect();
    let mut m = Model::default();
    m.add(Mat::Silver, &lathe(&profile, segments));
    m
}

/// A silver lidded jar with a bulbous body and a knob on the lid.
pub fn jar(seed: u32) -> Model {
    jar_turned(seed, 24)
}

/// A jar turned with `segments` sides (fewer for one far back on a shelf).
pub fn jar_turned(seed: u32, segments: u32) -> Model {
    let w = 1.0 + 0.15 * rnd(seed, 0);
    let mut m = Model::default();
    let body = lathe(
        &[
            p(0.0, 0.0),
            p(0.04 * w, 0.0),
            p(0.04 * w, 0.0),
            p(0.055 * w, 0.03),
            p(0.06 * w, 0.07),
            p(0.045 * w, 0.11),
            p(0.035 * w, 0.12),
            p(0.0, 0.12),
        ],
        segments,
    );
    m.add(Mat::Silver, &body);
    let lid = lathe(
        &[
            p(0.0, 0.118),
            p(0.042 * w, 0.118),
            p(0.042 * w, 0.118),
            p(0.04 * w, 0.126),
            p(0.02 * w, 0.138),
            p(0.008, 0.142),
            p(0.014, 0.152),
            p(0.0, 0.158),
        ],
        segments,
    );
    m.add(Mat::Silver, &lid);
    m
}

/// A leather coin purse gathered at the neck by a drawstring.
pub fn coin_purse(seed: u32) -> Model {
    let mut m = Model::default();
    let neck = 0.086;
    let sack = lathe_warped(
        &[
            p(0.0, 0.0),
            p(0.03, 0.003),
            p(0.05, 0.02),
            p(0.056, 0.045),
            p(0.046, 0.07),
            p(0.019, neck),
            p(0.017, neck + 0.004),
            p(0.026, 0.1),
            p(0.028, 0.106),
            p(0.02, 0.104),
            p(0.0, 0.098),
        ],
        20,
        |a, v| {
            let folds = 0.16 * (a * 9.0).sin() * smoothstep(0.72, 0.9, v);
            let sag = 0.08 * (ring_noise(a, 4, seed) - 0.5) * (1.0 - v);
            1.0 + folds + sag
        },
    );
    m.add(Mat::Leather, &sack);
    let ring: Vec<Vec3> = (0..=16)
        .map(|k| {
            let a = k as f32 / 16.0 * TAU;
            Vec3::new(0.0205 * a.cos(), neck + 0.002, 0.0205 * a.sin())
        })
        .collect();
    m.add(Mat::Cord, &tube_loop(&ring, |_| 0.0022, 5));
    for side in [-1.0_f32, 1.0] {
        let start = Vec3::new(0.02, neck + 0.002, side * 0.003);
        let end = Vec3::new(0.05, 0.01 + 0.02 * rnd(seed, 3), side * 0.02);
        let string = tube(
            &bezier(start, Vec3::new(0.05, neck, side * 0.01), end, 8),
            |_| 0.002,
            5,
            true,
        );
        m.add(Mat::Cord, &string);
    }
    m
}

/// Radius of one coin.
const COIN_RADIUS: f32 = 0.012;
/// Thickness of one coin.
const COIN_THICK: f32 = 0.002;
/// Coins per layer of the heap.
const COINS_PER_LAYER: i32 = 6;

/// Where coin `i` of a heap lies: the base layer is flat on the ground, the
/// layers above lean a little and rest on the ones below.
fn coin_spot(seed: u32, i: i32) -> Mat4 {
    let k = 10 + 4 * i;
    let layer = (i / COINS_PER_LAYER) as f32;
    let angle = i as f32 * 2.399_963 + rnd(seed, k) * 0.6;
    let reach = (0.012 + 0.03 * rnd(seed, k + 1)) * (1.0 - 0.18 * layer);
    let lean = layer.min(1.0);
    let (tilt_x, tilt_z) = (
        0.5 * (rnd(seed, k + 2) - 0.5) * lean,
        0.5 * (rnd(seed, k + 3) - 0.5) * lean,
    );
    let lift = layer * COIN_THICK + COIN_RADIUS * (tilt_x.abs() + tilt_z.abs());
    Mat4::from_rotation_translation(
        Quat::from_rotation_y(angle)
            * Quat::from_rotation_x(tilt_x)
            * Quat::from_rotation_z(tilt_z),
        Vec3::new(angle.cos() * reach, lift, angle.sin() * reach),
    )
}

/// A small heap of 12 to 19 flat silver and brass coins about 0.12 m
/// across, resting on `y = 0`.
pub fn coins(seed: u32) -> Model {
    let disc = lathe(
        &[
            p(0.0, 0.0),
            p(COIN_RADIUS, 0.0),
            p(COIN_RADIUS, 0.0),
            p(COIN_RADIUS, COIN_THICK),
            p(COIN_RADIUS, COIN_THICK),
            p(0.0, COIN_THICK),
        ],
        12,
    );
    let count = 12 + (rnd(seed, 0) * 8.0) as i32;
    let mut m = Model::default();
    for i in 0..count {
        let mat = if rnd(seed, 1 + i) > 0.5 {
            Mat::Silver
        } else {
            Mat::Brass
        };
        m.add(mat, &transformed(&disc, coin_spot(seed, i)));
    }
    m
}

/// Benedikt's lucky spoon: an oval bowl and a gently curved handle with a
/// flattened end, lying on its back along +Z.
pub fn spoon(seed: u32) -> Model {
    let mut m = Model::default();
    let bowl = lathe(
        &[
            p(0.0, 0.0),
            p(0.012, 0.002),
            p(0.02, 0.008),
            p(0.021, 0.0095),
            p(0.019, 0.009),
            p(0.011, 0.0045),
            p(0.0, 0.003),
        ],
        18,
    );
    m.add(
        Mat::Brass,
        &transformed(&bowl, Mat4::from_scale(Vec3::new(1.0, 1.0, 1.45))),
    );
    let bend = 0.004 * rnd(seed, 0);
    let handle = tube(
        &bezier(
            Vec3::new(0.0, 0.008, 0.027),
            Vec3::new(bend, 0.004, 0.09),
            Vec3::new(0.0, 0.012, 0.15),
            10,
        ),
        |t| 0.0032 - 0.0009 * t,
        6,
        true,
    );
    m.add(Mat::Brass, &handle);
    let end = transformed(
        &ellipsoid(Vec3::new(0.008, 0.0028, 0.014), 4, 10),
        Mat4::from_translation(Vec3::new(0.0, 0.012, 0.158)),
    );
    m.add(Mat::Brass, &end);
    m
}

/// An unstrung-looking longbow lying flat: tapering limbs on a gentle arc,
/// a leather grip and the string.
pub fn bow(seed: u32) -> Model {
    let mut m = Model::default();
    let half = 0.62 + 0.04 * rnd(seed, 0);
    let arc = bezier(
        Vec3::new(-half, 0.018, 0.0),
        Vec3::new(0.0, 0.018, -0.18),
        Vec3::new(half, 0.018, 0.0),
        24,
    );
    m.add(
        Mat::Oak,
        &tube(&arc, |t| 0.006 + 0.01 * (t * PI).sin(), 7, true),
    );
    let grip = bezier(
        Vec3::new(-0.06, 0.018, -0.089),
        Vec3::new(0.0, 0.018, -0.091),
        Vec3::new(0.06, 0.018, -0.089),
        4,
    );
    m.add(Mat::Leather, &tube(&grip, |_| 0.0185, 8, true));
    m.add(
        Mat::Cord,
        &tube(
            &[Vec3::new(-half, 0.018, 0.0), Vec3::new(half, 0.018, 0.0)],
            |_| 0.0015,
            4,
            true,
        ),
    );
    m
}

/// A leather quiver with a handful of fletched arrows, lying on its side
/// along +X.
pub fn quiver(seed: u32) -> Model {
    let mut upright = Model::default();
    let body = lathe(
        &[
            p(0.0, 0.0),
            p(0.04, 0.0),
            p(0.04, 0.0),
            p(0.045, 0.05),
            p(0.05, 0.52),
            p(0.052, 0.53),
            p(0.047, 0.53),
            p(0.0, 0.5),
        ],
        14,
    );
    upright.add(Mat::Leather, &body);
    for y in [0.08, 0.48] {
        let strap = lathe(
            &[
                p(0.046, y - 0.012),
                p(0.051, y - 0.01),
                p(0.053, y + 0.01),
                p(0.049, y + 0.012),
            ],
            14,
        );
        upright.add(Mat::LeatherDark, &strap);
    }
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + rnd(seed, k);
        let base = Vec3::new(0.022 * a.cos(), 0.3, 0.022 * a.sin());
        let tip = base + Vec3::new(0.01 * a.cos(), 0.36, 0.01 * a.sin());
        upright.add(Mat::Oak, &tube(&[base, tip], |_| 0.004, 5, true));
        for f in 0..3 {
            let fa = f as f32 / 3.0 * TAU + a;
            let vane = transformed(
                &super::geom::card(0.012, 0.07),
                Mat4::from_translation(tip - Vec3::Y * 0.08) * Mat4::from_rotation_y(fa),
            );
            upright.add(Mat::Linen, &vane);
            upright.add(
                Mat::Linen,
                &transformed(
                    &vane,
                    Mat4::from_rotation_translation(Quat::IDENTITY, Vec3::ZERO),
                ),
            );
        }
    }
    upright.moved(
        Mat4::from_translation(Vec3::new(0.0, 0.052, 0.0)) * Mat4::from_rotation_z(-FRAC_PI_2),
    )
}

/// A smoked ham hock lying along X and resting on y = 0: a lumpy lathe
/// with a bone end, all crust.
pub fn meat() -> Model {
    let knuckle = [
        (0.0, 0.0),
        (0.045, 0.012),
        (0.065, 0.05),
        (0.062, 0.09),
        (0.04, 0.13),
        (0.016, 0.16),
        (0.013, 0.175),
        (0.02, 0.185),
        (0.022, 0.196),
        (0.012, 0.2),
        (0.0, 0.2),
    ];
    let profile: Vec<Vec2> = knuckle.iter().map(|&(r, h)| p(r, h)).collect();
    let lumpy = lathe_warped(&profile, 16, |angle, v| {
        1.0 + 0.12 * (3.0 * angle + 6.0 * v).sin() * (1.0 - v)
    });
    let lying = transformed(&lumpy, Mat4::from_rotation_z(-PI / 2.0));
    let lowest = lying
        .positions
        .iter()
        .map(|q| q[1])
        .fold(f32::INFINITY, f32::min);
    let mut model = Model::default();
    model.add(
        Mat::Crust,
        &transformed(&lying, Mat4::from_translation(Vec3::new(0.0, -lowest, 0.0))),
    );
    model
}

#[cfg(test)]
mod tests;
