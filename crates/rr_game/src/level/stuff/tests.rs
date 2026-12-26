// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the material rule and the drop rule (D10 of plan v0.10.0).

use super::*;
use crate::level::blueprint::{LevelLayout, SurfaceKind, practice_yard};
use crate::level::{Collider, StaticWorld};
use crate::mission_level::look::Look;
use crate::mission_level::wear::seed_of;
use crate::testing::{game_app, run};
use crate::textures::Mat;
use rr_core::campaign::MissionId;
use std::collections::BTreeMap;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn cube(min: Vec3, max: Vec3) -> Aabb {
    Aabb { min, max }
}

fn hit(index: usize, point: Vec3, normal: Vec3) -> Hit {
    Hit {
        index,
        t: 0.5,
        point,
        normal,
    }
}

#[test]
fn stuff_keeps_wood_earth_and_straw_and_drops_stone_and_metal() {
    use Stuff as S;
    let keeps: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| s.keeps()).collect();
    assert_eq!(
        keeps,
        [
            Stuff::Wood,
            Stuff::Carpet,
            Stuff::Earth,
            Stuff::Grass,
            Stuff::Straw,
            Stuff::Foliage,
            Stuff::Cloth,
        ]
    );
    let drops: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| !s.keeps()).collect();
    assert_eq!(
        drops,
        [
            Stuff::Stone,
            Stuff::Plaster,
            Stuff::Cobble,
            Stuff::Gravel,
            Stuff::Clay,
            Stuff::Glass,
            Stuff::Lead,
            Stuff::Metal,
            Stuff::Water,
            Stuff::Air,
        ]
    );
    // Every floor surface, every yard material and every mission look.
    let floors: Vec<Stuff> = [
        SurfaceKind::Earth,
        SurfaceKind::Cobble,
        SurfaceKind::Wood,
        SurfaceKind::Straw,
        SurfaceKind::Stone,
        SurfaceKind::Grass,
        SurfaceKind::Carpet,
        SurfaceKind::Gravel,
    ]
    .into_iter()
    .map(SurfaceKind::stuff)
    .collect();
    assert_eq!(
        floors,
        [
            S::Earth,
            S::Cobble,
            S::Wood,
            S::Straw,
            S::Stone,
            S::Grass,
            S::Carpet,
            S::Gravel
        ]
    );
    let mats: Vec<Stuff> = Mat::ALL.into_iter().map(Stuff::of_mat).collect();
    assert_eq!(
        mats,
        [
            S::Stone,   // Limestone
            S::Stone,   // StoneTrim
            S::Plaster, // Plaster
            S::Wood,    // Oak
            S::Wood,    // OakDark
            S::Cobble,  // Cobble
            S::Earth,   // Ground
            S::Straw,   // Straw
            S::Metal,   // Iron
            S::Cloth,   // Linen
            S::Cloth,   // TargetPaint
            S::Air,     // Flame
            S::Air,     // Ember
            S::Cloth,   // Wax
            S::Cloth,   // Crust
            S::Metal,   // Silver
            S::Metal,   // Brass
            S::Cloth,   // Leather
            S::Cloth,   // LeatherDark
            S::Cloth,   // Quilt
            S::Cloth,   // Wool
            S::Cloth,   // Cloth
            S::Cloth,   // Apple
            S::Cloth,   // Cheese
            S::Wood,    // Bark
            S::Wood,    // BirchBark
            S::Foliage, // Leaves
            S::Foliage, // LeavesDark
            S::Foliage, // LeavesLight
            S::Foliage, // Needles
            S::Cloth,   // Felt
            S::Cloth,   // Bedding
            S::Cloth,   // Cord
            S::Cloth,   // Rope
            S::Metal,   // RustyIron
            S::Metal,   // Blade
        ]
    );
    let looks: Vec<Stuff> = Look::ALL.into_iter().map(Look::stuff).collect();
    assert_eq!(
        looks,
        [
            S::Stone,   // Stone
            S::Stone,   // StoneTrim
            S::Stone,   // Flagstone
            S::Plaster, // Plaster
            S::Wood,    // Oak
            S::Wood,    // OakDark
            S::Wood,    // Timber
            S::Cobble,  // Cobble
            S::Earth,   // Earth
            S::Grass,   // Grass
            S::Gravel,  // Gravel
            S::Carpet,  // Carpet
            S::Carpet,  // CarpetBorder
            S::Cloth,   // Linen
            S::Cloth,   // Blanket
            S::Clay,    // RoofTile
            S::Clay,    // Slate
            S::Lead,    // Lead
            S::Metal,   // Iron
            S::Metal,   // Brass
            S::Foliage, // Foliage
            S::Wood,    // Bark
            S::Clay,    // Terracotta
            S::Wood,    // BookRed
            S::Wood,    // BookGreen
            S::Wood,    // BookBrown
            S::Cloth,   // Canvas
            S::Straw,   // Straw
            S::Water,   // Water
            S::Glass,   // WindowLit
            S::Glass,   // WindowDark
            S::Foliage, // Turnip
            S::Air,     // Flame
            S::Air,     // Ember
        ]
    );
}

