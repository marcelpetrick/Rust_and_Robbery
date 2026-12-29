// SPDX-License-Identifier: GPL-3.0-or-later
//! Equipment in hand: choosing slots and arrows, the bow's draw and
//! release, blackjack and sword blows, and eating.
//!
//! Holding the attack button draws the bow (`rr_core::bow`); letting go
//! looses an arrow whose speed follows the draw power and whose spread
//! follows the sway, which grows while a full draw is held. The cancel
//! button eases the string back, and it stays slack until attack is let go. The blackjack knocks out a guard (or tips
//! the straw dummy) only from behind.
//!
//! A sword or blackjack blow lands where its arc meets a body
//! ([`rr_core::arc`], combat design 4.2): a slash on the first guard
//! the blade meets, a thrust or a cosh at its contact on a guard whose
//! body lies in its arc (one whose centre lies in the arc first, then the
//! nearest), a dummy only while no guard is in reach there, never through
//! a wall and on one target only.
//!
//! The blows run on the fixed clock (study S4): [`stamp_attack`] stamps
//! each attack press and release with its moment on the fixed clock
//! ([`fixed_stamp`]), [`melee`] moves the
//! blow on in each fixed step after the guards, piece by piece between the
//! stamped edges, and judges a cut on a guard's fight at its moment
//! (`rr_core::ai::fight::openings`): a guard who parries it clangs and
//! makes a clash that other guards hear. [`show_blow`] moves the drawn
//! blow after it each frame.
//!
//! `Cancel` with the sword raises the block (combat design 7):
//! [`stamp_block`] stamps its presses and releases as [`stamp_attack`] does,
//! and the block's fixed step (`crate::vitals::block`) meets each guard's
//! blow with them. That step also decides, before [`melee`], which attack
//! presses start a sword cut and pays for it (design 4.5); [`melee`] starts
//! none on a press it refused ([`SwordGate`]). With the bow `Cancel` still
//! eases the draw; with the blackjack it only earns a line.

use crate::arrows::Arrow;
use crate::bridge::v3;
use crate::flinch::Wounded;
use crate::guards::{Carried, GuardBrain, GuardInfo, GuardWalk, LastSight, PlayerFooting, eye_of};
use crate::input::{Action, ActionState};
use crate::interact::{Door, Dummy, Mission, Notify, PlayerInventory, view_forward};
use crate::level::StaticWorld;
use crate::player::motor::Body;
use crate::player::{DRAWN_BOW_SPEED, GameCommand, Overlay, Phase, PlayerState, SpeedCap, aim_eye};
use crate::sfx::{Sfx, SoundId, steel_clang};
use crate::stealth::{CarriedLight, Noise, StealthUpdate};
use crate::viewmodel::blow::{Blow, SLASH_WIND_UP, Shown, Stroke};
use crate::viewmodel::step::BlowLine;
use crate::vitals::{PlayerBlock, PlayerHealth};
use bevy::prelude::*;
use rr_core::ai::fight::openings::{CutMoment, cut};
use rr_core::ai::fight::{micros_to_secs, secs_to_micros};
use rr_core::ai::{BEHIND_DOT, HitOutcome, Micros, SwordBlow, knock_out, startle};
use rr_core::arc::{Attacker, Kind, State, Strike, Target, WOUND_UP, first_hit_at};
use rr_core::block::{CancelUse, NO_PARRY, cancel_use};
use rr_core::bow::BowState;
use rr_core::inventory::{ArrowKind, Equip, FoodKind, Inventory, InventoryError, ItemKind};
use rr_core::math::V3;
use rr_core::rng::SplitMix64;
use rr_core::stealth::{NoiseEvent, NoiseKind, carried_light};
use std::collections::{HashMap, VecDeque};
use std::time::Duration;

/// Height of a guard's chest above his feet, and of the dummy's: a blow
/// needs a free line from the eye to the target's eye or chest.
pub const CHEST: f32 = 1.2;
/// Fewest seconds between the starts of two blows.
pub const SWING_TIME: f32 = 0.55;
/// Arrow speed at no draw.
pub const MIN_ARROW_SPEED: f32 = 12.0;
/// Extra arrow speed at full draw.
pub const DRAW_SPEED_GAIN: f32 = 38.0;
/// Spread angle in radians per unit of sway.
pub const SPREAD_PER_SWAY: f32 = 0.08;
/// Seconds to take the next arrow from the quiver after a release; the
/// bow does not draw until it is on the string.
pub const RENOCK: f32 = 0.35;

/// True when an arrow sits on the string: one is left, and the next is
/// not still being taken from the quiver `since_release` seconds after a
/// shot (negative: never shot).
pub fn arrow_on_string(has_arrow: bool, since_release: f32) -> bool {
    has_arrow && !(0.0..RENOCK).contains(&since_release)
}

/// The arrow on the string, which shows in hand and, as a fire arrow,
/// lights the archer: the selected kind while the bow is in hand, an
/// arrow of that kind is left and none is being taken from the quiver.
pub fn nocked_shown(inv: &Inventory, since_release: f32) -> Option<ArrowKind> {
    inv.nocked_arrow()
        .filter(|_| arrow_on_string(true, since_release))
}

