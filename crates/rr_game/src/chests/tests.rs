// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::bridge::v3;
use crate::bridge::vec3;
use crate::guards::GuardBrain;
use crate::hud::Notice;
use crate::input::VirtualInput;
use crate::level::StaticWorld;
use crate::models::build;
use crate::testing::{command, game_app, place, run};
use bevy::ecs::system::RunSystemOnce;
use rr_core::ai::AwarenessState;
use rr_core::campaign::MissionId;
use rr_core::chest::OpenStyle;
use rr_core::inventory::{FOOD_STACK_LIMIT, InventoryError};
use rr_core::stealth::{NoiseEvent, NoiseKind};
use std::f32::consts::FRAC_PI_2;

const SHED_CHEST: Vec3 = Vec3::new(-16.4, 0.3, -14.325);

fn coins() -> ItemKind {
    ItemKind::Loot {
        name: "Benedikt's Rainy-Day Coins".to_owned(),
        value: 8,
    }
}

fn bread() -> ItemKind {
    ItemKind::Food(FoodKind::Bread)
}

fn shed_chest(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<TreasureChest>>()
        .single(app.world())
        .unwrap()
}

fn chest_of(app: &App, e: Entity) -> Chest {
    app.world().get::<TreasureChest>(e).unwrap().chest.clone()
}

fn set_state(app: &mut App, e: Entity, state: ChestState) {
    app.world_mut()
        .get_mut::<TreasureChest>(e)
        .unwrap()
        .chest
        .state = state;
}

/// Stands in front of the shed chest, looking at its lid.
fn face_chest(app: &mut App) {
    place(
        app,
        Vec3::new(-16.4, 0.0, -13.3),
        SHED_CHEST + Vec3::Y * 0.2,
    );
}

fn label(app: &App) -> Option<String> {
    app.world().resource::<Focus>().label.clone()
}

fn notice(app: &App) -> String {
    app.world().resource::<Notice>().text.clone()
}

/// Runs `frames` updates and returns every chest-lid noise made.
fn lid_noises(app: &mut App, frames: usize) -> Vec<NoiseEvent> {
    let mut out = Vec::new();
    for _ in 0..frames {
        app.update();
        // Read without draining: the guards hear it on the next fixed step.
        out.extend(
            app.world()
                .resource::<Messages<Noise>>()
                .iter_current_update_messages()
                .map(|n| n.0)
                .filter(|n| n.kind == NoiseKind::ChestLid),
        );
    }
    out
}

/// Puts Gerald in the shed, standing still and blindfolded, so only his
/// ears can give the thief away.
fn gerald_in_the_shed(app: &mut App) -> Entity {
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let feet = Vec3::new(-13.0, 0.0, -12.0);
    let eye = feet + Vec3::Y * 1.6;
    let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    brain.0.pos = v3(eye);
    brain.0.facing = v3(Vec3::X);
    brain.0.patrol = vec![v3(feet)];
    brain.0.params.view_distance = 0.0;
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = feet;
    g
}

/// Forgets whatever Gerald heard while the thief was put in place.
fn calm_down(app: &mut App, g: Entity) {
    let mut brain = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    brain.0.state = AwarenessState::Routine;
    brain.0.suspicion = 0.0;
    brain.0.last_known = None;
    brain.0.state_timer = 0.0;
}

fn gerald(app: &App, g: Entity) -> rr_core::ai::Guard {
    app.world().get::<GuardBrain>(g).unwrap().0.clone()
}

#[test]
fn labels_name_items_and_values() {
    assert_eq!(
        item_label(&coins()),
        "Benedikt's Rainy-Day Coins - 8 crowns"
    );
    let letter = ItemKind::Loot {
        name: "Liebesbrief 💌".to_owned(),
        value: 0,
    };
    assert_eq!(item_label(&letter), "Liebesbrief 💌");
    assert_eq!(item_label(&ItemKind::Food(FoodKind::Apple)), "an apple");
    assert_eq!(item_label(&bread()), "the bread");
    assert_eq!(item_label(&ItemKind::Food(FoodKind::Cheese)), "the cheese");
    assert_eq!(
        item_label(&ItemKind::Food(FoodKind::RoastChicken)),
        "the roast chicken"
    );
    assert_eq!(item_label(&ItemKind::Bow), "something");
}

