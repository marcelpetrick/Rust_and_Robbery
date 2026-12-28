// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the guard bodies and what they wear.

use super::*;
use crate::guards::model::{
    Beard, GERALD, Helmet, MILITIA, OTTOKAR, PROFESSIONAL, Tier, WATCHMAN, look_for,
};
use crate::models::geom::tests::{assert_outward, assert_well_formed};
use std::f32::consts::{PI, TAU};

/// Every preset plus enough hired guards to wear every helmet, beard,
/// hood and lantern, and a peg leg on either side in every tier.
fn looks() -> Vec<Look> {
    let mut all = vec![GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL];
    for tier in Tier::ALL {
        all.extend((0..12).map(|s| look_for(tier, s)));
    }
    for (base, side) in [
        (WATCHMAN, Side::Left),
        (MILITIA, Side::Right),
        (OTTOKAR, Side::Left),
        (GERALD, Side::Right),
    ] {
        all.push(Look {
            peg: Some(side),
            ..base
        });
    }
    all
}

fn world_bounds(look: &Look, seg: Segment) -> (Vec3, Vec3) {
    let (lo, hi) = segment(look, seg).bounds();
    let up = Vec3::Y * seg.frame() * scale(look);
    (lo + up, hi + up)
}

fn paint_points(o: &Outfit, paint: Paint) -> Vec<Vec3> {
    o.pieces
        .iter()
        .filter(|(p, _)| *p == paint)
        .flat_map(|(_, d)| d.positions.iter().map(|q| Vec3::from_array(*q)))
        .collect()
}

/// Triangles of a whole guard: every segment of the look.
fn guard_triangles(look: &Look) -> usize {
    Segment::ALL
        .iter()
        .map(|&s| segment(look, s).triangles())
        .sum()
}

/// The heaviest gear at once: mail, plates, a kettle hat (over a hood or
/// over bare hair and ears), a full beard, the lantern and the broadest
/// build.
const HEAVIEST: [Look; 2] = [
    Look {
        hood: true,
        helmet: Helmet::Kettle,
        beard: Beard::Full,
        lantern: true,
        girth: 0.05,
        ..PROFESSIONAL
    },
    Look {
        hood: false,
        helmet: Helmet::Kettle,
        beard: Beard::Full,
        lantern: true,
        girth: 0.05,
        ..PROFESSIONAL
    },
];

#[test]
fn every_guard_stays_within_the_triangle_budget() {
    for (name, look) in [
        ("gerald", GERALD),
        ("ottokar", OTTOKAR),
        ("watchman", WATCHMAN),
        ("militia", MILITIA),
        ("professional", PROFESSIONAL),
        ("heaviest hooded", HEAVIEST[0]),
        ("heaviest bare", HEAVIEST[1]),
    ] {
        // Every named guard is within budget, and no body part is empty.
        assert!(guard_triangles(&look) <= 6000, "{name}");
        for s in Segment::ALL {
            assert!(segment(&look, s).triangles() > 0, "{name}: {s:?} is empty");
        }
    }
    // Mission guards wear the trainee's or the sergeant's kit, some on a
    // peg leg.
    let pegged = [GERALD, OTTOKAR, HEAVIEST[0], HEAVIEST[1]]
        .into_iter()
        .flat_map(|l| {
            Side::BOTH.map(|side| Look {
                peg: Some(side),
                ..l
            })
        });
    let all: Vec<usize> = (0..64)
        .flat_map(|s| Tier::ALL.map(|t| look_for(t, s)))
        .chain([GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL])
        .chain(HEAVIEST)
        .chain(pegged)
        .map(|l| guard_triangles(&l))
        .collect();
    let heaviest = all.iter().copied().max().unwrap_or(0);
    assert!(heaviest <= 6000, "{heaviest}");
    // The pinned looks are the worst a seed can give.
    let pinned = HEAVIEST.map(|l| guard_triangles(&l));
    assert_eq!(pinned.iter().copied().max(), Some(heaviest), "{pinned:?}");
}

