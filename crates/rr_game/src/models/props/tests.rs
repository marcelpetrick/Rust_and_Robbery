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
    // Torches and braziers burn outdoors and in damp halls: worn iron.
    assert!(t.uses(Mat::Ember) && t.uses(Mat::OakDark) && t.uses(Mat::RustyIron));
    assert!(!t.uses(Mat::Iron));
    let b = brazier(1.0, 4);
    assert!(b.uses(Mat::RustyIron) && !b.uses(Mat::Iron));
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
    // Shelf ornaments are turned with fewer sides.
    assert_eq!(goblet_turned(1, 12).triangles() * 2, goblet(1).triangles());
    assert_eq!(jar_turned(1, 12).triangles() * 2, jar(1).triangles());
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
    assert!(purse.uses(Mat::Leather) && purse.uses(Mat::Cord));
    assert!(is_watertight(piece(&purse, Mat::Leather)));
    let s = size(&purse);
    assert!(s.y > 0.1 && s.y < 0.12, "{s}");
    let sp = spoon(1);
    let s = size(&sp);
    assert!(s.z > 0.18 && s.z < 0.21 && s.x < 0.05, "{s}");
    let b = bow(0);
    let s = size(&b);
    assert!(s.x > 1.2 && s.x < 1.4, "{s}");
    assert!(b.uses(Mat::Leather) && b.uses(Mat::Cord) && b.uses(Mat::Oak));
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
fn torches_have_a_socket_a_wound_rag_and_a_blunt_head() {
    // The head swells from the collar and closes in a blunt dome.
    assert!((torch_head_radius(-0.15) - 0.03).abs() < 1e-6);
    assert!(torch_head_radius(0.0).abs() < 1e-4);
    assert!((torch_head_radius(-0.07) - 0.048).abs() < 1e-6);
    assert!(torch_head_radius(-0.02) > 0.025, "blunt, not pointed");
    for seed in 0..4 {
        let t = torch(seed);
        assert!(t.triangles() <= 1_500, "{}", t.triangles());
        for (_, d) in &t.pieces {
            assert_well_formed(d);
            assert_outward(d);
        }
        // The iron socket sits where the wall brackets hold the handle.
        let iron = piece(&t, Mat::RustyIron);
        let socket = iron
            .positions
            .iter()
            .filter(|q| q[1] < -0.3)
            .map(|q| q[0].hypot(q[2]))
            .fold(0.0, f32::max);
        assert!((socket - 0.033).abs() < 1e-4, "{socket}");
        // The sleeve spans exactly the socket the level builders hang their
        // brackets on.
        let sleeve: Vec<f32> = iron
            .positions
            .iter()
            .map(|q| q[1])
            .filter(|y| *y < -0.2)
            .collect();
        let low = sleeve.iter().copied().fold(f32::MAX, f32::min);
        let high = sleeve.iter().copied().fold(f32::MIN, f32::max);
        assert_eq!([low, high], TORCH_SOCKET);
        // The rag lies on the head, a little proud of it.
        let rag = piece(&t, Mat::Leather);
        for q in &rag.positions {
            let r = q[0].hypot(q[2]);
            assert!(r > torch_head_radius(q[1]) * 1.02, "{q:?}");
            assert!(q[1] > -0.12 && q[1] < -0.03, "{q:?}");
        }
        // Embers glow only in the charred top.
        assert!(
            piece(&t, Mat::Ember)
                .positions
                .iter()
                .all(|q| q[1] > -0.045)
        );
    }
    assert_ne!(torch(1), torch(2));
}

