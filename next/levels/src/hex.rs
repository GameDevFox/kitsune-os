//! The first lesson without code: reading and writing hex, which every register is shown in.
//! The `movz` level's hex slip is what not knowing it looks like.

use protocol::{Eyes, Mouth};

use crate::lesson::{Asking, Base, Choice, Lesson, Step, CHOICES};
use crate::{below, Line, Random};

const HEX: u64 = 16;
const DECIMAL: u64 = 10;
/// The digits written with letters, a to f, are 10 to 15.
const FIRST_LETTER: u64 = 10;
const BYTE_MOST: u64 = 0xff;
/// ff misread as decimal's biggest two digits.
const NINES: u64 = 99;
/// 0xff without its last digit.
const F_SIXTEENS: u64 = 0xf0;
/// The left digit of a two-digit question, from 2 to 9, so it's past the teens and stays a
/// digit decimal has too.
const LEFT_LOWEST: u64 = 2;
const LEFT_CHOICES: u64 = 8;
/// The left digit of a number to write in hex, from 1 to 9.
const TO_HEX_LEFT_CHOICES: u64 = 9;

const fn right(value: u64) -> Choice {
    Choice { value, wrong: None }
}

const fn wrong(value: u64, why: &'static str) -> Choice {
    Choice { value, wrong: Some(why) }
}

/// A letter digit, a to f, in decimal: the right one, and the three after it, round from f.
fn letter(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    const WHY: &str = "Count on from a, which is 10: a, b, c, d, e and f are 10 to 15.";
    let letters = HEX - FIRST_LETTER;
    let place = below(random, letters);
    let other = |by: u64| FIRST_LETTER + (place + by) % letters;
    (FIRST_LETTER + place, [right(FIRST_LETTER + place), wrong(other(1), WHY), wrong(other(2), WHY), wrong(other(3), WHY)])
}

/// 0x10 to 0x1f in decimal.
fn teens(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let ones = below(random, HEX);
    let value = HEX + ones;
    (
        value,
        [
            right(value),
            wrong(DECIMAL + ones, "That's reading the 1 as ten, as in decimal. In hex it's worth sixteen."),
            wrong(ones, "That leaves out the 1 on the left, which is worth sixteen."),
            wrong(value + 1, "So close! Count the right digit again."),
        ],
    )
}

/// Two digits, the left one 2 to 9, in decimal.
fn two_digits(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let sixteens = LEFT_LOWEST + below(random, LEFT_CHOICES);
    let ones = below(random, HEX);
    let value = sixteens * HEX + ones;
    (
        value,
        [
            right(value),
            wrong(sixteens * DECIMAL + ones, "That's reading the left digit as tens. In hex each one's worth sixteen."),
            wrong(sixteens + ones, "That adds the two digits up. The left one's worth sixteen times as much."),
            wrong(value + HEX, "One sixteen too many: count the left digit again."),
        ],
    )
}

/// The decimal digits of `value` read as hex, as 42 becomes 0x42.
fn as_hex_digits(value: u64) -> u64 {
    let (mut rest, mut result, mut place) = (value, 0, 1);
    while rest > 0 {
        result += rest % DECIMAL * place;
        rest /= DECIMAL;
        place *= HEX;
    }
    result
}

/// A number from 26 to 159 whose hex ends in a letter, written in hex.
fn to_hex(random: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    let sixteens = 1 + below(random, TO_HEX_LEFT_CHOICES);
    let ones = FIRST_LETTER + below(random, HEX - FIRST_LETTER);
    let value = sixteens * HEX + ones;
    (
        value,
        [
            right(value),
            wrong(as_hex_digits(value), "That's the decimal digits with 0x in front, which makes a different number."),
            wrong(ones * HEX + sixteens, "The digits are the wrong way round: the sixteens go on the left."),
            wrong(value + HEX, "One sixteen too many: how many whole sixteens fit?"),
        ],
    )
}

fn byte(_: &mut dyn Random) -> (u64, [Choice; CHOICES]) {
    (
        BYTE_MOST,
        [
            right(BYTE_MOST),
            wrong(BYTE_MOST + 1, "Just one over: that's 0x100."),
            wrong(NINES, "That's ff read as nines. f is fifteen, the biggest hex digit."),
            wrong(F_SIXTEENS, "Nearly: that's fifteen sixteens, 0xf0. Add the last f, which is 15."),
        ],
    )
}

pub static HEX_LESSON: Lesson = Lesson {
    name: "hex",
    title: "Counting in hex",
    steps: &[
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Before any code, let's talk numbers!", b"We usually count in tens: ten digits,", b"0 to 9. After 9, a new column starts:", b"10 is one ten, and no ones."] }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Computers like sixteens, as they're", b"made of bits. So programmers count in", b"hex, with sixteen digits: 0 to 9,", b"then a, b, c, d, e and f."] }),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"a is 10, b is 11, and so on,", b"up to f, which is 15."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's hex {value:x} in decimal?"), answered: Base::Decimal, make: letter }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Smile, text: &[b"After f comes 10, which in hex means", b"one sixteen and no ones: sixteen.", b"We write 0x in front, as 0x10,", b"so it's never mistaken for ten."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0x{value:x} in decimal?"), answered: Base::Decimal, make: teens }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Each column's worth sixteen times", b"the one on its right. So 0x2a is", b"two sixteens and ten ones:", b"32 + 10, which is 42."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0x{value:x} in decimal?"), answered: Base::Decimal, make: two_digits }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Now the other way! 42 holds two whole", b"sixteens, 32, with 10 left over,", b"which is a. So 42 is 0x2a."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's {value} in hex?"), answered: Base::Hex, make: to_hex }),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Two hex digits make a byte, 8 bits:", b"0x00 up to 0xff. That's why hex is", b"everywhere: every two digits are", b"exactly one byte."] }),
        Step::Ask(Asking { ask: |value, out| write!(out, "What's 0x{value:x} in decimal?"), answered: Base::Decimal, make: byte }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Grin, text: &[b"That's hex! You'll see it in every", b"register. The 0x always says which."] }),
    ],
};
