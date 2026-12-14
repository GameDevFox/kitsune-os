//! Where each character of the console goes on a grid of character cells, with words
//! wrapped whole, and continued lines indented and marked, so a line that starts with
//! spaces can't be taken for a continued one.
//!
//! Text arrives a byte at a time and is drawn at once, typing included, so a word is
//! already on screen by the time it reaches the edge. It's then moved: blanked where it
//! was and drawn again on the next line, if it fits there. One that doesn't, such as a
//! word that started its line, breaks where it reached the edge.
//!
//! This only decides what to draw. `grid` keeps it as characters, and the kernel's
//! `text.rs` draws that.
#![cfg_attr(not(test), no_std)]

/// How many columns a continued line is indented by.
pub const INDENT: usize = 2;
/// The widest grid a layout handles, as a moving word is kept to redraw it.
pub const MAX_COLUMNS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    Glyph { column: usize, row: usize, byte: u8 },
    Blank { column: usize, row: usize },
    /// This row continues the line above, wrapped onto it, which the screen marks beside
    /// it. It comes with the row's first character, as the row is cleared after the wrap,
    /// and a mark drawn then would go too.
    Continued(usize),
    /// The cursor has moved onto this row, which should be cleared before anything
    /// else is drawn. It's always the last thing a byte draws, so the screen can clear
    /// it a scanline at a time while watching for input.
    ClearRow(usize),
}

pub struct Layout {
    columns: usize,
    rows: usize,
    column: usize,
    row: usize,
    /// Where this row's text starts: 0, or `INDENT` on a continued line.
    row_start: usize,
    /// The last character filled its row, so the cursor has moved to a continued line
    /// that nothing has been drawn on yet.
    just_wrapped: bool,
    /// Whether anything has been drawn on this row yet, which a continued row is marked with.
    row_started: bool,
    /// The word being written, as far as it's gone on its row.
    word: [u8; MAX_COLUMNS],
    word_length: usize,
    word_column: usize,
    word_row: usize,
}

impl Layout {
    pub fn new(columns: usize, rows: usize) -> Self {
        assert!(columns > INDENT && columns <= MAX_COLUMNS, "a layout needs room for an indented line");
        assert!(rows > 0, "a layout needs a row");
        Self {
            columns,
            rows,
            column: 0,
            row: 0,
            row_start: 0,
            just_wrapped: false,
            row_started: false,
            word: [0; MAX_COLUMNS],
            word_length: 0,
            word_column: 0,
            word_row: 0,
        }
    }

    /// Lays out one byte, calling `draw` for each change to the grid. Bytes other than
    /// `\n`, `\r` and space are drawn as glyphs, so the caller replaces any it can't show.
    pub fn push(&mut self, byte: u8, draw: &mut impl FnMut(Draw)) {
        match byte {
            b'\n' => {
                self.word_length = 0;
                if self.just_wrapped {
                    // The full line already moved the cursor down. This is a new line,
                    // not a continued one, so it isn't indented.
                    self.just_wrapped = false;
                    self.column = 0;
                    self.row_start = 0;
                } else {
                    self.next_row(0, draw);
                }
            }
            b'\r' => {
                self.word_length = 0;
                self.column = 0;
            }
            b' ' => {
                self.word_length = 0;
                if self.just_wrapped {
                    // A continued line doesn't start with the space it was broken at.
                    self.just_wrapped = false;
                } else {
                    self.put(byte, draw);
                }
            }
            _ => {
                if self.just_wrapped {
                    self.just_wrapped = false;
                    self.move_word_down(draw);
                }
                if self.word_length == 0 {
                    self.word_column = self.column;
                    self.word_row = self.row;
                }
                self.word[self.word_length] = byte;
                self.word_length += 1;
                self.put(byte, draw);
            }
        }
    }

    /// After a wrap mid-word, moves what's been drawn of the word to the new line, if it
    /// fits there. A word that started its old line never does, as it's as long as a line.
    fn move_word_down(&mut self, draw: &mut impl FnMut(Draw)) {
        // Room for the word and the character about to join it.
        let fits = self.row_start + self.word_length < self.columns;
        if self.word_length == 0 || !fits {
            // It stays broken, and what follows starts a new piece of it.
            self.word_length = 0;
            return;
        }
        for offset in 0..self.word_length {
            draw(Draw::Blank { column: self.word_column + offset, row: self.word_row });
        }
        // The character that moved it follows straight away, and marks the row.
        for (offset, &byte) in self.word[..self.word_length].iter().enumerate() {
            draw(Draw::Glyph { column: self.row_start + offset, row: self.row, byte });
        }
        self.word_column = self.row_start;
        self.word_row = self.row;
        self.column = self.row_start + self.word_length;
    }

    /// Before the first thing drawn on a row, marks it if it continues the line above.
    fn start_row(&mut self, draw: &mut impl FnMut(Draw)) {
        if !self.row_started {
            self.row_started = true;
            if self.row_start == INDENT {
                draw(Draw::Continued(self.row));
            }
        }
    }

    fn put(&mut self, byte: u8, draw: &mut impl FnMut(Draw)) {
        self.start_row(draw);
        draw(Draw::Glyph { column: self.column, row: self.row, byte });
        self.column += 1;
        // Wrap now, so the new row gets cleared before the next character arrives.
        if self.column == self.columns {
            self.next_row(INDENT, draw);
            self.just_wrapped = true;
        }
    }

    /// Wraps back to the top: `grid::Grid` reads the rows from the oldest, so the screen
    /// scrolls.
    fn next_row(&mut self, start: usize, draw: &mut impl FnMut(Draw)) {
        self.row = (self.row + 1) % self.rows;
        self.column = start;
        self.row_start = start;
        self.row_started = false;
        draw(Draw::ClearRow(self.row));
    }
}

#[cfg(test)]
mod tests;

pub mod code;
pub mod grid;
pub mod pictures;
pub mod wrap;
