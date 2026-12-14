//! Copies whose two ranges overlap, the user's idea of 2026-12-11: a plain copy loop from the
//! front writes over bytes before it reads them when the destination is a little ahead, and
//! one from the back does when it's a little behind. Aki doesn't warn of it; the failure
//! teaches it, then the last level needs the program to look which way it overlaps, as
//! memmove does.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::copy::{copied, places};
use crate::memory::{bytes, random_data, MemoryCases, BYTE_VALUES};
use crate::pitfalls::Pitfall;
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

/// Both ranges fit in the 16 bytes shown: counts of 2 to 10, overlapping by 1 to count - 1.
const SHORTEST: u64 = 2;
const COUNTS: u64 = 9;
const SHOWN: usize = 16;

/// A copy of `count` bytes, the destination `ahead` of the source, or behind it.
fn overlapping(random: &mut dyn Random, ahead: bool) -> Inputs {
    let count = SHORTEST + below(random, COUNTS);
    let by = 1 + below(random, count - 1);
    let (from, to) = if ahead { (0, by) } else { (by, 0) };
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS + from;
    inputs[1] = DATA_ADDRESS + to;
    inputs[2] = count;
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

/// A byte at a time from the front, or from the back if not `forwards`.
fn naive(inputs: &Inputs, started: &Data, forwards: bool) -> Data {
    let (from, to, count) = places(inputs);
    let mut data = *started;
    for step in 0..count {
        let i = if forwards { step } else { count - 1 - step };
        data[to + i] = data[from + i];
    }
    data
}

fn ended_as(case: &CaseResult, forwards: bool) -> bool {
    case.memory.is_some_and(|memory| memory.ended == naive(&case.inputs, &memory.started, forwards))
}

/// Counting up, so which byte went where shows.
const COUNTING: Data = bytes(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16], 0xee);

const fn memory(edge: &'static [Data]) -> MemoryCases {
    MemoryCases { edge, random: |_, random| random_data(random, BYTE_VALUES), wanted: Some(copied), answer: None, shown: |_| SHOWN }
}

const fn copy(from: u64, to: u64, count: u64) -> Inputs {
    [DATA_ADDRESS + from, DATA_ADDRESS + to, count, 0, 0, 0, 0, 0]
}

/// The same introduction for all three, as the first copy's: they look like it.
const LINES: &[Line] = &[
    Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Another copy! x2 bytes from the", b"address in x0 to the address in x1."] },
    Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"You know how this goes by now...", b"don't you?"] },
];

const AHEAD_EDGES: [Inputs; 2] = [copy(0, 2, 8), copy(0, 1, 4)];
const BEHIND_EDGES: [Inputs; 2] = [copy(2, 0, 8), copy(1, 0, 4)];
const EITHER_EDGES: [Inputs; 3] = [copy(0, 3, 6), copy(3, 0, 6), copy(0, 8, 5)];

static AHEAD_MEMORY: MemoryCases = memory(&[COUNTING; 2]);
static BEHIND_MEMORY: MemoryCases = memory(&[COUNTING; 2]);
static EITHER_MEMORY: MemoryCases = memory(&[COUNTING; 3]);

pub static COPY_AHEAD: Level = Level {
    name: "copy-ahead",
    title: "Copy, overlapping ahead",
    goal: "Copy the x2 bytes at x0 to x1.",
    lines: LINES,
    input_count: 3,
    starting: &[],
    compared: &[],
    edge_cases: &AHEAD_EDGES,
    random_cases: RANDOM_CASES,
    memory: Some(&AHEAD_MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs: |random| overlapping(random, true),
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(|case| ended_as(case, true)),
        says: |_, out| {
            out.write_str("Gotcha! x1 is inside the bytes being copied, a little ahead of x0. Copying from the front wrote over bytes before they were read. When the copy runs ahead into itself, start from the tail.")
        },
    }],
};

pub static COPY_BEHIND: Level = Level {
    name: "copy-behind",
    title: "Copy, overlapping behind",
    goal: "Copy the x2 bytes at x0 to x1.",
    lines: LINES,
    input_count: 3,
    starting: &[],
    compared: &[],
    edge_cases: &BEHIND_EDGES,
    random_cases: RANDOM_CASES,
    memory: Some(&BEHIND_MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs: |random| overlapping(random, false),
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(|case| ended_as(case, false)),
        says: |_, out| {
            out.write_str("Gotcha again! This time x1 is a little behind x0, so starting from the tail wrote over bytes before they were read. Here, start from the head.")
        },
    }],
};

pub static COPY_EITHER: Level = Level {
    name: "copy-either",
    title: "Copy, overlapping either way",
    goal: "Copy the x2 bytes at x0 to x1, however they overlap.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"The last copy! This time x1 might", b"be ahead of x0, or behind it, or", b"well apart. Copy right every time."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: compare x1 with x0 first, and", b"pick which end to start from.", b"That's what C's memmove does!"] },
    ],
    input_count: 3,
    starting: &[],
    compared: &[],
    edge_cases: &EITHER_EDGES,
    random_cases: RANDOM_CASES,
    memory: Some(&EITHER_MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs: |random| {
        let ahead = below(random, 2) == 0;
        overlapping(random, ahead)
    },
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(|case| ended_as(case, true) || ended_as(case, false)),
        says: |_, out| out.write_str("Each direction works for only one kind of overlap. Compare x1 with x0 first: which way does it overlap?"),
    }],
};
