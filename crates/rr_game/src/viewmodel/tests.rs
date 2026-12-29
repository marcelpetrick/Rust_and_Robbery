// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the weapons in hand: spawning, pinning, posing and arrows.

use super::*;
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

fn pin(equip: Equip, pose: Pose) -> ViewModelPin {
    ViewModelPin {
        equip: Some(equip),
        pose: Some(pose),
        granted: false,
    }
}

#[test]
fn the_pin_follows_the_command_line() {
    use crate::cli::CutAt;
    let none = ViewModelPin::default();
    let actual = Blow::start(Equip::Sword, false);
    assert_eq!(none.blow(actual), actual);
    assert!((none.power(0.6) - 0.6).abs() < f32::EPSILON);
    assert!((none.steady(0.3, -1.0) - 0.3).abs() < f32::EPSILON);
    let cut = Stroke::Slash { from_right: true };
    let thrust = Stroke::Thrust { from_right: true };
    let sword = |pose| pin(Equip::Sword, pose).blow(actual);
    let blackjack = |pose| pin(Equip::Blackjack, pose).blow(None);
    assert_eq!(sword(Pose::Rest), None);
    assert_eq!(sword(Pose::Windup), Some(Blow::at(cut, SLASH_WIND_UP)));
    assert_eq!(sword(Pose::Swing), Some(Blow::at(cut, cut.contact())));
    assert_eq!(
        sword(Pose::Thrust),
        Some(Blow::at(thrust, thrust.contact()))
    );
    assert_eq!(blackjack(Pose::Rest), None);
    assert_eq!(
        blackjack(Pose::Windup),
        Some(Blow::at(Stroke::Cosh, COSH_RAISE))
    );
    assert_eq!(
        blackjack(Pose::Swing),
        Some(Blow::at(Stroke::Cosh, Stroke::Cosh.contact()))
    );
    for pose in [Pose::HalfDraw, Pose::Draw] {
        assert_eq!(pin(Equip::Bow, pose).blow(actual), None);
    }
    let power = |pose| pin(Equip::Bow, pose).power(0.7);
    assert!(power(Pose::Rest).abs() < f32::EPSILON);
    assert!((power(Pose::HalfDraw) - 0.5).abs() < f32::EPSILON);
    assert!((power(Pose::Draw) - 1.0).abs() < f32::EPSILON);
    // A cut pose holds a cut from its side that far through the fast arc:
    // its start is the wind-up, its middle the contact.
    let left = Stroke::Slash { from_right: false };
    let moment = |from_right, at| sword(Pose::Cut { from_right, at });
    assert_eq!(moment(true, CutAt::Start), sword(Pose::Windup));
    assert_eq!(moment(true, CutAt::Half), sword(Pose::Swing));
    assert_eq!(
        moment(false, CutAt::ThreeQuarters),
        Some(Blow::at(left, SLASH_WIND_UP + 0.75 * blow::SLASH_ARC))
    );
    assert_eq!(
        moment(false, CutAt::End),
        Some(Blow::at(left, SLASH_WIND_UP + blow::SLASH_ARC))
    );
    let cut_pose = Pose::Cut {
        from_right: false,
        at: CutAt::Quarter,
    };
    for pose in [Pose::Windup, Pose::Swing, Pose::Thrust, cut_pose] {
        assert!(pin(Equip::Sword, pose).power(0.7).abs() < f32::EPSILON);
    }
    assert!((pin(Equip::Bow, Pose::Draw).steady(0.3, -1.0) + 1.0).abs() < f32::EPSILON);
    let options =
        crate::cli::parse(["--equip", "bow", "--pose", "draw"].map(std::ffi::OsString::from))
            .unwrap();
    assert_eq!(
        ViewModelPin::from_options(&options),
        pin(Equip::Bow, Pose::Draw)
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
                    power: crate::arrows::FULL_DRAW,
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
        let burning = usize::from(kind == ArrowKind::Fire);
        assert_eq!(
            children.len(),
            4 + burning,
            "shaft, head, nock, vanes, fire"
        );
        let meshes: Vec<Handle<Mesh>> = children[..4]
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
        let lights: Vec<Entity> = descendants(app.world(), e)
            .into_iter()
            .filter(|c| app.world().get::<fire::FireLight>(*c).is_some())
            .collect();
        assert_eq!(lights.len(), burning, "{kind:?}");
        for l in lights {
            let light = app.world().get::<PointLight>(l).unwrap();
            assert!(!light.shadow_maps_enabled);
            assert_eq!(
                app.world().get::<RenderLayers>(l),
                Some(&RenderLayers::default())
            );
        }
    }
    // The fire flickers and its embers rise with time.
    let (light, ember) = {
        let world = app.world_mut();
        let l = world
            .query_filtered::<&PointLight, With<fire::FireLight>>()
            .iter(world)
            .next()
            .unwrap()
            .intensity;
        let e = world
            .query::<(&fire::Ember, &Transform)>()
            .iter(world)
            .find(|(m, _)| m.0 == 1)
            .map(|(_, t)| *t)
            .unwrap();
        (l, e)
    };
    let secs = app.world().resource::<Time>().elapsed_secs();
    assert!((light - fire::fire_lumens(secs)).abs() < 1e-3);
    assert_eq!(ember, fire::ember_transform(1, secs));
}

