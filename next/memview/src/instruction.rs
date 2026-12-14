//! The instruction the cursor is in, the user's idea on 2026-12-11: the aligned four bytes
//! around it, as the CPU would read them, written as assembly when it's a form Kitsune knows,
//! or as its mnemonic alone when it's an encoding Kitsune only recognizes.
//! From the bytes on the screen, so it agrees with what's shown when refresh is once.

use core::fmt::Write;

use aarch64::{decode, recognize};
use editor::{branch, write_word};

const WORD_BYTES: u64 = 4;

/// The aligned address of the word `cursor` is in, and the word, little-endian as the CPU
/// reads it, or `None` if any of its bytes isn't `shown`.
pub fn word_at(cursor: u64, shown: impl Fn(u64) -> Option<u8>) -> Option<(u64, u32)> {
    let address = cursor - cursor % WORD_BYTES;
    let mut bytes = [0; WORD_BYTES as usize];
    for (offset, byte) in (0..).zip(bytes.iter_mut()) {
        *byte = shown(address + offset)?;
    }
    Some((address, u32::from_le_bytes(bytes)))
}

/// How far Kitsune knows a word: see `aarch64/src/recognized.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// One of its forms, with every operand.
    Read,
    /// An encoding the Pi has, known by its mnemonic alone.
    Recognized,
    /// Not an instruction on the Pi.
    Not,
}

/// Writes `word`, at `address`, as assembly, with where a branch lands or the address `adr`
/// makes; or only its mnemonic, as `fmadd ...`, if Kitsune recognizes it without reading it;
/// or nothing, if it isn't an instruction. Returns which.
pub fn write(word: u32, address: u64, out: &mut impl Write) -> Tier {
    if decode(word).is_none() {
        let Some(encoding) = recognize(word) else { return Tier::Not };
        let _ = write!(out, "{} ...", encoding.mnemonic());
        return Tier::Recognized;
    }
    let _ = write_word(word, out);
    if let Some(landing) = branch::landing(word, address as i64) {
        let _ = write!(out, " -> {:#x}", landing as u64);
    }
    Tier::Read
}
