// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weathering planner.

use super::*;
use crate::mission_level::convert::{build_scene, top_below};
use crate::mission_level::dress::Theme;
use crate::mission_level::scene::{aabb, overlaps, overlaps_xz, v};
use rr_core::campaign::{self, MissionId};

fn scene(id: MissionId) -> MissionScene {
    build_scene(Theme::for_mission(id), &campaign::layout(id).unwrap())
}

fn solid(a: Vec3, b: Vec3, look: Look) -> SceneBox {
    let bx = aabb(a, b);
    SceneBox {
        center: bx.center(),
        half: (bx.max - bx.min) * 0.5,
        rotation: Quat::IDENTITY,
        look: Some(look),
        collide: true,
        casts_shadow: true,
    }
}

fn deco(a: Vec3, b: Vec3, look: Look) -> SceneBox {
    SceneBox {
        collide: false,
        ..solid(a, b, look)
    }
}

/// A 40 m stone wall along X on open ground, with its cap and an iron plate.
fn yard_wall(look: Look) -> Vec<SceneBox> {
    vec![
        solid(v(-30.0, -0.3, -10.0), v(30.0, 0.0, 10.0), Look::Cobble),
        solid(v(-20.0, -0.3, 0.0), v(20.0, 3.0, 0.5), look),
        deco(v(-20.0, 2.86, -0.08), v(20.0, 3.06, 0.58), Look::StoneTrim),
        deco(v(1.9, 1.6, 0.5), v(2.1, 1.9, 0.52), Look::Iron),
    ]
}

/// Some box, turned or not, lies above `p`.
fn under_a_roof(boxes: &[SceneBox], p: Vec3) -> bool {
    boxes.iter().any(|b| {
        let corners = (0..8).map(|i| {
            let s = Vec3::new(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            );
            b.center + b.rotation * (b.half * s)
        });
        let (lo, hi) = corners.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)));
        let bounds = Aabb { min: lo, max: hi };
        bounds.contains_xz(p) && bounds.min.y > p.y + 0.1
    })
}

fn stains(w: &Weathering) -> Vec<Stain> {
    let mut s: Vec<Stain> = w.decals.iter().map(|d| d.stain).collect();
    s.sort();
    s.dedup();
    s
}

/// Checks that `w` draws only and keeps to its places.
fn assert_drawn_only(boxes: &[SceneBox], clear: &[Aabb], w: &Weathering) {
    let all: Vec<Aabb> = boxes.iter().map(SceneBox::aabb).collect();
    let colliders: Vec<Aabb> = boxes
        .iter()
        .filter(|b| b.collide)
        .map(SceneBox::aabb)
        .collect();
    for c in &w.chipped {
        let b = boxes[c.index];
        assert!(!b.collide, "only boxes that never collide are chipped");
        let whole = b.aabb();
        let volume = |a: &Aabb| (a.max - a.min).x * (a.max - a.min).y * (a.max - a.min).z;
        let left: f32 = c.pieces.iter().map(volume).sum();
        assert!(left < volume(&whole) - 1e-4 && left > volume(&whole) * 0.8);
        for p in &c.pieces {
            assert!(whole.contains(p.min) && whole.contains(p.max), "{p:?}");
        }
    }
    let turned: Vec<&SceneBox> = boxes
        .iter()
        .filter(|b| b.rotation != Quat::IDENTITY)
        .collect();
    for d in &w.decals {
        let flat = boxes.iter().filter(|b| b.rotation == Quat::IDENTITY);
        assert!(
            !flat.map(SceneBox::aabb).any(|b| overlaps(&b, &d.bounds())),
            "{d:?} is covered"
        );
        for t in &turned {
            let local = t.rotation.inverse() * (d.center - t.center);
            assert!(
                !local.abs().cmplt(t.half).all(),
                "{d:?} is inside a turned box"
            );
        }
        // The face behind it is a box face.
        let behind = d.center - d.normal * 0.01;
        assert!(all.iter().any(|b| b.contains(behind)), "{d:?} floats");
        // On a chipped box, no corner lies over a bite.
        let host = (0..boxes.len()).find(|&i| boxes[i].aabb().contains(behind));
        if let Some(c) = w.chipped.iter().find(|c| Some(c.index) == host) {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = d.center + d.right * sx + d.up * sy - d.normal * 0.01;
                assert!(
                    c.pieces.iter().any(|x| x.contains(p)),
                    "{d:?} hangs over a bite"
                );
            }
        }
        assert!(d.right.dot(d.normal).abs() < 1e-5 && d.up.dot(d.normal).abs() < 1e-5);
        assert!(d.right.cross(d.up).normalize().abs_diff_eq(d.normal, 1e-4));
    }
    for r in &w.rubble {
        let b = r.bounds();
        let floor = top_below(&colliders, r.center).expect("rubble lies on a floor");
        assert!(b.max.y <= floor + RUBBLE_RISE + 1e-5, "{r:?}");
        assert!((b.min.y - floor).abs() < 1e-4, "{r:?} rests on the floor");
        for (x, z) in [
            (b.min.x, b.min.z),
            (b.min.x, b.max.z),
            (b.max.x, b.min.z),
            (b.max.x, b.max.z),
        ] {
            let below = top_below(&colliders, v(x, r.center.y, z));
            assert_eq!(below, Some(floor), "{r:?} hangs over an edge");
        }
        let lifted = Aabb {
            min: b.min + Vec3::Y * 0.002,
            max: b.max,
        };
        assert!(
            !all.iter().any(|x| overlaps(x, &lifted)),
            "{r:?} sinks into a box"
        );
        assert!(
            !clear.iter().any(|c| overlaps_xz(c, &b)),
            "{r:?} lies in the way"
        );
    }
}

