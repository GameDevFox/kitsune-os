//! Entering a number known in decimal, the user's design of 2026-12-12: "Decimal mode" in
//! `docs/vision.md`. Making room for digits before entering any, with `MoreDigits`, the right
//! trigger, starts it, at `MIN_SLOTS`, and each more is one more, up to as many as the number
//! can have; `FewerDigits`, the left trigger, takes one back, and past the least goes back to
//! hex. The digits are then entered from the left, the highest place first, and each button
//! is labelled with the total it would make, so pressing, place after place, the biggest label
//! that isn't past a number enters it. A label no digits after it could bring within the
//! number's range, or to a multiple of its step, is greyed, and pressing it does nothing.

use core::fmt::{self, Write};

use super::{Number, Step, BITS_PER_DIGIT, HEX};
use crate::Action;

/// The digits the right trigger first makes room for: one needs no room made, as pressing it
/// is quicker.
pub const MIN_SLOTS: u32 = 2;
/// Thousands, separated by commas in a decimal number.
const GROUP: u64 = 1000;
const GROUP_DIGITS: usize = 3;

impl Number {
    /// Whether it's being entered in decimal.
    pub fn is_decimal(&self) -> bool {
        self.slots > 0
    }

    /// How many places there's room for, in decimal; 0 in hex.
    pub fn slots(&self) -> u32 {
        self.slots
    }

    /// Whether the right trigger would make room for another digit, or start decimal.
    pub fn can_make_room(&self) -> bool {
        self.entered == 0 && self.most >= MIN_SLOTS && self.slots < self.most
    }

    /// The value of a digit in the next place to fill, in decimal.
    fn place(&self) -> i128 {
        i128::from(HEX).pow(self.slots - self.entered - 1)
    }

    fn sign(&self) -> i128 {
        if self.negative { -1 } else { 1 }
    }

    /// What the number would be with `digit` entered next, in decimal: its label.
    pub fn total_if(&self, digit: u8) -> i64 {
        let total = self.sign() * (i128::from(self.size) + i128::from(digit) * self.place());
        i64::try_from(total).unwrap_or(if total < 0 { i64::MIN } else { i64::MAX })
    }

    /// Whether `digit` can be entered next: whether some digits after it make a number in
    /// range, and a multiple of its step.
    pub fn possible(&self, digit: u8) -> bool {
        if !self.is_decimal() || !self.has_room() {
            return false;
        }
        let place = self.place();
        let least = i128::from(self.size) + i128::from(digit) * place;
        // What the places after it can add, at most.
        let rest = place - 1;
        let (low, high) = if self.negative { (-(least + rest), -least) } else { (least, least + rest) };
        let (low, high) = (low.max(self.range.lowest.into()), high.min(self.range.highest.into()));
        let step = i128::from(self.range.step.max(1));
        let first = low + (step - low.rem_euclid(step)) % step;
        first <= high
    }

    /// The furthest it can reach, below 0 and above, with the digits there's room for, in
    /// range and multiples of its step.
    pub fn reach(&self) -> (i64, i64) {
        let most = i128::from(HEX).pow(self.room()) - 1;
        let step = i128::from(self.range.step.max(1));
        let highest = most.min(self.range.highest.into());
        let lowest = (-most).max(self.range.lowest.into());
        let highest = highest - highest.rem_euclid(step);
        let lowest = lowest + (step - lowest.rem_euclid(step)) % step;
        (lowest as i64, highest as i64)
    }

    /// The digit in place `index` from the left.
    fn digit_at(&self, index: u32) -> u64 {
        self.size >> (BITS_PER_DIGIT * (self.slots - index - 1)) & u64::from(HEX - 1)
    }

    pub(super) fn act_decimal(&mut self, action: Action, was_full: bool, fits: impl FnOnce(Option<i64>) -> bool) -> Step {
        match action {
            Action::MoreDigits if self.can_make_room() => self.slots = self.slots.max(MIN_SLOTS - 1) + 1,
            Action::FewerDigits if self.entered == 0 && self.slots > 0 => self.slots = if self.slots > MIN_SLOTS { self.slots - 1 } else { 0 },
            Action::MoreDigits | Action::FewerDigits => return Step::Unchanged,
            Action::Char(b'-') if self.signed => self.negative = !self.negative,
            Action::Char(byte) if !was_full => {
                let Some(digit) = char::from(byte).to_digit(HEX).and_then(|digit| u8::try_from(digit).ok()) else { return Step::Unchanged };
                if !self.possible(digit) {
                    return Step::Unchanged;
                }
                self.size += u64::from(digit) << (BITS_PER_DIGIT * (self.slots - self.entered - 1));
                self.entered += 1;
            }
            Action::Back if self.entered > 0 => {
                self.entered -= 1;
                self.size &= !(u64::from(HEX - 1) << (BITS_PER_DIGIT * (self.slots - self.entered - 1)));
            }
            Action::Back => return Step::GivenUp,
            Action::Confirm if self.fits => return Step::Finished,
            _ => return Step::Unchanged,
        }
        self.changed(action, was_full, fits)
    }

    /// Writes the digits so far from the left, before a `_` for each still to come, as `0x3e_`.
    pub(super) fn write_from_left(&self, out: &mut impl Write) -> fmt::Result {
        out.write_str(if self.negative { "-0x" } else { "0x" })?;
        (0..self.entered).try_for_each(|index| write!(out, "{:x}", self.digit_at(index)))?;
        (self.entered..self.slots).try_for_each(|_| out.write_char('_'))
    }
}

/// Writes `value` in decimal with its thousands separated by commas, as `-1,048,576`.
pub fn write_decimal(value: i64, out: &mut impl Write) -> fmt::Result {
    if value < 0 {
        out.write_char('-')?;
    }
    let size = value.unsigned_abs();
    let mut divisor = 1;
    while size / divisor >= GROUP {
        divisor *= GROUP;
    }
    write!(out, "{}", size / divisor)?;
    while divisor > 1 {
        divisor /= GROUP;
        write!(out, ",{:0width$}", size / divisor % GROUP, width = GROUP_DIGITS)?;
    }
    Ok(())
}
