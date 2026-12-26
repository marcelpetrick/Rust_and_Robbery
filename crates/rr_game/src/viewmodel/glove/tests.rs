// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the gloved hands: one closed skin each, within budget, on the
//! grip and the string without cutting into them.

use super::*;
use crate::viewmodel::SERVING_RADIUS;
use crate::viewmodel::hands::{FINGERS, oval_norm};
use crate::viewmodel::skin::tests::{assert_closed, pieces, volume};
use bevy::math::UVec3;
use bevy::prelude::{App, Startup};

/// A finger tip touches its grip when its leather comes this close: 1.5 mm.
const TOUCH: f32 = 0.0015;
/// Leather may come this far into the grip, the string or the arrow: 0.1 mm.
const PRESS: f32 = 0.0001;

fn triangles(data: &MeshData) -> Vec<[u32; 3]> {
    data.indices.chunks(3).map(|t| [t[0], t[1], t[2]]).collect()
}

fn corners(data: &MeshData) -> Vec<Vec3> {
    data.positions
        .iter()
        .map(|p| Vec3::from_array(*p))
        .collect()
}

/// Points spread over every triangle: corners, edges and inside.
#[allow(clippy::many_single_char_names)] // Corners and weights read best as p, a, b, c, u, v.
fn surface_points(data: &MeshData) -> Vec<Vec3> {
    let p = corners(data);
    let mut out = Vec::new();
    for t in triangles(data) {
        let [a, b, c] = t.map(|i| p[i as usize]);
        for i in 0..=6 {
            for j in 0..=6 - i {
                let (u, v) = (i as f32 / 6.0, j as f32 / 6.0);
                out.push(a + (b - a) * u + (c - a) * v);
            }
        }
    }
    out
}

/// The four hands with the field each was built from (the left hand's
/// field is the right one's, read mirrored).
fn all() -> [(&'static str, &'static Hand, HandField, bool); 4] {
    let g = gloves();
    [
        ("sword", &g.sword, fist_field(&SWORD_FIT), false),
        ("blackjack", &g.blackjack, fist_field(&BLACKJACK_FIT), false),
        ("bow", &g.bow, fist_field(&BOW_FIT), true),
        ("draw", &g.draw, draw_field(), false),
    ]
}

fn unmirror(p: Vec3, left: bool) -> Vec3 {
    if left { Vec3::new(-p.x, p.y, p.z) } else { p }
}

/// How far `p` lies outside the grip's oval (negative: inside).
fn off_grip(fit: &Fit, p: Vec3) -> f32 {
    let q = Vec2::new(p.x, p.z);
    let n = oval_norm(q, fit.grip.half()).max(1e-6);
    q.length() * (1.0 - 1.0 / n)
}

#[allow(clippy::many_single_char_names)] // Corners and normals read best as p, n, a, b, c.
#[test]
fn every_hand_is_one_closed_skin_that_faces_outwards() {
    for (name, hand, _, _) in all() {
        for (level, leather) in [("fine", &hand.fine), ("plain", &hand.plain)] {
            let tris = triangles(&leather.data);
            assert_closed(&tris);
            let p = corners(&leather.data);
            assert_eq!(pieces(p.len(), &tris), 1, "{name} {level}");
            assert!(volume(&p, &tris) > 1e-4, "{name} {level} holds a hand");
            // No face turned inside: each faces the way its corners'
            // normals (the field's gradient) point.
            let n: Vec<Vec3> = leather
                .data
                .normals
                .iter()
                .map(|n| Vec3::from_array(*n))
                .collect();
            let facing: Vec<f32> = tris
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| p[i as usize]);
                    let face = (b - a).cross(c - a).normalize();
                    let mean: Vec3 = t.iter().map(|i| n[*i as usize]).sum();
                    face.dot(mean.normalize())
                })
                .collect();
            // Faces turned from their normals lie only in the narrow cracks
            // between two fingers pressed together (thinner than the
            // sampling), facing across the crack: at most one in fifty.
            let turned = facing.iter().filter(|d| **d <= 0.0).count();
            assert!(
                turned * 50 <= tris.len(),
                "{name} {level}: {turned} faces turned"
            );
        }
    }
}

