//! FNV-1a, 64-bit: the checksum of the save envelope (`envelope.rs`). It detects accidental damage (a flipped
//! byte, a truncated or half-written file), not deliberate edits. Own code: a dozen lines, no crate.
//! Constants from the FNV reference (offset basis 14695981039346656037, prime 1099511628211).

/// FNV-1a 64 offset basis.
const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64 prime.
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// An incremental FNV-1a 64 hasher (feed several slices, then [`Fnv1a64::finish`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv1a64(u64);

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self(OFFSET_BASIS)
    }
}

impl Fnv1a64 {
    /// Feeds `bytes`.
    pub fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(PRIME);
        }
    }

    /// The hash of everything fed so far.
    pub fn finish(self) -> u64 {
        self.0
    }
}

/// FNV-1a 64 of `bytes` in one call (the envelope feeds the hasher piece by piece).
#[cfg(test)]
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hasher = Fnv1a64::default();
    hasher.update(bytes);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Reference vectors of FNV-1a 64 (the FNV test suite).
    #[test]
    fn reference_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    proptest! {
        #[test]
        fn incremental_equals_one_shot(bytes in prop::collection::vec(any::<u8>(), 0..256), split in 0usize..256) {
            let split = split.min(bytes.len());
            let (head, tail) = bytes.split_at(split);
            let mut hasher = Fnv1a64::default();
            hasher.update(head);
            hasher.update(tail);
            prop_assert_eq!(hasher.finish(), fnv1a64(&bytes));
        }

        #[test]
        fn any_single_bit_flip_changes_the_hash(bytes in prop::collection::vec(any::<u8>(), 1..256), at in any::<prop::sample::Index>(), bit in 0u8..8) {
            let mut flipped = bytes.clone();
            let index = at.index(flipped.len());
            if let Some(byte) = flipped.get_mut(index) {
                *byte ^= 1 << bit;
            }
            prop_assert_ne!(fnv1a64(&bytes), fnv1a64(&flipped));
        }
    }
}
