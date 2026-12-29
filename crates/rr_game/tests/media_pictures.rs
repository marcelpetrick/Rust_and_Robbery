// SPDX-License-Identifier: GPL-3.0-or-later
//! WISH-082: the gameplay pictures of the README show what they promise.
//!
//! Each row of the picture list (`docs/media/scripts/pictures.txt`) is
//! played headless with its input script and its game options, exactly as
//! `scripts/play_pictures.sh` plays it offscreen, and the world is read on
//! every frame. The event of the scene (a guard who has seen the thief, a
//! guard knocked out and lying down, a bow drawn at a guard, a candle put
//! out, ...) must hold on the picture frame, and its subject must be in the
//! camera's view: in front, inside the frame and not behind a wall. The
//! report line of the picture frame, as `--script` prints it, must show
//! every text of the row. Each row has its own test, which prints the frames
//! around the picture frame in which the event holds, so a new frame can be
//! picked inside them.

use bevy::prelude::*;
use rr_core::ai::{AwarenessState, LETHAL_POINTS, MAIL_SLASH_POINTS};
use rr_core::block::BLOCK_COST;
use rr_core::light::{Aabb, AabbOccluders, Occlusion};
use rr_game::arrows::Arrow;
use rr_game::bridge::{v3, vec3};
use rr_game::equipment::Hands;
use rr_game::flinch::Flinch;
use rr_game::guards::model::rig::GuardLantern;
use rr_game::guards::{GuardBody, GuardBrain, GuardInfo, GuardWalk};
use rr_game::hud::{Notice, Subtitles};
use rr_game::level::blueprint::LightKind;
use rr_game::level::{GameLight, moon_direction};
use rr_game::mission_level::SelectedMission;
use rr_game::player::motor::Stance;
use rr_game::player::{PlayerCamera, PlayerState};
use rr_game::stealth::{Occluders, PlayerExposure};
use rr_game::viewmodel::blow::{HIT_STOP, Stroke};
use rr_game::vitals::{PlayerBlock, PlayerHealth};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The camera's vertical field of view (`bootstrap::spawn_camera`).
const FOV_Y_DEGREES: f32 = 72.0;
/// The width of the rendered picture over its height (1600 × 900).
const ASPECT: f32 = 16.0 / 9.0;
/// Part of the frame a subject must be inside, so it is not cut at an edge.
const INSIDE: f32 = 0.9;
/// Frames after the picture frame that are searched for the window.
const AFTER: u32 = 30;
/// Slump of a body that lies on the ground (`0` standing, `1` lying).
const LYING: f32 = 0.99;
/// Height above a guard's feet of the point that stands for his soles.
const SOLES: f32 = 0.05;
/// Height above a guard's feet of the top of his head.
const HEAD: f32 = 1.8;
/// How far along the line to the moon walls are searched. Beyond 25 m that
/// line is more than 10 m up, above every roof; only the walls around the
/// level bounds stand there, and they are collision boxes without a mesh
/// (`mission_level::convert`, `boundary`), so they hide nothing in a picture.
const MOON_REACH: f32 = 25.0;
/// Cosine of the angle between a guard's facing and the thief at or below
/// which his back is turned to the thief (about 135°).
const BACK_TURNED: f32 = -0.7;
/// Least gap across the picture, in half widths, between a fire and the
/// guard who walks beside it, so he does not hide it.
const BESIDE: f32 = 0.25;
/// Least gap across the picture, in half widths, between a servant and the
/// fire behind her, so she does not hide it.
const CLEAR_OF_HER: f32 = 0.1;
/// Most gap across the picture, in half widths, between a servant and the
/// fire behind her.
const BEHIND: f32 = 0.3;
/// The torches beside the mansion gate (light ids of the level data).
const MANSION_GATE_TORCHES: [u32; 2] = [1, 2];
/// The torch beside the mansion's front door.
const MANSION_DOOR_TORCH: u32 = 3;
/// The torches of the mansion hall: below the gallery and on it.
const MANSION_HALL_TORCHES: [u32; 2] = [6, 13];
/// The torch at Ewald's hut on the warehouse quay.
const WAREHOUSE_SHED_TORCH: u32 = 2;
/// Slump below which a guard stands upright (`0` standing, `1` lying).
const UPRIGHT: f32 = 0.01;
/// Nearest and farthest a guard stands from the eye in the duel picture,
/// in metres: near enough for the blade, far enough for his face.
const DUEL_NEAR: f32 = 1.3;
const DUEL_FAR: f32 = 1.8;

/// The folder of the picture list and the input scripts.
fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/media/scripts")
}

/// The scenes of WISH-082, in the order of the list; each has a test below.
const SCENES: [&str; 12] = [
    "play-shadow",
    "play-spotted",
    "play-knockout",
    "play-bow",
    "play-candle",
    "play-kitchen",
    "play-mansion",
    "play-hall",
    "play-brazier",
    "play-quay",
    "play-gate",
    "play-duel",
];

/// One row of the picture list.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    frame: u32,
    /// The texts the report line of the picture frame shows, each a field.
    shows: Vec<String>,
    options: Vec<String>,
}

/// The rows of a picture list: `name | frame | shows | options`, where
/// `shows` holds one or more texts separated by `;`.
fn rows(text: &str) -> Vec<Row> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 4, "four cells in {line:?}");
            Row {
                name: cells[0].to_string(),
                frame: cells[1].parse().expect("a whole frame number"),
                shows: cells[2].split(';').map(|t| t.trim().to_string()).collect(),
                options: cells[3].split_whitespace().map(str::to_string).collect(),
            }
        })
        .collect()
}

/// True when `text` is one whole field of a report line (the fields are
/// separated by " | "), as `scripts/play_pictures.sh` checks it.
fn shows_field(line: &str, text: &str) -> bool {
    format!(" | {line} | ").contains(&format!(" | {text} | "))
}

/// Where `point` is in the picture, as fractions of the half width and
/// half height (-1 to 1 is inside), and how far it is from the eye; `None`
/// when it is behind the camera or a wall is in the way.
fn in_view(camera: &Transform, walls: &Occluders, point: Vec3) -> Option<(f32, f32, f32)> {
    let local = camera.rotation.inverse() * (point - camera.translation);
    if local.z > -0.05 {
        return None;
    }
    let depth = -local.z;
    let half_y = (FOV_Y_DEGREES.to_radians() / 2.0).tan();
    let x = local.x / depth / (half_y * ASPECT);
    let y = local.y / depth / half_y;
    let hidden = walls.0.blocked(v3(camera.translation), v3(point));
    (x.abs() <= INSIDE && y.abs() <= INSIDE && !hidden).then_some((x, y, local.length()))
}

/// A guard as the picture sees it.
#[derive(Debug, Clone)]
struct Seen {
    name: String,
    state: AwarenessState,
    /// He carries a lantern whose lamp burns.
    lantern: bool,
    slump: f32,
    feet: Vec3,
    distance: f32,
    /// Where his chest is across the picture: -1 the left edge, 1 the right.
    x: f32,
    /// His soles and the top of his head are both in the picture.
    whole: bool,
    /// Where the top of his head is up the picture (-1 the bottom edge, 1
    /// the top), when it is in the picture; his face is then in it too.
    head: Option<f32>,
    /// Wound points he has taken.
    points: u8,
    /// How far back a wound jolts him now (0 when he does not flinch).
    flinch: f32,
    /// The thief is inside his view cone.
    looking: bool,
    /// Cosine of the angle between where he faces and the thief: 1 facing
    /// the thief, -1 his back to the thief.
    facing: f32,
}