#[test]
fn no_face_lies_inside_the_leather() {
    // A face inside the hand (a hollow, or a piece through another) would
    // have its middle deep in the field, as deep as half a finger (7 mm);
    // a flat face on the round leather dips in only by its sag, under
    // 2.5 mm even on a finger tip, and by a crease it spans.
    for (name, hand, field, left) in all() {
        for (level, leather) in [("fine", &hand.fine), ("plain", &hand.plain)] {
            let p = corners(&leather.data);
            let deepest = triangles(&leather.data)
                .iter()
                .map(|t| {
                    let m = t.iter().map(|i| p[*i as usize]).sum::<Vec3>() / 3.0;
                    field.distance(unmirror(m, left))
                })
                .fold(f32::MAX, f32::min);
            assert!(
                deepest > -0.0025 - CREASE_DEPTH,
                "{name} {level}: a face {deepest} deep"
            );
        }
    }
}

#[test]
fn the_skin_lies_on_the_field_with_its_gradient_for_normals() {
    for (name, hand, field, left) in all() {
        let d = &hand.fine.data;
        let mut agree = Vec::new();
        let mut offs = Vec::new();
        for (p, n) in corners(d).into_iter().zip(&d.normals) {
            let q = unmirror(p, left);
            offs.push(field.distance(q).abs());
            let g = super::super::skin::gradient(&field, q, CELL * 0.1).normalize();
            let n = unmirror(Vec3::from_array(*n), left);
            agree.push(n.dot(g));
        }
        // Nearly every corner lies on the surface; the few at a sharp fold
        // (where two fingers meet) within half a millimetre.
        let on = offs.iter().filter(|o| **o < 0.0001).count();
        let far = offs.iter().copied().fold(0.0_f32, f32::max);
        assert!(
            on * 100 >= offs.len() * 99 && far < 0.0005,
            "{name}: {on} of {} on, worst {far}",
            offs.len()
        );
        let worst = agree.iter().copied().fold(1.0_f32, f32::min);
        let close = agree.iter().filter(|d| **d > 0.98).count();
        assert!(
            close * 100 >= agree.len() * 98 && worst > 0.7,
            "{name}: {close} of {} agree, worst {worst}",
            agree.len()
        );
    }
}

#[test]
fn every_hand_keeps_to_its_triangle_budget() {
    for (name, hand, _, _) in all() {
        let fine = hand.fine.data.indices.len() / 3;
        let stitches = hand.stitches.indices.len() / 3;
        let plain = hand.plain.data.indices.len() / 3;
        assert!(
            fine + stitches <= HAND_BUDGET,
            "{name}: {fine} + {stitches}"
        );
        assert!(
            fine >= HAND_BUDGET * 3 / 4,
            "{name}: {fine} uses the budget"
        );
        assert!(stitches > 0, "{name} has stitches");
        assert!(
            (PLAIN_BUDGET * 9 / 10..=PLAIN_BUDGET).contains(&plain),
            "{name}: {plain}"
        );
    }
}

#[test]
fn the_fingers_close_round_each_grip_and_none_enters_it() {
    for (name, hand, _, left) in all().into_iter().take(3) {
        let fit = match name {
            "sword" => SWORD_FIT,
            "blackjack" => BLACKJACK_FIT,
            _ => BOW_FIT,
        };
        let leather: Vec<Vec3> = surface_points(&hand.fine.data)
            .into_iter()
            .chain(surface_points(&hand.plain.data))
            .map(|p| unmirror(p, left))
            .collect();
        let deepest = leather
            .iter()
            .map(|p| off_grip(&fit, *p))
            .fold(f32::MAX, f32::min);
        assert!(
            deepest >= -PRESS,
            "{name}: leather {deepest} inside the grip"
        );
        // Each finger tip (the leather round its last bone) touches it.
        let gaps: Vec<f32> = FINGERS
            .iter()
            .map(|f| {
                let j = finger_joints(&fit, f);
                leather
                    .iter()
                    .filter(|p| along_bone(**p, j[2], j[3]) < f.radius * 1.5)
                    .map(|p| off_grip(&fit, *p))
                    .fold(f32::MAX, f32::min)
            })
            .collect();
        assert!(
            gaps.iter().all(|g| *g <= TOUCH),
            "{name}: tips {gaps:?} off the grip"
        );
    }
}

