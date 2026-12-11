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
        .add_systems(Update, (dress_pickups, show_glint));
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
