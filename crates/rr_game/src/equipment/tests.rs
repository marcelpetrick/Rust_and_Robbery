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
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::{AwarenessState, MAIL_SLASH_POINTS, SLASH_POINTS, THRUST_POINTS};
use rr_core::health::Health;
use rr_core::inventory::InventoryError;
use rr_core::stealth::{NoiseEvent, NoiseKind};
use std::time::Duration;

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
}

#[test]
fn each_stroke_is_judged_as_its_own_strike() {
    use rr_core::arc::Strike;
    for from_right in [true, false] {
        assert_eq!(
            strike(Stroke::Slash { from_right }),
            Strike::Slash { from_right }
        );
        assert_eq!(strike(Stroke::Thrust { from_right }), Strike::Thrust);
    }
    assert_eq!(strike(Stroke::Cosh), Strike::Cosh);
}

#[test]
fn the_phase_runs_over_the_fast_part_and_stands_while_the_cut_waits() {
    let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    // A tapped cut reaches the start of its arc after the 0.12 s wind-up.
    let start = Blow::start(Equip::Sword, true).unwrap();
    let mut tapped = start;
    tapped.advance(0.12, false);
    let (before, after) = phases(&start, &tapped);
    close(before, -0.8);
    close(after, 0.0);
    // Held, it waits at the top: the blade stands still just short of the
    // edge where the cut begins, so a body over that edge is not met yet.
    let mut wound = start;
    wound.advance(0.2, true);
    let (from, top) = phases(&start, &wound);
    close(from, -0.8);
    assert_eq!(top, WOUND_UP);
    let mut waits = wound;
    waits.advance(0.05, true);
    assert_eq!(phases(&wound, &waits), (WOUND_UP, WOUND_UP));
    // Let go, it starts just below 0, so the edge where it starts counts.
    let mut cut = waits;
    cut.advance(0.03, false);
    let (before, after) = phases(&waits, &cut);
    assert_eq!(before, WOUND_UP);
    close(after, 0.2);
    // Held on to 0.3 s it turns into a thrust; both ends count as thrust,
    // from the top of the wind-up.
    let mut thrust = waits;
    thrust.advance(0.1, true);
    assert!(matches!(thrust.stroke, Stroke::Thrust { .. }));
    let (before, after) = phases(&waits, &thrust);
    close(before, -0.75);
    close(after, -1.0 / 3.0);
    // The cosh lands at the end of its strike, 0.23 s after the press.
    let cosh = Blow::start(Equip::Blackjack, true).unwrap();
    let mut struck = cosh;
    struck.advance(0.23, false);
    close(phases(&cosh, &struck).1, 1.0);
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
    // The dummy stands 0.7 m ahead and 0.6 m right of the leaned eye: 41°
    // right and 0.92 m away, inside the cosh's 30° and the 19° its body
    // reaches beyond that (Q72). From the upright eye, 0.35 m to the left,
    // it lies 54° right and 1.18 m away, in reach but beyond 30° and 15°.
    let ahead = lean.forward.with_y(0.0).normalize();
    let eye = lean.eye.with_y(0.0);
    let feet = eye + ahead * 0.7 + lean.right * 0.6;
    let bearing = |from: Vec3| (feet - from.with_y(0.0)).angle_between(ahead).to_degrees();
    let edge = |from: Vec3| {
        let ground = (feet - from).xz().length();
        assert!(ground < 1.5, "in the cosh's reach: {ground}");
        30.0 + (rr_core::body::BODY_RADIUS / ground).asin().to_degrees()
    };
    let (leaned, upright) = (bearing(lean.eye), bearing(lean.upright));
    assert!(leaned < edge(lean.eye) - 5.0, "{leaned}");
    assert!(upright > edge(lean.upright) + 5.0, "{upright}");
    app.world_mut()
        .query_filtered::<&mut Transform, With<Dummy>>()
        .single_mut(app.world_mut())
        .unwrap()
        .translation = feet;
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
        .filter(|a| !a.stuck)
        .count()
}

/// Every arrow there is, in flight, stuck or lying.
fn arrows_there(app: &mut App) -> usize {
    app.world_mut()
        .query::<&crate::arrows::Arrow>()
        .iter(app.world())
        .count()
}

/// Where each arrow that has come to rest lies, relative to `feet`.
fn arrows_at_rest(app: &mut App, feet: Vec3) -> Vec<Vec3> {
    app.world_mut()
        .query::<(&crate::arrows::Arrow, &Transform)>()
        .iter(app.world())
        .filter(|(a, _)| a.stuck)
        .map(|(_, t)| t.translation - feet)
        .collect()
}

/// True when `at`, relative to a guard's feet, lies on his floor within
/// 0.6 m of his middle: where an arrow that glanced off him comes down.
fn at_his_feet(at: Vec3) -> bool {
    at.y.abs() < 1e-3 && at.xz().length() < 0.6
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
    assert_eq!(arrows_there(&mut app), 0);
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
    assert_eq!(arrows_there(&mut app), 0);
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
    assert_eq!(arrows_there(&mut app), 0);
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
    assert_eq!(brain(&app, g).points, 0, "nothing lands at the press");
    run(&mut app, 21);
    let b = brain(&app, g);
    assert_eq!(b.points, SLASH_POINTS);
    assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    assert_eq!(app.world().resource::<Mission>().0.kills, 0);
    // Now he fights and parries from the front (design 6.3): the second
    // cut goes into the recovery after his blow.
    let recovery = frames_until(&mut app, 600, |app| {
        brain(app, g)
            .fight
            .is_some_and(|f| f.phase == rr_core::ai::FightPhase::Recovery)
    });
    assert!(recovery <= 600, "he strikes and recovers");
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
    // The drawing goes with the blow at once, not when it would have ended.
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Hands>().shown,
        crate::viewmodel::blow::Shown::default()
    );
    run(&mut app, 29);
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
    // A press before the gate opens is lost.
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
fn a_press_during_a_thrust_recovery_strikes_once_the_gate_is_open() {
    // Early control (X7 of the swing study): the 0.55 s from the start of
    // the last blow are the only wait. A thrust held for its 0.3 s is
    // still coming back then, and a press cuts at once, from where the
    // drawn sword stands.
    let mut app = swordsman();
    hold_primary(&mut app, true);
    run(&mut app, 25);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    hold_primary(&mut app, false);
    // 0.6 s after the press: the gate is open, the thrust has landed and
    // is still coming back.
    run(&mut app, 11);
    assert!(app.world().resource::<Hands>().swing.abs() < f32::EPSILON);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    assert_eq!(dummy_now(&mut app).cuts, 1);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 1);
    assert_eq!(stroke_now(&app), Some(Stroke::Slash { from_right: false }));
    let hands = *app.world().resource::<Hands>();
    assert!(hands.next_from_right);
    assert!((hands.swing - SWING_TIME).abs() < f32::EPSILON);
    assert!(
        matches!(hands.shown.from, Some((b, _)) if b.stroke == Stroke::Thrust { from_right: true }),
        "{:?}",
        hands.shown
    );
    run(&mut app, 40);
    assert_eq!(dummy_now(&mut app).cuts, 2, "the second blow landed");
}

/// Presses the attack once and, over the next `frames` frames, how far
/// the drawn blow runs behind the rules' one (0 without a blow) and
/// whether the rules' blow is still under way.
fn lag_over(app: &mut App, frames: usize) -> Vec<(f32, bool)> {
    command(app, GameCommand::Primary);
    (0..frames)
        .map(|_| {
            run(app, 1);
            let hands = app.world().resource::<Hands>();
            let lag = match (hands.blow, hands.shown.blow) {
                (Some(rule), Some(drawn)) => rule.t - drawn.t,
                _ => 0.0,
            };
            (lag, hands.blow.is_some())
        })
        .collect()
}

#[test]
fn the_hit_stop_starts_on_a_body_never_on_a_miss_or_a_wall() {
    use crate::viewmodel::blow::HIT_STOP;
    let frame = 1.0 / 60.0;
    // A cut that wounds a guard: the drawing stands from the frame that
    // lands, for 65 ms, and the rules' blow ends when it would anyway.
    let mut app = arc_scene(Equip::Sword);
    let g = post(
        &mut app,
        bearing(0.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
    );
    command(&mut app, GameCommand::Primary);
    let mut lags = Vec::new();
    let mut landed = None;
    let mut hit_under_way = 0;
    for n in 0..40 {
        run(&mut app, 1);
        let hands = app.world().resource::<Hands>();
        hit_under_way += usize::from(hands.blow.is_some());
        lags.push(
            hands
                .blow
                .zip(hands.shown.blow)
                .map_or(0.0, |(r, s)| r.t - s.t),
        );
        if landed.is_none() && brain(&app, g).points == SLASH_POINTS {
            landed = Some(n);
        }
    }
    let n = landed.expect("the cut wounds him");
    assert!(lags[..=n].iter().all(|l| *l == 0.0), "{lags:?}");
    assert!((lags[n + 3] - 3.0 * frame).abs() < 1e-4, "{lags:?}");
    assert!((lags[n + 4] - HIT_STOP).abs() < 1e-4, "{lags:?}");
    assert!((lags[n + 10] - HIT_STOP).abs() < 1e-4, "{lags:?}");
    // The straw dummy stops the drawing too.
    let mut app = swordsman();
    no_guards(&mut app);
    let dummy = lag_over(&mut app, 30);
    assert_eq!(dummy_now(&mut app).cuts, 1);
    assert!(
        dummy.iter().any(|(l, _)| (l - HIT_STOP).abs() < 1e-4),
        "{dummy:?}"
    );
    // A cut that falls short and one into a wall stop nothing.
    let mut app = arc_scene(Equip::Sword);
    post(
        &mut app,
        bearing(0.0, 1.7),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
    );
    let short = lag_over(&mut app, 40);
    assert!(short.iter().all(|(l, _)| *l == 0.0), "{short:?}");
    let mut app = arc_scene(Equip::Sword);
    let g = post(
        &mut app,
        bearing(0.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
    );
    app.world_mut()
        .resource_mut::<crate::level::StaticWorld>()
        .collision
        .boxes
        .push(crate::collision::Aabb {
            min: SPOT + Vec3::new(-1.0, 0.0, -0.65),
            max: SPOT + Vec3::new(1.0, 3.0, -0.55),
        });
    run(&mut app, 2);
    let walled = lag_over(&mut app, 40);
    assert_eq!(brain(&app, g).points, 0);
    assert!(walled.iter().all(|(l, _)| *l == 0.0), "{walled:?}");
    // The rules' blow ends on the same frame, hit or miss.
    let under_way = |run: &[(f32, bool)]| run.iter().filter(|(_, on)| *on).count();
    assert_eq!(under_way(&short), hit_under_way);
    assert_eq!(under_way(&walled), hit_under_way);
}

#[test]
fn a_press_at_the_gate_is_not_delayed_by_a_hit_stop() {
    use crate::viewmodel::blow::HIT_STOP;
    // A held thrust lands on the dummy 0.51 s after the press; its stop
    // runs to 0.575 s. The gate opens at 0.55 s, and a press then cuts in
    // that very frame.
    let frame = 1.0 / 60.0;
    let mut app = swordsman();
    hold_primary(&mut app, true);
    run(&mut app, 25);
    hold_primary(&mut app, false);
    assert_eq!(stroke_now(&app), Some(Stroke::Thrust { from_right: true }));
    let mut stopped = false;
    for _ in 0..30 {
        let before = *app.world().resource::<Hands>();
        command(&mut app, GameCommand::Primary);
        run(&mut app, 1);
        if stroke_now(&app) == Some(Stroke::Slash { from_right: false }) {
            assert!(before.swing <= frame + 1e-6, "{before:?}");
            stopped = before.shown.landed && before.shown.held < HIT_STOP;
            break;
        }
        assert!(before.swing > frame, "a press with the gate open was lost");
    }
    assert!(stopped, "the stop still ran when the gate opened");
    assert_eq!(app.world().resource::<Hands>().shown.held, 0.0);
}

#[test]
fn a_drawn_blow_outliving_its_rules_holds_in_a_pause_and_ends_with_play() {
    use crate::viewmodel::blow::Shown;
    // A cut into the dummy: its drawing ends 65 ms after the rules' blow.
    let left_over = |app: &mut App| {
        command(app, GameCommand::Primary);
        let n = frames_until(app, 60, |app| {
            let hands = app.world().resource::<Hands>();
            hands.blow.is_none() && hands.shown.blow.is_some()
        });
        assert!(n < 60, "the drawing outlives the rules");
    };
    let mut app = swordsman();
    left_over(&mut app);
    let drawn = app.world().resource::<Hands>().shown;
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    run(&mut app, 3);
    assert_eq!(
        app.world().resource::<Hands>().shown,
        drawn,
        "a pause holds it"
    );
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::None;
    run(&mut app, 10);
    assert_eq!(
        app.world().resource::<Hands>().shown.blow,
        None,
        "it ran out"
    );
    let mut app = swordsman();
    left_over(&mut app);
    command(&mut app, GameCommand::SelectSlot(1));
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Hands>().shown,
        Shown::default(),
        "a switch"
    );
    let mut app = swordsman();
    left_over(&mut app);
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<Hands>().shown,
        Shown::default(),
        "play ends"
    );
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

/// The end of each fixed step of a run, with the age of the blow of the
/// rules then.
#[derive(Resource, Default)]
struct Steps(Vec<(Duration, Option<f32>)>);

/// Pauses and resumes the game `pauses` times through the pause key at
/// `fps`, then presses attack for one frame. Returns the press's moment on
/// the fixed clock (the end of its frame), the end of the fixed step in
/// which the blow was first under way and the blow's age then.
fn a_press_after_pauses(fps: f64, pauses: usize) -> (Duration, Duration, f32) {
    let mut app = swordsman();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / fps,
    )));
    app.init_resource::<Steps>().add_systems(
        FixedUpdate,
        (|time: Res<Time>, hands: Res<Hands>, mut steps: ResMut<Steps>| {
            steps.0.push((time.elapsed(), hands.blow.map(|b| b.t)));
        })
        .after(melee),
    );
    run(&mut app, 3);
    let tap = |app: &mut App, paused: bool| {
        set_key(app, Action::Pause, true);
        run(app, 1);
        set_key(app, Action::Pause, false);
        run(app, 1);
        assert_eq!(app.world().resource::<Overlay>().is_paused(), paused);
    };
    for _ in 0..pauses {
        tap(&mut app, true);
        tap(&mut app, false);
    }
    run(&mut app, 2);
    app.world_mut().resource_mut::<Steps>().0.clear();
    hold_primary(&mut app, true);
    run(&mut app, 1);
    let fixed = app.world().resource::<Time<Fixed>>();
    let pressed = fixed.elapsed() + fixed.overstep();
    hold_primary(&mut app, false);
    run(&mut app, 30);
    let steps = &app.world().resource::<Steps>().0;
    let (end, t) = steps
        .iter()
        .find_map(|&(end, t)| t.map(|t| (end, t)))
        .expect("a blow");
    (pressed, end, t)
}

