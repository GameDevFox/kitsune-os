//! Calling a helper, then saving the return address: World 8's first two levels. Each opens on
//! a helper already written, which counts x0's 1 bits into x0, using x9 and x10 as it goes, and
//! limits the program's rows, so that calling it is shorter than writing it out again.

use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::pitfalls::{Pitfall, Results};
use crate::{Answer, Inputs, Level, Line, Random, RANDOM_CASES};

/// The helper, as `as` writes it: `count`, from its first row to its `ret`.
const COUNT: [u32; 8] = [
    0xd280_0009, // mov x9, #0
    0xb400_00a0, // cbz x0, the mov after the loop
    0x9240_000a, // and x10, x0, #1
    0x8b0a_0129, // add x9, x9, x10
    0xd341_fc00, // lsr x0, x0, #1
    0x17ff_fffc, // b back to the cbz
    0xaa09_03e0, // mov x0, x9
    0xd65f_03c0, // ret
];
/// `b` over the helper, to the row after it, where the learner's own code goes.
const JUMP_OVER: u32 = 0x1400_0009;
const RET: u32 = 0xd65f_03c0;

/// Rows a program may have beyond what it starts with: room to call the helper, not to write
/// it out again.
const CALL_ROOM: usize = 7;
const SAVE_ROOM: usize = 11;

const fn starting(first: u32) -> [u32; COUNT.len() + 1] {
    let mut words = [first; COUNT.len() + 1];
    let mut place = 0;
    while place < COUNT.len() {
        words[place + 1] = COUNT[place];
        place += 1;
    }
    words
}

static CALL_START: [u32; COUNT.len() + 1] = starting(JUMP_OVER);
static SAVE_START: [u32; COUNT.len() + 1] = starting(RET);

fn bits(value: u64) -> u64 {
    u64::from(value.count_ones())
}

fn inputs(random: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[..3].iter_mut().for_each(|input| *input = random.next_u64());
    inputs
}

fn two(inputs: &Inputs) -> Answer {
    [bits(inputs[0]) + bits(inputs[1]), 0, 0, 0]
}

fn three(inputs: &Inputs) -> Answer {
    [bits(inputs[0]) + bits(inputs[1]) + bits(inputs[2]), 0, 0, 0]
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn only_x0(results: &Results) -> bool {
    results.every_failure(|case| got(results, case) == Some(bits(case.inputs[0])))
}

/// Kept the first count in x9, which the second call counted in, so the last count twice.
fn kept_in_x9(results: &Results) -> bool {
    results.every_failure(|case| {
        let last = case.inputs[..results.level.input_count].last().copied().unwrap_or_default();
        got(results, case) == Some(2 * bits(last))
    })
}

fn never_finished(results: &Results) -> bool {
    results.every_failure(|case| matches!(case.ran, Ran::TooLong))
}

const KEPT_IN_X9: Pitfall = Pitfall {
    eyes: Eyes::Open,
    mouth: Mouth::Open,
    applies: kept_in_x9,
    says: |_, out| out.write_str("The helper uses x9 and x10 for itself, so whatever you kept there was written over. Keep it in x19 or above, which it leaves alone."),
};

/// Edge cases: nothing set, every bit set, and one bit in each.
const NONE: u64 = 0;
const ALL: u64 = u64::MAX;
const TOP: u64 = 1 << 63;

pub static CALL: Level = Level {
    name: "call",
    title: "Call a helper",
    goal: "Leave how many 1 bits x0 and x1 have between them in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"I've written you a helper! It counts", b"the 1 bits in x0, into x0. Use it to", b"count the 1 bits in x0 and x1."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"bl count jumps to it, and puts the", b"way back in x30. Its ret jumps back", b"there, to the row after the bl."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Write yours below it: the first row", b"jumps over it, to there. Room's", b"short, so call it, don't copy it!"] },
    ],
    input_count: 2,
    starting: &CALL_START,
    compared: &[0],
    edge_cases: &[[NONE, NONE, 0, 0, 0, 0, 0, 0], [ALL, 1, 0, 0, 0, 0, 0, 0], [TOP, ALL, 0, 0, 0, 0, 0, 0]],
    random_cases: RANDOM_CASES,
    inputs,
    answer: two,
    pitfalls: &[
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: only_x0, says: |_, out| out.write_str("That's only x0's 1 bits. Call the helper again, for x1's.") },
        KEPT_IN_X9,
    ],
    memory: None,
    most_rows: Some(CALL_START.len() + CALL_ROOM),
    threads: 1,
    hardware: None,
};

pub static SAVE_RETURN: Level = Level {
    name: "save-return",
    title: "Save the return address",
    goal: "Return with how many 1 bits x0, x1 and x2 have in x0.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"This time your program is a helper", b"too: something called it, and its", b"ret goes back there. Count the 1", b"bits in x0, x1 and x2."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Write yours above my helper, before", b"the ret that ends it, so it doesn't", b"run on into mine."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Careful with that ret, though...", b"where does it go?"] },
    ],
    input_count: 3,
    starting: &SAVE_START,
    compared: &[0],
    edge_cases: &[[NONE, NONE, NONE, 0, 0, 0, 0, 0], [ALL, 1, TOP, 0, 0, 0, 0, 0], [1, ALL, 1, 0, 0, 0, 0, 0]],
    random_cases: RANDOM_CASES,
    inputs,
    answer: three,
    pitfalls: &[
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: never_finished,
            says: |_, out| {
                out.write_str("It never got back! bl put its own way back in x30, over the one your ret needed, so ret went back into your program instead. Copy x30 somewhere safe, x19 or above, before calling, and put it back before ret.")
            },
        },
        KEPT_IN_X9,
    ],
    memory: None,
    most_rows: Some(SAVE_START.len() + SAVE_ROOM),
    threads: 1,
    hardware: None,
};