#[test]
fn the_face_hit_gives_the_outward_normal() {
    let b = cube(Vec3::ZERO, Vec3::ONE);
    let c = Vec3::splat(0.5);
    for n in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        // From 1.5 m out along the face's normal, aimed at the middle.
        let from = c + n * 2.0;
        let (t, normal) = face_hit(from, c - n, &b).expect("a hit");
        assert_eq!(normal, n);
        assert!((t - 0.5).abs() < 1e-6, "{n}: {t}");
    }
    // Slanting in: the face entered last on the way in counts.
    let (t, normal) = face_hit(v(-1.0, 0.5, 0.75), v(1.0, 0.5, 0.25), &b).unwrap();
    assert_eq!(normal, Vec3::NEG_X);
    assert!((t - 0.5).abs() < 1e-6);
    // Parallel to a face, outside it; beside the box; short of it.
    assert_eq!(face_hit(v(-1.0, 2.0, 0.5), v(2.0, 2.0, 0.5), &b), None);
    assert_eq!(face_hit(v(-1.0, -1.0, 0.5), v(0.5, 3.0, 0.5), &b), None);
    assert_eq!(face_hit(v(-2.0, 0.5, 0.5), v(-0.5, 0.5, 0.5), &b), None);
    // Starting inside: at once, against the flight.
    let (t, normal) = face_hit(c, c + Vec3::X * 2.0, &b).unwrap();
    assert_eq!((t, normal), (0.0, Vec3::NEG_X));
    assert_eq!(face_hit(c, c, &b), Some((0.0, Vec3::ZERO)));
}

#[test]
fn a_tie_between_the_edge_and_a_house_front_takes_the_house() {
    // An edge box and a house front with their faces in one plane, the
    // edge first in the list; a nearer box, and a wall behind.
    let edge = cube(v(-5.0, 0.0, 30.0), v(5.0, 9.0, 31.0));
    let house = cube(v(0.0, 0.0, 30.0), v(4.0, 6.0, 38.0));
    let behind = cube(v(-5.0, 0.0, 33.0), v(5.0, 9.0, 34.0));
    let boxes = [edge, house, behind];
    let stuff = [Stuff::Air, Stuff::Plaster, Stuff::Stone];
    let (from, to) = (v(2.0, 2.0, 28.0), v(2.0, 2.0, 32.0));
    let h = first_hit(from, to, &boxes, &stuff).unwrap();
    assert_eq!((h.index, h.normal), (1, Vec3::NEG_Z));
    assert!(h.point.abs_diff_eq(v(2.0, 2.0, 30.0), 1e-5));
    assert!((h.t - 0.5).abs() < 1e-6);
    // Beside the house only the edge is there.
    let h = first_hit(v(-2.0, 2.0, 28.0), v(-2.0, 2.0, 32.0), &boxes, &stuff).unwrap();
    assert_eq!(h.index, 0);
    // An edge nearer by more than the tie wins.
    let near = cube(v(-5.0, 0.0, 29.99), v(5.0, 9.0, 31.0));
    let h = first_hit(from, to, &[near, house], &[Stuff::Air, Stuff::Plaster]).unwrap();
    assert_eq!(h.index, 0);
    // One nearer by 0.05 mm, within the tie, still loses to the house.
    let close = cube(v(-5.0, 0.0, 29.999_95), v(5.0, 9.0, 31.0));
    let h = first_hit(from, to, &[close, house], &[Stuff::Air, Stuff::Plaster]).unwrap();
    assert_eq!(h.index, 1);
    // A box with no material (a world built by hand) is no edge.
    let h = first_hit(from, to, &boxes, &[Stuff::Air]).unwrap();
    assert_eq!(h.index, 1);
    let h = first_hit(from, to, &[house, edge], &[]).unwrap();
    assert_eq!(h.index, 0);
    assert_eq!(first_hit(from, v(2.0, 2.0, 29.0), &boxes, &stuff), None);
    // A segment of no length inside two boxes: the one that is not edge.
    let inside = v(1.0, 1.0, 30.5);
    assert_eq!(first_hit(inside, inside, &boxes, &stuff).unwrap().index, 1);
    // The mansion's street fronts stand at z 30, where its edge begins:
    // shot from the street, the arrow meets the house, stone below 3 m and
    // plaster above (`building()`).
    let app = level(MissionId::Mansion);
    let w = app.world().resource::<StaticWorld>();
    let edge = |z: f32| {
        w.collision.boxes.iter().zip(&w.stuff).any(|(b, s)| {
            *s == Stuff::Air && (b.min.z - z).abs() < 1e-4 && b.contains_xz(v(0.0, 0.0, z + 0.5))
        })
    };
    assert!(edge(30.0), "the edge starts at z 30");
    for (y, house) in [(2.0, Stuff::Stone), (5.0, Stuff::Plaster)] {
        let (h, own, _) = shoot(&app, v(0.0, y, 28.0), v(0.0, y, 32.0));
        assert_eq!((own, h.normal), (house, Vec3::NEG_Z), "at {y} m");
        assert!((h.point.z - 30.0).abs() < 1e-4, "{}", h.point);
    }
}

