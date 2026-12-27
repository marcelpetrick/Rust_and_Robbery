// SPDX-License-Identifier: GPL-3.0-or-later
//! Treasure chests in the level: the hinged lid, the interact key and what
//! lies inside.
//!
//! The rules live in `rr_core::chest`; the chests of each mission in
//! `rr_core::campaign::chests`. This module spawns one [`TreasureChest`]
//! per chest, with a collision box, a body model (with a padlock while
//! locked), a lid on a hinge child and one [`ChestItem`] per thing inside.
//! A press of the interact key on a chest goes to [`use_chests`]; holding
//! the key or letting go is read every frame by [`tick_chests`], which
//! turns a yanked lid into a [`Noise`] that guards hear. A lid that goes up
//! drops the arrows in it ([`drop_lid_arrows`]).

use crate::arrows::Arrow;
use crate::arrows::stay::{HeldBy, LEAF_REACH, drop_off, in_leaf, off_leaf};
use crate::bridge;
use crate::collision::Aabb;
use crate::hud::Notify;
use crate::input::{Action, ActionState};
use crate::interact::{Focus, Mission, PlayerInventory};
use crate::level::blueprint::Stuff;
use crate::level::{Collider, LevelBuild, SpawnLevel, StaticWorld};
use crate::mission_level::SelectedMission;
use crate::models::furniture::{chest_parts, seed_at};
use crate::models::pickups::id_seed;
use crate::models::{ModelLibrary, PropKind, attach_model};
use crate::player::{GameCommand, Phase, PlayerState};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::Noise;
use crate::textures::GameMaterials;
use bevy::prelude::*;
use rr_core::campaign::{ChestDef, Content, Trinket, chests, trinket};
use rr_core::chest::{
    Chest, ChestEvent, ChestState, EMPTY_LINE, LOCKED_LINE, Press, TakeError, Taken, UNLOCKED_LINE,
};
use rr_core::inventory::{FoodKind, ItemKind, KeyId};

/// How far an open lid swings back, in radians.
pub const LID_OPEN_ANGLE: f32 = 1.75;
/// Share of the inner width used to lay out the contents.
pub const CONTENT_SPREAD: f32 = 0.7;
/// Size of a thing in a chest against the same thing lying on the ground.
pub const CONTENT_SCALE: f32 = 1.4;
/// Space kept free between the top of a thing in a chest and the shut lid.
pub const CONTENT_CLEARANCE: f32 = 0.01;
/// Share of its slot a thing in a chest may fill across.
pub const CONTENT_SLOT_FILL: f32 = 0.95;

/// A chest in the level. The entity sits at the middle of the chest's box.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct TreasureChest {
    /// State and contents.
    pub chest: Chest,
    /// Display name.
    pub name: &'static str,
    /// What the player notices when the lid is up and something is inside.
    pub note: &'static str,
    /// Width, height and depth.
    pub size: Vec3,
    /// Model variant.
    pub seed: u32,
    /// Height of the inside floor above the middle of the box.
    pub floor: f32,
    /// Height of the shut lid's underside above the middle of the box.
    pub ceiling: f32,
    /// The authored contents, which say how each valuable looks.
    pub authored: Vec<Content>,
}

/// The hinge of a chest's lid; turning it about X opens the lid.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestLid {
    /// The chest it belongs to.
    pub chest: Entity,
}

/// The fixed part of a chest's model.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestBody {
    /// The chest it belongs to.
    pub chest: Entity,
    /// A padlock hangs on the hasp.
    pub padlock: bool,
}

/// One thing lying in a chest.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ChestItem {
    /// The chest it lies in.
    pub chest: Entity,
    /// Its place in the chest's contents.
    pub index: usize,
    /// Middle of its model, in its own (unscaled) coordinates.
    pub centre: Vec3,
    /// Radius of the sphere around all of it as it lies, in metres.
    pub radius: f32,
}

/// The contents a chest's [`ChestItem`]s show.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct ShownContents(pub Option<Vec<ItemKind>>);

/// The chest whose lid the interact key started; holding the key keeps
/// it slow.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeldChest(pub Option<Entity>);

/// How chests start: `open` puts every lid up at once (for screenshots).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChestStart {
    /// Every chest starts open.
    pub open: bool,
}