/// Distance from `p` to the bone from `a` to `b`.
#[allow(clippy::many_single_char_names)] // A point and a bone read best as p, a, b, d, t.
fn along_bone(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

/// Distance from `p` to the axis of the string (the Y axis through the
/// nock) and to the arrow's axis.
fn off_string_and_arrow(p: Vec3) -> (f32, f32) {
    let ahead = arrow_ahead();
    let along = p.dot(ahead).max(0.0);
    (Vec2::new(p.x, p.z).length(), p.distance(ahead * along))
}

#[test]
fn the_draw_hand_hooks_the_string_with_three_fingers_and_keeps_clear() {
    let hand = &gloves().draw;
    let leather: Vec<Vec3> = surface_points(&hand.fine.data)
        .into_iter()
        .chain(surface_points(&hand.plain.data))
        .collect();
    let (string, shaft) = leather
        .iter()
        .map(|p| off_string_and_arrow(*p))
        .fold((f32::MAX, f32::MAX), |(s, a), (ps, pa)| {
            (s.min(ps), a.min(pa))
        });
    assert!(
        string >= SERVING_RADIUS - PRESS,
        "leather {string} from the string"
    );
    assert!(
        shaft >= ARROW_SHAFT - PRESS,
        "leather {shaft} from the arrow"
    );
    // The index finger above the arrow, middle and ring finger below it
    // lie on the string; the little finger hangs clear of it.
    for (k, hook) in HOOKS.iter().enumerate() {
        let j = hook_joints(hook);
        let near = leather
            .iter()
            .filter(|p| (p.y - hook.y).abs() < hook.radius * 0.5 && p.distance(j[2]) < 0.02)
            .map(|p| off_string_and_arrow(*p).0)
            .fold(f32::MAX, f32::min);
        if hook.on_string {
            assert!(
                near <= SERVING_RADIUS + TOUCH,
                "finger {k}: {near} off the string"
            );
        } else {
            assert!(near > 0.005, "the little finger {near} from the string");
        }
    }
    assert_eq!(HOOKS.iter().filter(|h| h.on_string).count(), 3);
    assert!(HOOKS[0].y > 0.0 && HOOKS[1].y < 0.0 && HOOKS[2].y < 0.0);
}

#[test]
fn the_little_finger_and_the_thumb_of_the_draw_hand_hang_relaxed() {
    // Relaxed: the little finger bends less than every hooking finger at
    // its middle and last joints, and less than a closed fist (some 3.6
    // radians in all), so it curls loosely under the ring finger.
    let outer = |h: &crate::viewmodel::hands::Hook| h.bend[1] + h.bend[2];
    let little = &HOOKS[3];
    assert!(!little.on_string);
    for h in &HOOKS[..3] {
        assert!(
            outer(little) < outer(h) * 0.9,
            "{} against {}",
            outer(little),
            outer(h)
        );
    }
    let total = little.bend.iter().sum::<f32>();
    assert!(total > 1.0 && total < 2.9, "{total}");
}

#[test]
fn the_near_field_gives_the_same_distances_to_the_last_bit() {
    // Every grid point near the surface gets the same value from the
    // field cut down to its block as from the whole field, so it does not
    // matter which block samples a point first.
    for field in [fist_field(&SWORD_FIT), draw_field()] {
        let (lo, hi) = field.bounds();
        let reach = CELL * 3.0_f32.sqrt();
        let steps = ((hi - lo) / (2.0 * CELL)).ceil();
        let mut checked = 0;
        for k in 0..(steps.x * steps.y * steps.z) as usize {
            let n = steps.as_uvec3();
            let i = UVec3::new(k as u32 % n.x, k as u32 / n.x % n.y, k as u32 / (n.x * n.y));
            let c = lo + i.as_vec3() * 2.0 * CELL;
            if field.distance(c).abs() > reach + SLACK {
                continue;
            }
            let local = field.near(c, reach);
            for corner in 0..8 {
                let p = c
                    + (UVec3::new(corner & 1, corner >> 1 & 1, corner >> 2).as_vec3() * 2.0 - 1.0)
                        * CELL;
                assert_eq!(
                    local.distance(p).to_bits(),
                    field.distance(p).to_bits(),
                    "{p}"
                );
                checked += 1;
            }
        }
        assert!(checked > 10_000, "{checked}");
    }
}

#[test]
fn the_skin_does_not_depend_on_how_the_grid_is_split() {
    for field in [
        fist_field(&SWORD_FIT),
        fist_field(&BLACKJACK_FIT),
        fist_field(&BOW_FIT),
        draw_field(),
    ] {
        let (one, _) = polygonise_in(&field, CELL, SLACK, 1);
        let (four, _) = polygonise_in(&field, CELL, SLACK, 4);
        assert!(one == four, "the split changed the skin");
    }
}

#[test]
fn a_point_on_the_grip_axis_lies_inside_by_the_smaller_half_width() {
    let grip = Cut::Grip(Vec2::new(0.012, 0.016));
    assert_eq!(grip.distance(Vec3::Y * 0.3), -0.012);
    assert!((grip.distance(Vec3::X * 0.02) - 0.008).abs() < 1e-6);
}

#[test]
fn the_hands_are_built_at_start_up() {
    let cell: &'static OnceLock<Gloves> = Box::leak(Box::default());
    let mut app = App::new();
    app.insert_resource(GloveSource(cell))
        .add_plugins(crate::viewmodel::ViewModelPlugin);
    // The start-up schedule exists only once something runs in it.
    let ran = app.world_mut().try_run_schedule(Startup).is_ok();
    assert!(ran && cell.get().is_some(), "built before the first frame");
    assert!(std::ptr::eq(GloveSource::default().0, &raw const BUILT));
}

#[test]
fn the_same_hands_come_out_on_every_run() {
    let again = glove(&SWORD_FIT, false);
    assert_eq!(&again, &gloves().sword);
    assert_eq!(draw_glove(), gloves().draw);
    // The work is pinned within 1 %: the field is sampled about this often
    // and the skin has about this many triangles before it is thinned. The
    // skeletons use sin, cos and angles, whose last bits may differ on
    // another platform's maths library, so a few cubes of the grid may fall
    // the other way there. Closedness and the budgets are checked exactly
    // by their own tests on every platform.
    let pinned = [
        (35529, 13604),
        (33778, 12652),
        (39438, 14140),
        (31732, 11516),
    ];
    let work: Vec<(usize, usize)> = all()
        .iter()
        .map(|(_, h, _, _)| (h.samples, h.raw))
        .collect();
    assert_eq!(work.len(), pinned.len());
    for ((samples, raw), (s, r)) in work.iter().zip(pinned) {
        assert!(
            samples.abs_diff(s) * 100 <= s,
            "{samples} samples, pinned {s}"
        );
        assert!(raw.abs_diff(r) * 100 <= r, "{raw} triangles, pinned {r}");
    }
}

#[test]
fn the_left_hand_is_the_right_one_mirrored() {
    let right = glove(&BOW_FIT, false);
    let left = &gloves().bow;
    assert_eq!(
        right.fine.data.positions.len(),
        left.fine.data.positions.len()
    );
    for (r, l) in right
        .fine
        .data
        .positions
        .iter()
        .zip(&left.fine.data.positions)
    {
        assert_eq!([-r[0], r[1], r[2]], *l);
    }
    assert_eq!(
        &right.fine.data.indices[..3],
        &[
            left.fine.data.indices[0],
            left.fine.data.indices[2],
            left.fine.data.indices[1]
        ]
    );
    assert_eq!(
        right.stitches.indices[..3],
        [
            left.stitches.indices[0],
            left.stitches.indices[2],
            left.stitches.indices[1]
        ]
    );
    assert_eq!(held_glove(Equip::Bow), left);
    assert_eq!(held_glove(Equip::Sword), &gloves().sword);
    assert_eq!(held_glove(Equip::Blackjack), &gloves().blackjack);
}

#[test]
fn the_leather_is_worn_lighter_at_the_knuckles_and_the_tips() {
    assert_eq!(
        leather_colour(0.0),
        [LEATHER[0], LEATHER[1], LEATHER[2], 1.0]
    );
    assert_eq!(leather_colour(1.0), [WORN[0], WORN[1], WORN[2], 1.0]);
    assert_eq!(leather_colour(2.0), leather_colour(1.0));
    assert_eq!(leather_colour(-1.0), leather_colour(0.0));
    let spots = [(Vec3::ZERO, 0.01)];
    assert_eq!(wear(Vec3::ZERO, &spots, &[]), 1.0);
    assert_eq!(wear(Vec3::X * 0.02, &spots, &[]), 0.0);
    let half = wear(Vec3::X * 0.005, &spots, &[]);
    assert!((half - 0.5).abs() < 1e-6, "a smooth blend: {half}");
    // Where it rubs on the grip, worn too, but less than a knuckle; the
    // cuff's mouth wears nothing.
    let grip = [Cut::Grip(Vec2::splat(0.01))];
    assert!((wear(Vec3::X * 0.01, &[], &grip) - 0.6).abs() < 1e-6);
    let mouth = [Cut::Mouth {
        at: Vec3::ZERO,
        axis: Vec3::Y,
        radius: 0.01,
        depth: 0.01,
    }];
    assert_eq!(wear(Vec3::X * 0.01, &[], &mouth), 0.0);
    // On the sword's glove each finger tip is lighter than the back of
    // the hand.
    let hand = &gloves().sword;
    let p = corners(&hand.fine.data);
    let lightest = |q: Vec3, reach: f32| {
        (0..p.len())
            .filter(|i| p[*i].distance(q) < reach)
            .map(|i| hand.fine.colours[i][0])
            .fold(0.0_f32, f32::max)
    };
    let back = lightest(wrist(&SWORD_FIT) + Vec3::new(-0.03, 0.0, 0.02), 0.01);
    assert_eq!(back, LEATHER[0], "the back of the hand is not worn");
    for f in &FINGERS {
        let tip = finger_joints(&SWORD_FIT, f)[3];
        let worn = lightest(tip, f.radius * 1.3);
        assert!(worn > back + 0.3, "tip {worn} against back {back}");
    }
}

/// Hue in degrees and saturation of an sRGB colour whose red is its
/// largest part.
fn hue_and_saturation(c: [f32; 3]) -> (f32, f32) {
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    assert_eq!(max, c[0], "red leads in {c:?}");
    (60.0 * (c[1] - c[2]) / (max - min), (max - min) / max)
}

#[test]
fn the_leather_is_dark_warm_brown_with_a_soft_sheen() {
    let scan = bevy::pbr::StandardMaterial {
        perceptual_roughness: 0.3,
        metallic: 0.5,
        ..Default::default()
    };
    let m = glove_material(&scan, SCAN_MEAN);
    let (new, worn) = seen_colours(SCAN_MEAN, &m);
    // Warm: red over green over blue; dark but not black.
    assert!(new[0] > new[1] && new[1] > new[2], "{new:?}");
    assert!(new[0] > 0.2 && new[0] < 0.4, "{new:?}");
    assert!(worn[0] > new[0] + 0.08, "{worn:?} against {new:?}");
    // Tan brown, never the pink of bare skin: the hue lies between 25°
    // and 40°, and neither new nor worn leather is strongly saturated.
    for c in [new, worn] {
        let (hue, saturation) = hue_and_saturation(c);
        assert!((25.0..40.0).contains(&hue), "hue {hue} of {c:?}");
        assert!(saturation < 0.5, "saturation {saturation} of {c:?}");
    }
    assert!(m.perceptual_roughness >= 0.6);
    assert_eq!(m.metallic, 0.0);
    assert_eq!(m.base_color, leather_tint(SCAN_MEAN));
    assert!(m.metallic_roughness_texture.is_none());
    let mesh = leather_mesh(&gloves().draw.fine);
    assert!(mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR).is_some());
}

