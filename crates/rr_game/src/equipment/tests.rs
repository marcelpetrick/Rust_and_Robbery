// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::input::VirtualInput;
use crate::interact::YardState;
use crate::level::GameLight;
use crate::level::blueprint::LevelLayout;
use crate::stealth::Noise;
use crate::testing::{command, game_app, lean_right, place, run};
use crate::text::tests::assert_font_safe;
use crate::viewmodel::blow::Stroke;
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
    // Reach is judged at the contact, from the eye leaned then.
    run(&mut app, 22);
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
    // From the front (south of it): it only wobbles. The cosh lands when
    // the sap comes down, not on the press (the test used to look after
    // two frames, when the old blow struck at once).
    place(&mut app, dummy + Vec3::new(0.0, 0.0, 1.2), chest);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 2);
    assert!(
        dummy_now(&mut app).wobble.abs() < f32::EPSILON,
        "still raising"
    );
    run(&mut app, 20);
    let d = dummy_now(&mut app);
    assert!(!d.down);
    assert!(d.wobble > 0.0);
    run(&mut app, 40);
    place(&mut app, dummy + Vec3::new(0.0, 0.0, -1.2), chest);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 22);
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
    run(&mut app, 22);
    let d = dummy_now(&mut app);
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
    run(&mut app, 22);
    let brain = &app.world().get::<crate::guards::GuardBrain>(g).unwrap().0;
    assert_eq!(brain.state, AwarenessState::Unconscious);
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 1);
}

#[test]
fn a_knockout_makes_one_body_drop_noise() {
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
    // The cosh lands at its contact (0.23 s), then the body falls.
    run(&mut app, 25);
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
    run(&mut app, 22);
    select(&mut app, Equip::Sword);
    run(&mut app, 40);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 22);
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
    // He may see the raised sap coming during the wind-up; at the contact
    // the blow only startles him, and he hunts the player.
    run(&mut app, 22);
    let me = app.world().resource::<PlayerState>().position();
    let b = brain(&app, g);
    assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    assert!(
        b.state.is_alert() || b.state == AwarenessState::Investigating,
        "{:?}",
        b.state
    );
    let seen = crate::bridge::vec3(b.last_known.expect("he knows where the blow came from"));
    assert!(
        Vec2::new(seen.x - me.x, seen.z - me.z).length() < 0.1,
        "{seen} vs {me}"
    );
    assert_eq!(app.world().resource::<Mission>().0.knockouts, 0);
    assert_eq!(
        told(&app),
        vec!["Never the front. He saw that coming.".to_string()]
    );
}

#[test]
fn a_braced_guard_refuses_the_blackjack_at_contact() {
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
    assert!(told(&app).is_empty(), "nothing lands at the press");
    // The cosh lands at its contact, 0.23 s after the press.
    run(&mut app, 21);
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
    // Past the cosh's contact (0.23 s), so the second blow has landed.
    run(&mut app, 22);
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
    assert_eq!(brain(&app, g).wounds, 0, "nothing lands at the press");
    run(&mut app, 21);
    let b = brain(&app, g);
    assert_eq!(b.wounds, 1);
    assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    assert_eq!(app.world().resource::<Mission>().0.kills, 0);
    run(&mut app, 40);
    let at = gerald(&mut app).1;
    place(&mut app, at + Vec3::new(1.2, 0.0, 0.0), at + Vec3::Y * 1.2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 22);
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

fn dummy_now(app: &mut App) -> Dummy {
    *app.world_mut()
        .query::<&Dummy>()
        .single(app.world())
        .unwrap()
}

/// Runs one frame at a time until `done`, returning the frames it took
/// (`limit + 1` if it never happened).
fn frames_until(app: &mut App, limit: usize, done: impl Fn(&mut App) -> bool) -> usize {
    for n in 1..=limit {
        run(app, 1);
        if done(app) {
            return n;
        }
    }
    limit + 1
}

/// Runs `frames` updates and returns the sounds sent, with their frame.
fn sounds_over(app: &mut App, frames: usize) -> Vec<(usize, SoundId)> {
    let mut out = Vec::new();
    for n in 1..=frames {
        run(app, 1);
        out.extend(
            app.world_mut()
                .resource_mut::<Messages<Sfx>>()
                .drain()
                .map(|s| (n, s.sound)),
        );
    }
    out
}

fn stroke_now(app: &App) -> Option<Stroke> {
    app.world().resource::<Hands>().blow.map(|b| b.stroke)
}

fn swordsman() -> App {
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
    app
}

#[test]
fn a_blow_lands_at_its_contact_not_at_the_press() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    let cut = frames_until(&mut app, 40, |app| dummy_now(app).cuts == 1);
    // Started on the first frame, then 1/60 s per frame to contact (0.195 s).
    assert!((12..=14).contains(&cut), "cut after {cut} frames");
    run(&mut app, 40);
    command(&mut app, GameCommand::SelectSlot(1));
    run(&mut app, 1);
    let before = dummy_now(&mut app).wobble;
    command(&mut app, GameCommand::Primary);
    let cosh = frames_until(&mut app, 40, |app| dummy_now(app).wobble > before);
    // Raised, then struck: contact at 0.23 s.
    assert!((14..=16).contains(&cosh), "coshed after {cosh} frames");
}