/// A light of the level in the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lamp {
    /// Its id in the level data.
    id: u32,
    kind: LightKind,
    lit: bool,
    /// Where it is across the picture: -1 the left edge, 1 the right.
    x: f32,
    distance: f32,
}

/// Everything a scene's check reads on one frame.
#[derive(Debug, Clone)]
struct Shot {
    mission: String,
    feet: Vec3,
    crouched: bool,
    light_gem: u8,
    notice: Option<String>,
    bark: Option<String>,
    guards: Vec<Seen>,
    bow_drawn: bool,
    arrows: usize,
    lights: Vec<Lamp>,
    /// The moon is in the picture, not behind a roof.
    moon: bool,
    /// The thief's health as a share of full health (1 when unhurt).
    health: f32,
    /// A sword cut stands still in its hit stop: `Some(true)` for a cut
    /// from the right, `Some(false)` for one from the left.
    cut: Option<bool>,
}

fn shot(world: &mut World) -> Shot {
    let camera = *world
        .query_filtered::<&Transform, With<PlayerCamera>>()
        .single(world)
        .expect("one player camera");
    let state = *world.resource::<PlayerState>();
    // The visible body of each guard: it turns over when he goes down, so
    // its chest is 1.2 m up while he stands and near the ground when he lies.
    let bodies: HashMap<Entity, (f32, Transform)> = world
        .query::<(&ChildOf, &GuardBody, &Transform)>()
        .iter(world)
        .map(|(parent, body, t)| (parent.parent(), (body.slump, *t)))
        .collect();
    // A lantern's lamp hangs below its guard in the entity tree: every
    // entity above a burning lamp carries it.
    let parents: HashMap<Entity, Entity> = world
        .query::<(Entity, &ChildOf)>()
        .iter(world)
        .map(|(e, parent)| (e, parent.parent()))
        .collect();
    let burning: Vec<Entity> = world
        .query_filtered::<(Entity, &PointLight), With<GuardLantern>>()
        .iter(world)
        .filter(|(_, light)| light.intensity > 0.0)
        .map(|(lamp, _)| lamp)
        .collect();
    let flinches: HashMap<Entity, f32> = world
        .query::<(Entity, &Flinch)>()
        .iter(world)
        .map(|(e, flinch)| (e, flinch.weight()))
        .collect();
    let mut carrying = HashSet::new();
    for lamp in burning {
        let mut e = lamp;
        while let Some(&up) = parents.get(&e) {
            carrying.insert(up);
            e = up;
        }
    }
    // Every guard with his soles, chest and head; the view is set below,
    // once the walls can be read.
    let all_guards: Vec<(Seen, [Vec3; 3])> = world
        .query::<(Entity, &GuardBrain, &GuardInfo, &Transform)>()
        .iter(world)
        .map(|(e, brain, info, t)| {
            let (slump, body) = *bodies.get(&e).expect("every guard has a visible body");
            let at = |h: f32| t.transform_point(body.transform_point(Vec3::Y * h));
            let to_thief = (camera.translation - vec3(brain.0.pos)).normalize_or_zero();
            let facing = vec3(brain.0.facing).normalize_or_zero().dot(to_thief);
            let cone = (brain.0.params.fov_deg.to_radians() / 2.0).cos();
            let seen = Seen {
                name: info.name.clone(),
                state: brain.0.state,
                lantern: carrying.contains(&e),
                slump,
                feet: t.translation,
                distance: 0.0,
                x: 0.0,
                whole: false,
                head: None,
                points: brain.0.points,
                flinch: flinches.get(&e).copied().unwrap_or(0.0),
                looking: facing >= cone,
                facing,
            };
            (seen, [at(SOLES), at(1.2), at(HEAD)])
        })
        .collect();
    let arrows = world.query::<&Arrow>().iter(world).count();
    let all_lights: Vec<(GameLight, Vec3)> = world
        .query::<(&GameLight, &Transform)>()
        .iter(world)
        .map(|(l, t)| (*l, t.translation))
        .collect();
    let walls = world.resource::<Occluders>();
    let guards = all_guards
        .into_iter()
        .filter_map(|(seen, [soles, chest, head])| {
            let head = in_view(&camera, walls, head).map(|(_, y, _)| y);
            let whole = in_view(&camera, walls, soles).is_some() && head.is_some();
            in_view(&camera, walls, chest).map(|(x, _, distance)| Seen {
                distance,
                x,
                whole,
                head,
                ..seen
            })
        })
        .collect();
    let lights = all_lights
        .into_iter()
        .filter_map(|(light, at)| {
            in_view(&camera, walls, at).map(|(x, _, distance)| Lamp {
                id: light.id,
                kind: light.kind,
                lit: light.lit,
                x,
                distance,
            })
        })
        .collect();
    let moon = in_view(
        &camera,
        walls,
        camera.translation - moon_direction() * MOON_REACH,
    )
    .is_some();
    let hands = world.resource::<Hands>();
    let cut = match hands.shown.blow.map(|b| b.stroke) {
        Some(Stroke::Slash { from_right }) if hands.shown.landed && hands.shown.held < HIT_STOP => {
            Some(from_right)
        }
        _ => None,
    };
    let health = &world.resource::<PlayerHealth>().0;
    Shot {
        mission: world.resource::<SelectedMission>().0.to_string(),
        feet: state.position(),
        crouched: state.stance() == Stance::Crouching,
        light_gem: world.resource::<PlayerExposure>().level,
        notice: world
            .get_resource::<Notice>()
            .filter(|n| n.left > 0.0)
            .map(|n| n.text.clone()),
        bark: world.resource::<Subtitles>().bark_text(),
        guards,
        bow_drawn: world.resource::<Hands>().bow.is_fully_drawn(),
        arrows,
        lights,
        moon,
        health: health.hp / health.max,
        cut,
    }
}

/// The burning light `id` of the level, if it is in the picture.
fn lit(shot: &Shot, id: u32) -> Option<&Lamp> {
    shot.lights.iter().find(|l| l.id == id && l.lit)
}

