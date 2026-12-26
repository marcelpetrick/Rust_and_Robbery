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
//! [`Stroke::contact`] is the key pose of a blow: the moment the pose
//! functions in [`super::swing`] reach their peak and the view kicks. A
//! cut lands on each body when its blade passes him (`rr_core::arc`), a
//! thrust or a cosh at its contact.
//!
//! [`Shown`] is the blow as drawn. It follows the blow of the rules, but
//! stands still for [`HIT_STOP`] once the blow lands on a body, and a blow
//! started while the last one still comes back eases in from where the
//! drawn weapon stood. Only the drawn weapon and the view's kick read it.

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
/// Seconds back to rest after a thrust. The thrust's phases add up to the
/// gate of 0.55 s between two blows (X9 of the swing study); from the
/// press, with the hold of [`THRUST_HOLD`], it takes 0.73 s, so the gate
/// always opens while it comes back.
pub const THRUST_RECOVER: f32 = 0.22;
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

/// Seconds the drawn weapon and the view's kick stand still when a blow
/// lands on a body (X8 of the swing study): four frames at 60 fps, and as
/// long at any other frame rate.
pub const HIT_STOP: f32 = 0.065;
/// Seconds over which a blow started while the last one still comes back
/// eases in from where the drawn weapon stood (X7 of the swing study).
/// From any pose the gate can meet, the hand then moves at most 1.42 times
/// as fast as at the fastest moment of the new blow's own wind-up; over
/// 0.1 s a left thrust held at its contact gave 1.58.
pub const BLEND: f32 = 0.11;
// The ease-in is over before the fast part of any blow begins, so every
// contact pose stays as drawn.
const _: () = assert!(BLEND < SLASH_WIND_UP && BLEND < COSH_RAISE);

/// The blow as drawn. It follows the blow of the rules, but stands still
/// for [`HIT_STOP`] from the frame in which the blow lands on a body, and
/// so ends up to that much after the rules' blow, on its own clock. A
/// blow started while the drawn one still comes back eases in from where
/// that one stood. Nothing but the drawn weapon and the view's kick reads
/// it: the rules, the gate between blows, the guards, the sound and the
/// saves run on as if there were no stop.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shown {
    /// The blow to draw, if any.
    pub blow: Option<Blow>,
    /// Seconds the drawing has stood still for the hit so far.
    pub held: f32,
    /// The blow has landed on a body: the stop runs until [`HIT_STOP`] is
    /// held.
    pub landed: bool,
    /// The drawn blow this one started from, as it stood then, and the
    /// seconds since; gone after [`BLEND`].
    pub from: Option<(Blow, f32)>,
}

impl Shown {
    /// A new blow starts (`None`: nothing to draw). It starts unheld, and
    /// from the drawn blow still under way, if any; what was left of that
    /// one's stop is dropped, so a stop never delays the next blow.
    pub fn start(&mut self, blow: Option<Blow>) {
        *self = Self {
            blow,
            held: 0.0,
            landed: false,
            from: self.blow.map(|old| (old, 0.0)),
        };
    }

    /// The blow landed on a body in this frame: from the next frame on the
    /// drawing stands still. A blow lands once; landing again adds nothing.
    pub fn land(&mut self) {
        self.landed = true;
    }

    /// Moves the drawing on by `dt` seconds, after the rules have moved
    /// their blow to `rule` (`None` once it is back at rest).
    pub fn follow(&mut self, rule: Option<&Blow>, dt: f32) {
        let dt = dt.max(0.0);
        let left = if self.landed {
            HIT_STOP - self.held
        } else {
            0.0
        };
        let stood = left.clamp(0.0, dt);
        self.held += stood;
        self.from = self
            .from
            .map(|(old, age)| (old, age + dt))
            .filter(|(_, age)| *age < BLEND);
        // Until it lands the drawing is the rules' blow; from then on it
        // runs on its own clock, which stands while the stop runs.
        self.blow = match rule {
            Some(now) if self.held <= 0.0 => Some(*now),
            _ => self
                .blow
                .map(|b| Blow {
                    t: b.t + (dt - stood),
                    ..b
                })
                .filter(|b| !b.done()),
        };
    }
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
        close(thrust.length(), 0.55);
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
        assert_eq!(end, 44);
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

