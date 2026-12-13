// src/hash.rs
use crate::Fx;

/// FNV-1a 64-bit hasher for desync detection.
///
/// Feed it the parts of your game state that matter, in a fixed order, at
/// the end of each tick. Clients exchange the result; if two hashes for
/// the same tick differ, the simulations have diverged.
///
/// Integers are written little-endian, so the hash is the same on every
/// platform.
#[derive(Clone, Copy, Debug)]
pub struct StateHasher {
    h: u64,
}

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

impl Default for StateHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl StateHasher {
    pub const fn new() -> StateHasher {
        StateHasher { h: OFFSET }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> &mut Self {
        for &b in bytes {
            self.h ^= b as u64;
            self.h = self.h.wrapping_mul(PRIME);
        }
        self
    }

    pub fn write_u8(&mut self, v: u8) -> &mut Self {
        self.write_bytes(&[v])
    }

    pub fn write_u32(&mut self, v: u32) -> &mut Self {
        self.write_bytes(&v.to_le_bytes())
    }

    pub fn write_i32(&mut self, v: i32) -> &mut Self {
        self.write_bytes(&v.to_le_bytes())
    }

    pub fn write_u64(&mut self, v: u64) -> &mut Self {
        self.write_bytes(&v.to_le_bytes())
    }

    pub fn write_i64(&mut self, v: i64) -> &mut Self {
        self.write_bytes(&v.to_le_bytes())
    }

    pub fn write_fx(&mut self, v: Fx) -> &mut Self {
        self.write_i64(v.raw())
    }

    pub fn write_bool(&mut self, v: bool) -> &mut Self {
        self.write_u8(v as u8)
    }

    pub const fn finish(&self) -> u64 {
        self.h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_reference_vectors() {
        assert_eq!(StateHasher::new().finish(), 0xcbf29ce484222325);
        assert_eq!(
            StateHasher::new().write_bytes(b"a").finish(),
            0xaf63dc4c8601ec8c
        );
        assert_eq!(
            StateHasher::new().write_bytes(b"foobar").finish(),
            0x85944171f73967e8
        );
    }

    #[test]
    fn order_matters() {
        let a = StateHasher::new().write_u32(1).write_u32(2).finish();
        let b = StateHasher::new().write_u32(2).write_u32(1).finish();
        assert_ne!(a, b);
    }
}