#[test]
fn fire_arrows_in_flight_carry_their_glow_until_it_burns_down_or_is_doused() {
    let mut app = game_app();
    let spawn = |app: &mut App, stuck: bool, at: Vec3| {
        app.world_mut()
            .spawn((
                crate::arrows::Arrow {
                    vel: Vec3::ZERO,
                    kind: ArrowKind::Fire,
                    stuck,
                    age: 0.0,
                    power: crate::arrows::FULL_DRAW,
                },
                Transform::from_translation(at),
                ArrowLook,
            ))
            .id()
    };
    let flying = spawn(&mut app, false, Vec3::new(0.0, 40.0, 0.0));
    let burnt = spawn(&mut app, true, Vec3::new(2.0, 0.0, 0.0));
    let doused = spawn(&mut app, true, Vec3::new(4.0, 0.0, 0.0));
    run(&mut app, 3);
    let glow = |app: &App, e: Entity| {
        descendants(app.world(), e)
            .into_iter()
            .filter(|c| {
                app.world().get::<fire::FireLight>(*c).is_some()
                    || app.world().get::<fire::Ember>(*c).is_some()
            })
            .collect::<Vec<Entity>>()
    };
    for e in [flying, burnt, doused] {
        assert_eq!(glow(&app, e).len(), 1 + fire::EMBERS);
    }
    // In flight it is the nocked arrow's light, and it moves with the arrow.
    let lamp = glow(&app, flying)
        .into_iter()
        .find(|c| app.world().get::<fire::FireLight>(*c).is_some())
        .unwrap();
    let light = *app.world().get::<PointLight>(lamp).unwrap();
    assert_eq!(light.color, fire::FIRE_COLOR);
    assert!((light.range - fire::FIRE_RANGE).abs() < f32::EPSILON);
    assert!(!light.shadow_maps_enabled);
    let secs = app.world().resource::<Time>().elapsed_secs();
    assert!((light.intensity - fire::fire_lumens(secs)).abs() < 1e-3);
    let start = app
        .world()
        .get::<GlobalTransform>(lamp)
        .unwrap()
        .translation();
    run(&mut app, 3);
    let arrow = *app.world().get::<Transform>(flying).unwrap();
    let now = app
        .world()
        .get::<GlobalTransform>(lamp)
        .unwrap()
        .translation();
    let expected = arrow.transform_point(fire::FIRE_TIP + Vec3::Y * fire::LIGHT_LIFT);
    assert!(now.abs_diff_eq(expected, 1e-4), "{now} vs {expected}");
    assert!(now.y < start.y - 1e-3, "{start} -> {now}");
    // A stuck arrow burns down; water puts one out at once. Either is then
    // used up (D10 of plan v0.10.0).
    app.world_mut()
        .get_mut::<crate::arrows::Arrow>(burnt)
        .unwrap()
        .age = crate::arrows::FIRE_BURN_AFTER_STICKING;
    app.world_mut()
        .entity_mut(doused)
        .insert(crate::arrows::Doused);
    run(&mut app, 1);
    assert_eq!(glow(&app, burnt).len(), 0);
    assert_eq!(glow(&app, doused).len(), 0);
    assert_eq!(glow(&app, flying).len(), 1 + fire::EMBERS);
    assert!(app.world().get_entity(burnt).is_err(), "burnt out, used up");
    assert!(app.world().get_entity(doused).is_err(), "put out, used up");
}