#[test]
fn a_press_after_ten_pauses_starts_its_blow_in_the_step_of_the_press() {
    // Each pause used to put the presses one frame later on the fixed
    // clock: the frame in which the game pauses moves the world clock on
    // while the fixed steps are held.
    for fps in [60.0, 10.0] {
        let (pressed, end, t) = a_press_after_pauses(fps, 10);
        let step = Duration::from_secs_f64(1.0 / 60.0);
        assert!(
            pressed <= end && end < pressed + step,
            "{fps} fps: pressed at {pressed:?}, the blow began in the step that ended at {end:?}"
        );
        let age = end.saturating_sub(pressed).as_secs_f32();
        assert!(
            (t - age).abs() < 1e-4,
            "{fps} fps: {t} s old, {age} s after the press"
        );
    }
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
    // Eight seconds later it has burnt down and is used up (D10 of plan
    // v0.10.0).
    run(&mut app, 8 * 60);
    assert!(
        app.world()
            .resource::<crate::stealth::LightFieldRes>()
            .0
            .get(id)
            .is_none()
    );
    assert_eq!(glow(&mut app), 0);
    assert!(app.world().get_entity(arrow).is_err());
}

// ---- The arc of a blow (WISH-067; combat design 4.2 and 4.3) ----

/// Where the arc tests stand in the yard: open ground north of the gate
/// path, clear of the braziers.
const SPOT: Vec3 = Vec3::new(9.0, 0.0, 6.0);

/// Takes every guard out of the level, so that a test sets its own scene.
fn no_guards(app: &mut App) {
    let guards: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<crate::guards::GuardBrain>>()
        .iter(app.world())
        .collect();
    for g in guards {
        app.world_mut().despawn(g);
    }
}

/// A guard who stands where he is put and faces along `facing`: a brain, a
/// name and a place, and nothing that walks him or thinks for him. He wears
/// the trainee's kit (militia, no mail).
fn post(app: &mut App, feet: Vec3, facing: Vec3, state: AwarenessState) -> Entity {
    post_in(app, feet, facing, state, crate::guards::model::GERALD)
}

/// A guard as [`post`] puts him, in `body`.
fn post_in(
    app: &mut App,
    feet: Vec3,
    facing: Vec3,
    state: AwarenessState,
    body: crate::guards::model::Look,
) -> Entity {
    let mut brain = rr_core::ai::Guard::new(
        rr_core::ai::GuardId(90),
        crate::bridge::v3(feet),
        Vec::new(),
        7,
    );
    brain.state = state;
    brain.facing = crate::bridge::v3(facing.normalize());
    let info = crate::guards::GuardInfo {
        name: "Kunz".to_string(),
        voice: crate::hud::VoiceId::Trainee,
        body,
        peg: None,
    };
    app.world_mut()
        .spawn((
            crate::guards::GuardBrain(brain),
            info,
            Transform::from_translation(feet),
        ))
        .id()
}

/// A point `metres` from `SPOT` on the ground, `degrees` right of north.
fn bearing(degrees: f32, metres: f32) -> Vec3 {
    let a = degrees.to_radians();
    SPOT + Vec3::new(a.sin(), 0.0, -a.cos()) * metres
}

/// A yard with no guard, the player at `SPOT` looking north with `selected`
/// in hand.
fn arc_scene(selected: Equip) -> App {
    let mut app = game_app();
    no_guards(&mut app);
    arm(&mut app, melee_kit(selected));
    place(&mut app, SPOT, SPOT + Vec3::new(0.0, 1.5, -5.0));
    run(&mut app, 2);
    app
}

/// Holds the attack for 0.4 s, long enough for a thrust, then lets go and
/// lets the thrust run out.
fn thrust(app: &mut App) {
    hold_primary(app, true);
    run(app, 24);
    assert_eq!(
        stroke_now(app).map(Stroke::weapon),
        Some(Equip::Sword),
        "a blow is under way"
    );
    assert!(matches!(stroke_now(app), Some(Stroke::Thrust { .. })));
    run(app, 16);
    hold_primary(app, false);
    run(app, 30);
}

#[test]
fn a_cut_lands_on_each_guard_when_the_blade_passes_him() {
    // The first cut comes from the right: the blade passes 40° right at
    // 10 % of its arc (0.135 s) and 40° left at 90 % (0.255 s), not both
    // at the key pose. Frame 1 presses, so frame n ends (n - 1) / 60 s
    // into the blow: frames 10 and 17.
    for (degrees, frame) in [(40.0, 10), (-40.0, 17)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(degrees, 1.2),
            Vec3::NEG_Z,
            AwarenessState::Routine,
        );
        command(&mut app, GameCommand::Primary);
        let cut = frames_until(&mut app, 40, |app| {
            brain(app, g).state == AwarenessState::Dead
        });
        assert_eq!(cut, frame, "{degrees}°");
    }
}

