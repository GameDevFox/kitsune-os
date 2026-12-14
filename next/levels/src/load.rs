//! Load a number from memory: the first ldr. x0 is an address, and what's there replaces it.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, random_data, word, MemoryCases, BYTE_VALUES};
use crate::pitfalls::{Pitfall, Results};
use crate::{Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

const FILLER: u8 = 0x11;
/// A number is 8 bytes.
const WORD_BYTES: usize = 8;

fn inputs(_: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs
}

/// Never used: `from_bytes` stands in.
fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn from_bytes(_: &Inputs, data: &Data) -> Answer {
    [word(data, 0), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn started(case: &CaseResult) -> Data {
    case.memory.map_or([0; crate::DATA_BYTES], |memory| memory.started)
}

fn address(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(DATA_ADDRESS))
}

fn one_byte(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(u64::from(started(case)[0])))
}

const EDGE_CASES: [Inputs; 3] = [[DATA_ADDRESS, 0, 0, 0, 0, 0, 0, 0]; 3];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[
        bytes(&[0x2a, 0, 0, 0, 0, 0, 0, 0], FILLER),
        bytes(&[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11], FILLER),
        bytes(&[0x34, 0x12, 0, 0, 0, 0, 0, 0], FILLER),
    ],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: None,
    answer: Some(from_bytes),
    shown: |_| WORD_BYTES,
};

pub static LOAD: Level = Level {
    name: "load",
    title: "Load a number",
    goal: "x0 holds an address: leave the number stored there in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Memory is a long row of bytes, each", b"with an address. x0 holds one: where", b"a number is kept. Fetch it into x0!"] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"A number is 8 bytes, the lowest", b"first. 0x1234 is kept as 34 12 00 00", b"00 00 00 00: little-endian."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: ldr x0, [x0] loads the 8 bytes", b"at the address in x0. The square", b"brackets mean \"what's at\"."] },
    ],
    input_count: 1,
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
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: address, says: |_, out| out.write_str("x0 still holds the address, not what's there. ldr fetches what's at it.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: one_byte, says: |_, out| out.write_str("That's only one byte, as ldrb loads. ldr x0 loads all 8.") },
    ],
};
