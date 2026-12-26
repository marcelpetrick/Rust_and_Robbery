// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of pickup models and the focus glint.

use super::*;
use crate::graphics::GraphicsQuality;
use crate::interact::pickup_for;
use crate::level::GameLight;
use crate::stealth::LightFieldRes;
use crate::testing::{game_app, run};
use rr_core::inventory::ArrowKind;

#[test]
fn every_pickup_has_a_fitting_prop() {
    let loot = PickupKind::Loot {
        name: "the thing".to_string(),
        value: 5,
    };
    let s = |id: &str| id_seed(id);
    let prop = |kind: &PickupKind, id: &str| pickup_look(kind, id);
    assert_eq!(
        prop(&loot, "silver_goblet"),
        PickupLook::Prop(PropKind::Goblet {
            seed: s("silver_goblet")
        })
    );
    assert_eq!(
        prop(&loot, "lucky_spoon"),
        PickupLook::Prop(PropKind::Spoon {
            seed: s("lucky_spoon")
        })
    );
    assert_eq!(
        prop(&loot, "coin_purse"),
        PickupLook::Prop(PropKind::CoinPurse {
            seed: s("coin_purse")
        })
    );
    assert_eq!(
        prop(&loot, "vase"),
        PickupLook::Prop(PropKind::Jar { seed: s("vase") })
    );
    let food = |f| PickupKind::Food(f);
    assert_eq!(
        prop(&food(FoodKind::Apple), "apple"),
        PickupLook::Prop(PropKind::Apple { seed: s("apple") })
    );
    assert_eq!(
        prop(&food(FoodKind::Cheese), "cheese"),
        PickupLook::Prop(PropKind::Cheese { seed: s("cheese") })
    );
    assert_eq!(
        prop(&food(FoodKind::Bread), "bread"),
        PickupLook::Prop(PropKind::Bread { seed: s("bread") })
    );
    assert_eq!(
        prop(&PickupKind::Bow, "bow"),
        PickupLook::Prop(PropKind::Bow { seed: s("bow") })
    );
    assert_eq!(
        prop(&PickupKind::Quiver, "quiver"),
        PickupLook::Prop(PropKind::Quiver { seed: s("quiver") })
    );
    assert_eq!(
        prop(&PickupKind::Meat, "ham_hock"),
        PickupLook::Prop(PropKind::Meat)
    );
    // A bundle of arrows is built here, not taken from the props.
    let arrows = PickupKind::Arrows {
        kind: ArrowKind::Fire,
        count: 3,
        name: "Signal Arrows".to_string(),
    };
    assert_eq!(
        prop(&arrows, "signal_arrows"),
        PickupLook::Bundle {
            kind: ArrowKind::Fire,
            count: 3,
            seed: s("signal_arrows")
        }
    );
    // Seeds are stable and depend on every character, Unicode included.
    assert_eq!(id_seed(""), 17);
    assert_eq!(id_seed("a"), 17 * 31 + 97);
    assert_ne!(id_seed("löffel 🥄"), id_seed("loffel 🥄"));
}

#[test]
fn models_rest_upright_on_the_placeholder_bottom() {
    let flat = resting_offset(Vec3::new(-1.0, -0.5, -1.0), Vec3::ONE, Quat::IDENTITY);
    assert!((flat + 0.5).abs() < 1e-6);
    // A capsule turned on its side rests on its old X extent.
    let turned = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let side = resting_offset(
        Vec3::new(-0.3, -1.0, -0.1),
        Vec3::new(0.3, 1.0, 0.1),
        turned,
    );
    assert!((side + 0.3).abs() < 1e-5, "{side}");
    let t = upright_under(turned, -0.3);
    // In the world the model stands upright with its base 0.3 m down.
    let world_rot = turned * t.rotation;
    assert!(world_rot.abs_diff_eq(Quat::IDENTITY, 1e-6));
    let world_pos = turned * t.translation;
    assert!(world_pos.abs_diff_eq(Vec3::new(0.0, -0.3, 0.0), 1e-6));
    assert!((glint_height(0.2) - 0.14).abs() < 1e-6);
    assert!((glint_height(0.001) - 0.02).abs() < 1e-6);
    assert!((glint_size(0.0) - 0.035).abs() < 1e-6);
}

