// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::guards::GuardBrain;
use crate::input::{Action, VirtualInput};
use crate::testing::{game_app, place, run};
use crate::viewmodel::blow::{SLASH_WIND_UP, Stroke};
use rr_core::ai::fight::PRACTICE_SWORD_DAMAGE;
use rr_core::ai::{AwarenessState, Fight, FightPhase};
use rr_core::block::{BLOCK_COST, NO_PARRY, SWORD_BLOW_COST};
use rr_core::inventory::Inventory;

/// Every status line, sound and noise of the game, in order.
#[derive(Resource, Default)]
struct Heard {
    told: Vec<String>,
    sounds: Vec<Sfx>,
    noises: Vec<NoiseEvent>,
}

fn listen(
    mut n: MessageReader<Notify>,
    mut s: MessageReader<Sfx>,
    mut z: MessageReader<Noise>,
    mut h: ResMut<Heard>,
) {
    h.told.extend(n.read().map(|n| n.0.clone()));
    h.sounds.extend(s.read().copied());
    h.noises.extend(z.read().map(|z| z.0));
}

fn app_with(selected: Option<Equip>) -> App {
    let mut app = game_app();
    app.init_resource::<Heard>().add_systems(Last, listen);
    let mut inv = Inventory::new();
    inv.sword = true;
    inv.bow = true;
    inv.arrows[rr_core::inventory::ArrowKind::Broadhead.index()] = 2;
    inv.selected = selected;
    app.world_mut().resource_mut::<PlayerInventory>().0 = inv;
    app
}

fn press(app: &mut App, action: Action, on: bool) {
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(action, on);
}

fn block(app: &App) -> rr_core::ai::Block {
    app.world().resource::<PlayerBlock>().0
}

fn stamina(app: &App) -> f32 {
    app.world().resource::<PlayerHealth>().0.stamina
}

fn hp(app: &App) -> f32 {
    app.world().resource::<PlayerHealth>().0.hp
}