/// Name of an item as the prompt and notices show it. Loot shows its value.
pub fn item_label(item: &ItemKind) -> String {
    match item {
        ItemKind::Loot { name, value: 0 } => name.clone(),
        ItemKind::Loot { name, value } => format!("{name} - {value} crowns"),
        ItemKind::Food(FoodKind::Apple) => "an apple".to_string(),
        ItemKind::Food(FoodKind::Bread) => "the bread".to_string(),
        ItemKind::Food(FoodKind::Cheese) => "the cheese".to_string(),
        ItemKind::Food(FoodKind::RoastChicken) => "the roast chicken".to_string(),
        _ => "something".to_string(),
    }
}

/// The prompt for a chest in focus, or `None` while its lid moves.
pub fn chest_label(name: &str, chest: &Chest) -> Option<String> {
    match &chest.state {
        ChestState::Locked { .. } => Some(format!("Open {name} (locked)")),
        ChestState::Closed => Some(format!("Open {name} (hold: quietly)")),
        ChestState::Opening { .. } => None,
        ChestState::Open => Some(match chest.contents.first() {
            None => format!("Look in {name}"),
            Some(top) if !chest.picked => format!("Take {}", item_label(top)),
            Some(_) => format!("Take all ({})", chest.contents.len()),
        }),
    }
}

/// What the player is told about the items a press took.
pub fn took_line(taken: &Taken) -> String {
    let mut parts = Vec::new();
    if !taken.items.is_empty() {
        let names: Vec<String> = taken.items.iter().map(item_label).collect();
        parts.push(format!("Took {}", names.join(", ")));
    }
    if let Some(e) = taken.refused.first() {
        parts.push(format!("No room: {e}"));
    }
    parts.join(". ")
}

/// The press that taking one item amounts to; `None` when the item is
/// gone or the lid is down (a focus from an earlier frame).
pub fn take_press(result: Result<ItemKind, TakeError>) -> Option<Press> {
    match result {
        Ok(item) => Some(Press::Took(Taken {
            items: vec![item],
            refused: Vec::new(),
        })),
        Err(TakeError::Refused(e)) => Some(Press::Took(Taken {
            items: Vec::new(),
            refused: vec![e],
        })),
        Err(TakeError::NotOpen | TakeError::NoSuchItem(_)) => None,
    }
}

/// What the player is told when the lid is up.
pub fn opened_line<'a>(chest: &Chest, note: &'a str) -> &'a str {
    if chest.contents.is_empty() {
        EMPTY_LINE
    } else {
        note
    }
}

/// The sound of taking these items: coins for loot, a rustle otherwise.
pub fn take_sound(items: &[ItemKind]) -> Option<SoundId> {
    if items.iter().any(|i| matches!(i, ItemKind::Loot { .. })) {
        Some(SoundId::CoinJingle)
    } else if items.is_empty() {
        None
    } else {
        Some(SoundId::Pickup)
    }
}

/// Smooth start and stop of the lid, `0..=1` in and out.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Turn of the lid's hinge for a lid position `0` (shut) to `1` (open).
pub fn lid_rotation(lid: f32) -> Quat {
    Quat::from_rotation_x(-LID_OPEN_ANGLE * ease(lid))
}

/// The prop that shows a thing lying in a chest: food by its kind, a
/// valuable by its authored look.
pub fn content_prop(item: &ItemKind, look: Trinket, seed: u32) -> PropKind {
    match (item, look) {
        (ItemKind::Food(FoodKind::Apple), _) => PropKind::Apple { seed },
        (ItemKind::Food(FoodKind::Cheese), _) => PropKind::Cheese { seed },
        (ItemKind::Food(_), _) => PropKind::Bread { seed },
        (_, Trinket::Purse) => PropKind::CoinPurse { seed },
        (_, Trinket::Goblet) => PropKind::Goblet { seed },
        (_, Trinket::Coins) => PropKind::Coins { seed },
    }
}

/// Across positions of `n` things laid side by side over `width`.
pub fn content_offsets(n: usize, width: f32) -> Vec<f32> {
    let step = width / n.max(1) as f32;
    (0..n)
        .map(|i| -width * 0.5 + step * (i as f32 + 0.5))
        .collect()
}

