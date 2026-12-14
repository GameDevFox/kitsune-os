//! The second lesson without code: entering numbers with the controller, the user's design of
//! 2026-12-12. Aki coaches two in hex and two in decimal a press at a time, then three of each
//! are left to the learner, each harder than the last. It's for a controller only, the user's
//! call: on a keyboard a number is just typed.

use protocol::{Eyes, Mouth};

use crate::coach::Mode;
use crate::lesson::{Entering, Lesson, Step, Target};
use crate::Line;

/// The hex the user's example shows: X, then the right stick left.
const FIRST_HEX: u64 = 0x2a;
/// A digit from each group but the face buttons, and one of those.
const SECOND_HEX: u64 = 0x3f7;
const FIRST_DECIMAL: u64 = 42;
/// The user's example: 768, then 992, then 1,000.
const SECOND_DECIMAL: u64 = 1000;
/// On your own, in hex: 2 digits, then 3, then 4.
const HEX_RANGES: [(u64, u64); 3] = [(0x10, 0xff), (0x100, 0xfff), (0x1000, 0xffff)];
/// And in decimal: 2 places, then 3, then 4.
const DECIMAL_RANGES: [(u64, u64); 3] = [(20, 250), (1000, 4000), (10_000, 60_000)];

const fn coached(target: u64, mode: Mode) -> Step {
    Step::Enter(Entering { target: Target::Is(target), mode, coached: true })
}

const fn alone((lowest, highest): (u64, u64), mode: Mode) -> Step {
    Step::Enter(Entering { target: Target::Between(lowest, highest), mode, coached: false })
}

pub static NUMBERS_LESSON: Lesson = Lesson {
    name: "numbers",
    title: "Entering numbers",
    steps: &[
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now let's enter numbers with the", b"controller! Every button is one hex", b"digit, always the same one, and the", b"chart shows which."] }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"{A} {B} {X} {Y} are 0 to 3, the D-pad", b"4 to 7, and flicking a stick 8 to f:", b"the right one 8 to b, the left c to f."] }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Digits come in from the right, as on", b"a calculator. {LB} erases one, and", b"{RB} finishes. Let's try one together!"] }),
        coached(FIRST_HEX, Mode::Hex),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Nice! Now a longer one, with", b"a stick, the D-pad and a button."] }),
        coached(SECOND_HEX, Mode::Hex),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Here's a trick for a number you know", b"in decimal. Press {RT} before any digit,", b"and each button shows the total", b"pressing it would make, in decimal."] }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Then, place by place, press the", b"biggest that isn't past the number", b"you want. Let's try 42!"] }),
        coached(FIRST_DECIMAL, Mode::Decimal),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Great! Now 1,000, which needs", b"three places."] }),
        coached(SECOND_DECIMAL, Mode::Decimal),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Grin, text: &[b"You've got it! Now on your own:", b"three in hex, each a digit longer,", b"with no help from me this time."] }),
        alone(HEX_RANGES[0], Mode::Hex),
        alone(HEX_RANGES[1], Mode::Hex),
        alone(HEX_RANGES[2], Mode::Hex),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Smile, text: &[b"Now three in decimal. Use {RT}'s", b"decimal mode, or work out the hex", b"in your head: either's fine."] }),
        alone(DECIMAL_RANGES[0], Mode::Decimal),
        alone(DECIMAL_RANGES[1], Mode::Decimal),
        alone(DECIMAL_RANGES[2], Mode::Decimal),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"That's it! You can enter any number", b"now, in hex or decimal, wherever", b"one's asked for."] }),
    ],
};