#[test]
fn every_segment_of_every_guard_is_a_proper_mesh() {
    for look in looks() {
        for seg in Segment::ALL {
            let o = segment(&look, seg);
            assert!(o.triangles() > 50, "{seg:?}");
            for (paint, data) in &o.pieces {
                assert_well_formed(data);
                assert_outward(data);
                assert!(data.indices.len() >= 3, "{seg:?} {paint:?}");
            }
        }
    }
}

#[test]
fn the_variety_covers_every_option() {
    let all = looks();
    for helmet in [Helmet::None, Helmet::Cap, Helmet::Kettle, Helmet::Bascinet] {
        assert!(all.iter().any(|l| l.helmet == helmet), "{helmet:?}");
    }
    for beard in [Beard::None, Beard::Stubble, Beard::Short, Beard::Full] {
        assert!(all.iter().any(|l| l.beard == beard), "{beard:?}");
    }
    assert!(all.iter().any(|l| l.hood) && all.iter().any(|l| !l.hood));
    assert!(all.iter().any(|l| l.lantern) && all.iter().any(|l| !l.lantern));
}

#[test]
fn feet_stand_on_the_ground_and_heads_reach_the_height() {
    for look in looks() {
        for side in Side::BOTH {
            let (lo, _) = world_bounds(&look, Segment::Shin(side));
            assert!(lo.y.abs() < 1e-4, "soles at {}", lo.y);
        }
        let (_, hi) = world_bounds(&look, Segment::Head);
        let extra = match look.helmet {
            Helmet::None | Helmet::Cap => 0.01,
            Helmet::Kettle => 0.03,
            Helmet::Bascinet => 0.06,
        };
        assert!(
            hi.y > look.height - 0.01 && hi.y < look.height + extra * scale(&look) + 0.01,
            "{look:?}: head top {}",
            hi.y
        );
    }
}

#[test]
fn eyes_sit_where_the_guard_sees_from() {
    for look in looks() {
        let head = segment(&look, Segment::Head);
        let eyes: Vec<Vec3> = paint_points(&head, Paint::Eye)
            .into_iter()
            .filter(|q| q.y > 0.14 * scale(&look))
            .collect();
        let mean = eyes.iter().map(|q| q.y).sum::<f32>() / eyes.len() as f32;
        let world = mean + NECK * scale(&look);
        assert!((world - crate::guards::model::eye_height(&look)).abs() < 1e-3);
        // Two eyes, one either side of the nose, in front of the face.
        assert!(eyes.iter().any(|q| q.x < 0.0) && eyes.iter().any(|q| q.x > 0.0));
        assert!(eyes.iter().all(|q| q.z < -0.08 * scale(&look)));
    }
}

#[test]
fn the_wear_grade_paints_the_iron_and_changes_no_shape() {
    use crate::textures::Wear;
    for look in looks() {
        let clean = Look {
            wear: Wear::Clean,
            ..look
        };
        for wear in Wear::ALL {
            let worn = Look { wear, ..look };
            let p = paints(&worn);
            assert_eq!(p.iron, Paint::Iron(wear));
            assert_eq!(p.mail, Paint::Mail(wear));
            for seg in Segment::ALL {
                let a = segment(&clean, seg);
                let b = segment(&worn, seg);
                assert_eq!(a.pieces.len(), b.pieces.len(), "{seg:?}");
                for ((pa, da), (pb, db)) in a.pieces.iter().zip(&b.pieces) {
                    assert_eq!(da, db, "{seg:?}: same mesh");
                    let regraded = match pa {
                        Paint::Iron(_) => Paint::Iron(wear),
                        Paint::Mail(_) => Paint::Mail(wear),
                        other => *other,
                    };
                    assert_eq!(*pb, regraded, "{seg:?}");
                }
                // Every bit of a guard's iron carries his grade.
                assert!(!b.uses(Paint::Plain(Mat::Iron)), "{seg:?}");
            }
        }
    }
}