#[test]
fn a_decal_is_one_quad_on_its_quarter_of_the_atlas() {
    let d = Decal {
        stain: Stain::Hole,
        center: v(1.0, 2.0, 0.5),
        normal: Vec3::Z,
        right: Vec3::X * 0.2,
        up: Vec3::Y * 0.1,
        variant: 3,
        mirror: false,
    };
    let m = decal_mesh(&[&d]);
    assert_eq!(m.positions[0], [0.8, 1.9, 0.5]);
    assert_eq!(m.positions[2], [1.2, 2.1, 0.5]);
    assert_eq!(m.uvs, vec![[0.5, 1.0], [1.0, 1.0], [1.0, 0.5], [0.5, 0.5]]);
    assert_eq!(m.tangents[0], [1.0, 0.0, 0.0, 1.0]);
    let p = |i: usize| Vec3::from_array(m.positions[m.indices[i] as usize]);
    assert!(
        (p(1) - p(0))
            .cross(p(2) - p(0))
            .normalize()
            .abs_diff_eq(Vec3::Z, 1e-6)
    );
    // Mirrored: the texture runs the other way, the quad stays.
    let flipped = decal_mesh(&[&Decal {
        mirror: true,
        variant: 0,
        ..d
    }]);
    assert_eq!(flipped.positions, m.positions);
    assert_eq!(flipped.uvs[0], [0.5, 0.5]);
    assert_eq!(flipped.uvs[1], [0.0, 0.5]);
    assert_eq!(flipped.tangents[0], [-1.0, 0.0, 0.0, -1.0]);
    let two = decal_mesh(&[&d, &d]);
    assert_eq!(two.indices[6..], [4, 5, 6, 4, 6, 7]);
}

#[test]
fn both_missions_show_every_kind_of_wear() {
    let mut all = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let w = &s.wear;
        assert!(!w.chipped.is_empty() && !w.rubble.is_empty(), "{id}");
        assert!(stains(w).len() >= 4, "{id}: {:?}", stains(w));
        // Few entities and a small vertex count keep the frame budget.
        assert!(w.decals.len() < 700 && w.rubble.len() < 500, "{id}");
        all.extend(stains(w));
        assert_drawn_only(&s.boxes, &keep_clear(&s), w);
        // Moss and rubble lie under the open sky: no box above them (a cap
        // may overhang the wall face, so moss is checked 0.3 m out).
        let moss = w
            .decals
            .iter()
            .filter(|d| d.stain == Stain::Moss)
            .map(|d| d.center + d.normal * 0.3);
        for p in moss.chain(w.rubble.iter().map(|r| r.center)) {
            assert!(!under_a_roof(&s.boxes, p), "{id}: {p} is indoors");
        }
    }
    all.sort();
    all.dedup();
    assert_eq!(all, Stain::ALL.to_vec());
}

