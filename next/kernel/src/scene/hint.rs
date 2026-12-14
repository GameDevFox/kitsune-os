//! A line of text with pictures of buttons in it, as `{B} back`: see
//! `text_layout::pictures` for how they're written.

use text_layout::pictures::{columns, pieces, Piece, PICTURE_COLUMNS};

use super::button_pictures::{self, Shade};
use crate::text;
use crate::video::{Color, Framebuffer};

/// The console font's cells, which the pictures take two of.
const CELL_WIDTH: usize = 16;

/// How wide `line` is drawn, in pixels.
pub fn width(line: &[u8]) -> usize {
    columns(line) * CELL_WIDTH
}

/// Draws `line` with its top left at `left`, `top`, in `color`, and its pictures centred in
/// their cells, returning where it ended.
pub fn draw(framebuffer: &Framebuffer, left: usize, top: usize, line: &[u8], color: Color) -> usize {
    draw_shaded(framebuffer, left, top, line, color, Shade::Full)
}

/// The same, with its pictures faded as its text is, for a line that no longer applies.
pub fn draw_shaded(framebuffer: &Framebuffer, left: usize, top: usize, line: &[u8], color: Color, shade: Shade) -> usize {
    let cells = PICTURE_COLUMNS * CELL_WIDTH;
    let picture_top = top + text::height(1).saturating_sub(button_pictures::PIXELS) / 2;
    pieces(line).fold(left, |at, piece| match piece {
        Piece::Text(run) => {
            text::draw_scaled(framebuffer, at, top, 1, run, color);
            at + text::width(run, 1)
        }
        Piece::Picture(picture) => {
            button_pictures::draw_picture(framebuffer, at + (cells - button_pictures::PIXELS) / 2, picture_top, picture, shade);
            at + cells
        }
    })
}
