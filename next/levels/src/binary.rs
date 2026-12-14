//! Counting in binary, after hex: columns worth 1, 2, 4 and 8, and a hex digit as four bits,
//! which the Bits world's masks and shifts lean on.

use protocol::{Eyes, Mouth};

use crate::lesson::{Asking, Base, Choice, Lesson, Step, CHOICES};
use crate::{below, Line, Random};

const DECIMAL: u64 = 10;
const BINARY: u64 = 2;
/// Four-digit binary numbers, 0b1000 to 0b1111, and the left column's worth.
const FOUR_DIGITS_LOWEST: u64 = 8;
const FOUR_DIGITS: u64 = 8;
/// The left column of four misread as worth 4, as if counting columns.
const LEFT_MISREAD_BY: u64 = 4;
/// Numbers to write in binary whose bits read differently backwards, so reversing them is
/// always a wrong choice of its own.
const TO_BINARY: [u64; 7] = [6, 8, 10, 11, 12, 13, 14];
/// The hex digits a to e, likewise: f's bits read the same both ways.
const LETTERS_LOWEST: u64 = 0xa;
const LETTERS: u64 = 5;
const FOUR_BITS: u32 = 4;
const ONES_COLUMN: u64 = 1;
const FOURS_COLUMN: u64 = 4;

const fn right(value: u64) -> Choice {
    Choice { value, wrong: None }
}

const fn wrong(value: u64, why: &'static str) -> Choice {
    Choice { value, wrong: Some(why) }
}

/// The binary digits of `value` read as decimal, as 0b101 becomes 101.
fn as_decimal_digits(value: u64) -> u64 {
    let (mut rest, mut result, mut place) = (value, 0, 1);
    while rest > 0 {
        result += rest % BINARY * place;
        rest /= BINARY;
        place *= DECIMAL;
    }
    result
}

/// `value`'s lowest `bits` bits, backwards.
fn reversed(value: u64, bits: u32) -> u64 {
    value.reverse_bits() >> (u64::BITS - bits)
}

/// Four binary digits, in decimal.
fn to_decimal(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let value = FOUR_DIGITS_LOWEST + below(random, FOUR_DIGITS);
    (
        value,
        [
            right(value),
            wrong(as_decimal_digits(value), "That's the digits read as decimal. In binary each column's worth only twice the last."),
            wrong(u64::from(value.count_ones()), "That counts the 1s. Each one's worth its column: 8, 4, 2 and 1."),
            wrong(value - LEFT_MISREAD_BY, "The leftmost of four columns is worth 8: 1, 2, 4, then 8, going left."),
        ],
    )
}

fn to_binary(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let value = TO_BINARY[below(random, TO_BINARY.len() as u64) as usize];
    let bits = u64::BITS - value.leading_zeros();
    (
        value,
        [
            right(value),
            wrong(reversed(value, bits), "The bits are the wrong way round: the biggest column goes on the left."),
            wrong(value + 1, "One too many: check the 1s column."),
            wrong(value * BINARY, "That's twice the number: a 0 too many on the end."),
        ],
    )
}

/// A letter digit, a to e, as four bits.
fn from_hex(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let value = LETTERS_LOWEST + below(random, LETTERS);
    (
        value,
        [
            right(value),
            wrong(reversed(value, FOUR_BITS), "The bits are the wrong way round: the 8s column goes on the left."),
            wrong(value ^ ONES_COLUMN, "One bit's off, in the 1s column. Is the digit odd or even?"),
            wrong(value ^ FOURS_COLUMN, "One bit's off, in the 4s column: split it into 8, 4, 2 and 1."),
        ],
    )
}

pub static BINARY_LESSON: Lesson = Lesson {
    name: "binary",
    title: "Counting in binary",
    steps: &[
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Hex counts in sixteens. Underneath,", b"computers count in twos: binary,", b"with only 0 and 1. Each is a bit."] }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Each column's worth twice the one on", b"its right: 1, 2, 4, 8, going left.", b"0b101 is one 4, no 2, and one 1: 5.", b"0b in front says it's binary."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0b{value:b} in decimal?"), answered: Base::Decimal, make: to_decimal }),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Now the other way! 6 is one 4 and", b"one 2, and no 1: 0b110."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's {value} in binary?"), answered: Base::Binary, make: to_binary }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Smile, text: &[b"Here's why hex is handy: one hex", b"digit is exactly four bits. 0xf is", b"0b1111, and 0x9 is 0b1001."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0x{value:x} in binary?"), answered: Base::Binary, make: from_hex }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Grin, text: &[b"That's binary! A register holds 64", b"bits: sixteen hex digits, four bits", b"apiece."] }),
    ],
};
