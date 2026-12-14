//! Where the viewer's bytes come from, by the space it was opened on: the Den program's
//! pages, or the kernel's own memory, read where it runs.

use core::ptr::{addr_of, read_volatile};

use memview::viewer::Landmark;
use memview::{Config, Kind, Memory, Range, Space};

use crate::scene::title;
use crate::{console, heartbeat, input, interrupts, text};

use crate::den::ProgramMemory;

pub enum Source {
    Program(ProgramMemory),
    /// The kernel's memory, which can only be looked at.
    Kernel(Range),
}

impl Source {
    pub fn for_config(config: &Config) -> Self {
        match config.space {
            Space::Program => Source::Program(ProgramMemory),
            Space::Physical => Source::Kernel(config.range),
        }
    }
}

extern "C" {
    static __text_start: u8;
    static __bss_end: u8;
    static exception_vectors: u8;
}

/// The kernel's places for Left Left, chosen on 2026-12-11: four that stay still and teach,
/// then four that change while you watch. Each address comes from the thing itself, so the
/// list follows the kernel from build to build.
pub fn kernel_landmarks() -> [Landmark; 8] {
    let place = |name, address| Landmark { name, address };
    [
        place("start: the first instruction the Pi runs", addr_of!(__text_start) as u64),
        place("exception vectors: interrupts and faults", addr_of!(exception_vectors) as u64),
        place("font: every character, 16x30", text::font_address()),
        place("title text", title::TITLE.as_ptr() as u64),
        place("ticks: 100 a second (live)", interrupts::ticks_address()),
        place("controller: its last report (live)", input::pad_address()),
        place("heartbeat: the LED, on or off (live)", heartbeat::lit_address()),
        place("console history: try ASCII (live)", console::history_address()),
    ]
}

/// The viewer on the kernel, from its first instruction through its constants to the end of
/// its variables, which change as it runs, so live refresh shows them changing. All of it is
/// mapped RAM, so reading it, live, has no effect on anything.
pub fn kernel() -> Config {
    let (first, end) = (addr_of!(__text_start) as u64, addr_of!(__bss_end) as u64);
    Config { space: Space::Physical, range: Range { first, end }, start: first, edit: false }
}

impl Memory for Source {
    fn kind(&self, address: u64) -> Kind {
        match self {
            Source::Program(program) => program.kind(address),
            Source::Kernel(range) if (range.first..range.end).contains(&address) => Kind::ReadOnly,
            Source::Kernel(_) => Kind::Nothing,
        }
    }

    fn read(&self, address: u64) -> Option<u8> {
        match self {
            Source::Program(program) => program.read(address),
            Source::Kernel(_) if self.kind(address) == Kind::ReadOnly => {
                // SAFETY: inside the kernel's memory, which is mapped and never unmapped.
                Some(unsafe { read_volatile(address as *const u8) })
            }
            Source::Kernel(_) => None,
        }
    }

    fn write(&mut self, address: u64, value: u8) -> bool {
        match self {
            Source::Program(program) => program.write(address, value),
            Source::Kernel(_) => false,
        }
    }
}
