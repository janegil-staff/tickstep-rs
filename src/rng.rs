// src/rng.rs

/// Seeded pseudo-random number generator (xoshiro128**).
///
/// Uses only 32-bit integer operations, so the sequence is identical in
/// Rust, WASM and a hand-written JavaScript port. Seeding goes through
/// SplitMix32 so even seeds like 0 or 1 give well-mixed state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rng {
    s: [u32; 4],
}

fn splitmix32(state: &mut u32) -> u32 {
    *state = state.wrapping_add(0x9E37_79B9);
    let mut z = *state;
    z = (z ^ (z >> 16)).wrapping_mul(0x85EB_CA6B);
    z = (z ^ (z >> 13)).wrapping_mul(0xC2B2_AE35);
    z ^ (z >> 16)
}

impl Rng {
    pub fn new(seed: u32) -> Rng {
        let mut sm = seed;
        let mut s = [0u32; 4];
        for slot in &mut s {
            *slot = splitmix32(&mut sm);
        }
        if s == [0; 4] {
            s[0] = 1; // all-zero state would only ever produce zeros
        }
        Rng { s }
    }

    /// Restore from a saved state (see [`Rng::state`]).
    pub fn from_state(s: [u32; 4]) -> Rng {
        Rng { s }
    }

    /// Current state, for snapshots and rollback.
    pub fn state(&self) -> [u32; 4] {
        self.s
    }

    pub fn next_u32(&mut self) -> u32 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 9;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(11);
        result
    }

    /// Uniform integer in `0..bound` with no modulo bias.
    ///
    /// # Panics
    /// Panics if `bound` is zero.
    pub fn below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0, "Rng::below: bound must be > 0");
        // Lemire's method with rejection.
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let m = self.next_u32() as u64 * bound as u64;
            if (m as u32) >= threshold {
                return (m >> 32) as u32;
            }
        }
    }

    /// Uniform integer in `min..=max`.
    pub fn range_i32(&mut self, min: i32, max: i32) -> i32 {
        assert!(min <= max, "Rng::range_i32: min > max");
        let span = (max as i64 - min as i64 + 1) as u64;
        if span > u32::MAX as u64 {
            return self.next_u32() as i32;
        }
        (min as i64 + self.below(span as u32) as i64) as i32
    }

    /// Uniform fixed-point value in `[0, 1)`.
    pub fn next_fx(&mut self) -> crate::Fx {
        crate::Fx::from_raw((self.next_u32() >> (32 - crate::Fx::FRAC_BITS)) as i64)
    }

    /// `true` with probability `num / den`.
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        self.below(den) < num
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn golden_sequence() {
        // If this changes, every saved replay breaks. Do not update casually.
        let mut r = Rng::new(1);
        let got: [u32; 4] = [r.next_u32(), r.next_u32(), r.next_u32(), r.next_u32()];
        assert_eq!(got, GOLDEN_SEED_1);
    }

    pub(crate) const GOLDEN_SEED_1: [u32; 4] = [2442144158, 3238099751, 3819917871, 2104621829];

    #[test]
    fn below_stays_in_bounds() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            assert!(r.below(6) < 6);
            let v = r.range_i32(-3, 3);
            assert!((-3..=3).contains(&v));
            let f = r.next_fx();
            assert!(f >= crate::Fx::ZERO && f < crate::Fx::ONE);
        }
    }

    #[test]
    fn state_roundtrip() {
        let mut a = Rng::new(99);
        a.next_u32();
        let mut b = Rng::from_state(a.state());
        assert_eq!(a.next_u32(), b.next_u32());
    }
}
