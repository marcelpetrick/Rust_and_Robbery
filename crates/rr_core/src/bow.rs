// SPDX-License-Identifier: GPL-3.0-or-later
//! Bow draw, hold fatigue and release.

use serde::{Deserialize, Serialize};

use crate::math::clamp01;

/// Seconds to reach full draw.
pub const DRAW_TIME: f32 = 0.6;
/// Seconds at full draw before the arms start to complain.
pub const FATIGUE_ONSET: f32 = 3.0;
/// Sway of a steady hand.
pub const BASE_SWAY: f32 = 0.02;
/// Extra sway per second held past [`FATIGUE_ONSET`].
pub const SWAY_GROWTH: f32 = 0.12;
/// Largest possible sway.
pub const MAX_SWAY: f32 = 1.0;
/// Releasing below this draw power just drops the arrow.
pub const MIN_RELEASE_POWER: f32 = 0.2;
/// Stamina spent per second while holding past [`FATIGUE_ONSET`].
pub const HOLD_STAMINA_DRAIN: f32 = 0.08;
/// Fatigue builds this many times faster with empty stamina.
pub const EXHAUSTED_FATIGUE_RATE: f32 = 2.0;

/// Where the bow is in its draw cycle.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum BowState {
    /// Not drawn.
    #[default]
    Idle,
    /// Pulling back; `t` seconds into the draw.
    Drawing {
        /// Seconds since the draw began.
        t: f32,
    },
    /// Fully drawn and held for `t` seconds.
    Held {
        /// Seconds at full draw (grows faster when exhausted).
        t: f32,
    },
}

/// An arrow leaving the bow.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Draw power `0.0..=1.0`; scales arrow speed.
    pub power: f32,
    /// Aim sway at release; scales random spread.
    pub sway: f32,
}

impl BowState {
    /// Advances the draw by `dt` seconds while the fire button is `holding`.
    ///
    /// Letting go does nothing here; call [`BowState::release`] for that.
    /// Returns the stamina to spend this step (only when held past fatigue onset).
    pub fn update(&mut self, dt: f32, holding: bool, stamina: f32) -> f32 {
        if !holding {
            return 0.0;
        }
        *self = match *self {
            Self::Idle => advance_draw(dt),
            Self::Drawing { t } => advance_draw(t + dt),
            Self::Held { t } => {
                let rate = if stamina <= 0.0 {
                    EXHAUSTED_FATIGUE_RATE
                } else {
                    1.0
                };
                Self::Held { t: t + dt * rate }
            }
        };
        if self.fatigue() > 0.0 {
            HOLD_STAMINA_DRAIN * dt
        } else {
            0.0
        }
    }

    /// Draw power `0.0..=1.0`.
    pub fn draw_power(&self) -> f32 {
        match *self {
            Self::Idle => 0.0,
            Self::Drawing { t } => clamp01(t / DRAW_TIME),
            Self::Held { .. } => 1.0,
        }
    }

    /// Seconds held past [`FATIGUE_ONSET`].
    pub fn fatigue(&self) -> f32 {
        match *self {
            Self::Held { t } => (t - FATIGUE_ONSET).max(0.0),
            _ => 0.0,
        }
    }

    /// Current aim sway. Steady at first, growing once fatigue sets in.
    pub fn sway(&self) -> f32 {
        (BASE_SWAY + self.fatigue() * SWAY_GROWTH).min(MAX_SWAY)
    }

    /// String tension for the creak sound, `0.0..=1.0` (rises steeply near full draw).
    pub fn tension(&self) -> f32 {
        let p = self.draw_power();
        p * p
    }

    /// True at full draw.
    pub fn is_fully_drawn(&self) -> bool {
        matches!(self, Self::Held { .. })
    }

    /// Lets go. Returns a shot when drawn far enough; the bow is idle afterwards.
    pub fn release(&mut self) -> Option<Shot> {
        let shot = Shot {
            power: self.draw_power(),
            sway: self.sway(),
        };
        *self = Self::Idle;
        (shot.power >= MIN_RELEASE_POWER).then_some(shot)
    }

