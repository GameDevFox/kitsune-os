//! Copy bytes from one place to another, the two apart: either way round works here. The
//! overlapping copies after it, in `overlap`, are where that stops being true.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{random_data, MemoryCases, BYTE_VALUES};
use crate::pitfalls::Pitfall;
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

/// The source is at the start, the destination 8 bytes on, so both show.
const DESTINATION: u64 = 8;
const LONGEST: u64 = 8;
const SHOWN: usize = 16;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = DATA_ADDRESS + DESTINATION;
    inputs[2] = 1 + below(random, LONGEST);
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

/// x0, x1 and x2 as a copy's source, destination and count, as places in the data.
pub(crate) fn places(inputs: &Inputs) -> (usize, usize, usize) {
    let from = inputs[0].wrapping_sub(DATA_ADDRESS) as usize;
    let to = inputs[1].wrapping_sub(DATA_ADDRESS) as usize;
    let count = inputs[2] as usize;
    let fits = |start: usize| start.checked_add(count).is_some_and(|end| end <= crate::DATA_BYTES);
    if fits(from) && fits(to) { (from, to, count) } else { (0, 0, 0) }
}

/// As memmove does: right whichever way they overlap.
pub(crate) fn copied(inputs: &Inputs, started: &Data) -> Data {
    let (from, to, count) = places(inputs);
    let mut data = *started;
    data.copy_within(from..from + count, to);
    data
}

fn last_byte_missed(case: &CaseResult) -> bool {
    let (from, to, count) = places(&case.inputs);
    case.memory.is_some_and(|memory| {
        let mut short = memory.started;
        short.copy_within(from..from + count.saturating_sub(1), to);
        count > 0 && memory.ended == short
    })
}

const EDGE_CASES: [Inputs; 3] = [
    [DATA_ADDRESS, DATA_ADDRESS + DESTINATION, 8, 0, 0, 0, 0, 0],
    [DATA_ADDRESS, DATA_ADDRESS + DESTINATION, 1, 0, 0, 0, 0, 0],
    [DATA_ADDRESS, DATA_ADDRESS + DESTINATION, 5, 0, 0, 0, 0, 0],
];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[
        crate::memory::bytes(&[1, 2, 3, 4, 5, 6, 7, 8, 0xee, 0xee, 0xee, 0xee, 0xee, 0xee, 0xee, 0xee], 0xdd),
        crate::memory::bytes(&[0x2a, 0, 0, 0, 0, 0, 0, 0, 0xee], 0xdd),
        crate::memory::bytes(&[0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80], 0xee),
    ],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: Some(copied),
    answer: None,
    shown: |_| SHOWN,
};

pub static COPY: Level = Level {
    name: "copy",
    title: "Copy bytes",
    goal: "Copy the x2 bytes at x0 to x1.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Programs copy memory all the time!", b"Copy x2 bytes from the address in", b"x0 to the address in x1."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: ldrb w3, [x0], #1 loads a byte", b"and moves x0 on; strb w3, [x1], #1", b"stores it and moves x1 on."] },
    ],
    input_count: 3,
    starting: &[],
    compared: &[],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    memory: Some(&MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs,
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Embarrassed,
        mouth: Mouth::Pout,
        applies: |results| results.every_failure(last_byte_missed),
        says: |_, out| out.write_str("Nearly! The last byte never got copied: the loop stopped one early."),
    }],
};
