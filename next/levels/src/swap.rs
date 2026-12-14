//! Swap two registers. The usual slip is copying one over the other first, losing it; a spare
//! register, or eor three times, gets round that.

use protocol::{Eyes, Mouth};

use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// Random inputs are 16 bits, to be easy to read as hex.
const LARGEST_RANDOM: u64 = 0x1_0000;

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = below(random, LARGEST_RANDOM);
    inputs[1] = below(random, LARGEST_RANDOM);
    inputs
}

fn answer(inputs: &Inputs) -> Answer {
    [inputs[1], inputs[0], 0, 0]
}

/// Both ended as one of them.
fn written_over(results: &Results) -> bool {
    results.every_failure(|case| case.got(results.level).is_some_and(|got| got[0] == got[1] && case.inputs[..2].contains(&got[0])))
}

const EDGE_CASES: [Inputs; 3] = [[3, 5, 0, 0, 0, 0, 0, 0], [0, 7, 0, 0, 0, 0, 0, 0], [u64::MAX, 1, 0, 0, 0, 0, 0, 0]];

pub static SWAP: Level = Level {
    name: "swap",
    title: "Swap two registers",
    goal: "Swap x0 and x1, so each holds the other's number.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"This one sounds easy...", b"Swap x0 and x1, so each ends up", b"holding the other's number."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Careful: mov x0, x1 writes over x0,", b"and then its number's gone.", b"A third register can hold it."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Bonus: eor x0, x0, x1 mixes them,", b"and eor with x1 again unmixes.", b"Three eors swap with no spare!"] },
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
    pitfalls: &[Pitfall {
        eyes: Eyes::Embarrassed,
        mouth: Mouth::Pout,
        applies: written_over,
        says: |_, out| out.write_str("Both ended the same: one copy wrote over the other's number before it was saved. Keep it in another register first."),
    }],
};
