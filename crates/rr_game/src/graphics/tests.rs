// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the graphics presets.

use super::*;
use crate::level::blueprint::LightKind;
use crate::level::{Moonlight, moon_cascades};
use bevy::light::CascadeShadowConfig;

fn headless(quality: GraphicsQuality) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(GraphicsPlugin)
        .insert_resource(quality);
    app
}

fn world_camera(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((Camera3d::default(), PlayerCamera, Transform::default()))
        .id()
}

fn viewmodel_camera(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((Camera3d::default(), ViewModelCamera))
        .id()
}

fn set_quality(app: &mut App, quality: GraphicsQuality) {
    *app.world_mut().resource_mut::<GraphicsQuality>() = quality;
    app.update();
}

fn has<C: Component>(app: &App, entity: Entity) -> bool {
    app.world().get::<C>(entity).is_some()
}

#[test]
fn quality_names_parse_back_and_high_is_the_default() {
    assert_eq!(GraphicsQuality::default(), GraphicsQuality::High);
    let names: Vec<&str> = GraphicsQuality::ALL.iter().map(|q| q.name()).collect();
    assert_eq!(names, ["low", "medium", "high", "ultra"]);
    for q in GraphicsQuality::ALL {
        assert_eq!(q.name().parse::<GraphicsQuality>(), Ok(q));
    }
    assert_eq!(
        "".parse::<GraphicsQuality>(),
        Err("unknown quality \"\" (expected low, medium, high or ultra)".to_string())
    );
    assert_eq!(
        "ültra ✨".parse::<GraphicsQuality>(),
        Err("unknown quality \"ültra ✨\" (expected low, medium, high or ultra)".to_string())
    );
}

#[test]
fn each_quality_is_the_profile_preset_of_the_same_name() {
    // WISH-084: the profile and the menu name the presets as `--quality`.
    assert_eq!(
        GraphicsQuality::ALL.map(GraphicsQuality::preset),
        rr_core::settings::GraphicsPreset::ALL
    );
    for q in GraphicsQuality::ALL {
        assert_eq!(q.preset().name(), q.name());
        assert_eq!(GraphicsQuality::from(q.preset()), q);
    }
    assert_eq!(
        GraphicsQuality::default().preset(),
        rr_core::settings::GraphicsPreset::default()
    );
}

#[test]
fn each_preset_has_its_exact_settings() {
    assert_eq!(
        settings(GraphicsQuality::Low),
        GraphicsSettings {
            msaa: Msaa::Off,
            fxaa: true,
            smaa: false,
            taa: false,
            sharpening: 0.0,
            ambient_occlusion: None,
            shadow_filter: ShadowFilteringMethod::Hardware2x2,
            sun_shadow_size: 1024,
            sun_cascades: 2,
            lamp_shadow_size: 512,
            lamp_shadow_casters: 0,
            contact_shadows: false,
            vignette: false,
            fog_jitter: 0.0,
            fine_detail: false,
        }
    );
    assert_eq!(
        settings(GraphicsQuality::Medium),
        GraphicsSettings {
            msaa: Msaa::Sample4,
            fxaa: false,
            smaa: false,
            taa: false,
            sharpening: 0.0,
            ambient_occlusion: None,
            shadow_filter: ShadowFilteringMethod::Gaussian,
            sun_shadow_size: 2048,
            sun_cascades: 3,
            lamp_shadow_size: 1024,
            lamp_shadow_casters: 2,
            contact_shadows: false,
            vignette: true,
            fog_jitter: 0.0,
            fine_detail: true,
        }
    );
    assert_eq!(
        settings(GraphicsQuality::High),
        GraphicsSettings {
            msaa: Msaa::Off,
            fxaa: false,
            smaa: true,
            taa: false,
            sharpening: 0.0,
            ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium),
            shadow_filter: ShadowFilteringMethod::Gaussian,
            sun_shadow_size: 2048,
            sun_cascades: 3,
            lamp_shadow_size: 1024,
            lamp_shadow_casters: 3,
            contact_shadows: false,
            vignette: true,
            fog_jitter: 0.0,
            fine_detail: true,
        }
    );
    assert_eq!(
        settings(GraphicsQuality::Ultra),
        GraphicsSettings {
            msaa: Msaa::Off,
            fxaa: false,
            smaa: true,
            taa: true,
            sharpening: 0.3,
            ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            shadow_filter: ShadowFilteringMethod::Temporal,
            sun_shadow_size: 4096,
            sun_cascades: 4,
            lamp_shadow_size: 1024,
            lamp_shadow_casters: 6,
            contact_shadows: true,
            vignette: true,
            fog_jitter: 0.5,
            fine_detail: true,
        }
    );
}

