//! The first level: add two numbers. Trivial on purpose, to prove the whole loop.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Random inputs stay small, so the numbers are easy to read when one fails.
const LARGEST_RANDOM: u64 = 1000;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0].wrapping_add(inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Every failure got twice one of the inputs: it added a register to itself.
fn doubled(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got == case.inputs[1].wrapping_mul(2) || got == case.inputs[0].wrapping_mul(2)))
}

/// Every failure left x0 as it started: nothing reached it. Unless the answer's in another
/// register, which the shared pitfall says more exactly.
fn unchanged(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0])) && results.answer_elsewhere().is_none()
}

const EDGE_CASES: [Inputs; 4] = [[0, 0, 0, 0, 0, 0, 0, 0], [0, 7, 0, 0, 0, 0, 0, 0], [7, 0, 0, 0, 0, 0, 0, 0], [u64::MAX, 1, 0, 0, 0, 0, 0, 0]];

pub static ADD: Level = Level {
    name: "add",
    title: "Add two numbers",
    goal: "Add x0 and x1, and leave the answer in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Let's start simple!", b"Two numbers are waiting for you,", b"in x0 and x1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Add them together,", b"and leave the answer in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: add takes where its answer goes,", b"then the two registers to add."] },
    ],
    input_count: 2,
    starting: &[],
    compared: &[0],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    inputs,
    answer,
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: None,
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: doubled,
            says: |_, out| out.write_str("You added a number to itself! One register's in there twice."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: unchanged,
            says: |_, out| out.write_str("x0 didn't change at all. Did the answer go somewhere else?"),
        },
    ],
};
