//! The rows of bytes, with their addresses: the top row's at one end, the offsets along the
//! top, each row labelled with only its low digits, and the address after a rollover at the
//! other end. The cursor, and the left trigger's codes, for rows and then bytes.

use core::fmt::Write;

use actions::codes::{Open, BUTTONS};
use actions::system::Trigger;
use editor::{rows as row_codes, Text};
use memview::cells::{cells, Glyph, Tone};
use memview::instruction::{self, Tier};
use memview::settings::View;
use memview::layout::Layout;
use memview::viewer::{Stage, Viewer};

use super::{put, ACCENT, CELL_WIDTH, DIM, ROW_HEIGHT};
use crate::scene::button_pictures::{self, Shade};
use crate::scene::word_view;
use crate::video::{Color, Framebuffer, BLACK};

pub const HEADER_ROW: usize = 2;
const OFFSETS_ROW: usize = 3;
const FIRST_DATA_ROW: usize = 4;
pub const FOOTER_ROW: usize = FIRST_DATA_ROW + super::DATA_ROWS;
const LEFT: usize = CELL_WIDTH;
/// The labels' column, wide enough for a row's code, so holding LT moves nothing.
const LABEL_CELLS: usize = 4;
const LABEL_GAP: usize = 1;
/// Between a code's two pictures, side by side in a label.
const CODE_STEP: usize = button_pictures::PIXELS + 4;
/// The instruction the cursor is in.
const INSTRUCTION: Color = 0xFFB0_8CE0;
/// One Kitsune only recognizes, dimmer, as less certain: some of its words may be values
/// Arm reserves.
const RECOGNIZED: Color = 0xFF70_5C90;
/// Where a word isn't an instruction on the Pi, in the instructions view.
const NOT_AN_INSTRUCTION: &[u8] = b".word";
/// Where the cursor's word up close goes, in the instructions view: where the Assembly editor
/// puts its own, clear of the longest instruction a row shows.
const WORD_VIEW_LEFT: usize = 992;
/// Between it and the selected address, in cells.
const INSTRUCTION_GAP: usize = 3;

/// The second colour, for labels and the address past a rollover.
const ROLLED: Color = 0xFF8F_D19E;
const OUTLINE: usize = 2;
/// A space's mark: a small open bracket along the bottom of its cell.
const SPACE_LEFT: usize = 3;
const SPACE_WIDTH: usize = 10;
const SPACE_BOTTOM: usize = 24;
const SPACE_TICK: usize = 4;
const DOT: usize = 2;

fn tone(tone: Tone) -> Color {
    match tone {
        Tone::Plain => 0xFFE0_E0E0,
        Tone::Gold => 0xFFE6_C466,
        Tone::Blue => 0xFF6F_A8DC,
        Tone::Purple => 0xFFB0_8CE0,
        Tone::Dim => 0xFF5A_5A5A,
        Tone::Control => 0xFFE5_534B,
        Tone::Nothing => 0xFF3A_3A3A,
    }
}

/// Where the bytes and the labels start, as the labels are on the side the rows start from.
struct Columns {
    bytes: usize,
    labels: usize,
}

fn columns(layout: &Layout) -> Columns {
    if layout.settings.right_to_left {
        Columns { bytes: LEFT, labels: LEFT + (layout.width() + LABEL_GAP) * CELL_WIDTH }
    } else {
        Columns { bytes: LEFT + (LABEL_CELLS + LABEL_GAP) * CELL_WIDTH, labels: LEFT }
    }
}

/// `value`'s last `digits` hex digits, then `X` for each of `hidden`.
fn hex(value: u64, digits: usize, hidden: usize) -> Text<24> {
    let mut text = Text::new();
    let _ = write!(text, "{value:0digits$x}");
    (0..hidden).for_each(|_| {
        let _ = text.write_char('X');
    });
    text
}