#[test]
fn the_string_and_the_horns_carry_tangents() {
    let mut app = game_app();
    run(&mut app, 1);
    let handles: Vec<Handle<Mesh>> = app
        .world_mut()
        .query_filtered::<&Mesh3d, Or<(With<BowString>, With<BowHorn>)>>()
        .iter(app.world())
        .map(|m| m.0.clone())
        .collect();
    assert_eq!(handles.len(), 4, "two string halves and two horns");
    let meshes = app.world().resource::<Assets<Mesh>>();
    for handle in &handles {
        let mesh = meshes.get(handle).unwrap();
        assert!(
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some(),
            "a lit mesh in hand needs tangents"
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
        // A gloved hand holds every weapon: the fine leather and its
        // stitches as fine detail, and the plain leather for the low preset.
        let gloves: Vec<Entity> = parts
            .iter()
            .copied()
            .filter(|e| world.get::<Glove>(*e).is_some())
            .collect();
        let hands = if equip == Equip::Bow { 2 } else { 1 };
        assert_eq!(gloves.len(), 3 * hands, "{equip:?} gloves");
        let fine = gloves
            .iter()
            .filter(|e| world.get::<FineDetail>(**e).is_some())
            .count();
        assert_eq!(fine, 2 * hands, "{equip:?} fine leather and stitches");
        let plain = gloves
            .iter()
            .filter(|e| world.get::<crate::graphics::PlainDetail>(**e).is_some())
            .count();
        assert_eq!(plain, hands, "{equip:?} plain leather");
        for e in &parts {
            if world.get::<Mesh3d>(*e).is_some() {
                assert_eq!(world.get::<RenderLayers>(*e), Some(&viewmodel_layers()));
                assert!(world.get::<NotShadowCaster>(*e).is_some());
            }
        }
        // Every mesh hung directly on the root moves with it unchanged,
        // gloves included, except the string and the horns, which follow
        // the bending limbs. The draw hand is no mesh: its glove hangs on
        // it and it follows the nock.
        for e in world.get::<Children>(root).unwrap().to_vec() {
            if world.get::<Mesh3d>(e).is_some()
                && world.get::<BowString>(e).is_none()
                && world.get::<BowHorn>(e).is_none()
            {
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
    // The sleeves hang on the camera, on the viewmodel layer, without
    // shadows: two bars for each arm, two arms for the bow.
    let mut bars = app
        .world_mut()
        .query::<(&ArmBar, &RenderLayers, &ChildOf, Has<NotShadowCaster>)>();
    let found: Vec<(ArmBar, bool)> = bars
        .iter(app.world())
        .map(|(b, l, c, flat)| {
            assert_eq!(*l, viewmodel_layers());
            assert!(app.world().get::<PlayerCamera>(c.parent()).is_some());
            (*b, flat)
        })
        .collect();
    assert_eq!(found.len(), 8);
    assert!(found.iter().all(|(_, flat)| *flat));
    for (equip, arms) in [(Equip::Bow, 2), (Equip::Blackjack, 1), (Equip::Sword, 1)] {
        let n = found.iter().filter(|(b, _)| b.equip == equip).count();
        assert_eq!(n, 2 * arms, "{equip:?}");
    }
}

#[test]
fn the_arms_follow_the_weapon_in_hand_and_the_draw_hand_the_nock() {
    for (equip, pose) in [
        (Equip::Sword, Pose::Swing),
        (Equip::Blackjack, Pose::Windup),
        (Equip::Bow, Pose::Draw),
        (Equip::Bow, Pose::HalfDraw),
    ] {
        let mut app = pinned_app(equip, pose);
        run(&mut app, 2);
        let view = shown_view(&app);
        let expected = hands::arms(equip, held_pose(equip, &view), &view);
        let bars: Vec<(ArmBar, Transform, Visibility)> = app
            .world_mut()
            .query::<(&ArmBar, &Transform, &Visibility)>()
            .iter(app.world())
            .map(|(b, t, v)| (*b, *t, *v))
            .collect();
        for (bar, t, vis) in bars {
            if bar.equip == equip {
                assert_eq!(vis, Visibility::Inherited, "{bar:?}");
                assert_eq!(t, expected[bar.arm].1[bar.bar], "{bar:?}");
            } else {
                assert_eq!(vis, Visibility::Hidden, "{bar:?} with {equip:?}");
            }
        }
        let draw = *app
            .world_mut()
            .query_filtered::<&Transform, With<DrawHand>>()
            .single(app.world())
            .unwrap();
        assert_eq!(draw, hands::draw_hand(view.power));
    }
    // With nothing in hand no arm shows.
    let mut app = game_app();
    run(&mut app, 2);
    let shown = app
        .world_mut()
        .query_filtered::<&Visibility, With<ArmBar>>()
        .iter(app.world())
        .filter(|v| **v != Visibility::Hidden)
        .count();
    assert_eq!(shown, 0);
}

#[test]
fn the_view_steps_with_a_thrust_stops_short_of_a_wall_and_comes_back() {
    use crate::level::StaticWorld;
    use crate::player::{PlayerState, aim_eye, camera_transform};
    // The camera as the player's eye puts it, and as it is shown.
    let seen = |app: &mut App| {
        let state = *app.world().resource::<PlayerState>();
        let world = app.world().resource::<StaticWorld>().collision.clone();
        let alpha = app.world().resource::<Time<Fixed>>().overstep_fraction();
        let eye = camera_transform(&state, &world, alpha);
        let rules = aim_eye(&state, &world);
        let shown = *app
            .world_mut()
            .query_filtered::<&Transform, With<PlayerCamera>>()
            .single(app.world())
            .unwrap();
        let stepped = app.world().resource::<step::ViewStep>().offset.length();
        (eye, rules, shown, stepped)
    };
    let mut app = pinned_app(Equip::Sword, Pose::Thrust);
    // Into the air the view does not step.
    run(&mut app, 30);
    assert_eq!(seen(&mut app).3, 0.0);
    // A standing guard 1.7 m ahead is in the thrust's reach, so the view
    // steps; a guard knocked out 0.6 m ahead is no limit to it.
    let (eye, _, shown, _) = seen(&mut app);
    let ahead = step::level_ahead(shown.rotation).unwrap();
    let ground = Vec3::new(eye.translation.x, 0.0, eye.translation.z);
    let guard = |state: rr_core::ai::AwarenessState, feet: Vec3| {
        let mut brain = rr_core::ai::Guard::new(
            rr_core::ai::GuardId(90),
            crate::bridge::v3(feet),
            Vec::new(),
            1,
        );
        brain.state = state;
        // Each guard has his own eyes, which the blow and the step read.
        let info = crate::guards::GuardInfo {
            name: "Kunz".to_string(),
            voice: crate::hud::VoiceId::Trainee,
            body: crate::guards::model::PROFESSIONAL,
            peg: None,
        };
        (
            crate::guards::GuardBrain(brain),
            info,
            Transform::from_translation(feet),
        )
    };
    let standing = app
        .world_mut()
        .spawn(guard(
            rr_core::ai::AwarenessState::Routine,
            ground + ahead * 1.7,
        ))
        .id();
    let downed = app
        .world_mut()
        .spawn(guard(
            rr_core::ai::AwarenessState::Unconscious,
            ground + ahead * 0.6,
        ))
        .id();
    run(&mut app, 30);
    let (eye, rules, shown, stepped) = seen(&mut app);
    let thrust = step::step_length(Stroke::Thrust { from_right: true });
    assert!(stepped > 0.1 && stepped <= thrust + 1e-5, "{stepped}");
    assert!(
        shown
            .translation
            .abs_diff_eq(eye.translation + ahead * stepped, 1e-4)
    );
    // The eye the rules aim and strike from stays where it was.
    assert!(rules.abs_diff_eq(eye.translation, 1e-4));
    // A wall 0.3 m ahead: the view backs off to 0.2 m short of it.
    let wall = eye.translation + ahead * 0.4;
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(crate::collision::Aabb::from_center(
            wall,
            Vec3::new(0.1, 1.0, 0.1),
        ));
    run(&mut app, 1);
    let (eye, _, shown, stepped) = seen(&mut app);
    assert!(stepped <= 0.1 + 1e-4, "{stepped}");
    assert!(
        shown
            .translation
            .abs_diff_eq(eye.translation + ahead * stepped, 1e-4)
    );
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .pop();
    // A dummy standing 0.6 m ahead stops the view 0.2 m short of its body;
    // knocked down, it no longer does.
    let feet = Vec3::new(eye.translation.x, 0.0, eye.translation.z) + ahead * 0.6;
    let dummy = app
        .world_mut()
        .spawn((
            crate::interact::Dummy::default(),
            Transform::from_translation(feet),
        ))
        .id();
    run(&mut app, 1);
    let (eye, _, _, stepped) = seen(&mut app);
    let room = step::step_room(eye.translation, ahead, &[], &[feet]);
    assert!(room < thrust && (room - 0.1).abs() < 0.01, "{room}");
    assert!((stepped - room).abs() < 1e-4, "{stepped}");
    app.world_mut()
        .get_mut::<crate::interact::Dummy>(dummy)
        .unwrap()
        .down = true;
    run(&mut app, 10);
    let (_, _, _, stepped) = seen(&mut app);
    assert!((stepped - thrust).abs() < 1e-4, "{stepped}");
    app.world_mut().despawn(dummy);
    // Woken, the guard 0.6 m ahead stops the view 0.2 m short of his body.
    app.world_mut()
        .get_mut::<crate::guards::GuardBrain>(downed)
        .unwrap()
        .0
        .state = rr_core::ai::AwarenessState::Suspicious;
    run(&mut app, 1);
    let (eye, _, _, stepped) = seen(&mut app);
    let guard_feet = *app.world().get::<Transform>(downed).unwrap();
    let room = step::step_room(eye.translation, ahead, &[], &[guard_feet.translation]);
    assert!(
        (stepped - room).abs() < 1e-4 && room < 0.11,
        "{stepped} {room}"
    );
    app.world_mut().despawn(downed);
    app.world_mut().despawn(standing);
    // Back at rest the step eases away, one frame at a time.
    app.insert_resource(pin(Equip::Sword, Pose::Rest));
    run(&mut app, 30);
    let (eye, _, shown, stepped) = seen(&mut app);
    assert_eq!(stepped, 0.0);
    assert!(shown.translation.abs_diff_eq(eye.translation, 1e-5));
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
        assert_eq!(t, bar_between(bent_tip(s.upper, 1.0), nock(1.0)));
    }
    let limbs: Vec<f32> = app
        .world_mut()
        .query::<&BowLimbs>()
        .iter(app.world())
        .map(|l| l.bend)
        .collect();
    assert_eq!(limbs, vec![1.0], "the limbs bent once, fully");
    let horns: Vec<(BowHorn, Vec3)> = app
        .world_mut()
        .query::<(&BowHorn, &Transform)>()
        .iter(app.world())
        .map(|(h, t)| (*h, t.translation))
        .collect();
    assert_eq!(horns.len(), 2);
    for (h, at) in horns {
        assert_eq!(at, bent_tip(h.upper, 1.0));
    }
    let (arrow, vis) = app
        .world_mut()
        .query_filtered::<(&Transform, &Visibility), With<NockedArrow>>()
        .single(app.world())
        .unwrap();
    assert_eq!(*arrow, nocked_arrow(1.0));
    assert_eq!(*vis, Visibility::Inherited);
    let vanes = *app
        .world_mut()
        .query_filtered::<&Transform, With<NockedVanes>>()
        .single(app.world())
        .unwrap();
    assert_eq!(vanes, nocked_vanes());
}

fn shown_view(app: &App) -> HeldView {
    let world = app.world();
    world.resource::<ViewModelPin>().view(
        world.resource::<Hands>(),
        world.resource::<Time>().elapsed_secs(),
    )
}

fn trail_shown(app: &mut App) -> bool {
    *app.world_mut()
        .query_filtered::<&Visibility, With<SwordTrail>>()
        .single(app.world())
        .unwrap()
        == Visibility::Inherited
}

/// The corners of the sword trail as it is drawn now.
fn trail_positions(app: &mut App) -> Option<bevy::mesh::VertexAttributeValues> {
    let mesh = app
        .world_mut()
        .query_filtered::<&Mesh3d, With<SwordTrail>>()
        .single(app.world())
        .unwrap()
        .0
        .clone();
    app.world()
        .resource::<Assets<Mesh>>()
        .get(&mesh)
        .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
        .cloned()
}

#[test]
fn a_pinned_blow_holds_its_pose_and_the_cut_shows_its_trail() {
    for (equip, pose, trail) in [
        (Equip::Sword, Pose::Swing, true),
        (Equip::Sword, Pose::Thrust, true),
        (Equip::Sword, Pose::Windup, false),
        (Equip::Blackjack, Pose::Swing, false),
        (Equip::Blackjack, Pose::Windup, false),
    ] {
        let mut app = pinned_app(equip, pose);
        run(&mut app, 40);
        let root = root_of(&mut app, equip);
        let t = *app.world().get::<Transform>(root).unwrap();
        let view = shown_view(&app);
        assert_eq!(view.blow, pin(equip, pose).blow(None), "{equip:?} {pose:?}");
        assert_eq!(t, held_pose(equip, &view), "{equip:?} {pose:?}");
        assert_eq!(
            app.world().get::<Visibility>(root),
            Some(&Visibility::Inherited)
        );
        assert_eq!(trail_shown(&mut app), trail, "{equip:?} {pose:?}");
    }
    let mut app = pinned_app(Equip::Sword, Pose::Rest);
    app.world_mut().resource_mut::<Hands>().blow = Blow::start(Equip::Sword, true);
    run(&mut app, 1);
    let root = root_of(&mut app, Equip::Sword);
    let rest = HeldView {
        secs: app.world().resource::<Time>().elapsed_secs(),
        ..HeldView::default()
    };
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, &rest))
    );
    assert!(!trail_shown(&mut app));
}

