// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::collision::{CollisionWorld, SKIN};
use crate::guards::GuardBrain;
use crate::level::StaticWorld;
use crate::level::blueprint::practice_yard;
use crate::player::motor::{MoveParams, Stance};
use crate::stealth::PlayerExposure;
use crate::testing::{command, game_app, place, run};
use crate::text::tests::assert_font_safe;
use rr_core::health::DamageCause;

#[test]
fn spots_map_to_pickups_and_objectives() {
    let layout = practice_yard().layout;
    for (id, _) in &layout.spots {
        let kind = pickup_for(id).expect(id);
        assert_font_safe(&kind.label());
    }
    assert_eq!(pickup_for("nothing"), None);
    assert_eq!(
        pickup_for("lucky_spoon").unwrap().label(),
        "Take Benedikt's lucky spoon - 5 crowns"
    );
    // Keys and letters are worth nothing, so no value is shown.
    assert_eq!(
        pickup_for("strongbox_key").unwrap().label(),
        "Take Strongbox Key"
    );
    assert_eq!(objective_for("lucky_spoon"), Some("spoon"));
    assert_eq!(objective_for("silver_goblet"), Some("goblet"));
    assert_eq!(objective_for("coin_purse"), Some("purse"));
    assert_eq!(objective_for("bread"), None);
    assert_eq!(PickupKind::Food(FoodKind::Cheese).label(), "Take the food");
    let m = tutorial_mission();
    assert_eq!(m.objectives.len(), 4);
    assert_eq!(m.objectives.iter().filter(|o| o.optional).count(), 2);
    for o in &m.objectives {
        assert_font_safe(&o.text);
    }
}

#[test]
fn taking_fills_the_inventory() {
    let mut inv = Inventory::new();
    assert_eq!(
        take(&mut inv, &PickupKind::Quiver).unwrap(),
        "Took 10 arrows"
    );
    assert_eq!(inv.arrows[ArrowKind::Broadhead.index()], 4);
    assert_eq!(inv.arrows[ArrowKind::Water.index()], 3);
    assert_eq!(inv.arrows[ArrowKind::Blunt.index()], 3);
    assert_eq!(take(&mut inv, &PickupKind::Bow).unwrap(), "Took the bow");
    assert!(inv.bow);
    assert_eq!(
        take(&mut inv, &PickupKind::Bow),
        Err("No: you already have one".to_string())
    );
    assert_eq!(
        take(&mut inv, &PickupKind::Food(FoodKind::Apple)).unwrap(),
        "Food for later"
    );
    inv.food[FoodKind::Apple.index()] = 5;
    assert_eq!(
        take(&mut inv, &PickupKind::Food(FoodKind::Apple)),
        Err("No room: you cannot carry more than 5".to_string())
    );
    // One free place in the quiver is enough to take it.
    inv.arrows = [20, 19, 20, 20, 20];
    assert_eq!(take(&mut inv, &PickupKind::Quiver).unwrap(), "Took 1 arrow");
    assert_eq!(
        take(&mut inv, &PickupKind::Quiver),
        Err("No room: your quiver is full".to_string())
    );
    let spoon = pickup_for("lucky_spoon").unwrap();
    assert_eq!(
        take(&mut inv, &spoon).unwrap(),
        "Took Benedikt's lucky spoon (5 crowns)"
    );
    assert_eq!(inv.loot_total(), 5);
}

#[test]
fn meat_for_the_dogs_is_taken_as_meat_up_to_a_full_satchel() {
    for id in ["ham_hock", "salt_beef"] {
        assert_eq!(pickup_for(id), Some(PickupKind::Meat), "{id}");
    }
    assert_eq!(PickupKind::Meat.label(), "Take the meat");
    let mut inv = Inventory::new();
    for n in 1..=rr_core::inventory::MEAT_STACK_LIMIT {
        assert_eq!(take(&mut inv, &PickupKind::Meat).unwrap(), MEAT_TAKEN);
        assert_eq!(inv.meat, n);
    }
    assert_eq!(
        take(&mut inv, &PickupKind::Meat),
        Err("No room: you cannot carry more than 3".to_string())
    );
    assert_eq!(inv.meat, 3);
}

#[test]
fn the_warehouse_bundles_are_fire_arrows_for_the_quiver() {
    let signal = pickup_for("signal_arrows").unwrap();
    assert_eq!(
        signal,
        PickupKind::Arrows {
            kind: ArrowKind::Fire,
            count: 3,
            name: "Signal Arrows".to_string(),
        }
    );
    assert_eq!(signal.label(), "Take Signal Arrows - 3 arrows");
    let lookout = pickup_for("lookouts_arrows").unwrap();
    assert_eq!(lookout.label(), "Take Matthias's Fire Arrows - 4 arrows");
    let one = PickupKind::Arrows {
        kind: ArrowKind::Water,
        count: 1,
        name: "Ein Pfeil 🏹".to_string(),
    };
    assert_eq!(one.label(), "Take Ein Pfeil 🏹 - 1 arrow");
    for kind in [signal, lookout] {
        assert_font_safe(&kind.label());
        assert_font_safe(&take(&mut Inventory::new(), &kind).unwrap());
    }
}

#[test]
fn a_picked_up_fire_arrow_bundle_adds_its_arrows_up_to_20() {
    let bundle = pickup_for("lookouts_arrows").unwrap();
    let fire = ArrowKind::Fire.index();
    let mut inv = Inventory::new();
    assert_eq!(
        take(&mut inv, &bundle).unwrap(),
        format!("Took 4 fire arrows. {FIRE_ARROW_HINT}")
    );
    assert_eq!(inv.arrows, [0, 0, 4, 0, 0]);
    assert_eq!(inv.loot, Vec::new(), "arrows are no loot");
    // Near a full quiver only what fits goes in.
    inv.arrows[fire] = 18;
    assert_eq!(
        take(&mut inv, &bundle).unwrap(),
        format!("Took 2 of 4 fire arrows; the quiver is full. {FIRE_ARROW_HINT}")
    );
    assert_eq!(inv.arrows[fire], rr_core::inventory::ARROW_STACK_LIMIT);
    assert_eq!(inv.arrows[fire], 20);
    // A full quiver refuses the bundle, and nothing changes.
    let before = inv.clone();
    assert_eq!(
        take(&mut inv, &bundle),
        Err("No room: you carry 20 fire arrows already".to_string())
    );
    assert_eq!(inv, before);
    // Other kinds get no word about fire.
    let water = PickupKind::Arrows {
        kind: ArrowKind::Water,
        count: 1,
        name: "a water arrow".to_string(),
    };
    assert_eq!(take(&mut inv, &water).unwrap(), "Took 1 water arrow");
    assert_eq!(arrow_hint(ArrowKind::Water), None);
    assert_eq!(arrow_hint(ArrowKind::Fire), Some(FIRE_ARROW_HINT));
}

#[test]
fn the_fire_arrows_lie_on_the_quay_and_the_roof_without_a_plinth() {
    // A mission item that floats gets a small shelf or plinth, which would
    // change the colliders and the walk grid: these rest on wide floors.
    let mut app = game_app();
    crate::flow::start_mission(app.world_mut(), MissionId::Warehouse);
    run(&mut app, 2);
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    let layout = rr_core::campaign::layout(MissionId::Warehouse).unwrap();
    for id in ["signal_arrows", "lookouts_arrows"] {
        let p = crate::bridge::vec3(layout.item(id).unwrap().pos);
        let under: Vec<&Aabb> = boxes
            .iter()
            .filter(|b| (b.max.y - p.y).abs() < 0.02 && b.contains_xz(p))
            .collect();
        assert!(!under.is_empty(), "{id} rests on something");
        // A plinth is 0.4 m square and a shelf at most 0.95 m deep; the
        // roof around the skylight is cut into strips 3 m wide and more.
        for b in under {
            let size = b.max - b.min;
            assert!(size.x >= 3.0 && size.z >= 3.0, "{id} rests on {b:?}");
        }
    }
}

#[test]
fn taking_the_strongbox_key_puts_it_in_the_inventory() {
    let id = KeyId("strongbox_key".to_string());
    let key = pickup_for("strongbox_key").unwrap();
    let mut inv = Inventory::new();
    assert!(!inv.has_key(&id));
    assert_eq!(take(&mut inv, &key), Ok("Took Strongbox Key".to_string()));
    assert!(inv.has_key(&id));
    assert_eq!(inv.keys, vec![id.clone()]);
    assert_eq!(inv.loot, Vec::new(), "a key is no loot");
    // A key is carried once, however often it is taken.
    assert!(take(&mut inv, &key).is_ok());
    assert_eq!(inv.keys, vec![id]);
}

#[test]
fn rays_hit_spheres_in_front_only() {
    let d = ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(0.0, 0.0, -2.0), 0.5).unwrap();
    assert!((d - 1.5).abs() < 1e-6);
    assert_eq!(
        ray_sphere(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, -2.0), 0.5),
        None
    );
    assert_eq!(
        ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(2.0, 0.0, -2.0), 0.5),
        None
    );
    assert_eq!(
        ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::ZERO, 0.5),
        Some(0.0)
    );
    let e = Entity::from_raw_u32(1).unwrap();
    let f = Entity::from_raw_u32(2).unwrap();
    let list = [
        Candidate {
            entity: e,
            center: Vec3::new(0.0, 0.0, -2.0),
            radius: 0.3,
            own: None,
        },
        Candidate {
            entity: f,
            center: Vec3::new(0.0, 0.0, -1.0),
            radius: 0.3,
            own: None,
        },
        Candidate {
            entity: f,
            center: Vec3::new(0.0, 0.0, -9.0),
            radius: 0.3,
            own: None,
        },
    ];
    assert_eq!(pick_focus(Vec3::ZERO, Vec3::NEG_Z, &list, &[]), Some(1));
    assert_eq!(
        pick_focus(Vec3::ZERO, Vec3::NEG_Z, &list[2..], &[]),
        None,
        "out of reach"
    );
    assert!(view_forward(0.0, 0.0).abs_diff_eq(Vec3::NEG_Z, 1e-6));
    assert!(view_forward(std::f32::consts::FRAC_PI_2, 0.0).abs_diff_eq(Vec3::NEG_X, 1e-6));
}

