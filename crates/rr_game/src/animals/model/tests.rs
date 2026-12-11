// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::level::mesh::MeshData;

const KINDS: [AnimalKind; 2] = [AnimalKind::Cat, AnimalKind::Dog];
const POSTURES: [Posture; 5] = [
    Posture::Stand,
    Posture::Alert,
    Posture::Arched,
    Posture::Lie,
    Posture::HeadDown,
];
const LEGS: [Part; 4] = [
    Part::FrontLeft,
    Part::FrontRight,
    Part::BackLeft,
    Part::BackRight,
];

fn near(a: Quat, b: Quat) -> bool {
    a.abs_diff_eq(b, 1e-5) || a.abs_diff_eq(-b, 1e-5)
}

fn well_formed(d: &MeshData) {
    let n = d.positions.len();
    assert!(n > 0 && !d.indices.is_empty());
    assert_eq!(d.normals.len(), n);
    assert_eq!(d.uvs.len(), n);
    assert_eq!(d.tangents.len(), n);
    assert_eq!(d.indices.len() % 3, 0);
    assert!(d.indices.iter().all(|&i| (i as usize) < n));
    assert!(d.positions.iter().flatten().all(|c| c.is_finite()));
    for nrm in &d.normals {
        let len = Vec3::from_array(*nrm).length();
        assert!((len - 1.0).abs() < 1e-3, "normal length {len}");
    }
}

/// Bounds of the listed parts in the frame of the root.
fn bounds(kind: AnimalKind, parts: &[Part]) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &part in parts {
        for (_, d) in pieces(kind, part) {
            for p in &d.positions {
                let w = Vec3::from_array(*p) + pivot(kind, part);
                lo = lo.min(w);
                hi = hi.max(w);
            }
        }
    }
    (lo, hi)
}

fn triangles(kind: AnimalKind) -> usize {
    Part::ALL
        .iter()
        .flat_map(|&p| pieces(kind, p))
        .map(|(_, d)| d.indices.len() / 3)
        .sum()
}

#[test]
fn every_part_has_well_formed_meshes() {
    for kind in KINDS {
        for part in Part::ALL {
            let all = pieces(kind, part);
            assert_ne!(all.len(), 0);
            for (_, d) in &all {
                well_formed(d);
            }
        }
        let t = triangles(kind);
        eprintln!("{kind:?}: {t} triangles");
        assert!(t > 1_000 && t < 12_000, "{t}");
    }
    well_formed(&meat_mesh());
}

#[test]
fn the_cat_is_a_lean_house_cat() {
    let (lo, hi) = bounds(AnimalKind::Cat, &[Part::Body, Part::Head]);
    assert!((0.4..=0.5).contains(&(hi.z - lo.z)), "{}", hi.z - lo.z);
    let (_, top) = bounds(AnimalKind::Cat, &[Part::Body]);
    assert!((0.23..=0.27).contains(&top.y), "{}", top.y);
    let (tlo, thi) = bounds(AnimalKind::Cat, &[Part::Tail]);
    assert!((0.25..=0.4).contains(&(thi.z - tlo.z)), "{}", thi.z - tlo.z);
}

#[test]
fn the_dog_is_a_big_guard_dog() {
    let (lo, hi) = bounds(AnimalKind::Dog, &[Part::Body, Part::Head]);
    assert!((0.9..=1.0).contains(&(hi.z - lo.z)), "{}", hi.z - lo.z);
    let (_, top) = bounds(AnimalKind::Dog, &[Part::Body]);
    assert!((0.57..=0.63).contains(&top.y), "{}", top.y);
    let (tlo, thi) = bounds(AnimalKind::Dog, &[Part::Tail]);
    let dog_tail = (thi.z - tlo.z) / (hi.z - lo.z);
    let (cat_lo, cat_hi) = bounds(AnimalKind::Cat, &[Part::Body, Part::Head]);
    let (cat_tail_lo, cat_tail_hi) = bounds(AnimalKind::Cat, &[Part::Tail]);
    let cat_tail = (cat_tail_hi.z - cat_tail_lo.z) / (cat_hi.z - cat_lo.z);
    assert!(dog_tail < cat_tail, "{dog_tail} {cat_tail}");
    assert!((hi.z - lo.z) > 2.0 * (cat_hi.z - cat_lo.z));
    assert!(eye_height(AnimalKind::Dog) > 2.0 * eye_height(AnimalKind::Cat));
    assert!(body_radius(AnimalKind::Dog) > 2.0 * body_radius(AnimalKind::Cat));
}