    #[test]
    fn no_blow_is_longer_than_the_gate_and_none_acts_after_it() {
        use crate::equipment::SWING_TIME;
        let strokes = [
            Stroke::Slash { from_right: true },
            Stroke::Slash { from_right: false },
            Stroke::Thrust { from_right: true },
            Stroke::Thrust { from_right: false },
            Stroke::Cosh,
        ];
        for stroke in strokes {
            assert!(stroke.length() <= SWING_TIME, "{stroke:?}");
        }
        close(Stroke::Thrust { from_right: true }.length(), SWING_TIME);
        // The last moment the rules act on a blow: a thrust held until it
        // turns, at its contact. A cut let go just before ends its arc
        // sooner. So when the gate opens, the last blow only comes back.
        let thrust = THRUST_HOLD + THRUST_PULL + THRUST_LUNGE;
        close(thrust, 0.51);
        assert!(thrust < SWING_TIME);
        assert!(THRUST_HOLD + SLASH_ARC < thrust);
        // The ease-in of a new blow is over before any fast part begins.
        for stroke in strokes {
            assert!(BLEND < stroke.fast_start(), "{stroke:?}");
        }
    }

    /// A cosh played at `fps`, landing on a body in the first frame whose
    /// end reaches `hit` seconds (none when `hit` is `None`): per frame
    /// the time of the rules' blow and of the drawn one, until both end.
    fn stop_run(fps: f32, hit: Option<f32>) -> Vec<(Option<f32>, Option<f32>)> {
        let dt = 1.0 / fps;
        let mut rule = Blow::start(Equip::Blackjack, true);
        let mut shown = Shown::default();
        shown.start(rule);
        let mut out = Vec::new();
        while rule.is_some() || shown.blow.is_some() {
            if let Some(mut b) = rule {
                b.advance(dt, false);
                rule = (!b.done()).then_some(b);
                shown.follow(rule.as_ref(), dt);
                if hit.is_some_and(|h| b.t >= h) && !shown.landed {
                    shown.land();
                }
            } else {
                shown.follow(None, dt);
            }
            out.push((rule.map(|b| b.t), shown.blow.map(|b| b.t)));
            assert!(out.len() < 1000, "the blow never ended");
        }
        out
    }

    #[test]
    fn the_hit_stop_lasts_65_ms_at_any_frame_rate() {
        close(HIT_STOP, 0.065);
        for fps in [30.0_f32, 60.0, 144.0] {
            let dt = 1.0 / fps;
            let frames = stop_run(fps, Some(Stroke::Cosh.contact()));
            let landed = frames
                .iter()
                .position(|(rule, _)| rule.is_some_and(|t| t >= Stroke::Cosh.contact()))
                .unwrap();
            let (rule_at, shown_at) = frames[landed];
            // The frame that lands shows where the blow stands at its end.
            assert_eq!(rule_at, shown_at, "{fps} fps");
            let pose = shown_at.unwrap();
            // Every frame that ends within the stop shows that same pose.
            let whole = (HIT_STOP / dt).floor() as usize;
            for k in 1..=whole {
                assert_eq!(frames[landed + k].1, Some(pose), "{fps} fps, frame {k}");
            }
            // The next frame moves on by what is left of it after the stop.
            let next = frames[landed + whole + 1].1.unwrap();
            assert!(
                (next - pose - ((whole + 1) as f32 * dt - HIT_STOP)).abs() < 1e-5,
                "{fps} fps: {next} after {pose}"
            );
            // From then on the drawing runs 65 ms behind the rules.
            let (rule_later, shown_later) = frames[landed + whole + 2];
            assert!(
                (rule_later.unwrap() - shown_later.unwrap() - HIT_STOP).abs() < 1e-5,
                "{fps} fps"
            );
            // And it comes to rest 65 ms after them, within a frame.
            let rule_end = frames.iter().position(|(r, _)| r.is_none()).unwrap();
            let shown_end = frames.iter().position(|(_, s)| s.is_none()).unwrap();
            let late = (shown_end - rule_end) as f32 * dt;
            assert!((late - HIT_STOP).abs() < dt, "{fps} fps: {late}");
        }
    }

