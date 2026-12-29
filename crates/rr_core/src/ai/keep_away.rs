// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep away (combat design 6.4, AI-008; plan v0.11.0, D10): a guard who
//! cannot fight the player, because he carries no weapon or because no cell
//! of his floor reaches the player ([`Perception::cut_off`]), calls for help
//! once in his hunt, backs off to where the player cannot see him and waits
//! there, listening. His awareness stays [`AwarenessState::Pursuit`]: he is
//! not in a fight, holds no token, has no sight memory and is braced only by
//! the rule of the pursuit.
//!
//! The record of it is a [`KeepAway`] on [`Guard`], saved with him, apart
//! from his [`super::Fight`]: it lives through the searches between, and its
//! give-up mark outlives the hunt. Times count whole microseconds, as the
//! fight's do.

use serde::{Deserialize, Serialize};

use super::fight::{Micros, Weapon};
use super::{
    AwarenessState, Bark, GUARDED_SUSPICION, Guard, GuardOutput, Perception, begin_search, enter,
    say,
};
use crate::body::GUARD_BLOW;
use crate::math::V3;

/// An armed guard keeps away once no cell of his floor has reached the
/// player for this long in a row (design 6.4).
pub const CUT_OFF_LIMIT: Micros = 1_000_000;
/// A guard who keeps away and has not seen the player for this long
/// searches, centred at his keep-away point (D10 a).
pub const LOST_AFTER: Micros = 2_000_000;
/// `KEEP_AWAY_LIMIT`: a hunt in which he kept away ends this long after he
/// first kept away in it, the searches between included (D10 d).
pub const KEEP_AWAY_LIMIT: Micros = 20_000_000;
/// `GIVE_UP_MEMORY`: how long the give-up mark lasts, counted only while he
/// is on his round and does not see the player (D10 e).
pub const GIVE_UP_MEMORY: Micros = 10_000_000;
/// Without a hiding place he backs off to this distance from the player,
/// on the ground, in metres (design 6.4).
pub const BACK_OFF: f32 = 4.0;
/// The farthest walk to a hiding place, in metres (design 6.4).
pub const HIDING_WALK: f32 = 10.0;

/// A guard's keep away and the values of his hunt that belong to it, saved
/// with him (study S3, D10, D21).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct KeepAway {
    /// Where he keeps away while he does: his hiding place, or the point
    /// [`BACK_OFF`] from the player. None while he does not keep away.
    pub point: Option<V3>,
    /// Time since he last saw the player while he keeps away.
    pub unseen: Micros,
    /// Time in a row in which an armed pursuer, who counts the player as
    /// seen, found no cell of his floor that reaches him.
    pub cut_off: Micros,
    /// Time since he first kept away in this hunt; none before (D10 d).
    pub clock: Option<Micros>,
    /// He has said [`Bark::LostTarget`] for a search from keep away in this
    /// hunt; the later ones are silent (D10 a).
    pub lost_said: bool,
    /// The give-up mark with its time left (D10 e): set when a hunt in which
    /// he kept away ends, it hides the sight of a player he cannot fight.
    pub mark: Option<Micros>,
}

impl KeepAway {
    /// He keeps away now.
    pub fn keeping(&self) -> bool {
        self.point.is_some()
    }

    /// The clock of his hunt has run out.
    fn out_of_time(&self) -> bool {
        self.clock.is_some_and(|c| c >= KEEP_AWAY_LIMIT)
    }
}

/// Whether a guard with `weapon` can fight the player of `p`: he is armed,
/// the height band of his blow reaches the player's feet, and a cell of his
/// floor reaches the player ([`Perception::cut_off`] is false).
pub fn can_fight(p: &Perception, weapon: Weapon) -> bool {
    weapon.armed() && !p.cut_off && GUARD_BLOW.on_ground(p.player_rise).is_some()
}

/// Where a guard backs off to without a hiding place: [`BACK_OFF`] from the
/// player at `player` on the ground, on the line from him through the
/// guard, at the guard's height; where the guard stands when he is that far
/// already. A guard right over the player backs off behind himself.
pub fn back_off(g: &Guard, player: V3) -> V3 {
    let away = (g.pos - player).horizontal();
    let distance = away.len();
    if distance >= BACK_OFF {
        return g.pos;
    }
    let dir = if distance > crate::math::EPSILON {
        away.scale(1.0 / distance)
    } else {
        (-g.facing).horizontal().normalize()
    };
    V3::new(
        player.x + dir.x * BACK_OFF,
        g.pos.y,
        player.z + dir.z * BACK_OFF,
    )
}

/// Moves the keep-away point of a guard who keeps away to `at`: the hiding
/// place the game found when he began ([`GuardOutput::hide`]).
pub fn hide_at(g: &mut Guard, at: V3) {
    if g.away.keeping() {
        g.away.point = Some(at);
    }
}

/// Runs the clock of his hunt on by `dt` while he hunts (D10 d).
pub(super) fn tick_clock(g: &mut Guard, dt: Micros) {
    if !g.state.is_alert() {
        return;
    }
    if let Some(clock) = g.away.clock.as_mut() {
        *clock = clock.saturating_add(dt);
    }
}

