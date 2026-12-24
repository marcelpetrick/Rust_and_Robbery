// SPDX-License-Identifier: GPL-3.0-or-later
//! Equipment in hand: choosing slots and arrows, the bow's draw and
//! release, blackjack and sword blows, and eating.
//!
//! Holding the attack button draws the bow (`rr_core::bow`); letting go
//! looses an arrow whose speed follows the draw power and whose spread
//! follows the sway, which grows while a full draw is held. The cancel
//! button eases the string back, and it stays slack until attack is let go. The blackjack knocks out a guard (or tips
//! the straw dummy) only from behind.

use crate::arrows::Arrow;
use crate::bridge::v3;
use crate::guards::{Carried, GuardBrain, GuardInfo};
use crate::input::{Action, ActionState};
use crate::interact::{Dummy, Mission, Notify, PlayerInventory, view_forward};
use crate::level::StaticWorld;
use crate::player::{GameCommand, Overlay, Phase, PlayerState, aim_eye};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{CarriedLight, StealthUpdate};
use crate::viewmodel::blow::Blow;
use crate::vitals::PlayerHealth;
use bevy::prelude::*;
use rr_core::ai::{HitOutcome, hit_by_sword, knock_out};
use rr_core::bow::BowState;
use rr_core::inventory::{ArrowKind, Equip, FoodKind, Inventory, InventoryError, ItemKind};
use rr_core::rng::SplitMix64;
use rr_core::stealth::carried_light;

/// Reach of a blackjack or sword blow in metres.
pub const MELEE_REACH: f32 = 1.9;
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
    /// The blow in progress; its contact is when the rules act.
    pub blow: Option<Blow>,
    /// The next sword cut comes from the right (cuts alternate).
    pub next_from_right: bool,
    /// Seconds since the string was last let go (negative: never).
    pub since_release: f32,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            bow: BowState::Idle,
            swing: 0.0,
            held_off: false,
            blow: None,
            next_from_right: true,
            since_release: -1.0,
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
    facing.with_y(0.0).normalize_or_zero().dot(to_attacker) < -0.2
}

/// True when `target` is within reach and in front of the eye.
pub fn in_reach(eye: Vec3, forward: Vec3, target: Vec3) -> bool {
    let d = target - eye;
    d.length() <= MELEE_REACH && d.normalize_or_zero().dot(forward) > 0.6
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
            GameCommand::Cancel => {
                hands.bow.cancel();
                hands.held_off = true;
            }
            _ => {}
        }
    }
}

/// Draws and looses the bow. A draw starts only while an arrow is on the
/// string, so not during the [`RENOCK`] wait after a shot.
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
) {
    // The next arrow comes out of the quiver even with the bow put away.
    if hands.since_release >= 0.0 && !paused.is_paused() {
        hands.since_release += time.delta_secs();
    }
    if inventory.0.selected != Some(Equip::Bow) || paused.is_paused() || !phase.is_playing() {
        hands.bow.cancel();
        // Stamina comes back with any item in hand (in a menu time stands).
        health.0.regen_stamina(time.delta_secs());
        return;
    }
    let has_arrow = inventory.0.arrows[inventory.0.arrow_kind.index()] > 0;
    let (power, fatigue) = (hands.bow.draw_power(), hands.bow.fatigue());
    hands.held_off &= actions.held(Action::Primary);
    // A new draw waits until the next arrow is on the string.
    let holding = actions.held(Action::Primary)
        && arrow_on_string(has_arrow, hands.since_release)
        && !hands.held_off;
    let drain = hands
        .bow
        .update(time.delta_secs(), holding, health.0.stamina);
    if drain > 0.0 {
        health.0.drain_stamina(drain);
    } else if !holding {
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
    let Some(shot) = hands.bow.release() else {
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
        },
        Transform::from_translation(eye + forward * 0.3)
            .with_rotation(crate::arrows::arrow_rotation(vel)),
        crate::viewmodel::ArrowLook,
    ));
    sfx.write(Sfx::ui(SoundId::BowRelease));
}

