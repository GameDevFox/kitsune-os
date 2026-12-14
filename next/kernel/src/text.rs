//! Text on the framebuffer, using a fixed-size bitmap font. The `text_layout` crate
//! decides where each character goes, including wrapping words, into a grid of characters,
//! and this draws what of the grid differs from what's on screen, with each continued line
//! marked in a gutter down the left. Text feeds in at the bottom and scrolls up.

use text_layout::grid::{Grid, MAX_ROWS};
use text_layout::MAX_COLUMNS;

use crate::video::{Color, Framebuffer, BLACK};

const GLYPH_WIDTH: usize = 16;
const GLYPH_HEIGHT: usize = 30;
const BYTES_PER_GLYPH_ROW: usize = 2;
const GLYPH_COUNT: usize = 128;
const BYTES_PER_GLYPH: usize = GLYPH_HEIGHT * BYTES_PER_GLYPH_ROW;

/// From the old project's font sheet, packed by `scripts/make-font.py`.
static FONT: &[u8; GLYPH_COUNT * BYTES_PER_GLYPH] = include_bytes!("font-16x30.bin");

/// Where the font's glyphs are, for the memory viewer's places.
pub fn font_address() -> u64 {
    FONT.as_ptr() as u64
}

const TEXT_COLOR: Color = 0xFFE0_E0E0;
/// Stands in for anything the font can't show.
const UNPRINTABLE: u8 = b'.';
const FIRST_PRINTABLE: u8 = 0x20;
const LAST_PRINTABLE: u8 = 0x7E;
const BLANK: u8 = b' ';

/// Pixels down the left of the text, where each continued line is marked, so a line that
/// starts with spaces can't be taken for one, though both are indented.
const GUTTER: usize = 8;

/// The mark: a small solid triangle pointing at the continued line, in the middle of its row, and
/// orange, as the page's headings are, rather than a character of the font.
const MARK: [u8; 9] = [0b10000, 0b11000, 0b11100, 0b11110, 0b11111, 0b11110, 0b11100, 0b11000, 0b10000];
const MARK_WIDTH: usize = 5;
const MARK_LEFT: usize = 1;
const MARK_COLOR: Color = 0xFFFB_923C;
const _: () = assert!(MARK_LEFT + MARK_WIDTH < GUTTER && MARK.len() < GLYPH_HEIGHT);

pub struct TextScreen {
    framebuffer: Framebuffer,
    /// What the screen should show.
    grid: Grid,
    /// What it does show, as characters: wherever the grid differs, it needs drawing.
    drawn: [[u8; MAX_COLUMNS]; MAX_ROWS],
    drawn_marks: [bool; MAX_ROWS],
    /// Rows not cleared yet. Each is cleared the first time it's drawn, as the screen
    /// can't be taken to be black: text goes straight to both of the display's buffers,
    /// and one blanked through the scene shows only once its frame ends, which the checks,
    /// running in a single frame, delay until they're done.
    uncleared: [bool; MAX_ROWS],
    /// How far across the text reaches, in pixels, which a row's clearing covers.
    width: usize,
    /// The row the next step looks at first, going round, so no row waits on the others.
    next_row: usize,
    /// Whether the grid may differ from what's drawn, so a step needn't compare them.
    changed: bool,
}

impl TextScreen {
    /// Text down the left of `framebuffer`, at most `most_columns` wide.
    pub fn new(framebuffer: Framebuffer, most_columns: usize) -> Self {
        let fitting = framebuffer.width.saturating_sub(GUTTER) / GLYPH_WIDTH;
        let columns = most_columns.min(fitting).clamp(text_layout::INDENT + 1, MAX_COLUMNS);
        let rows = MAX_ROWS.min(framebuffer.height / GLYPH_HEIGHT).max(1);
        let width = GUTTER + columns * GLYPH_WIDTH;
        let blank = [[BLANK; MAX_COLUMNS]; MAX_ROWS];
        // Changed, so every row gets cleared, with text or without.
        Self { framebuffer, grid: Grid::new(columns, rows), drawn: blank, drawn_marks: [false; MAX_ROWS], uncleared: [true; MAX_ROWS], width, next_row: 0, changed: true }
    }

