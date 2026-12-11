// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapons in hand: spawning, pinning, posing and arrows.

use super::*;
use crate::equipment::SWING_TIME;
use crate::testing::{game_app, run};
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::RunSystemOnce;
use rr_core::inventory::ArrowKind;

fn descendants(world: &World, root: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if let Some(children) = world.get::<Children>(e) {
            out.extend(children.to_vec());
            stack.extend(children.to_vec());
        }
    }
    out
}

fn root_of(app: &mut App, equip: Equip) -> Entity {
    app.world_mut()
        .query::<(Entity, &ViewModel)>()
        .iter(app.world())
        .find(|(_, m)| m.0 == equip)
        .map(|(e, _)| e)
        .unwrap()
}

fn pinned_app(equip: Equip, pose: Pose) -> App {
    let mut app = game_app();
    app.insert_resource(ViewModelPin {
        equip: Some(equip),
        pose: Some(pose),
        granted: false,
    });
    run(&mut app, 2);
    app
}

#[test]
fn the_pin_follows_the_command_line() {
    let none = ViewModelPin::default();
    assert!((none.swing(0.3) - 0.3).abs() < f32::EPSILON);
    assert!((none.power(0.6) - 0.6).abs() < f32::EPSILON);
    let pin = |pose| ViewModelPin {
        equip: Some(Equip::Sword),
        pose: Some(pose),
        granted: false,
    };
    assert!((pin(Pose::Swing).swing(0.0) - 0.5).abs() < f32::EPSILON);
    assert!(pin(Pose::Swing).power(0.7).abs() < f32::EPSILON);
    assert!(pin(Pose::Rest).swing(0.4).abs() < f32::EPSILON);
    assert!(pin(Pose::Rest).power(0.4).abs() < f32::EPSILON);
    assert!(pin(Pose::Draw).swing(0.4).abs() < f32::EPSILON);
    assert!((pin(Pose::Draw).power(0.0) - 1.0).abs() < f32::EPSILON);
    let options =
        crate::cli::parse(["--equip", "bow", "--pose", "draw"].map(std::ffi::OsString::from))
            .unwrap();
    assert_eq!(
        ViewModelPin::from_options(&options),
        ViewModelPin {
            equip: Some(Equip::Bow),
            pose: Some(Pose::Draw),
            granted: false,
        }
    );
    assert_eq!(
        ViewModelPin::from_options(&LaunchOptions::default()),
        ViewModelPin::default()
    );
}

#[test]
fn granting_puts_the_weapon_in_hand() {
    for equip in [Equip::Blackjack, Equip::Sword] {
        let mut inv = Inventory::new();
        grant(&mut inv, equip);
        assert!(inv.owns(equip));
        assert_eq!(inv.selected, Some(equip));
        assert_eq!(inv.arrows, [0; 5], "no arrows for {equip:?}");
    }
    let mut inv = Inventory::new();
    grant(&mut inv, Equip::Bow);
    assert!(inv.bow);
    assert_eq!(inv.selected, Some(Equip::Bow));
    assert_eq!(inv.arrows, [1, 0, 0, 0, 0]);
    let mut stocked = Inventory::new();
    stocked.arrow_kind = ArrowKind::Water;
    stocked.add_arrows(ArrowKind::Water, 4);
    grant(&mut stocked, Equip::Bow);
    assert_eq!(
        stocked.arrows,
        [0, 4, 0, 0, 0],
        "a full quiver gets nothing extra"
    );
}

#[test]
fn fletching_colours_differ_by_kind() {
    let colours: std::collections::HashSet<String> = ArrowKind::ALL
        .iter()
        .map(|k| format!("{:?}", fletching(*k)))
        .collect();
    assert_eq!(colours.len(), 5);
}

