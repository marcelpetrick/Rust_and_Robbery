// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weathering planner.
#![allow(clippy::many_single_char_names, clippy::similar_names)] // Geometry: a, b, d, l, n, p, s, w, y.

use super::*;
use crate::mission_level::convert::{build_scene, top_below};
use crate::mission_level::dress::Theme;
use crate::mission_level::scene::{aabb, overlaps, overlaps_xz, v};
use crate::models::PropKind;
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
        stuff: look.stuff(),
        casts_shadow: true,
    }
}

fn deco(a: Vec3, b: Vec3, look: Look) -> SceneBox {
    SceneBox {
        collide: false,
        ..solid(a, b, look)
    }
}

/// The site of bare boxes.
fn site(boxes: &[SceneBox]) -> Site<'_> {
    Site {
        boxes,
        ..Site::default()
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
    if !w.cracks.is_empty() {
        s.push(Stain::Crack);
    }
    s.sort();
    s.dedup();
    s
}

fn volume(a: &Aabb) -> f32 {
    let s = a.max - a.min;
    s.x * s.y * s.z
}

/// The thin box in front of a stain that a prop or a leaf would hide.
fn shadow(b: &Aabb, n: Vec3) -> Aabb {
    Aabb {
        min: b.min.min(b.min + n * 0.4),
        max: b.max.max(b.max + n * 0.4),
    }
}

/// The boxes of every piece of every crack.
fn crack_boxes(w: &Weathering) -> Vec<(Aabb, Vec3)> {
    w.cracks
        .iter()
        .flat_map(|c| {
            c.points.windows(2).map(|p| {
                let flat = Vec3::ONE - c.normal.abs();
                let reach = flat * CRACK_HALF_WIDTH;
                (
                    Aabb {
                        min: p[0].min(p[1]) - reach,
                        max: p[0].max(p[1]) + reach,
                    },
                    c.normal,
                )
            })
        })
        .collect()
}

/// Checks that `w` draws only and keeps to its places.
fn assert_drawn_only(site: &Site, w: &Weathering) {
    let boxes = site.boxes;
    let all: Vec<Aabb> = boxes.iter().map(SceneBox::aabb).collect();
    let colliders: Vec<Aabb> = boxes
        .iter()
        .filter(|b| b.collide)
        .map(SceneBox::aabb)
        .collect();
    for c in &w.chipped {
        let b = &boxes[c.index];
        assert!(!b.collide, "only boxes that never collide are chipped");
        let whole = b.aabb();
        let left: f32 = c.pieces.iter().map(volume).sum();
        assert!(left < volume(&whole) - 1e-4 && left > volume(&whole) * 0.2);
        for p in &c.pieces {
            assert!(whole.contains(p.min) && whole.contains(p.max), "{p:?}");
        }
    }
    for c in &w.notched {
        let b = &boxes[c.index];
        assert!(
            b.collide && b.look == Some(Look::Stone),
            "a stone wall crumbles"
        );
        let whole = b.aabb();
        let left: f32 = c.pieces.iter().map(volume).sum();
        assert!(left < volume(&whole) - 1e-4);
        // Below the deepest notch the wall is whole.
        let s = whole.max - whole.min;
        for i in 0..400 {
            let f = Vec3::new(
                (i % 20) as f32 / 19.0,
                (i / 20 % 5) as f32 / 4.0,
                (i / 100) as f32 / 3.0,
            );
            let p = whole.min
                + s * f * Vec3::new(1.0, 0.0, 1.0)
                + Vec3::Y * ((s.y - NOTCH_DEPTH - 0.002) * f.y);
            let p = p.clamp(whole.min + 1e-4, whole.max - 1e-4);
            assert!(
                c.pieces.iter().any(|x| x.contains(p)),
                "{p} is notched too deep"
            );
        }
        // Every floor beside it lies far below the notch.
        for side in [-1.0f32, 1.0] {
            let along_x = s.x >= s.z;
            let face = Face::of(&whole, along_x, side);
            for k in 0..=10 {
                let l = face.l0 + (face.l1 - face.l0) * k as f32 / 10.0;
                let p = face.at(l, whole.max.y - 0.01, 0.6);
                if let Some(t) = top_below(&colliders, p) {
                    let notched = c
                        .pieces
                        .iter()
                        .all(|x| !x.contains(face.at(l, whole.max.y - 0.005, -0.01)));
                    assert!(
                        !notched || t <= whole.max.y - NOTCH_DEPTH - NOTCH_ABOVE,
                        "a notch at {l} is in reach of a floor at {t}"
                    );
                }
            }
        }
    }
    let turned: Vec<&SceneBox> = boxes
        .iter()
        .filter(|b| b.rotation != Quat::IDENTITY)
        .collect();
    // The box a stain lies on holds all four of its corners.
    let pieces_of = |corners: [Vec3; 4]| {
        let host = (0..boxes.len()).find(|&i| corners.iter().all(|&p| boxes[i].aabb().contains(p)));
        w.drawn_in_pieces().find(|c| Some(c.index) == host)
    };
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
        assert!(
            !site
                .covers
                .iter()
                .any(|c| overlaps(c, &shadow(&d.bounds(), d.normal))),
            "{d:?} lies behind a prop or a door leaf"
        );
        // The face behind it is a box face.
        let behind = d.center - d.normal * 0.02;
        assert!(all.iter().any(|b| b.contains(behind)), "{d:?} floats");
        // On a box drawn in pieces, no corner lies over a bite.
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(sx, sy)| d.center + d.right * sx + d.up * sy - d.normal * 0.02);
        if let Some(c) = pieces_of(corners) {
            for p in corners {
                assert!(
                    c.pieces.iter().any(|x| x.contains(p)),
                    "{d:?} hangs over a bite"
                );
            }
        }
        assert!(d.right.dot(d.normal).abs() < 1e-5 && d.up.dot(d.normal).abs() < 1e-5);
        assert!(d.right.cross(d.up).normalize().abs_diff_eq(d.normal, 1e-4));
        assert!(
            d.alpha > 0.0 && d.alpha <= 1.0 && d.shade > 0.5 && d.shade < 1.2,
            "{d:?}"
        );
    }
    for (b, n) in crack_boxes(w) {
        let flat = boxes.iter().filter(|x| x.rotation == Quat::IDENTITY);
        assert!(
            !flat.map(SceneBox::aabb).any(|x| overlaps(&x, &b)),
            "{b:?} is covered"
        );
        assert!(
            !site.covers.iter().any(|c| overlaps(c, &shadow(&b, n))),
            "{b:?} is hidden"
        );
        let behind = b.center() - n * 0.02;
        assert!(all.iter().any(|x| x.contains(behind)), "{b:?} floats");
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
            !site.clear.iter().any(|c| overlaps_xz(c, &b)),
            "{r:?} lies in the way"
        );
    }
}

#[test]
fn a_decal_is_one_quad_on_its_cell_of_the_atlas_in_its_wall_tone() {
    let d = Decal {
        stain: Stain::Hole,
        center: v(1.0, 2.0, 0.5),
        normal: Vec3::Z,
        right: Vec3::X * 0.2,
        up: Vec3::Y * 0.1,
        variant: 3,
        mirror: false,
        look: Look::Stone,
        shade: 0.5,
        alpha: 0.75,
    };
    let tones = Tones::default();
    let (m, colours) = decal_mesh(&[d], &[], &tones);
    let (min, max) = Stain::Hole.uv_rect(3);
    assert_eq!(m.positions[0], [0.8, 1.9, 0.5]);
    assert_eq!(m.positions[2], [1.2, 2.1, 0.5]);
    assert_eq!(
        m.uvs,
        vec![
            [min.x, max.y],
            [max.x, max.y],
            [max.x, min.y],
            [min.x, min.y]
        ]
    );
    assert_eq!(m.tangents[0], [1.0, 0.0, 0.0, 1.0]);
    let p = |i: usize| Vec3::from_array(m.positions[m.indices[i] as usize]);
    assert!(
        (p(1) - p(0))
            .cross(p(2) - p(0))
            .normalize()
            .abs_diff_eq(Vec3::Z, 1e-6)
    );
    // The stone tone at half brightness, in linear colour, and the alpha.
    let want = Color::srgb(0.275, 0.235, 0.18).to_linear();
    assert_eq!(colours.len(), 4);
    assert!((colours[0][0] - want.red).abs() < 1e-4 && (colours[0][2] - want.blue).abs() < 1e-4);
    assert!((colours[3][3] - 0.75).abs() < 1e-6);
    // Mirrored: the texture runs the other way, the quad stays.
    let (flipped, _) = decal_mesh(&[Decal { mirror: true, ..d }], &[], &tones);
    assert_eq!(flipped.positions, m.positions);
    assert_eq!(flipped.uvs[0], [max.x, max.y]);
    assert_eq!(flipped.uvs[1], [min.x, max.y]);
    assert_eq!(flipped.tangents[0], [-1.0, 0.0, 0.0, -1.0]);
    let (two, _) = decal_mesh(&[d, d], &[], &tones);
    assert_eq!(two.indices[6..], [4, 5, 6, 4, 6, 7]);
    // Plaster walls lend their own tone; moss, rust and fallen plaster
    // bring their colour; a repair is a greyer stone.
    let on = |stain, look| {
        Decal {
            stain,
            look,
            shade: 1.0,
            ..d
        }
        .colour(&tones)
    };
    let plaster = Color::srgb(0.62, 0.6, 0.55).to_linear();
    assert!((on(Stain::Damp, Look::Plaster)[1] - plaster.green).abs() < 1e-4);
    assert_eq!(on(Stain::Moss, Look::Stone)[..3], [1.0; 3]);
    assert_eq!(on(Stain::Streak, Look::Stone)[..3], [1.0; 3]);
    assert_eq!(on(Stain::Plaster, Look::Plaster)[..3], [1.0; 3]);
    let repair = on(Stain::Repair, Look::Stone);
    let stone = on(Stain::Wash, Look::Stone);
    assert!(
        repair[0] < stone[0] && repair[2] > stone[2],
        "{repair:?} {stone:?}"
    );
}