#[test]
fn tiers_wear_their_gear() {
    let leather = Paint::Plain(Mat::Leather);
    for look in looks() {
        let p = paints(&look);
        let (mail, iron) = (p.mail, p.iron);
        let hips = segment(&look, Segment::Hips);
        let chest = segment(&look, Segment::Chest);
        let arm = segment(&look, Segment::UpperArm(Side::Right));
        let hand = segment(&look, Segment::Forearm(Side::Right));
        // The leg of flesh and blood: a peg wears no boot.
        let foot = if look.peg == Some(Side::Left) {
            Side::Right
        } else {
            Side::Left
        };
        let shin = segment(&look, Segment::Shin(foot));
        let t = look.tier;
        assert_eq!(chest.uses(p.gambeson), t.gambeson(), "{t:?}");
        assert_eq!(chest.uses(p.shirt), !t.gambeson());
        assert_eq!(hips.uses(mail), t.armoured());
        assert_eq!(arm.uses(iron), t.armoured(), "pauldron");
        assert_eq!(hand.uses(iron), t.armoured(), "vambrace");
        assert_eq!(hand.uses(leather), t.gloves());
        assert_eq!(hand.uses(p.skin), !t.gloves());
        assert_eq!(shin.uses(leather), t.boots());
        assert_eq!(shin.uses(Paint::dyed(Mat::Cloth, WRAPS)), !t.boots());
        assert_eq!(shin.uses(iron), t.armoured(), "knee cop");
        assert_eq!(hips.uses(Paint::Plain(Mat::Brass)), t.armoured(), "buckle");
        // The weapon hangs as a part of its own (see `weapon`); the
        // scabbard hangs on the left, the club's thong on the right.
        assert!(!hips.uses(Paint::Plain(Mat::OakDark)), "club");
        let (lo, hi) = hips.bounds();
        if t.sword() {
            assert!(lo.x < -0.2 * scale(&look), "{lo}");
        } else {
            assert!(hi.x > 0.2 * scale(&look), "{hi}");
        }
        assert_eq!(chest.uses(p.tunic), t.armoured() || !t.gambeson());
    }
}

#[test]
fn headgear_beards_and_hair_follow_the_look() {
    for look in looks() {
        let p = paints(&look);
        let head = segment(&look, Segment::Head);
        let uses_iron = head.uses(p.iron);
        assert_eq!(
            uses_iron,
            matches!(look.helmet, Helmet::Kettle | Helmet::Bascinet),
            "{look:?}"
        );
        assert_eq!(head.uses(p.mail), look.helmet == Helmet::Bascinet);
        assert_eq!(
            head.uses(p.tunic),
            look.hood || look.helmet == Helmet::Cap,
            "hood or cap"
        );
        assert_eq!(head.uses(p.stubble), look.beard == Beard::Stubble);
        let hairy = !look.hood && look.helmet != Helmet::Bascinet;
        let bearded = matches!(look.beard, Beard::Short | Beard::Full);
        assert_eq!(head.uses(p.hair), hairy || bearded, "{look:?}");
    }
}

#[test]
fn full_beards_hang_lower_than_short_ones() {
    let lowest = |beard: Beard| {
        let look = Look {
            beard,
            ..PROFESSIONAL
        };
        let p = paints(&look);
        let head = segment(&look, Segment::Head);
        paint_points(&head, p.hair)
            .into_iter()
            .map(|q| q.y)
            .fold(f32::INFINITY, f32::min)
    };
    assert!(lowest(Beard::Full) < lowest(Beard::Short) - 0.01);
    let mut o = Outfit::default();
    let shaven = Look {
        beard: Beard::None,
        ..PROFESSIONAL
    };
    beard(&mut o, &shaven, &paints(&shaven));
    assert_eq!(o, Outfit::default());
}

#[test]
fn only_the_left_hand_carries_the_lantern() {
    for look in looks() {
        let left = segment(&look, Segment::Forearm(Side::Left));
        let right = segment(&look, Segment::Forearm(Side::Right));
        assert_eq!(left.uses(Paint::Horn), look.lantern, "{look:?}");
        assert!(!right.uses(Paint::Horn));
    }
    // The lamp sits inside the panes.
    let lit = Look {
        lantern: true,
        ..GERALD
    };
    let horn = paint_points(&segment(&lit, Segment::Forearm(Side::Left)), Paint::Horn);
    let centre = horn.iter().copied().sum::<Vec3>() / horn.len() as f32;
    let light = crate::guards::model::dress::LANTERN_LIGHT * scale(&lit);
    assert!(
        (centre.y - light.y).abs() < 0.01 && centre.with_y(0.0).distance(light.with_y(0.0)) < 0.01
    );
}

