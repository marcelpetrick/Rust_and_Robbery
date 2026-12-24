// SPDX-License-Identifier: GPL-3.0-or-later
//! Timing of a melee blow: wind-up, the fast part, recovery, and the one
//! moment the weapon meets its target.
//!
//! A sword blow starts as a slash: a short wind-up to one side, a fast arc
//! across the body and a slower recovery. Slashes alternate sides. While
//! the attack stays held the sword waits wound up; let go, it cuts. Held
//! for [`THRUST_HOLD`] in all, the slash turns into a thrust: the hand
//! pulls back and lunges straight ahead. So an ordinary click cuts on time. The blackjack
//! has one blow, a cosh from above: raise, a short sharp strike, a small
//! bounce and back.
//!
//! [`Stroke::contact`] is the moment the damage rules act on and the
//! moment the pose functions in [`super::swing`] reach their peak, so what
//! the player sees and what the guard feels happen together.

use rr_core::inventory::Equip;

/// Seconds of the slash wind-up (shared with the thrust).
pub const SLASH_WIND_UP: f32 = 0.12;
/// Seconds the attack must stay held for a thrust instead of a cut. A
/// hold that is let go sooner keeps the sword wound up until the release
/// and then cuts.
pub const THRUST_HOLD: f32 = 0.3;
// A thrust starts from the top of the wind-up, so the hold must reach it.
const _: () = assert!(SLASH_WIND_UP < THRUST_HOLD);
/// Seconds of the fast arc of a slash, wrist roll included.
pub const SLASH_ARC: f32 = 0.15;
/// Share of the arc at which the blade meets the target.
pub const SLASH_CONTACT: f32 = 0.5;
/// Seconds of the slash follow-through and recovery.
pub const SLASH_RECOVER: f32 = 0.25;
/// Seconds the hand pulls back before a thrust.
pub const THRUST_PULL: f32 = 0.09;
/// Seconds of the lunge; the point is furthest out at its end.
pub const THRUST_LUNGE: f32 = 0.12;
/// Seconds back to rest after a thrust.
pub const THRUST_RECOVER: f32 = 0.26;
/// Seconds to raise the blackjack.
pub const COSH_RAISE: f32 = 0.16;
/// Seconds of the downward strike; it lands at the end.
pub const COSH_STRIKE: f32 = 0.07;
/// Seconds of the small bounce off the head.
pub const COSH_BOUNCE: f32 = 0.08;
/// Seconds back to rest after the bounce.
pub const COSH_RECOVER: f32 = 0.2;

/// The kind of blow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// A sword cut across the body; `from_right` cuts right to left.
    Slash {
        /// The cut starts on the right.
        from_right: bool,
    },
    /// A sword thrust; it began as a slash wound up on this side.
    Thrust {
        /// The wind-up went to the right.
        from_right: bool,
    },
    /// A blackjack blow from above.
    Cosh,
}

impl Stroke {
    /// The weapon that makes this blow.
    pub fn weapon(self) -> Equip {
        match self {
            Self::Slash { .. } | Self::Thrust { .. } => Equip::Sword,
            Self::Cosh => Equip::Blackjack,
        }
    }

    /// The thrust this slash turns into when held; other blows stay.
    #[must_use]
    pub fn thrust(self) -> Self {
        match self {
            Self::Slash { from_right } => Self::Thrust { from_right },
            other => other,
        }
    }

    /// Seconds from the start of the blow until the fast part begins.
    pub fn fast_start(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_WIND_UP,
            Self::Thrust { .. } => SLASH_WIND_UP + THRUST_PULL,
            Self::Cosh => COSH_RAISE,
        }
    }

    /// Seconds of the fast part.
    pub fn fast_length(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_ARC,
            Self::Thrust { .. } => THRUST_LUNGE,
            Self::Cosh => COSH_STRIKE,
        }
    }

    /// Seconds from the start of the blow to the moment of contact.
    pub fn contact(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_WIND_UP + SLASH_ARC * SLASH_CONTACT,
            Self::Thrust { .. } | Self::Cosh => self.fast_start() + self.fast_length(),
        }
    }

    /// Seconds of the whole blow, back at rest.
    pub fn length(self) -> f32 {
        match self {
            Self::Slash { .. } => SLASH_WIND_UP + SLASH_ARC + SLASH_RECOVER,
            Self::Thrust { .. } => SLASH_WIND_UP + THRUST_PULL + THRUST_LUNGE + THRUST_RECOVER,
            Self::Cosh => COSH_RAISE + COSH_STRIKE + COSH_BOUNCE + COSH_RECOVER,
        }
    }
}

/// What happened during one step of a blow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moments {
    /// The fast part began (the swish).
    pub fast: bool,
    /// The weapon reached its target point: the rules act now.
    pub contact: bool,
}

/// A blow in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blow {
    /// What kind of blow.
    pub stroke: Stroke,
    /// Seconds since it began, not counting the wait at the top.
    pub t: f32,
    /// Seconds the attack has stayed held since a sword blow began;
    /// `None` once it was let go, or for a blow that cannot turn into a
    /// thrust.
    pub hold: Option<f32>,
}

