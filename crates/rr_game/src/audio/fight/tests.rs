// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the sounds of a guard's blow: each event alone, and a whole
//! blow of Gerald through the guards' own rules.

use super::*;
use crate::guards::GuardsPlugin;
use crate::sfx::SoundId;
use bevy::time::TimeUpdateStrategy;
use rr_core::ai::AwarenessState;
use rr_core::ai::fight::FightPhase;
use rr_core::math::V3;
use std::time::Duration;

#[test]
fn each_fight_event_asks_for_its_own_sound() {
    let g = Entity::from_raw_u32(7).unwrap();
    let feet = Vec3::new(2.0, 0.5, -3.0);
    let player = Vec3::new(2.0, 0.5, -1.0);
    assert_eq!(
        fight_sound(GuardEvent::WindUp(g), Some(feet), player),
        Some(guard_grunt(feet))
    );
    assert_eq!(
        fight_sound(GuardEvent::Strike(g), Some(feet), player),
        Some(guard_whoosh(feet, player))
    );
    assert_eq!(
        fight_sound(GuardEvent::Hit(g), Some(feet), player),
        Some(player_thud())
    );
    assert_eq!(fight_sound(GuardEvent::Alarm(g), Some(feet), player), None);
    // A guard who is gone grunts and whooshes nowhere; his hit still thuds.
    assert_eq!(fight_sound(GuardEvent::WindUp(g), None, player), None);
    assert_eq!(fight_sound(GuardEvent::Strike(g), None, player), None);
    assert_eq!(
        fight_sound(GuardEvent::Hit(g), None, player),
        Some(player_thud())
    );
    for event in [
        GuardEvent::Alarm(g),
        GuardEvent::WindUp(g),
        GuardEvent::Strike(g),
        GuardEvent::Hit(g),
    ] {
        assert_eq!(guard_of(event), g);
    }
}

/// The sounds asked for so far, each with the frame it was asked in.
#[derive(Resource, Default)]
struct Heard(Vec<(usize, Sfx)>);

/// Records every sound request after the fight sounds are asked for.
fn listen(app: &mut App) {
    app.init_resource::<Heard>().add_systems(
        Update,
        (|mut requests: MessageReader<Sfx>,
          mut heard: ResMut<Heard>,
          frame: Res<bevy::diagnostic::FrameCount>| {
            for s in requests.read() {
                heard.0.push((frame.0 as usize, *s));
            }
        })
        .after(request_fight_sounds),
    );
}

/// The fight sounds heard so far, with their frames.
fn fight_heard(app: &App) -> Vec<(usize, SoundId)> {
    app.world()
        .resource::<Heard>()
        .0
        .iter()
        .filter(|(_, s)| s.sound != SoundId::AlertHorn)
        .map(|(f, s)| (*f, s.sound))
        .collect()
}

#[test]
fn the_requests_come_from_the_guard_and_the_player_who_are_there() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<GuardEvent>()
        .add_message::<Sfx>()
        .add_systems(Update, request_fight_sounds);
    listen(&mut app);
    let feet = Vec3::new(1.0, 0.0, 2.0);
    let g = app
        .world_mut()
        .spawn((
            GuardBrain(rr_core::ai::Guard::new(
                rr_core::ai::GuardId(4),
                V3::new(1.0, 1.7, 2.0),
                vec![],
                1,
            )),
            Transform::from_translation(feet),
        ))
        .id();
    // Without a player the blade passes above the guard's feet.
    app.world_mut().write_message(GuardEvent::Strike(g));
    app.update();
    let heard = |app: &App| app.world().resource::<Heard>().0.last().map(|h| h.1);
    assert_eq!(heard(&app), Some(guard_whoosh(feet, feet)));
    // With one, it passes towards him.
    let mut player = PlayerState::default();
    player.body.position = Vec3::new(1.0, 0.0, 4.0);
    app.insert_resource(player);
    for (event, want) in [
        (GuardEvent::WindUp(g), guard_grunt(feet)),
        (GuardEvent::Strike(g), guard_whoosh(feet, player.position())),
        (GuardEvent::Hit(g), player_thud()),
    ] {
        app.world_mut().write_message(event);
        app.update();
        assert_eq!(heard(&app), Some(want), "{event:?}");
    }
    let before = app.world().resource::<Heard>().0.len();
    // The alarm has its horn, written by the guard himself.
    app.world_mut().write_message(GuardEvent::Alarm(g));
    // A guard gone before his event is read: no grunt, no whoosh.
    app.world_mut().despawn(g);
    app.world_mut().write_message(GuardEvent::WindUp(g));
    app.world_mut().write_message(GuardEvent::Strike(g));
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Heard>().0.len(), before);
    // His hit still lands, and is felt.
    app.world_mut().write_message(GuardEvent::Hit(g));
    app.update();
    assert_eq!(heard(&app), Some(player_thud()));
    assert_eq!(app.world().resource::<Heard>().0.len(), before + 1);
}