#[test]
fn the_trail_is_a_ribbon_that_fades_with_age_and_towards_the_hilt() {
    let cut = Stroke::Slash { from_right: false };
    let edges = swing::trail(cut, cut.contact());
    let mesh = trail_mesh(&edges);
    let n = edges.len();
    assert_eq!(mesh.count_vertices(), 2 * n);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("u32 indices");
    };
    assert_eq!(indices.len(), 6 * (n - 1));
    assert_eq!(&indices[..6], &[0, 1, 2, 1, 3, 2]);
    assert!(indices.iter().all(|i| (*i as usize) < 2 * n));
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("colours");
    };
    // Along the point the alpha of each edge; towards the hilt nothing.
    for (k, e) in edges.iter().enumerate() {
        assert!((colours[2 * k][3] - e.alpha).abs() < 1e-6);
        assert_eq!(colours[2 * k + 1][3], 0.0, "the hilt side fades out");
    }
    assert!(colours[2][3] < colours[0][3], "older edges fade");
    assert_eq!(colours[2 * n - 2][3], 0.0, "the tail fades out");
    let lone = trail_mesh(&edges[..1]);
    assert_eq!(lone.count_vertices(), 2);
    assert_eq!(lone.indices().map(Indices::len), Some(0));
    assert_eq!(trail_mesh(&[]).count_vertices(), 0);
}

#[test]
fn the_trail_is_lit_like_the_blade_and_never_brighter() {
    // The ribbon takes the fill lamp, the night ambient and the exposure
    // like the sword, so it darkens with the blade at night. It is matt,
    // without a highlight, and no lighter than the blade's silver, and it
    // is added to the picture: it can only add light, at most TRAIL_ALPHA
    // of what such a surface shows, and never lays a shadow over a lit
    // wall.
    let m = trail_material();
    assert!(!m.unlit);
    assert_eq!(m.alpha_mode, AlphaMode::Add);
    assert_eq!(m.metallic, 0.0);
    assert_eq!(m.reflectance, 0.0);
    assert_eq!(m.perceptual_roughness, 1.0);
    assert_eq!(m.emissive, LinearRgba::BLACK);
    assert!(!m.fog_enabled);
    // Both faces are drawn with the normal towards the eye: a double
    // sided material would turn it away on the back face, and the back
    // face is the one seen in a cut from the left.
    assert_eq!(m.cull_mode, None);
    assert!(!m.double_sided);
    let silver = crate::textures::craft::SILVER;
    let blade = Color::srgb_u8(
        ((silver >> 16) & 0xFF) as u8,
        ((silver >> 8) & 0xFF) as u8,
        (silver & 0xFF) as u8,
    )
    .to_linear();
    let trail = TRAIL_COLOR.to_linear();
    assert!(trail.red <= blade.red && trail.green <= blade.green && trail.blue <= blade.blue);
    let mesh = trail_mesh(&swing::trail(
        Stroke::Slash { from_right: true },
        Stroke::Slash { from_right: true }.contact(),
    ));
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("normals");
    };
    assert!(normals.iter().all(|n| Vec3::from_array(*n) == Vec3::Z));
}

