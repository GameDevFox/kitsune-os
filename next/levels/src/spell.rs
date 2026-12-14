//! Aki's coaching for a word to type with the controller's letters, a press at a time, from
//! what's typed so far and where the word is in the list: "The words lesson" in
//! `docs/vision.md`. She has every letter with a button typed as itself, a shifted one with
//! LT held if the step's for those, as typing it narrows the list, and any other with the
//! wild; then the word picked by
//! its code once it's on the page showing, turning the page to it if need be. A step teaching
//! longer words has it picked as soon as it shows, before it's all typed. A word she names is
//! in quotes, the user's ask, so "Type "the"." reads as a sentence.

use core::fmt::{self, Write};

use actions::codes::BUTTONS;
use actions::letters::{BASE, SHIFTED, WILD};
use actions::wild;
use gip::Button;

use crate::lesson::Spelling;
use crate::typing::SHOWN;

/// What to press next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// The next letter's button, by its place in `BASE`.
    Base(usize),
    /// The next letter's button with LT held, by its place in `SHIFTED`.
    Shifted(usize),
    Wild,
    /// The next letter's code in the wild menu, its buttons by place in `BUTTONS`, and how
    /// many there are.
    Menu([usize; 3], usize),
    /// A letter typed isn't the word's: LB erases it.
    Erase,
    /// Hold RT and press the code at this place on the page.
    Pick(usize),
    /// Turn the page: down, or up.
    Turn(bool),
}

/// Whether `typed` could be the start of `word`, as Aki would have it typed or otherwise.
fn starts(typed: &[u8], word: &[u8]) -> bool {
    typed.len() <= word.len() && typed.iter().zip(word).all(|(&typed, &letter)| if typed == WILD { !BASE.contains(&letter) } else { typed == letter })
}

/// What to press next to type `word`, with `typed` so far: `found` is where the word is in
/// the list, if it's there, and `page` the page showing. `spelling` says whether it's picked
/// as soon as it shows, early; whether shifted letters are typed with LT, rather than the
/// wild; and whether a letter with no button is spelled from the wild menu.
pub fn coach(word: &[u8], typed: &[u8], found: Option<usize>, page: usize, spelling: &Spelling) -> Hint {
    let (early, shifted, menu) = (spelling.early, spelling.shifted, spelling.menu);
    if !starts(typed, word) {
        return Hint::Erase;
    }
    let all_typed = typed.len() == word.len();
    match found {
        Some(at) if at / SHOWN == page && (all_typed || early) => return Hint::Pick(at % SHOWN),
        Some(at) if all_typed => return Hint::Turn(at / SHOWN > page),
        _ if all_typed => return Hint::Erase,
        _ => {}
    }
    let letter = word[typed.len()];
    match (BASE.iter().position(|&each| each == letter), SHIFTED.iter().position(|&each| each == letter).filter(|_| shifted)) {
        (Some(at), _) => Hint::Base(at),
        (_, Some(at)) => Hint::Shifted(at),
        _ => match wild::code(letter).filter(|_| menu) {
            Some((buttons, length)) => Hint::Menu(buttons, length),
            None => Hint::Wild,
        },
    }
}

/// The button with a letter's place, as the hint markup names it.
fn letter_button(at: usize) -> &'static str {
    const NAMES: [&str; 8] = ["{A}", "{B}", "{X}", "{Y}", "{Down}", "{Right}", "{Left}", "{Up}"];
    NAMES[at]
}

/// The button with a code's place, as the hint markup names it.
fn code_button(at: usize) -> &'static str {
    match BUTTONS[at] {
        Button::A => "{A}",
        Button::B => "{B}",
        Button::X => "{X}",
        Button::Y => "{Y}",
        Button::Up => "{Up}",
        Button::Down => "{Down}",
        Button::Left => "{Left}",
        _ => "{Right}",
    }
}

/// What Aki says for `hint`.
pub fn write_hint(hint: Hint, word: &[u8], typed: &[u8], out: &mut dyn Write) -> fmt::Result {
    let next = word.get(typed.len()).map_or('?', |&letter| char::from(letter));
    let word = core::str::from_utf8(word).unwrap_or_default();
    match hint {
        Hint::Base(at) => write!(out, "{next} has a button: press {}.", letter_button(at)),
        Hint::Shifted(at) => write!(out, "{next} is on {{LT}}: hold it and press {}.", letter_button(at)),
        // A shifted letter has a button, with LT, so it isn't said to have none.
        Hint::Wild if SHIFTED.iter().any(|&letter| char::from(letter) == next) => write!(out, "For {next}, press {{RB}}, the wild."),
        Hint::Wild => write!(out, "{next} has no button: press {{RB}}, the wild."),
        Hint::Menu(buttons, length) => {
            write!(out, "For {next}, hold {{RB}} and press ")?;
            for (step, &button) in buttons[..length].iter().enumerate() {
                write!(out, "{}{}", if step == 0 { "" } else { " then " }, code_button(button))?;
            }
            write!(out, ".")
        }
        Hint::Erase if typed.len() > word.len() => write!(out, "One letter too many: {{LB}} erases it."),
        Hint::Erase => write!(out, "That letter isn't in \"{word}\": {{LB}} erases it."),
        Hint::Pick(at) if typed.len() < word.len() => write!(out, "It's on the list already! Hold {{RT}} and press {} by it.", code_button(at)),
        Hint::Pick(at) => write!(out, "There it is! Hold {{RT}} and press {} by \"{word}\".", code_button(at)),
        Hint::Turn(true) => write!(out, "It's further on: flick {{RS}} down for the next page."),
        Hint::Turn(false) => write!(out, "It's further back: flick {{RS}} up for the page before."),
    }
}
