//! CMD53, many bytes at once: in byte mode, up to a block's worth, or in block mode, up to
//! 511 blocks of the size set for the function. A transfer is split as Plan 9's `ether4330`
//! splits it: as many blocks as it can, then the rest in bytes. Also the settings a transfer
//! needs, each function's block size and the bus's width.

use crate::{read_byte, write_byte, Bus, Command, Data, Error, Response, ADDRESS_MASK, ADDRESS_SHIFT, BYTE_MASK, ERROR_FLAGS, FLAGS_SHIFT, FUNCTION_SHIFT, WRITE};

pub const IO_RW_EXTENDED: Command = Command { index: 53, response: Response::Short { checked: true } };

const BLOCK_MODE: u32 = 1 << 27;
const INCREMENTING: u32 = 1 << 26;
/// A count is 9 bits, where 0 means 512 bytes in byte mode.
const COUNT_MASK: u32 = (1 << 9) - 1;
const MOST_BLOCKS: u32 = 511;

/// One CMD53's worth of a transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// Blocks rather than bytes.
    pub blocks: bool,
    /// How many blocks, or bytes.
    pub count: u32,
    pub bytes: usize,
}

/// The first chunk of `remaining` bytes, with `block_bytes` to a block.
pub fn chunk(remaining: usize, block_bytes: usize) -> Chunk {
    if remaining > block_bytes {
        let count = (remaining / block_bytes).min(MOST_BLOCKS as usize) as u32;
        Chunk { blocks: true, count, bytes: count as usize * block_bytes }
    } else {
        Chunk { blocks: false, count: remaining as u32, bytes: remaining }
    }
}

/// CMD53's argument for `chunk` of `function` at `address`, which moves on through the
/// function's space if `incrementing`, or stays put, as a FIFO's does.
pub fn argument(function: u32, address: u32, write: bool, chunk: Chunk, incrementing: bool) -> u32 {
    let write = if write { WRITE } else { 0 };
    let mode = if chunk.blocks { BLOCK_MODE } else { 0 };
    let incrementing = if incrementing { INCREMENTING } else { 0 };
    write | function << FUNCTION_SHIFT | mode | incrementing | (address & ADDRESS_MASK) << ADDRESS_SHIFT | chunk.count & COUNT_MASK
}

/// Moves `data` to or from `function` at `address`, in as few commands as it can.
pub fn transfer(bus: &mut dyn Bus, function: u32, address: u32, mut data: Data, block_bytes: usize, incrementing: bool) -> Result<(), Error> {
    let mut done = 0;
    let length = match &data {
        Data::Read(buffer) => buffer.len(),
        Data::Write(buffer) => buffer.len(),
    };
    while done < length {
        let chunk = chunk(length - done, block_bytes);
        let at = if incrementing { address + done as u32 } else { address };
        let (piece, write) = match &mut data {
            Data::Read(buffer) => (Data::Read(&mut buffer[done..done + chunk.bytes]), false),
            Data::Write(buffer) => (Data::Write(&buffer[done..done + chunk.bytes]), true),
        };
        let (size, blocks) = if chunk.blocks { (block_bytes, chunk.count) } else { (chunk.bytes, 1) };
        let answer = bus.send_data(IO_RW_EXTENDED, argument(function, at, write, chunk, incrementing), piece, size, blocks)?;
        let flags = (answer >> FLAGS_SHIFT & BYTE_MASK) as u8;
        if flags & ERROR_FLAGS != 0 {
            return Err(Error::Flags(flags));
        }
        done += chunk.bytes;
    }
    Ok(())
}

/// Where each function's registers start in function 0's space, and its block size there.
const FUNCTION_REGISTERS: u32 = 0x100;
const BLOCK_SIZE: u32 = 0x10;

/// Sets `function`'s block size for block mode, 2 bytes, lowest first.
pub fn set_block_size(bus: &mut dyn Bus, function: u32, bytes: u16) -> Result<(), Error> {
    let at = function * FUNCTION_REGISTERS + BLOCK_SIZE;
    let [low, high] = bytes.to_le_bytes();
    write_byte(bus, 0, at, low)?;
    write_byte(bus, 0, at + 1, high)?;
    Ok(())
}

/// The CCCR's bus interface control, whose low 2 bits are the bus's width: 4 bits is 0b10.
const BUS_INTERFACE: u32 = 0x07;
const WIDTH_MASK: u8 = 0b11;
const FOUR_BITS: u8 = 0b10;

/// Has the card use all 4 data lines, keeping the register's other bits. The controller
/// must switch too.
pub fn use_four_bits(bus: &mut dyn Bus) -> Result<(), Error> {
    let control = read_byte(bus, 0, BUS_INTERFACE)?;
    write_byte(bus, 0, BUS_INTERFACE, control & !WIDTH_MASK | FOUR_BITS)?;
    Ok(())
}