#[test]
fn overlap_checks_the_player_box() {
    let b = Aabb {
        min: Vec3::new(0.0, 0.0, 0.0),
        max: Vec3::new(1.0, 2.0, 1.0),
    };
    assert!(player_overlaps(Vec3::new(0.5, 0.0, 0.5), &b));
    assert!(player_overlaps(Vec3::new(1.2, 0.0, 0.5), &b));
    assert!(!player_overlaps(Vec3::new(1.4, 0.0, 0.5), &b));
    assert!(!player_overlaps(Vec3::new(0.5, 2.1, 0.5), &b));
    assert!(!player_overlaps(Vec3::new(0.5, 0.0, -0.4), &b));
    // Clear on the other three sides: west of it, a floor below it (a
    // door upstairs) and south of it.
    assert!(!player_overlaps(Vec3::new(-0.4, 0.0, 0.5), &b));
    assert!(!player_overlaps(Vec3::new(0.5, -1.8, 0.5), &b));
    assert!(!player_overlaps(Vec3::new(0.5, 0.0, 1.4), &b));
}

fn spot(app: &App, id: &str) -> Vec3 {
    app.world().resource::<LevelLayout>().spot(id).unwrap()
}

#[test]
fn picking_up_the_spoon_completes_its_objective() {
    let mut app = game_app();
    let at = spot(&app, "lucky_spoon");
    place(&mut app, at + Vec3::new(0.0, -0.7, 1.4), at);
    run(&mut app, 2);
    let f = app.world().resource::<Focus>().clone();
    assert_eq!(
        f.label.as_deref(),
        Some("Take Benedikt's lucky spoon - 5 crowns")
    );
    let bindings = app.world().resource::<InputBindings>().clone();
    assert_eq!(
        prompt_text(&f, &bindings).as_deref(),
        Some("F: Take Benedikt's lucky spoon - 5 crowns")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    let mission = app.world().resource::<Mission>().0.clone();
    assert!(mission.objective("spoon").unwrap().done);
    assert_eq!(mission.loot_collected, 5);
    assert!(
        app.world()
            .resource::<YardState>()
            .collected
            .contains("lucky_spoon")
    );
    let left = app
        .world_mut()
        .query::<&Pickup>()
        .iter(app.world())
        .filter(|p| p.id == "lucky_spoon")
        .count();
    assert_eq!(left, 0);
    assert_eq!(app.world().resource::<Focus>().label, None);
    assert_eq!(prompt_text(&Focus::default(), &bindings), None);
}

#[test]
fn a_leaning_player_reaches_from_the_leaned_eye() {
    let mut app = game_app();
    let at = spot(&app, "lucky_spoon");
    place(&mut app, at + Vec3::new(0.0, -0.7, 2.2), at);
    let lean = crate::testing::lean_right(&mut app);
    // The spoon lies on the leaned view ray, 0.35 m beside the upright one.
    let spoon = lean.eye + lean.forward * 1.5;
    let sphere = [Candidate {
        entity: Entity::PLACEHOLDER,
        center: spoon,
        radius: 0.3,
        own: None,
    }];
    assert_eq!(pick_focus(lean.eye, lean.forward, &sphere, &[]), Some(0));
    assert_eq!(pick_focus(lean.upright, lean.forward, &sphere, &[]), None);
    let (e, mut t) = app
        .world_mut()
        .query::<(Entity, &mut Transform, &Pickup)>()
        .iter_mut(app.world_mut())
        .find(|(_, _, p)| p.id == "lucky_spoon")
        .map(|(e, t, _)| (e, t))
        .unwrap();
    t.translation = spoon;
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Focus>().entity, Some(e));
}

#[test]
fn pinching_a_candle_puts_it_out_and_lowers_visibility() {
    let mut app = game_app();
    // The practice candle on the rampart.
    let candle = Vec3::new(19.2, 4.5, -6.0);
    place(&mut app, Vec3::new(18.4, 4.0, -5.6), candle);
    run(&mut app, 3);
    let before = *app.world().resource::<PlayerExposure>();
    assert_eq!(
        app.world().resource::<Focus>().label.as_deref(),
        Some("Pinch out the candle")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    let after = *app.world().resource::<PlayerExposure>();
    assert!(app.world().resource::<YardState>().doused_by_player);
    assert!(
        after.illumination < before.illumination - 0.1,
        "{before:?} -> {after:?}"
    );
    assert!(after.visibility < before.visibility);
    let lit = app
        .world_mut()
        .query::<(&Transform, &GameLight)>()
        .iter(app.world())
        .filter(|(t, _)| t.translation.distance(candle) < 0.3)
        .map(|(_, l)| l.lit)
        .collect::<Vec<_>>();
    assert_eq!(lit, vec![false]);
}

#[test]
fn the_shed_door_opens_and_its_collider_moves() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    // Inside the shed, facing the door.
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    let world = app.world().resource::<StaticWorld>().clone();
    let closed = door.bounds(0.0);
    assert!(world.collision.boxes.contains(&closed));
    assert_eq!(
        app.world().resource::<Focus>().label.as_deref(),
        Some("Open the door")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 60);
    let world = app.world().resource::<StaticWorld>().clone();
    assert!(!world.collision.boxes.contains(&closed));
    let open = door.bounds(1.0);
    assert!(
        world
            .collision
            .boxes
            .iter()
            .any(|b| b.min.abs_diff_eq(open.min, 1e-4) && b.max.abs_diff_eq(open.max, 1e-4))
    );
    let leaf = app
        .world_mut()
        .query::<(&DoorLeaf, &Transform)>()
        .single(app.world())
        .unwrap()
        .1
        .rotation;
    assert!(leaf.abs_diff_eq(door.rotation(1.0), 1e-4));
    // The player now walks out through the doorway.
    let nav = app
        .world()
        .resource::<crate::guards::Nav>()
        .ground()
        .clone();
    assert!(
        nav.find_path(Vec3::new(-16.4, 0.0, -10.4), Vec3::new(-16.4, 0.0, -7.5))
            .is_some()
    );
}

#[test]
fn opening_one_door_leaves_the_other_leaves_alone() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    // A second door's leaf somewhere else in the level.
    let still = Transform::from_xyz(3.0, 0.0, 4.0).with_rotation(Quat::from_rotation_y(0.3));
    let other = app
        .world_mut()
        .spawn((DoorLeaf("other_door".to_string()), still))
        .id();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 60);
    let world = app.world_mut();
    let leaves: Vec<(String, Transform)> = world
        .query::<(&DoorLeaf, &Transform)>()
        .iter(world)
        .map(|(l, t)| (l.0.clone(), *t))
        .collect();
    let shed = leaves.iter().find(|(id, _)| *id == door.id).unwrap().1;
    assert!(shed.rotation.abs_diff_eq(door.rotation(1.0), 1e-4));
    assert_eq!(*app.world().get::<Transform>(other).unwrap(), still);
}

#[test]
fn pressing_use_on_nothing_does_nothing() {
    let mut app = listening_app();
    let spawn = app.world().resource::<LevelLayout>().spawn;
    // At the start, looking straight up.
    place(&mut app, spawn, spawn + Vec3::new(0.0, 50.0, 0.1));
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Focus>(), Focus::default());
    let inventory = app.world().resource::<PlayerInventory>().clone();
    let collected = app.world().resource::<YardState>().collected.clone();
    app.world_mut().resource_mut::<Notices>().0.clear();
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Notices>().0, Vec::<String>::new());
    assert_eq!(app.world().resource::<Heard>().0, Vec::<SoundId>::new());
    assert_eq!(*app.world().resource::<PlayerInventory>(), inventory);
    assert_eq!(app.world().resource::<YardState>().collected, collected);
    let world = app.world_mut();
    assert_eq!(world.query::<&Carried>().iter(world).count(), 0);
    assert!(world.query::<&Door>().iter(world).all(|d| !d.open));
}

/// World bounds of every mesh hung from the yard door's leaf.
fn leaf_model_bounds(app: &mut App) -> Aabb {
    let world = app.world_mut();
    let (root, at) = world
        .query::<(Entity, &Transform, &DoorLeaf)>()
        .single(world)
        .map(|(e, t, _)| (e, t.to_matrix()))
        .unwrap();
    let parts: Vec<(Handle<Mesh>, Mat4)> = world
        .query::<(&ChildOf, &Mesh3d, &Transform)>()
        .iter(world)
        .filter(|(c, _, _)| c.parent() == root)
        .map(|(_, m, t)| (m.0.clone(), at * t.to_matrix()))
        .collect();
    assert_ne!(parts.len(), 0);
    let meshes = world.resource::<Assets<Mesh>>();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for (handle, m) in parts {
        let mesh = meshes.get(&handle).unwrap();
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .unwrap();
        for p in positions {
            let w = m.transform_point3(Vec3::from_array(*p));
            (lo, hi) = (lo.min(w), hi.max(w));
        }
    }
    Aabb { min: lo, max: hi }
}

