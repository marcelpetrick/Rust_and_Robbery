// SPDX-License-Identifier: GPL-3.0-or-later
//! Cats and dogs in the world: bodies, senses, the `rr_core` animal brain,
//! walking, sounds, meat and the first-encounter notes.
//!
//! The level data ([`campaign::animals`]) places the animals. Every fixed
//! tick each animal gets an [`AnimalPerception`] built from the world: the
//! player (position, visibility, motion, stance, line of sight, a bump),
//! the noises of this tick as heard at the animal, the meat a dog can smell
//! and the bodies it can see or smell. The brain's [`AnimalOutput`] becomes
//! a walking goal on the guards' [`NavGrid`](crate::nav::NavGrid), a
//! facing, a sound with a subtitle and, for a hiss, scream, growl or bark,
//! a [`Noise`] that the guards hear in the same tick.
//!
//! The player throws meat with its own key: the piece flies a short arc,
//! lands with a slap ([`Impact`]) and lies as a [`Meat`] entity until a
//! dog has chewed it up. The first time the player sees each kind of
//! animal, Benedikt explains it ([`Encounters`]).

pub mod model;

#[cfg(test)]
mod tests;

use crate::bridge::{self, v3, vec3};
use crate::falls::{Impact, ImpactKind};
use crate::guards::{Carried, GuardBrain, Nav, follow_path, turn_towards, yaw_towards};
use crate::hud::{Notify, SubtitleLine, Subtitles, VoiceId, reading_time};
use crate::input::InputBindings;
use crate::interact::PlayerInventory;
use crate::level::StaticWorld;
use crate::level::blueprint::{SurfaceKind, surface_at};
use crate::mission_level::SelectedMission;
use crate::models::{ModelLibrary, PropKind, spawn_prop};
use crate::player::motor::forward_from_yaw;
use crate::player::{GameCommand, Phase, PlayerState};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{Noise, Occluders, PlayerExposure, StealthUpdate, chest};
use crate::textures::GameMaterials;
use bevy::prelude::*;
use model::{PartPivot, Posture};
use rr_core::animal::{
    self, Animal, AnimalEmote, AnimalKind, AnimalOutput, AnimalPerception, AnimalState, CatState,
    DogState, FirstEncounters, MeatPiece, dog,
};
use rr_core::campaign::{self, layout::AnimalDef};
use rr_core::inventory::ItemKind;
use rr_core::journal::fill_keys;
use rr_core::light::Occlusion;
use rr_core::math::V3;
use rr_core::stealth::{MotionState, NoiseEvent, Stance, perceived_loudness_dyn};

/// Turn rate of an animal's body in radians per second.
pub const TURN_RATE: f32 = 6.0;
/// Seconds between path refreshes towards a moving goal.
pub const REPATH_SECONDS: f32 = 0.75;
/// The player's body radius, for bumping into animals.
pub const PLAYER_RADIUS: f32 = 0.3;
/// Farthest throw of a piece of meat, measured on the ground (m).
pub const THROW_DISTANCE: f32 = 3.0;
/// Gap kept between a landed piece of meat and a wall (m).
pub const MEAT_CLEARANCE: f32 = 0.15;
/// Seconds a thrown piece of meat is in the air.
pub const THROW_TIME: f32 = 0.45;
/// Height of the throw's arc above the straight line (m).
pub const THROW_ARC: f32 = 0.6;
/// Mass of a piece of meat (kg), for the landing noise.
pub const MEAT_MASS_KG: f32 = 0.5;
/// Speed of a piece of meat when it lands (m/s).
pub const MEAT_LAND_SPEED: f32 = 4.0;
/// Seed base of the animals: an animal's seed is this plus its id, so
/// the animal with id 1 starts at `0xA41_0000`.
pub const ANIMAL_SEED: u64 = 0xA40_FFFF;
/// What the HUD says when the player throws meat.
pub const THROWN: &str = "You toss the meat. Somewhere, a dog's day improves.";
/// What the HUD says when there is no meat to throw.
pub const NO_MEAT: &str = "No meat. The dog will have to make do with your ankles.";

