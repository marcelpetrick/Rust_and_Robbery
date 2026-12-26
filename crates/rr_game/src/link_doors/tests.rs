// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::hud::Notice;
use crate::input::{Action, VirtualInput};
use crate::mission_level::convert::build_scene;
use crate::mission_level::dress::Theme;
use crate::testing::{command, game_app, place, run};
use rr_core::campaign::MissionId;
use rr_core::campaign::doors::LinkDoorWords;

fn level(id: MissionId) -> App {
    let mut app = game_app();
    crate::flow::start_mission(app.world_mut(), id);
    run(&mut app, 2);
    app
}

/// The entity and data of the link door `id`.
fn door(app: &mut App, id: &str) -> (Entity, LinkDoor) {
    app.world_mut()
        .query::<(Entity, &MissionDoor, &LinkDoor)>()
        .iter(app.world())
        .find(|(_, d, _)| d.id == id)
        .map(|(e, _, l)| (e, *l))
        .unwrap()
}

/// Puts the thief half a metre back from the end of the door's link that
/// lies on the given side (`start`: the link's start), looking at the
/// leaf, and lets the prompt follow.
fn stand(app: &mut App, id: &str, start: bool) -> Vec3 {
    let (_, d) = door(app, id);
    let (end, other) = if start {
        (d.link.from, d.link.to)
    } else {
        (d.link.to, d.link.from)
    };
    let (end, other) = (crate::bridge::vec3(end), crate::bridge::vec3(other));
    let feet = end + (end - other).normalize() * 0.5;
    place(app, feet, d.blocker.center());
    run(app, 2);
    feet
}

fn label(app: &App) -> Option<String> {
    app.world().resource::<Focus>().label.clone()
}

fn notice(app: &App) -> String {
    app.world().resource::<Notice>().text.clone()
}

/// Presses the use key and returns the door noises of the next frames.
fn press(app: &mut App) -> Vec<NoiseEvent> {
    command(app, GameCommand::Interact);
    let mut heard = Vec::new();
    for _ in 0..3 {
        app.update();
        heard.extend(
            app.world()
                .resource::<Messages<Noise>>()
                .iter_current_update_messages()
                .map(|n| n.0)
                .filter(|n| n.kind == NoiseKind::Door),
        );
    }
    heard
}

/// True when door `id` is shut: it blocks with its leaf's box, says so and
/// shows its leaves; false when it is open, blocks nothing and hides them.
fn shut(app: &mut App, id: &str) -> bool {
    let (e, d) = door(app, id);
    let collider = app.world().get::<Collider>(e).copied();
    let open = app.world().get::<MissionDoor>(e).unwrap().open;
    let looks: Vec<Option<Visibility>> = app
        .world_mut()
        .query::<(&DoorLeaf, Option<&Visibility>)>()
        .iter(app.world())
        .filter(|(l, _)| l.door == id)
        .map(|(_, v)| v.copied())
        .collect();
    assert_ne!(looks.len(), 0, "{id}");
    if let Some(c) = collider {
        assert_eq!(
            c.half_extents,
            (d.blocker.max - d.blocker.min) * 0.5,
            "{id}"
        );
        assert!(!open, "{id}");
        assert!(
            looks.iter().all(|v| *v != Some(Visibility::Hidden)),
            "{id} {looks:?}"
        );
        true
    } else {
        assert!(open, "{id}");
        assert!(
            looks.iter().all(|v| *v == Some(Visibility::Hidden)),
            "{id} {looks:?}"
        );
        false
    }
}

const ALL: [&str; 4] = ["front_gate", "front_door", "kitchen_door", "garden_doors"];