/// The model fills `want`: inside it, and reaching each face to within
/// 2 cm (plank ends are a little uneven at the foot).
fn fills(got: &Aabb, want: &Aabb) {
    let e = Vec3::splat(2e-3);
    assert!(
        got.min.cmpge(want.min - e).all() && got.max.cmple(want.max + e).all(),
        "{got:?} {want:?}"
    );
    assert!(
        got.min.abs_diff_eq(want.min, 0.02) && got.max.abs_diff_eq(want.max, 0.02),
        "{got:?} {want:?}"
    );
}

#[test]
fn the_yard_door_model_fills_its_leaf_closed_and_open() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    fills(&leaf_model_bounds(&mut app), &door.bounds(0.0));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 60);
    fills(&leaf_model_bounds(&mut app), &door.bounds(1.0));
}

#[test]
fn the_door_will_not_close_on_the_player() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 60);
    // Stand in the doorway, look at the open leaf and try to close it.
    place(&mut app, Vec3::new(-16.4, 0.0, -9.1), door.center(1.0));
    run(&mut app, 2);
    assert_eq!(
        app.world().resource::<Focus>().label.as_deref(),
        Some("Close the door")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    let d = app
        .world_mut()
        .query::<&Door>()
        .single(app.world())
        .unwrap()
        .clone();
    assert!(d.open);
}

#[test]
fn an_unconscious_guard_can_be_carried_and_dropped() {
    let mut app = game_app();
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    let at = app.world().get::<Transform>(g).unwrap().translation;
    place(&mut app, at + Vec3::new(0.0, 0.0, 1.4), at);
    run(&mut app, 2);
    assert_eq!(
        app.world().resource::<Focus>().label.as_deref(),
        Some("Pick up Gerald")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    assert!(app.world().get::<Carried>(g).is_some());
    assert!((app.world().resource::<SpeedFactor>().0 - CARRY_SPEED).abs() < f32::EPSILON);
    assert_eq!(
        app.world().resource::<Focus>().label.as_deref(),
        Some("Put the body down")
    );
    let feet = app.world().resource::<PlayerState>().position();
    let carried_at = app.world().get::<Transform>(g).unwrap().translation;
    assert!((carried_at.y - feet.y - 1.05).abs() < 1e-4);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(app.world().get::<Carried>(g).is_none());
    assert!((app.world().resource::<SpeedFactor>().0 - 1.0).abs() < f32::EPSILON);
    let dropped = app.world().get::<Transform>(g).unwrap().translation;
    assert!((dropped.y - feet.y).abs() < 1e-4);
}

#[test]
fn bodies_are_put_down_short_of_walls() {
    let feet = Vec3::new(1.0, 0.0, 2.0);
    let north = Vec3::NEG_Z;
    // Nothing in the way: the full reach.
    assert_eq!(drop_point(&[], feet, north), feet + north * DROP_REACH);
    // A door leaf 0.4 m ahead: short of it by the clearance.
    let leaf = Aabb {
        min: Vec3::new(0.0, 0.0, 1.5),
        max: Vec3::new(2.0, 2.2, 1.6),
    };
    let at = drop_point(&[leaf], feet, north);
    assert!(at.abs_diff_eq(feet + north * 0.25, 1e-5), "{at}");
    // Against the leaf: at the feet, never behind it.
    let close = Vec3::new(1.0, 0.0, 1.65);
    assert_eq!(drop_point(&[leaf], close, north), close);
    // A low doorstep under the line does not stop it.
    let step = Aabb {
        min: Vec3::new(0.0, 0.0, 1.5),
        max: Vec3::new(2.0, 0.2, 1.6),
    };
    assert_eq!(drop_point(&[step], feet, north), feet + north * DROP_REACH);
}

#[test]
fn a_body_put_down_against_a_closed_door_stays_on_this_side() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    let shut = door.center(0.0);
    // Inside the shed, the chest against the closed door, facing it.
    let inside = (Vec3::new(-16.4, 0.0, -10.4) - shut)
        .with_y(0.0)
        .normalize();
    let feet = (shut + inside * 0.45).with_y(0.0);
    place(&mut app, feet, shut);
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    app.world_mut().entity_mut(g).insert(Carried);
    run(&mut app, 2);
    let feet = app.world().resource::<PlayerState>().position();
    assert!(
        (feet - shut).with_y(0.0).dot(inside) < 0.6,
        "at the door: {feet}"
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(app.world().get::<Carried>(g).is_none());
    let body = app.world().get::<Transform>(g).unwrap().translation;
    assert!(
        (body - shut).with_y(0.0).dot(inside) > 0.1,
        "the body went through the door: {body}, door at {shut}"
    );
}

#[test]
fn the_dummy_wobbles_then_settles_and_lies_when_down() {
    let mut app = game_app();
    let d = app
        .world_mut()
        .query_filtered::<Entity, With<Dummy>>()
        .single(app.world())
        .unwrap();
    app.world_mut().get_mut::<Dummy>(d).unwrap().wobble = 0.5;
    run(&mut app, 3);
    let r = app.world().get::<Transform>(d).unwrap().rotation;
    assert!(!r.abs_diff_eq(Quat::IDENTITY, 1e-4));
    run(&mut app, 40);
    let r = app.world().get::<Transform>(d).unwrap().rotation;
    assert!(r.abs_diff_eq(Quat::IDENTITY, 1e-6));
    app.world_mut().get_mut::<Dummy>(d).unwrap().down = true;
    run(&mut app, 1);
    let r = app.world().get::<Transform>(d).unwrap().rotation;
    assert!(r.abs_diff_eq(Quat::from_rotation_x(-1.35), 1e-6));
}

/// Walks north for a second over open ground after `damage` and returns
/// the walking speed in m/s.
fn walking_speed(damage: f32, carrying: bool) -> f32 {
    use crate::input::{Action, VirtualInput};
    let mut app = game_app();
    app.world_mut()
        .resource_mut::<PlayerHealth>()
        .0
        .damage(damage, DamageCause::Blunt);
    if carrying {
        app.world_mut().spawn((Carried, Transform::default()));
    }
    let feet = Vec3::new(10.0, 0.0, 8.0);
    place(&mut app, feet, feet + Vec3::new(0.0, 1.6, -5.0));
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Forward, true);
    run(&mut app, 60);
    app.world()
        .resource::<PlayerState>()
        .body
        .horizontal_speed()
}

#[test]
fn injuries_and_a_body_on_the_shoulder_slow_the_player() {
    for (damage, carrying, expected) in [
        (0.0, false, 3.0),
        (0.0, true, 1.8),
        (30.0, false, 2.85),
        (60.0, false, 2.4),
        (80.0, false, 1.8),
        (80.0, true, 1.08),
    ] {
        let speed = walking_speed(damage, carrying);
        assert!(
            (speed - expected).abs() < 1e-3,
            "{damage} damage, carrying {carrying}: {speed} m/s, not {expected}"
        );
    }
}

/// Puts a pickup into the world at `at`.
fn lay(app: &mut App, id: &str, kind: PickupKind, at: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            Transform::from_translation(at),
            Pickup {
                id: id.to_string(),
                kind,
            },
        ))
        .id()
}

/// Notices on the HUD line so far.
#[derive(Resource, Default)]
struct Notices(Vec<String>);

/// Sounds so far.
#[derive(Resource, Default)]
struct Heard(Vec<SoundId>);

/// A game that writes down its notices and sounds.
fn listening_app() -> App {
    let mut app = game_app();
    app.init_resource::<Notices>()
        .init_resource::<Heard>()
        .add_systems(
            PostUpdate,
            |mut n: MessageReader<Notify>,
             mut s: MessageReader<Sfx>,
             mut notices: ResMut<Notices>,
             mut heard: ResMut<Heard>| {
                notices.0.extend(n.read().map(|n| n.0.clone()));
                heard.0.extend(s.read().map(|s| s.sound));
            },
        );
    app
}

#[test]
fn a_refused_pickup_stays_where_it_is() {
    let mut app = listening_app();
    // Each thing with an inventory that has no room for it, and the line.
    let cases = [
        (PickupKind::Meat, "No room: you cannot carry more than 3"),
        (
            PickupKind::Food(FoodKind::Bread),
            "No room: you cannot carry more than 5",
        ),
        (PickupKind::Bow, "No: you already have one"),
        (PickupKind::Quiver, "No room: your quiver is full"),
        (
            PickupKind::Arrows {
                kind: ArrowKind::Fire,
                count: 3,
                name: "Signal Arrows".to_string(),
            },
            "No room: you carry 20 fire arrows already",
        ),
    ];
    let feet = Vec3::new(18.4, 4.0, -5.6);
    for (kind, refusal) in cases {
        let mut full = Inventory::new();
        full.meat = 3;
        full.food = [5; 4];
        full.bow = true;
        full.arrows = [20; 5];
        app.world_mut().resource_mut::<PlayerInventory>().0 = full.clone();
        let at = feet + Vec3::new(0.0, 0.5, 1.0);
        let thing = lay(&mut app, "lucky_spoon", kind.clone(), at);
        place(&mut app, feet, at);
        run(&mut app, 2);
        assert_eq!(app.world().resource::<Focus>().entity, Some(thing));
        app.world_mut().resource_mut::<Notices>().0.clear();
        app.world_mut().resource_mut::<Heard>().0.clear();
        command(&mut app, GameCommand::Interact);
        run(&mut app, 2);
        assert_eq!(app.world().resource::<Notices>().0, [refusal], "{kind:?}");
        assert!(!app.world().resource::<Heard>().0.contains(&SoundId::Pickup));
        assert!(app.world().get::<Pickup>(thing).is_some(), "{kind:?}");
        assert_eq!(app.world().resource::<PlayerInventory>().0, full);
        let yard = app.world().resource::<YardState>();
        assert!(!yard.collected.contains("lucky_spoon"), "{kind:?}");
        let mission = &app.world().resource::<Mission>().0;
        assert!(!mission.objective("spoon").unwrap().done, "{kind:?}");
        // With room again the same press takes it.
        app.world_mut().resource_mut::<PlayerInventory>().0 = Inventory::new();
        command(&mut app, GameCommand::Interact);
        run(&mut app, 2);
        assert!(app.world().get::<Pickup>(thing).is_none(), "{kind:?}");
        assert!(app.world().resource::<Heard>().0.contains(&SoundId::Pickup));
        assert_ne!(
            app.world().resource::<PlayerInventory>().0,
            Inventory::new()
        );
        // The next round starts with the spoon in the yard again.
        *app.world_mut().resource_mut::<YardState>() = YardState::default();
        *app.world_mut().resource_mut::<Mission>() = Mission::default();
    }
}

