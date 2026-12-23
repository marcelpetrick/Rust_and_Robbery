// SPDX-License-Identifier: GPL-3.0-or-later
//! Health, injuries, stamina and fall damage.
//!
//! Health is a small pool plus a sticky injury level. Food helps a little;
//! it never erases a severe wound.

use serde::{Deserialize, Serialize};

use crate::inventory::FoodKind;

/// Below this fraction of max health the player is at least bruised.
pub const BRUISED_BELOW: f32 = 0.8;
/// Below this fraction of max health the player is at least wounded.
pub const WOUNDED_BELOW: f32 = 0.55;
/// Below this fraction of max health the player is severely wounded.
pub const SEVERE_BELOW: f32 = 0.3;
/// Impacts at or below this speed (m/s) cause no damage.
pub const FALL_SAFE_SPEED: f32 = 7.0;
/// Damage per m/s of impact speed above [`FALL_SAFE_SPEED`].
pub const FALL_DAMAGE_PER_MPS: f32 = 12.0;
/// Stamina regained per second when healthy.
pub const STAMINA_REGEN_PER_SEC: f32 = 0.25;
/// Default maximum health.
pub const DEFAULT_MAX_HP: f32 = 100.0;

/// How badly hurt the player is. Ordered from best to worst.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum InjuryLevel {
    /// Fine.
    #[default]
    Healthy,
    /// A few bumps.
    Bruised,
    /// Slower, shakier.
    Wounded,
    /// One more mistake ends the attempt.
    SeverelyWounded,
}

impl InjuryLevel {
    /// Injury level for a health fraction `hp / max`.
    pub fn from_fraction(fraction: f32) -> Self {
        if fraction < SEVERE_BELOW {
            Self::SeverelyWounded
        } else if fraction < WOUNDED_BELOW {
            Self::Wounded
        } else if fraction < BRUISED_BELOW {
            Self::Bruised
        } else {
            Self::Healthy
        }
    }

    /// Movement speed multiplier.
    pub fn speed_multiplier(self) -> f32 {
        match self {
            Self::Healthy => 1.0,
            Self::Bruised => 0.95,
            Self::Wounded => 0.8,
            Self::SeverelyWounded => 0.6,
        }
    }

    /// Bow sway multiplier.
    pub fn aim_sway_multiplier(self) -> f32 {
        match self {
            Self::Healthy => 1.0,
            Self::Bruised => 1.1,
            Self::Wounded => 1.4,
            Self::SeverelyWounded => 1.9,
        }
    }

    /// Highest stamina reachable with this injury.
    pub fn stamina_cap(self) -> f32 {
        match self {
            Self::Healthy => 1.0,
            Self::Bruised => 0.9,
            Self::Wounded => 0.7,
            Self::SeverelyWounded => 0.45,
        }
    }
}

/// What hurt the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageCause {
    /// Falling.
    Fall,
    /// A sword or other blade.
    Blade,
    /// An arrow or bolt.
    Arrow,
    /// A club or fist.
    Blunt,
    /// Fire.
    Fire,
    /// Anything else in the environment.
    Environment,
}

impl DamageCause {
    /// Line shown when this cause ends the attempt.
    pub fn death_message(self) -> &'static str {
        match self {
            Self::Fall => "Gravity remains undefeated.",
            Self::Blade => "The guard's sword was, in the end, more persuasive.",
            Self::Arrow => "Someone else practised their archery too.",
            Self::Blunt => "Knocked flat. The floor wins this round.",
            Self::Fire => "Too warm. Much too warm.",
            Self::Environment => "The house itself has objected to your visit.",
        }
    }
}

/// Player health, injury and stamina.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Health {
    /// Current hit points, `0..=max`.
    pub hp: f32,
    /// Maximum hit points.
    pub max: f32,
    /// Current injury. Worsens with damage; food cannot lift a severe wound.
    pub injury: InjuryLevel,
    /// Stamina, `0.0..=injury.stamina_cap()`.
    pub stamina: f32,
    /// Cause of the most recent damage.
    pub last_cause: Option<DamageCause>,
}

impl Default for Health {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_HP)
    }
}

impl Health {
    /// Full health, healthy, full stamina.
    pub fn new(max: f32) -> Self {
        Self {
            hp: max,
            max,
            injury: InjuryLevel::Healthy,
            stamina: 1.0,
            last_cause: None,
        }
    }

