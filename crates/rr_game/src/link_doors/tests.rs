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

/// One frame of a run past Gustav, after the update.
#[derive(Debug, Clone, Copy)]
struct Sample {
    /// Gustav's feet.
    gustav: Vec3,
    /// What Gustav does.
    state: rr_core::ai::AwarenessState,
    /// Gustav stands looking: at a post, or around at a spot.
    waiting: bool,
    /// An arrow still flies.
    arrow: bool,
    /// The thief's feet.
    thief: Vec3,
}

/// What a run past Gustav saw: the farthest he has been from his posts and
/// every frame.
#[derive(Debug, Default)]
struct Track {
    far: f32,
    frames: Vec<Sample>,
}

/// Runs `frames` updates and keeps each frame in `track`.
fn watch(app: &mut App, frames: usize, track: &mut Track) {
    for _ in 0..frames {
        app.update();
        track.far = track.far.max(off_post(app));
        let (at, brain) = gustav(app);
        let arrow = app
            .world_mut()
            .query::<&crate::arrows::Arrow>()
            .iter(app.world())
            .next()
            .is_some();
        track.frames.push(Sample {
            gustav: at,
            state: brain.state,
            waiting: brain.wait_timer > 0.0,
            arrow,
            thief: feet(app),
        });
    }
}

/// Creeps the thief towards `to` with the crouch key held all the way, for
/// at most `seconds`. True once his feet are within 0.3 m of it across.
fn creep(app: &mut App, to: Vec3, seconds: f32, track: &mut Track) -> bool {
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
        watch(app, 1, track);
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
    // from each post. The step times of the mission design (route 3) are
    // checked in windows, counted from the moment the arrow leaves the bow.
    let lure = Vec3::new(-8.0, 0.0, 15.0);
    let hide = Vec3::new(6.0, 0.0, 25.0);
    let chute = Vec3::new(6.5, 0.0, 9.0);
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
        let mut track = Track::default();
        let mut frames = 0;
        let at_post = |app: &mut App| {
            let (_, b) = gustav(app);
            b.state == rr_core::ai::AwarenessState::Routine
                && b.wait_timer > 0.0
                && (b.patrol_index == 0) == west
        };
        while !at_post(&mut app) {
            assert!(frames < 600, "he never stood at the post (west: {west})");
            watch(&mut app, 1, &mut track);
            frames += 1;
        }
        let (_, brain) = gustav(&mut app);
        let posts: Vec<Vec3> = brain
            .patrol
            .iter()
            .map(|p| crate::bridge::vec3(*p))
            .collect();
        let state = *app.world().resource::<PlayerState>();
        let eye = state.position() + Vec3::Y * state.eye_height;
        app.world_mut().spawn((
            crate::arrows::Arrow {
                vel: lob(eye, lure),
                kind: rr_core::inventory::ArrowKind::Blunt,
                stuck: false,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(eye),
        ));
        let shot = track.frames.len();
        let mut waited = 0;
        while gustav(&mut app).0.xz().distance(court.xz()) < 5.0 {
            let (at, b) = gustav(&mut app);
            assert!(
                waited < 720,
                "Gustav never left the gate (west: {west}): {at} {:?}",
                b.state
            );
            watch(&mut app, 1, &mut track);
            waited += 1;
        }
        for leg in [
            street,
            court,
            Vec3::new(4.0, 0.0, 16.0),
            Vec3::new(6.5, 0.0, 10.0),
            chute,
        ] {
            assert!(
                creep(&mut app, leg, 12.0, &mut track),
                "{leg} (west: {west}): {}",
                feet(&app)
            );
        }
        watch(&mut app, 90, &mut track);
        let (_, cellar) = ends("coal_chute");
        assert!(
            (feet(&app).y - cellar.y).abs() < 0.1,
            "down the chute: {}",
            feet(&app)
        );
        watch(&mut app, 600, &mut track);
        let mission = &app.world().resource::<crate::interact::Mission>().0;
        assert_eq!(mission.alarms_raised, 0, "west: {west}");
        let (at, b) = gustav(&mut app);
        assert_eq!(b.state, rr_core::ai::AwarenessState::Routine, "{at}");
        assert!(
            off_post(&mut app) <= rr_core::ai::ARRIVE_RADIUS,
            "back at a post: {at}"
        );
        assert!(
            track.far > 6.0 && track.far <= rr_core::ai::LURE_LEASH + 0.2,
            "farthest from his posts: {} (west: {west})",
            track.far
        );
        let steps = route_three_steps(&track.frames[shot..], &posts, court, chute);
        check_route_three(&steps, west);
    }
}