#[test]
fn the_selected_model_shows_and_arrows_get_meshes() {
    let mut app = game_app();
    run(&mut app, 1);
    let count = app
        .world_mut()
        .query::<&ViewModel>()
        .iter(app.world())
        .count();
    assert_eq!(count, 3);
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Sword);
    run(&mut app, 1);
    let shown: Vec<Equip> = app
        .world_mut()
        .query::<(&ViewModel, &Visibility)>()
        .iter(app.world())
        .filter(|(_, v)| **v == Visibility::Inherited)
        .map(|(m, _)| m.0)
        .collect();
    assert_eq!(shown, vec![Equip::Sword]);
    let hidden_arrows = app
        .world_mut()
        .query_filtered::<&Visibility, With<NockedArrow>>()
        .iter(app.world())
        .all(|v| *v == Visibility::Hidden);
    assert!(hidden_arrows, "no arrows carried yet");
    let spawn_arrow = |app: &mut App, kind| {
        app.world_mut()
            .spawn((
                crate::arrows::Arrow {
                    vel: Vec3::ZERO,
                    kind,
                    stuck: true,
                    age: 0.0,
                },
                Transform::default(),
                ArrowLook,
            ))
            .id()
    };
    let a = spawn_arrow(&mut app, ArrowKind::Water);
    let b = spawn_arrow(&mut app, ArrowKind::Fire);
    run(&mut app, 1);
    let parts = app.world().resource::<ArrowAssets>().parts.clone().unwrap();
    for (e, kind) in [(a, ArrowKind::Water), (b, ArrowKind::Fire)] {
        assert!(app.world().get::<ArrowLook>(e).is_none());
        let children: Vec<Entity> = app.world().get::<Children>(e).unwrap().to_vec();
        assert_eq!(children.len(), 4, "shaft, head, nock and vanes");
        let meshes: Vec<Handle<Mesh>> = children
            .iter()
            .map(|c| app.world().get::<Mesh3d>(*c).unwrap().0.clone())
            .collect();
        let mut shared: Vec<Handle<Mesh>> = parts.body.iter().map(|(m, _)| m.clone()).collect();
        shared.push(parts.vanes.clone());
        assert_eq!(meshes, shared, "arrows share their meshes");
        let vanes = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(children[3])
            .unwrap();
        assert_eq!(vanes.0, parts.fletch[kind.index()]);
        assert!(
            app.world().get::<RenderLayers>(children[0]).is_none(),
            "world layer"
        );
    }
}

#[test]
fn everything_in_hand_is_rigid_and_on_the_viewmodel_layer() {
    let mut app = game_app();
    run(&mut app, 1);
    for equip in [Equip::Bow, Equip::Blackjack, Equip::Sword] {
        let root = root_of(&mut app, equip);
        let world = app.world();
        let parts = descendants(world, root);
        assert!(parts.len() >= 3, "{equip:?}");
        for e in &parts {
            if world.get::<Mesh3d>(*e).is_some() {
                assert_eq!(world.get::<RenderLayers>(*e), Some(&viewmodel_layers()));
                assert!(world.get::<NotShadowCaster>(*e).is_some());
            }
        }
        // Every mesh hung directly on the root moves with it unchanged.
        for e in world.get::<Children>(root).unwrap().to_vec() {
            if world.get::<Mesh3d>(e).is_some() && world.get::<BowString>(e).is_none() {
                assert_eq!(world.get::<Transform>(e), Some(&Transform::IDENTITY));
            }
        }
    }
    let mut lights = app
        .world_mut()
        .query_filtered::<(&RenderLayers, &ChildOf), With<ViewModelLight>>();
    let found: Vec<(RenderLayers, Entity)> = lights
        .iter(app.world())
        .map(|(l, c)| (l.clone(), c.parent()))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, viewmodel_layers());
    assert!(app.world().get::<PlayerCamera>(found[0].1).is_some());
}

#[test]
fn the_fill_lamp_follows_the_light_on_the_player() {
    let mut app = game_app();
    run(&mut app, 3);
    let illumination = app.world().resource::<PlayerExposure>().illumination;
    let intensity = app
        .world_mut()
        .query_filtered::<&PointLight, With<ViewModelLight>>()
        .single(app.world())
        .unwrap()
        .intensity;
    assert!(
        (intensity - fill_lumens(illumination)).abs() < 1e-5,
        "{intensity}"
    );
}

