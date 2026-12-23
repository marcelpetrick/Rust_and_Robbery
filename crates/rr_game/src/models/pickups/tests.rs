// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of pickup models and the focus glint.

use super::*;
use crate::testing::{game_app, run};

#[test]
fn every_pickup_has_a_fitting_prop() {
    let loot = PickupKind::Loot {
        name: "the thing".to_string(),
        value: 5,
    };
    let s = |id: &str| id_seed(id);
    assert_eq!(
        pickup_prop(&loot, "silver_goblet"),
        PropKind::Goblet {
            seed: s("silver_goblet")
        }
    );
    assert_eq!(
        pickup_prop(&loot, "lucky_spoon"),
        PropKind::Spoon {
            seed: s("lucky_spoon")
        }
    );
    assert_eq!(
        pickup_prop(&loot, "coin_purse"),
        PropKind::CoinPurse {
            seed: s("coin_purse")
        }
    );
    assert_eq!(
        pickup_prop(&loot, "vase"),
        PropKind::Jar { seed: s("vase") }
    );
    let food = |f| PickupKind::Food(f);
    assert_eq!(
        pickup_prop(&food(FoodKind::Apple), "apple"),
        PropKind::Apple { seed: s("apple") }
    );
    assert_eq!(
        pickup_prop(&food(FoodKind::Cheese), "cheese"),
        PropKind::Cheese { seed: s("cheese") }
    );
    assert_eq!(
        pickup_prop(&food(FoodKind::Bread), "bread"),
        PropKind::Bread { seed: s("bread") }
    );
    assert_eq!(
        pickup_prop(&PickupKind::Bow, "bow"),
        PropKind::Bow { seed: s("bow") }
    );
    assert_eq!(
        pickup_prop(&PickupKind::Quiver, "quiver"),
        PropKind::Quiver { seed: s("quiver") }
    );
    assert_eq!(pickup_prop(&PickupKind::Meat, "ham_hock"), PropKind::Meat);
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