#[test]
fn chest_prompts_follow_the_state() {
    let mut c = Chest::new("c", vec![bread(), coins()], 1.0);
    assert_eq!(
        chest_label("the chest", &c).as_deref(),
        Some("Open the chest (hold: quietly)")
    );
    let locked = c.clone().locked("k");
    assert_eq!(
        chest_label("the chest", &locked).as_deref(),
        Some("Open the chest (locked)")
    );
    c.state = ChestState::Opening {
        progress: 0.3,
        style: Some(OpenStyle::Fast),
    };
    assert_eq!(chest_label("the chest", &c), None);
    c.state = ChestState::Open;
    assert_eq!(
        chest_label("the chest", &c).as_deref(),
        Some("Take the bread")
    );
    c.picked = true;
    assert_eq!(
        chest_label("the chest", &c).as_deref(),
        Some("Take all (2)")
    );
    c.contents.clear();
    assert_eq!(
        chest_label("the chest", &c).as_deref(),
        Some("Look in the chest")
    );
}

#[test]
fn took_lines_list_items_and_refusals() {
    let full = InventoryError::StackFull {
        item: bread(),
        limit: 5,
    };
    let both = Taken {
        items: vec![coins(), ItemKind::Food(FoodKind::Apple)],
        refused: vec![full.clone()],
    };
    assert_eq!(
        took_line(&both),
        "Took Benedikt's Rainy-Day Coins - 8 crowns, an apple. No room: you cannot carry more than 5"
    );
    let none = Taken {
        items: Vec::new(),
        refused: vec![full.clone()],
    };
    assert_eq!(took_line(&none), "No room: you cannot carry more than 5");
    let one = Taken {
        items: vec![bread()],
        refused: Vec::new(),
    };
    assert_eq!(took_line(&one), "Took the bread");
    assert_eq!(take_press(Ok(bread())), Some(Press::Took(one)));
    assert_eq!(
        take_press(Err(TakeError::Refused(full))),
        Some(Press::Took(none))
    );
    assert_eq!(take_press(Err(TakeError::NotOpen)), None);
    assert_eq!(take_press(Err(TakeError::NoSuchItem(4))), None);
}

#[test]
fn sounds_lines_and_lid_motion() {
    assert_eq!(take_sound(&[bread(), coins()]), Some(SoundId::CoinJingle));
    assert_eq!(take_sound(&[bread()]), Some(SoundId::Pickup));
    assert_eq!(take_sound(&[]), None);
    let full = Chest::new("c", vec![bread()], 1.0);
    let empty = Chest::new("c", Vec::new(), 1.0);
    assert_eq!(opened_line(&full, "A note."), "A note.");
    assert_eq!(opened_line(&empty, "A note."), EMPTY_LINE);
    assert!(ease(-1.0).abs() < 1e-6);
    assert!((ease(0.5) - 0.5).abs() < 1e-6);
    assert!((ease(2.0) - 1.0).abs() < 1e-6);
    assert!(ease(0.25) < 0.25, "slow start");
    assert!(lid_rotation(0.0).abs_diff_eq(Quat::IDENTITY, 1e-6));
    assert!(lid_rotation(1.0).abs_diff_eq(Quat::from_rotation_x(-LID_OPEN_ANGLE), 1e-6));
    // A negative turn about X lifts the front (+Z) of the lid.
    let front = lid_rotation(1.0) * Vec3::new(0.0, 0.0, 0.5);
    assert!(front.y > 0.4, "{front}");
}

#[test]
fn contents_have_models_and_room() {
    let loot = |name: &str| ItemKind::Loot {
        name: name.to_owned(),
        value: 10,
    };
    assert_eq!(
        content_prop(&ItemKind::Food(FoodKind::Apple), Trinket::Coins, 3),
        PropKind::Apple { seed: 3 }
    );
    assert_eq!(
        content_prop(&ItemKind::Food(FoodKind::Cheese), Trinket::Coins, 3),
        PropKind::Cheese { seed: 3 }
    );
    assert_eq!(
        content_prop(&bread(), Trinket::Purse, 3),
        PropKind::Bread { seed: 3 }
    );
    assert_eq!(
        content_prop(&loot("Geldbeutel 👛"), Trinket::Purse, 1),
        PropKind::CoinPurse { seed: 1 }
    );
    assert_eq!(
        content_prop(&loot("Siegelring"), Trinket::Goblet, 1),
        PropKind::Goblet { seed: 1 }
    );
    // The look decides, not words in the name.
    assert_eq!(
        content_prop(&loot("Purse of Gold Crowns"), Trinket::Coins, 2),
        PropKind::Coins { seed: 2 }
    );
    assert_eq!(
        content_prop(&coins(), Trinket::Coins, 2),
        PropKind::Coins { seed: 2 }
    );
    let xs = content_offsets(2, 0.8);
    assert!((xs[0] + 0.2).abs() < 1e-6 && (xs[1] - 0.2).abs() < 1e-6);
    assert_eq!(content_offsets(1, 0.8), vec![0.0]);
    assert_eq!(content_offsets(0, 0.8), Vec::<f32>::new());
}

