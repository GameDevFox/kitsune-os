//! What the editor has numbers entered for, a hex digit at a time: an operand, which the
//! instruction follows along with, and an address to jump to. `actions::number` is the number
//! itself.

use aarch64::decode;
use actions::digits::Digits;
use actions::number::{Number, Range, Step};

use crate::{Action, Editor, Mode, Outcome, INSTRUCTION_BYTES};

/// An operand's number part way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub operand: usize,
    /// The instruction before, which comes back if the number's given up on.
    before: u32,
    pub number: Number,
}

impl Editor {
    /// Whether a number's being entered, or could be.
    pub fn digits(&self) -> Digits {
        match self.mode {
            Mode::Digits(_) | Mode::Jumping(_) => Digits::Open,
            Mode::Instruction { operand } if self.entry(operand).is_some() => Digits::Ready,
            _ => Digits::None,
        }
    }

    /// A new entry for `operand` of the selected row, if it has one. Any will do, registers and
    /// conditions too, as they're all numbers in the word.
    fn entry(&self, operand: usize) -> Option<Entry> {
        let (form, _) = self.selected_form()?;
        let kind = form.operands.get(operand)?;
        let range = kind.range();
        let number = Number::new(kind.largest(), kind.signed()).within(Range { lowest: range.lowest, highest: range.highest, step: range.step });
        Some(Entry { operand, before: self.words[self.selected], number })
    }

    pub(crate) fn enter_number(&mut self, operand: usize) -> Outcome {
        let Some(entry) = self.entry(operand) else { return Outcome::Unchanged };
        self.number.clear();
        self.mode = Mode::Digits(entry);
        Outcome::Changed
    }

    pub(crate) fn digits_act(&mut self, action: Action, mut entry: Entry) -> Outcome {
        self.mode = match entry.number.act(action, |value| self.follow(entry.operand, entry.before, value)) {
            Step::Unchanged => return Outcome::Unchanged,
            Step::Changed => Mode::Digits(entry),
            Step::Finished | Step::GivenUp => Mode::Instruction { operand: entry.operand },
        };
        Outcome::Changed
    }

    /// Puts the number so far in the instruction, or what was there `before` if there's none or
    /// it doesn't fit, returning whether it does.
    fn follow(&mut self, operand: usize, before: u32, value: Option<i64>) -> bool {
        self.words[self.selected] = before;
        self.unsaved = true;
        value.zip(decode(before)).is_some_and(|(value, (form, values))| self.set(form, values, operand, value))
    }

    /// The address of the program's last byte, if it has any.
    fn last_byte(&self) -> Option<u32> {
        (self.rows as u32 * INSTRUCTION_BYTES as u32).checked_sub(1)
    }

    /// Starts entering an address to jump to, from any mode, leaving what was being edited or
    /// picked as it is.
    pub fn jump(&mut self) -> Outcome {
        let Some(last) = self.last_byte() else { return Outcome::Unchanged };
        self.go_to(self.selected);
        self.mode = Mode::Jumping(Number::new(u64::from(last), false));
        Outcome::Changed
    }

    /// The row with the address entered is gone to once it's finished. Any byte of an
    /// instruction will do.
    pub(crate) fn jumping_act(&mut self, action: Action, mut number: Number) -> Outcome {
        let last = self.last_byte().map_or(0, i64::from);
        self.mode = match number.act(action, |address| address.is_some_and(|address| address <= last)) {
            Step::Unchanged => return Outcome::Unchanged,
            Step::Changed => Mode::Jumping(number),
            Step::GivenUp => Mode::Program,
            Step::Finished => {
                let row = number.value().map_or(self.selected, |address| (address / INSTRUCTION_BYTES) as usize);
                return self.go_to(row);
            }
        };
        Outcome::Changed
    }
}