#[test]
fn a_wall_between_the_eye_and_the_loot_hides_the_prompt() {
    let mut app = game_app();
    let feet = Vec3::new(18.4, 4.0, -5.6);
    // The loot lies right behind the leaf: part of its grab sphere sticks
    // out on the player's side.
    let at = feet + Vec3::new(0.0, 1.0, 1.2);
    let loot = lay(&mut app, "bread", PickupKind::Food(FoodKind::Bread), at);
    place(&mut app, feet, at);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(loot));
    let leaf = app
        .world_mut()
        .spawn((
            Transform::from_translation(feet + Vec3::new(0.0, 1.05, 1.0)),
            Collider {
                half_extents: Vec3::new(0.5, 1.05, 0.035),
                stuff: crate::level::blueprint::Stuff::Wood,
            },
        ))
        .id();
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Focus>(), Focus::default());
    app.world_mut().despawn(leaf);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(loot));
}

#[test]
fn only_a_box_between_the_eye_and_the_thing_hides_it() {
    let block = |z: f32| Aabb::from_center(Vec3::new(0.0, 0.0, z), Vec3::new(0.5, 0.5, 0.05));
    let thing = |own| Candidate {
        entity: Entity::PLACEHOLDER,
        center: Vec3::new(0.0, 0.0, -2.0),
        radius: 0.3,
        own,
    };
    let free = thing(None);
    let hidden = |thing: &Candidate, boxes: &[Aabb]| is_hidden(Vec3::ZERO, thing, boxes);
    assert!(!hidden(&free, &[]));
    assert!(hidden(&free, &[block(-1.0)]));
    // Behind the thing, behind the eye, and around the thing.
    assert!(!hidden(&free, &[block(-2.2), block(1.0), block(-2.0)]));
    // Its own box never hides it; another box still does.
    let door = thing(Some(block(-1.0)));
    assert!(!hidden(&door, &[block(-1.0)]));
    assert!(hidden(&door, &[block(-1.0), block(-1.5)]));
    // A box with only one corner in common is not its own.
    let mut longer = block(-1.0);
    longer.max.x += 1.0;
    assert!(hidden(&door, &[longer]));
    // From below, a shelf board hides the centre but not the way over its
    // edge; a second board above the thing closes that way too.
    let below = Vec3::new(0.0, -0.4, -1.0);
    let board = |y: f32| Aabb::from_center(Vec3::new(0.0, y, -2.0), Vec3::new(0.5, 0.02, 0.2));
    assert!(!is_hidden(below, &free, &[board(-0.08)]));
    let mut deep = board(-0.08);
    deep.max.z += 0.5;
    assert!(is_hidden(below, &free, &[deep]));
    // The nearer thing is behind a post, so the free one farther off is in
    // focus.
    let at = |x: f32, z: f32| Candidate {
        center: Vec3::new(x, 0.0, z),
        ..thing(None)
    };
    let list = [at(-0.2, -1.0), at(0.2, -2.0)];
    let post = Aabb::from_center(Vec3::new(-0.1, 0.0, -0.5), Vec3::new(0.05, 1.0, 0.05));
    let look = |boxes: &[Aabb]| pick_focus(Vec3::ZERO, Vec3::NEG_Z, &list, boxes);
    assert_eq!(look(&[]), Some(0));
    assert_eq!(look(&[post]), Some(1));
}

#[test]
fn a_closing_door_is_not_hidden_by_its_own_collider() {
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 60);
    // Shut it again. Its collider is in the doorway at once, the leaf is
    // still outside.
    let feet = Vec3::new(-16.4, 0.0, -10.4);
    place(&mut app, feet, door.center(1.0));
    app.world_mut()
        .query::<&mut Door>()
        .single_mut(app.world_mut())
        .unwrap()
        .open = false;
    run(&mut app, 3);
    let now = app
        .world_mut()
        .query::<&Door>()
        .single(app.world())
        .unwrap()
        .t;
    assert!(now > 0.5 && now < 1.0, "{now}");
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    assert!(
        boxes
            .iter()
            .any(|b| b.min.abs_diff_eq(door.bounds(0.0).min, 1e-3))
    );
    let things = usable_things(&mut app);
    let (leaf, _) = things.iter().find(|(_, l)| l == "Open the door").unwrap();
    let eye = feet + Vec3::Y * 1.62;
    assert!(!is_hidden(eye, leaf, &boxes));
    let without = Candidate {
        own: None,
        ..leaf.clone()
    };
    assert!(is_hidden(eye, &without, &boxes));
}

/// A thing of a shipped level that the interact key can use.
type Usable = (Candidate, String);

/// Everything usable right now, as the game lists it for the focus.
fn usable_things(app: &mut App) -> Vec<Usable> {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(
            |pickups: Query<(Entity, &Transform, &Pickup)>,
             lights: Query<(Entity, &Transform, &GameLight)>,
             doors: Query<(Entity, &Door)>,
             bodies: Query<(Entity, &Transform, &GuardBrain, &GuardInfo), Without<Carried>>,
             chests: Query<(Entity, &Transform, &TreasureChest)>,
             items: Query<(Entity, &GlobalTransform, &ChestItem)>| {
                let mut all = candidates(&pickups, &lights, &doors, &bodies);
                all.extend(chest_candidates(&chests));
                all.extend(chest_item_candidates(&chests, &items));
                all
            },
        )
        .unwrap()
}

/// Places near `thing` where the player has room in this stance, as the eye
/// looking at it from there. The player stands no higher than the thing,
/// so the top of a wall or a cupboard above it does not count.
fn eyes_near(world: &CollisionWorld, thing: Vec3, stance: Stance) -> Vec<Vec3> {
    let params = MoveParams::default();
    let mut eyes = Vec::new();
    for (i, j) in (-11..=11).flat_map(|i| (-11..=11).map(move |j| (i, j))) {
        let at = thing + Vec3::new(i as f32, 0.0, j as f32) * 0.2;
        let floors = world
            .boxes
            .iter()
            .filter(|b| b.contains_xz(at) && b.max.y <= thing.y)
            .map(|b| b.max.y);
        for floor in floors {
            let feet = at.with_y(floor + SKIN);
            let eye = feet + Vec3::Y * params.eye_height(stance);
            if eye.distance(thing) < REACH && !world.overlaps(feet, params.capsule(stance)) {
                eyes.push(eye);
            }
        }
    }
    eyes
}

/// How many things are usable, and those that get no prompt from anywhere
/// near them while the player stands, or while the player crouches.
fn out_of_use(app: &mut App) -> (usize, Vec<String>) {
    let things = usable_things(app);
    let world = app.world().resource::<StaticWorld>().collision.clone();
    let mut lost = Vec::new();
    for (c, label) in &things {
        for stance in [Stance::Standing, Stance::Crouching] {
            let free = eyes_near(&world, c.center, stance).into_iter().any(|eye| {
                let forward = (c.center - eye).normalize();
                pick_focus(eye, forward, std::slice::from_ref(c), &world.boxes) == Some(0)
            });
            if !free {
                lost.push(format!("{label} at {}, {stance:?}", c.center));
            }
        }
    }
    (things.len(), lost)
}

#[test]
fn everything_usable_in_the_shipped_levels_has_a_free_line_to_the_eye() {
    // Usable things with every chest and door shut, and with all of them open.
    let counts = [[14, 16], [26, 30], [24, 26]];
    for (mission, counts) in MissionId::ALL.into_iter().zip(counts) {
        for (open, count) in [false, true].into_iter().zip(counts) {
            let mut app = game_app();
            app.insert_resource(crate::chests::ChestStart { open });
            crate::flow::start_mission(app.world_mut(), mission);
            run(&mut app, 2);
            for mut door in app
                .world_mut()
                .query::<&mut Door>()
                .iter_mut(app.world_mut())
            {
                door.open = open;
            }
            run(&mut app, 60);
            // Every guard lies where he stands on duty.
            for mut guard in app
                .world_mut()
                .query::<&mut GuardBrain>()
                .iter_mut(app.world_mut())
            {
                assert!(rr_core::ai::knock_out(&mut guard.0));
            }
            let (things, lost) = out_of_use(&mut app);
            assert_eq!(lost, Vec::<String>::new(), "{mission:?}, open: {open}");
            assert_eq!(things, count, "{mission:?}, open: {open}");
        }
    }
}

