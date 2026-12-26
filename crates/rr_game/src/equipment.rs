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

use crate::arrows::Arrow;
use crate::bridge::v3;
use crate::flinch::Wounded;
use crate::guards::{Carried, GuardBrain, GuardInfo, LastSight, PlayerFooting, eye_of};
use crate::input::{Action, ActionState};
use crate::interact::{Door, Dummy, Mission, Notify, PlayerInventory, view_forward};
use crate::level::StaticWorld;
use crate::player::motor::Body;
use crate::player::{DRAWN_BOW_SPEED, GameCommand, Overlay, Phase, PlayerState, SpeedCap, aim_eye};
use crate::sfx::{Sfx, SoundId};
use crate::stealth::{CarriedLight, StealthUpdate};
use crate::viewmodel::blow::{Blow, SLASH_WIND_UP, Shown, Stroke};
use crate::viewmodel::step::BlowLine;
use crate::vitals::PlayerHealth;
use bevy::prelude::*;
use rr_core::ai::{BEHIND_DOT, HitOutcome, SwordBlow, hit_by_sword, knock_out, startle};
use rr_core::arc::{Attacker, Kind, State, Strike, Target, WOUND_UP, first_hit};
use rr_core::bow::BowState;
use rr_core::inventory::{ArrowKind, Equip, FoodKind, Inventory, InventoryError, ItemKind};
use rr_core::math::V3;
use rr_core::rng::SplitMix64;
use rr_core::stealth::carried_light;
use std::collections::HashMap;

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
            GameCommand::Cancel => {
                hands.bow.cancel();
                hands.held_off = true;
            }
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
/// he stands if the button is still held.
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
        && !hands.held_off
        && may_draw(hands.bow, &state.body);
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

/// Starts, moves on and lands blackjack and sword blows. A blow starts on
/// the attack press once [`SWING_TIME`] has passed since the last one
/// began, even while that one still comes back; each frame of it asks the
/// arc rule whether the weapon met a guard or a dummy, until it lands
/// once. "From behind" is judged when it lands. The drawn blow follows,
/// and stands still for a moment from the frame the blow lands on a body.
/// Switching weapons, a load or the end of play drops a blow in progress
/// and its drawing; a paused game holds both.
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
    mut last: ResMut<LastFrame>,
    mut targets: MeleeTargets,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = cmds.read().any(|c| *c == GameCommand::Primary);
    if paused.is_paused() {
        return;
    }
    let selected = inventory.0.selected;
    let eye = aim_eye(&state, &world.collision);
    let dt = time.delta_secs();
    hands.swing = (hands.swing - dt).max(0.0);
    let kept = |b: &Blow| phase.is_playing() && selected == Some(b.stroke.weapon());
    if hands.shown.blow.is_some_and(|b| !kept(&b)) {
        hands.shown = Shown::default();
    }
    if let Some(mut blow) = hands.blow {
        if kept(&blow) {
            let start = blow;
            let moments = blow.advance(dt, actions.held(Action::Primary));
            hands.blow = (!blow.done()).then_some(blow);
            let rules = hands.blow;
            hands.shown.follow(rules.as_ref(), dt);
            if moments.fast && blow.stroke.weapon() == Equip::Sword {
                sfx.write(Sfx::ui(SoundId::SwordSwing));
            }
            let (before, after) = phases(&start, &blow);
            let attacker = Attacker {
                eye_before: v3(last.eye.unwrap_or(eye)),
                eye: v3(eye),
                feet: targets.footing.contact.y,
                facing: v3(view_forward(state.yaw, state.pitch)),
                turn: state.turn,
            };
            let hit = (hands.struck.is_none())
                .then(|| {
                    let line = targets.line(&world);
                    targets.meet(
                        strike(blow.stroke),
                        (before, after),
                        &attacker,
                        &last.feet,
                        &line,
                    )
                })
                .flatten();
            if let Some(hit) = hit {
                hands.struck = Some(match hit {
                    Hit::Guard(e) | Hit::Dummy(e) => e,
                });
                hands.shown.land();
                land_blow(blow.stroke, hit, &state, &mut targets, &mut sfx);
            }
        } else {
            hands.blow = None;
        }
    } else {
        hands.shown.follow(None, dt);
    }
    last.eye = Some(eye);
    last.feet = targets.feet();
    let Some(weapon @ (Equip::Blackjack | Equip::Sword)) = selected else {
        return;
    };
    // The gate alone decides: by then the last blow only comes back
    // (`viewmodel::blow`), and the new one starts from where it is drawn.
    if !pressed || hands.swing > 0.0 || !phase.is_playing() {
        return;
    }
    hands.swing = SWING_TIME;
    let from_right = hands.next_from_right;
    if weapon == Equip::Sword {
        hands.next_from_right = !from_right;
    }
    hands.blow = Blow::start(weapon, from_right);
    let started = hands.blow;
    hands.shown.start(started);
    hands.struck = None;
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
        ),
        Without<Carried>,
    >,
    dummies: Query<'w, 's, (Entity, &'static mut Dummy, &'static Transform), Without<GuardBrain>>,
    footing: Res<'w, PlayerFooting>,
    doors: Query<'w, 's, &'static Door>,
    mission: ResMut<'w, Mission>,
    notify: MessageWriter<'w, Notify>,
    wounded: MessageWriter<'w, Wounded>,
}

