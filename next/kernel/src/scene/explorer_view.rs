//! The register explorer, drawn: each register a row of its 32 bits as boxes, from bit 31 on
//! the left, coloured by field as an instruction's are in `word_view`, so a register and an
//! instruction look like the same kind of thing; its name, address and value above, and each
//! field's number below. Under them, what the cursor's field is. `registers::explorer` says
//! where the cursor is; this only draws.

use core::fmt::Write;

use editor::Text;
use registers::explorer::Explorer;
use registers::{Access, Field, Register};

use super::word_view::{FIELD_COLORS, FIXED_BITS};
use crate::text;
use crate::video::{Color, Framebuffer};

const LEFT: usize = 160;
const FIRST_TOP: usize = 140;
/// From one register's top to the next's.
const REGISTER_HEIGHT: usize = 190;
const NAME_SCALE: usize = 2;
/// Its address and value, right of its name.
const DETAILS_LEFT: usize = LEFT + 300;
const DETAILS_DOWN: usize = 15;
const NUMBERS_DOWN: usize = 70;
const BITS_DOWN: usize = 100;
const LABELS_DOWN: usize = 152;
const BIT_WIDTH: usize = 50;
const BIT_HEIGHT: usize = 48;
/// The gap between boxes, and the cursor's outline around one.
const GAP: usize = 2;
const OUTLINE: usize = 5;
const CELL_WIDTH: usize = 16;
const CELL_HEIGHT: usize = 30;
/// Every fourth bit is numbered above the boxes.
const NUMBER_EVERY: u32 = 4;
const ABOUT_TOP: usize = FIRST_TOP + 4 * REGISTER_HEIGHT + 20;
const ABOUT_SPACING: usize = 36;
const LINE_BYTES: usize = 160;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF9A_9A9A;
const ACCENT: Color = 0xFFFB_923C;
const ONE_COLOR: Color = 0xFFFF_FFFF;
const ZERO_COLOR: Color = 0xFFB0_B0B0;

/// The boxes' left edge for `bit`.
fn bit_left(bit: u32) -> usize {
    LEFT + (u32::BITS - 1 - bit) as usize * BIT_WIDTH
}

fn field_color(field: Option<Field>) -> Color {
    field.map_or(FIXED_BITS, |field| FIELD_COLORS[(field.run + field.index as usize) % FIELD_COLORS.len()])
}

/// `about` with `{}` as `number`.
fn about(out: &mut dyn Write, about: &str, number: Option<u32>) -> core::fmt::Result {
    match (about.split_once("{}"), number) {
        (Some((before, after)), Some(number)) => write!(out, "{before}{number}{after}"),
        _ => out.write_str(about),
    }
}

/// An outline, `OUTLINE` thick, inside the box at `left`, `top`.
fn frame(framebuffer: &Framebuffer, left: usize, top: usize, width: usize, height: usize) {
    framebuffer.fill_rect(left, top, width, OUTLINE, ACCENT);
    framebuffer.fill_rect(left, top + height - OUTLINE, width, OUTLINE, ACCENT);
    framebuffer.fill_rect(left, top, OUTLINE, height, ACCENT);
    framebuffer.fill_rect(left + width - OUTLINE, top, OUTLINE, height, ACCENT);
}