    /// Lays text out, to be drawn a row at a time by `draw_step`.
    pub fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.grid.push(match byte {
                b'\n' | b'\r' | FIRST_PRINTABLE..=LAST_PRINTABLE => byte,
                _ => UNPRINTABLE,
            });
        }
        self.changed |= !bytes.is_empty();
    }

    /// Draws the next row that differs from what's on screen, returning false once none
    /// do. A row at a time, so a caller watching the UART can empty it between steps: a
    /// whole screen at once would take long enough to lose serial input.
    pub fn draw_step(&mut self) -> bool {
        if !self.changed {
            return false;
        }
        let (_, rows) = self.grid.size();
        for _ in 0..rows {
            let row = self.next_row;
            self.next_row = (row + 1) % rows;
            if self.draw_row(row) {
                return true;
            }
        }
        self.changed = false;
        false
    }

    /// Draws the characters of a row that differ from what's on screen, and its mark,
    /// returning whether there were any.
    fn draw_row(&mut self, row: usize) -> bool {
        let mut drew = false;
        if core::mem::take(&mut self.uncleared[row]) {
            self.framebuffer.fill_rect(0, row * GLYPH_HEIGHT, self.width, GLYPH_HEIGHT, BLACK);
            drew = true;
        }
        for (column, (&wanted, shown)) in self.grid.row(row).iter().zip(self.drawn[row].iter_mut()).enumerate() {
            if wanted == *shown {
                continue;
            }
            *shown = wanted;
            drew = true;
            if wanted == BLANK {
                self.framebuffer.fill_rect(GUTTER + column * GLYPH_WIDTH, row * GLYPH_HEIGHT, GLYPH_WIDTH, GLYPH_HEIGHT, BLACK);
            } else {
                put(&self.framebuffer, column, row, wanted);
            }
        }
        let continued = self.grid.continued(row);
        if continued != self.drawn_marks[row] {
            self.drawn_marks[row] = continued;
            drew = true;
            if continued {
                mark(&self.framebuffer, row);
            } else {
                self.framebuffer.fill_rect(0, row * GLYPH_HEIGHT, GUTTER, GLYPH_HEIGHT, BLACK);
            }
        }
        drew
    }
}

fn put(framebuffer: &Framebuffer, column: usize, row: usize, byte: u8) {
    let start = usize::from(byte) * BYTES_PER_GLYPH;
    let glyph = &FONT[start..start + BYTES_PER_GLYPH];
    let left = GUTTER + column * GLYPH_WIDTH;
    let top = row * GLYPH_HEIGHT;

    for (y, row) in glyph.chunks_exact(BYTES_PER_GLYPH_ROW).enumerate() {
        let bits = u16::from_be_bytes([row[0], row[1]]);
        let colors = (0..GLYPH_WIDTH).map(|x| {
            let lit = bits & (1 << (GLYPH_WIDTH - 1 - x)) != 0;
            if lit { TEXT_COLOR } else { BLACK }
        });
        framebuffer.put_row(left, top + y, colors);
    }
}

/// Marks a row as continuing the line above, in the gutter.
fn mark(framebuffer: &Framebuffer, row: usize) {
    let top = row * GLYPH_HEIGHT + (GLYPH_HEIGHT - MARK.len()) / 2;
    for (y, bits) in MARK.iter().enumerate() {
        let colors = (0..MARK_WIDTH).map(|x| if bits & (1 << (MARK_WIDTH - 1 - x)) != 0 { MARK_COLOR } else { BLACK });
        framebuffer.put_row(MARK_LEFT, top + y, colors);
    }
}

/// How wide `text` is in the console's font at `scale`, in pixels.
pub fn width(text: &[u8], scale: usize) -> usize {
    text.len() * GLYPH_WIDTH * scale
}

/// How tall a line of the console's font is at `scale`, in pixels.
pub fn height(scale: usize) -> usize {
    GLYPH_HEIGHT * scale
}

/// Draws `text` in the console's font, each of its pixels a `scale`-pixel square, with its
/// top left at `left`, `top`. Only the lit pixels are drawn, so it sits on whatever's there.
/// The first and last rows of a glyph cell, unscaled, that any of `text`'s characters
/// lights, or `None` if none lights any: where its ink is, rather than its cells, to line
/// text up by what's seen.
pub fn ink_rows(text: &[u8]) -> Option<(usize, usize)> {
    let mut rows: Option<(usize, usize)> = None;
    for &byte in text {
        let byte = if (FIRST_PRINTABLE..=LAST_PRINTABLE).contains(&byte) { byte } else { UNPRINTABLE };
        let start = usize::from(byte) * BYTES_PER_GLYPH;
        for (y, row) in FONT[start..start + BYTES_PER_GLYPH].chunks_exact(BYTES_PER_GLYPH_ROW).enumerate() {
            if row.iter().any(|&bits| bits != 0) {
                rows = Some(rows.map_or((y, y), |(first, last)| (first.min(y), last.max(y))));
            }
        }
    }
    rows
}

pub fn draw_scaled(framebuffer: &Framebuffer, left: usize, top: usize, scale: usize, text: &[u8], color: Color) {
    for (index, &byte) in text.iter().enumerate() {
        let byte = if (FIRST_PRINTABLE..=LAST_PRINTABLE).contains(&byte) { byte } else { UNPRINTABLE };
        let start = usize::from(byte) * BYTES_PER_GLYPH;
        let glyph_left = left + index * GLYPH_WIDTH * scale;
        for (y, row) in FONT[start..start + BYTES_PER_GLYPH].chunks_exact(BYTES_PER_GLYPH_ROW).enumerate() {
            let bits = u16::from_be_bytes([row[0], row[1]]);
            let lit = |x: usize| bits & (1 << (GLYPH_WIDTH - 1 - x)) != 0;
            // Each run of lit pixels is one rectangle.
            let mut x = 0;
            while x < GLYPH_WIDTH {
                if !lit(x) {
                    x += 1;
                    continue;
                }
                let run_start = x;
                while x < GLYPH_WIDTH && lit(x) {
                    x += 1;
                }
                framebuffer.fill_rect(glyph_left + run_start * scale, top + y * scale, (x - run_start) * scale, scale, color);
            }
        }
    }
}
