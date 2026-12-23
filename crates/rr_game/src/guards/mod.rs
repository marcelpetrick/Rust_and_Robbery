// SPDX-License-Identifier: GPL-3.0-or-later
//! Guards: bodies, senses, the `rr_core` brain, walking and catching.
//!
//! Every fixed tick each conscious guard gets a [`Perception`] built from the
//! world: line of sight through the level occluders, the player's
//! visibility from the stealth bridge, the noises of this tick as heard at
//! the guard, colleagues' alarm calls and bodies in view. The brain's
//! [`GuardOutput`] becomes a walking goal (followed along an A* path on the
//! [`NavGrid`]), a facing, a bark subtitle and alarm or catch events.

pub mod model;

use crate::bridge::{v3, vec3};
use crate::collision::Aabb;
use crate::hud::{SubtitleLine, Subtitles, VoiceId, reading_time};
use crate::level::StaticWorld;
use crate::level::blueprint::LevelLayout;
use crate::nav::{NavGrid, PathSearch};
use crate::player::{Phase, PlayerState};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{Noise, Occluders, PlayerExposure, StealthUpdate, chest};
use crate::vitals::DamagePlayer;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use model::pose::{GLANCE_FADE, boredom, ease_towards};
use model::{Limb, Look};
use rr_core::ai::peg::{PegSide, peg_leg_pace, peg_legs};
use rr_core::ai::{AwarenessState, Guard, GuardId, GuardOutput, GuardParams, Perception, tick};
use rr_core::campaign::layout::{GuardDef, GuardRole};
use rr_core::health::DamageCause;
use rr_core::light::Occlusion;
use rr_core::math::V3;
use rr_core::stealth::{NoiseEvent, perceived_loudness_dyn};
use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};

/// Side of a navigation cell in metres; fine enough for the shed door.
pub const NAV_CELL: f32 = 0.25;
/// Guard body radius for navigation.
pub const NAV_RADIUS: f32 = 0.3;
/// Boxes entirely below this height do not block a guard (floors, rugs).
pub const NAV_LOW: f32 = 0.3;
/// Boxes entirely above this height do not block a guard (roofs, beams).
pub const NAV_HIGH: f32 = 1.8;
/// Damage when a guard catches the player.
pub const CATCH_DAMAGE: f32 = 34.0;
/// Seconds between two catches.
pub const CATCH_COOLDOWN: f32 = 1.5;
/// Turn rate of a guard's body in radians per second.
pub const TURN_RATE: f32 = 4.0;
/// Seconds between path refreshes towards a moving goal.
pub const REPATH_SECONDS: f32 = 0.75;

/// Lines a guard says when it catches the player.
pub const CAUGHT_LINES: [&str; 4] = [
    "Gotcha! ...Oh. I actually got you. What happens now?",
    "Halt! Benedikt said I'm allowed to poke you. A bit.",
    "Caught you! Is that a spoon in your pocket?",
    "Ha! Tag! You're it! ...That is how arrests work, right?",
];

/// The guard brain from `rr_core`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GuardBrain(pub Guard);

/// Name, voice, body and peg leg of a guard.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GuardInfo {
    /// Name shown with its barks.
    pub name: String,
    /// Voice for its mumbling.
    pub voice: VoiceId,
    /// Body and clothes as drawn, before the peg leg: [`GuardInfo::look`]
    /// puts the leg from [`GuardInfo::peg`] in, whatever `body.peg` says.
    pub body: Look,
    /// The wooden leg, if the guard has one (WISH-030). This is the one
    /// record of it: the slower pace, the limp, the tock and the drawn peg
    /// all follow it.
    pub peg: Option<PegSide>,
}

impl GuardInfo {
    /// The side of the body the peg leg is on, if there is one.
    pub fn peg_leg(&self) -> Option<model::Side> {
        self.peg.map(peg_side)
    }

    /// Body, clothes and peg leg, as the guard is drawn and posed.
    pub fn look(&self) -> Look {
        Look {
            peg: self.peg_leg(),
            ..self.body
        }
    }
}

/// Where a guard wants to go and look, from the last brain tick.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct GuardIntent {
    /// Walking goal on the ground.
    pub goal: Option<Vec3>,
    /// Walking speed in m/s.
    pub speed: f32,
    /// Point to look at instead of the walking direction.
    pub face: Option<Vec3>,
}