#[test]
fn link_door_finds_the_piece_the_link_and_the_shut_leaf() {
    let layout = rr_core::campaign::layout(MissionId::Mansion).unwrap();
    let scene = build_scene(Theme::for_mission(MissionId::Mansion), &layout);
    let tagged: Vec<&str> = scene
        .doors
        .iter()
        .filter_map(|s| link_door(&layout, s).map(|_| s.id))
        .collect();
    assert_eq!(
        tagged,
        ["front_gate", "front_door", "kitchen_door", "garden_doors"]
    );
    let kitchen = scene.doors.iter().find(|s| s.id == "kitchen_door").unwrap();
    let tag = link_door(&layout, kitchen).unwrap();
    assert_eq!(tag.piece, *layout.piece("kitchen_door").unwrap());
    assert_eq!(tag.link.id, "kitchen_door");
    assert_eq!(Some(tag.blocker), kitchen.blocker);
    // A link door without its link or without a leaf is not one the
    // thief can open (the layout check reports the first).
    let mut unlinked = layout.clone();
    unlinked.links.retain(|k| k.id != "kitchen_door");
    assert_eq!(link_door(&unlinked, kitchen), None);
    let leafless = SceneDoor {
        blocker: None,
        ..kitchen.clone()
    };
    assert_eq!(link_door(&layout, &leafless), None);
    // A scene door whose piece is gone from the level data is none either.
    let mut gone = layout.clone();
    gone.pieces.retain(|p| p.id != "kitchen_door");
    assert_eq!(link_door(&gone, kitchen), None);
}

#[test]
fn the_mansion_has_four_shut_link_doors_and_the_other_levels_none() {
    let mut app = level(MissionId::Mansion);
    for id in ALL {
        assert!(shut(&mut app, id), "{id}");
    }
    let count = |app: &mut App| {
        app.world_mut()
            .query::<&LinkDoor>()
            .iter(app.world())
            .count()
    };
    assert_eq!(count(&mut app), 4);
    let mut app = level(MissionId::Warehouse);
    assert_eq!(count(&mut app), 0);
    let mut app = game_app();
    assert_eq!(count(&mut app), 0, "the yard");
}

#[test]
fn a_grab_sphere_sits_on_the_leaf_and_stays_between_a_door_and_a_gate() {
    let mut app = level(MissionId::Mansion);
    for (id, radius) in [
        ("kitchen_door", 0.7),
        ("front_door", 1.0),
        ("front_gate", 1.0),
    ] {
        let (e, d) = door(&mut app, id);
        let c = d.candidate(e);
        assert_eq!(c.entity, e);
        assert_eq!(c.center, d.blocker.center(), "{id}");
        assert!((c.radius - radius).abs() < 1e-6, "{id} {}", c.radius);
        assert_eq!(c.own, Some(d.blocker), "{id}");
    }
}

#[test]
fn a_door_on_the_latch_and_the_gate_open_from_either_side() {
    for id in ["kitchen_door", "front_gate"] {
        let words: LinkDoorWords = link_door_words(id);
        for start in [true, false] {
            let mut app = level(MissionId::Mansion);
            stand(&mut app, id, start);
            assert_eq!(label(&app).as_deref(), Some(words.open), "{id} {start}");
            let heard = press(&mut app);
            assert!(!shut(&mut app, id), "{id} {start}");
            assert_eq!(notice(&app), words.opened, "{id} {start}");
            // The noise a door makes, from the leaf.
            let (_, d) = door(&mut app, id);
            assert_eq!(heard.len(), 1, "{id} {start}");
            assert!(crate::bridge::vec3(heard[0].pos).abs_diff_eq(d.blocker.center(), 1e-4));
            assert!((heard[0].loudness - NoiseKind::Door.default_loudness()).abs() < 1e-6);
            // An open door offers nothing more.
            run(&mut app, 2);
            assert_ne!(label(&app).as_deref(), Some(words.open), "{id} {start}");
        }
    }
}