/// The step times of route 3 (mission design), in seconds from the shot,
/// read from the frames after it.
#[derive(Debug)]
struct RouteThree {
    /// The arrow lands.
    lands: f32,
    /// Gustav sets off to look.
    sets_off: f32,
    /// He is 5 m from the gate.
    five_metres: f32,
    /// He looks around at his spot, from and to.
    looks: (f32, f32),
    /// Where he looks around.
    spot: Vec3,
    /// His pace from the gate to the spot, in m/s.
    pace: f32,
    /// The thief passes the gate into the court.
    thief_in: f32,
    /// The thief reaches the coal chute.
    thief_at_chute: f32,
    /// Gustav is back on his round.
    back: f32,
}

/// Checks the step times of route 3 in windows around the times measured
/// from either post (west, east): the arrow lands after 3.93 s and he sets
/// off at once, at 1.19 m/s, to (-6.8, 0, 15.8); he is 5 m from the gate
/// after 7.97 s or 7.27 s and looks around for 4 s from 11.32 s or 10.58 s;
/// the thief passes the gate after 12.55 s or 11.85 s, while he looks
/// around, and reaches the coal chute after 21.0 s or 20.3 s, before he is
/// back on his round after 22.2 s or 20.48 s.
fn check_route_three(s: &RouteThree, west: bool) {
    let within = |what: &str, value: f32, low: f32, high: f32| {
        assert!(
            (low..=high).contains(&value),
            "{what}: {value} not in {low}..{high} (west: {west}): {s:?}"
        );
    };
    within("lands", s.lands, 3.6, 4.2);
    within("sets off after landing", s.sets_off - s.lands, 0.0, 0.1);
    within("pace", s.pace, 1.1, 1.3);
    within(
        "spot off (-6.8, 15.8)",
        s.spot.xz().distance(Vec2::new(-6.8, 15.8)),
        0.0,
        0.3,
    );
    within("5 m from the gate", s.five_metres, 7.0, 8.3);
    within("looks from", s.looks.0, 10.3, 11.6);
    within("looks for", s.looks.1 - s.looks.0, 3.9, 4.1);
    within("thief through the gate", s.thief_in, 11.5, 13.0);
    within("thief at the chute", s.thief_at_chute, 20.0, 21.5);
    within("back on his round", s.back, 20.2, 22.6);
    assert!(
        s.looks.0 < s.thief_in && s.thief_in < s.looks.1,
        "the thief passes while he looks around: {s:?}"
    );
    assert!(
        s.thief_at_chute < s.back,
        "the thief is at the chute before he is back: {s:?}"
    );
}

