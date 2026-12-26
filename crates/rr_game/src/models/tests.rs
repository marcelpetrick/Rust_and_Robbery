// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of models, the prop catalogue and the mesh library.

use super::*;
use crate::guards::model::paint::Paint;
use crate::guards::model::shape::Tile;
use crate::textures::{TextureSettings, Wear};
use std::f32::consts::PI;

fn every_kind() -> Vec<PropKind> {
    vec![
        PropKind::Candle {
            height: 0.18,
            seed: 5,
        },
        PropKind::CandleStand { height: 1.1 },
        PropKind::Torch { seed: 6 },
        PropKind::Brazier {
            height: 1.0,
            seed: 7,
        },
        PropKind::Bread { seed: 8 },
        PropKind::Apple { seed: 9 },
        PropKind::Cheese { seed: 10 },
        PropKind::Goblet { seed: 11 },
        PropKind::Jar { seed: 12 },
        PropKind::CoinPurse { seed: 13 },
        PropKind::Spoon { seed: 14 },
        PropKind::Bow { seed: 15 },
        PropKind::Quiver { seed: 16 },
        PropKind::Meat,
        PropKind::Table {
            size: Vec3::new(1.6, 0.75, 0.8),
            seed: 17,
        },
        PropKind::Bench {
            size: Vec3::new(2.0, 0.45, 0.5),
            back: 0.45,
            seed: 18,
        },
        PropKind::Chair {
            size: Vec3::new(0.44, 0.46, 0.44),
            back: 1.0,
            seed: 19,
        },
        PropKind::Chest {
            size: Vec3::new(1.0, 0.6, 0.6),
            seed: 20,
        },
        PropKind::ChestBody {
            size: Vec3::new(1.0, 0.6, 0.6),
            seed: 26,
            padlock: true,
        },
        PropKind::ChestLid {
            size: Vec3::new(1.0, 0.6, 0.6),
            seed: 27,
        },
        PropKind::Coins { seed: 28 },
        PropKind::Crate {
            size: Vec3::new(0.9, 0.9, 0.9),
            dark: true,
            seed: 21,
        },
        PropKind::Barrel {
            radius: 0.33,
            height: 0.9,
            seed: 22,
        },
        PropKind::Bookcase {
            size: Vec3::new(3.0, 2.4, 0.45),
            seed: 23,
        },
        PropKind::Desk {
            size: Vec3::new(2.0, 0.8, 1.0),
            seed: 24,
        },
    ]
}

#[test]
fn models_merge_pieces_by_material() {
    let card = geom::card(1.0, 1.0);
    let mut m = Model::default();
    m.add(Mat::Oak, &card);
    m.add(Mat::Iron, &card);
    m.add(Mat::Oak, &card);
    assert_eq!(m.pieces.len(), 2);
    assert_eq!(m.pieces[0].0, Mat::Oak);
    assert_eq!(m.pieces[0].1.positions.len(), 8);
    assert_eq!(m.triangles(), 6);
    assert!(m.uses(Mat::Iron));
    assert!(!m.uses(Mat::Wax));
    let (lo, hi) = m.bounds();
    assert!(lo.abs_diff_eq(Vec3::new(-0.5, 0.0, 0.0), 1e-6));
    assert!(hi.abs_diff_eq(Vec3::new(0.5, 1.0, 0.0), 1e-6));
    let up = m.moved(Mat4::from_translation(Vec3::Y));
    assert!(up.bounds().0.abs_diff_eq(Vec3::new(-0.5, 1.0, 0.0), 1e-6));
    assert_eq!(Model::default().bounds(), (Vec3::ZERO, Vec3::ZERO));
}