#[test]
fn bodies_stand_on_the_ground_and_are_symmetric() {
    for kind in KINDS {
        let (lo, hi) = bounds(kind, &Part::ALL);
        assert!(lo.y.abs() < 1e-4, "{kind:?} lowest {}", lo.y);
        assert!((lo.x + hi.x).abs() < 1e-3, "{kind:?} {} {}", lo.x, hi.x);
        assert!(hi.y > eye_height(kind));
    }
}

#[test]
fn legs_mirror_and_parts_sit_on_the_centre_line() {
    for kind in KINDS {
        for (left, right) in [
            (Part::FrontLeft, Part::FrontRight),
            (Part::BackLeft, Part::BackRight),
        ] {
            let l = pivot(kind, left);
            let r = pivot(kind, right);
            assert!(l.x < 0.0 && r.x > 0.0);
            assert_eq!(l, Vec3::new(-r.x, r.y, r.z));
        }
        assert!(pivot(kind, Part::FrontLeft).z < pivot(kind, Part::BackLeft).z);
        for part in [Part::Body, Part::Head, Part::Tail] {
            assert_eq!(pivot(kind, part).x, 0.0);
        }
        assert!(pivot(kind, Part::Head).z < 0.0 && pivot(kind, Part::Tail).z > 0.0);
    }
}

#[test]
fn tones_differ_and_meat_is_reddish() {
    for kind in KINDS {
        assert_ne!(tone_color(kind, Tone::Coat), tone_color(kind, Tone::Dark));
    }
    assert_eq!(
        tone_color(AnimalKind::Cat, Tone::Coat),
        Color::srgb(0.36, 0.30, 0.24)
    );
    assert_eq!(
        tone_color(AnimalKind::Dog, Tone::Dark),
        Color::srgb(0.16, 0.12, 0.09)
    );
    assert_eq!(meat_color(), Color::srgb(0.55, 0.28, 0.2));
}

#[test]
fn standing_still_leaves_the_legs_straight() {
    for kind in KINDS {
        for posture in POSTURES.into_iter().filter(|p| *p != Posture::Lie) {
            for leg in LEGS {
                for phase in [0.0, 1.0, 2.5] {
                    let q = pose(kind, leg, posture, phase, 0.0, 3.0);
                    assert!(near(q, Quat::IDENTITY), "{kind:?} {posture:?} {leg:?}");
                }
            }
        }
    }
}

#[test]
fn diagonal_legs_swing_together_and_opposite_to_the_other_pair() {
    for (kind, swing) in [(AnimalKind::Cat, 0.6), (AnimalKind::Dog, 0.5)] {
        let at = |part| pose(kind, part, Posture::Stand, 1.0, 1.0, 0.0);
        let a = Quat::from_rotation_x(swing * 1.0_f32.sin());
        assert!(near(at(Part::FrontLeft), a));
        assert!(near(at(Part::BackRight), a));
        assert!(near(at(Part::FrontRight), a.inverse()));
        assert!(near(at(Part::BackLeft), a.inverse()));
        assert!(!near(at(Part::FrontLeft), at(Part::FrontRight)));
        // Half the stride, half the swing.
        let half = pose(kind, Part::FrontLeft, Posture::Stand, 1.0, 0.5, 0.0);
        assert!(near(
            half,
            Quat::from_rotation_x(0.5 * swing * 1.0_f32.sin())
        ));
    }
}

