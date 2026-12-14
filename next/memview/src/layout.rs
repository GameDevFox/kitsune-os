//! Where everything goes on the screen, in cells, from the settings: which byte of a row each
//! place on it shows, as the direction and byte order have it, and how addresses are written
//! without repeating them, "Addresses without repeating them" in `docs/vision.md`.

use crate::settings::Settings;
use crate::Range;

const BITS_PER_DIGIT: u32 = 4;

/// The room the rows have: cells across for the bytes, and rows down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub columns: usize,
    pub rows: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub settings: Settings,
    pub range: Range,
    pub geometry: Geometry,
    /// Bytes on each row.
    pub bytes: usize,
    /// The hex digits each row's label has: as few as count one screen of bytes.
    pub label_digits: usize,
    /// The hex digits of the range's last address, and so of a whole one written out.
    pub address_digits: usize,
}

/// How many hex digits it takes to write `value`, at least 1.
fn digits_for(value: u64) -> usize {
    (u64::BITS - value.leading_zeros()).div_ceil(BITS_PER_DIGIT).max(1) as usize
}

impl Layout {
    pub fn new(settings: Settings, range: Range, geometry: Geometry) -> Self {
        let bytes = settings.row_bytes(geometry.columns);
        let screen = (bytes * geometry.rows) as u64;
        let label_digits = digits_for(screen.saturating_sub(1));
        let address_digits = digits_for(range.end.saturating_sub(1)).max(label_digits + 1);
        Self { settings, range, geometry, bytes, label_digits, address_digits }
    }

    /// The rows the whole range takes, the last perhaps short.
    pub fn total_rows(&self) -> usize {
        ((self.range.end - self.range.first) as usize).div_ceil(self.bytes)
    }

    /// The first address of row `row`, counted from the range's start.
    pub fn row_address(&self, row: usize) -> u64 {
        self.range.first + (row * self.bytes) as u64
    }

    /// The row `address` is on.
    pub fn row_of(&self, address: u64) -> usize {
        (address - self.range.first) as usize / self.bytes
    }

    /// Which byte of a row, in address order, place `slot` shows, counted from the left. It's
    /// its own inverse: the byte `slot` shows sits at place `slot`'s answer.
    pub fn byte_at(&self, slot: usize) -> usize {
        let mut byte = slot;
        if self.settings.right_to_left {
            byte = self.bytes - 1 - byte;
        }
        match self.settings.group_bytes() {
            Some(group) if self.settings.as_numbers => byte / group * group + (group - 1 - byte % group),
            _ => byte,
        }
    }

    /// The cell a place on a row starts at, after the gaps between groups before it.
    pub fn column(&self, slot: usize) -> usize {
        slot * self.settings.view.width() + self.settings.group_bytes().map_or(0, |group| slot / group)
    }

    /// The cells a row takes.
    pub fn width(&self) -> usize {
        self.settings.row_width(self.bytes)
    }

    /// Which line of the screen row `row` is on, with row `top` the first shown, if it is.
    pub fn line(&self, row: usize, top: usize) -> Option<usize> {
        let down = row.checked_sub(top).filter(|&down| down < self.geometry.rows)?;
        Some(if self.settings.bottom_to_top { self.geometry.rows - 1 - down } else { down })
    }

    /// The row on line `line` of the screen.
    pub fn row_on(&self, line: usize, top: usize) -> usize {
        top + if self.settings.bottom_to_top { self.geometry.rows - 1 - line } else { line }
    }

    /// The part of `address` its row label leaves out, which the header writes.
    pub fn high(&self, address: u64) -> u64 {
        address >> (self.label_digits as u32 * BITS_PER_DIGIT)
    }

    /// The part a row's label writes.
    pub fn low(&self, address: u64) -> u64 {
        address & ((1 << (self.label_digits as u32 * BITS_PER_DIGIT)) - 1)
    }

    /// Whether row `row`'s label is past a rollover from row `top`'s, and so in the second
    /// colour. At most one happens on a screen, as the label has room to count it.
    pub fn rolled_over(&self, row: usize, top: usize) -> bool {
        self.high(self.row_address(row)) != self.high(self.row_address(top))
    }
}
