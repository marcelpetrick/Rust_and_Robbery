// SPDX-License-Identifier: GPL-3.0-or-later
//! The scripted player behind `--autoplay`.
//!
//! The bot plays the tutorial through [`VirtualInput`], the same action
//! layer the keyboard and mouse feed, so the game cannot tell it from a
//! person. Each frame it looks at the world the way a player would (where
//! it stands, what the interaction prompt offers, where Gerald walks and
//! which way he faces) and works through a fixed plan of small [`Task`]s:
//! walk somewhere, use something, wait for Gerald to turn away, shoot.
//! Waiting on what it sees instead of counting frames keeps the run stable.
//!
//! On the way it quicksaves and quickloads once. When the mission is
//! complete, the player dies or the time limit passes, it prints one result
//! line and records the [`Outcome`]; the run driver turns that into the
//! exit code.

use crate::guards::{GuardBrain, GuardInfo, Nav, yaw_towards};
use crate::hud::Notice;
use crate::input::{Action, InputBindings, VirtualInput};
use crate::interact::{Dummy, Focus, Mission, PlayerInventory, YardState};
use crate::level::GameLight;
use crate::level::blueprint::LevelLayout;
use crate::nav::NavGrid;
use crate::player::{Phase, PlayerState};
use crate::tutorial::{Tutorial, clock, lesson_name};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::inventory::ArrowKind;
use rr_core::mission::{MissionState, TutorialStep, mission_reward};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