#[test]
fn the_joints_crease_the_leather_and_shade_it() {
    let crease = Crease {
        at: Vec3::ZERO,
        axis: Vec3::X,
        radius: 0.01,
    };
    let on = Vec3::Y * 0.01;
    assert_eq!(crease.depth(on), CREASE_DEPTH);
    assert!(crease.depth(on) >= 0.001, "deep enough to catch the light");
    assert_eq!(crease.depth(on + Vec3::X * CREASE_WIDTH), 0.0);
    assert_eq!(crease_light(on, &[crease]), 1.0 - CREASE_SHADE);
    assert_eq!(crease_light(on + Vec3::X * 0.01, &[crease]), 1.0);
    assert_eq!(crease_light(on, &[]), 1.0);
    assert!(crease_light(on, &[crease]) <= 0.8, "a crease reads darker");
    // At every joint of the sword's glove the thinned skin keeps enough
    // corners in the shade to show it as a band, and they are darker than
    // new leather.
    let hand = &gloves().sword;
    let p = corners(&hand.fine.data);
    for c in &fist_field(&SWORD_FIT).creases {
        let shaded = p.iter().filter(|q| c.shade(**q) > 0.3).count();
        assert!(shaded >= 5, "{shaded} corners in the crease at {}", c.at);
    }
    let darkest = gloves()
        .sword
        .fine
        .colours
        .iter()
        .map(|c| c[1])
        .fold(f32::MAX, f32::min);
    assert!(darkest < LEATHER[1] * 0.9, "darkest {darkest}");
}

