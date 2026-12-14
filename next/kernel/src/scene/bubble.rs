//! Speech bubbles: lines of text in the console's font, on white with rounded corners and
//! an orange border, and a tail pointing right, at whoever is speaking.

use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

const FILL: Color = 0xFFF5_F5F5;
const BORDER_COLOR: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFF20_2020;
const BORDER: usize = 3;
const RADIUS: usize = 16;
/// Between the text and the border.
const PADDING: usize = 20;
/// The tail: how far it reaches past the bubble's right edge, and half its height where
/// it leaves the bubble.
const TAIL_LENGTH: usize = 36;
const TAIL_HALF: usize = 14;
const TEXT_SCALE: usize = 1;

/// Where a bubble was drawn, border and tail included, to clear it later.
#[derive(Clone, Copy)]
pub struct Drawn {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Drawn {
    /// The row below it, for something drawn under it.
    pub fn bottom(&self) -> usize {
        self.top + self.height
    }
}

/// How far a row `from_edge` rows from a rounded rectangle's top or bottom is inset at
/// each end, for corners of `radius`.
fn inset(from_edge: usize, radius: usize) -> usize {
    if from_edge >= radius {
        return 0;
    }
    let rise = radius - from_edge;
    radius - (radius * radius - rise * rise).isqrt()
}

fn rounded(framebuffer: &Framebuffer, left: usize, top: usize, width: usize, height: usize, radius: usize, color: Color) {
    for row in 0..height {
        let inset = inset(row.min(height - 1 - row), radius);
        framebuffer.fill_rect(left + inset, top + row, width.saturating_sub(2 * inset), 1, color);
    }
}

/// A triangle from the bubble's right edge at `x`, centred on `middle`, narrowing to its
/// point `length` to the right, `half` tall either side where it starts.
fn tail(framebuffer: &Framebuffer, x: usize, middle: usize, length: usize, half: usize, color: Color) {
    for step in 0..length {
        let reach = half * (length - step) / length;
        framebuffer.fill_rect(x + step, middle - reach, 1, 2 * reach, color);
    }
}

/// Draws a bubble holding `lines`, its right edge at `right`, centred on `middle`, where
/// its tail is too, however many lines it has. Returns where it went.
pub fn draw(framebuffer: &Framebuffer, right: usize, middle: usize, lines: &[&[u8]]) -> Drawn {
    let widest = lines.iter().map(|line| super::hint::width(line)).max().unwrap_or(0);
    let width = widest + 2 * (PADDING + BORDER);
    let height = lines.len() * text::height(TEXT_SCALE) + 2 * (PADDING + BORDER);
    let left = right.saturating_sub(width);
    let top = middle.saturating_sub(height / 2);
    let tail_y = middle;
    rounded(framebuffer, left, top, width, height, RADIUS, BORDER_COLOR);
    tail(framebuffer, right - BORDER, tail_y, TAIL_LENGTH + BORDER, TAIL_HALF + BORDER, BORDER_COLOR);
    rounded(framebuffer, left + BORDER, top + BORDER, width - 2 * BORDER, height - 2 * BORDER, RADIUS - BORDER, FILL);
    tail(framebuffer, right - 2 * BORDER, tail_y, TAIL_LENGTH, TAIL_HALF, FILL);
    for (number, line) in lines.iter().enumerate() {
        let line_top = top + BORDER + PADDING + number * text::height(TEXT_SCALE);
        super::hint::draw(framebuffer, left + BORDER + PADDING, line_top, line, TEXT_COLOR);
    }
    // The tail is far shorter than any bubble, so it's inside its height.
    Drawn { left, top, width: width + TAIL_LENGTH, height }
}

/// Clears a bubble drawn before.
pub fn clear(framebuffer: &Framebuffer, drawn: Drawn) {
    framebuffer.fill_rect(drawn.left, drawn.top, drawn.width, drawn.height, BLACK);
}
