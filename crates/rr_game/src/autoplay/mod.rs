// SPDX-License-Identifier: GPL-3.0-or-later
//! The scripted player behind `--autoplay`.
//!
//! The bot plays the tutorial, the mansion and the warehouse through
//! [`VirtualInput`], the same action layer the keyboard and mouse feed, so
//! the game cannot tell it from a person. Each frame it looks at the world
//! the way a player would (where it stands, what the interaction prompt
//! offers, where the guards walk and which way they face) and works through
//! a fixed plan of small [`Task`]s: walk somewhere, use something, wait for
//! a guard to turn away, climb, shoot. Waiting on what it sees instead of
//! counting frames keeps the run stable. The plan of each level comes from
//! [`plan_for`]; the mission routes live in [`routes`].
//!
//! The bot only plays while the level is on screen, so a run can start in
//! the main menu and hand over once a mission begins. In the tutorial it
//! quicksaves and quickloads once on the way. When the mission is complete,
//! the player dies or the time limit passes, it prints one result line and
//! records the [`Outcome`]; the run driver turns that into the exit code.
//! Every change of tutorial lesson is printed with its frame number, so
//! recorded runs can be cut into clips.

pub mod routes;

use crate::flow::Screen;
use crate::guards::{GuardBrain, GuardInfo, Nav, yaw_towards};
use crate::hud::Notice;
use crate::input::{Action, InputBindings, VirtualInput};
use crate::interact::{Dummy, Focus, Mission, PlayerInventory, YardState};
use crate::level::GameLight;
use crate::level::blueprint::LevelLayout;
use crate::mission_level::SelectedMission;
use crate::nav::NavGrid;
use crate::player::{Phase, PlayerState};
use crate::tutorial::{Tutorial, clock};
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_core::inventory::ArrowKind;
use rr_core::mission::{MissionState, TutorialStep, mission_reward};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

/// Frames the bot may take before the run counts as timed out (eight
/// minutes of game time at 60 frames per second).
pub const FRAME_LIMIT: u32 = 60 * 60 * 8;
/// Frames the bot waits outside a level (menus, briefing) before the run
/// fails: two minutes of game time.
pub const IDLE_LIMIT: u32 = 60 * 60 * 2;
/// Distance at which a waypoint counts as reached, in metres.
pub const ARRIVE: f32 = 0.3;
/// Largest aim error before using or shooting, in radians.
pub const AIM_TOLERANCE: f32 = 0.03;
/// Frames the bow is held drawn before release.
pub const DRAW_FRAMES: u32 = 60;
/// Frames to wait after a shot before judging it.
pub const SETTLE_FRAMES: u32 = 45;
/// Frames between two jump or swing presses.
pub const RETRY_FRAMES: u32 = 45;
/// Arrow speed at full draw, used to aim above far targets.
pub const ARROW_SPEED: f32 = 50.0;
/// A distance beyond every level, for open sides of a [`Cond::Within`] box.
pub const FAR: f32 = 1.0e4;
/// View yaw facing east (+X).
pub const EAST: f32 = -FRAC_PI_2;
/// View yaw facing west (-X).
pub const WEST: f32 = FRAC_PI_2;
/// View yaw facing north (-Z).
pub const NORTH: f32 = 0.0;
/// View yaw facing south (+Z).
pub const SOUTH: f32 = PI;
/// Notice shown after a successful quickload.
pub const RELOADED: &str = "Quickloaded.";

/// How to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    /// Walk upright.
    Walk,
    /// Run.
    Sprint,
    /// Crouch-walk.
    Sneak,
}

