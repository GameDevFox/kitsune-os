//! The sign of a number: 1, 0 or -1. Three ways to go, with signed conditions, and 0 its own.

use protocol::{Eyes, Mouth};

use crate::absolute::signed_input;
use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const TOP_BIT: u64 = 1 << 63;
const MINUS_3: u64 = 3u64.wrapping_neg();

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = signed_input(random);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [(inputs[0] as i64).signum() as u64, 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Every failure gave 1 for anything but 0: no number's negative, unsigned.
fn unsigned(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(u64::from(case.inputs[0] != 0)))
}

fn zero_signed(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] == 0 && matches!(got(results, case), Some(1 | u64::MAX)))
}

/// Positive, 0, negative, -1, and the largest and most negative.
const EDGE_CASES: [Inputs; 6] = [
    [7, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [MINUS_3, 0, 0, 0, 0, 0, 0, 0],
    [u64::MAX, 0, 0, 0, 0, 0, 0, 0],
    [TOP_BIT - 1, 0, 0, 0, 0, 0, 0, 0],
    [TOP_BIT, 0, 0, 0, 0, 0, 0, 0],
];

pub static SIGN: Level = Level {
    name: "sign",
    title: "The sign of a number",
    goal: "Leave 1 in x0 if it's above 0, 0 if 0, and -1 if below.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Three ways to go this time!", b"If x0 is above 0, leave 1. If it's", b"0, leave 0. Below 0, leave -1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"x0 is signed, so use the signed", b"conditions: gt for above and lt", b"for below."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: -1 is every bit 1. Moving 1", b"in, then neg, gets it. cset sets 1", b"on a condition, and csetm, in the", b"catalogue, sets -1."] },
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
            says: |_, out| out.write_str("Negative numbers gave 1: the compare treated them as unsigned, where nothing's below 0. gt and lt are signed."),
        },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: zero_signed, says: |_, out| out.write_str("Nearly! But 0 has no sign: it should stay 0.") },
    ],
};