#[test]
fn the_drop_point_lies_on_the_highest_box_below() {
    let floor = cube(v(-5.0, -0.2, -5.0), v(5.0, 0.0, 5.0));
    let wall = cube(v(-5.0, 0.0, 1.0), v(5.0, 4.0, 1.5));
    let crate_ = cube(v(0.0, 0.0, 0.2), v(1.0, 0.9, 1.0));
    let shelf = cube(v(0.0, 2.5, 0.0), v(1.0, 2.6, 1.0));
    let rail = cube(v(-5.0, 0.0, 0.85), v(5.0, 1.5, 0.95));
    let boxes = [floor, wall, crate_, shelf, rail];
    let mut stuff = [
        Stuff::Stone,
        Stuff::Stone,
        Stuff::Wood,
        Stuff::Wood,
        Stuff::Air,
    ];
    // Above the crate, below the shelf: on the crate, 0.1 m off the wall.
    let lies = drop_point(&boxes, &stuff, &hit(1, v(0.5, 2.0, 1.0), Vec3::NEG_Z));
    assert_eq!(lies, Some(v(0.5, 0.9, 0.9)));
    // Above the shelf: on the shelf.
    let lies = drop_point(&boxes, &stuff, &hit(1, v(0.5, 3.0, 1.0), Vec3::NEG_Z));
    assert_eq!(lies, Some(v(0.5, 2.6, 0.9)));
    // Beside the crate: on the floor, never on the air rail.
    let lies = drop_point(&boxes, &stuff, &hit(1, v(3.0, 2.0, 1.0), Vec3::NEG_Z));
    assert_eq!(lies, Some(v(3.0, 0.0, 0.9)));
    // From the far side of the wall: on the floor there.
    let lies = drop_point(&boxes, &stuff, &hit(1, v(0.5, 2.0, 1.5), Vec3::Z));
    assert_eq!(lies, Some(v(0.5, 0.0, 1.6)));
    // Off the end of the wall, past the floor, nothing is below: gone.
    let lies = drop_point(&boxes, &stuff, &hit(1, v(5.0, 2.0, 1.2), Vec3::X));
    assert_eq!(lies, None);
    // On a top face it lies where it hit; on an edge's top it drops below.
    let top = v(0.5, 0.9, 0.5);
    assert_eq!(drop_point(&boxes, &stuff, &hit(2, top, Vec3::Y)), Some(top));
    stuff[2] = Stuff::Air;
    let lies = drop_point(&boxes, &stuff, &hit(2, top, Vec3::Y));
    assert_eq!(lies, Some(v(0.5, 0.0, 0.5)));
    // An underside drops below the box it hit.
    let lies = drop_point(&boxes, &stuff, &hit(3, v(0.5, 2.5, 0.5), Vec3::NEG_Y));
    assert_eq!(lies, Some(v(0.5, 0.0, 0.5)));
}

#[test]
fn an_arrow_on_stone_breaks_one_time_in_four() {
    // The count of 4,000 drops per level as study T2 measured it.
    let yard = practice_yard().layout.name;
    for (name, broken) in [
        (yard.as_str(), 1_018),
        (
            rr_core::campaign::layout(MissionId::Mansion).unwrap().name,
            1_005,
        ),
        (
            rr_core::campaign::layout(MissionId::Warehouse)
                .unwrap()
                .name,
            1_020,
        ),
    ] {
        let seed = seed_of(name);
        let n = (0..4_000).filter(|c| breaks(seed, *c)).count();
        assert_eq!(n, broken, "{name}");
    }
    // The pattern is fixed: the first drops in the yard.
    let first: Vec<u32> = (0..16).filter(|c| breaks(seed_of(&yard), *c)).collect();
    assert_eq!(first, [4, 11, 12]);
}