/// Something the bot waits to see.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cond {
    /// The lesson is finished.
    LessonDone(TutorialStep),
    /// The named guard walks along `toward` (a level direction), is past
    /// `past` measured along it, and is not hunting anyone. A guard the
    /// bot cannot see (absent or out of the level) counts as gone.
    GuardGoing {
        /// The guard's name.
        name: &'static str,
        /// Direction of travel on the ground (x, z), unit length.
        toward: Vec2,
        /// Distance along `toward` from the origin the guard has passed.
        past: f32,
    },
    /// The player stands on something with the feet inside the box.
    Within {
        /// Lowest corner.
        min: Vec3,
        /// Highest corner.
        max: Vec3,
    },
    /// The feet are higher than this, standing or hanging on a ladder.
    Higher(f32),
    /// The item with this id was taken.
    Has(&'static str),
    /// At least this many straw targets were hit.
    TargetsHit(usize),
    /// No burning light within half a metre of this point.
    LightOut(Vec3),
    /// This notice is on screen.
    Notice(&'static str),
    /// The named guard walks his round: not suspicious, investigating or
    /// hunting anyone. A guard the bot cannot see counts as calm.
    Calm(&'static str),
    /// The named guard heard or saw something and looks into it, but
    /// hunts nobody. A guard the bot cannot see looks for nothing.
    Looking(&'static str),
    /// The training dummy lies on the ground.
    DummyDown,
}

/// One step of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Task {
    /// Walk to a point along the navigation grid.
    Go {
        /// Destination (feet).
        to: Vec3,
        /// How to move.
        gait: Gait,
    },
    /// Walk straight to a point, ignoring the grid (tunnel, rampart).
    Straight {
        /// Destination (feet).
        to: Vec3,
        /// How to move.
        gait: Gait,
    },
    /// Aim at a point and press interact once the prompt contains `label`.
    Use {
        /// Point to look at.
        at: Vec3,
        /// Lower-case text the prompt must contain.
        label: &'static str,
    },
    /// Aim at a point and, once the prompt contains `label`, hold
    /// interact for `frames` frames (a chest eased open).
    HoldUse {
        /// Point to look at.
        at: Vec3,
        /// Lower-case text the prompt must contain.
        label: &'static str,
        /// Frames to keep the key down.
        frames: u32,
    },
    /// Aim at a point and throw a piece of meat towards it.
    Throw {
        /// Point to throw at.
        at: Vec3,
    },
    /// Press an action for one frame.
    Press(Action),
    /// Do nothing for some frames.
    Wait(u32),
    /// Do nothing until the condition holds.
    Until(Cond),
    /// Walk towards `to` jumping until standing at its height.
    Jump {
        /// Top of the obstacle.
        to: Vec3,
    },
    /// Face `yaw` with a level gaze and hold `keys` until the condition
    /// holds: climbing a ladder, ivy or a tree, walking a bough.
    Hold {
        /// View yaw (0 looks north, -Z).
        yaw: f32,
        /// Actions to hold.
        keys: &'static [Action],
        /// When to stop.
        until: Cond,
    },
    /// Turn the arrow selection to this kind.
    Arrow(ArrowKind),
    /// Draw, aim at `at` and loose until the condition holds.
    Shoot {
        /// Point to hit.
        at: Vec3,
        /// When to stop shooting.
        until: Cond,
    },
    /// Keep crouching (`true`) or stand up (`false`) from now on, except
    /// while sprinting.
    Crouch(bool),
    /// Aim at `at` and swing until the condition holds.
    Melee {
        /// Point to hit.
        at: Vec3,
        /// When to stop swinging.
        until: Cond,
    },
}

/// What the bot sees of Gerald.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sighting {
    /// Feet position.
    pub feet: Vec3,
    /// Facing direction.
    pub facing: Vec3,
    /// Hunting the player.
    pub alert: bool,
    /// Walking his round, with nothing on his mind.
    pub calm: bool,
}

/// What the bot sees this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// Feet position.
    pub feet: Vec3,
    /// Eye position.
    pub eye: Vec3,
    /// View yaw.
    pub yaw: f32,
    /// View pitch.
    pub pitch: f32,
    /// Standing on something.
    pub grounded: bool,
    /// Index of the current lesson.
    pub lesson: usize,
    /// The guards in the level, by name.
    pub guards: Vec<(String, Sighting)>,
    /// Interaction prompt text, if any.
    pub focus: Option<String>,
    /// Selected arrow kind.
    pub arrow_kind: ArrowKind,
    /// Straw targets hit.
    pub targets_hit: usize,
    /// Positions of burning lights.
    pub lit: Vec<Vec3>,
    /// Notice on screen.
    pub notice: Option<String>,
    /// The dummy is down.
    pub dummy_down: bool,
    /// Ids of the items taken so far.
    pub collected: Vec<String>,
    /// Mouse sensitivity in radians per pixel.
    pub sensitivity: f32,
}

/// Inputs for one frame and whether the task is finished.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Control {
    /// Actions to hold.
    pub held: Vec<Action>,
    /// Mouse movement in pixels.
    pub look: Vec2,
    /// The task is finished.
    pub done: bool,
}

/// Per-task scratch state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Memory {
    /// Frames spent on the task so far.
    pub frames: u32,
    /// Remaining waypoints of a walk.
    pub path: Option<Vec<Vec3>>,
    /// Frame on which the current press, draw or swing started.
    pub mark: Option<u32>,
}

/// How an autoplay run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The mission is complete.
    Complete,
    /// The player died.
    Died,
    /// The time limit passed.
    TimedOut,
}