/// The hands: bow draw and the blow in progress.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Hands {
    /// Bow draw state.
    pub bow: BowState,
    /// Seconds until the next blow may start (0 when ready).
    pub swing: f32,
    /// The draw was cancelled; the bow stays slack until attack is let go.
    pub held_off: bool,
    /// The blow in progress, as the rules judge it.
    pub blow: Option<Blow>,
    /// The blow as drawn: held still for a moment when it lands on a body,
    /// and so ending up to that moment after the rules' blow.
    pub shown: Shown,
    /// The guard or dummy the blow in progress has landed on, once it has:
    /// one blow hits one target.
    pub struck: Option<Entity>,
    /// The next sword cut comes from the right (cuts alternate).
    pub next_from_right: bool,
    /// Seconds since the string was last let go (negative: never).
    pub since_release: f32,
    /// What the fixed steps since the last frame did to the blow, for the
    /// drawn blow to follow ([`show_blow`]).
    pub view: ViewCues,
}

/// What the fixed steps did to the blow since the drawn blow last followed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewCues {
    /// The blow landed on a body.
    pub landed: bool,
    /// A blow started.
    pub started: Option<Started>,
}

/// A blow that started in the fixed steps since the last frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Started {
    /// The blow of the rules just before it started.
    pub before: Option<Blow>,
    /// The blow that started (none when the weapon starts none).
    pub blow: Option<Blow>,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            bow: BowState::Idle,
            swing: 0.0,
            held_off: false,
            blow: None,
            shown: Shown::default(),
            struck: None,
            next_from_right: true,
            since_release: -1.0,
            view: ViewCues::default(),
        }
    }
}

/// Seeded aim jitter, so runs repeat exactly.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct AimRng(pub SplitMix64);

impl Default for AimRng {
    fn default() -> Self {
        Self(SplitMix64::new(0xB0_57_12))
    }
}

/// Display name of an arrow kind.
pub fn arrow_name(kind: ArrowKind) -> &'static str {
    match kind {
        ArrowKind::Broadhead => "Broadhead",
        ArrowKind::Water => "Water",
        ArrowKind::Fire => "Fire",
        ArrowKind::Blunt => "Blunt",
        ArrowKind::Poison => "Poison",
    }
}

/// Status line part for what is in hand, and the meat carried for dogs.
pub fn equipment_text(inv: &Inventory) -> String {
    let hand = hand_text(inv);
    if inv.meat == 0 {
        hand
    } else {
        format!("{hand} | Meat x{}", inv.meat)
    }
}

/// Status line part for what is in hand.
pub fn hand_text(inv: &Inventory) -> String {
    match inv.selected {
        None => "Hands empty".to_string(),
        Some(Equip::Blackjack) => "Blackjack".to_string(),
        Some(Equip::Sword) => "Sword".to_string(),
        Some(Equip::Bow) => format!(
            "Bow: {} x{}",
            arrow_name(inv.arrow_kind),
            inv.arrows[inv.arrow_kind.index()]
        ),
    }
}

/// Switches to the previous arrow kind that has arrows left.
pub fn previous_arrow(inv: &mut Inventory) -> Option<ArrowKind> {
    let n = ArrowKind::ALL.len();
    let start = inv.arrow_kind.index();
    let prev = (1..=n)
        .map(|step| ArrowKind::ALL[(start + n - step) % n])
        .find(|k| inv.arrows[k.index()] > 0)?;
    inv.arrow_kind = prev;
    Some(prev)
}

/// The note after an arrow key: why nothing changed, or that a bow is
/// still missing. `None` when the arrow went onto the bow.
pub fn arrow_note(result: &Result<ArrowKind, InventoryError>, has_bow: bool) -> Option<String> {
    match result {
        Ok(_) if has_bow => None,
        Ok(kind) => Some(format!(
            "{} arrows ready. Now all you need is a bow.",
            arrow_name(*kind)
        )),
        Err(InventoryError::NoArrows(kind)) => Some(format!(
            "No {} arrows left. The quiver shrugs.",
            kind.word()
        )),
        Err(e) => Some(format!("Not yet: {e}.")),
    }
}

/// Draw power at which each creak of the draw sounds, low to high: the
/// wood and the string complain more the further they are pulled.
pub const DRAW_GRAINS: [(f32, SoundId); 3] = [
    (0.0, SoundId::BowDrawLow),
    (0.4, SoundId::BowDrawMid),
    (0.75, SoundId::BowDrawHigh),
];

/// The creak to play when the draw power goes from `before` to `after`:
/// the highest mark passed, or `None` when no mark was passed.
pub fn draw_grain(before: f32, after: f32) -> Option<SoundId> {
    DRAW_GRAINS
        .iter()
        .rev()
        .find(|(mark, _)| before <= *mark && *mark < after)
        .map(|(_, sound)| *sound)
}

/// Display name of a food.
pub fn food_name(food: FoodKind) -> &'static str {
    match food {
        FoodKind::Apple => "apple",
        FoodKind::Bread => "bread",
        FoodKind::Cheese => "cheese",
        FoodKind::RoastChicken => "roast chicken",
    }
}

/// Makes sure the selected arrow kind has arrows, if any are left.
pub fn ensure_arrow(inv: &mut Inventory) {
    if inv.arrows[inv.arrow_kind.index()] == 0 {
        let _ = inv.cycle_arrow();
    }
}

/// Eats the most filling food carried. Returns what was eaten.
pub fn eat_best(inv: &mut Inventory, health: &mut rr_core::health::Health) -> Option<FoodKind> {
    let food = FoodKind::ALL
        .into_iter()
        .filter(|f| inv.food[f.index()] > 0)
        .max_by(|a, b| a.heal_amount().total_cmp(&b.heal_amount()))?;
    let _ = inv.remove(&ItemKind::Food(food));
    health.eat(food);
    Some(food)
}