#[test]
fn a_crack_is_a_thin_strip_along_its_path() {
    let c = Crack {
        points: vec![v(0.0, 2.0, 0.5), v(0.0, 1.5, 0.5), v(0.5, 1.5, 0.5)],
        normal: Vec3::Z,
        variant: 2,
        look: Look::Plaster,
        alpha: 0.8,
    };
    let (m, colours) = decal_mesh(&[], std::slice::from_ref(&c), &Tones::default());
    assert_eq!(m.positions.len(), 6);
    assert_eq!(m.indices, vec![0, 2, 3, 0, 3, 1, 2, 4, 5, 2, 5, 3]);
    // Two vertices a crack's width apart at every point.
    let a = Vec3::from_array(m.positions[0]);
    let b = Vec3::from_array(m.positions[1]);
    assert!(((a - b).length() - 2.0 * CRACK_HALF_WIDTH).abs() < 1e-5);
    assert!((a.x.abs() - CRACK_HALF_WIDTH).abs() < 1e-5);
    // The texture runs along the path: a quarter of the 2 m strip per
    // half metre.
    let (min, max) = Stain::Crack.uv_rect(2);
    assert!((m.uvs[0][0] - min.x).abs() < 1e-6);
    assert!((m.uvs[2][0] - (min.x + (max.x - min.x) * 0.25)).abs() < 1e-6);
    assert!((m.uvs[4][0] - (min.x + (max.x - min.x) * 0.5)).abs() < 1e-6);
    assert_eq!((m.uvs[0][1], m.uvs[1][1]), (max.y, min.y));
    assert!(colours.iter().all(|c| (c[3] - 0.8).abs() < 1e-6));
    let (none, _) = decal_mesh(
        &[],
        &[Crack {
            points: vec![],
            ..c
        }],
        &Tones::default(),
    );
    assert_eq!(none.indices.len(), 0);
}

#[test]
fn both_missions_show_every_kind_of_wear() {
    let mut all = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let w = &s.wear;
        assert!(!w.chipped.is_empty() && !w.rubble.is_empty(), "{id}");
        assert!(stains(w).len() >= 7, "{id}: {:?}", stains(w));
        // A small vertex count keeps the frame budget.
        assert!(
            w.decals.len() < 2500 && w.rubble.len() < 600,
            "{id}: {}",
            w.decals.len()
        );
        all.extend(stains(w));
        assert_drawn_only(&Site::of(&s), w);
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
    assert_eq!(plan(&Site::of(&s), seed), s.wear);
    assert_ne!(plan(&Site::of(&s), seed ^ 1), s.wear);
}

#[test]
fn the_yard_ages_like_the_missions() {
    use crate::textures::Mat;
    let bp = crate::level::blueprint::practice_yard();
    let boxes = blueprint_boxes(&bp);
    assert_eq!(
        boxes.len(),
        bp.solids.len() + bp.blockers.len() + bp.trunks().count()
    );
    let site = blueprint_site(&bp, &boxes);
    assert_eq!(site.openings.len(), bp.doors.len());
    let w = plan(&site, seed_of(&bp.layout.name));
    assert_drawn_only(&site, &w);
    assert_eq!(w, plan(&site, seed_of(&bp.layout.name)));
    let kinds = stains(&w);
    for stain in [
        Stain::Wash,
        Stain::Damp,
        Stain::Moss,
        Stain::Rain,
        Stain::Hole,
    ] {
        assert!(kinds.contains(&stain), "{stain:?} in {kinds:?}");
    }
    assert!(w.decals.len() > 60, "{}", w.decals.len());
    assert!(!w.rubble.is_empty() && !w.chipped.is_empty());
    // The 5 m outer walls crumble at the top, under their caps.
    assert!(w.notched.len() >= 2, "{}", w.notched.len());
    // Only boxes of the yard's own solids are drawn in pieces.
    assert!(w.drawn_in_pieces().all(|c| c.index < bp.solids.len()));
    // The rampart (2.4 m thick, 3.75 m high) carries stains.
    let rampart = aabb(v(17.6, 0.0, -8.0), v(20.0, 3.75, 4.0));
    assert!(
        w.decals
            .iter()
            .any(|d| rampart.contains(d.center - d.normal * 0.02))
    );
    // Every material of the yard maps to a look the planner knows.
    assert_eq!(look_of(Mat::Limestone), Look::Stone);
    assert_eq!(look_of(Mat::StoneTrim), Look::StoneTrim);
    assert_eq!(look_of(Mat::Plaster), Look::Plaster);
    assert_eq!(look_of(Mat::OakDark), Look::Timber);
    assert_eq!(look_of(Mat::RustyIron), Look::Iron);
    assert_eq!(look_of(Mat::Iron), Look::Iron);
    assert_eq!(look_of(Mat::Cobble), Look::Cobble);
    assert_eq!(look_of(Mat::Ground), Look::Earth);
    assert_eq!(look_of(Mat::Straw), Look::Straw);
    assert_eq!(look_of(Mat::Oak), Look::Oak);
}

/// Triangles the weathering adds to a level: two per stain quad and per
/// piece of a crack, ten per stone (its bottom is never drawn), those of
/// the mesh of each box drawn in pieces, less the twelve of the whole box
/// it replaces.
fn wear_triangles(w: &Weathering) -> usize {
    let cracks: usize = w.cracks.iter().map(|c| 2 * (c.points.len() - 1)).sum();
    let pieces: usize = w
        .drawn_in_pieces()
        .map(|c| pieces_mesh(&c.pieces, 1.0, false).indices.len() / 3 - 12)
        .sum();
    2 * w.decals.len() + cracks + 10 * w.rubble.len() + pieces
}

/// Triangles of a level without its wear: its boxes and its models.
fn level_triangles(boxes: &[SceneBox], models: &[(crate::models::PropKind, usize)]) -> usize {
    let mut built: HashMap<String, usize> = HashMap::new();
    let mut sum = 12 * boxes.iter().filter(|b| b.look.is_some()).count();
    for (kind, count) in models {
        let tris = *built.entry(format!("{kind:?}")).or_insert_with(|| {
            crate::models::build(*kind)
                .pieces
                .iter()
                .map(|(_, m)| m.indices.len() / 3)
                .sum()
        });
        sum += tris * count;
    }
    sum
}

/// Triangles of the round props: `cylinders` and `balls` as the
/// spawner meshes them.
fn round_triangles(cylinders: usize, balls: usize) -> usize {
    let tris = |m: Mesh| m.indices().map_or(0, |i| i.len() / 3);
    cylinders * tris(Cylinder::new(0.1, 1.0).into()) + balls * tris(Sphere::new(0.1).into())
}

#[test]
fn the_wear_adds_at_most_five_percent_triangles_to_every_level() {
    use crate::level::blueprint::Prop;
    let count = |kinds: Vec<crate::models::PropKind>| {
        let mut out: Vec<(crate::models::PropKind, usize)> = Vec::new();
        for k in kinds {
            match out.iter_mut().find(|(o, _)| *o == k) {
                Some(e) => e.1 += 1,
                None => out.push((k, 1)),
            }
        }
        out
    };
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let models = count(
            s.props
                .iter()
                .filter_map(|p| match *p {
                    SceneProp::Model { kind, .. } => Some(kind),
                    _ => None,
                })
                .collect(),
        );
        let round = round_triangles(
            s.props
                .iter()
                .filter(|p| matches!(p, SceneProp::Cylinder { .. }))
                .count(),
            s.props
                .iter()
                .filter(|p| matches!(p, SceneProp::Ball { .. }))
                .count(),
        );
        let level = level_triangles(&s.boxes, &models) + round;
        let wear = wear_triangles(&s.wear);
        // The rolls of the lead roof count against the same budget.
        let rolls = s.seams.len() * crate::mission_level::roof::SEAM_TRIANGLES;
        assert_eq!(rolls > 0, id == MissionId::Warehouse, "{id}");
        assert!(
            (wear + rolls) * 20 <= level,
            "{id}: {wear} and {rolls} of {level}"
        );
        assert!(wear > 1000, "{id}: {wear}");
    }
    let bp = crate::level::blueprint::practice_yard();
    let boxes = blueprint_boxes(&bp);
    let w = plan(&blueprint_site(&bp, &boxes), seed_of(&bp.layout.name));
    let mut kinds: Vec<crate::models::PropKind> = bp
        .props
        .iter()
        .filter_map(|p| match *p {
            crate::level::blueprint::Prop::Model { kind, .. } => Some(kind),
            _ => None,
        })
        .collect();
    kinds.extend(bp.plants.iter().map(crate::models::foliage::prop_kind));
    let round = round_triangles(
        bp.props
            .iter()
            .filter(|p| matches!(p, Prop::Cylinder { .. }))
            .count(),
        bp.props
            .iter()
            .filter(|p| matches!(p, Prop::Ball { .. }))
            .count(),
    );
    let (level, wear) = (
        level_triangles(&boxes, &count(kinds)) + round,
        wear_triangles(&w),
    );
    assert!(wear * 20 <= level, "yard: {wear} of {level}");
}

#[test]
fn a_piece_face_against_another_piece_is_not_drawn() {
    let tris = |pieces: &[Aabb]| pieces_mesh(pieces, 1.0, false).indices.len() / 3;
    let lone = aabb(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0));
    assert_eq!(tris(&[lone]), 12);
    let m = pieces_mesh(&[lone], 1.0, false);
    assert!(m.positions.contains(&[1.0, 1.0, 1.0]), "in world space");
    assert_eq!(m.positions.len(), 24);
    // Two equal boxes side by side: the face between them goes, twice.
    let next = aabb(v(1.0, 0.0, 0.0), v(2.0, 1.0, 1.0));
    assert_eq!(tris(&[lone, next]), 20);
    // A small box on a big one: only the small one's bottom is hidden.
    let big = aabb(v(0.0, 0.0, 0.0), v(2.0, 2.0, 2.0));
    let small = aabb(v(0.5, 2.0, 0.5), v(1.5, 3.0, 1.5));
    assert_eq!(tris(&[big, small]), 22);
    let top = pieces_mesh(&[big, small], 1.0, false);
    let facing = |y: f32| top.normals.iter().filter(|n| n[1] * y > 0.5).count();
    assert_eq!(facing(1.0), 8, "both tops");
    assert_eq!(facing(-1.0), 4, "the big box's bottom only");
    assert!(
        top.indices
            .iter()
            .all(|&i| (i as usize) < top.positions.len())
    );
    // After the faces are numbered again every triangle still turns out.
    for mesh in [&m, &top, &pieces_mesh(&[lone, next], 1.0, false)] {
        assert!(outward(mesh));
    }
    // The check sees a triangle turned inwards.
    let mut inward = top.clone();
    inward.indices[3..6].swap(1, 2);
    assert!(!outward(&inward));
}