/// The bot and its progress.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Autoplay {
    /// The plan (built from the level on its first frame).
    pub plan: Vec<Task>,
    /// Index of the current task.
    pub index: usize,
    /// Scratch state of the current task.
    pub memory: Memory,
    /// Frames played.
    pub frames: u32,
    /// Frames waited outside a level.
    pub idle: u32,
    /// A quickload was seen to succeed.
    pub reloaded: bool,
    /// How the run ended, once it has.
    pub outcome: Option<Outcome>,
    /// The printed result line.
    pub line: Option<String>,
    /// Crouching between moves, set by [`Task::Crouch`].
    pub crouched: bool,
    /// The lesson seen on the last frame, for the lesson log.
    pub lesson: Option<usize>,
    /// The mission the plan was built for.
    pub mission: Option<MissionId>,
    /// The run was told to quit: the bot presses nothing more and gives no
    /// verdict (BUG-003).
    pub stopped: bool,
}

impl Autoplay {
    /// `Some(true)` once the mission is complete, `Some(false)` after a
    /// death or timeout, `None` while the bot still plays.
    pub fn verdict(&self) -> Option<bool> {
        self.outcome.map(|o| o == Outcome::Complete)
    }
}

/// Angle wrapped into `-PI..PI`.
pub fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Mouse movement that turns the view from (`yaw`, `pitch`) to the given
/// angles, for a sensitivity of `s` radians per pixel.
pub fn look_delta(yaw: f32, pitch: f32, to_yaw: f32, to_pitch: f32, s: f32) -> Vec2 {
    Vec2::new(-wrap(to_yaw - yaw) / s, -(to_pitch - pitch) / s)
}

/// Mouse movement that aims the eye at `point`, and the current aim error.
pub fn aim_at(view: &View, point: Vec3) -> (Vec2, f32) {
    let d = point - view.eye;
    let to_yaw = yaw_towards(d);
    let to_pitch = d.y.atan2(d.xz().length());
    let error = wrap(to_yaw - view.yaw)
        .abs()
        .max((to_pitch - view.pitch).abs());
    (
        look_delta(view.yaw, view.pitch, to_yaw, to_pitch, view.sensitivity),
        error,
    )
}

/// Mouse movement that turns towards `point` with a level gaze.
pub fn head_for(view: &View, point: Vec3) -> Vec2 {
    look_delta(
        view.yaw,
        view.pitch,
        yaw_towards(point - view.feet),
        0.0,
        view.sensitivity,
    )
}

/// Keys held for a gait while moving forward.
pub fn gait_keys(gait: Gait) -> Vec<Action> {
    match gait {
        Gait::Walk => vec![Action::Forward],
        Gait::Sprint => vec![Action::Forward, Action::Sprint],
        Gait::Sneak => vec![Action::Forward, Action::Crouch],
    }
}

/// Adds a held crouch to `held` when the bot keeps low, unless it sprints.
pub fn with_stance(mut held: Vec<Action>, crouched: bool) -> Vec<Action> {
    if crouched && !held.contains(&Action::Sprint) && !held.contains(&Action::Crouch) {
        held.push(Action::Crouch);
    }
    held
}

/// Point to aim at so an arrow at [`ARROW_SPEED`] drops onto `target`.
pub fn lead(eye: Vec3, target: Vec3) -> Vec3 {
    let t = eye.distance(target) / ARROW_SPEED;
    target + Vec3::Y * (0.5 * crate::arrows::GRAVITY * t * t)
}

/// True when the condition holds in `view`.
pub fn holds(cond: Cond, view: &View) -> bool {
    match cond {
        Cond::LessonDone(step) => {
            let index = TutorialStep::ALL
                .iter()
                .position(|s| *s == step)
                .unwrap_or(usize::MAX);
            view.lesson > index
        }
        Cond::GuardGoing { name, toward, past } => view
            .guards
            .iter()
            .find(|(n, _)| n == name)
            .is_none_or(|(_, g)| {
                !g.alert && g.facing.xz().dot(toward) > 0.3 && g.feet.xz().dot(toward) > past
            }),
        Cond::Within { min, max } => {
            view.grounded && view.feet.cmpge(min).all() && view.feet.cmple(max).all()
        }
        Cond::Higher(y) => view.feet.y > y,
        Cond::Has(id) => view.collected.iter().any(|c| c == id),
        Cond::TargetsHit(n) => view.targets_hit >= n,
        Cond::LightOut(at) => !view.lit.iter().any(|p| p.distance(at) < 0.5),
        Cond::Notice(text) => view.notice.as_deref() == Some(text),
        Cond::Calm(name) => view
            .guards
            .iter()
            .find(|(n, _)| n == name)
            .is_none_or(|(_, g)| g.calm),
        Cond::Looking(name) => view
            .guards
            .iter()
            .find(|(n, _)| n == name)
            .is_some_and(|(_, g)| !g.calm && !g.alert),
        Cond::DummyDown => view.dummy_down,
    }
}