#[test]
fn every_preset_keeps_the_effects_compatible() {
    let mut previous: Option<GraphicsSettings> = None;
    for q in GraphicsQuality::ALL {
        let s = settings(q);
        // SSAO and TAA need MSAA off; MSAA and post-process AA never stack.
        if s.ambient_occlusion.is_some() || s.taa {
            assert_eq!(s.msaa, Msaa::Off, "{q:?}");
        }
        if s.msaa == Msaa::Sample4 {
            assert!(!s.fxaa && !s.smaa, "{q:?}");
        }
        assert!(!(s.fxaa && s.smaa), "{q:?}");
        // The noisy temporal shadow filter only with TAA to smooth it.
        assert_eq!(
            s.taa,
            s.shadow_filter == ShadowFilteringMethod::Temporal,
            "{q:?}"
        );
        assert_eq!(s.taa, s.fog_jitter > 0.0, "{q:?}");
        assert_eq!(s.taa, s.sharpening > 0.0, "{q:?}");
        assert!(s.sun_shadow_size.is_power_of_two() && s.lamp_shadow_size.is_power_of_two());
        if let Some(p) = previous {
            assert!(s.sun_shadow_size >= p.sun_shadow_size, "{q:?}");
            assert!(s.sun_cascades >= p.sun_cascades, "{q:?}");
            assert!(s.lamp_shadow_casters >= p.lamp_shadow_casters, "{q:?}");
        }
        previous = Some(s);
    }
}

#[test]
fn prepasses_follow_the_screen_space_effects() {
    let low = settings(GraphicsQuality::Low);
    assert!(!low.depth_prepass() && !low.normal_prepass() && !low.motion_vectors());
    let high = settings(GraphicsQuality::High);
    assert!(high.depth_prepass() && high.normal_prepass() && !high.motion_vectors());
    let ultra = settings(GraphicsQuality::Ultra);
    assert!(ultra.depth_prepass() && ultra.normal_prepass() && ultra.motion_vectors());
    // Contact shadows alone need the depth prepass.
    let contact_only = GraphicsSettings {
        contact_shadows: true,
        ..low
    };
    assert!(contact_only.depth_prepass() && !contact_only.normal_prepass());
    let taa_only = GraphicsSettings { taa: true, ..low };
    assert!(taa_only.depth_prepass() && taa_only.motion_vectors());
}

#[test]
fn night_grading_cools_the_shadows_and_warms_the_flames() {
    let g = night_grading();
    // Bluer and a touch greener overall: moonlit teal.
    assert!((g.global.temperature + 0.015).abs() < f32::EPSILON);
    assert!((g.global.tint + 0.008).abs() < f32::EPSILON);
    assert!((g.global.post_saturation - 1.05).abs() < f32::EPSILON);
    assert!(g.global.exposure.abs() < f32::EPSILON);
    assert!(g.global.hue.abs() < f32::EPSILON);
    // Muted shadows, punchier midtones, richer (warm) highlights.
    assert!((g.shadows.saturation - 0.9).abs() < f32::EPSILON);
    assert!((g.midtones.contrast - 1.06).abs() < f32::EPSILON);
    assert!((g.highlights.saturation - 1.2).abs() < f32::EPSILON);
    assert_eq!(g.shadows.lift, 0.0, "black stays black");
    assert_eq!(g.highlights.gain, 1.0, "the HUD-bright end is not pushed");
}

