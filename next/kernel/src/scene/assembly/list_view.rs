//! The keyboard's list of instructions to insert, filtered by what's typed, in the right
//! panel.

use core::fmt::Write;

use editor::{starting_word, write_word, Editor, Text};

use super::{put, row_top, ACCENT, CELL_WIDTH, DIM, DIVIDER_WIDTH, DIVIDER_X, FIRST_PROGRAM_ROW, HEX_COLUMN, LIST_ROW, LIST_ROWS, PANEL_LEFT, ROW_HEIGHT, SELECTED_BACKGROUND, TEXT_COLOR};
use crate::video::Framebuffer;

pub fn draw(framebuffer: &Framebuffer, editor: &Editor, chosen: usize) {
    let mut heading = Text::<{ editor::FILTER_BYTES + 16 }>::new();
    let _ = heading.write_str("Insert: ");
    let _ = heading.write_str(core::str::from_utf8(editor.filter()).unwrap_or("?"));
    heading.push(b'_');
    put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, heading.as_bytes(), ACCENT);
    let first = (chosen + 1).saturating_sub(LIST_ROWS);
    let mut any = false;
    for (line, (index, form)) in editor.matches().enumerate().skip(first).take(LIST_ROWS).enumerate() {
        any = true;
        let row = LIST_ROW + line;
        let is_chosen = index == chosen;
        if is_chosen {
            framebuffer.fill_rect(DIVIDER_X + DIVIDER_WIDTH, row_top(row), framebuffer.width - DIVIDER_X - DIVIDER_WIDTH, ROW_HEIGHT, SELECTED_BACKGROUND);
        }
        let mut text = Text::<64>::new();
        let _ = write_word(starting_word(form), &mut text);
        put(framebuffer, PANEL_LEFT, row, text.as_bytes(), if is_chosen { ACCENT } else { TEXT_COLOR });
        put(framebuffer, PANEL_LEFT + 2 * HEX_COLUMN / 3 * CELL_WIDTH, row, form.name.as_bytes(), DIM);
    }
    if !any {
        put(framebuffer, PANEL_LEFT, LIST_ROW, b"No instruction starts with that.", DIM);
    }
}