#[test]
fn a_barred_door_says_so_outside_and_opens_inside() {
    for id in ["front_door", "garden_doors"] {
        let words = link_door_words(id);
        let mut app = level(MissionId::Mansion);
        stand(&mut app, id, false);
        assert_eq!(label(&app).as_deref(), Some(words.barred), "{id}");
        assert_eq!(
            press(&mut app),
            Vec::new(),
            "{id}: a barred door makes no door noise"
        );
        assert!(shut(&mut app, id), "{id}");
        assert_eq!(notice(&app), words.refused, "{id}");
        stand(&mut app, id, true);
        assert_eq!(label(&app).as_deref(), Some(words.open), "{id}");
        assert_eq!(press(&mut app).len(), 1, "{id}");
        assert!(!shut(&mut app, id), "{id}");
        assert_eq!(notice(&app), words.opened, "{id}");
    }
}

#[test]
fn an_opened_link_door_stays_open_after_a_load_and_shuts_on_a_restart() {
    let mut app = level(MissionId::Mansion);
    // A save from before: every link door shut.
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    stand(&mut app, "kitchen_door", false);
    press(&mut app);
    assert!(!shut(&mut app, "kitchen_door"));
    assert_eq!(
        open_link_doors(app.world_mut()),
        BTreeSet::from(["kitchen_door".to_string()])
    );
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(
        shut(&mut app, "kitchen_door"),
        "a save from before it was opened"
    );
    // A save with it open keeps it open; the others stay shut.
    stand(&mut app, "kitchen_door", false);
    press(&mut app);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let saved = crate::savegame::capture(app.world_mut());
    assert_eq!(
        saved.world.open_doors,
        BTreeSet::from(["kitchen_door".to_string()])
    );
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert!(shut(&mut app, "kitchen_door"));
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(!shut(&mut app, "kitchen_door"));
    for id in ["front_gate", "front_door", "garden_doors"] {
        assert!(shut(&mut app, id), "{id}");
    }
    // A restart puts the level back as it began.
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    for id in ALL {
        assert!(shut(&mut app, id), "{id}");
    }
}

#[test]
fn a_thief_saved_in_an_open_doorway_walks_on_after_the_load() {
    let mut app = level(MissionId::Mansion);
    stand(&mut app, "kitchen_door", true);
    press(&mut app);
    let (_, d) = door(&mut app, "kitchen_door");
    // In the doorway, looking out into the yard.
    let doorway = Vec3::new(d.blocker.center().x, 0.0, d.blocker.center().z);
    place(&mut app, doorway, doorway + Vec3::new(5.0, 1.6, 0.0));
    run(&mut app, 2);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    app.world_mut()
        .write_message(crate::screens::RestartRequest);
    run(&mut app, 2);
    assert!(shut(&mut app, "kitchen_door"));
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 2);
    assert!(!shut(&mut app, "kitchen_door"));
    let loaded = app.world().resource::<PlayerState>().position();
    assert!(loaded.xz().distance(doorway.xz()) < 0.05, "{loaded}");
    app.world_mut()
        .resource_mut::<VirtualInput>()
        .set(Action::Forward, true);
    run(&mut app, 60);
    let out = app.world().resource::<PlayerState>().position();
    assert!(out.x > doorway.x + 1.0, "stuck at {out}");
}

/// Walks the thief towards `to` with the forward key (and the crouch key
/// when `crouch`), turning him towards it every frame, for at most
/// `seconds`. True once his feet are within 0.3 m of it across and
/// 0.3 m in height.
fn walk(app: &mut App, to: Vec3, crouch: bool, seconds: f32) -> bool {
    let mut arrived = false;
    for _ in 0..(seconds * 60.0) as usize {
        let feet = app.world().resource::<PlayerState>().position();
        if feet.xz().distance(to.xz()) < 0.3 && (feet.y - to.y).abs() < 0.3 {
            arrived = true;
            break;
        }
        let d = to - feet;
        app.world_mut().resource_mut::<PlayerState>().yaw = (-d.x).atan2(-d.z);
        let mut keys = app.world_mut().resource_mut::<VirtualInput>();
        keys.set(Action::Forward, true);
        keys.set(Action::Crouch, crouch);
        app.update();
    }
    let mut keys = app.world_mut().resource_mut::<VirtualInput>();
    keys.set(Action::Forward, false);
    keys.set(Action::Crouch, false);
    run(app, 2);
    arrived
}