#[test]
fn the_vignette_is_subtle() {
    let v = night_vignette();
    assert!((v.intensity - 0.2).abs() < f32::EPSILON);
    assert!((v.radius - 1.2).abs() < f32::EPSILON);
    assert!((v.smoothness - 2.0).abs() < f32::EPSILON);
    assert_eq!(v.color, Color::BLACK);
    assert_eq!(v.center, Vec2::new(0.5, 0.5));
    // The shader darkens by (1 - (1 - (d / radius)^2)^smoothness) * intensity;
    // a screen corner sits at d = 0.707.
    let corner = (1.0 - (1.0 - (0.707_f32 / v.radius).powi(2)).powf(v.smoothness)) * v.intensity;
    // At most an eighth darker, so the night sky in a corner is not
    // crushed to black (WISH-083).
    assert!((0.10..=0.12).contains(&corner), "{corner}");
}

#[test]
fn nearest_lamps_get_the_shadow_maps_with_a_little_stickiness() {
    let c = |id, distance, casting| ShadowCandidate {
        id,
        distance,
        casting,
    };
    let lamps = [
        c(1, 5.0, false),
        c(2, 2.0, false),
        c(3, 9.0, false),
        c(4, 2.0, false),
    ];
    assert_eq!(
        pick_shadow_casters(&lamps, 2, 1.0),
        vec![2, 4],
        "ties go to the lower id"
    );
    assert_eq!(pick_shadow_casters(&lamps, 0, 1.0), Vec::<u32>::new());
    assert_eq!(pick_shadow_casters(&lamps, 9, 1.0), vec![2, 4, 1, 3]);
    assert_eq!(pick_shadow_casters(&[], 3, 1.0), Vec::<u32>::new());
    // A lamp that already casts keeps its slot until another is a full
    // margin closer, so shadows do not flick on and off between two lamps.
    let held = [c(1, 3.5, true), c(2, 3.0, false)];
    assert_eq!(pick_shadow_casters(&held, 1, 1.0), vec![1]);
    let overtaken = [c(1, 4.1, true), c(2, 3.0, false)];
    assert_eq!(pick_shadow_casters(&overtaken, 1, 1.0), vec![2]);
    assert!((SHADOW_SWAP_MARGIN - 1.0).abs() < f32::EPSILON);
}

#[test]
fn only_torches_and_braziers_cast_lamp_shadows() {
    assert!(!casts_lamp_shadow(LightKind::Candle));
    assert!(casts_lamp_shadow(LightKind::Torch));
    assert!(casts_lamp_shadow(LightKind::Brazier));
}

#[test]
fn the_world_camera_gets_the_screen_space_effects_of_its_preset() {
    let mut app = headless(GraphicsQuality::Ultra);
    let cam = world_camera(&mut app);
    app.update();
    assert_eq!(app.world().get::<Msaa>(cam), Some(&Msaa::Off));
    assert_eq!(
        app.world().get::<ShadowFilteringMethod>(cam),
        Some(&ShadowFilteringMethod::Temporal)
    );
    let ao = app.world().get::<ScreenSpaceAmbientOcclusion>(cam).unwrap();
    assert_eq!(
        ao.quality_level,
        ScreenSpaceAmbientOcclusionQualityLevel::High
    );
    assert!(has::<TemporalAntiAliasing>(&app, cam));
    let contact = app.world().get::<ContactShadows>(cam).unwrap();
    assert_eq!(contact.linear_steps, 16);
    assert!(has::<DepthPrepass>(&app, cam));
    assert!(has::<NormalPrepass>(&app, cam));
    assert!(has::<MotionVectorPrepass>(&app, cam));
    assert!(has::<TemporalJitter>(&app, cam));
    assert_eq!(
        app.world().get::<AppliedQuality>(cam),
        Some(&AppliedQuality(GraphicsQuality::Ultra))
    );

    set_quality(&mut app, GraphicsQuality::High);
    assert!(!has::<TemporalAntiAliasing>(&app, cam));
    assert!(!has::<TemporalJitter>(&app, cam));
    assert!(!has::<MipBias>(&app, cam));
    assert!(!has::<MotionVectorPrepass>(&app, cam));
    assert!(!has::<ContactShadows>(&app, cam));
    assert!(has::<DepthPrepass>(&app, cam), "SSAO still reads depth");
    assert!(has::<NormalPrepass>(&app, cam));
    let ao = app.world().get::<ScreenSpaceAmbientOcclusion>(cam).unwrap();
    assert_eq!(
        ao.quality_level,
        ScreenSpaceAmbientOcclusionQualityLevel::Medium
    );

    set_quality(&mut app, GraphicsQuality::Medium);
    assert_eq!(app.world().get::<Msaa>(cam), Some(&Msaa::Sample4));
    assert!(!has::<ScreenSpaceAmbientOcclusion>(&app, cam));
    assert!(!has::<DepthPrepass>(&app, cam));
    assert!(!has::<NormalPrepass>(&app, cam));
    assert_eq!(
        app.world().get::<ShadowFilteringMethod>(cam),
        Some(&ShadowFilteringMethod::Gaussian)
    );
}

