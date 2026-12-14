//! Moving mode, the word editor's base, as "The word editor" in `docs/vision.md` describes:
//! no button types, so the usual conventions hold. A word is selected, Left and Right go to
//! the one before and after, and Up and Down to the nearest on the line above and below.
//! Holding LT gives each line on the screen a code, `editor::rows`' own, with Up Up and Down
//! Down to the first and last word; picking a line selects its first word and, LT still
//! held, gives each word on it a code of its own. A, X and Y open word entry after, before
//! or in place of the selected word; LB deletes it, which the scene reads from the
//! controller itself, as LB has no action of its own; B goes back. Nothing is drawn here,
//! so it's tested on the host.

use actions::codes::{Codes, Offers, BUTTONS};
use actions::system::Trigger;
use actions::Action;
use editor::rows::{self, Place};
use gip::Button;

use crate::case::{self, starts_sentence};
use crate::{starts, Case, Document, Piece};

/// Where word entry puts the word it picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    After,
    Before,
    /// In place of the selected word, in its case.
    Replace,
}

/// What an action did, for the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unchanged,
    /// The selection, the scrolling or the codes changed: something to redraw.
    Moved,
    /// The document changed: redraw, and save it.
    Edited,
    Enter(Entry),
    Leave,
}

pub struct Moving {
    /// The selected word, by its place in the document; meaningless if it has none.
    selected: usize,
    /// The first line on the screen.
    top: usize,
    /// The line whose words have codes, LT held, once it's been picked.
    stage: Option<usize>,
    columns: usize,
    rows: usize,
}

/// Codes for `count` words: one button each if there are few enough, else two.
pub fn word_codes(count: usize) -> Codes {
    if count <= BUTTONS.len() {
        return Codes::One(count);
    }
    Codes::Two(core::array::from_fn(|first| {
        let seconds = count.saturating_sub(first * BUTTONS.len()).min(BUTTONS.len());
        ((1u16 << seconds) - 1) as u8
    }))
}

/// The buttons of word `index`'s code, of `count`, and how many of them there are.
pub fn word_buttons(count: usize, index: usize) -> ([Button; 2], usize) {
    if count <= BUTTONS.len() {
        ([BUTTONS[index], BUTTONS[index]], 1)
    } else {
        ([BUTTONS[index / BUTTONS.len()], BUTTONS[index % BUTTONS.len()]], 2)
    }
}

impl Moving {
    /// On `document`, its first word selected, laid out `columns` wide with `rows` lines
    /// showing.
    pub fn new(document: &Document, columns: usize, rows: usize) -> Self {
        let selected = (0..document.len()).find(|&index| document.is_word(index)).unwrap_or(0);
        Self { selected, top: 0, stage: None, columns, rows }
    }

    /// The selected word, if there are any.
    pub fn selected(&self, document: &Document) -> Option<usize> {
        document.is_word(self.selected).then_some(self.selected)
    }

    /// The first line on the screen.
    pub fn top(&self) -> usize {
        self.top
    }

    /// The line whose words have codes now, if one's been picked.
    pub fn stage(&self) -> Option<usize> {
        self.stage
    }

    /// Shows `rows` lines, as when word entry takes the bottom of the screen.
    pub fn resize(&mut self, document: &Document, rows: usize) {
        self.rows = rows;
        self.keep_in_view(document);
    }

    /// The selected word's line and column.
    fn place(&self, document: &Document) -> Option<(usize, usize)> {
        let mut place = None;
        starts(document, self.columns, |piece, line, column| {
            if piece == self.selected {
                place = Some((line, column));
            }
        });
        place
    }

    fn lines(&self, document: &Document) -> usize {
        starts(document, self.columns, |_, _, _| {})
    }

    /// The words starting on `line`, in order, with their columns, to `each`.
    fn on_line(&self, document: &Document, line: usize, mut each: impl FnMut(usize, usize)) {
        starts(document, self.columns, |piece, on, column| {
            if on == line {
                each(piece, column);
            }
        });
    }

    /// How many words start on `line`.
    pub fn count_on(&self, document: &Document, line: usize) -> usize {
        let mut count = 0;
        self.on_line(document, line, |_, _| count += 1);
        count
    }