#[test]
fn the_same_level_weathers_the_same_way() {
    let s = scene(MissionId::Mansion);
    let seed = seed_of(&s.layout.name);
    assert_eq!(seed, crate::textures::wear::fnv1a(s.layout.name.as_bytes()));
    assert_eq!(plan(&s.boxes, &keep_clear(&s), seed), s.wear);
    assert_ne!(plan(&s.boxes, &keep_clear(&s), seed ^ 1), s.wear);
}

#[test]
fn rubble_keeps_clear_of_doors_ladders_items_and_props() {
    let s = scene(MissionId::Warehouse);
    let clear = keep_clear(&s);
    for d in &s.doors {
        assert!(
            clear.iter().any(|c| c.contains(d.opening.center())),
            "{}",
            d.id
        );
    }
    for l in &s.ladders {
        assert!(clear.iter().any(|c| c.contains(l.center())));
    }
    for i in &s.items {
        let p = crate::mission_level::convert::to_vec(i.pos);
        assert!(
            clear
                .iter()
                .any(|c| c.contains_xz(p) && c.min.x < p.x - 0.4)
        );
    }
}

#[test]
fn an_old_yard_wall_rusts_under_its_iron_and_crumbles_at_its_foot() {
    let boxes = yard_wall(Look::Stone);
    let w = plan(&boxes, &[], 7);
    assert_drawn_only(&boxes, &[], &w);
    for stain in [
        Stain::Streak,
        Stain::Damp,
        Stain::Moss,
        Stain::Crack,
        Stain::Hole,
    ] {
        assert!(stains(&w).contains(&stain), "{stain:?}");
    }
    assert!(
        !stains(&w).contains(&Stain::Plaster),
        "stone has no plaster"
    );
    // The streak hangs under the plate.
    let streak = w.decals.iter().find(|d| d.stain == Stain::Streak).unwrap();
    assert!((streak.center.x - 2.0).abs() < 1e-4);
    assert!((streak.center.y + streak.up.y - 1.6).abs() < 0.02);
    assert!(streak.normal.abs_diff_eq(Vec3::Z, 1e-6));
    // Only the cap is chipped; the wall and the plate keep their shape.
    assert_eq!(
        w.chipped.iter().map(|c| c.index).collect::<Vec<_>>(),
        vec![2]
    );
    assert_ne!(w.rubble.len(), 0);
    assert!(w.rubble.iter().all(|r| r.center.y > 0.0));
    // Rubble stays out of a cleared strip.
    let strip = aabb(v(-30.0, -1.0, -10.0), v(30.0, 4.0, 10.0));
    assert_eq!(plan(&boxes, &[strip], 7).rubble.len(), 0);
    assert_eq!(plan(&boxes, &[strip], 7).decals, w.decals);
}

#[test]
fn indoors_there_is_no_moss_and_no_rubble_and_plaster_falls_off() {
    let mut boxes = yard_wall(Look::Plaster);
    boxes.push(solid(v(-30.0, 3.0, -10.0), v(30.0, 3.2, 10.0), Look::Oak));
    let w = plan(&boxes, &[], 7);
    assert_drawn_only(&boxes, &[], &w);
    assert!(stains(&w).contains(&Stain::Plaster));
    assert!(stains(&w).contains(&Stain::Damp));
    assert!(!stains(&w).contains(&Stain::Moss));
    assert!(
        !stains(&w).contains(&Stain::Hole),
        "plaster walls lose plaster, not stones"
    );
    assert_eq!(w.rubble.len(), 0);
}

