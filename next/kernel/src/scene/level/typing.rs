//! A lesson's step for typing a word with the controller, below Aki: what's typed so far,
//! which button is which letter, and the words it could be, commonest first. Holding the
//! right trigger gives each word a code, as select mode does, and hides the chart's button
//! pictures meanwhile, so each button shows once, by the word it picks, the user's choice; a keyboard's Enter lists them to pick with Up, Down and Enter. See
//! "Typing words with a controller" in `docs/vision.md`. Longer words it could be the start
//! of follow, their untyped part dimmed. The chart is laid out as the digits chart is, the
//! D-pad then the face buttons to its right, each from up to down, indented by where its
//! button sits. It shows one set of letters at a time, the user's choice: the base ones, or
//! the shifted ones while LT is held, as they're what the buttons type then. With more than a
//! page of words, the right stick's up and down turn the page, and its left and right go to
//! the first and last, RT held or not; the page goes back to the first whenever the word
//! changes: the user's choices. The word editor's has every character, from the wild menu
//! on held RB, and lists the word as typed first when the dictionary hasn't got it and it
//! has no wilds: see `actions::wild`.

use core::fmt::Write;

use actions::codes::{Codes, Offers, BUTTONS};
use actions::digits::{Digits, FACE, WAYS};
use actions::letters::{BASE, SHIFTED, WILD};
use actions::wild;
use editor::Text;
use actions::system::{self, Trigger};
use levels::typing::{completing, listed_with, matching, SHOWN};

use super::dictionary;
use actions::device::Device;

use crate::input::{self, Action};
use crate::scene::button_pictures::{self, Shade};
use crate::scene::digits_chart;
use crate::scene::hint;
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

const SPACE: u8 = b' ';
/// The longest word typed.
const MOST_LETTERS: usize = 24;

/// Where it's drawn: on the left, below her bubble and clear of her arm.
const LEFT: usize = 160;
pub const TOP: usize = 540;
const RIGHT: usize = 1000;
const BOTTOM: usize = 1044;
const TYPED_SCALE: usize = 2;
const CHART_TOP: usize = 640;
const ROW: usize = 36;
/// Where each group of four starts: the D-pad, then the face buttons to its right.
const PAD_LEFT: usize = LEFT;
const FACE_LEFT: usize = LEFT + 220;
/// After the picture, before the letter.
const LETTER_GAP: usize = 10;
/// The font's size, 16x30.
const GLYPH_WIDTH: usize = 16;
const GLYPH_HEIGHT: usize = 30;
const WORDS_LEFT: usize = 600;
const CODE_LEFT: usize = WORDS_LEFT - 40;
const KEYS_TOP: usize = CHART_TOP + WAYS.len() * ROW + 10;
const COUNT_BYTES: usize = 16;
/// "13 exact" and "487 longer", above the words.
const COUNT_LINES: usize = 2;
/// "page 2/63", below the words.
const PAGE_BYTES: usize = 24;
const PAGE_TOP: usize = CHART_TOP + SHOWN * ROW;

const ACCENT: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const FADED: Color = 0xFF50_5050;

const BASE_HEADING: &[u8] = b"hold {LT} for more";
const SHIFTED_HEADING: &[u8] = b"{LT} held: more letters";
/// A line each, to stay clear of the words, the user's choice.
const KEYS: [&[u8]; 3] = [b"{LB} erases", b"{RB} wild", b"hold {RT} to pick"];
/// A keyboard's, in place of the chart, as it types every letter itself: one screen shows
/// one device's ways, never both.
const KEYBOARD_KEYS: [&[u8]; 2] = [b"Backspace erases", b"Enter lists the words to pick"];
/// With every character, as in the word editor.
const KEYBOARD_CHARACTER_KEYS: &[u8] = b"Space puts it as typed";
/// The first, with the wild menu.
const CHARACTER_KEYS: &[u8] = b"{RB} wild, or hold for all";
/// Which of `KEYS` the wild's is, for `CHARACTER_KEYS` to take its place.
const WILD_LINE: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Typing,
    /// The words it could be are listed, one chosen.
    Choosing(usize),
}