#[test]
fn an_arrow_in_a_yard_door_drops_when_it_swings() {
    // D10 of plan v0.10.0: an arrow in the shed door's leaf drops when the
    // leaf starts to swing; one in the wall beside it stays.
    let mut app = game_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    let leaf = door.bounds(0.0);
    let size = leaf.max - leaf.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let half = thin.dot(size) * 0.5;
    // The face away from the shed, shot from outside.
    let face = leaf.center()
        + thin
            * half
            * if thin.dot(Vec3::new(-16.4, 0.0, -10.4) - leaf.center()) > 0.0 {
                -1.0
            } else {
                1.0
            };
    let out_dir = (face - leaf.center()).normalize();
    let stuck = |app: &mut App, at: Vec3| {
        app.world_mut()
            .spawn((
                crate::arrows::Arrow {
                    vel: -out_dir,
                    kind: rr_core::inventory::ArrowKind::Broadhead,
                    stuck: true,
                    age: 0.0,
                    power: crate::arrows::FULL_DRAW,
                },
                Transform::from_translation(at)
                    .with_rotation(crate::arrows::arrow_rotation(-out_dir)),
            ))
            .id()
    };
    let in_leaf = stuck(&mut app, face.with_y(1.2));
    let wall = stuck(&mut app, face.with_y(leaf.max.y + 0.5));
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    let t = *app
        .world()
        .get::<Transform>(in_leaf)
        .expect("it lies there");
    let out = (t.translation - leaf.center()).dot(out_dir);
    assert!(
        (out - (half + 0.1)).abs() < 1e-4,
        "outside the shed, 0.1 m out: {out}"
    );
    assert!(t.translation.y < leaf.min.y + 0.2, "on the ground: {t:?}");
    assert!((t.rotation * Vec3::NEG_Z).y.abs() < 1e-5, "it lies flat");
    let w = *app.world().get::<Transform>(wall).unwrap();
    assert_eq!(
        w.translation,
        face.with_y(leaf.max.y + 0.5),
        "the arrow above the door"
    );
}

/// The shed door of the yard, its box at end `end` (0 shut, 1 open), and
/// the way out of the face of that box that looks towards the yard outside
/// the shed, with that face.
fn shed_face(app: &App, end: f32) -> (DoorSpec, Aabb, Vec3, Vec3) {
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    let leaf = door.bounds(end);
    let size = leaf.max - leaf.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let towards = thin
        .dot(Vec3::new(-16.4, 0.0, -10.4) - leaf.center())
        .signum();
    let out_dir = thin * towards;
    let face = leaf.center() + out_dir * (thin.dot(size) * 0.5);
    (door, leaf, out_dir, face)
}

/// Sets the wanted state of the yard door `id` and returns its swing.
fn want_open(app: &mut App, id: &str, open: bool) -> f32 {
    let mut q = app.world_mut().query::<&mut Door>();
    let mut door = q
        .iter_mut(app.world_mut())
        .find(|d| d.spec.id == id)
        .unwrap();
    door.open = open;
    door.t
}

#[test]
fn an_arrow_in_the_open_box_of_a_yard_door_drops_when_it_closes_or_turns_back() {
    // Review of B3b, #5 and #7: the box of a swinging door jumps to the end
    // it swings to. An arrow stuck in the open box drops when the door
    // closes from open and when it turns back half way.
    for turn_back in [false, true] {
        let mut app = game_app();
        run(&mut app, 2);
        let (door, open, out_dir, face) = shed_face(&app, 1.0);
        want_open(&mut app, &door.id, true);
        run(&mut app, if turn_back { 3 } else { 120 });
        let t = want_open(&mut app, &door.id, true);
        if turn_back {
            assert!(t > 0.0 && t < 0.5, "half way: {t}");
        } else {
            assert!((t - 1.0).abs() < 1e-6, "open: {t}");
        }
        let at = face.with_y(1.2);
        let arrow = app
            .world_mut()
            .spawn((
                Arrow {
                    vel: -out_dir,
                    kind: ArrowKind::Broadhead,
                    stuck: true,
                    age: 0.0,
                    power: crate::arrows::FULL_DRAW,
                },
                Transform::from_translation(at)
                    .with_rotation(crate::arrows::arrow_rotation(-out_dir)),
            ))
            .id();
        run(&mut app, 1);
        assert_eq!(
            app.world().get::<Transform>(arrow).unwrap().translation,
            at,
            "it stays while the door swings on"
        );
        want_open(&mut app, &door.id, false);
        run(&mut app, 3);
        let lies = *app.world().get::<Transform>(arrow).expect("it lies there");
        let out = (lies.translation - open.center()).dot(out_dir);
        let half = (open.max - open.min).dot(out_dir.abs()) * 0.5;
        assert!(
            (out - (half + 0.1)).abs() < 1e-4,
            "turn back {turn_back}: 0.1 m out: {out}"
        );
        assert!(
            lies.translation.y < open.min.y + 0.2,
            "on the ground: {lies:?}"
        );
        assert!((lies.rotation * Vec3::NEG_Z).y.abs() < 1e-5, "it lies flat");
    }
}

#[test]
fn an_arrow_that_meets_a_yard_door_in_the_tick_it_starts_to_swing_does_not_hang_in_the_doorway() {
    // Review of B3b, #4: in the tick the shed door starts to open, its shut
    // box has left the world before the arrow flies, so the arrow does not
    // stick in the empty doorway.
    let mut app = game_app();
    run(&mut app, 2);
    let (door, shut, out_dir, face) = shed_face(&app, 0.0);
    assert_eq!(want_open(&mut app, &door.id, true), 0.0);
    let arrow = app
        .world_mut()
        .spawn((
            Arrow {
                vel: -out_dir * 30.0,
                kind: ArrowKind::Broadhead,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(face.with_y(1.2) + out_dir * 0.3),
        ))
        .id();
    run(&mut app, 1);
    assert!(want_open(&mut app, &door.id, true) > 0.0, "it swings");
    run(&mut app, 30);
    let hangs = app
        .world()
        .get::<Arrow>(arrow)
        .zip(app.world().get::<Transform>(arrow))
        .is_some_and(|(a, t)| a.stuck && in_leaf(&shut, t.translation));
    assert!(!hangs, "{:?}", app.world().get::<Transform>(arrow));
}

// B4 of plan v0.10.0 (D10): a shot arrow is picked up with the use key.

/// How far behind its origin the grab sphere of an arrow at rest lies:
/// the middle of the shaft that shows (the test's own copy of the rule).
const SHOWN_MIDDLE: f32 = 0.19;

/// Where the player aims to take the arrow `arrow`.
fn shown_middle(app: &App, arrow: Entity) -> Vec3 {
    let t = app.world().get::<Transform>(arrow).expect("the arrow");
    t.translation - (t.rotation * Vec3::NEG_Z) * SHOWN_MIDDLE
}

/// Looses an arrow of `kind` from `from` at 30 m/s towards `to` and lets
/// it come to rest.
fn shoot(app: &mut App, kind: ArrowKind, from: Vec3, to: Vec3) -> Entity {
    let arrow = app
        .world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: (to - from).normalize() * 30.0,
                kind,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(from),
        ))
        .id();
    run(app, 6);
    arrow
}

/// An arrow of `kind` at rest at `at`, pointing `dir`.
fn rest(app: &mut App, kind: ArrowKind, at: Vec3, dir: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: Vec3::ZERO,
                kind,
                stuck: true,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(at).with_rotation(crate::arrows::arrow_rotation(dir)),
        ))
        .id()
}

/// A thief with the bow in hand and `broadheads` broadhead arrows.
fn archer(broadheads: u32) -> Inventory {
    let mut inv = Inventory::new();
    inv.bow = true;
    inv.selected = Some(rr_core::inventory::Equip::Bow);
    inv.arrow_kind = ArrowKind::Broadhead;
    inv.arrows[ArrowKind::Broadhead.index()] = broadheads;
    inv
}

fn broadheads(app: &App) -> u32 {
    app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()]
}

fn label(app: &App) -> Option<String> {
    app.world().resource::<Focus>().label.clone()
}

/// Inside the shed, facing its door.
const IN_SHED: Vec3 = Vec3::new(-16.4, 0.0, -10.4);

/// Two broadheads shot into the inside of the shed door, at 1.5 m and
/// 1.7 m: the shed's door leaf is wood, so both stay in it.
fn two_in_the_shed_door(app: &mut App) -> (Entity, Entity) {
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    let face = door.center(0.0).z;
    let a = shoot(
        app,
        ArrowKind::Broadhead,
        Vec3::new(-16.15, 1.5, -10.6),
        Vec3::new(-16.15, 1.5, face),
    );
    let b = shoot(
        app,
        ArrowKind::Broadhead,
        Vec3::new(-16.65, 1.7, -10.6),
        Vec3::new(-16.65, 1.7, face),
    );
    for arrow in [a, b] {
        let at = app.world().get::<Transform>(arrow).unwrap().translation;
        assert!(
            app.world()
                .get::<crate::arrows::Arrow>(arrow)
                .unwrap()
                .stuck,
            "it stays in the door: {at}"
        );
        assert!((at.z - face).abs() < 0.1, "in the leaf: {at}, face {face}");
    }
    (a, b)
}

#[test]
fn a_picked_up_arrow_adds_one_up_to_the_limit() {
    let mut app = listening_app();
    let (first, second) = two_in_the_shed_door(&mut app);
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(19);
    // The first: offered with the prompt of other things, taken at once.
    let aim = shown_middle(&app, first);
    place(&mut app, IN_SHED, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(first));
    assert_eq!(label(&app).as_deref(), Some("Take the arrow"));
    app.world_mut().resource_mut::<Notices>().0.clear();
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 1);
    assert_eq!(broadheads(&app), 20);
    assert_eq!(
        app.world().resource::<crate::hud::StatusExtra>().0,
        "Bow: Broadhead x20",
        "the count on the HUD goes up in the same frame"
    );
    run(&mut app, 1);
    assert!(app.world().get_entity(first).is_err(), "it is gone");
    assert_eq!(
        app.world().resource::<Notices>().0,
        ["Took 1 broadhead arrow"]
    );
    assert_eq!(app.world().resource::<Heard>().0, [SoundId::Pickup]);
    // The save lists the one left in the door only.
    let saved = crate::arrows::stay::records(app.world_mut());
    assert_eq!(saved.len(), 1);
    let left = app.world().get::<Transform>(second).unwrap().translation;
    assert!(crate::bridge::vec3(saved[0].pos).abs_diff_eq(left, 1e-3));
    // The second, at 20: it stays and a note says why.
    let aim = shown_middle(&app, second);
    place(&mut app, IN_SHED, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(second));
    app.world_mut().resource_mut::<Notices>().0.clear();
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(broadheads(&app), 20);
    assert!(app.world().get_entity(second).is_ok(), "it stays");
    assert_eq!(
        app.world().resource::<Notices>().0,
        ["No room: you carry 20 broadhead arrows already"]
    );
    assert_eq!(app.world().resource::<Heard>().0, Vec::<SoundId>::new());
}

