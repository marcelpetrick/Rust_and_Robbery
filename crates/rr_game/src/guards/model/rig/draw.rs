// SPDX-License-Identifier: GPL-3.0-or-later
//! A guard's weapon: in his hand while he hunts, on his belt on his round.
//!
//! An armed guard wears three things for it, spawned with his body by
//! [`super::dress_limb`]: [`GuardDraw`] on the body, which keeps how far
//! the weapon is drawn and how the hand holds it; the weapon in his hand
//! ([`GuardWeapon`]), a child of the right elbow at the grip, hidden
//! until it is drawn; and the part on his belt ([`GuardBeltWeapon`]), a
//! child of the torso, hidden while the weapon is in his hand, so the
//! scabbard looks empty. None of it is saved: the draw follows the saved
//! state of the guard, so a load draws the weapon again within
//! [`DRAW_TIME`], and at once in the middle of a blow.

use super::super::body::weapon::{belt_parts, belt_place, weapon_parts};
use super::super::paint::GuardPaint;
use super::super::pose::arm::{BladePose, DRAW_TIME, GRIP};
use super::super::pose::ease_towards;
use super::super::pose::fight::Weapon;
use super::super::shape::Outfit;
use super::super::{Look, scale};
use super::paint_material;
use crate::guards::{Carried, GuardBrain};
use crate::level::mesh::to_mesh;
use bevy::prelude::*;
use rr_core::ai::{FightPhase, Guard};

/// How far an armed guard's weapon is drawn and how his hand holds it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct GuardDraw {
    /// The weapon he carries.
    pub weapon: Weapon,
    /// 0 on the belt to 1 in the hand.
    pub drawn: f32,
    /// The weapon as posed this frame, if it is on its way or in the hand.
    pub blade: Option<BladePose>,
    /// The weapon's turn in the frame of his forearm this frame.
    pub turn: Quat,
}

impl GuardDraw {
    /// A `weapon` on the belt.
    pub fn new(weapon: Weapon) -> Self {
        Self {
            weapon,
            drawn: 0.0,
            blade: None,
            turn: Quat::IDENTITY,
        }
    }

    /// True while the weapon is in his hand.
    pub fn in_hand(&self) -> bool {
        self.blade.is_some_and(|b| b.in_hand)
    }
}

/// The weapon in a guard's hand.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardWeapon {
    /// The body of the guard who holds it.
    pub body: Entity,
    /// Which weapon.
    pub weapon: Weapon,
}

/// What of a guard's weapon hangs on his belt.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardBeltWeapon {
    /// The body of the guard who wears it.
    pub body: Entity,
}

/// Who is dressed: his body, his look and the weapon he carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wearer<'a> {
    /// The visible body below his root.
    pub body: Entity,
    /// What he looks like.
    pub look: &'a Look,
    /// What he fights with.
    pub weapon: Weapon,
}

/// Spawns the meshes of `outfit` below `parent`.
pub fn spawn_outfit(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    parent: Entity,
    outfit: Outfit,
) {
    for (paint, data) in outfit.pieces {
        commands.spawn((
            Mesh3d(meshes.add(to_mesh(data))),
            MeshMaterial3d(paint_material(paint, materials)),
            GuardPaint(paint),
            Transform::IDENTITY,
            ChildOf(parent),
        ));
    }
}

/// Spawns the weapon of `wearer` at the grip below his right `elbow`,
/// hidden; nothing for a guard without one.
pub fn spawn_hand_weapon(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    wearer: Wearer,
    elbow: Entity,
) {
    let Some(parts) = weapon_parts(wearer.look, wearer.weapon) else {
        return;
    };
    let hand = commands
        .spawn((
            GuardWeapon {
                body: wearer.body,
                weapon: wearer.weapon,
            },
            Transform::from_translation(Vec3::Y * GRIP * scale(wearer.look)),
            Visibility::Hidden,
            ChildOf(elbow),
        ))
        .id();
    spawn_outfit(commands, meshes, materials, hand, parts);
}

/// Spawns what of the weapon of `wearer` hangs on his belt, below his
/// `torso` pivot, and gives his body its [`GuardDraw`]; nothing for a
/// guard without a weapon.
pub fn spawn_belt_weapon(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    wearer: Wearer,
    torso: Entity,
) {
    let (Some(parts), Some((at, turn))) = (
        belt_parts(wearer.look, wearer.weapon),
        belt_place(wearer.look, wearer.weapon),
    ) else {
        return;
    };
    let belt = commands
        .spawn((
            GuardBeltWeapon { body: wearer.body },
            Transform::from_translation(at).with_rotation(turn),
            Visibility::Inherited,
            ChildOf(torso),
        ))
        .id();
    spawn_outfit(commands, meshes, materials, belt, parts);
    commands
        .entity(wearer.body)
        .insert(GuardDraw::new(wearer.weapon));
}

/// Shown or hidden.
fn shown(yes: bool) -> Visibility {
    if yes {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// How far a weapon `drawn` of the way is drawn `dt` seconds later: out
/// over [`DRAW_TIME`] while the guard hunts, back over the same time when
/// he does not, and back at once when he is `dropped` (down or carried).
pub fn next_draw(drawn: f32, hunting: bool, dropped: bool, dt: f32) -> f32 {
    if dropped {
        return 0.0;
    }
    let target = if hunting { 1.0 } else { 0.0 };
    ease_towards(drawn, target, dt / DRAW_TIME)
}

/// Whether `guard` is somewhere in a blow, from the wind-up on.
fn in_a_blow(guard: &Guard) -> bool {
    guard
        .fight
        .is_some_and(|f| !matches!(f.phase, FightPhase::Approach | FightPhase::StandOff))
}

/// Draws the weapon of every armed guard who hunts and sheathes it when
/// he is back on his round. A guard in a blow has it in his hand at once:
/// a load in the middle of a wind-up strikes with a weapon you see.
pub fn draw_weapons(
    time: Res<Time>,
    guards: Query<(&GuardBrain, Has<Carried>, &Children)>,
    mut draws: Query<&mut GuardDraw>,
) {
    let dt = time.delta_secs();
    for (brain, carried, children) in &guards {
        let state = brain.0.state;
        for child in children.iter() {
            if let Ok(mut draw) = draws.get_mut(child) {
                let from = if in_a_blow(&brain.0) { 1.0 } else { draw.drawn };
                draw.drawn = next_draw(
                    from,
                    state.is_alert(),
                    state.is_incapacitated() || carried,
                    dt,
                );
            }
        }
    }
}

/// Shows the weapon in the hand of a guard who holds it, turned as his
/// pose says, and the part on his belt while he does not.
pub fn pose_weapons(
    draws: Query<&GuardDraw>,
    mut hands: Query<(&GuardWeapon, &mut Transform, &mut Visibility)>,
    mut belts: Query<(&GuardBeltWeapon, &mut Visibility), Without<GuardWeapon>>,
) {
    for (hand, mut t, mut vis) in &mut hands {
        let draw = draws.get(hand.body).ok();
        vis.set_if_neq(shown(draw.is_some_and(GuardDraw::in_hand)));
        t.rotation = draw.map_or(t.rotation, |d| d.turn);
    }
    for (belt, mut vis) in &mut belts {
        let held = draws.get(belt.body).is_ok_and(GuardDraw::in_hand);
        vis.set_if_neq(shown(!held));
    }
}

#[cfg(test)]
mod tests;
