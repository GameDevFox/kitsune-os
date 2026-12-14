//! The chart of which button or flick is which digit, for any scene to show while a number's
//! being entered, the user's design of 2026-12-12. Its four groups sit where they do on the
//! controller, the left stick top left and the buttons top right, the D-pad and the right
//! stick below, each a list from up at the top to down at the bottom, indented by where its
//! button sits. Each is labelled with its digit; in decimal the digit is dimmed and the total
//! pressing it makes follows, the user's choice, so a button is always seen as the same digit,
//! and the row is greyed where that can't go in. Along the top, what the bumpers and triggers
//! do.

use core::fmt::Write;

use actions::digits::{FACE, FACE_DIGITS, LEFT_STICK, PAD_DIGITS, RIGHT_STICK, WAYS};
use actions::number::{write_decimal, Number};
use actions::stick::Direction;
use editor::Text;
use gip::Button;
use text_layout::pictures::Picture;

use super::button_pictures::{self, Shade};
use crate::text;
use crate::video::{Color, Framebuffer};

const HEX_HEADING: &[u8] = b"Enter it in hex";
const DECIMAL_HEADING: &[u8] = b"Enter it in decimal";
const MINUS: &[u8] = b"click {LS} or {RS}: minus";
const ERASES: &[u8] = b"{LB} erases";
const FINISHES: &[u8] = b"{RB} finishes";
const TO_DECIMAL: &[u8] = b"{RT} decimal";
const ROOM: &[u8] = b"{RT} more  {LT} fewer";

/// The font's size, 16x30.
const GLYPH_WIDTH: usize = 16;
const GLYPH_HEIGHT: usize = 30;
const PICTURE: usize = button_pictures::PIXELS;
const HEX: u32 = 16;

/// From the chart's top to each line above the groups.
const INFO_TOP: usize = 40;
const CONTROLS_TOP: usize = 80;
/// From the chart's left to what the triggers do.
const TRIGGERS_LEFT: usize = 250;
/// Each group's top left: the left stick and the buttons, then the D-pad and the right stick.
const LEFT_STICK_AT: (usize, usize) = (0, 130);
const FACE_AT: (usize, usize) = (470, 130);
const PAD_AT: (usize, usize) = (140, 300);
const RIGHT_STICK_AT: (usize, usize) = (440, 300);
const ROW: usize = 36;
/// A row's indent step, by where its button sits.
const INDENT: usize = 22;
/// The furthest indent, Right's.
const MOST_INDENT: usize = 2 * INDENT;
/// Between a picture and the next, and before the label.
const GAP: usize = 4;
const LABEL_GAP: usize = 10;
/// Room for the longest total, as `-134,217,728`, and the most a label draws: the digit, a
/// gap, and that.
const LABEL_BYTES: usize = 16;
const TOTAL_LEFT: usize = 3 * GLYPH_WIDTH;
const LONGEST_LABEL: usize = 15;
const MINUS_TOP: usize = PAD_AT.1 + 4 * ROW + 10;
/// The info line: the number, `  = `, its total; and its reach, `-` to `-`.
const INFO_BYTES: usize = 48;

/// How much room it takes, for a scene that puts it over something.
pub const WIDTH: usize = RIGHT_STICK_AT.0 + MOST_INDENT + 2 * PICTURE + GAP + LABEL_GAP + LONGEST_LABEL * GLYPH_WIDTH;
pub const HEIGHT: usize = MINUS_TOP + GLYPH_HEIGHT;

const ACCENT: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const FADED: Color = 0xFF40_4040;

/// What a group is drawn with: the buttons' own pictures, the D-pad's arms, or a stick's
/// picture with the way it's flicked.
#[derive(Clone, Copy)]
enum Group {
    Face,
    Pad,
    Stick(Picture),
}

/// A row's indent, by where its button sits: Left none, Up and Down alike, Right most, so a
/// group is the diamond its buttons make. The user's standard for every chart of what the
/// buttons do: "Charts of what each button does" in `docs/vision.md`.
pub(super) fn indent(way: Direction) -> usize {
    INDENT
        * match way {
            Direction::Left => 0,
            Direction::Up | Direction::Down => 1,
            _ => MOST_INDENT / INDENT,
        }
}

pub(super) fn way_picture(way: Direction) -> Picture {
    match way {
        Direction::Up => Picture::Up,
        Direction::Down => Picture::Down,
        Direction::Left => Picture::Left,
        _ => Picture::Right,
    }
}

pub(super) fn face_picture(button: Button) -> Picture {
    match button {
        Button::A => Picture::A,
        Button::B => Picture::B,
        Button::X => Picture::X,
        _ => Picture::Y,
    }
}