/// Direction of a loosed arrow: the view direction tilted by sway.
pub fn arrow_direction(forward: Vec3, sway: f32, rng: &mut SplitMix64) -> Vec3 {
    let spread = sway * SPREAD_PER_SWAY;
    let yaw = rng.range_f32(-spread, spread);
    let pitch = rng.range_f32(-spread, spread);
    (Quat::from_rotation_y(yaw) * Quat::from_axis_angle(Vec3::X, pitch) * forward).normalize()
}

/// True when `attacker` stands behind someone at `pos` facing `facing`.
pub fn is_behind(pos: Vec3, facing: Vec3, attacker: Vec3) -> bool {
    let to_attacker = (attacker - pos).with_y(0.0).normalize_or_zero();
    facing.with_y(0.0).normalize_or_zero().dot(to_attacker) < BEHIND_DOT
}

/// The kind of blow the arc rule judges for a stroke.
pub fn strike(stroke: Stroke) -> Strike {
    match stroke {
        Stroke::Slash { from_right } => Strike::Slash { from_right },
        Stroke::Thrust { .. } => Strike::Thrust,
        Stroke::Cosh => Strike::Cosh,
    }
}

/// True while a slash waits wound up at the top of its wind-up.
fn waiting(blow: &Blow) -> bool {
    blow.hold.is_some() && blow.t >= SLASH_WIND_UP
}

/// The phase of the fast part of a blow (0 where it begins, 1 where it
/// ends) at the start and at the end of one step from `before` to
/// `after`, both by the stroke after the step: a slash that turned into a
/// thrust counts as a thrust from the top of its wind-up. A slash that
/// waits wound up stands at [`WOUND_UP`], just below 0, where the cut has
/// not begun: it meets no target on the edge where the cut begins until it
/// is let go, and then it passes it.
pub fn phases(before: &Blow, after: &Blow) -> (f32, f32) {
    let stroke = after.stroke;
    let phase = |blow: &Blow| {
        if waiting(blow) && matches!(stroke, Stroke::Slash { .. }) {
            WOUND_UP
        } else {
            (blow.t - stroke.fast_start()) / stroke.fast_length()
        }
    };
    (phase(before), phase(after))
}

/// Where the eye and every body a blow can meet stood at the end of the
/// last frame: each frame of a blow starts there. The view's turn comes
/// whole from the look of the frame ([`PlayerState::turn`]), so a flick
/// of more than half a circle keeps its way.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct LastFrame {
    /// The eye; `None` before the first frame.
    pub eye: Option<Vec3>,
    /// The feet of each guard and dummy.
    pub feet: HashMap<Entity, Vec3>,
}

/// What a blow lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// A guard, servant or sleeper.
    Guard(Entity),
    /// The straw dummy.
    Dummy(Entity),
}

/// Slot, arrow and food commands.
pub fn choose_equipment(
    mut cmds: MessageReader<GameCommand>,
    mut inventory: ResMut<PlayerInventory>,
    mut health: ResMut<PlayerHealth>,
    mut hands: ResMut<Hands>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<Sfx>,
) {
    for c in cmds.read() {
        match *c {
            GameCommand::SelectSlot(n) => match inventory.0.select(n) {
                Ok(_) => {
                    hands.bow.cancel();
                    ensure_arrow(&mut inventory.0);
                }
                Err(e) => {
                    notify.write(Notify(format!("Not yet: {e}.")));
                }
            },
            GameCommand::SelectArrow(kind) => {
                let before = (inventory.0.selected, inventory.0.arrow_kind);
                let result = inventory.0.select_arrow(kind);
                if (inventory.0.selected, inventory.0.arrow_kind) != before {
                    // A new arrow goes on the string from slack.
                    hands.bow.cancel();
                    hands.held_off = true;
                }
                if let Some(note) = arrow_note(&result, inventory.0.bow) {
                    notify.write(Notify(note));
                }
            }
            GameCommand::NextArrow => {
                let _ = inventory.0.cycle_arrow();
            }
            GameCommand::PrevArrow => {
                let _ = previous_arrow(&mut inventory.0);
            }
            GameCommand::Eat => match eat_best(&mut inventory.0, &mut health.0) {
                Some(f) => {
                    notify.write(Notify(format!("You eat the {}. Delicious.", food_name(f))));
                    sfx.write(Sfx::ui(SoundId::Eat));
                }
                None => {
                    notify.write(Notify("Nothing to eat.".to_string()));
                }
            },
            GameCommand::Cancel => match cancel_use(inventory.0.selected) {
                CancelUse::EaseBow => {
                    hands.bow.cancel();
                    hands.held_off = true;
                }
                CancelUse::NoParry => {
                    notify.write(Notify(NO_PARRY.to_string()));
                }
                // The block's fixed step raises the block from the stamped
                // press (`crate::vitals::block`).
                CancelUse::Block | CancelUse::Nothing => {}
            },
            _ => {}
        }
    }
}

/// The cap on the player's step with the bow in `bow`, `since_release`
/// seconds after the last shot: [`DRAWN_BOW_SPEED`] while it is drawing or
/// held drawn, and while the next arrow is nocked, the [`RENOCK`] after a
/// shot, with the bow in hand or put away (Q84); otherwise none (combat
/// design 4.6, Q81).
pub fn bow_cap(bow: BowState, since_release: f32) -> Option<f32> {
    let nocking = (0.0..RENOCK).contains(&since_release);
    (nocking || bow != BowState::Idle).then_some(DRAWN_BOW_SPEED)
}