#[test]
fn lying_tucks_the_legs_and_keeps_the_feet_off_the_floor() {
    for kind in KINDS {
        let drop = body_offset(kind, Posture::Lie, 1.0, 1.0);
        for leg in LEGS {
            for stride in [0.0, 1.0] {
                let q = pose(kind, leg, Posture::Lie, 1.0, stride, 0.0);
                assert!(near(q, Quat::from_rotation_x(TUCK)));
            }
            let rest = pivot(kind, leg);
            let foot = rest
                + drop
                + pose(kind, leg, Posture::Lie, 0.0, 0.0, 0.0) * Vec3::new(0.0, -rest.y, 0.0);
            assert!(
                (-0.03..0.06).contains(&foot.y),
                "{kind:?} {leg:?} {}",
                foot.y
            );
        }
    }
}

#[test]
fn alert_and_arched_raise_the_tail() {
    for kind in KINDS {
        let up = |posture| (pose(kind, Part::Tail, posture, 0.0, 0.0, 0.0) * Vec3::Z).y;
        assert!(up(Posture::Alert) > up(Posture::Stand) + 0.2);
        assert!(up(Posture::Arched) > up(Posture::Stand) + 0.2);
        assert!(up(Posture::Lie) < up(Posture::Stand));
        assert!(up(Posture::HeadDown) < up(Posture::Stand) + 0.5);
    }
    // A bristled cat holds its tail nearly upright.
    let cat = |posture| (pose(AnimalKind::Cat, Part::Tail, posture, 0.0, 0.0, 0.0) * Vec3::Z).y;
    assert!(cat(Posture::Arched) > cat(Posture::Alert));
    assert!(cat(Posture::Arched) > 0.9);
}

#[test]
fn the_tail_sways_with_time_and_faster_when_alert() {
    let sway = |posture, t| (pose(AnimalKind::Cat, Part::Tail, posture, 0.0, 0.0, t) * Vec3::Z).x;
    let expected = (0.2_f32).cos() * (0.15 * (1.3_f32).sin()).sin();
    assert!((sway(Posture::Stand, 1.0) - expected).abs() < 1e-5);
    assert!(sway(Posture::Stand, 0.0).abs() < 1e-6);
    assert!((sway(Posture::Stand, 0.5) - sway(Posture::Stand, 0.0)).abs() > 0.01);
    let crossings = |posture| {
        (0..2000)
            .map(|i| sway(posture, i as f32 * 0.01))
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[0] * w[1] < 0.0)
            .count()
    };
    let peak = |posture| {
        (0..2000)
            .map(|i| sway(posture, i as f32 * 0.01).abs())
            .fold(0.0, f32::max)
    };
    assert!(crossings(Posture::Alert) > 2 * crossings(Posture::Stand));
    assert!(peak(Posture::Alert) > 1.5 * peak(Posture::Stand));
}

#[test]
fn the_head_follows_the_posture_and_breathes() {
    for kind in KINDS {
        let nose = |posture, t| (pose(kind, Part::Head, posture, 0.0, 0.0, t) * Vec3::NEG_Z).y;
        assert!(nose(Posture::Alert, 0.0) > nose(Posture::Stand, 0.0) + 0.2);
        assert!(nose(Posture::HeadDown, 0.0) < nose(Posture::Stand, 0.0) - 0.4);
        assert!(nose(Posture::Arched, 0.0) < nose(Posture::Stand, 0.0));
        assert!(nose(Posture::Lie, 0.0) < nose(Posture::Stand, 0.0));
        let quarter = std::f32::consts::FRAC_PI_2 / BREATH_SPEED;
        let d = nose(Posture::Stand, quarter) - nose(Posture::Stand, 0.0);
        assert!((d - BREATH.sin()).abs() < 1e-5, "{d}");
    }
}

#[test]
fn the_torso_pitches_a_little_while_walking() {
    for kind in KINDS {
        let q = pose(kind, Part::Body, Posture::Stand, 0.5, 1.0, 0.0);
        assert!(near(q, Quat::from_rotation_x(BODY_PITCH * 1.0_f32.sin())));
        let still = pose(kind, Part::Body, Posture::Stand, 0.5, 0.0, 0.0);
        assert!(near(still, Quat::IDENTITY));
    }
}

