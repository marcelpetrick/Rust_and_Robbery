// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the rolled seams of the lead roofs.
#![allow(clippy::many_single_char_names)] // Geometry: a, b, c, m, n, p.

use super::*;
use crate::mission_level::convert::{build_scene, piece_box};
use crate::mission_level::dress::Theme;
use crate::mission_level::scene::{MissionScene, aabb};
use rr_core::campaign::{self, MissionId};

fn scene(id: MissionId) -> MissionScene {
    build_scene(Theme::for_mission(id), &campaign::layout(id).unwrap())
}

/// The lines the rolls run on, from south to north.
fn lines(seams: &[Seam]) -> Vec<f32> {
    let mut zs: Vec<f32> = seams.iter().map(|s| s.z).collect();
    zs.sort_by(f32::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    zs
}

/// The space roll `m` takes.
fn bounds_of(m: &Seam) -> Aabb {
    Aabb {
        min: Vec3::new(m.x0, m.y - SEAM_SINK, m.z - Seam::HALF_WIDTH),
        max: Vec3::new(m.x1, m.y + SEAM_HEIGHT, m.z + Seam::HALF_WIDTH),
    }
}

/// A box from `a` to `b`.
fn slab(a: Vec3, b: Vec3, look: Look, collide: bool) -> SceneBox {
    let bx = aabb(a, b);
    SceneBox {
        center: bx.center(),
        half: (bx.max - bx.min) * 0.5,
        rotation: bevy::math::Quat::IDENTITY,
        look: Some(look),
        collide,
        stuff: look.stuff(),
        casts_shadow: true,
    }
}

/// The ends and lines of `rolls`, rounded to the millimetre.
fn ends(rolls: &[Seam]) -> Vec<[i32; 4]> {
    let mm = |x: f32| (x * 1000.0).round() as i32;
    rolls
        .iter()
        .map(|m| [mm(m.y), mm(m.z), mm(m.x0), mm(m.x1)])
        .collect()
}

/// `b` grown by `r` in plan.
fn wider(b: &Aabb, r: f32) -> Aabb {
    Aabb {
        min: b.min - Vec3::new(r, 0.0, r),
        max: b.max + Vec3::new(r, 0.0, r),
    }
}

/// True when two boxes overlap in plan by more than a hair.
fn meet_xz(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x - 1e-4
        && b.min.x < a.max.x - 1e-4
        && a.min.z < b.max.z - 1e-4
        && b.min.z < a.max.z - 1e-4
}

#[test]
fn the_warehouse_roof_has_rolled_seams_about_0_7_m_apart() {
    let s = scene(MissionId::Warehouse);
    let roof: Vec<Aabb> = s
        .boxes
        .iter()
        .filter(|b| b.look == Some(Look::Lead))
        .map(SceneBox::aabb)
        .collect();
    assert_ne!(roof, Vec::<Aabb>::new());
    assert!(
        s.seams.iter().all(|m| (m.y - 8.0).abs() < 1e-4),
        "on the roof at 8.0 m"
    );
    // The roof is 20 m deep: 29 sheets, so 28 rolls 0.69 m apart.
    let zs = lines(&s.seams);
    assert_eq!(zs.len(), 28, "{zs:?}");
    for w in zs.windows(2) {
        let d = w[1] - w[0];
        assert!((d - 20.0 / 29.0).abs() < 1e-3, "{d}");
    }
    assert!((zs[0] - (-12.0 + 20.0 / 29.0)).abs() < 1e-3, "{}", zs[0]);
    assert!((0.65..=0.75).contains(&(20.0 / 29.0_f32)));
    // Each roll lies whole on the lead, with 0.1 m of sheet round it.
    let on_lead = |x: f32, z: f32, y: f32| {
        roof.iter()
            .any(|r| (r.max.y - y).abs() < 1e-4 && r.contains_xz(Vec3::new(x, y, z)))
    };
    let edge = SEAM_CLEAR - 1e-3;
    for m in &s.seams {
        assert!(m.x1 - m.x0 >= SEAM_SHORTEST, "{m:?}");
        let mut x = m.x0 - edge;
        while x <= m.x1 + edge {
            for z in [
                m.z - Seam::HALF_WIDTH - edge,
                m.z,
                m.z + Seam::HALF_WIDTH + edge,
            ] {
                assert!(on_lead(x, z, m.y), "{m:?} at {x}, {z}");
            }
            x += 0.05;
        }
    }
    // Together they cross nearly the whole roof, 24 m wide.
    let length: f32 = s.seams.iter().map(|m| m.x1 - m.x0).sum();
    assert!(length > 0.95 * 28.0 * 23.8 - 10.0, "{length}");
    assert!(length < 28.0 * 23.8, "{length}");
    // The mansion has no lead roof.
    assert_eq!(scene(MissionId::Mansion).seams, vec![]);
}

#[test]
fn the_seams_keep_clear_of_the_skylight_the_chimney_and_the_fire_arrows() {
    let s = scene(MissionId::Warehouse);
    let layout = campaign::layout(MissionId::Warehouse).unwrap();
    let skylight = layout
        .pieces
        .iter()
        .find(|p| p.id == "skylight")
        .map(piece_box)
        .unwrap();
    // The skylight's frame is 0.12 m wide round the hole.
    let frame = wider(&skylight, 0.12 + SEAM_CLEAR);
    let chimney = wider(
        &aabb(Vec3::new(-6.4, 8.0, 1.6), Vec3::new(-5.6, 9.3, 2.4)),
        SEAM_CLEAR,
    );
    let item = layout
        .items
        .iter()
        .find(|i| i.id == "lookouts_arrows")
        .unwrap();
    let at = Vec3::new(item.pos.x, item.pos.y, item.pos.z);
    let (lo, hi) = crate::models::pickups::arrow_bundle(4, true, 0).bounds();
    let bundle = wider(&aabb(at + lo, at + hi), 0.02);
    for m in &s.seams {
        let b = bounds_of(m);
        for (what, keep) in [
            ("skylight", frame),
            ("chimney", chimney),
            ("bundle", bundle),
        ] {
            assert!(!meet_xz(&b, &keep), "{m:?} meets the {what}");
        }
    }
    // The rolls that cross the skylight stop on either side of its frame,
    // the western parts before the rope's fitting on its west side.
    let crossing: Vec<f32> = lines(&s.seams)
        .into_iter()
        .filter(|z| (skylight.min.z..=skylight.max.z).contains(z))
        .collect();
    assert_eq!(crossing.len(), 3, "{crossing:?}");
    for z in crossing {
        let parts: Vec<&Seam> = s.seams.iter().filter(|m| (m.z - z).abs() < 1e-4).collect();
        assert_eq!(parts.len(), 2, "{parts:?}");
        assert!(
            parts[0].x1 <= frame.min.x && parts[0].x1 > frame.min.x - 1.0,
            "{parts:?}"
        );
        assert!((parts[1].x0 - frame.max.x).abs() < 1e-3, "{parts:?}");
        // The east part runs on to the roof's edge, or to the braces of the
        // neighbour's wall there.
        assert!(
            parts[1].x1 > 11.5 && parts[1].x1 <= 12.0 - SEAM_CLEAR,
            "{parts:?}"
        );
    }
    // The bundle lies between two whole rolls; neither is cut for it.
    let near: Vec<&Seam> = s
        .seams
        .iter()
        .filter(|m| (m.z - at.z).abs() < 0.7)
        .collect();
    assert_eq!(near.len(), 2, "{near:?}");
    assert!(
        near.iter()
            .all(|m| m.x0 < at.x + lo.x && m.x1 > at.x + hi.x)
    );
}

#[test]
fn only_lead_that_bears_gets_rolls_round_what_stands_on_it() {
    let v = Vec3::new;
    // A roof 4 m by 2.1 m: three sheets 0.7 m wide, so two rolls, 0.1 m
    // short of the edges.
    let roof = slab(v(0.0, -0.5, 0.0), v(4.0, 0.0, 2.1), Look::Lead, true);
    let bare = [[0, 700, 100, 3900], [0, 1400, 100, 3900]];
    assert_eq!(ends(&plan(&[roof], &[], &[])), bare);
    // Lead that bears nothing (a pipe's box) and a slab of another look
    // get none.
    let pipe = SceneBox {
        collide: false,
        ..roof
    };
    let slate = slab(v(0.0, -0.5, 0.0), v(4.0, 0.0, 2.1), Look::Slate, true);
    assert_eq!(plan(&[pipe, slate], &[], &[]), vec![]);
    // A post 0.3 m from the west edge leaves a stub too short to draw.
    let post = slab(v(0.3, 0.0, 0.6), v(0.4, 1.0, 0.8), Look::Stone, true);
    assert_eq!(
        ends(&plan(&[roof, post], &[], &[])),
        [[0, 700, 500, 3900], [0, 1400, 100, 3900]]
    );
    // A cover cuts as it is; an item lying there keeps its footprint and
    // the gap clear.
    let cover = aabb(v(2.0, -0.2, 1.3), v(2.5, 0.5, 1.5));
    let item = v(1.0, 0.0, 0.7);
    assert_eq!(
        ends(&plan(&[roof], &[cover], &[item])),
        [
            [0, 700, 100, 500],
            [0, 700, 1500, 3900],
            [0, 1400, 100, 2000],
            [0, 1400, 2500, 3900]
        ]
    );
    // What lies below the sheets or floats above them is not in the way.
    let below = v(1.0, -2.0, 0.7);
    let above = aabb(v(2.0, 1.0, 1.3), v(2.5, 2.0, 1.5));
    assert_eq!(ends(&plan(&[roof], &[above], &[below])), bare);
    // Each roof at its own height gets its own rolls.
    let high = slab(v(10.0, 2.5, 0.0), v(12.0, 3.0, 1.4), Look::Lead, true);
    assert_eq!(
        ends(&plan(&[roof, high], &[], &[])),
        [
            [0, 700, 100, 3900],
            [0, 1400, 100, 3900],
            [3000, 700, 10100, 11900]
        ]
    );
}

#[test]
fn a_turned_brace_takes_only_the_room_it_needs() {
    use bevy::math::Quat;
    let brace = SceneBox {
        center: Vec3::new(12.0, 6.0, 0.0),
        half: Vec3::new(0.05, 0.05, 2.5),
        rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_4),
        look: Some(Look::Timber),
        collide: false,
        stuff: Look::Timber.stuff(),
        casts_shadow: true,
    };
    let b = bounds(&brace);
    let reach = 2.5 * std::f32::consts::FRAC_1_SQRT_2 + 0.05 * std::f32::consts::FRAC_1_SQRT_2;
    assert!((b.max.x - 12.05).abs() < 1e-4, "{b:?}");
    assert!((b.max.y - (6.0 + reach)).abs() < 1e-4, "{b:?}");
    assert!((b.max.z - reach).abs() < 1e-4, "{b:?}");
    let upright = SceneBox {
        rotation: Quat::IDENTITY,
        ..brace
    };
    assert_eq!(bounds(&upright), upright.aabb());
}

