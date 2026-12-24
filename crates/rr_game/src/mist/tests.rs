// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the ground mist.

use super::*;
use crate::collision::Aabb;
use crate::level::blueprint::LightKind;
use crate::level::blueprint::practice_yard;
use crate::level::{GameLight, LevelPlugin};
use crate::textures::{TexturePlugin, TextureSettings};
use bevy::image::ImageSampler;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn patch() -> MistPatch {
    MistPatch {
        center: Vec3::new(2.0, 0.0, -3.0),
        radius: 3.0,
        height: 1.0,
        density: 0.5,
    }
}

fn layout_with(mist: Vec<MistPatch>) -> LevelLayout {
    LevelLayout {
        mist,
        ..practice_yard().layout
    }
}

fn headless() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .add_plugins(MistPlugin);
    app
}

fn volumes(app: &mut App) -> Vec<(MistVolume, Transform, FogVolume)> {
    let world = app.world_mut();
    let mut q = world.query::<(&MistVolume, &Transform, &FogVolume)>();
    let mut all: Vec<_> = q.iter(world).map(|(m, t, f)| (*m, *t, f.clone())).collect();
    all.sort_by_key(|(m, ..)| m.seed);
    all
}

#[test]
fn smoothstep_has_flat_ends_and_a_soft_middle() {
    assert!(close(smoothstep(1.0, 3.0, 0.0), 0.0));
    assert!(close(smoothstep(1.0, 3.0, 1.0), 0.0));
    assert!(close(smoothstep(1.0, 3.0, 2.0), 0.5));
    assert!(close(smoothstep(1.0, 3.0, 2.5), 0.843_75));
    assert!(close(smoothstep(1.0, 3.0, 9.0), 1.0));
}

#[test]
fn density_is_zero_on_the_sides_and_top_and_thick_low_in_the_middle() {
    for seed in [1, 7, 99] {
        for i in 0..=10 {
            let s = i as f32 / 10.0;
            // Side faces, the top face and the floor of the box, which lies
            // below the ground.
            for p in [
                Vec3::new(0.0, s, 0.5),
                Vec3::new(1.0, s, 0.5),
                Vec3::new(0.5, s, 0.0),
                Vec3::new(0.5, s, 1.0),
                Vec3::new(s, 1.0, s),
                Vec3::new(0.0, s, 0.0),
                Vec3::new(s, 0.0, 1.0 - s),
            ] {
                assert!(density_at(p, seed).abs() < 1e-6, "{p} {seed}");
            }
        }
        // The outline is thick just above the ground in the middle and
        // falls with height.
        let low = shape_at(Vec3::new(0.5, LOW, 0.5), seed);
        let top = top_height(0.5, 0.5, seed);
        let mid = shape_at(Vec3::new(0.5, f32::midpoint(LOW, top), 0.5), seed);
        assert!(low >= 0.6, "{low}");
        assert!(mid < low && mid > 0.0, "{mid}");
        // The lumps leave much of the middle misty.
        let samples: Vec<f32> = (0..9)
            .flat_map(|i| (0..9).map(move |j| (0.4 + 0.025 * i as f32, 0.4 + 0.025 * j as f32)))
            .map(|(x, z)| density_at(Vec3::new(x, LOW, z), seed))
            .collect();
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean >= 0.15, "{mean}");
    }
    // The exact profile: the outline times the lumps, and the outline is
    // the rim fade times the top fade times the ground fade.
    let p = Vec3::new(0.43, 0.3, 0.58);
    let seed = 5;
    assert!(close(
        density_at(p, seed),
        shape_at(p, seed) * lumps_at(p, seed)
    ));
    let r = Vec2::new(p.x * 2.0 - 1.0, p.z * 2.0 - 1.0).length();
    let outline = rim_fade(r, rim_radius(p.x, p.z, seed))
        * top_fade(p.y, top_height(p.x, p.z, seed))
        * ground_fade(p.y);
    assert!(close(shape_at(p, seed), outline));
    // Different seeds give different lumps.
    let p = Vec3::new(0.4, 0.3, 0.6);
    assert!((density_at(p, 1) - density_at(p, 2)).abs() > 1e-4);
}

/// Height in the unit box just above the ground, where the ground fade
/// has ended.
const LOW: f32 = GROUND_Y + GROUND_FADE;

/// Columns spread over the middle of the unit box.
fn columns() -> Vec<(f32, f32)> {
    (0..8)
        .flat_map(|i| (0..8).map(move |j| (0.3 + 0.4 * i as f32 / 7.0, 0.3 + 0.4 * j as f32 / 7.0)))
        .collect()
}