/// The guards' world of the guard tests: the practice yard with Gerald.
fn yard() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(crate::textures::TextureSettings { max_size: 8 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .add_plugins((
            crate::input::InputActionsPlugin,
            crate::textures::TexturePlugin,
            crate::level::LevelPlugin,
            crate::player::PlayerPlugin,
            crate::vitals::VitalsPlugin,
            crate::stealth::StealthPlugin,
            crate::hud::HudPlugin,
            GuardsPlugin,
        ))
        .add_systems(Update, request_fight_sounds);
    listen(&mut app);
    app.update();
    app
}

/// Gerald, rooted, hunting a lit player who stands `gap` metres west of
/// him.
fn fight(gap: f32) -> (App, Entity) {
    let mut app = yard();
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap();
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    let p = feet + Vec3::new(-gap, 0.0, 0.0);
    place(&mut app, p);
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
    {
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        let at = V3::new(feet.x, feet.y, feet.z);
        b.0.patrol = vec![at];
        b.0.state = AwarenessState::Pursuit;
        b.0.suspicion = 1.0;
        b.0.last_known = Some(V3::new(p.x, p.y, p.z));
        b.0.params.run_speed = 0.0;
        b.0.params.walk_speed = 0.0;
    }
    (app, g)
}

fn place(app: &mut App, p: Vec3) {
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body.position = p;
    s.previous = p;
}

/// Runs frames until Gerald's fight is in `phase`, at most 300.
fn until(app: &mut App, g: Entity, phase: FightPhase) {
    for _ in 0..300 {
        let now = app.world().get::<GuardBrain>(g).unwrap().0.fight;
        if now.is_some_and(|f| f.phase == phase) {
            return;
        }
        app.update();
    }
    panic!("Gerald never reached {phase:?}");
}

/// The frame in which Gerald's fight first reads `phase`, running on
/// from now: the count of frames before it, as the listener logs it.
fn frame_of(app: &mut App, g: Entity, phase: FightPhase) -> usize {
    until(app, g, phase);
    app.world().resource::<bevy::diagnostic::FrameCount>().0 as usize - 1
}

#[test]
fn the_grunt_starts_with_the_wind_up_and_plays_once_per_blow() {
    let (mut app, g) = fight(1.0);
    // Each sound in the frame in which its phase begins: the grunt with the
    // wind-up, the whoosh with the strike, the thud with the contact.
    let wind_up = frame_of(&mut app, g, FightPhase::WindUp);
    let strike = frame_of(&mut app, g, FightPhase::Strike);
    let recovery = frame_of(&mut app, g, FightPhase::Recovery);
    assert_eq!(
        fight_heard(&app),
        [
            (wind_up, SoundId::GuardGrunt),
            (strike, SoundId::GuardWhoosh),
            (recovery, SoundId::PlayerThud),
        ]
    );
    // The next blow: again one of each, after the recovery and the pause.
    frame_of(&mut app, g, FightPhase::WindUp);
    frame_of(&mut app, g, FightPhase::Recovery);
    let sounds: Vec<SoundId> = fight_heard(&app).into_iter().map(|h| h.1).collect();
    assert_eq!(
        sounds,
        [
            SoundId::GuardGrunt,
            SoundId::GuardWhoosh,
            SoundId::PlayerThud,
            SoundId::GuardGrunt,
            SoundId::GuardWhoosh,
            SoundId::PlayerThud,
        ]
    );
    // Each from where it happens: the grunt at his mouth, the whoosh in
    // front of him towards the thief.
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    let player = app.world().resource::<PlayerState>().position();
    let requests: Vec<Sfx> = app
        .world()
        .resource::<Heard>()
        .0
        .iter()
        .map(|h| h.1)
        .collect();
    assert!(requests.contains(&guard_grunt(feet)));
    assert!(requests.contains(&guard_whoosh(feet, player)));
}

#[test]
fn a_hit_on_the_player_plays_the_thud_once() {
    let (mut app, g) = fight(1.0);
    until(&mut app, g, FightPhase::WindUp);
    // In his wind-up the thief steps out of his reach, but stays in the
    // fight: the blow is struck and misses.
    let feet = app.world().get::<Transform>(g).unwrap().translation;
    place(&mut app, feet + Vec3::new(-1.8, 0.0, 0.0));
    until(&mut app, g, FightPhase::Recovery);
    let sounds: Vec<SoundId> = fight_heard(&app).into_iter().map(|h| h.1).collect();
    assert_eq!(
        sounds,
        [SoundId::GuardGrunt, SoundId::GuardWhoosh],
        "a miss"
    );
    // Back in reach, the next blow lands: one thud.
    place(&mut app, feet + Vec3::new(-1.0, 0.0, 0.0));
    until(&mut app, g, FightPhase::WindUp);
    until(&mut app, g, FightPhase::Recovery);
    let thuds = fight_heard(&app)
        .iter()
        .filter(|h| h.1 == SoundId::PlayerThud)
        .count();
    assert_eq!(thuds, 1);
    let hp = app.world().resource::<crate::vitals::PlayerHealth>().0.hp;
    assert!(
        (hp - (100.0 - rr_core::ai::fight::PRACTICE_SWORD_DAMAGE)).abs() < 1e-4,
        "{hp}"
    );
}
