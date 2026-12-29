// SPDX-License-Identifier: GPL-3.0-or-later
//! Guards: bodies, senses, the `rr_core` brain, walking and catching.
//!
//! Every fixed tick each conscious guard gets a [`Perception`] built from the
//! world: line of sight through the level occluders, the player's
//! visibility from the stealth bridge, the noises of this tick as heard at
//! the guard, colleagues' alarm calls and bodies in view. The brain's
//! [`GuardOutput`] becomes a walking goal (followed along an A* path on the
//! [`NavGrid`] of his own floor), a facing, a bark subtitle and alarm or
//! catch events.
//!
//! Bodies never overlap (see [`rr_core::body`]): a guard's step is cut
//! short at the player's body and at every other guard's. A guard who
//! bumps into the player feels him, one held up by another guard counts
//! as arrived sooner, and of two guards who meet in a passage too narrow
//! to pass, one gives way.

pub mod keep_away;
pub mod model;

use crate::bridge::{v3, vec3};
use crate::collision::{Aabb, Capsule};
use crate::equipment::Hands;
use crate::hud::{SubtitleLine, Subtitles, VoiceId, reading_time};
use crate::level::StaticWorld;
use crate::level::blueprint::LevelLayout;
use crate::mission_level::MissionLevel;
use crate::nav::{Cell, NavGrid, PathSearch};
use crate::player::{MoveTuning, Phase, PlayerState, simulate_player};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{Noise, Occluders, PlayerExposure, StealthUpdate, chest};
use crate::textures::Wear;
use crate::vitals::block::GuardBlow;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use model::pose::{GLANCE_FADE, boredom, ease_towards};
use model::{Limb, Look};
use rr_core::ai::fight::secs_to_micros;
use rr_core::ai::peg::{PegSide, peg_leg_pace, peg_legs};
use rr_core::ai::{
    ARRIVE_RADIUS, Arms, AwarenessState, Contender, Fight, FightPhase, Guard, GuardId, GuardOutput,
    GuardParams, Perception, Sight, contender, sees_player, share_tokens, tick_armed,
};
use rr_core::body::{
    BODY_CONTACT, GIVE_WAY_WAIT, GUARD_BLOW, GUARD_STAND_OFF, beside_path, gives_way,
    guard_clearance, has_passed, head_on, keep_clear, same_way, step_round,
};
use rr_core::bow::BowState;
use rr_core::campaign::layout::{GuardDef, GuardRole};
use rr_core::light::Occlusion;
use rr_core::math::V3;
use rr_core::stealth::{NoiseEvent, perceived_loudness_dyn};
use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};

/// Side of a navigation cell in metres. With the cell centres on the
/// quarter-metre lattice (see [`floor_nav`]) a doorway 1.0 m wide whose
/// jambs lie on the half-metre lattice of the level data keeps one free
/// row of cells down its middle (BUG-006).
pub const NAV_CELL: f32 = 0.25;
/// Guard body radius for navigation.
pub const NAV_RADIUS: f32 = 0.3;
/// Boxes entirely below this height do not block a guard (floors, rugs).
pub const NAV_LOW: f32 = 0.3;
/// Boxes entirely above this height do not block a guard (roofs, beams).
pub const NAV_HIGH: f32 = 1.8;
/// The part of a guard's body that boxes can block, standing [`NAV_LOW`]
/// above his feet: the same rule as the nav grid, for a step that a body
/// cuts short.
pub const GUARD_CAPSULE: Capsule = Capsule {
    radius: NAV_RADIUS,
    height: NAV_HIGH - NAV_LOW,
};
/// Seconds a guard keeps feeling the player after the last step that the
/// player's body cut short.
pub const BUMP_MEMORY: f32 = 1.0;
/// Turn rate of a guard's body in radians per second.
pub const TURN_RATE: f32 = 4.0;
/// Seconds between path refreshes towards a moving goal.
pub const REPATH_SECONDS: f32 = 0.75;

/// The guard brain from `rr_core`.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(LastSight, GuardWalk)]
pub struct GuardBrain(pub Guard);

/// What the guard saw of the player on his last fixed tick
/// ([`guard_think`]): the hit rules of a blade or an arrow read it at
/// contact. Unseen while he is down. Not saved: a load sets it unseen until
/// his next tick.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct LastSight(pub Sight);

/// A guard who stands at a post (the level data's [`GuardRole::Sentry`]):
/// he walks over to look at a lure and keeps near his posts (Q74). The
/// role comes from the level, not from a save.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sentry;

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
    /// Seconds he still feels the player after the player's body last cut
    /// a step of his short ([`BUMP_MEMORY`] after it, 0 when he does not).
    pub bump: f32,
    /// Seconds in a row other guards' bodies have cut his steps short.
    pub held_for: f32,
    /// He gives way to another guard in a passage too narrow to pass.
    pub give_way: Option<GiveWay>,
    /// He has stood where the game put him (a spawn or a load) and was
    /// moved out of the player's body if he stood in it.
    pub placed: bool,
    /// Seconds since his last parry, for his pose only (D22); none when he
    /// has not parried since he was placed. Each step ages it. Not saved:
    /// the parry's rule lives in his saved fight.
    pub parry: Option<f32>,
    /// His fight at the start of the fixed step that ran last: a cut in
    /// that step is judged at its own moment from here (study S4). Not
    /// saved; a load starts without it.
    pub step_start: Option<Fight>,
    /// The moment of that step at which he took an attack token and began
    /// a wind-up, if he did: a cut later in the step finds him in it. Not
    /// saved, as [`GuardWalk::step_start`].
    pub step_grant: Option<rr_core::ai::Micros>,
}

/// A guard giving way to another in a narrow passage: he walks back along
/// his trail until he stands beside the other's path, or his trail ends,
/// and waits there until the other has passed, at most
/// [`GIVE_WAY_WAIT`] seconds in all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GiveWay {
    /// The guard he makes room for.
    pub other: Entity,
    /// Where he was heading when they met.
    pub ahead: Vec3,
    /// Seconds since he gave way.
    pub waited: f32,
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
    /// A guard began the wind-up of a blow.
    WindUp(Entity),
    /// A guard began the strike of a blow.
    Strike(Entity),
    /// A guard's blow hit the player: no block stopped it, or a broken
    /// one let half through (written by `vitals::block::meet_blows`).
    Hit(Entity),
}

/// Walkable ground for guards: one grid for each floor a guard stands on,
/// the ground floor (height 0) first. Guards keep the height they start
/// at, so each plans on the grid of his own floor.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Nav {
    floors: Vec<NavGrid>,
}

impl Nav {
    /// Ground for the walkers of one grid, the ground floor.
    pub fn new(ground: NavGrid) -> Self {
        Self {
            floors: vec![ground],
        }
    }

    /// The grid of the ground floor.
    pub fn ground(&self) -> &NavGrid {
        &self.floors[0]
    }