impl Blow {
    /// A new blow with `weapon`: a slash from the given side for the sword,
    /// a cosh for the blackjack, nothing for the bow.
    pub fn start(weapon: Equip, from_right: bool) -> Option<Self> {
        let stroke = match weapon {
            Equip::Sword => Stroke::Slash { from_right },
            Equip::Blackjack => Stroke::Cosh,
            Equip::Bow => return None,
        };
        let hold = matches!(stroke, Stroke::Slash { .. }).then_some(0.0);
        Some(Self {
            stroke,
            t: 0.0,
            hold,
        })
    }

    /// A blow held at `t` seconds, for pinned screenshots.
    pub fn at(stroke: Stroke, t: f32) -> Self {
        Self {
            stroke,
            t,
            hold: None,
        }
    }

    /// Moves the blow on by `dt` seconds. `held` is whether the attack is
    /// still held. A slash whose attack stays held waits wound up at the
    /// end of its wind-up; let go, it cuts; held for [`THRUST_HOLD`] in
    /// all, it becomes a thrust.
    pub fn advance(&mut self, dt: f32, held: bool) -> Moments {
        let dt = dt.max(0.0);
        // Waiting at the top, the cut has not begun: its start still lies
        // ahead.
        let before = if self.hold.is_some() && self.t >= SLASH_WIND_UP {
            SLASH_WIND_UP.next_down()
        } else {
            self.t
        };
        let mut after = self.t + dt;
        if let Some(hold) = self.hold.map(|h| h + dt) {
            if !held {
                self.hold = None;
            } else if hold >= THRUST_HOLD {
                self.stroke = self.stroke.thrust();
                self.hold = None;
                after = SLASH_WIND_UP + (hold - THRUST_HOLD);
            } else {
                self.hold = Some(hold);
                if after >= SLASH_WIND_UP {
                    self.t = SLASH_WIND_UP;
                    return Moments::default();
                }
            }
        }
        self.t = after;
        Moments {
            fast: crossed(before, after, self.stroke.fast_start()),
            contact: crossed(before, after, self.stroke.contact()),
        }
    }

    /// True once the weapon is back at rest.
    pub fn done(&self) -> bool {
        self.t >= self.stroke.length()
    }
}

