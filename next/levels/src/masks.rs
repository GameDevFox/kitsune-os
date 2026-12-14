//! Masks: and keeps the bits a mask has set, orr sets them. Keeping a hex digit, and setting
//! one bit, with an edge case where it's already set to catch adding 1 instead.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Random inputs are 16 bits, to be easy to read as hex.
const LARGEST_RANDOM: u64 = 0x1_0000;
/// The lowest hex digit, and the lowest bit.
const DIGIT: u64 = 0xf;
const BYTE: u64 = 0xff;
const LOWEST_BIT: u64 = 1;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0] & DIGIT, inputs[1] | LOWEST_BIT, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<Answer> {
    case.got(results.level)
}

fn cleared(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got[0] == case.inputs[0] & !DIGIT))
}

fn byte_kept(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got[0] == case.inputs[0] & BYTE))
}

/// Adding 1 sets the lowest bit only when it's 0; when it's 1, it carries.
fn added(results: &Results) -> bool {
    results.every_failure(|case| got(results, case).is_some_and(|got| got[1] == case.inputs[1] + LOWEST_BIT))
}

/// A digit to keep, one of 0 under others, all 1s, and the bit to set already set, or not.
const EDGE_CASES: [Inputs; 4] = [[0x2a, 0x2a, 0, 0, 0, 0, 0, 0], [0xf0, 0x7, 0, 0, 0, 0, 0, 0], [0xffff, 0, 0, 0, 0, 0, 0, 0], [0x9, 0x1, 0, 0, 0, 0, 0, 0]];

pub static MASKS: Level = Level {
    name: "masks",
    title: "Keep and set bits",
    goal: "Keep only x0's lowest hex digit, and set x1's lowest bit.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Time to pick bits out!", b"Leave just x0's lowest hex digit", b"in x0: 0x2a becomes 0xa."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"And make x1's lowest bit 1, leaving", b"the rest alone: 0x2a becomes 0x2b,", b"and 0x7 stays 0x7."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: and x0, x0, #0xf keeps only", b"the bits set in 0xf, a mask.", b"orr sets the bits its mask has set."] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: cleared, says: |_, out| out.write_str("That cleared the lowest digit and kept the rest: the other way round!") },
        Pitfall { eyes: Eyes::Open, mouth: Mouth::Open, applies: byte_kept, says: |_, out| out.write_str("That kept a whole byte, two hex digits. One digit is 4 bits: 0xf.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: added,
            says: |_, out| out.write_str("Gotcha! Adding 1 works only when the bit's 0. When it's already 1, it carries into the next. orr sets it either way."),
        },
    ],
};