/// The animal brain from `rr_core`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AnimalBrain(pub Animal);

/// The animal as the level made it, for saves from before animals and for
/// a saved animal whose id and kind no longer match the level.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AnimalStart(pub Animal);

/// Where an animal wants to go and look, from the last brain tick.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct AnimalIntent {
    /// Walking goal on the ground.
    pub goal: Option<Vec3>,
    /// Walking speed in m/s.
    pub speed: f32,
    /// Point to look at instead of the walking direction.
    pub face: Option<Vec3>,
}

/// Path following, contact and animation state.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct AnimalWalk {
    /// Remaining waypoints.
    pub path: Vec<Vec3>,
    /// Goal the path was planned for.
    pub planned_for: Option<Vec3>,
    /// Seconds until the path is refreshed.
    pub repath: f32,
    /// Walk cycle phase in radians.
    pub phase: f32,
    /// Stride amount `0..=1` (0 when standing).
    pub stride: f32,
    /// Free-running seconds for the tail and breathing.
    pub time: f32,
    /// The player touched the animal on the last tick.
    pub touching: bool,
}

/// A piece of meat lying on the floor.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Meat(pub MeatPiece);

/// A piece of meat in the air.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ThrownMeat {
    /// Where it left the hand.
    pub from: Vec3,
    /// Where it will land.
    pub to: Vec3,
    /// Seconds in the air so far.
    pub t: f32,
}

/// The animal kinds the player has met this game. Saved with the game.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Encounters(pub FirstEncounters);

/// Noises of this tick, collected for the animals' ears.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct AnimalEars(pub Vec<NoiseEvent>);

/// What the animals know about the player this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerSense {
    /// Feet position.
    pub feet: Vec3,
    /// Eye position.
    pub eye: Vec3,
    /// Chest position.
    pub chest: Vec3,
    /// Visibility `0..=1`.
    pub visibility: f32,
    /// How fast the player moves.
    pub motion: MotionState,
    /// Standing or crouched.
    pub stance: Stance,
}

/// The posture that shows an animal's state.
pub fn posture(state: AnimalState) -> Posture {
    match state {
        AnimalState::Cat(CatState::Napping) => Posture::Lie,
        AnimalState::Cat(CatState::Grooming)
        | AnimalState::Dog(DogState::Sniffing | DogState::Eating) => Posture::HeadDown,
        AnimalState::Cat(CatState::Wary)
        | AnimalState::Dog(DogState::Barking | DogState::Chasing) => Posture::Alert,
        AnimalState::Cat(CatState::Hissing | CatState::Screaming)
        | AnimalState::Dog(DogState::Suspicious) => Posture::Arched,
        AnimalState::Cat(CatState::Strolling | CatState::Approaching | CatState::RubbingLegs)
        | AnimalState::Dog(DogState::Patrolling | DogState::SeekingMeat | DogState::Friendly) => {
            Posture::Stand
        }
    }
}

/// The sound of an animal's emote.
pub fn emote_sound(emote: AnimalEmote) -> SoundId {
    match emote {
        AnimalEmote::Meow(_) => SoundId::CatMeow,
        AnimalEmote::Hiss(_) => SoundId::CatHiss,
        AnimalEmote::Scream(_) => SoundId::CatScream,
        AnimalEmote::Purr(_) | AnimalEmote::RubLegs(_) => SoundId::CatPurr,
        AnimalEmote::Growl(_) => SoundId::DogGrowl,
        AnimalEmote::Bark(_) => SoundId::DogBark,
        AnimalEmote::Chew(_) => SoundId::DogChew,
        AnimalEmote::Whine(_) => SoundId::DogWhine,
    }
}

/// The subtitle of an emote: the animal's name and the translated sound,
/// as a caption (animals are not mumbled).
pub fn emote_line(name: &str, emote: AnimalEmote) -> SubtitleLine {
    let text = emote.line();
    SubtitleLine::new(name, text, reading_time(text), VoiceId::Caption)
}