    /// `hp / max`.
    pub fn fraction(&self) -> f32 {
        self.hp / self.max
    }

    /// Applies damage and returns the resulting injury level.
    /// Negative amounts are ignored.
    pub fn damage(&mut self, amount: f32, cause: DamageCause) -> InjuryLevel {
        self.hp = (self.hp - amount.max(0.0)).max(0.0);
        self.injury = self.injury.max(InjuryLevel::from_fraction(self.fraction()));
        self.stamina = self.stamina.min(self.injury.stamina_cap());
        self.last_cause = Some(cause);
        self.injury
    }

    /// Eats one portion and returns the hit points restored.
    ///
    /// Heals at most the food's [`FoodKind::heal_amount`], never above max,
    /// never revives the dead, and never lifts [`InjuryLevel::SeverelyWounded`].
    pub fn eat(&mut self, food: FoodKind) -> f32 {
        if self.is_dead() {
            return 0.0;
        }
        self.heal(food.heal_amount())
    }

    /// Restores up to `amount` hit points, never above max, and returns the
    /// hit points restored. Lifts the injury, except a severe wound.
    fn heal(&mut self, amount: f32) -> f32 {
        let healed = amount.min(self.max - self.hp).max(0.0);
        self.hp += healed;
        if self.injury != InjuryLevel::SeverelyWounded {
            self.injury = InjuryLevel::from_fraction(self.fraction());
        }
        healed
    }

    /// Puts every number of a damaged save file back into its limits. Good
    /// values stay as they are; a maximum of zero or less becomes
    /// [`DEFAULT_MAX_HP`].
    pub(crate) fn repair(&mut self) {
        if self.max <= 0.0 {
            self.max = DEFAULT_MAX_HP;
        }
        self.hp = self.hp.clamp(0.0, self.max);
        self.stamina = self.stamina.clamp(0.0, self.injury.stamina_cap());
    }

    /// True when hit points reached zero.
    pub fn is_dead(&self) -> bool {
        self.hp <= 0.0
    }

    /// Movement speed multiplier for the current injury.
    pub fn speed_multiplier(&self) -> f32 {
        self.injury.speed_multiplier()
    }

    /// Aim sway multiplier for the current injury.
    pub fn aim_sway_multiplier(&self) -> f32 {
        self.injury.aim_sway_multiplier()
    }

    /// Spends stamina. Returns false (and empties stamina) when there was not enough.
    pub fn drain_stamina(&mut self, amount: f32) -> bool {
        if self.stamina >= amount {
            self.stamina -= amount;
            true
        } else {
            self.stamina = 0.0;
            false
        }
    }

    /// Regains stamina over `dt` seconds, up to the injury's cap.
    pub fn regen_stamina(&mut self, dt: f32) {
        let cap = self.injury.stamina_cap();
        self.stamina = (self.stamina + STAMINA_REGEN_PER_SEC * cap * dt).min(cap);
    }

    /// Resets to full health for the start of a new mission.
    pub fn restore_for_new_mission(&mut self) {
        *self = Self::new(self.max);
    }
}

/// Seconds of continuous idleness that restore [`IDLE_REGEN_HP`] (WISH-023).
pub const IDLE_REGEN_SECS: f32 = 2.0;
/// Hit points restored per full [`IDLE_REGEN_SECS`] of idleness (WISH-023).
pub const IDLE_REGEN_HP: f32 = 1.0;

/// Rounding slack when summing many small time steps, in seconds.
const IDLE_REGEN_SLACK: f32 = 1.0e-4;

/// Slow recovery while the player stands still (WISH-023).
///
/// Counts continuous idle seconds. Every full [`IDLE_REGEN_SECS`] restores
/// [`IDLE_REGEN_HP`], up to max health. Moving, taking damage or being dead
/// resets the count; unfinished progress is lost. The count is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IdleRegen {
    /// Idle seconds towards the next hit point.
    pub idle_secs: f32,
}