/// How a thing whose model fills `lo..hi` lies in a chest: on the quilt
/// at height `floor`, centred on `x` across and on the middle front to
/// back. It is [`CONTENT_SCALE`] times its size on the ground, less when
/// it would reach within [`CONTENT_CLEARANCE`] of the shut lid at
/// `ceiling` or fill more than its `slot` across. A thing that can be
/// larger lying on its side (a goblet) lies on its side.
pub fn content_pose(lo: Vec3, hi: Vec3, x: f32, slot: f32, floor: f32, ceiling: f32) -> Transform {
    let room = ceiling - CONTENT_CLEARANCE - floor;
    let size = (hi - lo).max(Vec3::splat(1e-4));
    let fit = |height: f32, across: f32| {
        CONTENT_SCALE
            .min(room / height)
            .min(slot * CONTENT_SLOT_FILL / across)
    };
    let (standing, lying) = (fit(size.y, size.x), fit(size.x, size.y));
    let (rotation, scale) = if lying > standing {
        (Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), lying)
    } else {
        (Quat::IDENTITY, standing)
    };
    let shape = Transform::from_rotation(rotation).with_scale(Vec3::splat(scale));
    let (mut a, mut b) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for i in 0..8 {
        let pick = |bit: usize, l: f32, h: f32| if i & bit == 0 { l } else { h };
        let p = shape.transform_point(Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        ));
        (a, b) = (a.min(p), b.max(p));
    }
    let centre = (a + b) * 0.5;
    shape.with_translation(Vec3::new(x - centre.x, floor - a.y, -centre.z))
}

/// The chest `current` as a save left it: its saved state, else its state
/// at the start of the level, else unchanged. A lid saved before it was
/// settled how it opens is shut: nobody holds the key after a load, and it
/// must not fly open by itself.
pub fn restored(current: &Chest, saved: &[Chest], defaults: &[Chest]) -> Chest {
    let mut chest = saved
        .iter()
        .chain(defaults)
        .find(|c| c.id == current.id)
        .unwrap_or(current)
        .clone();
    if matches!(chest.state, ChestState::Opening { style: None, .. }) {
        chest.state = ChestState::Closed;
    }
    chest
}

/// These chests in their starting state.
pub fn starting_chests(defs: &[ChestDef]) -> Vec<Chest> {
    defs.iter().map(ChestDef::chest).collect()
}

/// Level build: one chest entity per chest of the selected mission.
pub fn spawn_chests(
    mut commands: Commands,
    selected: Res<SelectedMission>,
    start: Res<ChestStart>,
    palette: Res<GameMaterials>,
    mut library: ResMut<ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for def in chests(selected.0) {
        let size = bridge::vec3(def.size());
        let half = size.y * 0.5;
        let center = bridge::vec3(def.base()) + Vec3::Y * half;
        let seed = seed_at(bridge::vec3(def.min));
        let parts = chest_parts(size, seed, false);
        let mut chest = def.chest();
        if start.open {
            chest.state = ChestState::Open;
        }
        let lid = lid_rotation(chest.state.lid());
        let root = commands
            .spawn((
                Transform::from_translation(center).with_rotation(Quat::from_rotation_y(def.yaw)),
                Visibility::default(),
                Collider {
                    half_extents: size * 0.5,
                    stuff: Stuff::Wood,
                },
                TreasureChest {
                    chest,
                    name: def.name,
                    note: def.note,
                    size,
                    seed,
                    floor: parts.floor - half,
                    ceiling: parts.lid_base - half,
                    authored: def.contents.clone(),
                },
                ShownContents::default(),
            ))
            .id();
        let hinge = commands
            .spawn((
                Transform::from_translation(parts.hinge - Vec3::Y * half).with_rotation(lid),
                Visibility::default(),
                ChestLid { chest: root },
                ChildOf(root),
            ))
            .id();
        attach_model(
            &mut commands,
            &mut library,
            &mut meshes,
            &palette,
            hinge,
            PropKind::ChestLid { size, seed },
            Transform::IDENTITY,
        );
    }
}

