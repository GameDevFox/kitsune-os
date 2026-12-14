//! A number to a power: multiplying in a loop. Its edge case of a power of 0 catches a loop
//! that multiplies before it checks.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Small, so the answers fit and are easy to check: 9 to the 9 is under a billion.
const LARGEST_RANDOM: u64 = 10;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn power(base: u64, exponent: u64) -> u64 {
    (0..exponent).fold(1, |total, _| total.wrapping_mul(base))
}

fn answer(inputs: &Inputs) -> Answer {
    [power(inputs[0], inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn multiplied(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].wrapping_mul(case.inputs[1])))
}

fn zeroth_power(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[1] == 0 && got(results, case) == Some(case.inputs[0]))
}

fn once_too_often(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(power(case.inputs[0], case.inputs[1] + 1)))
}

fn once_too_few(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[1] > 0 && got(results, case) == Some(power(case.inputs[0], case.inputs[1] - 1)))
}

const EDGE_CASES: [Inputs; 5] = [[2, 3, 0, 0, 0, 0, 0, 0], [5, 0, 0, 0, 0, 0, 0, 0], [7, 1, 0, 0, 0, 0, 0, 0], [0, 3, 0, 0, 0, 0, 0, 0], [3, 4, 0, 0, 0, 0, 0, 0]];

pub static POWER: Level = Level {
    name: "power",
    title: "Raise to a power",
    goal: "Leave x0 to the power x1 in x0: 2 to the 3 is 8.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Multiplying, over and over!", b"2 to the power 3 is 2 * 2 * 2: 8.", b"Leave x0 to the power x1 in x0."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Anything to the power 0 is 1.", b"So start a total at 1, and multiply", b"it by x0, x1 times."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: count x1 down as you go, as in", b"Add up 1 to n, and check it's not", b"0 before going round."] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: multiplied, says: |_, out| out.write_str("That multiplied them together once. x1 is how many times to multiply by x0.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: zeroth_power,
            says: |_, out| out.write_str("Gotcha! Anything to the power 0 is 1, but x0 came back as it was. Check for 0 before multiplying."),
        },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: once_too_often, says: |_, out| out.write_str("It multiplied once too often: start the total at 1, not at x0.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: once_too_few, says: |_, out| out.write_str("It multiplied once too few: did the loop stop a round early?") },
    ],
};