#[test]
fn body_offset_follows_stride_and_posture() {
    for (kind, bob, drop, rise) in [
        (AnimalKind::Cat, 0.006, 0.12, 0.025),
        (AnimalKind::Dog, 0.012, 0.245, 0.01),
    ] {
        for posture in [Posture::Stand, Posture::Alert, Posture::HeadDown] {
            assert_eq!(body_offset(kind, posture, 0.7, 0.0), Vec3::ZERO);
            assert_eq!(
                body_offset(kind, posture, 0.0, 1.0),
                Vec3::new(0.0, bob, 0.0)
            );
        }
        let quarter = std::f32::consts::FRAC_PI_4;
        assert!(body_offset(kind, Posture::Stand, quarter, 1.0).y.abs() < 1e-6);
        assert_eq!(
            body_offset(kind, Posture::Lie, 0.0, 0.0),
            Vec3::new(0.0, -drop, 0.0)
        );
        assert_eq!(
            body_offset(kind, Posture::Lie, 0.0, 1.0),
            Vec3::new(0.0, -drop, 0.0)
        );
        assert_eq!(
            body_offset(kind, Posture::Arched, 0.0, 0.0),
            Vec3::new(0.0, rise, 0.0)
        );
        assert_eq!(
            body_offset(kind, Posture::Arched, 0.0, 1.0),
            Vec3::new(0.0, rise + bob, 0.0)
        );
    }
}

#[test]
fn spawn_body_makes_seven_pivots_with_meshes() {
    for kind in KINDS {
        let mut app = App::new();
        crate::add_headless_engine(&mut app);
        let root = app.world_mut().spawn(Transform::IDENTITY).id();
        app.add_systems(
            Startup,
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>| {
                spawn_body(&mut commands, &mut meshes, &mut materials, root, kind);
            },
        );
        app.update();
        let world = app.world();
        let children = world.get::<Children>(root).expect("children");
        assert_eq!(children.len(), 7);
        let mut seen = Vec::new();
        for child in children.iter() {
            let p = *world.get::<PartPivot>(child).expect("pivot");
            assert_eq!(p.rest, pivot(kind, p.part));
            assert_eq!(world.get::<Transform>(child).unwrap().translation, p.rest);
            assert!(world.get::<Visibility>(child).is_some());
            let meshes = world.get::<Children>(child).expect("meshes");
            assert_eq!(meshes.len(), pieces(kind, p.part).len());
            for m in meshes.iter() {
                assert!(world.get::<Mesh3d>(m).is_some());
                let material = world.get::<MeshMaterial3d<StandardMaterial>>(m).unwrap();
                let mat = world
                    .resource::<Assets<StandardMaterial>>()
                    .get(&material.0)
                    .unwrap();
                assert!((mat.perceptual_roughness - 0.95).abs() < 1e-6);
            }
            seen.push(p.part);
        }
        for part in Part::ALL {
            assert_eq!(seen.iter().filter(|p| **p == part).count(), 1);
        }
        assert_eq!(world.resource::<Assets<Mesh>>().len(), pieces_total(kind));
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 2);
    }
}

fn pieces_total(kind: AnimalKind) -> usize {
    Part::ALL.iter().map(|&p| pieces(kind, p).len()).sum()
}

#[test]
fn meat_is_a_hock_that_rests_on_the_floor() {
    let m = meat_mesh();
    let ys = m.positions.iter().map(|p| p[1]);
    assert!(ys.clone().fold(f32::INFINITY, f32::min).abs() < 1e-5);
    assert!(ys.fold(0.0, f32::max) < 0.2);
    let xs = m.positions.iter().map(|p| p[0]);
    let (lo, hi) = xs.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), x| {
        (l.min(x), h.max(x))
    });
    assert!(((hi - lo) - 0.2).abs() < 0.01, "{}", hi - lo);
    // Lumpy: the thick end is not a perfect circle.
    let thick: Vec<f32> = m
        .positions
        .iter()
        .filter(|p| (p[0] - lo - 0.05).abs() < 0.002)
        .map(|p| Vec2::new(p[1], p[2]).length())
        .collect();
    assert!(thick.len() > 3);
    let (a, b) = thick
        .iter()
        .fold((f32::INFINITY, 0.0_f32), |(l, h), r| (l.min(*r), h.max(*r)));
    assert!(b - a > 0.002);
}