#[test]
fn a_cut_swings_the_sword_lays_a_trail_and_kicks_the_view() {
    let mut app = pinned_app(Equip::Sword, Pose::Rest);
    app.world_mut().resource_mut::<ViewModelPin>().pose = None;
    let blow = Blow::at(Stroke::Slash { from_right: true }, 0.2);
    {
        let mut hands = app.world_mut().resource_mut::<Hands>();
        hands.blow = Some(blow);
        hands.shown.start(Some(blow));
    }
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    run(&mut app, 1);
    assert!(trail_shown(&mut app));
    let root = root_of(&mut app, Equip::Sword);
    let view = shown_view(&app);
    assert_eq!(view.blow, Some(blow));
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, &view))
    );
    let camera = app
        .world_mut()
        .query_filtered::<&Transform, With<PlayerCamera>>()
        .single(app.world())
        .unwrap()
        .rotation;
    let state = *app.world().resource::<crate::player::PlayerState>();
    let world = app.world().resource::<crate::level::StaticWorld>();
    let plain = crate::player::camera_transform(&state, &world.collision, 0.0).rotation;
    let kicked = plain * kick_rotation(&app.world().resource::<Hands>().shown);
    assert!(camera.angle_between(kicked) < 1e-3, "{camera:?} {kicked:?}");
    assert!(camera.angle_between(plain) > 0.005, "the view kicks");
    assert_eq!(kick_rotation(&Shown::default()), Quat::IDENTITY);
    // A cut with the sword out of hand leaves no trail.
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Blackjack);
    run(&mut app, 1);
    assert!(!trail_shown(&mut app));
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
    crate::add_headless_engine(&mut app)
        .init_resource::<ArrowAssets>()
        .init_resource::<fire::FireAssets>();
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    let arrow = app
        .world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: Vec3::ZERO,
                kind: ArrowKind::Blunt,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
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

fn glow_shown(app: &mut App) -> bool {
    *app.world_mut()
        .query_filtered::<&Visibility, With<NockedFire>>()
        .single(app.world())
        .unwrap()
        == Visibility::Inherited
}

#[test]
fn a_nocked_fire_arrow_glows_and_lights_the_archer() {
    let mut app = pinned_app(Equip::Bow, Pose::Rest);
    run(&mut app, 4);
    assert!(!glow_shown(&mut app));
    let before = app.world().resource::<PlayerExposure>().illumination;
    {
        let mut inv = app.world_mut().resource_mut::<PlayerInventory>();
        inv.0.add_arrows(ArrowKind::Fire, 2);
        inv.0.select_arrow(ArrowKind::Fire).unwrap();
    }
    run(&mut app, 4);
    assert!(glow_shown(&mut app));
    let lit = app.world().resource::<PlayerExposure>().illumination;
    let fire = rr_core::stealth::FIRE_ARROW_LIGHT;
    assert!(
        (lit - (before + fire).min(1.0)).abs() < 1e-4,
        "{before} -> {lit}"
    );
    let light = app
        .world_mut()
        .query_filtered::<(&PointLight, &RenderLayers), With<fire::FireLight>>()
        .iter(app.world())
        .map(|(l, r)| (l.shadow_maps_enabled, r.clone()))
        .next()
        .unwrap();
    assert_eq!(light, (false, fire::nocked_light_layers()));
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Sword);
    run(&mut app, 4);
    let away = app.world().resource::<PlayerExposure>().illumination;
    assert!((away - before).abs() < 1e-4, "{away}");
}

#[test]
fn the_limbs_ring_after_a_shot_and_settle() {
    let mut app = pinned_app(Equip::Bow, Pose::Rest);
    app.world_mut().resource_mut::<ViewModelPin>().pose = None;
    app.world_mut().resource_mut::<Hands>().since_release = 0.0;
    run(&mut app, 2);
    let view = shown_view(&app);
    assert!(view.since_release > 0.0);
    let bend = bow_bend(&view);
    assert!(bend.abs() > BEND_STEP, "ringing: {bend}");
    let limbs = |app: &mut App| {
        app.world_mut()
            .query::<&BowLimbs>()
            .single(app.world())
            .unwrap()
            .bend
    };
    assert!((limbs(&mut app) - bend).abs() <= BEND_STEP);
    let nocked = |app: &mut App| {
        *app.world_mut()
            .query_filtered::<&Visibility, With<NockedArrow>>()
            .single(app.world())
            .unwrap()
    };
    assert_eq!(nocked(&mut app), Visibility::Hidden, "taking a new arrow");
    run(&mut app, 60);
    assert!(limbs(&mut app).abs() <= BEND_STEP, "settled");
    assert_eq!(nocked(&mut app), Visibility::Inherited);
}

#[test]
fn the_string_is_a_thin_cord_served_at_the_nock() {
    // Picture review of v0.9.0: about 2.5 mm thick, the serving a little
    // thicker over the last 7 % towards the nock (+0.5).
    const {
        assert!((2.0 * STRING_RADIUS - 0.0025).abs() < 1e-6);
        assert!(SERVING_RADIUS > STRING_RADIUS && SERVING_RADIUS < 2.0 * STRING_RADIUS);
    }
    let mesh = string_half_mesh();
    let mut seen = (false, false);
    for p in &mesh.positions {
        let r = Vec2::new(p[0], p[2]).length();
        if r < 1e-6 {
            continue;
        }
        if p[1] > 0.5 - SERVING_SHARE + 1e-4 {
            assert!((r - SERVING_RADIUS).abs() < 1e-6, "{p:?}");
            seen.0 = true;
        } else if p[1] < 0.5 - SERVING_SHARE - 0.01 + 1e-4 {
            assert!((r - STRING_RADIUS).abs() < 1e-6, "{p:?}");
            seen.1 = true;
        }
    }
    assert_eq!(seen, (true, true));
}

