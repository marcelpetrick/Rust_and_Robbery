// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of flames, sparks and smoke.

use super::*;
use crate::testing::{game_app, run};

#[test]
fn every_kind_has_tongues_sized_to_its_fire() {
    let candle = tongues(LightKind::Candle);
    let torch = tongues(LightKind::Torch);
    let brazier = tongues(LightKind::Brazier);
    assert_eq!((candle.len(), torch.len(), brazier.len()), (1, 3, 7));
    assert!((candle[0].2 - 0.062).abs() < 1e-6);
    assert!(candle[0].2 < torch[0].2 && torch[0].2 < brazier[0].2);
    assert_eq!(brazier[0].0, Vec3::new(0.0, -0.25, 0.0));
    assert!((brazier[1].0.xz().length() - 0.19).abs() < 1e-5);
    assert!((brazier[2].0.xz().length() - 0.23).abs() < 1e-5);
    assert!((brazier[1].1 - 0.2).abs() < 1e-6);
    // The ring of tongues stays inside the rim, below the main fire and
    // uneven, so the fire reads as a bed of flames.
    for (offset, w, h) in &brazier[1..] {
        assert!(offset.xz().length() + w * 0.5 < 0.4, "{offset} {w}");
        assert!(*h < brazier[0].2 && offset.y < brazier[0].0.y);
    }
    let mut heights: Vec<i32> = brazier.iter().map(|t| (t.2 * 1000.0) as i32).collect();
    heights.dedup();
    assert_eq!(heights.len(), 7);
    assert_eq!(
        (
            spark_count(LightKind::Candle),
            spark_count(LightKind::Torch),
            spark_count(LightKind::Brazier)
        ),
        (0, 4, 9)
    );
    assert_eq!(FlameLook::for_light(LightKind::Torch, 3).seed, 3 * 7919);
}

#[test]
fn tongues_breathe_with_their_light() {
    let seed = 7919 * 2;
    let mut tallest = 0.0_f32;
    let mut shortest = f32::MAX;
    for i in 0..400 {
        let t = i as f32 * 0.05;
        let (h, w, sx, sz) = tongue_pose(t, seed, 0);
        tallest = tallest.max(h);
        shortest = shortest.min(h);
        assert!((0.75..=1.2).contains(&h), "{h}");
        assert!((w - (1.0 - 0.12 * (h - 1.0))).abs() < 1e-6);
        assert!(sx.abs() <= 0.08 && sz.abs() <= 0.08);
    }
    assert!(tallest - shortest > 0.15, "it visibly flickers");
    // A brighter light gives a taller flame: compare the extremes of the
    // light's own flicker.
    let times: Vec<f32> = (0..400).map(|i| i as f32 * 0.05).collect();
    let bright = times
        .iter()
        .copied()
        .max_by(|a, b| flicker(*a, seed).total_cmp(&flicker(*b, seed)))
        .unwrap();
    let dim = times
        .iter()
        .copied()
        .min_by(|a, b| flicker(*a, seed).total_cmp(&flicker(*b, seed)))
        .unwrap();
    assert!(tongue_pose(bright, seed, 0).0 > tongue_pose(dim, seed, 0).0);
    // Tongues of one fire move differently.
    assert_ne!(tongue_pose(1.0, seed, 0), tongue_pose(1.0, seed, 1));
}

#[test]
fn sparks_rise_drift_and_shrink() {
    let s = Spark {
        origin: Vec3::new(0.0, -0.1, 0.0),
        offset: 0.0,
        period: 1.0,
        rise: 0.5,
        seed: 4,
    };
    let start = spark_transform(&s, 0.0);
    assert!(start.translation.abs_diff_eq(s.origin, 1e-6));
    assert!((start.scale.x - 0.012).abs() < 1e-6);
    let late = spark_transform(&s, 0.9);
    assert!((late.translation.y - (-0.1 + 0.45)).abs() < 1e-5);
    assert!(late.scale.x < start.scale.x);
    // At the end of its life it is a speck, never zero.
    let end = spark_transform(&s, 0.999_99);
    assert!(end.scale.x > 0.0 && end.scale.x < 1e-3);
}

#[test]
fn smoke_fades_in_and_out_and_puffs_climb() {
    assert!(smoke_alpha(0.0).abs() < 1e-6);
    assert!((smoke_alpha(1.0) - 0.5).abs() < 1e-6);
    assert!(smoke_alpha(SMOKE_SECONDS).abs() < 1e-6);
    assert!(smoke_alpha(3.0) < smoke_alpha(1.5));
    let first = puff_transform(0, 0.0);
    assert!(first.translation.abs_diff_eq(Vec3::ZERO, 1e-6));
    assert!((first.scale.x - 0.025).abs() < 1e-6);
    let later = puff_transform(0, 1.0);
    assert!((later.translation.y - 0.33 * 0.7).abs() < 1e-5);
    assert!(later.scale.x > first.scale.x);
    let other = puff_transform(3, 0.0);
    assert!((other.translation.y - 0.33 * 0.5).abs() < 1e-5);
}