#[test]
fn canonical_kinds_wrap_seeds_and_round_sizes() {
    for kind in every_kind() {
        let c = kind.canonical();
        assert_eq!(c, c.canonical(), "{kind:?}");
        let text = format!("{c:?}");
        assert!(
            !text.contains("seed: 1") || text.contains("seed: 1 ") || text.contains("seed: 1}")
        );
    }
    assert_eq!(
        PropKind::Candle {
            height: 0.180_4,
            seed: 9
        }
        .canonical(),
        PropKind::Candle {
            height: 0.18,
            seed: 1
        }
    );
    assert_eq!(
        PropKind::Brazier {
            height: 0.999_9,
            seed: 6
        }
        .canonical(),
        PropKind::Brazier {
            height: 1.0,
            seed: 2
        }
    );
    assert_eq!(
        PropKind::CandleStand { height: 1.000_2 }.canonical(),
        PropKind::CandleStand { height: 1.0 }
    );
    assert_eq!(
        PropKind::ChestBody {
            size: Vec3::new(1.000_2, 0.6, 0.599_8),
            seed: 6,
            padlock: true,
        }
        .canonical(),
        PropKind::ChestBody {
            size: Vec3::new(1.0, 0.6, 0.6),
            seed: 2,
            padlock: true,
        }
    );
    assert_eq!(
        PropKind::ChestLid {
            size: Vec3::new(1.000_2, 0.6, 0.599_8),
            seed: 7,
        }
        .canonical(),
        PropKind::ChestLid {
            size: Vec3::new(1.0, 0.6, 0.6),
            seed: 3,
        }
    );
    assert_eq!(
        PropKind::Coins { seed: 9 }.canonical(),
        PropKind::Coins { seed: 1 }
    );
    assert_eq!(
        PropKind::Bow { seed: 7 }.canonical(),
        PropKind::Bow { seed: 3 }
    );
}

#[test]
fn chest_parts_and_coins_build_from_their_kinds() {
    let size = Vec3::new(1.0, 0.6, 0.6);
    for padlock in [false, true] {
        assert_eq!(
            build(PropKind::ChestBody {
                size,
                seed: 3,
                padlock
            }),
            furniture::chest_parts(size, 3, padlock).body
        );
    }
    assert_eq!(
        build(PropKind::ChestLid { size, seed: 3 }),
        furniture::chest_parts(size, 3, false).lid
    );
    assert_eq!(build(PropKind::Coins { seed: 3 }), props::coins(3));
}

#[test]
fn every_kind_builds_a_real_model() {
    for kind in every_kind() {
        let m = build(kind);
        assert!(
            m.triangles() > 40,
            "{kind:?} has {} triangles",
            m.triangles()
        );
        assert!(m.triangles() < 20_000, "{kind:?} is too heavy");
        for (mat, data) in &m.pieces {
            geom::tests::assert_well_formed(data);
            assert!(!data.indices.is_empty(), "{kind:?} {mat:?}");
        }
    }
}

fn app() -> App {
    let mut app = App::new();
    crate::add_headless_engine(&mut app);
    app.insert_resource(TextureSettings { max_size: 8 })
        .add_plugins((crate::textures::TexturePlugin, ModelsPlugin));
    app.update();
    app
}

#[test]
fn the_library_builds_each_prop_once_and_shares_meshes() {
    let mut app = app();
    let world = app.world_mut();
    let palette = world.resource::<GameMaterials>().clone();
    world.resource_scope(|world, mut library: Mut<ModelLibrary>| {
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            assert!(library.is_empty());
            let a = library.parts(PropKind::Goblet { seed: 1 }, &mut meshes);
            let b = library.parts(PropKind::Goblet { seed: 5 }, &mut meshes);
            assert_eq!(a, b, "seeds 1 and 5 are the same variant");
            assert_eq!(library.len(), 1);
            library.parts(PropKind::Goblet { seed: 2 }, &mut meshes);
            assert_eq!(library.len(), 2);
            assert_eq!(a[0].1, Mat::Silver);
            assert!(meshes.get(&a[0].0).is_some());
            let mut queue = bevy::ecs::world::CommandQueue::default();
            let mut commands = Commands::new(&mut queue, world);
            let root = spawn_prop(
                &mut commands,
                &mut library,
                &mut meshes,
                &palette,
                PropKind::Candle {
                    height: 0.18,
                    seed: 0,
                },
                Vec3::new(1.0, 2.0, 3.0),
                0.5,
                Name::new("candle"),
            );
            queue.apply(world);
            let t = world.get::<Transform>(root).unwrap();
            assert_eq!(t.translation, Vec3::new(1.0, 2.0, 3.0));
            assert!(t.rotation.abs_diff_eq(Quat::from_rotation_y(0.5), 1e-6));
            assert_eq!(world.get::<Name>(root).unwrap().as_str(), "candle");
            let children = world.get::<Children>(root).unwrap();
            let candle = build(PropKind::Candle {
                height: 0.18,
                seed: 0,
            });
            assert_eq!(children.len(), candle.pieces.len());
            let first = children[0];
            assert!(world.get::<Mesh3d>(first).is_some());
            assert_eq!(
                world
                    .get::<MeshMaterial3d<StandardMaterial>>(first)
                    .unwrap()
                    .0,
                palette.get(candle.pieces[0].0)
            );
        });
    });
}

