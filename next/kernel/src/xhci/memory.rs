//! Memory the controller reads and writes itself, over PCIe. It can't see into the CPU's
//! cache, so the CPU only reaches this memory through an uncached view.

use core::ptr::{read_volatile, write_volatile};

pub(super) const LOW_WORD_MASK: u64 = 0xFFFF_FFFF;
pub(super) const HIGH_WORD_SHIFT: u32 = 32;
pub(super) const WORD: usize = 4;

/// Memory the controller can reach, handed out in zeroed, aligned pieces, never freed.
pub struct DmaMemory {
    /// Where the CPU reaches it, uncached.
    cpu: usize,
    /// Where the controller reaches it, over PCIe.
    device: u64,
    bytes: usize,
    used: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Block {
    pub(super) cpu: usize,
    pub(super) device: u64,
}

pub(super) fn write_word(at: usize, value: u32) {
    // SAFETY: every caller writes inside a block from `DmaMemory`, which its creator
    // vouched for.
    unsafe { write_volatile(at as *mut u32, value) };
}

pub(super) fn read_word(at: usize) -> u32 {
    // SAFETY: as in `write_word`.
    unsafe { read_volatile(at as *const u32) }
}

pub(super) fn write_pointer(at: usize, value: u64) {
    write_word(at, (value & LOW_WORD_MASK) as u32);
    write_word(at + WORD, (value >> HIGH_WORD_SHIFT) as u32);
}

impl DmaMemory {
    /// `cpu` must be `bytes` of RAM nothing else uses, mapped uncached, which the
    /// controller reaches at `device`.
    pub const fn new(cpu: usize, device: u64, bytes: usize) -> Self {
        Self { cpu, device, bytes, used: 0 }
    }

    /// A zeroed piece of `bytes`, aligned to `alignment`, a power of two.
    pub(super) fn take(&mut self, bytes: usize, alignment: usize) -> Option<Block> {
        let start = self.used.next_multiple_of(alignment);
        let end = start.checked_add(bytes)?;
        if end > self.bytes {
            return None;
        }
        self.used = end;
        let block = Block { cpu: self.cpu + start, device: self.device + start as u64 };
        for offset in (0..bytes).step_by(WORD) {
            write_word(block.cpu + offset, 0);
        }
        Some(block)
    }
}