#[test]
fn coverings_are_drawn_boxes_on_a_collider_face() {
    let wall = SceneBox {
        center: v(0.0, 2.0, 0.0),
        half: v(2.0, 2.0, 0.25),
        rotation: Quat::IDENTITY,
        look: Some(Look::Plaster),
        collide: true,
        stuff: Stuff::Plaster,
        casts_shadow: true,
    };
    let panel = |z0: f32, z1: f32, look: Look| SceneBox {
        center: v(0.0, 0.5, f32::midpoint(z0, z1)),
        half: v(1.0, 0.5, (z1 - z0) * 0.5),
        look: Some(look),
        collide: false,
        stuff: look.stuff(),
        ..wall
    };
    let wainscot = panel(0.24, 0.275, Look::OakDark);
    let turned = SceneBox {
        rotation: Quat::from_rotation_y(0.3),
        ..wainscot
    };
    let hidden = SceneBox {
        look: None,
        ..wainscot
    };
    let flame = panel(0.24, 0.275, Look::Flame);
    let away = panel(0.4, 0.45, Look::OakDark);
    let inside = panel(-0.2, 0.2, Look::Oak);
    let boxes = [wall, wainscot, turned, hidden, flame, away, inside];
    assert_eq!(
        coverings(&boxes),
        [Covering {
            aabb: wainscot.aabb(),
            stuff: Stuff::Wood,
        }]
    );
    // Within 1.1 cm of the face counts; further off does not.
    let gap = panel(0.26, 0.3, Look::Carpet);
    let off = panel(0.262, 0.3, Look::Carpet);
    assert_eq!(coverings(&[wall, gap, off]).len(), 1);
}

#[test]
fn the_outermost_covering_over_a_face_counts() {
    let border = Covering {
        aabb: cube(v(-11.5, 1.3, 2.4), v(-11.488, 2.9, 5.6)),
        stuff: Stuff::Carpet,
    };
    let cloth = Covering {
        aabb: cube(v(-11.5, 1.4, 2.5), v(-11.47, 2.8, 5.5)),
        stuff: Stuff::Cloth,
    };
    let behind = Covering {
        aabb: cube(v(-11.6, 1.0, 2.0), v(-11.51, 3.0, 6.0)),
        stuff: Stuff::Metal,
    };
    let list = [border, cloth, behind];
    let face = Vec3::X;
    assert_eq!(
        covering_at(&list, v(-11.5, 2.0, 4.0), face),
        Some(Stuff::Cloth)
    );
    assert_eq!(
        covering_at(&list, v(-11.5, 1.35, 4.0), face),
        Some(Stuff::Carpet)
    );
    assert_eq!(covering_at(&list, v(-11.5, 3.5, 4.0), face), None);
    // Alone, a covering behind the face is no covering, though the point
    // lies within its reach.
    assert_eq!(covering_at(&[behind], v(-11.5, 2.0, 4.0), face), None);
    // Seen from the other side the same boxes lie behind the face.
    assert_eq!(
        covering_at(&list, v(-11.5, 2.0, 4.0), Vec3::NEG_X),
        Some(Stuff::Metal)
    );
}

#[test]
fn a_top_face_reads_the_floor_zone_and_a_side_its_covering() {
    let zones = [
        ZoneSpec {
            surface: SurfaceKind::Earth,
            bounds: cube(v(-10.0, -0.1, -10.0), v(10.0, 0.5, 10.0)),
        },
        ZoneSpec {
            surface: SurfaceKind::Cobble,
            bounds: cube(v(-1.0, -0.1, -1.0), v(1.0, 0.5, 1.0)),
        },
    ];
    let wainscot = Covering {
        aabb: cube(v(-1.0, 0.0, 2.0), v(1.0, 1.0, 2.03)),
        stuff: Stuff::Wood,
    };
    let at = |own, p: Vec3, n| material_at(&zones, &[wainscot], own, p.y, p, n);
    // Later zones win; outside every zone the box speaks.
    assert_eq!(at(Stuff::Earth, v(0.0, 0.0, 0.0), Vec3::Y), Stuff::Cobble);
    assert_eq!(at(Stuff::Earth, v(5.0, 0.0, 0.0), Vec3::Y), Stuff::Earth);
    assert_eq!(at(Stuff::Wood, v(5.0, 0.9, 0.0), Vec3::Y), Stuff::Wood);
    // A zone reads only near its floor side: the stone step on earth at
    // 0.1 m does, a chair seat at 0.46 m and a stool at 0.41 m inside the
    // zone do not; the margin is 0.2 m.
    assert_eq!(at(Stuff::Stone, v(5.0, 0.1, 0.0), Vec3::Y), Stuff::Earth);
    assert_eq!(at(Stuff::Wood, v(0.0, 0.46, 0.0), Vec3::Y), Stuff::Wood);
    assert_eq!(at(Stuff::Wood, v(0.0, 0.41, 0.0), Vec3::Y), Stuff::Wood);
    let rampart = ZoneSpec {
        surface: SurfaceKind::Cobble,
        bounds: cube(v(17.6, 3.8, -8.0), v(20.0, 4.6, 4.0)),
    };
    let on = |top: f32| floor_zone(&[rampart], top, v(19.0, top, 0.0)).map(|z| z.surface);
    assert_eq!(
        (on(4.0), on(4.000_5), on(4.002)),
        (Some(SurfaceKind::Cobble), Some(SurfaceKind::Cobble), None)
    );
    // A side face: the covering over it, else the box.
    assert_eq!(at(Stuff::Plaster, v(0.0, 0.5, 2.0), Vec3::Z), Stuff::Wood);
    assert_eq!(
        at(Stuff::Plaster, v(0.0, 1.5, 2.0), Vec3::Z),
        Stuff::Plaster
    );
    // Nothing is drawn on the edge of a level.
    assert_eq!(at(Stuff::Air, v(0.0, 0.0, 0.0), Vec3::Y), Stuff::Air);
    assert_eq!(at(Stuff::Air, v(0.0, 0.5, 2.0), Vec3::Z), Stuff::Air);
}