/// Whether the string may be drawn with the bow in `bow` and the player's
/// body in `body`: a draw under way goes on anywhere, also when he leaves
/// the ground; a new one waits until he stands or holds a ladder, so not in
/// the air or while he pulls himself up onto a ledge (combat design 4.6).
pub fn may_draw(bow: BowState, body: &Body) -> bool {
    bow != BowState::Idle || body.grounded || body.climbing
}

/// Sets the player's [`SpeedCap`] from the bow on every frame, after
/// [`use_bow`] (see [`bow_cap`]): also with the bow put away, paused or out
/// of play, where the bow is slack and only the nock can cap the step.
pub fn cap_the_step(hands: Res<Hands>, mut cap: ResMut<SpeedCap>) {
    cap.0 = bow_cap(hands.bow, hands.since_release);
}

/// Draws and looses the bow. A draw starts only while an arrow is on the
/// string, so not during the [`RENOCK`] wait after a shot, and only where
/// [`may_draw`] lets it: a press in the air waits, and the draw starts once
/// he stands if the button is still held. With the bow in hand stamina
/// comes back here, once the time without regeneration after a caught blow
/// has run out (combat design 7); with anything else in hand the block's
/// fixed step gives it back (`rr_core::block::run_step`).
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn use_bow(
    mut commands: Commands,
    time: Res<Time>,
    actions: Res<ActionState>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    world: Res<StaticWorld>,
    mut inventory: ResMut<PlayerInventory>,
    mut health: ResMut<PlayerHealth>,
    mut hands: ResMut<Hands>,
    mut rng: ResMut<AimRng>,
    mut sfx: MessageWriter<Sfx>,
    block: Option<Res<PlayerBlock>>,
) {
    let resting = block.is_none_or(|b| b.0.no_regen == 0);
    let bow_in_hand = inventory.0.selected == Some(Equip::Bow);
    // The next arrow comes out of the quiver even with the bow put away.
    if hands.since_release >= 0.0 && !paused.is_paused() {
        hands.since_release += time.delta_secs();
    }
    if !bow_in_hand || paused.is_paused() || !phase.is_playing() {
        hands.bow.cancel();
        // Stamina comes back with the bow in hand (in a menu time stands).
        if bow_in_hand && resting {
            health.0.regen_stamina(time.delta_secs());
        }
        return;
    }
    let has_arrow = inventory.0.arrows[inventory.0.arrow_kind.index()] > 0;
    let (power, fatigue) = (hands.bow.draw_power(), hands.bow.fatigue());
    hands.held_off &= actions.held(Action::Primary);
    // A new draw waits until the next arrow is on the string.
    let holding = actions.held(Action::Primary)
        && arrow_on_string(has_arrow, hands.since_release)
        && !hands.held_off
        && may_draw(hands.bow, &state.body);
    let drain = hands
        .bow
        .update(time.delta_secs(), holding, health.0.stamina);
    if drain > 0.0 {
        health.0.drain_stamina(drain);
    } else if !holding && resting {
        health.0.regen_stamina(time.delta_secs());
    }
    if let Some(grain) = draw_grain(power, hands.bow.draw_power()) {
        sfx.write(Sfx::ui(grain));
    }
    if fatigue <= 0.0 && hands.bow.fatigue() > 0.0 {
        sfx.write(Sfx::ui(SoundId::BowCreak));
    }
    if !actions.just_released(Action::Primary) || hands.bow == BowState::Idle {
        return;
    }
    let released = hands.bow.release();
    let Some(shot) = released else {
        // Too little draw: the string slaps the empty air and the arrow
        // stays on the string.
        sfx.write(Sfx::ui(SoundId::BowDryFire));
        return;
    };
    hands.since_release = 0.0;
    let Some(kind) = inventory.0.take_arrow() else {
        return;
    };
    ensure_arrow(&mut inventory.0);
    let forward = view_forward(state.yaw, state.pitch);
    let eye = aim_eye(&state, &world.collision);
    let sway = shot.sway * health.0.aim_sway_multiplier();
    let dir = arrow_direction(forward, sway, &mut rng.0);
    let vel = dir * (MIN_ARROW_SPEED + DRAW_SPEED_GAIN * shot.power);
    commands.spawn((
        Arrow {
            vel,
            kind,
            stuck: false,
            age: 0.0,
            power: shot.power,
        },
        Transform::from_translation(eye + forward * 0.3)
            .with_rotation(crate::arrows::arrow_rotation(vel)),
        crate::viewmodel::ArrowLook,
    ));
    sfx.write(Sfx::ui(SoundId::BowRelease));
}

/// A press or a release of the attack button, stamped with the game time
/// at which it came in (study S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// Moment of the edge on the fixed clock ([`fixed_stamp`]).
    pub at: Duration,
    /// Pressed (true) or let go.
    pub down: bool,
}

/// The attack button for the blows of the fixed steps (study S4): the
/// edges that no fixed step has reached yet, each with its game time, and
/// the button as the last fixed step left it. A load and a mission start
/// empty it, as they drop the blow in progress.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct AttackButton {
    /// Edges not reached yet, oldest first.
    pub edges: VecDeque<Edge>,
    /// The button is down, as the fixed steps have reached it.
    pub held: bool,
    /// The button was down when it was last stamped.
    pub stamped: bool,
    /// The turn of the view since the last fixed step, in radians
    /// (summed from [`PlayerState::turn`] of each frame).
    pub turn: f32,
}

