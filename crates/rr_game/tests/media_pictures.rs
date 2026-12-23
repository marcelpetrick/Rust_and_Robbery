// SPDX-License-Identifier: GPL-3.0-or-later
//! WISH-082: the gameplay pictures of the README show what they promise.
//!
//! Each row of the picture list (`docs/media/scripts/pictures.txt`) is
//! played headless with its input script and its game options, exactly as
//! `scripts/play_pictures.sh` plays it offscreen, and the world is read on
//! every frame. The event of the scene (a guard who has seen the thief, a
//! guard knocked out, an arrow in flight, a candle put out, ...) must hold on
//! the picture frame, and its subject must be in the camera's view: in front,
//! inside the frame and not behind a wall. The test prints the frames around
//! the picture frame in which that is true, so a new frame can be picked
//! inside them.

use bevy::prelude::*;
use rr_core::ai::AwarenessState;
use rr_core::light::Occlusion;
use rr_game::arrows::Arrow;
use rr_game::bridge::v3;
use rr_game::guards::{GuardBrain, GuardInfo};
use rr_game::hud::{Notice, Subtitles};
use rr_game::level::GameLight;
use rr_game::level::blueprint::LightKind;
use rr_game::mission_level::SelectedMission;
use rr_game::player::motor::Stance;
use rr_game::player::{PlayerCamera, PlayerState};
use rr_game::stealth::{Occluders, PlayerExposure};
use std::path::{Path, PathBuf};

/// The camera's vertical field of view (`bootstrap::spawn_camera`).
const FOV_Y_DEGREES: f32 = 72.0;
/// The width of the rendered picture over its height (1600 × 900).
const ASPECT: f32 = 16.0 / 9.0;
/// Part of the frame a subject must be inside, so it is not cut at an edge.
const INSIDE: f32 = 0.9;
/// Frames after the picture frame that are searched for the window.
const AFTER: u32 = 120;

/// The folder of the picture list and the input scripts.
fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/media/scripts")
}

/// One row of the picture list.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    frame: u32,
    options: Vec<String>,
}

/// The rows of a picture list: `name | frame | shows | options`.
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
                options: cells[3].split_whitespace().map(str::to_string).collect(),
            }
        })
        .collect()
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
    lantern: bool,
    feet: Vec3,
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
    flying_arrows: Vec<f32>,
    lights: Vec<(LightKind, bool, f32)>,
}

fn shot(world: &mut World) -> Shot {
    let camera = *world
        .query_filtered::<&Transform, With<PlayerCamera>>()
        .single(world)
        .expect("one player camera");
    let walls = world.resource::<Occluders>().clone();
    let state = *world.resource::<PlayerState>();
    let chest = |t: &Transform| t.translation + Vec3::Y * 1.2;
    let guards = world
        .query::<(&GuardBrain, &GuardInfo, &Transform)>()
        .iter(world)
        .filter_map(|(brain, info, t)| {
            in_view(&camera, &walls, chest(t)).map(|(_, _, distance)| Seen {
                name: info.name.clone(),
                state: brain.0.state,
                lantern: info.body.lantern,
                feet: t.translation,
                distance,
            })
        })
        .collect();
    let flying_arrows = world
        .query::<(&Arrow, &Transform)>()
        .iter(world)
        .filter(|(a, _)| !a.stuck)
        .filter_map(|(_, t)| in_view(&camera, &walls, t.translation).map(|(_, _, d)| d))
        .collect();
    let lights = world
        .query::<(&GameLight, &Transform)>()
        .iter(world)
        .filter_map(|(l, t)| {
            in_view(&camera, &walls, t.translation).map(|(_, _, d)| (l.kind, l.lit, d))
        })
        .collect();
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
        flying_arrows,
        lights,
    }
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
        // A guard with a lantern walks his round, unaware, within 12 m.
        "play-patrol" => now.guards.iter().any(|g| {
            g.lantern && g.state == AwarenessState::Routine && g.distance < 12.0 && walking(g)
        }),
        // A guard knocked out right in front, and the line that says so.
        "play-knockout" => now.guards.iter().any(|g| {
            g.state == AwarenessState::Unconscious
                && g.distance < 3.0
                && now.notice.as_deref() == Some(&format!("{} has a lovely nap.", g.name))
        }),
        // An arrow in the air, out of the bow and not yet stuck.
        "play-arrow" => now.flying_arrows.iter().any(|d| *d > 1.5),
        // A candle just put out, close by, and the line that says so.
        "play-candle" => {
            now.notice.as_deref() == Some("Psst. Out it goes.")
                && now
                    .lights
                    .iter()
                    .any(|(kind, lit, d)| *kind == LightKind::Candle && !lit && *d < 3.0)
        }
        // The warehouse with a lit torch and a guard on watch in view.
        "play-warehouse" => {
            now.mission == "warehouse"
                && now
                    .lights
                    .iter()
                    .any(|(kind, lit, _)| *kind == LightKind::Torch && *lit)
                && now
                    .guards
                    .iter()
                    .any(|g| g.state == AwarenessState::Routine)
        }
        // Inside the kitchen, the hearth burning and the servant in view.
        "play-kitchen" => {
            (3.5..=11.5).contains(&now.feet.x)
                && (0.5..=7.5).contains(&now.feet.z)
                && now
                    .lights
                    .iter()
                    .any(|(kind, lit, _)| *kind == LightKind::Brazier && *lit)
                && now.guards.iter().any(|g| g.name == "Ottilie")
        }
        other => return Err(format!("no check for the picture {other}")),
    };
    if ok { Ok(()) } else { Err(format!("{now:?}")) }
}