#[test]
fn one_cut_hits_one_guard_even_with_two_in_its_arc() {
    let mut app = arc_scene(Equip::Sword);
    let right = post(
        &mut app,
        bearing(30.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    let left = post(
        &mut app,
        bearing(-30.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    assert_eq!(brain(&app, right).state, AwarenessState::Dead);
    assert_eq!(brain(&app, left).points, 0);
    assert_eq!(app.world().resource::<Mission>().0.kills, 1);
}

#[test]
fn a_turn_across_north_during_a_cut_sweeps_only_what_the_blade_crosses() {
    // The view turns right by 0.02 rad a frame and passes north between
    // frames 10 and 11, while the blade sweeps. The yaw wraps there from
    // just above 0 to just below a full circle; that is a small turn, not
    // a circle that would carry the guard behind the player past the blade.
    let mut app = arc_scene(Equip::Sword);
    let behind = post(
        &mut app,
        bearing(180.0, 1.0),
        Vec3::Z,
        AwarenessState::Routine,
    );
    app.world_mut().resource_mut::<PlayerState>().yaw = 0.21;
    command(&mut app, GameCommand::Primary);
    for _ in 0..40 {
        look_right(&mut app, 0.02);
        run(&mut app, 1);
    }
    let yaw = app.world().resource::<PlayerState>().yaw;
    assert!((yaw - (std::f32::consts::TAU - 0.59)).abs() < 1e-3, "{yaw}");
    assert_eq!(brain(&app, behind).points, 0);
    assert_eq!(brain(&app, behind).state, AwarenessState::Routine);
}

/// Turns the view `radians` to the right in the next frame, as the mouse
/// would.
fn look_right(app: &mut App, radians: f32) {
    let sensitivity = app
        .world()
        .resource::<crate::input::InputBindings>()
        .mouse_sensitivity;
    app.world_mut().resource_mut::<VirtualInput>().look = Vec2::new(radians / sensitivity, 0.0);
}

#[test]
fn a_flick_of_more_than_half_a_circle_in_one_frame_turns_the_way_the_mouse_went() {
    // In the middle of a cut from the right the view flicks 190° in one
    // frame. Flicked left, the view sweeps across a guard 100° left, and he
    // meets the blade, which sweeps right to left, in front. Flicked right,
    // the view turns away from him round the back, and he ends 70° right,
    // outside the arc: untouched. Read the short way round (170° the other
    // way), both would come out the other way.
    for (degrees, cut) in [(-190.0_f32, true), (190.0, false)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(-100.0, 1.2),
            Vec3::NEG_Z,
            AwarenessState::Routine,
        );
        command(&mut app, GameCommand::Primary);
        // Frame 13 runs from 0.183 s to 0.2 s into the blow: the blade
        // crosses the view centre then.
        run(&mut app, 12);
        assert_eq!(brain(&app, g).points, 0, "{degrees}: not before the flick");
        look_right(&mut app, degrees.to_radians());
        run(&mut app, 1);
        let turn = app.world().resource::<PlayerState>().turn;
        assert!((turn - degrees.to_radians()).abs() < 1e-4, "{turn}");
        run(&mut app, 30);
        let hit = brain(&app, g).state == AwarenessState::Dead;
        assert_eq!(hit, cut, "flicked {degrees}°");
    }
}

#[test]
fn a_blow_that_crosses_a_body_hits_it() {
    // Q72: a guard counts when any part of his body is in the arc. Each
    // guard's centre stands outside the arc, his body over its edge. A
    // thrust (15° either side) meets a guard 18° right at 0.8 m. The first
    // cut (50° either side, from the right) meets a guard 60° right at
    // 0.7 m as it starts, and one 60° left as it ends. A guard 80° right
    // at 0.7 m keeps his whole body outside.
    let mut app = arc_scene(Equip::Sword);
    let g = post(
        &mut app,
        bearing(18.0, 0.8),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
    );
    thrust(&mut app);
    assert_eq!(brain(&app, g).points, THRUST_POINTS, "thrust at 18°");
    for (degrees, points) in [(60.0_f32, SLASH_POINTS), (-60.0, SLASH_POINTS), (80.0, 0)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(degrees, 0.7),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        command(&mut app, GameCommand::Primary);
        run(&mut app, 40);
        assert_eq!(brain(&app, g).points, points, "cut at {degrees}°");
    }
}

#[test]
fn a_cut_held_wound_up_meets_nobody_until_it_is_let_go() {
    // Held, the sword waits at the top of its wind-up, at the edge where the
    // first cut (from the right) begins. A guard 60° right at 0.7 m reaches
    // over that edge (Q72), and one 50.003° right at 1.0 m stands a hair
    // beyond it, within the tolerance of the edge. The blade meets each only
    // once it moves: not while it waits, and at once when it is let go.
    for (degrees, ground) in [(60.0, 0.7), (50.003, 1.0)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(degrees, ground),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        hold_primary(&mut app, true);
        run(&mut app, 12);
        assert_eq!(
            stroke_now(&app),
            Some(Stroke::Slash { from_right: true }),
            "wound up on the right"
        );
        assert_eq!(brain(&app, g).points, 0, "held 0.2 s, {degrees}°");
        hold_primary(&mut app, false);
        run(&mut app, 30);
        assert_eq!(brain(&app, g).points, SLASH_POINTS, "let go, {degrees}°");
        // Held on into a thrust, the blow is not spent on him while it
        // waits: the lunge meets the guard straight ahead.
        let mut app = arc_scene(Equip::Sword);
        let side = post(
            &mut app,
            bearing(degrees, ground),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        let ahead = post(
            &mut app,
            bearing(0.0, 1.2),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        thrust(&mut app);
        assert_eq!(
            brain(&app, ahead).points,
            THRUST_POINTS,
            "the guard ahead, {degrees}°"
        );
        assert_eq!(brain(&app, side).points, 0, "the guard beside, {degrees}°");
    }
}

#[test]
fn a_thrust_between_two_guards_hits_the_nearer() {
    // Neither shields the other (10° either side of the view); the nearer
    // takes the thrust whichever came into the world first.
    for near_first in [false, true] {
        let mut app = arc_scene(Equip::Sword);
        let (near_at, far_at) = (bearing(-10.0, 1.0), bearing(10.0, 1.5));
        let (near, far) = if near_first {
            let near = post(&mut app, near_at, Vec3::NEG_Z, AwarenessState::Alerted);
            (
                near,
                post(&mut app, far_at, Vec3::NEG_Z, AwarenessState::Alerted),
            )
        } else {
            let far = post(&mut app, far_at, Vec3::NEG_Z, AwarenessState::Alerted);
            (
                post(&mut app, near_at, Vec3::NEG_Z, AwarenessState::Alerted),
                far,
            )
        };
        thrust(&mut app);
        assert_eq!(
            brain(&app, near).points,
            THRUST_POINTS,
            "near first: {near_first}"
        );
        assert_eq!(brain(&app, far).points, 0, "near first: {near_first}");
    }
}

#[test]
fn a_sweep_passes_a_dummy_while_a_guard_stands_in_the_arc() {
    // The cut passes the dummy (straight ahead) before the guard 30° to
    // the left; with the guard in reach the dummy is spared and he is cut.
    // A guard beyond the 1.6 m reach (1.7 m) spares nobody: the dummy takes
    // the cut and he is not touched.
    for (metres, guard_cut) in [(1.3, true), (1.7, false)] {
        let mut app = game_app();
        no_guards(&mut app);
        let dummy = app.world().resource::<LevelLayout>().dummy;
        arm(&mut app, melee_kit(Equip::Sword));
        let me = dummy + Vec3::new(0.0, 0.0, 1.2);
        place(&mut app, me, dummy + Vec3::Y * 1.2);
        run(&mut app, 2);
        let a = (-30.0_f32).to_radians();
        let g = post(
            &mut app,
            me + Vec3::new(a.sin(), 0.0, -a.cos()) * metres,
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        command(&mut app, GameCommand::Primary);
        run(&mut app, 40);
        assert_eq!(
            brain(&app, g).points,
            SLASH_POINTS * u8::from(guard_cut),
            "{metres} m"
        );
        assert_eq!(
            dummy_now(&mut app).cuts,
            u32::from(!guard_cut),
            "{metres} m"
        );
    }
}

#[test]
fn a_blow_through_a_wall_misses() {
    // A wall between the eye and the guard stops the cut. A low wall
    // that leaves the line to his eye free does not.
    for (top, cut) in [(3.0, false), (0.9, true)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(0.0, 1.2),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        app.world_mut()
            .resource_mut::<crate::level::StaticWorld>()
            .collision
            .boxes
            .push(crate::collision::Aabb {
                min: SPOT + Vec3::new(-1.0, 0.0, -0.65),
                max: SPOT + Vec3::new(1.0, top, -0.55),
            });
        run(&mut app, 2);
        command(&mut app, GameCommand::Primary);
        run(&mut app, 40);
        assert_eq!(
            brain(&app, g).points,
            SLASH_POINTS * u8::from(cut),
            "wall {top} m high"
        );
    }
}

#[test]
fn a_door_shut_during_the_wind_up_stops_the_blow() {
    // The shed door stands open; the player coshes a guard inside from
    // the doorway. Left open, he goes down. Shut while the cosh is raised,
    // the leaf takes the blow.
    for shut in [false, true] {
        let mut app = telling_app();
        no_guards(&mut app);
        arm(&mut app, melee_kit(Equip::Blackjack));
        let set_door = |app: &mut App, open: bool| {
            app.world_mut()
                .query::<&mut crate::interact::Door>()
                .single_mut(app.world_mut())
                .unwrap()
                .open = open;
        };
        set_door(&mut app, true);
        run(&mut app, 90);
        let inside = Vec3::new(-16.4, 0.0, -9.5);
        let g = post(&mut app, inside, Vec3::NEG_Z, AwarenessState::Routine);
        place(
            &mut app,
            Vec3::new(-16.4, 0.0, -8.1),
            inside + Vec3::Y * 1.2,
        );
        run(&mut app, 2);
        command(&mut app, GameCommand::Primary);
        run(&mut app, 3);
        if shut {
            set_door(&mut app, false);
        }
        run(&mut app, 30);
        let expected = if shut {
            AwarenessState::Routine
        } else {
            AwarenessState::Unconscious
        };
        assert_eq!(brain(&app, g).state, expected, "shut: {shut}");
        assert_eq!(
            app.world().resource::<Mission>().0.knockouts,
            u32::from(!shut)
        );
    }
}

#[test]
fn a_cut_as_the_door_opens_meets_the_leaf_where_it_is_drawn() {
    // Final review, #3: a guard stands 0.5 m behind the shut shed door. The
    // thief opens it and cuts at once. The door's collider jumps to the open
    // end, but at the cut's contact the leaf has swung only about a third of
    // the way and still stands in the line: the cut meets the leaf. With the
    // door opened long before, the same cut wounds him.
    for opened_before in [true, false] {
        let mut app = telling_app();
        no_guards(&mut app);
        arm(&mut app, melee_kit(Equip::Sword));
        let set_door = |app: &mut App, open: bool| {
            app.world_mut()
                .query::<&mut crate::interact::Door>()
                .single_mut(app.world_mut())
                .unwrap()
                .open = open;
        };
        if opened_before {
            set_door(&mut app, true);
            run(&mut app, 90);
        }
        let inside = Vec3::new(-16.4, 0.0, -9.5);
        let g = post(&mut app, inside, Vec3::NEG_Z, AwarenessState::Alerted);
        place(
            &mut app,
            Vec3::new(-16.4, 0.0, -8.1),
            inside + Vec3::Y * 1.2,
        );
        run(&mut app, 2);
        set_door(&mut app, true);
        command(&mut app, GameCommand::Primary);
        run(&mut app, 40);
        let door = app
            .world_mut()
            .query::<&crate::interact::Door>()
            .single(app.world())
            .unwrap()
            .t;
        assert!(door > 0.99, "the door is open by now: {door}");
        assert_eq!(
            brain(&app, g).points,
            SLASH_POINTS * u8::from(opened_before),
            "opened before: {opened_before}"
        );
    }
}

#[test]
fn unconscious_dead_and_carried_guards_are_never_in_the_arc() {
    // An unconscious guard right in front of a standing one does not take
    // the cut and does not shield him; a dead one and a carried one are
    // passed over too.
    let mut app = arc_scene(Equip::Sword);
    let out = post(
        &mut app,
        bearing(0.0, 0.8),
        Vec3::NEG_Z,
        AwarenessState::Unconscious,
    );
    let dead = post(
        &mut app,
        bearing(25.0, 1.0),
        Vec3::NEG_Z,
        AwarenessState::Dead,
    );
    // The carried guard is awake and rides on the player's shoulder, 0.25 m
    // to the right. The filter on `Carried` keeps him out of the targets:
    // the arc is never even asked about him.
    let carried = post(
        &mut app,
        bearing(35.0, 1.0),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    app.world_mut()
        .entity_mut(carried)
        .insert(crate::guards::Carried);
    let up = post(
        &mut app,
        bearing(0.0, 1.4),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    assert_eq!(brain(&app, up).state, AwarenessState::Dead);
    assert_eq!(brain(&app, out).state, AwarenessState::Unconscious);
    assert_eq!(brain(&app, carried).state, AwarenessState::Routine);
    assert_eq!(brain(&app, carried).points, 0);
    let seen = &app.world().resource::<LastFrame>().feet;
    assert!(
        !seen.contains_key(&carried),
        "the carried guard is no target"
    );
    assert!(seen.contains_key(&up), "the standing guard is one");
    assert_eq!(brain(&app, dead).points, 0);
    assert_eq!(app.world().resource::<Mission>().0.kills, 1);
}

#[test]
fn a_sleeper_in_bed_is_in_the_arc() {
    let mut app = game_app();
    app.world_mut()
        .write_message(crate::flow::FlowRequest::Start(
            rr_core::campaign::MissionId::Warehouse,
        ));
    run(&mut app, 2);
    let (g, feet, facing) = app
        .world_mut()
        .query::<(
            Entity,
            &crate::guards::GuardInfo,
            &crate::guards::GuardBrain,
            &Transform,
        )>()
        .iter(app.world())
        .find(|(_, info, ..)| info.name == "Ewald")
        .map(|(e, _, b, t)| (e, t.translation, crate::bridge::vec3(b.0.facing)))
        .expect("Ewald sleeps in his hut");
    let b = brain(&app, g);
    assert!(
        (b.params.view_distance - crate::guards::SLEEPER_VIEW).abs() < f32::EPSILON,
        "asleep"
    );
    assert_eq!(b.state, AwarenessState::Routine);
    arm(&mut app, melee_kit(Equip::Sword));
    let me = feet + facing.with_y(0.0).normalize() * 1.2;
    place(&mut app, me, feet + Vec3::Y * 1.2);
    run(&mut app, 2);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    assert_eq!(brain(&app, g).state, AwarenessState::Dead);
    assert_eq!(app.world().resource::<Mission>().0.kills, 1);
}

#[test]
fn a_thrust_and_a_slash_wound_alike() {
    // At 1.5 m both give an alert guard without mail three points and do
    // not kill him. At 1.7 m only the thrust reaches: its lunge adds 15 cm
    // to the 1.6 m.
    for (metres, slash_reaches) in [(1.5, true), (1.7, false)] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(0.0, metres),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        command(&mut app, GameCommand::Primary);
        run(&mut app, 40);
        assert_eq!(
            brain(&app, g).points,
            SLASH_POINTS * u8::from(slash_reaches),
            "slash at {metres} m"
        );
        let mut app = arc_scene(Equip::Sword);
        let g = post(
            &mut app,
            bearing(0.0, metres),
            Vec3::NEG_Z,
            AwarenessState::Alerted,
        );
        thrust(&mut app);
        let b = brain(&app, g);
        assert_eq!(b.points, THRUST_POINTS, "thrust at {metres} m");
        assert!(!b.state.is_incapacitated(), "{:?}", b.state);
    }
}

#[test]
fn a_slash_on_mail_gives_two_points_and_a_thrust_three() {
    // A sentry's kit (the sergeant's, with mail): the tier comes from the
    // look the guard is drawn in.
    let sentry = crate::guards::model::OTTOKAR;
    assert!(sentry.tier.armoured());
    let mut app = arc_scene(Equip::Sword);
    let g = post_in(
        &mut app,
        bearing(0.0, 1.5),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
        sentry,
    );
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    assert_eq!(brain(&app, g).points, MAIL_SLASH_POINTS);
    let mut app = arc_scene(Equip::Sword);
    let g = post_in(
        &mut app,
        bearing(0.0, 1.5),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
        sentry,
    );
    thrust(&mut app);
    assert_eq!(brain(&app, g).points, THRUST_POINTS);
}

/// Patrol pace of the cosh table of combat design 4.2, in m/s.
const PATROL_PACE: f32 = 1.4;

/// Coshes a guard who walks north at `PATROL_PACE` away from a player who
/// follows at `follow` m/s, the attack pressed `press` metres behind him
/// (eye to feet, on the ground). Both move by script, evenly with time.
/// True when he goes down.
fn cosh_behind_a_patrol(press: f32, follow: f32, crouched: bool) -> bool {
    let mut app = arc_scene(Equip::Blackjack);
    if crouched {
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Crouch, true);
        run(&mut app, 60);
        assert_eq!(
            app.world().resource::<PlayerState>().stance(),
            crate::player::motor::Stance::Crouching
        );
    }
    let start = SPOT + Vec3::new(0.0, 0.0, -press);
    let g = post(&mut app, start, Vec3::NEG_Z, AwarenessState::Routine);
    command(&mut app, GameCommand::Primary);
    for k in 0..30 {
        let t = k as f32 / 60.0;
        let me = SPOT + Vec3::new(0.0, 0.0, -follow * t);
        {
            let mut s = app.world_mut().resource_mut::<PlayerState>();
            s.body.position = me;
            s.previous = me;
        }
        let feet = start + Vec3::new(0.0, 0.0, -PATROL_PACE * t);
        app.world_mut().get_mut::<Transform>(g).unwrap().translation = feet;
        app.world_mut()
            .get_mut::<crate::guards::GuardBrain>(g)
            .unwrap()
            .0
            .pos = crate::bridge::v3(feet);
        run(&mut app, 1);
    }
    brain(&app, g).state == AwarenessState::Unconscious
}

#[test]
fn a_crouched_player_following_a_walking_patrol_coshes_him() {
    assert!(cosh_behind_a_patrol(1.5, 1.6, true));
}

#[test]
fn the_cosh_behind_a_walking_patrol_lands_from_the_press_distances_of_the_table() {
    // The cosh lands 0.23 s after the press and reaches 1.5 m: the press
    // must come within 1.5 - (1.4 - follow) x 0.23 m. Each row is hit
    // 0.01 m inside that and missed 0.01 m beyond it.
    for (follow, crouched, table) in [(0.0, false, 1.18), (1.6, true, 1.55), (3.0, false, 1.87)] {
        let limit = 1.5 - (PATROL_PACE - follow) * 0.23;
        assert!((limit - table).abs() < 0.005, "{limit} against {table}");
        assert!(
            cosh_behind_a_patrol(limit - 0.01, follow, crouched),
            "{follow} m/s inside"
        );
        assert!(
            !cosh_behind_a_patrol(limit + 0.01, follow, crouched),
            "{follow} m/s beyond"
        );
    }
}

/// Whether a guard at `guard` below a player standing where he is now
/// reaches him, by the rule of the guard's blow (`rr_core::body`) and the
/// guard's sight line to the player's eye or chest.
fn guard_reaches(app: &App, guard: Vec3) -> bool {
    use crate::bridge::v3;
    use rr_core::light::Occlusion;
    let state = *app.world().resource::<PlayerState>();
    let occ = &app.world().resource::<crate::stealth::Occluders>().0;
    let eye = guard + Vec3::Y * crate::guards::model::eye_height(&crate::guards::model::GERALD);
    let me = state.position();
    let ground = me.xz().distance(guard.xz());
    let seen = !occ.blocked(v3(eye), v3(me + Vec3::Y * state.eye_height))
        || !occ.blocked(v3(eye), v3(crate::stealth::chest(&state)));
    rr_core::body::GUARD_BLOW.reaches(ground, me.y - guard.y) && seen
}

/// On a top at `me`, cuts at guards standing on the floor `metres` east of
/// the player, one after another, and checks each against the guard's own
/// reach: the player's cut lands exactly where the guard's blow would.
/// Returns the distances at which both reach.
fn reach_alike(app: &mut App, me: Vec3, crouched: bool, floor: f32) -> Vec<f32> {
    arm(app, melee_kit(Equip::Sword));
    no_guards(app);
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Crouch, crouched);
    place(app, me, me + Vec3::new(5.0, 0.0, 0.0));
    run(app, 60);
    place(app, me, me + Vec3::new(5.0, -1.0, 0.0));
    run(app, 2);
    let mut reached = Vec::new();
    for metres in [1.2, 1.55, 1.65, 1.8] {
        let feet = Vec3::new(me.x + metres, floor, me.z);
        let expected = guard_reaches(app, feet);
        let g = post(app, feet, Vec3::NEG_Z, AwarenessState::Alerted);
        command(app, GameCommand::Primary);
        run(app, 40);
        assert_eq!(
            brain(app, g).points,
            SLASH_POINTS * u8::from(expected),
            "{metres} m, crouched {crouched}"
        );
        if expected {
            reached.push(metres);
        }
        app.world_mut().despawn(g);
        run(app, 2);
    }
    reached
}

#[test]
fn a_player_on_the_hall_crates_and_the_guard_below_reach_alike() {
    // The tea chests of the warehouse hall: 1.5 m high, x -8 to -5.
    for crouched in [false, true] {
        let mut app = game_app();
        app.world_mut()
            .write_message(crate::flow::FlowRequest::Start(
                rr_core::campaign::MissionId::Warehouse,
            ));
        run(&mut app, 2);
        let reached = reach_alike(&mut app, Vec3::new(-5.4, 1.5, -0.5), crouched, 0.0);
        assert_eq!(reached, vec![1.2, 1.55], "crouched {crouched}");
    }
}

#[test]
fn a_player_on_a_table_and_the_guard_beside_it_reach_alike() {
    // The shed table of the yard: 0.8 m high, x -19.1 to -18.1.
    let mut app = game_app();
    let reached = reach_alike(&mut app, Vec3::new(-18.6, 0.8, -12.8), false, 0.0);
    assert_eq!(reached, vec![1.2, 1.55]);
}

// ---- What a hit sounds and looks like (WISH-067; combat design 10, 11) ----

#[test]
fn a_sword_hit_plays_the_blade_hit_once() {
    // A cut on a guard in reach rings once, whether it wounds or kills
    // him; a cut that falls short, a cut into the straw dummy and a cosh
    // play no blade hit.
    let blade_hits = |app: &mut App| {
        sounds_over(app, 40)
            .iter()
            .filter(|(_, s)| *s == SoundId::BladeHit)
            .count()
    };
    for (metres, state, rings, after) in [
        (1.2, AwarenessState::Alerted, 1, AwarenessState::Alerted),
        (1.2, AwarenessState::Routine, 1, AwarenessState::Dead),
        (1.7, AwarenessState::Alerted, 0, AwarenessState::Alerted),
    ] {
        let mut app = arc_scene(Equip::Sword);
        let g = post(&mut app, bearing(0.0, metres), Vec3::NEG_Z, state);
        command(&mut app, GameCommand::Primary);
        assert_eq!(blade_hits(&mut app), rings, "{metres} m, {state:?}");
        assert_eq!(brain(&app, g).state, after, "{metres} m, {state:?}");
    }
    let mut app = swordsman();
    no_guards(&mut app);
    command(&mut app, GameCommand::Primary);
    assert_eq!(blade_hits(&mut app), 0, "the dummy");
    assert_eq!(dummy_now(&mut app).cuts, 1);
    let mut app = arc_scene(Equip::Blackjack);
    let g = post(
        &mut app,
        bearing(0.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    command(&mut app, GameCommand::Primary);
    let heard = sounds_over(&mut app, 40);
    assert!(
        heard.iter().all(|(_, s)| *s != SoundId::BladeHit),
        "{heard:?}"
    );
    assert_eq!(brain(&app, g).state, AwarenessState::Unconscious);
}

/// Frames during which `guard` flinches over the next `frames` frames,
/// and the largest weight of his flinch.
fn flinch_frames(app: &mut App, guard: Entity, frames: usize) -> (usize, f32) {
    let (mut count, mut most) = (0, 0.0_f32);
    for _ in 0..frames {
        run(app, 1);
        if let Some(f) = app.world().get::<crate::flinch::Flinch>(guard) {
            count += 1;
            most = most.max(f.weight());
        }
    }
    (count, most)
}

#[test]
fn a_wound_plays_a_flinch_of_a_quarter_second() {
    // An alert guard survives the first cut and flinches for 0.25 s: 15
    // frames at 60 fps, give or take the frame that starts it.
    let mut app = arc_scene(Equip::Sword);
    let g = post(
        &mut app,
        bearing(0.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Alerted,
    );
    command(&mut app, GameCommand::Primary);
    let (frames, most) = flinch_frames(&mut app, g, 60);
    assert_eq!(brain(&app, g).points, SLASH_POINTS);
    // The frame of the wound and fourteen more: the fifteenth step of
    // 1/60 s reaches 0.25 s and ends it.
    assert_eq!(frames, 15);
    assert!((most - 1.0).abs() < 0.05, "{most}");
    assert!(app.world().get::<crate::flinch::Flinch>(g).is_none());
    // A cut that kills plays today's fall, not a flinch.
    let mut app = arc_scene(Equip::Sword);
    let g = post(
        &mut app,
        bearing(0.0, 1.2),
        Vec3::NEG_Z,
        AwarenessState::Routine,
    );
    command(&mut app, GameCommand::Primary);
    assert_eq!(flinch_frames(&mut app, g, 60).0, 0);
    assert_eq!(brain(&app, g).state, AwarenessState::Dead);
}

// ---- what a guard saw at contact (Q62, Q83, study T1) ----

/// What a test pins on each fixed tick, between the stealth rules and the
/// guards: the player's visibility, and whether the guard feels a bump.
#[derive(Resource, Clone, Copy)]
struct Pin {
    visibility: f32,
    bump: bool,
}

fn pin_sight(
    pin: Res<Pin>,
    mut exposure: ResMut<crate::stealth::PlayerExposure>,
    mut walks: Query<&mut crate::guards::GuardWalk>,
) {
    exposure.visibility = pin.visibility;
    if pin.bump {
        for mut w in &mut walks {
            w.bump = crate::guards::BUMP_MEMORY;
        }
    }
}

/// Keeps every guard where he stands, facing as he faces, whatever he
/// thinks.
fn hold_still(
    mut q: Query<(
        &mut crate::guards::GuardIntent,
        &mut crate::guards::GuardWalk,
    )>,
) {
    for (mut i, mut w) in &mut q {
        i.goal = None;
        i.speed = 0.0;
        i.face = None;
        w.path.clear();
    }
}

/// One guard's brain as a blow meets it: his state, his points and what
/// he saw on his last tick.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Snap {
    state: AwarenessState,
    points: u8,
    sight: rr_core::ai::Sight,
}

/// Each change `melee` made to a guard: the brain just before and just
/// after it.
#[derive(Resource, Default)]
struct Contacts {
    before: Vec<Snap>,
    changes: Vec<(Snap, Snap)>,
}

fn snaps(q: &Query<(&crate::guards::GuardBrain, &crate::guards::LastSight)>) -> Vec<Snap> {
    q.iter()
        .map(|(b, s)| Snap {
            state: b.0.state,
            points: b.0.points,
            sight: s.0,
        })
        .collect()
}

fn snap_before(
    mut c: ResMut<Contacts>,
    q: Query<(&crate::guards::GuardBrain, &crate::guards::LastSight)>,
) {
    c.before = snaps(&q);
}

fn snap_after(
    mut c: ResMut<Contacts>,
    q: Query<(&crate::guards::GuardBrain, &crate::guards::LastSight)>,
) {
    let after = snaps(&q);
    let before = std::mem::take(&mut c.before);
    for (b, a) in before.into_iter().zip(after) {
        if (b.state, b.points) != (a.state, a.points) {
            c.changes.push((b, a));
        }
    }
}

/// Pins the sight with `pin` and watches each blow.
fn watch(app: &mut App, pin: Pin) {
    app.insert_resource(pin)
        .init_resource::<Contacts>()
        .add_systems(
            FixedUpdate,
            (
                pin_sight
                    .after(crate::stealth::StealthUpdate)
                    .before(crate::guards::GuardUpdate),
                hold_still
                    .after(crate::guards::guard_think)
                    .before(crate::guards::guard_move),
            ),
        )
        .add_systems(
            FixedUpdate,
            (
                snap_before
                    .after(crate::guards::GuardUpdate)
                    .after(crate::vitals::apply_damage)
                    .before(melee),
                snap_after.after(melee),
            ),
        );
}

/// Runs frames at `fps` for `seconds`.
fn run_for(app: &mut App, fps: f64, seconds: f64) {
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / fps),
    ));
    // Whole frames; the products are small and exact enough.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * fps).ceil() as usize;
    run(app, frames);
}

/// A guard who thinks, `metres` north of the player at `SPOT`, facing
/// `facing`, in `state`, in the trainee's kit (no mail).
fn thinker(app: &mut App, metres: f32, facing: Vec3, state: AwarenessState) -> Entity {
    let feet = bearing(0.0, metres);
    let info = crate::guards::GuardInfo {
        name: "Kunz".to_string(),
        voice: crate::hud::VoiceId::Trainee,
        body: crate::guards::model::GERALD,
        peg: None,
    };
    let mut brain = rr_core::ai::Guard::new(
        rr_core::ai::GuardId(90),
        crate::bridge::v3(crate::guards::eye_of(feet, &info)),
        Vec::new(),
        7,
    );
    brain.state = state;
    brain.facing = crate::bridge::v3(facing.normalize());
    match state {
        AwarenessState::Investigating => {
            brain.suspicion = rr_core::ai::INVESTIGATE_AT;
            brain.last_known = Some(crate::bridge::v3(SPOT));
        }
        AwarenessState::Searching => {
            // Searching a point 10 m north, which he never reaches.
            let far = crate::bridge::v3(bearing(0.0, 10.0));
            brain.suspicion = 1.0;
            brain.last_known = Some(far);
            brain.search_points = vec![far];
        }
        _ => {}
    }
    app.world_mut()
        .spawn((
            crate::guards::GuardBrain(brain),
            info,
            crate::guards::GuardIntent::default(),
            crate::guards::GuardWalk {
                placed: true,
                ..Default::default()
            },
            Transform::from_translation(feet)
                .with_rotation(Quat::from_rotation_y(crate::guards::yaw_towards(facing))),
        ))
        .id()
}

/// A real sleeper as the level makes one (`GuardRole::Sleeper`: the
/// trainee's kit and eyes that reach 1 m), `metres` north of the player at
/// `SPOT`, in bed and facing him. He thinks; nothing walks him.
fn sleeper(app: &mut App, metres: f32) -> Entity {
    let def = rr_core::campaign::layout::GuardDef {
        id: rr_core::ai::GuardId(91),
        name: "Ewald",
        role: rr_core::campaign::layout::GuardRole::Sleeper,
        route: vec![crate::bridge::v3(bearing(0.0, metres))],
    };
    let (info, mut brain, feet) = crate::guards::mission_guard(&def, 7, None);
    assert!(brain.asleep());
    brain.facing = crate::bridge::v3(Vec3::Z);
    app.world_mut()
        .spawn((
            crate::guards::GuardBrain(brain),
            info,
            crate::guards::GuardIntent::default(),
            crate::guards::GuardWalk {
                placed: true,
                ..Default::default()
            },
            Transform::from_translation(feet)
                .with_rotation(Quat::from_rotation_y(crate::guards::yaw_towards(Vec3::Z))),
        ))
        .id()
}

/// What one blow met and left: the brain at contact and just after it.
fn the_contact(app: &App) -> (Snap, Snap) {
    let c = &app.world().resource::<Contacts>().changes;
    assert_eq!(c.len(), 1, "one blow, one change: {c:?}");
    c[0]
}

/// The frame rates each blow is checked at.
const RATES: [f64; 3] = [10.0, 30.0, 144.0];

/// One slash at a thinking guard `metres` north, at each of [`RATES`]:
/// the brain at contact and just after it, the same at every rate.
fn slash_at_each_rate(pin: Pin, metres: f32, facing: Vec3, state: AwarenessState) -> (Snap, Snap) {
    let (pressed, cut) = slash_after_each_rate(pin, 0.1, |app| thinker(app, metres, facing, state));
    assert!(
        pressed.iter().all(|s| s.state == state),
        "before the press: {pressed:?}"
    );
    cut
}

/// One slash, at each of [`RATES`], at the guard `spawn` puts into the
/// scene, pressed after `wait` seconds: his brain at the press at each
/// rate, and the brain at contact and just after it, the same at every
/// rate.
fn slash_after_each_rate(
    pin: Pin,
    wait: f64,
    spawn: impl Fn(&mut App) -> Entity,
) -> (Vec<Snap>, (Snap, Snap)) {
    let (pressed, cuts): (Vec<Snap>, Vec<(Snap, Snap)>) = RATES
        .iter()
        .map(|&fps| {
            let mut app = arc_scene(Equip::Sword);
            watch(&mut app, pin);
            let g = spawn(&mut app);
            run_for(&mut app, fps, wait);
            let pressed = Snap {
                state: brain(&app, g).state,
                points: brain(&app, g).points,
                sight: app.world().get::<crate::guards::LastSight>(g).unwrap().0,
            };
            command(&mut app, GameCommand::Primary);
            run_for(&mut app, fps, 0.6);
            (pressed, the_contact(&app))
        })
        .unzip();
    assert!(cuts.iter().all(|c| *c == cuts[0]), "{cuts:?}");
    (pressed, cuts[0])
}

/// `sight`, compared to `strength` within a millionth.
fn assert_sight(sight: rr_core::ai::Sight, strength: f32, bumped: bool) {
    assert!(
        (sight.strength - strength).abs() < 1e-6 && sight.bumped == bumped,
        "{sight:?}, not {strength} bumped {bumped}"
    );
}

#[test]
fn a_sword_from_the_front_wounds_an_investigating_guard() {
    // He stares at a player of visibility 0.25 from 1.2 m: strength 0.4666.
    let pin = Pin {
        visibility: 0.25,
        bump: false,
    };
    let (at, after) = slash_at_each_rate(pin, 1.2, Vec3::Z, AwarenessState::Investigating);
    assert_eq!(at.state, AwarenessState::Investigating);
    assert_eq!(at.points, 0);
    assert_sight(at.sight, 0.466_559_44, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, SLASH_POINTS)
    );
}

#[test]
fn a_sword_from_the_front_wounds_a_guard_who_sees_the_player_faintly_in_the_dark() {
    // N1's dark case: crouched and still in light 0.03, visibility 0.0119;
    // from 1.2 m he sees the player at 0.0222, faint but not nothing.
    let pin = Pin {
        visibility: 0.0119,
        bump: false,
    };
    let (at, after) = slash_at_each_rate(pin, 1.2, Vec3::Z, AwarenessState::Investigating);
    assert_eq!(at.state, AwarenessState::Investigating);
    assert_sight(at.sight, 0.022_208_23, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, SLASH_POINTS)
    );
}

#[test]
fn a_blade_in_the_back_kills_a_bumped_guard_who_is_not_hunting() {
    // A bump lets him feel the player in any direction (strength 1.0), but
    // a blade in his back still kills him while he is not hunting yet.
    let pin = Pin {
        visibility: 0.0119,
        bump: true,
    };
    // The bump has made him suspicious by contact, not hunting.
    let (at, after) = slash_at_each_rate(pin, 1.2, Vec3::NEG_Z, AwarenessState::Routine);
    assert_eq!(at.state, AwarenessState::Suspicious);
    assert_sight(at.sight, 1.0, true);
    assert_eq!((after.state, after.points), (AwarenessState::Dead, 0));
    // The same bump with his face to the blade: wounded.
    let (at, after) = slash_at_each_rate(pin, 1.2, Vec3::Z, AwarenessState::Routine);
    assert_eq!(at.state, AwarenessState::Suspicious);
    assert_sight(at.sight, 1.0, true);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, SLASH_POINTS)
    );
}

