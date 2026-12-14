//! Count the 1 bits in a register: a loop over bits, shifting one out at a time.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const REGISTER_BITS: u64 = 64;
/// Random inputs are 16 bits, to be easy to read as hex.
const LARGEST_RANDOM: u64 = 0x1_0000;
const TOP_BIT: u64 = 1 << 63;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [u64::from(inputs[0].count_ones()), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn counted_zeros(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(REGISTER_BITS - u64::from(case.inputs[0].count_ones())))
}

/// Every failure missed the top bit: a loop that stops a step early, or a signed shift.
fn top_missed(results: &Results) -> bool {
    results.every_failure(|case| case.inputs[0] & TOP_BIT != 0 && got(results, case) == Some(u64::from(case.inputs[0].count_ones()) - 1))
}

const EDGE_CASES: [Inputs; 5] = [[0xb, 0, 0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0], [0xff, 0, 0, 0, 0, 0, 0, 0], [TOP_BIT, 0, 0, 0, 0, 0, 0, 0], [u64::MAX, 0, 0, 0, 0, 0, 0, 0]];

pub static BITS: Level = Level {
    name: "bits",
    title: "Count the 1 bits",
    goal: "Count the bits of x0 that are 1, and leave that in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Every number is made of bits.", b"0xb is 1011 in binary: three 1s.", b"Count the 1 bits in x0, and leave", b"the count in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: and x1, x0, #1 keeps just", b"the lowest bit. lsr shifts them all", b"down one. Stop once x0 is 0: cbnz", b"jumps if a register isn't zero."] },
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
            applies: counted_zeros,
            says: |_, out| out.write_str("That's how many bits are 0! We're after the 1s."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: top_missed,
            says: |_, out| out.write_str("The very top bit, bit 63, went uncounted. Did the loop stop a step early?"),
        },
    ],
};