impl MeleeTargets<'_, '_> {
    /// Where every guard and dummy stands now.
    fn feet(&self) -> HashMap<Entity, Vec3> {
        self.guards
            .iter()
            .map(|(e, _, _, at, _)| (e, at.translation))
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
    /// frame, with each body starting from where `last` saw it, along
    /// `line`. Carried guards are not asked at all; animals never.
    fn meet(
        &self,
        strike: Strike,
        (before, after): (f32, f32),
        attacker: &Attacker,
        last: &HashMap<Entity, Vec3>,
        line: &BlowLine,
    ) -> Option<Hit> {
        let target = |e: Entity, feet: Vec3, eye: f32, kind: Kind, down: bool| Target {
            feet_before: v3(last.get(&e).copied().unwrap_or(feet)),
            feet: v3(feet),
            eye,
            chest: CHEST,
            kind,
            state: if down { State::Down } else { State::Up },
        };
        let (hits, bodies): (Vec<Hit>, Vec<Target>) = self
            .guards
            .iter()
            .map(|(e, brain, info, at, _)| {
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
        first_hit(strike, before, after, attacker, &bodies, &free).map(|i| hits[i])
    }
}

/// The `stroke` lands on `hit`; the rules are those of `rr_core::ai`.
fn land_blow(
    stroke: Stroke,
    hit: Hit,
    state: &PlayerState,
    t: &mut MeleeTargets,
    sfx: &mut MessageWriter<Sfx>,
) {
    let me = state.position();
    let weapon = stroke.weapon();
    match hit {
        Hit::Guard(e) => {
            // The arc found him in this query, in this system: he is there.
            let (_, mut brain, info, at, sighting) = t.guards.get_mut(e).expect("the arc's guard");
            let body = at.translation + Vec3::Y * CHEST;
            if weapon == Equip::Blackjack {
                let behind = is_behind(at.translation, crate::bridge::vec3(brain.0.facing), me);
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
                sfx.write(Sfx::at(SoundId::BladeHit, body));
                // The arc offers only guards on their feet, and a cut kills
                // or wounds each of them (`rr_core::ai`): what he saw of the
                // player on his last tick decides which; mail, read from the
                // kit he is drawn in, turns part of a slash.
                let blow = if matches!(stroke, Stroke::Thrust { .. }) {
                    SwordBlow::Thrust
                } else {
                    SwordBlow::Slash
                };
                let outcome = hit_by_sword(&mut brain.0, blow, info.body.tier, v3(me), sighting.0);
                if outcome == HitOutcome::Killed {
                    t.mission.0.record_kill();
                } else {
                    t.wounded.write(Wounded(e));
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
            .init_resource::<AimRng>()
            .init_resource::<CarriedLight>()
            .add_systems(
                Update,
                (
                    choose_equipment,
                    use_bow,
                    cap_the_step,
                    melee,
                    show_equipment,
                )
                    .chain(),
            )
            .add_systems(FixedUpdate, carry_light.before(StealthUpdate));
    }
}

#[cfg(test)]
mod tests;
