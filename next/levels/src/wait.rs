//! Wait for it: thread 1 needs what thread 0 works out, so it waits for a flag thread 0 sets
//! once it's stored it. Without waiting, thread 1 can go first, and its work is lost.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{word, MemoryCases};
use crate::pitfalls::Pitfall;
use crate::races::{answer, inputs, started_and_ended, with_word, words, AT_MEMORY, WORD_BYTES};
use crate::{Data, Inputs, Level, Line, Random};

// The memory's words: the flag, the number, and the result.
const FLAG: usize = 0;
const NUMBER: usize = 1;
const RESULT: usize = 2;
const SHOWN: usize = 3 * WORD_BYTES;

/// The plainest second, with thread 1 going first, where not waiting shows.
const STARTS: [Data; 3] = [words(&[0, 0]), words(&[0, 21]), words(&[0, 100])];

fn first_start(_: &Inputs, _: &mut dyn Random) -> Data {
    STARTS[0]
}

fn wanted(_: &Inputs, started: &Data) -> Data {
    let number = word(started, NUMBER * WORD_BYTES);
    with_word(&with_word(started, RESULT, 2 * number + 1), FLAG, 1)
}

/// Thread 1 didn't wait: its add came first, and thread 0's store went over it, or it read
/// before the store and wrote back after it.
fn too_soon(case: &CaseResult) -> bool {
    let (Some((number, _)), Some((_, result))) = (started_and_ended(case, NUMBER), started_and_ended(case, RESULT)) else { return false };
    result == 2 * number || result == 1
}

static MEMORY: MemoryCases = MemoryCases { edge: &STARTS, random: first_start, wanted: Some(wanted), answer: None, shown: |_| SHOWN };

pub static WAIT: Level = Level {
    name: "wait",
    title: "Wait for it",
    goal: "0 doubles x0+8 into x0+16 and sets x0 to 1; 1 then adds 1.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Thread 0 doubles the number at", b"x0 + 8, stores it at x0 + 16, then", b"sets the flag at x0 to 1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Thread 1 adds 1 to what's at x0 + 16,", b"but only once it's there: wait until", b"the flag says so."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: a loop that loads the flag", b"until it isn't 0. ldar loads it in", b"order on many cores; here, ldr will", b"do."] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[],
    edge_cases: &[AT_MEMORY; 3],
    random_cases: 0,
    inputs,
    answer,
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: |results| results.every_failure(too_soon),
        says: |_, out| out.write_str("Thread 1 didn't wait for thread 0's number: its add was lost, or went on 0. Wait for the flag first, and set it only once the number's stored."),
    }],
    memory: Some(&MEMORY),
    most_rows: None,
    threads: 2,
    hardware: None,
};