/// The moment of the frame that reads an input, on the line of the fixed
/// clock: the time the fixed steps have run and the time they still owe
/// (`Time::overstep`), plus the frame's step of the world clock, which
/// the fixed loop takes up after `PreUpdate`. The world clock itself runs
/// one frame ahead of the fixed steps for each pause, because the frame in
/// which the game pauses moves it on while the fixed loop is held
/// ([`crate::player::hold_world_clock`]). Every edge that the fixed steps
/// read is stamped here.
pub fn fixed_stamp(fixed: &Time<Fixed>, world: &Time<Virtual>) -> Duration {
    fixed.elapsed() + fixed.overstep() + world.delta()
}

/// Stamps the attack presses and releases of this frame with its moment on
/// the fixed clock ([`fixed_stamp`]), before the fixed steps of the frame
/// run, so each step finds the edges that fall inside it at their own
/// moments (study S4). An edge is stamped with the moment of the frame
/// that reads it, as the blows were started when they ran once a frame. A
/// paused game takes none.
pub fn stamp_attack(
    fixed: Res<Time<Fixed>>,
    world: Res<Time<Virtual>>,
    mut cmds: MessageReader<GameCommand>,
    actions: Res<ActionState>,
    paused: Res<Overlay>,
    state: Res<PlayerState>,
    mut button: ResMut<AttackButton>,
) {
    let pressed = cmds.read().filter(|c| **c == GameCommand::Primary).count() > 0;
    if paused.is_paused() {
        return;
    }
    let at = fixed_stamp(&fixed, &world);
    button.turn += state.turn;
    if pressed {
        button.edges.push_back(Edge { at, down: true });
        button.stamped = true;
    }
    if button.stamped && !actions.held(Action::Primary) {
        button.edges.push_back(Edge { at, down: false });
        button.stamped = false;
    }
}

/// The block button (`Cancel`) for the block of the fixed steps (study S4,
/// combat design 7): its presses and releases that no fixed step has
/// reached yet, each with its game time, and the button as the last fixed
/// step left it. A load and a mission start drop the edges and take the
/// button as it is held then ([`BlockButton::held_now`]), so a button held
/// across a load comes in as held, not as a press (D20).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct BlockButton {
    /// Edges not reached yet, oldest first.
    pub edges: VecDeque<Edge>,
    /// The button is down, as the fixed steps have reached it.
    pub held: bool,
    /// The button was down when it was last stamped.
    pub stamped: bool,
}

impl BlockButton {
    /// The button as `actions` hold it now, with no edge waiting.
    pub fn held_now(actions: Option<&ActionState>) -> Self {
        let held = actions.is_some_and(|a| a.held(Action::Cancel));
        Self {
            edges: VecDeque::new(),
            held,
            stamped: held,
        }
    }
}

/// Stamps the presses and releases of the block button on the fixed clock
/// ([`fixed_stamp`]), before the fixed steps of the frame run, as [`stamp_attack`] does
/// for the attack button. A paused game takes none;
/// a button pressed in the pause and still held when the game goes on
/// counts from then.
pub fn stamp_block(
    fixed: Res<Time<Fixed>>,
    world: Res<Time<Virtual>>,
    mut cmds: MessageReader<GameCommand>,
    actions: Res<ActionState>,
    paused: Res<Overlay>,
    mut button: ResMut<BlockButton>,
) {
    let pressed = cmds.read().filter(|c| **c == GameCommand::Cancel).count() > 0;
    if paused.is_paused() {
        return;
    }
    let at = fixed_stamp(&fixed, &world);
    if pressed || (actions.held(Action::Cancel) && !button.stamped) {
        button.edges.push_back(Edge { at, down: true });
        button.stamped = true;
    }
    if button.stamped && !actions.held(Action::Cancel) {
        button.edges.push_back(Edge { at, down: false });
        button.stamped = false;
    }
}

/// The attack presses of the current fixed step for which the block's
/// step paid a sword cut (combat design 4.5 and 7). [`melee`] starts a
/// sword blow only on these, so no cut starts unpaid; a press refused for
/// a raised block or too little stamina is not on the list.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SwordGate {
    /// The game times of the paid presses.
    pub paid: Vec<Duration>,
}

impl SwordGate {
    /// Whether the press stamped `at` may start a blow with `selected` in
    /// hand: a sword blow only when it was paid (it is taken off the list),
    /// any other as before.
    pub fn allows(&mut self, at: Duration, selected: Option<Equip>) -> bool {
        if selected != Some(Equip::Sword) {
            return true;
        }
        let found = self.paid.iter().position(|p| *p == at);
        found.map(|i| self.paid.remove(i)).is_some()
    }
}

/// Where in a fixed step one piece of a blow runs, between two edges of
/// the attack button, in microseconds from the start of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    from: Micros,
    to: Micros,
    step: Micros,
}

impl Piece {
    /// The share of the step at `t` (a fixed step is never empty; the
    /// divisor of at least 1 µs only keeps the sum finite).
    #[allow(clippy::cast_precision_loss, reason = "a step is far below 2^24 µs")]
    fn share(self, t: Micros) -> f32 {
        t as f32 / self.step.max(1) as f32
    }