fn draw_register(framebuffer: &Framebuffer, top: usize, register: &Register, base: u64, value: Option<u32>, cursor: Option<u32>) {
    let name_color = if cursor.is_some() { ACCENT } else { TEXT_COLOR };
    text::draw_scaled(framebuffer, LEFT, top, NAME_SCALE, register.name.as_bytes(), name_color);
    let mut details = Text::<LINE_BYTES>::new();
    let access = match register.access {
        Access::ReadWrite => "",
        Access::ReadOnly => "   read only",
        Access::WriteOnly => "   write only: it reads as 0",
    };
    let _ = match value {
        Some(value) => write!(details, "0x{:08x} = 0x{value:08x}{access}", base + register.offset),
        None => write!(details, "0x{:08x}{access}", base + register.offset),
    };
    text::draw_scaled(framebuffer, DETAILS_LEFT, top + DETAILS_DOWN, 1, details.as_bytes(), DIM);
    for bit in 0..u32::BITS {
        let left = bit_left(bit);
        if bit.is_multiple_of(NUMBER_EVERY) || bit == u32::BITS - 1 {
            let mut number = Text::<4>::new();
            let _ = write!(number, "{bit}");
            text::draw_scaled(framebuffer, left + (BIT_WIDTH - number.as_bytes().len() * CELL_WIDTH) / 2, top + NUMBERS_DOWN, 1, number.as_bytes(), DIM);
        }
        let boxes = top + BITS_DOWN;
        framebuffer.fill_rect(left, boxes, BIT_WIDTH - GAP, BIT_HEIGHT, field_color(register.field_at(bit)));
        if let Some(value) = value {
            let one = value >> bit & 1 != 0;
            let digit: &[u8] = if one { b"1" } else { b"0" };
            text::draw_scaled(framebuffer, left + (BIT_WIDTH - GAP - CELL_WIDTH) / 2, boxes + (BIT_HEIGHT - CELL_HEIGHT) / 2, 1, digit, if one { ONE_COLOR } else { ZERO_COLOR });
        }
    }
    // Over its neighbours, which are drawn after it.
    if let Some(bit) = cursor {
        frame(framebuffer, bit_left(bit) - OUTLINE, top + BITS_DOWN - OUTLINE, BIT_WIDTH - GAP + 2 * OUTLINE, BIT_HEIGHT + 2 * OUTLINE);
    }
    // Each field's number, or name, under its bits, centred.
    for (run, fields) in register.fields.iter().enumerate() {
        for index in 0..fields.count {
            let field = Field { run, index };
            let (lowest, width) = register.bits_of(field);
            let mut label = Text::<8>::new();
            let _ = match register.number_of(field) {
                Some(number) => write!(label, "{number}"),
                None => label.write_str(fields.name),
            };
            let left = bit_left(lowest + width - 1);
            let span = width as usize * BIT_WIDTH;
            let shown = label.as_bytes().len() * CELL_WIDTH;
            text::draw_scaled(framebuffer, left + span.saturating_sub(shown) / 2, top + LABELS_DOWN, 1, label.as_bytes(), DIM);
        }
    }
}

/// Draws `explorer` on a device at `base`, each register read with `read`, from its offset;
/// one that can't be read shows no value.
pub fn draw(framebuffer: &Framebuffer, explorer: &Explorer, base: u64, read: &dyn Fn(u64) -> Option<u32>) {
    for (place, register) in explorer.registers.iter().enumerate() {
        let cursor = (place == explorer.chosen).then_some(explorer.bit);
        draw_register(framebuffer, FIRST_TOP + place * REGISTER_HEIGHT, register, base, read(register.offset), cursor);
    }
    let register = explorer.register();
    let mut line = Text::<LINE_BYTES>::new();
    match register.field_at(explorer.bit) {
        Some(field) => {
            let (lowest, width) = register.bits_of(field);
            let fields = &register.fields[field.run];
            let _ = match width {
                1 => write!(line, "{} bit {lowest}, {}", register.name, fields.name),
                _ => write!(line, "{} bits {lowest} to {}, {}", register.name, lowest + width - 1, fields.name),
            };
            if let Some(number) = register.number_of(field) {
                let _ = write!(line, "{number}");
            }
            let _ = line.write_str(": ").and_then(|()| about(&mut line, fields.about, register.number_of(field)));
        }
        None => {
            let _ = write!(line, "{} bit {}: reserved, so nothing", register.name, explorer.bit);
        }
    }
    text::draw_scaled(framebuffer, LEFT, ABOUT_TOP, 1, line.as_bytes(), TEXT_COLOR);
    let mut line = Text::<LINE_BYTES>::new();
    let _ = write!(line, "{}: {}.", register.name, register.about);
    text::draw_scaled(framebuffer, LEFT, ABOUT_TOP + ABOUT_SPACING, 1, line.as_bytes(), DIM);
}
