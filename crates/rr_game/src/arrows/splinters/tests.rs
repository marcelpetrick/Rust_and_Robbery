// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::testing::{game_app, run};

#[test]
fn a_break_throws_four_to_six_splinters_off_the_face() {
    let mut counts = std::collections::BTreeSet::new();
    for seed in 0..64 {
        for normal in [Vec3::NEG_Z, Vec3::X, Vec3::Y] {
            let all = scatter(seed, normal);
            assert_eq!(all, scatter(seed, normal), "seeded");
            let n = u32::try_from(all.len()).unwrap();
            assert!((FEWEST..=MOST).contains(&n), "{seed}: {n}");
            counts.insert(n);
            for s in &all {
                assert!(s.vel.dot(normal) > 0.4, "{seed} {normal}: {s:?}");
                assert!(s.vel.y >= 0.4 - 1e-6, "{seed}: {s:?}");
                assert!((0.6..=1.4).contains(&s.length), "{s:?}");
                let spin = s.spin.length();
                assert!((10.0 - 1e-3..=25.0 + 1e-3).contains(&spin), "{spin}");
            }
        }
        assert_ne!(scatter(seed, Vec3::X), scatter(seed + 1, Vec3::X));
    }
    assert_eq!(counts.into_iter().collect::<Vec<_>>(), vec![4, 5, 6]);
}

#[test]
fn a_splinter_flies_lands_and_lies_still() {
    let s = Splinter {
        vel: Vec3::new(1.0, 2.0, 0.0),
        spin: Vec3::Y * 10.0,
        length: 1.2,
    };
    // It lands 1 m below the break after (2 + √23.62) / 9.81 s.
    let down = landing(2.0, -1.0);
    assert!((down - 0.699_29).abs() < 1e-4, "{down}");
    let start = splinter_transform(&s, 0.0, -1.0);
    assert_eq!(start.translation, Vec3::ZERO);
    assert_eq!(start.rotation, Quat::IDENTITY);
    assert_eq!(start.scale, Vec3::new(1.0, 1.0, 1.2));
    let up = splinter_transform(&s, 0.2, -1.0);
    assert!(
        up.translation
            .abs_diff_eq(Vec3::new(0.2, 0.2038, 0.0), 1e-5),
        "{up:?}"
    );
    assert!((up.rotation.to_scaled_axis() - Vec3::Y * 2.0).length() < 1e-4);
    // Down on the floor it lies still.
    let lying = splinter_transform(&s, 0.8, -1.0);
    assert!(
        lying
            .translation
            .abs_diff_eq(Vec3::new(down, -1.0, 0.0), 1e-4),
        "{lying:?}"
    );
    assert_eq!(lying, splinter_transform(&s, SPLINTER_SECONDS * 3.0, -1.0));
    // One that breaks on a floor's top and leaves flat stays there.
    assert_eq!(landing(0.0, 0.0), 0.0);
    let flat = Splinter { vel: Vec3::X, ..s };
    assert_eq!(splinter_transform(&flat, 0.3, 0.0).translation, Vec3::ZERO);
}

#[test]
fn splinters_fly_past_a_stray_child_and_go_with_their_break() {
    let mut app = game_app();
    let at = Vec3::new(900.0, 3.0, 900.0);
    let burst = app
        .world_mut()
        .spawn((
            Splinters {
                normal: Vec3::NEG_Z,
                floor: -2.0,
                seed: 7,
                age: 0.0,
            },
            Transform::from_translation(at),
            Visibility::default(),
        ))
        .id();
    run(&mut app, 1);
    let stray = app
        .world_mut()
        .spawn((Transform::from_xyz(9.0, 9.0, 9.0), ChildOf(burst)))
        .id();
    let places = |app: &mut App| -> Vec<Vec3> {
        let world = app.world_mut();
        world
            .query_filtered::<&Transform, With<Splinter>>()
            .iter(world)
            .map(|t| t.translation)
            .collect()
    };
    let before = places(&mut app);
    assert_eq!(before.len(), scatter(7, Vec3::NEG_Z).len());
    run(&mut app, 3);
    let after = places(&mut app);
    assert!(before.iter().zip(&after).all(|(a, b)| a != b), "{after:?}");
    let left = app.world().get::<Transform>(stray).unwrap().translation;
    assert_eq!(left, Vec3::new(9.0, 9.0, 9.0));
    run(&mut app, 30);
    assert!(app.world().get_entity(burst).is_err());
    assert!(app.world().get_entity(stray).is_err());
    assert_eq!(places(&mut app), Vec::<Vec3>::new());
}