#[test]
fn broad_guards_are_wider_and_tall_ones_taller() {
    let slim = Look {
        girth: 0.0,
        ..MILITIA
    };
    let broad = Look {
        girth: 0.05,
        ..MILITIA
    };
    let width = |l: &Look| {
        let (lo, hi) = segment(l, Segment::Chest).bounds();
        hi.x - lo.x
    };
    assert!(width(&broad) > width(&slim) + 0.06);
    let tall = Look {
        height: 1.9,
        ..MILITIA
    };
    let (_, a) = world_bounds(&tall, Segment::Head);
    let (_, b) = world_bounds(&MILITIA, Segment::Head);
    assert!(a.y > b.y + 0.1);
}

#[test]
fn segments_know_their_limbs_joints_and_frames() {
    use Side::{Left, Right};
    let limbs: Vec<Limb> = Segment::ALL.iter().map(|s| s.limb()).collect();
    assert_eq!(
        limbs,
        [
            Limb::Torso,
            Limb::Torso,
            Limb::Head,
            Limb::LeftArm,
            Limb::LeftArm,
            Limb::RightArm,
            Limb::RightArm,
            Limb::LeftLeg,
            Limb::LeftLeg,
            Limb::RightLeg,
            Limb::RightLeg,
        ]
    );
    let joints: Vec<Option<Joint>> = Segment::ALL.iter().map(|s| s.joint()).collect();
    assert_eq!(
        joints,
        [
            None,
            Some(Joint::Chest),
            None,
            None,
            Some(Joint::Elbow(Left)),
            None,
            Some(Joint::Elbow(Right)),
            None,
            Some(Joint::Knee(Left)),
            None,
            Some(Joint::Knee(Right)),
        ]
    );
    let frames: Vec<f32> = Segment::ALL.iter().map(|s| s.frame()).collect();
    assert_eq!(
        frames,
        [
            0.0, WAIST, NECK, SHOULDER, ELBOW, SHOULDER, ELBOW, HIP, KNEE, HIP, KNEE
        ]
    );
    // A joint's rest offset plus its pivot is the frame of its segment.
    for look in looks().into_iter().take(5) {
        let s = scale(&look);
        for seg in Segment::ALL {
            let pivot = crate::guards::model::pivot(&look, seg.limb());
            let at = pivot + seg.joint().map_or(Vec3::ZERO, |j| j.rest(&look));
            assert!((at.y - seg.frame() * s).abs() < 1e-5, "{seg:?}");
        }
    }
}

#[test]
fn the_front_of_the_trunk_is_found_at_any_height() {
    // At the waist the front is the waist ring: nothing pushes there.
    let waist = trunk_point(&trunk(0.0), 1.5 * PI, 0.0, 0.0);
    assert!((front_at(0.0, 0.0) - waist.z).abs() < 1e-6);
    assert!((waist.z + WAIST_Z).abs() < 2e-3, "{waist}");
    // The chest stands out further than the waist, a broad belly too.
    assert!(front_at(0.0, 0.33) < front_at(0.0, 0.0) - 0.02);
    assert!(front_at(0.05, 0.12) < front_at(0.0, 0.12) - 0.04);
    // Toggles sit on the gambeson, a few millimetres proud.
    let chest = segment(&MILITIA, Segment::Chest);
    let toggles = paint_points(&chest, Paint::Plain(Mat::LeatherDark));
    assert_eq!(toggles.len() % 4, 0);
    let s = scale(&MILITIA);
    for q in toggles {
        let surface = front_at(MILITIA.girth, q.y / s) * s;
        assert!(
            q.z > surface - 0.02 * s && q.z < surface + 0.006 * s,
            "{q} {surface}"
        );
    }
}