/// Reads [`RouteThree`] from `frames`, the first frame 1/60 s after the
/// shot. Gustav's round runs between `posts`.
fn route_three_steps(frames: &[Sample], posts: &[Vec3], gate: Vec3, chute: Vec3) -> RouteThree {
    use rr_core::ai::AwarenessState::{Investigating, Routine};
    let time = |i: usize| (i + 1) as f32 / 60.0;
    let first = |from: usize, test: &dyn Fn(&Sample) -> bool| {
        from + frames[from..]
            .iter()
            .position(test)
            .expect("never happened")
    };
    let lands = first(0, &|s| !s.arrow);
    let sets_off = first(0, &|s| s.state == Investigating);
    let five = first(0, &|s| s.gustav.xz().distance(gate.xz()) >= 5.0);
    let look = first(sets_off, &|s| s.state == Investigating && s.waiting);
    let looked = first(look, &|s| s.state != Investigating);
    let thief_in = first(0, &|s| s.thief.z < gate.z);
    let at_chute = first(0, &|s| s.thief.xz().distance(chute.xz()) < 0.3);
    let round = |p: Vec3| {
        let (a, b) = (posts[0].xz(), posts[1].xz());
        let t = ((p.xz() - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.xz().distance(a + (b - a) * t)
    };
    let back = first(looked, &|s| {
        s.state == Routine && round(s.gustav) <= rr_core::ai::ARRIVE_RADIUS
    });
    let walked: f32 = frames[sets_off..look]
        .windows(2)
        .map(|w| w[0].gustav.xz().distance(w[1].gustav.xz()))
        .sum();
    RouteThree {
        lands: time(lands),
        sets_off: time(sets_off),
        five_metres: time(five),
        looks: (time(look), time(looked)),
        spot: frames[look].gustav,
        pace: walked / (time(look) - time(sets_off)),
        thief_in: time(thief_in),
        thief_at_chute: time(at_chute),
        back: time(back),
    }
}

#[test]
fn a_blunt_arrow_on_the_court_wall_above_his_head_draws_gustav_off() {
    // The floor of a lure is the floor under the impact: an arrow that
    // strikes the court face of the south wall 2.8 m up lies on Gustav's
    // floor and sends him to look, though it is more than 2 m above his
    // feet. It strikes 9.4 m from his eyes, beyond the reach at which the
    // noise alone sends a guard. Before the fix he only turned to it.
    let mut app = level(MissionId::Mansion);
    place(
        &mut app,
        Vec3::new(20.0, 0.0, 28.0),
        Vec3::new(20.0, 1.5, 30.0),
    );
    let mut track = Track::default();
    let mut frames = 0;
    loop {
        let (_, b) = gustav(&mut app);
        if b.state == rr_core::ai::AwarenessState::Routine
            && b.wait_timer > 0.0
            && b.patrol_index == 0
        {
            break;
        }
        assert!(frames < 900, "he never stood at his west post");
        watch(&mut app, 1, &mut track);
        frames += 1;
    }
    let from = Vec3::new(-10.0, 2.8, 19.0);
    app.world_mut().spawn((
        crate::arrows::Arrow {
            vel: Vec3::new(0.0, 0.0, 30.0),
            kind: rr_core::inventory::ArrowKind::Blunt,
            stuck: false,
            age: 0.0,
            power: crate::arrows::FULL_DRAW,
        },
        Transform::from_translation(from),
    ));
    let (mut heard, mut investigated) = (false, false);
    for _ in 0..600 {
        watch(&mut app, 1, &mut track);
        let state = gustav(&mut app).1.state;
        heard |= state != rr_core::ai::AwarenessState::Routine;
        investigated |= state == rr_core::ai::AwarenessState::Investigating;
    }
    assert!(heard, "he heard it");
    assert!(investigated, "he only turned to it");
    assert!(track.far > 5.0, "farthest from his posts: {}", track.far);
}

/// Sticks an arrow of `kind` at `at`, as one that landed there.
fn stick(app: &mut App, kind: rr_core::inventory::ArrowKind, at: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            crate::arrows::Arrow {
                vel: Vec3::NEG_Z,
                kind,
                stuck: true,
                age: 0.0,
                power: crate::arrows::FULL_DRAW,
            },
            Transform::from_translation(at),
        ))
        .id()
}

