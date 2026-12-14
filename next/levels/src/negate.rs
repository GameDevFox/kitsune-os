//! Negate a number: 0 minus it, which in two's complement is flipping every bit and adding 1.
//! mvn alone, which only flips them, is one off.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_RANDOM: u64 = 1000;
const TOP_BIT: u64 = 1 << 63;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0].wrapping_neg(), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn flipped(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(!case.inputs[0]))
}

/// A small one, 0, -1 back to 1, and the most negative, which is its own negative.
const EDGE_CASES: [Inputs; 4] = [[5, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0], [u64::MAX, 0, 0, 0, 0, 0, 0, 0], [TOP_BIT, 0, 0, 0, 0, 0, 0, 0]];

pub static NEGATE: Level = Level {
    name: "negate",
    title: "Negate a number",
    goal: "Leave minus x0 in x0: 5 becomes -5.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Remember negative numbers?", b"Turn x0 into minus x0: 5 into -5,", b"and -5 back into 5."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: minus x0 is 0 minus x0.", b"xzr is a register that's always 0:", b"sub x0, xzr, x0. Or neg x0, x0,", b"which is the same instruction!"] },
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
    pitfalls: &[Pitfall {
        eyes: Eyes::Open,
        mouth: Mouth::Open,
        applies: flipped,
        says: |_, out| out.write_str("So close! That flipped every bit, as mvn does, which is one less than the negative. Add 1, or use neg."),
    }],
};
