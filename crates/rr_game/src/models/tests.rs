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
