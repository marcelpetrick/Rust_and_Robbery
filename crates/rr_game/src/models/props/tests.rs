// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the small props.

use super::*;
use crate::models::geom::tests::{assert_outward, assert_well_formed, is_watertight};

fn size(m: &Model) -> Vec3 {
    let (lo, hi) = m.bounds();
    hi - lo
}

fn piece(m: &Model, mat: Mat) -> &MeshData {
    &m.pieces.iter().find(|(x, _)| *x == mat).unwrap().1
}

#[test]
fn seeded_numbers_are_stable_and_spread() {
    assert!((rnd(3, 1) - rnd(3, 1)).abs() < f32::EPSILON);
    assert!((rnd(3, 1) - rnd(4, 1)).abs() > 1e-4);
    assert!((0.0..1.0).contains(&rnd(99, -5)));
    // Ring noise closes on itself.
    assert!((ring_noise(0.0, 5, 1) - ring_noise(TAU, 5, 1)).abs() < 1e-5);
}

#[test]
fn candles_reach_their_wick_height_and_drip() {
    for seed in 0..8 {
        let m = candle(CANDLE_WICK, seed);
        let (lo, hi) = m.bounds();
        assert!(lo.y.abs() < 0.005, "{seed}: {lo}");
        // The wick's end cap may poke out by its radius.
        assert!(
            (hi.y - CANDLE_WICK).abs() < 0.0015,
            "{seed}: wick top {}",
            hi.y
        );
        assert!(m.uses(Mat::Wax) && m.uses(Mat::LeatherDark));
        let wax = piece(&m, Mat::Wax);
        assert_well_formed(wax);
        // The body (one lathe of 9 rings x 19) plus 2..=4 capped drip tubes.
        let body_vertices = 9 * 19;
        let drip_vertices = 7 * 7 + 2 * 7;
        let drips = (wax.positions.len() - body_vertices) / drip_vertices;
        assert!((2..=4).contains(&drips), "{seed}: {drips} drips");
        assert_eq!((wax.positions.len() - body_vertices) % drip_vertices, 0);
    }
    // Brass chambersticks carry a ring, iron dishes stand on feet.
    let metals: Vec<bool> = (0..8).map(|s| candle(0.18, s).uses(Mat::Brass)).collect();
    assert!(metals.contains(&true) && metals.contains(&false));
    // Too short a candle is raised to a sensible minimum.
    let stub = candle(0.01, 1);
    assert!((stub.bounds().1.y - 0.06).abs() < 0.0015);
    assert_ne!(candle(0.18, 1), candle(0.18, 2));
}

#[test]
fn stands_torches_and_braziers_have_their_proportions() {
    let stand = candle_stand(1.1);
    assert!((stand.bounds().1.y - 1.1).abs() < 1e-5);
    assert!((size(&stand).x - 0.28).abs() < 1e-3);
    let t = torch(3);
    let (lo, hi) = t.bounds();
    assert!(
        (lo.y + 0.5).abs() < 1e-5 && hi.y < 0.01 && hi.y > -0.01,
        "{lo} {hi}"
    );
    assert!(t.uses(Mat::Ember) && t.uses(Mat::OakDark) && t.uses(Mat::Iron));
    let b = brazier(1.0, 4);
    let (lo, hi) = b.bounds();
    assert!(lo.y > -0.02 && lo.y < 0.0, "feet on the ground: {lo}");
    assert!(hi.y > 1.0 && hi.y < 1.12, "coals heap above the rim: {hi}");
    assert!(size(&b).x > 0.85 && size(&b).x < 1.05);
    assert!(b.uses(Mat::Ember) && b.uses(Mat::LeatherDark));
    assert!(
        (brazier(0.1, 1).bounds().1.y - 0.4).abs() < 0.12,
        "raised to 0.4"
    );
}

#[test]
fn food_looks_like_food() {
    for seed in 0..4 {
        let loaf = bread(seed);
        let s = size(&loaf);
        assert!(s.x > 0.2 && s.x < 0.3 && s.z > 0.12 && s.z < 0.17, "{s}");
        assert!(loaf.uses(Mat::Crust) && loaf.uses(Mat::Linen));
        let crust = piece(&loaf, Mat::Crust);
        assert_outward(crust);
        assert!(is_watertight(crust));
        assert_eq!(piece(&loaf, Mat::Linen).indices.len() % 3, 0);
        let a = apple(seed);
        let s = size(&a);
        assert!(s.x > 0.07 && s.x < 0.1 && s.y > 0.06 && s.y < 0.1, "{s}");
        let skin = piece(&a, Mat::Apple);
        assert_outward(skin);
        assert!(is_watertight(skin));
        let c = cheese(seed);
        let wedge = piece(&c, Mat::Cheese);
        assert_outward(wedge);
        assert!(is_watertight(wedge));
        let rind = piece(&c, Mat::Crust);
        assert_outward(rind);
        assert!(is_watertight(rind));
        let (lo, hi) = c.bounds();
        assert!(lo.y.abs() < 1e-5 && (hi.y - 0.06).abs() < 1e-5);
    }
}

