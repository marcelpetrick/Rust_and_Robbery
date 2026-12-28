// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the drawn weapon: the draw, the poses and the tip at the
//! contact, through the real systems of the guard model.

use super::super::super::body::weapon::grip_to_tip;
use super::super::super::body::{Joint, Segment, segment_armed};
use super::super::super::pose::arm::BLADE_AXIS;
use super::super::super::pose::fight::{Fight, FightPhase, Weapon, weapon_of};
use super::super::super::{GERALD, Limb, OTTOKAR, WATCHMAN, eye_height, pivot, scale};
use super::super::{GuardArtPlugin, GuardJoint, dress_limb_armed};
use super::*;
use crate::flinch::{FLINCH_JOLT, FLINCH_TIME, Flinch};
use crate::guards::{
    GuardBody, GuardInfo, GuardIntent, GuardWalk, LastSight, LimbPivot, animate_guards,
};
use crate::hud::VoiceId;
use bevy::ecs::system::RunSystemOnce;
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::fight::{PAUSE_MAX, micros_to_secs, secs_to_micros};
use rr_core::ai::{AwarenessState, Guard, GuardId};
use rr_core::body::CATCH_REACH;
use rr_core::math::V3;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_plugins(GuardArtPlugin)
        .add_systems(Update, animate_guards);
    app
}

