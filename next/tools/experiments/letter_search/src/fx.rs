//! A fast hasher for the maps of patterns, as std's is made to resist attacks these don't face:
//! FxHash's multiply and rotate, from Firefox and rustc.

use std::hash::{BuildHasherDefault, Hasher};

pub type Fx = BuildHasherDefault<FxHasher>;

/// Firefox's constant: a large odd number with its bits well mixed.
const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;
const ROTATE: u32 = 5;

#[derive(Default)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(ROTATE) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        bytes.chunks(8).for_each(|chunk| self.add(chunk.iter().rev().fold(0, |word, &byte| word << 8 | u64::from(byte))));
    }

    fn write_u128(&mut self, value: u128) {
        self.add(value as u64);
        self.add((value >> 64) as u64);
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}
