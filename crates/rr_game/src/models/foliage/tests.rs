// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the tree, bush and hedge models.

use super::*;
use crate::models::build;
use crate::models::geom::tests::{assert_outward, assert_well_formed};
use rr_core::foliage::Plant;

const SEEDS: [u32; 6] = [0, 1, 7, 42, 0xDEAD_BEEF, u32::MAX];

fn leafy(m: &Model) -> Vec<Mat> {
    m.pieces
        .iter()
        .map(|(mat, _)| *mat)
        .filter(|mat| LEAVES.contains(mat))
        .collect()
}

fn check_mesh(m: &Model) {
    assert_ne!(m.pieces.len(), 0);
    for (_, data) in &m.pieces {
        assert_well_formed(data);
        assert_outward(data);
        assert_ne!(data.indices.len(), 0);
    }
}

#[test]
fn trees_keep_their_budget_and_their_species_look() {
    for species in Species::ALL {
        for seed in SEEDS {
            let m = tree(species, seed);
            check_mesh(&m);
            let t = m.triangles();
            assert!(
                (1_200..=TREE_BUDGET).contains(&t),
                "{species:?} {seed}: {t}"
            );
            let bark = if species == Species::Birch {
                Mat::BirchBark
            } else {
                Mat::Bark
            };
            assert!(m.uses(bark), "{species:?}");
            let leaves = leafy(&m);
            assert_eq!(leaves.len(), 2, "{species:?} has two leaf shades");
            if species == Species::Pine {
                assert!(m.uses(Mat::Needles));
            }
        }
    }
    assert_eq!(TREE_BUDGET, 6_000);
}

#[test]
fn trees_are_as_tall_as_their_species_and_stand_on_the_ground() {
    for species in Species::ALL {
        for seed in SEEDS {
            let (lo, hi) = tree(species, seed).bounds();
            let h = species.height();
            assert!(hi.y > h * 0.8 && hi.y < h * 1.2, "{species:?} {seed}: {hi}");
            // Roots dip a little into the soil, no more.
            assert!(lo.y > -0.25 && lo.y < 0.0, "{species:?} {seed}: {lo}");
            let spread = (hi - lo).x.max((hi - lo).z);
            assert!(spread > 1.5 && spread < h, "{species:?} {seed}: {spread}");
        }
    }
}

#[test]
fn every_crown_clears_a_standing_thief() {
    // A player can walk right up to a trunk, so no leaf may hang into the
    // eyes (1.7 m) or brush the head.
    for species in Species::ALL {
        for seed in SEEDS {
            let m = tree(species, seed);
            let lowest = m
                .pieces
                .iter()
                .filter(|(mat, _)| LEAVES.contains(mat))
                .flat_map(|(_, d)| &d.positions)
                .map(|p| p[1])
                .fold(f32::MAX, f32::min);
            assert!(lowest > 2.1, "{species:?} {seed}: leaves at {lowest} m");
        }
    }
}

#[test]
fn trunks_match_their_collider() {
    for species in Species::ALL {
        for seed in SEEDS {
            let m = tree(species, seed);
            let bark = if species == Species::Birch {
                Mat::BirchBark
            } else {
                Mat::Bark
            };
            let data = &m.pieces.iter().find(|(mat, _)| *mat == bark).unwrap().1;
            let r = species.trunk_radius();
            // Between knee and head height the bark hugs the trunk box:
            // never wider than the flare, and some of it right at the box.
            let ring: Vec<f32> = data
                .positions
                .iter()
                .filter(|p| (0.6..1.8).contains(&p[1]))
                .map(|p| p[0].hypot(p[2]))
                .collect();
            assert_ne!(ring.len(), 0);
            let widest = ring.iter().copied().fold(0.0, f32::max);
            assert!(widest < r * 1.6, "{species:?} {seed}: {widest} > {r}");
            assert!(widest > r * 0.8, "{species:?} {seed}: {widest} < {r}");
        }
    }
}

