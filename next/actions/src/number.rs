//! A number being entered a hex digit at a time, whatever it's for: digits come in from the
//! right, as on a calculator. Whoever wants one keeps it, passes it their actions, and says
//! what fits; `digits` is the controller's buttons for it, which a scene asks for with
//! `Offers::digits`. Making room for digits first, with `MoreDigits`, enters it in decimal
//! instead, from the left: see `decimal`.

use core::fmt::{self, Write};

use crate::Action;

mod decimal;
pub use decimal::{write_decimal, MIN_SLOTS};

const HEX: u32 = 16;
const BITS_PER_DIGIT: u32 = HEX.ilog2();
const MINUS: u8 = b'-';

/// The numbers that can go in, as far as decimal entry greys what can't: from `lowest` to
/// `highest`, multiples of `step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub lowest: i64,
    pub highest: i64,
    pub step: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number {
    size: u64,
    entered: u32,
    /// The most digits there's room for.
    most: u32,
    signed: bool,
    negative: bool,
    fits: bool,
    range: Range,
    /// In decimal, how many digits it has room for, from the left; in hex, 0.
    slots: u32,
}

/// What an action did to a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Unchanged,
    Changed,
    /// It's done, though `value` is `None` if nothing was entered.
    Finished,
    /// It was erased past its first digit.
    GivenUp,
}

/// How many hex digits `size` takes, which is 1 for 0.
fn digits_in(size: u64) -> u32 {
    (u64::BITS - size.leading_zeros()).div_ceil(BITS_PER_DIGIT).max(1)
}

impl Number {
    /// One with room for `largest`'s digits, which can be below 0 if it's `signed`.
    pub fn new(largest: u64, signed: bool) -> Self {
        let highest = i64::try_from(largest).unwrap_or(i64::MAX);
        let range = Range { lowest: if signed { -highest } else { 0 }, highest, step: 1 };
        Self { size: 0, entered: 0, most: digits_in(largest), signed, negative: false, fits: true, range, slots: 0 }
    }

    /// The same, saying exactly what can go in, for decimal entry to grey what can't.
    pub fn within(self, range: Range) -> Self {
        Self { range, ..self }
    }

    /// The number so far, if there's any of it.
    pub fn value(&self) -> Option<i64> {
        let size = i64::try_from(self.size).unwrap_or(i64::MAX);
        (self.entered > 0).then_some(if self.negative { -size } else { size })
    }

    /// Whether the number so far is one that's wanted, or there's none yet.
    pub fn fits(&self) -> bool {
        self.fits
    }

    pub fn signed(&self) -> bool {
        self.signed
    }

    /// How many digits are in.
    pub fn entered(&self) -> u32 {
        self.entered
    }

    /// Whether there's room for another digit.
    pub fn has_room(&self) -> bool {
        self.entered < self.room()
    }

    /// How many digits there's room for: as many as were made room for, in decimal.
    fn room(&self) -> u32 {
        if self.slots > 0 { self.slots } else { self.most }
    }

    /// Adds `by` to what's been entered, carrying into new digits if there's room for them,
    /// and returns whether it could.
    fn change(&mut self, by: i64) -> bool {
        let Some(value) = self.value().map(|value| value + by).filter(|&value| value >= 0 || self.signed) else { return false };
        let size = value.unsigned_abs();
        let digits = digits_in(size).max(self.entered);
        if digits > self.most {
            return false;
        }
        (self.size, self.negative, self.entered) = (size, value < 0, digits);
        true
    }

    /// Takes in an action. Whenever the number changes, `fits` is given its new value, `None`
    /// once it's all erased, and returns whether that's wanted. It can't finish on one that
    /// isn't, and finishes by itself on one that is when there's no room for more.
    pub fn act(&mut self, action: Action, fits: impl FnOnce(Option<i64>) -> bool) -> Step {
        let was_full = !self.has_room();
        if self.is_decimal() || matches!(action, Action::MoreDigits | Action::FewerDigits) {
            return self.act_decimal(action, was_full, fits);
        }
        match action {
            // Before its digits, among them or after.
            Action::Char(MINUS) if self.signed => self.negative = !self.negative,
            Action::Char(byte) if !was_full => {
                let Some(digit) = char::from(byte).to_digit(HEX) else { return Step::Unchanged };
                self.size = self.size << BITS_PER_DIGIT | u64::from(digit);
                self.entered += 1;
            }
            Action::Up if self.change(1) => {}
            Action::Down if self.change(-1) => {}
            Action::Back if self.entered > 0 => {
                self.size >>= BITS_PER_DIGIT;
                self.entered -= 1;
            }
            Action::Back => return Step::GivenUp,
            Action::Confirm if self.fits => return Step::Finished,
            _ => return Step::Unchanged,
        }
        self.changed(action, was_full, fits)
    }

    /// Asks `fits` about the number now it's changed, and whether that finishes it.
    fn changed(&mut self, action: Action, was_full: bool, fits: impl FnOnce(Option<i64>) -> bool) -> Step {
        let value = self.value();
        self.fits = fits(value) || value.is_none();
        // Raising it into its last digit isn't finishing: it may be raised again.
        let filled = !was_full && !self.has_room() && matches!(action, Action::Char(_));
        if filled && self.fits { Step::Finished } else { Step::Changed }
    }

    /// Writes the digits so far, after a `_` for each there's still room for, as `0x__fe`.
    pub fn write(&self, out: &mut impl Write) -> fmt::Result {
        if self.is_decimal() {
            return self.write_from_left(out);
        }
        out.write_str(if self.negative { "-0x" } else { "0x" })?;
        (self.entered..self.most).try_for_each(|_| out.write_char('_'))?;
        match self.entered as usize {
            0 => Ok(()),
            width => write!(out, "{:0width$x}", self.size),
        }
    }
}