/// The animal at the start of a level, with the level's id for it and a
/// seed from that id, so its place in the list does not matter.
pub fn from_def(def: &AnimalDef) -> Animal {
    let seed = ANIMAL_SEED + u64::from(def.id.0);
    match def.kind {
        AnimalKind::Cat => Animal::cat(def.id, def.name, def.pos, seed),
        AnimalKind::Dog => Animal::dog(def.id, def.name, def.pos, seed),
    }
}

/// Eye of an animal standing at `feet`.
pub fn eye_of(kind: AnimalKind, feet: Vec3) -> Vec3 {
    feet + Vec3::Y * model::eye_height(kind)
}

/// True when nothing solid lies between the animal's eye and the player's
/// eye or chest.
pub fn sees(from: Vec3, player: &PlayerSense, occ: &dyn Occlusion) -> bool {
    !occ.blocked(v3(from), v3(player.eye)) || !occ.blocked(v3(from), v3(player.chest))
}

/// Distance at which the player touches an animal of `kind`.
pub fn contact_distance(kind: AnimalKind) -> f32 {
    PLAYER_RADIUS + model::body_radius(kind)
}

/// True when the player standing at `player` touches an animal of `kind`
/// standing at `feet`: within [`contact_distance`] on the ground and less
/// than a metre above or below, so not on another floor.
pub fn touches(kind: AnimalKind, feet: Vec3, player: Vec3) -> bool {
    feet.xz().distance(player.xz()) <= contact_distance(kind)
        && animal::same_floor(v3(feet), v3(player))
}

/// True when the player bumps into the animal: the bodies just started to
/// touch while the player was moving.
pub fn bumped(was_touching: bool, touching: bool, motion: MotionState) -> bool {
    touching && !was_touching && motion != MotionState::Still
}

/// What one animal senses this tick. Dogs also smell meat and see or smell
/// bodies; cats ignore both, so they get none.
#[allow(clippy::too_many_arguments)] // Each argument is a separate sense.
pub fn perceive(
    a: &Animal,
    player: &PlayerSense,
    line_of_sight: bool,
    bumped: bool,
    noises: &[NoiseEvent],
    meat: &[V3],
    bodies: &[V3],
    occ: &dyn Occlusion,
) -> AnimalPerception {
    let eye = eye_of(a.kind(), vec3(a.pos));
    let dog = a.kind() == AnimalKind::Dog;
    AnimalPerception {
        player_pos: v3(player.feet),
        player_visibility: player.visibility,
        player_motion: player.motion,
        player_stance: player.stance,
        line_of_sight,
        bumped,
        noises: noises
            .iter()
            .map(|n| NoiseEvent {
                loudness: perceived_loudness_dyn(n, v3(eye), occ),
                ..*n
            })
            .collect(),
        meat: meat
            .iter()
            .copied()
            .filter(|m| dog && animal::meat_scent(a.pos, *m, occ) > 0.0)
            .collect(),
        bodies: bodies
            .iter()
            .copied()
            .filter(|b| dog && smells_or_sees(eye, *b, occ))
            .collect(),
    }
}

/// A dog at `eye` smells a body within its smell range, or sees it
/// within its view distance with nothing in between.
fn smells_or_sees(eye: Vec3, body: V3, occ: &dyn Occlusion) -> bool {
    let d = (body - v3(eye)).horizontal().len();
    d <= dog::SMELL_RANGE || (d <= dog::VIEW_DISTANCE && !occ.blocked(v3(eye), body))
}

/// Converts a brain output into a walking intent on the ground.
pub fn intent_from(out: &AnimalOutput, ground: f32) -> AnimalIntent {
    AnimalIntent {
        goal: out.desired_move.map(|p| Vec3::new(p.x, ground, p.z)),
        speed: out.speed,
        face: out.face.map(|p| Vec3::new(p.x, ground, p.z)),
    }
}