#[test]
fn the_library_shares_cloth_by_rounded_size_and_variant() {
    use fixtures::Fabric;
    let mut app = app();
    let world = app.world_mut();
    world.resource_scope(|world, mut library: Mut<ModelLibrary>| {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let before = meshes.len();
        let size = Vec3::new(1.6, 0.55, 2.0);
        let canopy = Fabric::Canopy { size };
        let a = library.fabric(canopy, 1.0, &mut meshes);
        let nudged = Fabric::Canopy {
            size: size + Vec3::splat(3e-4),
        };
        assert_eq!(library.fabric(nudged, 1.0, &mut meshes), a);
        assert_ne!(library.fabric(canopy, 2.0, &mut meshes), a);
        let blanket = |seed| Fabric::Blanket { size, seed };
        let b = library.fabric(blanket(1), 1.0, &mut meshes);
        assert_eq!(library.fabric(blanket(1 + VARIANTS), 1.0, &mut meshes), b);
        assert_ne!(library.fabric(blanket(2), 1.0, &mut meshes), b);
        assert_eq!(meshes.len(), before + 4);
        // Cloth is not a prop.
        assert!(library.is_empty());
        let want = to_mesh(fixtures::fabric(canopy, 1.0));
        let got = meshes.get(&a).unwrap();
        assert_eq!(
            got.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3(),
            want.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
        );
    });
}