#[test]
fn saves_restore_chests_by_id() {
    let now = Chest::new("a", vec![bread()], 1.0);
    let mut saved = now.clone();
    saved.state = ChestState::Open;
    let fresh = Chest::new("a", vec![bread(), coins()], 1.0);
    let other = Chest::new("b", Vec::new(), 1.0);
    let defaults = vec![fresh.clone(), other];
    assert_eq!(
        restored(&now, std::slice::from_ref(&saved), &defaults),
        saved
    );
    assert_eq!(restored(&now, &[], &defaults), fresh);
    assert_eq!(restored(&now, &[], &[]), now);
    let defs = chests(MissionId::Mansion);
    let start = starting_chests(&defs);
    assert_eq!(start.len(), 2);
    assert_eq!(start[0].id, "study_strongbox");
}

#[test]
fn the_shed_chest_stands_in_the_shed_and_blocks() {
    let mut app = game_app();
    run(&mut app, 2);
    let e = shed_chest(&mut app);
    let tc = app.world().get::<TreasureChest>(e).unwrap().clone();
    assert_eq!(tc.chest.id, "shed_chest");
    assert_eq!(tc.name, "Benedikt's chest");
    assert_eq!(tc.chest.contents, vec![bread(), coins()]);
    assert!(tc.floor > -0.1 && tc.floor < 0.1, "{}", tc.floor);
    let t = app.world().get::<Transform>(e).unwrap().translation;
    assert!(t.abs_diff_eq(SHED_CHEST, 1e-4), "{t}");
    // Inside the shed walls.
    assert!(t.x > -20.0 && t.x < -12.2 && t.z > -15.0 && t.z < -9.2);
    let boxes = app
        .world()
        .resource::<StaticWorld>()
        .collision
        .boxes
        .clone();
    assert!(boxes.iter().any(|b| {
        b.min.abs_diff_eq(Vec3::new(-16.9, 0.0, -14.6), 1e-4)
            && b.max.abs_diff_eq(Vec3::new(-15.9, 0.6, -14.05), 1e-4)
    }));
    let lids: Vec<Quat> = app
        .world_mut()
        .query::<(&ChestLid, &Transform)>()
        .iter(app.world())
        .map(|(_, t)| t.rotation)
        .collect();
    assert_eq!(lids.len(), 1);
    assert!(lids[0].abs_diff_eq(Quat::IDENTITY, 1e-6));
    let bodies: Vec<ChestBody> = app
        .world_mut()
        .query::<&ChestBody>()
        .iter(app.world())
        .copied()
        .collect();
    assert_eq!(
        bodies,
        vec![ChestBody {
            chest: e,
            padlock: false
        }]
    );
    let mut items: Vec<usize> = app
        .world_mut()
        .query::<&ChestItem>()
        .iter(app.world())
        .map(|i| i.index)
        .collect();
    items.sort_unstable();
    assert_eq!(items, vec![0, 1]);
    face_chest(&mut app);
    run(&mut app, 2);
    assert_eq!(
        label(&app).as_deref(),
        Some("Open Benedikt's chest (hold: quietly)")
    );
}