#[test]
fn a_hunting_guard_cut_from_behind_takes_points() {
    // Searching, in the dark, his back to the player: he sees nothing, but
    // a hunting guard takes points from every side.
    let pin = Pin {
        visibility: 0.0,
        bump: false,
    };
    let (at, after) = slash_at_each_rate(pin, 1.2, Vec3::NEG_Z, AwarenessState::Searching);
    assert_eq!(at.state, AwarenessState::Searching);
    assert_sight(at.sight, 0.0, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, SLASH_POINTS)
    );
}

#[test]
fn a_guard_who_is_down_sees_nothing_on_his_next_tick() {
    // The bump would give 1.0 to a guard on his feet; once he is dead, his
    // next tick sees nothing (a second safety: the hit rules read the state
    // first).
    let mut app = arc_scene(Equip::Sword);
    watch(
        &mut app,
        Pin {
            visibility: 0.5,
            bump: true,
        },
    );
    let g = thinker(&mut app, 1.2, Vec3::NEG_Z, AwarenessState::Routine);
    run(&mut app, 2);
    let seen = app.world().get::<crate::guards::LastSight>(g).unwrap().0;
    assert_sight(seen, 1.0, true);
    command(&mut app, GameCommand::Primary);
    run(&mut app, 40);
    let (at, after) = the_contact(&app);
    assert_eq!(at.state, AwarenessState::Suspicious);
    assert_sight(at.sight, 1.0, true);
    assert_eq!((after.state, after.points), (AwarenessState::Dead, 0));
    assert_eq!(brain(&app, g).state, AwarenessState::Dead);
    let seen = app.world().get::<crate::guards::LastSight>(g).unwrap().0;
    assert_eq!(seen, rr_core::ai::Sight::default());
}

