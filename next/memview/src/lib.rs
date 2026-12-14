//! The memory viewer, "The memory viewer" in `docs/vision.md`: bytes in memory, viewed and
//! edited as directly as the assembly editor shows instructions. Nothing is drawn or read
//! here, so it's tested on the host: the kernel's `scene/memory.rs` draws what `Layout` and
//! `cells` say, and reads and writes through `Memory`.
#![cfg_attr(not(test), no_std)]

pub mod cells;
pub mod instruction;
pub mod layout;
pub mod settings;
pub mod snapshot;
pub mod viewer;

/// Where the bytes shown are, from `first` up to but not including `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub first: u64,
    pub end: u64,
}

/// Whose addresses these are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// The Pi's own.
    Physical,
    /// The Den program's, through its page table: its code at 0, its memory at `0x8000`.
    Program,
}

/// How whoever opens the viewer sets it up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub space: Space,
    pub range: Range,
    /// Where the cursor starts, which is kept within `range`.
    pub start: u64,
    /// Whether bytes that can be written may be edited.
    pub edit: bool,
}

impl Config {
    /// The Den program's view, as the editor opens it: its code from 0, which the editor owns,
    /// so it's read-only here, then nothing, then its memory, which can be edited. The bounds
    /// are `den`'s, so the view follows if they change.
    pub fn program(start: u64) -> Self {
        Self { space: Space::Program, range: Range { first: den::PROGRAM, end: den::MEMORY_END }, start, edit: true }
    }
}

/// What an address in the Den program's view is.
pub fn program_kind(address: u64) -> Kind {
    let code = den::PROGRAM..den::PROGRAM + den::PROGRAM_BYTES as u64;
    match address {
        _ if code.contains(&address) => Kind::ReadOnly,
        den::MEMORY..den::MEMORY_END => Kind::Ram,
        _ => Kind::Nothing,
    }
}

/// What an address is, which decides its colour and whether it's read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Memory that can be read, and written if editing's on.
    Ram,
    /// Memory that can be read but not written here, such as a program's code, which the
    /// editor owns.
    ReadOnly,
    /// Nothing is there.
    Nothing,
}

/// The memory the viewer shows.
pub trait Memory {
    fn kind(&self, address: u64) -> Kind;
    /// The byte at `address`, if it can be read.
    fn read(&self, address: u64) -> Option<u8>;
    /// Writes `value` to `address`, returning whether it could.
    fn write(&mut self, address: u64, value: u8) -> bool;
}