/// Where a piece of meat thrown from `feet` along `yaw` lands: up to
/// [`THROW_DISTANCE`] ahead, but [`MEAT_CLEARANCE`] short of the first
/// wall (at the feet when the wall is right there), on the floor below that
/// point (or at the height of the feet when there is none).
pub fn landing_point(feet: Vec3, yaw: f32, occ: &dyn Occlusion, world: &StaticWorld) -> Vec3 {
    let forward = forward_from_yaw(yaw);
    let hand = feet + Vec3::Y * 1.2;
    let steps = (THROW_DISTANCE / 0.1).round() as u32;
    let distance = (0..=steps)
        .map(|i| (THROW_DISTANCE - i as f32 * 0.1).max(0.0))
        .find(|d| {
            let past = feet + forward * (*d + MEAT_CLEARANCE) + Vec3::Y * 0.3;
            !occ.blocked(v3(hand), v3(past))
        })
        .unwrap_or(0.0);
    let over = feet + forward * distance;
    let probe = Vec3::new(over.x, feet.y + 1.0, over.z);
    let capsule = crate::collision::Capsule {
        radius: 0.05,
        height: 0.1,
    };
    let floor = world
        .collision
        .ground_gap(probe, capsule, 20.0)
        .map_or(feet.y, |gap| probe.y - gap);
    Vec3::new(over.x, floor, over.z)
}

/// Position of a thrown piece after `t` seconds: a parabola from `from`
/// to `to` over [`THROW_TIME`], [`THROW_ARC`] above the straight line at
/// the top.
pub fn arc(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let s = (t / THROW_TIME).clamp(0.0, 1.0);
    from.lerp(to, s) + Vec3::Y * (4.0 * THROW_ARC * s * (1.0 - s))
}

/// Spawns a piece of meat at `at` with `tag` (lying or flying).
pub fn spawn_meat(
    commands: &mut Commands,
    library: &mut ModelLibrary,
    meshes: &mut Assets<Mesh>,
    palette: &GameMaterials,
    at: Vec3,
    tag: impl Bundle,
) -> Entity {
    spawn_prop(
        commands,
        library,
        meshes,
        palette,
        PropKind::Meat,
        at,
        0.0,
        tag,
    )
}

