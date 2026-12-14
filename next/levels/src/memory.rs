//! Levels with memory: a case can come with bytes at `DATA_ADDRESS`, the start of the Den
//! program's own memory, put there before it runs and read back after, and what they should
//! end as, for a level that writes them. A failed case shows all three, the user's choice of
//! mock-up on 2026-12-13: as they started, as they should be, and as they came out.

use crate::{Answer, Inputs, Random};

/// Enough for a list of 32 bytes, or four 64-bit words.
pub const DATA_BYTES: usize = 32;
pub type Data = [u8; DATA_BYTES];
pub const DATA_ADDRESS: u64 = den::MEMORY;

/// What a level does with memory.
pub struct MemoryCases {
    /// The bytes for each edge case, in `edge_cases`' order.
    pub edge: &'static [Data],
    /// The bytes for a random case, with its registers.
    pub random: fn(&Inputs, &mut dyn Random) -> Data,
    /// What the bytes should end as, or `None` if the level only reads them.
    pub wanted: Option<fn(&Inputs, &Data) -> Data>,
    /// What the compared registers should end as, for a level whose answer depends on the
    /// bytes, in place of its `answer`.
    pub answer: Option<fn(&Inputs, &Data) -> Answer>,
    /// How many of the bytes matter to a case, from the start, which a failure shows.
    pub shown: fn(&Inputs) -> usize,
}

/// What a case starts with: its registers, and its bytes, for a level with memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Case {
    pub inputs: Inputs,
    pub data: Option<Data>,
}

impl Case {
    /// The bytes to put at `DATA_ADDRESS`, none for a level without memory.
    pub fn bytes(&self) -> &[u8] {
        self.data.as_ref().map_or(&[], |data| &data[..])
    }
}

/// A case's bytes: as they went in, as they should have ended, if the level says, and as they
/// came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaseMemory {
    pub started: Data,
    pub wanted: Option<Data>,
    pub ended: Data,
}

impl CaseMemory {
    /// Whether the byte at `place` came out other than wanted.
    pub fn is_wrong(&self, place: usize) -> bool {
        self.wanted.is_some_and(|wanted| wanted[place] != self.ended[place])
    }

    /// How many bytes came out other than wanted.
    pub fn wrong(&self) -> usize {
        self.wanted.map_or(0, |wanted| wanted.iter().zip(&self.ended).filter(|(want, got)| want != got).count())
    }
}

/// Every byte random, below `largest`.
pub fn random_data(random: &mut dyn Random, largest: u64) -> Data {
    let mut data = [0; DATA_BYTES];
    data.iter_mut().for_each(|byte| *byte = crate::below(random, largest) as u8);
    data
}

/// The 8 bytes at `place`, little-endian, as ldr reads them.
pub fn word(data: &Data, place: usize) -> u64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&data[place..place + 8]);
    u64::from_le_bytes(bytes)
}

/// A byte can be any of these.
pub const BYTE_VALUES: u64 = 0x100;

/// `list` at the start, and `filler` after it, so a program that writes past its list is
/// caught.
pub const fn bytes(list: &[u8], filler: u8) -> Data {
    let mut data = [filler; DATA_BYTES];
    let mut place = 0;
    while place < list.len() {
        data[place] = list[place];
        place += 1;
    }
    data
}