#[test]
fn a_wall_without_floor_or_a_covered_face_gets_no_stains_there() {
    // No ground: nothing at the foot, the cap still chips.
    let mut boxes = yard_wall(Look::Stone);
    boxes.remove(0);
    boxes.remove(2);
    let w = plan(&boxes, &[], 7);
    assert!(w.decals.is_empty() && w.rubble.is_empty());
    assert_eq!(w.chipped.len(), 1);
    // Panelling over both faces hides them.
    let mut boxes = yard_wall(Look::Plaster);
    boxes.push(deco(v(-20.0, 0.0, -0.05), v(20.0, 3.0, 0.0), Look::Oak));
    boxes.push(deco(v(-20.0, 0.0, 0.5), v(20.0, 3.0, 0.55), Look::Oak));
    let w = plan(&boxes, &[], 7);
    assert!(w.decals.is_empty(), "{:?}", w.decals.first());
    // Turned, colliding, short or thick boxes are no walls and no caps.
    let mut odd = vec![solid(
        v(-30.0, -0.3, -10.0),
        v(30.0, 0.0, 10.0),
        Look::Cobble,
    )];
    odd.push(solid(v(0.0, 0.0, 0.0), v(12.0, 3.0, 3.0), Look::Stone));
    // Trim buried in a block has no open side to chip.
    odd.push(deco(v(0.5, 0.5, 1.0), v(11.5, 1.0, 1.3), Look::StoneTrim));
    odd.push(solid(v(5.0, 0.0, 0.0), v(5.3, 0.2, 9.0), Look::StoneTrim));
    odd.push(SceneBox {
        rotation: Quat::from_rotation_y(0.3),
        ..deco(v(-9.0, 0.0, 0.0), v(-4.0, 0.2, 0.4), Look::StoneTrim)
    });
    odd.push(deco(v(-9.0, 0.0, 4.0), v(-4.0, 0.2, 4.4), Look::Oak));
    let w = plan(&odd, &[], 7);
    assert!(w.chipped.is_empty() && w.decals.is_empty(), "{w:?}");
}

#[test]
fn only_straight_stone_trim_and_plaster_boxes_are_walls() {
    let wall = solid(v(0.0, 0.0, 0.0), v(4.0, 3.0, 0.5), Look::Stone);
    assert_eq!(wall_like(&wall), Some((Look::Stone, wall.aabb(), true)));
    let across = solid(v(0.0, 0.0, 0.0), v(0.5, 3.0, 4.0), Look::Plaster);
    assert_eq!(
        wall_like(&across),
        Some((Look::Plaster, across.aabb(), false))
    );
    let turned = SceneBox {
        rotation: Quat::from_rotation_y(0.3),
        ..wall
    };
    let oak = SceneBox {
        look: Some(Look::Oak),
        ..wall
    };
    let blocker = SceneBox { look: None, ..wall };
    let short = solid(v(0.0, 0.0, 0.0), v(0.4, 3.0, 0.4), Look::Stone);
    let thick = solid(v(0.0, 0.0, 0.0), v(4.0, 3.0, 1.2), Look::Stone);
    let low = solid(v(0.0, 0.0, 0.0), v(4.0, 0.3, 0.5), Look::StoneTrim);
    for b in [turned, oak, blocker, short, thick, low] {
        assert_eq!(wall_like(&b), None, "{b:?}");
    }
}

#[test]
fn iron_at_the_end_of_a_wall_leaves_no_streak_past_it() {
    let mut boxes = yard_wall(Look::Stone);
    // A plate whose streak would reach past the end, one beyond the end.
    boxes.push(deco(v(19.9, 1.6, 0.5), v(20.0, 1.9, 0.52), Look::Iron));
    boxes.push(deco(v(20.2, 1.6, 0.5), v(20.4, 1.9, 0.52), Look::Iron));
    let w = plan(&boxes, &[], 7);
    let streaks: Vec<f32> = w
        .decals
        .iter()
        .filter(|d| d.stain == Stain::Streak)
        .map(|d| d.center.x)
        .collect();
    assert_eq!(streaks.len(), 1, "{streaks:?}");
    assert!((streaks[0] - 2.0).abs() < 1e-4);
}

#[test]
fn stains_never_cover_a_chipped_bite() {
    let mut boxes = yard_wall(Look::Stone);
    // A plinth on the open side, reaching down through the ground.
    boxes.push(deco(
        v(-20.0, -0.3, 0.49),
        v(20.0, 0.6, 0.57),
        Look::StoneTrim,
    ));
    let w = plan(&boxes, &[], 7);
    assert_drawn_only(&boxes, &[], &w);
    assert!(
        w.chipped.iter().any(|c| c.index == 4),
        "the plinth is chipped"
    );
    let on_plinth = w
        .decals
        .iter()
        .filter(|d| (d.center.z - 0.57).abs() < 0.01)
        .count();
    assert!(on_plinth > 0, "the plinth carries stains");
}