/// The event of each scene on one frame, given the frame before it; the
/// reason when it does not hold.
fn event(name: &str, now: &Shot, before: &Shot) -> Result<(), String> {
    let walking = |g: &Seen| {
        before
            .guards
            .iter()
            .any(|b| b.name == g.name && b.feet.distance(g.feet) > 0.005)
    };
    let ok = match name {
        // Crouched in the dark (light gem 0) and moving, a lantern ahead.
        "play-shadow" => {
            now.crouched
                && now.light_gem == 0
                && now.feet.distance(before.feet) > 0.005
                && now
                    .guards
                    .iter()
                    .any(|g| g.lantern && g.state == AwarenessState::Routine)
        }
        // A guard chases the thief and says so, close enough to see.
        "play-spotted" => now.guards.iter().any(|g| {
            matches!(g.state, AwarenessState::Alerted | AwarenessState::Pursuit)
                && g.distance < 6.0
                && now
                    .bark
                    .as_deref()
                    .is_some_and(|b| b.starts_with(&format!("{}:", g.name)))
        }),
        // Henrike knocked out and lying on the ground close by, and the line
        // that says so.
        "play-knockout" => now.guards.iter().any(|g| {
            g.name == "Henrike"
                && g.state == AwarenessState::Unconscious
                && g.slump >= LYING
                && g.distance < 3.0
                && now.notice.as_deref() == Some("Henrike has a lovely nap.")
        }),
        // The bow at full draw, no arrow loosed yet, and Gustav in view, who
        // has not noticed the thief.
        "play-bow" => {
            now.bow_drawn
                && now.arrows == 0
                && now
                    .guards
                    .iter()
                    .any(|g| g.name == "Gustav" && g.state == AwarenessState::Routine)
        }
        // A candle just put out, close by, and the line that says so.
        "play-candle" => {
            now.notice.as_deref() == Some("Psst. Out it goes.")
                && now
                    .lights
                    .iter()
                    .any(|l| l.kind == LightKind::Candle && !l.lit && l.distance < 3.0)
        }
        // The mansion kitchen: on its floor, Ottilie calm in view and the
        // hearth burning behind her.
        "play-kitchen" => {
            (3.5..=11.5).contains(&now.feet.x)
                && (0.5..=7.5).contains(&now.feet.z)
                && now.guards.iter().any(|g| {
                    g.name == "Ottilie"
                        && g.state == AwarenessState::Routine
                        && now.lights.iter().any(|l| {
                            l.kind == LightKind::Brazier
                                && l.lit
                                && l.distance > g.distance
                                && (CLEAR_OF_HER..=BEHIND).contains(&(l.x - g.x).abs())
                        })
                })
        }
        // The mansion court: the house with its lit front door on the left,
        // a calm guard with his lantern on the right who does not look at
        // the thief.
        "play-mansion" => {
            now.mission == "mansion"
                && lit(now, MANSION_DOOR_TORCH).is_some_and(|door| door.x < 0.0)
                && now.guards.iter().any(|g| {
                    g.x > 0.0 && g.lantern && g.state == AwarenessState::Routine && !g.looking
                })
        }
        // The hall: both torches below and on the gallery, and Bruno, calm,
        // walking away with his back to the thief, whole, 3 to 5 m off.
        "play-hall" => {
            now.mission == "mansion"
                && MANSION_HALL_TORCHES
                    .iter()
                    .all(|&id| lit(now, id).is_some())
                && now.guards.iter().any(|g| {
                    g.name == "Bruno"
                        && g.state == AwarenessState::Routine
                        && g.whole
                        && (3.0..=5.0).contains(&g.distance)
                        && g.facing <= BACK_TURNED
                        && walking(g)
                })
        }
        // The warehouse hall: the brazier burning, and a calm guard who walks
        // past it, whole, without hiding it or looking at the thief.
        "play-brazier" => {
            now.mission == "warehouse"
                && now.lights.iter().any(|l| {
                    l.kind == LightKind::Brazier
                        && l.lit
                        && now.guards.iter().any(|g| {
                            g.state == AwarenessState::Routine
                                && g.whole
                                && !g.looking
                                && (g.x - l.x).abs() >= BESIDE
                                && walking(g)
                        })
                })
        }
        // The quay: the moon, the torch at Ewald's hut and a calm guard who
        // stands upright and still, whole.
        "play-quay" => {
            now.mission == "warehouse"
                && now.moon
                && lit(now, WAREHOUSE_SHED_TORCH).is_some()
                && now.guards.iter().any(|g| {
                    g.state == AwarenessState::Routine
                        && g.whole
                        && g.slump < UPRIGHT
                        && !walking(g)
                })
        }
        // Gustav at the gate: whole, his lantern lit, calm and not looking at
        // the thief, between the two burning gate torches.
        "play-gate" => {
            let [a, b] = MANSION_GATE_TORCHES.map(|id| lit(now, id));
            now.mission == "mansion"
                && now.guards.iter().any(|g| {
                    g.name == "Gustav"
                        && g.whole
                        && g.lantern
                        && g.state == AwarenessState::Routine
                        && !g.looking
                        && a.zip(b)
                            .is_some_and(|(a, b)| a.x.min(b.x) < g.x && g.x < a.x.max(b.x))
                })
        }
        // A sword cut from the right stands still in its hit stop on Gustav,
        // who saw the thief coming: awake, wounded once (a slash on his
        // mail) and jolting back,
        // facing the thief 1.3 to 1.8 m off, his head in the picture, both
        // gate torches burning, and the thief unhurt.
        "play-duel" => {
            now.mission == "mansion"
                && now.health >= 1.0
                && now.cut == Some(true)
                && MANSION_GATE_TORCHES
                    .iter()
                    .all(|&id| lit(now, id).is_some())
                && now.guards.iter().any(|g| {
                    g.name == "Gustav"
                        && g.state.is_alert()
                        && g.points == MAIL_SLASH_POINTS
                        && g.flinch > 0.0
                        && g.head.is_some()
                        && g.looking
                        && (DUEL_NEAR..=DUEL_FAR).contains(&g.distance)
                })
        }
        other => return Err(format!("no check for the picture {other}")),
    };
    if ok { Ok(()) } else { Err(format!("{now:?}")) }
}

/// What a row's headless run gave.
struct Played {
    /// The frames (counted from 1, as the recorded pictures are) on which
    /// the event holds.
    frames: Vec<u32>,
    /// The check of the picture frame.
    at_picture: Result<(), String>,
    /// The report line of the picture frame, as `--script` prints it.
    report: String,
}

/// Plays a row headless up to `AFTER` frames past its picture frame.
/// The app of a row, before its first frame, and its save folder.
fn start(row: &Row) -> (App, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rr_media_{}_{}", row.name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let script = scenes().join(format!("{}.txt", row.name));
    let mut args: Vec<String> = vec![
        "--headless".into(),
        "--no-music".into(),
        "--save-dir".into(),
        dir.to_string_lossy().into_owned(),
        "--script".into(),
        script.to_string_lossy().into_owned(),
    ];
    args.extend(row.options.iter().cloned());
    let options = rr_game::cli::parse(args.iter().map(std::ffi::OsString::from))
        .expect("the row's options parse");
    (rr_game::bootstrap::build_app(options), dir)
}

fn play(row: &Row) -> Played {
    let (mut app, dir) = start(row);
    let mut frames = Vec::new();
    let mut at_picture = Err("the run ended before the picture frame".to_string());
    let mut report = String::new();
    app.update();
    let mut before = shot(app.world_mut());
    for frame in 2..=row.frame + AFTER {
        app.update();
        let now = shot(app.world_mut());
        let result = event(&row.name, &now, &before);
        if result.is_ok() {
            frames.push(frame);
        }
        if frame == row.frame {
            at_picture = result;
            let world = app.world();
            report = rr_game::script::report_line(&rr_game::script::report(world, frame));
        }
        before = now;
    }
    let _ = std::fs::remove_dir_all(dir);
    Played {
        frames,
        at_picture,
        report,
    }
}

/// The unbroken run of frames in `frames` that holds `frame`.
fn window(frames: &[u32], frame: u32) -> Option<(u32, u32)> {
    if !frames.contains(&frame) {
        return None;
    }
    let mut first = frame;
    while first > 1 && frames.contains(&(first - 1)) {
        first -= 1;
    }
    let mut last = frame;
    while frames.contains(&(last + 1)) {
        last += 1;
    }
    Some((first, last))
}

