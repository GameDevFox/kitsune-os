//! The first coding level: put 42 in x0, with one `movz`, to learn the controls before an
//! instruction's form matters, as "The first coding level sets a register" in
//! `docs/vision.md` lays out. A constant needs one case, not random ones.

use protocol::{Eyes, Mouth};

use crate::check::CaseResult;
use crate::pitfalls::{Pitfall, Results};
use crate::{Answer, Inputs, Level, Line, Random};

const ANSWER: u64 = 42;
/// What x0 holds to start with: anything but 42, so doing nothing fails.
const STARTING_X0: u64 = 7;
/// 42 read as hex, which `#0x42` gives: the slip that shows hex isn't known yet.
const AS_HEX: u64 = 0x42;
/// `movz` shifts its number by a multiple of this, with `lsl`.
const HALFWORD_BITS: u32 = 16;
const SHIFTS: u32 = 4;

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn hex(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(AS_HEX))
}

/// How far 42 was shifted, in bits, if that's what x0 got.
fn shifted_by(results: &Results) -> Option<u32> {
    let got = results.first_failure().and_then(|case| got(results, case))?;
    (1..SHIFTS).map(|shifts| shifts * HALFWORD_BITS).find(|&by| got == ANSWER << by)
}

const EDGE_CASES: [Inputs; 1] = [[STARTING_X0, 0, 0, 0, 0, 0, 0, 0]];

pub static MOVZ: Level = Level {
    name: "movz",
    title: "Put a number in a register",
    goal: "Put 42 in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Let's start small!", b"Put the number 42 in x0."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: movz puts a number in a register.", b"It takes the register, then the number."] },
    ],
    input_count: 0,
    starting: &[],
    compared: &[0],
    edge_cases: &EDGE_CASES,
    random_cases: 0,
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs: |_: &mut dyn Random| EDGE_CASES[0],
    answer: |_| -> Answer { [ANSWER, 0, 0, 0] },
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: hex,
            says: |_, out| out.write_str("That's 66! The 0x in #0x42 makes it hex, where 42 means 66. Leave off the 0x for 42. The hex lesson, first on the list, explains it all."),
        },
        Pitfall {
            eyes: Eyes::Embarrassed,
            mouth: Mouth::Pout,
            applies: |results| shifted_by(results).is_some(),
            says: |results, out| write!(out, "That's 42 shifted left by {} bits! Leave off the lsl.", shifted_by(results).unwrap_or_default()),
        },
    ],
};
