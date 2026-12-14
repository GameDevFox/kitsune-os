//! Add up a list of bytes: a loop with a load in it, walking an address along. Memory's only
//! read, so it's shown but nothing's wanted of it.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, MemoryCases};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, DATA_BYTES, RANDOM_CASES};

const LONGEST_RANDOM: u64 = 16;
/// Random bytes stay small, so sums are easy to check.
const LARGEST_BYTE: u64 = 100;
const FILLER: u8 = 0x11;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = 1 + below(random, LONGEST_RANDOM);
    inputs
}

fn random_bytes(_: &Inputs, random: &mut dyn Random) -> Data {
    let mut data = [0; DATA_BYTES];
    data.iter_mut().for_each(|byte| *byte = below(random, LARGEST_BYTE) as u8);
    data
}

fn sum(data: &Data, count: usize) -> u64 {
    data[..count.min(DATA_BYTES)].iter().map(|&byte| u64::from(byte)).sum()
}

/// Never used: the answer needs the bytes, so `answer_from_bytes` stands in for it.
fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn answer_from_bytes(inputs: &Inputs, data: &Data) -> Answer {
    [sum(data, inputs[1] as usize), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn started(case: &CaseResult) -> Data {
    case.memory.map_or([0; DATA_BYTES], |memory| memory.started)
}

fn one_short(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[1] > 0 && got(results, case) == Some(sum(&started(case), case.inputs[1] as usize - 1)))
}

fn address_added(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(sum(&started(case), case.inputs[1] as usize) + DATA_ADDRESS))
}

const EDGE_CASES: [Inputs; 3] = [[DATA_ADDRESS, 4, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 1, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 8, 0, 0, 0, 0, 0, 0]];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[1, 2, 3, 4], FILLER), bytes(&[42], FILLER), bytes(&[0xff; 8], FILLER)],
    random: random_bytes,
    wanted: None,
    answer: Some(answer_from_bytes),
    shown: |inputs| inputs[1] as usize,
};

pub static SUM_LIST: Level = Level {
    name: "sum-list",
    title: "Add up a list",
    goal: "Add up the x1 bytes at x0, and leave the total in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"x0 holds an address: where a list", b"of bytes starts. x1 says how many.", b"Add them all up, into x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: ldrb w2, [x0], #1 loads a byte", b"and moves x0 on by one, ready for", b"the next. Keep the total elsewhere!"] },
    ],
    input_count: 2,
    starting: &[],
    compared: &[0],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    memory: Some(&MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs,
    answer,
    pitfalls: &[
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: one_short, says: |_, out| out.write_str("Nearly! The last byte never got added.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: address_added,
            says: |_, out| out.write_str("The total's too big by 0x8000: that's x0's address, added in. Start the total at 0, in another register."),
        },
    ],
};
