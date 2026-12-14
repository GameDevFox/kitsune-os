//! The wild menu, the user's design of 2026-12-12: "The word editor" in `docs/vision.md`.
//! While a word's typed in the word editor, tapping RB alone is the wild, as ever, but
//! holding it opens a menu of every character, each with its code: two buttons, in
//! `BUTTONS`' order, so `a` is A A and `b` A B, in reading order. Right Right leads to five
//! more, the rarest, on a third button. Codes go on being typed for as long as RB's held;
//! letting go closes it, and a tap with no code typed is the wild. That spells words the
//! dictionary hasn't got. The scene draws it from `WildShown`.

use crate::codes::BUTTONS;
use crate::letters::WILD;
use gip::Button;

/// The characters on two buttons, by code: letters, digits, then punctuation, commonest
/// first. There's no `*`, as typed it's the wild, and no upper case, which is the word's
/// case; nor space, which comes between words.
pub const TWO: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789.,?!'\"-:;()@#$%&+=/<>[]{}_";
/// The rarest, on Right Right and a third button.
pub const THREE: &[u8] = b"|^~`\\";
/// The code leading to `THREE`: Right Right, the last of two buttons.
pub const PREFIX: usize = BUTTONS.len() * BUTTONS.len() - 1;
const _: () = assert!(TWO.len() < PREFIX);
const _: () = assert!(THREE.len() <= BUTTONS.len());

/// What the scene shows of the menu while RB's held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WildShown {
    /// When RB was pressed, in the report's microseconds, as a tap shouldn't flash it up.
    pub since: u64,
    /// The first button of a code, by its place in `BUTTONS`, once it's pressed.
    pub first: Option<usize>,
    /// Whether Right Right's been pressed, and a third button's next.
    pub third: bool,
}

/// RB held, while a word's typed.
#[derive(Clone, Copy, Debug)]
pub struct WildHold {
    shown: WildShown,
    /// Whether a character's been typed, so letting go isn't the wild.
    typed: bool,
}

/// A character's code: its buttons, two or three, by place in `BUTTONS`.
pub fn code(character: u8) -> Option<([usize; 3], usize)> {
    let width = BUTTONS.len();
    if let Some(index) = TWO.iter().position(|&each| each == character) {
        return Some(([index / width, index % width, 0], 2));
    }
    let index = THREE.iter().position(|&each| each == character)?;
    Some(([PREFIX / width, PREFIX % width, index], 3))
}

impl WildHold {
    pub const fn new(now: u64) -> Self {
        Self { shown: WildShown { since: now, first: None, third: false }, typed: false }
    }

    pub fn shown(&self) -> WildShown {
        self.shown
    }

    /// A button pressed while RB's held: the character its code finishes, if it does one.
    pub fn press(&mut self, button: Button) -> Option<u8> {
        let place = BUTTONS.iter().position(|&each| each == button)?;
        let shown = &mut self.shown;
        let character = if shown.third {
            shown.third = false;
            THREE.get(place).copied()
        } else if let Some(first) = shown.first.take() {
            let index = first * BUTTONS.len() + place;
            shown.third = index == PREFIX;
            TWO.get(index).copied()
        } else {
            shown.first = Some(place);
            None
        };
        self.typed |= character.is_some();
        character
    }

    /// RB let go: the wild, if nothing was typed and no code begun.
    pub fn release(self) -> Option<u8> {
        let begun = self.shown.first.is_some() || self.shown.third;
        (!self.typed && !begun).then_some(WILD)
    }
}
