//! The catalogue drawn over the whole editor while it's open: a page of every category, laid
//! out as the table is, with the category chosen shown again underneath with what each
//! instruction does. See `editor::catalogue`.

use core::fmt::Write;

use actions::codes::BUTTONS;
use editor::catalogue::{on_page, pages};
use editor::reference::CATEGORIES;
use editor::Text;

use super::table_view::{draw_entries, COLUMNS, COLUMN_WIDTH, DETAILS_TOP, DIM, GROUP_HEIGHT, HEADING_ROW, TOP};
use super::{put, ACCENT, LEFT};
use crate::text;
use crate::video::{Framebuffer, BLACK};

const HINT: &[u8] = b"Press a category's button to see what each of its instructions does.";

fn draw_category(framebuffer: &Framebuffer, category: usize, page: usize, left: usize, top: usize, faded: bool, with_short: bool) {
    let entries = on_page(category, page).map(|(place, entry)| (Some(entry.mnemonic), entry.short, BUTTONS[place]));
    draw_entries(framebuffer, category, CATEGORIES[category].name, entries, left, top, faded, with_short);
}

/// Draws it all, on `page`, with `first` the place of the category's button pressed, if one
/// has been.
pub fn draw(framebuffer: &Framebuffer, page: usize, first: Option<usize>) {
    framebuffer.fill(BLACK);
    let mut heading = Text::<64>::new();
    let _ = write!(heading, "Every instruction, page {} of {}", page + 1, pages());
    put(framebuffer, LEFT, HEADING_ROW, heading.as_bytes(), ACCENT);
    for category in 0..CATEGORIES.len() {
        let (left, top) = (LEFT + category % COLUMNS * COLUMN_WIDTH, TOP + category / COLUMNS * GROUP_HEIGHT);
        draw_category(framebuffer, category, page, left, top, first.is_some_and(|first| first != category), false);
    }
    match first {
        Some(category) => draw_category(framebuffer, category, page, LEFT, DETAILS_TOP, false, true),
        None => text::draw_scaled(framebuffer, LEFT, DETAILS_TOP, 1, HINT, DIM),
    }
}
