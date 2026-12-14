//! Shifts as multiplying and dividing by powers of 2: lsl for times 8, lsr for divided by 4.
//! An edge case with the top bit set catches asr, which treats it as a sign.

use protocol::{Eyes, Mouth};

use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

const LARGEST_RANDOM: u64 = 1000;
const TOP_BIT: u64 = 1 << 63;
/// Times 8 is three doublings; divided by 4 is two halvings.
const TIMES_8: u32 = 3;
const DIVIDED_BY_4: u32 = 2;
/// The numbers themselves, mistaken for how far to shift.
const EIGHT: u32 = 8;
const FOUR: u32 = 4;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[0] << TIMES_8, inputs[1] >> DIVIDED_BY_4, 0, 0]
}

fn every(results: &Results, wrong: impl Fn(&Inputs) -> [u64; 2]) -> bool {
    results.every_failure(|case| case.got(results.level).is_some_and(|got| got[..2] == wrong(&case.inputs)))
}

fn wrong_way(results: &Results) -> bool {
    every(results, |inputs| [inputs[0] >> TIMES_8, inputs[1] << DIVIDED_BY_4])
}

fn by_the_number(results: &Results) -> bool {
    every(results, |inputs| [inputs[0] << EIGHT, inputs[1] >> FOUR])
}

fn signed(results: &Results) -> bool {
    every(results, |inputs| [inputs[0] << TIMES_8, ((inputs[1] as i64) >> DIVIDED_BY_4) as u64])
}

/// 1 and 4, bits that fall off the bottom, 0, and the top bit set.
const EDGE_CASES: [Inputs; 4] = [[1, 4, 0, 0, 0, 0, 0, 0], [5, 7, 0, 0, 0, 0, 0, 0], [0, 3, 0, 0, 0, 0, 0, 0], [3, TOP_BIT, 0, 0, 0, 0, 0, 0]];

pub static SHIFTS: Level = Level {
    name: "shifts",
    title: "Shift to multiply and divide",
    goal: "Multiply x0 by 8, and divide x1 by 4, with shifts.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Here's a trick computers love!", b"Moving every bit one place left", b"doubles a number, just as adding a 0", b"multiplies by ten in decimal."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Multiply x0 by 8, and divide x1", b"by 4, with no mul or udiv at all."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: lsl x0, x0, #1 shifts left", b"one place, and lsr shifts right.", b"How many doublings make 8?"] },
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
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: wrong_way, says: |_, out| out.write_str("Those went the wrong way: left multiplies, right divides.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: by_the_number,
            says: |_, out| out.write_str("A shift counts doublings, not the number: 8 is 2 times 2 times 2, three doublings."),
        },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: signed,
            says: |_, out| out.write_str("Gotcha! With the top bit set, the shift filled with 1s. That's asr, for signed numbers; lsr fills with 0s."),
        },
    ],
};