#[test]
fn the_bow_arm_carries_its_bracer() {
    let mut app = pinned_app(Equip::Bow, Pose::Rest);
    run(&mut app, 2);
    // The sleeves carry nothing; the bracer has a holder of its own under
    // the camera, unscaled, shown with the bow only.
    let bars: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ArmBar>>()
        .iter(app.world())
        .collect();
    for e in bars {
        assert_eq!(descendants(app.world(), e), Vec::<Entity>::new());
    }
    let (holder, pose, shown) = app
        .world_mut()
        .query_filtered::<(Entity, &Transform, &Visibility), With<Bracer>>()
        .single(app.world())
        .map(|(e, t, v)| (e, *t, *v))
        .unwrap();
    assert_eq!(pose.scale, Vec3::ONE);
    assert_eq!(shown, Visibility::Inherited);
    let parts = descendants(app.world(), holder);
    assert_eq!(parts.len(), 4);
    for c in parts {
        assert_eq!(
            app.world().get::<RenderLayers>(c),
            Some(&viewmodel_layers())
        );
        assert_eq!(app.world().get::<Transform>(c), Some(&Transform::IDENTITY));
    }
    let bracer = bracer_model();
    for mat in [Mat::Leather, Mat::LeatherDark, Mat::Iron, Mat::Cord] {
        assert!(bracer.uses(mat), "{mat:?}");
    }
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(Equip::Sword);
    run(&mut app, 1);
    let shown = *app
        .world_mut()
        .query_filtered::<&Visibility, With<Bracer>>()
        .single(app.world())
        .unwrap();
    assert_eq!(shown, Visibility::Hidden);
}

/// Vertices of every mesh under the camera drawn with `mat`, outside the
/// weapon models and the gloves, in the world.
fn loose_parts_seen(app: &mut App, mat: Mat) -> Vec<Vec3> {
    let wanted = app.world().resource::<GameMaterials>().get(mat);
    let camera = app
        .world_mut()
        .query_filtered::<Entity, With<PlayerCamera>>()
        .single(app.world())
        .unwrap();
    let under: std::collections::HashSet<Entity> =
        descendants(app.world(), camera).into_iter().collect();
    let held: std::collections::HashSet<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<ViewModel>>()
        .iter(app.world())
        .collect::<Vec<_>>()
        .into_iter()
        .flat_map(|root| descendants(app.world(), root))
        .collect();
    let parts: Vec<(Handle<Mesh>, GlobalTransform)> = app
        .world_mut()
        .query_filtered::<(
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &GlobalTransform,
        ), Without<Glove>>()
        .iter(app.world())
        .filter(|(e, _, m, _)| m.0 == wanted && under.contains(e) && !held.contains(e))
        .map(|(_, mesh, _, g)| (mesh.0.clone(), *g))
        .collect();
    let meshes = app.world().resource::<Assets<Mesh>>();
    parts
        .into_iter()
        .flat_map(|(mesh, g)| {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = meshes
                .get(&mesh)
                .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
            else {
                return Vec::new();
            };
            ps.iter()
                .map(|p| g.transform_point(Vec3::from_array(*p)))
                .collect()
        })
        .collect()
}

/// The two groups of `points` along `axis` (split at the middle of their
/// range), each with its length along it.
fn two_lengths(points: &[Vec3], axis: Vec3) -> [f32; 2] {
    let along: Vec<f32> = points.iter().map(|p| p.dot(axis)).collect();
    let (lo, hi) = along
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), a| (l.min(*a), h.max(*a)));
    let mid = f32::midpoint(lo, hi);
    let span = |keep: &dyn Fn(f32) -> bool| {
        let (l, h) = along
            .iter()
            .filter(|a| keep(**a))
            .fold((f32::MAX, f32::MIN), |(l, h), a| (l.min(*a), h.max(*a)));
        h - l
    };
    [span(&|a| a < mid), span(&|a| a >= mid)]
}

#[test]
fn the_bracer_keeps_its_size_in_the_world() {
    // Review 2, #1: the bracer hung under the forearm sleeve, which is
    // stretched to the forearm's length, so every size along the arm shrank
    // to about a quarter. Measured in the world, each strap is 12 mm wide
    // and each buckle 18 mm tall along the arm, at rest and fully drawn.
    for pose in [Pose::Rest, Pose::Draw] {
        let mut app = pinned_app(Equip::Bow, pose);
        run(&mut app, 2);
        let forearm = app
            .world_mut()
            .query::<(&ArmBar, &GlobalTransform)>()
            .iter(app.world())
            .find(|(b, _)| {
                **b == ArmBar {
                    equip: Equip::Bow,
                    arm: 0,
                    bar: 0,
                }
            })
            .map(|(_, g)| g.affine().transform_vector3(Vec3::Y).normalize())
            .unwrap();
        let straps = loose_parts_seen(&mut app, Mat::LeatherDark);
        for width in two_lengths(&straps, forearm) {
            assert!(
                (width - 0.012).abs() < 0.0003,
                "{pose:?}: a strap {width} m wide"
            );
        }
        let buckles = loose_parts_seen(&mut app, Mat::Iron);
        for height in two_lengths(&buckles, forearm) {
            assert!(
                (height - 0.018).abs() < 0.001,
                "{pose:?}: a buckle {height} m tall"
            );
        }
    }
}

#[test]
fn a_cut_that_kills_as_it_begins_still_steps_at_30_and_60_fps() {
    // Review 3, #5: the step decides in the frame the cut begins, after
    // the blow of that frame has landed. A guard whose body reaches over
    // the edge where the cut begins is struck in that very frame; the step
    // still aims at him, though he is dead by then.
    use crate::player::{GameCommand, PlayerState};
    use crate::testing::{command, place};
    for fps in [30.0, 60.0] {
        let mut app = game_app();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / fps),
        ));
        {
            let mut inventory = app.world_mut().resource_mut::<PlayerInventory>();
            inventory.0.sword = true;
            inventory.0.selected = Some(Equip::Sword);
        }
        let (guard, at) = app
            .world_mut()
            .query::<(Entity, &crate::guards::GuardBrain, &Transform)>()
            .iter(app.world())
            .map(|(e, _, t)| (e, t.translation))
            .next()
            .unwrap();
        // From behind him, 1.2 m east, with the guard 55° right of the
        // view: the cut from the right begins at 50°, and his body reaches
        // 14.5° beyond his centre (Q72).
        let feet = Vec3::new(at.x + 1.2, at.y, at.z);
        let height = app.world().resource::<PlayerState>().eye_height;
        let a = 55_f32.to_radians();
        let look = Vec3::new(-a.cos(), 0.0, a.sin());
        place(&mut app, feet, feet + Vec3::Y * height + look * 3.0);
        command(&mut app, GameCommand::Primary);
        let mut aim = None;
        for _ in 0..20 {
            run(&mut app, 1);
            let brain = &app
                .world()
                .get::<crate::guards::GuardBrain>(guard)
                .unwrap()
                .0;
            if brain.state.is_incapacitated() {
                aim = app.world().resource::<step::ViewStep>().seen.map(|s| s.aim);
                break;
            }
        }
        assert!(
            matches!(aim, Some(step::Aim::At { target, .. }) if target == guard),
            "{fps} fps: {aim:?}"
        );
        run(&mut app, 2);
        let stepped = app.world().resource::<step::ViewStep>().offset.length();
        assert!(stepped > 0.0, "{fps} fps");
    }
}