#[test]
fn bushes_fill_their_cover_and_keep_their_budget() {
    for size in [BushSize::Small, BushSize::Large] {
        for seed in SEEDS {
            let m = bush(size, seed);
            check_mesh(&m);
            let t = m.triangles();
            assert!((600..=BUSH_BUDGET).contains(&t), "{size:?} {seed}: {t}");
            assert_eq!(leafy(&m).len(), 2);
            let (lo, hi) = m.bounds();
            let (r, h) = (size.radius(), size.height());
            assert!(hi.y <= h + 1e-4 && hi.y > h * 0.85, "{size:?} {seed}: {hi}");
            assert!(lo.y > -0.25, "{size:?} {seed}: {lo}");
            for corner in [lo, hi] {
                assert!(corner.x.abs() <= r + 1e-4 && corner.z.abs() <= r + 1e-4);
            }
            // Four or six clumps ring the stem, so even between two of them
            // the leaves reach past half the cover radius.
            assert!(
                hi.x > r * 0.55 && -lo.x > r * 0.55,
                "{size:?} {seed} fills X"
            );
            assert!(
                hi.z > r * 0.55 && -lo.z > r * 0.55,
                "{size:?} {seed} fills Z"
            );
            let reach = m.pieces.iter().flat_map(|(_, d)| &d.positions);
            let reach = reach.map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
            assert!(reach > r * 0.7, "{size:?} {seed}: {reach}");
            // Every leaf point lies within the round cover.
            for (_, data) in &m.pieces {
                for p in &data.positions {
                    assert!(p[0].hypot(p[2]) <= r + 1e-4, "{size:?} {seed}: {p:?}");
                }
            }
        }
    }
    assert_eq!(BUSH_BUDGET, 2_500);
}

#[test]
fn loose_hedges_fill_their_cover_and_grow_with_their_length() {
    for length in [1.0, 4.0, 5.0] {
        for seed in SEEDS {
            let m = loose_hedge(length, seed);
            check_mesh(&m);
            let (lo, hi) = m.bounds();
            assert!(hi.x <= length * 0.5 + 1e-4 && -lo.x <= length * 0.5 + 1e-4);
            // The ragged ends stop at most 20 cm short of the box.
            let end = length * 0.5 - 0.2;
            assert!(hi.x > end && -lo.x > end, "{length}: {lo} {hi}");
            assert!(hi.z <= HEDGE_DEPTH * 0.5 + 1e-4 && -lo.z <= HEDGE_DEPTH * 0.5 + 1e-4);
            assert!(hi.z > HEDGE_DEPTH * 0.35, "{length}: {hi}");
            assert!(hi.y <= HEDGE_HEIGHT + 1e-4 && hi.y > HEDGE_HEIGHT * 0.85);
            assert!(lo.y > -0.25);
            // Below 1.5 m a hedge may use the triangles of 1.5 m.
            let per_metre = m.triangles() as f32 / length.max(1.5);
            assert!(per_metre < 700.0, "{length}: {per_metre}");
            // Light, loose leaves: never the dark clipped green.
            assert_eq!(leafy(&m), vec![Mat::Leaves, Mat::LeavesLight]);
        }
    }
    let short = loose_hedge(1.0, 3).triangles();
    let long = loose_hedge(5.0, 3).triangles();
    assert!(long > short * 3, "{short} {long}");
}

#[test]
fn loose_hedges_have_notches_every_metre_or_so() {
    assert_eq!(notches(1.0), vec![0.0]);
    let four = notches(4.0);
    assert_eq!(four.len(), 2);
    assert!((four[0] + 2.0 / 3.0).abs() < 1e-5 && (four[1] - 2.0 / 3.0).abs() < 1e-5);
    assert_eq!(notches(5.0), vec![-1.25, 0.0, 1.25]);
    assert_eq!(notches(0.5), vec![0.0], "even a short hedge has one");
    assert_eq!(NOTCH_HALF_WIDTH, 0.12);
    assert_eq!(BODY_TOP, 0.6);
}

