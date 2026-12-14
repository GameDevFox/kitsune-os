//! World 9, Race conditions: a program run as two threads at once, sharing its memory, each
//! with its number in x1, every way of taking turns tried. The first two levels add to a
//! number together, which loses an add unless each is made whole with ldxr and stxr.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{word, MemoryCases};
use crate::pitfalls::Pitfall;
use crate::{Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, DATA_BYTES};

/// A number is 8 bytes.
pub(crate) const WORD_BYTES: usize = 8;
/// How many times each thread adds 1 in the second level.
const TIMES: u64 = 3;
const THREADS: u64 = den::threads::THREADS as u64;

/// x0 is where the memory is; the rest are the threads' own.
pub(crate) const AT_MEMORY: Inputs = [DATA_ADDRESS, 0, 0, 0, 0, 0, 0, 0];

pub(crate) fn inputs(_: &mut dyn Random) -> Inputs {
    AT_MEMORY
}

pub(crate) fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

/// `words` from the start of the memory, 8 bytes each.
pub(crate) const fn words(words: &[u64]) -> Data {
    let mut data = [0; DATA_BYTES];
    let mut place = 0;
    while place < words.len() {
        let bytes = words[place].to_le_bytes();
        let mut byte = 0;
        while byte < WORD_BYTES {
            data[place * WORD_BYTES + byte] = bytes[byte];
            byte += 1;
        }
        place += 1;
    }
    data
}

/// `data` with the word at `place` set to `value`.
pub(crate) fn with_word(data: &Data, place: usize, value: u64) -> Data {
    let mut changed = *data;
    changed[place * WORD_BYTES..(place + 1) * WORD_BYTES].copy_from_slice(&value.to_le_bytes());
    changed
}

/// The word at `place`, as the case's memory started and ended.
pub(crate) fn started_and_ended(case: &CaseResult, place: usize) -> Option<(u64, u64)> {
    case.memory.map(|memory| (word(&memory.started, place * WORD_BYTES), word(&memory.ended, place * WORD_BYTES)))
}

/// A number to start from, as the cases cycle through them: 0 third, with the first
/// schedule that takes turns, the plainest to show when an add is lost.
const STARTS: [Data; 3] = [words(&[40]), words(&[0xff]), words(&[0])];

fn first_start(_: &Inputs, _: &mut dyn Random) -> Data {
    STARTS[0]
}

fn added_once(_: &Inputs, started: &Data) -> Data {
    with_word(started, 0, word(started, 0) + THREADS)
}

fn added_thrice(_: &Inputs, started: &Data) -> Data {
    with_word(started, 0, word(started, 0) + THREADS * TIMES)
}

/// Some adds came out, but not all: two threads read the same number.
fn lost(case: &CaseResult, times: u64) -> bool {
    started_and_ended(case, 0).is_some_and(|(started, ended)| ended >= started + times && ended < started + THREADS * times)
}

const fn memory(wanted: fn(&Inputs, &Data) -> Data) -> MemoryCases {
    MemoryCases { edge: &STARTS, random: first_start, wanted: Some(wanted), answer: None, shown: |_| WORD_BYTES }
}

static ONCE: MemoryCases = memory(added_once);
static THRICE: MemoryCases = memory(added_thrice);

const EDGES: [Inputs; 3] = [AT_MEMORY; 3];

pub static TOGETHER: Level = Level {
    name: "together",
    title: "Two at once",
    goal: "Both threads add 1 to the number at x0: up by 2 in all.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Something new: your program runs as", b"two threads at once! They take", b"turns on the core, an instruction or", b"a few at a time."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"They share memory, but each has its", b"own registers, and x1 says which it", b"is: thread 0 or thread 1."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Each thread adds 1 to the number at", b"x0, so it goes up by 2. Easy...", b"right?"] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[],
    edge_cases: &EDGES,
    random_cases: 0,
    inputs,
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(|case| lost(case, 1)),
        says: |_, out| {
            out.write_str("Gotcha! Both threads read the number before either wrote it back, so one add was lost. ldxr and stxr make a change whole: stxr only writes if nothing else wrote since the ldxr, and says when it didn't, so you can try again.")
        },
    }],
    memory: Some(&ONCE),
    most_rows: None,
    threads: 2,
    hardware: None,
};

pub static COUNT_TOGETHER: Level = Level {
    name: "count-together",
    title: "Count together",
    goal: "Each thread adds 1 to the number at x0, 3 times: up by 6.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now in a loop: each thread adds 1", b"to the number at x0, 3 times over,", b"so it goes up by 6."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Every add has to be whole, however", b"the threads take turns."] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[],
    edge_cases: &EDGES,
    random_cases: 0,
    inputs,
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(|case| lost(case, TIMES)),
        says: |_, out| out.write_str("Some adds were lost: the threads read the same number before either wrote it back. Make each add whole with ldxr and stxr, and go round again when stxr says it didn't write."),
    }],
    memory: Some(&THRICE),
    most_rows: None,
    threads: 2,
    hardware: None,
};