#[test]
fn the_gloves_show_one_skin_from_the_frame_they_are_spawned() {
    // Review 3, #6: each glove piece comes with the visibility of the
    // preset in use, so the fine and the plain skin never show together,
    // not even before the preset is applied.
    use crate::graphics::{GraphicsQuality, PlainDetail, settings};
    for quality in GraphicsQuality::ALL {
        let mut app = game_app();
        app.insert_resource(quality);
        let camera = app
            .world_mut()
            .spawn((PlayerCamera, Transform::default()))
            .id();
        app.world_mut().run_system_once(spawn_viewmodels).unwrap();
        let fine = settings(quality).fine_detail;
        let world = app.world();
        // Review 3, #4: the leather is tinted for the mean colour of the
        // leather texture the palette holds.
        let tint = glove::leather_tint(glove::leather_mean(world.resource::<GameMaterials>()));
        let materials = world.resource::<Assets<StandardMaterial>>();
        let (mut shown, mut hidden) = (0, 0);
        for part in descendants(world, camera) {
            if world.get::<Glove>(part).is_none() {
                continue;
            }
            let plain = world.get::<PlainDetail>(part).is_some();
            if plain {
                let leather = &world
                    .get::<MeshMaterial3d<StandardMaterial>>(part)
                    .unwrap()
                    .0;
                assert_eq!(materials.get(leather).unwrap().base_color, tint);
            }
            let expected = if fine == plain {
                hidden += 1;
                Visibility::Hidden
            } else {
                shown += 1;
                Visibility::Inherited
            };
            assert_eq!(
                world.get::<Visibility>(part),
                Some(&expected),
                "{quality:?}"
            );
        }
        // Four hands: each a fine leather with its stitches and a plain one.
        let (on, off) = if fine { (8, 4) } else { (4, 8) };
        assert_eq!((shown, hidden), (on, off), "{quality:?}");
    }
}

/// The old blows a press at the gate or later can meet, each with the side
/// of the next cut (cuts alternate). The gate opens 0.55 s after the last
/// press. A thrust that hit still stands at its contact then (0.51 s after
/// the press, plus the 65 ms stop); one that missed is at 0.37 s. A held
/// cut is at 0.305 s or later, with or without a stop, and a cosh at
/// 0.485 s or later. Each is sampled from there to its end.
fn blows_a_gate_can_meet() -> Vec<(Equip, Blow, bool)> {
    let steps = |from: f32, to: f32| {
        let n = ((to - from) / 0.005).round() as usize;
        (0..n).map(move |i| from + i as f32 * 0.005)
    };
    let mut old = Vec::new();
    for side in [true, false] {
        let thrust = Stroke::Thrust { from_right: side };
        let slash = Stroke::Slash { from_right: side };
        old.extend(
            steps(thrust.contact(), thrust.length())
                .map(|t| (Equip::Sword, Blow::at(thrust, t), !side)),
        );
        old.extend(steps(0.305, slash.length()).map(|t| (Equip::Sword, Blow::at(slash, t), !side)));
    }
    old.extend(
        steps(0.485, Stroke::Cosh.length())
            .map(|t| (Equip::Blackjack, Blow::at(Stroke::Cosh, t), true)),
    );
    old
}

#[test]
fn a_blow_started_during_the_recovery_starts_from_the_current_pose() {
    use self::blow::BLEND;
    let frame = 1.0 / 144.0;
    let view = |s: &Shown| HeldView {
        blow: s.blow,
        from: s.from,
        ..HeldView::default()
    };
    let mut worst = (0.0_f32, None);
    for (equip, old, from_right) in blows_a_gate_can_meet() {
        // The old blow stands where the gate finds it, its kick still
        // showing.
        let mut shown = Shown {
            blow: Some(old),
            ..Shown::default()
        };
        let before = held_pose(equip, &view(&shown));
        let kick_before = kick_rotation(&shown);
        let mut rule = Blow::start(equip, from_right).unwrap();
        shown.start(Some(rule));
        assert_eq!(held_pose(equip, &view(&shown)), before, "{old:?}: no jump");
        assert_eq!(kick_rotation(&shown), kick_before, "{old:?}");
        let mut last = before.translation;
        let mut fastest = 0.0_f32;
        let mut frames = 0;
        while shown.from.is_some() {
            rule.advance(frame, false);
            shown.follow(Some(&rule), frame);
            let now = held_pose(equip, &view(&shown)).translation;
            fastest = fastest.max(now.distance(last) / frame);
            last = now;
            frames += 1;
        }
        assert_eq!(frames, (BLEND / frame).ceil() as usize, "{old:?}");
        let own = |t: f32| {
            held_pose(
                equip,
                &HeldView {
                    blow: Some(Blow::at(rule.stroke, t)),
                    ..HeldView::default()
                },
            )
            .translation
        };
        let wind_up = (1..=(rule.stroke.fast_start() / frame) as usize)
            .map(|i| own(i as f32 * frame).distance(own((i - 1) as f32 * frame)) / frame)
            .fold(0.0_f32, f32::max);
        if fastest / wind_up > worst.0 {
            worst = (fastest / wind_up, Some(old));
        }
        // Then it is the new blow alone, and so is the kick.
        assert_eq!(shown.from, None);
        assert_eq!(
            held_pose(equip, &view(&shown)),
            held_pose(
                equip,
                &HeldView {
                    blow: Some(rule),
                    ..HeldView::default()
                }
            )
        );
        assert_eq!(kick_rotation(&shown), Quat::IDENTITY, "{old:?}");
    }
    // While it eases in, the hand moves no faster than 1.5 times the
    // fastest moment of the new blow's own wind-up.
    assert!(worst.0 <= 1.5, "{worst:?}");
    // A pinned pose never eases: it shows its own pose at once.
    let mut hands = Hands::default();
    hands.shown.start(Some(Blow::at(Stroke::Cosh, 0.4)));
    hands.shown.start(Blow::start(Equip::Blackjack, true));
    assert!(hands.shown.from.is_some());
    assert_eq!(
        ViewModelPin::default().view(&hands, 0.0).from,
        hands.shown.from
    );
    assert_eq!(
        pin(Equip::Blackjack, Pose::Swing).view(&hands, 0.0).from,
        None
    );
}

