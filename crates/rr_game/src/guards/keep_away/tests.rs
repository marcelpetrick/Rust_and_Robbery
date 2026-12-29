// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for keep away in the game (combat design 6.4, plan v0.11.0 D10):
//! the floor query on the real levels, the hiding place, Gerald below the
//! tunnel roof and quicksaves in the middle of each timer.

use super::*;
use crate::bridge::vec3;
use crate::collision::Aabb;
use crate::guards::{GuardBrain, GuardEvent, GuardInfo, Nav, floor_nav};
use crate::level::StaticWorld;
use crate::player::PlayerState;
use rr_core::ai::keep_away::{GIVE_UP_MEMORY, KeepAway};
use rr_core::ai::{AwarenessState, Guard};
use rr_core::light::AabbOccluders;

/// The farthest spot of the tunnel roof's lintel from Gerald's cells
/// (study S7, 3.1): no cell of his floor reaches it.
const LINTEL_MIDDLE: Vec3 = Vec3::new(-6.02, 1.45, 0.23);
/// A spot at the east edge of the lintel, over the tunnel's east wall: a
/// cell outside the wall reaches it.
const LINTEL_EDGE: Vec3 = Vec3::new(-4.85, 1.45, 1.45);
/// Where Gerald stands below, south of the tunnel.
const BELOW: Vec3 = Vec3::new(-6.0, 0.0, 4.0);

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn gerald(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .single(app.world())
        .unwrap()
}

fn brain(app: &App, g: Entity) -> Guard {
    app.world().get::<GuardBrain>(g).unwrap().0.clone()
}

fn feet(app: &App, g: Entity) -> Vec3 {
    app.world().get::<Transform>(g).unwrap().translation
}

fn place_player(app: &mut App, p: Vec3) {
    let mut s = app.world_mut().resource_mut::<PlayerState>();
    s.body.position = p;
    s.previous = p;
}

fn light_up(app: &mut App, p: Vec3) {
    app.world_mut().spawn((
        Transform::from_translation(p + Vec3::new(0.0, 1.2, 0.5)),
        crate::level::GameLight {
            id: 98,
            kind: crate::level::blueprint::LightKind::Brazier,
            radius: 9.0,
            intensity: 1.0,
            lit: true,
        },
    ));
}

/// Gerald moved to `at`, hunting a lit player who stands at `player`; he
/// has shouted in this hunt when `shouted`.
fn hunt_from(app: &mut App, at: Vec3, player: Vec3, shouted: bool) -> Entity {
    let g = gerald(app);
    place_player(app, player);
    light_up(app, player);
    let eye = brain(app, g).pos.y - feet(app, g).y;
    let look = (player - at).with_y(0.0).normalize();
    let mut t = app.world_mut().get_mut::<Transform>(g).unwrap();
    t.translation = at;
    t.rotation = Quat::from_rotation_y(crate::guards::yaw_towards(look));
    let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
    b.0.pos = v3(at + Vec3::Y * eye);
    b.0.patrol = vec![v3(at)];
    b.0.patrol_index = 0;
    b.0.facing = v3(look);
    b.0.state = AwarenessState::Pursuit;
    b.0.suspicion = 1.0;
    b.0.shouted = shouted;
    b.0.last_known = Some(v3(player + Vec3::Y * 1.6));
    g
}

/// The yard with Gerald south of the tunnel, hunting a lit player on its
/// roof at `player`.
fn below_the_tunnel(player: Vec3, shouted: bool) -> (App, Entity) {
    let mut app = crate::guards::tests::guard_app();
    let g = hunt_from(&mut app, BELOW, player, shouted);
    (app, g)
}

/// Frames until Gerald keeps away, if he does within `frames`.
fn frames_to_keep_away(app: &mut App, g: Entity, frames: usize) -> Option<usize> {
    (1..=frames).find(|_| {
        run(app, 1);
        brain(app, g).away.keeping()
    })
}

/// Whether a cell of the floor of the guard with his feet at `feet`
/// reaches a player standing at `spot`.
fn reached(app: &App, feet: Vec3, spot: Vec3) -> bool {
    let nav = app.world().resource::<Nav>();
    let grid = nav.at(feet.y).expect("his floor has a grid");
    cells_in_reach(grid, feet, spot).next().is_some()
}

fn named(app: &mut App, name: &str) -> Entity {
    app.world_mut()
        .query::<(Entity, &GuardInfo)>()
        .iter(app.world())
        .find(|(_, i)| i.name == name)
        .map_or_else(|| panic!("no guard called {name}"), |(e, _)| e)
}

