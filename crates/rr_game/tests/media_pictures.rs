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
use rr_core::ai::AwarenessState;
use rr_core::light::{Aabb, AabbOccluders, Occlusion};
use rr_game::arrows::Arrow;
use rr_game::bridge::v3;
use rr_game::equipment::Hands;
use rr_game::guards::{GuardBody, GuardBrain, GuardInfo};
use rr_game::hud::{Notice, Subtitles};
use rr_game::level::GameLight;
use rr_game::level::blueprint::LightKind;
use rr_game::mission_level::SelectedMission;
use rr_game::player::motor::Stance;
use rr_game::player::{PlayerCamera, PlayerState};
use rr_game::stealth::{Occluders, PlayerExposure};
use std::collections::HashMap;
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

/// The folder of the picture list and the input scripts.
fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/media/scripts")
}

/// The scenes of WISH-082, in the order of the list; each has a test below.
const SCENES: [&str; 8] = [
    "play-shadow",
    "play-spotted",
    "play-patrol",
    "play-knockout",
    "play-bow",
    "play-candle",
    "play-warehouse",
    "play-kitchen",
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
    lantern: bool,
    slump: f32,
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
    bow_drawn: bool,
    arrows: usize,
    lights: Vec<(LightKind, bool, f32)>,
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
    // Every guard with the point of its chest; the distance is set below,
    // once the walls can be read.
    let all_guards: Vec<(Seen, Vec3)> = world
        .query::<(Entity, &GuardBrain, &GuardInfo, &Transform)>()
        .iter(world)
        .map(|(e, brain, info, t)| {
            let (slump, body) = *bodies.get(&e).expect("every guard has a visible body");
            let seen = Seen {
                name: info.name.clone(),
                state: brain.0.state,
                lantern: info.body.lantern,
                slump,
                feet: t.translation,
                distance: 0.0,
            };
            (seen, t.transform_point(body.transform_point(Vec3::Y * 1.2)))
        })
        .collect();
    let arrows = world.query::<&Arrow>().iter(world).count();
    let all_lights: Vec<(LightKind, bool, Vec3)> = world
        .query::<(&GameLight, &Transform)>()
        .iter(world)
        .map(|(l, t)| (l.kind, l.lit, t.translation))
        .collect();
    let walls = world.resource::<Occluders>();
    let guards = all_guards
        .into_iter()
        .filter_map(|(seen, chest)| {
            in_view(&camera, walls, chest).map(|(_, _, distance)| Seen { distance, ..seen })
        })
        .collect();
    let lights = all_lights
        .into_iter()
        .filter_map(|(kind, lit, at)| in_view(&camera, walls, at).map(|(_, _, d)| (kind, lit, d)))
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
        bow_drawn: world.resource::<Hands>().bow.is_fully_drawn(),
        arrows,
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
        // Henrike walks her round with her lantern, unaware, within 12 m.
        "play-patrol" => now.guards.iter().any(|g| {
            g.name == "Henrike"
                && g.lantern
                && g.state == AwarenessState::Routine
                && g.distance < 12.0
                && walking(g)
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
        // Crossing the kitchen towards the hearth: on the kitchen floor, the
        // hearth burning and the servant in view.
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
fn play(row: &Row) -> Played {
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
fn the_list_holds_the_eight_scenes_each_with_its_test() {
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
fn play_patrol_shows_its_scene() {
    check("play-patrol");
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
fn play_warehouse_shows_its_scene() {
    check("play-warehouse");
}

#[test]
fn play_kitchen_shows_its_scene() {
    check("play-kitchen");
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
    }
}

/// A calm guard with a lantern, standing, 7 m away.
fn guard(name: &str) -> Seen {
    Seen {
        name: name.into(),
        state: AwarenessState::Routine,
        lantern: true,
        slump: 0.0,
        feet: Vec3::ZERO,
        distance: 7.0,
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
fn the_patrol_needs_henrike_walking_calm_with_her_lantern_within_12_m() {
    let henrike = Seen {
        distance: 11.9,
        ..guard("Henrike")
    };
    let before = Shot {
        guards: vec![henrike.clone()],
        ..empty()
    };
    let walking = Seen {
        feet: Vec3::new(0.0, 0.0, 0.02),
        ..henrike.clone()
    };
    let now = Shot {
        guards: vec![walking.clone()],
        ..empty()
    };
    let with = |g: Seen| Shot {
        guards: vec![g],
        ..empty()
    };
    let gustav_before = Shot {
        guards: vec![Seen {
            name: "Gustav".into(),
            ..henrike.clone()
        }],
        ..empty()
    };
    let cases = [
        (
            "another guard",
            with(Seen {
                name: "Gustav".into(),
                ..walking.clone()
            }),
            gustav_before.clone(),
        ),
        (
            "no lantern",
            with(Seen {
                lantern: false,
                ..walking.clone()
            }),
            before.clone(),
        ),
        (
            "investigating",
            with(Seen {
                state: AwarenessState::Investigating,
                ..walking.clone()
            }),
            before.clone(),
        ),
        (
            "too far",
            with(Seen {
                distance: 12.0,
                ..walking.clone()
            }),
            before.clone(),
        ),
        ("standing still", with(henrike.clone()), before.clone()),
        (
            "only another guard moved before",
            now.clone(),
            gustav_before.clone(),
        ),
    ];
    assert_breaks("play-patrol", (&now, &before), &cases);
}

#[test]
fn the_candle_needs_a_close_snuffed_candle_and_its_notice() {
    let snuffed = Shot {
        notice: Some("Psst. Out it goes.".into()),
        lights: vec![(LightKind::Candle, false, 2.9)],
        ..empty()
    };
    let with = |light: (LightKind, bool, f32)| Shot {
        lights: vec![light],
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
        ("still lit", with((LightKind::Candle, true, 2.9))),
        ("a torch", with((LightKind::Torch, false, 2.9))),
        ("too far", with((LightKind::Candle, false, 3.0))),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-candle", (&snuffed, &snuffed), &cases);
}

#[test]
fn the_warehouse_needs_its_mission_a_lit_torch_and_a_calm_guard() {
    let watch = Shot {
        mission: "warehouse".into(),
        lights: vec![(LightKind::Torch, true, 20.0)],
        guards: vec![guard("Sigrun")],
        ..empty()
    };
    let cases = [
        (
            "another mission",
            Shot {
                mission: "mansion".into(),
                ..watch.clone()
            },
        ),
        (
            "the torch is out",
            Shot {
                lights: vec![(LightKind::Torch, false, 20.0)],
                ..watch.clone()
            },
        ),
        (
            "only a brazier",
            Shot {
                lights: vec![(LightKind::Brazier, true, 20.0)],
                ..watch.clone()
            },
        ),
        (
            "no guard",
            Shot {
                guards: Vec::new(),
                ..watch.clone()
            },
        ),
        (
            "an alerted guard",
            Shot {
                guards: vec![Seen {
                    state: AwarenessState::Alerted,
                    ..guard("Sigrun")
                }],
                ..watch.clone()
            },
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-warehouse", (&watch, &watch), &cases);
}

#[test]
fn the_kitchen_needs_its_floor_a_burning_hearth_and_ottilie() {
    let kitchen = Shot {
        feet: Vec3::new(8.0, 0.0, 4.0),
        lights: vec![(LightKind::Brazier, true, 4.0)],
        guards: vec![guard("Ottilie")],
        ..empty()
    };
    let at = |x: f32, z: f32| Shot {
        feet: Vec3::new(x, 0.0, z),
        ..kitchen.clone()
    };
    for corner in [at(3.5, 0.5), at(11.5, 7.5)] {
        assert_eq!(event("play-kitchen", &corner, &corner), Ok(()));
    }
    let cases = [
        ("west of the kitchen", at(3.4, 4.0)),
        ("east of the kitchen", at(11.6, 4.0)),
        ("south of the kitchen", at(8.0, 0.4)),
        ("north of the kitchen", at(8.0, 7.6)),
        (
            "the hearth is out",
            Shot {
                lights: vec![(LightKind::Brazier, false, 4.0)],
                ..kitchen.clone()
            },
        ),
        (
            "only a torch",
            Shot {
                lights: vec![(LightKind::Torch, true, 4.0)],
                ..kitchen.clone()
            },
        ),
        (
            "another servant",
            Shot {
                guards: vec![guard("Gustav")],
                ..kitchen.clone()
            },
        ),
    ]
    .map(|(why, shot)| (why, shot.clone(), shot));
    assert_breaks("play-kitchen", (&kitchen, &kitchen), &cases);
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