/// True when `mark` lies in `(before, after]`.
fn crossed(before: f32, after: f32, mark: f32) -> bool {
    before < mark && mark <= after
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    /// Steps a blow frame by frame; returns the frames of the swish and of
    /// the contact and the frame it ended.
    fn play(mut blow: Blow, held_frames: usize) -> (Vec<usize>, Vec<usize>, usize, Blow) {
        let (mut fast, mut contact) = (Vec::new(), Vec::new());
        for frame in 1..200 {
            let m = blow.advance(FRAME, frame <= held_frames);
            if m.fast {
                fast.push(frame);
            }
            if m.contact {
                contact.push(frame);
            }
            if blow.done() {
                return (fast, contact, frame, blow);
            }
        }
        panic!("the blow never ended");
    }

    #[test]
    fn the_phases_have_the_planned_lengths() {
        let slash = Stroke::Slash { from_right: true };
        close(slash.fast_start(), 0.12);
        close(slash.fast_length(), 0.15);
        close(slash.contact(), 0.195);
        close(slash.length(), 0.52);
        let thrust = Stroke::Thrust { from_right: false };
        close(thrust.fast_start(), 0.21);
        close(thrust.fast_length(), 0.12);
        close(thrust.contact(), 0.33);
        close(thrust.length(), 0.59);
        close(Stroke::Cosh.fast_start(), 0.16);
        close(Stroke::Cosh.fast_length(), 0.07);
        close(Stroke::Cosh.contact(), 0.23);
        close(Stroke::Cosh.length(), 0.51);
        assert_eq!(slash.weapon(), Equip::Sword);
        assert_eq!(thrust.weapon(), Equip::Sword);
        assert_eq!(Stroke::Cosh.weapon(), Equip::Blackjack);
    }

    #[test]
    fn each_weapon_starts_its_own_blow() {
        assert_eq!(
            Blow::start(Equip::Sword, false),
            Some(Blow {
                stroke: Stroke::Slash { from_right: false },
                t: 0.0,
                hold: Some(0.0),
            })
        );
        assert_eq!(Blow::at(Stroke::Cosh, 0.1).hold, None);
        assert_eq!(
            Blow::start(Equip::Blackjack, true),
            Some(Blow::at(Stroke::Cosh, 0.0))
        );
        assert_eq!(Blow::start(Equip::Bow, true), None);
    }

    #[test]
    fn a_tapped_slash_swishes_then_lands_once_then_ends() {
        let blow = Blow::start(Equip::Sword, true).unwrap();
        let (fast, contact, end, last) = play(blow, 1);
        // 0.12 s is frame 7.2: the swish sounds on frame 8, contact at
        // 0.195 s on frame 12, back at rest at 0.52 s on frame 32.
        assert_eq!(fast, vec![8]);
        assert_eq!(contact, vec![12]);
        assert_eq!(end, 32);
        assert_eq!(last.stroke, Stroke::Slash { from_right: true });
    }

    #[test]
    fn a_click_of_a_tenth_of_a_second_cuts_on_time() {
        let blow = Blow::start(Equip::Sword, false).unwrap();
        let (fast, contact, end, last) = play(blow, 6);
        assert_eq!(last.stroke, Stroke::Slash { from_right: false });
        assert_eq!((fast, contact, end), (vec![8], vec![12], 32));
    }

    #[test]
    fn a_short_hold_waits_wound_up_and_cuts_on_release() {
        close(THRUST_HOLD, 0.3);
        let blow = Blow::start(Equip::Sword, true).unwrap();
        // Held 0.2 s: wound up at 0.12 s (frame 8), let go on frame 13.
        let (fast, contact, end, last) = play(blow, 12);
        assert_eq!(last.stroke, Stroke::Slash { from_right: true });
        assert_eq!(fast, vec![13], "the cut starts on release");
        assert_eq!(contact, vec![17], "0.075 s after the release");
        assert_eq!(end, 36, "0.4 s after reaching the top");
    }

    #[test]
    fn a_long_hold_turns_the_slash_into_a_thrust() {
        let blow = Blow::start(Equip::Sword, false).unwrap();
        let (fast, contact, end, last) = play(blow, 30);
        assert_eq!(last.stroke, Stroke::Thrust { from_right: false });
        // A thrust from 0.3 s: pull back to 0.39 s, contact at 0.51 s.
        assert_eq!(fast, vec![24]);
        assert_eq!(contact, vec![31]);
        assert_eq!(end, 47);
    }

    #[test]
    fn the_thrust_comes_exactly_at_the_hold_threshold() {
        let start = Blow::start(Equip::Sword, true).unwrap();
        let mut waiting = start;
        assert_eq!(
            waiting.advance(THRUST_HOLD.next_down(), true),
            Moments::default(),
            "wound up, no swish yet"
        );
        assert_eq!(waiting.stroke, Stroke::Slash { from_right: true });
        close(waiting.t, SLASH_WIND_UP);
        let mut thrust = start;
        assert_eq!(thrust.advance(THRUST_HOLD, true), Moments::default());
        assert_eq!(thrust.stroke, Stroke::Thrust { from_right: true });
        close(thrust.t, SLASH_WIND_UP);
        assert_eq!(thrust.hold, None);
        // Let go at the top: the cut starts at once and lands later.
        let mut cut = waiting;
        assert_eq!(
            cut.advance(0.05, false),
            Moments {
                fast: true,
                contact: false
            }
        );
        close(cut.t, SLASH_WIND_UP + 0.05);
        assert_eq!(cut.hold, None);
    }

    #[test]
    fn a_new_press_after_letting_go_does_not_wait() {
        let mut blow = Blow::start(Equip::Sword, true).unwrap();
        blow.advance(0.05, true);
        blow.advance(0.01, false);
        assert_eq!(
            blow.advance(0.1, true),
            Moments {
                fast: true,
                contact: false
            }
        );
        close(blow.t, 0.16);
        assert_eq!(blow.stroke, Stroke::Slash { from_right: true });
    }

    #[test]
    fn holding_never_changes_a_cosh_or_a_thrust() {
        let (fast, contact, end, last) = play(Blow::at(Stroke::Cosh, 0.0), 200);
        assert_eq!(last.stroke, Stroke::Cosh);
        assert_eq!(fast, vec![10]);
        assert_eq!(contact, vec![14]);
        assert_eq!(end, 31);
        assert_eq!(Stroke::Cosh.thrust(), Stroke::Cosh);
        let both = Stroke::Thrust { from_right: false };
        assert_eq!(both.thrust(), both);
        assert_eq!(
            Stroke::Slash { from_right: false }.thrust(),
            both,
            "a cut wound up on the left thrusts from the left"
        );
        let mut thrust = Blow::at(Stroke::Thrust { from_right: true }, 0.1);
        thrust.advance(0.05, true);
        assert_eq!(thrust.stroke, Stroke::Thrust { from_right: true });
    }

    #[test]
    fn steps_count_each_moment_once_even_when_long_or_backwards() {
        let mut blow = Blow::start(Equip::Sword, true).unwrap();
        assert_eq!(
            blow.advance(1.0, false),
            Moments {
                fast: true,
                contact: true
            }
        );
        assert!(blow.done());
        assert_eq!(blow.advance(1.0, false), Moments::default());
        let mut still = Blow::at(Stroke::Cosh, 0.1);
        assert_eq!(still.advance(-1.0, false), Moments::default());
        close(still.t, 0.1);
        assert!(!still.done());
        // A step ending exactly on a moment counts it.
        let mut exact = Blow::at(Stroke::Cosh, 0.0);
        assert!(exact.advance(Stroke::Cosh.contact(), false).contact);
    }
}
