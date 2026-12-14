//! A lesson's step with a number to enter, with the digits chart below Aki: what she says as
//! it's entered, coaching it a press at a time if the step's coached, and whether it's right
//! once finished. A controller's lesson, the user's call: she names only its buttons.

use core::fmt::Write;

use actions::number::{write_decimal, Number, Step};
use editor::Text;
use levels::coach::{self, Coaching, Mode};
use levels::lesson::Entering;

use crate::input::Action;
use crate::scene::digits_chart;
use crate::video::{Framebuffer, BLACK};

/// The field's size: four hex digits, which every number in the lesson fits.
const FIELD_LARGEST: u64 = 0xffff;
/// Where the chart goes: on the left, below her bubble and clear of her arm.
const CHART_LEFT: usize = 160;
const CHART_TOP: usize = 560;
pub const SAID_BYTES: usize = 256;

/// What a press did.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// Nothing she need say anything new about.
    Quiet,
    /// The coaching changed.
    Coached,
    /// It's finished: right, or not.
    Finished(bool),
}

pub struct Entry {
    entering: &'static Entering,
    target: u64,
    number: Number,
    coaching: Option<Coaching>,
}

fn write_number(value: u64, mode: Mode, out: &mut Text<SAID_BYTES>) {
    let _ = match mode {
        Mode::Hex => write!(out, "0x{value:x}"),
        Mode::Decimal => write_decimal(value as i64, out),
    };
}

impl Entry {
    pub fn new(entering: &'static Entering, target: u64) -> Self {
        let mut entry = Self { entering, target, number: Number::new(FIELD_LARGEST, false), coaching: None };
        entry.coaching = entry.coach();
        entry
    }

    fn coach(&self) -> Option<Coaching> {
        self.entering.coached.then(|| coach::coach(self.target, self.entering.mode, &self.number))
    }

    /// Takes a press in, as the chart's buttons give it.
    pub fn press(&mut self, action: Action) -> Pressed {
        match self.number.act(action, |_| true) {
            Step::Finished => match self.number.value() {
                Some(value) => Pressed::Finished(value.unsigned_abs() == self.target),
                None => Pressed::Quiet,
            },
            _ => {
                let coaching = self.coach();
                let changed = coaching != self.coaching;
                self.coaching = coaching;
                if changed { Pressed::Coached } else { Pressed::Quiet }
            }
        }
    }

    /// What she asks, and her coaching, if it's coached.
    pub fn said(&self) -> Text<SAID_BYTES> {
        let mut said = Text::new();
        let _ = said.write_str("Enter ");
        write_number(self.target, self.entering.mode, &mut said);
        let _ = said.write_str(".");
        if let Some(coaching) = self.coaching {
            let _ = said.write_str("\n\n");
            let _ = coach::write_coaching(coaching, self.target, self.entering.mode, &self.number, &mut said);
        }
        said
    }

    /// What she says to a finished number that isn't the one asked for.
    pub fn missed(&self) -> Text<SAID_BYTES> {
        let mut said = Text::new();
        let _ = said.write_str("Not quite: that's ");
        write_number(self.number.value().map_or(0, |value| value.unsigned_abs()), self.entering.mode, &mut said);
        let _ = said.write_str(", not ");
        write_number(self.target, self.entering.mode, &mut said);
        let _ = said.write_str(". Let's try again.");
        said
    }

    /// The same number to enter again, from the start.
    pub fn again(&self) -> Self {
        Self::new(self.entering, self.target)
    }

    pub fn draw(&self, framebuffer: &Framebuffer) {
        clear(framebuffer);
        digits_chart::draw(framebuffer, CHART_LEFT, CHART_TOP, &self.number);
    }
}

/// Clears where the chart goes.
pub fn clear(framebuffer: &Framebuffer) {
    framebuffer.fill_rect(CHART_LEFT, CHART_TOP, digits_chart::WIDTH, digits_chart::HEIGHT, BLACK);
}
