//! Add up 1 to n: the first loop. Its edge case of 0 catches a loop that checks only at its
//! end, which goes round once, takes 1 from 0, and never stops.

use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Random counts stay small, so the sums are easy to check by hand.
const LARGEST_RANDOM: u64 = 100;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = 1 + below(random, LARGEST_RANDOM);
    inputs
}

/// 1 + 2 + ... + `n`, which Gauss is said to have found as a boy: `n` pairs adding to `n` + 1,
/// halved.
fn up_to(n: u64) -> u64 {
    n.wrapping_mul(n.wrapping_add(1)) / 2
}

fn answer(inputs: &Inputs) -> Answer {
    [up_to(inputs[0]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Only 0 fails, by never finishing: the loop checked at its end.
fn zero_forever(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] == 0 && case.ran == Ran::TooLong)
}

fn one_short(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] > 0 && got(results, case) == Some(up_to(case.inputs[0] - 1)))
}

fn one_over(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(up_to(case.inputs[0] + 1)))
}

const EDGE_CASES: [Inputs; 4] = [[3, 0, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0], [10, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0]];

pub static SUM: Level = Level {
    name: "sum",
    title: "Add up 1 to n",
    goal: "Add up 1 + 2 + ... up to x0, and leave the total in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Let's go round in circles!", b"Add up every number from 1 to x0,", b"so 3 gives 1 + 2 + 3, which is 6."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Keep a total in another register,", b"and count x0 down, adding as you go."] },
        Line {
            eyes: Eyes::Sparkle,
            mouth: Mouth::Grin,
            text: &[b"Tip: subs x0, x0, #1 takes one away,", b"and sets the flags. b.ne then jumps", b"back while x0 isn't zero. Back is", b"a negative distance: #-0x8 is 2 back."],
        },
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
            says: |_, out| {
                out.write_str("Gotcha! With 0 there's nothing to add, but the loop went round once anyway, took 1 from 0, and wrapped to the top. Check for 0 before it starts: cbz jumps if a register's zero.")
            },
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: one_short,
            says: |_, out| out.write_str("It stopped one number too soon: x0 itself never got added."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: one_over,
            says: |_, out| out.write_str("It went round once too often: that's up to one more than x0."),
        },
    ],
};
