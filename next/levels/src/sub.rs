//! Subtract one register from another. The order matters, and a result below zero wraps
//! around, which an edge case shows before any random one can.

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
    [inputs[0].wrapping_sub(inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Every failure took x0 from x1: the registers the wrong way round.
fn reversed(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[1].wrapping_sub(case.inputs[0])))
}

fn added(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].wrapping_add(case.inputs[1])))
}

/// The first is bigger, then smaller: the second wraps around below zero.
const EDGE_CASES: [Inputs; 4] = [[9, 4, 0, 0, 0, 0, 0, 0], [7, 0, 0, 0, 0, 0, 0, 0], [3, 5, 0, 0, 0, 0, 0, 0], [0, 1, 0, 0, 0, 0, 0, 0]];

pub static SUB: Level = Level {
    name: "sub",
    title: "Take one number from another",
    goal: "Take x1 away from x0, and leave the answer in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now the other way!", b"Take x1 away from x0,", b"and leave what's left in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: sub takes the second register", b"away from the first.", b"And if the answer's below zero? We'll see!"] },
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
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: reversed,
            says: |_, out| out.write_str("That's x0 taken away from x1, the wrong way round! sub takes its last register away from the one before."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: added,
            says: |_, out| out.write_str("Those got added together! It's sub we want, not add."),
        },
    ],
};