#[test]
fn the_arrow_under_the_crosshair_wins_and_the_door_beside_it_opens() {
    let mut app = listening_app();
    let (arrow, _) = two_in_the_shed_door(&mut app);
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    let shut = |app: &mut App| {
        !app.world_mut()
            .query::<&Door>()
            .single(app.world())
            .unwrap()
            .open
    };
    // At 20 the arrow under the crosshair stays, and the press does not
    // open the door it is in (D10).
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(20);
    let aim = shown_middle(&app, arrow);
    place(&mut app, IN_SHED, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(arrow));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    assert!(shut(&mut app), "the press was the arrow's");
    assert!(app.world().get_entity(arrow).is_ok());
    // With room the same aim takes the arrow, and the door stays shut.
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(4);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    assert!(app.world().get_entity(arrow).is_err());
    assert_eq!(broadheads(&app), 5);
    assert!(shut(&mut app));
    // Beside the arrows, on the leaf's middle: the door.
    place(&mut app, IN_SHED, door.center(0.0));
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Open the door"));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    assert!(!shut(&mut app), "the door opens");
}

#[test]
fn only_arrows_that_stay_are_offered() {
    // Each kind lying on the shed floor, 1.2 m ahead: broadheads and blunt
    // arrows by their names; a burning fire arrow, and the water and
    // poison arrows that are used up, never. Nor an arrow in flight.
    let mut app = game_app();
    run(&mut app, 2);
    let floor = Vec3::new(-16.4, 0.02, -9.4);
    for (kind, want) in [
        (ArrowKind::Broadhead, Some("Take the arrow")),
        (ArrowKind::Blunt, Some("Take the blunt arrow")),
        (ArrowKind::Fire, None),
        (ArrowKind::Water, None),
        (ArrowKind::Poison, None),
    ] {
        let arrow = rest(&mut app, kind, floor, Vec3::X);
        let aim = shown_middle(&app, arrow);
        place(&mut app, IN_SHED, aim);
        run(&mut app, 2);
        assert_eq!(label(&app).as_deref(), want, "{kind:?}");
        app.world_mut().despawn(arrow);
    }
    let flying = rest(&mut app, ArrowKind::Broadhead, floor, Vec3::X);
    app.world_mut()
        .get_mut::<crate::arrows::Arrow>(flying)
        .unwrap()
        .stuck = false;
    let aim = shown_middle(&app, flying);
    place(&mut app, IN_SHED, aim);
    app.update();
    assert_eq!(label(&app), None, "in flight");
}

/// Gerald and where his feet are.
fn gerald(app: &mut App) -> (Entity, Vec3) {
    app.world_mut()
        .query::<(Entity, &GuardBrain, &Transform)>()
        .iter(app.world())
        .map(|(e, _, t)| (e, t.translation))
        .next()
        .unwrap()
}

/// Shoots a broadhead at Gerald from 0.6 m east of him, `height` above his
/// feet and `aside` south of his middle.
fn shoot_gerald(app: &mut App, height: f32, aside: f32) -> Entity {
    let (_, at) = gerald(app);
    let from = at + Vec3::new(0.6, height, aside);
    shoot(app, ArrowKind::Broadhead, from, from + Vec3::NEG_X)
}

fn state(app: &App, g: Entity) -> rr_core::ai::AwarenessState {
    app.world().get::<GuardBrain>(g).unwrap().0.state
}

/// Puts the player 1.3 m east of `arrow` and aims at it.
fn aim_at_arrow(app: &mut App, arrow: Entity) {
    let aim = shown_middle(app, arrow);
    let feet = gerald(app).1.y;
    place(app, (aim + Vec3::X * 1.3).with_y(feet), aim);
}

#[test]
fn an_arrow_in_a_standing_guard_stays_and_one_in_a_lying_guard_is_taken() {
    let mut app = listening_app();
    // In the body: he is wounded and stands. Nothing is taken from a guard
    // who stands, so his arrow is not offered.
    let body = shoot_gerald(&mut app, 1.15, 0.12);
    let (g, _) = gerald(&mut app);
    assert!(app.world().get::<HeldBy>(body).is_some());
    assert!(!state(&app, g).is_incapacitated());
    aim_at_arrow(&mut app, body);
    run(&mut app, 2);
    assert_ne!(app.world().resource::<Focus>().entity, Some(body));
    assert_ne!(label(&app).as_deref(), Some("Take the arrow"));
    // In the head: he falls, and both arrows lie with him.
    let head = shoot_gerald(&mut app, 1.65, 0.0);
    assert!(app.world().get::<HeldBy>(head).is_some());
    run(&mut app, 120);
    assert!(state(&app, g).is_incapacitated());
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(4);
    for (n, arrow) in [head, body].into_iter().enumerate() {
        aim_at_arrow(&mut app, arrow);
        run(&mut app, 2);
        assert_eq!(app.world().resource::<Focus>().entity, Some(arrow), "{n}");
        assert_eq!(label(&app).as_deref(), Some("Take the arrow"));
        command(&mut app, GameCommand::Interact);
        run(&mut app, 2);
        assert!(app.world().get_entity(arrow).is_err(), "{n}");
        assert!(app.world().get::<Carried>(g).is_none(), "he stays down");
        assert_eq!(broadheads(&app), 5 + n as u32);
    }
    // Then the body itself.
    let feet = gerald(&mut app).1;
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Pick up Gerald"));
}

/// Knocks Gerald out where he stands, lets him slump and puts `n`
/// broadheads into his chest.
fn gerald_down_with_arrows(app: &mut App, n: usize) -> (Entity, Vec<Entity>) {
    let (g, _) = gerald(app);
    assert!(rr_core::ai::knock_out(
        &mut app.world_mut().get_mut::<GuardBrain>(g).unwrap().0
    ));
    run(app, 60);
    let arrows = (0..n)
        .map(|i| {
            let e = rest(app, ArrowKind::Broadhead, Vec3::ZERO, Vec3::NEG_Z);
            app.world_mut().entity_mut(e).insert(HeldBy {
                guard: g,
                // From the front (he faces −Z): on his back these stay in
                // him, where one in his back would slip out (Q86).
                place: Vec3::new(0.08 * i as f32 - 0.08, 1.2, -0.4),
                dir: Vec3::Z,
            });
            e
        })
        .collect();
    run(app, 2);
    (g, arrows)
}

#[test]
fn shouldering_a_body_pulls_its_arrows() {
    let mut app = listening_app();
    let (g, arrows) = gerald_down_with_arrows(&mut app, 3);
    let feet = gerald(&mut app).1;
    // Two fit into the quiver; the third drops beside the body.
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(18);
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Pick up Gerald"));
    app.world_mut().resource_mut::<Notices>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(
        app.world().get::<Carried>(g).is_some(),
        "one press shoulders him"
    );
    assert_eq!(broadheads(&app), 20);
    let left: Vec<Entity> = arrows
        .iter()
        .copied()
        .filter(|a| app.world().get_entity(*a).is_ok())
        .collect();
    assert_eq!(left.len(), 1, "two went into the quiver");
    assert_eq!(
        app.world().resource::<Notices>().0,
        ["Pulled 2 arrows out of Gerald; the quiver is full, 1 drops beside the body"]
    );
    // It lies on the ground beside where his chest lay, flat, and stays
    // there while he is carried off.
    run(&mut app, 30);
    let t = *app.world().get::<Transform>(left[0]).unwrap();
    assert!(app.world().get::<HeldBy>(left[0]).is_none());
    assert!(
        (t.translation.y - feet.y).abs() < 0.05,
        "on the ground: {t:?}"
    );
    assert!(
        (t.translation.with_y(0.0).distance(feet.with_y(0.0)) - 1.3).abs() < 0.2,
        "beside his chest: {t:?}, feet {feet}"
    );
    assert!((t.rotation * Vec3::NEG_Z).y.abs() < 1e-5, "flat");
    let on_shoulder = app.world().get::<Transform>(g).unwrap().translation;
    assert!(on_shoulder.distance(feet) > 0.5, "he went: {on_shoulder}");
    // Once he is off the thief's shoulder and away, the arrow on the ground
    // is offered like any other.
    app.world_mut().entity_mut(g).remove::<Carried>();
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = feet + Vec3::Z * 8.0;
    aim_at_arrow(&mut app, left[0]);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(left[0]));
    assert_eq!(label(&app).as_deref(), Some("Take the arrow"));
}

#[test]
fn shouldering_a_body_with_room_takes_every_arrow() {
    let mut app = listening_app();
    let (g, arrows) = gerald_down_with_arrows(&mut app, 3);
    let feet = gerald(&mut app).1;
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(4);
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    app.world_mut().resource_mut::<Notices>().0.clear();
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(app.world().get::<Carried>(g).is_some());
    assert_eq!(broadheads(&app), 7);
    assert!(arrows.iter().all(|a| app.world().get_entity(*a).is_err()));
    assert_eq!(
        app.world().resource::<Notices>().0,
        ["Pulled 3 arrows out of Gerald"]
    );
    assert_eq!(app.world().resource::<Heard>().0, [SoundId::Pickup]);
}