#[test]
fn sword_cuts_alternate_and_a_held_attack_thrusts() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: true }));
    run(&mut app, 40);
    assert_eq!(stroke_now(&app), None, "the cut is over");
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: false }));
    run(&mut app, 40);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Primary, true);
    run(&mut app, 2);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: true }));
    // Still held at 0.2 s: wound up, waiting.
    run(&mut app, 10);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: true }));
    assert_eq!(dummy_now(&mut app).cuts, 2);
    // Held past 0.3 s: a thrust.
    run(&mut app, 8);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    let thrust = frames_until(&mut app, 40, |app| dummy_now(app).cuts == 3);
    assert!(thrust < 40, "the thrust lands");
    app.world_mut().resource_mut::<VirtualInput>().release_all();
    run(&mut app, 40);
    assert_eq!(stroke_now(&app), None);
}

#[test]
fn a_click_cuts_on_time_and_a_short_hold_cuts_on_release() {
    let mut app = swordsman();
    let press = |app: &mut App, down: bool| {
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Primary, down);
    };
    let swishes = |heard: &[(usize, SoundId)]| {
        heard
            .iter()
            .filter(|(_, s)| *s == SoundId::SwordSwing)
            .count()
    };
    // An ordinary click of 0.1 s.
    press(&mut app, true);
    run(&mut app, 6);
    press(&mut app, false);
    let cut = 6 + frames_until(&mut app, 40, |app| dummy_now(app).cuts == 1);
    assert!((12..=14).contains(&cut), "cut after {cut} frames");
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: true }));
    run(&mut app, 40);
    // Held 0.2 s: wound up and silent until let go, then one cut.
    press(&mut app, true);
    let waiting = sounds_over(&mut app, 12);
    assert_eq!(swishes(&waiting), 0, "{waiting:?}");
    assert_eq!(dummy_now(&mut app).cuts, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: false }));
    press(&mut app, false);
    let cutting = sounds_over(&mut app, 40);
    assert_eq!(swishes(&cutting), 1, "{cutting:?}");
    assert_eq!(dummy_now(&mut app).cuts, 2);
    assert_eq!(stroke_now(&app), None);
}

#[test]
fn switching_weapons_mid_blow_drops_it() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 3);
    assert!(stroke_now(&app).is_some());
    command(&mut app, GameCommand::SelectSlot(1));
    run(&mut app, 30);
    assert_eq!(stroke_now(&app), None);
    let d = dummy_now(&mut app);
    assert_eq!(d.cuts, 0, "the cut never landed");
    assert!(d.wobble.abs() < f32::EPSILON);
}

#[test]
fn a_cut_swishes_once_before_it_lands() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    let heard = sounds_over(&mut app, 30);
    let swish: Vec<usize> = heard
        .iter()
        .filter(|(_, s)| *s == SoundId::SwordSwing)
        .map(|(n, _)| *n)
        .collect();
    assert_eq!(swish.len(), 1, "{heard:?}");
    let hit = heard
        .iter()
        .find(|(_, s)| *s != SoundId::SwordSwing)
        .map(|(n, _)| *n);
    assert!(hit.is_none_or(|h| h > swish[0]), "{heard:?}");
}