    /// The grid of the ground floor, to change.
    pub fn ground_mut(&mut self) -> &mut NavGrid {
        &mut self.floors[0]
    }

    /// The grid of the floor a walker with feet at height `y` stands on:
    /// the floor within [`NAV_LOW`] of his feet, else none.
    pub fn at(&self, y: f32) -> Option<&NavGrid> {
        self.floors
            .iter()
            .find(|g| (g.floor().unwrap_or(0.0) - y).abs() <= NAV_LOW)
    }
}

/// Where the thief's body counts for the bodies and the reach: the height
/// of his feet at his last ground contact, kept while he jumps, falls or
/// mantles (combat design, section 5).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayerFooting {
    /// His feet at the last ground contact (a ladder he holds counts), or
    /// where the game put him (a start or a load) until he stands on the
    /// ground.
    pub contact: Vec3,
    /// He stood on the ground or held a ladder after his last step.
    pub grounded: bool,
    /// His feet after his last step: feet that moved in between were put
    /// there by the game.
    pub seen: Vec3,
    /// He held a ladder after his last step.
    pub climbing: bool,
}

impl PlayerFooting {
    /// Takes in one step of the thief, from `previous` to `feet`, ending
    /// on the ground or not, on a ladder or not. A ladder is no jump:
    /// holding on to it counts as ground contact. Returns his last ground
    /// contact before the step when the step landed him: on the ground or
    /// a ladder after the air, or on the ground when he lets go of a
    /// ladder. Being put somewhere is no landing.
    pub fn step(
        &mut self,
        previous: Vec3,
        feet: Vec3,
        grounded: bool,
        climbing: bool,
    ) -> Option<Vec3> {
        let placed = previous != self.seen;
        if placed {
            self.contact = previous;
        }
        let held = grounded || climbing;
        let caught = held && !self.grounded;
        let off_ladder = self.climbing && !climbing && grounded;
        let landed = ((caught || off_ladder) && !placed).then_some(self.contact);
        if held {
            self.contact = feet;
        }
        self.grounded = held;
        self.climbing = climbing;
        landed
    }

    /// The thief's body for the bodies and the reach: his feet at the
    /// height of his last ground contact.
    pub fn body(&self, feet: Vec3) -> Vec3 {
        feet.with_y(self.contact.y)
    }
}

/// True when bodies at `a` and `b` overlap: closer than [`BODY_CONTACT`]
/// on the ground, up to rounding, and on the same floor.
fn overlap(a: Vec3, b: Vec3) -> bool {
    rr_core::body::ground_distance(v3(a), v3(b)) < BODY_CONTACT - rr_core::body::EDGE_TOLERANCE
        && rr_core::animal::same_floor(v3(a), v3(b))
}

/// Keeps the thief's body out of every standing guard's body after his
/// step; a guard lying down or carried is stepped over. Nobody is pushed:
/// only the thief's own step is cut short, on the ground only, so his
/// height and his speed stay. In the air or in a mantle he counts at the
/// height of his last ground contact ([`PlayerFooting`]); on a ladder he
/// counts where he hangs. A step that
/// lands him inside a guard, from the air or off a ladder, ends at the
/// nearest free spot beside him ([`land_apart`]).
pub fn keep_player_clear(
    world: Res<StaticWorld>,
    tuning: Res<MoveTuning>,
    mut footing: ResMut<PlayerFooting>,
    mut state: ResMut<PlayerState>,
    guards: Query<(&GuardBrain, &Transform), Without<Carried>>,
) {
    let standing: Vec<Vec3> = guards
        .iter()
        .filter(|(brain, _)| !brain.0.state.is_incapacitated())
        .map(|(_, t)| t.translation)
        .collect();
    let capsule = tuning.0.capsule(state.stance());
    let feet = state.body.position;
    let came_from = footing.step(state.previous, feet, state.grounded(), state.body.climbing);
    let in_wall = |p: Vec3| world.collision.overlaps(p.with_y(feet.y), capsule);
    let landed_in = came_from.zip(standing.iter().find(|&&g| overlap(feet, g)));
    let end = match landed_in {
        Some((came_from, &guard)) => land_apart(feet, came_from, guard, |spot| {
            !in_wall(spot) && !standing.iter().any(|&g| overlap(spot, g))
        }),
        None => player_step(
            footing.body(state.previous),
            footing.body(feet),
            &standing,
            in_wall,
        ),
    };
    let end = Vec3::new(end.x, feet.y, end.z);
    if end != feet {
        state.body.position = end;
    }
    footing.seen = state.body.position;
}

/// Where the thief's step from `from` to `to` ends among the standing
/// guards at `guards`: each guard's body cuts it short at
/// [`BODY_CONTACT`] ([`keep_clear`]). A cut step that would end `in_wall`
/// is not taken at all.
pub fn player_step(from: Vec3, to: Vec3, guards: &[Vec3], in_wall: impl Fn(Vec3) -> bool) -> Vec3 {
    let end = vec3(guards.iter().fold(v3(to), |end, g| {
        keep_clear(v3(from), end, v3(*g), BODY_CONTACT)
    }));
    if end != to && in_wall(end) { from } else { end }
}

/// Spots on the circle of `radius` round `centre`, at the height `y`:
/// first along `first` (a unit vector on the ground), then turning either
/// way in 15° steps, up to half way round.
fn round_from(centre: Vec3, first: Vec3, y: f32, radius: f32) -> impl Iterator<Item = Vec3> {
    (0..=12)
        .flat_map(|k: u8| [f32::from(k), -f32::from(k)])
        .map(move |k| Quat::from_rotation_y(k * 15f32.to_radians()) * first)
        .map(move |dir| Vec3::new(centre.x, y, centre.z) + dir * radius)
}

/// Where the thief who lands with his feet at `feet` inside the body of
/// the guard standing at `guard` ends: on the circle [`BODY_CONTACT`]
/// round the guard, at the nearest spot that is `free`. It tries first
/// the way he came (towards `came_from`, his last ground contact), else
/// the line from the guard through his feet, else +Z, then turns either
/// way in 15° steps. With no free spot he stays.
pub fn land_apart(feet: Vec3, came_from: Vec3, guard: Vec3, free: impl Fn(Vec3) -> bool) -> Vec3 {
    let first = (came_from - guard)
        .with_y(0.0)
        .try_normalize()
        .or_else(|| (feet - guard).with_y(0.0).try_normalize())
        .unwrap_or(Vec3::Z);
    round_from(guard, first, feet.y, BODY_CONTACT)
        .find(|&spot| free(spot))
        .unwrap_or(feet)
}

/// The guards who hold an attack token, in the order they took it (D7 e):
/// only [`rr_core::ai::share_tokens`] changes the list. Saved.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct AttackTokens(pub Vec<GuardId>);

/// Alarm calls of the last tick, heard by colleagues this tick.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct AlarmCalls(pub Vec<V3>);