#[test]
fn sprites_are_soft_shapes() {
    // Transparent outside, opaque in the body.
    assert!(flame_texel(0.02, 0.5)[3] < 0.01);
    assert!(flame_texel(0.5, 0.999)[3] < 0.01, "nothing below the root");
    assert!(flame_texel(0.5, 0.001)[3] < 0.01, "nothing at the very tip");
    let body = flame_texel(0.5, 0.7);
    assert!(body[3] > 0.9, "{body:?}");
    // Hot and pale at the root, redder at the tip.
    let root = flame_texel(0.5, 0.78);
    let tip = flame_texel(0.5, 0.2);
    assert!(root[1] > tip[1] && root[2] > tip[2], "{root:?} {tip:?}");
    assert!(flame_texel(0.5, 0.97)[2] > 0.8, "blue at the bottom");
    assert!(dot_texel(0.5, 0.5)[3] > 0.99);
    assert!(dot_texel(0.0, 0.0)[3] < 0.01);
    assert!(smoke_texel(0.5, 0.5)[3] > 0.5);
    assert!(smoke_texel(0.0, 0.5)[3] < 0.01);
    let bytes = sprite(4, |u, v| [u, v, 0.0, 1.0]);
    assert_eq!(bytes.len(), 64);
    assert_eq!(&bytes[0..4], &[32, 32, 0, 255]);
    assert_eq!(&bytes[60..64], &[223, 223, 0, 255]);
}

#[test]
fn materials_glow_additively_and_smoke_blends() {
    let g = glow_material(Handle::default(), 2.0);
    assert!(g.unlit && !g.fog_enabled && g.double_sided);
    assert_eq!(g.alpha_mode, AlphaMode::Add);
    assert_eq!(g.cull_mode, None);
    assert_eq!(
        g.base_color,
        Color::LinearRgba(LinearRgba::rgb(2.0, 2.0, 2.0))
    );
    let s = smoke_material(Handle::default());
    assert_eq!(s.alpha_mode, AlphaMode::Blend);
    assert!(s.base_color.alpha().abs() < f32::EPSILON);
    assert!(!s.unlit);
}

fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut().query::<&C>().iter(app.world()).count()
}

#[test]
fn level_flames_get_tongues_and_sparks_and_move() {
    let mut app = game_app();
    run(&mut app, 2);
    let bp = crate::level::blueprint::practice_yard();
    let expected: usize = bp.lights.iter().map(|l| tongues(l.kind).len()).sum();
    assert_eq!(count::<FlameTongue>(&mut app), expected);
    let sparks: u32 = bp.lights.iter().map(|l| spark_count(l.kind)).sum();
    assert_eq!(count::<Spark>(&mut app), sparks as usize);
    let before: Vec<Transform> = app
        .world_mut()
        .query::<(&FlameTongue, &Transform)>()
        .iter(app.world())
        .map(|(_, t)| *t)
        .collect();
    run(&mut app, 10);
    let after: Vec<Transform> = app
        .world_mut()
        .query::<(&FlameTongue, &Transform)>()
        .iter(app.world())
        .map(|(_, t)| *t)
        .collect();
    assert_ne!(before, after, "the flames flicker");
    for (tongue, t) in app
        .world_mut()
        .query::<(&FlameTongue, &Transform)>()
        .iter(app.world())
    {
        assert_eq!(t.translation, tongue.base);
    }
}

#[test]
fn a_doused_light_smokes_for_a_while() {
    let mut app = game_app();
    run(&mut app, 2);
    assert_eq!(count::<Smoke>(&mut app), 0);
    let mut lights = app.world_mut().query::<&mut GameLight>();
    for mut l in lights.iter_mut(app.world_mut()) {
        if l.id == 1 {
            l.lit = false;
        }
    }
    run(&mut app, 1);
    assert_eq!(count::<Smoke>(&mut app), 1);
    assert_eq!(count::<SmokePuff>(&mut app), SMOKE_PUFFS);
    // Staying dark does not start another wisp.
    run(&mut app, 30);
    assert_eq!(count::<Smoke>(&mut app), 1);
    let (smoke, puffs) = {
        let world = app.world_mut();
        let s = world.query::<&Smoke>().single(world).unwrap().clone();
        let p: Vec<Transform> = world
            .query_filtered::<&Transform, With<SmokePuff>>()
            .iter(world)
            .copied()
            .collect();
        (s, p)
    };
    assert!(smoke.age > 0.4);
    let mats = app.world().resource::<Assets<StandardMaterial>>();
    let alpha = mats.get(&smoke.material).unwrap().base_color.alpha();
    assert!((alpha - smoke_alpha(smoke.age)).abs() < 1e-3, "{alpha}");
    assert!(puffs.iter().any(|t| t.translation.y > 0.05));
    // A stray child without a puff is left alone, and a lost material does
    // not stop the wisp.
    let wisp = app
        .world_mut()
        .query_filtered::<Entity, With<Smoke>>()
        .single(app.world())
        .unwrap();
    let stray = app
        .world_mut()
        .spawn((Transform::from_xyz(9.0, 9.0, 9.0), ChildOf(wisp)))
        .id();
    app.world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .remove(&smoke.material);
    run(&mut app, 2);
    assert_eq!(
        app.world().get::<Transform>(stray).unwrap().translation,
        Vec3::splat(9.0)
    );
    run(&mut app, (SMOKE_SECONDS * 60.0) as usize);
    assert_eq!(count::<Smoke>(&mut app), 0);
    assert_eq!(count::<SmokePuff>(&mut app), 0);
}

#[test]
fn without_assets_nothing_is_attached() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app);
    app.add_systems(Update, (attach_flames, smoke_on_douse));
    app.world_mut().spawn((
        FlameLook::for_light(LightKind::Candle, 1),
        Flame { light_id: 1 },
        Transform::default(),
    ));
    app.update();
    assert_eq!(count::<FlameTongue>(&mut app), 0);
    assert_eq!(count::<Smoke>(&mut app), 0);
}