    /// The moment of the step at the fraction `s` of the piece.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a fraction of a short piece"
    )]
    fn moment(self, s: f32) -> Micros {
        self.from + ((self.to - self.from) as f32 * s.clamp(0.0, 1.0)).round() as Micros
    }
}

/// Starts, moves on and lands blackjack and sword blows on the fixed
/// clock, so a blow meets a guard's blow at its own moment of game time
/// (study S4). A blow starts on an attack press once [`SWING_TIME`] has
/// passed since the last one began, even while that one still comes back;
/// each piece of a step between two edges of the button moves it on and
/// asks the arc rule whether the weapon met a guard or a dummy, until it
/// lands once. "From behind" is judged when it lands. Switching weapons, a
/// load or the end of play drops a blow in progress. A sword blow starts
/// only on a press the block's step paid for ([`SwordGate`]). The drawn
/// blow follows in [`show_blow`].
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn melee(
    time: Res<Time>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    world: Res<StaticWorld>,
    inventory: Res<PlayerInventory>,
    mut hands: ResMut<Hands>,
    mut button: ResMut<AttackButton>,
    mut last: ResMut<LastFrame>,
    mut targets: MeleeTargets,
    mut sfx: MessageWriter<Sfx>,
    mut gate: Option<ResMut<SwordGate>>,
) {
    let end = time.elapsed();
    let start = end.saturating_sub(time.delta());
    let step = secs_to_micros(time.delta_secs());
    let eye = aim_eye(&state, &world.collision);
    let attacker = Attacker {
        eye_before: v3(last.eye.unwrap_or(eye)),
        eye: v3(eye),
        feet: targets.footing.contact.y,
        facing: v3(view_forward(state.yaw, state.pitch)),
        turn: std::mem::take(&mut button.turn),
    };
    let feet = targets.feet();
    let line = targets.line(&world);
    let mut from = 0;
    loop {
        let edge = button.edges.front().copied().filter(|e| e.at <= end);
        let to = edge.map_or(step, |e| {
            secs_to_micros(e.at.saturating_sub(start).as_secs_f32()).min(step)
        });
        let piece = Piece { from, to, step };
        let held = button.held;
        let moved = Moved {
            attacker: &attacker,
            last: &last.feet,
            now: &feet,
            line: &line,
        };
        move_blow(
            piece,
            held,
            *phase,
            &inventory,
            &state,
            &mut hands,
            moved,
            &mut targets,
            &mut sfx,
        );
        from = to;
        let Some(edge) = edge else { break };
        button.edges.pop_front();
        button.held = edge.down;
        let allowed = |g: &mut ResMut<SwordGate>| g.allows(edge.at, inventory.0.selected);
        if edge.down && gate.as_mut().is_none_or(allowed) {
            start_blow(*phase, &inventory, &mut hands);
        }
    }
    last.eye = Some(eye);
    last.feet = feet;
}

/// Where the eye and the bodies stood at the start and the end of a step,
/// and what cuts the line of a blow.
#[derive(Clone, Copy)]
struct Moved<'a> {
    attacker: &'a Attacker,
    last: &'a HashMap<Entity, Vec3>,
    now: &'a HashMap<Entity, Vec3>,
    line: &'a BlowLine,
}

/// Moves the blow in progress on over `piece` of a step with the button
/// `held`, and lands it where it meets a body.
#[allow(clippy::too_many_arguments)] // One piece of the system above.
fn move_blow(
    piece: Piece,
    held: bool,
    phase: Phase,
    inventory: &PlayerInventory,
    state: &PlayerState,
    hands: &mut Hands,
    moved: Moved,
    targets: &mut MeleeTargets,
    sfx: &mut MessageWriter<Sfx>,
) {
    let dt = micros_to_secs(piece.to - piece.from);
    hands.swing = (hands.swing - dt).max(0.0);
    let Some(mut blow) = hands.blow else { return };
    if !(phase.is_playing() && inventory.0.selected == Some(blow.stroke.weapon())) {
        hands.blow = None;
        return;
    }
    let start = blow;
    let moments = blow.advance(dt, held);
    hands.blow = (!blow.done()).then_some(blow);
    if moments.fast && blow.stroke.weapon() == Equip::Sword {
        sfx.write(Sfx::ui(SoundId::SwordSwing));
    }
    if hands.struck.is_some() {
        return;
    }
    let (a, b) = (piece.share(piece.from), piece.share(piece.to));
    let at = |s: f32| moved.attacker.eye_before.lerp(moved.attacker.eye, s);
    let attacker = Attacker {
        eye_before: at(a),
        eye: at(b),
        turn: moved.attacker.turn * (b - a),
        ..*moved.attacker
    };
    let hit = targets.meet(
        strike(blow.stroke),
        phases(&start, &blow),
        &attacker,
        (moved.last, moved.now, a, b),
        moved.line,
    );
    if let Some((hit, s)) = hit {
        hands.struck = Some(match hit {
            Hit::Guard(e) | Hit::Dummy(e) => e,
        });
        hands.view.landed = true;
        let moment = (piece.moment(s), piece.step);
        land_blow(blow.stroke, hit, moment, state, targets, sfx);
    }
}

