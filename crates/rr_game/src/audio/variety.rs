// SPDX-License-Identifier: GPL-3.0-or-later
//! Variety: which of several takes of a sound plays, and a small random
//! change of pitch and level, so no two footsteps in a row are the same.

use rr_core::rng::SplitMix64;
use std::collections::HashMap;
use std::hash::Hash;

/// Lowest and highest playback speed (pitch) of a take.
pub const SPEED_RANGE: [f32; 2] = [0.94, 1.06];
/// Lowest and highest level change of a take (about -1.5 dB to 0 dB).
pub const LEVEL_RANGE: [f32; 2] = [0.84, 1.0];

/// Index of the next take out of `count`, never `last` again when there is
/// a choice. Every other take is equally likely.
pub fn pick(rng: &mut SplitMix64, count: usize, last: Option<usize>) -> usize {
    match last {
        Some(last) if count >= 2 => {
            let i = rng.below((count - 1) as u32) as usize;
            if i >= last { i + 1 } else { i }
        }
        _ => rng.below(count as u32) as usize,
    }
}

/// A random playback speed and level change for one take.
pub fn jitter(rng: &mut SplitMix64) -> (f32, f32) {
    let speed = rng.range_f32(SPEED_RANGE[0], SPEED_RANGE[1]);
    let level = rng.range_f32(LEVEL_RANGE[0], LEVEL_RANGE[1]);
    (speed, level)
}

/// Remembers the last take of every sound.
#[derive(Debug, Clone)]
pub struct Shuffler<K> {
    /// The random stream.
    rng: SplitMix64,
    /// Last take per sound.
    last: HashMap<K, usize>,
}

impl<K: Eq + Hash> Shuffler<K> {
    /// A shuffler with its own seed.
    pub fn new(seed: u64) -> Self {
        Self {
            rng: SplitMix64::new(seed),
            last: HashMap::new(),
        }
    }

    /// Next take of `key` out of `count`, with its speed and level.
    pub fn next(&mut self, key: K, count: usize) -> (usize, f32, f32) {
        let i = pick(&mut self.rng, count, self.last.get(&key).copied());
        self.last.insert(key, i);
        let (speed, level) = jitter(&mut self.rng);
        (i, speed, level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_stay_in_range_and_never_repeat() {
        let mut rng = SplitMix64::new(3);
        for count in 2..6 {
            let mut last = None;
            let mut seen = vec![0; count];
            for _ in 0..600 {
                let i = pick(&mut rng, count, last);
                assert!(i < count);
                assert_ne!(Some(i), last, "{count}");
                seen[i] += 1;
                last = Some(i);
            }
            // Every take comes up, about equally often.
            let fair = 600 / count;
            for n in seen {
                assert!(n > fair / 2, "{count}: {n}");
                assert!(n < fair * 2, "{count}: {n}");
            }
        }
    }

    #[test]
    fn the_first_pick_can_be_any_take_and_one_take_always_plays() {
        let mut rng = SplitMix64::new(11);
        let firsts: std::collections::HashSet<usize> =
            (0..200).map(|_| pick(&mut rng, 4, None)).collect();
        assert_eq!(firsts.len(), 4);
        assert_eq!(pick(&mut rng, 1, Some(0)), 0);
        assert_eq!(pick(&mut rng, 1, None), 0);
        assert_eq!(pick(&mut rng, 0, None), 0);
    }

    #[test]
    fn picks_skip_over_the_last_take() {
        // With take 1 last, a raw draw of 0 stays 0 and a raw 1 skips to 2.
        let mut a = SplitMix64::new(5);
        let raw: Vec<usize> = (0..8).map(|_| a.below(2) as usize).collect();
        let mut b = SplitMix64::new(5);
        for r in raw {
            let got = pick(&mut b, 3, Some(1));
            assert_eq!(got, if r >= 1 { r + 1 } else { r });
        }
    }

    #[test]
    fn jitter_stays_small() {
        let mut rng = SplitMix64::new(1);
        let mut speeds = Vec::new();
        for _ in 0..300 {
            let (speed, level) = jitter(&mut rng);
            assert!((SPEED_RANGE[0]..SPEED_RANGE[1]).contains(&speed));
            assert!((LEVEL_RANGE[0]..LEVEL_RANGE[1]).contains(&level));
            speeds.push(speed);
        }
        let mean = speeds.iter().sum::<f32>() / 300.0;
        assert!((mean - 1.0).abs() < 0.01, "{mean}");
    }

    #[test]
    fn a_shuffler_never_repeats_a_take_of_the_same_sound() {
        let mut s = Shuffler::new(7);
        let mut last = HashMap::new();
        for round in 0..300 {
            let key = round % 3;
            let (i, speed, level) = s.next(key, 4);
            assert!(i < 4);
            assert_ne!(last.insert(key, i), Some(i), "round {round}");
            assert!(speed > 0.9);
            assert!(level > 0.8);
        }
        // Keys are separate: the same take may follow under another key.
        let mut t = Shuffler::new(7);
        let (first, _, _) = t.next("a", 1);
        assert_eq!(first, 0);
        assert_eq!(t.next("b", 1).0, 0);
        assert_eq!(t.next("a", 1).0, 0);
    }
}