/// Gives every chest the body it needs: with a padlock while locked.
pub fn sync_bodies(
    mut commands: Commands,
    chests: Query<(Entity, &TreasureChest)>,
    bodies: Query<(Entity, &ChestBody)>,
    palette: Res<GameMaterials>,
    mut library: ResMut<ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (e, tc) in &chests {
        let padlock = matches!(tc.chest.state, ChestState::Locked { .. });
        let mut current = bodies.iter().filter(|(_, b)| b.chest == e);
        if let Some((old, body)) = current.next() {
            if body.padlock == padlock {
                continue;
            }
            commands.entity(old).despawn();
        }
        let holder = commands
            .spawn((
                Transform::from_xyz(0.0, -tc.size.y * 0.5, 0.0),
                Visibility::default(),
                ChestBody { chest: e, padlock },
                ChildOf(e),
            ))
            .id();
        attach_model(
            &mut commands,
            &mut library,
            &mut meshes,
            &palette,
            holder,
            PropKind::ChestBody {
                size: tc.size,
                seed: tc.seed,
                padlock,
            },
            Transform::IDENTITY,
        );
    }
}

/// Lays the contents of each chest out inside it whenever they change.
pub fn refresh_contents(
    mut commands: Commands,
    mut chests: Query<(Entity, &TreasureChest, &mut ShownContents)>,
    items: Query<(Entity, &ChestItem)>,
    palette: Res<GameMaterials>,
    mut library: ResMut<ModelLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (e, tc, mut shown) in &mut chests {
        if shown.0.as_ref() == Some(&tc.chest.contents) {
            continue;
        }
        for (old, _) in items.iter().filter(|(_, i)| i.chest == e) {
            commands.entity(old).despawn();
        }
        let width = tc.size.x * CONTENT_SPREAD;
        let count = tc.chest.contents.len();
        let xs = content_offsets(count, width);
        let slot = width / count.max(1) as f32;
        for (index, (item, x)) in tc.chest.contents.iter().zip(xs).enumerate() {
            let seed = id_seed(&tc.chest.id).wrapping_add(index as u32);
            let prop = content_prop(item, trinket(&tc.authored, item), seed);
            let (lo, hi) = library.bounds(prop, &mut meshes);
            let pose = content_pose(lo, hi, x, slot, tc.floor, tc.ceiling);
            let thing = commands
                .spawn((
                    pose,
                    Visibility::default(),
                    ChestItem {
                        chest: e,
                        index,
                        centre: (lo + hi) * 0.5,
                        radius: (hi - lo).length() * 0.5 * pose.scale.x,
                    },
                    ChildOf(e),
                ))
                .id();
            attach_model(
                &mut commands,
                &mut library,
                &mut meshes,
                &palette,
                thing,
                prop,
                Transform::IDENTITY,
            );
        }
        shown.0 = Some(tc.chest.contents.clone());
    }
}

/// Acts on a press of the interact key on a chest or a thing inside one.
#[allow(clippy::too_many_arguments)] // One system, every resource a press can touch.
pub fn use_chests(
    mut cmds: MessageReader<GameCommand>,
    focus: Res<Focus>,
    mut chests: Query<(&mut TreasureChest, &Transform)>,
    items: Query<&ChestItem>,
    mut inventory: ResMut<PlayerInventory>,
    mut mission: ResMut<Mission>,
    mut held: ResMut<HeldChest>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = cmds.read().filter(|c| **c == GameCommand::Interact).count() > 0;
    let Some(target) = focus.entity.filter(|_| pressed) else {
        return;
    };
    let (chest_entity, index) = items
        .get(target)
        .map_or((target, None), |i| (i.chest, Some(i.index)));
    let Ok((mut tc, t)) = chests.get_mut(chest_entity) else {
        return;
    };
    let at = t.translation;
    let press = if let Some(i) = index {
        take_press(tc.chest.take(i, &mut inventory.0))
    } else {
        let carried = inventory.0.clone();
        let has_key = |k: &KeyId| carried.has_key(k);
        Some(tc.chest.press(&has_key, &mut inventory.0))
    };
    match press {
        Some(Press::Refused) => {
            notify.write(Notify(LOCKED_LINE.to_string()));
            sfx.write(Sfx::at(SoundId::LockRattle, at));
        }
        Some(Press::Unlocked) => {
            notify.write(Notify(UNLOCKED_LINE.to_string()));
            sfx.write(Sfx::at(SoundId::LockRattle, at));
            held.0 = Some(chest_entity);
        }
        Some(Press::Started) => held.0 = Some(chest_entity),
        Some(Press::Took(taken)) => {
            for item in &taken.items {
                if let ItemKind::Loot { value, .. } = item {
                    mission.0.add_loot(*value);
                }
            }
            if let Some(sound) = take_sound(&taken.items) {
                sfx.write(Sfx::at(sound, at));
            }
            notify.write(Notify(took_line(&taken)));
        }
        Some(Press::Empty) => {
            notify.write(Notify(EMPTY_LINE.to_string()));
        }
        Some(Press::Busy) | None => {}
    }
}