/// An attack press: a blow starts when a blackjack or a sword is in hand,
/// the gate between blows is open and the game is in play. The gate alone
/// decides: by then the last blow only comes back (`viewmodel::blow`),
/// and the new one starts from where it is drawn.
fn start_blow(phase: Phase, inventory: &PlayerInventory, hands: &mut Hands) {
    let Some(weapon @ (Equip::Blackjack | Equip::Sword)) = inventory.0.selected else {
        return;
    };
    if hands.swing > 0.0 || !phase.is_playing() {
        return;
    }
    hands.swing = SWING_TIME;
    let from_right = hands.next_from_right;
    if weapon == Equip::Sword {
        hands.next_from_right = !from_right;
    }
    let before = hands.blow;
    hands.blow = Blow::start(weapon, from_right);
    hands.view.started = Some(Started {
        before,
        blow: hands.blow,
    });
    hands.struck = None;
}

/// The drawn blow follows the blow of the rules each frame, and stands
/// still for a moment from the frame the blow landed on a body; a blow the
/// fixed steps started in this frame starts its drawing after that. A
/// switch of weapons or the end of play drops the drawing; a paused game
/// holds it.
pub fn show_blow(
    time: Res<Time>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    inventory: Res<PlayerInventory>,
    mut hands: ResMut<Hands>,
) {
    if paused.is_paused() {
        return;
    }
    let selected = inventory.0.selected;
    let kept = |b: &Blow| phase.is_playing() && selected == Some(b.stroke.weapon());
    if hands.shown.blow.is_some_and(|b| !kept(&b)) {
        hands.shown = Shown::default();
    }
    let cues = std::mem::take(&mut hands.view);
    let rule = cues.started.map_or(hands.blow, |s| s.before).filter(kept);
    hands.shown.follow(rule.as_ref(), time.delta_secs());
    if cues.landed {
        hands.shown.land();
    }
    if let Some(started) = cues.started {
        hands.shown.start(started.blow);
    }
}

/// Everything a blow can land on, and what it changes.
#[derive(bevy::ecs::system::SystemParam)]
// One blow, many targets; system parameters are borrowed world access
// with nothing worth printing.
#[allow(clippy::type_complexity, missing_debug_implementations)]
pub struct MeleeTargets<'w, 's> {
    guards: Query<
        'w,
        's,
        (
            Entity,
            &'static mut GuardBrain,
            &'static GuardInfo,
            &'static Transform,
            &'static LastSight,
            &'static mut GuardWalk,
        ),
        Without<Carried>,
    >,
    dummies: Query<'w, 's, (Entity, &'static mut Dummy, &'static Transform), Without<GuardBrain>>,
    footing: Res<'w, PlayerFooting>,
    doors: Query<'w, 's, &'static Door>,
    mission: ResMut<'w, Mission>,
    notify: MessageWriter<'w, Notify>,
    wounded: MessageWriter<'w, Wounded>,
    noises: MessageWriter<'w, Noise>,
}

impl MeleeTargets<'_, '_> {
    /// Where every guard and dummy stands now.
    fn feet(&self) -> HashMap<Entity, Vec3> {
        self.guards
            .iter()
            .map(|(e, _, _, at, ..)| (e, at.translation))
            .chain(self.dummies.iter().map(|(e, _, at)| (e, at.translation)))
            .collect()
    }

    /// What cuts the line of a blow in `world`: its boxes, each door where
    /// it is seen ([`BlowLine`], the same test as the view step's).
    fn line(&self, world: &StaticWorld) -> BlowLine {
        let doors: Vec<&Door> = self.doors.iter().collect();
        BlowLine::new(&world.collision.boxes, &doors)
    }

    /// What the blow meets between phase `before` and `after` of this
    /// piece of a step, and at which fraction of the piece, along `line`.
    /// Each body moves from where it stood at the share `a` of the step to
    /// where it stands at the share `b`, between `last` and `now`. Carried
    /// guards are not asked at all; animals never.
    fn meet(
        &self,
        strike: Strike,
        (before, after): (f32, f32),
        attacker: &Attacker,
        (last, now, a, b): (&HashMap<Entity, Vec3>, &HashMap<Entity, Vec3>, f32, f32),
        line: &BlowLine,
    ) -> Option<(Hit, f32)> {
        let target = |e: Entity, feet: Vec3, eye: f32, kind: Kind, down: bool| {
            let to = now.get(&e).copied().unwrap_or(feet);
            let from = last.get(&e).copied().unwrap_or(to);
            Target {
                feet_before: v3(from.lerp(to, a)),
                feet: v3(from.lerp(to, b)),
                eye,
                chest: CHEST,
                kind,
                state: if down { State::Down } else { State::Up },
            }
        };
        let (hits, bodies): (Vec<Hit>, Vec<Target>) = self
            .guards
            .iter()
            .map(|(e, brain, info, at, ..)| {
                let feet = at.translation;
                let eye = eye_of(Vec3::ZERO, info).y;
                let down = brain.0.state.is_incapacitated();
                (Hit::Guard(e), target(e, feet, eye, Kind::Guard, down))
            })
            .chain(self.dummies.iter().map(|(e, dummy, at)| {
                let feet = at.translation;
                (
                    Hit::Dummy(e),
                    target(e, feet, CHEST, Kind::Dummy, dummy.down),
                )
            }))
            .unzip();
        let free = |from: V3, to: V3| line.free(from, to);
        first_hit_at(strike, before, after, attacker, &bodies, &free).map(|(i, s)| (hits[i], s))
    }
}