#[test]
fn a_tap_yanks_the_lid_and_gerald_hears_it() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    let g = gerald_in_the_shed(&mut app);
    face_chest(&mut app);
    run(&mut app, 2);
    calm_down(&mut app, g);
    command(&mut app, GameCommand::Interact);
    let noises = lid_noises(&mut app, 3);
    assert_eq!(noises.len(), 1, "{noises:?}");
    assert!((noises[0].loudness - 1.0).abs() < 1e-6);
    assert!(noises[0].pos.x < -16.0);
    assert!(matches!(
        chest_of(&app, e).state,
        ChestState::Opening {
            style: Some(OpenStyle::Fast),
            ..
        }
    ));
    // No label while the lid swings.
    assert_eq!(label(&app), None);
    run(&mut app, 60);
    assert_eq!(chest_of(&app, e).state, ChestState::Open);
    assert!(notice(&app).contains("EMERGENCY BREAD"));
    let lid = app
        .world_mut()
        .query::<(&ChestLid, &Transform)>()
        .single(app.world())
        .unwrap()
        .1
        .rotation;
    assert!(lid.abs_diff_eq(lid_rotation(1.0), 1e-5));
    let heard = gerald(&app, g);
    assert_ne!(heard.state, AwarenessState::Routine, "{heard:?}");
}

#[test]
fn holding_the_key_opens_the_lid_in_silence() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    let g = gerald_in_the_shed(&mut app);
    face_chest(&mut app);
    run(&mut app, 2);
    calm_down(&mut app, g);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, true);
    let noises = lid_noises(&mut app, 30);
    assert!(matches!(
        chest_of(&app, e).state,
        ChestState::Opening {
            style: Some(OpenStyle::Slow),
            ..
        }
    ));
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, false);
    let later = lid_noises(&mut app, 100);
    assert!(
        noises.is_empty() && later.is_empty(),
        "{noises:?} {later:?}"
    );
    assert_eq!(chest_of(&app, e).state, ChestState::Open);
    let calm = gerald(&app, g);
    assert_eq!(calm.state, AwarenessState::Routine, "{calm:?}");
    assert!(calm.suspicion < 0.05, "{calm:?}");
}

#[test]
fn a_locked_chest_rattles_until_its_key_is_found() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(
        &mut app,
        e,
        ChestState::Locked {
            key: KeyId("practice_key".to_owned()),
        },
    );
    face_chest(&mut app);
    run(&mut app, 2);
    let padlocks: Vec<bool> = app
        .world_mut()
        .query::<&ChestBody>()
        .iter(app.world())
        .map(|b| b.padlock)
        .collect();
    assert_eq!(padlocks, vec![true]);
    assert_eq!(
        label(&app).as_deref(),
        Some("Open Benedikt's chest (locked)")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), LOCKED_LINE);
    assert!(matches!(chest_of(&app, e).state, ChestState::Locked { .. }));
    app.world_mut()
        .resource_mut::<PlayerInventory>()
        .0
        .add(ItemKind::Key(KeyId("practice_key".to_owned())))
        .unwrap();
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), UNLOCKED_LINE);
    run(&mut app, 60);
    assert_eq!(chest_of(&app, e).state, ChestState::Open);
    let padlocks: Vec<bool> = app
        .world_mut()
        .query::<&ChestBody>()
        .iter(app.world())
        .map(|b| b.padlock)
        .collect();
    assert_eq!(padlocks, vec![false]);
}

#[test]
fn the_top_item_comes_first_then_all_the_rest() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    face_chest(&mut app);
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Take the bread"));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), "Took the bread");
    let inv = app.world().resource::<PlayerInventory>().0.clone();
    assert_eq!(inv.count(&bread()), 1);
    // The coins now lie alone in the middle: look past them at the chest.
    place(
        &mut app,
        Vec3::new(-16.4, 0.0, -13.3),
        SHED_CHEST + Vec3::new(0.3, 0.2, 0.0),
    );
    run(&mut app, 2);
    assert_eq!(label(&app).as_deref(), Some("Take all (1)"));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), "Took Benedikt's Rainy-Day Coins - 8 crowns");
    assert_eq!(app.world().resource::<Mission>().0.loot_collected, 8);
    assert_eq!(app.world().resource::<PlayerInventory>().0.loot_total(), 8);
    assert_eq!(
        app.world_mut()
            .query::<&ChestItem>()
            .iter(app.world())
            .count(),
        0
    );
    assert_eq!(label(&app).as_deref(), Some("Look in Benedikt's chest"));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), EMPTY_LINE);
}