#[test]
fn fine_detail_is_hidden_at_low_and_shown_above() {
    let mut app = headless(GraphicsQuality::Low);
    let kerb = app
        .world_mut()
        .spawn((FineDetail, Visibility::Inherited))
        .id();
    let wall = app.world_mut().spawn(Visibility::Inherited).id();
    app.update();
    let seen = |app: &App, e: Entity| app.world().get::<Visibility>(e).copied();
    assert_eq!(seen(&app, kerb), Some(Visibility::Hidden));
    assert_eq!(seen(&app, wall), Some(Visibility::Inherited));
    // Something else shows it; the same preset leaves it alone.
    app.world_mut().entity_mut(kerb).insert(Visibility::Visible);
    app.update();
    assert_eq!(seen(&app, kerb), Some(Visibility::Visible));
    for q in [
        GraphicsQuality::Medium,
        GraphicsQuality::High,
        GraphicsQuality::Ultra,
    ] {
        set_quality(&mut app, q);
        assert_eq!(seen(&app, kerb), Some(Visibility::Inherited), "{q:?}");
        assert_eq!(
            app.world().get::<AppliedQuality>(kerb),
            Some(&AppliedQuality(q))
        );
    }
    set_quality(&mut app, GraphicsQuality::Low);
    assert_eq!(seen(&app, kerb), Some(Visibility::Hidden));
    assert_eq!(seen(&app, wall), Some(Visibility::Inherited));
}

#[test]
fn plain_detail_is_shown_only_at_low() {
    // The gloves' coarser skin stands in for the fine one at the low preset.
    let mut app = headless(GraphicsQuality::Low);
    let plain = app
        .world_mut()
        .spawn((PlainDetail, Visibility::Hidden))
        .id();
    app.update();
    let seen = |app: &App| app.world().get::<Visibility>(plain).copied();
    assert_eq!(seen(&app), Some(Visibility::Inherited));
    for q in [
        GraphicsQuality::Medium,
        GraphicsQuality::High,
        GraphicsQuality::Ultra,
    ] {
        set_quality(&mut app, q);
        assert_eq!(seen(&app), Some(Visibility::Hidden), "{q:?}");
    }
    set_quality(&mut app, GraphicsQuality::Low);
    assert_eq!(seen(&app), Some(Visibility::Inherited));
}

#[test]
fn an_applied_preset_is_not_applied_again() {
    let mut app = headless(GraphicsQuality::Low);
    let cam = world_camera(&mut app);
    app.update();
    // Something else changes the camera; the same preset leaves it alone.
    app.world_mut().entity_mut(cam).insert(Msaa::Sample8);
    app.update();
    assert_eq!(app.world().get::<Msaa>(cam), Some(&Msaa::Sample8));
}

#[test]
fn an_applied_preset_is_not_applied_again_to_the_viewmodel_camera() {
    let mut app = headless(GraphicsQuality::High);
    let vm = viewmodel_camera(&mut app);
    app.update();
    // Something else takes the SMAA off; the same preset leaves it off.
    app.world_mut().entity_mut(vm).remove::<Smaa>();
    app.update();
    assert!(!has::<Smaa>(&app, vm));
    // A new preset is applied again.
    set_quality(&mut app, GraphicsQuality::Low);
    assert!(has::<Fxaa>(&app, vm));
    assert!(!has::<Smaa>(&app, vm));
}