/// Plays the row `name` of the committed list and checks its picture frame.
fn check(name: &str) {
    let text = std::fs::read_to_string(scenes().join("pictures.txt")).expect("the picture list");
    let row = rows(&text)
        .into_iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no row {name} in the picture list"));
    // Before this frame a rendered run may still load textures and shadows.
    assert!(
        row.frame > rr_game::cli::SCREENSHOT_FRAME,
        "{name}: frame {} is not after frame {}, when the scene has settled",
        row.frame,
        rr_game::cli::SCREENSHOT_FRAME
    );
    let played = play(&row);
    println!("{name}: {}", played.report);
    let missing: Vec<&String> = row
        .shows
        .iter()
        .filter(|t| !shows_field(&played.report, t))
        .collect();
    assert!(
        missing.is_empty(),
        "{name}: the report of frame {} does not show {missing:?}: {}",
        row.frame,
        played.report
    );
    match (window(&played.frames, row.frame), played.at_picture) {
        (Some((first, last)), Ok(())) => println!(
            "{name}: frame {} is inside the window {first}..={last} (searched up to {})",
            row.frame,
            row.frame + AFTER
        ),
        (_, result) => panic!(
            "{name}: frame {} does not show the event: {}; it holds on {} frames: {:?}",
            row.frame,
            result.err().unwrap_or_default(),
            played.frames.len(),
            played.frames.iter().take(40).collect::<Vec<_>>()
        ),
    }
}

#[test]
fn the_list_holds_the_twelve_scenes_each_with_its_test() {
    let text = std::fs::read_to_string(scenes().join("pictures.txt")).expect("the picture list");
    let names: Vec<String> = rows(&text).into_iter().map(|r| r.name).collect();
    assert_eq!(names, SCENES);
}

#[test]
fn play_shadow_shows_its_scene() {
    check("play-shadow");
}

#[test]
fn play_spotted_shows_its_scene() {
    check("play-spotted");
}

#[test]
fn play_knockout_shows_its_scene() {
    check("play-knockout");
}

#[test]
fn play_bow_shows_its_scene() {
    check("play-bow");
}

#[test]
fn play_candle_shows_its_scene() {
    check("play-candle");
}

#[test]
fn play_kitchen_shows_its_scene() {
    check("play-kitchen");
}

#[test]
fn play_mansion_shows_its_scene() {
    check("play-mansion");
}

#[test]
fn play_hall_shows_its_scene() {
    check("play-hall");
}

#[test]
fn play_brazier_shows_its_scene() {
    check("play-brazier");
}

#[test]
fn play_quay_shows_its_scene() {
    check("play-quay");
}

#[test]
fn play_gate_shows_its_scene() {
    check("play-gate");
}

#[test]
fn play_duel_shows_its_scene() {
    check("play-duel");
}

/// Standing guards stay this far from the thief on the ground in a clip, in
/// metres: nearer, the camera would look into a body.
const CLIP_CLEARANCE: f32 = 0.9;

/// The rows of the clip list: `name | picture | first | end`.
fn clip_rows(text: &str) -> Vec<(String, String, u32, u32)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 4, "four cells in {line:?}");
            let frame = |cell: &str| cell.parse().expect("a whole frame number");
            (
                cells[0].to_string(),
                cells[1].to_string(),
                frame(cells[2]),
                frame(cells[3]),
            )
        })
        .collect()
}

