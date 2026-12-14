//! A failed case's memory, under Aki's bubble, as the user chose from mock-ups on 2026-12-13:
//! three rows, the bytes as they started, as they should be, and as they came out, under
//! their offsets from x0. Wrong bytes are red as they came out and green as wanted. A level
//! that only reads memory shows just how it started.

use core::fmt::Write;

use editor::Text;
use levels::memory::CaseMemory;
use levels::DATA_ADDRESS;

use crate::text;
use crate::video::{Color, Framebuffer};

const LEFT: usize = 80;
/// Below the bubble.
const GAP: usize = 40;
const PADDING: usize = 30;
const BORDER: usize = 2;
const LABEL_SCALE: usize = 2;
const BYTE_SCALE: usize = 2;
const BYTES_PER_ROW: usize = 8;
/// At most two blocks of eight with all three rows; past that, the first sixteen. A level that
/// only reads memory shows one row a block, so all of it fits.
const MOST_SHOWN: usize = 16;
const MOST_SHOWN_READING: usize = levels::DATA_BYTES;
const LABEL_WIDTH: usize = 260;
const CELL_WIDTH: usize = 84;
const HEADING_HEIGHT: usize = 50;
const OFFSET_HEIGHT: usize = 34;
const ROW_HEIGHT: usize = 66;
const BLOCK_GAP: usize = 20;
const WIDTH: usize = 2 * PADDING + LABEL_WIDTH + BYTES_PER_ROW * CELL_WIDTH;
const LINE_BYTES: usize = 32;

const BACKGROUND: Color = 0xFF1C_1C20;
const OUTLINE: Color = 0xFF46_4650;
const HEADING_COLOR: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF8C_8C96;
const RIGHT_COLOR: Color = 0xFF4A_DE80;
const WRONG_COLOR: Color = 0xFFF8_7171;

/// How many bytes to show: those that matter, and any that came out wrong.
fn shown(memory: &CaseMemory, matter: usize) -> usize {
    let last_wrong = (0..levels::DATA_BYTES).rev().find(|&place| memory.is_wrong(place)).map_or(0, |place| place + 1);
    let most = if memory.wanted.is_some() { MOST_SHOWN } else { MOST_SHOWN_READING };
    matter.max(last_wrong).clamp(1, most)
}

/// The rows each block has: started, then wanted and got if the level writes memory.
fn rows(memory: &CaseMemory) -> usize {
    if memory.wanted.is_some() { 3 } else { 1 }
}

fn block_height(memory: &CaseMemory) -> usize {
    OFFSET_HEIGHT + rows(memory) * ROW_HEIGHT
}

pub fn draw(framebuffer: &Framebuffer, below: usize, memory: &CaseMemory, matter: usize) {
    let count = shown(memory, matter);
    let blocks = count.div_ceil(BYTES_PER_ROW);
    let height = 2 * PADDING + HEADING_HEIGHT + blocks * block_height(memory) + (blocks - 1) * BLOCK_GAP;
    let top = below + GAP;
    framebuffer.fill_rect(LEFT, top, WIDTH, height, OUTLINE);
    framebuffer.fill_rect(LEFT + BORDER, top + BORDER, WIDTH - 2 * BORDER, height - 2 * BORDER, BACKGROUND);
    let left = LEFT + PADDING;
    let mut heading = Text::<LINE_BYTES>::new();
    let _ = write!(heading, "Memory from 0x{DATA_ADDRESS:x}");
    text::draw_scaled(framebuffer, left, top + PADDING, 1, heading.as_bytes(), HEADING_COLOR);
    let mut block_top = top + PADDING + HEADING_HEIGHT;
    for block in 0..blocks {
        let first = block * BYTES_PER_ROW;
        let places = first..(first + BYTES_PER_ROW).min(count);
        for place in places.clone() {
            let mut offset = Text::<LINE_BYTES>::new();
            let _ = write!(offset, "+{place}");
            text::draw_scaled(framebuffer, left + LABEL_WIDTH + (place - first) * CELL_WIDTH, block_top, 1, offset.as_bytes(), DIM);
        }
        let mut row_top = block_top + OFFSET_HEIGHT;
        let mut row = |label: &[u8], label_color: Color, byte: &dyn Fn(usize) -> (u8, Color)| {
            text::draw_scaled(framebuffer, left, row_top, LABEL_SCALE, label, label_color);
            for place in places.clone() {
                let (value, color) = byte(place);
                let mut digits = Text::<LINE_BYTES>::new();
                let _ = write!(digits, "{value:02x}");
                text::draw_scaled(framebuffer, left + LABEL_WIDTH + (place - first) * CELL_WIDTH, row_top, BYTE_SCALE, digits.as_bytes(), color);
            }
            row_top += ROW_HEIGHT;
        };
        row(b"started", DIM, &|place| (memory.started[place], DIM));
        if let Some(wanted) = memory.wanted {
            row(b"wanted", TEXT_COLOR, &|place| (wanted[place], if memory.is_wrong(place) { RIGHT_COLOR } else { TEXT_COLOR }));
            row(b"got", TEXT_COLOR, &|place| (memory.ended[place], if memory.is_wrong(place) { WRONG_COLOR } else { TEXT_COLOR }));
        }
        block_top += block_height(memory) + BLOCK_GAP;
    }
}