/// A quicksave with a thinking guard who sees the player from 1.2 m, a
/// load, and one slash pressed right after it, at `fps`: his sight after
/// the load frame, and the brain at contact and just after.
fn slash_after_a_load(fps: f64) -> (rr_core::ai::Sight, (Snap, Snap)) {
    let mut app = arc_scene(Equip::Sword);
    watch(
        &mut app,
        Pin {
            visibility: 0.25,
            bump: false,
        },
    );
    let g = thinker(&mut app, 1.2, Vec3::Z, AwarenessState::Investigating);
    run_for(&mut app, fps, 0.1);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quicksaved."
    );
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 1);
    assert_eq!(
        app.world().resource::<crate::hud::Notice>().text,
        "Quickloaded."
    );
    let after_load = app.world().get::<crate::guards::LastSight>(g).unwrap().0;
    command(&mut app, GameCommand::Primary);
    run_for(&mut app, fps, 0.6);
    (after_load, the_contact(&app))
}

#[test]
fn the_first_blow_after_a_load_reads_the_last_fixed_tick() {
    // The load runs after the fixed ticks of its frame, so his sight reads
    // nothing until his next tick; a cut lands 0.195 s after its press, by
    // when his ticks see the player again.
    for fps in RATES {
        let (after_load, (at, after)) = slash_after_a_load(fps);
        assert_eq!(after_load, rr_core::ai::Sight::default(), "{fps} fps");
        assert_eq!(at.state, AwarenessState::Investigating, "{fps} fps");
        assert_sight(at.sight, 0.466_559_44, false);
        assert_eq!(
            (after.state, after.points),
            (AwarenessState::Alerted, SLASH_POINTS),
            "{fps} fps"
        );
    }
}

// ---- moving with a drawn bow (design 4.6, Q63, Q81) ----

/// Ground speed and climbing rate of the player's last fixed step, in m/s.
fn step_speed(app: &App) -> (f32, f32) {
    let s = app.world().resource::<PlayerState>();
    let step = (s.position() - s.previous) * 60.0;
    (step.xz().length(), step.y)
}

/// Holds `keys` for 0.5 s to settle into the pace, then 0.5 s more: the
/// fastest ground speed and climbing rate of those last 30 steps.
fn top_speed(app: &mut App, keys: &[Action]) -> (f32, f32) {
    let set = |app: &mut App, down: bool| {
        let mut input = app.world_mut().resource_mut::<VirtualInput>();
        for k in keys {
            input.set(*k, down);
        }
    };
    set(app, true);
    run(app, 30);
    let mut top = (0.0_f32, 0.0_f32);
    for _ in 0..30 {
        run(app, 1);
        let (ground, climb) = step_speed(app);
        top = (top.0.max(ground), top.1.max(climb));
    }
    set(app, false);
    top
}

/// The bow in hand with twenty broadheads, the player at `SPOT` looking
/// north, no guard in the yard.
fn archer() -> App {
    let mut app = arc_scene(Equip::Bow);
    app.world_mut().resource_mut::<PlayerInventory>().0.arrows[ArrowKind::Broadhead.index()] = 20;
    app
}

/// Puts the player back at `SPOT`, looking north, standing still.
fn back_to_spot(app: &mut App) {
    place(app, SPOT, SPOT + Vec3::new(0.0, 1.5, -5.0));
    run(app, 1);
}

fn bow_drawn(app: &App) -> bool {
    matches!(
        app.world().resource::<Hands>().bow,
        BowState::Drawing { .. } | BowState::Held { .. }
    )
}

#[test]
fn a_drawn_bow_slows_the_player_to_crouch_speed() {
    let close = |got: f32, want: f32, what: &str| {
        assert!((got - want).abs() < 1e-3, "{what}: {got}, not {want}");
    };
    // Drawn or held: capped; slack: free, but for the nock after a shot.
    assert_eq!(bow_cap(BowState::Idle, -1.0), None);
    assert_eq!(bow_cap(BowState::Drawing { t: 0.1 }, -1.0), Some(1.6));
    assert_eq!(bow_cap(BowState::Held { t: 2.0 }, -1.0), Some(1.6));
    assert_eq!(bow_cap(BowState::Idle, 0.0), Some(1.6));
    assert_eq!(bow_cap(BowState::Idle, RENOCK - 0.001), Some(1.6));
    assert_eq!(bow_cap(BowState::Idle, RENOCK), None);
    assert_eq!(
        bow_cap(BowState::Drawing { t: 0.1 }, RENOCK + 1.0),
        Some(1.6)
    );
    let mut app = archer();
    // Without a draw he walks at 3.0 m/s, backwards too.
    close(
        top_speed(&mut app, &[Action::Back]).0,
        3.0,
        "walking back, bow slack",
    );
    // Drawn, every pace is held to the crouch speed of 1.6 m/s.
    back_to_spot(&mut app);
    hold_primary(&mut app, true);
    run(&mut app, 2);
    assert!(bow_drawn(&app));
    close(
        top_speed(&mut app, &[Action::Forward]).0,
        1.6,
        "walking forwards",
    );
    back_to_spot(&mut app);
    close(top_speed(&mut app, &[Action::Back]).0, 1.6, "walking back");
    back_to_spot(&mut app);
    let sprint = top_speed(&mut app, &[Action::Back, Action::Sprint]).0;
    close(sprint, 1.6, "sprinting back");
    back_to_spot(&mut app);
    let crouched = top_speed(&mut app, &[Action::Back, Action::Crouch]).0;
    close(crouched, 1.6, "crouched");
    // On the rampart's ladder his whole speed is 1.6 m/s: the climb and
    // the lean into the rungs (half of it) together, so he rises at
    // 1.6 x 1.6 / 1.79 = 1.43 m/s, not 2.0.
    place(
        &mut app,
        Vec3::new(16.6, 0.0, 0.0),
        Vec3::new(20.0, 1.6, 0.0),
    );
    let lean = 1.6_f32.hypot(0.8);
    close(
        top_speed(&mut app, &[Action::Forward]).1,
        1.6 * 1.6 / lean,
        "climbing",
    );
    // A badly hurt player who is slower stays slower: crouched at
    // 1.6 x 0.6 = 0.96 m/s; walking he would make 1.8 m/s and is held to 1.6.
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0
        .damage(85.0, rr_core::health::DamageCause::Fall);
    back_to_spot(&mut app);
    let hurt = top_speed(&mut app, &[Action::Back, Action::Crouch]).0;
    close(hurt, 0.96, "hurt and crouched");
    back_to_spot(&mut app);
    close(
        top_speed(&mut app, &[Action::Back]).0,
        1.6,
        "hurt and walking",
    );
    app.world_mut()
        .resource_mut::<crate::vitals::PlayerHealth>()
        .0 = rr_core::health::Health::new(100.0);
    assert!(bow_drawn(&app), "the draw held all along");
    // Loosed, he walks at full speed again.
    hold_primary(&mut app, false);
    run(&mut app, 2);
    assert!(!bow_drawn(&app));
    back_to_spot(&mut app);
    close(
        top_speed(&mut app, &[Action::Back]).0,
        3.0,
        "after the shot",
    );
    // Drawn again and put away for the sword: full speed again.
    hold_primary(&mut app, true);
    run(&mut app, 30);
    assert!(bow_drawn(&app));
    select(&mut app, Equip::Sword);
    run(&mut app, 2);
    assert!(!bow_drawn(&app));
    back_to_spot(&mut app);
    close(top_speed(&mut app, &[Action::Back]).0, 3.0, "bow put away");
    hold_primary(&mut app, false);
}

