//! The bytes on the screen as last read. Refresh "once" means what's showing isn't read again
//! until asked: moving the cursor, changing a setting or pulling a trigger reads nothing, and
//! scrolling reads only the bytes coming onto the screen, the rest keeping the value they
//! were read with. A byte the viewer writes is read again, so the edit shows.

use crate::{Kind, Memory};

pub struct Snapshot<const N: usize> {
    first: u64,
    count: usize,
    bytes: [Option<u8>; N],
}

impl<const N: usize> Default for Snapshot<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Snapshot<N> {
    pub const fn new() -> Self {
        Self { first: 0, count: 0, bytes: [None; N] }
    }

    /// The bytes shown, from the first.
    pub fn bytes(&self) -> &[Option<u8>] {
        &self.bytes[..self.count]
    }

    fn index(&self, address: u64) -> Option<usize> {
        let offset = usize::try_from(address.checked_sub(self.first)?).ok()?;
        (offset < self.count).then_some(offset)
    }

    /// Shows `count` bytes from `first`, as many as fit, those already shown keeping their
    /// value unless `again`, and nothing at or past `end`. Returns whether anything shown
    /// changed, where it is included.
    pub fn update(&mut self, first: u64, count: usize, end: u64, again: bool, memory: &impl Memory) -> bool {
        let count = count.min(N);
        let old = Self { first: self.first, count: self.count, bytes: self.bytes };
        let mut changed = (first, count) != (self.first, self.count);
        for (index, slot) in self.bytes[..count].iter_mut().enumerate() {
            let address = first + index as u64;
            let kept = old.index(address).filter(|_| !again).map(|at| old.bytes[at]);
            let byte = kept.unwrap_or_else(|| if address < end { memory.read(address) } else { None });
            changed |= old.index(address).map(|at| old.bytes[at]) != Some(byte);
            *slot = byte;
        }
        (self.first, self.count) = (first, count);
        changed
    }

    /// Reads one byte again, if it's showing.
    pub fn reread(&mut self, address: u64, memory: &impl Memory) {
        if let Some(at) = self.index(address) {
            self.bytes[at] = memory.read(address);
        }
    }
}

/// The memory, with what's written to it read back into the snapshot, for the viewer to act on.
pub struct Writes<'a, M: Memory, const N: usize> {
    pub memory: &'a mut M,
    pub snapshot: &'a mut Snapshot<N>,
}

impl<M: Memory, const N: usize> Memory for Writes<'_, M, N> {
    fn kind(&self, address: u64) -> Kind {
        self.memory.kind(address)
    }

    fn read(&self, address: u64) -> Option<u8> {
        self.memory.read(address)
    }

    fn write(&mut self, address: u64, value: u8) -> bool {
        let written = self.memory.write(address, value);
        if written {
            self.snapshot.reread(address, self.memory);
        }
        written
    }
}