fn moving(view: &View, goal: Vec3, gait: Gait) -> Control {
    Control {
        held: gait_keys(gait),
        look: head_for(view, goal),
        done: false,
    }
}

fn finished() -> Control {
    Control {
        done: true,
        ..Control::default()
    }
}

fn walk(view: &View, mem: &mut Memory, to: Vec3, gait: Gait, nav: Option<&NavGrid>) -> Control {
    let path = mem.path.get_or_insert_with(|| {
        nav.and_then(|n| n.find_path(view.feet, to))
            .unwrap_or_else(|| vec![to])
    });
    while path.len() > 1 && view.feet.xz().distance(path[0].xz()) < ARRIVE {
        path.remove(0);
    }
    let goal = path[0];
    if path.len() == 1 && view.feet.xz().distance(goal.xz()) < ARRIVE {
        return finished();
    }
    moving(view, goal, gait)
}

fn shoot(view: &View, mem: &mut Memory, at: Vec3, until: Cond) -> Control {
    let (look, error) = aim_at(view, lead(view.eye, at));
    let Some(start) = mem.mark else {
        if holds(until, view) {
            return finished();
        }
        let held = if error < AIM_TOLERANCE {
            mem.mark = Some(mem.frames);
            vec![Action::Primary]
        } else {
            Vec::new()
        };
        return Control {
            held,
            look,
            done: false,
        };
    };
    let since = mem.frames - start;
    if since >= DRAW_FRAMES + SETTLE_FRAMES {
        mem.mark = None;
    }
    let held = if since < DRAW_FRAMES {
        vec![Action::Primary]
    } else {
        Vec::new()
    };
    Control {
        held,
        look,
        done: false,
    }
}

/// Aims at `at` and, once on target and `ready`, presses `action` for
/// one frame; finished on the frame after the press.
fn aimed_press(view: &View, mem: &mut Memory, at: Vec3, ready: bool, action: Action) -> Control {
    let (look, error) = aim_at(view, at);
    if mem.mark.is_some() {
        finished()
    } else if error < AIM_TOLERANCE && ready {
        mem.mark = Some(mem.frames);
        Control {
            held: vec![action],
            look,
            done: false,
        }
    } else {
        Control {
            look,
            ..Control::default()
        }
    }
}

/// Plays one frame of a task.
pub fn tick(task: Task, view: &View, mem: &mut Memory, nav: Option<&NavGrid>) -> Control {
    let control = match task {
        Task::Go { to, gait } => walk(view, mem, to, gait, nav),
        Task::Straight { to, gait } => {
            if view.feet.xz().distance(to.xz()) < ARRIVE {
                finished()
            } else {
                moving(view, to, gait)
            }
        }
        Task::Use { at, label } => {
            let offered = view
                .focus
                .as_deref()
                .is_some_and(|f| f.to_lowercase().contains(label));
            aimed_press(view, mem, at, offered, Action::Interact)
        }
        Task::Throw { at } => aimed_press(view, mem, at, true, Action::ThrowMeat),
        Task::HoldUse { at, label, frames } => {
            let (look, error) = aim_at(view, at);
            let offered = view
                .focus
                .as_deref()
                .is_some_and(|f| f.to_lowercase().contains(label));
            let start = mem
                .mark
                .or((error < AIM_TOLERANCE && offered).then_some(mem.frames));
            mem.mark = start;
            let holding = start.is_some_and(|s| mem.frames - s < frames);
            Control {
                held: if holding {
                    vec![Action::Interact]
                } else {
                    Vec::new()
                },
                look,
                done: start.is_some() && !holding,
            }
        }
        Task::Press(action) => {
            if mem.frames == 0 {
                Control {
                    held: vec![action],
                    ..Control::default()
                }
            } else {
                finished()
            }
        }
        Task::Wait(frames) => Control {
            done: mem.frames >= frames,
            ..Control::default()
        },
        Task::Until(cond) => Control {
            done: holds(cond, view),
            ..Control::default()
        },
        Task::Jump { to } => {
            if view.grounded && view.feet.y > to.y - 0.1 {
                finished()
            } else {
                let mut held = vec![Action::Forward];
                if mem.frames.is_multiple_of(RETRY_FRAMES) {
                    held.push(Action::Jump);
                }
                Control {
                    held,
                    look: head_for(view, to),
                    done: false,
                }
            }
        }
        Task::Hold { yaw, keys, until } => {
            if holds(until, view) {
                finished()
            } else {
                Control {
                    held: keys.to_vec(),
                    look: look_delta(view.yaw, view.pitch, yaw, 0.0, view.sensitivity),
                    done: false,
                }
            }
        }
        Task::Arrow(kind) => {
            if view.arrow_kind == kind {
                finished()
            } else {
                let held = if mem.frames.is_multiple_of(2) {
                    vec![Action::NextArrow]
                } else {
                    Vec::new()
                };
                Control {
                    held,
                    ..Control::default()
                }
            }
        }
        Task::Shoot { at, until } => shoot(view, mem, at, until),
        Task::Crouch(_) => finished(),
        Task::Melee { at, until } => {
            let (look, error) = aim_at(view, at);
            let swing =
                error < AIM_TOLERANCE && mem.mark.is_none_or(|m| mem.frames - m >= RETRY_FRAMES);
            let held = if holds(until, view) {
                return finished();
            } else if swing {
                mem.mark = Some(mem.frames);
                vec![Action::Primary]
            } else {
                Vec::new()
            };
            Control {
                held,
                look,
                done: false,
            }
        }
    };
    mem.frames += 1;
    control
}

