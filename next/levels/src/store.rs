//! Store a number in memory: the first str, writing all 8 bytes, lowest first.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, random_data, MemoryCases, BYTE_VALUES};
use crate::pitfalls::Pitfall;
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

const FILLER: u8 = 0xee;
const WORD_BYTES: usize = 8;
/// Random numbers to store are 16 bits, to be easy to read.
const LARGEST_RANDOM: u64 = 0x1_0000;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn wanted(inputs: &Inputs, started: &Data) -> Data {
    let mut data = *started;
    data[..WORD_BYTES].copy_from_slice(&inputs[1].to_le_bytes());
    data
}

fn one_byte(case: &CaseResult) -> bool {
    case.memory.is_some_and(|memory| memory.ended[0] == case.inputs[1] as u8 && memory.ended[1..] == memory.started[1..])
}

fn address(case: &CaseResult) -> bool {
    case.memory.is_some_and(|memory| memory.ended[..WORD_BYTES] == DATA_ADDRESS.to_le_bytes())
}

const EDGE_CASES: [Inputs; 2] = [[DATA_ADDRESS, 42, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 0x1122_3344_5566_7788, 0, 0, 0, 0, 0, 0]];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[], FILLER), bytes(&[], FILLER)],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: Some(wanted),
    answer: None,
    shown: |_| WORD_BYTES,
};

pub static STORE: Level = Level {
    name: "store",
    title: "Store a number",
    goal: "Store x1 in memory, at the address x0 holds.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now the other way: put x1 into", b"memory, at the address in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: str x1, [x0] writes all 8 of", b"x1's bytes there, the lowest first."] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: |results| results.every_failure(one_byte), says: |_, out| out.write_str("That stored one byte, as strb does. str stores all 8.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: |results| results.every_failure(address),
            says: |_, out| out.write_str("That stored the address itself, 0x8000: str x0. It's x1 that goes in."),
        },
    ],
};