#[test]
fn the_contents_lie_large_and_centred_on_the_quilt() {
    // WISH-019: centred front to back, spread across the width, resting on
    // the raised quilt and a little larger than on the ground.
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    run(&mut app, 2);
    let tc = app.world().get::<TreasureChest>(e).unwrap().clone();
    let mut shown: Vec<(usize, Transform)> = app
        .world_mut()
        .query::<(&ChestItem, &Transform)>()
        .iter(app.world())
        .map(|(i, t)| (i.index, *t))
        .collect();
    shown.sort_by_key(|(i, _)| *i);
    assert_eq!(shown.len(), 2);
    let width = tc.size.x * CONTENT_SPREAD;
    let xs = content_offsets(2, width);
    for (index, (x, (_, t))) in xs.iter().zip(&shown).enumerate() {
        let item = &tc.chest.contents[index];
        let seed = id_seed(&tc.chest.id).wrapping_add(index as u32);
        let prop = content_prop(item, trinket(&tc.authored, item), seed);
        let (lo, hi) =
            app.world_mut()
                .resource_scope(|w, mut lib: Mut<crate::models::ModelLibrary>| {
                    lib.bounds(prop, &mut w.resource_mut::<Assets<Mesh>>())
                });
        assert_eq!(
            *t,
            content_pose(lo, hi, *x, width / 2.0, tc.floor, tc.ceiling),
            "{t:?}"
        );
        assert!(t.scale.x > 1.0 && t.scale.x <= CONTENT_SCALE, "{t:?}");
    }
    assert!(shown[1].1.translation.x - shown[0].1.translation.x > tc.size.x * 0.3);
    const { assert!(CONTENT_SCALE > 1.0 && CONTENT_SCALE < 2.0) };
    // The quilt lifts them to within a hand of the rim.
    let body = tc.size.y * 0.5 + tc.floor;
    assert!(body > tc.size.y * 0.4, "{body}");
    assert!(tc.ceiling > tc.floor + 0.05 && tc.ceiling < tc.size.y * 0.5);
}

/// The eight corners of `lo..hi` moved by `t`.
fn corners(lo: Vec3, hi: Vec3, t: &Transform) -> Vec<Vec3> {
    (0..8)
        .map(|i| {
            let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
            t.transform_point(Vec3::new(
                pick(1, lo.x, hi.x),
                pick(2, lo.y, hi.y),
                pick(4, lo.z, hi.z),
            ))
        })
        .collect()
}

#[test]
fn the_grab_sphere_of_a_thing_in_a_chest_holds_all_of_it() {
    // WISH-019: aiming anywhere at a (larger) thing in a chest takes it.
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    run(&mut app, 2);
    let tc = app.world().get::<TreasureChest>(e).unwrap().clone();
    let spheres = app
        .world_mut()
        .run_system_once(
            |chests: Query<(Entity, &Transform, &TreasureChest)>,
             items: Query<(Entity, &GlobalTransform, &ChestItem)>| {
                crate::interact::chest_item_candidates(&chests, &items)
            },
        )
        .unwrap();
    assert_eq!(spheres.len(), 2);
    for (candidate, _) in spheres {
        let item = *app.world().get::<ChestItem>(candidate.entity).unwrap();
        let global = *app
            .world()
            .get::<GlobalTransform>(candidate.entity)
            .unwrap();
        let thing = &tc.chest.contents[item.index];
        let seed = id_seed(&tc.chest.id).wrapping_add(item.index as u32);
        let prop = content_prop(thing, trinket(&tc.authored, thing), seed);
        let (lo, hi) =
            app.world_mut()
                .resource_scope(|w, mut lib: Mut<crate::models::ModelLibrary>| {
                    lib.bounds(prop, &mut w.resource_mut::<Assets<Mesh>>())
                });
        let pose = global.compute_transform();
        for corner in corners(lo, hi, &pose) {
            let gap = corner.distance(candidate.center);
            assert!(
                gap <= candidate.radius + 1e-4,
                "{prop:?}: {gap} > {}",
                candidate.radius
            );
        }
        // Not much larger than the thing itself.
        let half = ((hi - lo) * pose.scale.x).length() * 0.5;
        assert!(candidate.radius <= half + 1e-4 && candidate.radius >= 0.05);
    }
}