    #[test]
    fn the_hit_stop_holds_the_pose_but_not_the_rules() {
        for fps in [30.0_f32, 60.0, 144.0] {
            let missed = stop_run(fps, None);
            let landed = stop_run(fps, Some(0.2));
            // The rules' blow runs alike, hit or miss: same moments, same end.
            let rules = |run: &[(Option<f32>, Option<f32>)]| -> Vec<f32> {
                run.iter().filter_map(|(r, _)| *r).collect()
            };
            assert_eq!(rules(&missed), rules(&landed), "{fps} fps");
            // A miss draws exactly the blow of the rules.
            for (rule, shown) in &missed {
                if rule.is_some() {
                    assert_eq!(rule, shown, "{fps} fps");
                }
            }
            // A hit draws it at most 65 ms late, never early.
            for (rule, shown) in &landed {
                if let (Some(r), Some(s)) = (rule, shown) {
                    assert!(*s <= *r, "{fps} fps");
                    assert!(*r - *s <= HIT_STOP + 1e-5, "{fps} fps");
                }
            }
            assert!(
                landed.len() > missed.len(),
                "{fps} fps: the drawing ends later"
            );
        }
    }

    #[test]
    fn a_hit_stop_never_stacks_and_a_new_blow_ends_it() {
        let dt = 1.0 / 60.0;
        let mut rule = Blow::at(Stroke::Cosh, Stroke::Cosh.contact());
        let mut shown = Shown::default();
        shown.start(Some(rule));
        shown.land();
        for _ in 0..10 {
            rule.advance(dt, false);
            shown.follow(Some(&rule), dt);
            // Landing again changes nothing: one blow, one stop.
            shown.land();
        }
        close(shown.held, HIT_STOP);
        close(rule.t - shown.blow.unwrap().t, HIT_STOP);
        // A new blow in the middle of a stop starts at once, unheld.
        let mut fresh = Shown::default();
        fresh.start(Some(Blow::at(Stroke::Cosh, 0.3)));
        fresh.land();
        let mut old = Blow::at(Stroke::Cosh, 0.3);
        old.advance(dt, false);
        fresh.follow(Some(&old), dt);
        let next = Blow::start(Equip::Blackjack, true);
        fresh.start(next);
        assert_eq!(fresh.blow, next);
        assert_eq!(fresh.held, 0.0);
        assert!(!fresh.landed);
        assert_eq!(fresh.from, Some((Blow::at(Stroke::Cosh, 0.3), 0.0)));
        let mut moved = next.unwrap();
        moved.advance(dt, false);
        fresh.follow(Some(&moved), dt);
        assert_eq!(fresh.blow, Some(moved));
    }

    #[test]
    fn the_drawn_blow_eases_in_from_the_last_and_ends_with_it() {
        let dt = 1.0 / 60.0;
        // Nothing drawn: a new blow starts from rest.
        let mut shown = Shown::default();
        shown.start(Blow::start(Equip::Sword, true));
        assert_eq!(shown.from, None);
        // A blow still coming back: the new one starts from where it stood
        // and lets go of it after the ease-in.
        let old = Blow::at(Stroke::Thrust { from_right: true }, 0.5);
        let mut shown = Shown {
            blow: Some(old),
            ..Shown::default()
        };
        let mut rule = Blow::start(Equip::Sword, false).unwrap();
        shown.start(Some(rule));
        let mut ages = Vec::new();
        for _ in 0..10 {
            rule.advance(dt, false);
            shown.follow(Some(&rule), dt);
            ages.push(shown.from);
        }
        assert_eq!(ages[0].map(|(b, _)| b), Some(old));
        close(ages[0].unwrap().1, dt);
        let held = ages.iter().filter(|a| a.is_some()).count();
        assert_eq!(held, 6, "0.11 s at 60 fps");
        // Back at rest the rules let go; the drawing follows on its own
        // clock until it, too, is back, and a negative step never runs it
        // backwards.
        let mut tail = Shown {
            blow: Some(Blow::at(Stroke::Cosh, Stroke::Cosh.length() - 0.03)),
            ..Shown::default()
        };
        tail.follow(None, -1.0);
        close(tail.blow.unwrap().t, Stroke::Cosh.length() - 0.03);
        tail.follow(None, 0.02);
        close(tail.blow.unwrap().t, Stroke::Cosh.length() - 0.01);
        tail.follow(None, 0.02);
        assert_eq!(tail.blow, None);
    }
}