fn spread(values: &[f32]) -> f32 {
    let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    hi - lo
}

#[test]
fn the_top_of_the_mist_is_low_and_uneven() {
    for seed in [1, 7, 99, 0x0005_7EA3] {
        let tops: Vec<f32> = columns()
            .into_iter()
            .map(|(x, z)| {
                let top = top_height(x, z, seed);
                assert!((0.4..=0.95).contains(&top), "{top}");
                // Nothing above the top; mist below it.
                let above = Vec3::new(x, (top + 0.01).min(1.0), z);
                assert!(shape_at(above, seed).abs() < 1e-6, "{above}");
                let below = Vec3::new(x, f32::midpoint(LOW, top), z);
                assert!(shape_at(below, seed) > 0.0, "{below}");
                top
            })
            .collect();
        assert!(spread(&tops) >= 0.2, "seed {seed}: {tops:?}");
    }
}

#[test]
fn the_rim_of_the_mist_is_uneven() {
    for seed in [1, 7, 99, 0x0005_7EA3] {
        let rims: Vec<f32> = (0..36)
            .map(|i| {
                let a = (i as f32 * 10.0).to_radians();
                let (x, z) = (0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin());
                let rim = rim_radius(x, z, seed);
                assert!((0.55..=0.98).contains(&rim), "{rim}");
                rim
            })
            .collect();
        assert!(spread(&rims) >= 0.2, "seed {seed}: {rims:?}");
        // Beyond the rim there is no mist, inside it there is.
        for (x, z) in [(0.1, 0.5), (0.5, 0.95), (0.85, 0.85), (0.5, 0.5)] {
            let r = Vec2::new(x * 2.0 - 1.0, z * 2.0 - 1.0).length();
            let low = Vec3::new(x, LOW, z);
            assert_eq!(
                shape_at(low, seed) > 0.0,
                r < rim_radius(x, z, seed),
                "{low} {seed}"
            );
        }
    }
}

#[test]
fn the_mist_thins_out_softly_towards_its_top_and_rim() {
    // The top: at 85 % of the way from the end of the ground fade to the
    // top, at most 3 % of the thickest mist of the column is left.
    for seed in [1, 7, 99] {
        for (x, z) in columns() {
            let top = top_height(x, z, seed);
            let thickest = (0..=40)
                .map(|i| shape_at(Vec3::new(x, i as f32 / 40.0, z), seed))
                .fold(0.0, f32::max);
            let y = LOW + 0.85 * (top - LOW);
            let high = shape_at(Vec3::new(x, y, z), seed);
            assert!(high <= 0.03 * thickest, "{x} {z}: {high} of {thickest}");
        }
    }
    // The rim: a wide soft fade from a tenth of the rim radius on, with
    // little left at 90 % of it, so its edge is no line.
    for rim in [RIM_RANGE.0, 0.8, RIM_RANGE.1] {
        assert!(close(rim_fade(0.0, rim), 1.0));
        assert!(close(rim_fade(RIM_SOFT * rim, rim), 1.0));
        let half = rim_fade(0.5 * rim, rim);
        assert!((0.4..=0.7).contains(&half), "half way {half}");
        let edge = rim_fade(0.9 * rim, rim);
        assert!(edge > 0.0 && edge <= 0.05, "at 90 % {edge}");
        assert!(close(rim_fade(rim, rim), 0.0));
    }
}

#[test]
fn the_mist_meets_the_ground_softly() {
    for seed in [1, 7, 99] {
        for (x, z) in columns() {
            let low = shape_at(Vec3::new(x, LOW, z), seed);
            let ground = shape_at(Vec3::new(x, GROUND_Y, z), seed);
            // At the ground about half of the mist just above it, so the
            // ground does not cut a thick layer in a hard line.
            assert!(ground <= 0.55 * low, "{x} {z}: {ground} of {low}");
            assert!(ground >= 0.3 * low, "{x} {z}: {ground} of {low}");
        }
    }
    assert!(close(ground_fade(GROUND_Y - GROUND_FADE), 0.0));
    assert!(close(ground_fade(GROUND_Y), 0.5));
    assert!(close(ground_fade(LOW), 1.0));
    // The ground of a patch 1 m high, with the box sunk SINK below it.
    assert!(close(GROUND_Y, SINK / (1.0 + SINK)));
}

