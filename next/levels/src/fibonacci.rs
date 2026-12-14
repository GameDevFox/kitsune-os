//! Fibonacci's numbers: each the sum of the two before, so the loop carries two along.

use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Up to the 50th, about 12 billion.
const LARGEST_RANDOM: u64 = 50;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = 1 + below(random, LARGEST_RANDOM);
    inputs
}

fn fibonacci(n: u64) -> u64 {
    let (mut this, mut next) = (0u64, 1u64);
    for _ in 0..n {
        (this, next) = (next, this.wrapping_add(next));
    }
    this
}

fn answer(inputs: &Inputs) -> Answer {
    [fibonacci(inputs[0]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn one_place_off(results: &Results) -> bool {
    results.every_failure(|case| {
        let n = case.inputs[0];
        let got = got(results, case);
        got == Some(fibonacci(n + 1)) || (n > 0 && got == Some(fibonacci(n - 1)))
    })
}

fn zero_forever(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] == 0 && case.ran == Ran::TooLong)
}

const EDGE_CASES: [Inputs; 4] = [[10, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0], [2, 0, 0, 0, 0, 0, 0, 0]];

pub static FIBONACCI: Level = Level {
    name: "fibonacci",
    title: "Fibonacci numbers",
    goal: "Leave Fibonacci number x0 in x0: 0, 1, 1, 2, 3, 5, 8...",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"0, 1, 1, 2, 3, 5, 8, 13...", b"Each is the two before it added.", b"Number 0 is 0, number 1 is 1, and", b"number 10 is 55. Leave number x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: keep two in registers, this one", b"and the next. Each round, the next", b"becomes this one, and their sum", b"becomes the next."] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[0],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs,
    answer,
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: zero_forever,
            says: |_, out| out.write_str("Gotcha! Number 0 never finished: the loop went round before checking, and counted down past 0. cbz checks first."),
        },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: one_place_off, says: |_, out| out.write_str("That's one place along from the right one. Number 0 is 0, and number 1 is 1.") },
    ],
};