#[test]
fn clips_keep_guards_out_of_the_camera() {
    let read = |name: &str| std::fs::read_to_string(scenes().join(name)).expect("a scene list");
    let pictures = rows(&read("pictures.txt"));
    let clips = clip_rows(&read("clips.txt"));
    assert_eq!(clips.len(), 4);
    for (name, picture, first, end) in clips {
        assert!(
            rr_game::cli::SCREENSHOT_FRAME < first && first < end,
            "{name}"
        );
        let row = pictures
            .iter()
            .find(|r| r.name == picture)
            .unwrap_or_else(|| panic!("{name}: no row {picture}"));
        let (mut app, dir) = start(row);
        let mut nearest = f32::INFINITY;
        for frame in 1..=end {
            app.update();
            if frame < first {
                continue;
            }
            let world = app.world_mut();
            let thief = world.resource::<PlayerState>().position();
            for (brain, info, at) in world
                .query::<(&GuardBrain, &GuardInfo, &Transform)>()
                .iter(world)
            {
                if brain.0.state.is_incapacitated() {
                    continue;
                }
                let apart = (at.translation - thief).with_y(0.0).length();
                assert!(
                    apart >= CLIP_CLEARANCE,
                    "{name}: {} is {apart:.2} m from the thief on frame {frame}",
                    info.name
                );
                nearest = nearest.min(apart);
            }
        }
        println!("{name}: the nearest standing guard is {nearest:.2} m away");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_list_reader_and_the_window_follow_their_rules() {
    let list = "# a comment\n\n play-a | 7 | shows ; bark \"Grüße 🐈‍⬛\" | --mission mansion  --spawn 1,2,3,4 \n";
    assert_eq!(
        rows(list),
        vec![Row {
            name: "play-a".into(),
            frame: 7,
            shows: vec!["shows".into(), "bark \"Grüße 🐈‍⬛\"".into()],
            options: vec![
                "--mission".into(),
                "mansion".into(),
                "--spawn".into(),
                "1,2,3,4".into()
            ],
        }]
    );
    assert_eq!(window(&[1, 2, 3, 5, 6, 9], 5), Some((5, 6)));
    assert_eq!(window(&[1, 2, 3, 5, 6, 9], 2), Some((1, 3)));
    assert_eq!(window(&[1, 2, 3], 4), None);
}

#[test]
fn a_shown_text_is_a_whole_field_of_the_report() {
    let line =
        "script: frame 7 | phase playing | notice none | menu notice \"Grüße 🐈‍⬛\" | bark none";
    for text in [
        "phase playing",
        "notice none",
        "menu notice \"Grüße 🐈‍⬛\"",
        "bark none",
    ] {
        assert!(shows_field(line, text), "{text}");
    }
    for text in ["phase play", "notice \"Grüße 🐈‍⬛\"", "bark", "frame 7"] {
        assert!(!shows_field(line, text), "{text}");
    }
}

/// A shot with nothing in it, in the tutorial.
fn empty() -> Shot {
    Shot {
        mission: "tutorial".into(),
        feet: Vec3::ZERO,
        crouched: false,
        light_gem: 0,
        notice: None,
        bark: None,
        guards: Vec::new(),
        bow_drawn: false,
        arrows: 0,
        lights: Vec::new(),
        moon: false,
        health: 1.0,
        cut: None,
    }
}

/// A calm guard with a burning lantern, standing 7 m away in the middle of
/// the picture, his whole body in it, side-on to the thief.
fn guard(name: &str) -> Seen {
    Seen {
        name: name.into(),
        state: AwarenessState::Routine,
        lantern: true,
        slump: 0.0,
        feet: Vec3::ZERO,
        distance: 7.0,
        x: 0.0,
        whole: true,
        head: Some(0.5),
        points: 0,
        flinch: 0.0,
        looking: false,
        facing: 0.0,
    }
}

/// A light of the level in the middle of the picture, 6 m away.
fn lamp(id: u32, kind: LightKind, lit: bool) -> Lamp {
    Lamp {
        id,
        kind,
        lit,
        x: 0.0,
        distance: 6.0,
    }
}

/// The scene `name` holds on `good` (after `before`) and fails on every
/// case, each a shot and the shot before it.
fn assert_breaks(name: &str, good: (&Shot, &Shot), cases: &[(&str, Shot, Shot)]) {
    assert_eq!(event(name, good.0, good.1), Ok(()), "{name}");
    for (why, now, before) in cases {
        assert!(event(name, now, before).is_err(), "{name}: {why}");
    }
}

#[test]
fn an_unknown_picture_has_no_check() {
    assert_eq!(
        event("play-nothing", &empty(), &empty()),
        Err("no check for the picture play-nothing".to_string())
    );
}

#[test]
fn the_bow_needs_a_full_draw_no_arrow_and_calm_gustav() {
    let aimed = Shot {
        bow_drawn: true,
        guards: vec![guard("Gustav")],
        ..empty()
    };
    let cases = [
        (
            "slack bow",
            Shot {
                bow_drawn: false,
                ..aimed.clone()
            },
        ),
        (
            "an arrow out",
            Shot {
                arrows: 1,
                ..aimed.clone()
            },
        ),
        (
            "no guard in view",
            Shot {
                guards: Vec::new(),
                ..aimed.clone()
            },
        ),
        (
            "another guard",
            Shot {
                guards: vec![guard("Henrike")],
                ..aimed.clone()
            },
        ),
        (
            "Gustav has seen the thief",
            Shot {
                guards: vec![Seen {
                    state: AwarenessState::Alerted,
                    ..guard("Gustav")
                }],
                ..aimed.clone()
            },
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-bow", (&aimed, &aimed), &cases);
}

#[test]
fn the_knockout_needs_henrike_lying_close_and_the_notice() {
    let henrike = Seen {
        state: AwarenessState::Unconscious,
        slump: 1.0,
        distance: 1.6,
        ..guard("Henrike")
    };
    let napping = Shot {
        notice: Some("Henrike has a lovely nap.".into()),
        guards: vec![henrike.clone()],
        ..empty()
    };
    let lying = |g: Seen| Shot {
        guards: vec![g],
        ..napping.clone()
    };
    let cases = [
        (
            "still falling",
            lying(Seen {
                slump: 0.98,
                ..henrike.clone()
            }),
        ),
        (
            "too far",
            lying(Seen {
                distance: 3.0,
                ..henrike.clone()
            }),
        ),
        (
            "awake",
            lying(Seen {
                state: AwarenessState::Routine,
                ..henrike.clone()
            }),
        ),
        (
            "another guard",
            lying(Seen {
                name: "Gustav".into(),
                ..henrike.clone()
            }),
        ),
        (
            "no notice",
            Shot {
                notice: None,
                ..napping.clone()
            },
        ),
        (
            "another notice",
            Shot {
                notice: Some("Quicksaved.".into()),
                ..napping.clone()
            },
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-knockout", (&napping, &napping), &cases);
}

#[test]
fn the_shadow_needs_a_crouched_dark_moving_thief_and_a_calm_lantern() {
    let before = empty();
    let sneaking = Shot {
        crouched: true,
        feet: Vec3::new(0.1, 0.0, 0.0),
        guards: vec![guard("Sigrun")],
        ..empty()
    };
    let cases = [
        (
            "standing",
            Shot {
                crouched: false,
                ..sneaking.clone()
            },
            before.clone(),
        ),
        (
            "lit",
            Shot {
                light_gem: 1,
                ..sneaking.clone()
            },
            before.clone(),
        ),
        ("still", sneaking.clone(), sneaking.clone()),
        (
            "no lantern",
            Shot {
                guards: vec![Seen {
                    lantern: false,
                    ..guard("Sigrun")
                }],
                ..sneaking.clone()
            },
            before.clone(),
        ),
        (
            "the guard is searching",
            Shot {
                guards: vec![Seen {
                    state: AwarenessState::Searching,
                    ..guard("Sigrun")
                }],
                ..sneaking.clone()
            },
            before.clone(),
        ),
    ];
    assert_breaks("play-shadow", (&sneaking, &before), &cases);
}

#[test]
fn the_spotted_scene_needs_a_close_alerted_guard_who_shouts() {
    let gustav = Seen {
        state: AwarenessState::Alerted,
        distance: 5.9,
        ..guard("Gustav")
    };
    let shouting = Shot {
        bark: Some("Gustav: There you are!".into()),
        guards: vec![gustav.clone()],
        ..empty()
    };
    let chasing = Shot {
        guards: vec![Seen {
            state: AwarenessState::Pursuit,
            ..gustav.clone()
        }],
        ..shouting.clone()
    };
    assert_eq!(event("play-spotted", &chasing, &chasing), Ok(()));
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..shouting.clone()
    };
    let cases = [
        (
            "calm",
            with(Seen {
                state: AwarenessState::Routine,
                ..gustav.clone()
            }),
        ),
        (
            "only suspicious",
            with(Seen {
                state: AwarenessState::Suspicious,
                ..gustav.clone()
            }),
        ),
        (
            "too far",
            with(Seen {
                distance: 6.0,
                ..gustav.clone()
            }),
        ),
        (
            "silent",
            Shot {
                bark: None,
                ..shouting.clone()
            },
        ),
        (
            "another speaker",
            Shot {
                bark: Some("Henrike: Who's there?".into()),
                ..shouting.clone()
            },
        ),
        (
            "no guard in view",
            Shot {
                guards: Vec::new(),
                ..shouting.clone()
            },
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-spotted", (&shouting, &shouting), &cases);
}

#[test]
fn the_candle_needs_a_close_snuffed_candle_and_its_notice() {
    let snuffed = Shot {
        notice: Some("Psst. Out it goes.".into()),
        lights: vec![Lamp {
            distance: 2.9,
            ..lamp(8, LightKind::Candle, false)
        }],
        ..empty()
    };
    let with = |kind: LightKind, lit: bool, distance: f32| Shot {
        lights: vec![Lamp {
            distance,
            ..lamp(8, kind, lit)
        }],
        ..snuffed.clone()
    };
    let cases = [
        (
            "no notice",
            Shot {
                notice: None,
                ..snuffed.clone()
            },
        ),
        (
            "another notice",
            Shot {
                notice: Some("Quicksaved.".into()),
                ..snuffed.clone()
            },
        ),
        ("still lit", with(LightKind::Candle, true, 2.9)),
        ("a torch", with(LightKind::Torch, false, 2.9)),
        ("too far", with(LightKind::Candle, false, 3.0)),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-candle", (&snuffed, &snuffed), &cases);
}

#[test]
fn the_kitchen_needs_its_floor_and_a_calm_ottilie_before_the_burning_hearth() {
    let ottilie = Seen {
        distance: 4.6,
        ..guard("Ottilie")
    };
    let hearth = Lamp {
        x: 0.3,
        distance: 5.6,
        ..lamp(5, LightKind::Brazier, true)
    };
    let kitchen = Shot {
        feet: Vec3::new(7.5, 0.0, 1.0),
        lights: vec![hearth],
        guards: vec![ottilie.clone()],
        ..empty()
    };
    let at = |x: f32, z: f32| Shot {
        feet: Vec3::new(x, 0.0, z),
        ..kitchen.clone()
    };
    let fire = |l: Lamp| Shot {
        lights: vec![l],
        ..kitchen.clone()
    };
    let her = |g: Seen| Shot {
        guards: vec![g],
        ..kitchen.clone()
    };
    let left = fire(Lamp { x: -0.3, ..hearth });
    let close = fire(Lamp { x: 0.1, ..hearth });
    for fine in [at(3.5, 0.5), at(11.5, 7.5), left, close] {
        assert_eq!(event("play-kitchen", &fine, &fine), Ok(()));
    }
    let cases = [
        ("west of the kitchen", at(3.4, 4.0)),
        ("east of the kitchen", at(11.6, 4.0)),
        ("south of the kitchen", at(7.5, 0.4)),
        ("north of the kitchen", at(7.5, 7.6)),
        (
            "the hearth is out",
            fire(Lamp {
                lit: false,
                ..hearth
            }),
        ),
        (
            "only a torch",
            fire(Lamp {
                kind: LightKind::Torch,
                ..hearth
            }),
        ),
        ("the fire beside her", fire(Lamp { x: 0.31, ..hearth })),
        ("she hides the fire", fire(Lamp { x: 0.09, ..hearth })),
        (
            "the fire before her",
            fire(Lamp {
                distance: 4.6,
                ..hearth
            }),
        ),
        (
            "she has heard the thief",
            her(Seen {
                state: AwarenessState::Suspicious,
                ..ottilie.clone()
            }),
        ),
        (
            "another servant",
            her(Seen {
                name: "Gustav".into(),
                ..ottilie.clone()
            }),
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-kitchen", (&kitchen, &kitchen), &cases);
}

#[test]
fn the_mansion_needs_the_lit_door_left_and_a_calm_lantern_right() {
    let door = Lamp {
        x: -0.01,
        ..lamp(MANSION_DOOR_TORCH, LightKind::Torch, true)
    };
    let gustav = Seen {
        x: 0.01,
        ..guard("Gustav")
    };
    let court = Shot {
        mission: "mansion".into(),
        lights: vec![door],
        guards: vec![gustav.clone()],
        ..empty()
    };
    let torch = |l: Lamp| Shot {
        lights: vec![l],
        ..court.clone()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..court.clone()
    };
    let cases = [
        (
            "another mission",
            Shot {
                mission: "warehouse".into(),
                ..court.clone()
            },
        ),
        ("the door torch is out", torch(Lamp { lit: false, ..door })),
        (
            "the door torch in the middle",
            torch(Lamp { x: 0.0, ..door }),
        ),
        (
            "only a gate torch on the left",
            torch(Lamp {
                id: MANSION_GATE_TORCHES[0],
                ..door
            }),
        ),
        (
            "the guard in the middle",
            with(Seen {
                x: 0.0,
                ..gustav.clone()
            }),
        ),
        (
            "no lantern",
            with(Seen {
                lantern: false,
                ..gustav.clone()
            }),
        ),
        (
            "the guard looks at the thief",
            with(Seen {
                looking: true,
                ..gustav.clone()
            }),
        ),
        (
            "the guard is suspicious",
            with(Seen {
                state: AwarenessState::Suspicious,
                ..gustav.clone()
            }),
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-mansion", (&court, &court), &cases);
}

#[test]
fn the_hall_needs_both_torches_and_bruno_walking_away_3_to_5_m_off() {
    let torches = MANSION_HALL_TORCHES.map(|id| lamp(id, LightKind::Torch, true));
    let bruno = Seen {
        distance: 3.0,
        facing: BACK_TURNED,
        ..guard("Bruno")
    };
    let before = Shot {
        mission: "mansion".into(),
        lights: torches.to_vec(),
        guards: vec![Seen {
            feet: Vec3::new(0.0, 0.0, 0.02),
            ..bruno.clone()
        }],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..before.clone()
    };
    let hall = with(bruno.clone());
    let far = with(Seen {
        distance: 5.0,
        ..bruno.clone()
    });
    assert_eq!(event("play-hall", &far, &before), Ok(()));
    let cases = [
        (
            "another mission",
            Shot {
                mission: "warehouse".into(),
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "one torch",
            Shot {
                lights: vec![torches[0]],
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "the gallery torch is out",
            Shot {
                lights: vec![
                    torches[0],
                    Lamp {
                        lit: false,
                        ..torches[1]
                    },
                ],
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "too close",
            with(Seen {
                distance: 2.99,
                ..bruno.clone()
            }),
            before.clone(),
        ),
        (
            "too far",
            with(Seen {
                distance: 5.01,
                ..bruno.clone()
            }),
            before.clone(),
        ),
        (
            "side-on",
            with(Seen {
                facing: -0.69,
                ..bruno.clone()
            }),
            before.clone(),
        ),
        (
            "cut at the edge",
            with(Seen {
                whole: false,
                ..bruno.clone()
            }),
            before.clone(),
        ),
        (
            "alerted",
            with(Seen {
                state: AwarenessState::Alerted,
                ..bruno.clone()
            }),
            before.clone(),
        ),
        ("standing still", hall.clone(), hall.clone()),
        (
            "another guard",
            with(Seen {
                name: "Gustav".into(),
                ..bruno.clone()
            }),
            with(Seen {
                name: "Gustav".into(),
                feet: Vec3::new(0.0, 0.0, 0.02),
                ..bruno.clone()
            }),
        ),
    ];
    assert_breaks("play-hall", (&hall, &before), &cases);
}

#[test]
fn the_brazier_needs_its_fire_and_a_calm_guard_walking_beside_it() {
    let fire = lamp(4, LightKind::Brazier, true);
    let lorenz = Seen {
        x: -BESIDE,
        ..guard("Lorenz")
    };
    let before = Shot {
        mission: "warehouse".into(),
        lights: vec![fire],
        guards: vec![Seen {
            feet: Vec3::new(-0.02, 0.0, 0.0),
            ..lorenz.clone()
        }],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..before.clone()
    };
    let hall = with(lorenz.clone());
    let right = with(Seen {
        x: BESIDE,
        ..lorenz.clone()
    });
    assert_eq!(event("play-brazier", &right, &before), Ok(()));
    let cases = [
        (
            "another mission",
            Shot {
                mission: "mansion".into(),
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "the fire is out",
            Shot {
                lights: vec![Lamp { lit: false, ..fire }],
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "only a torch",
            Shot {
                lights: vec![lamp(1, LightKind::Torch, true)],
                ..hall.clone()
            },
            before.clone(),
        ),
        (
            "in front of the fire",
            with(Seen {
                x: -0.24,
                ..lorenz.clone()
            }),
            before.clone(),
        ),
        (
            "he looks at the thief",
            with(Seen {
                looking: true,
                ..lorenz.clone()
            }),
            before.clone(),
        ),
        (
            "suspicious",
            with(Seen {
                state: AwarenessState::Suspicious,
                ..lorenz.clone()
            }),
            before.clone(),
        ),
        (
            "cut at the edge",
            with(Seen {
                whole: false,
                ..lorenz.clone()
            }),
            before.clone(),
        ),
        ("standing still", hall.clone(), hall.clone()),
    ];
    assert_breaks("play-brazier", (&hall, &before), &cases);
}

#[test]
fn the_quay_needs_the_moon_the_shed_torch_and_a_guard_standing() {
    let shed = lamp(WAREHOUSE_SHED_TORCH, LightKind::Torch, true);
    let ewald = guard("Ewald");
    let quay = Shot {
        mission: "warehouse".into(),
        moon: true,
        lights: vec![shed],
        guards: vec![ewald.clone()],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..quay.clone()
    };
    let torch = |l: Lamp| Shot {
        lights: vec![l],
        ..quay.clone()
    };
    let cases = [
        (
            "no moon",
            Shot {
                moon: false,
                ..quay.clone()
            },
            quay.clone(),
        ),
        (
            "another mission",
            Shot {
                mission: "mansion".into(),
                ..quay.clone()
            },
            quay.clone(),
        ),
        (
            "the shed torch is out",
            torch(Lamp { lit: false, ..shed }),
            quay.clone(),
        ),
        (
            "only the door torch",
            torch(Lamp { id: 1, ..shed }),
            quay.clone(),
        ),
        (
            "walking",
            quay.clone(),
            with(Seen {
                feet: Vec3::new(0.02, 0.0, 0.0),
                ..ewald.clone()
            }),
        ),
        (
            "slumped",
            with(Seen {
                slump: UPRIGHT,
                ..ewald.clone()
            }),
            with(Seen {
                slump: UPRIGHT,
                ..ewald.clone()
            }),
        ),
        (
            "cut at the edge",
            with(Seen {
                whole: false,
                ..ewald.clone()
            }),
            with(Seen {
                whole: false,
                ..ewald.clone()
            }),
        ),
        (
            "suspicious",
            with(Seen {
                state: AwarenessState::Suspicious,
                ..ewald.clone()
            }),
            with(Seen {
                state: AwarenessState::Suspicious,
                ..ewald.clone()
            }),
        ),
    ];
    assert_breaks("play-quay", (&quay, &quay), &cases);
}

#[test]
fn the_gate_needs_gustav_whole_between_the_lit_torches_not_looking() {
    let [left, right] = MANSION_GATE_TORCHES;
    let torches = vec![
        Lamp {
            x: -0.3,
            ..lamp(left, LightKind::Torch, true)
        },
        Lamp {
            x: 0.3,
            ..lamp(right, LightKind::Torch, true)
        },
    ];
    let gustav = guard("Gustav");
    let gate = Shot {
        mission: "mansion".into(),
        lights: torches.clone(),
        guards: vec![gustav.clone()],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..gate.clone()
    };
    let cases = [
        (
            "another mission",
            Shot {
                mission: "warehouse".into(),
                ..gate.clone()
            },
        ),
        (
            "one torch is out",
            Shot {
                lights: vec![
                    torches[0],
                    Lamp {
                        lit: false,
                        ..torches[1]
                    },
                ],
                ..gate.clone()
            },
        ),
        (
            "one torch",
            Shot {
                lights: vec![torches[0]],
                ..gate.clone()
            },
        ),
        (
            "both torches on one side",
            Shot {
                lights: vec![
                    torches[0],
                    Lamp {
                        x: -0.1,
                        ..torches[1]
                    },
                ],
                ..gate.clone()
            },
        ),
        (
            "another guard",
            with(Seen {
                name: "Henrike".into(),
                ..gustav.clone()
            }),
        ),
        (
            "no lantern",
            with(Seen {
                lantern: false,
                ..gustav.clone()
            }),
        ),
        (
            "he looks at the thief",
            with(Seen {
                looking: true,
                ..gustav.clone()
            }),
        ),
        (
            "cut at the edge",
            with(Seen {
                whole: false,
                ..gustav.clone()
            }),
        ),
        (
            "suspicious",
            with(Seen {
                state: AwarenessState::Suspicious,
                ..gustav.clone()
            }),
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-gate", (&gate, &gate), &cases);
}

#[test]
fn a_point_is_in_view_only_in_front_inside_the_frame_and_not_behind_a_wall() {
    let camera = Transform::from_xyz(0.0, 1.6, 0.0);
    let open = Occluders::default();
    let ahead = in_view(&camera, &open, Vec3::new(0.0, 1.6, -5.0)).expect("straight ahead");
    assert!(ahead.0.abs() < 1e-6 && ahead.1.abs() < 1e-6 && (ahead.2 - 5.0).abs() < 1e-5);
    assert_eq!(
        in_view(&camera, &open, Vec3::new(0.0, 1.6, 5.0)),
        None,
        "behind"
    );
    assert_eq!(
        in_view(&camera, &open, Vec3::new(9.0, 1.6, -5.0)),
        None,
        "off to the side"
    );
    assert_eq!(
        in_view(&camera, &open, Vec3::new(0.0, 6.0, -5.0)),
        None,
        "above the frame"
    );
    let wall = Aabb::new(
        v3(Vec3::new(-1.0, 0.0, -3.0)),
        v3(Vec3::new(1.0, 3.0, -2.5)),
    );
    let walled = Occluders(AabbOccluders(vec![wall]));
    assert_eq!(
        in_view(&camera, &walled, Vec3::new(0.0, 1.6, -5.0)),
        None,
        "behind a wall"
    );
    assert!(
        in_view(&camera, &walled, Vec3::new(0.0, 1.6, -2.0)).is_some(),
        "before the wall"
    );
}

#[test]
fn the_duel_needs_a_right_cut_in_its_hit_stop_and_gustav_flinching_close() {
    let torches = MANSION_GATE_TORCHES.map(|id| lamp(id, LightKind::Torch, true));
    let gustav = Seen {
        state: AwarenessState::Alerted,
        points: MAIL_SLASH_POINTS,
        flinch: 1.0,
        distance: 1.5,
        whole: false,
        looking: true,
        facing: 1.0,
        ..guard("Gustav")
    };
    let duel = Shot {
        mission: "mansion".into(),
        cut: Some(true),
        lights: torches.to_vec(),
        guards: vec![gustav.clone()],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..duel.clone()
    };
    for fine in [
        with(Seen {
            distance: DUEL_NEAR,
            ..gustav.clone()
        }),
        with(Seen {
            distance: DUEL_FAR,
            ..gustav.clone()
        }),
        with(Seen {
            state: AwarenessState::Pursuit,
            ..gustav.clone()
        }),
    ] {
        assert_eq!(event("play-duel", &fine, &fine), Ok(()));
    }
    let cases = [
        (
            "another mission",
            Shot {
                mission: "warehouse".into(),
                ..duel.clone()
            },
        ),
        (
            "no blade in a hit stop",
            Shot {
                cut: None,
                ..duel.clone()
            },
        ),
        (
            "the cut from the left",
            Shot {
                cut: Some(false),
                ..duel.clone()
            },
        ),
        (
            "the thief is hurt",
            Shot {
                health: 0.66,
                ..duel.clone()
            },
        ),
        (
            "one gate torch is out",
            Shot {
                lights: vec![
                    torches[0],
                    Lamp {
                        lit: false,
                        ..torches[1]
                    },
                ],
                ..duel.clone()
            },
        ),
        (
            "calm",
            with(Seen {
                state: AwarenessState::Routine,
                ..gustav.clone()
            }),
        ),
        (
            "dead",
            with(Seen {
                state: AwarenessState::Dead,
                ..gustav.clone()
            }),
        ),
        (
            "not wounded",
            with(Seen {
                points: 0,
                ..gustav.clone()
            }),
        ),
        (
            "wounded twice",
            with(Seen {
                points: 2 * MAIL_SLASH_POINTS,
                ..gustav.clone()
            }),
        ),
        (
            "he does not flinch",
            with(Seen {
                flinch: 0.0,
                ..gustav.clone()
            }),
        ),
        (
            "his head is cut off at the edge",
            with(Seen {
                head: None,
                ..gustav.clone()
            }),
        ),
        (
            "he looks away",
            with(Seen {
                looking: false,
                ..gustav.clone()
            }),
        ),
        (
            "too close",
            with(Seen {
                distance: 1.29,
                ..gustav.clone()
            }),
        ),
        (
            "too far",
            with(Seen {
                distance: 1.81,
                ..gustav.clone()
            }),
        ),
        (
            "another guard",
            with(Seen {
                name: "Henrike".into(),
                ..gustav.clone()
            }),
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-duel", (&duel, &duel), &cases);
}

/// Most frames from the first frame of the duel clip to its first blow.
const DUEL_LEAD: u32 = 30;
/// Frames the duel clip runs on after the last cut lands: about a second.
const DUEL_AFTER: std::ops::RangeInclusive<u32> = 54..=72;
/// Frames of the duel clip: two to seven seconds. Since 0.11.0 Gustav
/// parries a cut from the front before his blow, and the cuts that wound him
/// each wait for a recovery of his after a blow the thief stepped back from
/// or blocked (design 6.3 and 7), so the clip holds two of his blows.
const DUEL_SPAN: std::ops::RangeInclusive<u32> = 120..=420;

/// A cut that landed in a headless run: its frame, whether it came from
/// the right, Gustav's state and wound points right after it, and whether
/// he parried it.
type Landing = (u32, Option<bool>, AwarenessState, u8, bool);

#[test]
fn the_duel_clip_holds_both_cuts_and_a_second_of_the_fall() {
    let read = |name: &str| std::fs::read_to_string(scenes().join(name)).expect("a scene list");
    let pictures = rows(&read("pictures.txt"));
    let (_, picture, first, end) = clip_rows(&read("clips.txt"))
        .into_iter()
        .find(|c| c.0 == "duel")
        .expect("a clip duel");
    let row = pictures
        .iter()
        .find(|r| r.name == picture)
        .unwrap_or_else(|| panic!("duel: no row {picture}"));
    let (mut app, dir) = start(row);
    let mut began = Vec::new();
    let mut landings: Vec<Landing> = Vec::new();
    let mut last_t: Option<f32> = None;
    let mut was_landed = false;
    let mut hurt = None;
    let mut blocked = Vec::new();
    let mut last_stamina: Option<f32> = None;
    let mut slump = 0.0;
    let mut lying_out_of_view = Vec::new();
    for frame in 1..=end {
        app.update();
        let world = app.world_mut();
        let hands = *world.resource::<Hands>();
        let health = &world.resource::<PlayerHealth>().0;
        if health.hp < health.max && hurt.is_none() {
            hurt = Some(frame);
        }
        // A raised block that catches a blow takes a quarter at once.
        if world.resource::<PlayerBlock>().0.raised
            && last_stamina.is_some_and(|last| last - health.stamina >= BLOCK_COST - 0.01)
        {
            blocked.push(frame);
        }
        last_stamina = Some(health.stamina);
        let (gustav, brain, parry) = world
            .query::<(Entity, &GuardBrain, &GuardInfo, &GuardWalk)>()
            .iter(world)
            .find(|(_, _, info, _)| info.name == "Gustav")
            .map(|(e, brain, _, walk)| (e, brain.0.clone(), walk.parry))
            .expect("Gustav");
        slump = world
            .query::<(&ChildOf, &GuardBody)>()
            .iter(world)
            .find(|(parent, _)| parent.parent() == gustav)
            .map_or(0.0, |(_, body)| body.slump);
        // A blow begins when one appears or the clock of the blow starts over.
        let t = hands.blow.map(|b| b.t);
        if t.is_some_and(|t| last_t.is_none_or(|last| t < last)) {
            began.push(frame);
        }
        last_t = t;
        if hands.shown.landed && !was_landed {
            let side = match hands.shown.blow.map(|b| b.stroke) {
                Some(Stroke::Slash { from_right }) => Some(from_right),
                _ => None,
            };
            // A parry of this frame is younger than a frame (`GuardWalk.parry`).
            let parried = parry.is_some_and(|since| since < 0.05);
            landings.push((frame, side, brain.state, brain.points, parried));
        }
        was_landed = hands.shown.landed;
        // Once he lies on the ground, the picture still holds him.
        if slump >= LYING && !shot(world).guards.iter().any(|g| g.name == "Gustav") {
            lying_out_of_view.push(frame);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    println!(
        "duel: blows begin on {began:?}, land on {landings:?}; the thief is hurt on {hurt:?} and blocks on {blocked:?}; the clip is {first}..={end}"
    );
    assert_eq!(hurt, None, "duel: Gustav catches the thief");
    // Gustav, a sentry, wears mail: each slash gives him two points, and
    // he falls at six (combat design, section 8). From the front he parries
    // a cut before his first blow (design 6.3).
    let [
        (cut, from_right, state, points, first_parried),
        (parry, from_left, guarded, kept, parried),
        (third, right_again, still, both, second_parried),
        (fell, left_again, dead, all, last_parried),
    ] = landings[..]
    else {
        panic!("duel: four cuts meet him, not {landings:?}");
    };
    assert_eq!(
        (from_right, points, first_parried),
        (Some(true), MAIL_SLASH_POINTS, false),
        "duel: the first cut"
    );
    assert!(
        state.is_alert(),
        "duel: Gustav stays on his feet after the first cut"
    );
    assert_eq!(
        (from_left, kept, parried),
        (Some(false), MAIL_SLASH_POINTS, true),
        "duel: Gustav parries the second cut"
    );
    assert!(guarded.is_alert(), "duel: Gustav fights on after his parry");
    assert_eq!(
        (right_again, both, second_parried),
        (Some(true), 2 * MAIL_SLASH_POINTS, false),
        "duel: the third cut"
    );
    assert!(
        still.is_alert(),
        "duel: Gustav stays on his feet after the third cut"
    );
    assert_eq!(
        (left_again, dead, all, last_parried),
        (Some(false), AwarenessState::Dead, LETHAL_POINTS, false),
        "duel: the last cut"
    );
    assert!(
        blocked.len() == 1 && third < blocked[0] && blocked[0] < fell,
        "duel: the thief blocks one blow between the last two cuts"
    );
    let lead = began.first().expect("a blow").checked_sub(first);
    assert!(
        lead.is_some_and(|lead| 0 < lead && lead <= DUEL_LEAD),
        "duel: the clip starts just before the first blow"
    );
    assert!(
        cut <= row.frame && row.frame < parry,
        "duel: the picture lies between the first cut and the parry"
    );
    assert!(
        DUEL_AFTER.contains(&(end - fell)),
        "duel: the clip runs about a second after the last cut"
    );
    assert!(
        DUEL_SPAN.contains(&(end - first)),
        "duel: the clip lasts two to seven seconds"
    );
    assert!(slump >= LYING, "duel: Gustav lies on the ground at the end");
    assert_eq!(
        lying_out_of_view,
        Vec::<u32>::new(),
        "duel: Gustav lies outside the picture on these frames"
    );
}