    /// Eases the string back without shooting.
    pub fn cancel(&mut self) {
        *self = Self::Idle;
    }
}

fn advance_draw(t: f32) -> BowState {
    if t >= DRAW_TIME {
        BowState::Held { t: t - DRAW_TIME }
    } else {
        BowState::Drawing { t }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::tests::close;

    #[test]
    fn idle_bow_has_no_power() {
        let bow = BowState::default();
        assert_eq!(bow, BowState::Idle);
        close(bow.draw_power(), 0.0);
        close(bow.tension(), 0.0);
        close(bow.sway(), BASE_SWAY);
        assert!(!bow.is_fully_drawn());
    }

    #[test]
    fn not_holding_changes_nothing() {
        let mut bow = BowState::Drawing { t: 0.3 };
        close(bow.update(0.1, false, 1.0), 0.0);
        assert_eq!(bow, BowState::Drawing { t: 0.3 });
        let mut idle = BowState::Idle;
        idle.update(1.0, false, 1.0);
        assert_eq!(idle, BowState::Idle);
    }

    #[test]
    fn draw_takes_point_six_seconds() {
        let mut bow = BowState::Idle;
        bow.update(0.3, true, 1.0);
        assert_eq!(bow, BowState::Drawing { t: 0.3 });
        close(bow.draw_power(), 0.5);
        close(bow.tension(), 0.25);
        bow.update(0.2, true, 1.0);
        assert!(!bow.is_fully_drawn());
        bow.update(0.2, true, 1.0);
        assert!(bow.is_fully_drawn());
        close(bow.draw_power(), 1.0);
        close(bow.tension(), 1.0);
    }

    #[test]
    fn a_long_first_step_goes_straight_to_held() {
        let mut bow = BowState::Idle;
        bow.update(1.0, true, 1.0);
        assert_eq!(bow, BowState::Held { t: 1.0 - DRAW_TIME });
        close(1.0 - DRAW_TIME, 0.4);
        // Exactly the draw time counts as fully drawn.
        let mut exact = BowState::Idle;
        exact.update(DRAW_TIME, true, 1.0);
        assert_eq!(exact, BowState::Held { t: 0.0 });
    }

    #[test]
    fn sway_grows_only_after_fatigue_onset() {
        let mut bow = BowState::Held { t: 0.0 };
        close(bow.update(2.9, true, 1.0), 0.0);
        close(bow.sway(), BASE_SWAY);
        close(bow.fatigue(), 0.0);
        let cost = bow.update(1.1, true, 1.0);
        close(cost, HOLD_STAMINA_DRAIN * 1.1);
        close(bow.fatigue(), 1.0);
        close(bow.sway(), BASE_SWAY + SWAY_GROWTH);
    }

    #[test]
    fn exhaustion_doubles_fatigue_rate() {
        let mut rested = BowState::Held { t: 3.0 };
        let mut tired = BowState::Held { t: 3.0 };
        rested.update(1.0, true, 0.5);
        tired.update(1.0, true, 0.0);
        close(rested.fatigue(), 1.0);
        close(tired.fatigue(), 2.0);
    }

    #[test]
    fn sway_is_capped() {
        let bow = BowState::Held { t: 100.0 };
        close(bow.sway(), MAX_SWAY);
    }

    #[test]
    fn release_fires_only_when_drawn_enough() {
        let mut bow = BowState::Drawing { t: 0.11 };
        assert_eq!(bow.release(), None);
        assert_eq!(bow, BowState::Idle);

        let mut bow = BowState::Drawing { t: 0.15 };
        let shot = bow.release().unwrap();
        close(shot.power, 0.25);
        close(shot.sway, BASE_SWAY);

        let mut bow = BowState::Held { t: 4.0 };
        let shot = bow.release().unwrap();
        close(shot.power, 1.0);
        close(shot.sway, BASE_SWAY + SWAY_GROWTH);
        assert_eq!(bow, BowState::Idle);

        assert_eq!(BowState::Idle.release(), None);
    }

    #[test]
    fn cancel_returns_to_idle() {
        let mut bow = BowState::Held { t: 1.0 };
        bow.cancel();
        assert_eq!(bow, BowState::Idle);
    }
}