/// Path following and walk animation state.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct GuardWalk {
    /// Remaining waypoints.
    pub path: Vec<Vec3>,
    /// Goal the path was planned for.
    pub planned_for: Option<Vec3>,
    /// Seconds until the path is refreshed.
    pub repath: f32,
    /// Ticks spent waiting for a turn to plan, oldest request first.
    pub plan_wait: usize,
    /// The planner holds an unfinished search for him. A walk that is
    /// reset (a load or a restart) clears it, and the search is dropped.
    pub searching: bool,
    /// Where he last stood on walkable ground, newest last, about
    /// [`TRAIL_STEP`] apart: the way back when a closing door blocks the
    /// cell under his feet.
    pub trail: VecDeque<Vec3>,
    /// Walk cycle phase in radians.
    pub phase: f32,
    /// Stride amount `0..=1` (0 when standing).
    pub stride: f32,
    /// Seconds spent looking around while standing.
    pub look_time: f32,
}

/// A guard the player is carrying; it does not think or walk.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Carried;

/// The visible body below a guard's root (slumps when unconscious).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct GuardBody {
    /// `0` standing, `1` lying down.
    pub slump: f32,
    /// `0` alert, `1` idle: how much of the idle glance shows. Eased, so
    /// the head comes round smoothly when the guard turns alert.
    pub bored: f32,
}

/// A limb pivot of a guard body.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct LimbPivot {
    /// Which limb.
    pub limb: Limb,
    /// Rest position relative to the body.
    pub rest: Vec3,
}

/// Something a guard did that other systems react to.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardEvent {
    /// A guard raised the alarm.
    Alarm(Entity),
    /// A guard caught the player.
    Caught(Entity),
}

/// Walkable ground for guards.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Nav(pub NavGrid);

/// Seconds until a guard may catch the player again.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct CatchCooldown(pub f32);

/// Alarm calls of the last tick, heard by colleagues this tick.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct AlarmCalls(pub Vec<V3>);

/// Index of the next caught line.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaughtLineIndex(pub usize);

/// Gerald's senses: a trainee who sees less far than a veteran.
pub fn trainee_params() -> GuardParams {
    GuardParams {
        view_distance: 12.0,
        fov_deg: 100.0,
        ..GuardParams::default()
    }
}

/// A navigation grid over the level interior.
pub fn build_nav(interior: Aabb, boxes: &[Aabb]) -> NavGrid {
    NavGrid::build(
        Vec2::new(interior.min.x, interior.min.z),
        Vec2::new(interior.max.x, interior.max.z),
        NAV_CELL,
        boxes,
        NAV_RADIUS,
        NAV_LOW,
        NAV_HIGH,
    )
}

/// Point where a guard's eyes are, for feet at `feet`.
pub fn eye_of(feet: Vec3, info: &GuardInfo) -> Vec3 {
    feet + Vec3::Y * model::eye_height(&info.body)
}

