// A hasher after rustc's FxHash, for the library's own tables, whose keys are
// so short that Rust's SipHash costs more than the lookup. Don't use it for
// keys that come from outside the program.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

pub type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<QuickHasher>>;
pub type QuickSet<K> = HashSet<K, BuildHasherDefault<QuickHasher>>;

#[derive(Clone, Copy, Default)]
pub struct QuickHasher {
    hash: u64,
}

// Odd, with its bits well mixed, so that it carries a key into the high bits.
const MULTIPLIER: u64 = 0xf135_7aea_2e62_a9c5;

impl QuickHasher {
    #[inline]
    fn add(&mut self, number: u64) {
        self.hash = self.hash.wrapping_add(number).wrapping_mul(MULTIPLIER);
    }
}

impl Hasher for QuickHasher {
    // A multiplication only carries bits upward, and the low bits pick the
    // bucket, so this folds the product's high half onto its low half.
    #[inline]
    fn finish(&self) -> u64 {
        let product = self.hash as u128 * MULTIPLIER as u128;
        product as u64 ^ (product >> 64) as u64
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut number = [0; 8];
            number[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(number));
        }
    }

    #[inline]
    fn write_u8(&mut self, number: u8) {
        self.add(number as u64);
    }

    #[inline]
    fn write_u16(&mut self, number: u16) {
        self.add(number as u64);
    }

    #[inline]
    fn write_u32(&mut self, number: u32) {
        self.add(number as u64);
    }

    #[inline]
    fn write_u64(&mut self, number: u64) {
        self.add(number);
    }

    #[inline]
    fn write_usize(&mut self, number: usize) {
        self.add(number as u64);
    }
}