#[allow(clippy::many_single_char_names)] // A circle reads best as r, u, v, a, n.
#[test]
fn the_texture_runs_round_a_finger_without_a_seam() {
    // Round a finger lying along each axis, neighbouring points get
    // neighbouring texture coordinates: no jump anywhere.
    let r = 0.009;
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let (u, v) = (
            axis.any_orthonormal_vector(),
            axis.cross(axis.any_orthonormal_vector()),
        );
        let at = |k: usize| {
            let a = k as f32 / 720.0 * std::f32::consts::TAU;
            let n = u * a.cos() + v * a.sin();
            (Vec2::from(blended_uv(Vec3::splat(0.031) + n * r, n)), n)
        };
        // A seam would jump by the size of the point's coordinates (some
        // 0.03 of the texture); a blend moves a little per half degree.
        let jump = (0..720)
            .map(|k| at(k).0.distance(at(k + 1).0))
            .fold(0.0_f32, f32::max);
        assert!(jump < 0.002, "{axis}: a jump of {jump}");
    }
}

#[test]
fn the_stitches_lie_on_the_leather() {
    for (name, hand, field, left) in all() {
        for p in corners(&hand.stitches) {
            let off = field.distance(unmirror(p, left));
            assert!(
                (-0.0005..0.0012).contains(&off),
                "{name}: stitch {off} off the leather"
            );
        }
    }
}