#[test]
fn the_headless_stand_in_camera_is_left_alone() {
    let mut app = headless(GraphicsQuality::Ultra);
    let stand_in = app
        .world_mut()
        .spawn((PlayerCamera, Transform::default()))
        .id();
    app.update();
    assert!(!has::<AppliedQuality>(&app, stand_in));
    assert!(!has::<Msaa>(&app, stand_in));
}

#[test]
fn the_viewmodel_camera_grades_and_smooths_the_whole_frame() {
    let mut app = headless(GraphicsQuality::High);
    let vm = viewmodel_camera(&mut app);
    app.update();
    assert_eq!(app.world().get::<Msaa>(vm), Some(&Msaa::Off));
    assert_eq!(app.world().get::<ColorGrading>(vm), Some(&night_grading()));
    assert!(has::<Smaa>(&app, vm));
    assert!(!has::<Fxaa>(&app, vm));
    assert!(!has::<ContrastAdaptiveSharpening>(&app, vm));
    let v = app.world().get::<Vignette>(vm).unwrap();
    assert!((v.intensity - night_vignette().intensity).abs() < f32::EPSILON);

    set_quality(&mut app, GraphicsQuality::Ultra);
    assert!(has::<Smaa>(&app, vm));
    let cas = app.world().get::<ContrastAdaptiveSharpening>(vm).unwrap();
    assert!(cas.enabled);
    assert!((cas.sharpening_strength - 0.3).abs() < f32::EPSILON);
    assert!(!cas.denoise);

    set_quality(&mut app, GraphicsQuality::Low);
    assert!(has::<Fxaa>(&app, vm));
    assert!(!has::<Smaa>(&app, vm));
    assert!(!has::<Vignette>(&app, vm));
    assert!(!has::<ContrastAdaptiveSharpening>(&app, vm));
    assert_eq!(app.world().get::<ColorGrading>(vm), Some(&night_grading()));

    set_quality(&mut app, GraphicsQuality::Medium);
    assert!(!has::<Fxaa>(&app, vm));
    assert!(!has::<Smaa>(&app, vm));
    assert_eq!(app.world().get::<Msaa>(vm), Some(&Msaa::Sample4));
}

#[test]
fn both_cameras_always_share_one_msaa_setting() {
    let mut app = headless(GraphicsQuality::Low);
    let cam = world_camera(&mut app);
    let vm = viewmodel_camera(&mut app);
    for q in GraphicsQuality::ALL {
        set_quality(&mut app, q);
        assert_eq!(
            app.world().get::<Msaa>(cam),
            app.world().get::<Msaa>(vm),
            "{q:?}"
        );
    }
}

#[test]
fn the_moon_and_the_shadow_maps_follow_the_preset() {
    let mut app = headless(GraphicsQuality::Ultra);
    let moon = app
        .world_mut()
        .spawn((DirectionalLight::default(), moon_cascades(3), Moonlight))
        .id();
    // Another directional light (not the moon) keeps its own settings.
    let other = app
        .world_mut()
        .spawn((DirectionalLight::default(), moon_cascades(3)))
        .id();
    app.update();
    let untouched = |app: &App| {
        let light = app.world().get::<DirectionalLight>(other).unwrap();
        assert!(!light.contact_shadows_enabled);
        let cascades = app.world().get::<CascadeShadowConfig>(other).unwrap();
        assert_eq!(cascades.bounds.len(), 3);
        assert!(!has::<AppliedQuality>(app, other));
    };
    untouched(&app);
    let cascades = app.world().get::<CascadeShadowConfig>(moon).unwrap();
    assert_eq!(cascades.bounds.len(), 4);
    assert!(
        app.world()
            .get::<DirectionalLight>(moon)
            .unwrap()
            .contact_shadows_enabled
    );
    assert_eq!(
        app.world().resource::<DirectionalLightShadowMap>().size,
        4096
    );
    assert_eq!(app.world().resource::<PointLightShadowMap>().size, 1024);

    set_quality(&mut app, GraphicsQuality::Low);
    let cascades = app.world().get::<CascadeShadowConfig>(moon).unwrap();
    assert_eq!(cascades.bounds.len(), 2);
    assert!(
        !app.world()
            .get::<DirectionalLight>(moon)
            .unwrap()
            .contact_shadows_enabled
    );
    assert_eq!(
        app.world().resource::<DirectionalLightShadowMap>().size,
        1024
    );
    assert_eq!(app.world().resource::<PointLightShadowMap>().size, 512);
    untouched(&app);
}

