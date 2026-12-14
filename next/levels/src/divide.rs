//! Divide with a remainder: udiv for the quotient, then msub for what's left, as AArch64 has
//! no instruction for the remainder itself.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_RANDOM: u64 = 1000;
/// Divisors from 1, never 0, which udiv answers with 0 rather than failing.
const LARGEST_DIVISOR: u64 = 20;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = 1 + below(random, LARGEST_DIVISOR);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0] / inputs[1], inputs[0] % inputs[1], 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<Answer> {
    case.got(results.level)
}

fn swapped(results: &Results) -> bool {
    results.every_failure(|case| {
        let [quotient, remainder, ..] = answer(&case.inputs);
        got(results, case).is_some_and(|got| got[..2] == [remainder, quotient])
    })
}

/// msub with its last two registers swapped takes x0 from the product, not the product from x0.
fn msub_backwards(results: &Results) -> bool {
    results.every_failure(|case| {
        let quotient = case.inputs[0] / case.inputs[1];
        got(results, case).is_some_and(|got| got[..2] == [quotient, (quotient * case.inputs[1]).wrapping_sub(case.inputs[0])])
    })
}

fn no_remainder(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got[..2] == [case.inputs[0] / case.inputs[1], case.inputs[1]]))
}

/// Something left over, nothing left over, a quotient of 0, and dividing by 1.
const EDGE_CASES: [Inputs; 4] = [[17, 5, 0, 0, 0, 0, 0, 0], [20, 5, 0, 0, 0, 0, 0, 0], [3, 7, 0, 0, 0, 0, 0, 0], [7, 1, 0, 0, 0, 0, 0, 0]];

pub static DIVIDE: Level = Level {
    name: "divide",
    title: "Divide with a remainder",
    goal: "x0 divided by x1 in x0, and what's left over in x1.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Let's share things out!", b"17 divided by 5 is 3, with 2 left", b"over. Leave the 3 in x0, and the 2", b"left over in x1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"udiv x2, x0, x1 divides, and throws", b"away what's left over. There's no", b"instruction for the remainder!"] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: what's left over is x0 minus", b"x1 times the answer. msub x3, x2,", b"x1, x0 works out x0 - x2 * x1.", b"It's in the catalogue: Right Right."] },
    ],
    input_count: 2,
    starting: &[],
    compared: &[0, 1],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs,
    answer,
    pitfalls: &[
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: swapped, says: |_, out| out.write_str("Both right, but swapped! The whole times goes in x0, what's left over in x1.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: msub_backwards,
            says: |_, out| out.write_str("The remainder wrapped round: that took x0 from the product. msub takes its middle two multiplied from its last."),
        },
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Smile, applies: no_remainder, says: |_, out| out.write_str("The division's right! Now x1 wants what's left over: the remainder.") },
    ],
};
