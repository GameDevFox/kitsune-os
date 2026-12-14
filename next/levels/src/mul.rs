//! Multiply two registers.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_RANDOM: u64 = 1000;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0].wrapping_mul(inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn added(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].wrapping_add(case.inputs[1])))
}

/// Every failure got one of the inputs squared: a register named twice.
fn squared(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got == case.inputs[0].wrapping_mul(case.inputs[0]) || got == case.inputs[1].wrapping_mul(case.inputs[1])))
}

/// 2 times 2 is 2 plus 2, so it can't tell multiplying from adding; 3 times 4 can.
const EDGE_CASES: [Inputs; 4] = [[3, 4, 0, 0, 0, 0, 0, 0], [0, 9, 0, 0, 0, 0, 0, 0], [9, 1, 0, 0, 0, 0, 0, 0], [6, 7, 0, 0, 0, 0, 0, 0]];

pub static MUL: Level = Level {
    name: "mul",
    title: "Multiply two numbers",
    goal: "Multiply x0 by x1, and leave the answer in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Adding's easy now.", b"How about multiplying?", b"Multiply x0 by x1, and leave it in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: mul takes where the answer goes,", b"then the two registers to multiply."] },
    ],
    input_count: 2,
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
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: added,
            says: |_, out| out.write_str("Those got added, not multiplied! It's mul we want."),
        },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: squared,
            says: |_, out| out.write_str("A number got multiplied by itself! One register's in there twice."),
        },
    ],
};