#[test]
fn a_second_press_waits_for_the_blow_and_its_cooldown() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: true }));
    assert!(
        !app.world().resource::<Hands>().next_from_right,
        "flipped once"
    );
    run(&mut app, 40);
    assert_eq!(dummy_now(&mut app).cuts, 1, "one press, one cut");
    // A press while the arm is still coming back is lost.
    app.world_mut().resource_mut::<Hands>().swing = 0.3;
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), None);
    // Once the arm is back, a press cuts again.
    run(&mut app, 40);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 22);
    assert_eq!(
        dummy_now(&mut app).cuts,
        2,
        "after the cooldown a press cuts again"
    );
}

#[test]
fn a_press_during_a_thrust_is_lost_even_after_the_cooldown() {
    let mut app = swordsman();
    hold_primary(&mut app, true);
    run(&mut app, 25);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    hold_primary(&mut app, false);
    // 0.6 s after the press: the cooldown is over, the thrust has landed
    // and is still coming back.
    run(&mut app, 11);
    assert!(app.world().resource::<Hands>().swing.abs() < f32::EPSILON);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    assert_eq!(dummy_now(&mut app).cuts, 1);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    assert!(!app.world().resource::<Hands>().next_from_right);
    run(&mut app, 40);
    assert_eq!(stroke_now(&app), None);
    assert_eq!(dummy_now(&mut app).cuts, 1, "the press was lost");
}

#[test]
fn a_blow_ends_when_play_ends() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 3);
    assert!(stroke_now(&app).is_some());
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), None);
    run(&mut app, 40);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), None, "no new blow after the mission");
    assert_eq!(dummy_now(&mut app).cuts, 0);
}

#[test]
fn a_paused_game_holds_a_blow() {
    let mut app = swordsman();
    command(&mut app, GameCommand::Primary);
    run(&mut app, 3);
    let held = app.world().resource::<Hands>().blow;
    assert!(held.is_some());
    *app.world_mut().resource_mut::<Overlay>() = Overlay::Pause;
    run(&mut app, 30);
    assert_eq!(app.world().resource::<Hands>().blow, held, "the blow waits");
    assert_eq!(dummy_now(&mut app).cuts, 0);
    *app.world_mut().resource_mut::<Overlay>() = Overlay::None;
    let cut = frames_until(&mut app, 40, |app| dummy_now(app).cuts == 1);
    assert!(cut < 40, "the blow goes on and lands");
}

#[test]
fn draw_creaks_follow_the_marks_once_each() {
    assert_eq!(draw_grain(0.0, 0.03), Some(SoundId::BowDrawLow));
    assert_eq!(draw_grain(0.03, 0.06), None);
    assert_eq!(draw_grain(0.38, 0.41), Some(SoundId::BowDrawMid));
    assert_eq!(draw_grain(0.4, 0.42), Some(SoundId::BowDrawMid));
    assert_eq!(
        draw_grain(0.37, 0.4),
        None,
        "reaching a mark is not passing it"
    );
    assert_eq!(draw_grain(0.74, 0.8), Some(SoundId::BowDrawHigh));
    assert_eq!(
        draw_grain(0.0, 1.0),
        Some(SoundId::BowDrawHigh),
        "the highest"
    );
    assert_eq!(draw_grain(1.0, 1.0), None, "held");
    assert_eq!(draw_grain(0.5, 0.0), None, "let down");
}