/// Frames the bot may take before the run counts as timed out (eight
/// minutes of game time at 60 frames per second).
pub const FRAME_LIMIT: u32 = 60 * 60 * 8;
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
    /// Gerald walks east (`east`) or west and is past `past_x` that way,
    /// and is not hunting anyone.
    GeraldGoing {
        /// Walking towards +X.
        east: bool,
        /// X coordinate he has passed.
        past_x: f32,
    },
    /// At least this many straw targets were hit.
    TargetsHit(usize),
    /// No burning light within half a metre of this point.
    LightOut(Vec3),
    /// This notice is on screen.
    Notice(&'static str),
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
    Hold {
        /// Point to look at.
        at: Vec3,
        /// Lower-case text the prompt must contain.
        label: &'static str,
        /// Frames to keep the key down.
        frames: u32,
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
    /// Face east and hold forward until standing on the rampart.
    Climb,
    /// Face east and hold back until down the ladder and clear of it.
    Descend,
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
    /// Gerald, if he is in the yard.
    pub gerald: Option<Sighting>,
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
    /// The plan (built from the level on the first frame).
    pub plan: Vec<Task>,
    /// Index of the current task.
    pub index: usize,
    /// Scratch state of the current task.
    pub memory: Memory,
    /// Frames played.
    pub frames: u32,
    /// A quickload was seen to succeed.
    pub reloaded: bool,
    /// How the run ended, once it has.
    pub outcome: Option<Outcome>,
    /// The printed result line.
    pub line: Option<String>,
    /// Crouching between moves, set by [`Task::Crouch`].
    pub crouched: bool,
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
        Cond::GeraldGoing { east, past_x } => view.gerald.is_none_or(|g| {
            let heading = if east { g.facing.x } else { -g.facing.x };
            let beyond = if east {
                g.feet.x > past_x
            } else {
                g.feet.x < past_x
            };
            !g.alert && heading > 0.3 && beyond
        }),
        Cond::TargetsHit(n) => view.targets_hit >= n,
        Cond::LightOut(at) => !view.lit.iter().any(|p| p.distance(at) < 0.5),
        Cond::Notice(text) => view.notice.as_deref() == Some(text),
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
            let (look, error) = aim_at(view, at);
            let offered = view
                .focus
                .as_deref()
                .is_some_and(|f| f.to_lowercase().contains(label));
            if mem.mark.is_some() {
                finished()
            } else if error < AIM_TOLERANCE && offered {
                mem.mark = Some(mem.frames);
                Control {
                    held: vec![Action::Interact],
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
        Task::Hold { at, label, frames } => {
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
        Task::Climb => {
            if view.grounded && view.feet.y > 3.9 && view.feet.x > 18.2 {
                finished()
            } else {
                moving(view, view.feet + Vec3::X * 5.0, Gait::Walk)
            }
        }
        Task::Descend => {
            if mem.frames > 30 && view.grounded && view.feet.y < 0.1 && view.feet.x < 16.6 {
                finished()
            } else {
                Control {
                    held: vec![Action::Back],
                    look: look_delta(view.yaw, view.pitch, -FRAC_PI_2, 0.0, view.sensitivity),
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

/// The route through the yard, lesson by lesson.
pub fn plan(layout: &LevelLayout) -> Vec<Task> {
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
        Task::Hold {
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
        Task::Until(Cond::GeraldGoing {
            east: true,
            past_x: 7.0,
        }),
        go(2.5, -5.5, Gait::Walk),
        Task::Jump {
            to: v(2.5, 0.9, -7.0),
        },
        lesson(TutorialStep::JumpObstacle),
        straight(2.5, 0.0, -4.8, Gait::Walk),
        // Along the cobbles to the ladder and up.
        go(6.0, 2.5, Gait::Walk),
        go(16.3, 0.0, Gait::Walk),
        Task::Climb,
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
        Task::Descend,
        Task::Until(Cond::GeraldGoing {
            east: false,
            past_x: 9.0,
        }),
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
        // The dummy, from behind.
        Task::Press(Action::Slot1),
        go(5.0, -13.3, Gait::Walk),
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
        Task::Until(Cond::GeraldGoing {
            east: true,
            past_x: 2.0,
        }),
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
        Task::Until(Cond::GeraldGoing {
            east: true,
            past_x: 2.0,
        }),
        go(reach_spoon.0, reach_spoon.1, Gait::Sneak),
        Task::Use {
            at: spot("lucky_spoon"),
            label: "spoon",
        },
        Task::Crouch(false),
        go(0.0, 14.0, Gait::Walk),
    ]
}

/// The one-line result printed at the end of a run.
pub fn result_line(
    outcome: Outcome,
    mission: &MissionState,
    lesson: usize,
    reloaded: bool,
    task: Option<&Task>,
) -> String {
    let at = TutorialStep::ALL
        .get(lesson)
        .map_or("none", |s| lesson_name(*s));
    match outcome {
        Outcome::Complete => format!(
            "autoplay: mission complete | time {} | loot {} coins | reward {} coins | alarms {} | quickload {}",
            clock(mission.elapsed),
            mission.loot_collected,
            mission_reward(mission),
            mission.alarms_raised,
            if reloaded { "ok" } else { "not seen" },
        ),
        Outcome::Died => format!(
            "autoplay: FAILED | the player died during lesson \"{at}\" at {}",
            clock(mission.elapsed)
        ),
        Outcome::TimedOut => {
            format!("autoplay: FAILED | timed out during lesson \"{at}\" on task {task:?}")
        }
    }
}

/// Collects what the bot sees.
pub fn look_around(world: &mut World) -> View {
    let state = *world.resource::<PlayerState>();
    let gerald = world
        .query::<(&GuardBrain, &GuardInfo)>()
        .iter(world)
        .find(|(_, info)| info.name == "Gerald")
        .map(|(brain, info)| {
            let eye = crate::bridge::vec3(brain.0.pos);
            Sighting {
                feet: eye - (crate::guards::eye_of(Vec3::ZERO, info)),
                facing: crate::bridge::vec3(brain.0.facing),
                alert: brain.0.state.is_alert(),
            }
        });
    let lit = world
        .query::<(&Transform, &GameLight)>()
        .iter(world)
        .filter(|(_, l)| l.lit)
        .map(|(t, _)| t.translation)
        .collect();
    let dummy_down = world.query::<&Dummy>().iter(world).any(|d| d.down);
    let inventory = &world.resource::<PlayerInventory>().0;
    View {
        feet: state.position(),
        eye: state.position() + Vec3::Y * state.eye_height,
        yaw: state.yaw,
        pitch: state.pitch,
        grounded: state.grounded(),
        lesson: world.resource::<Tutorial>().0.step_index,
        gerald,
        focus: world.resource::<Focus>().label.clone(),
        arrow_kind: inventory.arrow_kind,
        targets_hit: world.resource::<YardState>().targets_hit.len(),
        lit,
        notice: world
            .get_resource::<Notice>()
            .filter(|n| n.left > 0.0)
            .map(|n| n.text.clone()),
        dummy_down,
        sensitivity: world.resource::<InputBindings>().mouse_sensitivity,
    }
}

/// Ends the run: records the outcome, prints the line, lets go of the keys.
fn finish(world: &mut World, bot: &mut Autoplay, outcome: Outcome) {
    let lesson = world.resource::<Tutorial>().0.step_index;
    let line = result_line(
        outcome,
        &world.resource::<Mission>().0,
        lesson,
        bot.reloaded,
        bot.plan.get(bot.index),
    );
    println!("{line}");
    bot.line = Some(line);
    bot.outcome = Some(outcome);
    world.resource_mut::<VirtualInput>().release_all();
}

/// Plays one frame.
pub fn drive(world: &mut World) {
    world.resource_scope(|world, mut bot: Mut<Autoplay>| {
        if bot.outcome.is_some() {
            return;
        }
        if bot.plan.is_empty() {
            bot.plan = plan(world.resource::<LevelLayout>());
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
        bot.reloaded |= view.notice.as_deref() == Some(RELOADED);
        let Some(task) = bot.plan.get(bot.index).copied() else {
            world.resource_mut::<VirtualInput>().release_all();
            return;
        };
        let bot = &mut *bot;
        let control = {
            let nav = world.get_resource::<Nav>().map(|n| &n.0);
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
/// machine renders.
#[derive(Debug, Default)]
pub struct AutoplayPlugin;

impl Plugin for AutoplayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Autoplay>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .add_systems(Update, drive);
    }
}