#[test]
fn the_drawn_sword_and_the_kick_stand_still_while_a_hit_stops() {
    use self::blow::HIT_STOP;
    // A cut into the training dummy, unpinned: from the frame it lands the
    // drawn sword, its trail and the view's kick stand for 65 ms while the
    // rules' blow runs on.
    let mut app = pinned_app(Equip::Sword, Pose::Rest);
    app.world_mut().resource_mut::<ViewModelPin>().pose = None;
    let dummy = app
        .world()
        .resource::<crate::level::blueprint::LevelLayout>()
        .dummy;
    crate::testing::place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, 1.2),
        dummy + Vec3::Y * 1.2,
    );
    run(&mut app, 2);
    let root = root_of(&mut app, Equip::Sword);
    crate::testing::command(&mut app, crate::player::GameCommand::Primary);
    let mut frames = Vec::new();
    for _ in 0..40 {
        run(&mut app, 1);
        let hands = *app.world().resource::<Hands>();
        let view = shown_view(&app);
        assert_eq!(view.blow, hands.shown.blow);
        assert_eq!(
            app.world().get::<Transform>(root),
            Some(&held_pose(Equip::Sword, &view))
        );
        let camera = app
            .world_mut()
            .query_filtered::<&Transform, With<PlayerCamera>>()
            .single(app.world())
            .unwrap()
            .rotation;
        let state = *app.world().resource::<crate::player::PlayerState>();
        let world = app.world().resource::<crate::level::StaticWorld>();
        let plain = crate::player::camera_transform(&state, &world.collision, 0.0).rotation;
        frames.push((hands, camera, plain, trail_positions(&mut app)));
    }
    let landed = frames
        .iter()
        .position(|(h, ..)| h.shown.landed)
        .expect("the cut lands");
    let drawn = frames[landed].0.shown.blow.unwrap();
    assert_eq!(
        Some(drawn),
        frames[landed].0.blow,
        "the frame that lands shows it"
    );
    let still = (HIT_STOP * 60.0).floor() as usize;
    let drawn_trail = trail_mesh(&swing::trail(drawn.stroke, drawn.t));
    let drawn_trail = drawn_trail.attribute(Mesh::ATTRIBUTE_POSITION);
    for (h, camera, plain, trail) in &frames[landed + 1..=landed + still] {
        assert_eq!(h.shown.blow, Some(drawn), "the drawing stands");
        let rules = h.blow.unwrap();
        assert!(rules.t > drawn.t, "the rules run on");
        // The camera and the trail show the drawn blow, not the rules'.
        let kicked = *plain * kick_rotation(&h.shown);
        assert!(camera.abs_diff_eq(kicked, 1e-5), "{camera:?} {kicked:?}");
        assert_eq!(kicked, *plain * kick_rotation(&frames[landed].0.shown));
        let by_rules = *plain
            * kick_rotation(&Shown {
                blow: Some(rules),
                ..Shown::default()
            });
        assert!(
            camera.angle_between(by_rules) > 2e-3,
            "{camera:?} {by_rules:?}"
        );
        assert_eq!(trail.as_ref(), drawn_trail);
        let ruled_trail = trail_mesh(&swing::trail(rules.stroke, rules.t));
        assert_ne!(
            trail.as_ref(),
            ruled_trail.attribute(Mesh::ATTRIBUTE_POSITION)
        );
    }
    assert!(frames[landed + still + 1].0.shown.blow.unwrap().t > drawn.t);
}

#[test]
fn the_saved_block_lifts_the_sword_in_hand_and_lets_it_down() {
    use crate::viewmodel::block::BlockView;
    let mut app = game_app();
    {
        let mut inventory = app.world_mut().resource_mut::<PlayerInventory>();
        inventory.0.sword = true;
        inventory.0.selected = Some(Equip::Sword);
    }
    run(&mut app, 2);
    // The block rises from the held button (`vitals::block`).
    let cancel = |app: &mut App, on: bool| {
        app.world_mut()
            .resource_mut::<crate::input::VirtualInput>()
            .set(crate::input::Action::Cancel, on);
    };
    cancel(&mut app, true);
    run(&mut app, 1);
    assert!(app.world().resource::<PlayerBlock>().0.raised);
    let lift = app.world().resource::<BlockLift>().0;
    assert!(
        lift > 0.0 && lift < 1.0,
        "it rises over several frames: {lift}"
    );
    // A sixtieth of a second a frame: fully up within 0.15 s.
    run(&mut app, 9);
    assert_eq!(app.world().resource::<BlockLift>().0, 1.0);
    let up = app.world().resource::<PlayerBlock>().0;
    let root = root_of(&mut app, Equip::Sword);
    let raised = HeldView {
        block: BlockView::from_block(&up, 1.0),
        ..shown_view(&app)
    };
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, &raised))
    );
    cancel(&mut app, false);
    // Fully down within 0.12 s and a frame.
    run(&mut app, 9);
    assert_eq!(app.world().resource::<BlockLift>().0, 0.0);
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, &shown_view(&app)))
    );
}

#[test]
fn a_pinned_pose_shows_no_block() {
    let mut app = pinned_app(Equip::Sword, Pose::Rest);
    app.world_mut()
        .resource_mut::<crate::input::VirtualInput>()
        .set(crate::input::Action::Cancel, true);
    run(&mut app, 20);
    assert!(app.world().resource::<PlayerBlock>().0.raised);
    assert_eq!(app.world().resource::<BlockLift>().0, 1.0);
    let root = root_of(&mut app, Equip::Sword);
    assert_eq!(
        app.world().get::<Transform>(root),
        Some(&held_pose(Equip::Sword, &shown_view(&app)))
    );
}
