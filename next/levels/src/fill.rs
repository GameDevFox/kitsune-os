//! Fill memory with one byte: a store in a loop, memset.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, random_data, MemoryCases, BYTE_VALUES};
use crate::pitfalls::Pitfall;
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

const LONGEST_RANDOM: u64 = 15;
const FILLER: u8 = 0xee;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = 1 + below(random, LONGEST_RANDOM);
    inputs[2] = below(random, BYTE_VALUES);
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn count(inputs: &Inputs) -> usize {
    (inputs[1] as usize).min(crate::DATA_BYTES)
}

fn wanted(inputs: &Inputs, started: &Data) -> Data {
    let mut data = *started;
    data[..count(inputs)].fill(inputs[2] as u8);
    data
}

fn one_short(case: &CaseResult) -> bool {
    let n = count(&case.inputs);
    case.memory.is_some_and(|memory| {
        let mut short = memory.started;
        short[..n.saturating_sub(1)].fill(case.inputs[2] as u8);
        n > 0 && memory.ended == short
    })
}

fn past_the_end(case: &CaseResult) -> bool {
    let n = count(&case.inputs);
    case.memory.is_some_and(|memory| memory.wanted.is_some_and(|wanted| memory.ended[..n] == wanted[..n]) && memory.ended[n..] != memory.started[n..])
}

const EDGE_CASES: [Inputs; 3] = [[DATA_ADDRESS, 4, 0x2a, 0, 0, 0, 0, 0], [DATA_ADDRESS, 1, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 15, 0xff, 0, 0, 0, 0, 0]];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[], FILLER), bytes(&[], FILLER), bytes(&[], FILLER)],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: Some(wanted),
    answer: None,
    shown: |inputs| count(inputs) + 1,
};

pub static FILL: Level = Level {
    name: "fill",
    title: "Fill memory",
    goal: "Set the x1 bytes at x0 to x2.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Clearing the table! Set each of the", b"x1 bytes at x0 to the byte in x2."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: strb w2, [x0], #1 stores x2's", b"lowest byte and moves x0 on. Count", b"x1 down as you go."] },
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
    pitfalls: &[
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: |results| results.every_failure(one_short), says: |_, out| out.write_str("Nearly! The last byte never got set: the loop stopped one early.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: |results| results.every_failure(past_the_end), says: |_, out| out.write_str("Bytes past the end changed too: x1 says how many to set.") },
    ],
};