#[test]
fn every_prop_keeps_its_triangle_budget() {
    let v = Vec3::new;
    // The sample sizes, and the largest crate and bookcase the levels place.
    let budgets = [
        (PropKind::Torch { seed: 0 }, 1_500),
        (
            PropKind::Brazier {
                height: 0.98,
                seed: 0,
            },
            4_000,
        ),
        (
            PropKind::Candle {
                height: 0.18,
                seed: 0,
            },
            1_500,
        ),
        (PropKind::CandleStand { height: 1.1 }, 1_200),
        (
            PropKind::Table {
                size: v(1.8, 0.8, 1.0),
                seed: 0,
            },
            3_000,
        ),
        (
            PropKind::Bench {
                size: v(2.0, 0.45, 0.5),
                back: 0.45,
                seed: 0,
            },
            1_500,
        ),
        (
            PropKind::Chair {
                size: v(0.44, 0.46, 0.44),
                back: 1.0,
                seed: 0,
            },
            2_500,
        ),
        (
            PropKind::Chest {
                size: v(1.2, 0.55, 0.45),
                seed: 0,
            },
            2_500,
        ),
        (
            PropKind::ChestBody {
                size: v(1.0, 0.6, 0.6),
                seed: 0,
                padlock: true,
            },
            2_000,
        ),
        (
            PropKind::ChestLid {
                size: v(1.0, 0.6, 0.6),
                seed: 0,
            },
            800,
        ),
        (
            PropKind::Crate {
                size: v(0.9, 0.9, 0.9),
                dark: false,
                seed: 0,
            },
            1_500,
        ),
        (
            PropKind::Crate {
                size: v(0.96, 2.0, 0.91),
                dark: false,
                seed: 0,
            },
            2_600,
        ),
        (
            PropKind::Barrel {
                radius: 0.33,
                height: 0.9,
                seed: 0,
            },
            3_000,
        ),
        (
            PropKind::Bookcase {
                size: v(3.0, 2.4, 0.45),
                seed: 0,
            },
            12_000,
        ),
        (
            PropKind::Bookcase {
                size: v(5.0, 2.4, 0.5),
                seed: 0,
            },
            14_000,
        ),
        (
            PropKind::Desk {
                size: v(2.0, 0.8, 1.0),
                seed: 0,
            },
            2_500,
        ),
        // Fixtures: the largest bed, shelf and door leaves the levels place.
        (
            PropKind::Bed {
                size: v(2.0, 0.6, 3.0),
                seed: 0,
            },
            6_000,
        ),
        (
            PropKind::StrawPallet {
                size: v(1.75, 0.3, 1.95),
                seed: 0,
            },
            2_000,
        ),
        (
            PropKind::Ladder {
                height: 4.9,
                width: 0.56,
                seed: 0,
            },
            2_500,
        ),
        (
            PropKind::DoorLeaf {
                size: v(1.0, 2.1, 0.08),
                double: false,
                seed: 0,
            },
            3_000,
        ),
        (
            PropKind::DoorLeaf {
                size: v(2.0, 2.4, 0.08),
                double: true,
                seed: 0,
            },
            6_000,
        ),
        (
            PropKind::Rope {
                length: 4.0,
                seed: 0,
            },
            2_000,
        ),
        (PropKind::Pan { seed: 0 }, 800),
        (PropKind::Pot { seed: 0 }, 1_000),
        (
            PropKind::Shelf {
                size: v(1.8, 1.9, 0.4),
                boards: 4,
                seed: 0,
            },
            1_000,
        ),
        (PropKind::ArcheryButt { seed: 0 }, 2_500),
    ];
    for (kind, budget) in budgets {
        for seed in 0..VARIANTS {
            let k = match kind {
                PropKind::Torch { .. } => PropKind::Torch { seed },
                PropKind::Brazier { height, .. } => PropKind::Brazier { height, seed },
                PropKind::Candle { height, .. } => PropKind::Candle { height, seed },
                PropKind::Table { size, .. } => PropKind::Table { size, seed },
                PropKind::Bench { size, back, .. } => PropKind::Bench { size, back, seed },
                PropKind::Chair { size, back, .. } => PropKind::Chair { size, back, seed },
                PropKind::Chest { size, .. } => PropKind::Chest { size, seed },
                PropKind::ChestBody { size, padlock, .. } => PropKind::ChestBody {
                    size,
                    seed,
                    padlock,
                },
                PropKind::ChestLid { size, .. } => PropKind::ChestLid { size, seed },
                PropKind::Crate { size, dark, .. } => PropKind::Crate { size, dark, seed },
                PropKind::Barrel { radius, height, .. } => PropKind::Barrel {
                    radius,
                    height,
                    seed,
                },
                PropKind::Bookcase { size, .. } => PropKind::Bookcase { size, seed },
                PropKind::Desk { size, .. } => PropKind::Desk { size, seed },
                PropKind::Bed { size, .. } => PropKind::Bed { size, seed },
                PropKind::StrawPallet { size, .. } => PropKind::StrawPallet { size, seed },
                PropKind::Ladder { height, width, .. } => PropKind::Ladder {
                    height,
                    width,
                    seed,
                },
                PropKind::DoorLeaf { size, double, .. } => {
                    PropKind::DoorLeaf { size, double, seed }
                }
                PropKind::Rope { length, .. } => PropKind::Rope { length, seed },
                PropKind::Pan { .. } => PropKind::Pan { seed },
                PropKind::Pot { .. } => PropKind::Pot { seed },
                PropKind::Shelf { size, boards, .. } => PropKind::Shelf { size, boards, seed },
                PropKind::ArcheryButt { .. } => PropKind::ArcheryButt { seed },
                other => other,
            };
            let t = build(k).triangles();
            assert!(t <= budget, "{k:?}: {t} > {budget}");
        }
    }
}

/// The mesh children of a prop of `kind` spawned in a fresh app, each with
/// whether it carries `NotShadowCaster`.
fn shadow_flags_of(kind: PropKind) -> Vec<bool> {
    let mut app = app();
    let world = app.world_mut();
    let palette = world.resource::<GameMaterials>().clone();
    let root = world.resource_scope(|world, mut library: Mut<ModelLibrary>| {
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            let mut queue = bevy::ecs::world::CommandQueue::default();
            let mut commands = Commands::new(&mut queue, world);
            let root = spawn_prop(
                &mut commands,
                &mut library,
                &mut meshes,
                &palette,
                kind,
                Vec3::ZERO,
                0.0,
                (),
            );
            queue.apply(world);
            root
        })
    });
    let children = world.get::<Children>(root).unwrap().to_vec();
    children
        .iter()
        .map(|c| world.get::<bevy::light::NotShadowCaster>(*c).is_some())
        .collect()
}

