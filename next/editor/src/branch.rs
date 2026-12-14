//! Where branches land, and where `adr` and `adrp` point: each holds a distance from itself,
//! and people want to know where to.

use core::fmt::{self, Write};

use aarch64::{address_unit, decode, Operand};

use crate::INSTRUCTION_BYTES;

/// The address `word`, at `address`, jumps to or makes, or `None` if it holds no distance:
/// counted from its own address, or for `adrp` from the start of its page.
pub fn landing(word: u32, address: i64) -> Option<i64> {
    let (form, values) = decode(word)?;
    form.operands.iter().zip(values).find_map(|(operand, value)| match *operand {
        Operand::Offset { .. } => Some(address + value),
        Operand::Address { page, .. } => Some(address - address.rem_euclid(address_unit(page)) + value),
        _ => None,
    })
}

/// Where `word` at row `index` lands, as `landing`, with addresses counted from the program's
/// start, which is on a page. It may be outside the program.
pub fn target(word: u32, index: usize) -> Option<i64> {
    landing(word, index as i64 * INSTRUCTION_BYTES)
}

/// Writes an address as a program's rows show theirs, or after a `-` if it's before the start.
pub fn write_address(address: i64, out: &mut impl Write) -> fmt::Result {
    let sign = if address < 0 { "-" } else { "" };
    write!(out, "{sign}{:04x}", address.unsigned_abs())
}