/// The `stroke` lands on `hit` at `at` microseconds into a fixed step of
/// `step`; the rules are those of `rr_core::ai`.
fn land_blow(
    stroke: Stroke,
    hit: Hit,
    (at, step): (Micros, Micros),
    state: &PlayerState,
    t: &mut MeleeTargets,
    sfx: &mut MessageWriter<Sfx>,
) {
    let me = state.position();
    let weapon = stroke.weapon();
    match hit {
        Hit::Guard(e) => {
            // The arc found him in this query, in this system: he is there.
            let (_, mut brain, info, feet, sighting, mut walk) =
                t.guards.get_mut(e).expect("the arc's guard");
            let at_feet = feet.translation;
            let body = at_feet + Vec3::Y * CHEST;
            if weapon == Equip::Blackjack {
                let behind = is_behind(at_feet, crate::bridge::vec3(brain.0.facing), me);
                if behind && knock_out(&mut brain.0) {
                    t.mission.0.record_knockout();
                    // The fall itself is heard: `falls::watch_collapses`
                    // sends the body's impact, as loud as the floor makes it.
                    sfx.write(Sfx::at(SoundId::BlackjackThud, body));
                    t.notify
                        .write(Notify(format!("{} has a lovely nap.", info.name)));
                } else {
                    // From behind, only a braced guard refuses: alerted and
                    // facing where he last saw trouble (`knock_out`).
                    let refusal = if behind {
                        "He was braced for it. Bad timing, good neck."
                    } else {
                        "Never the front. He saw that coming."
                    };
                    t.notify.write(Notify(refusal.to_string()));
                    // A clumsy bonk startles like a splash: the guard turns
                    // to look.
                    startle(&mut brain.0, v3(me));
                }
            } else {
                // The arc offers only guards on their feet, and a cut kills,
                // wounds or is parried (`rr_core::ai`): his fight at the
                // cut's moment and what he saw of the player on his last
                // tick decide which; mail, read from the kit he is drawn in,
                // turns part of a slash.
                let blow = if matches!(stroke, Stroke::Thrust { .. }) {
                    SwordBlow::Thrust
                } else {
                    SwordBlow::Slash
                };
                let moment = CutMoment {
                    start: walk.step_start,
                    grant: walk.step_grant,
                    at,
                    step,
                };
                let outcome = cut(
                    &mut brain.0,
                    blow,
                    info.body.tier,
                    v3(me),
                    sighting.0,
                    moment,
                );
                match outcome {
                    HitOutcome::Parried => {
                        // Steel on steel, heard by the guards around.
                        sfx.write(steel_clang(at_feet, me));
                        let clash = NoiseEvent::new(NoiseKind::Clash, v3(body));
                        t.noises.write(Noise(clash));
                        walk.parry = Some(micros_to_secs(step - at));
                    }
                    HitOutcome::Killed => {
                        sfx.write(Sfx::at(SoundId::BladeHit, body));
                        t.mission.0.record_kill();
                    }
                    _ => {
                        sfx.write(Sfx::at(SoundId::BladeHit, body));
                        t.wounded.write(Wounded(e));
                    }
                }
            }
        }
        Hit::Dummy(e) => {
            let (_, mut dummy, at) = t.dummies.get_mut(e).expect("the arc's dummy");
            let body = at.translation + Vec3::Y * CHEST;
            dummy.wobble = 0.6;
            if weapon == Equip::Sword {
                dummy.cuts += 1;
                t.notify.write(Notify(
                    "Straw everywhere. The dummy forgives you.".to_string(),
                ));
                return;
            }
            sfx.write(Sfx::at(SoundId::BlackjackThud, body));
            // The dummy faces south (+Z) like the target range's archers.
            if is_behind(at.translation, Vec3::Z, me) {
                dummy.down = true;
                t.notify
                    .write(Notify("The dummy has a lovely nap.".to_string()));
            } else {
                t.notify
                    .write(Notify("Never the front. Go round behind it.".to_string()));
            }
        }
    }
}

/// Shows what is in hand on the status line.
pub fn show_equipment(inventory: Res<PlayerInventory>, mut extra: ResMut<crate::hud::StatusExtra>) {
    let text = equipment_text(&inventory.0);
    if extra.0 != text {
        extra.0 = text;
    }
}

/// Hands the light of a burning arrow on the string to the stealth rules,
/// each fixed tick before they compute the player's exposure.
pub fn carry_light(
    inventory: Res<PlayerInventory>,
    hands: Res<Hands>,
    mut carried: ResMut<CarriedLight>,
) {
    carried.0 = carried_light(nocked_shown(&inventory.0, hands.since_release));
}

/// Equipment use.
#[derive(Debug, Default)]
pub struct EquipmentPlugin;

impl Plugin for EquipmentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .init_resource::<LastFrame>()
            .init_resource::<AttackButton>()
            .init_resource::<BlockButton>()
            .init_resource::<SwordGate>()
            .init_resource::<AimRng>()
            .init_resource::<CarriedLight>()
            .add_message::<Noise>()
            .add_systems(
                PreUpdate,
                (stamp_attack, stamp_block).after(crate::player::send_commands),
            )
            .add_systems(
                Update,
                (
                    choose_equipment,
                    use_bow,
                    cap_the_step,
                    show_blow,
                    show_equipment,
                )
                    .chain(),
            )
            .add_systems(FixedUpdate, carry_light.before(StealthUpdate))
            // After the guards' step: a cut is judged on the fight his brain
            // ran through the step (study S4).
            .add_systems(
                FixedUpdate,
                melee
                    .after(crate::guards::GuardUpdate)
                    // A guard's blow that kills the player in this step
                    // ends play before the cut is judged.
                    .after(crate::vitals::apply_damage),
            );
    }
}

#[cfg(test)]
mod tests;