#[test]
fn an_arrow_in_a_chest_lid_leaves_the_chest_usable() {
    let mut app = game_app();
    run(&mut app, 2);
    let (chest, at, size) = app
        .world_mut()
        .query::<(Entity, &Transform, &TreasureChest)>()
        .iter(app.world())
        .map(|(e, t, c)| (e, t.translation, c.size))
        .next()
        .expect("Benedikt's chest");
    // In the lid's top, near one end, slanting in from the thief's side.
    let top = at + Vec3::new(size.x * 0.35, size.y * 0.5, 0.0);
    let feet = (at + Vec3::new(0.0, 0.0, 1.3)).with_y(at.y - size.y * 0.5);
    let arrow = rest(
        &mut app,
        ArrowKind::Broadhead,
        top,
        (top - (feet + Vec3::Y * 1.6)).normalize(),
    );
    let aim = shown_middle(&app, arrow);
    place(&mut app, feet, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(arrow));
    place(&mut app, feet, at);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(chest));
}

#[test]
fn arrows_are_offered_by_name_and_a_shouldered_body_says_what_it_gave() {
    assert_eq!(arrow_label(ArrowKind::Broadhead), "Take the arrow");
    assert_eq!(arrow_label(ArrowKind::Blunt), "Take the blunt arrow");
    for (taken, dropped, want) in [
        (0, 0, None),
        (1, 0, Some("Pulled 1 arrow out of Gerald")),
        (3, 0, Some("Pulled 3 arrows out of Gerald")),
        (
            0,
            1,
            Some("The quiver is full: 1 arrow drops beside the body"),
        ),
        (
            0,
            2,
            Some("The quiver is full: 2 arrows drop beside the body"),
        ),
        (
            1,
            2,
            Some("Pulled 1 arrow out of Gerald; the quiver is full, 2 drop beside the body"),
        ),
    ] {
        assert_eq!(
            pull_note("Gerald", taken, dropped).as_deref(),
            want,
            "{taken} {dropped}"
        );
    }
}

#[test]
fn an_arrow_that_does_not_fit_lies_beside_the_body_like_one_that_slipped_out() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.insert_resource(StaticWorld {
        collision: CollisionWorld::new(vec![Aabb {
            min: Vec3::new(-5.0, -1.0, -5.0),
            max: Vec3::new(5.0, 0.0, 5.0),
        }]),
        stuff: vec![Stuff::Earth],
        ..default()
    });
    let guard = world.spawn_empty().id();
    let other = world.spawn_empty().id();
    let arrow = |world: &mut World, guard: Entity| {
        world
            .spawn((
                Arrow {
                    vel: Vec3::ZERO,
                    kind: ArrowKind::Broadhead,
                    stuck: true,
                    age: 0.0,
                    power: crate::arrows::FULL_DRAW,
                },
                Transform::from_xyz(0.0, 1.0, 0.0),
                HeldBy {
                    guard,
                    place: Vec3::new(0.1, 1.2, -0.4),
                    dir: Vec3::Z,
                },
            ))
            .id()
    };
    let his = arrow(&mut world, guard);
    let not_his = arrow(&mut world, other);
    let got = world
        .run_system_once(
            move |mut commands: Commands,
                  arrows: Query<
                (Entity, &Arrow, &Transform, Option<&HeldBy>),
                Without<Carried>,
            >,
                  w: Res<StaticWorld>| {
                let mut full = Inventory::new();
                full.arrows = [20; 5];
                let root = Transform::from_xyz(1.0, 0.0, 0.0);
                pull_arrows(&mut commands, &mut full, &arrows, &w, guard, (&root, 0.5))
            },
        )
        .unwrap();
    assert_eq!(got, (0, 1));
    // On the side it sat (+X): half his width and the 0.05 m clear, level
    // with the 1.2 m it sat at along his body, flat on the ground.
    let t = world.get::<Transform>(his).expect("it lies beside him");
    assert!(
        t.translation.abs_diff_eq(Vec3::new(1.55, 0.0, 1.2), 1e-5),
        "{t:?}"
    );
    assert!((t.rotation * Vec3::NEG_Z).y.abs() < 1e-5, "flat");
    assert!(world.get::<HeldBy>(his).is_none(), "held by nobody");
    assert!(world.get::<HeldBy>(not_his).is_some(), "another's arrow");
}

#[test]
fn an_arrow_on_the_floor_above_is_not_taken_through_the_ceiling() {
    // #2 of the review of B4: the middle of an arrow that lies flat is on
    // the very top of the floor, which then did not hide it from below.
    let mut app = game_app();
    app.world_mut()
        .write_message(crate::flow::FlowRequest::Start(
            rr_core::campaign::MissionId::Mansion,
        ));
    run(&mut app, 3);
    // On the gallery of the hall, 3.5 m up, and the thief right below it.
    let over = Vec3::new(1.0, 4.0, -6.0);
    let world = app.world().resource::<StaticWorld>().clone();
    let top = crate::level::stuff::rest_below(&world.collision.boxes, &world.stuff, over)
        .expect("the gallery's floor");
    assert!((top.y - 3.5).abs() < 0.05, "the gallery: {top}");
    let arrow = rest(&mut app, ArrowKind::Broadhead, top, Vec3::X);
    let aim = shown_middle(&app, arrow);
    place(&mut app, Vec3::new(0.0, 0.0, -6.0), aim);
    run(&mut app, 2);
    let eye = Vec3::new(0.0, 1.62, -6.0);
    assert!(eye.distance(aim) < REACH, "in reach but for the floor");
    assert_ne!(app.world().resource::<Focus>().entity, Some(arrow));
    // From the gallery itself it is offered.
    place(&mut app, top + Vec3::new(-1.0, 0.0, 0.0), aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(arrow));
}

#[test]
fn a_full_quiver_pulls_no_arrow_and_makes_no_pickup_sound() {
    let mut app = listening_app();
    let (g, arrows) = gerald_down_with_arrows(&mut app, 1);
    let feet = gerald(&mut app).1;
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(20);
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    app.world_mut().resource_mut::<Notices>().0.clear();
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(app.world().get::<Carried>(g).is_some());
    assert_eq!(broadheads(&app), 20);
    assert!(app.world().get_entity(arrows[0]).is_ok());
    assert_eq!(
        app.world().resource::<Notices>().0,
        ["The quiver is full: 1 arrow drops beside the body"]
    );
    assert!(!app.world().resource::<Heard>().0.contains(&SoundId::Pickup));
}

#[test]
fn a_blunt_arrow_dropped_from_the_door_is_taken_like_a_broadhead() {
    // A blunt arrow never sticks: shot at the shed door it lies on the
    // floor in front of it, and the use key takes it.
    let mut app = listening_app();
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    let face = door.center(0.0).z;
    let arrow = shoot(
        &mut app,
        ArrowKind::Blunt,
        Vec3::new(-16.15, 1.5, -10.6),
        Vec3::new(-16.15, 1.5, face),
    );
    let at = app.world().get::<Transform>(arrow).unwrap().translation;
    assert!(at.y < 0.1, "on the floor: {at}");
    let mut inv = archer(4);
    inv.arrows[ArrowKind::Blunt.index()] = 2;
    app.world_mut().resource_mut::<PlayerInventory>().0 = inv;
    let aim = shown_middle(&app, arrow);
    place(&mut app, IN_SHED, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(arrow));
    assert_eq!(label(&app).as_deref(), Some("Take the blunt arrow"));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert!(app.world().get_entity(arrow).is_err());
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Blunt.index()],
        3
    );
}

#[test]
fn an_arrow_is_reached_as_far_as_other_things() {
    let mut app = game_app();
    run(&mut app, 2);
    let feet = gerald(&mut app).1;
    let arrow = rest(
        &mut app,
        ArrowKind::Broadhead,
        feet + Vec3::new(1.0, 0.02, 0.0),
        Vec3::Z,
    );
    let aim = shown_middle(&app, arrow);
    let rise = app.world().resource::<PlayerState>().eye_height + feet.y - aim.y;
    // The eye this far from the middle of the shaft, east of it.
    let stand = |far: f32| {
        let across = (far * far - rise * rise).sqrt();
        (aim + Vec3::X * across).with_y(feet.y)
    };
    for (far, want) in [
        (REACH + ARROW_GRAB - 0.05, Some(arrow)),
        (REACH + ARROW_GRAB + 0.05, None),
    ] {
        place(&mut app, stand(far), aim);
        run(&mut app, 2);
        assert_eq!(app.world().resource::<Focus>().entity, want, "{far}");
    }
}

#[test]
fn the_arrow_under_the_crosshair_wins_over_loot_in_front_of_it() {
    // Which wins (C1): a shot arrow under the crosshair is taken first,
    // also with a coin on the view in front of it; aimed beside the arrow,
    // at the coin's top, the coin.
    let mut app = game_app();
    run(&mut app, 2);
    let feet = gerald(&mut app).1;
    let stand = feet + Vec3::new(1.6, 0.0, 0.0);
    let far = feet + Vec3::new(0.3, 0.02, 0.0);
    let arrow = rest(
        &mut app,
        ArrowKind::Broadhead,
        far + Vec3::NEG_Z * 0.19,
        Vec3::NEG_Z,
    );
    let aim = shown_middle(&app, arrow);
    assert!(aim.abs_diff_eq(far, 1e-6));
    // Halfway along the view to the arrow, more than its sphere away.
    let eye = stand + Vec3::Y * app.world().resource::<PlayerState>().eye_height;
    let near = eye.lerp(aim, 0.5);
    assert!(near.distance(aim) > 0.3 + ARROW_GRAB);
    let coin = PickupKind::Loot {
        name: "coin".into(),
        value: 1,
    };
    let loot = lay(&mut app, "test_coin", coin, near);
    place(&mut app, stand, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(arrow));
    place(&mut app, stand, near + Vec3::Y * 0.2);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(loot));
}