/// Sticks an arrow of `kind` at `at`, pointing `dir`, as one that flew
/// that way and stuck there.
fn stick_into(app: &mut App, kind: rr_core::inventory::ArrowKind, at: Vec3, dir: Vec3) -> Entity {
    let e = stick(app, kind, at);
    app.world_mut().get_mut::<Transform>(e).unwrap().rotation = crate::arrows::arrow_rotation(dir);
    e
}

#[test]
fn arrows_stuck_in_a_link_door_go_with_its_leaves() {
    // Final review, #4, and D10 of plan v0.10.0: an opened link door hides
    // its leaves, so the arrows stuck in them leave them and lie below, on
    // the side they came from, a burning one with its light. An arrow stuck
    // 4 cm off the leaf's box drops with it; one stuck 2.5 m higher up
    // stays. A barred door that does not open keeps its arrows.
    use rr_core::inventory::ArrowKind;
    let mut app = level(MissionId::Mansion);
    let (_, d) = door(&mut app, "kitchen_door");
    let size = d.blocker.max - d.blocker.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let face = d.blocker.center() + thin * (thin.dot(size) * 0.5 + 0.04);
    let fire = stick_into(&mut app, ArrowKind::Fire, d.blocker.center(), -thin);
    let broadhead = stick_into(&mut app, ArrowKind::Broadhead, face, -thin);
    let beside = stick_into(&mut app, ArrowKind::Broadhead, face + Vec3::Y * 2.5, -thin);
    let (_, barred) = door(&mut app, "front_door");
    let kept = stick(&mut app, ArrowKind::Broadhead, barred.blocker.center());
    run(&mut app, 2);
    let burning = |app: &App| {
        app.world()
            .resource::<crate::stealth::BurningArrows>()
            .0
            .len()
    };
    assert_eq!(burning(&app), 1, "the fire arrow burns");
    stand(&mut app, "front_door", false);
    press(&mut app);
    assert!(shut(&mut app, "front_door"));
    stand(&mut app, "kitchen_door", true);
    press(&mut app);
    assert!(!shut(&mut app, "kitchen_door"));
    run(&mut app, 2);
    let at = |app: &App, e: Entity| *app.world().get::<Transform>(e).unwrap();
    let world = app.world().resource::<crate::level::StaticWorld>().clone();
    let half = thin.dot(size) * 0.5;
    for (e, what) in [
        (fire, "the fire arrow in the leaf"),
        (broadhead, "the broadhead on the leaf's face"),
    ] {
        let t = at(&app, e);
        let out = (t.translation - d.blocker.center()).dot(thin);
        assert!(
            out > half + 0.09 && out < half + 0.2,
            "{what} lies on its side: {out}"
        );
        let floor = crate::level::stuff::rest_below(
            &world.collision.boxes,
            &world.stuff,
            t.translation + Vec3::Y * 0.01,
        );
        assert_eq!(Some(t.translation), floor, "{what} lies on the floor below");
        assert!(t.translation.y < d.blocker.min.y + 0.3, "{what}: {t:?}");
        assert!(
            (t.rotation * Vec3::NEG_Z).y.abs() < 1e-5,
            "{what} lies flat"
        );
    }
    assert_eq!(
        at(&app, beside).translation,
        face + Vec3::Y * 2.5,
        "the arrow above the door"
    );
    assert_eq!(
        at(&app, kept).translation,
        barred.blocker.center(),
        "the arrow in the barred door"
    );
    assert_eq!(burning(&app), 1, "the fire arrow burns on where it lies");
}