#[test]
fn the_floor_query_reaches_the_edges_of_the_tops_but_not_their_middles() {
    use rr_core::campaign::MissionId;
    // The tops of study S7 as loaded, each with the guard below it: (spot,
    // whether a cell of his floor reaches it).
    let mut yard = crate::guards::tests::guard_app();
    run(&mut yard, 3);
    let gerald_id = gerald(&mut yard);
    let at = feet(&yard, gerald_id);
    for (spot, reach, what) in [
        (
            LINTEL_MIDDLE,
            false,
            "the farthest spot of the tunnel lintel",
        ),
        (LINTEL_EDGE, true, "the east edge of the tunnel lintel"),
        (Vec3::new(18.8, 4.0, -2.0), false, "the rampart, 4 m up"),
    ] {
        assert_eq!(reached(&yard, at, spot), reach, "yard: {what}");
    }
    let tops: [(MissionId, &str, &[(Vec3, bool, &str)]); 3] = [
        (
            MissionId::Warehouse,
            "Lorenz",
            &[
                (
                    Vec3::new(-6.5, 1.5, -0.5),
                    false,
                    "the middle of the tea chests",
                ),
                (
                    Vec3::new(-5.05, 1.5, 0.95),
                    true,
                    "a corner of the tea chests",
                ),
                (
                    Vec3::new(11.18, 1.5, -1.33),
                    false,
                    "the hall stack at the wall",
                ),
                (
                    Vec3::new(10.1, 1.5, -2.4),
                    true,
                    "the hall stack's outer corner",
                ),
            ],
        ),
        (
            MissionId::Warehouse,
            "Matthias",
            &[(
                Vec3::new(16.0, 9.0, -3.0),
                false,
                "the middle of the chandlery roof",
            )],
        ),
        (
            MissionId::Mansion,
            "Bruno",
            &[
                (
                    Vec3::new(-7.48, 0.8, 4.13),
                    false,
                    "the middle of the dining table",
                ),
                (
                    Vec3::new(-6.05, 0.8, 3.05),
                    true,
                    "a corner of the dining table",
                ),
            ],
        ),
    ];
    for (mission, name, spots) in tops {
        let mut app = crate::guards::tests::mission_guard_app(mission);
        run(&mut app, 2);
        let guard = named(&mut app, name);
        let at = feet(&app, guard);
        for &(spot, reach, what) in spots {
            assert_eq!(reached(&app, at, spot), reach, "{name}: {what}");
        }
    }
}

#[test]
fn the_floor_query_runs_only_for_armed_guards_who_hunt_or_hold_the_mark() {
    let mut g = Guard::new(rr_core::ai::GuardId(1), V3::ZERO, Vec::new(), 1);
    for state in [
        AwarenessState::Alerted,
        AwarenessState::Pursuit,
        AwarenessState::Searching,
    ] {
        g.state = state;
        assert!(asks_floor(&g, Weapon::Sword), "{state:?}");
        assert!(!asks_floor(&g, Weapon::Unarmed), "{state:?}");
    }
    g.state = AwarenessState::Routine;
    assert!(!asks_floor(&g, Weapon::PracticeSword));
    g.away.mark = Some(GIVE_UP_MEMORY);
    assert!(asks_floor(&g, Weapon::PracticeSword));
    assert!(!asks_floor(&g, Weapon::Unarmed));
}

use rr_core::math::V3;