/// The instruction the cursor is in, if it's one on the Pi, beside the selected address
/// on the side towards the middle, which is `selected_cells` long from `selected_left`.
/// Not in the instructions view, which has one on every row.
fn draw_instruction(framebuffer: &Framebuffer, viewer: &Viewer, shown: &[Option<u8>], row: usize, selected_left: usize, selected_cells: usize) {
    if viewer.settings.view == View::Instructions {
        return;
    }
    let Some((address, word)) = instruction::word_at(viewer.cursor(), shown_at(viewer, shown)) else { return };
    let mut text = Text::<48>::new();
    let Some(color) = color(instruction::write(word, address, &mut text)) else { return };
    let cells = text.as_bytes().len();
    let left = if viewer.settings.right_to_left { selected_left + (selected_cells + INSTRUCTION_GAP) * CELL_WIDTH } else { selected_left - (cells + INSTRUCTION_GAP) * CELL_WIDTH };
    put(framebuffer, left, row, text.as_bytes(), color);
}

/// An instruction's colour, by how well Kitsune knows it, if it is one.
fn color(tier: Tier) -> Option<Color> {
    match tier {
        Tier::Read => Some(INSTRUCTION),
        Tier::Recognized => Some(RECOGNIZED),
        Tier::Not => None,
    }
}

/// In the instructions view, the cursor's word up close in the space on the right, as the
/// Assembly editor shows its selected row: the user's idea on 2026-12-11.
fn draw_word_view(framebuffer: &Framebuffer, viewer: &Viewer, shown: &[Option<u8>]) {
    if viewer.settings.view != View::Instructions {
        return;
    }
    let Some((_, word)) = instruction::word_at(viewer.cursor(), shown_at(viewer, shown)) else { return };
    word_view::draw(framebuffer, WORD_VIEW_LEFT, FIRST_DATA_ROW, word, None, None, &|_| None);
}

/// The byte at an address, if it's among those `shown`.
fn shown_at<'a>(viewer: &Viewer, shown: &'a [Option<u8>]) -> impl Fn(u64) -> Option<u8> + 'a {
    let first = viewer.layout().row_address(viewer.top());
    move |address: u64| address.checked_sub(first).and_then(|index| shown.get(usize::try_from(index).ok()?)).copied().flatten()
}

/// In the instructions view, the row's instruction after its bytes and label, or a dim
/// `.word` where it isn't one on the Pi.
fn draw_row_instruction(framebuffer: &Framebuffer, layout: &Layout, columns: &Columns, address: u64, screen_row: usize, at: &impl Fn(u64) -> Option<u8>) {
    let Some((address, word)) = instruction::word_at(address, at) else { return };
    let after = if layout.settings.right_to_left { columns.labels + LABEL_CELLS * CELL_WIDTH } else { columns.bytes + layout.width() * CELL_WIDTH };
    let left = after + INSTRUCTION_GAP * CELL_WIDTH;
    let mut text = Text::<48>::new();
    match color(instruction::write(word, address, &mut text)) {
        Some(color) => put(framebuffer, left, screen_row, text.as_bytes(), color),
        None => put(framebuffer, left, screen_row, NOT_AN_INSTRUCTION, DIM),
    }
}