    /// The `nth` word on `line`.
    fn nth_on(&self, document: &Document, line: usize, nth: usize) -> Option<usize> {
        let (mut found, mut seen) = (None, 0);
        self.on_line(document, line, |piece, _| {
            if seen == nth {
                found = Some(piece);
            }
            seen += 1;
        });
        found
    }

    /// The word on `line` nearest `column`: the last starting at or before it, or the first.
    fn near(&self, document: &Document, line: usize, column: usize) -> Option<usize> {
        let (mut first, mut last_before) = (None, None);
        self.on_line(document, line, |piece, start| {
            first = first.or(Some(piece));
            if start <= column {
                last_before = Some(piece);
            }
        });
        last_before.or(first)
    }

    fn keep_in_view(&mut self, document: &Document) {
        if let Some((line, _)) = self.place(document) {
            self.top = self.top.min(line).max((line + 1).saturating_sub(self.rows));
        }
    }

    fn select(&mut self, document: &Document, word: Option<usize>) {
        if let Some(word) = word {
            self.selected = word;
            self.keep_in_view(document);
        }
    }

    pub fn act(&mut self, document: &Document, action: Action) -> Outcome {
        let before = (self.selected, self.top, self.stage);
        let word = |index: &usize| document.is_word(*index);
        match action {
            Action::Left => self.select(document, (0..self.selected).rev().find(word)),
            Action::Right => self.select(document, (self.selected + 1..document.len()).find(word)),
            Action::Up => self.vertical(document, false),
            Action::Down => self.vertical(document, true),
            // A screen's worth of lines, as far as there are words.
            Action::PageUp | Action::PageDown => (0..self.rows).for_each(|_| self.vertical(document, action == Action::PageDown)),
            Action::Home => self.select(document, (0..document.len()).find(word)),
            Action::End => self.select(document, (0..document.len()).rev().find(word)),
            Action::Trigger(code) => self.trigger(document, code),
            Action::Confirm => return Outcome::Enter(Entry::After),
            Action::Delete | Action::Insert => return Outcome::Enter(Entry::Before),
            Action::LookUp | Action::Edit if self.selected(document).is_some() => return Outcome::Enter(Entry::Replace),
            Action::Back => return Outcome::Leave,
            _ => {}
        }
        if before == (self.selected, self.top, self.stage) { Outcome::Unchanged } else { Outcome::Moved }
    }

    /// To the nearest word on the next line down, or up, that has any.
    fn vertical(&mut self, document: &Document, down: bool) {
        let Some((line, column)) = self.place(document) else { return };
        let lines = self.lines(document);
        let mut next = line;
        while let Some(on) = if down { Some(next + 1).filter(|&on| on < lines) } else { next.checked_sub(1) } {
            next = on;
            if let Some(word) = self.near(document, on, column) {
                self.select(document, Some(word));
                return;
            }
        }
    }

    fn trigger(&mut self, document: &Document, code: u8) {
        if let Some(line) = self.stage {
            self.stage = None;
            self.select(document, self.nth_on(document, line, usize::from(code)));
            return;
        }
        let word = |index: &usize| document.is_word(*index);
        match rows::at(code) {
            Some(Place::Line(line)) => {
                let line = self.top + line;
                if let Some(first) = self.nth_on(document, line, 0) {
                    self.select(document, Some(first));
                    self.stage = Some(line);
                }
            }
            Some(Place::Start) => self.select(document, (0..document.len()).find(word)),
            Some(Place::End) => self.select(document, (0..document.len()).rev().find(word)),
            Some(Place::Address) | None => {}
        }
    }

    /// Ends the words' codes once LT's let go, returning whether that changed anything.
    pub fn triggers_held(&mut self, left: bool) -> bool {
        let over = self.stage.is_some() && !left;
        if over {
            self.stage = None;
        }
        over
    }

    /// The lines on the screen that have codes.
    pub fn showing(&self, document: &Document) -> usize {
        self.lines(document).saturating_sub(self.top).min(self.rows).min(rows::MOST)
    }