/// Every triangle of `mesh` turns its front (its corners anticlockwise)
/// along the normal of its first corner.
fn outward(mesh: &MeshData) -> bool {
    mesh.indices.chunks(3).all(|t| {
        let p = |i: u32| Vec3::from_array(mesh.positions[i as usize]);
        let n = Vec3::from_array(mesh.normals[t[0] as usize]);
        (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(n) > 0.0
    })
}

#[test]
fn every_rubble_stone_lies_clear_of_the_props_and_items_of_the_missions() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let mut models = HashMap::new();
        let props: Vec<Aabb> = s
            .props
            .iter()
            .filter_map(|p| prop_bounds(p, &mut models))
            .collect();
        assert!(!s.wear.rubble.is_empty(), "{id}");
        for r in &s.wear.rubble {
            let b = r.bounds();
            assert!(!props.iter().any(|p| overlaps_xz(p, &b)), "{id}: {r:?}");
            for i in &s.items {
                let p = crate::mission_level::convert::to_vec(i.pos);
                assert!(!grown(&b, 0.15).contains_xz(p), "{id}: {r:?}");
            }
        }
    }
}

#[test]
fn rubble_keeps_clear_of_doors_ladders_items_and_props() {
    let s = scene(MissionId::Warehouse);
    let clear = Site::of(&s).clear;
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
fn no_stain_lies_behind_a_tapestry_a_shelf_or_a_door_leaf() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let w = &s.wear;
        let mut cache = HashMap::new();
        let mut hiders: Vec<Aabb> = s
            .boxes
            .iter()
            .filter(|b| matches!(b.look, Some(Look::Carpet | Look::CarpetBorder)))
            .map(SceneBox::aabb)
            .collect();
        let shelves = s.props.iter().filter_map(|p| match *p {
            SceneProp::Model { kind, at, yaw } if matches!(kind, PropKind::Shelf { .. }) => {
                Some(model_bounds(kind, at, yaw, &mut cache))
            }
            _ => None,
        });
        let count = hiders.len();
        hiders.extend(shelves);
        assert!(
            hiders.len() > count || id == MissionId::Warehouse,
            "{id} has shelves"
        );
        // Every leaf, shut or swung open flat beside its opening.
        for d in &s.doors {
            let swing = door_swing(&d.opening);
            for leaf in &d.leaves {
                let b = model_bounds(leaf.kind, leaf.at, leaf.yaw, &mut cache);
                assert!(
                    overlaps(&swing, &b) || d.open,
                    "{id}: {} leaf lies in its swing",
                    d.id
                );
                hiders.push(b);
            }
            hiders.push(swing);
        }
        assert!(
            count > 0 || id == MissionId::Warehouse,
            "{id} has tapestries"
        );
        let patches = w
            .decals
            .iter()
            .map(|d| (d.bounds(), d.normal))
            .chain(crack_boxes(w));
        for (b, n) in patches {
            let reach = shadow(&b, n);
            assert!(
                !hiders.iter().any(|h| overlaps(h, &reach)),
                "{id}: {b:?} lies behind or under something"
            );
        }
    }
}

#[test]
fn planters_and_steps_carry_no_stain() {
    let s = scene(MissionId::Mansion);
    let small: Vec<Aabb> = s
        .boxes
        .iter()
        .map(SceneBox::aabb)
        .filter(|b| {
            let d = b.max - b.min;
            d.x.max(d.z) < 1.0
        })
        .collect();
    assert_ne!(small.len(), 0);
    for d in &s.wear.decals {
        let behind = d.center - d.normal * 0.02;
        assert!(
            !small.iter().any(|b| b.contains(behind)),
            "{d:?} lies on a planter"
        );
    }
    let planter = solid(v(0.0, 0.0, 0.0), v(0.8, 0.7, 0.8), Look::StoneTrim);
    assert_eq!(wall_like(&planter), None);
}

#[test]
fn every_long_wall_ages_with_quiet_parts_left() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let w = &s.wear;
        let all: Vec<Solid> = s.boxes.iter().map(Solid::of).collect();
        let site = Site::of(&s);
        let hosts = hosts(&site, &all, w);
        let (mut long, mut aged, mut covered, mut length) = (0, 0, 0.0, 0.0);
        for h in &hosts {
            let f = &h.face;
            let mid = f32::midpoint(f.l0, f.l1);
            let tall = h.bounds.max.y - h.bounds.min.y >= 2.0;
            if f.l1 - f.l0 < 6.0 || !tall || h.floor_at(mid).is_none() {
                continue;
            }
            long += 1;
            let on: Vec<&Decal> = w
                .decals
                .iter()
                .filter(|d| {
                    let behind = d.center - d.normal * 0.02;
                    d.normal.abs_diff_eq(f.normal(), 1e-4) && h.bounds.contains(behind)
                })
                .collect();
            let broad = |d: &&&Decal| {
                matches!(
                    d.stain,
                    Stain::Wash | Stain::Damp | Stain::Rain | Stain::Plaster
                )
            };
            if on.iter().any(|d| broad(&d)) {
                aged += 1;
            }
            // How much of the foot is damp, where the face stands on its floor.
            if h.floor_at(mid).is_none_or(|fl| fl < h.bounds.min.y - 0.05) {
                continue;
            }
            let cells = ((f.l1 - f.l0) / 0.1) as usize;
            for c in 0..cells {
                let l = f.l0 + 0.05 + 0.1 * c as f32;
                let p = f.at(l, 0.0, 0.0);
                let wet = on.iter().any(|d| {
                    d.stain == Stain::Damp
                        && (d.center - p).dot(d.right.normalize()).abs() < d.right.length()
                });
                covered += f32::from(u8::from(wet));
                length += 1.0;
            }
        }
        assert!(long > 4, "{id}: {long}");
        // Panels of half-timbering stay quiet: three walls in four age.
        assert!(
            aged * 4 >= long * 3,
            "{id}: {aged} of {long} long walls aged"
        );
        // On average over the long walls, not on each one.
        let share = covered / length;
        assert!(
            (0.3..0.9).contains(&share),
            "{id}: damp on {share} of the feet"
        );
    }
}