#[test]
fn a_seam_is_a_low_round_roll_on_the_sheets() {
    assert_eq!(seams_mesh(&[], 2.0).indices, Vec::<u32>::new());
    assert!((0.03..=0.04).contains(&SEAM_HEIGHT));
    assert_eq!(SEAM_TRIANGLES, 30);
    let m = Seam {
        y: 8.0,
        z: 1.0,
        x0: -1.0,
        x1: 2.0,
    };
    let mesh = seams_mesh(&[m], 2.0);
    let n = mesh.positions.len();
    assert!(n > 0);
    assert_eq!(mesh.normals.len(), n);
    assert_eq!(mesh.uvs.len(), n);
    assert_eq!(mesh.tangents.len(), n);
    assert!(mesh.tangents.iter().flatten().all(|t| t.is_finite()));
    assert_eq!(mesh.indices.len(), 3 * SEAM_TRIANGLES);
    let p: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|q| Vec3::from_array(*q))
        .collect();
    let lo = p.iter().fold(Vec3::splat(f32::MAX), |a, q| a.min(*q));
    let hi = p.iter().fold(Vec3::splat(f32::MIN), |a, q| a.max(*q));
    assert!((hi.y - (8.0 + SEAM_HEIGHT)).abs() < 1e-4, "{hi}");
    assert!((lo.y - (8.0 - SEAM_SINK)).abs() < 1e-4, "{lo}");
    assert!((lo.x + 1.0).abs() < 1e-5 && (hi.x - 2.0).abs() < 1e-5);
    let width = hi.z - lo.z;
    assert!(
        width > 0.03 && width <= 2.0 * Seam::HALF_WIDTH + 1e-5,
        "{width}"
    );
    assert!((f32::midpoint(lo.z, hi.z) - 1.0).abs() < 1e-4);
    let b = bounds_of(&m);
    assert!(p.iter().all(|q| {
        q.cmpge(b.min - Vec3::splat(1e-5)).all() && q.cmple(b.max + Vec3::splat(1e-5)).all()
    }));
    // Every face looks out, none looks down, and the round is smooth.
    for t in mesh.indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| p[i as usize]);
        let face = (b - a).cross(c - a).normalize();
        let normal: Vec3 = [t[0], t[1], t[2]]
            .iter()
            .map(|i| Vec3::from_array(mesh.normals[*i as usize]))
            .sum::<Vec3>()
            .normalize();
        assert!(face.dot(normal) > 0.8, "{face} {normal}");
        assert!(face.y > -1e-3, "{face}");
    }
    assert!(
        mesh.normals.iter().any(|q| q[1] > 0.99),
        "the top of the round faces up"
    );
    // The texture runs along the roll, one repeat every `tile` metres.
    for (q, uv) in mesh.positions.iter().zip(&mesh.uvs) {
        if (q[2] - 1.0).abs() < 1e-4 && q[1] > 8.0 + SEAM_HEIGHT - 1e-4 {
            assert!((uv[0] - q[0] / 2.0).abs() < 1e-5, "{q:?} {uv:?}");
        }
    }
    // Two rolls are two of everything.
    let two = seams_mesh(&[m, Seam { z: 2.0, ..m }], 2.0);
    assert_eq!(two.indices.len(), 2 * mesh.indices.len());
    assert_eq!(two.positions.len(), 2 * n);
}
