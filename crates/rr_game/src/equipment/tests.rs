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
use rr_core::inventory::InventoryError;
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

/// Every status message, in order.
#[derive(Resource, Default)]
struct Told(Vec<String>);

fn telling_app() -> App {
    let mut app = game_app();
    app.init_resource::<Told>().add_systems(
        Last,
        |mut n: MessageReader<Notify>, mut t: ResMut<Told>| {
            t.0.extend(n.read().map(|n| n.0.clone()));
        },
    );
    app
}

fn told(app: &App) -> Vec<String> {
    app.world().resource::<Told>().0.clone()
}

fn hold_primary(app: &mut App, on: bool) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, on);
}

fn arrows_in_flight(app: &mut App) -> usize {
    app.world_mut()
        .query::<&crate::arrows::Arrow>()
        .iter(app.world())
        .count()
}

fn gerald(app: &mut App) -> (Entity, Vec3) {
    app.world_mut()
        .query::<(Entity, &crate::guards::GuardBrain, &Transform)>()
        .iter(app.world())
        .map(|(e, _, t)| (e, t.translation))
        .next()
        .unwrap()
}

fn brain(app: &App, g: Entity) -> rr_core::ai::Guard {
    app.world()
        .get::<crate::guards::GuardBrain>(g)
        .unwrap()
        .0
        .clone()
}

fn select(app: &mut App, e: Equip) {
    app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(e);
}

fn melee_kit(selected: Equip) -> Inventory {
    let mut inv = quiver();
    inv.blackjack = true;
    inv.sword = true;
    inv.selected = Some(selected);
    inv
}

#[test]
fn the_bow_eases_off_when_the_mission_ends() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    hold_primary(&mut app, true);
    run(&mut app, 20);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.0;
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    assert!(app.world().resource::<PlayerHealth>().0.stamina > 0.0);
}

#[test]
fn pausing_eases_the_drawn_bow() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    hold_primary(&mut app, true);
    run(&mut app, 20);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    // Letting go in the menu looses nothing.
    hold_primary(&mut app, false);
    run(&mut app, 2);
    assert_eq!(arrows_in_flight(&mut app), 0);
}

#[test]
fn an_empty_quiver_draws_nothing() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.arrows = [0; 5];
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    hold_primary(&mut app, true);
    run(&mut app, 20);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    hold_primary(&mut app, false);
    run(&mut app, 2);
    assert_eq!(arrows_in_flight(&mut app), 0);
}

#[test]
fn holding_a_full_draw_tires_the_arm() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    let full = app.world().resource::<PlayerHealth>().0.stamina;
    hold_primary(&mut app, true);
    // Drawn and held, but not yet past the onset of fatigue: no cost.
    run(&mut app, 120);
    assert_eq!(app.world().resource::<Hands>().bow.fatigue(), 0.0);
    assert_eq!(app.world().resource::<PlayerHealth>().0.stamina, full);
    run(&mut app, 180);
    let fatigue = app.world().resource::<Hands>().bow.fatigue();
    assert!(fatigue > 0.5, "{fatigue}");
    let spent = full - app.world().resource::<PlayerHealth>().0.stamina;
    let expected = rr_core::bow::HOLD_STAMINA_DRAIN * fatigue;
    assert!(
        (spent - expected).abs() < 0.002,
        "{spent} against {expected}"
    );
}

#[test]
fn a_bow_emptied_while_drawn_shoots_nothing() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    hold_primary(&mut app, true);
    run(&mut app, 50);
    assert!(app.world().resource::<Hands>().bow.is_fully_drawn());
    // The quiver is emptied under the drawn string (a load, say).
    app.world_mut().resource_mut::<PlayerInventory>().0.arrows = [0; 5];
    hold_primary(&mut app, false);
    run(&mut app, 2);
    assert_eq!(arrows_in_flight(&mut app), 0);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
}

#[test]
fn a_second_blow_waits_for_the_swing() {
    let mut app = game_app();
    let dummy = app.world().resource::<LevelLayout>().dummy;
    arm(&mut app, melee_kit(Equip::Sword));
    place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, 1.2),
        dummy + Vec3::Y * 1.2,
    );
    let cuts = |app: &mut App| {
        app.world_mut()
            .query::<&Dummy>()
            .single(app.world())
            .unwrap()
            .cuts
    };
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(cuts(&mut app), 1);
    run(&mut app, 40);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(cuts(&mut app), 2);
}

#[test]
fn a_tipped_dummy_takes_no_more_blows() {
    let mut app = telling_app();
    let dummy = app.world().resource::<LevelLayout>().dummy;
    arm(&mut app, melee_kit(Equip::Blackjack));
    place(
        &mut app,
        dummy + Vec3::new(0.0, 0.0, -1.2),
        dummy + Vec3::Y * 1.2,
    );
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    select(&mut app, Equip::Sword);
    run(&mut app, 40);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    let d = *app
        .world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap();
    assert!(d.down);
    assert_eq!(d.cuts, 0);
    assert_eq!(told(&app), vec!["The dummy has a lovely nap.".to_string()]);
}

