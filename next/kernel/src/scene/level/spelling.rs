//! A lesson's step with a word to type, with the typing widget below Aki: what she says as
//! it's typed, coaching it a press at a time if the step's coached, and whether the word
//! picked is the one asked for. See `levels::spell`.

use core::fmt::Write;

use actions::codes::Offers;
use editor::Text;
use levels::lesson::Spelling;
use levels::spell::{self, Hint};
use super::typing::{Typed, Typing};
use crate::input::Action;
use crate::video::Framebuffer;

pub const SAID_BYTES: usize = 256;

/// What a press did.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Spelled {
    /// Nothing she need say anything new about.
    Quiet,
    /// The coaching changed.
    Coached,
    /// A word was picked: the one asked for, or not.
    Picked(bool),
}

pub struct Speller {
    spelling: &'static Spelling,
    word: &'static str,
    typing: Typing,
    hint: Option<Hint>,
}

impl Speller {
    pub fn new(spelling: &'static Spelling, word: &'static str) -> Self {
        let typing = if spelling.menu { Typing::with_menu() } else { Typing::new() };
        let mut speller = Self { spelling, word, typing, hint: None };
        speller.hint = speller.coach();
        speller
    }

    fn coach(&self) -> Option<Hint> {
        self.spelling.coached.then(|| {
            let (word, typed) = (self.word.as_bytes(), self.typing.typed());
            spell::coach(word, typed, self.typing.position(word), self.typing.page(), self.spelling)
        })
    }

    pub fn offers(&self) -> Offers {
        self.typing.offers()
    }

    /// Takes a press in, as the typing widget's buttons give it.
    pub fn press(&mut self, framebuffer: &Framebuffer, action: Action) -> Spelled {
        if self.typing.press(framebuffer, action) == Typed::Picked {
            return Spelled::Picked(self.typing.picked() == self.word.as_bytes());
        }
        let hint = self.coach();
        let changed = hint != self.hint;
        self.hint = hint;
        if changed { Spelled::Coached } else { Spelled::Quiet }
    }

    /// What she asks, and her coaching, if it's coached.
    pub fn said(&self) -> Text<SAID_BYTES> {
        let mut said = Text::new();
        // Quoted, the user's ask: "Type the." reads as a sentence cut short.
        let _ = write!(said, "Type \"{}\".", self.word);
        if let Some(hint) = self.hint {
            let _ = said.write_str("\n\n");
            let _ = spell::write_hint(hint, self.word.as_bytes(), self.typing.typed(), &mut said);
        }
        said
    }

    /// What she says to a word picked that isn't the one asked for.
    pub fn missed(&self) -> Text<SAID_BYTES> {
        let mut said = Text::new();
        let _ = said.write_str("That's \"");
        self.typing.picked().iter().for_each(|&letter| said.push(letter));
        let _ = write!(said, "\", not \"{}\". Let's try again.", self.word);
        said
    }

    /// The same word to type again, from the start.
    pub fn again(&self) -> Self {
        Self::new(self.spelling, self.word)
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer) {
        self.typing.frame(framebuffer);
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        self.typing.draw(framebuffer);
    }
}
