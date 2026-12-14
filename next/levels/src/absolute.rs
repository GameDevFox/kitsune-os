//! Absolute value: negate only if below 0, with a signed condition, as these numbers can be
//! negative.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Random inputs run from -`SPREAD` to `SPREAD` - 1.
const SPREAD: u64 = 1000;

/// A number from -`SPREAD` up, as a register holds it.
pub(crate) fn signed_input(random: &mut dyn Random) -> u64 {
    below(random, 2 * SPREAD).wrapping_sub(SPREAD)
}

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = signed_input(random);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [(inputs[0] as i64).wrapping_abs() as u64, 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Every failure came back unchanged: nothing's below 0 to an unsigned compare.
fn unsigned(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0]))
}

fn always_negated(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].wrapping_neg()))
}

const MINUS_5: u64 = 5u64.wrapping_neg();

const EDGE_CASES: [Inputs; 4] = [[5, 0, 0, 0, 0, 0, 0, 0], [MINUS_5, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0], [u64::MAX, 0, 0, 0, 0, 0, 0, 0]];

pub static ABSOLUTE: Level = Level {
    name: "absolute",
    title: "Absolute value",
    goal: "Leave x0 without its minus sign: -5 becomes 5.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"How far is a number from 0?", b"That's its absolute value: -5 is 5", b"away, and so is 5. Leave it in x0."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"x0 can be negative this time, so", b"compare it as a signed number:", b"b.ge jumps if it's 0 or more."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: cmp x0, #0, then jump over a", b"neg x0, x0 if there's no need.", b"Or cneg, in the catalogue, does both!"] },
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
            applies: unsigned,
            says: |_, out| out.write_str("Negative numbers came back unchanged. As unsigned numbers nothing's below 0: lt, ge and mi are the signed conditions."),
        },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: always_negated, says: |_, out| out.write_str("The positive ones got negated too! Only negate when x0 is below 0.") },
    ],
};