/// The sight of the player that a guard takes in for a step of `dt`, when he
/// sees `sight` of him (D10 e). Without the give-up mark, all of it. With it,
/// none while he cannot fight the player; an armed guard who sees him where
/// he can fight him loses the mark at once and takes in all of it. The mark
/// counts down only while he is on his round ([`AwarenessState::Routine`])
/// and does not see the player, and goes when its time is used up.
pub(super) fn masked_sight(
    g: &mut Guard,
    p: &Perception,
    weapon: Weapon,
    sight: f32,
    dt: Micros,
) -> f32 {
    let Some(left) = g.away.mark else {
        return sight;
    };
    if sight > 0.0 && can_fight(p, weapon) {
        g.away.mark = None;
        return sight;
    }
    if sight <= 0.0 && g.state == AwarenessState::Routine {
        let left = left.saturating_sub(dt);
        g.away.mark = (left > 0).then_some(left);
    }
    0.0
}

/// A hunt begins (D21): its values start afresh, and the give-up mark of an
/// earlier hunt goes, as a call, a wound, a body or a sight that alerts him
/// clears it.
pub(super) fn begin_hunt(g: &mut Guard) {
    g.away = KeepAway::default();
}

/// He gives up as after a search: on guard ([`AwarenessState::Guarded`]),
/// with the line [`Bark::SearchGiveUp`]; the hunt ends, and if he kept away
/// in it he takes the give-up mark (D10 e).
pub(super) fn give_up(g: &mut Guard) -> GuardOutput {
    let kept_away = g.away.clock.is_some();
    g.away = KeepAway {
        mark: kept_away.then_some(GIVE_UP_MEMORY),
        ..KeepAway::default()
    };
    enter(g, AwarenessState::Guarded);
    g.suspicion = GUARDED_SUSPICION;
    GuardOutput {
        bark: Some(say(g, Bark::SearchGiveUp)),
        ..GuardOutput::default()
    }
}

/// He begins to keep away from the player of `p` (design 6.4): no fight;
/// his point is [`back_off`] until the game gives a hiding place
/// ([`GuardOutput::hide`]); he walks there facing where he saw the player;
/// the clock of his hunt starts if it has not; he calls for help unless he
/// has shouted in this hunt (D21). Once the clock has run out he gives up
/// instead (D10 d).
pub(super) fn begin(g: &mut Guard, p: &Perception) -> GuardOutput {
    if g.away.out_of_time() {
        return give_up(g);
    }
    let point = back_off(g, p.player_pos);
    enter(g, AwarenessState::Pursuit);
    g.away.point = Some(point);
    g.away.unseen = 0;
    g.away.cut_off = 0;
    g.away.clock.get_or_insert(0);
    let call = !g.shouted;
    g.shouted = true;
    GuardOutput {
        desired_move: Some(point),
        speed: g.params.walk_speed,
        face: g.last_known,
        shout_alert: call,
        hide: true,
        ..GuardOutput::default()
    }
}

/// A pursuer with `weapon` who counts the player of `p` as seen, for a step
/// of `dt`: an unarmed one keeps away at once, an armed one once no cell of
/// his floor has reached the player for [`CUT_OFF_LIMIT`]. Until then the
/// armed one stands and watches the player when no fight is under way: a
/// step nearer cannot bring a cell, and below a high top it would take the
/// player out of his view. A fight under way goes on meanwhile, and a blow
/// in its wind-up or strike when the second runs out runs to the end of the
/// strike before he keeps away. None while he can fight the player.
pub(super) fn cut_off(
    g: &mut Guard,
    p: &Perception,
    weapon: Weapon,
    dt: Micros,
) -> Option<GuardOutput> {
    if can_fight(p, weapon) {
        g.away.cut_off = 0;
        return None;
    }
    if weapon.armed() {
        g.away.cut_off = g.away.cut_off.saturating_add(dt);
        let blow = g.fight.is_some_and(|f| f.blow_age().is_some());
        if g.away.cut_off < CUT_OFF_LIMIT || blow {
            if g.fight.is_some() {
                return None;
            }
            g.last_known = Some(p.player_pos);
            return Some(GuardOutput {
                face: g.last_known,
                ..GuardOutput::default()
            });
        }
    }
    Some(begin(g, p))
}

/// A guard with `weapon` who keeps away at `point`, for a step of `dt` in which he sees
/// `sight` of the player of `p`. Once the clock of his hunt has run out he
/// gives up (D10 d). While he sees the player he waits at his point and
/// watches him; an armed guard who can fight him again leaves keep away
/// (None: he fights or pursues, D10 c). After [`LOST_AFTER`] without the
/// player he searches as after a pursuit, but centred at his point, with
/// the line [`Bark::LostTarget`] only for the first such search in the hunt
/// (D10 a).
pub(super) fn hold(
    g: &mut Guard,
    p: &Perception,
    point: V3,
    sight: f32,
    weapon: Weapon,
    dt: Micros,
) -> Option<GuardOutput> {
    if g.away.out_of_time() {
        return Some(give_up(g));
    }
    if sight > 0.0 {
        g.away.unseen = 0;
        g.last_known = Some(p.player_pos);
        if can_fight(p, weapon) {
            g.away.point = None;
            g.away.cut_off = 0;
            return None;
        }
    } else {
        g.away.unseen = g.away.unseen.saturating_add(dt);
        if g.away.unseen >= LOST_AFTER {
            g.away.point = None;
            g.away.unseen = 0;
            let mut out = begin_search(g, point);
            if !g.away.lost_said {
                g.away.lost_said = true;
                out.bark = Some(say(g, Bark::LostTarget));
            }
            return Some(out);
        }
    }
    Some(GuardOutput {
        desired_move: Some(point),
        speed: g.params.walk_speed,
        face: g.last_known,
        ..GuardOutput::default()
    })
}

#[cfg(test)]
mod tests;
