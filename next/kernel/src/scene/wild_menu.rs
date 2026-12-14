//! The wild menu, drawn over the word editor's document while RB's held in word entry:
//! every character under a plain heading, in reading order, each with its whole code in
//! button pictures, as the instruction table has. Once a code's first button is pressed, the
//! codes it can't finish fade; after Right Right, all but the rarest. See `actions::wild`.

use actions::codes::BUTTONS;
use actions::wild::{code, WildShown, THREE, TWO};

use super::button_pictures::{self, Shade};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

/// Held at least this long before it shows, so a tap, the wild, doesn't flash it up.
pub const SHOW_AFTER_MICROSECONDS: u64 = 250_000;

const LEFT: usize = 16;
const TOP: usize = 10;
const ROW: usize = 36;
/// Each character's place: the character, a gap, and its code's pictures, the character
/// first so each reads as one with the code after it.
const CELL: usize = 3 * PICTURE_STEP + GLYPH_WIDTH + 2 * GAP;
const PICTURE_STEP: usize = button_pictures::PIXELS + 2;
const GAP: usize = 8;
const GLYPH_WIDTH: usize = 16;
const GLYPH_HEIGHT: usize = 30;
/// Half the alphabet a row, so its rows split at m and n: the word editor's, across the
/// screen.
pub const WIDE: usize = 13;
/// Nine a row, to stay left of Aki in a lesson.
pub const NARROW: usize = 9;
const LETTERS: usize = 26;
const DIGITS: usize = 10;

const ACCENT: Color = 0xFFFB_923C;
const DIM: Color = 0xFF80_8080;
const FADED: Color = 0xFF50_5050;

/// The sections: a heading and its characters.
fn sections() -> [(&'static [u8], &'static [u8]); 4] {
    [
        (b"Letters", &TWO[..LETTERS]),
        (b"Digits", &TWO[LETTERS..LETTERS + DIGITS]),
        (b"Punctuation", &TWO[LETTERS + DIGITS..]),
        (b"The rarest, three buttons", THREE),
    ]
}

/// How far down it reaches, `per_row` characters a row, for what's under it.
pub fn bottom(per_row: usize) -> usize {
    let rows: usize = sections().iter().map(|(_, characters)| 1 + characters.len().div_ceil(per_row)).sum();
    TOP + rows * ROW
}

/// How far across it reaches, `per_row` characters a row.
pub fn width(per_row: usize) -> usize {
    LEFT + per_row * CELL
}

/// Draws it at the screen's top left, `per_row` characters a row, as far as `shown` has
/// got, clearing `clear` pixels across under it, its letters in `capitals` if they're on.
pub fn draw(framebuffer: &Framebuffer, shown: WildShown, per_row: usize, clear: usize, capitals: bool) {
    framebuffer.fill_rect(0, 0, clear, bottom(per_row), BLACK);
    let mut row = 0;
    for (heading, characters) in sections() {
        text::draw_scaled(framebuffer, LEFT, TOP + row * ROW, 1, heading, DIM);
        row += 1;
        for (place, &character) in characters.iter().enumerate() {
            let (left, top) = (LEFT + (place % per_row) * CELL, TOP + (row + place / per_row) * ROW);
            draw_one(framebuffer, left, top, character, shown, capitals);
        }
        row += characters.len().div_ceil(per_row);
    }
}

fn draw_one(framebuffer: &Framebuffer, left: usize, top: usize, character: u8, shown: WildShown, capitals: bool) {
    let Some((buttons, length)) = code(character) else { return };
    // Whether what's pressed so far can still lead to it.
    let open = if shown.third { length == 3 } else { shown.first.is_none_or(|first| first == buttons[0]) };
    let (shade, color) = if open { (Shade::Full, ACCENT) } else { (Shade::Faded, FADED) };
    let picture_top = top + (GLYPH_HEIGHT - button_pictures::PIXELS) / 2;
    let glyph = if capitals { character.to_ascii_uppercase() } else { character };
    text::draw_scaled(framebuffer, left, top, 1, &[glyph], color);
    let pictures_left = left + GLYPH_WIDTH + GAP;
    for (step, &button) in buttons[..length].iter().enumerate() {
        button_pictures::draw(framebuffer, pictures_left + step * PICTURE_STEP, picture_top, BUTTONS[button], shade);
    }
}