/// Gerald walks east past `x` (`east`), or west past `-x` (`past` is
/// measured along his heading).
fn gerald(east: bool, past: f32) -> Cond {
    Cond::GuardGoing {
        name: "Gerald",
        toward: if east { Vec2::X } else { Vec2::NEG_X },
        past,
    }
}

/// The documented route the bot takes through a mission, by its id in
/// the level data (`RouteDef::id`); `None` takes the level's quiet route,
/// the one the built game plays with `--autoplay`. The tests set it to
/// play the other routes of the mission design.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutoplayRoute(pub Option<&'static str>);

/// The plan of a level: the yard lessons or a mission route. A route the
/// mission has no plan for falls back to its quiet route.
pub fn plan_for(mission: MissionId, route: Option<&str>, layout: &LevelLayout) -> Vec<Task> {
    match (mission, route) {
        (MissionId::Tutorial, _) => tutorial(layout),
        (MissionId::Mansion, Some("service_kitchen")) => routes::kitchen_door(layout),
        (MissionId::Mansion, _) => routes::mansion(layout),
        (MissionId::Warehouse, _) => routes::warehouse(layout),
    }
}

/// The route through the yard, lesson by lesson.
pub fn tutorial(layout: &LevelLayout) -> Vec<Task> {
    let v = Vec3::new;
    let spot = |id: &str| layout.spot(id).unwrap_or(Vec3::ZERO);
    let target = |i: usize| layout.targets.get(i).copied().unwrap_or(Vec3::ZERO);
    let go = |x, z, gait| Task::Go {
        to: v(x, 0.0, z),
        gait,
    };
    let straight = |x, y, z, gait| Task::Straight {
        to: v(x, y, z),
        gait,
    };
    let lesson = |s| Task::Until(Cond::LessonDone(s));
    // Flames of the two gate torches, and where to splash them: the wall
    // under the left one, the west face of the gate post beside the right one.
    let left_flame = v(-2.6, 3.04, 14.8);
    let right_flame = v(2.6, 3.04, 14.8);
    let left_splash = v(-2.6, 2.75, 15.0);
    let right_splash = v(1.8, 3.0, 14.95);
    // Where to wait for Gerald: far enough from the end of his beat that a
    // crouching thief in moonlight stays a shadow, outside the braziers.
    let hide = (-9.5, 14.2);
    // Where the spoon is in arm's length, west of the trough.
    let reach_spoon = (-6.3, 13.6);
    // Benedikt's chest by the north wall of the shed.
    let chest = rr_core::campaign::chests(rr_core::campaign::MissionId::Tutorial)
        .first()
        .map_or(Vec3::ZERO, |c| crate::bridge::vec3(c.base()));
    vec![
        Task::Wait(20),
        // Ease Benedikt's chest open (held, so nobody hears it) and empty it.
        go(chest.x, chest.z + 1.3, Gait::Walk),
        Task::HoldUse {
            at: chest + Vec3::Y * 0.5,
            label: "open benedikt",
            frames: 40,
        },
        Task::Use {
            at: chest + Vec3::Y * 0.4,
            label: "take",
        },
        Task::Wait(10),
        Task::Use {
            at: chest + Vec3::Y * 0.4,
            label: "take",
        },
        // Out of the shed, look around and run.
        go(-16.4, -10.4, Gait::Walk),
        Task::Use {
            at: v(-16.4, 1.1, -8.96),
            label: "open",
        },
        go(-16.3, -7.2, Gait::Walk),
        go(-13.5, -7.8, Gait::Walk),
        lesson(TutorialStep::LookAndMove),
        go(-8.0, -7.5, Gait::Sprint),
        go(-4.0, -5.0, Gait::Sprint),
        go(-6.0, -3.0, Gait::Sprint),
        lesson(TutorialStep::Sprint),
        // Crouch through the tunnel.
        go(-6.0, -2.4, Gait::Walk),
        straight(-6.0, 0.0, 2.4, Gait::Sneak),
        lesson(TutorialStep::CrouchUnder),
        straight(-6.0, 0.0, 3.2, Gait::Sneak),
        // Onto the low crate while Gerald walks away east.
        Task::Until(gerald(true, 7.0)),
        go(2.5, -5.5, Gait::Walk),
        Task::Jump {
            to: v(2.5, 0.9, -7.0),
        },
        lesson(TutorialStep::JumpObstacle),
        straight(2.5, 0.0, -4.8, Gait::Walk),
        // Along the cobbles to the ladder and up.
        go(6.0, 2.5, Gait::Walk),
        go(16.3, 0.0, Gait::Walk),
        Task::Hold {
            yaw: EAST,
            keys: &[Action::Forward],
            until: Cond::Within {
                min: v(18.2, 3.9, -FAR),
                max: Vec3::splat(FAR),
            },
        },
        lesson(TutorialStep::ClimbLadder),
        // Pinch the candle, pocket the purse.
        straight(18.6, 4.0, -1.0, Gait::Walk),
        straight(18.7, 4.0, -4.9, Gait::Walk),
        Task::Use {
            at: v(19.2, 4.55, -6.0),
            label: "pinch",
        },
        lesson(TutorialStep::DouseLight),
        straight(18.3, 4.0, -6.2, Gait::Walk),
        Task::Use {
            at: spot("coin_purse"),
            label: "coin purse",
        },
        // Back down and past Gerald while he walks west.
        straight(18.3, 4.0, -0.4, Gait::Walk),
        straight(18.3, 4.0, 0.0, Gait::Walk),
        Task::Hold {
            yaw: EAST,
            keys: &[Action::Back],
            until: Cond::Within {
                min: Vec3::splat(-FAR),
                max: v(16.6, 0.1, FAR),
            },
        },
        Task::Until(gerald(false, -9.0)),
        straight(16.5, 0.0, -1.0, Gait::Sneak),
        straight(16.4, 0.0, -12.0, Gait::Sneak),
        lesson(TutorialStep::SneakPastGuard),
        // Bow and quiver.
        straight(16.3, 0.0, -12.9, Gait::Walk),
        // The quiver lies in front of the bow, so it is taken first.
        Task::Use {
            at: spot("quiver"),
            label: "quiver",
        },
        Task::Use {
            at: spot("bow"),
            label: "bow",
        },
        lesson(TutorialStep::PickUpBow),
        // Two straw targets.
        Task::Press(Action::Slot3),
        Task::Arrow(ArrowKind::Broadhead),
        go(14.5, -8.0, Gait::Walk),
        Task::Shoot {
            at: target(2),
            until: Cond::TargetsHit(1),
        },
        go(11.5, -8.0, Gait::Walk),
        Task::Shoot {
            at: target(1),
            until: Cond::TargetsHit(2),
        },
        lesson(TutorialStep::ShootTarget),
        // Save and load once, half way.
        Task::Press(Action::QuickSave),
        Task::Until(Cond::Notice("Quicksaved.")),
        Task::Press(Action::QuickLoad),
        Task::Until(Cond::Notice(RELOADED)),
        // The dummy, from behind: 1.1 m from it, so the cosh (1.5 m)
        // reaches it wherever the bot stops (combat design 4.2, Q61).
        Task::Press(Action::Slot1),
        go(5.0, -13.1, Gait::Walk),
        Task::Melee {
            at: layout.dummy + Vec3::Y * 1.2,
            until: Cond::DummyDown,
        },
        lesson(TutorialStep::Blackjack),
        // Water arrows for the gate torches, from the dark west of the gate.
        Task::Press(Action::Slot3),
        Task::Arrow(ArrowKind::Water),
        go(-3.0, -8.0, Gait::Walk),
        go(-9.0, -3.0, Gait::Walk),
        Task::Until(gerald(true, 2.0)),
        go(-8.5, 9.0, Gait::Walk),
        Task::Crouch(true),
        go(hide.0, hide.1, Gait::Sneak),
        Task::Shoot {
            at: left_splash,
            until: Cond::LightOut(left_flame),
        },
        Task::Shoot {
            at: right_splash,
            until: Cond::LightOut(right_flame),
        },
        // The spoon, then out of the gate while Gerald looks east.
        Task::Until(gerald(true, 2.0)),
        go(reach_spoon.0, reach_spoon.1, Gait::Sneak),
        Task::Use {
            at: spot("lucky_spoon"),
            label: "spoon",
        },
        Task::Crouch(false),
        go(0.0, 14.0, Gait::Walk),
    ]
}