#[test]
fn drawing_creaks_up_and_a_weak_release_dry_fires() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    let arrows = |app: &App| app.world().resource::<PlayerInventory>().0.arrows;
    let stocked = arrows(&app);
    let press = |app: &mut App, down: bool| {
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Primary, down);
    };
    // A tap: the string slaps without the arrow.
    press(&mut app, true);
    let tap = sounds_over(&mut app, 3);
    press(&mut app, false);
    let slap = sounds_over(&mut app, 2);
    assert!(
        tap.iter().any(|(_, s)| *s == SoundId::BowDrawLow),
        "{tap:?}"
    );
    assert!(
        slap.iter().any(|(_, s)| *s == SoundId::BowDryFire),
        "{slap:?}"
    );
    assert!(
        slap.iter().all(|(_, s)| *s != SoundId::BowRelease),
        "{slap:?}"
    );
    assert_eq!(arrows(&app), stocked, "no arrow used");
    assert!(
        app.world().resource::<Hands>().since_release < 0.0,
        "nothing flew"
    );
    // A full draw creaks low, mid and high, once each, then looses.
    press(&mut app, true);
    let draw: Vec<SoundId> = sounds_over(&mut app, 45)
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| {
            matches!(
                s,
                SoundId::BowDrawLow | SoundId::BowDrawMid | SoundId::BowDrawHigh
            )
        })
        .collect();
    assert_eq!(
        draw,
        vec![
            SoundId::BowDrawLow,
            SoundId::BowDrawMid,
            SoundId::BowDrawHigh
        ]
    );
    // Held on past the onset of fatigue, the bow groans once.
    let held = sounds_over(&mut app, 190);
    let groans = held.iter().filter(|(_, s)| *s == SoundId::BowCreak).count();
    assert_eq!(groans, 1, "{held:?}");
    press(&mut app, false);
    let shot = sounds_over(&mut app, 2);
    assert!(
        shot.iter().all(|(_, s)| *s != SoundId::BowDryFire),
        "{shot:?}"
    );
    assert!(arrows(&app)[ArrowKind::Broadhead.index()] < stocked[ArrowKind::Broadhead.index()]);
    assert!(app.world().resource::<Hands>().since_release >= 0.0);
}

#[test]
fn the_string_is_bare_while_the_next_arrow_comes_out() {
    assert!((RENOCK - 0.35).abs() < f32::EPSILON);
    assert!(arrow_on_string(true, -1.0), "never shot");
    assert!(!arrow_on_string(true, 0.0));
    assert!(!arrow_on_string(true, RENOCK - 0.01));
    assert!(arrow_on_string(true, RENOCK));
    assert!(!arrow_on_string(false, 5.0), "the quiver slot is empty");
}

#[test]
fn the_next_arrow_comes_out_while_the_bow_is_put_away_but_not_while_paused() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.sword = true;
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    let since = |app: &App| app.world().resource::<Hands>().since_release;
    let select = |app: &mut App, equip: Equip| {
        app.world_mut().resource_mut::<PlayerInventory>().0.selected = Some(equip);
    };
    let press = |app: &mut App, down: bool| {
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Primary, down);
    };
    press(&mut app, true);
    run(&mut app, 40);
    press(&mut app, false);
    run(&mut app, 1);
    let shot = since(&app);
    assert!((0.0..RENOCK).contains(&shot), "just shot: {shot}");
    // Paused at once: the hand waits too.
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    run(&mut app, 30);
    assert!((since(&app) - shot).abs() < f32::EPSILON, "paused");
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::None;
    // The sword at once; half a second later the bow again.
    select(&mut app, Equip::Sword);
    run(&mut app, 30);
    select(&mut app, Equip::Bow);
    run(&mut app, 1);
    assert!(since(&app) >= RENOCK, "{}", since(&app));
    assert!(arrow_on_string(true, since(&app)), "the next arrow is on");
}

