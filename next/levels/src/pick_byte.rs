//! Pick out one byte: ldrb, and an offset added to the address, [x0, #5].

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, random_data, word, MemoryCases, BYTE_VALUES};
use crate::pitfalls::{Pitfall, Results};
use crate::{Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

const OFFSET: usize = 5;
/// The byte and the 7 after it, which ldr would take too.
const SHOWN: usize = 16;

fn inputs(_: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn from_bytes(_: &Inputs, data: &Data) -> Answer {
    [u64::from(data[OFFSET]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn started(case: &CaseResult) -> Data {
    case.memory.map_or([0; crate::DATA_BYTES], |memory| memory.started)
}

fn eight_bytes(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(word(&started(case), OFFSET)))
}

fn at_x0(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(u64::from(started(case)[0])))
}

const EDGE_CASES: [Inputs; 2] = [[DATA_ADDRESS, 0, 0, 0, 0, 0, 0, 0]; 2];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17], 0xee), bytes(&[0xff, 0, 0, 0, 0, 0x2a], 0x33)],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: None,
    answer: Some(from_bytes),
    shown: |_| SHOWN,
};

pub static PICK_BYTE: Level = Level {
    name: "pick-byte",
    title: "Pick out a byte",
    goal: "Leave the byte at x0 + 5 in x0, just that one.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Sometimes you want just one byte,", b"a little way along. Leave the byte", b"at x0 + 5 in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: ldrb w0, [x0, #5] adds 5 to", b"the address, then loads one byte.", b"w0 is x0's lower half: a byte fits."] },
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
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: eight_bytes, says: |_, out| out.write_str("That loaded 8 bytes from there, as ldr does. ldrb loads just one.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: at_x0, says: |_, out| out.write_str("That's the byte at x0 itself. [x0, #5] adds 5 to the address first.") },
    ],
};