#[test]
fn the_blackjack_from_the_front_only_startles_a_guard() {
    let mut app = telling_app();
    arm(&mut app, melee_kit(Equip::Blackjack));
    // Gerald faces west on his patrol: west of him is his front.
    let (g, at) = gerald(&mut app);
    place(&mut app, at - Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    // The blow lands from where the player stands after the step.
    let me = app.world().resource::<PlayerState>().position();
    let b = brain(&app, g);
    assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    assert_eq!(b.last_known, Some(v3(me)));
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 0);
    assert_eq!(
        told(&app),
        vec!["Never the front. He saw that coming.".to_string()]
    );
}

#[test]
fn a_braced_guard_shrugs_off_the_blackjack_from_behind() {
    let mut app = telling_app();
    arm(&mut app, melee_kit(Equip::Blackjack));
    let (g, at) = gerald(&mut app);
    // Alerted and staring west at where he last saw trouble.
    {
        let mut b = app
            .world_mut()
            .get_mut::<crate::guards::GuardBrain>(g)
            .unwrap();
        b.0.state = AwarenessState::Alerted;
        b.0.last_known = Some(b.0.pos + rr_core::math::V3::new(-6.0, 0.0, 0.0));
    }
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert!(!brain(&app, g).state.is_incapacitated());
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 0);
    assert_eq!(
        told(&app),
        vec!["He was braced for it. Bad timing, good neck.".to_string()]
    );
}

#[test]
fn the_blow_passes_over_a_guard_already_down() {
    let mut app = telling_app();
    arm(&mut app, melee_kit(Equip::Blackjack));
    let (g, at) = gerald(&mut app);
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    assert_eq!(brain(&app, g).state, AwarenessState::Unconscious);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    assert_eq!(brain(&app, g).state, AwarenessState::Unconscious);
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 1);
    assert_eq!(told(&app), vec!["Gerald has a lovely nap.".to_string()]);
}

#[test]
fn the_sword_wounds_an_alert_guard_and_kills_him_with_the_second_blow() {
    let mut app = game_app();
    arm(&mut app, melee_kit(Equip::Sword));
    let (g, at) = gerald(&mut app);
    app.world_mut()
        .get_mut::<crate::guards::GuardBrain>(g)
        .unwrap()
        .0
        .state = AwarenessState::Alerted;
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    let b = brain(&app, g);
    assert_eq!(b.wounds, 1);
    assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    assert_eq!(app.world().resource::<Mission>().0.kills, 0);
    run(&mut app, 40);
    let at = gerald(&mut app).1;
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(brain(&app, g).state, AwarenessState::Dead);
    assert_eq!(app.world().resource::<Mission>().0.kills, 1);
}

#[test]
fn number_keys_choose_arrows_and_take_up_the_bow() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.sword = true;
    inv.selected = Some(Equip::Sword);
    arm(&mut app, inv);
    command(&mut app, GameCommand::SelectArrow(ArrowKind::Water));
    run(&mut app, 1);
    let inv = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(inv.selected, Some(Equip::Bow));
    assert_eq!(inv.arrow_kind, ArrowKind::Water);
    assert_eq!(
        app.world().resource::<crate::hud::StatusExtra>().0,
        "Bow: Water x1"
    );
    // An empty kind leaves the choice alone and says so.
    command(&mut app, GameCommand::SelectArrow(ArrowKind::Poison));
    run(&mut app, 1);
    let inv = &app.world().resource::<PlayerInventory>().0;
    assert_eq!(inv.arrow_kind, ArrowKind::Water);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "No poison arrows left. The quiver shrugs."
    );
}

#[test]
fn choosing_another_arrow_mid_draw_eases_the_string() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 10);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    // The same kind again changes nothing: the draw goes on.
    command(&mut app, GameCommand::SelectArrow(ArrowKind::Broadhead));
    run(&mut app, 1);
    assert_ne!(app.world().resource::<Hands>().bow, BowState::Idle);
    command(&mut app, GameCommand::SelectArrow(ArrowKind::Blunt));
    run(&mut app, 1);
    assert!(app.world().resource::<Hands>().held_off);
    assert_eq!(app.world().resource::<Hands>().bow, BowState::Idle);
    assert_eq!(
        app.world().resource::<PlayerInventory>().0.arrow_kind,
        ArrowKind::Blunt
    );
}

#[test]
fn arrow_notes_are_short_and_name_the_kind() {
    assert_eq!(
        arrow_note(&Err(InventoryError::NoArrows(ArrowKind::Fire)), true),
        Some("No fire arrows left. The quiver shrugs.".to_string())
    );
    assert_eq!(
        arrow_note(&Ok(ArrowKind::Water), false),
        Some("Water arrows ready. Now all you need is a bow.".to_string())
    );
    assert_eq!(arrow_note(&Ok(ArrowKind::Water), true), None);
    assert_eq!(
        arrow_note(&Err(InventoryError::InvalidSlot(9)), true),
        Some("Not yet: nothing is bound to slot 9.".to_string())
    );
    for kind in ArrowKind::ALL {
        for has_bow in [true, false] {
            for r in [Ok(kind), Err(InventoryError::NoArrows(kind))] {
                if let Some(n) = arrow_note(&r, has_bow) {
                    assert_font_safe(&n);
                }
            }
        }
    }
}