#[test]
fn lamp_fittings_cast_no_shadow_and_furniture_does() {
    let fittings = [
        PropKind::Torch { seed: 1 },
        PropKind::Brazier {
            height: 0.98,
            seed: 0,
        },
    ];
    for kind in fittings {
        assert!(!kind.casts_shadow(), "{kind:?}");
        let flags = shadow_flags_of(kind);
        assert_eq!(
            flags.len(),
            build(kind.canonical()).pieces.len(),
            "{kind:?}"
        );
        assert!(flags.iter().all(|f| *f), "{kind:?}: {flags:?}");
    }
    for kind in every_kind() {
        // A candle has no shadow map, so its stand keeps its shadows.
        let fitting = matches!(kind, PropKind::Torch { .. } | PropKind::Brazier { .. });
        assert_eq!(kind.casts_shadow(), !fitting, "{kind:?}");
    }
    let table = PropKind::Table {
        size: Vec3::new(1.6, 0.75, 0.8),
        seed: 0,
    };
    let flags = shadow_flags_of(table);
    assert_eq!(flags.len(), build(table.canonical()).pieces.len());
    assert!(flags.iter().all(|f| !*f), "{flags:?}");
    let stand = PropKind::CandleStand { height: 1.1 };
    let flags = shadow_flags_of(stand);
    assert_eq!(flags.len(), build(stand.canonical()).pieces.len());
    assert!(flags.iter().all(|f| !*f), "candle stand: {flags:?}");
}

/// Area-weighted median of the metres per texture unit along U and along
/// V over the triangles of `data` (see [`geom::uv_frame`]).
fn median_uv_scale(data: &crate::level::mesh::MeshData) -> Vec2 {
    let mut us = Vec::new();
    let mut vs = Vec::new();
    for tri in data.indices.as_chunks::<3>().0 {
        if let Some((tu, tv, area)) = geom::uv_frame(data, *tri) {
            us.push((tu.length(), area));
            vs.push((tv.length(), area));
        }
    }
    let median = |mut xs: Vec<(f32, f32)>| {
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = xs.iter().map(|x| x.1).sum::<f32>() * 0.5;
        let mut run = 0.0;
        xs.iter()
            .find(|x| {
                run += x.1;
                run >= half
            })
            .map_or(0.0, |x| x.0)
    };
    Vec2::new(median(us), median(vs))
}

/// True when a piece wears one of the WISH-038 scans other than rope,
/// whose laid coordinates have their own test.
fn wears_a_new_scan(mat: Mat) -> bool {
    use crate::textures::Scan;
    matches!(
        mat.scan(),
        Some(Scan::Wool | Scan::Linen | Scan::Iron | Scan::Chainmail)
    )
}

/// The failures of one drawn mesh: no tangent per vertex, or a median
/// scale outside half to twice the tile its paint expects. Round a part
/// thinner than one step of its tile (the axis spans at most one step: U
/// round a rod, V round the wire of a ring) the texture carries the fewest
/// whole repeats its seam allows, so it may show finer than real there.
fn scale_problem(label: &str, data: &MeshData, tile: Tile) -> Option<String> {
    let size = tile.size;
    let s = median_uv_scale(data);
    let span = |k: usize| {
        data.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max)
            - data.uvs.iter().map(|uv| uv[k]).fold(f32::MAX, f32::min)
    };
    let ok = |x: f32, k: usize| {
        (0.5 * size..=2.0 * size).contains(&x) || (x < 0.5 * size && span(k) <= tile.step + 1e-4)
    };
    let tangents = data.tangents.len() == data.positions.len();
    (!(tangents && ok(s.x, 0) && ok(s.y, 1))).then(|| {
        format!(
            "{label}: tile {tile:?}, median {s}, spans {} {}, tangents {tangents}",
            span(0),
            span(1)
        )
    })
}

/// The meshes `build` adds to models, each as it was added, before it was
/// merged into the piece of its material.
pub(crate) fn added_parts<T>(build: impl FnOnce() -> T) -> Vec<(Mat, MeshData)> {
    ADDED.set(Some(Vec::new()));
    build();
    ADDED.take().unwrap_or_default()
}

/// The meshes `build` adds to outfits, each as it was added.
fn added_outfit_parts<T>(build: impl FnOnce() -> T) -> Vec<(Paint, MeshData)> {
    use crate::guards::model::shape::ADDED;
    ADDED.set(Some(Vec::new()));
    build();
    ADDED.take().unwrap_or_default()
}