#[test]
fn the_hiding_place_is_the_nearest_cell_the_player_cannot_see_and_not_towards_him() {
    // A room 12 m square; a wall 2.5 m high and 3 m wide stands 3 m south of
    // the guard, the player 4 m north of him with his eyes 3 m up.
    let room = Aabb {
        min: Vec3::new(-6.0, 0.0, -6.0),
        max: Vec3::new(6.0, 4.0, 6.0),
    };
    let wall = Aabb {
        min: Vec3::new(-1.5, 0.0, 3.0),
        max: Vec3::new(1.5, 2.5, 3.2),
    };
    let grid = floor_nav(room, &[wall], 0.0);
    let occ = AabbOccluders(vec![rr_core::light::Aabb::new(v3(wall.min), v3(wall.max))]);
    let feet = Vec3::new(0.0, 0.0, 0.0);
    let player_eye = Vec3::new(0.0, 3.0, -4.0);
    let at = hiding_place(&grid, feet, 1.6, player_eye, &occ).expect("behind the wall");
    let eye = at + Vec3::Y * 1.6;
    assert!(occ.blocked(v3(eye), v3(player_eye)), "{at}");
    assert!(at.z > 3.2, "behind the wall: {at}");
    assert!((at.y - feet.y).abs() < 1e-6);
    // He walks there in steps along the grid, at most HIDING_WALK.
    let steps = (at - feet).abs();
    assert!(steps.x + steps.z <= HIDING_WALK + 1e-3, "{at}");
    // Without the wall nothing hides him: no place.
    let open = floor_nav(room, &[], 0.0);
    assert_eq!(
        hiding_place(&open, feet, 1.6, player_eye, &AabbOccluders(Vec::new())),
        None
    );
    // A wall between the guard and the player hides nothing behind him: a
    // place towards the player does not count.
    let ahead = Aabb {
        min: Vec3::new(-1.5, 0.0, -1.2),
        max: Vec3::new(1.5, 2.5, -1.0),
    };
    let near_grid = floor_nav(room, &[ahead], 0.0);
    let near_occ = AabbOccluders(vec![rr_core::light::Aabb::new(
        v3(ahead.min),
        v3(ahead.max),
    )]);
    // His own cell is hidden already, so he stays there; the cells behind
    // the wall, nearer to the player, do not count.
    let at = hiding_place(&near_grid, feet, 1.6, player_eye, &near_occ).expect("his own cell");
    assert!(at.xz().distance(feet.xz()) < 0.2, "{at}");
    assert!(at.xz().distance(player_eye.xz()) >= 4.0 - 0.2, "{at}");
}

#[test]
fn a_guard_keeps_away_when_no_cell_of_his_floor_reaches_the_player() {
    let (mut app, g) = below_the_tunnel(LINTEL_MIDDLE, true);
    let frame = frames_to_keep_away(&mut app, g, 180).expect("he keeps away");
    // 1.0 s without a cell, counted from his first step: 60 fixed steps,
    // give or take the step in which the player came to stand.
    assert!((60..=63).contains(&frame), "after {frame} frames");
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Pursuit);
    assert_eq!(b.fight, None);
    assert_eq!(
        app.world().resource::<crate::guards::AttackTokens>().0,
        [] as [rr_core::ai::GuardId; 0]
    );
    // At the edge of the top a cell reaches the player: he fights on.
    let (mut app, g) = below_the_tunnel(LINTEL_EDGE, true);
    assert_eq!(frames_to_keep_away(&mut app, g, 180), None);
}

#[test]
fn a_player_at_the_edge_of_a_top_is_reached_again() {
    let (mut app, g) = below_the_tunnel(LINTEL_MIDDLE, true);
    {
        // Rooted, so he keeps seeing the player from where he stands.
        let mut b = app.world_mut().get_mut::<GuardBrain>(g).unwrap();
        b.0.params.walk_speed = 0.0;
        b.0.params.run_speed = 0.0;
    }
    frames_to_keep_away(&mut app, g, 180).expect("he keeps away");
    run(&mut app, 30);
    assert!(brain(&app, g).away.keeping());
    place_player(&mut app, LINTEL_EDGE);
    let back = (1..=10).find(|_| {
        run(&mut app, 1);
        !brain(&app, g).away.keeping()
    });
    assert!(
        back.is_some(),
        "he comes back once a cell reaches the player"
    );
    let b = brain(&app, g);
    assert_eq!(b.state, AwarenessState::Pursuit);
    assert_eq!(b.away.cut_off, 0);
}

/// Alarm events written so far.
#[derive(Resource, Default)]
struct Alarms(usize);

fn count_alarms(mut events: MessageReader<GuardEvent>, mut alarms: ResMut<Alarms>) {
    alarms.0 += events
        .read()
        .filter(|e| matches!(e, GuardEvent::Alarm(_)))
        .count();
}

