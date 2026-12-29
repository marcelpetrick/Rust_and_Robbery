// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep away in the game (combat design 6.4, plan v0.11.0 D10): the floor
//! query for each armed guard who hunts or holds the give-up mark, asked
//! once per fixed step, and the hiding place a guard backs off to when he
//! begins to keep away. The rules are the brain's
//! ([`rr_core::ai::keep_away`]).

use super::{Nav, cells_in_reach, v3};
use crate::nav::{Cell, NavGrid};
use bevy::prelude::*;
use rr_core::ai::Guard;
use rr_core::ai::Weapon;
use rr_core::ai::keep_away::HIDING_WALK;
use rr_core::light::Occlusion;
use std::collections::VecDeque;

/// Whether the game asks the floor query for a guard with `weapon` in this
/// step: he is armed, and he hunts or holds the give-up mark (plan v0.11.0,
/// decision on S7). An unarmed guard never fights, so he needs no answer.
pub fn asks_floor(guard: &Guard, weapon: Weapon) -> bool {
    weapon.armed() && (guard.state.is_alert() || guard.away.mark.is_some())
}

/// Whether no cell of the floor of a guard with his feet at `feet`, joined
/// to his own, reaches the player's body at `body` ([`cells_in_reach`]).
/// False where the guard's floor has no grid (bare test worlds): there the
/// brain's own height band decides.
pub fn cut_off(nav: Option<&Nav>, feet: Vec3, body: Vec3) -> bool {
    nav.and_then(|n| n.at(feet.y))
        .is_some_and(|grid| cells_in_reach(grid, feet, body).next().is_none())
}

/// The hiding place of a guard with his feet at `feet` and his eyes
/// `eye_height` above them, from a player whose eyes are at `player_eye`
/// (design 6.4): of the free cells of his grid that he can walk to within
/// [`HIDING_WALK`], taken in the order of the walk from his own cell (four
/// neighbours a step), the first whose centre lies no nearer to the player on
/// the ground than he stands, and from whose centre at his eye height the
/// player's eyes cannot be seen. None when there is no such cell; then he
/// backs off as the brain says ([`rr_core::ai::keep_away::back_off`]).
pub fn hiding_place(
    grid: &NavGrid,
    feet: Vec3,
    eye_height: f32,
    player_eye: Vec3,
    occ: &dyn Occlusion,
) -> Option<Vec3> {
    let start = grid.nearest_walkable(feet)?;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a walk of a few metres in quarter-metre cells"
    )]
    let steps = (HIDING_WALK / grid.cell_size()).floor() as usize;
    let near = feet.xz().distance(player_eye.xz());
    let index = |(col, row): Cell| row * grid.width() + col;
    let mut seen = vec![false; grid.width() * grid.height()];
    let mut queue = VecDeque::from([(start, 0)]);
    seen[index(start)] = true;
    while let Some((cell, walked)) = queue.pop_front() {
        let at = grid.center_of(cell).with_y(feet.y);
        let eye = at + Vec3::Y * eye_height;
        if at.xz().distance(player_eye.xz()) >= near && occ.blocked(v3(eye), v3(player_eye)) {
            return Some(at);
        }
        if walked == steps {
            continue;
        }
        for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = cell
                .0
                .checked_add_signed(dc)
                .zip(cell.1.checked_add_signed(dr));
            if let Some(next) = next.filter(|&n| grid.is_walkable(n) && !seen[index(n)]) {
                seen[index(next)] = true;
                queue.push_back((next, walked + 1));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
