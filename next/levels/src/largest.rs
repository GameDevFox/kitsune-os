//! The largest byte in a list: a loop with a choice inside, Choosing and Loops at once.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, random_data, MemoryCases, BYTE_VALUES};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, RANDOM_CASES};

const LONGEST_RANDOM: u64 = 16;
const FILLER: u8 = 0;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs[1] = 1 + below(random, LONGEST_RANDOM);
    inputs
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn list(data: &Data, count: usize) -> &[u8] {
    &data[..count.min(crate::DATA_BYTES)]
}

fn from_bytes(inputs: &Inputs, data: &Data) -> Answer {
    [list(data, inputs[1] as usize).iter().copied().max().map_or(0, u64::from), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn started(case: &CaseResult) -> Data {
    case.memory.map_or([0; crate::DATA_BYTES], |memory| memory.started)
}

fn smallest(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == list(&started(case), case.inputs[1] as usize).iter().copied().min().map(u64::from))
}

fn last_missed(results: &Results) -> bool {
    results.every_failure(|case| {
        let count = case.inputs[1] as usize;
        count >= 2 && got(results, case) == list(&started(case), count - 1).iter().copied().max().map(u64::from)
    })
}

/// In the middle, alone, last, and first.
const EDGE_CASES: [Inputs; 4] = [[DATA_ADDRESS, 4, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 1, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 8, 0, 0, 0, 0, 0, 0], [DATA_ADDRESS, 3, 0, 0, 0, 0, 0, 0]];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(&[3, 9, 2, 7], FILLER), bytes(&[5], FILLER), bytes(&[1, 2, 3, 4, 5, 6, 7, 0xff], FILLER), bytes(&[0xc8, 0x10, 0x20], FILLER)],
    random: |_, random| random_data(random, BYTE_VALUES),
    wanted: None,
    answer: Some(from_bytes),
    shown: |inputs| inputs[1] as usize,
};

pub static LARGEST: Level = Level {
    name: "largest",
    title: "Largest in a list",
    goal: "Leave the largest of the x1 bytes at x0 in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Which is biggest? x0 points at a", b"list of x1 bytes. Leave the largest", b"of them in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: keep the largest so far in a", b"register. Load each byte, compare,", b"and keep whichever is larger."] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: smallest, says: |_, out| out.write_str("That's the smallest! The comparison's the wrong way round.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: last_missed, says: |_, out| out.write_str("The last byte never got compared: the loop stopped one early.") },
    ],
};
