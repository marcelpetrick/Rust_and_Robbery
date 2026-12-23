// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::guards::GuardBrain;
use crate::level::StaticWorld;
use crate::level::blueprint::practice_yard;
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
    assert_eq!(take(&mut inv, &PickupKind::Quiver), "Took 10 arrows");
    assert_eq!(inv.arrows[ArrowKind::Broadhead.index()], 4);
    assert_eq!(inv.arrows[ArrowKind::Water.index()], 3);
    assert_eq!(inv.arrows[ArrowKind::Blunt.index()], 3);
    assert_eq!(take(&mut inv, &PickupKind::Bow), "Took the bow");
    assert!(inv.bow);
    assert!(take(&mut inv, &PickupKind::Bow).starts_with("No: "));
    assert_eq!(
        take(&mut inv, &PickupKind::Food(FoodKind::Apple)),
        "Food for later"
    );
    inv.food[FoodKind::Apple.index()] = 5;
    assert!(take(&mut inv, &PickupKind::Food(FoodKind::Apple)).starts_with("No room: "));
    let spoon = pickup_for("lucky_spoon").unwrap();
    assert_eq!(
        take(&mut inv, &spoon),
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
        assert_eq!(take(&mut inv, &PickupKind::Meat), MEAT_TAKEN);
        assert_eq!(inv.meat, n);
    }
    let full = take(&mut inv, &PickupKind::Meat);
    assert!(full.starts_with("No room: "), "{full}");
    assert_eq!(inv.meat, 3);
}

#[test]
fn taking_the_strongbox_key_puts_it_in_the_inventory() {
    let id = KeyId("strongbox_key".to_string());
    let key = pickup_for("strongbox_key").unwrap();
    let mut inv = Inventory::new();
    assert!(!inv.has_key(&id));
    assert_eq!(take(&mut inv, &key), "Took Strongbox Key");
    assert!(inv.has_key(&id));
    assert_eq!(inv.keys, vec![id.clone()]);
    assert_eq!(inv.loot, Vec::new(), "a key is no loot");
    // A key is carried once, however often it is taken.
    take(&mut inv, &key);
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
        },
        Candidate {
            entity: f,
            center: Vec3::new(0.0, 0.0, -1.0),
            radius: 0.3,
        },
        Candidate {
            entity: f,
            center: Vec3::new(0.0, 0.0, -9.0),
            radius: 0.3,
        },
    ];
    assert_eq!(pick_focus(Vec3::ZERO, Vec3::NEG_Z, &list), Some(1));
    assert_eq!(
        pick_focus(Vec3::ZERO, Vec3::NEG_Z, &list[2..]),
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
    place(&mut app, at + Vec3::new(0.0, -0.7, 3.0), at);
    let lean = crate::testing::lean_right(&mut app);
    // The spoon lies on the leaned view ray, 0.35 m beside the upright one.
    let spoon = lean.eye + lean.forward * 1.5;
    let sphere = [Candidate {
        entity: Entity::PLACEHOLDER,
        center: spoon,
        radius: 0.3,
    }];
    assert_eq!(pick_focus(lean.eye, lean.forward, &sphere), Some(0));
    assert_eq!(pick_focus(lean.upright, lean.forward, &sphere), None);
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
    let nav = app.world().resource::<crate::guards::Nav>().0.clone();
    assert!(
        nav.find_path(Vec3::new(-16.4, 0.0, -10.4), Vec3::new(-16.4, 0.0, -7.5))
            .is_some()
    );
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