#[test]
fn the_volumetric_mist_is_jittered_only_with_taa() {
    let mut app = headless(GraphicsQuality::Ultra);
    let cam = world_camera(&mut app);
    app.world_mut()
        .entity_mut(cam)
        .insert(VolumetricFog::default());
    app.update();
    let jitter = |app: &App| app.world().get::<VolumetricFog>(cam).unwrap().jitter;
    assert!((jitter(&app) - 0.5).abs() < f32::EPSILON);
    set_quality(&mut app, GraphicsQuality::High);
    assert!(jitter(&app).abs() < f32::EPSILON);
}

/// A level lamp as the levels spawn it; returns its rendered light.
fn lamp(app: &mut App, id: u32, kind: LightKind, z: f32, lit: bool) -> Entity {
    let game = GameLight {
        id,
        kind,
        radius: 5.0,
        intensity: 1.0,
        lit,
    };
    let parent = app
        .world_mut()
        .spawn(crate::level::game_light(game, Vec3::new(0.0, 2.0, z)))
        .id();
    app.world().get::<Children>(parent).unwrap()[0]
}

/// The ids of the lamps with a rendered light that matches `keep`.
fn lamps_where(app: &mut App, keep: impl Fn(&PointLight) -> bool) -> Vec<u32> {
    let world = app.world_mut();
    let mut ids: Vec<u32> = world
        .query::<(&PointLight, &ChildOf)>()
        .iter(world)
        .filter(|(p, _)| keep(p))
        .filter_map(|(_, c)| world.get::<GameLight>(c.parent()).map(|g| g.id))
        .collect();
    ids.sort_unstable();
    ids
}

fn casting(app: &mut App) -> Vec<u32> {
    lamps_where(app, |p| p.shadow_maps_enabled)
}

