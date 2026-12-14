//! Typing a word with the controller, the user's design of 2026-12-12: "Typing words with a
//! controller" in `docs/vision.md`. A, B, X, Y and the D-pad's down, right, left and up are
//! the base letters, in that order, as they're digits 0 to 7; holding the left trigger makes
//! them the shifted ones. The right bumper is the wild, `WILD`, for any letter that isn't a
//! base one, opposite the left one, which erases: one grows the word and the other shrinks
//! it, the user's choice. Holding the right trigger shows a code for each word it could be. They give the
//! actions typing on a keyboard does.

use gip::Button;

use crate::digits::{FACE, PAD};
use crate::Action;

/// Always typed as themselves: every vowel but u, and n r s t, the user's choice on
/// 2026-12-12, from a search of every set of eight in `tools/experiments/letter_search`:
/// tied for best, easy to remember, and "anorst" can be said. The vowels are on the face
/// buttons and the consonants on the D-pad, the user's choice the same day: one rule to
/// remember, and as words mostly alternate the two, the thumbs mostly take turns.
pub const BASE: [u8; 8] = *b"aeionrst";
/// Typed or not, as the typist likes, as a wild stands for them too: for rescuing a word that
/// wouldn't otherwise reach the first page, the user's intent. The search's best at that,
/// the user's choice the same day: they bring 85% of those words onto it, where the rarest
/// letters brought half. Rarer ones are to be spelled from the wild menu, once there is one.
pub const SHIFTED: [u8; 8] = *b"bcdgklmp";
/// Any letter but a base one.
pub const WILD: u8 = b'*';

/// The buttons in the letters' order: the face buttons, then the D-pad, as digits are.
pub fn place(button: Button) -> Option<usize> {
    FACE.iter().chain(PAD.iter()).position(|&each| each == button)
}

/// What pressing `button` types, with the left trigger held or not.
pub fn pressed(button: Button, shifted: bool) -> Option<Action> {
    match button {
        Button::LeftBumper => Some(Action::Back),
        Button::RightBumper => Some(Action::Char(WILD)),
        _ => place(button).map(|place| Action::Char(if shifted { SHIFTED } else { BASE }[place])),
    }
}

/// Whether `letter` is typed as itself, rather than with the wild.
pub fn is_base(letter: u8) -> bool {
    BASE.contains(&letter)
}