#[test]
fn the_lumps_break_the_outline() {
    // Over the middle of the floor the lumps leave holes and thick spots,
    // so even where a lamp lights the mist no smooth body shows.
    for seed in [1, 7, 99, 0x0005_7EA3] {
        let lumps: Vec<f32> = (0..20)
            .flat_map(|i| (0..20).map(move |j| (0.25 + 0.025 * i as f32, 0.25 + 0.025 * j as f32)))
            .map(|(x, z)| lumps_at(Vec3::new(x, LOW, z), seed))
            .collect();
        let share = |keep: fn(f32) -> bool| {
            lumps.iter().filter(|v| keep(**v)).count() as f32 / lumps.len() as f32
        };
        let holes = share(|v| v <= 0.15);
        let thick = share(|v| v >= 0.6);
        assert!(holes >= 0.15, "seed {seed}: holes {holes}");
        assert!(thick >= 0.15, "seed {seed}: thick {thick}");
        assert!(lumps.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}

#[test]
fn patches_stay_thin_enough_for_their_noise_to_show() {
    // The glow of a fog step is about d·exp(−d·R·0.54) for density d and a
    // box radius R of about 3.7 m: from d = 0.25 on it hardly grows, so a
    // thick patch shows as one even body with an edge. Below about 0.2 the
    // glow follows the density, and the lumps and soft rim show.
    let thickest_allowed = MistPatch {
        density: 0.7,
        ..patch()
    };
    for p in practice_yard()
        .layout
        .mist
        .iter()
        .chain([&thickest_allowed])
    {
        for i in 0..200 {
            let t = i as f32 * 0.7;
            let d = patch_density(p, t, 3, 0.0);
            assert!(d <= 0.21, "{p:?} at {t}: {d}");
        }
    }
    assert!(close(DENSITY_SCALE, 0.3));
}

fn lamp(kind: LightKind, lit: bool) -> GameLight {
    GameLight {
        id: 1,
        kind,
        radius: kind.radius(),
        intensity: kind.intensity(),
        lit,
    }
}

#[test]
fn the_mist_glows_less_near_a_burning_torch_or_brazier() {
    let p = patch();
    let brazier = lamp(LightKind::Brazier, true);
    let torch = lamp(LightKind::Torch, true);
    let at_gap = |gap: f32| p.center + Vec3::new(p.radius + gap, 1.2, 0.0);
    assert!(close(mist_light(&p, []), MIST_LIGHT));
    // A lamp over the patch: the lowest light. Height does not matter.
    assert!(close(
        mist_light(&p, [(&brazier, p.center)]),
        MIST_LIGHT * LAMP_DIM
    ));
    assert!(close(
        mist_light(&p, [(&torch, at_gap(-1.0) + Vec3::Y * 2.0)]),
        MIST_LIGHT * LAMP_DIM
    ));
    assert!(close(
        mist_light(&p, [(&torch, at_gap(LAMP_NEAR))]),
        MIST_LIGHT * LAMP_DIM
    ));
    // Farther off it rises softly to the full light.
    let mut last = MIST_LIGHT * LAMP_DIM;
    for i in 1..=10 {
        let gap = LAMP_NEAR + (LAMP_FAR - LAMP_NEAR) * i as f32 / 10.0;
        let light = mist_light(&p, [(&torch, at_gap(gap))]);
        assert!(light > last, "{gap}: {light}");
        last = light;
    }
    assert!(close(last, MIST_LIGHT));
    assert!(close(mist_light(&p, [(&torch, at_gap(40.0))]), MIST_LIGHT));
    // A doused lamp and a candle do not dim it; the nearest lamp counts.
    let doused = lamp(LightKind::Brazier, false);
    let candle = lamp(LightKind::Candle, true);
    assert!(close(mist_light(&p, [(&doused, p.center)]), MIST_LIGHT));
    assert!(close(mist_light(&p, [(&candle, p.center)]), MIST_LIGHT));
    let both = [(&torch, at_gap(40.0)), (&brazier, p.center)];
    assert!(close(mist_light(&p, both), MIST_LIGHT * LAMP_DIM));
    assert!(close(LAMP_DIM, 0.4));
}

#[test]
fn spawned_mist_near_a_lamp_glows_less() {
    let mut app = headless();
    let near = MistPatch {
        center: Vec3::new(0.0, 0.0, 5.0),
        ..patch()
    };
    let far = MistPatch {
        center: Vec3::new(30.0, 0.0, 5.0),
        ..patch()
    };
    app.insert_resource(layout_with(vec![near, far]));
    let at = Vec3::new(0.5, 1.0, 5.0);
    app.world_mut().spawn((
        lamp(LightKind::Brazier, true),
        Transform::from_translation(at),
        GlobalTransform::from_translation(at),
    ));
    app.update();
    app.update();
    let spawned = volumes(&mut app);
    let light_of = |x: f32| {
        spawned
            .iter()
            .find(|(m, ..)| close(m.patch.center.x, x))
            .map(|(_, _, fog)| fog.light_intensity)
            .unwrap()
    };
    assert!(close(light_of(0.0), MIST_LIGHT * LAMP_DIM));
    assert!(close(light_of(30.0), MIST_LIGHT));
}

#[test]
fn voxels_follow_the_density_function() {
    let size = (4, 4, 5);
    let data = density_voxels(size, 3);
    assert_eq!(data.len(), 80);
    // Index = x + w * (y + h * z).
    let at = |x: u32, y: u32, z: u32| data[(x + 4 * (y + 4 * z)) as usize];
    let expected = (density_at(Vec3::new(1.0 / 3.0, 1.0 / 3.0, 0.5), 3) * 255.0).round() as u8;
    assert_eq!(at(1, 1, 2), expected);
    assert!(expected > 0);
    // The side face, the top and the floor of the box below the ground.
    assert_eq!(at(0, 1, 2), 0);
    assert_eq!(at(1, 3, 2), 0);
    assert_eq!(at(1, 0, 2), 0);
    assert!(data.iter().any(|v| *v > 60));
}

#[test]
fn density_image_is_a_clamped_3d_texture() {
    let image = density_image((8, 4, 8), 1);
    assert_eq!(image.texture_descriptor.dimension, TextureDimension::D3);
    assert_eq!(image.texture_descriptor.format, TextureFormat::R8Unorm);
    assert_eq!(image.texture_descriptor.size.depth_or_array_layers, 8);
    assert_eq!(image.texture_descriptor.size.height, 4);
    assert_eq!(image.data.as_ref().map(Vec::len), Some(8 * 4 * 8));
    let ImageSampler::Descriptor(desc) = &image.sampler else {
        panic!("expected an explicit sampler");
    };
    assert_eq!(desc.address_mode_u, ImageAddressMode::ClampToEdge);
    assert_eq!(desc.address_mode_v, ImageAddressMode::ClampToEdge);
    assert_eq!(desc.address_mode_w, ImageAddressMode::ClampToEdge);
    assert_eq!(desc.mag_filter, ImageSamplerDescriptor::linear().mag_filter);
}

#[test]
fn drift_stays_small_and_slow() {
    assert!(drift_offset(0.0, 0).abs_diff_eq(
        Vec3::new(0.0, 0.0, DRIFT * std::f32::consts::FRAC_1_SQRT_2),
        1e-5
    ));
    for i in 0..3000 {
        let t = i as f32 * 0.37;
        for seed in [0, 5, 359, 1234] {
            let d = drift_offset(t, seed);
            assert!(d.length() <= DRIFT + 1e-5);
            assert!(d.y.abs() < f32::EPSILON);
        }
    }
    // One second moves a patch by only a few centimetres.
    let step = drift_offset(10.0, 5) - drift_offset(9.0, 5);
    assert!(step.length() < 0.03, "{step}");
    assert!(!drift_offset(3.0, 1).abs_diff_eq(drift_offset(3.0, 90), 1e-3));
}

#[test]
fn swell_stays_gentle() {
    assert!(close(swell(0.0, 0), 0.9));
    assert!(close(swell(0.0, 5), 0.9 + 0.1 * 1.55_f32.sin()));
    for i in 0..2000 {
        let k = swell(i as f32 * 0.5, 13);
        assert!((0.8 - 1e-6..=1.0 + 1e-6).contains(&k), "{k}");
    }
}

#[test]
fn mist_fades_with_distance() {
    assert!(close(distance_fade(0.0), 1.0));
    assert!(close(distance_fade(FADE_START), 1.0));
    assert!(close(
        distance_fade(f32::midpoint(FADE_START, FADE_END)),
        0.5
    ));
    assert!(close(distance_fade(FADE_END), 0.0));
    assert!(close(distance_fade(500.0), 0.0));
    let p = patch();
    assert!(close(
        patch_density(&p, 0.0, 0, 0.0),
        0.5 * DENSITY_SCALE * 0.9
    ));
    assert!(close(patch_density(&p, 0.0, 0, FADE_END), 0.0));
}

#[test]
fn seeds_differ_per_patch() {
    assert_eq!(patch_seed(0), 0x9E37_79B9);
    assert_eq!(patch_seed(1), 0x9E37_79B9_u32.wrapping_mul(2));
    assert_ne!(patch_seed(2), patch_seed(3));
}

#[test]
fn fog_box_covers_the_patch_and_sinks_into_the_ground() {
    let p = patch();
    let t = volume_transform(&p, 0.0, 0);
    assert!(t.scale.abs_diff_eq(Vec3::new(6.0, 1.2, 6.0), 1e-6));
    let drift = drift_offset(0.0, 0);
    assert!(
        t.translation
            .abs_diff_eq(Vec3::new(2.0, 0.4, -3.0) + drift, 1e-6)
    );
    // Bottom at -SINK, top at the mist height.
    assert!(close(t.translation.y - t.scale.y * 0.5, -SINK));
    assert!(close(t.translation.y + t.scale.y * 0.5, 1.0));
    assert_eq!(t.rotation, Quat::IDENTITY);
    let turned = volume_transform(&p, 0.0, 100);
    assert!(
        turned
            .rotation
            .abs_diff_eq(Quat::from_rotation_y(1.0), 1e-6)
    );
    let later = volume_transform(&p, 40.0, 0);
    assert!(close(later.translation.y, t.translation.y));
    assert!(!later.translation.abs_diff_eq(t.translation, 1e-3));
}

#[test]
fn fog_settings_keep_the_box_invisible() {
    let fog = fog_volume(Handle::default(), 0.4);
    assert!(close(fog.density_factor, 0.4));
    assert_eq!(fog.density_texture, Some(Handle::default()));
    assert_eq!(fog.fog_color, MIST_COLOR);
    assert!(close(fog.absorption, 0.04));
    assert!(close(fog.scattering, 0.5));
    assert!(close(fog.scattering_asymmetry, 0.25));
    assert!(close(fog.light_intensity, MIST_LIGHT));
    assert!(close(MIST_LIGHT, 12.0));
    assert_eq!(fog.density_texture_offset, Vec3::ZERO);
    let cam = camera_fog();
    assert!(close(cam.ambient_intensity, 0.0));
    assert_eq!(cam.step_count, STEPS);
    assert!(close(cam.jitter, 0.0));
    assert_eq!(cam.ambient_color, Color::BLACK);
}

#[test]
fn yard_has_mist_on_open_ground_inside_the_walls() {
    let bp = practice_yard();
    let patches = &bp.layout.mist;
    assert!((3..=5).contains(&patches.len()), "{}", patches.len());
    let solids = bp.colliders();
    for p in patches {
        assert!(bp.layout.interior.contains_xz(p.center), "{:?}", p.center);
        assert!(close(p.center.y, 0.0));
        assert!((1.5..=4.0).contains(&p.radius));
        assert!((0.6..=1.3).contains(&p.height));
        assert!((0.2..=0.8).contains(&p.density));
        // The middle of each patch is free ground, not inside a prop.
        let probe = Aabb::from_center(p.center + Vec3::Y * 0.4, Vec3::new(0.3, 0.3, 0.3));
        for s in &solids {
            let overlap = probe.min.cmplt(s.max).all() && s.min.cmplt(probe.max).all();
            assert!(!overlap, "{:?} overlaps {s:?}", p.center);
        }
    }
    // One patch hangs by the water trough, one in the gateway.
    assert!(
        patches
            .iter()
            .any(|p| p.center.distance(Vec3::new(-4.8, 0.0, 12.7)) < 3.0)
    );
    assert!(
        patches
            .iter()
            .any(|p| p.center.distance(Vec3::new(0.0, 0.0, 13.0)) < 1.5)
    );
}

#[test]
fn plugin_spawns_one_fog_volume_per_patch() {
    let mut app = headless();
    let yard = practice_yard().layout;
    app.insert_resource(yard.clone());
    app.update();
    let spawned = volumes(&mut app);
    assert_eq!(spawned.len(), yard.mist.len());
    let texture = app.world().resource::<MistTexture>().0.clone();
    let image = app
        .world()
        .resource::<Assets<Image>>()
        .get(&texture)
        .unwrap();
    assert_eq!(image.texture_descriptor.size.width, VOXELS.0);
    assert_eq!(image.texture_descriptor.size.height, VOXELS.1);
    assert_eq!(
        image.texture_descriptor.size.depth_or_array_layers,
        VOXELS.2
    );
    let t = app.world().resource::<Time>().elapsed_secs();
    let mut expected: Vec<(usize, u32)> =
        (0..yard.mist.len()).map(|i| (i, patch_seed(i))).collect();
    expected.sort_by_key(|(_, s)| *s);
    for ((mist, transform, fog), (index, seed)) in spawned.iter().zip(expected) {
        assert_eq!(mist.seed, seed);
        assert_eq!(mist.patch, yard.mist[index]);
        assert_eq!(*transform, volume_transform(&mist.patch, t, seed));
        assert_eq!(fog.density_texture.as_ref(), Some(&texture));
        // No camera: the mist is seen at full strength.
        assert!(close(
            fog.density_factor,
            patch_density(&mist.patch, t, seed, 0.0)
        ));
    }
}

#[test]
fn far_mist_thins_out_for_the_camera() {
    let mut app = headless();
    let near = MistPatch {
        center: Vec3::new(0.0, 0.0, 5.0),
        ..patch()
    };
    let far = MistPatch {
        center: Vec3::new(0.0, 0.0, 60.0),
        ..patch()
    };
    app.insert_resource(layout_with(vec![near, far]));
    app.world_mut().spawn((
        PlayerCamera,
        Transform::from_xyz(0.0, 1.6, 0.0),
        GlobalTransform::from_xyz(0.0, 1.6, 0.0),
    ));
    app.update();
    app.update();
    let spawned = volumes(&mut app);
    let t = app.world().resource::<Time>().elapsed_secs();
    let by_center = |z: f32| {
        spawned
            .iter()
            .find(|(m, ..)| close(m.patch.center.z, z))
            .unwrap()
    };
    let (m, _, fog) = by_center(5.0);
    let d = Vec3::new(0.0, 1.6, 0.0).distance(m.patch.center);
    assert!(close(
        fog.density_factor,
        patch_density(&m.patch, t, m.seed, d)
    ));
    assert!(fog.density_factor > 0.35 * DENSITY_SCALE);
    let (_, _, fog) = by_center(60.0);
    assert!(close(fog.density_factor, 0.0));
}

#[test]
fn a_new_layout_replaces_the_mist() {
    let mut app = headless();
    app.update();
    // No layout: no mist, but the texture is ready.
    assert_eq!(volumes(&mut app).len(), 0);
    assert!(app.world().get_resource::<MistTexture>().is_some());
    app.insert_resource(layout_with(vec![patch(), patch(), patch()]));
    app.update();
    assert_eq!(volumes(&mut app).len(), 3);
    app.insert_resource(layout_with(vec![patch()]));
    app.update();
    let left = volumes(&mut app);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0.seed, patch_seed(0));
    // An unchanged layout keeps the same entities.
    let world = app.world_mut();
    let before: Vec<Entity> = world
        .query_filtered::<Entity, With<MistVolume>>()
        .iter(world)
        .collect();
    app.update();
    let world = app.world_mut();
    let after: Vec<Entity> = world
        .query_filtered::<Entity, With<MistVolume>>()
        .iter(world)
        .collect();
    assert_eq!(before, after);
}

#[test]
fn camera_and_moonlight_get_the_fog_pass() {
    let mut app = headless();
    let camera = app
        .world_mut()
        .spawn((PlayerCamera, Transform::default()))
        .id();
    let moon = app.world_mut().spawn(DirectionalLight::default()).id();
    let torch = app.world_mut().spawn(PointLight::default()).id();
    let other = app.world_mut().spawn(Transform::default()).id();
    app.update();
    app.update();
    let world = app.world();
    let fog = world.get::<VolumetricFog>(camera).unwrap();
    assert_eq!(fog.step_count, STEPS);
    assert!(close(fog.ambient_intensity, 0.0));
    assert!(world.get::<VolumetricLight>(moon).is_some());
    // Torches and braziers light the mist near them.
    assert!(world.get::<VolumetricLight>(torch).is_some());
    assert!(world.get::<VolumetricFog>(other).is_none());
    assert!(world.get::<VolumetricLight>(other).is_none());
}

#[test]
fn the_yard_level_brings_its_mist() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(TextureSettings { max_size: 8 })
        .add_plugins((TexturePlugin, LevelPlugin, MistPlugin));
    app.update();
    let expected = practice_yard().layout.mist.len();
    assert_eq!(volumes(&mut app).len(), expected);
    let world = app.world_mut();
    let lit = world
        .query_filtered::<(), (With<DirectionalLight>, With<VolumetricLight>)>()
        .iter(world)
        .count();
    assert_eq!(lit, 1);
}