impl IdleRegen {
    /// Advances by `dt` seconds and returns the hit points restored.
    pub fn tick(&mut self, health: &mut Health, dt: f32, idle: bool, hurt: bool) -> f32 {
        if !idle || hurt || health.is_dead() {
            self.idle_secs = 0.0;
            return 0.0;
        }
        self.idle_secs += dt.max(0.0);
        // A little slack, so 120 steps of 1/60 s count as two full seconds.
        let whole = ((self.idle_secs + IDLE_REGEN_SLACK) / IDLE_REGEN_SECS).floor();
        self.idle_secs = (self.idle_secs - whole * IDLE_REGEN_SECS).max(0.0);
        health.heal(whole * IDLE_REGEN_HP)
    }
}

/// Damage from landing at `impact_speed` m/s. Zero at or below [`FALL_SAFE_SPEED`].
pub fn fall_damage(impact_speed: f32) -> f32 {
    (impact_speed - FALL_SAFE_SPEED).max(0.0) * FALL_DAMAGE_PER_MPS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::tests::close;

    #[test]
    fn injury_thresholds_on_both_sides() {
        assert_eq!(InjuryLevel::from_fraction(1.0), InjuryLevel::Healthy);
        assert_eq!(InjuryLevel::from_fraction(0.8), InjuryLevel::Healthy);
        assert_eq!(InjuryLevel::from_fraction(0.79), InjuryLevel::Bruised);
        assert_eq!(InjuryLevel::from_fraction(0.55), InjuryLevel::Bruised);
        assert_eq!(InjuryLevel::from_fraction(0.54), InjuryLevel::Wounded);
        assert_eq!(InjuryLevel::from_fraction(0.3), InjuryLevel::Wounded);
        assert_eq!(
            InjuryLevel::from_fraction(0.29),
            InjuryLevel::SeverelyWounded
        );
        assert_eq!(
            InjuryLevel::from_fraction(0.0),
            InjuryLevel::SeverelyWounded
        );
    }

    #[test]
    fn injury_effects() {
        let levels = [
            InjuryLevel::Healthy,
            InjuryLevel::Bruised,
            InjuryLevel::Wounded,
            InjuryLevel::SeverelyWounded,
        ];
        let speed: Vec<f32> = levels.iter().map(|l| l.speed_multiplier()).collect();
        let sway: Vec<f32> = levels.iter().map(|l| l.aim_sway_multiplier()).collect();
        let cap: Vec<f32> = levels.iter().map(|l| l.stamina_cap()).collect();
        assert_eq!(speed, vec![1.0, 0.95, 0.8, 0.6]);
        assert_eq!(sway, vec![1.0, 1.1, 1.4, 1.9]);
        assert_eq!(cap, vec![1.0, 0.9, 0.7, 0.45]);
        assert!(InjuryLevel::Healthy < InjuryLevel::SeverelyWounded);
    }

    #[test]
    fn new_health_is_full() {
        let h = Health::default();
        close(h.hp, 100.0);
        close(h.max, 100.0);
        close(h.stamina, 1.0);
        assert_eq!(h.injury, InjuryLevel::Healthy);
        assert_eq!(h.last_cause, None);
        assert!(!h.is_dead());
        close(h.fraction(), 1.0);
    }

    #[test]
    fn damage_worsens_injury_and_records_cause() {
        let mut h = Health::default();
        assert_eq!(h.damage(25.0, DamageCause::Blunt), InjuryLevel::Bruised);
        close(h.hp, 75.0);
        assert_eq!(h.last_cause, Some(DamageCause::Blunt));
        assert_eq!(h.damage(25.0, DamageCause::Blade), InjuryLevel::Wounded);
        assert_eq!(
            h.damage(30.0, DamageCause::Arrow),
            InjuryLevel::SeverelyWounded
        );
        close(h.hp, 20.0);
        close(h.speed_multiplier(), 0.6);
        close(h.aim_sway_multiplier(), 1.9);
    }

    #[test]
    fn two_sword_hits_kill() {
        let mut h = Health::default();
        h.damage(55.0, DamageCause::Blade);
        assert!(!h.is_dead());
        h.damage(55.0, DamageCause::Blade);
        assert!(h.is_dead());
        close(h.hp, 0.0);
    }

    #[test]
    fn negative_damage_is_ignored() {
        let mut h = Health::default();
        h.damage(-50.0, DamageCause::Environment);
        close(h.hp, 100.0);
        assert_eq!(h.injury, InjuryLevel::Healthy);
    }

    #[test]
    fn damage_caps_stamina_to_injury() {
        let mut h = Health::default();
        h.damage(50.0, DamageCause::Fall);
        close(h.stamina, 0.7);
    }

    #[test]
    fn food_heals_partially() {
        let mut h = Health::default();
        h.damage(40.0, DamageCause::Blunt);
        assert_eq!(h.injury, InjuryLevel::Bruised);
        close(h.eat(FoodKind::Bread), 10.0);
        close(h.hp, 70.0);
        close(h.eat(FoodKind::RoastChicken), 18.0);
        close(h.hp, 88.0);
        assert_eq!(h.injury, InjuryLevel::Healthy);
        // Never above max.
        close(h.eat(FoodKind::RoastChicken), 12.0);
        close(h.hp, 100.0);
        close(h.eat(FoodKind::Apple), 0.0);
    }

    #[test]
    fn food_never_lifts_severe_wounds() {
        let mut h = Health::default();
        h.damage(80.0, DamageCause::Blade);
        assert_eq!(h.injury, InjuryLevel::SeverelyWounded);
        for _ in 0..5 {
            h.eat(FoodKind::RoastChicken);
        }
        close(h.hp, 100.0);
        assert_eq!(h.injury, InjuryLevel::SeverelyWounded);
    }

    #[test]
    fn food_cannot_revive() {
        let mut h = Health::default();
        h.damage(500.0, DamageCause::Fall);
        assert!(h.is_dead());
        close(h.eat(FoodKind::Cheese), 0.0);
        close(h.hp, 0.0);
    }

    #[test]
    fn stamina_drain_and_regen() {
        let mut h = Health::default();
        assert!(h.drain_stamina(0.4));
        close(h.stamina, 0.6);
        assert!(h.drain_stamina(0.6));
        close(h.stamina, 0.0);
        assert!(!h.drain_stamina(0.1));
        close(h.stamina, 0.0);
        h.regen_stamina(2.0);
        close(h.stamina, 0.5);
        h.regen_stamina(100.0);
        close(h.stamina, 1.0);
    }

    #[test]
    fn insufficient_stamina_empties_it() {
        let mut h = Health {
            stamina: 0.3,
            ..Health::default()
        };
        assert!(!h.drain_stamina(0.5));
        close(h.stamina, 0.0);
    }

    #[test]
    fn wounded_regen_is_slower_and_capped() {
        let mut h = Health::default();
        h.damage(50.0, DamageCause::Blade);
        h.stamina = 0.0;
        h.regen_stamina(1.0);
        close(h.stamina, 0.175);
        h.regen_stamina(100.0);
        close(h.stamina, 0.7);
    }

    #[test]
    fn fall_damage_threshold() {
        close(fall_damage(0.0), 0.0);
        close(fall_damage(6.9), 0.0);
        close(fall_damage(7.0), 0.0);
        close(fall_damage(7.5), 6.0);
        close(fall_damage(10.0), 36.0);
        assert!(fall_damage(16.0) >= 100.0);
    }

    #[test]
    fn new_mission_restores_everything() {
        let mut h = Health::new(120.0);
        h.damage(100.0, DamageCause::Fall);
        h.restore_for_new_mission();
        assert_eq!(h, Health::new(120.0));
    }

    #[test]
    fn death_messages_are_distinct() {
        let causes = [
            DamageCause::Fall,
            DamageCause::Blade,
            DamageCause::Arrow,
            DamageCause::Blunt,
            DamageCause::Fire,
            DamageCause::Environment,
        ];
        let mut msgs: Vec<&str> = causes.iter().map(|c| c.death_message()).collect();
        assert!(msgs.iter().all(|m| m.ends_with('.')));
        msgs.sort_unstable();
        msgs.dedup();
        assert_eq!(msgs.len(), causes.len());
        assert_eq!(
            DamageCause::Fall.death_message(),
            "Gravity remains undefeated."
        );
    }

    fn hurt() -> Health {
        let mut h = Health::default();
        h.damage(50.0, DamageCause::Blunt);
        h
    }

    /// Ticks `steps` idle steps of `dt` and returns the total healed.
    fn idle_for(r: &mut IdleRegen, h: &mut Health, steps: usize, dt: f32) -> f32 {
        (0..steps).map(|_| r.tick(h, dt, true, false)).sum()
    }

    #[test]
    fn idle_regen_gives_one_point_per_two_seconds() {
        let mut h = hurt();
        let mut r = IdleRegen::default();
        close(r.tick(&mut h, 1.99, true, false), 0.0);
        close(h.hp, 50.0);
        close(r.tick(&mut h, 0.01, true, false), 1.0);
        close(h.hp, 51.0);
        let mut r = IdleRegen::default();
        close(r.tick(&mut h, 2.0, true, false), 1.0);
        close(h.hp, 52.0);
        // Ten seconds at 60 steps a second: exactly five points.
        let mut h = hurt();
        let mut r = IdleRegen::default();
        close(idle_for(&mut r, &mut h, 600, 1.0 / 60.0), 5.0);
        close(h.hp, 55.0);
        // 119 steps (1.983 s) are not enough; the 120th is.
        let mut h = hurt();
        let mut r = IdleRegen::default();
        close(idle_for(&mut r, &mut h, 119, 1.0 / 60.0), 0.0);
        close(idle_for(&mut r, &mut h, 1, 1.0 / 60.0), 1.0);
        // One long step catches up on every whole interval.
        let mut r = IdleRegen::default();
        close(r.tick(&mut h, 10.5, true, false), 5.0);
        close(r.idle_secs, 0.5);
    }

    #[test]
    fn idle_regen_stops_at_max_health() {
        let mut h = Health::default();
        h.damage(1.5, DamageCause::Fall);
        let mut r = IdleRegen::default();
        close(r.tick(&mut h, 2.0, true, false), 1.0);
        close(r.tick(&mut h, 2.0, true, false), 0.5);
        close(h.hp, 100.0);
        close(r.tick(&mut h, 20.0, true, false), 0.0);
        close(h.hp, 100.0);
    }

    #[test]
    fn idle_never_lowers_hp_above_max() {
        // Only a damaged file can hold more than the maximum.
        let mut h = Health {
            hp: 150.0,
            ..Health::default()
        };
        close(IdleRegen::default().tick(&mut h, 0.1, true, false), 0.0);
        close(h.hp, 150.0);
        close(h.eat(FoodKind::Cheese), 0.0);
        close(h.hp, 150.0);
    }

    #[test]
    fn moving_or_damage_resets_the_idle_count() {
        let mut h = hurt();
        let mut r = IdleRegen::default();
        close(r.tick(&mut h, 1.5, true, false), 0.0);
        close(r.tick(&mut h, 0.1, false, false), 0.0);
        close(r.idle_secs, 0.0);
        close(r.tick(&mut h, 1.5, true, false), 0.0);
        close(h.hp, 50.0);
        close(r.tick(&mut h, 1.0, true, true), 0.0);
        close(r.idle_secs, 0.0);
        close(r.tick(&mut h, 1.5, true, false), 0.0);
        close(h.hp, 50.0);
        close(r.tick(&mut h, 0.5, true, false), 1.0);
    }

    #[test]
    fn idle_regen_never_revives_or_runs_backwards() {
        let mut h = Health::default();
        h.damage(500.0, DamageCause::Fall);
        let mut r = IdleRegen { idle_secs: 1.9 };
        close(r.tick(&mut h, 10.0, true, false), 0.0);
        close(h.hp, 0.0);
        close(r.idle_secs, 0.0);
        let mut h = hurt();
        let mut r = IdleRegen { idle_secs: 1.0 };
        close(r.tick(&mut h, -5.0, true, false), 0.0);
        close(r.idle_secs, 1.0);
    }

    #[test]
    fn idle_regen_lifts_injury_like_food_but_not_a_severe_wound() {
        let mut h = Health::default();
        h.damage(21.0, DamageCause::Blunt);
        assert_eq!(h.injury, InjuryLevel::Bruised);
        let mut r = IdleRegen::default();
        r.tick(&mut h, 2.0, true, false);
        close(h.hp, 80.0);
        assert_eq!(h.injury, InjuryLevel::Healthy);
        let mut h = Health::default();
        h.damage(80.0, DamageCause::Blade);
        r.tick(&mut h, 200.0, true, false);
        close(h.hp, 100.0);
        assert_eq!(h.injury, InjuryLevel::SeverelyWounded);
    }
}