#[test]
fn the_leather_is_dark_tan_on_the_scan_and_on_the_painted_texture() {
    // Review 3, #4: the glove keeps its tan whether the leather scan or
    // the painted leather texture lies under it.
    let scan = crate::textures::scanned::load_scan(
        &crate::textures::Scan::Leather.files(),
        crate::textures::Scan::Leather.finish(),
        16,
    )
    .unwrap()
    .mean;
    // The colours are set against this scan's mean.
    for (measured, set) in scan.iter().zip(SCAN_MEAN) {
        assert!((measured - set).abs() < 5e-4, "{scan:?}");
    }
    let painted = crate::guards::model::paint::mean_albedo(Mat::Leather);
    let scanned = GameMaterials {
        scan_means: [(crate::textures::Scan::Leather, scan)]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    // The palette gives the scan's mean while the scan is loaded, the
    // painted leather's without it.
    assert_eq!(leather_mean(&scanned), scan);
    assert_eq!(leather_mean(&GameMaterials::default()), painted);
    let reference = seen_colours(
        SCAN_MEAN,
        &glove_material(&bevy::pbr::StandardMaterial::default(), SCAN_MEAN),
    );
    for palette in [scanned, GameMaterials::default()] {
        let mean = leather_mean(&palette);
        let material = glove_material(&bevy::pbr::StandardMaterial::default(), mean);
        let (new, worn) = seen_colours(mean, &material);
        for (c, aim) in [(new, reference.0), (worn, reference.1)] {
            let (hue, saturation) = hue_and_saturation(c);
            assert!(
                (25.0..40.0).contains(&hue),
                "hue {hue} of {c:?} on {mean:?}"
            );
            assert!(saturation < 0.5, "saturation {saturation} of {c:?}");
            for (got, want) in c.iter().zip(aim) {
                assert!((got - want).abs() < 1e-4, "{c:?} against {aim:?}");
            }
        }
    }
    // Over the scan the tint all but vanishes; over the painted leather it
    // lifts the red most.
    let scan_tint = leather_tint(scan).to_linear().to_vec3();
    assert!(
        scan_tint.abs_diff_eq(bevy::math::Vec3::ONE, 0.01),
        "{scan_tint}"
    );
    let painted_tint = leather_tint(painted).to_linear().to_vec3();
    assert!(
        painted_tint.x > painted_tint.y.max(painted_tint.z),
        "{painted_tint}"
    );
}