#[test]
fn a_guard_below_a_ledge_calls_and_backs_out_of_sight() {
    // Called by a colleague, Gerald has not shouted in this hunt. A wall
    // south of him gives a place the player on the roof cannot see.
    let (mut app, g) = below_the_tunnel(LINTEL_MIDDLE, false);
    app.world_mut()
        .resource_mut::<StaticWorld>()
        .collision
        .boxes
        .push(Aabb {
            min: Vec3::new(-7.5, 0.0, 6.5),
            max: Vec3::new(-4.5, 2.5, 6.8),
        });
    app.init_resource::<Alarms>()
        .add_systems(Update, count_alarms);
    frames_to_keep_away(&mut app, g, 180).expect("he keeps away");
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Alarms>().0, 1, "he calls once");
    let point = brain(&app, g).away.point.expect("his point");
    let point_feet = vec3(point).with_y(feet(&app, g).y);
    let eye = vec3(point);
    let state = app.world().resource::<PlayerState>();
    let player_eye = state.position() + Vec3::Y * state.eye_height;
    let occ = &app.world().resource::<crate::stealth::Occluders>().0;
    assert!(
        occ.blocked(v3(eye), v3(player_eye)),
        "out of sight: {point_feet}"
    );
    assert!(point_feet.z > 6.8, "behind the wall: {point_feet}");
    // He walks there and is out of the player's sight.
    let mut hidden = false;
    for _ in 0..360 {
        run(&mut app, 1);
        let at = feet(&app, g);
        if at.xz().distance(point_feet.xz()) < 0.6 {
            hidden = true;
            break;
        }
    }
    assert!(
        hidden,
        "he reaches his point: {} {point_feet}",
        feet(&app, g)
    );
    assert_eq!(app.world().resource::<Alarms>().0, 1);
}

/// The yard in the full game with Gerald hunting a lit player on the
/// rampart, which no cell of his floor reaches.
fn rampart_hunt() -> (App, Entity) {
    let mut app = crate::testing::game_app();
    let g = hunt_from(
        &mut app,
        Vec3::new(14.0, 0.0, 0.0),
        Vec3::new(18.5, 4.0, 0.0),
        true,
    );
    (app, g)
}

/// Runs the game until `ready` holds for Gerald, at most `frames`.
fn run_until(app: &mut App, g: Entity, frames: usize, ready: impl Fn(&Guard) -> bool) {
    let found = (0..frames).any(|_| {
        run(app, 1);
        ready(&brain(app, g))
    });
    assert!(found, "never came: {:?}", brain(app, g));
}

/// Saved now, the game goes on for `frames` frames as it did without the
/// load: the same state and the same keep away at every frame.
fn goes_on_as_without_the_load(app: &mut App, g: Entity, frames: usize) {
    let save = crate::savegame::capture(app.world_mut());
    let watch = |app: &mut App| {
        (0..frames)
            .map(|_| {
                run(app, 1);
                let b = brain(app, g);
                (b.state, b.away, b.fight)
            })
            .collect::<Vec<_>>()
    };
    let without = watch(app);
    let file = rr_core::save::SaveGame::from_json(&save.to_json().unwrap()).unwrap();
    crate::savegame::apply(app.world_mut(), &file);
    let with = watch(app);
    assert_eq!(with, without);
}

#[test]
fn a_quicksave_in_the_middle_of_keep_away_goes_on_as_without_the_load() {
    use rr_core::ai::keep_away::{CUT_OFF_LIMIT, LOST_AFTER};
    // The second without a cell.
    let (mut app, g) = rampart_hunt();
    run_until(&mut app, g, 120, |b| b.away.cut_off > CUT_OFF_LIMIT / 2);
    goes_on_as_without_the_load(&mut app, g, 90);
    // The keep-away point and its 2 s unseen.
    let (mut app, g) = rampart_hunt();
    run_until(&mut app, g, 900, |b| {
        b.away.keeping() && b.away.unseen > LOST_AFTER / 4
    });
    goes_on_as_without_the_load(&mut app, g, 150);
    // The clock of the hunt, in a search from keep away.
    let (mut app, g) = rampart_hunt();
    run_until(&mut app, g, 1500, |b| {
        b.state == AwarenessState::Searching && b.away.clock.is_some()
    });
    goes_on_as_without_the_load(&mut app, g, 120);
    // The give-up mark, part used on his round, with the player in the shed
    // beyond his eyes.
    let mut app = crate::testing::game_app();
    let g = gerald(&mut app);
    place_player(&mut app, Vec3::new(-16.4, 0.0, -12.0));
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.away = KeepAway {
        mark: Some(GIVE_UP_MEMORY),
        ..KeepAway::default()
    };
    run_until(&mut app, g, 600, |b| {
        b.away.mark.is_some_and(|m| m < GIVE_UP_MEMORY / 2)
    });
    let left = brain(&app, g).away.mark.unwrap();
    let frames = usize::try_from(left / 16_000).unwrap();
    goes_on_as_without_the_load(&mut app, g, frames);
    assert_eq!(
        brain(&app, g).away.mark,
        None,
        "it runs out within the watch"
    );
}