fn feet(app: &App) -> Vec3 {
    app.world().resource::<PlayerState>().position()
}

/// The two ends of the link with this id, from where it starts.
fn ends(id: &str) -> (Vec3, Vec3) {
    let layout = rr_core::campaign::layout(MissionId::Mansion).unwrap();
    let link = layout.links.iter().find(|k| k.id == id).unwrap();
    (crate::bridge::vec3(link.from), crate::bridge::vec3(link.to))
}

/// Uses the pickup `id` from `from`.
fn take(app: &mut App, from: Vec3, id: &str) {
    let spot = app
        .world()
        .resource::<crate::level::blueprint::LevelLayout>()
        .spot(id)
        .unwrap();
    place(app, from, spot);
    run(app, 2);
    command(app, GameCommand::Interact);
    run(app, 3);
}

#[test]
fn gustavs_gate_leads_through_the_real_doors_to_the_study_and_out_by_the_front_door() {
    // BUG-008: Gustav's Gate, as the mission design tells it, walked with
    // the real player through the real doors. Nobody is about: the guards
    // are taken out, because this checks the way and not the timing (the
    // next test has Gustav at the gate).
    let mut app = level(MissionId::Mansion);
    let guards: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<crate::guards::GuardBrain>>()
        .iter(app.world())
        .collect();
    for g in guards {
        app.world_mut().despawn(g);
    }
    // The gate, opened from the street and walked through.
    let (street, court) = ends("front_gate");
    stand(&mut app, "front_gate", true);
    press(&mut app);
    assert!(!shut(&mut app, "front_gate"));
    assert!(walk(&mut app, court, false, 4.0), "gate: {}", feet(&app));
    // Down the coal chute: crouched onto its middle, then the drop.
    let (chute, cellar) = ends("coal_chute");
    place(&mut app, chute, cellar);
    assert!(
        walk(&mut app, Vec3::new(6.5, 0.0, 9.0), true, 4.0),
        "chute: {}",
        feet(&app)
    );
    run(&mut app, 90);
    assert!(
        (feet(&app).y - cellar.y).abs() < 0.1,
        "cellar: {}",
        feet(&app)
    );
    // Up the cellar stair into the hall, the study key from the
    // steward's desk, up the main stair to the gallery.
    let (stair_foot, hall) = ends("cellar_stair");
    place(&mut app, stair_foot, hall);
    assert!(
        walk(&mut app, hall, false, 6.0),
        "cellar stair: {}",
        feet(&app)
    );
    take(&mut app, Vec3::new(9.0, 0.0, -3.3), "study_key");
    let key = rr_core::inventory::KeyId("study_key".to_string());
    let inventory = &app.world().resource::<crate::interact::PlayerInventory>().0;
    assert!(inventory.has_key(&key), "{inventory:?}");
    let (main_foot, gallery) = ends("main_stair");
    place(&mut app, main_foot, gallery);
    assert!(
        walk(&mut app, gallery, false, 8.0),
        "main stair: {}",
        feet(&app)
    );
    // The study door opens with the key; the box.
    place(
        &mut app,
        Vec3::new(2.0, gallery.y, -6.0),
        Vec3::new(5.0, 5.0, -6.0),
    );
    let study = Vec3::new(5.0, gallery.y, -6.0);
    assert!(
        walk(&mut app, study, false, 4.0),
        "study door: {}",
        feet(&app)
    );
    take(
        &mut app,
        Vec3::new(7.0, gallery.y, -4.6),
        "silver_reliquary",
    );
    let mission = &app.world().resource::<crate::interact::Mission>().0;
    assert!(
        mission
            .objectives
            .iter()
            .any(|o| o.id == "silver_reliquary" && o.done)
    );
    // Back to the gallery and down to the hall.
    assert!(walk(&mut app, Vec3::new(2.0, gallery.y, -6.0), false, 4.0));
    place(&mut app, gallery, main_foot);
    assert!(
        walk(&mut app, main_foot, false, 8.0),
        "down: {}",
        feet(&app)
    );
    // The front door, unbarred from inside, into the court.
    let (inside, outside) = ends("front_door");
    let words = link_door_words("front_door");
    stand(&mut app, "front_door", true);
    assert_eq!(label(&app).as_deref(), Some(words.open));
    press(&mut app);
    assert!(!shut(&mut app, "front_door"));
    place(&mut app, inside, outside);
    assert!(
        walk(&mut app, outside + Vec3::Z, false, 4.0),
        "front door: {}",
        feet(&app)
    );
    // Out of the gate, still open, and along the street to the cart.
    place(&mut app, court, street);
    assert!(
        walk(&mut app, street + Vec3::Z, false, 4.0),
        "out: {}",
        feet(&app)
    );
    place(
        &mut app,
        Vec3::new(-24.5, 0.0, 27.0),
        Vec3::new(-30.0, 1.5, 27.0),
    );
    run(&mut app, 30);
    assert_eq!(
        *app.world().resource::<crate::player::Phase>(),
        crate::player::Phase::Complete
    );
}