/// What a press did, for her to say.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    Nothing,
    /// No word fits what's typed.
    NoWord,
    /// A word was picked.
    Picked,
}

pub struct Typing {
    typed: Text<MOST_LETTERS>,
    phase: Phase,
    picked: Text<MOST_LETTERS>,
    /// Whether select mode's codes are showing, as last drawn.
    codes_shown: bool,
    /// Whether the shifted letters are lit, as last drawn.
    shifted: bool,
    /// The page of words showing, from 0.
    page: usize,
    /// Whether every character can be typed, as in the word editor, rather than letters.
    characters: bool,
    /// Whether the user's own words are listed, as in the word editor, not a lesson.
    own_words: bool,
}

impl Typing {
    pub fn new() -> Self {
        Self { typed: Text::new(), phase: Phase::Typing, picked: Text::new(), codes_shown: false, shifted: false, page: 0, characters: false, own_words: false }
    }

    /// With every character, from the wild menu.
    pub fn with_characters() -> Self {
        Self { characters: true, own_words: true, ..Self::new() }
    }

    /// With every character, but none of the user's own words: a lesson's.
    pub fn with_menu() -> Self {
        Self { characters: true, ..Self::new() }
    }

    /// The user's own words, if they're listed here.
    fn own(&self) -> &'static [u8] {
        if self.own_words { dictionary::user_words() } else { &[] }
    }

    /// Where `word` is among what it could be, if it's there.
    pub fn position(&self, word: &[u8]) -> Option<usize> {
        self.candidates().position(|(each, _)| each == word)
    }

    /// The word as typed, to pick when the dictionary hasn't got it: with every character
    /// on offer, something typed, and no wilds in it.
    fn as_typed(&self) -> Option<&[u8]> {
        let typed = self.typed.as_bytes();
        let user = self.own();
        let known = dictionary::words().is_some_and(|words| matching(words, typed).next().is_some()) || matching(user, typed).next().is_some();
        (self.characters && !typed.is_empty() && !typed.contains(&WILD) && !known).then_some(typed)
    }

    /// What it could be: the word as typed, if that's offered, then the dictionary's, with
    /// the user's own first in the word editor.
    fn candidates(&self) -> impl Iterator<Item = (&[u8], bool)> + '_ {
        let user = self.own();
        let words = dictionary::words().unwrap_or(&[]);
        self.as_typed().map(|typed| (typed, true)).into_iter().chain(listed_with(user, words, self.typed.as_bytes()))
    }

    pub fn picked(&self) -> &[u8] {
        self.picked.as_bytes()
    }

    pub fn typed(&self) -> &[u8] {
        self.typed.as_bytes()
    }

    /// Whether nothing's typed, and no list is open, so LB would erase nothing here.
    pub fn is_blank(&self) -> bool {
        self.typed.is_empty() && self.phase == Phase::Typing
    }

    /// The page of words showing, from 0.
    pub fn page(&self) -> usize {
        self.page
    }

    /// While typing, the controller is all letters, and the right trigger's codes pick a
    /// word; while choosing from a keyboard's list, each word has a code on the left one.
    pub fn offers(&self) -> Offers {
        let words = match self.shown() {
            0 => Codes::None,
            shown => Codes::One(shown),
        };
        match self.phase {
            Phase::Typing => Offers { digits: if self.characters { Digits::Characters } else { Digits::Letters }, right: words, ..Offers::NONE },
            Phase::Choosing(_) => Offers { left: Codes::One(self.shown()), ..Offers::NONE },
        }
    }

    /// The words on the page showing.
    fn shown(&self) -> usize {
        self.candidates().skip(self.page * SHOWN).take(SHOWN).count()
    }

    fn pages(&self) -> usize {
        self.candidates().count().div_ceil(SHOWN)
    }

    /// Turns the page, for the right stick: up and down by one, left and right to the ends.
    /// Whether it turned.
    fn turn(&mut self, action: Action) -> bool {
        let last = self.pages().saturating_sub(1);
        let page = match action {
            Action::PageUp => self.page.saturating_sub(1),
            Action::PageDown => (self.page + 1).min(last),
            Action::Home => 0,
            _ => last,
        };
        let turned = page != self.page;
        self.page = page;
        if let Phase::Choosing(_) = self.phase {
            self.phase = Phase::Choosing(0);
        }
        turned
    }

    pub fn press(&mut self, framebuffer: &Framebuffer, action: Action) -> Typed {
        // A keyboard's capital is a letter like any other: the word's case is the document's.
        let action = match action {
            Action::Char(letter) => Action::Char(letter.to_ascii_lowercase()),
            other => other,
        };
        let typed = match (self.phase, action) {
            (_, Action::PageUp | Action::PageDown | Action::Home | Action::End) => {
                if !self.turn(action) {
                    // Already at that end: nothing to redraw.
                    return Typed::Nothing;
                }
                Typed::Nothing
            }
            // A keyboard's Space puts the word exactly as typed, with no wilds to fill.
            (Phase::Typing, Action::Char(SPACE)) if self.characters => {
                let typed = self.typed.as_bytes();
                if typed.is_empty() || typed.contains(&WILD) {
                    return Typed::Nothing;
                }
                self.picked = self.typed;
                return Typed::Picked;
            }
            (Phase::Typing, Action::Char(letter)) if letter.is_ascii_lowercase() || letter == WILD || (self.characters && wild::code(letter).is_some()) => {
                self.typed.push(letter);
                self.page = 0;
                Typed::Nothing
            }
            (Phase::Typing, Action::Back) => {
                self.typed.pop();
                self.page = 0;
                Typed::Nothing
            }
            (Phase::Typing, Action::Confirm) if self.shown() == 0 => Typed::NoWord,
            (Phase::Typing, Action::Confirm) => {
                self.phase = Phase::Choosing(0);
                Typed::Nothing
            }
            (Phase::Choosing(_), Action::Back) => {
                self.phase = Phase::Typing;
                Typed::Nothing
            }
            (Phase::Choosing(chosen), Action::Up) => {
                self.phase = Phase::Choosing((chosen + self.shown() - 1) % self.shown());
                Typed::Nothing
            }
            (Phase::Choosing(chosen), Action::Down) => {
                self.phase = Phase::Choosing((chosen + 1) % self.shown());
                Typed::Nothing
            }
            (Phase::Choosing(chosen), Action::Confirm) => self.pick(chosen),
            (Phase::Choosing(_), Action::Trigger(code)) | (Phase::Typing, Action::Command(code)) => self.pick(usize::from(code)),
            _ => return Typed::Nothing,
        };
        self.draw(framebuffer);
        typed
    }

    fn pick(&mut self, place: usize) -> Typed {
        let mut picked = Text::new();
        let Some((word, _)) = self.candidates().nth(self.page * SHOWN + place) else { return Typed::Nothing };
        word.iter().for_each(|&letter| picked.push(letter));
        self.picked = picked;
        Typed::Picked
    }

    /// Whether the buttons type the shifted letters now: LT held while typing. Read from the
    /// controller itself, as it's only how the chart looks: a keyboard types any letter.
    fn shifting(&self) -> bool {
        self.phase == Phase::Typing && input::pad().is_some_and(|pad| system::held(&pad, Trigger::Left))
    }

    /// Redraws when select mode opens or closes, or LT shifts the letters.
    pub fn frame(&mut self, framebuffer: &Framebuffer) {
        if input::codes().is_some() != self.codes_shown || self.shifting() != self.shifted {
            self.draw(framebuffer);
        }
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        self.codes_shown = input::codes().is_some();
        self.shifted = self.shifting();
        clear(framebuffer);
        let typed = if self.typed.is_empty() { &b"_"[..] } else { self.typed.as_bytes() };
        text::draw_scaled(framebuffer, LEFT, TOP, TYPED_SCALE, typed, ACCENT);
        self.draw_chart(framebuffer);
        self.draw_words(framebuffer);
    }

    fn draw_chart(&self, framebuffer: &Framebuffer) {
        if input::device() == Device::Keyboard {
            let extra = self.characters.then_some(KEYBOARD_CHARACTER_KEYS);
            for (line, keys) in KEYBOARD_KEYS.into_iter().chain(extra).enumerate() {
                hint::draw(framebuffer, LEFT, CHART_TOP + line * ROW, keys, TEXT_COLOR);
            }
            return;
        }
        let (heading, letters) = if self.shifted { (SHIFTED_HEADING, SHIFTED) } else { (BASE_HEADING, BASE) };
        hint::draw(framebuffer, LEFT, CHART_TOP - ROW, heading, DIM);
        // The face buttons' letters come first in `BASE`, then the D-pad's.
        for (group_left, first, face) in [(PAD_LEFT, FACE.len(), false), (FACE_LEFT, 0, true)] {
            for (row, place) in (0..WAYS.len()).rev().enumerate() {
                let way = WAYS[place];
                let top = CHART_TOP + row * ROW;
                let left = group_left + digits_chart::indent(way);
                let picture = if face { digits_chart::face_picture(FACE[place]) } else { digits_chart::way_picture(way) };
                // Holding RT, each button shows only by the word it picks.
                if !self.codes_shown {
                    button_pictures::draw_picture(framebuffer, left, top + (GLYPH_HEIGHT - button_pictures::PIXELS) / 2, picture, Shade::Full);
                }
                let letter_left = left + button_pictures::PIXELS + LETTER_GAP;
                text::draw_scaled(framebuffer, letter_left, top, 1, &[letters[first + place]], ACCENT);
            }
        }
        for (line, &keys) in KEYS.iter().enumerate() {
            let keys = if line == WILD_LINE && self.characters { CHARACTER_KEYS } else { keys };
            hint::draw(framebuffer, LEFT, KEYS_TOP + line * ROW, keys, TEXT_COLOR);
        }
    }

    fn draw_words(&self, framebuffer: &Framebuffer) {
        let Some(words) = dictionary::words() else { return };
        let typed = self.typed.as_bytes();
        // Two short lines, the user's choice, to keep it narrow: that they're words goes
        // without saying.
        let user = self.own();
        let count = |list| (matching(list, typed).count(), completing(list, typed).count());
        let ((whole, longer), (user_whole, user_longer)) = (count(words), count(user));
        let (whole, longer) = (whole + user_whole, longer + user_longer);
        // Nothing typed, nothing to count.
        for (line, (count, kind)) in [(whole, "exact"), (longer, "longer")].into_iter().enumerate().filter(|_| !typed.is_empty()) {
            let mut said = Text::<COUNT_BYTES>::new();
            let _ = write!(said, "{count} {kind}");
            text::draw_scaled(framebuffer, WORDS_LEFT, CHART_TOP - (COUNT_LINES - line) * ROW, 1, said.as_bytes(), DIM);
        }
        let pages = self.pages();
        if pages > 1 {
            let mut page = Text::<PAGE_BYTES>::new();
            let _ = write!(page, "page {}/{pages}", self.page + 1);
            text::draw_scaled(framebuffer, WORDS_LEFT, PAGE_TOP, 1, page.as_bytes(), DIM);
        }
        for (place, (word, is_whole)) in self.candidates().skip(self.page * SHOWN).take(SHOWN).enumerate() {
            let top = CHART_TOP + place * ROW;
            let (color, rest) = match self.phase {
                Phase::Choosing(chosen) if chosen == place => (ACCENT, ACCENT),
                Phase::Choosing(_) => (TEXT_COLOR, DIM),
                Phase::Typing if self.codes_shown => (TEXT_COLOR, DIM),
                Phase::Typing => (DIM, FADED),
            };
            if self.codes_shown {
                button_pictures::draw(framebuffer, CODE_LEFT, top, BUTTONS[place], Shade::Full);
            }
            // A longer word's untyped part is dimmer, so it reads as a guess.
            let split = if is_whole { word.len() } else { typed.len() };
            text::draw_scaled(framebuffer, WORDS_LEFT, top, 1, &word[..split], color);
            text::draw_scaled(framebuffer, WORDS_LEFT + split * GLYPH_WIDTH, top, 1, &word[split..], rest);
        }
    }
}

/// Clears where it's drawn.
pub fn clear(framebuffer: &Framebuffer) {
    framebuffer.fill_rect(LEFT, TOP, RIGHT - LEFT, BOTTOM - TOP, BLACK);
}
