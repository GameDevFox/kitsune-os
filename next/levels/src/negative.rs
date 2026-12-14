//! Negative numbers, as two's complement: counting back from 0 wraps to the top, so the top
//! half stands for the negatives. In a byte first, as it's short, then a whole register.

use protocol::{Eyes, Mouth};

use crate::lesson::{Asking, Base, Choice, Lesson, Step, CHOICES};
use crate::{below, Line, Random};

/// A byte's numbers, and its top bit, the sign.
const BYTE_SIZE: u64 = 0x100;
const BYTE_SIGN: u64 = 0x80;
const BYTE_MOST: u64 = 0xff;
/// Asked about -1 to -16, short enough to count back.
const LARGEST_ASKED: u64 = 16;
/// -1 to -9 in a register.
const LARGEST_IN_REGISTER: u64 = 9;
const REGISTER_SIGN: u64 = 1 << 63;

const fn right(value: u64) -> Choice {
    Choice { value, wrong: None }
}

const fn wrong(value: u64, why: &'static str) -> Choice {
    Choice { value, wrong: Some(why) }
}

fn asked(random: &mut dyn Random, largest: u64) -> u64 {
    1 + below(random, largest)
}

/// -n in a byte, asked about by the byte, 0x100 - n.
fn minus_in_byte(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let n = asked(random, LARGEST_ASKED);
    let value = BYTE_SIZE - n;
    (
        value,
        [
            right(value),
            wrong(BYTE_SIGN | n, "That's the top bit set on the number: a fine idea, but not what computers do. Count back from 0x100."),
            wrong(BYTE_MOST & !n, "So close! That's every bit flipped, one short of minus. Flip them, then add 1."),
            wrong(n, "That's the number without its minus. Count back from 0, which wraps to 0xff."),
        ],
    )
}

/// A byte with its top bit set, as a signed number.
fn signed_byte(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let n = asked(random, LARGEST_ASKED);
    let value = BYTE_SIZE - n;
    (
        value,
        [
            right(n.wrapping_neg()),
            wrong(value, "That's it read as unsigned. With the top bit set, it's negative."),
            wrong((n - 1).wrapping_neg(), "One off: 0xff is -1, so count back from there."),
            wrong(n, "That's how far below 0 it is, but it needs its minus."),
        ],
    )
}

/// -n in a register: the same, but 64 bits.
fn minus_in_register(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let n = asked(random, LARGEST_IN_REGISTER);
    let value = n.wrapping_neg();
    (
        value,
        [
            right(value),
            wrong(BYTE_SIZE - n, "That's minus it in a byte. A register is 64 bits: the fs go all the way up."),
            wrong(!n, "So close! That's every bit flipped, one short of minus. Flip them, then add 1."),
            wrong(REGISTER_SIGN | n, "That's the top bit set on the number. Count back from 0 instead."),
        ],
    )
}

pub static NEGATIVE_LESSON: Lesson = Lesson {
    name: "negative",
    title: "Negative numbers",
    steps: &[
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"What about numbers below 0?", b"A register holds only bits, with", b"nowhere for a minus sign."] }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"So count back from 0, as an old", b"car's mileage rolls back to 99999.", b"In a byte, 0 minus 1 wraps round", b"to 0xff. So 0xff stands for -1!"] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's -{} in a byte?", BYTE_SIZE - value), answered: Base::Hex, make: minus_in_byte }),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"The top bit says which: from 0x80 up", b"is negative, 0x80 the lowest, -128.", b"Read that way, a number is signed."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0x{value:x} as a signed byte?"), answered: Base::Signed, make: signed_byte }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Smile, text: &[b"A register's just longer: 64 bits.", b"-1 is sixteen fs, 0xffffffffffffffff."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's -{} in a register?", value.wrapping_neg()), answered: Base::Hex, make: minus_in_register }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Grin, text: &[b"That's two's complement! Adding needs", b"nothing new: -1 + 1 wraps round to 0,", b"just as it should."] }),
    ],
};
