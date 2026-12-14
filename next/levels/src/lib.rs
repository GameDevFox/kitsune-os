//! Levels, as "Levels and skills" in `docs/vision.md` describes: what each asks, how Aki
//! introduces it, and how a learner's program is checked against it, fixed edge cases then
//! random ones, with hints for the mistakes it shows. Nothing here runs a program, so it's
//! tested on the host: `Check` says which case to run next, the kernel runs it in Den and
//! hands back how it went, and `Check` gives the verdict.
#![cfg_attr(not(test), no_std)]

mod absolute;
mod add;
mod binary;
mod bits;
mod check;
mod clamp;
mod copy;
mod collatz;
mod divide;
mod fill;
mod functions;
mod fibonacci;
mod gcd;
mod hardware;
mod masks;
pub mod memory;
mod negate;
mod overlap;
mod pick_byte;
mod power;
mod races;
mod recursion;
mod reverse;
mod shifts;
mod sign;
mod store;
mod strlen;
mod swap;
mod wait;
pub mod coach;
mod describe;
mod hex;
mod larger;
mod largest;
mod load;
mod lock;
pub mod lesson;
mod movz;
mod mul;
mod negative;
mod numbers;
pub mod words;
mod sub;
mod sum;
mod sum_list;
pub mod pitfalls;
pub mod progress;
pub mod spell;
pub mod typing;
pub mod worlds;
mod random;

pub use check::{Check, Ran, Verdict};
pub use describe::describe;
pub use pitfalls::{Pitfall, Results};
pub use memory::{Case, Data, MemoryCases, DATA_ADDRESS, DATA_BYTES};
pub use random::{below, Random, Seeded};

use den::gpio::Gpio;
use protocol::{Eyes, Mouth};

/// A case's inputs: x0 up, as a call's arguments are. Those a level doesn't use stay 0.
pub const INPUT_REGISTERS: usize = 8;
pub type Inputs = [u64; INPUT_REGISTERS];
/// The most registers a level compares, and what each should end as, in `compared`'s order.
pub const MOST_COMPARED: usize = 4;
pub type Answer = [u64; MOST_COMPARED];
/// Room for a level's goal, which the editor shows right of the program, to the screen's edge.
pub const GOAL_COLUMNS: usize = 58;
/// Room for a title in the Levels list, before the sets' tiles.
pub const TITLE_COLUMNS: usize = 28;
/// The default number of random cases, after the edge cases.
pub const RANDOM_CASES: usize = 10;

/// One thing Aki says, in her bubble's lines, with how she looks saying it.
pub struct Line {
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub text: &'static [&'static [u8]],
}

pub struct Level {
    /// Its permanent name, which progress and its program's file are kept under.
    pub name: &'static str,
    pub title: &'static str,
    /// What it asks, in one line, shown while the program's edited.
    pub goal: &'static str,
    pub lines: &'static [Line],
    /// How many registers, from x0, hold its inputs, as a failed case shows them.
    pub input_count: usize,
    /// The program it opens with.
    pub starting: &'static [u32],
    /// The registers checked once the program's finished.
    pub compared: &'static [usize],
    /// Cases always tried, first, to catch the mistakes that can be foreseen.
    pub edge_cases: &'static [Inputs],
    pub random_cases: usize,
    pub inputs: fn(&mut dyn Random) -> Inputs,
    /// What each compared register should end as.
    pub answer: fn(&Inputs) -> Answer,
    /// Its own, tried before the ones every level shares.
    pub pitfalls: &'static [Pitfall],
    /// The bytes each case puts in memory, and what they should end as, for a level that has
    /// any.
    pub memory: Option<&'static MemoryCases>,
    /// The most rows its program may have, for a level whose point a longer one would miss,
    /// as writing out a helper's code each time rather than calling it.
    pub most_rows: Option<usize>,
    /// How many threads its program runs as, each with its number in x1. With more than one,
    /// a check tries every schedule `den::threads` has, rather than random cases.
    pub threads: usize,
    /// What the hardware should end as, for a level that drives it.
    pub hardware: Option<&'static Hardware>,
}

/// A level's goal for the hardware: the GPIO, which Den gives a program in place of the real
/// one, as `den::gpio` says.
pub struct Hardware {
    /// What she wanted, in her words, as "the LED lit".
    pub wanted: &'static str,
    pub passed: fn(&Gpio) -> bool,
    /// How it ended, as "it was off".
    pub got: fn(&Gpio, &mut dyn core::fmt::Write) -> core::fmt::Result,
}