/// Distance of a point from the trunk's axis in the horizontal plane.
fn radius(p: Vec3) -> f32 {
    p.with_y(0.0).length()
}

#[test]
fn the_trunk_tapers_at_the_waist_and_slopes_to_the_neck() {
    let t = trunk(0.0);
    let width = |y: f32| trunk_point(&t, 0.0, y, 0.0).x;
    // Pinched by the belt, puffed out above it, widest at the chest.
    assert!((width(0.0) - WAIST_X).abs() < 1e-4);
    assert!(width(0.05) > width(0.0) + 0.008);
    assert!(width(0.37) > width(0.15) + 0.015);
    // The shoulder line slopes down from the neck: every step up is
    // narrower, and the slope is steep near the neck.
    let mut last = width(0.39);
    for y in [0.42, 0.445, 0.47, 0.49, 0.51, 0.525] {
        let w = width(y);
        assert!(w < last, "{y}: {w} >= {last}");
        last = w;
    }
    // Chest muscles stand out in front, shoulder blades behind, the spine
    // lies in a groove: each against the plain oval at the same place.
    let pushed = |y: f32, a: f32| trunk_point(&t, a, y, 0.0).z - oval_at(&t, y).point(a, 0.0).z;
    assert!(pushed(0.33, 1.5 * PI + 0.4) < -0.009, "chest");
    assert!(pushed(0.37, 0.5 * PI - 0.5) > 0.007, "blades");
    assert!(pushed(0.3, 0.5 * PI) < -0.004, "spine");
    assert!(pushed(0.1, 0.5 * PI) < -0.004, "small of the back");
    assert!(
        pushed(0.0, PI).abs() < 1e-3,
        "nothing at the side of the waist"
    );
    // The chest stands out further than the ribs below it.
    assert!(front_at(0.0, 0.33) < front_at(0.0, 0.2) - 0.006);
    // Girth widens the belly and the shoulders, never the neck.
    let broad = trunk(0.05);
    assert!(trunk_point(&broad, 0.0, 0.1, 0.0).x > width(0.1) + 0.045);
    assert!((trunk_point(&broad, 0.0, 0.525, 0.0).x - width(0.525)).abs() < 1e-6);
}

#[test]
fn every_layer_lies_outside_the_one_below() {
    for g in [0.0, 0.025, 0.05] {
        let t = trunk(g);
        for k in 0..48 {
            let a = k as f32 / 48.0 * TAU;
            for y in [0.02, 0.1, 0.2, 0.3, 0.36, 0.4, 0.43] {
                let skin = radius(trunk_point(&t, a, y, QUILT));
                let vest = radius(trunk_point(&t, a, y, 0.012));
                let coat = radius(trunk_point(&t, a, y, 0.022));
                assert!(vest > skin + 0.004, "{g} {a} {y}: {vest} {skin}");
                assert!(coat > vest + 0.008, "{g} {a} {y}");
            }
        }
    }
    // The belt sits on the cloth at the waist, outside the padding.
    for look in looks() {
        let (bx, bz) = belt_size(&look);
        let cloth = if look.tier.armoured() { 0.024 } else { 0.012 };
        assert!(bx > WAIST_X + look.girth + cloth, "{look:?}");
        assert!(bz > WAIST_Z + look.girth * 0.6 + cloth, "{look:?}");
        // And it pinches: the skirt below and the trunk above stand wider.
        let above = trunk_point(&trunk(look.girth), 0.0, 0.05, 0.0).x;
        assert!(above > WAIST_X + look.girth + 0.008);
    }
}