#[test]
fn a_pinned_bow_stays_at_full_draw() {
    let mut app = pinned_app(Equip::Bow, Pose::Draw);
    let inv = app.world().resource::<PlayerInventory>().0.clone();
    assert!(inv.bow);
    assert_eq!(inv.selected, Some(Equip::Bow));
    assert_eq!(inv.arrows[ArrowKind::Broadhead.index()], 1);
    assert!(app.world().resource::<ViewModelPin>().granted);
    // Choosing another weapon later is not undone by the pin.
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Sword);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.selected,
        Some(Equip::Sword)
    );
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Bow);
    run(&mut app, 30);
    let strings: Vec<(BowString, Transform)> = app
        .world_mut()
        .query::<(&BowString, &Transform)>()
        .iter(app.world())
        .map(|(s, t)| (*s, *t))
        .collect();
    assert_eq!(strings.len(), 2);
    for (s, t) in strings {
        assert_eq!(t, bar_between(tip(s.upper), nock(1.0)));
    }
    let (arrow, vis) = app
        .world_mut()
        .query_filtered::<(&Transform, &Visibility), With<NockedArrow>>()
        .single(app.world())
        .unwrap();
    assert_eq!(arrow.translation, arrow_seat(1.0));
    assert_eq!(*vis, Visibility::Inherited);
}

#[test]
fn a_pinned_blow_stays_in_the_middle_of_its_arc() {
    for equip in [Equip::Sword, Equip::Blackjack] {
        let mut app = pinned_app(equip, Pose::Swing);
        run(&mut app, 40);
        let root = root_of(&mut app, equip);
        let t = *app.world().get::<Transform>(root).unwrap();
        assert_eq!(t, held_pose(equip, pose::MID_SWING, 0.0, 0.0));
        assert_eq!(
            app.world().get::<Visibility>(root),
            Some(&Visibility::Inherited)
        );
        assert!(app.world().resource::<Hands>().swing <= SWING_TIME);
    }
    let mut app = pinned_app(Equip::Sword, Pose::Rest);
    app.world_mut().resource_mut::<Hands>().swing = SWING_TIME * 0.5;
    run(&mut app, 1);
    let root = root_of(&mut app, Equip::Sword);
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, 0.0, 0.0, 0.0))
    );
}

#[test]
fn the_nocked_arrow_shows_the_kind_that_will_fly() {
    let mut app = pinned_app(Equip::Bow, Pose::Rest);
    let parts = app.world().resource::<ArrowAssets>().parts.clone().unwrap();
    let vanes = |app: &mut App| {
        app.world_mut()
            .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<NockedVanes>>()
            .single(app.world())
            .unwrap()
            .0
            .clone()
    };
    assert_eq!(vanes(&mut app), parts.fletch[ArrowKind::Broadhead.index()]);
    {
        let mut inv = app.world_mut().resource_mut::<PlayerInventory>();
        inv.0.add_arrows(ArrowKind::Water, 2);
        inv.0.arrow_kind = ArrowKind::Water;
    }
    run(&mut app, 1);
    assert_eq!(vanes(&mut app), parts.fletch[ArrowKind::Water.index()]);
}

#[test]
fn without_a_palette_nothing_is_built() {
    let mut app = App::new();
    crate::add_headless_engine(&mut app).init_resource::<ArrowAssets>();
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    let arrow = app
        .world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: Vec3::ZERO,
                kind: ArrowKind::Blunt,
                stuck: false,
                age: 0.0,
            },
            ArrowLook,
        ))
        .id();
    app.world_mut().run_system_once(spawn_viewmodels).unwrap();
    app.world_mut().run_system_once(dress_arrows).unwrap();
    let models = app
        .world_mut()
        .query::<&ViewModel>()
        .iter(app.world())
        .count();
    assert_eq!(models, 0);
    assert!(app.world().get::<ArrowLook>(arrow).is_some());
    assert!(app.world().resource::<ArrowAssets>().parts.is_none());
}