#[test]
fn braziers_burn_dark_charcoal_on_a_hidden_glow() {
    for seed in 0..4 {
        let b = brazier(0.98, seed);
        assert!(b.triangles() <= 4_000, "{}", b.triangles());
        let coal = piece(&b, Mat::LeatherDark);
        let glow = piece(&b, Mat::Ember);
        assert_well_formed(coal);
        assert_outward(coal);
        // Forty-eight dark lumps of twenty facets; the glow is a low bed of
        // three rings under them and four small chips on top.
        assert_eq!(coal.indices.len() / 3, 48 * 20);
        assert_eq!(glow.indices.len() / 3, 3 * 24 * 2 + 4 * 20);
        // Charcoal is faceted: every triangle has its own corners.
        assert_eq!(coal.positions.len(), coal.indices.len());
        // The bed and the chips stay in the middle of the bowl, the chips
        // just poking out of the heap.
        for q in &glow.positions {
            assert!(q[0].hypot(q[2]) < 0.28 && q[1] < 0.98 + 0.04, "{q:?}");
        }
        let (lo, hi) = b.bounds();
        assert!(
            (hi.x - lo.x - 0.888).abs() < 0.01,
            "the rolled rim: {lo} {hi}"
        );
    }
    // A leg runs from under the bowl out over a knee to its foot.
    let leg = brazier_leg(0.0, 0.74);
    assert!(leg[0].abs_diff_eq(Vec3::new(0.27, 0.77, 0.0), 1e-5));
    assert!(leg[14].abs_diff_eq(Vec3::new(0.37, 0.024, 0.0), 1e-5));
    assert!(leg.iter().map(|q| q.x).fold(0.0, f32::max) > 0.4);
    let turned = brazier_leg(FRAC_PI_2, 0.74);
    assert!(turned[14].abs_diff_eq(Vec3::new(0.0, 0.024, 0.37), 1e-5));
}

#[test]
fn candle_stands_have_turned_rods() {
    let stand = candle_stand(1.1);
    let iron = piece(&stand, Mat::Iron);
    assert_well_formed(iron);
    // The rod swells into knops at a third and two thirds of its run.
    let span = 1.1 - 0.026 - 0.058;
    let widest = |y: f32| {
        iron.positions
            .iter()
            .filter(|q| (q[1] - y).abs() < 1e-4)
            .map(|q| q[0].hypot(q[2]))
            .fold(0.0, f32::max)
    };
    assert!((widest(0.058 + span * 0.33) - 0.021).abs() < 1e-4);
    assert!((widest(0.058 + span * 0.67) - 0.018).abs() < 1e-4);
    assert!((widest(0.058 + span * 0.5)).abs() < 1e-6, "no ring there");
    assert!(stand.triangles() <= 1_200, "{}", stand.triangles());
}

/// Share of a top-down grid over the brazier's glowing bed (out to
/// `reach`) that no charcoal lump covers.
fn exposed_glow(model: &Model, reach: f32) -> f32 {
    let coal = piece(model, Mat::LeatherDark);
    let flat: Vec<[Vec2; 3]> = coal
        .indices
        .chunks(3)
        .map(|t| {
            [0, 1, 2].map(|k| {
                let q = coal.positions[t[k] as usize];
                Vec2::new(q[0], q[2])
            })
        })
        .collect();
    let covered = |spot: Vec2| {
        flat.iter().any(|corners| {
            let sides: Vec<f32> = (0..3)
                .map(|k| (corners[(k + 1) % 3] - corners[k]).perp_dot(spot - corners[k]))
                .collect();
            sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
        })
    };
    let (mut open, mut all) = (0, 0);
    for row in 0..60 {
        for col in 0..60 {
            let spot = Vec2::new(row as f32, col as f32) / 59.0 * 2.0 * reach - Vec2::splat(reach);
            if spot.length() <= reach {
                all += 1;
                open += usize::from(!covered(spot));
            }
        }
    }
    open as f32 / all as f32
}

#[test]
fn the_glowing_bed_shows_only_between_the_coals() {
    for seed in 0..4 {
        let b = brazier(0.98, seed);
        // Seen from above, the lumps hide about two thirds of the bed.
        let open = exposed_glow(&b, 0.25);
        assert!(open > 0.2 && open < 0.4, "{seed}: {open}");
        let bed = piece(&b, Mat::Ember)
            .positions
            .iter()
            .map(|q| q[0].hypot(q[2]))
            .fold(0.0, f32::max);
        assert!(bed < 0.28, "{bed}");
    }
    // An empty bowl would show all of it.
    let mut bare = brazier(0.98, 0);
    bare.pieces.retain(|(m, _)| *m != Mat::LeatherDark);
    bare.add(Mat::LeatherDark, &crate::models::geom::card(0.01, 0.01));
    assert!(exposed_glow(&bare, 0.25) > 0.99);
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