#[test]
fn pickups_get_models_and_the_focused_one_glints() {
    let mut app = game_app();
    run(&mut app, 2);
    let world = app.world_mut();
    let pickups: Vec<(Entity, String)> = world
        .query::<(Entity, &Pickup)>()
        .iter(world)
        .map(|(e, p)| (e, p.id.clone()))
        .collect();
    assert_eq!(pickups.len(), 7);
    for (e, id) in &pickups {
        assert!(world.get::<Mesh3d>(*e).is_none(), "{id} placeholder gone");
        let children = world.get::<Children>(*e).unwrap();
        assert_eq!(children.len(), 1, "{id}");
        let holder = children[0];
        assert!(world.get::<Children>(holder).unwrap().len() >= 2, "{id}");
    }
    let glints = world.query::<&Glint>().iter(world).count();
    assert_eq!(glints, 7);
    let goblet = pickups
        .iter()
        .find(|(_, id)| id == "silver_goblet")
        .unwrap()
        .0;
    // Nothing in focus: every glint is hidden.
    app.world_mut().resource_mut::<Focus>().entity = Some(goblet);
    // The focus system may reset focus during the update; check the glint
    // system directly against a fixed focus.
    let mut q = app
        .world_mut()
        .query::<(&Glint, &mut Visibility, &mut Transform)>();
    for (_, mut vis, _) in q.iter_mut(app.world_mut()) {
        *vis = Visibility::Hidden;
    }
    let mut schedule = Schedule::default();
    schedule.add_systems(show_glint);
    schedule.run(app.world_mut());
    let world = app.world_mut();
    for (glint, vis, t) in world
        .query::<(&Glint, &Visibility, &Transform)>()
        .iter(world)
    {
        if glint.pickup == goblet {
            assert_eq!(*vis, Visibility::Inherited);
            assert!(t.scale.x > 0.02);
            assert!(t.translation.y > 0.05, "above the goblet");
        } else {
            assert_eq!(*vis, Visibility::Hidden);
        }
    }
}

#[test]
fn a_pickup_without_placeholder_still_gets_its_model() {
    let mut app = game_app();
    let e = app
        .world_mut()
        .spawn((
            Pickup {
                id: "bread".to_string(),
                kind: PickupKind::Food(FoodKind::Bread),
            },
            Transform::from_xyz(1.0, 0.0, 1.0),
        ))
        .id();
    run(&mut app, 1);
    let holder = app.world().get::<Children>(e).unwrap()[0];
    let t = app.world().get::<Transform>(holder).unwrap();
    assert_eq!(*t, Transform::IDENTITY);
}

#[test]
fn without_palette_pickups_keep_their_placeholder() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app);
    app.init_resource::<ModelLibrary>()
        .add_systems(Update, (dress_pickups, show_glint, show_sparkles));
    let e = app
        .world_mut()
        .spawn((
            Pickup {
                id: "apple".to_string(),
                kind: PickupKind::Food(FoodKind::Apple),
            },
            Transform::default(),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Children>(e).is_none());
}

#[test]
fn glints_breathe_and_valuables_twinkle_now_and_then() {
    let loot = |value| PickupKind::Loot {
        name: "Silberbecher 🏆".to_string(),
        value,
    };
    assert!(sparkles(&loot(SPARKLE_MIN_VALUE)));
    assert!(sparkles(&loot(120)));
    assert!(!sparkles(&loot(SPARKLE_MIN_VALUE - 1)));
    assert!(!sparkles(&PickupKind::Food(FoodKind::Bread)));
    assert!((glint_pulse(0.0) - 0.75).abs() < 1e-6);
    for i in 0..100 {
        let s = glint_pulse(i as f32 * 0.07);
        assert!((0.5..=1.0).contains(&s), "{s}");
    }
    let full = glint_emissive(1.0);
    assert!((full.red - 2.2).abs() < 1e-6 && (full.green - 1.8).abs() < 1e-6);
    assert!((full.blue - 1.1).abs() < 1e-6);
    assert!(glint_emissive(0.5).red < full.red);
    // A twinkle peaks briefly and is nothing most of the time.
    let peak = std::f32::consts::FRAC_PI_2 / 1.3;
    assert!((sparkle_size(peak, 0.0) - 0.03).abs() < 1e-6);
    assert!(sparkle_size(peak, std::f32::consts::PI).abs() < 1e-9);
    let lit = (0..1000)
        .filter(|i| sparkle_size(*i as f32 * 0.01, 0.4) > 0.003)
        .count();
    assert!(lit > 0 && lit < 300, "{lit}");
    assert!(sparkle_visible(SPARKLE_LIGHT, false));
    assert!(!sparkle_visible(SPARKLE_LIGHT - 0.01, false));
    assert!(!sparkle_visible(0.9, true), "the glint takes over");
}