#[test]
fn scanned_cloth_and_iron_show_at_their_real_scale() {
    // WISH-038: every mesh that wears the wool, linen, iron or mail scan
    // has a tangent per vertex and texture coordinates of about one unit
    // per tile of its material, so the scan shows at its real size. Each
    // mesh is checked as it was added, so one small part cannot hide in
    // the merged piece of its material.
    use crate::guards::model::body::{Segment, segment};
    use crate::guards::model::{GERALD, MILITIA, OTTOKAR, Side, WATCHMAN};
    let v = Vec3::new;
    let mut kinds = every_kind();
    kinds.extend([
        PropKind::Bed {
            size: v(2.0, 0.6, 3.0),
            seed: 0,
        },
        PropKind::Bed {
            size: v(1.4, 0.5, 2.0),
            seed: 1,
        },
        PropKind::StrawPallet {
            size: v(1.75, 0.3, 1.95),
            seed: 0,
        },
        PropKind::Ladder {
            height: 4.9,
            width: 0.56,
            seed: 0,
        },
        PropKind::DoorLeaf {
            size: v(2.0, 2.4, 0.08),
            double: true,
            seed: 0,
        },
        PropKind::Shelf {
            size: v(1.8, 1.9, 0.4),
            boards: 4,
            seed: 0,
        },
        PropKind::ArcheryButt { seed: 0 },
    ]);
    kinds.extend((0..4).map(|seed| PropKind::Pan { seed }));
    kinds.extend((0..4).map(|seed| PropKind::Pot { seed }));
    kinds.extend((0..4).map(|seed| PropKind::Candle { height: 0.2, seed }));
    let mut problems = Vec::new();
    let mut checked = 0;
    for k in kinds {
        for (mat, d) in &added_parts(|| build(k)) {
            if wears_a_new_scan(*mat) {
                checked += 1;
                problems.extend(scale_problem(
                    &format!("{k:?} {mat:?}"),
                    d,
                    Paint::Plain(*mat).tile(),
                ));
            }
        }
    }
    let segments = [
        Segment::Hips,
        Segment::Chest,
        Segment::Head,
        Segment::UpperArm(Side::Left),
        Segment::Forearm(Side::Left),
        Segment::Forearm(Side::Right),
        Segment::Thigh(Side::Left),
        Segment::Shin(Side::Left),
        Segment::Shin(Side::Right),
    ];
    for (name, look) in [
        ("Gerald", GERALD),
        ("Ottokar", OTTOKAR),
        ("watchman", WATCHMAN),
        ("militia", MILITIA),
    ] {
        for seg in segments {
            for (paint, d) in &added_outfit_parts(|| segment(&look, seg)) {
                let scanned = match paint {
                    Paint::Plain(m) | Paint::Dyed(m, _) => wears_a_new_scan(*m),
                    Paint::Iron(_) => wears_a_new_scan(Mat::Iron),
                    Paint::Mail(_) => true,
                    Paint::Eye | Paint::Horn => false,
                };
                if scanned {
                    checked += 1;
                    let label = format!("{name} {seg:?} {paint:?}");
                    problems.extend(scale_problem(&label, d, paint.tile()));
                }
            }
        }
    }
    for (name, model) in [
        ("sword", added_parts(crate::viewmodel::shapes::sword)),
        (
            "blackjack",
            added_parts(crate::viewmodel::shapes::blackjack),
        ),
        ("bow", added_parts(crate::viewmodel::shapes::bow)),
        ("arrow", added_parts(crate::viewmodel::shapes::arrow_body)),
    ] {
        for (mat, d) in &model {
            if wears_a_new_scan(*mat) {
                checked += 1;
                problems.extend(scale_problem(name, d, Paint::Plain(*mat).tile()));
            }
        }
    }
    assert!(checked > 60, "only {checked} pieces checked");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The extent of texture axis `axis` (0 for U, 1 for V) of a mesh that
/// closes on it: its coordinates start at zero, and a vertex at zero
/// shares its position and normal with one at the largest value, as round
/// a lathe, tube, loft or ellipsoid and along a ring. `None` for a mesh
/// that does not close on the axis.
fn closing_span(data: &MeshData, axis: usize) -> Option<f32> {
    let top = data.uvs.iter().map(|uv| uv[axis]).fold(0.0, f32::max);
    let bottom = data.uvs.iter().map(|uv| uv[axis]).fold(0.0, f32::min);
    let at = |x: f32| (0..data.uvs.len()).filter(move |&i| (data.uvs[i][axis] - x).abs() < 1e-5);
    let same = |a: [f32; 3], b: [f32; 3], eps: f32| {
        Vec3::from_array(a).distance(Vec3::from_array(b)) < eps
    };
    let closes = at(0.0).any(|i| {
        at(top).any(|j| {
            same(data.positions[i], data.positions[j], 1e-5)
                && same(data.normals[i], data.normals[j], 1e-3)
        })
    });
    (top > 1e-4 && bottom > -1e-5 && closes).then_some(top)
}

/// The failures of one mesh whose texture meets itself every `period`
/// units: an axis on which it closes and that does not span a whole
/// number of periods, so the texture jumps at the seam.
fn seam_problems(label: &str, data: &MeshData, period: f32) -> Vec<String> {
    (0..2)
        .filter_map(|axis| {
            let span = closing_span(data, axis)?;
            let n = span / period;
            ((n - n.round()).abs() > 1e-3)
                .then(|| format!("{label}: axis {axis} spans {span}, {n} repeats of {period}"))
        })
        .collect()
}

/// Tile units after which the texture of `mat` meets itself: its scan's
/// repeat in the default look, a whole tile without a scan.
fn seam_period(mat: Mat) -> f32 {
    mat.scan()
        .map_or(1.0, |s| s.world_size() / mat.world_size())
}

/// True for a period that a whole tile holds a whole number of times: the
/// painted materials and the scans of leather, quilting, wool, linen and
/// iron. The older scans of oak, straw and stone are not checked here.
fn whole_in_a_tile(period: f32) -> bool {
    let n = 1.0 / period;
    (n - n.round()).abs() < 1e-4
}

/// True for the materials whose seams the props and held items are
/// checked for: the painted ones and the WISH-038 scans. Leather and
/// quilting there keep the coordinates they were measured with for
/// WISH-029 (the wrapped grips show a seam, a known follow-up).
fn seam_checked_on_props(mat: Mat) -> bool {
    use crate::textures::Scan;
    let period = seam_period(mat);
    whole_in_a_tile(period) && !matches!(mat.scan(), Some(Scan::Leather | Scan::Quilt))
}

#[test]
fn textures_meet_themselves_round_every_part() {
    // WISH-029, WISH-038: wherever a part closes on itself (round a limb,
    // a tube, a turned or swept part, along a ring), its texture spans a
    // whole number of repeats, so no seam shows: the painted skin, hair
    // and brass, and the scans of wool, linen, iron and mail (whole ring
    // columns). Leather and quilting are checked on the guards only: the
    // leather grips of the held items keep their WISH-029 coordinates (a
    // follow-up). Each mesh is checked as it was added.
    use crate::guards::model::body::{Segment, segment};
    use crate::guards::model::{GERALD, MILITIA, OTTOKAR, Side, WATCHMAN};
    use crate::textures::Scan;
    let v = Vec3::new;
    let mut problems = Vec::new();
    let mut checked = 0;
    let mut kinds = every_kind();
    kinds.extend([
        PropKind::DoorLeaf {
            size: v(2.0, 2.4, 0.08),
            double: true,
            seed: 0,
        },
        PropKind::ArcheryButt { seed: 0 },
    ]);
    kinds.extend((0..4).map(|seed| PropKind::Pan { seed }));
    kinds.extend((0..4).map(|seed| PropKind::Pot { seed }));
    kinds.extend((0..4).map(|seed| PropKind::Candle { height: 0.2, seed }));
    let mut models: Vec<(String, Vec<(Mat, MeshData)>)> = kinds
        .into_iter()
        .map(|k| (format!("{k:?}"), added_parts(|| build(k))))
        .collect();
    models.extend([
        ("sword".into(), added_parts(crate::viewmodel::shapes::sword)),
        (
            "blackjack".into(),
            added_parts(crate::viewmodel::shapes::blackjack),
        ),
        ("bow".into(), added_parts(crate::viewmodel::shapes::bow)),
        (
            "arrow".into(),
            added_parts(crate::viewmodel::shapes::arrow_body),
        ),
    ]);
    for (name, parts) in &models {
        for (mat, d) in parts {
            if seam_checked_on_props(*mat) {
                checked += 1;
                let period = seam_period(*mat);
                problems.extend(seam_problems(&format!("{name} {mat:?}"), d, period));
            }
        }
    }
    // One ring column of the chainmail scan, in mail tiles.
    let ring = Scan::Chainmail.feature_size().unwrap() / Paint::Mail(Wear::Clean).tile().size;
    for (name, look) in [
        ("Gerald", GERALD),
        ("Ottokar", OTTOKAR),
        ("watchman", WATCHMAN),
        ("militia", MILITIA),
    ] {
        for seg in [
            Segment::Hips,
            Segment::Chest,
            Segment::Head,
            Segment::UpperArm(Side::Left),
            Segment::UpperArm(Side::Right),
            Segment::Forearm(Side::Left),
            Segment::Forearm(Side::Right),
            Segment::Thigh(Side::Left),
            Segment::Shin(Side::Left),
            Segment::Shin(Side::Right),
        ] {
            for (paint, d) in &added_outfit_parts(|| segment(&look, seg)) {
                let period = match paint {
                    Paint::Plain(m) | Paint::Dyed(m, _) => seam_period(*m),
                    Paint::Iron(_) => seam_period(Mat::Iron),
                    Paint::Mail(_) => ring,
                    Paint::Eye | Paint::Horn => 1.0,
                };
                if matches!(paint, Paint::Mail(_)) || whole_in_a_tile(period) {
                    checked += 1;
                    let label = format!("{name} {seg:?} {paint:?}");
                    problems.extend(seam_problems(&label, d, period));
                }
            }
        }
    }
    assert!(checked > 500, "only {checked} meshes checked");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn fitted_pieces_show_their_material_at_its_size() {
    // A sleeve 0.5 m round and 0.02 m tall: two tiles of iron round it,
    // eight whole repeats of its 0.25 m scan, and V at the real scale.
    let ring = geom::lathe(&[Vec2::new(0.25 / PI, 0.0), Vec2::new(0.25 / PI, 0.02)], 64);
    let mut m = Model::default();
    m.add_fitted(Mat::Iron, &ring);
    m.add(Mat::Oak, &ring);
    let iron = geom::uv_scale(&m.pieces[0].1);
    assert!((iron.x - Mat::Iron.world_size()).abs() < 1e-3, "{iron}");
    assert!((iron.y - Mat::Iron.world_size()).abs() < 1e-4, "{iron}");
    let max = |d: &MeshData, k: usize| d.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max);
    assert!((max(&m.pieces[0].1, 0) - 0.5).abs() < 1e-6);
    // Plain adding keeps the lathe's 0..1 coordinates.
    let oak = geom::uv_scale(&m.pieces[1].1);
    assert!((oak.y - 0.02).abs() < 1e-5, "{oak}");
    assert!((max(&m.pieces[1].1, 0) - 1.0).abs() < 1e-6);
    // A thin rod 0.1 m round still gets one whole scan repeat round it.
    let rod = geom::lathe(&[Vec2::new(0.05 / PI, 0.0), Vec2::new(0.05 / PI, 0.3)], 32);
    let mut m = Model::default();
    m.add_fitted(Mat::Iron, &rod);
    assert!((max(&m.pieces[0].1, 0) - Mat::Iron.scan_repeat()).abs() < 1e-6);
    // Brass has no scan: whole painted tiles round, here the least, one.
    let mut m = Model::default();
    m.add_fitted(Mat::Brass, &rod);
    assert!((max(&m.pieces[0].1, 0) - 1.0).abs() < 1e-6);
}

#[test]
fn fitted_loops_meet_along_their_length_too() {
    // A ring 2.69 m long of a rod 0.1 m round: U and V both end on whole
    // scan repeats, so the texture meets round the rod and at the joint.
    let ring = geom::tube_loop(&geom::circle(0.428, 0.0, 40), |_| 0.016, 8);
    let mut m = Model::default();
    m.add_fitted_loop(Mat::Iron, &ring);
    let d = &m.pieces[0].1;
    let max = |k: usize| d.uvs.iter().map(|uv| uv[k]).fold(0.0, f32::max);
    let along = max(1) / Mat::Iron.scan_repeat();
    assert!((along - along.round()).abs() < 1e-4, "{along}");
    assert!((along - 2.69 / 0.25).abs() < 0.6, "{along}");
    assert!((max(0) - Mat::Iron.scan_repeat()).abs() < 1e-6);
    // Plain fitting leaves the length as it falls.
    let mut m = Model::default();
    m.add_fitted(Mat::Iron, &ring);
    let open = m.pieces[0].1.uvs.iter().map(|uv| uv[1]).fold(0.0, f32::max);
    let n = open / Mat::Iron.scan_repeat();
    assert!((n - n.round()).abs() > 0.1, "{n}");
}