#[test]
fn the_nearest_burning_torches_and_braziers_cast_shadows() {
    let mut app = headless(GraphicsQuality::High);
    world_camera(&mut app);
    lamp(&mut app, 1, LightKind::Candle, 0.5, true);
    lamp(&mut app, 2, LightKind::Brazier, 0.2, false);
    for (id, z) in [
        (3, 1.0),
        (4, 3.0),
        (5, 5.0),
        (6, 7.0),
        (7, 9.0),
        (8, 11.0),
        (9, 13.0),
    ] {
        lamp(&mut app, id, LightKind::Torch, z, true);
    }
    lamp(&mut app, 10, LightKind::Brazier, -4.0, true);
    // A guard's lantern is not a level light and keeps its own setting.
    let lantern = app
        .world_mut()
        .spawn((
            PointLight {
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_xyz(0.0, 1.0, 40.0),
        ))
        .id();
    app.update();
    assert_eq!(casting(&mut app), vec![3, 4, 10]);
    assert!(
        app.world()
            .get::<PointLight>(lantern)
            .unwrap()
            .shadow_maps_enabled
    );
    let contact = |app: &mut App| lamps_where(app, |p| p.contact_shadows_enabled).len();
    assert_eq!(contact(&mut app), 0);

    set_quality(&mut app, GraphicsQuality::Ultra);
    assert_eq!(casting(&mut app), vec![3, 4, 5, 6, 7, 10]);
    assert_eq!(contact(&mut app), 6);

    set_quality(&mut app, GraphicsQuality::Low);
    assert_eq!(casting(&mut app), Vec::<u32>::new());
    assert_eq!(contact(&mut app), 0);
    app.update();
    assert_eq!(casting(&mut app), Vec::<u32>::new());
}

#[test]
fn without_a_rendering_camera_the_lamps_keep_their_shadows() {
    let mut app = headless(GraphicsQuality::Low);
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    let torch = lamp(&mut app, 1, LightKind::Torch, 1.0, true);
    app.world_mut()
        .get_mut::<PointLight>(torch)
        .unwrap()
        .shadow_maps_enabled = true;
    app.update();
    assert_eq!(casting(&mut app), vec![1]);
}

/// A rendering player camera at `z` on the lamps' height (2 m), so a
/// lamp's distance is plain `|z - lamp z|`.
fn eye_at(app: &mut App, z: f32) -> Entity {
    app.world_mut()
        .spawn((
            Camera3d::default(),
            PlayerCamera,
            Transform::from_xyz(0.0, 2.0, z),
        ))
        .id()
}

/// Moves the camera `eye` along the lamps' line to `z`.
fn move_eye(app: &mut App, eye: Entity, z: f32) {
    let mut at = app.world_mut().get_mut::<Transform>(eye).unwrap();
    at.translation.z = z;
}

/// Lights or puts out the lamp whose rendered light is `rendered`.
fn set_lit(app: &mut App, rendered: Entity, lit: bool) {
    let lamp = app.world().get::<ChildOf>(rendered).unwrap().parent();
    app.world_mut().get_mut::<GameLight>(lamp).unwrap().lit = lit;
}

#[test]
fn a_lamp_that_goes_out_hands_its_shadow_on_and_takes_it_back() {
    let mut app = headless(GraphicsQuality::High);
    eye_at(&mut app, 0.0);
    let nearest = lamp(&mut app, 1, LightKind::Torch, 2.0, true);
    for (id, z) in [(2, 4.0), (3, 6.0), (4, 9.0)] {
        lamp(&mut app, id, LightKind::Torch, z, true);
    }
    app.update();
    assert_eq!(casting(&mut app), vec![1, 2, 3]);
    // Lamp 1 goes out: its shadow map goes, and the next lamp gets one.
    set_lit(&mut app, nearest, false);
    app.update();
    assert_eq!(casting(&mut app), vec![2, 3, 4]);
    let light = app.world().get::<PointLight>(nearest).unwrap();
    assert!(!light.shadow_maps_enabled);
    assert!(!light.contact_shadows_enabled);
    // Lit again, it is 7 m nearer than lamp 4 (8 m with lamp 4's bonus of
    // 1 m), so it takes its slot back.
    set_lit(&mut app, nearest, true);
    app.update();
    assert_eq!(casting(&mut app), vec![1, 2, 3]);
    assert!(
        app.world()
            .get::<PointLight>(nearest)
            .unwrap()
            .shadow_maps_enabled
    );
}

#[test]
fn the_metre_of_stickiness_decides_between_two_lamps() {
    let mut app = headless(GraphicsQuality::High);
    let eye = eye_at(&mut app, 0.0);
    lamp(&mut app, 1, LightKind::Torch, 2.0, true);
    lamp(&mut app, 2, LightKind::Torch, 3.0, true);
    lamp(&mut app, 3, LightKind::Torch, 6.0, true);
    lamp(&mut app, 4, LightKind::Brazier, -6.5, true);
    app.update();
    // Lamp 3 at 6 m, lamp 4 at 6.5 m: lamp 3 casts.
    assert_eq!(casting(&mut app), vec![1, 2, 3]);
    // Step back 0.4 m: lamp 4 (6.1 m) is now 0.3 m nearer than lamp 3
    // (6.4 m). Less than the margin, so lamp 3 keeps its shadow; without
    // the margin lamp 4 would take it.
    move_eye(&mut app, eye, -0.4);
    app.update();
    assert_eq!(casting(&mut app), vec![1, 2, 3]);
    // Step back to -1 m: lamp 4 (5.5 m) is 1.5 m nearer than lamp 3 (7 m),
    // more than the margin, so lamp 4 takes the slot.
    move_eye(&mut app, eye, -1.0);
    app.update();
    assert_eq!(casting(&mut app), vec![1, 2, 4]);
}

#[test]
fn a_loaded_save_decides_which_lamps_cast() {
    use crate::player::GameCommand;
    use crate::testing::{command, game_app, run};
    let mut app = game_app();
    // The stand-in camera renders nothing; make it a rendering camera.
    let world = app.world_mut();
    let eye = world
        .query_filtered::<Entity, With<PlayerCamera>>()
        .single(world)
        .unwrap();
    world.entity_mut(eye).insert(Camera3d::default());
    run(&mut app, 2);
    let start = casting(&mut app);
    assert_eq!(start.len(), 3, "the yard's three nearest lamps cast");
    // The caster nearest the eye goes out; the save remembers it out.
    let world = app.world_mut();
    let at = world.get::<Transform>(eye).unwrap().translation;
    let (out, rendered) = world
        .query::<(&GameLight, &Transform, &Children)>()
        .iter(world)
        .filter(|(g, ..)| start.contains(&g.id))
        .min_by(|a, b| {
            let near = |t: &Transform| t.translation.distance(at);
            near(a.1).total_cmp(&near(b.1))
        })
        .map(|(g, _, children)| (g.id, children[0]))
        .unwrap();
    set_lit(&mut app, rendered, false);
    run(&mut app, 1);
    let without = casting(&mut app);
    assert_eq!(without.len(), 3);
    assert!(!without.contains(&out), "{without:?}");
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    // Lit again before the load: the nearest lamp takes its slot back.
    set_lit(&mut app, rendered, true);
    run(&mut app, 1);
    assert_eq!(casting(&mut app), start);
    // The load puts it out again: it loses its shadow, and the same lamps
    // cast as when it went out the first time.
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    let world = app.world_mut();
    let lamp = world.get::<ChildOf>(rendered).unwrap().parent();
    assert!(
        !world.get::<GameLight>(lamp).unwrap().lit,
        "the save put it out"
    );
    assert!(
        !app.world()
            .get::<PointLight>(rendered)
            .unwrap()
            .shadow_maps_enabled
    );
    assert_eq!(casting(&mut app), without);
    let saves = app.world().resource::<crate::savegame::SaveDir>().0.clone();
    std::fs::remove_dir_all(saves).unwrap();
}

/// The workspace manifest, read as `about::tests` reads it.
const WORKSPACE_TOML: &str = include_str!("../../../../Cargo.toml");

/// The features of the `bevy` entry in `[workspace.dependencies]`.
fn bevy_features(toml: &str) -> Vec<String> {
    let entry = toml
        .split("\nbevy = {")
        .nth(1)
        .expect("a bevy entry in the workspace manifest");
    let list = entry
        .split("features = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("a feature list in the bevy entry");
    list.split(',')
        .map(|f| f.trim().trim_matches('"').to_string())
        .filter(|f| !f.is_empty())
        .collect()
}

/// The presets that turn SMAA on although `features` bring no SMAA lookup
/// tables. Bevy 0.20.1 then binds 1 × 1 placeholder tables
/// (`bevy_anti_alias` `smaa/mod.rs`), and SMAA smooths nothing. The tables
/// come with `smaa_luts`, which `3d_api` turns on (D72).
fn smaa_without_tables(features: &[String]) -> Vec<GraphicsQuality> {
    let tables = features.iter().any(|f| f == "smaa_luts" || f == "3d_api");
    GraphicsQuality::ALL
        .into_iter()
        .filter(|q| !tables && settings(*q).smaa)
        .collect()
}

#[test]
fn smaa_presets_need_the_real_lookup_tables() {
    let features = bevy_features(WORKSPACE_TOML);
    assert!(
        features.iter().any(|f| f == "bevy_anti_alias"),
        "{features:?}"
    );
    assert_eq!(smaa_without_tables(&features), Vec::new());
    // The break it catches: the feature list loses `3d_api` (D72).
    let dropped: Vec<String> = features
        .iter()
        .filter(|f| *f != "3d_api" && *f != "smaa_luts")
        .cloned()
        .collect();
    assert_eq!(
        smaa_without_tables(&dropped),
        vec![GraphicsQuality::High, GraphicsQuality::Ultra]
    );
    // `smaa_luts` alone also brings the tables.
    let mut luts = dropped;
    luts.push("smaa_luts".to_string());
    assert_eq!(smaa_without_tables(&luts), Vec::new());
}