/// Yaw (about +Y) that looks along `dir` (x/z), with 0 facing -Z.
pub fn yaw_towards(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

/// Turns `from` towards `to` by at most `max` radians along the short way.
pub fn turn_towards(from: f32, to: f32, max: f32) -> f32 {
    let diff =
        (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + diff.clamp(-max, max)
}

/// True when `to` is inside the guard's view cone and range, and nothing
/// solid lies between.
pub fn can_see(guard: &Guard, to: V3, occ: &dyn Occlusion) -> bool {
    let d = to - guard.pos;
    let distance = d.len();
    if distance > guard.params.view_distance {
        return false;
    }
    let cos_half = (guard.params.fov_deg.to_radians() * 0.5).cos();
    let dot = guard.facing.normalize().dot(d.normalize());
    dot >= cos_half && !occ.blocked(guard.pos, to)
}

/// Where guards see a body that lies with its feet at `at`.
pub fn lying_body_point(at: Vec3) -> V3 {
    v3(at + Vec3::Y * 0.25)
}

/// Where guards see a body on the shoulder of a player standing at `feet`.
pub fn carried_body_point(feet: Vec3) -> V3 {
    v3(feet + Vec3::Y * 1.2)
}

/// A conscious guard who knows the body at `from` and sees it there or at
/// `to` watched it move: his memory of it moves to `to`, so a body lifted
/// or put down in front of him is no news. A body he does not know stays
/// news, and so does a body moved where he could not see it.
pub fn follow_moved_body(guard: &mut Guard, from: V3, to: V3, occ: &dyn Occlusion) {
    let watched = can_see(guard, from, occ) || can_see(guard, to, occ);
    if watched && !guard.state.is_incapacitated() {
        rr_core::ai::move_known_body(&mut guard.known_bodies, from, to);
    }
}

/// What one guard senses this tick.
#[allow(clippy::too_many_arguments)] // Each argument is a separate sense.
pub fn perceive(
    guard: &Guard,
    player_eye: V3,
    player_chest: V3,
    visibility: f32,
    noises: &[NoiseEvent],
    calls: &[V3],
    bodies: &[V3],
    occ: &dyn Occlusion,
) -> Perception {
    let line_of_sight =
        !occ.blocked(guard.pos, player_eye) || !occ.blocked(guard.pos, player_chest);
    Perception {
        player_pos: player_eye,
        player_visibility: visibility,
        line_of_sight,
        noises: noises
            .iter()
            .map(|n| NoiseEvent {
                loudness: perceived_loudness_dyn(n, guard.pos, occ),
                ..*n
            })
            .collect(),
        allies_calling: calls
            .iter()
            .copied()
            .filter(|c| c.distance(guard.pos) > 0.01)
            .collect(),
        bodies_seen: bodies
            .iter()
            .copied()
            .filter(|b| can_see(guard, *b, occ))
            .collect(),
    }
}

/// Converts a brain output into a walking intent on the ground.
pub fn intent_from(out: &GuardOutput) -> GuardIntent {
    GuardIntent {
        goal: out.desired_move.map(|p| Vec3::new(p.x, 0.0, p.z)),
        speed: out.speed,
        face: out.face.map(vec3),
    }
}

/// Moves `feet` along `path` by `distance`, dropping reached waypoints.
/// Returns the new position.
pub fn follow_path(feet: Vec3, path: &mut Vec<Vec3>, distance: f32) -> Vec3 {
    let mut pos = feet;
    let mut left = distance;
    while left > 0.0 {
        let Some(&next) = path.first() else {
            break;
        };
        let target = Vec3::new(next.x, feet.y, next.z);
        let to = target - pos;
        let len = to.length();
        if len <= left {
            pos = target;
            left -= len;
            path.remove(0);
        } else {
            pos += to / len * left;
            left = 0.0;
        }
    }
    pos
}

/// A subtitle line for a guard.
pub fn guard_line(info: &GuardInfo, text: &str) -> SubtitleLine {
    SubtitleLine::new(&info.name, text, reading_time(text), info.voice)
}

/// Spawns a guard at the first patrol point.
pub fn spawn_guard(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    info: GuardInfo,
    brain: Guard,
) -> Entity {
    let feet = Vec3::new(brain.pos.x, 0.0, brain.pos.z);
    let yaw = yaw_towards(vec3(brain.facing));
    let look = info.look();
    let body = commands
        .spawn((
            GuardBody::default(),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    for limb in Limb::ALL {
        let rest = model::pivot(&look, limb);
        let pivot = commands
            .spawn((
                LimbPivot { limb, rest },
                Transform::from_translation(rest),
                Visibility::default(),
                ChildOf(body),
            ))
            .id();
        model::rig::dress_limb(commands, meshes, materials, body, pivot, &look, limb);
    }
    let root = commands
        .spawn((
            GuardBrain(brain),
            info,
            GuardIntent::default(),
            GuardWalk::default(),
            Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .id();
    commands.entity(body).insert(ChildOf(root));
    root
}

/// Gerald, the trainee, on the archery patrol.
pub fn gerald(layout: &LevelLayout) -> (GuardInfo, Guard) {
    let info = GuardInfo {
        name: "Gerald".to_string(),
        voice: VoiceId::Trainee,
        body: model::GERALD,
        peg: None,
    };
    let start = layout.patrol.first().copied().unwrap_or(Vec3::ZERO);
    let mut brain = Guard::new(
        GuardId(1),
        v3(eye_of(start, &info)),
        layout.patrol.iter().map(|p| v3(*p)).collect(),
        0x006E_7A1D,
    );
    brain.params = trainee_params();
    brain.facing = V3::new(-1.0, 0.0, 0.0);
    (info, brain)
}

/// The side of a body that an `rr_core` peg leg is on.
pub fn peg_side(peg: PegSide) -> model::Side {
    match peg {
        PegSide::Left => model::Side::Left,
        PegSide::Right => model::Side::Right,
    }
}

/// Seed of the mission guards. Guard `i` of the level gets this plus `i`
/// for its brain. Its peg-leg roll uses this mixed with its name (see
/// [`mission_peg_legs`]), the same in every mission.
pub const MISSION_GUARD_SEED: u64 = 0x5EED_0000;

/// The peg legs of a level's guards, in list order: each guard rolls with
/// [`MISSION_GUARD_SEED`] mixed with its name, and a guard walks when its
/// route has more than one point (see [`peg_legs`]).
pub fn mission_peg_legs(guards: &[GuardDef]) -> Vec<Option<PegSide>> {
    let pairs: Vec<(&str, bool)> = guards.iter().map(|g| (g.name, g.route.len() > 1)).collect();
    peg_legs(&pairs, MISSION_GUARD_SEED)
}

/// How far a sleeping guard sees, in metres.
pub const SLEEPER_VIEW: f32 = 1.0;

/// A sleeper who noticed something opens his eyes: from then on he sees as
/// far as any guard. Everybody else keeps the eyes he has.
pub fn wake(guard: &mut Guard) {
    let asleep = (guard.params.view_distance - SLEEPER_VIEW).abs() < f32::EPSILON;
    if asleep && guard.state != AwarenessState::Routine {
        guard.params.view_distance = GuardParams::default().view_distance;
    }
}

/// Name, voice, body and brain of a mission guard from the level data.
/// Guards and patrols wear the sergeant's kit, servants and sleepers the
/// trainee's; a sleeper sees almost nothing until noise wakes it. `peg`
/// is the guard's wooden leg, if it has one (see [`peg_legs`]).
pub fn mission_guard(def: &GuardDef, seed: u64, peg: Option<PegSide>) -> (GuardInfo, Guard, Vec3) {
    let armed = matches!(def.role, GuardRole::Sentry | GuardRole::Patrol);
    let info = GuardInfo {
        name: def.name.to_string(),
        voice: if armed {
            VoiceId::Sergeant
        } else {
            VoiceId::Trainee
        },
        body: if armed { model::OTTOKAR } else { model::GERALD },
        peg,
    };
    let feet = def.route.first().map_or(Vec3::ZERO, |p| vec3(*p));
    let mut brain = Guard::new(def.id, v3(eye_of(feet, &info)), def.route.clone(), seed);
    if def.role == GuardRole::Sleeper {
        brain.params.view_distance = SLEEPER_VIEW;
    }
    (info, brain, feet)
}

/// Spawns the guards of the mission being built, on their routes.
pub fn spawn_mission_guards(
    mut commands: Commands,
    level: Option<Res<crate::mission_level::MissionLevel>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(level) = level else {
        return;
    };
    let pegs = mission_peg_legs(&level.scene.guards);
    for (i, (def, peg)) in level.scene.guards.iter().zip(pegs).enumerate() {
        let (info, brain, feet) = mission_guard(def, MISSION_GUARD_SEED + i as u64, peg);
        let yaw = yaw_towards(vec3(brain.facing));
        let e = spawn_guard(&mut commands, &mut meshes, &mut materials, info, brain);
        // Guards on an upper floor keep their height while they walk.
        commands
            .entity(e)
            .insert(Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)));
    }
}

/// Startup: spawns the guards and the navigation grid.
pub fn spawn_guards(
    mut commands: Commands,
    layout: Res<LevelLayout>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Gerald only drills in the practice yard; a mission layout has no
    // training patrol and brings its own guards.
    if layout.patrol.is_empty() {
        return;
    }
    let (info, brain) = gerald(&layout);
    spawn_guard(&mut commands, &mut meshes, &mut materials, info, brain);
}

/// Keeps the navigation grid in step with the level (doors change it).
pub fn sync_nav(
    world: Res<StaticWorld>,
    layout: Option<Res<LevelLayout>>,
    nav: Option<ResMut<Nav>>,
    mut commands: Commands,
) {
    let Some(layout) = layout else {
        return;
    };
    match nav {
        // Only a real change of the walkable cells makes guards plan again.
        Some(mut nav) if world.is_changed() => {
            if nav
                .bypass_change_detection()
                .0
                .rebuild(&world.collision.boxes)
            {
                nav.set_changed();
            }
        }
        Some(_) => {}
        None => commands.insert_resource(Nav(build_nav(layout.interior, &world.collision.boxes))),
    }
}

/// One brain tick for every conscious guard.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn guard_think(
    time: Res<Time>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    exposure: Res<PlayerExposure>,
    occ: Res<Occluders>,
    mut noises: MessageReader<Noise>,
    mut calls: ResMut<AlarmCalls>,
    mut guards: Query<
        (
            Entity,
            &mut GuardBrain,
            &GuardInfo,
            &mut GuardIntent,
            &Transform,
        ),
        Without<Carried>,
    >,
    carried: Query<&GuardBrain, With<Carried>>,
    mut subtitles: ResMut<Subtitles>,
    mut events: MessageWriter<GuardEvent>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    let heard: Vec<NoiseEvent> = noises.read().map(|n| n.0).collect();
    if dt <= 0.0 {
        return;
    }
    let feet = state.position();
    let player_eye = v3(feet + Vec3::Y * state.eye_height);
    let player_chest = v3(chest(&state));
    // A dead or departed player is not there to be seen.
    let visibility = if phase.is_playing() {
        exposure.visibility
    } else {
        0.0
    };
    let bodies: Vec<V3> = guards
        .iter()
        .filter(|(_, b, ..)| b.0.state.is_incapacitated())
        .map(|(_, _, _, _, t)| lying_body_point(t.translation))
        .chain(
            carried
                .iter()
                .filter(|b| b.0.state.is_incapacitated())
                .map(|_| carried_body_point(feet)),
        )
        .collect();
    let previous_calls = std::mem::take(&mut calls.0);
    for (entity, mut brain, info, mut intent, transform) in &mut guards {
        let p = perceive(
            &brain.0,
            player_eye,
            player_chest,
            visibility,
            &heard,
            &previous_calls,
            &bodies,
            &occ.0,
        );
        let out = tick(&mut brain.0, &p, dt);
        wake(&mut brain.0);
        *intent = intent_from(&out);
        intent.speed = peg_leg_pace(intent.speed, info.peg);
        if let Some(bark) = out.bark {
            subtitles.bark(guard_line(info, bark.line()));
        }
        if out.shout_alert {
            calls.0.push(brain.0.pos);
            events.write(GuardEvent::Alarm(entity));
            sfx.write(Sfx::at(SoundId::AlertHorn, transform.translation));
        }
        // Only a seen player is caught, and a player out of play has no
        // visibility above, so no catch happens outside play.
        if out.caught_player && phase.is_playing() {
            events.write(GuardEvent::Caught(entity));
        }
    }
}

/// Turns catches into damage and a line, with a cooldown.
pub fn resolve_catches(
    time: Res<Time>,
    mut events: MessageReader<GuardEvent>,
    mut cooldown: ResMut<CatchCooldown>,
    mut index: ResMut<CaughtLineIndex>,
    guards: Query<&GuardInfo>,
    mut subtitles: ResMut<Subtitles>,
    mut damage: MessageWriter<DamagePlayer>,
) {
    cooldown.0 = (cooldown.0 - time.delta_secs()).max(0.0);
    for event in events.read() {
        let GuardEvent::Caught(guard) = *event else {
            continue;
        };
        if cooldown.0 > 0.0 {
            continue;
        }
        cooldown.0 = CATCH_COOLDOWN;
        damage.write(DamagePlayer {
            amount: CATCH_DAMAGE,
            cause: DamageCause::Blade,
        });
        if let Ok(info) = guards.get(guard) {
            let line = CAUGHT_LINES[index.0 % CAUGHT_LINES.len()];
            index.0 += 1;
            subtitles.bark(guard_line(info, line));
        }
    }
}

/// A guard's path from `feet` to `goal` and the seconds until it is
/// planned again. Without a grid (bare test worlds) the guard walks
/// straight; with one he never leaves the ground he can walk on. A goal out
/// of reach is not searched for again on the timer, only when it moves or
/// the grid changes (see [`guard_move`]).
pub fn plan_walk(nav: Option<&NavGrid>, feet: Vec3, goal: Vec3) -> (Vec<Vec3>, f32) {
    match nav.map(|n| n.find_path_toward(feet, goal)) {
        None => (vec![goal], REPATH_SECONDS),
        Some(found) => walk_of(found),
    }
}

/// The path and the seconds until the next plan, from a search's result.
fn walk_of(found: Option<(Vec<Vec3>, bool)>) -> (Vec<Vec3>, f32) {
    match found {
        Some((path, true)) => (path, REPATH_SECONDS),
        found => (found.map_or_else(Vec::new, |(path, _)| path), f32::INFINITY),
    }
}

/// Cells that all guard searches together may expand in one rendered
/// frame, over all its fixed ticks: four searches for a goal out of reach
/// (study S3 timed 1,024 cells at 0.18 to 0.36 ms).
pub const PLAN_BUDGET: usize = 4_096;
/// New searches one rendered frame may start; the others wait their turn,
/// the longest waiting first.
pub const PLAN_STARTS: usize = 1;
/// Distance between two points of a guard's trail.
pub const TRAIL_STEP: f32 = NAV_CELL * 0.5;
/// Points a guard's trail keeps (1.5 m).
pub const TRAIL_POINTS: usize = 12;
/// How far a guard's goal may move before his walk is planned again and
/// an unfinished search for the old goal is dropped, in metres.
pub const REPLAN_DISTANCE: f32 = 0.5;
/// Cells around his feet a guard looks at for free ground on his side of
/// a door that closed on him (1.5 m).
pub const STEP_OFF_CELLS: isize = 6;

/// The guards' searches in progress and what the current rendered frame
/// has left of its planning budget.
#[derive(Debug, Default)]
pub struct Planner {
    /// The rendered frame the budget belongs to.
    frame: Option<u32>,
    /// Cells left to expand in this frame.
    budget: usize,
    /// New searches started in this frame.
    starts: usize,
    /// Each unfinished search with the goal it is for.
    searches: HashMap<Entity, (Vec3, PathSearch)>,
}

impl Planner {
    /// Gives a new rendered frame its budget; a changed grid ends every
    /// search in progress.
    fn tick(&mut self, frame: u32, grid_changed: bool) {
        if self.frame != Some(frame) {
            self.frame = Some(frame);
            self.budget = PLAN_BUDGET;
            self.starts = 0;
        }
        if grid_changed {
            self.searches.clear();
        }
    }

    /// Goes on with the guard's search, or starts one when the frame still
    /// may. Returns the walk and the goal it is for once the search is done.
    fn plan(
        &mut self,
        grid: &NavGrid,
        guard: Entity,
        feet: Vec3,
        goal: Vec3,
    ) -> Option<((Vec<Vec3>, f32), Vec3)> {
        #[cfg(test)]
        let clock = std::time::Instant::now();
        if self.budget == 0 {
            return None;
        }
        if self
            .searches
            .get(&guard)
            .is_some_and(|(for_goal, _)| for_goal.distance(goal) > REPLAN_DISTANCE)
        {
            self.searches.remove(&guard);
        }
        if !self.searches.contains_key(&guard) {
            if self.starts == PLAN_STARTS {
                return None;
            }
            self.starts += 1;
            let Some(search) = grid.start_search(feet, goal) else {
                return Some((walk_of(None), goal));
            };
            self.searches.insert(guard, (goal, search));
        }
        let (for_goal, search) = self.searches.get_mut(&guard)?;
        let for_goal = *for_goal;
        self.budget -= grid.advance(search, self.budget);
        let done = grid.search_result(search);
        #[cfg(test)]
        crate::nav::search_probe::record(|work| work.planning_time += clock.elapsed());
        let found = done?;
        self.searches.remove(&guard);
        Some((walk_of(Some(found)), for_goal))
    }
}

/// True when the straight line from `a` to `b` runs into one of `boxes`
/// that block guards. A box that holds `a` itself does not count, so a
/// guard caught inside a closing leaf can still leave it.
fn wall_between(boxes: &[Aabb], a: Vec3, b: Vec3) -> bool {
    boxes
        .iter()
        .filter(|w| w.max.y > NAV_LOW && w.min.y < NAV_HIGH)
        .any(|w| {
            let y = f32::midpoint(w.min.y.max(NAV_LOW), w.max.y.min(NAV_HIGH));
            crate::arrows::segment_aabb(a.with_y(y), b.with_y(y), w).is_some_and(|t| t > 0.0)
        })
}

/// The way back for a guard whose feet stand on a cell the grid blocks.
/// Only points he can reach in a straight line without running into a
/// box count, so he never steps through the door that closed on him:
/// his own trail back to its newest such point that is walkable again;
/// else the nearest such walkable cell within [`STEP_OFF_CELLS`]; else
/// no way (he stands). `None` when his cell is walkable or he has no
/// trail yet (a guard placed there walks on as planned).
fn way_back(
    grid: &NavGrid,
    boxes: &[Aabb],
    trail: &VecDeque<Vec3>,
    feet: Vec3,
) -> Option<Vec<Vec3>> {
    if trail.is_empty() || grid.walkable_at(feet) {
        return None;
    }
    let seen: Vec<Vec3> = trail
        .iter()
        .copied()
        .filter(|&p| !wall_between(boxes, feet, p))
        .collect();
    Some(match seen.iter().rposition(|&p| grid.walkable_at(p)) {
        Some(i) => seen[i..].iter().rev().copied().collect(),
        None => step_off(grid, boxes, feet).into_iter().collect(),
    })
}

/// The centre of the walkable cell nearest to `feet` (at his height)
/// within [`STEP_OFF_CELLS`] that he can reach in a straight line
/// without running into a box, if any.
fn step_off(grid: &NavGrid, boxes: &[Aabb], feet: Vec3) -> Option<Vec3> {
    let (col, row) = grid.cell_of(feet)?;
    let near = -STEP_OFF_CELLS..=STEP_OFF_CELLS;
    near.clone()
        .flat_map(|dz| near.clone().map(move |dx| (dx, dz)))
        .filter_map(|(dx, dz)| Some((col.checked_add_signed(dx)?, row.checked_add_signed(dz)?)))
        .filter(|&cell| grid.is_walkable(cell))
        .map(|cell| grid.center_of(cell).with_y(feet.y))
        .filter(|&p| !wall_between(boxes, feet, p))
        .min_by(|a, b| {
            a.distance_squared(feet)
                .total_cmp(&b.distance_squared(feet))
        })
}

/// True when a guard at `feet` can still walk his whole `path` on the
/// grid: every leg from his feet through each waypoint is walkable.
fn path_clear(grid: &NavGrid, feet: Vec3, path: &[Vec3]) -> bool {
    std::iter::once(feet)
        .chain(path.iter().copied())
        .zip(path)
        .all(|(a, &b)| grid.line_walkable(a, b))
}

/// Adds `feet` to the trail when it is walkable and far enough from the
/// newest point.
fn extend_trail(grid: &NavGrid, trail: &mut VecDeque<Vec3>, feet: Vec3) {
    if !grid.walkable_at(feet) || trail.back().is_some_and(|p| p.distance(feet) < TRAIL_STEP) {
        return;
    }
    if trail.len() == TRAIL_POINTS {
        trail.pop_front();
    }
    trail.push_back(feet);
}

/// Walks guards along their paths and turns them. Paths are planned within
/// one budget per rendered frame ([`PLAN_BUDGET`], [`PLAN_STARTS`]);
/// a guard whose search is not done yet stands still.
///
/// # Panics
/// Never: the planning queue holds only guards of this query.
pub fn guard_move(
    time: Res<Time>,
    frame: Res<FrameCount>,
    nav: Option<Res<Nav>>,
    world: Option<Res<StaticWorld>>,
    mut planner: Local<Planner>,
    mut guards: Query<
        (
            Entity,
            &mut GuardBrain,
            &GuardInfo,
            &GuardIntent,
            &mut GuardWalk,
            &mut Transform,
        ),
        Without<Carried>,
    >,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let grid = nav.as_deref().map(|n| &n.0);
    let boxes = world.as_deref().map_or(&[][..], |w| &w.collision.boxes[..]);
    let grid_changed = nav.as_ref().is_some_and(DetectChanges::is_changed);
    let changed_grid = grid.filter(|_| grid_changed);
    planner.tick(frame.0, grid_changed);
    // A guard who is gone, or whose walk was reset, has no search open.
    planner
        .searches
        .retain(|guard, _| guards.get(*guard).is_ok_and(|g| g.4.searching));
    let mut queue = Vec::new();
    for (entity, brain, _, intent, mut walk, transform) in &mut guards {
        let goal = intent.goal.filter(|_| !brain.0.state.is_incapacitated());
        walk.repath -= dt;
        // A changed grid drops a path that now runs into a blocked cell, and
        // one towards a goal out of reach (the way may have opened).
        let stale = changed_grid.is_some_and(|g| {
            !(walk.repath.is_finite() && path_clear(g, transform.translation, &walk.path))
        });
        if stale || goal.is_none() {
            walk.path.clear();
            walk.planned_for = None;
        }
        let back = grid.and_then(|g| way_back(g, boxes, &walk.trail, transform.translation));
        let Some(goal) = goal.filter(|_| back.is_none()) else {
            // No goal, or back to his own side of a door first.
            planner.searches.remove(&entity);
            walk.plan_wait = 0;
            // Set once: he then retraces it to its end.
            if let Some(back) = back.filter(|_| walk.path.is_empty()) {
                walk.path = back;
            }
            if goal.is_some() {
                walk.planned_for = None;
            }
            continue;
        };
        if planner.searches.contains_key(&entity)
            || walk
                .planned_for
                .is_none_or(|p| p.distance(goal) > REPLAN_DISTANCE || walk.repath <= 0.0)
        {
            walk.plan_wait += 1;
            queue.push((Reverse(walk.plan_wait), brain.0.id, entity, goal));
        } else {
            walk.plan_wait = 0;
        }
    }
    queue.sort_unstable_by_key(|&(wait, id, ..)| (wait, id));
    for (_, _, entity, goal) in queue {
        let (_, _, _, _, mut walk, transform) = guards
            .get_mut(entity)
            .expect("the queue holds guards of this query");
        let walk_found = match grid {
            None => Some((plan_walk(None, transform.translation, goal), goal)),
            Some(grid) => planner.plan(grid, entity, transform.translation, goal),
        };
        if let Some(((path, repath), for_goal)) = walk_found {
            (walk.path, walk.repath) = (path, repath);
            walk.planned_for = Some(for_goal);
            walk.plan_wait = 0;
        } else if planner.searches.contains_key(&entity) {
            // Searching from where he stands: he waits there.
            walk.path.clear();
        }
    }
    for (entity, mut brain, info, intent, mut walk, mut transform) in &mut guards {
        walk.searching = planner.searches.contains_key(&entity);
        let feet = transform.translation;
        let down = brain.0.state.is_incapacitated();
        let new_feet = follow_path(feet, &mut walk.path, intent.speed * dt);
        let step = new_feet - feet;
        let moving = step.length() > 1e-4;
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        let look_dir = intent
            .face
            .map(|f| f - new_feet)
            .filter(|d| d.xz().length() > 0.05)
            .or_else(|| moving.then_some(step));
        let new_yaw = look_dir.map_or(yaw, |d| turn_towards(yaw, yaw_towards(d), TURN_RATE * dt));
        if !down {
            transform.translation = new_feet;
            transform.rotation = Quat::from_rotation_y(new_yaw);
        }
        if let Some(grid) = grid {
            extend_trail(grid, &mut walk.trail, transform.translation);
        }
        let target_stride = if moving {
            (intent.speed / 2.0).clamp(0.4, 1.0)
        } else {
            0.0
        };
        walk.stride += (target_stride - walk.stride).clamp(-4.0 * dt, 4.0 * dt);
        walk.phase = model::advance_phase(walk.phase, intent.speed, dt, info.peg_leg());
        walk.look_time = if moving { 0.0 } else { walk.look_time + dt };
        brain.0.pos = v3(eye_of(transform.translation, info));
        brain.0.facing = v3(transform.rotation * Vec3::NEG_Z);
    }
}

/// Head turn of a standing guard that is looking around.
pub fn head_turn(state: AwarenessState, look_time: f32) -> f32 {
    match state {
        AwarenessState::Suspicious
        | AwarenessState::Investigating
        | AwarenessState::Searching
        | AwarenessState::Guarded => (look_time * 1.4).sin() * 0.7,
        _ => 0.0,
    }
}

/// Animates limbs, head and the slump of knocked-out guards, and fades
/// the idle glance in and out with the guard's boredom.
pub fn animate_guards(
    time: Res<Time>,
    guards: Query<(&GuardBrain, &GuardWalk, Has<Carried>, &Children)>,
    mut bodies: Query<(&mut GuardBody, &mut Transform, &Children)>,
    mut pivots: Query<(&LimbPivot, &mut Transform), Without<GuardBody>>,
) {
    let dt = time.delta_secs();
    for (brain, walk, carried, children) in &guards {
        let down = brain.0.state.is_incapacitated();
        for child in children.iter() {
            let Ok((mut body, mut body_t, limbs)) = bodies.get_mut(child) else {
                continue;
            };
            let target = if down { 1.0 } else { 0.0 };
            body.slump = ease_towards(body.slump, target, 2.5 * dt);
            let bored = boredom(brain.0.state, carried);
            body.bored = ease_towards(body.bored, bored, GLANCE_FADE * dt);
            body_t.rotation = Quat::from_rotation_x(body.slump * std::f32::consts::FRAC_PI_2);
            body_t.translation = Vec3::new(
                0.0,
                model::bob(walk.phase, walk.stride) + body.slump * 0.2,
                0.0,
            );
            let stride = walk.stride * (1.0 - body.slump);
            for limb in limbs.iter() {
                let Ok((pivot, mut t)) = pivots.get_mut(limb) else {
                    continue;
                };
                t.translation = pivot.rest;
                t.rotation = if pivot.limb == Limb::Head {
                    Quat::from_rotation_y(head_turn(brain.0.state, walk.look_time))
                } else {
                    model::swing(pivot.limb, walk.phase, stride)
                };
            }
        }
    }
}

/// System set of the guard update in `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuardUpdate;

/// Guards and their navigation.
#[derive(Debug, Default)]
pub struct GuardsPlugin;

impl Plugin for GuardsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CatchCooldown>()
            .init_resource::<AlarmCalls>()
            .init_resource::<CaughtLineIndex>()
            .add_message::<GuardEvent>()
            .add_message::<Sfx>()
            .add_message::<DamagePlayer>()
            .add_systems(
                crate::level::LevelBuild,
                (spawn_guards, spawn_mission_guards).after(crate::level::SpawnLevel),
            )
            .add_systems(
                FixedUpdate,
                (sync_nav, guard_think, guard_move, resolve_catches)
                    .chain()
                    .in_set(GuardUpdate)
                    .after(StealthUpdate),
            )
            .add_systems(Update, animate_guards)
            .add_plugins(model::rig::GuardArtPlugin);
    }
}

#[cfg(test)]
mod tests;
