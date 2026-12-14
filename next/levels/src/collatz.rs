//! Collatz's steps: halve if even, else times 3 plus 1, counting steps until 1. Nobody has
//! proved it always gets there, which makes a good story; every number tried so far has.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_RANDOM: u64 = 100;
/// 1 to 4 to 2 to 1: the steps from 1 by a loop that checks only after a step.
const ROUND_FROM_1: u64 = 3;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = 1 + below(random, LARGEST_RANDOM);
    inputs
}

fn steps(mut n: u64) -> u64 {
    let mut steps = 0;
    while n > 1 {
        n = if n.is_multiple_of(2) { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

fn answer(inputs: &Inputs) -> Answer {
    [steps(inputs[0]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn round_from_1(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] == 1 && got(results, case) == Some(ROUND_FROM_1))
}

fn one_too_many(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(steps(case.inputs[0]) + 1))
}

fn one_too_few(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got + 1 == steps(case.inputs[0])))
}

/// 6 takes 8 steps, 1 none, 2 one, and 27 a famous 111.
const EDGE_CASES: [Inputs; 4] = [[6, 0, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0], [2, 0, 0, 0, 0, 0, 0, 0], [27, 0, 0, 0, 0, 0, 0, 0]];

pub static COLLATZ: Level = Level {
    name: "collatz",
    title: "Collatz steps",
    goal: "Count the Collatz steps from x0 down to 1, in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"A mystery nobody's solved!", b"If a number's even, halve it. If it's", b"odd, times 3 and add 1. Again and", b"again, and it always reaches 1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Well, every number anyone's tried.", b"Count the steps x0 takes to get", b"to 1: 6 takes 8. Leave them in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: tbnz x0, #0 jumps if bit 0 is", b"1, which means odd. lsr halves,", b"and add x0, x0, x0, lsl #1 is x0 * 3."] },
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
            applies: round_from_1,
            says: |_, out| out.write_str("Gotcha! x0 was already 1, so no steps, but it went 1, 4, 2, 1. Check for 1 before the first step."),
        },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: one_too_many, says: |_, out| out.write_str("That's one step too many: reaching 1 isn't a step of its own.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: one_too_few, says: |_, out| out.write_str("That's one step too few: did the last one, down to 1, get counted?") },
    ],
};