#[test]
fn gustav_comes_to_look_when_the_gate_groans_then_goes_back_to_his_round() {
    // The gate is the loudest way in: Gustav, a metre and a half inside,
    // hears it, comes to stand in it for about five seconds and goes back
    // to his posts. A thief who stepped back into the dark street raises
    // no alarm.
    let mut app = level(MissionId::Mansion);
    stand(&mut app, "front_gate", true);
    press(&mut app);
    place(
        &mut app,
        Vec3::new(-14.0, 0.0, 28.0),
        Vec3::new(0.0, 1.5, 22.0),
    );
    let gustav = |app: &mut App| {
        app.world_mut()
            .query::<(&crate::guards::GuardBrain, &crate::guards::GuardInfo)>()
            .iter(app.world())
            .find(|(_, i)| i.name == "Gustav")
            .map(|(b, _)| (crate::bridge::vec3(b.0.pos), b.0.state))
            .unwrap()
    };
    let routine = rr_core::ai::AwarenessState::Routine;
    assert_ne!(gustav(&mut app).1, routine, "he heard the gate");
    run(&mut app, 120);
    let (at, state) = gustav(&mut app);
    assert!(at.z > 21.2 && at.x.abs() < 1.5, "in the gate: {at}");
    assert_ne!(state, routine);
    run(&mut app, 360);
    let (at, state) = gustav(&mut app);
    assert_eq!(state, routine, "back on his round at {at}");
    assert!(at.z < 21.0, "{at}");
    let mission = &app.world().resource::<crate::interact::Mission>().0;
    assert_eq!(mission.alarms_raised, 0);
}

/// Gustav's feet, state and brain.
fn gustav(app: &mut App) -> (Vec3, rr_core::ai::Guard) {
    app.world_mut()
        .query::<(
            &crate::guards::GuardBrain,
            &crate::guards::GuardInfo,
            &Transform,
        )>()
        .iter(app.world())
        .find(|(_, i, _)| i.name == "Gustav")
        .map(|(b, _, t)| (t.translation, b.0.clone()))
        .unwrap()
}

/// How far Gustav stands from the nearer of his two posts, on the ground.
fn off_post(app: &mut App) -> f32 {
    let (at, brain) = gustav(app);
    brain
        .patrol
        .iter()
        .map(|p| crate::bridge::vec3(*p).xz().distance(at.xz()))
        .fold(f32::INFINITY, f32::min)
}