/// Gerald of the yard fights a lit player who stands one metre west of
/// him and looks at him.
fn gerald_fights(app: &mut App) -> Entity {
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let gf = app.world().get::<Transform>(g).unwrap().translation;
    let p = gf + Vec3::new(-1.0, 0.0, 0.0);
    place(app, p, gf + Vec3::Y * 1.6);
    app.world_mut().spawn((
        Transform::from_translation(p + Vec3::new(0.0, 1.2, 0.5)),
        crate::level::GameLight {
            id: 99,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
    let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    b.0.patrol = vec![rr_core::math::V3::new(gf.x, gf.y, gf.z)];
    b.0.state = AwarenessState::Pursuit;
    b.0.suspicion = 1.0;
    b.0.last_known = Some(rr_core::math::V3::new(p.x, p.y, p.z));
    g
}

fn fight(app: &App, g: Entity) -> Option<Fight> {
    app.world().get::<GuardBrain>(g).unwrap().0.fight
}

/// Runs until Gerald is `elapsed` microseconds or more into `phase`.
fn run_until(app: &mut App, g: Entity, phase: FightPhase, elapsed: Micros) {
    for _ in 0..400 {
        if fight(app, g).is_some_and(|f| f.phase == phase && f.elapsed >= elapsed) {
            return;
        }
        run(app, 1);
    }
    panic!("{phase:?} never came: {:?}", fight(app, g));
}

/// Runs until Gerald's blow is over (his recovery has begun).
fn run_past_contact(app: &mut App, g: Entity) {
    run_until(app, g, FightPhase::Recovery, 0);
}

fn clangs(app: &App) -> usize {
    let heard = app.world().resource::<Heard>();
    heard
        .sounds
        .iter()
        .filter(|s| s.sound == crate::sfx::SoundId::SteelClang)
        .count()
}

#[test]
fn cancel_with_the_sword_raises_a_block() {
    let mut app = app_with(Some(Equip::Sword));
    press(&mut app, Action::Cancel, true);
    run(&mut app, 2);
    assert!(block(&app).raised, "{:?}", block(&app));
    press(&mut app, Action::Cancel, false);
    run(&mut app, 2);
    assert!(!block(&app).raised);
    // The blackjack parries nothing and says so; empty hands raise nothing.
    for (equip, line) in [(Some(Equip::Blackjack), Some(NO_PARRY)), (None, None)] {
        let mut app = app_with(equip);
        press(&mut app, Action::Cancel, true);
        run(&mut app, 2);
        assert!(!block(&app).raised, "{equip:?}");
        let told = app.world().resource::<Heard>().told.clone();
        assert_eq!(
            told,
            line.map(str::to_string).into_iter().collect::<Vec<_>>()
        );
    }
}

#[test]
fn with_the_bow_cancel_still_eases_the_draw() {
    let mut app = app_with(Some(Equip::Bow));
    press(&mut app, Action::Primary, true);
    run(&mut app, 20);
    assert_ne!(
        app.world().resource::<Hands>().bow,
        rr_core::bow::BowState::Idle
    );
    press(&mut app, Action::Cancel, true);
    run(&mut app, 2);
    assert_eq!(
        app.world().resource::<Hands>().bow,
        rr_core::bow::BowState::Idle
    );
    assert!(!block(&app).raised);
}

#[test]
fn a_block_raised_during_the_wind_up_stops_the_blow() {
    let mut app = app_with(Some(Equip::Sword));
    let g = gerald_fights(&mut app);
    run_until(&mut app, g, FightPhase::WindUp, 100_000);
    press(&mut app, Action::Cancel, true);
    run_past_contact(&mut app, g);
    assert_eq!(hp(&app), 100.0, "the block stops the practice sword");
    let left = stamina(&app);
    // A quarter for the blow and 0.05 a second for holding it up.
    assert!(
        (1.0 - BLOCK_COST - 0.04..1.0 - BLOCK_COST).contains(&left),
        "{left}"
    );
    assert!(block(&app).raised, "it stays up while held");
    assert_eq!(clangs(&app), 1, "one clang for one blocked blow");
    let clashes = app
        .world()
        .resource::<Heard>()
        .noises
        .iter()
        .filter(|n| n.kind == NoiseKind::Clash)
        .count();
    assert_eq!(clashes, 1);
}

#[test]
fn a_block_raised_inside_the_strike_is_too_late() {
    let mut app = app_with(Some(Equip::Sword));
    let g = gerald_fights(&mut app);
    run_until(&mut app, g, FightPhase::Strike, 1);
    press(&mut app, Action::Cancel, true);
    run_past_contact(&mut app, g);
    assert!(
        (hp(&app) - (100.0 - PRACTICE_SWORD_DAMAGE)).abs() < 1e-4,
        "{}",
        hp(&app)
    );
    assert_eq!(clangs(&app), 0);
}

#[test]
fn a_block_does_not_stop_a_blow_from_the_side() {
    let mut app = app_with(Some(Equip::Sword));
    let g = gerald_fights(&mut app);
    // The player looks north, so Gerald stands 90° to his right.
    let feet = app.world().resource::<PlayerState>().position();
    place(&mut app, feet, feet + Vec3::new(0.0, 1.6, -5.0));
    run_until(&mut app, g, FightPhase::WindUp, 100_000);
    press(&mut app, Action::Cancel, true);
    run_past_contact(&mut app, g);
    assert!(
        (hp(&app) - (100.0 - PRACTICE_SWORD_DAMAGE)).abs() < 1e-4,
        "{}",
        hp(&app)
    );
    assert_eq!(clangs(&app), 0);
}

#[test]
fn a_broken_block_lets_half_the_blow_through() {
    let mut app = app_with(Some(Equip::Sword));
    let g = gerald_fights(&mut app);
    run_until(&mut app, g, FightPhase::WindUp, 100_000);
    // Just enough to raise it; the drain takes it below a quarter.
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.26;
    press(&mut app, Action::Cancel, true);
    run(&mut app, 1);
    assert!(block(&app).raised);
    run_past_contact(&mut app, g);
    let half = 100.0 - PRACTICE_SWORD_DAMAGE * 0.5;
    assert!((hp(&app) - half).abs() < 1e-4, "{}", hp(&app));
    assert_eq!(stamina(&app), 0.0);
    assert!(block(&app).broken && !block(&app).raised);
    assert_eq!(clangs(&app), 1);
}

#[test]
fn a_block_pressed_during_a_blow_rises_when_it_ends() {
    let mut app = app_with(Some(Equip::Sword));
    press(&mut app, Action::Primary, true);
    run(&mut app, 1);
    press(&mut app, Action::Primary, false);
    press(&mut app, Action::Cancel, true);
    let mut frames = 0;
    while app.world().resource::<Hands>().blow.is_some() {
        run(&mut app, 1);
        frames += 1;
        assert!(!block(&app).raised || app.world().resource::<Hands>().blow.is_none());
        assert!(frames < 120, "the blow ends");
    }
    assert!(frames > 10, "the blow ran: {frames} frames");
    run(&mut app, 1);
    assert!(block(&app).raised, "it rises once the blow is over");
}

#[test]
fn a_cut_begun_in_the_step_its_block_was_raised_wins() {
    let mut app = app_with(Some(Equip::Sword));
    run(&mut app, 2);
    let before = stamina(&app);
    press(&mut app, Action::Cancel, true);
    press(&mut app, Action::Primary, true);
    run(&mut app, 1);
    let hands = app.world().resource::<Hands>();
    assert!(
        hands
            .blow
            .is_some_and(|b| matches!(b.stroke, Stroke::Slash { .. })),
        "the cut starts"
    );
    assert!(!block(&app).raised, "the block waits for the cut to end");
    // The cut is paid at the start of its step; up to one step of
    // regeneration (0.25 / 60) may come before its moment.
    let paid = before - stamina(&app);
    assert!(
        (SWORD_BLOW_COST - 0.005..=SWORD_BLOW_COST).contains(&paid),
        "{paid}"
    );
}

#[test]
fn a_block_held_up_refuses_a_cut_and_a_tired_arm_complains() {
    let mut app = app_with(Some(Equip::Sword));
    press(&mut app, Action::Cancel, true);
    run(&mut app, 5);
    assert!(block(&app).raised);
    let before = stamina(&app);
    press(&mut app, Action::Primary, true);
    run(&mut app, 2);
    assert!(
        app.world().resource::<Hands>().blow.is_none(),
        "no cut while blocking"
    );
    assert!(before - stamina(&app) < 0.01, "and none paid");
    // Lowered, with too little stamina for a cut.
    press(&mut app, Action::Primary, false);
    press(&mut app, Action::Cancel, false);
    run(&mut app, 40);
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.1;
    press(&mut app, Action::Primary, true);
    run(&mut app, 1);
    assert!(app.world().resource::<Hands>().blow.is_none());
    assert!(stamina(&app) >= 0.1, "nothing paid");
    let told = app.world().resource::<Heard>().told.clone();
    assert_eq!(told, vec![ARM_COMPLAINS.to_string()]);
}

#[test]
fn a_press_with_too_little_stamina_is_refused_with_a_line() {
    let mut app = app_with(Some(Equip::Sword));
    run(&mut app, 1);
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.2;
    press(&mut app, Action::Cancel, true);
    run(&mut app, 3);
    assert!(!block(&app).raised);
    let told = app.world().resource::<Heard>().told.clone();
    assert_eq!(told, vec![ARM_SAYS_NO.to_string()], "once, on the press");
}

#[test]
fn a_blocking_player_walks_at_half_speed() {
    let walked = |blocking: bool, sprint: bool| {
        let mut app = app_with(Some(Equip::Sword));
        place(
            &mut app,
            Vec3::new(-16.4, 0.0, -12.0),
            Vec3::new(-16.4, 1.6, -30.0),
        );
        press(&mut app, Action::Cancel, blocking);
        run(&mut app, 2);
        assert_eq!(block(&app).raised, blocking);
        let from = app.world().resource::<PlayerState>().position();
        press(&mut app, Action::Sprint, sprint);
        press(&mut app, Action::Forward, true);
        run(&mut app, 60);
        from.distance(app.world().resource::<PlayerState>().position())
    };
    let (free, held) = (walked(false, false), walked(true, false));
    assert!(free > 1.0, "{free}");
    assert!((held / free - 0.5).abs() < 0.05, "{held} of {free}");
    // A raised block holds the sprint, as a drawn bow does.
    let sprinting = walked(true, true);
    assert!((sprinting - held).abs() < 1e-3, "{sprinting} and {held}");
}

#[test]
fn a_block_pressed_after_ten_pauses_rises_at_once() {
    let mut app = app_with(Some(Equip::Sword));
    run(&mut app, 3);
    for tap in 0..20 {
        press(&mut app, Action::Pause, true);
        run(&mut app, 1);
        press(&mut app, Action::Pause, false);
        run(&mut app, 1);
        let paused = app.world().resource::<crate::player::Overlay>().is_paused();
        assert_eq!(paused, tap % 2 == 0);
    }
    press(&mut app, Action::Cancel, true);
    run(&mut app, 2);
    assert!(block(&app).raised, "{:?}", block(&app));
}

#[test]
fn a_caught_blow_keeps_the_stamina_still_with_the_bow_too() {
    let mut app = app_with(Some(Equip::Bow));
    run(&mut app, 1);
    app.world_mut().resource_mut::<PlayerBlock>().0.no_regen = 1_000_000;
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.5;
    run(&mut app, 30);
    assert_eq!(
        stamina(&app),
        0.5,
        "no regeneration for the rest of the 1.5 s"
    );
    run(&mut app, 60);
    assert!(stamina(&app) > 0.5, "then it comes back");
}

fn edge(at_ms: u64, down: bool) -> (Micros, Edge) {
    let at = Duration::from_millis(at_ms);
    (Micros::try_from(at.as_micros()).unwrap(), Edge { at, down })
}

fn ready() -> Sword {
    Sword {
        ready: true,
        blow: None,
        swing: 0.0,
        held: false,
    }
}

#[test]
fn a_press_starts_a_cut_at_its_moment_and_pays_once() {
    let mut paid = 0;
    let cuts = sword_cuts(ready(), &[edge(4, true)], 16_667, || {
        paid += 1;
        true
    });
    assert_eq!(paid, 1);
    assert_eq!(
        cuts.moments,
        vec![Moment {
            at: 4_000,
            cut: Cut::BlowStarts
        }]
    );
    assert_eq!(cuts.paid, vec![Duration::from_millis(4)]);
    // Refused: listed, and no start.
    let cuts = sword_cuts(ready(), &[edge(4, true)], 16_667, || false);
    assert_eq!(cuts.moments, Vec::<Moment>::new());
    assert_eq!(cuts.paid, Vec::<Duration>::new());
}

#[test]
fn a_closed_gate_or_other_hands_start_nothing_and_pay_nothing() {
    let shut = Sword {
        swing: 0.01,
        ..ready()
    };
    let mut asked = 0;
    let cuts = sword_cuts(shut, &[edge(4, true)], 16_667, || {
        asked += 1;
        true
    });
    assert_eq!((asked, cuts), (0, Cuts::default()));
    // The gate opens 10 ms in: a press at 12 ms starts.
    let cuts = sword_cuts(shut, &[edge(12, true)], 16_667, || true);
    assert_eq!(cuts.moments.len(), 1);
    let other = Sword {
        ready: false,
        ..ready()
    };
    let cuts = sword_cuts(other, &[edge(4, true)], 16_667, || true);
    assert_eq!(cuts, Cuts::default());
    // A release starts nothing.
    let cuts = sword_cuts(ready(), &[edge(4, false)], 16_667, || true);
    assert_eq!(cuts, Cuts::default());
}

#[test]
fn a_blow_ends_at_its_own_moment_inside_the_step() {
    let mut blow = Blow::start(Equip::Sword, true).unwrap();
    blow.hold = None;
    let length = blow.stroke.length();
    blow.t = length - 0.005;
    let sword = Sword {
        blow: Some(blow),
        ..ready()
    };
    let cuts = sword_cuts(sword, &[], 16_667, || true);
    assert_eq!(cuts.moments.len(), 1);
    let end = cuts.moments[0];
    assert_eq!(end.cut, Cut::BlowEnds);
    assert!((4_999..=5_001).contains(&end.at), "{}", end.at);
    // A slash held at the top of its wind-up does not end.
    let mut waiting = Blow::start(Equip::Sword, true).unwrap();
    waiting.t = SLASH_WIND_UP;
    let held = Sword {
        blow: Some(waiting),
        held: true,
        ..ready()
    };
    assert_eq!(sword_cuts(held, &[], 16_667, || true), Cuts::default());
    // Not ready (put away, out of play): the blow is dropped, no end.
    let gone = Sword {
        ready: false,
        ..sword
    };
    assert_eq!(sword_cuts(gone, &[], 16_667, || true), Cuts::default());
}

#[test]
fn the_gate_starts_only_paid_sword_cuts() {
    let at = Duration::from_millis(7);
    let mut gate = SwordGate { paid: vec![at] };
    assert!(!gate.allows(Duration::from_millis(8), Some(Equip::Sword)));
    assert!(gate.allows(at, Some(Equip::Sword)));
    assert!(!gate.allows(at, Some(Equip::Sword)), "once");
    // Other blows are not the block's business.
    assert!(gate.allows(at, Some(Equip::Blackjack)));
    assert!(gate.allows(at, None));
}

#[test]
fn a_button_taken_without_input_is_up() {
    assert_eq!(BlockButton::held_now(None), BlockButton::default());
}

#[test]
fn a_paused_game_stamps_no_block_press() {
    let mut app = app_with(Some(Equip::Sword));
    *app.world_mut().resource_mut::<crate::player::Overlay>() = crate::player::Overlay::Pause;
    press(&mut app, Action::Cancel, true);
    run(&mut app, 3);
    assert_eq!(
        *app.world().resource::<BlockButton>(),
        BlockButton::default()
    );
    assert!(!block(&app).raised);
}

#[test]
fn a_cut_holds_the_stamina_until_it_ends() {
    let mut app = app_with(Some(Equip::Sword));
    run(&mut app, 2);
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.5;
    press(&mut app, Action::Primary, true);
    run(&mut app, 1);
    press(&mut app, Action::Primary, false);
    let paid = stamina(&app);
    assert!((0.35..0.355).contains(&paid), "{paid}");
    while app.world().resource::<Hands>().blow.is_some() {
        assert_eq!(stamina(&app), paid, "nothing comes back mid-cut");
        run(&mut app, 1);
    }
    run(&mut app, 10);
    assert!(stamina(&app) > paid, "it comes back after the cut");
}

#[test]
fn a_caught_blow_keeps_the_stamina_still_out_of_play_with_the_bow() {
    let mut app = app_with(Some(Equip::Bow));
    run(&mut app, 1);
    *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
    app.world_mut().resource_mut::<PlayerBlock>().0.no_regen = 1_000_000;
    app.world_mut().resource_mut::<PlayerHealth>().0.stamina = 0.5;
    run(&mut app, 30);
    assert_eq!(stamina(&app), 0.5);
    run(&mut app, 60);
    assert!(stamina(&app) > 0.5);
}

/// Gerald's blow against a block whose press (and release, if any) is
/// stamped `press` and `release` milliseconds from the start of his
/// strike, played at `fps`: whether the blow hurt.
fn hurt_with_a_block_at(fps: f64, press: i64, release: Option<i64>) -> bool {
    let mut app = app_with(Some(Equip::Sword));
    let g = gerald_fights(&mut app);
    run_until(&mut app, g, FightPhase::WindUp, 100_000);
    let left = rr_core::ai::fight::WIND_UP - fight(&app, g).unwrap().elapsed;
    let now = app.world().resource::<Time<Fixed>>().elapsed();
    let strike = now + Duration::from_micros(u64::from(left));
    let at = |ms: i64| {
        let off = Duration::from_millis(ms.unsigned_abs());
        if ms < 0 {
            strike.checked_sub(off).expect("the strike lies ahead")
        } else {
            strike + off
        }
    };
    {
        let mut button = app.world_mut().resource_mut::<BlockButton>();
        button.edges.push_back(Edge {
            at: at(press),
            down: true,
        });
        if let Some(r) = release {
            button.edges.push_back(Edge {
                at: at(r),
                down: false,
            });
        }
        // The physical button as the stamps say, so no edge is added.
        button.stamped = release.is_none();
    }
    press_for(&mut app, release.is_none());
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs_f64(1.0 / fps),
    ));
    run_past_contact(&mut app, g);
    hp(&app) < 100.0
}

fn press_for(app: &mut App, held: bool) {
    press(app, Action::Cancel, held);
}

#[test]
fn a_block_is_judged_by_the_game_time_of_its_press_at_any_frame_rate() {
    // Milliseconds from the start of the strike; the contact is at 150.
    for fps in [10.0, 30.0, 144.0] {
        assert!(
            !hurt_with_a_block_at(fps, -20, None),
            "20 ms early, {fps} fps"
        );
        assert!(
            hurt_with_a_block_at(fps, 0, None),
            "at the start: late, {fps} fps"
        );
        assert!(hurt_with_a_block_at(fps, 20, None), "20 ms late, {fps} fps");
        assert!(
            hurt_with_a_block_at(fps, -100, Some(130)),
            "let go before the contact, {fps} fps"
        );
        assert!(
            !hurt_with_a_block_at(fps, -100, Some(150)),
            "let go at the contact: still up, {fps} fps"
        );
    }
}

#[test]
fn a_button_pressed_in_a_pause_and_still_held_blocks_when_the_game_goes_on() {
    let mut app = app_with(Some(Equip::Sword));
    run(&mut app, 3);
    let tap_pause = |app: &mut App| {
        press(app, Action::Pause, true);
        run(app, 1);
        press(app, Action::Pause, false);
        run(app, 1);
    };
    tap_pause(&mut app);
    press(&mut app, Action::Cancel, true);
    run(&mut app, 2);
    assert!(!block(&app).raised, "a paused game takes no press");
    tap_pause(&mut app);
    run(&mut app, 2);
    assert!(block(&app).raised);
}
