//! The greatest common divisor, by Euclid's way: replace the pair by the smaller and the
//! remainder, until the remainder's 0. A loop with udiv and msub inside.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// From 1, as 0 has every number as a divisor.
const LARGEST_RANDOM: u64 = 200;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = 1 + below(random, LARGEST_RANDOM);
    inputs[1] = 1 + below(random, LARGEST_RANDOM);
    inputs
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn answer(inputs: &Inputs) -> Answer {
    [gcd(inputs[0], inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn last_remainder(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(0))
}

fn smaller(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].min(case.inputs[1])))
}

/// Some in common, none, the same, one dividing the other, and that the other way round.
const EDGE_CASES: [Inputs; 5] = [[12, 18, 0, 0, 0, 0, 0, 0], [7, 5, 0, 0, 0, 0, 0, 0], [9, 9, 0, 0, 0, 0, 0, 0], [20, 5, 0, 0, 0, 0, 0, 0], [5, 20, 0, 0, 0, 0, 0, 0]];

pub static GCD: Level = Level {
    name: "gcd",
    title: "Greatest common divisor",
    goal: "Leave the largest number dividing both x0 and x1 in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"A puzzle over two thousand years old!", b"Find the largest number that divides", b"both x0 and x1: for 12 and 18, 6."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Euclid's way: divide one by the", b"other, then swap in the remainder.", b"12 and 18, 18 and 12, 12 and 6,", b"6 and 0. When it's 0, done: 6!"] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: udiv then msub get the", b"remainder, as in Divide with a", b"remainder. Then loop until it's 0."] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: last_remainder, says: |_, out| out.write_str("That's the last remainder, 0. The answer is the number just before it.") },
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: smaller, says: |_, out| out.write_str("That's just the smaller number. It divides itself, but does it divide the other?") },
    ],
};
