//! Worlds and sets, as "Worlds, numbered as Mario's are" and "Sets cut across worlds" in
//! `docs/vision.md` describe, the user's design of 2026-12-13. A world is a run of `LEVELS`,
//! in order, so each level is numbered by its world and its place in it, as 2-3. A set is a
//! kind of skill; each world is one, and a level can count toward others too, listed in
//! `ALSO` by permanent name, so moving a level between worlds keeps them.

use core::ops::Range;

use crate::{place, LEVELS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    GettingAround,
    Numbers,
    Arithmetic,
    Bits,
    Choosing,
    Loops,
    Memory,
    Memory2,
    Functions,
    Races,
    Hardware,
}

/// Every set, in the order the legend shows them.
pub const SETS: [Set; 11] = [Set::GettingAround, Set::Numbers, Set::Arithmetic, Set::Bits, Set::Choosing, Set::Loops, Set::Memory, Set::Memory2, Set::Functions, Set::Races, Set::Hardware];

impl Set {
    pub const fn name(self) -> &'static str {
        match self {
            Set::GettingAround => "Getting around",
            Set::Numbers => "Numbers",
            Set::Arithmetic => "Arithmetic",
            Set::Bits => "Bits",
            Set::Choosing => "Choosing",
            Set::Loops => "Loops",
            Set::Memory => "Memory",
            Set::Memory2 => "Memory 2",
            Set::Functions => "Functions",
            Set::Races => "Race conditions",
            Set::Hardware => "Hardware",
        }
    }
}

pub struct World {
    /// What it teaches, which names it.
    pub set: Set,
    /// How many of `LEVELS` it takes, after the worlds before it.
    pub count: usize,
}

/// In order, numbered from 1 by their place here.
pub static WORLDS: [World; 10] = [
    World { set: Set::Numbers, count: 5 },
    World { set: Set::Arithmetic, count: 6 },
    World { set: Set::Bits, count: 3 },
    World { set: Set::Choosing, count: 4 },
    World { set: Set::Loops, count: 6 },
    World { set: Set::Memory, count: 6 },
    World { set: Set::Memory2, count: 6 },
    World { set: Set::Functions, count: 3 },
    World { set: Set::Races, count: 4 },
    World { set: Set::Hardware, count: 4 },
];

const fn total() -> usize {
    let mut total = 0;
    let mut world = 0;
    while world < WORLDS.len() {
        total += WORLDS[world].count;
        world += 1;
    }
    total
}

const _: () = assert!(total() == LEVELS.len(), "every level is in a world");

/// Sets a level counts toward besides its world's, by its permanent name.
pub static ALSO: [(&str, &[Set]); 19] = [
    ("numbers", &[Set::GettingAround]),
    ("words", &[Set::GettingAround]),
    ("binary", &[Set::Bits]),
    ("negate", &[Set::Numbers]),
    ("shifts", &[Set::Arithmetic]),
    ("absolute", &[Set::Numbers]),
    ("sign", &[Set::Numbers]),
    ("bits", &[Set::Bits]),
    ("power", &[Set::Arithmetic]),
    ("gcd", &[Set::Arithmetic]),
    ("sum-list", &[Set::Loops]),
    ("largest", &[Set::Choosing, Set::Loops]),
    ("reverse", &[Set::Loops]),
    ("fill", &[Set::Loops]),
    ("strlen", &[Set::Loops]),
    ("call", &[Set::Bits]),
    ("recursion", &[Set::Memory]),
    ("lock", &[Set::Memory]),
    ("light", &[Set::Bits]),
];

/// The world a level of `LEVELS` is in, and its place in that world, both from 0.
pub fn placed(level: usize) -> (usize, usize) {
    let mut start = 0;
    for (world, each) in WORLDS.iter().enumerate() {
        if level < start + each.count {
            return (world, level - start);
        }
        start += each.count;
    }
    // Past the end: the last world's last level, as `LEVELS` and `WORLDS` agree.
    let last = WORLDS.len() - 1;
    (last, WORLDS[last].count - 1)
}

/// The places in `LEVELS` of a world's levels.
pub fn levels_of(world: usize) -> Range<usize> {
    let start: usize = WORLDS[..world].iter().map(|each| each.count).sum();
    start..start + WORLDS[world].count
}

/// The sets a level of `LEVELS` counts toward besides its world's.
pub fn also(level: usize) -> &'static [Set] {
    ALSO.iter().find(|(name, _)| place(name) == Some(level)).map_or(&[], |&(_, sets)| sets)
}
