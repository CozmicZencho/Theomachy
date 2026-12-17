//! Deterministic random numbers.
//!
//! The simulation must give identical results on every machine, so it never
//! touches OS randomness, the clock, or floating point. All randomness comes
//! from this generator, which is seeded once and stored in the world state.

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

/// ChaCha8, via `rand_chacha`. Its output for a given seed is part of the
/// crate's value-stability promise, so it is the same on every platform and
/// across patch releases. It also serializes, so saves resume exactly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    inner: ChaCha8Rng,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { inner: ChaCha8Rng::seed_from_u64(seed) }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.inner.next_u64()
    }

    pub fn next_u32(&mut self) -> u32 {
        self.inner.next_u32()
    }

    /// Uniform value in `0..n`. Returns 0 when `n` is 0.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        // Multiply-shift: unbiased enough for gameplay and branch-free.
        ((self.next_u32() as u64 * n as u64) >> 32) as u32
    }

    /// True with probability `num / den`.
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        self.below(den) < num
    }

    /// A compact fingerprint of the generator's position, for state hashes.
    pub fn fingerprint(&self) -> u64 {
        let pos = self.inner.get_word_pos();
        let seed = self.inner.get_seed();
        let seed_bits = u64::from_le_bytes(seed[..8].try_into().unwrap());
        mix(seed_bits ^ pos as u64 ^ ((pos >> 64) as u64).rotate_left(32))
    }
}

/// Stateless 64-bit hash mixer (the SplitMix64 finaliser).
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Hash of a lattice point, used by map generation.
pub fn hash2(seed: u64, x: i32, y: i32) -> u64 {
    mix(seed ^ mix((x as u32 as u64) << 32 | (y as u32 as u64)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = Rng::new(7);
        for n in 1..200 {
            assert!(r.below(n) < n);
        }
        assert_eq!(r.below(0), 0);
    }

    #[test]
    fn known_first_value() {
        // Pins the algorithm so an accidental change breaks the build loudly:
        // changing it would desync saves and replays.
        assert_eq!(Rng::new(0).next_u64(), 0xB585_F767_A79A_3B6C);
    }
}