/// A level as the game builds it.
fn level(id: MissionId) -> App {
    let mut app = game_app();
    crate::flow::start_mission(app.world_mut(), id);
    run(&mut app, 3);
    app
}

/// The first box from `a` to `b` in a level, and what is met there.
fn shoot(app: &App, a: Vec3, b: Vec3) -> (Hit, Stuff, Stuff) {
    let w = app.world().resource::<StaticWorld>();
    let h = first_hit(a, b, &w.collision.boxes, &w.stuff).expect("a hit");
    let own = w.stuff[h.index];
    let top = w.collision.boxes[h.index].max.y;
    let met = material_at(&w.zones, &w.coverings, own, top, h.point, h.normal);
    (h, own, met)
}

fn lies(app: &App, h: &Hit) -> Option<Vec3> {
    let w = app.world().resource::<StaticWorld>();
    drop_point(&w.collision.boxes, &w.stuff, h)
}

#[test]
fn every_collider_of_each_level_has_a_stuff() {
    // A new collider must be given a thought-out material: the count by
    // material of each level is fixed here and changes only on purpose.
    let mut got = Vec::new();
    let mut want = Vec::new();
    for (id, count, table) in [
        (MissionId::Tutorial, 75, yard_table()),
        (MissionId::Mansion, 232, mansion_table()),
        (MissionId::Warehouse, 126, warehouse_table()),
    ] {
        let mut app = level(id);
        let world = app.world_mut();
        let colliders = world.query::<&Collider>().iter(world).count();
        // One list per level: the level before took its own with it, and
        // the yard's spawner adds none to a mission.
        let lists = world.query::<&Coverings>().iter(world).count();
        assert_eq!(lists, 1, "{id:?}");
        let w = world.resource::<StaticWorld>();
        assert_eq!(w.stuff.len(), count, "{id:?}");
        assert_eq!(w.collision.boxes.len(), count, "{id:?}");
        assert_eq!(colliders, count, "{id:?}");
        let mut by = BTreeMap::new();
        for s in &w.stuff {
            *by.entry(*s).or_insert(0usize) += 1;
        }
        got.push((id, by));
        want.push((id, table));
    }
    assert_eq!(got, want);
}

fn yard_table() -> BTreeMap<Stuff, usize> {
    BTreeMap::from([
        (Stuff::Wood, 26),
        (Stuff::Earth, 1),
        (Stuff::Straw, 6),
        (Stuff::Stone, 30),
        (Stuff::Plaster, 7),
        (Stuff::Metal, 3),
        // The two lengths of the rampart's railing.
        (Stuff::Air, 2),
    ])
}

fn mansion_table() -> BTreeMap<Stuff, usize> {
    BTreeMap::from([
        (Stuff::Wood, 88),
        (Stuff::Earth, 1),
        (Stuff::Grass, 2),
        (Stuff::Foliage, 3),
        (Stuff::Stone, 61),
        (Stuff::Plaster, 45),
        (Stuff::Cobble, 5),
        (Stuff::Clay, 1),
        // The four edges, 13 banister steps and 9 railings.
        (Stuff::Air, 26),
    ])
}

fn warehouse_table() -> BTreeMap<Stuff, usize> {
    BTreeMap::from([
        (Stuff::Wood, 56),
        (Stuff::Earth, 1),
        (Stuff::Cloth, 2),
        (Stuff::Stone, 15),
        (Stuff::Plaster, 4),
        (Stuff::Lead, 5),
        (Stuff::Metal, 5),
        // The four edges, the quay edge, the guard beside the rope, 30
        // banister steps and 2 railings.
        (Stuff::Air, 38),
    ])
}