#[test]
fn gambesons_are_quilted_in_channels() {
    // The quilted trunk is the plain trunk with every other column pushed
    // out: twelve ridges and twelve seams around the chest.
    let plain = trunk_shell(MILITIA.girth, 0.0, 1.0, TORSO_COLS, 1.0);
    let chest = segment(&MILITIA, Segment::Chest);
    let size = scale(&MILITIA);
    let p = paints(&MILITIA);
    let quilted = &chest
        .pieces
        .iter()
        .find(|(paint, _)| *paint == p.gambeson)
        .unwrap()
        .1;
    let ring = TORSO_COLS as usize + 1;
    let (mut ridges, mut seams) = (0, 0);
    for (k, (a, b)) in plain.positions.iter().zip(&quilted.positions).enumerate() {
        let (a, b) = (Vec3::from_array(*a), Vec3::from_array(*b) / size);
        if (a.y - 0.25).abs() > 0.06 {
            continue;
        }
        let moved = a.distance(b);
        if k % ring % 2 == 1 {
            assert!((moved - QUILT).abs() < 1e-4, "{k}: {moved}");
            ridges += 1;
        } else {
            assert!(moved < 1e-5, "{k}: {moved}");
            seams += 1;
        }
    }
    assert!(ridges >= 12 && seams >= 12, "{ridges} {seams}");
    // A shirt is not quilted: its trunk is the plain one.
    let shirt = segment(&WATCHMAN, Segment::Chest);
    let wp = paints(&WATCHMAN);
    let cloth = &shirt
        .pieces
        .iter()
        .find(|(paint, _)| *paint == wp.shirt)
        .unwrap()
        .1;
    let ws = scale(&WATCHMAN);
    let bare = trunk_shell(WATCHMAN.girth, 0.0, 1.0, TORSO_COLS, 1.0);
    for (a, b) in bare.positions.iter().zip(&cloth.positions) {
        let b = Vec3::from_array(*b) / ws;
        assert!(Vec3::from_array(*a).distance(b) < 1e-5);
    }
}

#[test]
fn skirts_flare_from_the_belt_in_folds() {
    let hips = segment(&MILITIA, Segment::Hips);
    let p = paints(&MILITIA);
    let s = scale(&MILITIA);
    let skirt = paint_points(&hips, p.gambeson);
    let widest = |low: f32, high: f32| {
        skirt
            .iter()
            .filter(|q| q.y / s > low && q.y / s < high)
            .map(|q| q.x.abs() / s)
            .fold(0.0, f32::max)
    };
    let (bx, _) = belt_size(&MILITIA);
    assert!(widest(0.97, 1.01) < bx, "the belt covers the top");
    assert!(widest(0.73, 0.77) > widest(0.88, 0.92) + 0.015, "flares");
    // Near the hem the radius waves around: folds.
    let hem: Vec<f32> = skirt
        .iter()
        .filter(|q| (q.y / s - 0.75).abs() < 0.012)
        .map(|q| radius(*q) / s)
        .collect();
    let lo = hem.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = hem.iter().copied().fold(0.0, f32::max);
    assert!(hi - lo > 0.04, "{lo} {hi}");
}

/// Points of a hand (palm, fingers and thumb) in the elbow frame.
fn hand_points(side: Side, grip: bool) -> Vec<Vec3> {
    let mut o = Outfit::default();
    hand(&mut o, Paint::Eye, side, grip);
    paint_points(&o, Paint::Eye)
}

#[test]
fn hands_have_a_palm_curled_fingers_and_a_thumb_apart() {
    for side in Side::BOTH {
        let s = side.sign();
        let mut o = Outfit::default();
        hand(&mut o, Paint::Eye, side, false);
        assert_eq!(o.pieces.len(), 1);
        // Palm, fingers and thumb are three closed parts.
        let data = &o.pieces[0].1;
        assert_well_formed(data);
        assert_outward(data);
        let points = hand_points(side, false);
        // From the wrist to the fingertips the hand is about 18 cm long.
        let low = points.iter().map(|q| q.y).fold(f32::INFINITY, f32::min);
        assert!(low < WRIST - 0.16 && low > WRIST - 0.2, "{low}");
        // Relaxed fingers curl in towards the body (the palm side).
        let tips: Vec<&Vec3> = points.iter().filter(|q| q.y < low + 0.01).collect();
        assert!(tips.iter().all(|q| q.x * s < 0.0), "{side:?} {tips:?}");
        // The thumb stands in front of the palm, apart from it.
        let front = points.iter().map(|q| q.z).fold(f32::INFINITY, f32::min);
        assert!(front < -0.055, "{front}");
        // A grip closes the fingers into a fist above the lantern roof.
        let fist = hand_points(side, true);
        let fist_low = fist.iter().map(|q| q.y).fold(f32::INFINITY, f32::min);
        assert!(fist_low > low + 0.03, "{fist_low} vs {low}");
        assert!(fist_low > -0.35, "{fist_low}");
    }
    assert!(finger_curl(true).2 > finger_curl(false).2);
}

