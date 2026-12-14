//! Den, the safe way to run a learner's program, in "Running what's built" in
//! `docs/vision.md`: in user mode, with only its own memory. This is where that memory is, how
//! a program starts, and why it stopped, read from what the CPU says. Nothing here runs one,
//! so it's tested on the host; the kernel's `den.rs` does.
#![cfg_attr(not(test), no_std)]

use core::fmt::{self, Write};

pub mod device;
pub mod exclusive;
pub mod gpio;
pub mod threads;

/// The program is at address 0, so a row's address in the editor is the one it runs at. It
/// can be read, and run, but not written.
pub const PROGRAM: u64 = 0;
pub const PROGRAM_BYTES: usize = 4096;
/// Memory that's the program's to use, all 0 at first. One `movz` makes its address.
pub const MEMORY: u64 = 0x8000;
pub const MEMORY_BYTES: usize = 0x4000;
pub const MEMORY_END: u64 = MEMORY + MEMORY_BYTES as u64;
/// Everything a program has is below this, and nothing else is.
pub const WINDOW_END: u64 = 0x1_0000;

const INSTRUCTION_BYTES: u64 = 4;
pub const GENERAL_REGISTERS: usize = 31;
/// Where `bl` leaves the way back, and `ret` goes by default.
pub const LINK_REGISTER: usize = 30;

/// `SPSR_EL1` for user mode: interrupts let in, as they're how Kitsune gets the core back, and
/// debug, `SError` and FIQ masked. The flags are its top four bits.
const USER_MODE: u64 = 0b1101 << 6;
const FLAGS: [(u32, u8); 4] = [(31, b'N'), (30, b'Z'), (29, b'C'), (28, b'V')];

/// What a program sees of the CPU, and can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Registers {
    pub x: [u64; GENERAL_REGISTERS],
    pub sp: u64,
    /// The instruction to run next, or that couldn't be.
    pub pc: u64,
    /// The flags, with the mode, as `SPSR_EL1` has them.
    pub status: u64,
}

impl Registers {
    /// How a program of `rows` instructions starts: all 0, but for the stack pointer, at the
    /// top of its memory, and the link register, so that returning from the program ends it.
    pub const fn start(rows: usize) -> Self {
        let mut x = [0; GENERAL_REGISTERS];
        x[LINK_REGISTER] = end(rows);
        Self { x, sp: MEMORY_END, pc: PROGRAM, status: USER_MODE }
    }

    /// Each flag's letter, and whether it's set.
    pub fn flags(&self) -> [(u8, bool); 4] {
        FLAGS.map(|(bit, letter)| (letter, self.status >> bit & 1 != 0))
    }
}

/// The address just past a program's last instruction, where it finishes.
pub const fn end(rows: usize) -> u64 {
    PROGRAM + rows as u64 * INSTRUCTION_BYTES
}

/// The row an address is in, if it's one of the program's.
fn row_at(address: u64, rows: usize) -> Option<usize> {
    (PROGRAM..end(rows)).contains(&address).then_some(((address - PROGRAM) / INSTRUCTION_BYTES) as usize)
}

/// Why a program stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It ran past its last row, or returned.
    ReachedEnd,
    /// It reached `svc`, with this number.
    Call(u16),
    /// It was asked to stop.
    Asked,
    Read { address: u64 },
    Wrote { address: u64 },
    /// It went somewhere that isn't one of its instructions.
    WentTo { address: u64 },
    /// An instruction that user mode can't use, or that isn't one.
    NotAllowed,
    /// Anything else, by the CPU's number for it, `ESR_EL1`'s exception class.
    Other { class: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub why: Why,
    /// The row it was on, if it was on one.
    pub row: Option<usize>,
}

// `ESR_EL1`: the class of exception, and details that depend on it.
const CLASS_SHIFT: u64 = 26;
const CLASS_MASK: u64 = 0x3F;
const CALL_NUMBER_MASK: u64 = 0xFFFF;
/// In a data abort's details: it was writing.
const WROTE: u64 = 1 << 6;

// Classes, from the Arm Architecture Reference Manual's `ESR_EL1`.
const UNKNOWN: u64 = 0x00;
const WAIT: u64 = 0x01;
const FLOATING_POINT: u64 = 0x07;
const SUPERVISOR_CALL: u64 = 0x15;
const SYSTEM_REGISTER: u64 = 0x18;
const INSTRUCTION_ABORT: u64 = 0x20;
const PC_ALIGNMENT: u64 = 0x22;
const DATA_ABORT: u64 = 0x24;
/// A software step, from a lower level: one instruction ran.
const SOFTWARE_STEP: u64 = 0x32;

