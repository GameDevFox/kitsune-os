//! Aki coaching a number's entry with the controller, a step at a time, the user's idea of
//! 2026-12-12: from the number as it stands, what to press next, or what went wrong and how
//! to undo it. It only reads the number and says; the lesson shows it.

use core::fmt::{self, Write};

use actions::digits::{FACE, LEFT_STICK, PAD, RIGHT_STICK, WAYS};
use actions::number::{write_decimal, Number, MIN_SLOTS};
use actions::stick::Direction;

const HEX: u64 = 16;
const BITS_PER_DIGIT: u32 = 4;

/// Which way the number's coached in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hex,
    Decimal,
}

/// What went wrong, for `Coaching::Erase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// A hex digit that isn't the target's.
    Digit,
    /// In decimal, a digit that takes it past the target.
    Past,
    /// In decimal, one that leaves it short, which the places after can't make up.
    Short,
    /// Entered in the other mode.
    Mode,
    /// In decimal, too few places for the target.
    Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coaching {
    /// Press the button for this digit.
    Digit(u8),
    /// It's all in: RB finishes.
    Finish,
    /// The right trigger: start decimal, or another place.
    MoreRoom,
    /// The left trigger: one place too many, or back to hex.
    LessRoom,
    /// LB, to erase what's wrong.
    Erase(Wrong),
}

/// How many digits `target` takes in hex.
fn digits_in(target: u64) -> u32 {
    (1..).find(|&digits| target >> (BITS_PER_DIGIT * digits) == 0).unwrap_or(1)
}

fn digit_at(target: u64, place: u32) -> u8 {
    (target >> (BITS_PER_DIGIT * place) & (HEX - 1)) as u8
}

/// What to do next to enter `target`, from `number` as it stands, in `mode`.
pub fn coach(target: u64, mode: Mode, number: &Number) -> Coaching {
    let entered = number.entered();
    let value = number.value().map_or(0, |value| value.unsigned_abs());
    match (mode, number.is_decimal()) {
        (Mode::Hex, true) if entered == 0 => Coaching::LessRoom,
        (Mode::Decimal, false) if entered == 0 => Coaching::MoreRoom,
        (Mode::Hex, true) | (Mode::Decimal, false) => Coaching::Erase(Wrong::Mode),
        (Mode::Hex, false) => {
            let digits = digits_in(target);
            if value == target {
                Coaching::Finish
            } else if entered < digits && value == target >> (BITS_PER_DIGIT * (digits - entered)) {
                Coaching::Digit(digit_at(target, digits - entered - 1))
            } else {
                Coaching::Erase(Wrong::Digit)
            }
        }
        (Mode::Decimal, true) => {
            let (slots, places) = (number.slots(), digits_in(target).max(MIN_SLOTS));
            if entered == 0 && slots != places {
                return if slots < places { Coaching::MoreRoom } else { Coaching::LessRoom };
            }
            if slots < places {
                return Coaching::Erase(Wrong::Room);
            }
            let rest = BITS_PER_DIGIT * (slots - entered);
            let so_far = target >> rest << rest;
            if value == target {
                return Coaching::Finish;
            }
            match value.cmp(&so_far) {
                core::cmp::Ordering::Equal => Coaching::Digit(digit_at(target, slots - entered - 1)),
                core::cmp::Ordering::Greater => Coaching::Erase(Wrong::Past),
                core::cmp::Ordering::Less => Coaching::Erase(Wrong::Short),
            }
        }
    }
}

fn way(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Right => "right",
        Direction::Left => "left",
        _ => "up",
    }
}

/// Says how to enter `digit`, with its button's picture, as `press {Y}` or `flick {RS} left`.
pub fn write_button(digit: u8, out: &mut dyn Write) -> fmt::Result {
    let character = b"0123456789abcdef"[usize::from(digit & 0xf)];
    let place = |digits: &[u8; 4]| digits.iter().position(|&each| each == character);
    if let Some(place) = place(&actions::digits::FACE_DIGITS) {
        return write!(out, "press {{{:?}}}", FACE[place]);
    }
    if let Some(place) = place(&actions::digits::PAD_DIGITS) {
        return write!(out, "press {{{:?}}}", PAD[place]);
    }
    let (stick, place) = match place(&RIGHT_STICK) {
        Some(place) => ("RS", place),
        None => ("LS", place(&LEFT_STICK).unwrap_or_default()),
    };
    write!(out, "flick {{{stick}}} {}", way(WAYS[place]))
}

fn write_target(target: u64, mode: Mode, out: &mut dyn Write) -> fmt::Result {
    match mode {
        Mode::Hex => write!(out, "0x{target:x}"),
        Mode::Decimal => write_decimal(target as i64, &mut Adapter(out)),
    }
}

/// `write_decimal` takes a sized writer.
struct Adapter<'a>(&'a mut dyn Write);

impl Write for Adapter<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.write_str(text)
    }
}

/// What Aki says for `coaching`, entering `target` in `mode`, with `number` as it stands.
pub fn write_coaching(coaching: Coaching, target: u64, mode: Mode, number: &Number, out: &mut dyn Write) -> fmt::Result {
    match coaching {
        Coaching::Digit(digit) => match mode {
            Mode::Hex => {
                write!(out, "{} {digit:x}: ", if number.entered() == 0 { "First," } else { "Next," })?;
                write_button(digit, out)?;
                out.write_str(".")
            }
            Mode::Decimal => {
                out.write_str("The biggest that isn't past ")?;
                write_target(target, mode, out)?;
                out.write_str(" is ")?;
                write_decimal(number.total_if(digit), &mut Adapter(out))?;
                out.write_str(": ")?;
                write_button(digit, out)?;
                out.write_str(".")
            }
        },
        Coaching::Finish => {
            out.write_str("That's ")?;
            write_target(target, mode, out)?;
            out.write_str("! {RB} finishes it.")
        }
        Coaching::MoreRoom if !number.is_decimal() => out.write_str("{RT} starts decimal mode, with 2 places."),
        Coaching::MoreRoom => {
            write_target(target, mode, out)?;
            write!(out, " needs {} places: {{RT}} makes one more.", digits_in(target).max(MIN_SLOTS))
        }
        Coaching::LessRoom if mode == Mode::Hex => out.write_str("That's decimal mode. {LT} takes its places back, to hex."),
        Coaching::LessRoom => out.write_str("That's a place too many: {LT} takes it back."),
        Coaching::Erase(wrong) => {
            match wrong {
                Wrong::Digit => {
                    write!(out, "Oops, that's 0x{:x}. {{LB}} erases the last digit.", number.value().unwrap_or_default())
                }
                Wrong::Past => {
                    out.write_str("Oops, that's past ")?;
                    write_target(target, mode, out)?;
                    out.write_str(". {LB} erases it.")
                }
                Wrong::Short => {
                    out.write_str("That's short of ")?;
                    write_target(target, mode, out)?;
                    out.write_str(", and the places after can't make up the gap. {LB} erases it.")
                }
                Wrong::Mode if mode == Mode::Hex => out.write_str("Those went in as decimal. {LB} erases them, then {LT} goes back to hex."),
                Wrong::Mode => out.write_str("That went in as hex. {LB} erases it, then {RT} starts decimal."),
                Wrong::Room => {
                    out.write_str("There aren't places enough for ")?;
                    write_target(target, mode, out)?;
                    out.write_str(". {LB} erases, then {RT} makes more room.")
                }
            }
        }
    }
}