#[test]
fn upper_arms_have_a_deltoid_out_and_biceps_forward() {
    for side in Side::BOTH {
        let shape = arm_shape(side);
        let deltoid = bumped(Vec3::new(side.sign() * 0.05, -0.04, 0.0), &shape);
        assert!(deltoid.x * side.sign() > 0.055, "{deltoid}");
        let biceps = bumped(Vec3::new(0.0, -0.16, -0.05), &shape);
        assert!(biceps.z < -0.054, "{biceps}");
    }
    // The padded gambeson sleeve stands out further than a shirt sleeve.
    let width = |look: &Look| {
        let o = segment(look, Segment::UpperArm(Side::Left));
        let (lo, hi) = o.bounds();
        (hi.z - lo.z) / scale(look)
    };
    let shirt = Look {
        girth: MILITIA.girth,
        ..WATCHMAN
    };
    assert!(width(&MILITIA) > width(&shirt) + 0.01);
}

#[test]
fn peg_legs_stand_on_an_iron_tip_with_a_strapped_cup() {
    for look in looks().into_iter().filter(|l| l.peg.is_some()) {
        let side = look.peg.unwrap();
        let other = if side == Side::Left {
            Side::Right
        } else {
            Side::Left
        };
        let peg = segment(&look, Segment::Shin(side));
        let leg = segment(&look, Segment::Shin(other));
        let oak = Paint::Plain(Mat::Oak);
        // The ferrule is the guard's iron, rusted to his grade (WISH-088).
        let iron = paints(&look).iron;
        let leather = Paint::Plain(Mat::Leather);
        assert!(peg.uses(oak) && peg.uses(iron) && peg.uses(leather));
        assert!(!leg.uses(oak));
        // No boot, no shoe, no wraps on the wooden side.
        assert!(!peg.uses(Paint::dyed(Mat::Cloth, WRAPS)));
        // The iron tip stands on the ground: the lowest point is iron,
        // and the peg is far thinner than a foot.
        let s = scale(&look);
        let tip = paint_points(&peg, iron)
            .into_iter()
            .fold(f32::INFINITY, |m, q| m.min(q.y));
        let (lo, hi) = peg.bounds();
        assert!((tip - lo.y).abs() < 1e-6);
        let (foot_lo, _) = leg.bounds();
        assert!(hi.z - lo.z < 0.16 * s, "{lo} {hi}");
        assert!((foot_lo.y - lo.y).abs() < 1e-5);
        // Oak and the cup stay narrow round the axis, about a hand wide.
        for q in paint_points(&peg, oak) {
            assert!(q.with_y(0.0).length() < 0.037 * s, "{q}");
        }
        // The strap band sits on the thigh of the peg side only.
        let thigh = segment(&look, Segment::Thigh(side));
        let other_thigh = segment(&look, Segment::Thigh(other));
        let dark = Paint::Plain(Mat::LeatherDark);
        assert!(thigh.uses(dark) && !other_thigh.uses(dark));
        // The cheaper mesh: a peg costs fewer triangles than a boot.
        let (peg_tris, boot_tris) = (peg.triangles(), leg.triangles());
        assert!(peg_tris < boot_tris, "{peg_tris} {boot_tris}");
    }
}