impl Stopped {
    /// Why a program of `rows` stopped with a synchronous exception: `cause` is `ESR_EL1`,
    /// `address` `FAR_EL1`, and `pc` `ELR_EL1`.
    pub fn from_exception(cause: u64, address: u64, pc: u64, rows: usize) -> Self {
        let class = cause >> CLASS_SHIFT & CLASS_MASK;
        let why = match class {
            // The CPU has already moved on from the call.
            SUPERVISOR_CALL => return Self { why: Why::Call((cause & CALL_NUMBER_MASK) as u16), row: row_at(pc.wrapping_sub(INSTRUCTION_BYTES), rows) },
            // What follows the program is 0, which isn't an instruction, or the end of its page.
            UNKNOWN | INSTRUCTION_ABORT if pc == end(rows) => Why::ReachedEnd,
            INSTRUCTION_ABORT | PC_ALIGNMENT => Why::WentTo { address: pc },
            UNKNOWN if row_at(pc, rows).is_none() => Why::WentTo { address: pc },
            UNKNOWN | WAIT | FLOATING_POINT | SYSTEM_REGISTER => Why::NotAllowed,
            DATA_ABORT if cause & WROTE != 0 => Why::Wrote { address },
            DATA_ABORT => Why::Read { address },
            class => Why::Other { class },
        };
        // A bad address to run from is inside the program when it isn't a whole instruction's.
        let row = if matches!(why, Why::WentTo { .. }) { None } else { row_at(pc, rows) };
        Self { why, row }
    }

    /// What a step that ended in an exception came to: `None` if it ran its one instruction
    /// and can go on, as `from_exception` says otherwise. Stepping onto the program's end
    /// finishes it, rather than waiting for one more step to find nothing there.
    pub fn after_step(cause: u64, address: u64, pc: u64, rows: usize) -> Option<Self> {
        if cause >> CLASS_SHIFT & CLASS_MASK != SOFTWARE_STEP {
            return Some(Self::from_exception(cause, address, pc, rows));
        }
        (pc == end(rows)).then_some(Self { why: Why::ReachedEnd, row: None })
    }

    /// Stopped from outside, about to run what's at `pc`.
    pub fn asked(pc: u64, rows: usize) -> Self {
        Self { why: Why::Asked, row: row_at(pc, rows) }
    }

    /// Whether it did something it couldn't, rather than finishing or being stopped.
    pub fn failed(&self) -> bool {
        !matches!(self.why, Why::ReachedEnd | Why::Call(_) | Why::Asked)
    }

    /// In a few words.
    pub fn heading(&self) -> &'static str {
        match self.why {
            Why::ReachedEnd | Why::Call(_) => "Finished",
            Why::Asked => "You stopped it",
            _ => "It couldn't go on",
        }
    }

    /// The rest, in a sentence.
    pub fn explain(&self, out: &mut impl Write) -> fmt::Result {
        match self.why {
            Why::ReachedEnd => out.write_str("It got to the end."),
            Why::Call(number) => write!(out, "It got to svc #{number}{}.", At(self.row)),
            Why::Asked => write!(out, "It was{}.", Next(self.row)),
            Why::Read { address } => write!(out, "It read {address:#x}{}, but {Own}.", At(self.row)),
            Why::Wrote { address } if address < PROGRAM_BYTES as u64 => write!(out, "It wrote to {address:#x}{}, in the program itself, but {Own}.", At(self.row)),
            Why::Wrote { address } => write!(out, "It wrote to {address:#x}{}, but {Own}.", At(self.row)),
            Why::WentTo { address } => write!(out, "It went to {address:#x}, which isn't one of its rows."),
            Why::NotAllowed => write!(out, "Programs can't use the instruction{}.", At(self.row)),
            Why::Other { class } => write!(out, "The CPU stopped it{}, for reason {class:#x}.", At(self.row)),
        }
    }
}

/// " at 0010", as the editor writes a row's address, or nothing if it wasn't on one.
struct At(Option<usize>);

impl fmt::Display for At {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        self.0.map_or(Ok(()), |row| write!(formatter, " at {:04x}", end(row)))
    }
}

/// Where its memory is, as someone who's just missed it needs to know.
struct Own;

impl fmt::Display for Own {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "its memory is {MEMORY:#x} to {:#x}", MEMORY_END - 1)
    }
}

struct Next(Option<usize>);

impl fmt::Display for Next {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self.0 {
            Some(row) => write!(formatter, " about to run {:04x}", end(row)),
            None => formatter.write_str(" between rows"),
        }
    }
}