/// Where the run stands, for a failure line: the tutorial lesson, or the
/// task number on a mission route.
pub fn stage_name(lesson: usize, task: usize) -> String {
    TutorialStep::ALL.get(lesson).map_or_else(
        || format!("task {task}"),
        |s| format!("lesson \"{}\"", s.title()),
    )
}

/// The one-line result printed at the end of a run.
pub fn result_line(
    outcome: Outcome,
    id: MissionId,
    mission: &MissionState,
    stage: &str,
    reloaded: bool,
    task: Option<&Task>,
) -> String {
    match outcome {
        Outcome::Complete => format!(
            "autoplay: mission complete | mission {id} | time {} | loot {} coins | reward {} coins | alarms {} | quickload {}",
            clock(mission.elapsed),
            mission.loot_collected,
            mission_reward(mission),
            mission.alarms_raised,
            if reloaded { "ok" } else { "not seen" },
        ),
        Outcome::Died => format!(
            "autoplay: FAILED | mission {id} | the player died during {stage} at {}",
            clock(mission.elapsed)
        ),
        Outcome::TimedOut => {
            format!("autoplay: FAILED | mission {id} | timed out during {stage} on task {task:?}")
        }
    }
}

/// The line printed when the tutorial moves on to another lesson (or
/// finishes the last one), with the app frame it happened on.
pub fn lesson_line(frame: u32, lesson: usize) -> String {
    let name = TutorialStep::ALL
        .get(lesson)
        .map_or("all lessons done", |s| s.title());
    format!("autoplay: frame {frame} | lesson {lesson} \"{name}\"")
}