fn sparkle_of(app: &mut App, pickup: Entity) -> Visibility {
    let world = app.world_mut();
    world
        .query::<(&Sparkle, &Visibility)>()
        .iter(world)
        .find(|(s, _)| s.pickup == pickup)
        .map(|(_, v)| *v)
        .unwrap()
}

#[test]
fn valuables_twinkle_only_in_the_light() {
    let mut app = game_app();
    run(&mut app, 2);
    let world = app.world_mut();
    let mut twinkling: Vec<String> = world
        .query::<&Sparkle>()
        .iter(world)
        .map(|s| world.get::<Pickup>(s.pickup).unwrap().id.clone())
        .collect();
    twinkling.sort();
    assert_eq!(twinkling, vec!["coin_purse", "silver_goblet"]);
    let goblet = world
        .query::<(Entity, &Pickup)>()
        .iter(world)
        .find(|(_, p)| p.id == "silver_goblet")
        .unwrap()
        .0;
    let at = world.get::<Transform>(goblet).unwrap().translation;
    // Every light out: the goblet stays dark.
    for mut light in world
        .query::<&mut crate::level::GameLight>()
        .iter_mut(world)
    {
        light.lit = false;
    }
    run(&mut app, 3);
    assert_eq!(sparkle_of(&mut app, goblet), Visibility::Hidden);
    // A lantern beside it: now it twinkles.
    app.world_mut().spawn((
        Transform::from_translation(at + Vec3::new(0.0, 0.6, 0.4)),
        crate::level::GameLight {
            id: 99,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 6.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    run(&mut app, 3);
    assert_eq!(sparkle_of(&mut app, goblet), Visibility::Inherited);
}

#[test]
fn the_shared_glint_light_changes_only_while_a_glint_shows() {
    let mut app = game_app();
    run(&mut app, 2);
    let world = app.world_mut();
    let goblet = world
        .query::<(Entity, &Pickup)>()
        .iter(world)
        .find(|(_, p)| p.id == "silver_goblet")
        .unwrap()
        .0;
    let look = app.world().resource::<GlintLook>().0.clone();
    let emissive = |app: &App| {
        app.world()
            .resource::<Assets<StandardMaterial>>()
            .get(&look)
            .unwrap()
            .emissive
    };
    let sentinel = LinearRgba::rgb(0.1, 0.2, 0.3);
    app.world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .get_mut(&look)
        .unwrap()
        .emissive = sentinel;
    let mut schedule = Schedule::default();
    schedule.add_systems(show_glint);
    // Nothing in focus: the material all glints share is left alone.
    app.world_mut().resource_mut::<Focus>().entity = None;
    schedule.run(app.world_mut());
    assert_eq!(emissive(&app), sentinel);
    // A pickup in focus: its glint shows and the light breathes over time.
    app.world_mut().resource_mut::<Focus>().entity = Some(goblet);
    schedule.run(app.world_mut());
    let first = emissive(&app);
    assert_ne!(first, sentinel);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(300));
    schedule.run(app.world_mut());
    assert_ne!(emissive(&app), first);
}

#[test]
fn a_glint_shows_even_when_its_shared_light_is_gone() {
    let mut app = game_app();
    run(&mut app, 2);
    let world = app.world_mut();
    let goblet = world
        .query::<(Entity, &Pickup)>()
        .iter(world)
        .find(|(_, p)| p.id == "silver_goblet")
        .unwrap()
        .0;
    let look = app.world().resource::<GlintLook>().0.clone();
    app.world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .remove(&look);
    app.world_mut().resource_mut::<Focus>().entity = Some(goblet);
    let mut schedule = Schedule::default();
    schedule.add_systems(show_glint);
    schedule.run(app.world_mut());
    let world = app.world_mut();
    let (vis, t) = world
        .query::<(&Glint, &Visibility, &Transform)>()
        .iter(world)
        .find(|(g, ..)| g.pickup == goblet)
        .map(|(_, v, t)| (*v, *t))
        .unwrap();
    assert_eq!(vis, Visibility::Inherited);
    let now = app.world().resource::<Time>().elapsed_secs();
    assert_eq!(t.scale, Vec3::splat(glint_size(now)));
    assert!(
        app.world()
            .resource::<Assets<StandardMaterial>>()
            .get(&look)
            .is_none()
    );
}

#[test]
fn a_bundle_of_fire_arrows_has_pitch_wraps_and_a_smouldering_slow_match() {
    let fire = arrow_bundle(4, true, 7);
    let plain = arrow_bundle(4, false, 7);
    for (m, what) in [(&fire, "fire"), (&plain, "plain")] {
        for mat in [Mat::Oak, Mat::Iron, Mat::Linen, Mat::Cord] {
            assert!(m.uses(mat), "{what}: {mat:?}");
        }
        let (lo, hi) = m.bounds();
        assert!(lo.y >= -1e-4, "{what} rests on the floor: {lo}");
        assert!(hi.y < 0.03, "{what} lies flat: {hi}");
        let length = hi.x - lo.x;
        assert!(
            (length - BUNDLE_ARROW_LENGTH).abs() < 0.01,
            "{what}: {length} m long"
        );
    }
    // Only fire arrows carry the pitch wraps and the slow match.
    assert!(fire.uses(Mat::LeatherDark) && fire.uses(Mat::Ember));
    assert!(!plain.uses(Mat::LeatherDark) && !plain.uses(Mat::Ember));
    // The match smoulders where its light hangs.
    let ember = &fire
        .pieces
        .iter()
        .find(|(m, _)| *m == Mat::Ember)
        .unwrap()
        .1;
    let ember = Model {
        pieces: vec![(Mat::Ember, ember.clone())],
    };
    let (lo, hi) = ember.bounds();
    assert!(
        ((lo + hi) * 0.5).abs_diff_eq(MATCH_EMBER, 1e-3),
        "{lo} {hi}"
    );
    assert!(lo.y >= -1e-4);
    // A small thing: a few hundred triangles (WISH-047 budgets props).
    assert!(fire.triangles() < 1500, "{}", fire.triangles());
    assert!(plain.triangles() < fire.triangles());
    // More arrows make a wider bundle; the same seed the same bundle.
    let width = |m: &Model| m.bounds().1.z - m.bounds().0.z;
    assert!(width(&arrow_bundle(3, false, 7)) < width(&plain));
    assert_eq!(arrow_bundle(4, true, 7), fire);
    assert_ne!(arrow_bundle(4, true, 8), fire);
}

#[test]
fn the_slow_match_light_is_drawn_on_every_preset_but_low() {
    assert!(match_light_on(None), "the default preset is high");
    for q in [
        GraphicsQuality::Medium,
        GraphicsQuality::High,
        GraphicsQuality::Ultra,
    ] {
        assert!(match_light_on(Some(q)), "{q:?}");
    }
    assert!(!match_light_on(Some(GraphicsQuality::Low)));
    for i in 0..200 {
        let lm = match_lumens(i as f32 * 0.05, 3);
        assert!(
            (0.84 * MATCH_LUMENS..=1.06 * MATCH_LUMENS).contains(&lm),
            "{lm}"
        );
    }
    assert!((MATCH_LUMENS - 25.0).abs() < f32::EPSILON);
    assert!((MATCH_RANGE - 1.2).abs() < f32::EPSILON);
}

#[test]
fn the_halo_grows_on_the_low_preset_where_no_light_is_drawn() {
    for q in [
        None,
        Some(GraphicsQuality::Medium),
        Some(GraphicsQuality::High),
        Some(GraphicsQuality::Ultra),
    ] {
        assert_eq!(match_halo(q), MATCH_HALO, "{q:?}");
    }
    assert_eq!(match_halo(Some(GraphicsQuality::Low)), MATCH_HALO_LOW);
    // About 4 cm wide on low and still squat; 2 cm on the others.
    assert_eq!(MATCH_HALO_LOW, Vec3::new(0.04, 0.03, 0.04));
    assert_eq!(MATCH_HALO, Vec3::new(0.02, 0.025, 0.02));
}

/// Scale and visibility of the one slow match's halo in the level.
fn match_halo_of(app: &mut App) -> (Vec3, Visibility) {
    let world = app.world_mut();
    world
        .query_filtered::<(&Transform, &Visibility), With<MatchHalo>>()
        .single(world)
        .map(|(t, v)| (t.scale, *v))
        .unwrap()
}

/// The drawn light of the one slow match in the level.
fn match_light(app: &mut App) -> (PointLight, Visibility) {
    let world = app.world_mut();
    world
        .query::<(&MatchLight, &PointLight, &Visibility)>()
        .single(world)
        .map(|(_, l, v)| (*l, *v))
        .unwrap()
}

#[test]
fn a_fire_arrow_bundle_glows_but_lights_nothing_for_the_rules() {
    let mut app = game_app();
    run(&mut app, 2);
    let at = Vec3::new(-6.0, 0.0, 14.0);
    let lamps = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&GameLight>().iter(world).count()
    };
    let before = lamps(&mut app);
    let field = app.world().resource::<LightFieldRes>().0.clone();
    let bundle = app
        .world_mut()
        .spawn((
            Pickup {
                id: "signal_arrows".to_string(),
                kind: pickup_for("signal_arrows").unwrap(),
            },
            Transform::from_translation(at),
        ))
        .id();
    run(&mut app, 3);
    // A model with its glowing end, a glint for the focus, no twinkle:
    // arrows are no valuables.
    let holder = app.world().get::<Children>(bundle).unwrap()[0];
    // Six meshes (oak, iron, linen, cord, pitch, ember), the halo, the
    // light and the glint.
    assert_eq!(app.world().get::<Children>(holder).unwrap().len(), 9);
    assert_eq!(match_halo_of(&mut app), (MATCH_HALO, Visibility::Inherited));
    let world = app.world_mut();
    assert!(
        world
            .query::<&Glint>()
            .iter(world)
            .any(|g| g.pickup == bundle)
    );
    assert!(
        !world
            .query::<&Sparkle>()
            .iter(world)
            .any(|s| s.pickup == bundle)
    );
    // Its drawn light: warm, small, without a shadow map.
    let (light, vis) = match_light(&mut app);
    assert_eq!(vis, Visibility::Inherited);
    assert!(!light.shadow_maps_enabled);
    assert!((light.range - MATCH_RANGE).abs() < f32::EPSILON);
    assert!(light.intensity >= 0.84 * MATCH_LUMENS && light.intensity <= 1.06 * MATCH_LUMENS);
    assert_eq!(light.color, MATCH_COLOR);
    // No lamp for the rules: the light field and the gem are unchanged.
    assert_eq!(lamps(&mut app), before);
    let now = &app.world().resource::<LightFieldRes>().0;
    assert_eq!(now.sources.len(), field.sources.len());
    let occ = rr_core::light::NoOcclusion;
    let p = crate::bridge::v3(at + Vec3::Y * 0.1);
    assert!((now.illumination_dyn(p, &occ) - field.illumination_dyn(p, &occ)).abs() < 1e-6);
    // The low preset keeps the glowing end and puts out the light, also
    // when the preset changes during play.
    // The halo stays and grows, so the ember still shows from afar.
    app.insert_resource(GraphicsQuality::Low);
    run(&mut app, 1);
    assert_eq!(match_light(&mut app).1, Visibility::Hidden);
    assert_eq!(
        match_halo_of(&mut app),
        (MATCH_HALO_LOW, Visibility::Inherited)
    );
    app.insert_resource(GraphicsQuality::High);
    run(&mut app, 1);
    assert_eq!(match_light(&mut app).1, Visibility::Inherited);
    assert_eq!(match_halo_of(&mut app), (MATCH_HALO, Visibility::Inherited));
}

#[test]
fn a_bundle_of_other_arrows_has_no_slow_match_and_no_light() {
    let mut app = game_app();
    run(&mut app, 2);
    let bundle = app
        .world_mut()
        .spawn((
            Pickup {
                id: "spare_arrows".to_string(),
                kind: PickupKind::Arrows {
                    kind: ArrowKind::Broadhead,
                    count: 3,
                    name: "Spare Arrows".to_string(),
                },
            },
            Transform::from_xyz(-6.0, 0.0, 14.0),
        ))
        .id();
    run(&mut app, 2);
    let holder = app.world().get::<Children>(bundle).unwrap()[0];
    let parts = app.world().get::<Children>(holder).unwrap().len();
    // One mesh for each of oak, iron, linen and cord, and the glint.
    assert_eq!(parts, 5);
    let world = app.world_mut();
    assert_eq!(world.query::<&MatchLight>().iter(world).count(), 0);
    assert_eq!(
        world
            .query::<&PointLight>()
            .iter(world)
            .filter(|l| l.color == MATCH_COLOR)
            .count(),
        0
    );
}