#[test]
fn every_content_fits_under_the_closed_lid() {
    // WISH-019: larger contents must never poke through a shut or lifting
    // lid. Tall things are made smaller or laid on their side.
    let things = |seed| {
        [
            PropKind::Apple { seed },
            PropKind::Cheese { seed },
            PropKind::Bread { seed },
            PropKind::CoinPurse { seed },
            PropKind::Goblet { seed },
            PropKind::Coins { seed },
        ]
    };
    for id in MissionId::ALL {
        for def in chests(id) {
            let size = vec3(def.size());
            let parts = chest_parts(size, seed_at(vec3(def.min)), false);
            let slot = size.x * CONTENT_SPREAD / def.contents.len() as f32;
            for seed in 0..6 {
                for kind in things(seed) {
                    let (lo, hi) = build(kind).bounds();
                    let pose = content_pose(lo, hi, 0.1, slot, parts.floor, parts.lid_base);
                    let points = corners(lo, hi, &pose);
                    let low = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                    let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                    let wide = points.iter().map(|p| (p.x - 0.1).abs()).fold(0.0, f32::max);
                    let deep = points.iter().map(|p| p.z.abs()).fold(0.0, f32::max);
                    assert!(
                        (low - parts.floor).abs() < 1e-4,
                        "{kind:?} rests on the quilt"
                    );
                    assert!(
                        top <= parts.lid_base - CONTENT_CLEARANCE + 1e-4,
                        "{kind:?} in {} reaches {top}",
                        def.id
                    );
                    assert!(wide <= slot * 0.5 + 1e-3, "{kind:?} in {}", def.id);
                    assert!(deep <= size.z * 0.5 - 0.03, "{kind:?} in {}", def.id);
                    assert!(pose.scale.x <= CONTENT_SCALE + 1e-6);
                    assert!(
                        pose.scale.x >= 1.0,
                        "{kind:?} no smaller than on the ground"
                    );
                }
            }
        }
    }
    // A goblet is too tall to stand: it lies on its side, still large.
    let (lo, hi) = build(PropKind::Goblet { seed: 1 }).bounds();
    let pose = content_pose(lo, hi, 0.0, 0.5, 0.25, 0.374);
    assert!(
        pose.rotation
            .abs_diff_eq(Quat::from_rotation_z(FRAC_PI_2), 1e-6)
    );
    // Low bread stands as it is, at full size.
    let (lo, hi) = build(PropKind::Bread { seed: 1 }).bounds();
    let pose = content_pose(lo, hi, 0.0, 0.5, 0.25, 0.374);
    assert_eq!(pose.rotation, Quat::IDENTITY);
    assert_eq!(pose.scale, Vec3::splat(CONTENT_SCALE));
}

#[test]
fn looking_at_one_thing_in_the_chest_takes_just_that() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    run(&mut app, 2);
    let at = app
        .world_mut()
        .query::<(&ChestItem, &GlobalTransform)>()
        .iter(app.world())
        .find(|(i, _)| i.index == 1)
        .map(|(_, t)| t.translation())
        .unwrap();
    place(&mut app, Vec3::new(at.x, 0.0, -13.4), at + Vec3::Y * 0.05);
    run(&mut app, 2);
    assert_eq!(
        label(&app).as_deref(),
        Some("Take Benedikt's Rainy-Day Coins - 8 crowns")
    );
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(chest_of(&app, e).contents, vec![bread()]);
    assert_eq!(app.world().resource::<Mission>().0.loot_collected, 8);
    let left: Vec<usize> = app
        .world_mut()
        .query::<&ChestItem>()
        .iter(app.world())
        .map(|i| i.index)
        .collect();
    assert_eq!(left, vec![0]);
    // The focus pointed at an item that is gone: a press does nothing.
    let stale = app
        .world_mut()
        .spawn(ChestItem {
            chest: e,
            index: 7,
            centre: Vec3::ZERO,
            radius: 0.1,
        })
        .id();
    app.world_mut().resource_mut::<Focus>().entity = Some(stale);
    let before = app.world().resource::<PlayerInventory>().0.clone();
    app.world_mut().write_message(GameCommand::Interact);
    app.world_mut().run_system_once(use_chests).unwrap();
    assert_eq!(app.world().resource::<PlayerInventory>().0, before);
}

#[test]
fn bread_that_does_not_fit_stays_in_the_chest() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    app.world_mut().resource_mut::<PlayerInventory>().0.food[FoodKind::Bread.index()] =
        FOOD_STACK_LIMIT;
    face_chest(&mut app);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    assert_eq!(notice(&app), "No room: you cannot carry more than 5");
    assert_eq!(chest_of(&app, e).contents, vec![bread(), coins()]);
}