/// Spawns one animal with its body.
pub fn spawn_animal(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    animal: Animal,
) -> Entity {
    let feet = vec3(animal.pos);
    let yaw = yaw_towards(vec3(animal.facing));
    let kind = animal.kind();
    let root = commands
        .spawn((
            AnimalStart(animal.clone()),
            AnimalBrain(animal),
            AnimalIntent::default(),
            AnimalWalk::default(),
            Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .id();
    model::spawn_body(commands, meshes, materials, root, kind);
    root
}

/// Spawns the animals of the level being built.
pub fn spawn_animals(
    mut commands: Commands,
    selected: Res<SelectedMission>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for def in &campaign::animals(selected.0) {
        spawn_animal(&mut commands, &mut meshes, &mut materials, from_def(def));
    }
}

/// Collects the noises of this tick for the animals.
pub fn listen(mut noises: MessageReader<Noise>, mut ears: ResMut<AnimalEars>) {
    ears.0 = noises.read().map(|n| n.0).collect();
}

/// What the player looks like to animals this tick.
pub fn player_sense(state: &PlayerState, visibility: f32) -> PlayerSense {
    let feet = state.position();
    PlayerSense {
        feet,
        eye: feet + Vec3::Y * state.eye_height,
        chest: chest(state),
        visibility,
        motion: bridge::motion_state(state.motion()),
        stance: bridge::stance(state.stance()),
    }
}

/// One brain tick for every animal, while the player is in play.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn animal_think(
    time: Res<Time>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    exposure: Res<PlayerExposure>,
    occ: Res<Occluders>,
    ears: Res<AnimalEars>,
    mut animals: Query<(&mut AnimalBrain, &mut AnimalIntent, &mut AnimalWalk)>,
    mut meat: Query<(Entity, &mut Meat)>,
    guards: Query<(&GuardBrain, &Transform), Without<Carried>>,
    mut commands: Commands,
    mut subtitles: ResMut<Subtitles>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
) {
    // A fixed tick always has a positive length; `animal::tick` would
    // treat a zero one as no time passing anyway.
    let dt = time.delta_secs();
    if !phase.is_playing() {
        return;
    }
    let player = player_sense(&state, exposure.visibility);
    let bodies: Vec<V3> = guards
        .iter()
        .filter(|(b, _)| b.0.state.is_incapacitated())
        .map(|(_, t)| v3(t.translation))
        .collect();
    for (mut brain, mut intent, mut walk) in &mut animals {
        let a = &brain.0;
        let feet = vec3(a.pos);
        let touching = touches(a.kind(), feet, player.feet);
        let bump = bumped(walk.touching, touching, player.motion);
        walk.touching = touching;
        let pieces: Vec<V3> = meat.iter().map(|(_, m)| m.0.pos).collect();
        let los = sees(eye_of(a.kind(), feet), &player, &occ.0);
        let p = perceive(a, &player, los, bump, &ears.0, &pieces, &bodies, &occ.0);
        let out = animal::tick(&mut brain.0, &p, dt);
        *intent = intent_from(&out, feet.y);
        if let Some(n) = out.noise {
            noise.write(Noise(n));
        }
        if let Some(e) = out.emote {
            subtitles.caption(emote_line(&brain.0.name, e));
            sfx.write(Sfx::at(emote_sound(e), feet));
        }
        if let Some(at) = out.chewing {
            chew(&mut commands, &mut meat, at, dt);
        }
    }
}

/// Chews the piece lying at `at` (on the same floor) for `dt` seconds; a
/// finished piece disappears. Two dogs on one piece finish it twice as fast.
pub fn chew(commands: &mut Commands, meat: &mut Query<(Entity, &mut Meat)>, at: V3, dt: f32) {
    let found = meat
        .iter_mut()
        .find(|(_, m)| animal::same_piece(m.0.pos, at));
    if let Some((e, mut m)) = found
        && m.0.chew(dt)
    {
        commands.entity(e).despawn();
    }
}

/// Walks animals along their paths and turns them. A goal that cannot be
/// reached is forgotten, so a roaming animal picks another one.
pub fn animal_move(
    time: Res<Time>,
    nav: Option<Res<Nav>>,
    mut animals: Query<(
        &mut AnimalBrain,
        &AnimalIntent,
        &mut AnimalWalk,
        &mut Transform,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (mut brain, intent, mut walk, mut transform) in &mut animals {
        let feet = transform.translation;
        walk.repath -= dt;
        walk.time += dt;
        if let Some(g) = intent.goal {
            let moved_goal = walk
                .planned_for
                .is_none_or(|p| p.distance(g) > 0.5 || walk.repath <= 0.0);
            if moved_goal {
                walk.path = nav
                    .as_ref()
                    .and_then(|n| n.ground().find_path(feet, g))
                    .unwrap_or_default();
                walk.planned_for = Some(g);
                walk.repath = REPATH_SECONDS;
            }
            if walk.path.is_empty() && feet.xz().distance(g.xz()) > animal::ARRIVE_RADIUS {
                brain.0.target = None;
            }
        } else {
            walk.path.clear();
            walk.planned_for = None;
        }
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
        transform.translation = new_feet;
        transform.rotation = Quat::from_rotation_y(new_yaw);
        let target_stride = if moving {
            (intent.speed / 1.5).clamp(0.4, 1.0)
        } else {
            0.0
        };
        walk.stride += (target_stride - walk.stride).clamp(-4.0 * dt, 4.0 * dt);
        walk.phase = (walk.phase + intent.speed * dt * 7.0) % std::f32::consts::TAU;
        brain.0.pos = v3(new_feet);
        brain.0.facing = v3(transform.rotation * Vec3::NEG_Z);
    }
}

/// Shows Benedikt's explanation the first time the player sees each kind
/// of animal, with key placeholders filled from the player's bindings. The
/// note waits until Benedikt has finished talking, so a lesson line never
/// pushes it off the screen.
pub fn notice_animals(
    phase: Res<Phase>,
    state: Res<PlayerState>,
    occ: Res<Occluders>,
    bindings: Res<InputBindings>,
    animals: Query<&AnimalBrain>,
    mut encounters: ResMut<Encounters>,
    mut subtitles: ResMut<Subtitles>,
) {
    if !phase.is_playing() || subtitles.mentor_busy() {
        return;
    }
    let player = player_sense(&state, 0.0);
    let seen = animals.iter().map(|b| &b.0).find(|a| {
        !encounters.0.has_met(a.kind())
            && animal::noticed_by_player(
                a,
                v3(player.feet),
                sees(eye_of(a.kind(), vec3(a.pos)), &player, &occ.0),
            )
    });
    if let Some(note) = seen.and_then(|a| encounters.0.notice(a.kind())) {
        let text = fill_keys(note, &|name| bindings.label_for_name(name));
        let time = reading_time(&text);
        subtitles.push(SubtitleLine::mentor(&text, time));
    }
}

/// Throws a piece of meat when the player asks for it.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn throw_meat(
    mut commands: Commands,
    mut cmds: MessageReader<GameCommand>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    occ: Res<Occluders>,
    world: Res<StaticWorld>,
    carrying: Query<(), With<Carried>>,
    mut inventory: ResMut<PlayerInventory>,
    (mut library, mut meshes, palette): (
        ResMut<ModelLibrary>,
        ResMut<Assets<Mesh>>,
        Res<GameMaterials>,
    ),
    mut notify: MessageWriter<Notify>,
) {
    let pressed = cmds
        .read()
        .filter(|c| **c == GameCommand::ThrowMeat)
        .count()
        > 0;
    if !pressed || !phase.is_playing() || !carrying.is_empty() {
        return;
    }
    if inventory.0.remove(&ItemKind::Meat).is_err() {
        notify.write(Notify(NO_MEAT.to_string()));
        return;
    }
    let feet = state.position();
    let to = landing_point(feet, state.yaw, &occ.0, &world);
    let from = feet + Vec3::Y * (state.eye_height - 0.3) + forward_from_yaw(state.yaw) * 0.3;
    spawn_meat(
        &mut commands,
        &mut library,
        &mut meshes,
        &palette,
        from,
        ThrownMeat { from, to, t: 0.0 },
    );
    notify.write(Notify(THROWN.to_string()));
}

/// Moves meat through the air; on landing it slaps the floor and lies
/// there for the dogs.
pub fn fly_meat(
    time: Res<Time>,
    world: Option<Res<StaticWorld>>,
    mut commands: Commands,
    mut flying: Query<(Entity, &mut ThrownMeat, &mut Transform)>,
    mut impacts: MessageWriter<Impact>,
) {
    let dt = time.delta_secs();
    for (e, mut m, mut t) in &mut flying {
        m.t += dt;
        t.translation = arc(m.from, m.to, m.t);
        if m.t < THROW_TIME {
            continue;
        }
        let surface = world
            .as_ref()
            .map_or(SurfaceKind::default(), |w| surface_at(&w.zones, m.to));
        commands
            .entity(e)
            .remove::<ThrownMeat>()
            .insert(Meat(MeatPiece::new(v3(m.to))));
        impacts.write(Impact {
            position: m.to,
            kind: ImpactKind::Meat,
            mass_kg: MEAT_MASS_KG,
            speed: MEAT_LAND_SPEED,
            surface,
        });
    }
}

/// Poses the bodies from each animal's state and walk.
pub fn animate_animals(
    animals: Query<(&AnimalBrain, &AnimalWalk, &Children)>,
    mut pivots: Query<(&PartPivot, &mut Transform)>,
) {
    for (brain, walk, children) in &animals {
        let kind = brain.0.kind();
        let pose = posture(brain.0.state);
        let offset = model::body_offset(kind, pose, walk.phase, walk.stride);
        for child in children.iter() {
            let Ok((pivot, mut t)) = pivots.get_mut(child) else {
                continue;
            };
            t.translation = pivot.rest + offset;
            t.rotation = model::pose(kind, pivot.part, pose, walk.phase, walk.stride, walk.time);
        }
    }
}

/// Every animal as it is now, sorted by id.
pub fn capture_animals(world: &mut World) -> Vec<Animal> {
    let mut animals: Vec<Animal> = world
        .query::<&AnimalBrain>()
        .iter(world)
        .map(|b| b.0.clone())
        .collect();
    animals.sort_by_key(|a| a.id);
    animals
}

/// Every piece of meat on the floor; a piece in the air counts as landed.
pub fn capture_meat(world: &mut World) -> Vec<MeatPiece> {
    let mut meat: Vec<MeatPiece> = world.query::<&Meat>().iter(world).map(|m| m.0).collect();
    meat.extend(
        world
            .query::<&ThrownMeat>()
            .iter(world)
            .map(|m| MeatPiece::new(v3(m.to))),
    );
    meat.sort_by(|a, b| {
        a.pos
            .x
            .total_cmp(&b.pos.x)
            .then(a.pos.z.total_cmp(&b.pos.z))
    });
    meat
}

/// Puts the animals, the meat and the encounters into a saved state.
///
/// A saved animal goes back into the body with the same id and kind. An
/// animal the save does not know (a file from before animals, or an id
/// that a later level gave to another kind) starts as the level made it,
/// so a cat's brain never ends up in a dog. Walking state starts fresh; an animal the player
/// stands against starts in contact, so a load never counts as a bump. Meat lies where it was saved, without a
/// landing slap. Encounters only ever grow: a note seen once is not shown
/// again because an older save is loaded.
pub fn restore(
    world: &mut World,
    animals: &[Animal],
    meat: &[MeatPiece],
    encounters: FirstEncounters,
) {
    let entities: Vec<(Entity, Animal)> = world
        .query::<(Entity, &AnimalStart)>()
        .iter(world)
        .map(|(e, s)| (e, s.0.clone()))
        .collect();
    let player = world.resource::<PlayerState>().position();
    for (e, start) in entities {
        let brain = animals
            .iter()
            .find(|a| a.id == start.id && a.kind() == start.kind())
            .cloned()
            .unwrap_or(start);
        let yaw = yaw_towards(vec3(brain.facing));
        let walk = AnimalWalk {
            touching: touches(brain.kind(), vec3(brain.pos), player),
            ..AnimalWalk::default()
        };
        world.entity_mut(e).insert((
            Transform::from_translation(vec3(brain.pos)).with_rotation(Quat::from_rotation_y(yaw)),
            AnimalBrain(brain),
            AnimalIntent::default(),
            walk,
        ));
    }
    let old: Vec<Entity> = world
        .query_filtered::<Entity, Or<(With<Meat>, With<ThrownMeat>)>>()
        .iter(world)
        .collect();
    for e in old {
        world.despawn(e);
    }
    world.resource_scope(|world, palette: Mut<GameMaterials>| {
        world.resource_scope(|world, mut library: Mut<ModelLibrary>| {
            world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
                let mut commands = world.commands();
                for piece in meat {
                    let at = vec3(piece.pos);
                    spawn_meat(
                        &mut commands,
                        &mut library,
                        &mut meshes,
                        &palette,
                        at,
                        Meat(*piece),
                    );
                }
            });
        });
    });
    world.flush();
    let mut known = world.resource_mut::<Encounters>();
    known.0.met_cat |= encounters.met_cat;
    known.0.met_dog |= encounters.met_dog;
}

/// System set of the animal update in `FixedUpdate`: after the player and
/// the stealth bridge, before the guards, so guards hear a scream or bark
/// in the tick it happens.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnimalUpdate;

/// Cats, dogs and meat.
#[derive(Debug, Default)]
pub struct AnimalsPlugin;

impl Plugin for AnimalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Encounters>()
            .init_resource::<AnimalEars>()
            .add_message::<Noise>()
            .add_message::<Sfx>()
            .add_message::<Impact>()
            .add_message::<Notify>()
            .add_message::<GameCommand>()
            .add_systems(
                crate::level::LevelBuild,
                spawn_animals.after(crate::level::SpawnLevel),
            )
            .add_systems(
                FixedUpdate,
                (listen, animal_think, animal_move, notice_animals)
                    .chain()
                    .in_set(AnimalUpdate)
                    .after(StealthUpdate)
                    .after(crate::guards::sync_nav)
                    .before(crate::guards::guard_think),
            )
            .add_systems(Update, (throw_meat, fly_meat, animate_animals).chain());
    }
}