#[test]
fn the_walls_change_stuff_at_their_split() {
    // The mansion shell: stone up to 3.5 m, plaster above; seen from the
    // front court at x -7.
    let app = level(MissionId::Mansion);
    let at = |y: f32| shoot(&app, v(-7.0, y, 12.0), v(-7.0, y, 6.0)).1;
    assert_eq!((at(3.3), at(3.7)), (Stuff::Stone, Stuff::Plaster));
    // The warehouse shell: stone up to 4.0 m, oak planks above; from the
    // quay at x 6.
    let app = level(MissionId::Warehouse);
    let at = |y: f32| shoot(&app, v(6.0, y, 14.0), v(6.0, y, 6.0)).1;
    assert_eq!((at(3.8), at(4.2)), (Stuff::Stone, Stuff::Wood));
}

#[test]
fn an_arrow_on_the_wainscot_stays() {
    // The guest room's wall is plaster; the oak wainscot on it keeps.
    let app = level(MissionId::Mansion);
    let (h, own, met) = shoot(&app, v(-7.0, 4.0, 5.0), v(-7.0, 4.0, 9.0));
    assert_eq!(
        (own, met, h.normal),
        (Stuff::Plaster, Stuff::Wood, Vec3::NEG_Z)
    );
    assert!(met.keeps());
    // Above the rail the plaster drops it.
    let (_, own, met) = shoot(&app, v(-7.0, 5.0, 5.0), v(-7.0, 5.0, 9.0));
    assert_eq!((own, met), (Stuff::Plaster, Stuff::Plaster));
}

#[test]
fn an_arrow_on_a_yard_path_drops() {
    // The ground is earth; the cobbled path by the gate drops an arrow,
    // which lies where it hit.
    let app = level(MissionId::Tutorial);
    let (h, own, met) = shoot(&app, v(0.0, 2.0, 12.0), v(0.0, -1.0, 12.0));
    assert_eq!((own, met, h.normal), (Stuff::Earth, Stuff::Cobble, Vec3::Y));
    assert!(!met.keeps());
    assert_eq!(lies(&app, &h), Some(h.point));
    // On the lawn beside it the earth keeps.
    let (_, _, met) = shoot(&app, v(12.0, 2.0, 8.0), v(12.0, -1.0, 8.0));
    assert_eq!(met, Stuff::Earth);
}

#[test]
fn a_floor_zone_counts_only_at_its_floor() {
    // The cobbled path in the yard and the gravel path in the mansion's
    // garden read their zone; so does the rampart's walk, whose zone
    // starts 0.2 m below it.
    let app = level(MissionId::Tutorial);
    let (_, own, met) = shoot(&app, v(0.0, 2.0, 12.0), v(0.0, -1.0, 12.0));
    assert_eq!((own, met), (Stuff::Earth, Stuff::Cobble));
    assert_eq!(zone_under(&app, v(19.0, 6.0, -4.0)), (4.0, Some(3.8)));
    // The oak block by the archery butts stands inside the straw's zone,
    // 0.45 m above its floor, and reads its own wood, not straw.
    let (h, own, met) = shoot(&app, v(15.6, 2.0, -14.0), v(15.6, -1.0, -14.0));
    assert_eq!((own, met), (Stuff::Wood, Stuff::Wood));
    let zones = &app.world().resource::<StaticWorld>().zones;
    assert!(
        zones.iter().any(|z| z.bounds.contains(h.point)),
        "{}",
        h.point
    );
    assert_eq!(zone_under(&app, v(15.6, 2.0, -14.0)), (0.35, None));
    let app = level(MissionId::Mansion);
    let (_, own, met) = shoot(&app, v(-7.0, 2.0, -12.0), v(-7.0, -1.0, -12.0));
    assert_eq!((own, met), (Stuff::Grass, Stuff::Gravel));
    // A dining chair's seat reads its own wood; it stands above the top of
    // the carpet's zone (0.45 m), so no zone holds it. A step halfway up the
    // stairs reads its own wood too, though the stairs' zone covers the
    // whole flight.
    let (h, own, met) = shoot(&app, v(-7.5, 2.0, 2.55), v(-7.5, -1.0, 2.55));
    assert_eq!((own, met), (Stuff::Wood, Stuff::Wood));
    assert!((h.point.y - 0.46).abs() < 1e-4, "{}", h.point);
    assert_eq!(zone_under(&app, v(-7.5, 2.0, 2.55)).1, None);
    let (top, zone) = zone_under(&app, v(-2.0, 4.0, -2.36));
    assert!((top - 2.527_778).abs() < 1e-4, "{top}");
    assert_eq!(zone, None);
}