/// Runs `frames` updates and keeps the farthest Gustav has been from his
/// posts in `far`.
fn watch(app: &mut App, frames: usize, far: &mut f32) {
    for _ in 0..frames {
        app.update();
        *far = far.max(off_post(app));
    }
}

/// Creeps the thief towards `to` with the crouch key held all the way, for
/// at most `seconds`. True once his feet are within 0.3 m of it across.
fn creep(app: &mut App, to: Vec3, seconds: f32, far: &mut f32) -> bool {
    for _ in 0..(seconds * 60.0) as usize {
        let feet = feet(app);
        if feet.xz().distance(to.xz()) < 0.3 {
            app.world_mut()
                .resource_mut::<VirtualInput>()
                .set(Action::Forward, false);
            return true;
        }
        let d = to - feet;
        app.world_mut().resource_mut::<PlayerState>().yaw = (-d.x).atan2(-d.z);
        let mut keys = app.world_mut().resource_mut::<VirtualInput>();
        keys.set(Action::Forward, true);
        keys.set(Action::Crouch, true);
        watch(app, 1, far);
    }
    false
}

/// The velocity of an arrow loosed at `from` at the lowest speed the bow
/// looses (the least draw that does not just drop it) and aimed high, so
/// that it comes down at `to`: a lob over a wall.
fn lob(from: Vec3, to: Vec3) -> Vec3 {
    use crate::equipment::{DRAW_SPEED_GAIN, MIN_ARROW_SPEED};
    let speed = MIN_ARROW_SPEED + DRAW_SPEED_GAIN * rr_core::bow::MIN_RELEASE_POWER;
    let g = crate::arrows::GRAVITY;
    let across = (to - from).xz();
    let (reach, rise) = (across.length(), to.y - from.y);
    let v2 = speed * speed;
    let root = (v2 * v2 - g * (g * reach * reach + 2.0 * rise * v2)).sqrt();
    let angle = ((v2 + root) / (g * reach)).atan();
    let flat = across.normalize() * speed * angle.cos();
    Vec3::new(flat.x, speed * angle.sin(), flat.y)
}

