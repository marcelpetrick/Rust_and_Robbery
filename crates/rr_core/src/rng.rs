// SPDX-License-Identifier: GPL-3.0-or-later
//! Small deterministic random number generator (`SplitMix64`).
//!
//! Every random choice in the rules uses this generator with a stored seed, so
//! a saved game and a replayed event trace give the same results.

use serde::{Deserialize, Serialize};

/// `SplitMix64` generator. The whole state is one `u64`, so it saves trivially.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Creates a generator from a seed. Equal seeds give equal sequences.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `0.0..1.0` (24 bits of precision).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// Uniform float in `lo..hi`.
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    /// Uniform integer in `0..n`. Returns 0 when `n` is 0.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % u64::from(n.max(1))) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_reference_sequence_for_seed_zero() {
        let mut rng = SplitMix64::new(0);
        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn equal_seeds_give_equal_sequences() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        let mut c = SplitMix64::new(43);
        let sa: Vec<u64> = (0..8).map(|_| a.next_u64()).collect();
        let sb: Vec<u64> = (0..8).map(|_| b.next_u64()).collect();
        let sc: Vec<u64> = (0..8).map(|_| c.next_u64()).collect();
        assert_eq!(sa, sb);
        assert_ne!(sa, sc);
    }

    #[test]
    fn floats_stay_in_range() {
        let mut rng = SplitMix64::new(7);
        for _ in 0..1000 {
            let f = rng.next_f32();
            assert!((0.0..1.0).contains(&f));
            let r = rng.range_f32(2.0, 5.0);
            assert!((2.0..5.0).contains(&r));
        }
    }

    #[test]
    fn next_f32_uses_top_bits() {
        // First output for seed 0 is 0xE220A8397B1DCDAF; top 24 bits = 0xE220A8.
        let mut rng = SplitMix64::new(0);
        let expected = 0x00E2_20A8 as f32 / 16_777_216.0;
        assert!((rng.next_f32() - expected).abs() < 1.0e-7);
    }

    #[test]
    fn below_covers_range_and_handles_zero() {
        let mut rng = SplitMix64::new(3);
        let mut seen = [false; 4];
        for _ in 0..200 {
            let v = rng.below(4);
            assert!(v < 4);
            seen[v as usize] = true;
        }
        assert_eq!(seen, [true; 4]);
        assert_eq!(rng.below(0), 0);
        assert_eq!(rng.below(1), 0);
        // 0xE220A8397B1DCDAF = 16294208416658607535, so % 10 = 5.
        assert_eq!(SplitMix64::new(0).below(10), 5);
    }

    #[test]
    fn state_round_trips_through_serde() {
        let mut rng = SplitMix64::new(99);
        rng.next_u64();
        let json = serde_json::to_string(&rng).unwrap();
        let mut back: SplitMix64 = serde_json::from_str(&json).unwrap();
        assert_eq!(back, rng);
        assert_eq!(back.next_u64(), rng.next_u64());
    }
}
