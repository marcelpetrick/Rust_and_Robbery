// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::input::VirtualInput;
use crate::interact::YardState;
use crate::level::GameLight;
use crate::level::blueprint::LevelLayout;
use crate::stealth::Noise;
use crate::testing::{command, game_app, lean_right, place, run};
use crate::text::tests::assert_font_safe;
use rr_core::ai::AwarenessState;
use rr_core::health::Health;
use rr_core::stealth::{NoiseEvent, NoiseKind};

fn quiver() -> Inventory {
    let mut inv = Inventory::new();
    inv.bow = true;
    inv.arrows[ArrowKind::Broadhead.index()] = 2;
    inv.arrows[ArrowKind::Water.index()] = 1;
    inv.arrows[ArrowKind::Blunt.index()] = 1;
    inv
}

#[test]
fn labels_for_hand_and_arrows() {
    let mut inv = quiver();
    assert_eq!(equipment_text(&inv), "Hands empty");
    inv.selected = Some(Equip::Bow);
    assert_eq!(equipment_text(&inv), "Bow: Broadhead x2");
    inv.selected = Some(Equip::Blackjack);
    assert_eq!(equipment_text(&inv), "Blackjack");
    inv.selected = Some(Equip::Sword);
    assert_eq!(equipment_text(&inv), "Sword");
    for k in ArrowKind::ALL {
        assert_font_safe(arrow_name(k));
    }
    assert_eq!(arrow_name(ArrowKind::Fire), "Fire");
    assert_eq!(arrow_name(ArrowKind::Poison), "Poison");
    for f in FoodKind::ALL {
        assert_font_safe(food_name(f));
    }
    assert_eq!(food_name(FoodKind::RoastChicken), "roast chicken");
}

#[test]
fn arrow_kinds_cycle_both_ways_and_skip_empty_ones() {
    let mut inv = quiver();
    assert_eq!(previous_arrow(&mut inv), Some(ArrowKind::Blunt));
    assert_eq!(previous_arrow(&mut inv), Some(ArrowKind::Water));
    assert_eq!(previous_arrow(&mut inv), Some(ArrowKind::Broadhead));
    inv.arrows = [0; 5];
    assert_eq!(previous_arrow(&mut inv), None);
    let mut inv = quiver();
    inv.arrows[ArrowKind::Broadhead.index()] = 0;
    ensure_arrow(&mut inv);
    assert_eq!(inv.arrow_kind, ArrowKind::Water);
    ensure_arrow(&mut inv);
    assert_eq!(inv.arrow_kind, ArrowKind::Water);
}

#[test]
fn eating_picks_the_most_filling_food() {
    let mut inv = Inventory::new();
    let mut h = Health::default();
    h.damage(50.0, rr_core::health::DamageCause::Fall);
    assert_eq!(eat_best(&mut inv, &mut h), None);
    inv.food[FoodKind::Apple.index()] = 1;
    inv.food[FoodKind::Bread.index()] = 1;
    let before = h.hp;
    assert_eq!(eat_best(&mut inv, &mut h), Some(FoodKind::Bread));
    assert!((h.hp - before - FoodKind::Bread.heal_amount()).abs() < 1e-4);
    assert_eq!(inv.food[FoodKind::Bread.index()], 0);
    assert_eq!(inv.food[FoodKind::Apple.index()], 1);
}

#[test]
fn aim_and_reach_geometry() {
    let mut rng = SplitMix64::new(1);
    let f = Vec3::NEG_Z;
    assert!(arrow_direction(f, 0.0, &mut rng).abs_diff_eq(f, 1e-6));
    let tilted = arrow_direction(f, 1.0, &mut rng);
    let angle = tilted.angle_between(f);
    assert!(angle > 0.0 && angle <= SPREAD_PER_SWAY * 1.5, "{angle}");
    assert!(is_behind(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, -1.0)));
    assert!(!is_behind(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, 1.0)));
    assert!(!is_behind(Vec3::ZERO, Vec3::Z, Vec3::new(1.0, 0.0, 0.0)));
    assert!(in_reach(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(0.0, 0.0, -1.5)));
    assert!(!in_reach(
        Vec3::ZERO,
        Vec3::NEG_Z,
        Vec3::new(0.0, 0.0, -2.5)
    ));
    assert!(!in_reach(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(1.5, 0.0, 0.0)));
}

fn arm(app: &mut App, inv: Inventory) {
    app.world_mut().resource_mut::<PlayerInventory>().0 = inv;
}

fn shoot(app: &mut App, hold_frames: usize) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(app, hold_frames);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, false);
    run(app, 90);
}