/// Seconds until the wounded guard 3 m north of a player who backs away
/// south with a drawn bow (sprinting if `sprint`) has closed to fight range
/// and his fight begins, within 2.5 s.
fn reached_backing_away(sprint: bool) -> Option<f32> {
    let mut app = archer();
    let g = wounded_pursuer(&mut app);
    hold_primary(&mut app, true);
    let mut input = app.world_mut().resource_mut::<VirtualInput>();
    input.set(Action::Back, true);
    input.set(Action::Sprint, sprint);
    for frame in 1..=150_u16 {
        run(&mut app, 1);
        assert!(
            bow_drawn(&app) || frame < 3,
            "frame {frame}: the bow is drawn"
        );
        assert!(rr_core::ai::pace(&brain(&app, g)) < 1.0, "he is wounded");
        if brain(&app, g).fight.is_some() {
            return Some(f32::from(frame) / 60.0);
        }
    }
    None
}

/// A guard with one arrow wound (2 points, pace x0.75) 3 m north of the
/// player at `SPOT`, pursuing him; the player's visibility is pinned at
/// 0.5.
fn wounded_pursuer(app: &mut App) -> Entity {
    app.insert_resource(Pin {
        visibility: 0.5,
        bump: false,
    })
    .add_systems(
        FixedUpdate,
        pin_sight
            .after(crate::stealth::StealthUpdate)
            .before(crate::guards::GuardUpdate),
    );
    let g = thinker(app, 3.0, Vec3::Z, AwarenessState::Pursuit);
    let mut b = app
        .world_mut()
        .get_mut::<crate::guards::GuardBrain>(g)
        .unwrap();
    b.0.suspicion = 1.0;
    b.0.last_known = Some(crate::bridge::v3(SPOT));
    b.0.points = rr_core::ai::BODY_ARROW_POINTS;
    g
}

#[test]
fn a_wounded_guard_closes_to_fight_range_on_a_player_who_backs_away_with_a_drawn_bow() {
    // He runs at 3.8 x 0.75 = 2.85 m/s; a drawn bow holds the player to
    // 1.6 m/s, walking or sprinting backwards, so he closes in to 2.0 m,
    // where his fight begins; `a_backpedalling_archer_is_hit_in_the_game`
    // follows the fight to the blow.
    let walking = reached_backing_away(false);
    let sprinting = reached_backing_away(true);
    // From 3 m, 1 m at 1.25 m/s after his first look: under 1.5 s.
    assert!(
        walking.is_some_and(|t| t < 1.5),
        "walking back: {walking:?}"
    );
    assert_eq!(sprinting, walking, "sprinting back");
}

#[test]
fn a_backpedalling_archer_is_hit_in_the_game() {
    // The wounded guard after a player who backs away with a drawn bow: he
    // runs in at 2.85 m/s to the stand-off, winds up at once (a drawn bow
    // within 4 m cuts his pause) and steps after him at 1.4 m/s, so his
    // practice sword lands.
    let mut app = archer();
    let g = wounded_pursuer(&mut app);
    hold_primary(&mut app, true);
    set_key(&mut app, Action::Back, true);
    let hp = |app: &App| app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    let start = hp(&app);
    let hit = (1..=240_u16).find(|_| {
        run(&mut app, 1);
        start - hp(&app) > 30.0
    });
    println!("hit after {hit:?} steps");
    assert!(hit.is_some(), "never hit; {:?}", brain(&app, g).fight);
    assert!(bow_drawn(&app), "the draw held all along");
    assert_eq!(brain(&app, g).points, rr_core::ai::BODY_ARROW_POINTS);
}

fn set_key(app: &mut App, key: Action, down: bool) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(key, down);
}

fn in_the_air(app: &App) -> bool {
    let s = app.world().resource::<PlayerState>();
    !s.grounded() && !s.body.climbing
}

/// Runs one frame: the ground speed of its step, and whether the cap was
/// set for it (the cap set in one frame holds the steps of the next).
fn capped_frame(app: &mut App) -> (f32, bool) {
    let capped = app.world().resource::<SpeedCap>().0.is_some();
    run(app, 1);
    (step_speed(app).0, capped)
}

#[test]
fn a_draw_waits_for_the_ground_or_a_ladder() {
    use crate::player::motor::{Body, Mantle};
    let mut body = Body::at(Vec3::ZERO);
    let drawing = BowState::Drawing { t: 0.1 };
    // In the air a new draw waits; one under way goes on.
    assert!(!may_draw(BowState::Idle, &body));
    assert!(may_draw(drawing, &body));
    assert!(may_draw(BowState::Held { t: 0.0 }, &body));
    body.mantle = Some(Mantle {
        from: Vec3::ZERO,
        to: Vec3::Y,
        elapsed: 0.0,
    });
    assert!(!may_draw(BowState::Idle, &body), "pulling up a ledge");
    body.mantle = None;
    body.grounded = true;
    assert!(may_draw(BowState::Idle, &body));
    body.grounded = false;
    body.climbing = true;
    assert!(may_draw(BowState::Idle, &body));
}

/// Jumps from `SPOT` at `fps` and presses the attack once he is off the
/// ground; lets go of it in the air if `let_go`. Whether the bow stayed
/// slack all through the air, and whether it is drawn at the end of the
/// frame he lands in.
fn press_in_the_air(fps: f64, let_go: bool) -> (bool, bool) {
    let mut app = archer();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / fps),
    ));
    set_key(&mut app, Action::Jump, true);
    run(&mut app, 1);
    set_key(&mut app, Action::Jump, false);
    // A frame at 144 fps may hold no fixed step: the jump waits for one.
    for _ in 0..3 {
        if !in_the_air(&app) {
            run(&mut app, 1);
        }
    }
    assert!(in_the_air(&app), "{fps} fps: he jumped");
    hold_primary(&mut app, true);
    let mut slack = true;
    for frame in 1.. {
        assert!(frame < 300, "{fps} fps: he never lands");
        if let_go && frame == 2 {
            hold_primary(&mut app, false);
        }
        run(&mut app, 1);
        if !in_the_air(&app) {
            break;
        }
        slack &= !bow_drawn(&app);
    }
    let drawn = bow_drawn(&app);
    hold_primary(&mut app, false);
    (slack, drawn)
}

#[test]
fn a_press_in_the_air_draws_once_he_stands() {
    // The string is not drawn in the air: a press waits, and the draw
    // starts in the frame he lands in, if the button is still held.
    for fps in RATES {
        assert_eq!(press_in_the_air(fps, false), (true, true), "{fps} fps");
        assert_eq!(press_in_the_air(fps, true), (true, false), "{fps} fps");
    }
    // A draw begun on the ground goes on in the air, and looses there.
    let mut app = archer();
    hold_primary(&mut app, true);
    run(&mut app, 2);
    assert!(bow_drawn(&app));
    set_key(&mut app, Action::Jump, true);
    run(&mut app, 1);
    set_key(&mut app, Action::Jump, false);
    for _ in 0..30 {
        run(&mut app, 1);
        assert!(in_the_air(&app) && bow_drawn(&app));
    }
    hold_primary(&mut app, false);
    run(&mut app, 1);
    assert!(in_the_air(&app));
    assert_eq!(arrows_in_flight(&mut app), 1, "loosed in the air");
    // On a ladder the string draws.
    let mut app = archer();
    place(
        &mut app,
        Vec3::new(16.6, 0.0, 0.0),
        Vec3::new(20.0, 1.6, 0.0),
    );
    set_key(&mut app, Action::Forward, true);
    run(&mut app, 20);
    set_key(&mut app, Action::Forward, false);
    hold_primary(&mut app, true);
    run(&mut app, 2);
    let s = app.world().resource::<PlayerState>();
    assert!(s.body.climbing && !s.grounded(), "{:?}", s.body);
    assert!(bow_drawn(&app), "drawn on the ladder");
    hold_primary(&mut app, false);
}

#[test]
fn the_cap_holds_while_the_next_arrow_is_nocked() {
    // Back and sprint held all through: drawn, he backs away at 1.6 m/s,
    // and after the shot too, until the next arrow is on the string
    // (RENOCK, 0.35 s), even if he puts the bow away at once.
    for put_away in [false, true] {
        let mut app = archer();
        set_key(&mut app, Action::Back, true);
        set_key(&mut app, Action::Sprint, true);
        hold_primary(&mut app, true);
        run(&mut app, 30);
        hold_primary(&mut app, false);
        run(&mut app, 1);
        assert_eq!(app.world().resource::<Hands>().since_release, 0.0);
        assert!(!bow_drawn(&app));
        if put_away {
            select(&mut app, Equip::Sword);
        }
        let mut capped = 0_u16;
        while app.world().resource::<SpeedCap>().0.is_some() {
            let (speed, cap) = capped_frame(&mut app);
            assert!(cap && speed <= 1.6 + 1e-3, "{put_away}: {speed}");
            capped += 1;
            assert!(capped < 60, "{put_away}: the cap never ends");
        }
        let since = app.world().resource::<Hands>().since_release;
        assert!(arrow_on_string(true, since), "{put_away}: {since}");
        // 21 frames of 1/60 s: the nock takes 0.35 s.
        assert_eq!(capped, 21, "{put_away}");
        // Then the sprint comes back.
        let (top, _) = top_speed(&mut app, &[Action::Back, Action::Sprint]);
        assert!((top - 5.5).abs() < 1e-3, "{put_away}: {top}");
    }
    // A dry fire looses nothing: the cap ends with the draw.
    let mut app = archer();
    hold_primary(&mut app, true);
    run(&mut app, 6);
    hold_primary(&mut app, false);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<SpeedCap>().0, None);
    assert_eq!(arrows_in_flight(&mut app), 0);
}

#[test]
fn nobody_runs_with_a_drawn_bow() {
    use crate::player::motor::Motion::{Running, Sneaking, Walking};
    // Sprint held with a drawn bow is a walk: the motion, and with it the
    // footsteps, the visibility and the word on screen, are the walk's;
    // crouched, the sneak's.
    let mut app = archer();
    hold_primary(&mut app, true);
    run(&mut app, 2);
    let word = |app: &App| crate::hud::status_text(app.world().resource::<PlayerState>(), None);
    for (keys, motion, said) in [
        (&[Action::Back, Action::Sprint][..], Walking, "walking"),
        (
            &[Action::Back, Action::Sprint, Action::Crouch][..],
            Sneaking,
            "sneaking",
        ),
    ] {
        back_to_spot(&mut app);
        for k in keys {
            set_key(&mut app, *k, true);
        }
        for frame in 0..40 {
            run(&mut app, 1);
            if frame >= 5 {
                assert_eq!(app.world().resource::<PlayerState>().motion(), motion);
                assert!(word(&app).contains(said), "{}", word(&app));
            }
        }
        for k in keys {
            set_key(&mut app, *k, false);
        }
    }
    assert!(bow_drawn(&app));
    // Slack again and the nock done, the same keys run.
    hold_primary(&mut app, false);
    run(&mut app, 30);
    back_to_spot(&mut app);
    set_key(&mut app, Action::Back, true);
    set_key(&mut app, Action::Sprint, true);
    run(&mut app, 10);
    assert_eq!(app.world().resource::<PlayerState>().motion(), Running);
    assert!(word(&app).contains("running"));
}

/// What an archer who kites the wounded guard of [`wounded_pursuer`] made
/// of it, holding back and sprint all the while.
#[derive(Debug)]
struct Kite {
    /// Seconds until the guard has closed to fight range and his fight
    /// begins, within 6 s.
    reached: Option<f32>,
    /// The draw power of each arrow loosed.
    powers: Vec<f32>,
    /// Fastest ground speed of a step the cap was set for.
    fastest_capped: f32,
    /// Slowest ground speed of a step after the first 20: nothing
    /// stopped him.
    slowest: f32,
    /// Mean speed of his retreat in m/s, from the first capped step to the
    /// start of the fight.
    retreat: f32,
    /// Mean speed of his retreat in m/s over the whole run, the first leap
    /// with the bow slack included.
    overall: f32,
}

