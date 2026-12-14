//! Draws images stored in the format of `scripts/make-assets.py`: run-length
//! packets of symbols, a symbol being a full-color pixel or a palette index.


use crate::video::{Color, Framebuffer};

const HEADER_BYTES: usize = 7;
const INDEX_SIZE_AT: usize = 4;
const PALETTE_COUNT_AT: usize = 5;
const PALETTE_ENTRY_BYTES: usize = 3;

const ESCAPE: u8 = 0xFF;
const MAX_RAW: usize = 256;
const FULL_COLOR: usize = 0;
const PIXEL_BYTES: usize = 4;
const FULLY_OPAQUE: u8 = 0xFF;
const OPAQUE_BITS: Color = 0xFF00_0000;

/// The image data ended early or made no sense.
#[derive(Debug)]
pub struct BadImage;

/// A box on the screen, from `left` and `top` up to but not including `right` and
/// `bottom`, which can reach past any edge.
#[derive(Clone, Copy)]
pub struct Area {
    pub left: isize,
    pub top: isize,
    pub right: isize,
    pub bottom: isize,
}

impl Area {
    /// The part of it that's also in `other`, which may be empty.
    pub fn and(self, other: Self) -> Self {
        Self { left: self.left.max(other.left), top: self.top.max(other.top), right: self.right.min(other.right), bottom: self.bottom.min(other.bottom) }
    }

    fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    fn fill(self, framebuffer: &Framebuffer, color: Color) {
        let (left, top) = (self.left.max(0), self.top.max(0));
        if left < self.right && top < self.bottom {
            framebuffer.fill_rect(left as usize, top as usize, (self.right - left) as usize, (self.bottom - top) as usize, color);
        }
    }

    /// Fills it, clipped to the screen, but for any of it in `except`.
    pub fn fill_except(self, framebuffer: &Framebuffer, color: Color, except: Self) {
        let hole = self.and(except);
        if hole.is_empty() {
            self.fill(framebuffer, color);
            return;
        }
        Self { bottom: hole.top, ..self }.fill(framebuffer, color);
        Self { top: hole.bottom, ..self }.fill(framebuffer, color);
        Self { top: hole.top, bottom: hole.bottom, right: hole.left, ..self }.fill(framebuffer, color);
        Self { top: hole.top, bottom: hole.bottom, left: hole.right, ..self }.fill(framebuffer, color);
    }
}

/// Where an image's see-through pixels are painted over, rather than left as they were:
/// within `within`, but never in `except`.
#[derive(Clone, Copy)]
pub struct Blanking {
    pub color: Color,
    pub within: Area,
    pub except: Area,
}

fn rgb(red: u8, green: u8, blue: u8) -> Color {
    OPAQUE_BITS | u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
}

/// Leaves an image's colors at `percent` of their brightness, by changing its palette, which
/// it must have.
pub fn darken(data: &mut [u8], percent: u32) -> Result<(), BadImage> {
    let header = data.get(..HEADER_BYTES).ok_or(BadImage)?;
    if usize::from(header[INDEX_SIZE_AT]) == FULL_COLOR {
        return Err(BadImage);
    }
    let colors = usize::from(u16::from_le_bytes([header[PALETTE_COUNT_AT], header[PALETTE_COUNT_AT + 1]]));
    let palette = data.get_mut(HEADER_BYTES..HEADER_BYTES + colors * PALETTE_ENTRY_BYTES).ok_or(BadImage)?;
    palette.iter_mut().for_each(|channel| *channel = (u32::from(*channel) * percent / 100) as u8);
    Ok(())
}

/// How to turn this image's symbols into colors.
struct Symbols<'a> {
    /// 0 for full-color pixels, otherwise the size of a palette index.
    index_size: usize,
    palette: &'a [u8],
}

impl Symbols<'_> {
    fn size(&self) -> usize {
        if self.index_size == FULL_COLOR { PIXEL_BYTES } else { self.index_size }
    }

    /// Returns the color to draw, or `None` to skip the pixel. A full-color pixel
    /// is skipped unless fully solid, as there's no blending yet, so soft edges look
    /// jagged. Index 0 is always skip, and index N is palette entry N - 1.
    fn color(&self, symbol: &[u8]) -> Result<Option<Color>, BadImage> {
        if self.index_size == FULL_COLOR {
            let solid = symbol[3] == FULLY_OPAQUE;
            return Ok(solid.then(|| rgb(symbol[0], symbol[1], symbol[2])));
        }

        let index = symbol.iter().rev().fold(0, |value, &byte| value << 8 | usize::from(byte));
        if index == 0 {
            return Ok(None);
        }
        let start = (index - 1) * PALETTE_ENTRY_BYTES;
        let entry = self.palette.get(start..start + PALETTE_ENTRY_BYTES).ok_or(BadImage)?;
        Ok(Some(rgb(entry[0], entry[1], entry[2])))
    }
}

/// Tracks where the next pixel goes as the data is decoded.
struct Cursor<'a> {
    framebuffer: &'a Framebuffer,
    /// Where the image's top-left corner is, which can be off the screen to the left or
    /// above, as for a picture sliding in, or ears above the top.
    left: isize,
    top: isize,
    width: usize,
    blanking: Option<Blanking>,
    /// How many pixels of the image have been drawn so far.
    drawn: usize,
    total: usize,
}

