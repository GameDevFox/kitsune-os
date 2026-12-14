//! Reverse a list of bytes in place: two ends walking in, swapping as they go. Writing the
//! front from the back before saving it loses the front half.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, MemoryCases};
use crate::pitfalls::Pitfall;
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, DATA_BYTES, RANDOM_CASES};

/// Random lists are from 1 to 16 bytes, leaving the rest to catch a program that goes past.
const LONGEST_RANDOM: u64 = 16;
/// After an edge case's list, so writing past it shows.
const FILLER: u8 = 0xee;
const BYTE_VALUES: u64 = 0x100;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = 1 + below(random, LONGEST_RANDOM);
    inputs
}

fn random_bytes(_: &Inputs, random: &mut dyn Random) -> Data {
    let mut data = [0; DATA_BYTES];
    data.iter_mut().for_each(|byte| *byte = below(random, BYTE_VALUES) as u8);
    data
}

fn length(inputs: &Inputs) -> usize {
    (inputs[1] as usize).min(DATA_BYTES)
}

fn wanted(inputs: &Inputs, started: &Data) -> Data {
    let mut data = *started;
    data[..length(inputs)].reverse();
    data
}

/// x0 is the address, and nothing's compared: it's all in memory.
fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

/// The front half came out right and the back half unchanged.
fn front_lost(case: &CaseResult) -> bool {
    let Some(memory) = case.memory else { return false };
    let Some(wanted) = memory.wanted else { return false };
    let n = length(&case.inputs);
    let half = n / 2;
    n >= 2 && memory.ended[..half] == wanted[..half] && memory.ended[half..n] == memory.started[half..n]
}

fn past_the_end(case: &CaseResult) -> bool {
    let n = length(&case.inputs);
    case.memory.is_some_and(|memory| memory.ended[n..] != memory.started[n..])
}

/// Eight, one, an odd number whose middle stays, and two.
const EDGE_CASES: [Inputs; 4] = [
    [DATA_ADDRESS, 8, 0, 0, 0, 0, 0, 0],
    [DATA_ADDRESS, 1, 0, 0, 0, 0, 0, 0],
    [DATA_ADDRESS, 5, 0, 0, 0, 0, 0, 0],
    [DATA_ADDRESS, 2, 0, 0, 0, 0, 0, 0],
];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[1, 2, 3, 4, 5, 6, 7, 8], FILLER), bytes(&[0x2a], FILLER), bytes(&[0x10, 0x20, 0x30, 0x40, 0x50], FILLER), bytes(&[0xab, 0xcd], FILLER)],
    random: random_bytes,
    wanted: Some(wanted),
    answer: None,
    shown: |inputs| inputs[1] as usize,
};

pub static REVERSE: Level = Level {
    name: "reverse",
    title: "Reverse a list",
    goal: "Reverse the x1 bytes at x0, in place.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"x0 holds an address: where a list", b"of bytes starts. x1 says how many.", b"Turn the list back to front!"] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"1, 2, 3 becomes 3, 2, 1, right where", b"it is. Leave the bytes after the", b"list alone."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: ldrb w2, [x0] loads a byte, and", b"strb stores one. Keep an address at", b"each end, swap, and walk them in."] },
    ],
    input_count: 2,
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
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: |results| results.every_failure(front_lost),
            says: |_, out| out.write_str("The front half's right, but the back half never changed: the front bytes were written over before they reached the back. Save each byte before you write over it!"),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: |results| results.every_failure(past_the_end),
            says: |_, out| out.write_str("Bytes past the end of the list changed: x1 says how many there are."),
        },
    ],
};