/// Plays a row headless; returns the frames (counted from 1, as the
/// recorded pictures are) on which its event holds, and the shot of the
/// picture frame.
fn play(row: &Row) -> (Vec<u32>, Result<(), String>) {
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
    let mut app = rr_game::bootstrap::build_app(options);
    let mut frames = Vec::new();
    let mut at_picture = Err("the run ended before the picture frame".to_string());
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
        }
        before = now;
    }
    let _ = std::fs::remove_dir_all(dir);
    (frames, at_picture)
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

#[test]
fn every_picture_frame_shows_its_event_in_view() {
    let text = std::fs::read_to_string(scenes().join("pictures.txt")).expect("the picture list");
    let rows = rows(&text);
    assert_eq!(rows.len(), 8, "the eight scenes of WISH-082");
    let mut failures = Vec::new();
    for row in &rows {
        // Before this frame a rendered run may still load textures and shadows.
        if row.frame <= rr_game::cli::SCREENSHOT_FRAME {
            failures.push(format!(
                "{}: frame {} is not after frame {}, when the scene has settled",
                row.name,
                row.frame,
                rr_game::cli::SCREENSHOT_FRAME
            ));
            continue;
        }
        let (frames, at_picture) = play(row);
        match (window(&frames, row.frame), at_picture) {
            (Some((first, last)), Ok(())) => println!(
                "{}: frame {} is inside the window {first}..={last} (searched up to {})",
                row.name,
                row.frame,
                row.frame + AFTER
            ),
            (_, result) => failures.push(format!(
                "{}: frame {} does not show the event: {}; it holds on {} frames: {:?}",
                row.name,
                row.frame,
                result.err().unwrap_or_default(),
                frames.len(),
                frames.iter().take(40).collect::<Vec<_>>()
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_list_reader_and_the_window_follow_their_rules() {
    let list = "# a comment\n\n play-a | 7 | shows | --mission mansion  --spawn 1,2,3,4 \n";
    assert_eq!(
        rows(list),
        vec![Row {
            name: "play-a".into(),
            frame: 7,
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
    let empty = Shot {
        mission: "tutorial".into(),
        feet: Vec3::ZERO,
        crouched: false,
        light_gem: 0,
        notice: None,
        bark: None,
        guards: Vec::new(),
        flying_arrows: Vec::new(),
        lights: Vec::new(),
    };
    assert_eq!(
        event("play-nothing", &empty, &empty),
        Err("no check for the picture play-nothing".to_string())
    );
    let camera = Transform::from_xyz(0.0, 1.6, 0.0);
    let walls = Occluders::default();
    let ahead = in_view(&camera, &walls, Vec3::new(0.0, 1.6, -5.0)).expect("straight ahead");
    assert!(ahead.0.abs() < 1e-6 && ahead.1.abs() < 1e-6 && (ahead.2 - 5.0).abs() < 1e-5);
    assert_eq!(
        in_view(&camera, &walls, Vec3::new(0.0, 1.6, 5.0)),
        None,
        "behind"
    );
    assert_eq!(
        in_view(&camera, &walls, Vec3::new(9.0, 1.6, -5.0)),
        None,
        "off to the side"
    );
}
