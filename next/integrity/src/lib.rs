//! Watches the kernel's own code and constants, which nothing should ever write, for
//! changes: something wrote over `.rodata` now and then on 2026-12-01, and was only seen
//! later in mangled output. See that item in `TODO.md`.
//!
//! Each 4 KB page has a sum, which `scripts/page-sums.py` works out from the built image
//! and writes into the kernel's table, so a change made while loading or booting shows too.
//! The kernel sums each page twice, as the CPU sees it and as RAM holds it, through the
//! uncached view, and whichever changes first says something about what wrote it: a stray
//! store from a core shows to the CPU first, and a device writing RAM shows in RAM first.
#![cfg_attr(not(test), no_std)]

pub const PAGE_BYTES: usize = 4096;
pub const WORD_BYTES: usize = 8;
/// What a slot in the table holds until `scripts/page-sums.py` fills it.
pub const UNFILLED: u64 = u64::MAX;

// FNV-1a's 64-bit constants.
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a, over 64-bit little-endian words rather than bytes, as reading uncached memory a
/// byte at a time is slow. `scripts/page-sums.py` must work it out the same way.
pub fn sum(words: impl IntoIterator<Item = u64>) -> u64 {
    words.into_iter().fold(FNV_OFFSET_BASIS, |sum, word| (sum ^ word).wrapping_mul(FNV_PRIME))
}

/// A page whose sums differ from what was expected, in either view or both.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Change {
    pub page: usize,
    pub seen_by_cpu: bool,
    pub in_ram: bool,
}

/// Each page's expected sum in each view, and the page to check next.
pub struct Watch<'a> {
    cpu: &'a mut [u64],
    ram: &'a mut [u64],
    next: usize,
}

impl<'a> Watch<'a> {
    /// Both views start from the same sums. They must be as long as each other.
    pub fn new(cpu: &'a mut [u64], ram: &'a mut [u64]) -> Self {
        assert_eq!(cpu.len(), ram.len(), "a sum for each page in each view");
        Self { cpu, ram, next: 0 }
    }

    pub fn pages(&self) -> usize {
        self.cpu.len()
    }

    /// The page to check next, taking each in turn.
    pub fn next_page(&mut self) -> usize {
        let page = self.next;
        self.next = (self.next + 1) % self.pages();
        page
    }

    /// Compares a page's sums with what was expected, then expects the new ones, so a
    /// change is reported once in each view: a store from a core can show to the CPU first,
    /// and in RAM only once its cache line is written back.
    pub fn check(&mut self, page: usize, seen_by_cpu: u64, in_ram: u64) -> Option<Change> {
        let change = Change { page, seen_by_cpu: self.cpu[page] != seen_by_cpu, in_ram: self.ram[page] != in_ram };
        self.cpu[page] = seen_by_cpu;
        self.ram[page] = in_ram;
        (change.seen_by_cpu || change.in_ram).then_some(change)
    }
}