#[test]
fn a_lid_stands_still_while_the_game_is_over() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    face_chest(&mut app);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 1);
    let before = chest_of(&app, e).state;
    *app.world_mut().resource_mut::<Phase>() = Phase::Dead;
    run(&mut app, 30);
    assert_eq!(chest_of(&app, e).state, before);
}

#[test]
fn chests_survive_quicksave_quickload_and_restart() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    set_state(&mut app, e, ChestState::Open);
    face_chest(&mut app);
    run(&mut app, 2);
    command(&mut app, GameCommand::Interact);
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 2);
    set_state(&mut app, e, ChestState::Closed);
    app.world_mut()
        .get_mut::<TreasureChest>(e)
        .unwrap()
        .chest
        .contents
        .clear();
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    let c = chest_of(&app, e);
    assert_eq!(c.state, ChestState::Open);
    assert_eq!(c.contents, vec![coins()]);
    assert!(c.picked);
    let shown = app
        .world_mut()
        .query::<&ChestItem>()
        .iter(app.world())
        .count();
    assert_eq!(shown, 1);
    // A restart puts the chest back as the yard made it.
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    let c = chest_of(&app, e);
    assert_eq!(c.state, ChestState::Closed);
    assert_eq!(c.contents, vec![bread(), coins()]);
    assert_eq!(app.world().resource::<HeldChest>().0, None);
}

#[test]
fn a_lid_saved_while_the_key_was_down_loads_shut_and_silent() {
    let mut app = game_app();
    let e = shed_chest(&mut app);
    face_chest(&mut app);
    run(&mut app, 2);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, true);
    run(&mut app, 2);
    assert!(matches!(
        chest_of(&app, e).state,
        ChestState::Opening { style: None, .. }
    ));
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Interact, false);
    lid_noises(&mut app, 100);
    assert_eq!(chest_of(&app, e).state, ChestState::Open);
    command(&mut app, GameCommand::QuickLoad);
    assert_eq!(lid_noises(&mut app, 3), Vec::new());
    assert_eq!(chest_of(&app, e).state, ChestState::Closed);
}

#[test]
fn a_lid_already_on_its_way_goes_on_after_a_load() {
    for style in [OpenStyle::Fast, OpenStyle::Slow] {
        let moving = Chest {
            state: ChestState::Opening {
                progress: 0.5,
                style: Some(style),
            },
            ..Chest::new("c", vec![bread()], 1.0)
        };
        let here = Chest::new("c", Vec::new(), 1.0);
        assert_eq!(restored(&here, std::slice::from_ref(&moving), &[]), moving);
    }
}