/// Collects what the bot sees.
pub fn look_around(world: &mut World) -> View {
    let state = *world.resource::<PlayerState>();
    let guards = world
        .query::<(&GuardBrain, &GuardInfo)>()
        .iter(world)
        .map(|(brain, info)| {
            let eye = crate::bridge::vec3(brain.0.pos);
            (
                info.name.clone(),
                Sighting {
                    feet: eye - (crate::guards::eye_of(Vec3::ZERO, info)),
                    facing: crate::bridge::vec3(brain.0.facing),
                    alert: brain.0.state.is_alert(),
                    calm: brain.0.state == rr_core::ai::AwarenessState::Routine,
                },
            )
        })
        .collect();
    let lit = world
        .query::<(&Transform, &GameLight)>()
        .iter(world)
        .filter(|(_, l)| l.lit)
        .map(|(t, _)| t.translation)
        .collect();
    let dummy_down = world.query::<&Dummy>().iter(world).any(|d| d.down);
    let inventory = &world.resource::<PlayerInventory>().0;
    let yard = world.resource::<YardState>();
    View {
        feet: state.position(),
        eye: state.position() + Vec3::Y * state.eye_height,
        yaw: state.yaw,
        pitch: state.pitch,
        grounded: state.grounded(),
        lesson: world.resource::<Tutorial>().0.step_index,
        guards,
        focus: world.resource::<Focus>().label.clone(),
        arrow_kind: inventory.arrow_kind,
        targets_hit: yard.targets_hit.len(),
        lit,
        notice: world
            .get_resource::<Notice>()
            .filter(|n| n.left > 0.0)
            .map(|n| n.text.clone()),
        dummy_down,
        collected: yard.collected.iter().cloned().collect(),
        sensitivity: world.resource::<InputBindings>().mouse_sensitivity,
    }
}

/// Ends the run: records the outcome, prints the line, lets go of the keys.
fn finish(world: &mut World, bot: &mut Autoplay, outcome: Outcome) {
    let lesson = world.resource::<Tutorial>().0.step_index;
    let line = result_line(
        outcome,
        world.resource::<SelectedMission>().0,
        &world.resource::<Mission>().0,
        &stage_name(lesson, bot.index),
        bot.reloaded,
        bot.plan.get(bot.index),
    );
    crate::cli::stdout_line(&line);
    bot.line = Some(line);
    bot.outcome = Some(outcome);
    world.resource_mut::<VirtualInput>().release_all();
}