impl Cursor<'_> {
    /// Fills `span` pixels of the image's `row` from `column`, leaving out any to the left of
    /// the screen or above it. The framebuffer leaves out any to the right or below.
    fn fill(&self, column: usize, row: usize, span: usize, color: Color) {
        let y = self.top + row as isize;
        let x = self.left + column as isize;
        let hidden = usize::try_from(-x).unwrap_or(0);
        if y < 0 || hidden >= span {
            return;
        }
        self.framebuffer.fill_rect((x + hidden as isize) as usize, y as usize, span - hidden, 1, color);
    }

    /// Paints over `span` see-through pixels from `column` in `row`, if it's blanking.
    fn blank(&self, column: usize, row: usize, span: usize) {
        let Some(blanking) = self.blanking else { return };
        let (x, y) = (self.left + column as isize, self.top + row as isize);
        let pixels = Area { left: x, top: y, right: x + span as isize, bottom: y + 1 };
        pixels.and(blanking.within).fill_except(self.framebuffer, blanking.color, blanking.except);
    }

    /// Draws `count` copies of a color, splitting them across rows as needed.
    fn run(&mut self, mut count: usize, color: Option<Color>) -> Result<(), BadImage> {
        if self.drawn + count > self.total {
            return Err(BadImage);
        }
        while count > 0 {
            let column = self.drawn % self.width;
            let row = self.drawn / self.width;
            let span = count.min(self.width - column);
            match color {
                Some(color) => self.fill(column, row, span, color),
                None => self.blank(column, row, span),
            }
            self.drawn += span;
            count -= span;
        }
        Ok(())
    }

    fn raw(&mut self, symbols: &[u8], format: &Symbols) -> Result<(), BadImage> {
        if self.drawn + symbols.len() / format.size() > self.total {
            return Err(BadImage);
        }
        for symbol in symbols.chunks_exact(format.size()) {
            let column = self.drawn % self.width;
            let row = self.drawn / self.width;
            match format.color(symbol)? {
                Some(color) => self.fill(column, row, 1, color),
                None => self.blank(column, row, 1),
            }
            self.drawn += 1;
        }
        Ok(())
    }
}

/// An image's width and height.
pub fn size(data: &[u8]) -> Result<(usize, usize), BadImage> {
    let header = data.get(..HEADER_BYTES).ok_or(BadImage)?;
    Ok((usize::from(u16::from_le_bytes([header[0], header[1]])), usize::from(u16::from_le_bytes([header[2], header[3]]))))
}

/// Draws an image with its top-left corner at `left`, `top`, which can be off the screen
/// on any side. Anything off the screen is clipped, and its see-through pixels leave what's
/// there.
pub fn draw(framebuffer: &Framebuffer, left: isize, top: isize, data: &[u8]) -> Result<(), BadImage> {
    draw_with(framebuffer, left, top, data, None)
}

/// Draws an image as `draw` does, but paints over its see-through pixels as `blanking`
/// says, so that what was there before, such as the image a moment ago, doesn't show
/// through, and with no blank moment, as each pixel is written once.
pub fn draw_blanking(framebuffer: &Framebuffer, left: isize, top: isize, data: &[u8], blanking: Blanking) -> Result<(), BadImage> {
    draw_with(framebuffer, left, top, data, Some(blanking))
}

fn draw_with(framebuffer: &Framebuffer, left: isize, top: isize, data: &[u8], blanking: Option<Blanking>) -> Result<(), BadImage> {
    let header = data.get(..HEADER_BYTES).ok_or(BadImage)?;
    let width = usize::from(u16::from_le_bytes([header[0], header[1]]));
    let height = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let index_size = usize::from(header[INDEX_SIZE_AT]);
    let palette_count = usize::from(u16::from_le_bytes([header[PALETTE_COUNT_AT], header[PALETTE_COUNT_AT + 1]]));
    if width == 0 || index_size > 2 {
        return Err(BadImage);
    }

    let packets_at = HEADER_BYTES + palette_count * PALETTE_ENTRY_BYTES;
    let palette = data.get(HEADER_BYTES..packets_at).ok_or(BadImage)?;
    let format = Symbols { index_size, palette };
    let size = format.size();

    // Its runs are many and small, so they're drawn without noting each, and its box, which
    // blanking stays inside too, is noted once instead.
    let quiet = Framebuffer { damage: None, ..*framebuffer };
    framebuffer.note_drawn(left, top, width, height);
    let mut cursor = Cursor { framebuffer: &quiet, left, top, width, blanking, drawn: 0, total: width * height };
    let mut at = packets_at;
    while at < data.len() {
        let first = data[at];
        if first == ESCAPE {
            let length = *data.get(at + 1).ok_or(BadImage)?;
            let count = if length == 0 { MAX_RAW } else { usize::from(length) };
            let end = at + 2 + count * size;
            cursor.raw(data.get(at + 2..end).ok_or(BadImage)?, &format)?;
            at = end;
        } else {
            let end = at + 1 + size;
            let symbol = data.get(at + 1..end).ok_or(BadImage)?;
            cursor.run(usize::from(first), format.color(symbol)?)?;
            at = end;
        }
    }
    if cursor.drawn == cursor.total {
        Ok(())
    } else {
        Err(BadImage)
    }
}