/// Gerald's senses: a trainee who sees less far than a veteran.
pub fn trainee_params() -> GuardParams {
    GuardParams {
        view_distance: 12.0,
        fov_deg: 100.0,
        ..GuardParams::default()
    }
}

/// A navigation grid over the level interior for the ground floor.
pub fn build_nav(interior: Aabb, boxes: &[Aabb]) -> NavGrid {
    floor_nav(interior, boxes, 0.0)
}

/// A navigation grid over the level interior for guards whose feet stand at
/// height `floor`: boxes count from [`NAV_LOW`] to [`NAV_HIGH`] above it,
/// and a hole in that floor blocks (see [`NavGrid::build_floor`]). The
/// cells lie inside the interior with their centres on the quarter-metre
/// lattice (see [`nav_extent`]).
pub fn floor_nav(interior: Aabb, boxes: &[Aabb], floor: f32) -> NavGrid {
    let (min, max) = nav_extent(interior);
    NavGrid::build_floor(
        min, max, NAV_CELL, boxes, NAV_RADIUS, floor, NAV_LOW, NAV_HIGH,
    )
}

/// The floor query of keep away and of the places round the player (plan
/// v0.11.0, D7 b and D10; combat design 6.4): the free cells of `grid`,
/// the walk grid of the guard's floor, that are joined to the cell of the
/// guard whose feet stand at `feet`, and from whose centre his blow reaches
/// a player whose body stands at `player` ([`GUARD_BLOW`]: 1.25 m with the
/// feet less than 0.3 m apart, 1.6 m from 0.3 to 1.6 m, none beyond).
/// `player` is the body of [`PlayerFooting::body`], so a jump does not
/// change the answer. The places take the cell nearest to a point; keep
/// away asks whether there is one.
pub fn cells_in_reach(grid: &NavGrid, feet: Vec3, player: Vec3) -> impl Iterator<Item = Cell> + '_ {
    let reach = GUARD_BLOW.on_ground(player.y - feet.y);
    let home = reach.and_then(|_| grid.nearest_walkable(feet));
    home.into_iter().flat_map(move |home| {
        grid.cells_within(player, reach.unwrap_or(0.0))
            .filter(move |&c| grid.same_part(c, home))
    })
}

/// The cells of `grid` to which a guard whose feet stand at `feet` can
/// walk round the player's body at `player` (combat design 6.3, review
/// of F2): the free cells joined to his own (the walkable cell nearest his
/// feet) by steps between side neighbours over cells whose centres lie
/// within [`FIGHT_RANGE`] of the player on the ground, at least
/// [`BODY_CONTACT`] from each of the bodies of his colleagues at `bodies`
/// and, on the player's floor, no nearer than the stand-off: there the body
/// rules of section 5 stop a guard. His own cell starts the walk wherever
/// it lies and counts only within those bounds. For a guard inside the
/// stand-off on the player's floor, so does the cell where his step
/// straight out from the player ends, at the stand-off plus [`STEP_OUT`],
/// when it keeps them: [`toward_place`] steps him out so before he walks
/// round. Unlike [`cells_in_reach`],
/// which joins cells on the static grid alone, this knows the player's
/// body: a corridor or a doorway that he fills cuts off the cells beyond
/// him, and a guard boxed in by colleagues has none.
///
/// [`FIGHT_RANGE`]: rr_core::ai::fight::FIGHT_RANGE
/// [`STEP_OUT`]: rr_core::ai::fight::STEP_OUT
/// [`toward_place`]: rr_core::ai::fight::toward_place
pub fn cells_round(grid: &NavGrid, feet: Vec3, player: Vec3, bodies: &[Vec3]) -> Vec<Cell> {
    let on_his_floor = rr_core::animal::same_floor(v3(feet), v3(player));
    let held_off = GUARD_STAND_OFF - rr_core::body::EDGE_TOLERANCE;
    let keeps = |c: Cell| {
        grid.is_walkable(c) && {
            let centre = grid.center_of(c).xz();
            let gap = centre.distance(player.xz());
            gap <= rr_core::ai::fight::FIGHT_RANGE
                && bodies
                    .iter()
                    .all(|b| b.xz().distance(centre) >= BODY_CONTACT)
                && (!on_his_floor || gap >= held_off)
        }
    };
    let mut cells = Vec::new();
    let Some(home) = grid.nearest_walkable(feet) else {
        return cells;
    };
    let out = (feet - player).with_y(0.0).normalize_or_zero()
        * (GUARD_STAND_OFF + rr_core::ai::fight::STEP_OUT);
    let mut seen = std::collections::HashSet::from([home]);
    let mut todo = vec![home];
    let inside = on_his_floor && feet.xz().distance(player.xz()) < held_off;
    if inside
        && let Some(step) = grid.cell_of(player + out)
        && keeps(step)
        && seen.insert(step)
    {
        todo.push(step);
    }
    while let Some((x, z)) = todo.pop() {
        if keeps((x, z)) {
            cells.push((x, z));
        }
        for next in [
            (x.wrapping_sub(1), z),
            (x + 1, z),
            (x, z.wrapping_sub(1)),
            (x, z + 1),
        ] {
            if keeps(next) && seen.insert(next) {
                todo.push(next);
            }
        }
    }
    cells
}