/// Plays one of the two loops of the bow's review against the wounded
/// guard. `jumping`: jump whenever he stands and press the attack at the
/// first take-off; otherwise press it at once. Either way he holds it
/// until the draw reaches 0.75 and then lets go, which looses the arrow,
/// and presses again at once. He aims high over the guard: the arrows must
/// not wound him again, so his pace stays at x0.75 and his closing in
/// comes from the loop alone.
fn kite(jumping: bool) -> Kite {
    let mut app = archer();
    place(&mut app, SPOT, SPOT + Vec3::new(0.0, 12.0, -5.0));
    run(&mut app, 1);
    let g = wounded_pursuer(&mut app);
    set_key(&mut app, Action::Back, true);
    set_key(&mut app, Action::Sprint, true);
    let mut kite = Kite {
        reached: None,
        powers: Vec::new(),
        fastest_capped: 0.0,
        slowest: f32::INFINITY,
        retreat: 0.0,
        overall: 0.0,
    };
    let from = app.world().resource::<PlayerState>().position().z;
    let mut pressing = !jumping;
    let mut jumped = false;
    let mut start = None;
    for frame in 1..=360_u16 {
        let (grounded, z) = {
            let s = app.world().resource::<PlayerState>();
            (s.grounded(), s.position().z)
        };
        if jumping {
            jumped = grounded && !jumped;
            set_key(&mut app, Action::Jump, jumped);
            pressing |= !grounded;
        }
        let power = app.world().resource::<Hands>().bow.draw_power();
        hold_primary(&mut app, pressing && power < 0.75);
        let (speed, capped) = capped_frame(&mut app);
        if app.world().resource::<Hands>().since_release == 0.0 {
            kite.powers.push(power);
        }
        if capped {
            kite.fastest_capped = kite.fastest_capped.max(speed);
            start.get_or_insert((frame, z));
        }
        if frame > 20 {
            kite.slowest = kite.slowest.min(speed);
        }
        let b = brain(&app, g);
        assert_eq!(b.points, rr_core::ai::BODY_ARROW_POINTS, "no arrow hit him");
        if b.fight.is_some() {
            kite.reached = Some(f32::from(frame) / 60.0);
            let (first, z0) = start.expect("the cap was set");
            let gone = app.world().resource::<PlayerState>().position().z - z0;
            kite.retreat = gone * 60.0 / f32::from(frame + 1 - first);
            let all = app.world().resource::<PlayerState>().position().z - from;
            kite.overall = all * 60.0 / f32::from(frame);
            break;
        }
    }
    kite
}

#[test]
fn a_wounded_guard_closes_to_fight_range_on_an_archer_who_kites_him() {
    // The two loops of the review: sprint back, jump and shoot from the
    // air; and draw, loose and sprint while the next arrow is nocked. The
    // string draws only on the ground, a take-off with the cap leaves at
    // 1.6 m/s, and the cap holds through the nock, so each retreat stays
    // below his 2.85 m/s and he closes to 2.0 m, where his fight begins.
    // He is there after 134 steps (2.23 s)
    // of the jumping loop and 49 steps (0.82 s) of the other; each loop
    // has loosed one arrow at power 0.75 by then. The jumping loop's first
    // leap, with the bow slack, is the only fast part: over the whole run
    // he backs away at 2.38 m/s, in the loop at 1.67.
    let kites = [true, false].map(|jumping| (jumping, kite(jumping)));
    let pinned = [(134_u16, 1.672, 2.378), (49, 1.585, 1.563)];
    for ((jumping, k), (frames, retreat, overall)) in kites.into_iter().zip(pinned) {
        assert_eq!(
            k.reached,
            Some(f32::from(frames) / 60.0),
            "{jumping}: {k:?}"
        );
        assert_eq!(k.powers.len(), 1, "{jumping}: {k:?}");
        assert!((k.retreat - retreat).abs() < 0.01, "{jumping}: {k:?}");
        assert!((k.overall - overall).abs() < 0.01, "{jumping}: {k:?}");
        assert!(
            k.powers.iter().all(|p| (0.75..0.77).contains(p)),
            "{jumping}: {k:?}"
        );
        assert!(k.fastest_capped <= 1.6 + 1e-3, "{jumping}: {k:?}");
        assert!(k.slowest > 1.5, "{jumping}: {k:?}");
        assert!(k.retreat < 2.85, "{jumping}: {k:?}");
    }
}

// ---- the draw power and the sight an arrow carries to a guard ----

/// Holds the attack for `frames` steps and lets go: the power of the
/// arrow that left the bow.
fn loose_after(app: &mut App, frames: usize) -> f32 {
    hold_primary(app, true);
    run(app, frames);
    hold_primary(app, false);
    run(app, 1);
    app.world_mut()
        .query::<&crate::arrows::Arrow>()
        .iter(app.world())
        .map(|a| a.power)
        .next()
        .expect("an arrow left the bow")
}

/// Where the player aims at a guard of the trainee's height whose feet are
/// at `feet`: the middle of his body.
fn chest_at(feet: Vec3) -> Vec3 {
    feet + Vec3::Y * crate::arrows::BODY_CENTRE * crate::guards::model::GERALD.height
        / crate::arrows::STANDARD_HEIGHT
}

#[test]
fn a_quick_shot_glances_off_an_alert_guard_in_the_game() {
    // The draw power travels with the arrow from the bow to the guard: after
    // 12 steps of draw (0.2 s, power 1/3) a broadhead in the body glances
    // off an alert guard; after a full draw it wounds him.
    for (frames, power, points, lying) in [
        (12, 1.0 / 3.0, 0, 1),
        (
            40,
            crate::arrows::FULL_DRAW,
            rr_core::ai::BODY_ARROW_POINTS,
            0,
        ),
    ] {
        let mut app = archer();
        let feet = bearing(0.0, 4.0);
        let g = post(&mut app, feet, Vec3::Z, AwarenessState::Alerted);
        place(&mut app, SPOT, chest_at(feet));
        run(&mut app, 1);
        let loosed = loose_after(&mut app, frames);
        assert!((loosed - power).abs() < 1e-3, "{frames} steps: {loosed}");
        run(&mut app, 30);
        assert_eq!(arrows_in_flight(&mut app), 0, "{frames} steps: it met him");
        // A glancing arrow lies at his feet; a wound leaves none.
        let rest = arrows_at_rest(&mut app, feet);
        assert_eq!(rest.len(), lying, "{frames} steps: {rest:?}");
        assert!(
            rest.iter().all(|r| at_his_feet(*r)),
            "{frames} steps: {rest:?}"
        );
        let b = brain(&app, g);
        assert_eq!(
            (b.state, b.points),
            (AwarenessState::Alerted, points),
            "{frames} steps"
        );
    }
}

/// Each fixed tick in which an arrow met a guard: the brains just before
/// and just after the arrows flew.
#[derive(Resource, Default)]
struct ArrowContacts {
    before: Vec<Snap>,
    arrows: usize,
    hits: Vec<(Snap, Snap)>,
}

fn arrow_snap_before(
    mut c: ResMut<ArrowContacts>,
    q: Query<(&crate::guards::GuardBrain, &crate::guards::LastSight)>,
    arrows: Query<&crate::arrows::Arrow>,
) {
    c.before = snaps(&q);
    c.arrows = arrows.iter().filter(|a| !a.stuck).count();
}

fn arrow_snap_after(
    mut c: ResMut<ArrowContacts>,
    q: Query<(&crate::guards::GuardBrain, &crate::guards::LastSight)>,
    arrows: Query<&crate::arrows::Arrow>,
) {
    let before = std::mem::take(&mut c.before);
    if arrows.iter().filter(|a| !a.stuck).count() < c.arrows {
        c.hits.extend(before.into_iter().zip(snaps(&q)));
    }
}

/// Pins the sight with `pin`, holds the guards still and watches each
/// arrow that meets one.
fn watch_arrows(app: &mut App, pin: Pin) {
    app.insert_resource(pin)
        .init_resource::<ArrowContacts>()
        .add_systems(
            FixedUpdate,
            (
                pin_sight
                    .after(crate::stealth::StealthUpdate)
                    .before(crate::guards::GuardUpdate),
                hold_still
                    .after(crate::guards::guard_think)
                    .before(crate::guards::guard_move),
                arrow_snap_before.before(crate::arrows::fly_arrows),
                arrow_snap_after
                    .after(crate::arrows::fly_arrows)
                    .before(crate::stealth::StealthUpdate),
            ),
        );
}

/// A quick shot (12 steps of draw) at the body of a thinking guard 4 m
/// north who investigates, facing `facing`, with the player at
/// visibility 0.25: the brain as the arrow met him and just after, and
/// where the arrows at rest lie, relative to his feet.
fn quick_shot_at_an_investigating_guard(facing: Vec3) -> (Snap, Snap, Vec<Vec3>) {
    let mut app = archer();
    watch_arrows(
        &mut app,
        Pin {
            visibility: 0.25,
            bump: false,
        },
    );
    let feet = bearing(0.0, 4.0);
    thinker(&mut app, 4.0, facing, AwarenessState::Investigating);
    place(&mut app, SPOT, chest_at(feet));
    // He thinks for a while before the draw, so his sight is his own.
    run(&mut app, 6);
    assert!(loose_after(&mut app, 12) < rr_core::ai::WOUNDING_DRAW);
    run(&mut app, 30);
    let hits = &app.world().resource::<ArrowContacts>().hits;
    assert_eq!(hits.len(), 1, "one arrow, one hit: {hits:?}");
    let (at, after) = hits[0];
    (at, after, arrows_at_rest(&mut app, feet))
}

#[test]
fn a_quick_shot_glances_off_an_investigating_guard_in_the_game() {
    // `fly_arrows` reads what he saw on his last tick: facing the player
    // of visibility 0.25 from 4 m he sees him at 0.3889, and the quick
    // broadhead glances off.
    let (at, after, rest) = quick_shot_at_an_investigating_guard(Vec3::Z);
    assert_eq!(at.state, AwarenessState::Investigating);
    assert_sight(at.sight, 0.388_856_68, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Investigating, 0)
    );
    // It met him and glanced off: it lies at his feet, not somewhere past
    // him.
    assert!(rest.len() == 1 && at_his_feet(rest[0]), "{rest:?}");
    // His back to the player, he sees nothing: the same shot wounds him.
    let (at, after, rest) = quick_shot_at_an_investigating_guard(Vec3::NEG_Z);
    assert_eq!(at.state, AwarenessState::Investigating);
    assert_sight(at.sight, 0.0, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, rr_core::ai::BODY_ARROW_POINTS)
    );
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn a_real_sleeper_dies_from_a_cut_in_bed_and_is_only_wounded_once_awake() {
    // Q83 through the game: a sleeper as the level makes him, thinking in
    // `guard_think`, cut by `land_blow`. Lit faintly 0.6 m from his face,
    // inside the 1 m his closed eyes reach, he sees the player but sleeps
    // on for 1.3 s: the cut at once kills him.
    let faint = Pin {
        visibility: 0.25,
        bump: false,
    };
    let (pressed, (at, after)) = slash_after_each_rate(faint, 0.1, |app| sleeper(app, 0.6));
    assert!(
        pressed.iter().all(|s| s.state == AwarenessState::Routine),
        "{pressed:?}"
    );
    assert_eq!(at.state, AwarenessState::Routine);
    assert_sight(at.sight, 0.196_157_93, false);
    assert_eq!((after.state, after.points), (AwarenessState::Dead, 0));
    // The same light: once he has woken, he sees as far as any guard and
    // is suspicious, not hunting, and a cut from the front only wounds him
    // (Q62).
    let (pressed, (at, after)) = slash_after_each_rate(faint, 1.4, |app| sleeper(app, 0.6));
    assert!(
        pressed
            .iter()
            .all(|s| s.state == AwarenessState::Suspicious),
        "{pressed:?}"
    );
    assert_eq!(at.state, AwarenessState::Suspicious);
    assert_sight(at.sight, 0.483_119_88, false);
    assert_eq!(
        (after.state, after.points),
        (AwarenessState::Alerted, SLASH_POINTS)
    );
}

// ---- cuts on the fixed clock: the parry and the openings (WISH-068, F3) ----

/// Gerald fighting the player, who stands 1.0 m before him in the light
/// with the sword in hand, looking at his chest. His fight is `fight` and
/// he holds the attack token; from here on `fps` frames a second follow.
/// Returns the app, Gerald and the game time at which his fight stands.
fn duel_at(fps: f64, fight: rr_core::ai::Fight) -> (App, Entity, Duration) {
    let mut app = game_app();
    arm(&mut app, melee_kit(Equip::Sword));
    let (g, at) = gerald(&mut app);
    let ahead = crate::bridge::vec3(brain(&app, g).facing)
        .with_y(0.0)
        .normalize();
    let me = at + ahead;
    place(&mut app, me, at + Vec3::Y * 1.2);
    app.world_mut().spawn((
        Transform::from_translation(me + Vec3::new(0.0, 1.2, 0.5)),
        GameLight {
            id: 99,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    let id = {
        let mut b = app
            .world_mut()
            .get_mut::<crate::guards::GuardBrain>(g)
            .unwrap();
        b.0.state = AwarenessState::Pursuit;
        b.0.suspicion = 1.0;
        b.0.shouted = true;
        b.0.last_known = Some(crate::bridge::v3(me));
        b.0.fight = Some(fight);
        b.0.id
    };
    app.world_mut()
        .resource_mut::<crate::guards::AttackTokens>()
        .0 = vec![id];
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / fps,
    )));
    let w = app.world().resource::<Time<Fixed>>().elapsed();
    (app, g, w)
}