/// Draws one group's four rows from `(x, y)`, top to bottom from its highest digit.
fn group(framebuffer: &Framebuffer, (x, y): (usize, usize), group: Group, digits: [u8; 4], number: &Number) {
    for (row, place) in (0..WAYS.len()).rev().enumerate() {
        let way = WAYS[place];
        let top = y + row * ROW;
        let digit = digits[place];
        let value = char::from(digit).to_digit(HEX).map_or(0, |value| value as u8);
        let lit = !number.is_decimal() || number.possible(value);
        let (shade, color) = if lit { (Shade::Full, ACCENT) } else { (Shade::Faded, FADED) };
        let mut left = x + indent(way);
        let picture_top = top + (GLYPH_HEIGHT - PICTURE) / 2;
        let pictures = match group {
            Group::Face => [Some(face_picture(FACE[place])), None],
            Group::Pad => [Some(way_picture(way)), None],
            Group::Stick(stick) => [Some(stick), Some(way_picture(way))],
        };
        for picture in pictures.into_iter().flatten() {
            button_pictures::draw_picture(framebuffer, left, picture_top, picture, shade);
            left += PICTURE + GAP;
        }
        let label_left = left - GAP + LABEL_GAP;
        if number.is_decimal() {
            let mut total = Text::<LABEL_BYTES>::new();
            let _ = write_decimal(number.total_if(value), &mut total);
            text::draw_scaled(framebuffer, label_left, top, 1, &[digit], if lit { DIM } else { FADED });
            text::draw_scaled(framebuffer, label_left + TOTAL_LEFT, top, 1, total.as_bytes(), color);
        } else {
            text::draw_scaled(framebuffer, label_left, top, 1, &[digit], color);
        }
    }
}

/// Draws it from `left` and `top`, for `number`.
pub fn draw(framebuffer: &Framebuffer, left: usize, top: usize, number: &Number) {
    let at = |(x, y): (usize, usize)| (left + x, top + y);
    let heading = if number.is_decimal() { DECIMAL_HEADING } else { HEX_HEADING };
    text::draw_scaled(framebuffer, left, top, 1, heading, ACCENT);
    draw_info(framebuffer, left, top + INFO_TOP, number);
    super::hint::draw(framebuffer, left, top + CONTROLS_TOP, ERASES, TEXT_COLOR);
    let finishes_left = left + WIDTH - super::hint::width(FINISHES);
    super::hint::draw(framebuffer, finishes_left, top + CONTROLS_TOP, FINISHES, TEXT_COLOR);
    // Before a digit, what the triggers do: start decimal, or make room in it.
    let empty = number.value().is_none();
    let triggers = match (number.is_decimal(), empty) {
        (true, true) => Some(ROOM),
        (false, true) if number.can_make_room() => Some(TO_DECIMAL),
        _ => None,
    };
    if let Some(triggers) = triggers {
        super::hint::draw(framebuffer, left + TRIGGERS_LEFT, top + CONTROLS_TOP, triggers, DIM);
    }
    group(framebuffer, at(LEFT_STICK_AT), Group::Stick(Picture::LeftStick), LEFT_STICK, number);
    group(framebuffer, at(FACE_AT), Group::Face, FACE_DIGITS, number);
    group(framebuffer, at(PAD_AT), Group::Pad, PAD_DIGITS, number);
    group(framebuffer, at(RIGHT_STICK_AT), Group::Stick(Picture::RightStick), RIGHT_STICK, number);
    if number.signed() {
        let minus_left = left + (WIDTH - super::hint::width(MINUS)) / 2;
        super::hint::draw(framebuffer, minus_left, top + MINUS_TOP, MINUS, DIM);
    }
}

/// The number so far, its total in decimal, and the furthest it can reach.
fn draw_info(framebuffer: &Framebuffer, left: usize, top: usize, number: &Number) {
    let mut line = Text::<INFO_BYTES>::new();
    let _ = number.write(&mut line);
    if number.is_decimal() {
        let _ = line.write_str("  = ");
        let _ = write_decimal(number.value().unwrap_or(0), &mut line);
    }
    text::draw_scaled(framebuffer, left, top, 1, line.as_bytes(), ACCENT);
    let mut reach = Text::<INFO_BYTES>::new();
    let (lowest, highest) = number.reach();
    if lowest < 0 {
        let _ = write_number(lowest, number.is_decimal(), &mut reach);
        let _ = reach.write_str(" to ");
    } else {
        let _ = reach.write_str("up to ");
    }
    let _ = write_number(highest, number.is_decimal(), &mut reach);
    let reach_left = left + WIDTH - text::width(reach.as_bytes(), 1);
    text::draw_scaled(framebuffer, reach_left, top, 1, reach.as_bytes(), DIM);
}

fn write_number(value: i64, decimal: bool, out: &mut impl Write) -> core::fmt::Result {
    if decimal {
        write_decimal(value, out)
    } else if value < 0 {
        write!(out, "-0x{:x}", value.unsigned_abs())
    } else {
        write!(out, "0x{value:x}")
    }
}
