//! Entering a hex number with a controller, "Entering numbers with a controller" in
//! `docs/vision.md`: one press or flick a digit, the user's idea, as each stands for some of
//! its 4 bits. A, B, X and Y are 0 to 3, the D-pad 4 to 7, and flicking the right stick 8 to
//! b and the left one c to f, the user's design of 2026-12-12, so no button need be held.
//! Every group goes down, right, left, up, as A, B, X and Y sit. The left bumper erases and
//! the right one finishes, and the triggers make room for digits and take it back, which
//! enters the number in decimal: see `number::decimal`. They give the actions typing on a
//! keyboard does, a `-` among them: clicking either stick, for numbers that can be below 0.

use gip::Button;

use crate::stick::Direction;
use crate::system::{Trigger, Triggers};
use crate::Action;

/// How far the scene is into entering a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digits {
    /// There's none to enter.
    None,
    /// X would start on one.
    Ready,
    /// One's being entered, and the controller is all digits.
    Open,
    /// A word's being typed, and the controller is all letters: see `letters`.
    Letters,
    /// The same, with every character in the wild menu, on RB held: see `wild`.
    Characters,
}

/// Each group's four, from its lowest digit: down, right, left, up, as A, B, X and Y sit.
pub const FACE: [Button; 4] = [Button::A, Button::B, Button::X, Button::Y];
pub const PAD: [Button; 4] = [Button::Down, Button::Right, Button::Left, Button::Up];
pub const WAYS: [Direction; 4] = [Direction::Down, Direction::Right, Direction::Left, Direction::Up];
/// What each group enters, by its order above.
pub const FACE_DIGITS: [u8; 4] = *b"0123";
pub const PAD_DIGITS: [u8; 4] = *b"4567";
pub const RIGHT_STICK: [u8; 4] = *b"89ab";
pub const LEFT_STICK: [u8; 4] = *b"cdef";

pub const ERASE: Button = Button::LeftBumper;
pub const FINISH: Button = Button::RightBumper;

/// What flicking a stick whose digits are `digits` the way `direction` enters.
pub fn flicked(digits: &[u8; 4], direction: Direction) -> Option<Action> {
    WAYS.iter().position(|&way| way == direction).map(|place| Action::Char(digits[place]))
}

const MINUS: Action = Action::Char(b'-');

/// What a button enters, if it's one that does: a digit, the sign, erasing or finishing.
pub fn pressed(button: Button) -> Option<Action> {
    match button {
        Button::LeftStick | Button::RightStick => Some(MINUS),
        ERASE => Some(Action::Back),
        FINISH => Some(Action::Confirm),
        _ => {
            let face = FACE.iter().position(|&each| each == button).map(|place| FACE_DIGITS[place]);
            face.or_else(|| PAD.iter().position(|&each| each == button).map(|place| PAD_DIGITS[place])).map(Action::Char)
        }
    }
}

/// What pulling the triggers does: the right makes room for a digit, the left takes it back.
pub fn pulled(newly: Triggers) -> impl Iterator<Item = Action> {
    let fewer = newly[Trigger::Left as usize].then_some(Action::FewerDigits);
    let more = newly[Trigger::Right as usize].then_some(Action::MoreDigits);
    fewer.into_iter().chain(more)
}