/// Runs the systems of `Update` one at a time, in the order the schedule
/// sorts them: the same order in every run, also for systems that no edge
/// orders, as the save systems and a press were before the fix of #1 of the
/// review of B4.
fn one_by_one(app: &mut App) {
    app.edit_schedule(Update, |s| {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
}

/// The quicksave of the running mission, as the file holds it.
fn quicksave(app: &App) -> rr_core::save::SaveGame {
    let dir = &app.world().resource::<crate::savegame::SaveDir>().0;
    let mission = app
        .world()
        .resource::<crate::mission_level::SelectedMission>()
        .0;
    crate::savegame::read_quicksave(dir, mission).expect("the quicksave")
}

#[test]
fn a_press_is_done_before_a_save_or_load_of_the_same_frame() {
    // #1 of the review of B4: a press changes the quiver at once and the
    // world by command. A save or load that no edge orders after it could
    // run in between: it saved a taken arrow twice, or removed an arrow the
    // press still had to lay down. The runs below cannot show a missing
    // edge, because their fixed order is a good one; so ask for the wrong
    // order here, which the schedule must refuse as a cycle.
    fn refuses<M>(press: impl IntoSystemSet<M>) -> bool {
        let mut app = game_app();
        app.add_systems(
            Update,
            (|| {}).after(crate::savegame::queue_save_ops).before(press),
        );
        app.world_mut()
            .schedule_scope(Update, |world, s| s.initialize(world).is_err())
    }
    assert!(refuses(interact), "a thing, an arrow or a body");
    assert!(refuses(crate::chests::use_chests), "a chest");
    assert!(refuses(crate::link_doors::use_link_doors), "a link door");
    assert!(refuses(crate::flow::unlock_doors), "a key door");
    // A system that has no such edge is not refused.
    assert!(!refuses(crate::arrows::splinters::fly_splinters));
}

#[test]
fn an_arrow_taken_in_the_frame_of_a_quicksave_is_saved_once() {
    // #1 of the review of B4: the press and the quicksave in one frame. The
    // save holds the taken arrow in the quiver only, not also in the door.
    let mut app = game_app();
    one_by_one(&mut app);
    let (first, second) = two_in_the_shed_door(&mut app);
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(4);
    let aim = shown_middle(&app, first);
    place(&mut app, IN_SHED, aim);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(first));
    command(&mut app, GameCommand::Interact);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let save = quicksave(&app);
    assert_eq!(
        save.player.inventory.arrows[ArrowKind::Broadhead.index()],
        5
    );
    let left = app.world().get::<Transform>(second).unwrap().translation;
    let saved: Vec<Vec3> = save
        .world
        .stuck_arrows
        .iter()
        .map(|a| crate::bridge::vec3(a.pos))
        .collect();
    assert_eq!(saved.len(), 1, "only the one left in the door: {saved:?}");
    assert!(saved[0].abs_diff_eq(left, 1e-3), "{saved:?} {left}");
}

#[test]
fn a_body_shouldered_in_the_frame_of_a_quicksave_saves_each_arrow_once() {
    // #1 of the review of B4: two of his three arrows go into the quiver and
    // one drops beside him in the frame of the quicksave. The save has him
    // on the shoulder, 20 in the quiver and the one beside him on the
    // ground, held by nobody.
    use rr_core::save::ArrowHolder;
    let mut app = game_app();
    one_by_one(&mut app);
    let (g, _) = gerald_down_with_arrows(&mut app, 3);
    let feet = gerald(&mut app).1;
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(18);
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Pick up Gerald"));
    command(&mut app, GameCommand::Interact);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let save = quicksave(&app);
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    assert_eq!(save.world.carried, Some(id));
    assert_eq!(
        save.player.inventory.arrows[ArrowKind::Broadhead.index()],
        20
    );
    let holders: Vec<ArrowHolder> = save.world.stuck_arrows.iter().map(|a| a.holder).collect();
    assert_eq!(holders, [ArrowHolder::World], "the one beside him");
}

#[test]
fn a_quickload_in_the_frame_a_full_quiver_pulls_arrows_does_not_crash() {
    // #1 of the review of B4: shouldering a body with a full quiver lays his
    // arrows beside him by command. A quickload in the same frame comes after
    // the press with its commands done, and puts the arrows back into him.
    use rr_core::save::ArrowHolder;
    let mut app = game_app();
    one_by_one(&mut app);
    let (g, _) = gerald_down_with_arrows(&mut app, 2);
    let feet = gerald(&mut app).1;
    app.world_mut().resource_mut::<PlayerInventory>().0 = archer(20);
    place(
        &mut app,
        feet + Vec3::new(1.3, 0.0, 0.0),
        feet + Vec3::Y * 0.3,
    );
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert_eq!(label(&app).as_deref(), Some("Pick up Gerald"));
    command(&mut app, GameCommand::Interact);
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    // The world of the save: he lies with both arrows in him.
    assert!(app.world().get::<Carried>(g).is_none());
    let held: Vec<ArrowHolder> = crate::arrows::stay::records(app.world_mut())
        .iter()
        .map(|a| a.holder)
        .collect();
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    assert_eq!(held, [ArrowHolder::Guard(id), ArrowHolder::Guard(id)]);
}

#[test]
fn an_arrow_in_a_yard_door_is_saved_off_the_leaf_in_the_frame_of_the_press() {
    // The press says at once that the door is open, and a load puts the leaf
    // there; the leaf itself starts to turn in the next tick. A quicksave of
    // the same frame must not keep the arrow in the leaf that has left.
    let mut app = game_app();
    one_by_one(&mut app);
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    let leaf = door.bounds(0.0);
    let size = leaf.max - leaf.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let face = leaf.center() + thin * thin.dot(size) * 0.5;
    app.world_mut().spawn((
        crate::arrows::Arrow {
            vel: -thin,
            kind: ArrowKind::Broadhead,
            stuck: true,
            age: 0.0,
            power: crate::arrows::FULL_DRAW,
        },
        Transform::from_translation(face.with_y(1.8))
            .with_rotation(crate::arrows::arrow_rotation(-thin)),
    ));
    run(&mut app, 1);
    command(&mut app, GameCommand::Interact);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let save = quicksave(&app);
    assert!(
        save.world.open_doors.contains(&door.id),
        "the press opened it"
    );
    let heights: Vec<f32> = save.world.stuck_arrows.iter().map(|a| a.pos.y).collect();
    assert_eq!(heights.len(), 1);
    assert!(heights[0] < leaf.min.y + 0.3, "on the floor: {heights:?}");
}

#[test]
fn a_body_put_down_in_the_frame_of_a_quicksave_is_saved_where_it_lies() {
    // The place of a guard in a save is the one in his mind, which his next
    // tick brings up to date; a body put down had the shoulder's until then.
    let mut app = game_app();
    one_by_one(&mut app);
    let (g, _) = gerald_down_with_arrows(&mut app, 1);
    app.world_mut().entity_mut(g).insert(Carried);
    run(&mut app, 3);
    command(&mut app, GameCommand::Interact);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert!(app.world().get::<Carried>(g).is_none(), "he is put down");
    let lies = *app.world().get::<Transform>(g).unwrap();
    let info = app.world().get::<GuardInfo>(g).unwrap().clone();
    let id = app.world().get::<GuardBrain>(g).unwrap().0.id;
    let save = quicksave(&app);
    assert_eq!(save.world.carried, None);
    let saved = save.guards.iter().find(|s| s.id == id).unwrap();
    let want = crate::guards::eye_of(lies.translation, &info);
    let at = crate::bridge::vec3(saved.pos);
    assert!(at.distance(want) < 0.01, "saved at {at}, lies under {want}");
    let faces = crate::bridge::vec3(saved.facing);
    let want = lies.rotation * Vec3::NEG_Z;
    assert!(faces.distance(want) < 0.01, "saved {faces}, lies {want}");
}

#[test]
fn an_arrow_off_a_turning_leaf_drops_only_once() {
    // It drops at the press, for the save, and the leaf starts to turn in
    // the next tick. A glancing hit lies only 2 cm in front of the leaf, so
    // the tick must not take it for an arrow in the leaf and drop it again.
    let mut app = game_app();
    one_by_one(&mut app);
    let door = app.world().resource::<LevelBlueprint>().0.doors[0].clone();
    place(&mut app, Vec3::new(-16.4, 0.0, -10.4), door.center(0.0));
    run(&mut app, 2);
    let leaf = door.bounds(0.0);
    let size = leaf.max - leaf.min;
    let (thin, along) = if size.x < size.z {
        (Vec3::X, Vec3::Z)
    } else {
        (Vec3::Z, Vec3::X)
    };
    let dir = (along - thin * 0.2).normalize();
    let face = leaf.center() + thin * thin.dot(size) * 0.5;
    let arrow = app
        .world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: dir,
                kind: ArrowKind::Broadhead,
                stuck: true,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(face.with_y(1.8))
                .with_rotation(crate::arrows::arrow_rotation(dir)),
        ))
        .id();
    run(&mut app, 1);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 1);
    let at = |app: &App| app.world().get::<Transform>(arrow).unwrap().translation;
    let first = at(&app);
    assert!(first.y < leaf.min.y + 0.3, "it dropped: {first}");
    assert!((first - face).dot(thin) < 0.05, "just in front: {first}");
    run(&mut app, 3);
    assert_eq!(at(&app), first);
}