/// A wind-up that has just begun.
fn wind_up() -> rr_core::ai::Fight {
    rr_core::ai::Fight::new(rr_core::ai::FightPhase::WindUp)
}

/// A click of the attack button stamped `press` after `w`, let go 50 ms
/// later: its slash meets a body before the player 195 ms after the press
/// (study S4).
fn click_at(app: &mut App, w: Duration, press: Duration) {
    press_at(app, w, press, Duration::from_millis(50));
}

/// The attack button stamped down `press` after `w` and up `hold` later.
fn press_at(app: &mut App, w: Duration, press: Duration, hold: Duration) {
    let mut button = app.world_mut().resource_mut::<AttackButton>();
    button.edges.push_back(Edge {
        at: w + press,
        down: true,
    });
    button.edges.push_back(Edge {
        at: w + press + hold,
        down: false,
    });
}

/// Runs frames until at least `steps` fixed steps have passed since `w`,
/// up to the next count on which a frame ends at 10, 30 and 144 fps alike,
/// and checks that the last frame ends there. From the 60 fps start of
/// [`duel_at`] the frames of 10 fps end after 6k - 1 steps and those of
/// 30 fps after 2k - 1 (the frame time runs a few ns short of whole
/// steps); 144 fps ends on every step.
fn run_steps(app: &mut App, w: Duration, steps: u32) {
    let steps = steps + (11 - steps % 6) % 6;
    let step = app.world().resource::<Time<Fixed>>().timestep();
    let since = |app: &App| {
        app.world()
            .resource::<Time<Fixed>>()
            .elapsed()
            .saturating_sub(w)
    };
    while since(app) < step * steps {
        run(app, 1);
    }
    assert_eq!(since(app), step * steps, "the frames end on a step");
}

/// Contact of the cut after the start of the wind-up, in ms.
const LEAD: u64 = 195;

#[test]
fn a_cut_is_judged_at_its_game_time_at_10_30_and_144_fps() {
    use rr_core::ai::FightPhase::{Stagger, StandOff, Strike};
    // Cuts that meet Gerald 20 ms each side of the start of his strike
    // (600 ms into his wind-up), of his recovery (750 ms) and of its end
    // (1,550 ms): parried in the wind-up and the stand-off, wounded in the
    // strike and the recovery (design 6.3).
    let cases = [
        (590, false, Strike),
        (610, true, Strike),
        (770, true, Stagger),
        (1530, true, Stagger),
        (1570, false, StandOff),
    ];
    for (contact, wounds, then) in cases {
        let mut seen = Vec::new();
        for fps in [10.0, 30.0, 144.0] {
            let (mut app, g, w) = duel_at(fps, wind_up());
            click_at(&mut app, w, Duration::from_millis(contact - LEAD));
            // To 20 ms past the contact, then 1 s on.
            let at = |ms: u64| u32::try_from(ms * 60 / 1000).unwrap() + 1;
            run_steps(&mut app, w, at(contact + 20));
            let b = brain(&app, g);
            assert_eq!(b.points > 0, wounds, "{contact} ms at {fps} fps: {b:?}");
            assert_eq!(b.fight.map(|f| f.phase), Some(then), "{contact} at {fps}");
            let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
            run_steps(&mut app, w, at(contact + 20) + 60);
            seen.push((brain(&app, g), hp));
        }
        assert_eq!(seen[0], seen[1], "{contact} ms: 10 and 30 fps");
        assert_eq!(seen[0], seen[2], "{contact} ms: 10 and 144 fps");
    }
}

#[test]
fn a_held_slash_a_thrust_and_a_walking_guard_are_judged_alike_at_10_30_and_144_fps() {
    use rr_core::ai::FightPhase::{Approach, Recovery, Stagger};
    // Study S4's other cases. A slash held 200 ms meets Gerald about
    // 275 ms after the press, once it is let go; a hold of 400 ms thrusts,
    // and the point meets him about 510 ms after the press. Each is
    // parried in his wind-up (0 to 600 ms) and wounds him in his recovery
    // (750 to 1,550 ms), where he staggers for 250 ms. A guard who walks
    // up from 2.2 m in his approach is a moving target; he parries from
    // the front. Each case is read at a step well inside the phase the
    // design gives it: 983 ms in his recovery, 1,183 ms in a stagger from
    // about 1,075 or 1,110 ms, 783 ms in the stagger after his contact at
    // 750 ms, 583 ms in his approach.
    let walking = rr_core::ai::Fight::new(Approach);
    let cases = [
        (
            "held slash parried",
            wind_up(),
            1.0,
            200,
            200,
            false,
            (59, Recovery),
        ),
        (
            "held slash wounds",
            wind_up(),
            1.0,
            800,
            200,
            true,
            (71, Stagger),
        ),
        (
            "thrust parried",
            wind_up(),
            1.0,
            0,
            400,
            false,
            (59, Recovery),
        ),
        (
            "thrust wounds",
            wind_up(),
            1.0,
            600,
            400,
            true,
            (71, Stagger),
        ),
        // 10 ms before and after the start of his strike.
        (
            "thrust at 590 ms",
            wind_up(),
            1.0,
            80,
            400,
            false,
            (59, Recovery),
        ),
        (
            "thrust at 610 ms",
            wind_up(),
            1.0,
            100,
            400,
            true,
            (47, Stagger),
        ),
        (
            "walking guard",
            walking,
            2.2,
            300,
            50,
            false,
            (35, Approach),
        ),
    ];
    for (name, fight, metres, press, hold, wounds, (steps, then)) in cases {
        let mut seen = Vec::new();
        for fps in [10.0, 30.0, 144.0] {
            let (mut app, g, w) = duel_at(fps, fight);
            let at = app.world().get::<Transform>(g).unwrap().translation;
            let ahead = crate::bridge::vec3(brain(&app, g).facing)
                .with_y(0.0)
                .normalize();
            place(&mut app, at + ahead * metres, at + Vec3::Y * 1.2);
            let ms = Duration::from_millis;
            press_at(&mut app, w, ms(press), ms(hold));
            run_steps(&mut app, w, steps);
            let b = brain(&app, g);
            let parry = app
                .world()
                .get::<crate::guards::GuardWalk>(g)
                .unwrap()
                .parry;
            assert_eq!(b.points > 0, wounds, "{name} at {fps} fps: {b:?}");
            assert_eq!(parry.is_some(), !wounds, "{name} at {fps} fps: {parry:?}");
            assert_eq!(b.fight.map(|f| f.phase), Some(then), "{name} at {fps}");
            if then == Approach {
                // He was walking up when the cut met him.
                let now = app.world().get::<Transform>(g).unwrap().translation;
                assert!((now - at).length() > 0.3, "{name} at {fps}: {now}");
            }
            // Then 1 s on.
            let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
            run_steps(&mut app, w, steps + 60);
            seen.push((brain(&app, g), parry, hp));
        }
        assert_eq!(seen[0], seen[1], "{name}: 10 and 30 fps");
        assert_eq!(seen[0], seen[2], "{name}: 10 and 144 fps");
    }
}

#[test]
fn the_one_wound_lock_parries_a_second_cut_in_his_strike_at_10_30_and_144_fps() {
    use rr_core::ai::FightPhase::{Stagger, StandOff, Strike};
    use rr_core::ai::fight::openings::Lock;
    // The thief stands 1.0 m from Gerald, 170° off his facing; his
    // stand-off ends 100 ms on, so his wind-up runs from 100 to 700 ms and
    // his strike to 850 ms. A thrust held from 0 meets him at 510 ms in his
    // wind-up, from his side, and wounds him; a click at the gate, 550 ms,
    // cuts him at 745 ms in his strike, open from every side but for the
    // one wound per blow: he parries it (design 6.3, study S4).
    let mut seen = Vec::new();
    for fps in [10.0, 30.0, 144.0] {
        let pause = rr_core::ai::fight::PAUSE_MAX;
        let fight = rr_core::ai::Fight {
            elapsed: pause - 100_000,
            pause,
            ..rr_core::ai::Fight::new(StandOff)
        };
        let (mut app, g, w) = duel_at(fps, fight);
        let at = app.world().get::<Transform>(g).unwrap().translation;
        let ahead = crate::bridge::vec3(brain(&app, g).facing)
            .with_y(0.0)
            .normalize();
        let behind = Quat::from_rotation_y(170f32.to_radians()) * ahead;
        place(&mut app, at + behind, at + Vec3::Y * 1.2);
        let ms = Duration::from_millis;
        press_at(&mut app, w, ms(0), ms(400));
        press_at(&mut app, w, ms(550), ms(50));
        // To 683 ms: the thrust has wounded him in his wind-up.
        run_steps(&mut app, w, 36);
        let b = brain(&app, g);
        let f = b.fight.unwrap();
        assert_eq!(b.points, THRUST_POINTS, "{fps} fps: {b:?}");
        assert_eq!(f.hurt.lock, Lock::StrikeAfterNext, "{fps} fps");
        assert!(f.hurt.stagger_owed, "{fps} fps");
        // To 783 ms: the cut met him in his strike and was parried.
        run_steps(&mut app, w, 47);
        let b = brain(&app, g);
        let parry = app
            .world()
            .get::<crate::guards::GuardWalk>(g)
            .unwrap()
            .parry;
        assert_eq!(b.points, THRUST_POINTS, "{fps} fps: {b:?}");
        assert_eq!(b.fight.map(|f| f.phase), Some(Strike), "{fps} fps");
        assert!(parry.is_some(), "{fps} fps");
        // His contact at 850 ms brings the stagger the thrust owed him (to
        // 983 ms).
        run_steps(&mut app, w, 59);
        let b = brain(&app, g);
        assert_eq!(b.fight.map(|f| f.phase), Some(Stagger), "{fps} fps");
        seen.push((b, parry));
    }
    assert_eq!(seen[0], seen[1], "10 and 30 fps");
    assert_eq!(seen[0], seen[2], "10 and 144 fps");
}

#[test]
fn a_tie_of_two_lethal_contacts_goes_to_the_guard() {
    // The cut meets Gerald, whom one more slash kills, at the end of his
    // strike, the moment his blow meets the player. When that blow kills
    // the player, the guard's contact comes first: play ends and the cut is
    // dropped. When the player lives through it, the same cut kills him.
    for fps in [10.0, 30.0, 144.0] {
        for lethal in [true, false] {
            let (mut app, g, w) = duel_at(fps, wind_up());
            app.world_mut()
                .get_mut::<crate::guards::GuardBrain>(g)
                .unwrap()
                .0
                .points = SLASH_POINTS;
            let hp = if lethal { 1.0 } else { 100.0 };
            app.world_mut()
                .resource_mut::<crate::vitals::PlayerHealth>()
                .0
                .hp = hp;
            click_at(&mut app, w, Duration::from_millis(750 - LEAD));
            run_steps(&mut app, w, 60);
            let b = brain(&app, g);
            let phase = *app.world().resource::<Phase>();
            if lethal {
                assert_eq!(phase, Phase::Dead, "{fps} fps");
                assert_eq!(b.points, SLASH_POINTS, "{fps} fps: the cut is dropped");
                assert_ne!(b.state, AwarenessState::Dead, "{fps} fps");
            } else {
                assert_eq!(phase, Phase::Playing, "{fps} fps");
                assert_eq!(b.state, AwarenessState::Dead, "{fps} fps");
            }
        }
    }
}

#[test]
fn a_parry_rings_once_makes_a_clash_and_shows_on_the_guard() {
    let (mut app, g, w) = duel_at(
        60.0,
        rr_core::ai::Fight {
            pause: rr_core::ai::fight::PAUSE_MAX * 10,
            ..rr_core::ai::Fight::new(rr_core::ai::FightPhase::StandOff)
        },
    );
    click_at(&mut app, w, Duration::from_millis(100));
    let mut sounds = Vec::new();
    let mut clashes = 0;
    let mut parry = None;
    for _ in 0..30 {
        run(&mut app, 1);
        sounds.extend(
            app.world_mut()
                .resource_mut::<Messages<Sfx>>()
                .drain()
                .map(|s| s.sound),
        );
        clashes += app
            .world_mut()
            .resource_mut::<Messages<Noise>>()
            .drain()
            .filter(|n| n.0.kind == NoiseKind::Clash)
            .count();
        let since = app
            .world()
            .get::<crate::guards::GuardWalk>(g)
            .unwrap()
            .parry;
        parry = parry.or(since);
    }
    let count = |id| sounds.iter().filter(|s| **s == id).count();
    assert_eq!(count(SoundId::SteelClang), 1, "{sounds:?}");
    assert_eq!(count(SoundId::BladeHit), 0, "{sounds:?}");
    assert_eq!(clashes, 1);
    assert_eq!(brain(&app, g).points, 0);
    // The cut met him at 295 ms, inside the step that ends at 300 ms.
    let since = parry.expect("the parry shows on him");
    assert!((0.0..1.0 / 60.0).contains(&since), "{since}");
}