impl Level {
    /// Its first edge case, which stepping through starts with.
    pub fn first_case(&self) -> Option<Case> {
        let inputs = *self.edge_cases.first()?;
        Some(Case { inputs, data: self.memory.and_then(|memory| memory.edge.first().copied()) })
    }
}

/// A level done by hand: a device's registers in the register explorer, their bits flipped
/// until the hardware's as it wants, as "Hands-on levels" in `docs/vision.md` has it.
pub struct HandsOn {
    pub name: &'static str,
    pub title: &'static str,
    pub goal: &'static str,
    pub lines: &'static [Line],
    pub registers: &'static [&'static registers::Register],
    pub passed: fn(&Gpio) -> bool,
    /// What she says once it is.
    pub done: &'static str,
}

/// What the Levels list offers: a level with code to write, a lesson without, or a level done
/// by hand.
#[derive(Clone, Copy)]
pub enum Activity {
    Code(&'static Level),
    Lesson(&'static lesson::Lesson),
    Hands(&'static HandsOn),
}

impl Activity {
    /// Its permanent name, which progress is kept under.
    pub fn name(self) -> &'static str {
        match self {
            Activity::Code(level) => level.name,
            Activity::Lesson(lesson) => lesson.name,
            Activity::Hands(hands) => hands.name,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Activity::Code(level) => level.title,
            Activity::Lesson(lesson) => lesson.title,
            Activity::Hands(hands) => hands.title,
        }
    }
}

/// Every level and lesson, in the order they're listed: roughly the path "Lessons without
/// code" in `docs/vision.md` sketches, reading numbers before writing code, then each
/// instruction, then choosing, then looping.
pub static LEVELS: [Activity; 47] = [
    Activity::Lesson(&hex::HEX_LESSON),
    Activity::Lesson(&numbers::NUMBERS_LESSON),
    Activity::Lesson(&words::WORDS_LESSON),
    Activity::Lesson(&binary::BINARY_LESSON),
    Activity::Lesson(&negative::NEGATIVE_LESSON),
    Activity::Code(&movz::MOVZ),
    Activity::Code(&add::ADD),
    Activity::Code(&sub::SUB),
    Activity::Code(&mul::MUL),
    Activity::Code(&divide::DIVIDE),
    Activity::Code(&negate::NEGATE),
    Activity::Code(&shifts::SHIFTS),
    Activity::Code(&masks::MASKS),
    Activity::Code(&swap::SWAP),
    Activity::Code(&larger::LARGER),
    Activity::Code(&absolute::ABSOLUTE),
    Activity::Code(&clamp::CLAMP),
    Activity::Code(&sign::SIGN),
    Activity::Code(&sum::SUM),
    Activity::Code(&bits::BITS),
    Activity::Code(&power::POWER),
    Activity::Code(&gcd::GCD),
    Activity::Code(&fibonacci::FIBONACCI),
    Activity::Code(&collatz::COLLATZ),
    Activity::Code(&load::LOAD),
    Activity::Code(&store::STORE),
    Activity::Code(&pick_byte::PICK_BYTE),
    Activity::Code(&sum_list::SUM_LIST),
    Activity::Code(&largest::LARGEST),
    Activity::Code(&reverse::REVERSE),
    Activity::Code(&copy::COPY),
    Activity::Code(&fill::FILL),
    Activity::Code(&strlen::STRLEN),
    Activity::Code(&overlap::COPY_AHEAD),
    Activity::Code(&overlap::COPY_BEHIND),
    Activity::Code(&overlap::COPY_EITHER),
    Activity::Code(&functions::CALL),
    Activity::Code(&functions::SAVE_RETURN),
    Activity::Code(&recursion::RECURSION),
    Activity::Code(&races::TOGETHER),
    Activity::Code(&races::COUNT_TOGETHER),
    Activity::Code(&lock::LOCK_LEVEL),
    Activity::Code(&wait::WAIT),
    Activity::Hands(&hardware::LIGHT_BY_HAND),
    Activity::Hands(&hardware::BLINK_BY_HAND),
    Activity::Code(&hardware::LIGHT),
    Activity::Code(&hardware::BLINK_LEVEL),
];

/// The level with code with this permanent name.
pub fn by_name(name: &str) -> Option<&'static Level> {
    LEVELS.iter().find_map(|activity| match activity {
        Activity::Code(level) if level.name == name => Some(*level),
        _ => None,
    })
}

/// The place in `LEVELS` of the level or lesson with this permanent name.
pub fn place(name: &str) -> Option<usize> {
    LEVELS.iter().position(|activity| activity.name() == name)
}
