// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of models, the prop catalogue and the mesh library.

use super::*;
use crate::textures::TextureSettings;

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

/// The failures of one drawn piece: no tangent per vertex, or a median
/// scale outside half to twice the tile its material expects.
fn scale_problem(label: &str, data: &crate::level::mesh::MeshData, tile: f32) -> Option<String> {
    let s = median_uv_scale(data);
    let ok = |x: f32| (0.5 * tile..=2.0 * tile).contains(&x);
    let tangents = data.tangents.len() == data.positions.len();
    (!(tangents && ok(s.x) && ok(s.y)))
        .then(|| format!("{label}: tile {tile}, median {s}, tangents {tangents}"))
}

#[test]
fn scanned_cloth_and_iron_show_at_their_real_scale() {
    // WISH-038: every mesh that wears the wool, linen, iron or mail scan
    // has a tangent per vertex and texture coordinates of about one unit
    // per tile of its material, so the scan shows at its real size.
    use crate::guards::model::body::{Segment, segment};
    use crate::guards::model::paint::Paint;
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
    let mut problems = Vec::new();
    let mut checked = 0;
    for k in kinds {
        for (mat, d) in &build(k).pieces {
            if wears_a_new_scan(*mat) {
                checked += 1;
                problems.extend(scale_problem(
                    &format!("{k:?} {mat:?}"),
                    d,
                    mat.world_size(),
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
            for (paint, d) in &segment(&look, seg).pieces {
                let scanned = match paint {
                    Paint::Plain(m) | Paint::Dyed(m, _) => wears_a_new_scan(*m),
                    Paint::Mail => true,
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
        ("sword", crate::viewmodel::shapes::sword()),
        ("blackjack", crate::viewmodel::shapes::blackjack()),
        ("bow", crate::viewmodel::shapes::bow()),
        ("arrow", crate::viewmodel::shapes::arrow_body()),
    ] {
        for (mat, d) in &model.pieces {
            if wears_a_new_scan(*mat) {
                checked += 1;
                problems.extend(scale_problem(name, d, mat.world_size()));
            }
        }
    }
    assert!(checked > 60, "only {checked} pieces checked");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn fitted_pieces_show_their_material_at_its_size() {
    let ring = geom::lathe(&[Vec2::new(0.05, 0.0), Vec2::new(0.05, 0.02)], 16);
    let mut m = Model::default();
    m.add_fitted(Mat::Iron, &ring);
    m.add(Mat::Oak, &ring);
    let iron = geom::uv_scale(&m.pieces[0].1);
    assert!((iron.x - Mat::Iron.world_size()).abs() < 1e-4, "{iron}");
    assert!((iron.y - Mat::Iron.world_size()).abs() < 1e-4, "{iron}");
    // Plain adding keeps the lathe's 0..1 coordinates.
    let oak = geom::uv_scale(&m.pieces[1].1);
    assert!((oak.y - 0.02).abs() < 1e-5, "{oak}");
}