#[test]
fn paints_follow_the_look() {
    let p = paints(&OTTOKAR);
    assert_eq!(p.skin, Paint::dyed(Mat::Wax, OTTOKAR.skin));
    assert_eq!(p.hair, Paint::dyed(Mat::Felt, OTTOKAR.hair));
    assert_eq!(p.hose, Paint::dyed(Mat::Wool, OTTOKAR.hose));
    assert_eq!(p.gambeson, Paint::dyed(Mat::Quilt, OTTOKAR.gambeson));
    assert_eq!(p.tunic, Paint::dyed(Mat::Wool, OTTOKAR.tunic));
    assert_eq!(p.shirt, Paint::dyed(Mat::Cloth, LINEN));
    let between = mix(OTTOKAR.skin, OTTOKAR.hair, 0.4);
    assert_eq!(p.stubble, Paint::dyed(Mat::Wax, between));
    assert_eq!(mix([0.0; 3], [1.0, 0.5, 0.0], 0.5), [0.5, 0.25, 0.0]);
    let (bx, bz) = belt_size(&PROFESSIONAL);
    assert!((bx - (WAIST_X + 0.03 + 0.028)).abs() < 1e-6);
    assert!((bz - (WAIST_Z + 0.018 + 0.028)).abs() < 1e-6);
    let (bx, _) = belt_size(&GERALD);
    assert!((bx - 0.172).abs() < 1e-6);
}

#[test]
fn mesh_helpers_tile_their_textures_in_metres() {
    let d = limb(&[Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0)], 0.16, 0.1, 0.5);
    assert_well_formed(&d);
    assert_outward(&d);
    let max_u = d.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
    let max_v = d.uvs.iter().map(|uv| uv[1]).fold(0.0, f32::max);
    // 2 pi 0.16 / 0.5 = 2.01 repeats around, 2 / 0.5 = 4 along.
    assert!((max_u - 2.0).abs() < 1e-5, "{max_u}");
    assert!((max_v - 4.0).abs() < 1e-5, "{max_v}");
    let l = lump(Vec3::new(0.1, 0.2, 0.1), Vec3::Y, 0.1);
    assert_well_formed(&l);
    let max_u = l.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
    assert!((max_u - 6.0).abs() < 1e-5, "{max_u}");
    let tiny = lump(Vec3::splat(0.001), Vec3::ZERO, 1.0);
    let max_u = tiny.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
    assert!((max_u - 1.0).abs() < 1e-6);
    let cup = turned(
        &[(0.0, 0.0), (0.1, 0.0), (0.1, 0.2), (0.0, 0.2)],
        Vec3::X,
        1.0,
    );
    assert_well_formed(&cup);
    assert_outward(&cup);
    let o = Outfit {
        pieces: vec![(Paint::Eye, cup)],
    };
    let (lo, hi) = o.bounds();
    assert!(lo.abs_diff_eq(Vec3::new(0.9, 0.0, -0.1), 1e-5), "{lo}");
    assert!(hi.abs_diff_eq(Vec3::new(1.1, 0.2, 0.1), 1e-5), "{hi}");
    let t = tiled(MeshData::default(), 2.0, 3.0);
    assert_eq!(t, MeshData::default());
}

#[test]
fn an_armed_right_hand_closes_round_the_grip() {
    use super::super::pose::fight::Weapon;
    for look in [GERALD, OTTOKAR] {
        let hand = |side, weapon| segment_armed(&look, Segment::Forearm(side), weapon);
        let open = hand(Side::Right, Weapon::Unarmed);
        let fist = hand(Side::Right, Weapon::Sword);
        assert_ne!(open, fist);
        // A fist is shorter than the open hand.
        assert!(fist.bounds().0.y > open.bounds().0.y, "{look:?}");
        assert_eq!(hand(Side::Right, Weapon::Club), fist);
        // The left hand does not care: open, or round the lantern's ring.
        assert_eq!(
            hand(Side::Left, Weapon::Unarmed),
            hand(Side::Left, Weapon::Sword)
        );
        assert_eq!(
            hand(Side::Left, Weapon::Sword),
            segment(&look, Segment::Forearm(Side::Left))
        );
    }
    // The look's own weapon is the one drawn.
    assert_eq!(
        segment(&OTTOKAR, Segment::Forearm(Side::Right)),
        segment_armed(&OTTOKAR, Segment::Forearm(Side::Right), Weapon::Sword)
    );
}