#[test]
fn an_old_yard_wall_ages_crumbles_and_drops_its_stones() {
    let boxes = yard_wall(Look::Stone);
    let s = site(&boxes);
    let w = plan(&s, 7);
    assert_drawn_only(&s, &w);
    for stain in [
        Stain::Wash,
        Stain::Streak,
        Stain::Damp,
        Stain::Moss,
        Stain::Rain,
        Stain::Corner,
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
    // The cap is chipped and cut where the top crumbled; the wall is drawn
    // notched; the plate keeps its shape.
    assert_eq!(
        w.chipped.iter().map(|c| c.index).collect::<Vec<_>>(),
        vec![2]
    );
    assert_eq!(
        w.notched.iter().map(|c| c.index).collect::<Vec<_>>(),
        vec![1]
    );
    assert_ne!(w.rubble.len(), 0);
    assert!(w.rubble.iter().all(|r| r.center.y > 0.0));
    // Drawn in order: washes first, cracks after every quad.
    assert!(w.decals.windows(2).all(|p| p[0].stain <= p[1].stain));
    // Rubble stays out of a cleared strip, and so does a crumbled top.
    let strip = aabb(v(-30.0, -1.0, -10.0), v(30.0, 4.0, 10.0));
    let cleared = Site {
        clear: vec![strip],
        ..site(&boxes)
    };
    let w2 = plan(&cleared, 7);
    assert_eq!(w2.rubble.len(), 0);
    assert_eq!(w2.notched.len(), 0);
}

#[test]
fn a_crumbled_top_follows_the_stones_and_breaks_the_skyline() {
    let boxes = yard_wall(Look::Stone);
    let w = plan(&site(&boxes), 7);
    let notched = &w.notched[0];
    let whole = boxes[1].aabb();
    let top = whole.max.y;
    // The skyline: highest piece over each 5 cm of the wall.
    let heights: Vec<f32> = (0..800)
        .map(|i| {
            let x = -20.0 + 0.025 + 0.05 * i as f32;
            notched
                .pieces
                .iter()
                .filter(|p| p.min.x <= x && p.max.x >= x)
                .map(|p| p.max.y)
                .fold(f32::MIN, f32::max)
        })
        .collect();
    let low = heights.iter().filter(|&&h| h < top - 0.03).count();
    assert!(low > 20 && low < 400, "{low} of 800 low");
    assert!(heights.iter().all(|&h| h >= top - NOTCH_DEPTH - 1e-4));
    // Every step of the skyline lies on a head joint or a stretch end of
    // the scan (the face looking +Z runs its texture with x).
    for (i, p) in heights.windows(2).enumerate() {
        if (p[0] - p[1]).abs() > 0.01 {
            let x = -20.0 + 0.05 * (i + 1) as f32;
            let s = stones::stone_at(x, p[0].min(p[1]) + 0.005);
            let near = (s.u0 - x).abs().min((s.u1 - x).abs());
            let edge = notched
                .pieces
                .iter()
                .any(|q| (q.min.x - x).abs() < 0.05 || (q.max.x - x).abs() < 0.05);
            assert!(near < 0.06 || edge, "a step at {x} lies on no joint");
        }
    }
    // The cap is gone over every crumbled stretch.
    let cap = w.chipped.iter().find(|c| c.index == 2).unwrap();
    for (i, h) in heights.iter().enumerate() {
        if *h < top - 0.03 {
            let x = -20.0 + 0.025 + 0.05 * i as f32;
            assert!(
                !cap.pieces.iter().any(|p| p.min.x <= x && p.max.x >= x),
                "the cap hangs over the gap at {x}"
            );
        }
    }
    // A wall too low, or roofed, or thick enough to walk on keeps its top.
    let mut low_wall = yard_wall(Look::Stone);
    low_wall[1] = solid(v(-20.0, -0.3, 0.0), v(20.0, 2.3, 0.5), Look::Stone);
    assert_eq!(plan(&site(&low_wall), 7).notched.len(), 0);
    let mut thick = yard_wall(Look::Stone);
    thick[1] = solid(v(-20.0, -0.3, 0.0), v(20.0, 3.0, 2.4), Look::Stone);
    assert_eq!(plan(&site(&thick), 7).notched.len(), 0);
    let mut roofed = yard_wall(Look::Stone);
    roofed.push(deco(v(-20.0, 3.5, -1.0), v(20.0, 3.6, 1.0), Look::Slate));
    assert_eq!(plan(&site(&roofed), 7).notched.len(), 0);
}

#[test]
fn missing_stones_and_repairs_fill_the_stones_of_the_scan() {
    let s = scene(MissionId::Warehouse);
    let mut holes = 0;
    for d in s
        .wear
        .decals
        .iter()
        .filter(|d| matches!(d.stain, Stain::Hole | Stain::Repair))
    {
        // The face's texture runs along `right`.
        let along = d.right.normalize();
        let u = d.center.dot(along);
        let stone = stones::stone_at(u, d.center.y);
        let (w, h) = stone.size();
        let rim = if d.stain == Stain::Hole {
            HOLE_RIM
        } else {
            0.0
        };
        assert!(
            (f32::midpoint(stone.u0, stone.u1) - u).abs() < 1e-3,
            "{d:?}"
        );
        assert!(
            (f32::midpoint(stone.y0, stone.y1) - d.center.y).abs() < 1e-3,
            "{d:?}"
        );
        assert!((d.right.length() - (w * 0.5 + rim)).abs() < 1e-4);
        assert!((d.up.length() - (h * 0.5 + rim)).abs() < 1e-4);
        if d.stain == Stain::Hole {
            assert_eq!(d.variant / 2, stain::hole_size(Vec2::new(w, h)));
            holes += 1;
        }
    }
    assert!(holes > 5, "{holes}");
    // Some fall out together with a neighbour.
    let together = s
        .wear
        .decals
        .iter()
        .filter(|d| d.stain == Stain::Hole)
        .any(|a| {
            s.wear.decals.iter().any(|b| {
                b.stain == Stain::Hole
                    && a != b
                    && a.normal == b.normal
                    && (a.center - b.center).length() < a.right.length() + b.right.length() + 0.05
            })
        });
    assert!(together);
}

#[test]
fn plaster_falls_under_beams_and_cracks_run_from_door_heads() {
    let mut boxes = yard_wall(Look::Plaster);
    boxes.remove(2);
    boxes.push(solid(v(-30.0, 3.0, -10.0), v(30.0, 3.2, 10.0), Look::Oak));
    // A beam laid on the face and a door through the wall.
    for k in 0..6 {
        let x = -18.0 + 6.0 * k as f32;
        boxes.push(deco(v(x, 2.2, 0.5), v(x + 4.0, 2.4, 0.62), Look::Timber));
    }
    let doors: Vec<Aabb> = (0..5)
        .map(|k| {
            let x = -16.0 + 8.0 * k as f32;
            aabb(v(x, 0.0, 0.0), v(x + 1.0, 2.0, 0.5))
        })
        .collect();
    let s = Site {
        openings: doors.clone(),
        ..site(&boxes)
    };
    let w = plan(&s, 7);
    assert_drawn_only(&s, &w);
    eprintln!("PL {:?}", stains(&w));
    let patches: Vec<&Decal> = w
        .decals
        .iter()
        .filter(|d| d.stain == Stain::Plaster)
        .collect();
    assert!(patches.len() >= 3, "{}", patches.len());
    let hanging = patches
        .iter()
        .filter(|d| (d.center.y + d.up.y - 2.188).abs() < 1e-3 && d.variant == 0)
        .count();
    assert!(hanging >= 1, "a patch hangs from a beam");
    // No two patches overlap.
    for a in &patches {
        assert_eq!(
            patches
                .iter()
                .filter(|b| overlaps(&a.bounds(), &b.bounds()))
                .count(),
            1
        );
    }
    // Cracks start at the corners of a door head and run up.
    let from_doors = w
        .cracks
        .iter()
        .filter(|c| {
            let p = c.points[0];
            doors.iter().any(|d| {
                ((p.x - d.min.x + 0.05).abs() < 1e-3 || (p.x - d.max.x - 0.05).abs() < 1e-3)
                    && (p.y - d.max.y - 0.01).abs() < 1e-3
            }) && c.points.last().unwrap().y > p.y
        })
        .count();
    assert!(from_doors >= 1, "{:?}", w.cracks.len());
    assert!(!stains(&w).contains(&Stain::Hole) && !stains(&w).contains(&Stain::Moss));
}

#[test]
fn indoors_there_is_no_moss_rain_or_rubble() {
    let mut boxes = yard_wall(Look::Plaster);
    boxes.push(solid(v(-30.0, 3.0, -10.0), v(30.0, 3.2, 10.0), Look::Oak));
    let s = site(&boxes);
    let w = plan(&s, 7);
    assert_drawn_only(&s, &w);
    assert!(stains(&w).contains(&Stain::Damp));
    for no in [Stain::Moss, Stain::Rain, Stain::Hole, Stain::Corner] {
        assert!(!stains(&w).contains(&no), "{no:?}");
    }
    assert_eq!(w.rubble.len(), 0);
    let mut stone = yard_wall(Look::Stone);
    stone.push(solid(v(-30.0, 3.1, -10.0), v(30.0, 3.3, 10.0), Look::Oak));
    let w = plan(&site(&stone), 7);
    assert!(!stains(&w).contains(&Stain::Moss) && !stains(&w).contains(&Stain::Rain));
    assert!(w.notched.is_empty() && w.rubble.is_empty());
}

#[test]
fn a_wall_without_floor_or_a_covered_face_gets_no_stains_there() {
    // No ground: nothing at the foot, the cap still chips.
    let mut boxes = yard_wall(Look::Stone);
    boxes.remove(0);
    boxes.remove(2);
    let w = plan(&site(&boxes), 7);
    assert!(w.decals.is_empty() && w.rubble.is_empty() && w.cracks.is_empty());
    assert_eq!(w.chipped.len(), 1);
    // Panelling over both faces hides them.
    let mut boxes = yard_wall(Look::Plaster);
    boxes.push(deco(v(-20.0, 0.0, -0.05), v(20.0, 3.0, 0.0), Look::Oak));
    boxes.push(deco(v(-20.0, 0.0, 0.5), v(20.0, 3.0, 0.55), Look::Oak));
    let w = plan(&site(&boxes), 7);
    assert!(
        w.decals.is_empty() && w.cracks.is_empty(),
        "{:?}",
        w.decals.first()
    );
    // So does a prop or a door leaf in front of them.
    let boxes = yard_wall(Look::Plaster);
    let hidden = Site {
        covers: vec![aabb(v(-21.0, -1.0, -1.0), v(21.0, 4.0, 1.5))],
        ..site(&boxes)
    };
    let w = plan(&hidden, 7);
    assert!(w.decals.is_empty() && w.cracks.is_empty());
    // Turned, colliding, short or very thick boxes are no walls and no caps.
    let mut odd = vec![solid(
        v(-30.0, -0.3, -10.0),
        v(30.0, 0.0, 10.0),
        Look::Cobble,
    )];
    odd.push(solid(v(0.0, 0.0, 0.0), v(12.0, 3.0, 4.0), Look::Stone));
    // Trim buried in a block has no open side to chip.
    odd.push(deco(v(0.5, 0.5, 1.0), v(11.5, 1.0, 1.3), Look::StoneTrim));
    odd.push(solid(v(5.0, 0.0, 0.0), v(5.3, 0.2, 9.0), Look::StoneTrim));
    odd.push(SceneBox {
        rotation: Quat::from_rotation_y(0.3),
        ..deco(v(-9.0, 0.0, 0.0), v(-4.0, 0.2, 0.4), Look::StoneTrim)
    });
    odd.push(deco(v(-9.0, 0.0, 4.0), v(-4.0, 0.2, 4.4), Look::Oak));
    let w = plan(&site(&odd), 7);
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
    // The yard's rampart: 2.4 m thick and 3.75 m high.
    let rampart = solid(v(17.6, 0.0, -8.0), v(20.0, 3.75, 4.0), Look::Stone);
    assert_eq!(
        wall_like(&rampart),
        Some((Look::Stone, rampart.aabb(), false))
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
    let short = solid(v(0.0, 0.0, 0.0), v(0.9, 3.0, 0.4), Look::Stone);
    let thick = solid(v(0.0, 0.0, 0.0), v(4.0, 3.0, 3.2), Look::Stone);
    let thick_low = solid(v(0.0, 0.0, 0.0), v(4.0, 1.5, 1.2), Look::Stone);
    let low = solid(v(0.0, 0.0, 0.0), v(4.0, 0.3, 0.5), Look::StoneTrim);
    for b in [turned, oak, blocker, short, thick, thick_low, low] {
        assert_eq!(wall_like(&b), None, "{b:?}");
    }
}

#[test]
fn iron_at_the_end_of_a_wall_leaves_no_streak_past_it() {
    let mut boxes = yard_wall(Look::Stone);
    // A plate whose streak would reach past the end, one beyond the end.
    boxes.push(deco(v(19.9, 1.6, 0.5), v(20.0, 1.9, 0.52), Look::Iron));
    boxes.push(deco(v(20.2, 1.6, 0.5), v(20.4, 1.9, 0.52), Look::Iron));
    let w = plan(&site(&boxes), 7);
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
    let s = site(&boxes);
    let w = plan(&s, 7);
    assert_drawn_only(&s, &w);
    assert!(
        w.chipped.iter().any(|c| c.index == 4),
        "the plinth is chipped"
    );
    assert!(no_stain_over_a_bite("test wall", &boxes, &w) > 0);
    let on_plinth = w
        .decals
        .iter()
        .filter(|d| (d.center.z - 0.57).abs() < 0.01)
        .count();
    assert!(on_plinth > 0, "the plinth carries stains");
    // Damp on the wall starts above the plinth, not behind it.
    assert!(
        w.decals
            .iter()
            .filter(|d| d.stain == Stain::Damp && (d.center.z - 0.5).abs() < 0.02)
            .all(|d| d.center.y - d.up.y >= 0.6)
    );
}

/// Asserts that every stain and crack on a box drawn in pieces lies on what
/// is left of it: points every 2 cm over each stain and along each crack,
/// 2 cm behind it, lie in a piece. Returns how many lie on such boxes.
fn no_stain_over_a_bite(name: &str, boxes: &[SceneBox], w: &Weathering) -> usize {
    let grid = |d: &Decal| -> Vec<Vec3> {
        let steps = |r: Vec3| (r.length() / 0.01).ceil().max(1.0) as i32;
        let (nx, ny) = (steps(d.right), steps(d.up));
        let at = |i: i32, n: i32| i as f32 / n as f32 * 2.0 - 1.0;
        (0..=nx)
            .flat_map(|i| (0..=ny).map(move |j| (i, j)))
            .map(|(i, j)| d.center + d.right * at(i, nx) + d.up * at(j, ny))
            .collect()
    };
    let along = |c: &Crack| -> Vec<Vec3> {
        let mut out = Vec::new();
        for s in c.points.windows(2) {
            let n = ((s[1] - s[0]).length() / 0.02).ceil().max(1.0) as i32;
            out.extend((0..=n).map(|k| s[0].lerp(s[1], k as f32 / n as f32)));
        }
        out
    };
    let stains = w
        .decals
        .iter()
        .map(|d| (format!("{:?} {:?}", d.stain, d.center), d.normal, grid(d)))
        .chain(
            w.cracks
                .iter()
                .map(|c| (format!("crack {:?}", c.points[0]), c.normal, along(c))),
        );
    let mut on = 0;
    for (what, n, points) in stains {
        for c in w.drawn_in_pieces() {
            let whole = boxes[c.index].aabb();
            if !whole.contains(points[0] - n * 0.02) {
                continue;
            }
            on += 1;
            for p in &points {
                let inside = *p - n * 0.02;
                assert!(
                    !whole.contains(inside) || c.pieces.iter().any(|x| x.contains(inside)),
                    "{name}: {what} lies over a bite of box {} at {p}",
                    c.index
                );
            }
        }
    }
    on
}

#[test]
fn no_stain_of_a_level_covers_a_bite() {
    let bp = crate::level::blueprint::practice_yard();
    let yard_boxes = blueprint_boxes(&bp);
    let yard = plan(&blueprint_site(&bp, &yard_boxes), seed_of(&bp.layout.name));
    let (mansion, warehouse) = (scene(MissionId::Mansion), scene(MissionId::Warehouse));
    for (name, boxes, w) in [
        ("mansion", &mansion.boxes[..], &mansion.wear),
        ("warehouse", &warehouse.boxes[..], &warehouse.wear),
        ("yard", &yard_boxes[..], &yard),
    ] {
        let on = no_stain_over_a_bite(name, boxes, w);
        assert!(on > 0, "{name}: no stain on a box drawn in pieces");
    }
}

/// The host of the yard wall's south face (normal +Z).
fn yard_host(boxes: &[SceneBox]) -> Host {
    let all: Vec<Solid> = boxes.iter().map(Solid::of).collect();
    hosts(&site(boxes), &all, &Weathering::default())
        .into_iter()
        .find(|h| h.index == 1 && h.face.normal().abs_diff_eq(Vec3::Z, 1e-6))
        .unwrap()
}

#[test]
fn a_crack_runs_down_the_joints_and_turns_at_every_course() {
    let boxes = yard_wall(Look::Stone);
    let host = yard_host(&boxes);
    let (mut longest, mut shortest_turn) = (0.0_f32, f32::MAX);
    for i in 0..200 {
        let l = -10.0 + i as f32 * 0.1;
        let path = joint_path(&host, l, 2.2, 0.0, |n| {
            ((i * 7 + n * 13) % 10) as f32 / 10.0
        });
        // Down, along, down, along: one point to start, two per course.
        assert!(path.len() >= 3 && path.len() % 2 == 1, "{path:?}");
        for (k, w) in path.windows(2).enumerate() {
            if k % 2 == 0 {
                assert!(
                    (w[0].0 - w[1].0).abs() < 1e-5 && w[1].1 < w[0].1,
                    "{path:?}"
                );
            } else {
                assert!((w[0].1 - w[1].1).abs() < 1e-5, "{path:?}");
                shortest_turn = shortest_turn.min((w[0].0 - w[1].0).abs());
            }
        }
        assert!(path.iter().all(|p| p.1 >= 0.3), "{path:?}");
        let length: f32 = path
            .windows(2)
            .map(|w| Vec2::new(w[1].0 - w[0].0, w[1].1 - w[0].1).length())
            .sum();
        longest = longest.max(length);
    }
    assert!(shortest_turn > 0.024, "{shortest_turn}");
    assert!(longest > 0.8 && longest < 1.7, "{longest}");
    // Started too near the foot, it does not run at all.
    assert_eq!(joint_path(&host, 0.0, 0.2, 0.0, |_| 0.5).len(), 1);
}

#[test]
fn a_crack_needs_two_points_and_a_strip_long_enough() {
    let boxes = yard_wall(Look::Stone);
    let host = yard_host(&boxes);
    let short = [(0.0, 2.0), (0.0, 1.8), (0.15, 1.8)];
    let c = host.crack(&short, 0.0, 5, 0.85).unwrap();
    assert_eq!(c.points.len(), 3);
    assert_eq!(c.variant, 5 % Stain::Crack.variants());
    assert!(c.normal.abs_diff_eq(Vec3::Z, 1e-6));
    assert!(
        host.crack(&short[..1], 0.0, 5, 0.85).is_none(),
        "one point is no crack"
    );
    let reach = Stain::Crack.cell_metres(0).x;
    let fits = [(-0.5 * reach + 0.01, 2.5), (0.5 * reach - 0.01, 2.5)];
    assert!(host.crack(&fits, 0.0, 0, 0.85).is_some());
    let long = [(-0.5 * reach - 0.01, 2.5), (0.5 * reach + 0.01, 2.5)];
    assert!(
        host.crack(&long, 0.0, 0, 0.85).is_none(),
        "longer than its strip"
    );
}

#[test]
fn a_turned_wall_keeps_its_top_and_short_cap_stones_fall_with_the_wall() {
    // Turned a quarter round, the same wall is drawn whole.
    let mut turned = yard_wall(Look::Stone);
    turned[1].rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    turned[1].half = Vec3::new(turned[1].half.z, turned[1].half.y, turned[1].half.x);
    assert!(
        plan(&site(&turned), 7).notched.is_empty(),
        "a turned wall stays whole"
    );
    assert_eq!(plan(&site(&yard_wall(Look::Stone)), 7).notched.len(), 1);
    // A cap of short stones: only those over the crumbled stretch go.
    let mut boxes = yard_wall(Look::Stone);
    boxes.truncate(2);
    for k in 0..50 {
        let x = -20.0 + k as f32 * 0.8;
        boxes.push(deco(
            v(x, 2.86, -0.08),
            v(x + 0.8, 3.06, 0.58),
            Look::StoneTrim,
        ));
    }
    let w = plan(&site(&boxes), 7);
    assert_eq!(
        w.notched.iter().map(|c| c.index).collect::<Vec<_>>(),
        vec![1]
    );
    assert!(!w.chipped.is_empty(), "the stones over the stretch fell");
    for c in &w.chipped {
        let b = boxes[c.index].aabb();
        assert!(c.index >= 2 && b.max.x - b.min.x < 1.0, "{c:?}");
        let left: f32 = c.pieces.iter().map(volume).sum();
        assert!(left < volume(&b) - 1e-4, "{c:?}");
    }
    let cleared = Site {
        clear: vec![aabb(v(-30.0, -1.0, -10.0), v(30.0, 4.0, 10.0))],
        ..site(&boxes)
    };
    assert!(
        plan(&cleared, 7).chipped.is_empty(),
        "no short stone chips by chance"
    );
}

#[test]
fn a_sliver_of_a_top_course_falls_with_the_course_below() {
    let (mut slivers, mut deeper) = (0, 0);
    for i in 0..150 {
        let top = 2.45 + i as f32 * 0.01;
        let boxes = vec![
            solid(v(-30.0, -0.3, -10.0), v(30.0, 0.0, 10.0), Look::Cobble),
            solid(v(-20.0, -0.3, 0.0), v(20.0, top, 0.5), Look::Stone),
        ];
        let all: Vec<Solid> = boxes.iter().map(Solid::of).collect();
        let (notched, _, _) = crumbled(&boxes, &all, &[], 7);
        assert_eq!(notched.len(), 1, "{top}");
        let first = top - stones::stone_at(0.3, top - 0.001).y0;
        let lowest = notched[0]
            .pieces
            .iter()
            .map(|p| p.max.y)
            .fold(top, f32::min);
        let depth = top - lowest;
        assert!(depth <= NOTCH_DEPTH + 1e-4, "{top}: {depth}");
        if first < 0.03 {
            // No lip of a few centimetres: a thin course goes with it.
            assert!(
                depth > first + 0.08,
                "{top}: {depth} under a sliver of {first}"
            );
            slivers += 1;
        } else if depth > first + 0.01 {
            // Now and then a stone of the course below goes too.
            deeper += 1;
        }
    }
    assert!(slivers >= 5 && deeper >= 5, "{slivers} {deeper}");
}

#[test]
fn door_swings_and_turned_bounds_hold_what_they_should() {
    let opening = aabb(v(0.0, 0.0, 0.0), v(1.0, 2.0, 0.4));
    let swing = door_swing(&opening);
    assert!(swing.min.abs_diff_eq(v(-1.1, 0.0, -0.2), 1e-5), "{swing:?}");
    assert!(swing.max.abs_diff_eq(v(2.1, 2.0, 0.6), 1e-5), "{swing:?}");
    let across = door_swing(&aabb(v(0.0, 0.0, 0.0), v(0.4, 2.0, 1.0)));
    assert!(
        across.min.abs_diff_eq(v(-0.2, 0.0, -1.1), 1e-5),
        "{across:?}"
    );
    let b = turned_bounds(
        v(-1.0, 0.0, -0.5),
        v(1.0, 2.0, 0.5),
        v(5.0, 0.0, 0.0),
        PI * 0.5,
    );
    assert!(
        b.min.abs_diff_eq(v(4.5, 0.0, -1.0), 1e-5) && b.max.abs_diff_eq(v(5.5, 2.0, 1.0), 1e-5),
        "{b:?}"
    );
    let g = grown(&b, 0.25);
    assert!(g.min.abs_diff_eq(v(4.25, 0.0, -1.25), 1e-5) && (g.max.y - b.max.y).abs() < 1e-6);
}

/// The colour of a look in the elevation sheets: its scan at world
/// scale, or a flat colour.
struct Painter {
    scans: HashMap<crate::textures::scanned::Scan, crate::textures::scanned::Decoded>,
}

impl Painter {
    fn new() -> Self {
        use crate::textures::scanned::{Scan, decode};
        let scans = Scan::ALL
            .into_iter()
            .map(|s| (s, decode(s.files().color).unwrap()))
            .collect();
        Self { scans }
    }

    fn tone(&self, look: Look) -> [f32; 3] {
        let (scan, tint, _) = look.scan_finish().unwrap();
        let mean = crate::textures::scanned::mean_srgb(&self.scans[&scan].rgba);
        let t = tint.to_srgba();
        [mean[0] * t.red, mean[1] * t.green, mean[2] * t.blue]
    }

    fn at(&self, look: Look, u: f32, y: f32) -> [f32; 3] {
        if let Some((scan, tint, size)) = look.scan_finish() {
            let map = &self.scans[&scan];
            let fu = (u / size).rem_euclid(1.0);
            let fv = (-y / size).rem_euclid(1.0);
            let px = (fu * map.size as f32) as u32 % map.size;
            let py = (fv * map.size as f32) as u32 % map.size;
            let i = ((py * map.size + px) * 4) as usize;
            let t = tint.to_srgba();
            return [
                f32::from(map.rgba[i]) / 255.0 * t.red,
                f32::from(map.rgba[i + 1]) / 255.0 * t.green,
                f32::from(map.rgba[i + 2]) / 255.0 * t.blue,
            ];
        }
        match look {
            Look::Timber | Look::OakDark => [0.25, 0.17, 0.11],
            Look::Iron | Look::Lead => [0.2, 0.2, 0.21],
            Look::Carpet | Look::CarpetBorder => [0.45, 0.12, 0.1],
            Look::RoofTile | Look::Terracotta => [0.5, 0.25, 0.17],
            Look::Slate => [0.22, 0.24, 0.27],
            Look::WindowLit => [0.9, 0.7, 0.35],
            Look::Foliage => [0.2, 0.3, 0.12],
            _ => [0.5, 0.45, 0.4],
        }
    }
}

/// Draws an elevation of one face of box `host` from the front: the
/// wall and what is laid on it, the stains and cracks of `w` on it, the
/// props in front as dark veils; `ppm` pixels per metre.
#[allow(clippy::too_many_arguments)]
fn elevation(
    painter: &Painter,
    site: &Site,
    w: &Weathering,
    (host, sign, span): (usize, f32, (f32, f32)),
    (atlas, edge, tones): (&[u8], u32, &Tones),
    ppm: f32,
) -> (u32, u32, Vec<u8>) {
    let boxes = site.boxes;
    let whole = boxes[host].aabb();
    let s = whole.max - whole.min;
    let along_x = s.x >= s.z;
    let face = Face::of(&whole, along_x, sign);
    let n = face.normal();
    let sigma = if along_x { sign } else { -sign };
    let (ua, ub) = (span.0 * sigma, span.1 * sigma);
    let umin = ua.min(ub);
    let (y_lo, y_hi) = (whole.min.y.max(-0.5) - 0.3, whole.max.y + 0.6);
    let (iw, ih) = (((ub - ua).abs() * ppm) as u32, ((y_hi - y_lo) * ppm) as u32);
    let depth = |a: &Aabb| -> (f32, f32) {
        let (lo, hi) = (a.min.dot(n), a.max.dot(n));
        (lo.min(hi), lo.max(hi))
    };
    let plane = face.at(0.0, 0.0, 0.0).dot(n);
    // Every box (or piece) seen on this face, nearest last.
    let mut seen: Vec<(Aabb, Look)> = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        let (Some(look), true) = (b.look, b.rotation == Quat::IDENTITY) else {
            continue;
        };
        let parts: Vec<Aabb> = w
            .drawn_in_pieces()
            .find(|c| c.index == i)
            .map_or_else(|| vec![b.aabb()], |c| c.pieces.clone());
        for p in parts {
            let (lo, hi) = depth(&p);
            if hi >= plane - 0.01 && lo <= plane + 1.2 && hi > plane - s.x.min(s.z) - 0.01 {
                seen.push((p, look));
            }
        }
    }
    seen.sort_by(|a, b| depth(&a.0).1.total_cmp(&depth(&b.0).1));
    let mut img = vec![0u8; (iw * ih * 4) as usize];
    let lu = |a: &Aabb| {
        let (l0, l1) = if along_x {
            (a.min.x, a.max.x)
        } else {
            (a.min.z, a.max.z)
        };
        let (u0, u1) = (l0 * sigma, l1 * sigma);
        (u0.min(u1), u0.max(u1))
    };
    let rects: Vec<(f32, f32, f32, f32, Look)> = seen
        .iter()
        .map(|(a, look)| {
            let (u0, u1) = lu(a);
            (u0, u1, a.min.y, a.max.y, *look)
        })
        .collect();
    let covers: Vec<(f32, f32, f32, f32)> = site
        .covers
        .iter()
        .filter(|c| {
            let (lo, hi) = depth(c);
            hi > plane && lo < plane + 1.5
        })
        .map(|c| {
            let (u0, u1) = lu(c);
            (u0, u1, c.min.y, c.max.y)
        })
        .collect();
    for py in 0..ih {
        for px in 0..iw {
            let u = umin + (px as f32 + 0.5) / ppm;
            let y = y_hi - (py as f32 + 0.5) / ppm;
            let mut c = [0.55, 0.62, 0.7];
            for r in rects.iter().rev() {
                if u >= r.0 && u <= r.1 && y >= r.2 && y <= r.3 {
                    c = painter.at(r.4, u, y);
                    break;
                }
            }
            let i = ((py * iw + px) * 4) as usize;
            for k in 0..3 {
                img[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
            img[i + 3] = 255;
        }
    }
    let to_px = |u: f32, y: f32| Vec2::new((u - umin) * ppm, (y_hi - y) * ppm);
    let srgb = |c: [f32; 4]| {
        let s = Color::linear_rgb(c[0], c[1], c[2]).to_srgba();
        [s.red, s.green, s.blue]
    };
    let on_face =
        |p: Vec3, normal: Vec3| normal.abs_diff_eq(n, 1e-4) && whole.contains(p - normal * 0.02);
    for d in w.decals.iter().filter(|d| on_face(d.center, d.normal)) {
        let dir = d.right.normalize();
        let u = d.center.dot(dir);
        let (hw, hh) = (d.right.length(), d.up.length());
        let at = to_px(u - hw, d.center.y + hh);
        let colour = d.colour(tones);
        stamp_into(
            &mut img,
            iw,
            atlas,
            edge,
            (d.stain, d.variant, d.mirror),
            (at, Vec2::new(2.0 * hw, 2.0 * hh) * ppm),
            (srgb(colour), colour[3]),
        );
    }
    for c in w.cracks.iter().filter(|c| on_face(c.points[0], c.normal)) {
        let dir_u = Vec3::Y.cross(n);
        let (min, max) = Stain::Crack.uv_rect(c.variant);
        let colour = Decal {
            stain: Stain::Crack,
            center: Vec3::ZERO,
            normal: n,
            right: Vec3::ZERO,
            up: Vec3::ZERO,
            variant: c.variant,
            mirror: false,
            look: c.look,
            shade: 1.0,
            alpha: c.alpha,
        }
        .colour(tones);
        let tone = srgb(colour);
        let mut run = 0.0;
        for seg in c.points.windows(2) {
            let a = to_px(seg[0].dot(dir_u), seg[0].y);
            let b = to_px(seg[1].dot(dir_u), seg[1].y);
            let len = (b - a).length();
            let along = (b - a) / len.max(1e-6);
            // Up the face is -y in pixels: the strip's side is n x dir.
            let side = Vec2::new(along.y, -along.x);
            let half = CRACK_HALF_WIDTH * ppm;
            let lo = a.min(b) - Vec2::splat(half + 1.0);
            let hi = a.max(b) + Vec2::splat(half + 1.0);
            for py in lo.y.max(0.0) as u32..(hi.y as u32).min(ih) {
                for px in lo.x.max(0.0) as u32..(hi.x as u32).min(iw) {
                    let p = Vec2::new(px as f32 + 0.5, py as f32 + 0.5) - a;
                    let t = p.dot(along);
                    let off = p.dot(side);
                    if t < 0.0 || t > len || off.abs() > half {
                        continue;
                    }
                    let uu = min.x
                        + (max.x - min.x)
                            * ((run + t / ppm) / Stain::Crack.cell_metres(0).x).min(1.0);
                    let vv = max.y + (min.y - max.y) * (off / half * 0.5 + 0.5);
                    let s = crate::textures::stain::tests::sample(atlas, edge, Vec2::new(uu, vv));
                    let alpha = s[3] * colour[3];
                    let i = ((py * iw + px) * 4) as usize;
                    for k in 0..3 {
                        let base = f32::from(img[i + k]) / 255.0;
                        img[i + k] = ((base + (s[k] * tone[k] - base) * alpha).clamp(0.0, 1.0)
                            * 255.0) as u8;
                    }
                }
            }
            run += len / ppm;
        }
    }
    // Props and leaves in front: a dark veil, so a stain behind would show.
    for (u0, u1, y0, y1) in covers {
        let a = to_px(u0, y1);
        let b = to_px(u1, y0);
        for py in a.y.max(0.0) as u32..(b.y as u32).min(ih) {
            for px in a.x.max(0.0) as u32..(b.x as u32).min(iw) {
                let i = ((py * iw + px) * 4) as usize;
                img[i] = (f32::from(img[i]) * 0.6 + 40.0) as u8;
                img[i + 1] = (f32::from(img[i + 1]) * 0.6) as u8;
                img[i + 2] = (f32::from(img[i + 2]) * 0.6 + 50.0) as u8;
            }
        }
    }
    (iw, ih, img)
}

fn stamp_into(
    img: &mut [u8],
    w: u32,
    atlas: &[u8],
    edge: u32,
    cell: (Stain, u32, bool),
    place: (Vec2, Vec2),
    paint: ([f32; 3], f32),
) {
    crate::textures::stain::tests::stamp(img, w, atlas, edge, cell, place, paint);
}

#[test]
#[ignore = "writes elevations of weathered walls to target/wear_sheets"]
fn elevations_of_the_weathered_walls() {
    use crate::textures::stain::tests::{TORCH, lit, save_png, sheets, shrink_by};
    let painter = Painter::new();
    let tones = Tones {
        stone: painter.tone(Look::Stone),
        plaster: painter.tone(Look::Plaster),
    };
    let atlas = stain::paint(stain::ATLAS_EDGE, &tones);
    let yard = crate::level::blueprint::practice_yard();
    let yard_boxes = blueprint_boxes(&yard);
    for id in [
        MissionId::Tutorial,
        MissionId::Mansion,
        MissionId::Warehouse,
    ] {
        let s = if id == MissionId::Tutorial {
            MissionScene {
                boxes: yard_boxes.clone(),
                wear: plan(
                    &blueprint_site(&yard, &yard_boxes),
                    seed_of(&yard.layout.name),
                ),
                ..scene(MissionId::Mansion)
            }
        } else {
            scene(id)
        };
        let site = if id == MissionId::Tutorial {
            blueprint_site(&yard, &yard_boxes)
        } else {
            Site::of(&s)
        };
        let all: Vec<Solid> = s.boxes.iter().map(Solid::of).collect();
        let hosts = hosts(&site, &all, &s.wear);
        // The faces with the most on them, of each look, and every notched wall.
        let mut ranked: Vec<(usize, &Host)> = hosts
            .iter()
            .map(|h| {
                let count = s
                    .wear
                    .decals
                    .iter()
                    .filter(|d| {
                        d.normal.abs_diff_eq(h.face.normal(), 1e-4)
                            && h.bounds.contains(d.center - d.normal * 0.02)
                    })
                    .count();
                (count, h)
            })
            .filter(|(_, h)| h.face.l1 - h.face.l0 >= 4.0)
            .collect();
        ranked.sort_by_key(|r| std::cmp::Reverse(r.0));
        let mut picked: Vec<&Host> = Vec::new();
        for look in [Look::Stone, Look::Plaster, Look::StoneTrim] {
            picked.extend(
                ranked
                    .iter()
                    .filter(|(_, h)| h.look == look)
                    .take(3)
                    .map(|(_, h)| *h),
            );
        }
        for c in s.wear.notched.iter().take(3) {
            picked.extend(
                hosts
                    .iter()
                    .filter(|h| h.index == c.index && h.face.sign > 0.0),
            );
        }
        let mut totals: HashMap<String, usize> = HashMap::new();
        for d in &s.wear.decals {
            *totals.entry(format!("{:?}", d.stain)).or_default() += 1;
        }
        eprintln!(
            "TOTAL {id} {totals:?} cracks {} rubble {} notched {}",
            s.wear.cracks.len(),
            s.wear.rubble.len(),
            s.wear.notched.len()
        );
        for (k, h) in picked.iter().enumerate() {
            let f = &h.face;
            let mut on: HashMap<String, usize> = HashMap::new();
            for d in s.wear.decals.iter().filter(|d| {
                d.normal.abs_diff_eq(f.normal(), 1e-4)
                    && h.bounds.contains(d.center - d.normal * 0.02)
            }) {
                *on.entry(format!("{:?}", d.stain)).or_default() += 1;
            }
            eprintln!("FACE {id} {k} {:?} {on:?}", h.look);
            // A camera spot about 10 m in front of the face, looking at it.
            let colliders: Vec<crate::collision::Aabb> = s
                .boxes
                .iter()
                .filter(|b| b.collide)
                .map(SceneBox::aabb)
                .collect();
            let end = f.l1.min(f.l0 + 14.0);
            let spots = [0.5, 0.3, 0.7]
                .into_iter()
                .flat_map(|t| [10.0, 8.0, 6.0, 4.0].map(|out| (f.l0 + (end - f.l0) * t, out)));
            for (along, out) in spots {
                let Some(floor) = h.floor_at(along) else {
                    continue;
                };
                let p = f.at(along, floor, out);
                let ground =
                    crate::mission_level::convert::top_below(&colliders, p + Vec3::Y * 0.5);
                // Standing room, and a clear view of the face at eye height.
                let blocked = colliders.iter().any(|c| {
                    c.contains(p + Vec3::Y * 0.9)
                        || (1..20)
                            .any(|i| c.contains(f.at(along, floor + 1.6, out * i as f32 / 20.0)))
                });
                if !blocked && ground.is_some_and(|g| (g - floor).abs() < 0.3) {
                    // --spawn takes the feet, then yaw and pitch in degrees.
                    let n = f.normal();
                    eprintln!(
                        "SPOT {id} {k} --spawn {:.2},{:.2},{:.2},{:.0},4 ({out} m)",
                        p.x,
                        floor,
                        p.z,
                        n.x.atan2(n.z).to_degrees()
                    );
                    break;
                }
            }
            let span = (f.l0, f.l1.min(f.l0 + 14.0));
            let (w, ht, img) = elevation(
                &painter,
                &site,
                &s.wear,
                (h.index, f.sign, span),
                (&atlas, stain::ATLAS_EDGE, &tones),
                124.0,
            );
            let name = format!("{id}_{k:02}_{:?}", h.look).to_lowercase();
            if k == 0 {
                save_png(&sheets().join(format!("{name}_5m.png")), w, ht, img.clone());
            }
            let (w2, h2, day) = shrink_by(&img, w, ht, 2);
            save_png(&sheets().join(format!("{name}_10m.png")), w2, h2, day);
            let (w4, h4, far) = shrink_by(&img, w, ht, 4);
            save_png(&sheets().join(format!("{name}_20m.png")), w4, h4, far);
            let night = lit(&img, TORCH);
            let (w2, h2, night) = shrink_by(&night, w, ht, 2);
            save_png(
                &sheets().join(format!("{name}_night_10m.png")),
                w2,
                h2,
                night,
            );
        }
    }
}

/// The plane of the face a stain lies on (signed, in millimetres along
/// its normal), from a point of the stain `out` metres in front of it.
fn plane_of(p: Vec3, normal: Vec3, out: f32) -> f32 {
    p.dot(normal) - out
}

#[test]
fn the_stains_are_drawn_in_pieces_of_one_face_and_a_few_metres() {
    let bp = crate::level::blueprint::practice_yard();
    let boxes = blueprint_boxes(&bp);
    let yard = plan(&blueprint_site(&bp, &boxes), seed_of(&bp.layout.name));
    let levels = [
        ("mansion", scene(MissionId::Mansion).wear, 225),
        ("warehouse", scene(MissionId::Warehouse).wear, 49),
        ("yard", yard, 211),
    ];
    let out = |s: Stain| OFFSET + LAYER * f32::from(s as u8);
    for (name, w, count) in &levels {
        let pieces = stain_pieces(w);
        // One draw call each (see docs/design/wear.md).
        assert_eq!(pieces.len(), *count, "{name}");
        assert!(pieces.len() <= 256, "{name}");
        let mut decals: Vec<usize> = pieces.iter().flat_map(|p| p.decals.clone()).collect();
        let mut cracks: Vec<usize> = pieces.iter().flat_map(|p| p.cracks.clone()).collect();
        decals.sort_unstable();
        cracks.sort_unstable();
        assert_eq!(decals, (0..w.decals.len()).collect::<Vec<_>>(), "{name}");
        assert_eq!(cracks, (0..w.cracks.len()).collect::<Vec<_>>(), "{name}");
        for p in &pieces {
            // The order of the plan inside a piece: washes first, cracks last.
            assert!(p.decals.windows(2).all(|i| i[0] < i[1]), "{name}");
            assert!(p.cracks.windows(2).all(|i| i[0] < i[1]), "{name}");
            // One face, and a few metres of it: the middle of every stain
            // and crack lies in one cell along the face and up.
            let spots: Vec<(Vec3, Vec3, f32)> = p
                .decals
                .iter()
                .map(|&i| {
                    let d = &w.decals[i];
                    (d.center, d.normal, out(d.stain))
                })
                .chain(p.cracks.iter().map(|&i| {
                    let c = &w.cracks[i];
                    let mid = (c.points[0] + c.points[c.points.len() - 1]) * 0.5;
                    (mid, c.normal, out(Stain::Crack))
                }))
                .collect();
            let (c0, n0, o0) = spots[0];
            let along = |c: Vec3| if n0.z.abs() > 0.5 { c.x } else { c.z };
            let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
            for &(c, n, o) in &spots {
                assert!(n.abs_diff_eq(n0, 1e-6), "{name}: one face");
                assert!(
                    (plane_of(c, n, o) - plane_of(c0, n0, o0)).abs() < 1e-4,
                    "{name}: one plane"
                );
                lo = lo.min(Vec2::new(along(c), c.y));
                hi = hi.max(Vec2::new(along(c), c.y));
            }
            assert!(
                (hi - lo).max_element() <= STAIN_CELL,
                "{name}: {lo} to {hi}"
            );
        }
    }
}

#[test]
fn rubble_keeps_clear_of_the_whole_of_a_wide_prop_and_of_the_yard_spots() {
    use crate::level::blueprint::Prop;
    let mut bp = crate::level::blueprint::practice_yard();
    let boxes = blueprint_boxes(&bp);
    let site = blueprint_site(&bp, &boxes);
    let layout = &bp.layout;
    let spots = layout.spots.iter().map(|s| s.1);
    for p in spots
        .chain(layout.targets.iter().copied())
        .chain([layout.dummy])
    {
        assert!(site.clear.iter().any(|c| c.contains_xz(p)), "{p}");
    }
    let seed = seed_of(&bp.layout.name);
    let stone = plan(&site, seed).rubble[0];
    // A long table whose middle stands 1.2 m from the stone, one end over it.
    let kind = PropKind::Table {
        size: v(3.0, 0.8, 0.8),
        seed: 0,
    };
    let at = v(
        stone.center.x + 1.2,
        stone.center.y - stone.half.y,
        stone.center.z,
    );
    let table = model_bounds(kind, at, 0.0, &mut HashMap::new());
    assert!(overlaps_xz(&table, &stone.bounds()), "{table:?}");
    bp.props.push(Prop::Model { kind, at, yaw: 0.0 });
    let w = plan(&blueprint_site(&bp, &boxes), seed);
    assert_ne!(w.rubble.len(), 0);
    for r in &w.rubble {
        assert!(!overlaps_xz(&table, &r.bounds()), "{r:?} under the table");
    }
}

/// The ends of every notch along face `sign` of a notched wall, seen 1 cm
/// inside that face just under the top.
fn notch_ends(whole: &Aabb, pieces: &[Aabb], sign: f32) -> Vec<f32> {
    let s = whole.max - whole.min;
    let face = Face::of(whole, s.x >= s.z, sign);
    let gone = |l: f32| {
        let p = face.at(l, whole.max.y - 0.005, -0.01);
        !pieces.iter().any(|x| x.contains(p))
    };
    let step = 0.002;
    let n = ((face.l1 - face.l0) / step) as i32;
    let mut was = gone(face.l0 + step * 0.5);
    let mut ends = Vec::new();
    for i in 1..n {
        let l = face.l0 + step * (i as f32 + 0.5);
        if gone(l) != was {
            was = !was;
            ends.push(l - step * 0.5);
        }
    }
    ends
}

/// `l` lies on a head joint of the stones of face `sign` (whose texture
/// runs with or against `l`) within the top 0.2 m.
fn on_joint(whole: &Aabb, sign: f32, l: f32) -> bool {
    let s = whole.max - whole.min;
    let sigma = if s.x >= s.z { sign } else { -sign };
    (0..6).any(|k| {
        let st = stones::stone_at(l * sigma, whole.max.y - 0.005 - 0.04 * k as f32);
        (st.u0 * sigma - l).abs() < 0.006 || (st.u1 * sigma - l).abs() < 0.006
    })
}

#[test]
fn a_crumbled_top_follows_the_stones_of_each_face() {
    let bp = crate::level::blueprint::practice_yard();
    let yard_boxes = blueprint_boxes(&bp);
    let yard = plan(&blueprint_site(&bp, &yard_boxes), seed_of(&bp.layout.name));
    let yard_clear = blueprint_site(&bp, &yard_boxes).clear;
    let wall = yard_wall(Look::Stone);
    let alone = plan(&site(&wall), 7);
    let mut checked = 0;
    for (boxes, w, clear, seed) in [
        (&wall[..], &alone, Vec::new(), 7),
        (&yard_boxes[..], &yard, yard_clear, seed_of(&bp.layout.name)),
    ] {
        let all: Vec<Solid> = boxes.iter().map(Solid::of).collect();
        let (_, _, stretches) = crumbled(boxes, &all, &clear, seed);
        for c in &w.notched {
            let whole = boxes[c.index].aabb();
            for sign in [-1.0f32, 1.0] {
                for e in notch_ends(&whole, &c.pieces, sign) {
                    // On a joint of this face's own stones, or where a
                    // crumbled stretch starts or ends.
                    let stretch_end = stretches.iter().any(|&(i, a, b)| {
                        i == c.index && ((e - a).abs() < 0.004 || (e - b).abs() < 0.004)
                    });
                    assert!(
                        on_joint(&whole, sign, e) || stretch_end,
                        "box {}: a notch on face {sign} ends at {e}, on no joint",
                        c.index
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 20, "{checked}");
}

/// The stone (the texture's U in metres) that `mesh` shows at `at` along
/// the wall, on the face in the middle of the wall that looks towards face
/// `sign` and holds the point `find` (along the wall, height).
fn middle_u(whole: &Aabb, mesh: &MeshData, sign: f32, find: (f32, f32), at: f32) -> Option<f32> {
    let s = whole.max - whole.min;
    let along_x = s.x >= s.z;
    let (k, a) = if along_x { (2, 0) } else { (0, 2) };
    let mid = f32::midpoint(whole.min[k], whole.max[k]);
    let normal = Face::of(whole, along_x, sign).normal();
    (0..mesh.positions.len() / 4).find_map(|q| {
        let ps: Vec<Vec3> = (0..4)
            .map(|i| Vec3::from_array(mesh.positions[q * 4 + i]))
            .collect();
        let n = Vec3::from_array(mesh.normals[q * 4]);
        let lo = ps.iter().fold(Vec3::MAX, |m, p| m.min(*p));
        let hi = ps.iter().fold(Vec3::MIN, |m, p| m.max(*p));
        let holds = n.abs_diff_eq(normal, 1e-6)
            && ps.iter().all(|p| (p[k] - mid).abs() < 1e-3)
            && (lo[a]..=hi[a]).contains(&find.0)
            && (lo.y..=hi.y).contains(&find.1);
        holds.then(|| {
            let i0 = (0..4)
                .min_by(|&i, &j| ps[i][a].total_cmp(&ps[j][a]))
                .unwrap();
            let i1 = (0..4)
                .max_by(|&i, &j| ps[i][a].total_cmp(&ps[j][a]))
                .unwrap();
            let (u0, u1) = (mesh.uvs[q * 4 + i0][0], mesh.uvs[q * 4 + i1][0]);
            let f = (at - ps[i0][a]) / (ps[i1][a] - ps[i0][a]);
            u0 + (u1 - u0) * f
        })
    })
}

/// The steps of the far half of a notched wall that show through a notch
/// of its near half on face `sign`: where the far half ends 1 cm behind the
/// middle while 1 cm in front of it the near half is gone on both sides.
/// Each is where it lies along the wall, its height, and a point along the
/// wall on its high side; at heights in the top 0.2 m.
fn steps_behind_notches(whole: &Aabb, pieces: &[Aabb], sign: f32) -> Vec<(f32, f32, f32)> {
    let s = whole.max - whole.min;
    let along_x = s.x >= s.z;
    let face = Face::of(whole, along_x, sign);
    let half = 0.5 * if along_x { s.z } else { s.x };
    let solid = |l: f32, y: f32, out: f32| pieces.iter().any(|x| x.contains(face.at(l, y, out)));
    let step = 0.002;
    let n = ((face.l1 - face.l0) / step) as i32;
    let mut out = Vec::new();
    for k in 0..5 {
        let y = whole.max.y - 0.005 - 0.04 * k as f32;
        let far = |l: f32| solid(l, y, -half - 0.01);
        let near = |l: f32| solid(l, y, -half + 0.01);
        for i in 1..n {
            let (l0, l1) = (
                face.l0 + step * (i as f32 - 0.5),
                face.l0 + step * (i as f32 + 0.5),
            );
            if far(l0) != far(l1) && !near(l0) && !near(l1) {
                out.push((l1 - step * 0.5, y, if far(l0) { l0 } else { l1 }));
            }
        }
    }
    out
}

/// `u` (metres of the texture) lies on a head joint of the stones in the
/// top 0.2 m of a wall whose top is `top`.
fn on_a_joint(u: f32, top: f32) -> bool {
    (0..6).any(|k| {
        let st = stones::stone_at(u, top - 0.005 - 0.04 * k as f32);
        (st.u0 - u).abs() < 0.006 || (st.u1 - u).abs() < 0.006
    })
}

#[test]
fn the_middle_of_a_notched_wall_shows_the_stones_of_its_far_half() {
    let bp = crate::level::blueprint::practice_yard();
    let yard_boxes = blueprint_boxes(&bp);
    let yard = plan(&blueprint_site(&bp, &yard_boxes), seed_of(&bp.layout.name));
    let wall = yard_wall(Look::Stone);
    let alone = plan(&site(&wall), 7);
    let mansion = scene(MissionId::Mansion);
    let tile = 1.5;
    for (name, boxes, w, least) in [
        ("test wall", &wall[..], &alone, 40),
        ("yard", &yard_boxes[..], &yard, 60),
        ("mansion", &mansion.boxes[..], &mansion.wear, 90),
    ] {
        let mut checked = 0;
        for c in &w.notched {
            let whole = boxes[c.index].aabb();
            let mesh = w.mesh_of(c, tile);
            assert!(outward(&mesh), "{name}: box {}", c.index);
            for sign in [-1.0f32, 1.0] {
                for (e, y, high) in steps_behind_notches(&whole, &c.pieces, sign) {
                    let u = middle_u(&whole, &mesh, sign, (high, y), e).unwrap_or_else(|| {
                        panic!(
                            "{name}: box {} shows no middle face at {high}, {y}",
                            c.index
                        )
                    });
                    assert!(
                        on_a_joint(u * tile, whole.max.y),
                        "{name}: box {}, face {sign}: the far half steps at {e} (height {y}) \
                         where the middle shows stone {} mid-stone",
                        c.index,
                        u * tile
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked >= least, "{name}: {checked}");
    }
}

#[test]
#[allow(clippy::float_cmp)] // A turned texture is exact: u' = −u, w the same.
fn the_level_turns_the_middle_texture_of_its_notched_walls_only() {
    // Final review, #5: the meshes a level draws (`spawn_weathering` takes
    // them from `Weathering::mesh_of`) turn the texture of the middle faces
    // of each notched wall, and of no chipped cap or plinth.
    let tile = 1.5;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let mut turned = 0;
        for c in s.wear.drawn_in_pieces() {
            let drawn = s.wear.mesh_of(c, tile);
            let plain = pieces_mesh(&c.pieces, tile, false);
            assert_eq!(drawn.positions, plain.positions, "{id:?}: box {}", c.index);
            let flipped = (drawn.uvs.iter().zip(&plain.uvs))
                .filter(|(d, p)| d[0] == -p[0] && d[0] != 0.0 && d[1] == p[1])
                .count();
            let notched = s.wear.notched.iter().any(|n| n.index == c.index);
            assert_eq!(flipped > 0, notched, "{id:?}: box {}", c.index);
            assert_eq!(
                drawn.uvs.len() - flipped,
                (drawn.uvs.iter().zip(&plain.uvs))
                    .filter(|(d, p)| d == p)
                    .count(),
                "{id:?}: box {}: every other corner keeps its texture",
                c.index
            );
            turned += usize::from(notched);
        }
        assert_eq!(turned, s.wear.notched.len(), "{id:?}");
    }
}

#[test]
fn only_the_middle_of_a_notched_wall_turns_its_texture() {
    let whole = aabb(v(0.0, 0.0, 0.0), v(4.0, 2.0, 0.6));
    let bites = [
        aabb(v(1.0, 1.8, 0.3), v(2.0, 2.02, 0.61)),
        aabb(v(1.5, 1.8, -0.01), v(2.5, 2.02, 0.3)),
    ];
    let pieces = carve(whole, &bites, true);
    let swap = |p: Vec3| v(p.z, p.y, p.x);
    let turned: Vec<Aabb> = pieces
        .iter()
        .map(|p| Aabb {
            min: swap(p.min),
            max: swap(p.max),
        })
        .collect();
    let tile = 1.5;
    for (pieces, k) in [(&pieces, 2), (&turned, 0)] {
        let plain = pieces_mesh(pieces, tile, false);
        let worn = pieces_mesh(pieces, tile, true);
        assert_eq!(plain.positions, worn.positions);
        assert_eq!(plain.normals, worn.normals);
        assert_eq!(plain.indices, worn.indices);
        let mut middle = [0, 0];
        for i in 0..plain.positions.len() {
            let p = Vec3::from_array(plain.positions[i]);
            let n = Vec3::from_array(plain.normals[i]);
            let (a, b) = (plain.uvs[i], worn.uvs[i]);
            let (s, t) = (plain.tangents[i], worn.tangents[i]);
            // A plain piece runs its texture along its own face, in metres.
            assert!((a[0] - p.dot(Vec3::new(s[0], s[1], s[2])) / tile).abs() < 1e-5);
            if n[k].abs() > 0.5 && (p[k] - 0.3).abs() < 1e-5 {
                middle[usize::from(n[k] > 0.0)] += 1;
                assert_eq!(b, [-a[0], a[1]]);
                assert_eq!(t, s.map(|x| -x));
                // The painted "up" (w * cross(N, T)) stays where it was.
                let up = |q: [f32; 4]| n.cross(Vec3::new(q[0], q[1], q[2])) * q[3];
                assert!(up(s).abs_diff_eq(up(t), 1e-6));
            } else {
                assert_eq!((a, s), (b, t), "{p} {n}");
            }
        }
        assert!(middle[0] >= 4 && middle[1] >= 4, "{middle:?}");
    }
}