#[test]
fn mission_levels_bring_their_own_chests() {
    let mut app = game_app();
    crate::flow::start_mission(app.world_mut(), MissionId::Mansion);
    run(&mut app, 2);
    let mut found: Vec<(String, bool)> = app
        .world_mut()
        .query::<&TreasureChest>()
        .iter(app.world())
        .map(|c| {
            (
                c.chest.id.clone(),
                matches!(c.chest.state, ChestState::Locked { .. }),
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        vec![
            ("linen_chest".to_owned(), false),
            ("study_strongbox".to_owned(), true)
        ]
    );
    let padlocks = app
        .world_mut()
        .query::<&ChestBody>()
        .iter(app.world())
        .filter(|b| b.padlock)
        .count();
    assert_eq!(padlocks, 1);
}

#[test]
fn chests_can_start_open_for_pictures() {
    let mut app = game_app();
    app.insert_resource(ChestStart { open: true });
    crate::flow::start_mission(app.world_mut(), MissionId::Tutorial);
    run(&mut app, 2);
    let e = shed_chest(&mut app);
    assert_eq!(chest_of(&app, e).state, ChestState::Open);
}

/// World box of each chest's lid when fully open, with the chest's own box.
fn open_lids(app: &mut App) -> Vec<(String, (Vec3, Vec3), (Vec3, Vec3))> {
    app.world_mut()
        .query::<(&TreasureChest, &Transform)>()
        .iter(app.world())
        .map(|(tc, t)| {
            let parts = chest_parts(tc.size, tc.seed, false);
            let hinge = Mat4::from_rotation_translation(
                lid_rotation(1.0),
                parts.hinge - Vec3::Y * tc.size.y * 0.5,
            );
            let lid = parts.lid.moved(t.to_matrix() * hinge).bounds();
            let own = (t.translation - tc.size * 0.5, t.translation + tc.size * 0.5);
            (tc.chest.id.clone(), lid, own)
        })
        .collect()
}

#[test]
fn open_lids_stay_out_of_the_walls() {
    let mut cuts = Vec::new();
    for mission in [
        MissionId::Tutorial,
        MissionId::Mansion,
        MissionId::Warehouse,
    ] {
        let mut app = game_app();
        crate::flow::start_mission(app.world_mut(), mission);
        run(&mut app, 2);
        let boxes = app
            .world()
            .resource::<StaticWorld>()
            .collision
            .boxes
            .clone();
        let lids = open_lids(&mut app);
        assert!(!lids.is_empty(), "{mission:?}");
        for (id, (lo, hi), (own_lo, own_hi)) in lids {
            for b in &boxes {
                let own = b.min.abs_diff_eq(own_lo, 1e-3) && b.max.abs_diff_eq(own_hi, 1e-3);
                if !own && lo.cmplt(b.max).all() && hi.cmpgt(b.min).all() {
                    cuts.push(format!("{id}: open lid {lo}..{hi} cuts {b:?}"));
                }
            }
        }
    }
    assert_eq!(cuts, Vec::<String>::new());
}

#[test]
fn opening_a_chest_drops_the_arrows_in_its_top() {
    // D10 of plan v0.10.0: an arrow in the lid of the shed chest drops when
    // the lid starts up, beside the chest on the side it came from, not on
    // the chest; an arrow in the body below the lid stays.
    use crate::arrows::{Arrow, FULL_DRAW, arrow_rotation};
    use rr_core::inventory::ArrowKind;
    let mut app = game_app();
    let e = shed_chest(&mut app);
    let (centre, half) = {
        let t = app.world().get::<Transform>(e).unwrap();
        let c = app.world().get::<Collider>(e).unwrap();
        (t.translation, c.half_extents)
    };
    let lid_line = centre.y + app.world().get::<TreasureChest>(e).unwrap().ceiling;
    let stuck = |app: &mut App, at: Vec3, dir: Vec3| {
        app.world_mut()
            .spawn((
                Arrow {
                    vel: dir,
                    kind: ArrowKind::Broadhead,
                    stuck: true,
                    age: 0.0,
                    power: FULL_DRAW,
                },
                Transform::from_translation(at).with_rotation(arrow_rotation(dir)),
            ))
            .id()
    };
    let from_front = Vec3::new(0.0, -0.6, -0.8);
    let top = stuck(&mut app, centre + Vec3::Y * half.y, from_front);
    let front = stuck(
        &mut app,
        Vec3::new(centre.x, lid_line - 0.1, centre.z + half.z),
        Vec3::NEG_Z,
    );
    // Aimed at the front beside both arrows: an arrow under the crosshair
    // would be taken by the press (B4).
    place(
        &mut app,
        Vec3::new(-16.4, 0.0, -13.3),
        centre + Vec3::new(half.x * 0.6, 0.0, half.z),
    );
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Focus>().entity, Some(e));
    command(&mut app, GameCommand::Interact);
    run(&mut app, 3);
    let t = *app.world().get::<Transform>(top).expect("it lies there");
    assert!(
        (t.translation.z - (centre.z + half.z + 0.1)).abs() < 1e-4,
        "in front, 0.1 m out: {t:?}"
    );
    assert!((t.translation.x - centre.x).abs() < 1e-4);
    let world = app.world().resource::<StaticWorld>().clone();
    let floor = crate::level::stuff::rest_below(
        &world.collision.boxes,
        &world.stuff,
        t.translation + Vec3::Y * 0.01,
    );
    assert_eq!(floor, Some(t.translation), "on the floor");
    assert!(
        t.translation.y < centre.y - half.y + 0.05,
        "not on the chest: {t:?}"
    );
    let f = *app.world().get::<Transform>(front).unwrap();
    assert_eq!(
        f.translation,
        Vec3::new(centre.x, lid_line - 0.1, centre.z + half.z),
        "the arrow below the lid"
    );
}