#[test]
fn tableware_is_silver_and_shaped() {
    for seed in 0..4 {
        let g = goblet(seed);
        assert_eq!(g.pieces.len(), 1);
        let cup = piece(&g, Mat::Silver);
        assert_outward(cup);
        assert!(is_watertight(cup));
        let s = size(&g);
        assert!(
            s.y > 0.15 && s.y < 0.17 && (s.x - 0.084).abs() < 0.002,
            "{s}"
        );
        // The stem is far narrower than the cup.
        let stem = cup
            .positions
            .iter()
            .filter(|p| (p[1] - 0.03 * (1.0 + 0.1 * rnd(seed, 0))).abs() < 1e-4)
            .map(|p| p[0].hypot(p[2]))
            .fold(0.0_f32, f32::max);
        assert!(stem < 0.01, "{stem}");
        let j = jar(seed);
        assert!(j.uses(Mat::Silver));
        assert!((j.bounds().1.y - 0.158).abs() < 1e-5);
        for (_, d) in &j.pieces {
            assert_outward(d);
            assert!(is_watertight(d));
        }
    }
}

#[test]
fn purse_spoon_bow_and_quiver() {
    let purse = coin_purse(2);
    assert!(purse.uses(Mat::Leather) && purse.uses(Mat::Cloth));
    assert!(is_watertight(piece(&purse, Mat::Leather)));
    let s = size(&purse);
    assert!(s.y > 0.1 && s.y < 0.12, "{s}");
    let sp = spoon(1);
    let s = size(&sp);
    assert!(s.z > 0.18 && s.z < 0.21 && s.x < 0.05, "{s}");
    let b = bow(0);
    let s = size(&b);
    assert!(s.x > 1.2 && s.x < 1.4, "{s}");
    assert!(b.uses(Mat::Leather) && b.uses(Mat::Cloth) && b.uses(Mat::Oak));
    let q = quiver(0);
    let (lo, hi) = q.bounds();
    assert!(hi.x - lo.x > 0.6, "lies along X: {lo} {hi}");
    assert!(lo.y > -0.01 && hi.y < 0.12, "{lo} {hi}");
    assert!(q.uses(Mat::Linen) && q.uses(Mat::LeatherDark));
}

#[test]
fn a_heap_of_coins_rests_on_the_ground_within_a_hand() {
    let mut mats = std::collections::HashSet::new();
    let mut counts = std::collections::HashSet::new();
    for seed in 0..16 {
        let m = coins(seed);
        let (lo, hi) = m.bounds();
        assert!(lo.y.abs() < 1e-6, "{seed}: rests on y=0: {lo}");
        assert!(hi.y > 0.002 && hi.y < 0.03, "{seed}: {hi}");
        assert!(
            lo.x > -0.075 && hi.x < 0.075 && lo.z > -0.075 && hi.z < 0.075,
            "{lo} {hi}"
        );
        assert!(hi.x - lo.x > 0.05 && hi.z - lo.z > 0.05, "{lo} {hi}");
        for (mat, data) in &m.pieces {
            assert!(matches!(mat, Mat::Silver | Mat::Brass));
            mats.insert(*mat);
            assert_well_formed(data);
            assert_outward(data);
        }
        // One disc is 5 rings of 12 sides, 2 triangles each.
        assert_eq!(m.triangles() % 120, 0);
        counts.insert(m.triangles() / 120);
    }
    assert_eq!(mats.len(), 2, "both metals appear");
    assert!(counts.iter().all(|c| (12..=19).contains(c)), "{counts:?}");
    assert!(counts.len() > 1, "the count varies by seed: {counts:?}");
    assert_ne!(coins(1), coins(2));
    assert_eq!(coins(5), coins(5));
}

#[test]
fn meat_is_a_crusted_hock_that_rests_on_the_floor() {
    let model = meat();
    assert_eq!(model.pieces.len(), 1);
    assert!(model.uses(Mat::Crust));
    let m = piece(&model, Mat::Crust);
    assert_well_formed(m);
    let (lo, hi) = model.bounds();
    assert!(lo.y.abs() < 1e-5, "rests on y=0: {lo}");
    assert!(hi.y < 0.2, "{hi}");
    assert!(
        ((hi.x - lo.x) - 0.2).abs() < 0.01,
        "lies along X: {lo} {hi}"
    );
    // Lumpy: the thick end is not a perfect circle.
    let thick: Vec<f32> = m
        .positions
        .iter()
        .filter(|p| (p[0] - lo.x - 0.05).abs() < 0.002)
        .map(|p| Vec2::new(p[1], p[2]).length())
        .collect();
    assert!(thick.len() > 3);
    let (a, b) = thick
        .iter()
        .fold((f32::INFINITY, 0.0_f32), |(l, h), r| (l.min(*r), h.max(*r)));
    assert!(b - a > 0.002);
}