#[test]
fn a_drawn_arrow_hits_the_straw_target() {
    let mut app = game_app();
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    arm(&mut app, quiver());
    command(&mut app, GameCommand::SelectSlot(3));
    run(&mut app, 2);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.selected,
        Some(Equip::Bow)
    );
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 50);
    assert!(app.world().resource::<Hands>().bow.is_fully_drawn());
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, false);
    run(&mut app, 90);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    let yard = app.world().resource::<YardState>().clone();
    assert!(yard.targets_hit.contains(&0), "{yard:?}");
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()],
        1
    );
    let stuck = app
        .world_mut()
        .query::<&crate::arrows::Arrow>()
        .iter(app.world())
        .filter(|a| a.stuck)
        .count();
    assert_eq!(stuck, 1);
}

#[test]
fn a_leaning_player_shoots_from_the_leaned_eye() {
    let mut app = game_app();
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    arm(&mut app, quiver());
    command(&mut app, GameCommand::SelectSlot(3));
    run(&mut app, 2);
    let lean = lean_right(&mut app);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 50);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, false);
    run(&mut app, 1);
    let arrow = app
        .world_mut()
        .query_filtered::<&Transform, With<crate::arrows::Arrow>>()
        .single(app.world())
        .unwrap()
        .translation;
    // The arrow flies along the crosshair, not 0.35 m beside it.
    let beside = (arrow - lean.eye).dot(lean.right);
    assert!(beside.abs() < 0.05, "{beside} m beside the crosshair");
}

#[test]
fn a_leaning_player_strikes_from_the_leaned_eye() {
    let mut app = game_app();
    let dummy = app.world().resource::<LevelLayout>().dummy;
    let mut inv = quiver();
    inv.blackjack = true;
    inv.selected = Some(Equip::Blackjack);
    arm(&mut app, inv);
    place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, 3.0),
        dummy + Vec3::Y * 1.2,
    );
    let lean = lean_right(&mut app);
    // The dummy stands at the right edge of the leaned blow's reach, where
    // a blow from the upright eye would miss it.
    let chest = lean.eye + lean.forward + lean.right * 1.15;
    assert!(in_reach(lean.eye, lean.forward, chest));
    assert!(!in_reach(lean.upright, lean.forward, chest));
    app.world_mut()
        .query_filtered::<&mut Transform, With<Dummy>>()
        .single_mut(app.world_mut())
        .unwrap()
        .translation = chest - Vec3::Y * 1.2;
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    let d = *app
        .world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap();
    assert!(d.wobble > 0.0, "the blow missed: {d:?}");
}

#[test]
fn cancel_eases_the_string_and_keeps_the_arrow() {
    let mut app = game_app();
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 20);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    command(&mut app, GameCommand::Cancel);
    run(&mut app, 1);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, false);
    run(&mut app, 30);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()],
        2
    );
    // A short tug is not a shot either.
    shoot(&mut app, 3);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()],
        2
    );
}

#[test]
fn cancel_holds_while_attack_stays_down() {
    let mut app = game_app();
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 20);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    // Cancel while the attack button is still held: the string stays slack
    // for as long as it is held, and letting go does not shoot.
    command(&mut app, GameCommand::Cancel);
    run(&mut app, 30);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    assert!(app.world().resource::<Hands>().held_off);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, false);
    run(&mut app, 30);
    assert!(!app.world().resource::<Hands>().held_off);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()],
        2
    );
    // A fresh press draws again as usual.
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 5);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
}

#[test]
fn a_water_arrow_puts_out_a_torch_for_light_and_rules() {
    let mut app = game_app();
    let torch = app
        .world_mut()
        .query::<(&Transform, &GameLight)>()
        .iter(app.world())
        .find(|(t, _)| t.translation.z > 14.0 && t.translation.x < 0.0)
        .map(|(t, l)| (t.translation, l.id))
        .unwrap();
    place(&mut app, Vec3::new(torch.0.x, 0.0, 8.0), torch.0);
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    inv.arrow_kind = ArrowKind::Water;
    arm(&mut app, inv);
    shoot(&mut app, 50);
    let lit = app
        .world_mut()
        .query::<&GameLight>()
        .iter(app.world())
        .find(|l| l.id == torch.1)
        .unwrap()
        .lit;
    assert!(!lit);
    let field = &app.world().resource::<crate::stealth::LightFieldRes>().0;
    assert!(!field.get(rr_core::light::LightId(torch.1)).unwrap().lit);
    assert!(app.world().resource::<YardState>().doused_by_player);
    // The arrow burst; nothing is left stuck.
    assert_eq!(
        app.world_mut()
            .query::<&crate::arrows::Arrow>()
            .iter(app.world())
            .count(),
        0
    );
}

