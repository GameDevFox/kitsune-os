//! Leave the larger of two registers: the first branch. An edge case with the top bit set
//! catches a signed compare, as 0xffffffffffffffff is -1 to one.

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
    [inputs[0].max(inputs[1]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

/// Every failure got the larger as signed numbers: a signed condition, such as gt or ge.
fn signed(results: &Results) -> bool {
    let larger_signed = |case: &CaseResult| (case.inputs[0] as i64).max(case.inputs[1] as i64) as u64;
    results.every_failure(|case| got(results, case) == Some(larger_signed(case)))
}

fn smaller(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(case.inputs[0].min(case.inputs[1])))
}

/// Both orders, a tie, and the top bit set each way round.
const EDGE_CASES: [Inputs; 5] = [
    [9, 4, 0, 0, 0, 0, 0, 0],
    [4, 9, 0, 0, 0, 0, 0, 0],
    [5, 5, 0, 0, 0, 0, 0, 0],
    [0, u64::MAX, 0, 0, 0, 0, 0, 0],
    [u64::MAX, 1, 0, 0, 0, 0, 0, 0],
];

pub static LARGER: Level = Level {
    name: "larger",
    title: "Keep the larger number",
    goal: "Leave whichever of x0 and x1 is larger in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Time to make a choice!", b"Leave whichever of x0 and x1", b"is larger in x0."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"cmp x0, x1 compares them.", b"Then b.cond jumps, if its condition", b"holds, over what it shouldn't do."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: a jump's distance is in bytes,", b"4 an instruction: #0x8 skips one.", b"mov x0, x1 copies x1 into x0."] },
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
            applies: signed,
            says: |_, out| {
                out.write_str("Gotcha! That compared them as signed numbers, where 0xffffffffffffffff is -1. These are unsigned: hi and hs are the conditions for them.")
            },
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: smaller,
            says: |_, out| out.write_str("That's the smaller one! The condition's the wrong way round."),
        },
    ],
};