/// Spawns a guard of `look` who carries `weapon`, as the guard spawn
/// does, standing at the origin and facing -Z.
fn spawn_armed(app: &mut App, look: Look, weapon: Weapon) -> Entity {
    app.world_mut()
        .run_system_once(
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>| {
                let body = commands
                    .spawn((
                        GuardBody::default(),
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .id();
                for limb in Limb::ALL {
                    let rest = pivot(&look, limb);
                    let p = commands
                        .spawn((
                            LimbPivot { limb, rest },
                            Transform::from_translation(rest),
                            Visibility::default(),
                            ChildOf(body),
                        ))
                        .id();
                    let wearer = Wearer {
                        body,
                        look: &look,
                        weapon,
                    };
                    dress_limb_armed(&mut commands, &mut meshes, &mut materials, wearer, p, limb);
                }
                let mut brain = Guard::new(GuardId(3), V3::new(0.0, 1.7, 0.0), vec![], 1);
                brain.facing = V3::new(0.0, 0.0, -1.0);
                let info = GuardInfo {
                    name: "Test".to_string(),
                    voice: VoiceId::Trainee,
                    body: look,
                    peg: None,
                };
                commands
                    .spawn((
                        GuardBrain(brain),
                        info,
                        GuardIntent::default(),
                        GuardWalk::default(),
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .add_child(body)
                    .id()
            },
        )
        .unwrap()
}

/// Runs `frames` frames of `step` seconds each.
fn run(app: &mut App, step: f32, frames: usize) {
    let step = std::time::Duration::from_secs_f32(step);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    for _ in 0..frames {
        app.update();
    }
}

fn set_state(app: &mut App, g: Entity, state: AwarenessState) {
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.state = state;
}

/// Puts guard `g` `progress` of the way through `phase` of his fight
/// on his brain, as the fight rules keep it, and `since_parry` seconds
/// after his last parry on his walk; the one place the tests set a phase.
fn set_fight(app: &mut App, g: Entity, phase: Option<(FightPhase, f32)>, since_parry: Option<f32>) {
    let fight = phase.map(|(phase, progress)| {
        // A stand-off runs as long as its pause; take the longest.
        let length = phase.duration().unwrap_or(PAUSE_MAX);
        Fight {
            elapsed: secs_to_micros(progress * micros_to_secs(length)),
            pause: PAUSE_MAX,
            ..Fight::new(phase)
        }
    });
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.fight = fight;
    app.world_mut().get_mut::<GuardWalk>(g).unwrap().parry = since_parry;
}

fn body_of(app: &App, g: Entity) -> Entity {
    let world = app.world();
    world
        .get::<Children>(g)
        .unwrap()
        .iter()
        .find(|c| world.get::<GuardBody>(*c).is_some())
        .unwrap()
}

fn draw_of(app: &App, g: Entity) -> Option<GuardDraw> {
    app.world().get::<GuardDraw>(body_of(app, g)).copied()
}

/// The weapon in his hand and the part on his belt, if he has them.
fn parts(app: &mut App, g: Entity) -> (Option<Entity>, Option<Entity>) {
    let body = body_of(app, g);
    let world = app.world_mut();
    let hand = world
        .query::<(Entity, &GuardWeapon)>()
        .iter(world)
        .find(|(_, w)| w.body == body)
        .map(|(e, _)| e);
    let belt = world
        .query::<(Entity, &GuardBeltWeapon)>()
        .iter(world)
        .find(|(_, w)| w.body == body)
        .map(|(e, _)| e);
    (hand, belt)
}

fn visible(app: &App, e: Entity) -> bool {
    app.world().get::<Visibility>(e).copied() != Some(Visibility::Hidden)
}

/// `(in the hand, on the belt)` as drawn.
fn showing(app: &mut App, g: Entity) -> (bool, bool) {
    let (hand, belt) = parts(app, g);
    (visible(app, hand.unwrap()), visible(app, belt.unwrap()))
}

/// The weapon's grip and tip in the frame of guard `g`, as drawn.
fn grip_and_tip(app: &mut App, g: Entity) -> (Vec3, Vec3) {
    let (hand, _) = parts(app, g);
    let world = app.world();
    let hand = hand.unwrap();
    let weapon = world.get::<GuardWeapon>(hand).unwrap().weapon;
    let at = *world.get::<GlobalTransform>(hand).unwrap();
    let root = world.get::<GlobalTransform>(g).unwrap().affine().inverse();
    let grip = root.transform_point3(at.translation());
    let tip = root.transform_point3(at.transform_point(BLADE_AXIS * grip_to_tip(weapon)));
    (grip, tip)
}

/// A guard of `look` carrying `weapon`, hunting, with it fully drawn.
fn hunting(app: &mut App, look: Look, weapon: Weapon) -> Entity {
    let g = spawn_armed(app, look, weapon);
    set_state(app, g, AwarenessState::Pursuit);
    run(app, 0.05, 13);
    assert!((draw_of(app, g).unwrap().drawn - 1.0).abs() < 1e-6);
    g
}

/// Checks the tip at the contact: right over the reach (within 5 cm),
/// between the player's hips and the top of his head, and with length to
/// spare. Returns the tip's height and the length to spare.
fn check_contact(app: &mut App, g: Entity, case: &str) -> (f32, f32) {
    let weapon = draw_of(app, g).unwrap().weapon;
    let (grip, tip) = grip_and_tip(app, g);
    let off = Vec3::new(tip.x, 0.0, tip.z + CATCH_REACH).length();
    assert!(off < 0.05, "{case}: tip {tip} is {off} m off the reach");
    assert!((0.9..1.72).contains(&tip.y), "{case}: tip at {}", tip.y);
    let ground = Vec3::new(grip.x, 0.0, grip.z + CATCH_REACH).length();
    let spare = grip_to_tip(weapon) - ground;
    assert!(spare >= 0.03, "{case}: only {spare} m to spare");
    (tip.y, spare)
}

#[test]
fn the_weapon_tip_at_contact_meets_the_reach_within_5_cm() {
    let corners = [(1.66, 0.0), (1.66, 0.05), (1.85, 0.0), (1.85, 0.05)];
    let mut cases: Vec<(Look, Weapon)> = Vec::new();
    for (height, girth) in corners {
        cases.push((
            Look {
                height,
                girth,
                ..OTTOKAR
            },
            Weapon::Sword,
        ));
        cases.push((
            Look {
                height,
                girth,
                ..GERALD
            },
            Weapon::PracticeSword,
        ));
        cases.push((
            Look {
                height,
                girth,
                ..WATCHMAN
            },
            Weapon::Club,
        ));
    }
    cases.push((GERALD, Weapon::PracticeSword));
    let mut least_spare = f32::INFINITY;
    let mut heights = (f32::INFINITY, 0.0_f32);
    for (look, weapon) in cases {
        let mut app = app();
        let g = hunting(&mut app, look, weapon);
        set_fight(&mut app, g, Some((FightPhase::Strike, 1.0)), None);
        // Standing: breathing and the weight leg vary.
        for sample in 0..12 {
            run(&mut app, 0.37, 1);
            let case = format!(
                "{weapon:?} {} {} standing {sample}",
                look.height, look.girth
            );
            let (y, spare) = check_contact(&mut app, g, &case);
            least_spare = least_spare.min(spare);
            heights = (heights.0.min(y), heights.1.max(y));
        }
        // Stepping after a backing player, at full stride.
        for step in 0..24 {
            let mut walk = app.world_mut().get_mut::<GuardWalk>(g).unwrap();
            walk.stride = 1.0;
            walk.phase = step as f32 / 24.0 * std::f32::consts::TAU;
            run(&mut app, 0.02, 1);
            let case = format!("{weapon:?} {} {} stepping {step}", look.height, look.girth);
            least_spare = least_spare.min(check_contact(&mut app, g, &case).1);
        }
        // A fresh wound at full strength does not stop the blow: at the
        // contact it does not jolt him at all (see `pose::pose`), so this
        // checks that the wound changes nothing.
        app.world_mut().get_mut::<GuardWalk>(g).unwrap().stride = 0.0;
        app.world_mut().entity_mut(g).insert(Flinch {
            age: FLINCH_TIME * FLINCH_JOLT,
        });
        run(&mut app, 0.0, 1);
        let case = format!("{weapon:?} {} {} flinching", look.height, look.girth);
        least_spare = least_spare.min(check_contact(&mut app, g, &case).1);
    }
    assert!(least_spare < 0.2, "{least_spare}");
    assert!(heights.0 > 0.9 && heights.1 < 1.72, "{heights:?}");
}

#[test]
fn a_hunting_guard_draws_his_weapon_and_sheathes_it_on_his_round() {
    for state in [
        AwarenessState::Alerted,
        AwarenessState::Pursuit,
        AwarenessState::Searching,
    ] {
        let mut app = app();
        let g = spawn_armed(&mut app, OTTOKAR, Weapon::Sword);
        run(&mut app, 0.05, 2);
        assert_eq!(showing(&mut app, g), (false, true), "on his round");
        assert!(draw_of(&app, g).unwrap().drawn.abs() < 1e-6);
        set_state(&mut app, g, state);
        // A quarter of a second in, his hand is on the hilt.
        run(&mut app, 0.05, 5);
        assert_eq!(showing(&mut app, g), (false, true), "{state:?} reaching");
        // Past half the draw the weapon is in his hand, the scabbard empty.
        run(&mut app, 0.05, 2);
        assert_eq!(showing(&mut app, g), (true, false), "{state:?} drawing");
        run(&mut app, 0.05, 5);
        assert!(
            (draw_of(&app, g).unwrap().drawn - 1.0).abs() < 1e-6,
            "{state:?}"
        );
        // Back on his round, it goes back over the same time.
        for calm in [AwarenessState::Guarded, AwarenessState::Routine] {
            set_state(&mut app, g, state);
            run(&mut app, 0.05, 13);
            set_state(&mut app, g, calm);
            run(&mut app, 0.05, 4);
            assert_eq!(showing(&mut app, g), (true, false), "{calm:?} sheathing");
            run(&mut app, 0.05, 9);
            assert_eq!(showing(&mut app, g), (false, true), "{calm:?} sheathed");
            assert!(draw_of(&app, g).unwrap().drawn.abs() < 1e-6);
        }
    }
    // Knocked out, or carried off, the weapon is back on the belt at once.
    for down in [true, false] {
        let mut app = app();
        let g = hunting(&mut app, OTTOKAR, Weapon::Sword);
        if down {
            set_state(&mut app, g, AwarenessState::Unconscious);
        } else {
            app.world_mut().entity_mut(g).insert(crate::guards::Carried);
        }
        run(&mut app, 0.01, 1);
        assert_eq!(showing(&mut app, g), (false, true), "down {down}");
        assert!(draw_of(&app, g).unwrap().drawn.abs() < 1e-6);
    }
}

#[test]
fn a_load_in_mid_search_shows_the_weapon_drawn() {
    // A load keeps the guard's entities and sets what was saved, as
    // `savegame::apply` does: his brain, a fresh walk and intent, what he
    // saw, where he stands. The draw is not saved; it follows his state.
    let mut app = app();
    let g = spawn_armed(&mut app, OTTOKAR, Weapon::Sword);
    run(&mut app, 0.05, 2);
    let mut brain = app.world().get::<GuardBrain>(g).unwrap().0.clone();
    brain.state = AwarenessState::Searching;
    app.world_mut().entity_mut(g).insert((
        GuardBrain(brain),
        GuardIntent::default(),
        GuardWalk::default(),
        LastSight::default(),
        Transform::from_translation(Vec3::new(1.0, 0.0, 2.0)),
    ));
    run(&mut app, 0.05, 1);
    assert_eq!(showing(&mut app, g), (false, true), "drawing, not drawn");
    // Within the 0.6 s of the draw it is in his hand.
    run(&mut app, 0.05, 11);
    assert_eq!(showing(&mut app, g), (true, false));
    assert!((draw_of(&app, g).unwrap().drawn - 1.0).abs() < 1e-6);
}

#[test]
fn a_load_in_mid_blow_strikes_with_the_weapon_in_his_hand() {
    // The sheathed weapon of before the load, and a saved blow.
    for phase in [
        FightPhase::WindUp,
        FightPhase::Strike,
        FightPhase::Recovery,
        FightPhase::Stagger,
    ] {
        let mut app = app();
        let g = spawn_armed(&mut app, OTTOKAR, Weapon::Sword);
        run(&mut app, 0.05, 2);
        set_state(&mut app, g, AwarenessState::Pursuit);
        set_fight(&mut app, g, Some((phase, 0.5)), None);
        run(&mut app, 0.01, 1);
        assert_eq!(showing(&mut app, g), (true, false), "{phase:?}");
    }
    // Before a blow he still draws it first.
    let mut app = app();
    let g = spawn_armed(&mut app, OTTOKAR, Weapon::Sword);
    run(&mut app, 0.05, 2);
    set_state(&mut app, g, AwarenessState::Pursuit);
    set_fight(&mut app, g, Some((FightPhase::Approach, 0.5)), None);
    run(&mut app, 0.01, 1);
    assert_eq!(showing(&mut app, g), (false, true));
}

#[test]
fn servants_and_sleepers_carry_no_sword() {
    // Servants and sleepers wear the trainee's look with no weapon.
    let mut app = app();
    let g = spawn_armed(&mut app, GERALD, Weapon::Unarmed);
    set_state(&mut app, g, AwarenessState::Pursuit);
    run(&mut app, 0.05, 20);
    assert_eq!(parts(&mut app, g), (None, None));
    assert_eq!(draw_of(&app, g), None);
    // No scabbard, frog or thong on his belt either.
    let (lo, _) = segment_armed(&GERALD, Segment::Hips, Weapon::Unarmed).bounds();
    let (armed, _) = segment_armed(&GERALD, Segment::Hips, Weapon::Sword).bounds();
    assert!(lo.y > 0.7 && armed.y < 0.4, "{lo} {armed}");
    // He never strikes (D5), so his empty right arm hangs while he hunts.
    let down = right_arm_points(&mut app);
    assert!(down.y < -0.95, "hanging: {down}");
    // An armed guard with his weapon in hand holds it ready instead.
    let mut app = self::app();
    hunting(&mut app, OTTOKAR, Weapon::Sword);
    let ready = right_arm_points(&mut app);
    assert!(ready.y > down.y && ready.z < -0.25, "ready: {ready}");
    // The look's own weapon is the one he is dressed with.
    assert_eq!(weapon_of(&OTTOKAR), Weapon::Sword);
    assert_eq!(weapon_of(&WATCHMAN), Weapon::Club);
}

/// Where the upper right arm of the only guard points, from the shoulder.
fn right_arm_points(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    let t = world
        .query::<(&LimbPivot, &Transform)>()
        .iter(world)
        .find(|(p, _)| p.limb == Limb::RightArm)
        .map(|(_, t)| *t)
        .unwrap();
    t.rotation * Vec3::NEG_Y
}

/// The weapon of guard `g` as dressed: on his body, in his hand and on
/// his belt.
fn dressed_with(app: &mut App, g: Entity) -> (Option<Weapon>, Option<Weapon>, bool) {
    let on_body = draw_of(app, g).map(|d| d.weapon);
    let (hand, belt) = parts(app, g);
    let in_hand = hand.map(|h| app.world().get::<GuardWeapon>(h).unwrap().weapon);
    (on_body, in_hand, belt.is_some())
}

/// Spawns `info` and `brain` through the game's own guard spawn.
fn spawn_real(app: &mut App, info: crate::guards::GuardInfo, brain: Guard) -> Entity {
    app.world_mut()
        .run_system_once(
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>| {
                crate::guards::spawn_guard(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    info.clone(),
                    brain.clone(),
                )
            },
        )
        .unwrap()
}

#[test]
fn real_servants_and_sleepers_carry_nothing_and_gerald_the_practice_sword() {
    use rr_core::campaign::layout::GuardRole;
    use rr_core::campaign::{MissionId, layout};
    let mut seen = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let guards = layout(id).unwrap().guards;
        let pegs = crate::guards::mission_peg_legs(&guards);
        for (i, (def, peg)) in guards.iter().zip(pegs).enumerate() {
            let (info, brain, _) = crate::guards::mission_guard(def, i as u64, peg);
            let mut app = app();
            let g = spawn_real(&mut app, info, brain);
            set_state(&mut app, g, AwarenessState::Pursuit);
            run(&mut app, 0.05, 13);
            let want = match def.role {
                GuardRole::Servant | GuardRole::Sleeper => (None, None, false),
                GuardRole::Sentry | GuardRole::Patrol => {
                    (Some(Weapon::Sword), Some(Weapon::Sword), true)
                }
            };
            assert_eq!(dressed_with(&mut app, g), want, "{id:?} {}", def.name);
            seen.push(def.role);
        }
    }
    for role in [
        GuardRole::Servant,
        GuardRole::Sleeper,
        GuardRole::Sentry,
        GuardRole::Patrol,
    ] {
        assert!(seen.contains(&role), "no {role:?} in the missions");
    }
    let mut app = app();
    let (info, brain) = crate::guards::gerald(&crate::level::blueprint::practice_yard().layout);
    let g = spawn_real(&mut app, info, brain);
    assert_eq!(
        dressed_with(&mut app, g),
        (
            Some(Weapon::PracticeSword),
            Some(Weapon::PracticeSword),
            true
        )
    );
}

#[test]
fn the_hand_meets_the_hilt_halfway_through_the_draw() {
    for (look, weapon) in [(OTTOKAR, Weapon::Sword), (WATCHMAN, Weapon::Club)] {
        let mut app = app();
        let g = spawn_armed(&mut app, look, weapon);
        run(&mut app, 0.05, 1);
        let (_, belt) = parts(&mut app, g);
        let on_belt = *app.world().get::<GlobalTransform>(belt.unwrap()).unwrap();
        set_state(&mut app, g, AwarenessState::Alerted);
        run(&mut app, 0.155, 2);
        assert_eq!(showing(&mut app, g), (true, false));
        let (hand, _) = parts(&mut app, g);
        let held = *app.world().get::<GlobalTransform>(hand.unwrap()).unwrap();
        let gap = held.translation().distance(on_belt.translation());
        assert!(gap < 0.06, "{weapon:?}: the hand is {gap} m from the hilt");
        let turn = (held.rotation() * BLADE_AXIS).angle_between(on_belt.rotation() * BLADE_AXIS);
        assert!(turn < 0.6, "{weapon:?}: turned by {turn}");
    }
}

#[test]
fn the_keys_put_the_tip_where_the_study_found_it() {
    // Tips in the guard's frame for Ottokar's sword and the watchman's
    // club, from the pose study (x to his right, y up, z behind him).
    // The ready key stands more upright than the study's: on screen its
    // point hung in the face of the player.
    for (look, weapon, ready, wound, low, parry) in [
        (
            OTTOKAR,
            Weapon::Sword,
            Vec3::new(0.32, 1.94, -0.6),
            Vec3::new(-0.21, 1.68, 0.74),
            Vec3::new(-0.89, 0.46, -0.55),
            Vec3::new(-0.34, 1.84, -0.95),
        ),
        (
            WATCHMAN,
            Weapon::Club,
            Vec3::new(0.31, 1.83, -0.58),
            Vec3::new(0.49, 2.29, 0.41),
            Vec3::new(-0.83, 0.55, -0.51),
            Vec3::new(-0.3, 1.86, -0.86),
        ),
    ] {
        let mut app = app();
        let g = hunting(&mut app, look, weapon);
        let eyes = eye_height(&look);
        let mut tip = |phase, since_parry| {
            set_fight(&mut app, g, phase, since_parry);
            run(&mut app, 0.0, 1);
            grip_and_tip(&mut app, g).1
        };
        let at_ready = tip(None, None);
        // Up in front of him, but short of the face of a player a metre away.
        assert!(
            at_ready.y > eyes && (-0.75..-0.4).contains(&at_ready.z),
            "ready {at_ready}"
        );
        let at_wound = tip(Some((FightPhase::WindUp, 1.0)), None);
        let at_low = tip(Some((FightPhase::Recovery, 0.4)), None);
        let at_parry = tip(None, Some(0.175));
        // Approach and stand-off hold the weapon ready.
        let approach = tip(Some((FightPhase::Approach, 0.5)), None);
        assert!(approach.abs_diff_eq(at_ready, 0.02), "{approach}");
        if weapon == Weapon::Sword {
            // Behind and above the shoulder.
            assert!(
                at_wound.z > 0.4 && at_wound.y > 1.42 * scale(&look),
                "{at_wound}"
            );
        } else {
            assert!(at_wound.y > eyes + 0.4, "above the eyes: {at_wound}");
        }
        // Below the belt, to his left.
        assert!(at_low.y < 0.7 && at_low.x < -0.5, "low {at_low}");
        // Above his eyes less 0.1 m, left of his centre.
        assert!(
            at_parry.y > eyes - 0.1 && at_parry.x < 0.0,
            "parry {at_parry}"
        );
        for (got, want, key) in [
            (at_ready, ready, "ready"),
            (at_wound, wound, "wound"),
            (at_low, low, "low"),
            (at_parry, parry, "parry"),
        ] {
            assert!(
                got.distance(want) < 0.15,
                "{weapon:?} {key}: {got} for {want}"
            );
        }
        // Staggered, his chest leans back.
        set_fight(&mut app, g, Some((FightPhase::Stagger, 0.3)), None);
        run(&mut app, 0.0, 1);
        let world = app.world_mut();
        let up = world
            .query::<(&GuardJoint, &Transform)>()
            .iter(world)
            .find(|(j, _)| j.joint == Joint::Chest)
            .map(|(_, t)| t.rotation * Vec3::Y)
            .unwrap();
        assert!(up.z > 0.1, "leans back: {up}");
    }
}

#[test]
fn the_draw_eases_out_and_back_and_drops_at_once() {
    let step = 0.05 / DRAW_TIME;
    assert!((next_draw(0.0, true, false, 0.05) - step).abs() < 1e-6);
    assert!((next_draw(1.0, false, false, 0.05) - (1.0 - step)).abs() < 1e-6);
    assert!((next_draw(1.0, true, false, 0.05) - 1.0).abs() < 1e-6);
    assert!(next_draw(1.0, true, true, 0.05).abs() < 1e-6);
    assert!(next_draw(0.5, false, true, 0.0).abs() < 1e-6);
    let mut d = GuardDraw::new(Weapon::Club);
    assert!(!d.in_hand() && d.drawn.abs() < 1e-6 && d.turn == Quat::IDENTITY);
    d.blade = Some(super::super::super::pose::arm::BladePose {
        weapon: Weapon::Club,
        angle: 0.0,
        aim: 0.0,
        in_hand: true,
    });
    assert!(d.in_hand());
}