#[test]
fn the_blackjack_tips_the_dummy_only_from_behind() {
    let mut app = game_app();
    let dummy = app.world().resource::<LevelLayout>().dummy;
    let chest = dummy + Vec3::Y * 1.2;
    let mut inv = quiver();
    inv.blackjack = true;
    inv.selected = Some(Equip::Blackjack);
    arm(&mut app, inv);
    // From the front (south of it): it only wobbles.
    place(&mut app, dummy + Vec3::new(0.0, 0.0, 1.2), chest);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    let d = *app
        .world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap();
    assert!(!d.down);
    assert!(d.wobble > 0.0);
    run(&mut app, 40);
    place(&mut app, dummy + Vec3::new(0.0, 0.0, -1.2), chest);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    assert!(
        app.world_mut()
            .query::<&Dummy>()
            .single(app.world())
            .unwrap()
            .down
    );
}

#[test]
fn the_sword_cuts_straw_and_the_blackjack_naps_a_guard_from_behind() {
    let mut app = game_app();
    let dummy = app.world().resource::<LevelLayout>().dummy;
    let mut inv = quiver();
    inv.sword = true;
    inv.blackjack = true;
    inv.selected = Some(Equip::Sword);
    arm(&mut app, inv);
    place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, 1.2),
        dummy + Vec3::Y * 1.2,
    );
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    let d = *app
        .world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap();
    assert_eq!(d.cuts, 1);
    assert!(!d.down);
    // Gerald, facing west on his patrol, struck from the east.
    let (g, at) = app
        .world_mut()
        .query::<(Entity, &crate::guards::GuardBrain, &Transform)>()
        .iter(app.world())
        .map(|(e, _, t)| (e, t.translation))
        .next()
        .unwrap();
    command(&mut app, GameCommand::SelectSlot(1));
    run(&mut app, 40);
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    let brain = &app.world().get::<crate::guards::GuardBrain>(g).unwrap().0;
    assert_eq!(brain.state, AwarenessState::Unconscious);
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 1);
}

#[test]
fn a_knock_out_is_heard_once_as_the_body_falls() {
    #[derive(Resource, Default)]
    struct Heard(Vec<NoiseEvent>);
    let mut app = game_app();
    app.init_resource::<Heard>().add_systems(
        Last,
        |mut n: MessageReader<Noise>, mut h: ResMut<Heard>| {
            h.0.extend(n.read().map(|n| n.0));
        },
    );
    let mut inv = quiver();
    inv.blackjack = true;
    inv.selected = Some(Equip::Blackjack);
    arm(&mut app, inv);
    let (g, at) = app
        .world_mut()
        .query::<(Entity, &crate::guards::GuardBrain, &Transform)>()
        .iter(app.world())
        .map(|(e, _, t)| (e, t.translation))
        .next()
        .unwrap();
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    run(&mut app, 1);
    app.world_mut().resource_mut::<Heard>().0.clear();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 5);
    let brain = &app.world().get::<crate::guards::GuardBrain>(g).unwrap().0;
    assert_eq!(brain.state, AwarenessState::Unconscious);
    // One body noise, from the fall, as loud as the floor makes it.
    let bodies: Vec<NoiseEvent> = app
        .world()
        .resource::<Heard>()
        .0
        .iter()
        .filter(|n| n.kind == NoiseKind::BodyDrop)
        .copied()
        .collect();
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    assert!(bodies[0].loudness < 0.9, "{bodies:?}");
}

#[test]
fn stamina_comes_back_with_any_item_in_hand() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.sword = true;
    inv.selected = Some(Equip::Sword);
    arm(&mut app, inv);
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.0;
    run(&mut app, 60);
    let stamina = app.world().resource::<PlayerHealth>().0.stamina;
    assert!(
        stamina > 0.0,
        "still {stamina} after a second with the sword"
    );
    // In the pause menu time stands, and so does stamina.
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.0;
    run(&mut app, 60);
    assert_eq!(app.world().resource::<PlayerHealth>().0.stamina, 0.0);
}

#[test]
fn slots_need_the_item_and_food_needs_food() {
    let mut app = game_app();
    command(&mut app, GameCommand::SelectSlot(3));
    run(&mut app, 1);
    assert_eq!(app.world().resource::<PlayerInventory>().0.selected, None);
    command(&mut app, GameCommand::Eat);
    run(&mut app, 1);
    let mut inv = quiver();
    inv.food[FoodKind::Apple.index()] = 1;
    arm(&mut app, inv);
    command(&mut app, GameCommand::NextArrow);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrow_kind,
        ArrowKind::Water
    );
    command(&mut app, GameCommand::PrevArrow);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrow_kind,
        ArrowKind::Broadhead
    );
    command(&mut app, GameCommand::Eat);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.food[FoodKind::Apple.index()],
        0
    );
}