/// The places round the player's body at `player` for the guards who
/// fight him, each given by his id and his feet (combat design 6.3, plan
/// D7 b, review of F2). The anchor is the guard with the lowest id of those
/// whose blow reaches the player from where they stand along a free line
/// (`clear`, asked with his id and a point at his feet' height); with none
/// in reach, the guard nearest to the player (of equal ones the lower id).
/// An anchor in reach gets no place: he strikes from where he stands, as a
/// lone guard does. So while any guard reaches the player along a free
/// line, one of them is ready after his pause, and no state is left in
/// which every guard in reach waits for a place. The others take the
/// points of [`places_from`] round the anchor, in its order, each moved to
/// the cell nearest to it ([`cells_round`]) from which his blow reaches
/// the player along a free line and that lies at least [`BODY_CONTACT`]
/// from the spots given before it (a place, or the feet of a guard with
/// none); of equal cells the one nearer the guard. A guard with no such
/// cell gets no place either; without a grid (bare test worlds), the point
/// on the circle. A guard who fights alone gets none. Places are not saved;
/// they are worked out afresh each step.
///
/// [`places_from`]: rr_core::ai::fight::places_from
pub fn fight_places(
    nav: Option<&Nav>,
    player: Vec3,
    fighters: &[(GuardId, Vec3)],
    clear: &dyn Fn(GuardId, Vec3) -> bool,
) -> Vec<(GuardId, Vec3)> {
    if fighters.len() < 2 {
        return Vec::new();
    }
    let gap = |feet: Vec3| feet.xz().distance(player.xz());
    let striker = fighters
        .iter()
        .filter(|&&(id, feet)| GUARD_BLOW.reaches(gap(feet), player.y - feet.y) && clear(id, feet))
        .min_by_key(|(id, _)| *id);
    let anchor = striker
        .or_else(|| {
            fighters
                .iter()
                .min_by(|a, b| gap(a.1).total_cmp(&gap(b.1)).then(a.0.cmp(&b.0)))
        })
        .map_or(fighters[0].0, |f| f.0);
    let on_circle = rr_core::ai::fight::places_from(
        v3(player),
        anchor,
        &fighters
            .iter()
            .map(|&(id, at)| (id, v3(at)))
            .collect::<Vec<_>>(),
    );
    let mut taken: Vec<Vec3> = Vec::new();
    let mut given = Vec::new();
    for (id, point) in on_circle {
        let point = vec3(point);
        let feet = fighters
            .iter()
            .find(|(f, _)| *f == id)
            .map_or(point, |f| f.1);
        let place = if striker.is_some_and(|s| s.0 == id) {
            None
        } else if let Some(grid) = nav.and_then(|n| n.at(feet.y)) {
            let reach = GUARD_BLOW.on_ground(player.y - feet.y);
            let bodies: Vec<Vec3> = fighters
                .iter()
                .filter(|(f, _)| *f != id)
                .map(|f| f.1)
                .collect();
            let mut cells: Vec<Vec3> = cells_round(grid, feet, player, &bodies)
                .into_iter()
                .map(|c| grid.center_of(c).with_y(feet.y))
                .filter(|at| {
                    reach.is_some_and(|r| gap(*at) <= r)
                        && taken
                            .iter()
                            .all(|t| t.xz().distance(at.xz()) >= BODY_CONTACT)
                })
                .collect();
            let near = |at: &Vec3| at.xz().distance_squared(point.xz());
            let walk = |at: &Vec3| at.xz().distance_squared(feet.xz());
            cells.sort_by(|a, b| {
                near(a)
                    .total_cmp(&near(b))
                    .then(walk(a).total_cmp(&walk(b)))
            });
            cells.into_iter().find(|at| clear(id, *at))
        } else {
            Some(point)
        };
        taken.push(place.unwrap_or(feet));
        given.extend(place.map(|at| (id, at)));
    }
    given
}

/// The x/z corners of the walk grid over `interior`: inset to the
/// quarter-metre lattice and then by half a cell, so every cell lies
/// inside the interior and its centre sits on the lattice. A doorway of
/// the level data (jambs on the half-metre lattice, 1.0 m wide) then has a
/// cell centred on its middle line, 0.375 m from each jamb, which keeps
/// the guard's [`NAV_RADIUS`] clear of both (BUG-006). Cells with their
/// corners on the lattice would leave such a doorway no free cell.
pub fn nav_extent(interior: Aabb) -> (Vec2, Vec2) {
    let half = Vec2::splat(NAV_CELL * 0.5);
    let min = Vec2::new(interior.min.x, interior.min.z);
    let max = Vec2::new(interior.max.x, interior.max.z);
    (
        (min / NAV_CELL).ceil() * NAV_CELL + half,
        (max / NAV_CELL).floor() * NAV_CELL - half,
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
        lure: heard_lure(guard, noises, occ),
        ..Perception::default()
    }
}

/// Where the loudest lure that `guard` hears in the open this tick
/// landed (Q74): a noise of a kind that lures ([`NoiseKind::is_lure`]), at
/// or above his hearing threshold, with nothing solid between. A lure
/// beyond a wall is a noise like any other.
///
/// [`NoiseKind::is_lure`]: rr_core::stealth::NoiseKind::is_lure
pub fn heard_lure(guard: &Guard, noises: &[NoiseEvent], occ: &dyn Occlusion) -> Option<V3> {
    noises
        .iter()
        .filter(|n| n.kind.is_lure() && !occ.blocked(n.pos, guard.pos))
        .map(|n| (n.pos, perceived_loudness_dyn(n, guard.pos, occ)))
        .filter(|(_, loudness)| *loudness >= guard.params.hearing_threshold)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(pos, _)| pos)
}