pub fn draw(framebuffer: &Framebuffer, viewer: &Viewer, shown: &[Option<u8>], codes: Option<Open>) {
    let layout = viewer.layout();
    let columns = columns(&layout);
    let top = viewer.top();
    let showing = viewer.showing();
    let label = |text: &[u8]| if layout.settings.right_to_left { columns.labels } else { columns.labels + LABEL_CELLS.saturating_sub(text.len()) * CELL_WIDTH };
    let high_digits = layout.address_digits - layout.label_digits;

    // The first row's address at the end the rows start from, and past a rollover at the other.
    let (start_row, end_row) = if layout.settings.bottom_to_top { (FOOTER_ROW, HEADER_ROW) } else { (HEADER_ROW, FOOTER_ROW) };
    let first = hex(layout.high(layout.row_address(top)), high_digits, layout.label_digits);
    put(framebuffer, label(first.as_bytes()), start_row, first.as_bytes(), DIM);
    if let Some(rolled) = (top..top + showing).find(|&row| layout.rolled_over(row, top)) {
        let after = hex(layout.high(layout.row_address(rolled)), high_digits, layout.label_digits);
        put(framebuffer, label(after.as_bytes()), end_row, after.as_bytes(), ROLLED);
    }

    let width = layout.settings.view.width();
    for slot in 0..layout.bytes {
        let offset = hex(layout.byte_at(slot) as u64, width, 0);
        let digits = offset.as_bytes();
        put(framebuffer, columns.bytes + layout.column(slot) * CELL_WIDTH, OFFSETS_ROW, &digits[digits.len() - width..], DIM);
    }
    let mut selected = Text::<24>::new();
    let _ = write!(selected, "{:#x}", viewer.cursor());
    // On the first address's row, at the end away from the labels, as a row can fill the width.
    let selected_left = if layout.settings.right_to_left { LEFT } else { framebuffer.width - LEFT - selected.as_bytes().len() * CELL_WIDTH };
    put(framebuffer, selected_left, start_row, selected.as_bytes(), ACCENT);
    draw_instruction(framebuffer, viewer, shown, start_row, selected_left, selected.as_bytes().len());

    let rows_open = codes.filter(|open| open.trigger == Trigger::Left && viewer.stage() == Stage::None);
    for line in 0..layout.geometry.rows {
        let row = layout.row_on(line, top);
        if row >= layout.total_rows() {
            continue;
        }
        let screen_row = FIRST_DATA_ROW + line;
        match rows_open {
            Some(open) if line < showing => {
                let shade = if open.first.is_some_and(|first| first != row_codes::first(line)) { Shade::Faded } else { Shade::Full };
                for (step, button) in row_codes::buttons(line).into_iter().enumerate() {
                    button_pictures::draw(framebuffer, columns.labels + step * CODE_STEP, picture_top(screen_row), button, shade);
                }
            }
            _ => {
                let text = hex(layout.low(layout.row_address(row)), layout.label_digits, 0);
                put(framebuffer, label(text.as_bytes()), screen_row, text.as_bytes(), if layout.rolled_over(row, top) { ROLLED } else { DIM });
            }
        }
        for slot in 0..layout.bytes {
            let byte = layout.byte_at(slot);
            if layout.row_address(row) + byte as u64 >= layout.range.end {
                continue;
            }
            let value = shown.get((row - top) * layout.bytes + byte).copied().flatten();
            let (cells, count) = cells(layout.settings.view, value);
            for (index, cell) in cells[..count].iter().enumerate() {
                draw_cell(framebuffer, columns.bytes + (layout.column(slot) + index) * CELL_WIDTH, screen_row * ROW_HEIGHT, *cell);
            }
        }
        if layout.settings.view == View::Instructions {
            draw_row_instruction(framebuffer, &layout, &columns, layout.row_address(row), screen_row, &shown_at(viewer, shown));
        }
    }
    draw_cursor(framebuffer, viewer, &layout, &columns);
    draw_word_view(framebuffer, viewer, shown);
    if viewer.stage() == Stage::Bytes {
        if let Some(open) = codes.filter(|open| open.trigger == Trigger::Left) {
            draw_byte_codes(framebuffer, viewer, &layout, &columns, open);
        }
    }
}

fn picture_top(screen_row: usize) -> usize {
    screen_row * ROW_HEIGHT + (ROW_HEIGHT - button_pictures::PIXELS) / 2
}

