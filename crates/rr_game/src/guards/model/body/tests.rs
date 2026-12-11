// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the guard bodies and what they wear.

use super::*;
use crate::guards::model::{
    Beard, GERALD, Helmet, MILITIA, OTTOKAR, PROFESSIONAL, Tier, WATCHMAN, look_for,
};
use crate::models::geom::tests::{assert_outward, assert_well_formed};

/// Every preset plus enough hired guards to wear every helmet, beard,
/// hood and lantern.
fn looks() -> Vec<Look> {
    let mut all = vec![GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL];
    for tier in Tier::ALL {
        all.extend((0..12).map(|s| look_for(tier, s)));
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
        let parts: Vec<String> = Segment::ALL
            .iter()
            .map(|&s| format!("{s:?} {}", segment(&look, s).triangles()))
            .collect();
        println!(
            "{name}: {} triangles ({})",
            guard_triangles(&look),
            parts.join(", ")
        );
    }
    let all: Vec<usize> = (0..64)
        .flat_map(|s| Tier::ALL.map(|t| look_for(t, s)))
        .chain([GERALD, OTTOKAR, WATCHMAN, MILITIA, PROFESSIONAL])
        .chain(HEAVIEST)
        .map(|l| guard_triangles(&l))
        .collect();
    let heaviest = all.iter().copied().max().unwrap_or(0);
    println!("heaviest: {heaviest} triangles");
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
fn tiers_wear_their_gear() {
    let leather = Paint::Plain(Mat::Leather);
    let mail = Paint::Mail;
    let iron = Paint::Plain(Mat::Iron);
    for look in looks() {
        let p = paints(&look);
        let hips = segment(&look, Segment::Hips);
        let chest = segment(&look, Segment::Chest);
        let arm = segment(&look, Segment::UpperArm(Side::Right));
        let hand = segment(&look, Segment::Forearm(Side::Right));
        let shin = segment(&look, Segment::Shin(Side::Left));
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
        assert_eq!(hips.uses(Paint::Plain(Mat::OakDark)), !t.sword(), "club");
        // The sword hangs on the left, the club on the right.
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
        let uses_iron = head.uses(Paint::Plain(Mat::Iron));
        assert_eq!(
            uses_iron,
            matches!(look.helmet, Helmet::Kettle | Helmet::Bascinet),
            "{look:?}"
        );
        assert_eq!(head.uses(Paint::Mail), look.helmet == Helmet::Bascinet);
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
fn the_front_of_a_loft_is_found_between_rings() {
    let r = torso_rings(0.0, 0.0);
    assert!((front_at(&r, 0.0) - (-0.12)).abs() < 1e-6);
    // Halfway between the rings at 0.14 (front -0.125) and 0.3 (z 0.13,
    // dz -0.01: front -0.14).
    assert!((front_at(&r, 0.22) - (-0.1325)).abs() < 1e-5);
    assert_eq!(front_at(&r, 2.0), 0.0);
    assert_eq!(front_at(&r, -1.0), 0.0);
    // Toggles sit on the gambeson, a few millimetres proud.
    let chest = segment(&MILITIA, Segment::Chest);
    let toggles = paint_points(&chest, Paint::Plain(Mat::LeatherDark));
    assert_eq!(toggles.len() % 4, 0);
    let s = scale(&MILITIA);
    for q in toggles {
        let surface = front_at(&torso_rings(MILITIA.girth, 0.0), q.y / s) * s;
        assert!(
            q.z > surface - 0.02 * s && q.z < surface + 0.006 * s,
            "{q} {surface}"
        );
    }
}

#[test]
fn paints_follow_the_look() {
    let p = paints(&OTTOKAR);
    assert_eq!(p.skin, Paint::dyed(Mat::Wax, OTTOKAR.skin));
    assert_eq!(p.hair, Paint::dyed(Mat::Wool, OTTOKAR.hair));
    assert_eq!(p.hose, Paint::dyed(Mat::Wool, OTTOKAR.hose));
    assert_eq!(p.gambeson, Paint::dyed(Mat::Quilt, OTTOKAR.gambeson));
    assert_eq!(p.tunic, Paint::dyed(Mat::Wool, OTTOKAR.tunic));
    assert_eq!(p.shirt, Paint::dyed(Mat::Cloth, LINEN));
    let between = mix(OTTOKAR.skin, OTTOKAR.hair, 0.4);
    assert_eq!(p.stubble, Paint::dyed(Mat::Wax, between));
    assert_eq!(mix([0.0; 3], [1.0, 0.5, 0.0], 0.5), [0.5, 0.25, 0.0]);
    let (bx, bz) = belt_size(&PROFESSIONAL);
    assert!((bx - (0.17 + 0.03 + 0.028)).abs() < 1e-6);
    assert!((bz - (0.125 + 0.018 + 0.028)).abs() < 1e-6);
    let (bx, _) = belt_size(&GERALD);
    assert!((bx - 0.184).abs() < 1e-6);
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
