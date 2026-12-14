//! Going straight to a row, "Trigger mode" in `docs/vision.md`: with the left trigger held,
//! each row on the screen has a code of two buttons, which selects it. A code belongs to a
//! place on the screen, so it stays put as the program scrolls. A few more codes, a direction
//! pressed twice, go further than the screen.

use actions::codes::{Codes, BUTTONS};
use gip::Button;

/// The second button is one of A, B, X and Y, which come first in `BUTTONS`, as in the table.
const SECONDS: usize = 4;
/// How many rows can have codes.
pub const MOST: usize = BUTTONS.len() * SECONDS;

/// Where a code goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The row this far down the screen.
    Line(usize),
    Start,
    End,
    /// An address, entered next.
    Address,
}

/// The codes that aren't a row's, the user's choice: each one's button, pressed twice, by its
/// place in `BUTTONS`.
pub const FURTHER: [(usize, Place); 3] = [(4, Place::Start), (5, Place::End), (7, Place::Address)];

/// The codes for `showing` rows, from the top of the screen.
pub fn codes(showing: usize) -> Codes {
    if showing == 0 {
        return Codes::None;
    }
    Codes::Two(core::array::from_fn(|first| {
        let seconds = showing.saturating_sub(first * SECONDS).min(SECONDS);
        let further = FURTHER.iter().any(|&(twice, _)| twice == first);
        ((1 << seconds) - 1) | (u8::from(further) << first)
    }))
}

/// The code of the row `line` down the screen, which must be under `MOST`.
pub fn buttons(line: usize) -> [Button; 2] {
    [BUTTONS[first(line)], BUTTONS[line % SECONDS]]
}

/// The place of that code's first button.
pub fn first(line: usize) -> usize {
    line / SECONDS
}

/// Where a code goes, if it's one of these.
pub fn at(code: u8) -> Option<Place> {
    let (first, second) = (usize::from(code) / BUTTONS.len(), usize::from(code) % BUTTONS.len());
    if first < BUTTONS.len() && second < SECONDS {
        return Some(Place::Line(first * SECONDS + second));
    }
    FURTHER.iter().find(|&&(twice, _)| twice == first && twice == second).map(|&(_, place)| place)
}
