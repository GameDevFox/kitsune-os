//! Take the lock: a change of two numbers that the other thread mustn't see half done. Thread
//! 0 moves 10 from one balance to the other, and thread 1 adds them up; making each change
//! whole isn't enough, as thread 1 can read between them, so both take a lock first.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::memory::{word, MemoryCases};
use crate::pitfalls::Pitfall;
use crate::races::{answer, inputs, started_and_ended, with_word, words, AT_MEMORY, WORD_BYTES};
use crate::{Data, Inputs, Level, Line, Random, DATA_BYTES};

// The memory's words: the lock, the two balances, and thread 1's total.
const LOCK: usize = 0;
const FROM: usize = 1;
const TO: usize = 2;
const TOTAL: usize = 3;
const MOVED: u64 = 10;

/// The plainest third, with the first schedule that takes turns, where a missing lock shows.
const STARTS: [Data; 3] = [words(&[0, 10, 0]), words(&[0, 200, 50]), words(&[0, 60, 40])];

fn first_start(_: &Inputs, _: &mut dyn Random) -> Data {
    STARTS[0]
}

fn wanted(_: &Inputs, started: &Data) -> Data {
    let (from, to) = (word(started, FROM * WORD_BYTES), word(started, TO * WORD_BYTES));
    let moved = with_word(&with_word(started, FROM, from - MOVED), TO, to + MOVED);
    with_word(&moved, TOTAL, from + to)
}

/// Thread 1 added up the balances between thread 0's two changes.
fn half_done(case: &CaseResult) -> bool {
    let (Some((from, _)), Some((to, _)), Some((_, total))) = (started_and_ended(case, FROM), started_and_ended(case, TO), started_and_ended(case, TOTAL)) else { return false };
    total == from + to - MOVED || total == from + to + MOVED
}

fn still_locked(case: &CaseResult) -> bool {
    started_and_ended(case, LOCK).is_some_and(|(_, lock)| lock != 0)
}

static MEMORY: MemoryCases = MemoryCases { edge: &STARTS, random: first_start, wanted: Some(wanted), answer: None, shown: |_| DATA_BYTES };

pub static LOCK_LEVEL: Level = Level {
    name: "lock",
    title: "Take the lock",
    goal: "0 moves 10 from x0+8 to x0+16; 1 adds them into x0+24.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Two balances, at x0 + 8 and x0 + 16.", b"Thread 0 moves 10 from the first to", b"the second. Thread 1 adds them up,", b"into x0 + 24."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Thread 1 mustn't add them up while", b"the 10 is on its way: out of one,", b"not yet in the other."] },
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"So take turns with a lock: the word", b"at x0, 0 when it's free. Take it", b"before touching the balances, and", b"set it back to 0 after."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: to take it, ldaxr it; if it's", b"not 0, try again. Then stxr a 1, and", b"try again if that didn't write."] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[],
    edge_cases: &[AT_MEMORY; 3],
    random_cases: 0,
    inputs,
    answer,
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: |results| results.every_failure(half_done),
            says: |_, out| out.write_str("Thread 1 added them up while the 10 was on its way, out of one balance but not yet in the other. Both threads need to hold the lock while they touch the balances."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            // A thread left waiting for it leaves it taken too.
            applies: |results| results.every_failure(still_locked),
            says: |_, out| out.write_str("The lock never came free: a thread kept it, so the other waited forever, or it was still taken at the end. Let go of it after: str wzr, [x0] sets it back to 0."),
        },
    ],
    memory: Some(&MEMORY),
    most_rows: None,
    threads: 2,
    hardware: None,
};