#[test]
fn a_loose_hedge_dips_to_its_low_body_at_every_notch() {
    // Through a notch only the low body grows: you see over it into the
    // garden. Beside the notch the tufts reach almost the full height.
    let floor = BODY_TOP * HEDGE_HEIGHT + 1e-4;
    for length in [1.0, 4.0, 5.0] {
        for seed in SEEDS {
            let m = loose_hedge(length, seed);
            for x in notches(length) {
                let mut through = 0;
                for (_, d) in &m.pieces {
                    for tri in d.indices.chunks(3) {
                        let p = [tri[0], tri[1], tri[2]]
                            .map(|i| Vec3::from_array(d.positions[i as usize]));
                        let lo = p[0].x.min(p[1].x).min(p[2].x);
                        let hi = p[0].x.max(p[1].x).max(p[2].x);
                        if (lo..=hi).contains(&x) {
                            through += 1;
                            let top = p[0].y.max(p[1].y).max(p[2].y);
                            assert!(top <= floor, "{length} {seed}: {top} at notch {x}");
                        }
                    }
                }
                assert!(through > 0, "{length} {seed}: the body runs on under {x}");
                let beside = m
                    .pieces
                    .iter()
                    .flat_map(|(_, d)| &d.positions)
                    .filter(|p| (p[0] - x).abs() < NOTCH_HALF_WIDTH + 0.45)
                    .map(|p| p[1])
                    .fold(0.0, f32::max);
                assert!(
                    beside > HEDGE_HEIGHT * 0.8,
                    "{length} {seed}: {beside} beside {x}"
                );
            }
        }
    }
}

#[test]
fn clipped_hedges_are_dark_boxes_with_straight_edges() {
    let size = Vec3::new(4.98, 1.3, 0.7);
    let m = clipped_hedge(size);
    check_mesh(&m);
    // One dark material, filling the box exactly: what you see is the wall.
    assert_eq!(leafy(&m), vec![Mat::Needles]);
    assert_eq!(m.pieces.len(), 1);
    let (lo, hi) = m.bounds();
    assert!(lo.abs_diff_eq(Vec3::new(-2.49, 0.0, -0.35), 1e-5), "{lo}");
    assert!(hi.abs_diff_eq(Vec3::new(2.49, 1.3, 0.35), 1e-5), "{hi}");
    // A flat top: its straight edges run the whole length but for the
    // small rounding of the arris.
    let top: Vec<[f32; 3]> = m.pieces[0]
        .1
        .positions
        .iter()
        .copied()
        .filter(|p| (p[1] - 1.3).abs() < 1e-5)
        .collect();
    let reach = top.iter().map(|p| p[0].abs()).fold(0.0, f32::max);
    assert!((reach - (2.49 - CLIP_ROUND)).abs() < 1e-5, "{reach}");
    let across = top.iter().map(|p| p[2].abs()).fold(0.0, f32::max);
    assert!((across - (0.35 - CLIP_ROUND)).abs() < 1e-5, "{across}");
    assert_eq!(CLIP_ROUND, 0.04);
    // Darker than any leaf of a loose hedge.
    let lum = |m: Mat| {
        let c = m.tint().to_srgba();
        c.red + c.green + c.blue
    };
    for loose in [Mat::Leaves, Mat::LeavesLight] {
        assert!(lum(Mat::Needles) < lum(loose), "{loose:?}");
    }
    assert!(m.triangles() < 400, "{}", m.triangles());
}