#[test]
fn a_guard_with_arrows_beside_an_opening_link_door_keeps_them() {
    // An arrow in a guard who stands in front of the kitchen door, its origin
    // on the leaf's face, stays in him when the door opens.
    use crate::arrows::stay::{GuardFrames, HeldBy, TIP_REACH, in_leaf};
    /// The places of the arrow seen right after `use_link_doors`.
    #[derive(Resource, Default)]
    struct Seen(Vec<Vec3>);
    use crate::guards::GuardBrain;
    use bevy::ecs::system::RunSystemOnce;
    use rr_core::inventory::ArrowKind;
    let mut app = level(MissionId::Mansion);
    let (_, d) = door(&mut app, "kitchen_door");
    let size = d.blocker.max - d.blocker.min;
    let thin = if size.x < size.z { Vec3::X } else { Vec3::Z };
    let face = d.blocker.center() + thin * (thin.dot(size) * 0.5);
    let g = app
        .world_mut()
        .query_filtered::<Entity, With<GuardBrain>>()
        .iter(app.world())
        .next()
        .unwrap();
    let feet = face.with_y(d.blocker.min.y) + thin * TIP_REACH;
    app.world_mut().get_mut::<Transform>(g).unwrap().translation = feet;
    run(&mut app, 1);
    let pose = app
        .world_mut()
        .run_system_once(move |f: GuardFrames| f.pose(g))
        .unwrap()
        .unwrap();
    let chest = pose.body * pose.bend(crate::guards::model::body::Segment::Chest);
    let to_rest = chest.inverse();
    let origin = feet + Vec3::Y * 1.2 - thin * TIP_REACH;
    let held = HeldBy {
        guard: g,
        place: to_rest.transform_point3(origin),
        dir: to_rest.transform_vector3(-thin).normalize(),
    };
    let arrow = stick_into(&mut app, ArrowKind::Broadhead, origin, -thin);
    app.world_mut().entity_mut(arrow).insert(held);
    run(&mut app, 1);
    let t = *app.world().get::<Transform>(arrow).unwrap();
    assert!(
        in_leaf(&d.blocker, t.translation),
        "it sits in the leaf's reach: {t:?}"
    );
    // Where the arrow is right after the door has opened, in the same
    // frame, before it is put back on him (review of B3b, #3).
    app.init_resource::<Seen>().add_systems(
        Update,
        (move |q: Query<&Transform>, mut seen: ResMut<Seen>| {
            seen.0.extend(q.get(arrow).ok().map(|t| t.translation));
        })
        .after(use_link_doors),
    );
    stand(&mut app, "kitchen_door", true);
    press(&mut app);
    assert!(!shut(&mut app, "kitchen_door"));
    run(&mut app, 2);
    assert_eq!(
        app.world().get::<HeldBy>(arrow).map(|h| h.guard),
        Some(g),
        "it stays in him"
    );
    let seen = &app.world().resource::<Seen>().0;
    assert!(seen.len() >= 3, "{seen:?}");
    for p in seen {
        assert!(
            p.distance(t.translation) < 0.1,
            "never laid down: {p} {t:?}"
        );
    }
}

#[test]
fn an_arrow_counts_as_stuck_in_the_leaves_within_5_cm_of_the_shut_box() {
    use rr_core::inventory::ArrowKind;
    let blocker = Aabb {
        min: Vec3::new(0.0, 0.0, 0.0),
        max: Vec3::new(1.0, 2.0, 0.1),
    };
    let arrow = |stuck: bool| crate::arrows::Arrow {
        vel: Vec3::NEG_Z,
        kind: ArrowKind::Broadhead,
        stuck,
        age: 0.0,
        power: crate::arrows::FULL_DRAW,
    };
    assert!(stuck_in(&blocker, &arrow(true), Vec3::new(0.5, 1.0, 0.05)));
    assert!(stuck_in(&blocker, &arrow(true), Vec3::new(0.5, 1.0, 0.14)));
    assert!(stuck_in(
        &blocker,
        &arrow(true),
        Vec3::new(-0.04, 2.04, -0.04)
    ));
    assert!(!stuck_in(&blocker, &arrow(true), Vec3::new(0.5, 1.0, 0.16)));
    assert!(!stuck_in(
        &blocker,
        &arrow(true),
        Vec3::new(1.06, 1.0, 0.05)
    ));
    assert!(!stuck_in(
        &blocker,
        &arrow(false),
        Vec3::new(0.5, 1.0, 0.05)
    ));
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
