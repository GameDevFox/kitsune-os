//! Clamp a number to a range: two choices one after the other, one for each end.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_LOW: u64 = 100;
const LARGEST_WIDTH: u64 = 100;
const LARGEST_RANDOM: u64 = 300;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[1] = below(random, LARGEST_LOW);
    inputs[2] = inputs[1] + 1 + below(random, LARGEST_WIDTH);
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0].clamp(inputs[1], inputs[2]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn only_low(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].max(case.inputs[1])))
}

fn only_high(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].min(case.inputs[2])))
}

/// Below the range gave its top, and above it its bottom.
fn swapped(results: &Results) -> bool {
    results.every_failure(|case| {
        let [value, low, high, ..] = case.inputs;
        let swapped = if value < low { high } else if value > high { low } else { value };
        got(results, case) == Some(swapped)
    })
}

/// Below, above, inside, and on each end.
const EDGE_CASES: [Inputs; 5] = [[5, 10, 20, 0, 0, 0, 0, 0], [25, 10, 20, 0, 0, 0, 0, 0], [15, 10, 20, 0, 0, 0, 0, 0], [10, 10, 20, 0, 0, 0, 0, 0], [20, 10, 20, 0, 0, 0, 0, 0]];

pub static CLAMP: Level = Level {
    name: "clamp",
    title: "Clamp to a range",
    goal: "Keep x0 between x1 and x2, moving it to the nearer end.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Like a volume knob that stops at", b"each end! Keep x0 between x1 and x2."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Below x1, it becomes x1. Above x2,", b"it becomes x2. In between, it", b"stays as it is."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: that's two choices, one after", b"the other. csel x0, x1, x0, lo", b"picks x1 if the compare said lower.", b"It's in the catalogue: Right Right."] },
    ],
    input_count: 3,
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
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: only_low, says: |_, out| out.write_str("Numbers above x2 came straight through: the top end needs its own check.") },
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: only_high, says: |_, out| out.write_str("Numbers below x1 came straight through: the bottom end needs its own check.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: swapped, says: |_, out| out.write_str("The ends are swapped: below x1 should become x1, not x2.") },
    ],
};