/// Height of the floor under `lure` in the mission level `level` (see
/// [`Layout::floor_under`]): a lure on a wall counts on the floor beside the
/// wall. None with no lure, outside a mission or with no floor under it.
///
/// [`Layout::floor_under`]: rr_core::campaign::layout::Layout::floor_under
pub fn lure_floor(level: Option<&MissionLevel>, lure: Option<V3>) -> Option<f32> {
    let lure = lure?;
    rr_core::campaign::layout(level?.mission)?.floor_under(lure)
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

pub use rr_core::ai::SLEEPER_VIEW;

/// What `guard` sees of the player through `p`: nothing while he is
/// down, since [`sees_player`] does not read his state.
fn sight_of(guard: &Guard, p: &Perception) -> Sight {
    if guard.state.is_incapacitated() {
        return Sight::default();
    }
    Sight {
        strength: sees_player(guard, p),
        bumped: p.bumped,
    }
}

/// A sleeper who noticed something opens his eyes: from then on he sees as
/// far as any guard. Everybody else keeps the eyes he has.
pub fn wake(guard: &mut Guard) {
    if guard.asleep() && guard.state != AwarenessState::Routine {
        guard.params.view_distance = GuardParams::default().view_distance;
    }
}

/// Name, voice, body and brain of a mission guard from the level data.
/// Guards and patrols wear the sergeant's kit and fight with a sword,
/// servants and sleepers wear the trainee's and carry no weapon (D5, D11);
/// a sleeper sees almost nothing until noise wakes it. `peg`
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
        body: Look {
            // Each guard's iron has its own age (WISH-088).
            wear: Wear::for_name(def.name),
            // Servants and sleepers carry no weapon (D11).
            weapon: if armed {
                model::Weapon::Sword
            } else {
                model::Weapon::Unarmed
            },
            ..if armed { model::OTTOKAR } else { model::GERALD }
        },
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
        if def.role == GuardRole::Sentry {
            commands.entity(e).insert(Sentry);
        }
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

/// Heights of the floors that conscious guards stand on, to the
/// centimetre, without repeats.
fn guard_floors(feet: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut floors: Vec<f32> = feet.map(|y| (y * 100.0).round() / 100.0).collect();
    floors.sort_by(f32::total_cmp);
    floors.dedup();
    floors
}

/// Keeps the navigation grids in step with the level (doors change them),
/// and gives each floor that a conscious guard stands on its own grid.
pub fn sync_nav(
    world: Res<StaticWorld>,
    layout: Option<Res<LevelLayout>>,
    nav: Option<ResMut<Nav>>,
    guards: Query<(&GuardBrain, &Transform), Without<Carried>>,
    mut commands: Commands,
) {
    let Some(layout) = layout else {
        return;
    };
    let boxes = &world.collision.boxes;
    let floors = guard_floors(
        guards
            .iter()
            .filter(|(b, _)| !b.0.state.is_incapacitated())
            .map(|(_, t)| t.translation.y),
    );
    let add_floors = |nav: &mut Nav| {
        for floor in floors {
            if nav.at(floor).is_none() {
                nav.floors.push(floor_nav(layout.interior, boxes, floor));
            }
        }
    };
    let Some(mut nav) = nav else {
        let mut nav = Nav::new(build_nav(layout.interior, boxes));
        add_floors(&mut nav);
        commands.insert_resource(nav);
        return;
    };
    let grids = nav.bypass_change_detection();
    // Only a real change of the walkable cells makes guards plan again.
    let changed = world.is_changed()
        && grids
            .floors
            .iter_mut()
            .fold(false, |changed, g| g.rebuild(boxes) | changed);
    add_floors(grids);
    if changed {
        nav.set_changed();
    }
}

/// One brain tick for every conscious guard. Each guard first senses the
/// world as it stands at the start of the step, the player's velocity and
/// a drawn bow in the hands ([`Hands`]) included; then the attack token is
/// shared ([`share_tokens`]); then each guard thinks with his weapon and
/// the token. A blow's wind-up, strike and hit become events, and a hit
/// also damage; the rig poses his weapon from his fight. The walk keeps his
/// fight and the moment of his grant at the start of the step, for a cut
/// that `equipment::melee` judges later in it.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn guard_think(
    time: Res<Time>,
    phase: Res<Phase>,
    (state, footing, hands): (Res<PlayerState>, Res<PlayerFooting>, Option<Res<Hands>>),
    exposure: Res<PlayerExposure>,
    occ: Res<Occluders>,
    mut noises: MessageReader<Noise>,
    mut calls: ResMut<AlarmCalls>,
    mut tokens: ResMut<AttackTokens>,
    mut guards: Query<
        (
            Entity,
            &mut GuardBrain,
            &GuardInfo,
            &mut GuardIntent,
            &mut GuardWalk,
            &Transform,
            Has<Sentry>,
            &mut LastSight,
        ),
        Without<Carried>,
    >,
    carried: Query<&GuardBrain, With<Carried>>,
    (level, nav): (Option<Res<MissionLevel>>, Option<Res<Nav>>),
    mut subtitles: ResMut<Subtitles>,
    mut events: MessageWriter<GuardEvent>,
    mut sfx: MessageWriter<Sfx>,
    mut blows: MessageWriter<GuardBlow>,
) {
    let dt = time.delta_secs();
    let heard: Vec<NoiseEvent> = noises.read().map(|n| n.0).collect();
    if dt <= 0.0 {
        return;
    }
    let feet = state.position();
    let player_eye = v3(feet + Vec3::Y * state.eye_height);
    let player_chest = v3(chest(&state));
    let player_velocity = v3(state.body.velocity);
    let player_bow = hands.map_or(BowState::Idle, |h| h.bow);
    // A dead or departed player is not there to be seen.
    let visibility = if phase.is_playing() {
        exposure.visibility
    } else {
        0.0
    };
    let bodies: Vec<V3> = guards
        .iter()
        .filter(|(_, b, ..)| b.0.state.is_incapacitated())
        .map(|(.., t, _, _)| lying_body_point(t.translation))
        .chain(
            carried
                .iter()
                .filter(|b| b.0.state.is_incapacitated())
                .map(|_| carried_body_point(feet)),
        )
        .collect();
    let previous_calls = std::mem::take(&mut calls.0);
    // The memory of a fight counts only while the player is in play.
    if !phase.is_playing() {
        for (_, mut brain, ..) in &mut guards {
            rr_core::ai::fight::forget_player(&mut brain.0);
        }
    }
    // The guards who fight the player, as they stand at the start of the
    // step: their places round him (design 6.3), and a fight seen by a
    // colleague, which he takes for a call from the fighter (AI-004).
    let fighters: Vec<(GuardId, Vec3, V3)> = guards
        .iter()
        .filter(|(_, b, ..)| b.0.fight.is_some() && !b.0.state.is_incapacitated())
        .map(|(_, b, .., t, _, _)| (b.0.id, t.translation, b.0.pos))
        .collect();
    let feet_of: Vec<(GuardId, Vec3)> = fighters.iter().map(|&(id, at, _)| (id, at)).collect();
    // A blow from a place needs the free line that the hit needs.
    let clear = |id: GuardId, at: Vec3| {
        let eye_height = fighters
            .iter()
            .find(|f| f.0 == id)
            .map_or(0.0, |&(_, feet, eye)| eye.y - feet.y);
        let eye = v3(at + Vec3::Y * eye_height);
        !occ.0.blocked(eye, player_eye) || !occ.0.blocked(eye, player_chest)
    };
    let body = footing.body(feet);
    let places = fight_places(nav.as_deref(), body, &feet_of, &clear);
    let senses: Vec<(Entity, Perception, Contender)> = guards
        .iter()
        .map(|(entity, brain, info, _, walk, transform, sentry, _)| {
            let mut p = perceive(
                &brain.0,
                player_eye,
                player_chest,
                visibility,
                &heard,
                &previous_calls,
                &bodies,
                &occ.0,
            );
            p.player_rise = footing.contact.y - transform.translation.y;
            p.bumped = walk.bump > 0.0 && phase.is_playing();
            p.held_for = walk.held_for;
            p.sentry = sentry;
            p.lure_floor = lure_floor(level.as_deref(), p.lure.filter(|_| sentry));
            p.player_velocity = player_velocity;
            p.player_bow = player_bow;
            p.place = places
                .iter()
                .find(|(id, _)| *id == brain.0.id)
                .map(|(_, at)| V3::new(at.x, brain.0.pos.y, at.z));
            // The floor query of keep away, once a step (plan D10, S7).
            p.cut_off = keep_away::asks_floor(&brain.0, info.body.weapon)
                && keep_away::cut_off(nav.as_deref(), transform.translation, body);
            p.allies_calling.extend(
                fighters
                    .iter()
                    .filter(|(id, _, eye)| *id != brain.0.id && can_see(&brain.0, *eye, &occ.0))
                    .map(|(.., eye)| *eye),
            );
            let rival = contender(&brain.0, &p, info.body.weapon, dt);
            (entity, p, rival)
        })
        .collect();
    let rivals: Vec<Contender> = senses.iter().map(|(.., c)| *c).collect();
    let grant = share_tokens(&mut tokens.0, &rivals, secs_to_micros(dt));
    for (entity, p, _) in senses {
        let Ok((_, mut brain, info, mut intent, mut walk, transform, _, mut sighting)) =
            guards.get_mut(entity)
        else {
            continue;
        };
        skip_other_floors(&mut brain.0, transform.translation.y);
        sighting.0 = sight_of(&brain.0, &p);
        let arms = Arms {
            weapon: info.body.weapon,
            grant: grant.filter(|g| g.id == brain.0.id).map(|g| g.at),
        };
        walk.step_start = brain.0.fight;
        walk.step_grant = arms.grant;
        walk.parry = walk.parry.map(|since| since + dt);
        let mut out = tick_armed(&mut brain.0, &p, arms, dt);
        if out.hide {
            // He began to keep away: he backs off to where the player
            // cannot see him, if his grid has such a place (design 6.4).
            let eye_height = brain.0.pos.y - transform.translation.y;
            let hide = nav
                .as_deref()
                .and_then(|n| n.at(transform.translation.y))
                .and_then(|grid| {
                    keep_away::hiding_place(
                        grid,
                        transform.translation,
                        eye_height,
                        vec3(player_eye),
                        &occ.0,
                    )
                });
            if let Some(at) = hide {
                rr_core::ai::keep_away::hide_at(&mut brain.0, v3(at + Vec3::Y * eye_height));
                out.desired_move = brain.0.away.point;
            }
        }
        wake(&mut brain.0);
        *intent = intent_from(&out);
        if !slides(walk.step_start, brain.0.fight) {
            intent.speed = peg_leg_pace(intent.speed, info.peg);
        }
        if let Some(bark) = out.bark {
            subtitles.bark(guard_line(info, bark.line()));
        }
        if out.shout_alert {
            calls.0.push(brain.0.pos);
            events.write(GuardEvent::Alarm(entity));
            sfx.write(Sfx::at(SoundId::AlertHorn, transform.translation));
        }
        if out.fight.wind_up.is_some() {
            events.write(GuardEvent::WindUp(entity));
        }
        if out.fight.strike.is_some() {
            events.write(GuardEvent::Strike(entity));
        }
        // Only a player in play is hit: one out of play is not seen, and a
        // blow under way when he leaves play lands on nobody.
        // The block's step meets it (`crate::vitals::block`).
        let landed = out.fight.contact.filter(|c| c.hit && phase.is_playing());
        if let (Some(contact), Some(blow)) = (landed, info.body.weapon.blow()) {
            blows.write(GuardBlow {
                guard: entity,
                at: contact.at,
                feet: transform.translation,
                damage: blow.damage,
                cause: blow.cause,
            });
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
/// that block a guard with his feet at `a`: from [`NAV_LOW`] to
/// [`NAV_HIGH`] above them, as on the grid of his floor. A box that holds
/// `a` itself does not count, so a guard caught inside a closing leaf can
/// still leave it.
fn wall_between(boxes: &[Aabb], a: Vec3, b: Vec3) -> bool {
    let (low, high) = (a.y + NAV_LOW, a.y + NAV_HIGH);
    boxes
        .iter()
        .filter(|w| w.max.y > low && w.min.y < high)
        .any(|w| {
            let y = f32::midpoint(w.min.y.max(low), w.max.y.min(high));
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

/// A guard's body as the other guards see it when they step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    /// The guard.
    pub entity: Entity,
    /// His id, for the right of way.
    pub id: GuardId,
    /// His feet.
    pub feet: Vec3,
    /// Where he means to walk on the ground (unit length); zero when he
    /// stands.
    pub heading: Vec3,
    /// He is alerted, pursuing or searching.
    pub hunting: bool,
}

/// What a guard's step met.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stepped {
    /// Where his feet end.
    pub end: Vec3,
    /// The player's body cut the step short at the touch of the bodies.
    pub bumped: bool,
    /// Another guard's body cut the step short, and he does not simply
    /// follow that guard.
    pub held: bool,
    /// He met this guard head-on where neither can pass, and gives way.
    pub gives_way_to: Option<Entity>,
}

/// Where the step of guard `me` from his feet to `walked` ends among the
/// bodies. The `player`'s body, with the clearance the guard keeps from
/// it, cuts the step short ([`keep_clear`]); other guards' bodies make him
/// step round them ([`step_round`]). A cut step that would end `in_wall`
/// is not taken: there the passage is too narrow to pass. In such a
/// passage he follows a guard who walks his way, and of two who meet
/// head-on one gives way ([`gives_way`]).
pub fn body_step(
    me: &Walker,
    walked: Vec3,
    player: Option<(Vec3, f32)>,
    others: &[Walker],
    in_wall: impl Fn(Vec3) -> bool,
) -> Stepped {
    let from = v3(me.feet);
    let mut end = v3(walked);
    let mut bumped = false;
    if let Some((body, clearance)) = player {
        bumped = walked != me.feet && keep_clear(from, end, v3(body), BODY_CONTACT) != end;
        end = keep_clear(from, end, v3(body), clearance);
    }
    let others: Vec<&Walker> = others.iter().filter(|o| o.entity != me.entity).collect();
    let round_all = |follow: bool| {
        let mut cut_by = None;
        let mut to = end;
        for o in &others {
            let follows = follow && same_way(v3(me.heading), v3(o.heading));
            let rule = if follows { keep_clear } else { step_round };
            let next = rule(from, to, v3(o.feet), BODY_CONTACT);
            if next != to && cut_by.is_none() {
                cut_by = Some(**o);
            }
            to = next;
        }
        (vec3(to), cut_by)
    };
    let (mut end, cut_by) = round_all(false);
    let narrow = end != walked && in_wall(end);
    if narrow {
        end = me.feet;
    }
    let Some(other) = cut_by else {
        return Stepped {
            end,
            bumped,
            held: false,
            gives_way_to: None,
        };
    };
    let (me_way, other_way) = (v3(me.heading), v3(other.heading));
    if narrow && same_way(me_way, other_way) {
        let (follow, _) = round_all(true);
        return Stepped {
            end: if in_wall(follow) { me.feet } else { follow },
            bumped,
            held: false,
            gives_way_to: None,
        };
    }
    let yields = narrow
        && head_on(me_way, other_way)
        && gives_way((me.id, me.hunting), (other.id, other.hunting));
    Stepped {
        end,
        bumped,
        // Stepping round one who walks his way is no hold-up.
        held: !yields && !same_way(me_way, other_way),
        gives_way_to: yields.then_some(other.entity),
    }
}

/// Where a guard placed with his feet at `feet` (at a spawn or a load)
/// stands when the player's body at `player` overlaps his: on the circle
/// [`BODY_CONTACT`] round the player, at the nearest spot that is not
/// `in_wall`. It tries first the line from the player through the guard
/// (behind him, against his `facing`, when the centres meet), then turns
/// either way in 15° steps. With no free spot, or no overlap, he stays.
pub fn place_apart(feet: Vec3, facing: Vec3, player: Vec3, in_wall: impl Fn(Vec3) -> bool) -> Vec3 {
    let gap = (feet - player).with_y(0.0);
    let overlaps = gap.length() < BODY_CONTACT - rr_core::body::EDGE_TOLERANCE;
    if !overlaps || !rr_core::animal::same_floor(v3(feet), v3(player)) {
        return feet;
    }
    let first = gap
        .try_normalize()
        .or_else(|| (-facing.with_y(0.0)).try_normalize())
        .unwrap_or(Vec3::Z);
    round_from(player, first, feet.y, BODY_CONTACT)
        .find(|&spot| !in_wall(spot))
        .unwrap_or(feet)
}

/// Moves the round of a guard in Routine with his feet at height `floor`
/// on past a post that lies on another floor (more than [`NAV_LOW`] above
/// or below): guards keep the height they start at, so he could never reach
/// it and would stand for good. A guard with no post on his floor keeps his
/// round as it is.
pub fn skip_other_floors(g: &mut Guard, floor: f32) {
    let on_floor = |p: &V3| (p.y - floor).abs() <= NAV_LOW;
    let len = g.patrol.len();
    if g.state != AwarenessState::Routine || len == 0 {
        return;
    }
    // The index may come from a save: wrap it as the brain does.
    let current = g.patrol_index % len;
    if on_floor(&g.patrol[current]) {
        return;
    }
    if let Some(next) = (1..len)
        .map(|k| (current + k) % len)
        .find(|&i| on_floor(&g.patrol[i]))
    {
        g.patrol_index = next;
        g.wait_timer = 0.0;
    }
}

/// Moves each post of `patrol` on the floor of a guard with his feet at
/// `feet` (within [`NAV_LOW`] of their height) that he cannot arrive at on
/// `grid` to the centre of the nearest cell he can reach, at the post's
/// height; there he arrives and walks on instead of standing for good. He
/// arrives at a post when the nearest cell he can reach is its own cell or
/// lies within [`ARRIVE_RADIUS`] of it, and is also the free cell nearest
/// to the post, at which his path search aims: a post in a shut doorway
/// whose nearest free cell lies beyond the door moves to his side. A load
/// gives each guard the round of the level data (see
/// [`crate::savegame::loaded_round`]); a post can still lie where his grid
/// has no free cell, such as Pieter's second post, a quarter metre inside
/// the clearance of his strongbox, where he still arrives (it stays).
/// Posts on other floors stay. So does the whole round while he can arrive
/// at no post of his floor (or the grid has no free cell): a load can
/// place him behind a shut door, and his posts must wait for it to open
/// rather than move into his pocket for good.
pub fn settle_posts(grid: &NavGrid, feet: Vec3, patrol: &mut [V3]) {
    let own = |p: &V3| (p.y - feet.y).abs() <= NAV_LOW;
    let reach = |p: &V3| grid.nearest_reachable(feet, vec3(*p));
    let arrives = |p: &V3, cell| {
        let at = vec3(*p);
        let near = grid.cell_of(at) == Some(cell)
            || grid.center_of(cell).xz().distance(at.xz()) <= ARRIVE_RADIUS;
        // His path search aims at the free cell nearest to the post, wherever
        // it lies: it must be this one, or he plans for a cell beyond a shut
        // door and stands short of the post for good.
        near && grid.nearest_walkable(at) == Some(cell)
    };
    let held = |p: &V3| reach(p).is_some_and(|c| arrives(p, c));
    if !patrol.iter().any(|p| own(p) && held(p)) {
        return;
    }
    for post in patrol.iter_mut().filter(|p| own(p)) {
        if let Some(cell) = reach(post).filter(|&c| !arrives(post, c)) {
            *post = v3(grid.center_of(cell).with_y(post.y));
        }
    }
}

/// Where a guard means to walk on the ground, as a unit vector: towards
/// the next point of his path while his brain wants him to walk, zero
/// while he stands.
fn heading_of(feet: Vec3, intent: &GuardIntent, walk: &GuardWalk) -> Vec3 {
    let walking = walk.give_way.is_some() || (intent.goal.is_some() && intent.speed > 0.0);
    let next = walk.path.first().copied().or(intent.goal);
    match next {
        Some(next) if walking => (next - feet).with_y(0.0).normalize_or_zero(),
        _ => Vec3::ZERO,
    }
}

/// Ends a guard's giving way once the other has passed him, has stopped
/// walking or is gone, or after [`GIVE_WAY_WAIT`] seconds; he then plans
/// his walk afresh. Until then he walks back only until he stands beside
/// the other's path.
fn keep_giving_way(walk: &mut GuardWalk, feet: Vec3, walkers: &[Walker], dt: f32) {
    let Some(mut gw) = walk.give_way else {
        return;
    };
    gw.waited += dt;
    let other = walkers.iter().find(|w| w.entity == gw.other);
    let over = gw.waited >= GIVE_WAY_WAIT
        || other.is_none_or(|o| {
            o.heading == Vec3::ZERO || has_passed(v3(feet), v3(gw.ahead), v3(o.feet))
        });
    if over {
        walk.give_way = None;
        walk.path.clear();
        walk.planned_for = None;
        return;
    }
    if other.is_some_and(|o| beside_path(v3(feet), v3(o.feet), v3(o.heading))) {
        walk.path.clear();
    }
    walk.give_way = Some(gw);
}

/// The guards of the query in the order of their ids, each with his body
/// as the others see it (conscious guards only).
fn walkers_by_id(guards: &GuardQuery) -> (Vec<Entity>, Vec<Walker>) {
    let mut all: Vec<(GuardId, Entity)> = guards.iter().map(|g| (g.1.0.id, g.0)).collect();
    all.sort_unstable();
    let walkers = all
        .iter()
        .filter_map(|&(id, entity)| {
            let (_, brain, _, intent, walk, t) = guards.get(entity).ok()?;
            (!brain.0.state.is_incapacitated()).then(|| Walker {
                entity,
                id,
                feet: t.translation,
                heading: heading_of(t.translation, intent, walk),
                hunting: brain.0.state.is_alert(),
            })
        })
        .collect();
    (all.into_iter().map(|(_, e)| e).collect(), walkers)
}

/// Whether a guard slides in his stagger in this step, as
/// `rr_core::ai::fight` moves him: his fight is in a stagger, or was at
/// the start of the step and goes on. The slide has its own speed, which
/// neither his peg leg nor giving way changes.
fn slides(start: Option<Fight>, now: Option<Fight>) -> bool {
    let stagger = |f: Fight| f.phase == FightPhase::Stagger;
    now.is_some_and(stagger) || (start.is_some_and(stagger) && now.is_some())
}

/// Pace of a guard who steps back to give way to another: his walk,
/// slowed by his wounds ([`rr_core::ai::pace`]) and his peg leg.
pub fn give_way_pace(guard: &Guard, peg: Option<PegSide>) -> f32 {
    peg_leg_pace(guard.params.walk_speed * rr_core::ai::pace(guard), peg)
}

/// The guards that [`guard_move`] walks.
type GuardQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut GuardBrain,
        &'static GuardInfo,
        &'static GuardIntent,
        &'static mut GuardWalk,
        &'static mut Transform,
    ),
    Without<Carried>,
>;

/// Walks guards along their paths and turns them. Paths are planned within
/// one budget per rendered frame ([`PLAN_BUDGET`], [`PLAN_STARTS`]), each
/// on the grid of the guard's own floor; a guard whose search is not done
/// yet stands still. A staggered guard slides straight to his goal
/// instead, unless a wall or a hole stops him. Bodies never overlap: see
/// [`body_step`].
///
/// # Panics
/// Never: the planning queue holds only guards of this query.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn guard_move(
    time: Res<Time>,
    frame: Res<FrameCount>,
    nav: Option<Res<Nav>>,
    world: Option<Res<StaticWorld>>,
    player: Option<Res<PlayerState>>,
    footing: Option<Res<PlayerFooting>>,
    mut planner: Local<Planner>,
    mut guards: GuardQuery,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let grids = nav.as_deref();
    let boxes = world.as_deref().map_or(&[][..], |w| &w.collision.boxes[..]);
    let grid_changed = nav.as_ref().is_some_and(DetectChanges::is_changed);
    plan_guards(
        &mut planner,
        frame.0,
        grids,
        grid_changed,
        boxes,
        dt,
        &mut guards,
    );
    // A box in the way, or the floor gone from under his feet (a well).
    let in_wall = |p: Vec3| {
        world
            .as_deref()
            .is_some_and(|w| w.collision.overlaps(p + Vec3::Y * NAV_LOW, GUARD_CAPSULE))
            || grids
                .and_then(|n| n.at(p.y))
                .is_some_and(|g| g.over_hole(p))
    };
    // The thief's body, at the height of his last ground contact.
    let thief = player.as_deref().map(|p| {
        footing
            .as_deref()
            .map_or(p.position(), |f| f.body(p.position()))
    });
    let (order, mut walkers) = walkers_by_id(&guards);
    for entity in order {
        let (_, mut brain, info, intent, mut walk, mut transform) = guards
            .get_mut(entity)
            .expect("the order holds guards of this query");
        walk.searching = planner.searches.contains_key(&entity);
        let down = brain.0.state.is_incapacitated();
        if !walk.placed {
            walk.placed = true;
            if let (Some(p), false) = (thief, down) {
                let facing = transform.rotation * Vec3::NEG_Z;
                transform.translation = place_apart(transform.translation, facing, p, in_wall);
            }
            let feet = transform.translation;
            if let (Some(grid), false) = (grids.and_then(|n| n.at(feet.y)), down) {
                settle_posts(grid, feet, &mut brain.0.patrol);
            }
        }
        let feet = transform.translation;
        keep_giving_way(&mut walk, feet, &walkers, dt);
        // A staggered guard slides straight back from the player (design
        // 6.2), at the speed of his slide and with no path to plan; a step of
        // the slide that would end in a wall or over a hole is not taken.
        let staggered = slides(walk.step_start, brain.0.fight);
        let speed = if walk.give_way.is_some() && !staggered {
            give_way_pace(&brain.0, info.peg)
        } else {
            intent.speed
        };
        let walked = match intent.goal.filter(|_| staggered) {
            Some(goal) => Some(follow_path(feet, &mut vec![goal], speed * dt))
                .filter(|&slid| !in_wall(slid))
                .unwrap_or(feet),
            None => follow_path(feet, &mut walk.path, speed * dt),
        };
        let me = walkers.iter().position(|w| w.entity == entity);
        let stepped = match me {
            // Only conscious guards are walkers, so a guard who is down has none.
            Some(i) => {
                let pursuing = brain.0.state == AwarenessState::Pursuit;
                let body = thief.map(|p| (p, guard_clearance(pursuing)));
                body_step(&walkers[i], walked, body, &walkers, in_wall)
            }
            _ => Stepped {
                end: walked,
                bumped: false,
                held: false,
                gives_way_to: None,
            },
        };
        walk.bump = if stepped.bumped {
            BUMP_MEMORY
        } else {
            (walk.bump - dt).max(0.0)
        };
        walk.held_for = if stepped.held {
            walk.held_for + dt
        } else {
            0.0
        };
        if let (Some(other), Some(i)) = (stepped.gives_way_to, me) {
            walk.give_way = Some(GiveWay {
                other,
                ahead: walkers[i].heading,
                waited: 0.0,
            });
            walk.path = walk.trail.iter().rev().copied().collect();
            walk.planned_for = None;
        }
        let new_feet = stepped.end;
        if let Some(i) = me {
            walkers[i].feet = new_feet;
        }
        let step = new_feet - feet;
        let moving = step.length() > 1e-4;
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        let look_dir = intent
            .face
            .map(|f| f - new_feet)
            .filter(|d| d.xz().length() > 0.05)
            .or_else(|| moving.then_some(step));
        // In his wind-up and his strike a guard turns slowly (design 6.3).
        let rate = brain
            .0
            .fight
            .and_then(|f| f.phase.turn_limit())
            .unwrap_or(TURN_RATE);
        let new_yaw = look_dir.map_or(yaw, |d| turn_towards(yaw, yaw_towards(d), rate * dt));
        if !down {
            transform.translation = new_feet;
            transform.rotation = Quat::from_rotation_y(new_yaw);
        }
        if let Some(grid) = grids.and_then(|n| n.at(transform.translation.y)) {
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

/// Plans the walks of the guards that need one, each on the grid of his
/// own floor, within the planner's budget. A guard who gives way keeps
/// the way back he was given.
fn plan_guards(
    planner: &mut Planner,
    frame: u32,
    grids: Option<&Nav>,
    grid_changed: bool,
    boxes: &[Aabb],
    dt: f32,
    guards: &mut GuardQuery,
) {
    planner.tick(frame, grid_changed);
    // A guard who is gone, or whose walk was reset, has no search open.
    planner
        .searches
        .retain(|guard, _| guards.get(*guard).is_ok_and(|g| g.4.searching));
    let grid_at = |feet: Vec3| grids.and_then(|n| n.at(feet.y));
    let mut queue = Vec::new();
    for (entity, brain, _, intent, mut walk, transform) in &mut *guards {
        let grid = grid_at(transform.translation);
        let goal = intent.goal.filter(|_| !brain.0.state.is_incapacitated());
        walk.repath -= dt;
        if walk.give_way.is_some() {
            planner.searches.remove(&entity);
            walk.plan_wait = 0;
            continue;
        }
        // A changed grid drops a path that now runs into a blocked cell, and
        // one towards a goal out of reach (the way may have opened).
        let stale = grid_changed
            && grid.is_some_and(|g| {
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
        let walk_found = match grid_at(transform.translation) {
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
        app.init_resource::<AttackTokens>()
            .init_resource::<PlayerFooting>()
            .init_resource::<AlarmCalls>()
            .add_message::<GuardEvent>()
            .add_message::<Sfx>()
            .add_message::<GuardBlow>()
            .add_systems(
                crate::level::LevelBuild,
                (spawn_guards, spawn_mission_guards).after(crate::level::SpawnLevel),
            )
            .add_systems(
                FixedUpdate,
                keep_player_clear
                    .after(simulate_player)
                    .before(StealthUpdate),
            )
            .add_systems(
                FixedUpdate,
                (sync_nav, guard_think, guard_move)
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
