//! A Broadcom chip's backplane: the bus inside it that joins its cores, the ARM, the radio
//! and their RAM, seen through SDIO function 1 a 32 KB window at a time. Function 1's own
//! registers, past the window, say where the window is. Its first core, ChipCommon, starts
//! with the chip's ID. The addresses are Plan 9's.

use sdio::extended::transfer;
use sdio::{read_byte, write_byte, Bus, Data, Error};

const BACKPLANE: u32 = 1;
/// The window's size, and the register whose 3 bytes give its address's bits 8 to 31.
const WINDOW_BYTES: u32 = 0x8000;
const WINDOW_ADDRESS: u32 = 0x1_000a;
const WINDOW_ADDRESS_BYTES: u32 = 3;
/// Where the backplane's cores start, ChipCommon first.
pub const CHIP_COMMON: u32 = 0x1800_0000;
const WORD_BYTES: u32 = 4;
/// In an address within the window, has the chip make 32-bit accesses on the backplane,
/// rather than a byte at a time, which its RAM and most registers need.
const ACCESS_32_BITS: u32 = 0x8000;
/// Function 1's block size, Plan 9's.
pub const BLOCK_BYTES: u16 = 64;

// ChipCommon's first word: the chip's ID, its revision and its package.
const ID_MASK: u32 = 0xffff;
const REVISION_SHIFT: u32 = 16;
const REVISION_MASK: u32 = 0xf;
const PACKAGE_SHIFT: u32 = 28;
const PACKAGE_MASK: u32 = 0xf;

/// Points the window at the 32 KB that holds `address`.
pub fn set_window(bus: &mut dyn Bus, address: u32) -> Result<(), Error> {
    for byte in 0..WINDOW_ADDRESS_BYTES {
        let value = (address >> ((byte + 1) * u8::BITS)) as u8;
        write_byte(bus, BACKPLANE, WINDOW_ADDRESS + byte, value)?;
    }
    Ok(())
}

/// Reads the word at backplane `address`, which the window must hold, a byte at a time,
/// lowest first.
pub fn read_word(bus: &mut dyn Bus, address: u32) -> Result<u32, Error> {
    let offset = address % WINDOW_BYTES;
    let mut word = 0;
    for byte in 0..WORD_BYTES {
        word |= u32::from(read_byte(bus, BACKPLANE, offset + byte)?) << (byte * u8::BITS);
    }
    Ok(word)
}

/// Which chip this is, as its ChipCommon says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    /// Its part number: `0x4345` for the 43455, the Pi 4's.
    pub id: u16,
    pub revision: u8,
    pub package: u8,
}

impl Chip {
    pub fn from_word(word: u32) -> Self {
        Self { id: (word & ID_MASK) as u16, revision: (word >> REVISION_SHIFT & REVISION_MASK) as u8, package: (word >> PACKAGE_SHIFT & PACKAGE_MASK) as u8 }
    }
}

/// Reads the chip's ID, leaving the window on ChipCommon.
pub fn chip(bus: &mut dyn Bus) -> Result<Chip, Error> {
    set_window(bus, CHIP_COMMON)?;
    read_word(bus, CHIP_COMMON).map(Chip::from_word)
}

/// The pieces `length` bytes at `address` take, each within one window: its address, and
/// where it starts and ends in the bytes.
pub fn pieces(address: u32, length: usize) -> impl Iterator<Item = (u32, core::ops::Range<usize>)> {
    let mut done = 0;
    core::iter::from_fn(move || {
        if done == length {
            return None;
        }
        let at = address + done as u32;
        let size = (WINDOW_BYTES - at % WINDOW_BYTES).min((length - done) as u32) as usize;
        let piece = (at, done..done + size);
        done += size;
        Some(piece)
    })
}

/// Reads `buffer`'s length from backplane `address` on, by CMD53, 32 bits at a time,
/// moving the window as it goes. It's left on the last piece.
pub fn read(bus: &mut dyn Bus, address: u32, buffer: &mut [u8]) -> Result<(), Error> {
    for (at, range) in pieces(address, buffer.len()) {
        set_window(bus, at)?;
        transfer(bus, BACKPLANE, (at % WINDOW_BYTES) | ACCESS_32_BITS, Data::Read(&mut buffer[range]), BLOCK_BYTES.into(), true)?;
    }
    Ok(())
}

/// Writes `data` to backplane `address` on, as `read` reads.
pub fn write(bus: &mut dyn Bus, address: u32, data: &[u8]) -> Result<(), Error> {
    for (at, range) in pieces(address, data.len()) {
        set_window(bus, at)?;
        transfer(bus, BACKPLANE, (at % WINDOW_BYTES) | ACCESS_32_BITS, Data::Write(&data[range]), BLOCK_BYTES.into(), true)?;
    }
    Ok(())
}

/// The 32-bit word at backplane `address`, read in one access, as registers want.
pub fn read_u32(bus: &mut dyn Bus, address: u32) -> Result<u32, Error> {
    let mut word = [0; WORD_BYTES as usize];
    read(bus, address, &mut word)?;
    Ok(u32::from_le_bytes(word))
}

/// Writes `value` to the 32-bit word at backplane `address`, in one access.
pub fn write_u32(bus: &mut dyn Bus, address: u32, value: u32) -> Result<(), Error> {
    write(bus, address, &value.to_le_bytes())
}
