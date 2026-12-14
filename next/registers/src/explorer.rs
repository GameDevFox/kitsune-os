//! The register explorer's cursor, on a bit of one of a device's registers, and what flipping
//! that bit writes. The kernel's scene reads the registers, draws them, and carries out what
//! this says to write.

use crate::{Access, Register};

const BITS: u32 = u32::BITS;

/// Where the cursor goes, as the D-pad or arrows say. The bits are drawn from 31 on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    Left,
    Right,
}

/// A write to carry out: `value` to the register at `offset` from the device's base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    pub offset: u64,
    pub value: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Explorer {
    pub registers: &'static [&'static Register],
    /// Which register the cursor's on, by its place in `registers`, and which bit.
    pub chosen: usize,
    pub bit: u32,
}

impl Explorer {
    /// On `registers`, the first's lowest bit.
    pub fn new(registers: &'static [&'static Register]) -> Self {
        Self { registers, chosen: 0, bit: 0 }
    }

    pub fn register(&self) -> &'static Register {
        self.registers[self.chosen]
    }

    /// Moves the cursor, stopping at the edges, as there are few enough that going round
    /// would only lose the way.
    pub fn moved(&mut self, way: Move) {
        match way {
            Move::Up => self.chosen = self.chosen.saturating_sub(1),
            Move::Down => self.chosen = (self.chosen + 1).min(self.registers.len() - 1),
            Move::Left => self.bit = (self.bit + 1).min(BITS - 1),
            Move::Right => self.bit = self.bit.saturating_sub(1),
        }
    }

    /// What flipping the cursor's bit writes, with the register reading `value`: that bit
    /// changed, for one that can be read; the bit alone, for one written to act; nothing for
    /// a read-only register or a reserved bit.
    pub fn flip(&self, value: u32) -> Option<Write> {
        let register = self.register();
        register.field_at(self.bit)?;
        let bit = 1 << self.bit;
        let value = match register.access {
            Access::ReadWrite => value ^ bit,
            Access::WriteOnly => bit,
            Access::ReadOnly => return None,
        };
        Some(Write { offset: register.offset, value })
    }
}