#[test]
fn a_blunt_arrow_into_the_court_draws_gustav_off_and_the_thief_slips_past() {
    // Q74, BUG-009: Gustav's Gate through the real gate, past Gustav, with no
    // alarm. The thief waits crouched in the street behind the wall east of
    // the gate, where Gustav cannot see him, and lobs a blunt arrow high
    // over the wall at the least draw the bow looses, into the west of the
    // court, 9 to 11 m from his posts: before the fix Gustav only turned to
    // it there. He walks over to look, at most
    // 8 m from his posts, and the thief creeps through the gate behind him
    // and down the coal chute. Gustav goes back to his posts. Tried once
    // from each post.
    let lure = Vec3::new(-8.0, 0.0, 15.0);
    let hide = Vec3::new(6.0, 0.0, 25.0);
    let (street, court) = ends("front_gate");
    for west in [true, false] {
        let mut app = level(MissionId::Mansion);
        stand(&mut app, "front_gate", true);
        press(&mut app);
        // He comes to the groaning gate and goes back to his posts.
        place(
            &mut app,
            Vec3::new(-14.0, 0.0, 28.0),
            Vec3::new(0.0, 1.5, 22.0),
        );
        run(&mut app, 900);
        place(&mut app, hide, lure);
        app.world_mut()
            .resource_mut::<VirtualInput>()
            .set(Action::Crouch, true);
        run(&mut app, 30);
        let mut far = 0.0_f32;
        let mut frames = 0;
        let at_post = |app: &mut App| {
            let (_, b) = gustav(app);
            b.state == rr_core::ai::AwarenessState::Routine
                && b.wait_timer > 0.0
                && (b.patrol_index == 0) == west
        };
        while !at_post(&mut app) {
            assert!(frames < 600, "he never stood at the post (west: {west})");
            watch(&mut app, 1, &mut far);
            frames += 1;
        }
        let state = *app.world().resource::<PlayerState>();
        let eye = state.position() + Vec3::Y * state.eye_height;
        app.world_mut().spawn((
            crate::arrows::Arrow {
                vel: lob(eye, lure),
                kind: rr_core::inventory::ArrowKind::Blunt,
                stuck: false,
                age: 0.0,
            },
            Transform::from_translation(eye),
        ));
        let mut waited = 0;
        while gustav(&mut app).0.xz().distance(court.xz()) < 5.0 {
            let (at, b) = gustav(&mut app);
            assert!(
                waited < 720,
                "Gustav never left the gate (west: {west}): {at} {:?}",
                b.state
            );
            watch(&mut app, 1, &mut far);
            waited += 1;
        }
        for leg in [
            street,
            court,
            Vec3::new(4.0, 0.0, 16.0),
            Vec3::new(6.5, 0.0, 10.0),
            Vec3::new(6.5, 0.0, 9.0),
        ] {
            assert!(
                creep(&mut app, leg, 12.0, &mut far),
                "{leg} (west: {west}): {}",
                feet(&app)
            );
        }
        watch(&mut app, 90, &mut far);
        let (_, cellar) = ends("coal_chute");
        assert!(
            (feet(&app).y - cellar.y).abs() < 0.1,
            "down the chute: {}",
            feet(&app)
        );
        watch(&mut app, 600, &mut far);
        let mission = &app.world().resource::<crate::interact::Mission>().0;
        assert_eq!(mission.alarms_raised, 0, "west: {west}");
        let (at, b) = gustav(&mut app);
        assert_eq!(b.state, rr_core::ai::AwarenessState::Routine, "{at}");
        assert!(
            off_post(&mut app) <= rr_core::ai::ARRIVE_RADIUS,
            "back at a post: {at}"
        );
        assert!(
            far > 6.0 && far <= rr_core::ai::LURE_LEASH + 0.2,
            "farthest from his posts: {far} (west: {west})"
        );
    }
}

#[test]
fn guards_may_walk_through_an_opened_link_door_until_a_load_shuts_it() {
    // As through a door opened with a key: the walk grids follow the
    // colliders, so an opened link door is a doorway for the guards, and a
    // load that shuts it again closes it to them too.
    let mut app = level(MissionId::Mansion);
    command(&mut app, GameCommand::QuickSave);
    run(&mut app, 1);
    let (_, d) = door(&mut app, "kitchen_door");
    let doorway = d.blocker.center().with_y(0.0);
    let walkable = |app: &App| {
        app.world()
            .resource::<crate::guards::Nav>()
            .ground()
            .walkable_at(doorway)
    };
    assert!(!walkable(&app), "shut");
    stand(&mut app, "kitchen_door", true);
    press(&mut app);
    run(&mut app, 2);
    assert!(walkable(&app), "open");
    command(&mut app, GameCommand::QuickLoad);
    run(&mut app, 3);
    assert!(shut(&mut app, "kitchen_door"));
    assert!(!walkable(&app), "shut again by the load");
}

#[test]
fn only_a_door_with_the_access_link_opens_by_its_link() {
    // The same piece and link, once as a link door and once as a door with
    // a key: the key door never opens by the use key alone.
    let (_, kitchen) = {
        let mut app = level(MissionId::Mansion);
        door(&mut app, "kitchen_door")
    };
    let from = crate::bridge::vec3(kitchen.link.from);
    assert!(may_open(&kitchen.piece, &kitchen.link, from));
    let mut locked = kitchen.piece;
    locked.kind = PieceKind::Door(DoorAccess::Key("study_key"));
    assert!(!may_open(&locked, &kitchen.link, from));
}