/// Starts, moves on and lands blackjack and sword blows. A blow starts on
/// the attack press and acts on guards and dummies only at its contact
/// moment, when the weapon is seen to meet them; reach and "from behind"
/// are judged then. Switching weapons, a load or the end of play drops a
/// blow in progress; a paused game holds it.
#[allow(clippy::too_many_arguments)] // A system's parameters are its inputs.
pub fn melee(
    time: Res<Time>,
    mut cmds: MessageReader<GameCommand>,
    actions: Res<ActionState>,
    paused: Res<Overlay>,
    phase: Res<Phase>,
    state: Res<PlayerState>,
    world: Res<StaticWorld>,
    inventory: Res<PlayerInventory>,
    mut hands: ResMut<Hands>,
    targets: MeleeTargets,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = cmds.read().any(|c| *c == GameCommand::Primary);
    if paused.is_paused() {
        return;
    }
    let selected = inventory.0.selected;
    hands.swing = (hands.swing - time.delta_secs()).max(0.0);
    if let Some(mut blow) = hands.blow {
        if !phase.is_playing() || selected != Some(blow.stroke.weapon()) {
            hands.blow = None;
        } else {
            let moments = blow.advance(time.delta_secs(), actions.held(Action::Primary));
            hands.blow = (!blow.done()).then_some(blow);
            if moments.fast && blow.stroke.weapon() == Equip::Sword {
                sfx.write(Sfx::ui(SoundId::SwordSwing));
            }
            if moments.contact {
                let eye = aim_eye(&state, &world.collision);
                land_blow(blow.stroke.weapon(), eye, &state, targets, &mut sfx);
            }
        }
    }
    let Some(weapon @ (Equip::Blackjack | Equip::Sword)) = selected else {
        return;
    };
    if !pressed || hands.swing > 0.0 || hands.blow.is_some() || !phase.is_playing() {
        return;
    }
    hands.swing = SWING_TIME;
    let from_right = hands.next_from_right;
    if weapon == Equip::Sword {
        hands.next_from_right = !from_right;
    }
    hands.blow = Blow::start(weapon, from_right);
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
            &'static mut GuardBrain,
            &'static GuardInfo,
            &'static Transform,
        ),
        Without<Carried>,
    >,
    dummies: Query<'w, 's, (&'static mut Dummy, &'static Transform), Without<GuardBrain>>,
    mission: ResMut<'w, Mission>,
    notify: MessageWriter<'w, Notify>,
}

/// The moment of contact: the first guard in reach takes the blow, else
/// every straw dummy in reach does. The rules are the same as ever.
fn land_blow(
    weapon: Equip,
    eye: Vec3,
    state: &PlayerState,
    mut t: MeleeTargets,
    sfx: &mut MessageWriter<Sfx>,
) {
    let forward = view_forward(state.yaw, state.pitch);
    let me = state.position();
    for (mut brain, info, at) in &mut t.guards {
        let body = at.translation + Vec3::Y * 1.2;
        if !in_reach(eye, forward, body) || brain.0.state.is_incapacitated() {
            continue;
        }
        if weapon == Equip::Blackjack {
            let behind = is_behind(at.translation, crate::bridge::vec3(brain.0.facing), me);
            if behind && knock_out(&mut brain.0) {
                t.mission.0.record_knockout();
                // The fall itself is heard: `falls::watch_collapses` sends
                // the body's impact, as loud as the floor makes it.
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
                // A clumsy bonk startles like a splash: the guard turns to look.
                rr_core::ai::hit_by_arrow(&mut brain.0, ArrowKind::Water, v3(me));
            }
        } else if hit_by_sword(&mut brain.0, v3(me)) == HitOutcome::Killed {
            t.mission.0.record_kill();
        }
        return;
    }
    for (mut dummy, at) in &mut t.dummies {
        let body = at.translation + Vec3::Y * 1.2;
        if dummy.down || !in_reach(eye, forward, body) {
            continue;
        }
        dummy.wobble = 0.6;
        if weapon == Equip::Sword {
            dummy.cuts += 1;
            t.notify.write(Notify(
                "Straw everywhere. The dummy forgives you.".to_string(),
            ));
            continue;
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
            .init_resource::<AimRng>()
            .init_resource::<CarriedLight>()
            .add_systems(
                Update,
                (choose_equipment, use_bow, melee, show_equipment).chain(),
            )
            .add_systems(FixedUpdate, carry_light.before(StealthUpdate));
    }
}

#[cfg(test)]
mod tests;
