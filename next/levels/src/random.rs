//! Where a case's random inputs come from: the Pi's generator in the kernel, and a seeded one
//! in tests, which gives the same numbers every run.

pub trait Random {
    fn next_u64(&mut self) -> u64;
}

/// A number from 0 up to, but not including, `limit`, which mustn't be 0. Slightly uneven
/// for limits that don't divide 2^64, by far less than a case could notice.
pub fn below(random: &mut dyn Random, limit: u64) -> u64 {
    random.next_u64() % limit
}

/// SplitMix64, Sebastiano Vigna's generator, as Java's `SplittableRandom` has it.
pub struct Seeded(u64);

const GOLDEN_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_1: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_2: u64 = 0x94D0_49BB_1331_11EB;
const SHIFT_1: u32 = 30;
const SHIFT_2: u32 = 27;
const SHIFT_3: u32 = 31;

impl Seeded {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }
}

impl Random for Seeded {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GOLDEN_GAMMA);
        let mut z = self.0;
        z = (z ^ (z >> SHIFT_1)).wrapping_mul(MIX_1);
        z = (z ^ (z >> SHIFT_2)).wrapping_mul(MIX_2);
        z ^ (z >> SHIFT_3)
    }
}