/// The lessons to log when the bot saw lesson `last` on the previous
/// frame and sees `now`: each lesson reached, in order. A lesson done
/// early is jumped over and still gets its line, so the log always has one
/// line per lesson. A quickload back to an earlier lesson logs that one.
pub fn lessons_to_log(last: Option<usize>, now: usize) -> Vec<usize> {
    match last {
        Some(last) if last < now => (last + 1..=now).collect(),
        Some(last) if last == now => Vec::new(),
        _ => vec![now],
    }
}

/// Prints a lesson log line for each lesson reached since the last frame.
fn log_lesson(world: &World, bot: &mut Autoplay, lesson: usize) {
    if world.resource::<SelectedMission>().0 != MissionId::Tutorial {
        return;
    }
    let frame = world.get_resource::<FrameCount>().map_or(0, |f| f.0);
    for reached in lessons_to_log(bot.lesson, lesson) {
        crate::cli::stdout_line(&lesson_line(frame, reached));
    }
    bot.lesson = Some(lesson);
}

/// Counts a frame spent outside the level (a menu or a briefing). A run
/// that never gets to a level fails once [`IDLE_LIMIT`] is reached, so it
/// cannot hang forever.
fn wait_outside(world: &mut World, screen: Screen) {
    world.resource_scope(|world, mut bot: Mut<Autoplay>| {
        if bot.outcome.is_some() {
            return;
        }
        bot.idle += 1;
        if bot.idle < IDLE_LIMIT {
            return;
        }
        let line = format!(
            "autoplay: FAILED | mission {} | timed out in the {} before a level started",
            world.resource::<SelectedMission>().0,
            crate::script::screen_name(screen)
        );
        crate::cli::stdout_line(&line);
        bot.line = Some(line);
        bot.outcome = Some(Outcome::TimedOut);
        world.resource_mut::<VirtualInput>().release_all();
    });
}

/// Plays one frame while the level is on screen.
pub fn drive(world: &mut World) {
    if world.resource::<Autoplay>().stopped {
        return;
    }
    let screen = *world.resource::<Screen>();
    if !screen.is_game() {
        return wait_outside(world, screen);
    }
    world.resource_scope(|world, mut bot: Mut<Autoplay>| {
        if bot.outcome.is_some() {
            return;
        }
        let mission = world.resource::<SelectedMission>().0;
        if bot.mission != Some(mission) {
            // A new job (for example one picked in the menu after a first
            // frame in the default level): start over with its plan.
            *bot = Autoplay {
                plan: plan_for(
                    mission,
                    world.resource::<AutoplayRoute>().0,
                    world.resource::<LevelLayout>(),
                ),
                mission: Some(mission),
                ..Autoplay::default()
            };
        }
        match *world.resource::<Phase>() {
            Phase::Complete => return finish(world, &mut bot, Outcome::Complete),
            Phase::Dead => return finish(world, &mut bot, Outcome::Died),
            Phase::Playing if bot.frames >= FRAME_LIMIT => {
                return finish(world, &mut bot, Outcome::TimedOut);
            }
            Phase::Playing => {}
        }
        bot.frames += 1;
        let view = look_around(world);
        log_lesson(world, &mut bot, view.lesson);
        bot.reloaded |= view.notice.as_deref() == Some(RELOADED);
        let Some(task) = bot.plan.get(bot.index).copied() else {
            world.resource_mut::<VirtualInput>().release_all();
            return;
        };
        let bot = &mut *bot;
        let control = {
            let nav = world.get_resource::<Nav>().map(Nav::ground);
            tick(task, &view, &mut bot.memory, nav)
        };
        if let Task::Crouch(down) = task {
            bot.crouched = down;
        }
        if control.done {
            bot.index += 1;
            bot.memory = Memory::default();
        }
        let held = with_stance(control.held, bot.crouched);
        let mut input = world.resource_mut::<VirtualInput>();
        input.held = held.into_iter().collect();
        input.look = control.look;
    });
}

/// Adds the scripted player. Game time advances by exactly one 60th of a
/// second per frame, so the run plays out the same however fast the
/// machine renders. The player looks and presses his keys at a fixed place
/// in each frame: before the game reads its input, after the level's
/// collision boxes follow the doors, so he sees the world as the last
/// frame left it. Without that place his turn came before or after other
/// systems of `Update` as the schedule happened to order them, and the
/// built game, which adds its frame time diagnostics, played another run
/// than the tests.
#[derive(Debug, Default)]
pub struct AutoplayPlugin;

impl Plugin for AutoplayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Autoplay>()
            .init_resource::<AutoplayRoute>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .add_systems(
                PreUpdate,
                drive
                    .before(crate::input::ReadInput)
                    .after(crate::level::sync_static_world),
            );
    }
}

#[cfg(test)]
mod tests;
