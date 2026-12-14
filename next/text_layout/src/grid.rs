//! What the console's screen should show, kept as characters rather than drawn at once:
//! the user's design, 2026-12-12, after Linux's console. The screen keeps a copy of what
//! it last drew and redraws only the characters that differ, so text feeds in at the
//! bottom and scrolls up without copying pixels, which would mean reading the uncached
//! framebuffer.
//!
//! A `Layout` already lays rows out in a ring, wrapping back to the top; this keeps that
//! ring and reads it from its oldest row once every row has been used, so the cursor's row
//! is always the bottom one.

use crate::{Draw, Layout, MAX_COLUMNS};

/// The most rows a grid holds: the console's 36 at 30 pixels a row on a 1080-line screen.
pub const MAX_ROWS: usize = 36;

const BLANK: u8 = b' ';

pub struct Grid {
    layout: Layout,
    columns: usize,
    rows: usize,
    /// By the layout's own rows, which wrap back to the top.
    cells: [[u8; MAX_COLUMNS]; MAX_ROWS],
    continued: [bool; MAX_ROWS],
    /// The layout's row the cursor is on.
    cursor: usize,
    /// Whether every row has been used, so the oldest is the one after the cursor's.
    full: bool,
}

impl Grid {
    pub fn new(columns: usize, rows: usize) -> Self {
        assert!(rows <= MAX_ROWS, "a grid holds at most {MAX_ROWS} rows");
        Self { layout: Layout::new(columns, rows), columns, rows, cells: [[BLANK; MAX_COLUMNS]; MAX_ROWS], continued: [false; MAX_ROWS], cursor: 0, full: false }
    }

    /// Its size in characters, columns then rows.
    pub fn size(&self) -> (usize, usize) {
        (self.columns, self.rows)
    }

    /// Lays out one byte, as `Layout::push` does.
    pub fn push(&mut self, byte: u8) {
        let Self { layout, cells, continued, cursor, full, .. } = self;
        layout.push(byte, &mut |draw| match draw {
            Draw::Glyph { column, row, byte } => cells[row][column] = byte,
            Draw::Blank { column, row } => cells[row][column] = BLANK,
            Draw::Continued(row) => continued[row] = true,
            Draw::ClearRow(row) => {
                cells[row] = [BLANK; MAX_COLUMNS];
                continued[row] = false;
                // Back at the top means every row has been used.
                *full |= row == 0;
                *cursor = row;
            }
        });
    }

    /// The layout's row shown `row` rows from the top of the screen.
    fn place(&self, row: usize) -> usize {
        if self.full {
            (self.cursor + 1 + row) % self.rows
        } else {
            row
        }
    }

    /// The characters shown on a row of the screen, counted from the top, a space where
    /// there's none.
    pub fn row(&self, row: usize) -> &[u8] {
        &self.cells[self.place(row)][..self.columns]
    }

    /// Whether a row of the screen continues the line above it.
    pub fn continued(&self, row: usize) -> bool {
        self.continued[self.place(row)]
    }
}