#[test]
fn models_follow_the_seed_and_differ_between_seeds() {
    assert_eq!(tree(Species::Oak, 5), tree(Species::Oak, 5));
    assert_ne!(tree(Species::Oak, 5), tree(Species::Oak, 6));
    assert_ne!(tree(Species::Pine, 5), tree(Species::Pine, 6));
    assert_ne!(tree(Species::Birch, 5), tree(Species::Birch, 6));
    assert_eq!(bush(BushSize::Large, 9), bush(BushSize::Large, 9));
    assert_ne!(bush(BushSize::Large, 9), bush(BushSize::Large, 10));
    assert_ne!(bush(BushSize::Small, 9), bush(BushSize::Large, 9));
    assert_eq!(loose_hedge(3.0, 9), loose_hedge(3.0, 9));
    assert_ne!(loose_hedge(3.0, 9), loose_hedge(3.0, 10));
    // Different seeds give different heights, not just shuffled leaves.
    let tops: Vec<f32> = (0..8).map(|s| tree(Species::Oak, s).bounds().1.y).collect();
    let (low, high) = tops
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
    assert!(high - low > 0.3, "{tops:?}");
}

#[test]
fn a_plant_becomes_its_prop() {
    let oak = Plant::tree(Species::Oak, 1.0, 0.0, 2.0);
    assert_eq!(
        prop_kind(&oak),
        PropKind::Tree {
            species: Species::Oak,
            seed: oak.seed()
        }
    );
    let bush_plant = Plant::bush(BushSize::Small, 1.0, 0.0, 2.0);
    assert_eq!(
        prop_kind(&bush_plant),
        PropKind::Bush {
            size: BushSize::Small,
            seed: bush_plant.seed()
        }
    );
    // A planted hedge is always the loose one you can walk into.
    let hedge_plant = Plant::hedge(3.5, 1.0, 0.0, 2.0, 0.3);
    assert_eq!(
        prop_kind(&hedge_plant),
        PropKind::LooseHedge {
            length: 3.5,
            seed: hedge_plant.seed()
        }
    );
    // Each plant keeps its own look: the library does not fold seeds.
    let kind = prop_kind(&oak);
    assert_eq!(kind.canonical(), kind);
    assert_eq!(build(kind), tree(Species::Oak, oak.seed()));
    assert_eq!(
        build(prop_kind(&bush_plant)),
        bush(BushSize::Small, bush_plant.seed())
    );
    let hedge_kind = PropKind::LooseHedge {
        length: 3.500_2,
        seed: 77,
    };
    assert_eq!(
        hedge_kind.canonical(),
        PropKind::LooseHedge {
            length: 3.5,
            seed: 77
        }
    );
    assert_eq!(build(hedge_kind), loose_hedge(3.500_2, 77));
    // Clipped hedges have no seed: every segment of a wall looks the same
    // and shares one mesh.
    let clipped = PropKind::ClippedHedge {
        size: Vec3::new(4.980_2, 1.3, 0.7),
    };
    assert_eq!(
        clipped.canonical(),
        PropKind::ClippedHedge {
            size: Vec3::new(4.98, 1.3, 0.7)
        }
    );
    assert_eq!(build(clipped), clipped_hedge(Vec3::new(4.980_2, 1.3, 0.7)));
    assert_ne!(build(clipped), build(hedge_kind));
}

#[test]
fn lumps_are_smooth_and_bounded() {
    let mut rng = SplitMix64::new(3);
    let lumps = Lumps::new(&mut rng);
    for i in 0..200 {
        let a = i as f32 * 0.37;
        let d = Vec3::new(
            a.cos() * (a * 0.3).sin(),
            (a * 0.3).cos(),
            a.sin() * (a * 0.3).sin(),
        );
        let n = lumps.at(d);
        assert!((-1.0..=1.0).contains(&n), "{n}");
    }
    let here = Vec3::new(0.0, 1.0, 0.0);
    let near = Vec3::new(0.01, 1.0, 0.0).normalize();
    assert!((lumps.at(here) - lumps.at(near)).abs() < 0.1);
    let other = Lumps::new(&mut rng);
    assert_ne!(lumps.at(here), other.at(here));
}