#[test]
fn a_new_draw_waits_until_the_next_arrow_is_on_the_string() {
    let mut app = game_app();
    let mut inv = quiver();
    inv.selected = Some(Equip::Bow);
    arm(&mut app, inv);
    let broadheads = |app: &App| {
        app.world().resource::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()]
    };
    let bow = |app: &App| app.world().resource::<Hands>().bow;
    let since = |app: &App| app.world().resource::<Hands>().since_release;
    hold_primary(&mut app, true);
    run(&mut app, 40);
    hold_primary(&mut app, false);
    run(&mut app, 1);
    assert_eq!(broadheads(&app), 1, "one arrow loosed");
    // Pressed again at once: the hand is still at the quiver, so the bow
    // stays slack and letting go looses nothing.
    hold_primary(&mut app, true);
    run(&mut app, 10);
    assert_eq!(bow(&app), BowState::Idle);
    hold_primary(&mut app, false);
    let tap = sounds_over(&mut app, 2);
    assert!(
        tap.iter()
            .all(|(_, s)| !matches!(s, SoundId::BowRelease | SoundId::BowDryFire)),
        "{tap:?}"
    );
    assert_eq!(
        broadheads(&app),
        1,
        "nothing loosed while the arrow comes out"
    );
    // Held through the end of the wait, the draw starts once the arrow is on.
    hold_primary(&mut app, true);
    run(&mut app, 5);
    assert!(since(&app) < RENOCK, "{}", since(&app));
    assert_eq!(bow(&app), BowState::Idle);
    run(&mut app, 10);
    assert!(since(&app) >= RENOCK, "{}", since(&app));
    assert!(bow(&app).draw_power() > 0.0, "{:?}", bow(&app));
}

#[test]
fn only_a_bow_in_hand_with_an_arrow_on_the_string_has_one_nocked() {
    let mut inv = Inventory::new();
    assert_eq!(nocked_shown(&inv, -1.0), None, "no bow");
    inv.bow = true;
    inv.add_arrows(ArrowKind::Fire, 1);
    inv.select_arrow(ArrowKind::Fire).unwrap();
    assert_eq!(nocked_shown(&inv, -1.0), Some(ArrowKind::Fire));
    assert_eq!(nocked_shown(&inv, 0.1), None, "taking a new arrow");
    assert_eq!(nocked_shown(&inv, RENOCK), Some(ArrowKind::Fire));
    inv.selected = Some(Equip::Sword);
    assert_eq!(nocked_shown(&inv, -1.0), None, "bow put away");
}

#[test]
fn a_loosed_fire_arrows_light_sticks_lights_around_and_burns_down() {
    let mut app = game_app();
    let target = app.world().resource::<LevelLayout>().targets[0];
    place(&mut app, Vec3::new(target.x, 0.0, -6.0), target);
    let mut inv = quiver();
    inv.arrows[ArrowKind::Fire.index()] = 1;
    inv.selected = Some(Equip::Bow);
    inv.arrow_kind = ArrowKind::Fire;
    arm(&mut app, inv);
    shoot(&mut app, 50);
    let (arrow, at, vel) = app
        .world_mut()
        .query::<(Entity, &crate::arrows::Arrow, &Transform)>()
        .iter(app.world())
        .map(|(e, a, t)| (e, *a, t.translation))
        .find(|(_, a, _)| a.stuck)
        .map(|(e, a, at)| (e, at, a.vel))
        .unwrap();
    let id = rr_core::light::LightId(crate::arrows::ARROW_LIGHT_IDS + arrow.index_u32());
    // Stuck in the target, it still lights the air in front of it: the
    // face it sits on does not hide it.
    let field = &app.world().resource::<crate::stealth::LightFieldRes>().0;
    let occ = &app.world().resource::<crate::stealth::Occluders>().0;
    let front = at - vel.normalize() * 0.5;
    let source = field.get(id).unwrap();
    assert!(source.lit);
    let shine = source.contribution_at(crate::bridge::v3(front), occ);
    let reach = 0.5 / crate::arrows::FIRE_ARROW_REACH;
    let open = rr_core::stealth::FIRE_ARROW_LIGHT * rr_core::light::falloff(reach);
    assert!((shine - open).abs() < 1e-4, "{shine} vs {open}");
    let glow = |app: &mut App| {
        app.world_mut()
            .query_filtered::<&ChildOf, With<crate::viewmodel::fire::ArrowFire>>()
            .iter(app.world())
            .filter(|c| c.parent() == arrow)
            .count()
    };
    assert_eq!(glow(&mut app), 1);
    // Eight seconds later it has burnt down; the shaft stays.
    run(&mut app, 8 * 60);
    assert!(
        app.world()
            .resource::<crate::stealth::LightFieldRes>()
            .0
            .get(id)
            .is_none()
    );
    assert_eq!(glow(&mut app), 0);
    assert!(app.world().get_entity(arrow).is_ok());
}