fn draw_cell(framebuffer: &Framebuffer, left: usize, top: usize, cell: memview::cells::Cell) {
    let color = tone(cell.tone);
    let ink = if cell.inverted {
        framebuffer.fill_rect(left, top, CELL_WIDTH, ROW_HEIGHT, color);
        BLACK
    } else {
        color
    };
    match cell.glyph {
        Glyph::Char(byte) => crate::text::draw_scaled(framebuffer, left, top, 1, &[byte], ink),
        Glyph::Blank => {}
        Glyph::Solid => framebuffer.fill_rect(left, top, CELL_WIDTH, ROW_HEIGHT, color),
        Glyph::Space => {
            let ink = if cell.inverted { BLACK } else { DIM };
            framebuffer.fill_rect(left + SPACE_LEFT, top + SPACE_BOTTOM, SPACE_WIDTH, OUTLINE, ink);
            framebuffer.fill_rect(left + SPACE_LEFT, top + SPACE_BOTTOM - SPACE_TICK, OUTLINE, SPACE_TICK, ink);
            framebuffer.fill_rect(left + SPACE_LEFT + SPACE_WIDTH - OUTLINE, top + SPACE_BOTTOM - SPACE_TICK, OUTLINE, SPACE_TICK, ink);
        }
        Glyph::Missing => framebuffer.fill_rect(left + (CELL_WIDTH - DOT) / 2, top + (ROW_HEIGHT - DOT) / 2, DOT, DOT, color),
    }
}

/// Where the byte at `address` is on the screen, in pixels, if it's showing.
fn place(viewer: &Viewer, layout: &Layout, columns: &Columns, address: u64) -> Option<(usize, usize)> {
    let row = layout.row_of(address);
    let line = layout.line(row, viewer.top())?;
    let slot = layout.byte_at((address - layout.row_address(row)) as usize);
    Some((columns.bytes + layout.column(slot) * CELL_WIDTH, (FIRST_DATA_ROW + line) * ROW_HEIGHT))
}

fn draw_cursor(framebuffer: &Framebuffer, viewer: &Viewer, layout: &Layout, columns: &Columns) {
    let Some((left, top)) = place(viewer, layout, columns, viewer.cursor()) else { return };
    let width = layout.settings.view.width() * CELL_WIDTH;
    framebuffer.fill_rect(left, top, width, OUTLINE, ACCENT);
    framebuffer.fill_rect(left, top + ROW_HEIGHT - OUTLINE, width, OUTLINE, ACCENT);
    framebuffer.fill_rect(left, top, OUTLINE, ROW_HEIGHT, ACCENT);
    framebuffer.fill_rect(left + width - OUTLINE, top, OUTLINE, ROW_HEIGHT, ACCENT);
}

/// The codes for the bytes of the cursor's row, underneath it, so they're pressed top to
/// bottom: one picture each, or two stacked, the first nearest its byte.
fn draw_byte_codes(framebuffer: &Framebuffer, viewer: &Viewer, layout: &Layout, columns: &Columns, open: Open) {
    let Some((_, row_top)) = place(viewer, layout, columns, viewer.cursor()) else { return };
    let (targets, stride) = viewer.targets();
    let stacked = targets > BUTTONS.len();
    let below = if stacked { 2 } else { 1 };
    framebuffer.fill_rect(columns.bytes, row_top + ROW_HEIGHT, layout.width() * CELL_WIDTH, below * ROW_HEIGHT, BLACK);
    let byte_width = layout.settings.view.width() * CELL_WIDTH;
    for target in 0..targets {
        let left = columns.bytes + layout.column(target * stride) * CELL_WIDTH + byte_width.saturating_sub(button_pictures::PIXELS) / 2;
        let buttons = if stacked { [Some(target / BUTTONS.len()), Some(target % BUTTONS.len())] } else { [Some(target), None] };
        let shade = if stacked && open.first.is_some_and(|first| first != target / BUTTONS.len()) { Shade::Faded } else { Shade::Full };
        for (step, place) in buttons.into_iter().enumerate() {
            let Some(place) = place else { continue };
            let top = row_top + (step + 1) * ROW_HEIGHT + (ROW_HEIGHT - button_pictures::PIXELS) / 2;
            button_pictures::draw(framebuffer, left, top, BUTTONS[place], shade);
        }
    }
}
