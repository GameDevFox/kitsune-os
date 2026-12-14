//! The length of a string: count bytes until a 0, which ends it, as C does. No count is given:
//! the loop's end is in the data.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{bytes, MemoryCases};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, DATA_BYTES, RANDOM_CASES};

/// After the 0, so a loop that misses it goes on counting.
const FILLER: u8 = b'X';
const LONGEST_RANDOM: u64 = 15;
const LETTERS: u64 = 26;

fn inputs(_: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs
}

fn random_string(_: &Inputs, random: &mut dyn Random) -> Data {
    let mut data = [FILLER; DATA_BYTES];
    let length = 1 + below(random, LONGEST_RANDOM) as usize;
    data[..length].iter_mut().for_each(|byte| *byte = b'a' + below(random, LETTERS) as u8);
    data[length] = 0;
    data
}

fn length(data: &Data) -> u64 {
    data.iter().position(|&byte| byte == 0).unwrap_or(DATA_BYTES) as u64
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn from_bytes(_: &Inputs, data: &Data) -> Answer {
    [length(data), 0, 0, 0]
}

fn counted_the_0(results: &Results) -> bool {
    results.every_failure(|case: &CaseResult| case.memory.is_some_and(|memory| case.got(results.level).map(|got| got[0]) == Some(length(&memory.started) + 1)))
}

const EDGE_CASES: [Inputs; 4] = [[DATA_ADDRESS, 0, 0, 0, 0, 0, 0, 0]; 4];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[bytes(b"hello\0", FILLER), bytes(b"\0", FILLER), bytes(b"a\0", FILLER), bytes(b"Kitsune\0", FILLER)],
    random: random_string,
    wanted: None,
    answer: Some(from_bytes),
    shown: |_| DATA_BYTES,
};

pub static STRLEN: Level = Level {
    name: "strlen",
    title: "Length of a string",
    goal: "Count the bytes at x0 before the first 0, into x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Text is bytes too: a letter each.", b"A string ends with a 0 byte. How", b"long is the one at x0? No count", b"this time: look for the 0!"] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: load a byte, and cbz jumps out", b"when it's 0. Count the rest."] },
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
    pitfalls: &[Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: counted_the_0, says: |_, out| out.write_str("One too many: that counted the 0 too. It ends the string; it isn't in it.") }],
};