/// Moves the lids that are opening. A key let go early yanks the lid up
/// with a creak guards hear; a held key eases it up in silence.
#[allow(clippy::too_many_arguments)] // One system, every output a lid can make.
pub fn tick_chests(
    time: Res<Time>,
    phase: Res<Phase>,
    actions: Res<ActionState>,
    state: Res<PlayerState>,
    mut held: ResMut<HeldChest>,
    mut chests: Query<(Entity, &mut TreasureChest, &Transform)>,
    mut noise: MessageWriter<Noise>,
    mut sfx: MessageWriter<Sfx>,
    mut notify: MessageWriter<Notify>,
) {
    if !phase.is_playing() {
        return;
    }
    let dt = time.delta_secs();
    let stance = bridge::stance(state.stance());
    let key_down = actions.held(Action::Interact);
    for (e, mut tc, t) in &mut chests {
        if !matches!(tc.chest.state, ChestState::Opening { .. }) {
            continue;
        }
        let holding = key_down && held.0 == Some(e);
        let event = tc
            .chest
            .tick(dt, holding, stance, bridge::v3(t.translation));
        match event {
            Some(ChestEvent::Yanked(n)) => {
                noise.write(Noise(n));
                sfx.write(Sfx::at(SoundId::ChestCreakFast, t.translation));
            }
            Some(ChestEvent::Eased) => {
                sfx.write(Sfx::at(SoundId::ChestCreakSlow, t.translation));
            }
            Some(ChestEvent::Opened) => {
                notify.write(Notify(opened_line(&tc.chest, tc.note).to_string()));
                held.0 = held.0.filter(|h| *h != e);
            }
            None => {}
        }
    }
}

/// Drops the arrows in the top of every chest whose lid is up or on its
/// way (D10 of plan v0.10.0): those that stuck in the lid or lie on it go
/// beside the chest, back the way they came, onto the floor.
#[allow(clippy::type_complexity)] // Chests and arrows, kept apart.
pub fn drop_lid_arrows(
    mut commands: Commands,
    world: Res<StaticWorld>,
    chests: Query<(&TreasureChest, &Transform, &Collider)>,
    mut arrows: Query<(Entity, &Arrow, &mut Transform), (Without<TreasureChest>, Without<HeldBy>)>,
) {
    for (tc, t, c) in &chests {
        if tc.chest.state.lid() <= 0.0 {
            continue;
        }
        let body = Aabb::from_center(t.translation, c.half_extents);
        let lid = t.translation.y + tc.ceiling - LEAF_REACH;
        for (arrow, a, mut at) in &mut arrows {
            if a.stuck && at.translation.y >= lid && in_leaf(&body, at.translation) {
                let lies = off_leaf(&world, &body, at.translation, at.rotation * Vec3::NEG_Z);
                drop_off(&mut commands, arrow, &mut at, lies);
            }
        }
    }
}

/// Turns every lid's hinge to match its chest.
pub fn animate_lids(chests: Query<&TreasureChest>, mut lids: Query<(&ChestLid, &mut Transform)>) {
    for (lid, mut t) in &mut lids {
        let wanted = chests
            .get(lid.chest)
            .map_or(t.rotation, |tc| lid_rotation(tc.chest.state.lid()));
        if t.rotation != wanted {
            t.rotation = wanted;
        }
    }
}

/// Treasure chests.
#[derive(Debug, Default)]
pub struct ChestPlugin;

impl Plugin for ChestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeldChest>()
            .init_resource::<ChestStart>()
            .add_systems(LevelBuild, spawn_chests.after(SpawnLevel))
            .add_systems(
                Update,
                (
                    use_chests,
                    tick_chests,
                    sync_bodies,
                    refresh_contents,
                    animate_lids,
                    drop_lid_arrows,
                )
                    .chain()
                    .after(crate::interact::interact)
                    // As for a press on an arrow: done before a save or load.
                    .before(crate::savegame::queue_save_ops),
            );
    }
}

#[cfg(test)]
mod tests;
