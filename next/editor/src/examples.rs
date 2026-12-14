//! The example programs, listed beside the user's own on the Programs list: each small, to
//! show one idea, and to try running. Opening one makes a copy, so the example itself never
//! changes. Their order is their place on the list, and their left trigger codes come from
//! it, so a new one goes at the end.
//!
//! Also the left trigger's codes for the whole list: a row of the user's programs has A, B,
//! X or Y second, as the editor's rows do, and an example a direction.

pub use actions::codes::Codes;
use actions::codes::{two, BUTTONS};
use gip::Button;

use crate::programs::Name;

pub struct Example {
    /// Its name, which a copy takes.
    pub name: &'static str,
    /// What it shows, in a line.
    pub about: &'static str,
    pub words: &'static [u32],
}

pub const EXAMPLES: [Example; 10] = [
    Example { name: "add", about: "Adds two numbers: x0 ends as 42", words: &[0xd2800500, 0x91000800] },
    Example { name: "copy", about: "Copies a register: mov is really orr", words: &[0xd28000e0, 0xaa0003e1] },
    Example { name: "big-number", about: "Builds 0xdeadbeef 16 bits at a time", words: &[0xd297dde0, 0xf2bbd5a0] },
    Example { name: "memory", about: "Stores a number, then loads it back", words: &[0xd2900001, 0xd28000e0, 0xf9000020, 0xf9400022] },
    Example { name: "count-up", about: "Counts to 10 in x0, then stops", words: &[0xd2800000, 0x91000400, 0xf1002801, 0x54ffffc1] },
    Example { name: "count-down", about: "Counts x0 down to 0: see the Z flag", words: &[0xd2800140, 0xf1000400, 0x54ffffe1] },
    Example { name: "call", about: "Calls a function twice: 5 + 10 + 10", words: &[0xd28000a0, 0x94000003, 0x94000002, 0xd4000001, 0x91002800, 0xd65f03c0] },
    Example {
        name: "stack",
        about: "Saves x30 on the stack around a call",
        words: &[0xd10043ff, 0xf90003fe, 0xd2800020, 0x94000004, 0xf94003fe, 0x910043ff, 0xd65f03c0, 0x91000400, 0xd65f03c0],
    },
    Example { name: "forever", about: "Never stops, until you stop it", words: &[0x91000400, 0x17ffffff] },
    Example { name: "off-limits", about: "Reads the kernel's memory, and is stopped", words: &[0xd2a00101, 0xf9400020] },
];

/// Second buttons: A, B, X and Y for a program, the directions for an example.
const SECONDS: usize = 4;
/// How many of each can have a code.
pub const MOST: usize = BUTTONS.len() * SECONDS;
const _: () = assert!(EXAMPLES.len() <= MOST);

/// What a code opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The row of the user's this far down the screen, "New program" included.
    Line(usize),
    Example(usize),
}

/// The codes, with `showing` rows of the user's on the screen, and the examples' if
/// `examples`.
pub fn codes(showing: usize, examples: bool) -> Codes {
    let mut seconds = [0u8; BUTTONS.len()];
    for line in 0..showing.min(MOST) {
        seconds[line / SECONDS] |= 1 << (line % SECONDS);
    }
    for example in 0..EXAMPLES.len() * usize::from(examples) {
        seconds[example / SECONDS] |= 1 << (SECONDS + example % SECONDS);
    }
    Codes::Two(seconds)
}

/// Where a code goes, if it's one of these. Whether that row is showing is the caller's to know.
pub fn at(code: u8) -> Option<Spot> {
    let (first, second) = (usize::from(code) / BUTTONS.len(), usize::from(code) % BUTTONS.len());
    if first >= BUTTONS.len() {
        return None;
    }
    if second < SECONDS {
        return Some(Spot::Line(first * SECONDS + second));
    }
    let example = first * SECONDS + second - SECONDS;
    (example < EXAMPLES.len()).then_some(Spot::Example(example))
}

/// A spot's code, which must be one `codes` gives.
pub fn buttons(spot: Spot) -> [Button; 2] {
    let (index, offset) = match spot {
        Spot::Line(line) => (line, 0),
        Spot::Example(example) => (example, SECONDS),
    };
    [BUTTONS[index / SECONDS], BUTTONS[offset + index % SECONDS]]
}

/// The place of a spot's first button.
pub fn first(spot: Spot) -> usize {
    match spot {
        Spot::Line(index) | Spot::Example(index) => index / SECONDS,
    }
}

/// A spot's code number.
pub fn code(spot: Spot) -> u8 {
    let [first, second] = buttons(spot).map(|button| BUTTONS.iter().position(|&code| code == button).unwrap_or(0));
    two(first, second)
}

/// The name for a copy of `example`: its own, or with the first number from 2 that's free.
pub fn copy_name(example: &Example, names: &[Name]) -> Option<Name> {
    let taken = |name: &Name| names.contains(name);
    let plain = Name::numbered(example.name.as_bytes(), None)?;
    if !taken(&plain) {
        return Some(plain);
    }
    (2..).map(|number| Name::numbered(example.name.as_bytes(), Some(number))).find(|name| name.is_none_or(|name| !taken(&name)))?
}