    /// LT's codes: the lines', without the jump to an address, or the picked line's words'.
    pub fn offers(&self, document: &Document) -> Offers {
        if let Some(line) = self.stage {
            return Offers { left: word_codes(self.count_on(document, line)), follow_on: Some(Trigger::Left), ..Offers::NONE };
        }
        let mut left = rows::codes(self.showing(document));
        let address = rows::FURTHER.iter().find(|&&(_, place)| place == Place::Address).map(|&(twice, _)| twice);
        if let (Codes::Two(firsts), Some(twice)) = (&mut left, address) {
            firsts[twice] &= !(1 << twice);
        }
        Offers { left, ..Offers::NONE }
    }

    /// Deletes the selected word, selecting the one before it, or after if it was first.
    pub fn delete(&mut self, document: &mut Document) -> Outcome {
        let Some(index) = self.selected(document) else { return Outcome::Unchanged };
        document.remove(index);
        let word = |at: &usize| document.is_word(*at);
        let next = (0..index).rev().find(word).or_else(|| (index..document.len()).find(word));
        self.selected = next.unwrap_or(0);
        self.keep_in_view(document);
        Outcome::Edited
    }

    /// LB in word entry with nothing typed: erases the word before where `entry` puts the
    /// next one, returning where it puts it now. After the selected word, that's the
    /// selected word, and the one before is selected, or, if it was first, the next one, the
    /// next word going before it; before or in place of it, the word before it goes.
    pub fn erase_before(&mut self, document: &mut Document, entry: Entry) -> (Outcome, Entry) {
        let Some(index) = self.selected(document) else { return (Outcome::Unchanged, entry) };
        if entry == Entry::After {
            let first = !(0..index).any(|at| document.is_word(at));
            let outcome = self.delete(document);
            let next = if first && self.selected(document).is_some() { Entry::Before } else { Entry::After };
            return (outcome, next);
        }
        let Some(before) = (0..index).rev().find(|&at| document.is_word(at)) else { return (Outcome::Unchanged, entry) };
        document.remove(before);
        self.selected = index - 1;
        self.keep_in_view(document);
        (Outcome::Edited, entry)
    }

    /// RB in moving mode: the selected word's case to the next, lower, Capitalized, UPPER.
    pub fn cycle_case(&mut self, document: &mut Document) -> Outcome {
        let Some(index) = self.selected(document) else { return Outcome::Unchanged };
        let next = match document.piece(index) {
            Some(Piece::Word { letters, case }) => case::next(case, letters),
            // Kept as it was, it's none of the three yet: lower case is the first.
            Some(Piece::Kept(letters)) => letters.iter().any(u8::is_ascii_alphabetic).then_some(Case::Lower),
            _ => None,
        };
        match next {
            Some(case) if document.set_case(index, case) => Outcome::Edited,
            _ => Outcome::Unchanged,
        }
    }

    /// Puts the word `letters`, picked in word entry, where `entry` says, and selects it.
    /// Returns whether it fit.
    /// A word replaced goes only once the new one's in, so one that doesn't fit loses nothing.
    pub fn put(&mut self, document: &mut Document, entry: Entry, letters: &[u8]) -> bool {
        let selected = self.selected(document);
        let at = match (entry, selected) {
            (_, None) => 0,
            (Entry::After | Entry::Replace, Some(index)) => index + 1,
            (Entry::Before, Some(index)) => index,
        };
        // A word replaced keeps its case, if it had one of the three; a new one starting a
        // sentence is capitalized.
        let case = match (entry, selected.and_then(|index| document.piece(index))) {
            (Entry::Replace, Some(Piece::Word { case, .. })) => case,
            // A replacement goes in after the old word, so it's what comes before that counts.
            _ if starts_sentence(document, if entry == Entry::Replace { at.saturating_sub(1) } else { at }) => Case::Capitalized,
            _ => Case::Lower,
        };
        if !document.insert(at, letters, case) {
            return false;
        }
        self.selected = at;
        if let (Entry::Replace, Some(index)) = (entry, selected) {
            document.remove(index);
            self.selected = index;
        }
        self.keep_in_view(document);
        true
    }
}