/// The top met by a shot straight down from `from`, and the floor side of
/// the zone it reads, if any.
fn zone_under(app: &App, from: Vec3) -> (f32, Option<f32>) {
    let (h, _, _) = shoot(app, from, from - Vec3::Y * 10.0);
    assert_eq!(h.normal, Vec3::Y);
    let w = app.world().resource::<StaticWorld>();
    let top = w.collision.boxes[h.index].max.y;
    (
        top,
        floor_zone(&w.zones, top, h.point).map(|z| z.bounds.min.y),
    )
}

#[test]
fn an_arrow_on_a_wall_above_a_crate_lies_on_the_crate() {
    let app = level(MissionId::Mansion);
    // The dining room's stone wall above the sideboard.
    let (h, own, met) = shoot(&app, v(-8.0, 1.15, 4.0), v(-14.0, 1.15, 4.0));
    assert_eq!((own, met), (Stuff::Stone, Stuff::Stone));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(-11.4, 0.9, 4.0), 1e-4), "{p}");
    // The steward's wall above the bookcase.
    let (h, _, met) = shoot(&app, v(8.0, 2.5, -3.0), v(14.0, 2.5, -3.0));
    assert!(!met.keeps());
    let p = lies(&app, &h).expect("it lies");
    assert!((p.y - 2.0).abs() < 1e-4, "{p}");
}

#[test]
fn an_arrow_on_the_upstairs_outer_wall_drops_on_the_shooters_side() {
    let app = level(MissionId::Mansion);
    // From the guest room: on the upper floor, in reach.
    let (h, _, met) = shoot(&app, v(-7.0, 5.0, 5.0), v(-7.0, 5.0, 9.0));
    assert_eq!(met, Stuff::Plaster);
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(-7.0, 3.5, 7.4), 1e-4), "{p}");
    // From the front court: at the foot of the wall, not at -3.2 m.
    let (h, _, met) = shoot(&app, v(-7.0, 5.0, 12.0), v(-7.0, 5.0, 6.0));
    assert_eq!(met, Stuff::Plaster);
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(-7.0, 0.0, 8.1), 1e-4), "{p}");
}

#[test]
fn an_arrow_at_the_edge_of_the_level_is_removed() {
    // Over the mansion's east wall only the edge is there, and nothing
    // below to catch the arrow.
    let app = level(MissionId::Mansion);
    let (h, own, met) = shoot(&app, v(20.0, 5.0, 0.0), v(40.0, 5.0, 0.0));
    assert_eq!((own, met), (Stuff::Air, Stuff::Air));
    assert_eq!(lies(&app, &h), None);
    // The seed of the breaks is the name of the level the game built.
    let name = &app.world().resource::<LevelLayout>().name;
    assert_eq!(name, "The Fuchs Mansion, Linden Row");
}

#[test]
fn an_arrow_in_a_railing_drops_at_its_foot() {
    // The rampart's railing is five posts over 7.4 m: shot from the walk,
    // the arrow lies on the walk; shot from the yard, at the foot of the
    // rampart.
    let app = level(MissionId::Tutorial);
    let (h, own, met) = shoot(&app, v(19.0, 4.4, -4.0), v(17.0, 4.4, -4.0));
    assert_eq!((own, met, h.normal), (Stuff::Air, Stuff::Air, Vec3::X));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(17.82, 4.0, -4.0), 1e-4), "{p}");
    let (h, own, _) = shoot(&app, v(15.0, 4.4, -4.0), v(19.0, 4.4, -4.0));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::NEG_X));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(17.52, 0.0, -4.0), 1e-4), "{p}");
    // The oak rail on top meets the railing's box in one plane: the rail
    // counts, and keeps.
    let (h, own, met) = shoot(&app, v(19.0, 4.85, -4.0), v(17.0, 4.85, -4.0));
    assert_eq!((own, met), (Stuff::Wood, Stuff::Wood));
    assert!((h.point.x - 17.72).abs() < 1e-4, "{}", h.point);
    // The mansion's gallery over the stairs: from the landing, on the
    // landing; from the hall below, on the hall floor.
    let app = level(MissionId::Mansion);
    let (h, own, _) = shoot(&app, v(1.0, 4.0, -6.0), v(1.0, 4.0, -3.0));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::NEG_Z));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(1.0, 3.5, -4.69), 1e-4), "{p}");
    let (h, own, _) = shoot(&app, v(1.0, 4.0, -2.0), v(1.0, 4.0, -6.0));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::Z));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(1.0, 0.0, -4.41), 1e-4), "{p}");
    // Its banister, from a step of the flight: on that step.
    let (h, own, _) = shoot(&app, v(-2.0, 3.0, -2.36), v(0.0, 3.0, -2.36));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::NEG_X));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(-1.19, 2.527_778, -2.36), 1e-4), "{p}");
    // The warehouse's stair to the loft and the loft's railing.
    let app = level(MissionId::Warehouse);
    let (h, own, _) = shoot(&app, v(-10.0, 3.0, -2.0), v(-12.0, 3.0, -2.0));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::X));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(-10.81, 2.8, -2.0), 1e-4), "{p}");
    let (h, own, _) = shoot(&app, v(0.0, 4.5, -6.0), v(0.0, 4.5, -3.0));
    assert_eq!((own, h.normal), (Stuff::Air, Vec3::NEG_Z));
    let p = lies(&app, &h).expect("it lies");
    assert!(p.abs_diff_eq(v(0.0, 4.0, -4.19), 1e-4), "{p}");
}

