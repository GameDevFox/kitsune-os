//! What the Levels list's icons mean, shown over the list's left side while the system
//! button's panel shows: the user's idea, 2026-12-13. The list draws itself again after, so
//! nothing under it is kept.

use levels::progress::Status;
use levels::worlds::SETS;

use super::level_icons::{self, Kind};
use crate::text;
use crate::video::{Color, Framebuffer};

const LEFT: usize = 60;
const TOP: usize = 160;
const WIDTH: usize = 1120;
const HEIGHT: usize = 560;
/// As the system button's panel's.
const BORDER: usize = 3;
const PADDING: usize = 30;
const ACCENT: Color = 0xFFFB_923C;
const BACKGROUND: Color = 0xFF20_2020;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF9A_9A9A;

/// An entry's height: an icon, and a little between.
const ROW_HEIGHT: usize = 64;
/// The font's height, to centre a line on its icon.
const GLYPH_HEIGHT: usize = 30;
/// Between an icon and what it means.
const LABEL_GAP: usize = 18;
const HEADING_HEIGHT: usize = 56;
/// The sets' column, right of the progress and kinds'.
const SETS_COLUMN: usize = 560;

const HEADING: &[u8] = b"What the icons mean";
const SETS_HEADING: &[u8] = b"Sets a level also counts toward";
const NUMBERING: &[u8] = b"2-3: world 2, its third level";

const STATUSES: [(Status, &[u8]); 3] = [(Status::New, b"not done yet"), (Status::Passed, b"passed"), (Status::Known, b"you said you know it")];
const KINDS: [(Kind, &[u8]); 2] = [(Kind::Lesson, b"a lesson: no code"), (Kind::Coding, b"a level: write code")];

/// Draws `label` beside the icon at the start of a row.
fn label(framebuffer: &Framebuffer, left: usize, top: usize, label: &[u8]) {
    let middle = top + (level_icons::PIXELS - GLYPH_HEIGHT) / 2;
    text::draw_scaled(framebuffer, left + level_icons::PIXELS + LABEL_GAP, middle, 1, label, TEXT_COLOR);
}

pub fn draw(framebuffer: &Framebuffer) {
    framebuffer.fill_rect(LEFT, TOP, WIDTH, HEIGHT, ACCENT);
    framebuffer.fill_rect(LEFT + BORDER, TOP + BORDER, WIDTH - 2 * BORDER, HEIGHT - 2 * BORDER, BACKGROUND);
    let (left, top) = (LEFT + BORDER + PADDING, TOP + BORDER + PADDING);
    text::draw_scaled(framebuffer, left, top, 1, HEADING, ACCENT);
    let first = top + HEADING_HEIGHT;
    let mut row = first;
    for (status, meaning) in STATUSES {
        level_icons::draw_status(framebuffer, left, row, status);
        label(framebuffer, left, row, meaning);
        row += ROW_HEIGHT;
    }
    for (kind, meaning) in KINDS {
        level_icons::draw_kind(framebuffer, left, row, kind);
        label(framebuffer, left, row, meaning);
        row += ROW_HEIGHT;
    }
    text::draw_scaled(framebuffer, left, row, 1, NUMBERING, DIM);
    let sets_left = left + SETS_COLUMN;
    text::draw_scaled(framebuffer, sets_left, top, 1, SETS_HEADING, TEXT_COLOR);
    for (place, set) in SETS.into_iter().enumerate() {
        let row = first + place * ROW_HEIGHT;
        level_icons::draw_set(framebuffer, sets_left, row, set);
        label(framebuffer, sets_left, row, set.name().as_bytes());
    }
}