/// The railings, banister steps and rampart railings of a level: the
/// invisible boxes, 0.8 to 1.05 m high and at most 11.5 cm thick.
fn railings(w: &StaticWorld) -> Vec<usize> {
    (0..w.collision.boxes.len())
        .filter(|i| {
            let size = w.collision.boxes[*i].max - w.collision.boxes[*i].min;
            size.y > 0.8 && size.y < 1.05 && size.x.min(size.z) < 0.115
        })
        .collect()
}

/// Points on the face of `aabb` with outward normal `normal`, every
/// 0.1 m and 1 cm in from its edges.
fn face_points(aabb: &Aabb, normal: Vec3) -> Vec<Vec3> {
    let axis = normal.abs().max_position();
    let across = [(axis + 1) % 3, (axis + 2) % 3];
    let span = |i: usize| aabb.max[i] - aabb.min[i] - 0.02;
    let steps = |i: usize| ((span(i) / 0.1).ceil() as usize).max(1);
    let at = |i: usize, k: usize| aabb.min[i] + 0.01 + span(i) * k as f32 / steps(i) as f32;
    let plane = if normal[axis] > 0.0 {
        aabb.max[axis]
    } else {
        aabb.min[axis]
    };
    let mut out = Vec::new();
    for first in 0..=steps(across[0]) {
        for second in 0..=steps(across[1]) {
            let mut point = Vec3::ZERO;
            point[axis] = plane;
            point[across[0]] = at(across[0], first);
            point[across[1]] = at(across[1], second);
            out.push(point);
        }
    }
    out
}

#[test]
fn every_railing_face_has_a_drop_point() {
    // Every railing is Air, stands on its own floor, and drops an arrow
    // from each face a flight can reach; where a box that is not Air
    // meets the face in one plane, that box counts.
    for (id, count, points) in [
        (MissionId::Tutorial, 2, 2_280),
        (MissionId::Mansion, 22, 7_226),
        (MissionId::Warehouse, 32, 6_412),
    ] {
        let app = level(id);
        let w = app.world().resource::<StaticWorld>();
        let boxes = &w.collision.boxes;
        let rails = railings(w);
        assert_eq!(rails.len(), count, "{id:?}");
        let mut faces = 0;
        for &i in &rails {
            let b = boxes[i];
            assert_eq!(w.stuff[i], Stuff::Air, "{id:?} {b:?}");
            // Under it lies its own floor, not the floor below.
            let centre = (b.min + b.max) * 0.5;
            let under = hit(i, centre.with_y(b.min.y + 0.01), Vec3::Y);
            let floor = drop_point(boxes, &w.stuff, &under).expect("a floor");
            assert!((floor.y - b.min.y).abs() < 1e-3, "{id:?} {b:?}: {floor}");
            for n in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y] {
                for q in face_points(&b, n) {
                    let near = q + n * 0.01;
                    if boxes.iter().any(|o| o.contains(near)) {
                        continue;
                    }
                    faces += 1;
                    let p = drop_point(boxes, &w.stuff, &hit(i, q, n));
                    assert!(p.is_some(), "{id:?} {b:?} {q} {n}");
                    // A box that is not Air with a face through the same
                    // point wins the tie (two railings may meet in a corner).
                    let (from, to) = (q + n * 0.05, q - n * 0.02);
                    let solid = boxes.iter().zip(&w.stuff).any(|(o, s)| {
                        *s != Stuff::Air
                            && face_hit(from, to, o)
                                .is_some_and(|(t, _)| from.lerp(to, t).distance(q) < 1e-3)
                    });
                    let h = first_hit(from, to, boxes, &w.stuff).expect("a hit");
                    assert_eq!(w.stuff[h.index] != Stuff::Air, solid, "{id:?} {q} {n}");
                }
            }
        }
        assert_eq!(faces, points, "{id:?}");
    }
}
