//! What a byte looks like in each view, as characters and how they're coloured, from "Kit64"
//! and "ASCII, drawn so every byte shows" in `docs/vision.md`. The kernel picks the colours.

use crate::settings::View;

/// Kit64's symbols, by a byte's low six bits.
pub const KIT64: &[u8; 64] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ@!";
/// The bits Kit64's symbol stands for; the rest pick its colour.
const SYMBOL_BITS: u32 = 6;
const SYMBOL_MASK: u8 = (1 << SYMBOL_BITS) - 1;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";
/// ASCII's characters are the low seven bits; the top one inverts.
const SEVEN_BITS: u8 = 0x7F;
const TOP_BIT: u8 = 0x80;
/// The first character that isn't a control character, and the one control character past
/// the printable ones, DEL.
const SPACE: u8 = 0x20;
const DELETE: u8 = 0x7F;
/// Caret notation's character for a control character is its value with this bit set: 1 is
/// `A`, and DEL's, `?`, has it cleared.
const CARET: u8 = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// White: text, and Kit64's first quadrant.
    Plain,
    /// Kit64's other quadrants, in order.
    Gold,
    Blue,
    Purple,
    /// Zero, quieter so the rest stands out.
    Dim,
    /// ASCII's control characters, red.
    Control,
    /// Where nothing is.
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Char(u8),
    /// Nothing drawn, as ASCII's `00`.
    Blank,
    /// A solid box, as ASCII's `ff`.
    Solid,
    /// A faint mark for a space, so it's never taken for a `00`.
    Space,
    /// A faint dot where there's nothing to read.
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: Glyph,
    pub tone: Tone,
    /// Drawn in the background's colour on the tone's.
    pub inverted: bool,
}

impl Cell {
    const fn new(glyph: Glyph, tone: Tone) -> Self {
        Self { glyph, tone, inverted: false }
    }
}

/// The most cells a byte takes, in any view.
pub const MOST_CELLS: usize = 2;

/// The cells `byte` takes in `view`, `None` if it can't be read.
pub fn cells(view: View, byte: Option<u8>) -> ([Cell; MOST_CELLS], usize) {
    let missing = Cell::new(Glyph::Missing, Tone::Nothing);
    let width = view.width();
    let Some(byte) = byte else { return ([missing; MOST_CELLS], width) };
    let cells = match view {
        View::Hex | View::Instructions => {
            let tone = if byte == 0 { Tone::Dim } else { Tone::Plain };
            let digit = |shift: u32| Cell::new(Glyph::Char(HEX_DIGITS[usize::from(byte >> shift & 0xF)]), tone);
            [digit(4), digit(0)]
        }
        View::Kit64 => [kit64(byte), missing],
        View::Ascii => [ascii(byte), missing],
    };
    (cells, width)
}

fn kit64(byte: u8) -> Cell {
    const QUADRANTS: [Tone; 4] = [Tone::Plain, Tone::Gold, Tone::Blue, Tone::Purple];
    let tone = if byte == 0 { Tone::Dim } else { QUADRANTS[usize::from(byte >> SYMBOL_BITS)] };
    Cell::new(Glyph::Char(KIT64[usize::from(byte & SYMBOL_MASK)]), tone)
}

fn ascii(byte: u8) -> Cell {
    match byte {
        0 => return Cell::new(Glyph::Blank, Tone::Plain),
        0xFF => return Cell::new(Glyph::Solid, Tone::Plain),
        _ => {}
    }
    let low = byte & SEVEN_BITS;
    let (glyph, tone) = match low {
        SPACE => (Glyph::Space, Tone::Plain),
        DELETE => (Glyph::Char(DELETE ^ CARET), Tone::Control),
        _ if low < SPACE => (Glyph::Char(low | CARET), Tone::Control),
        _ => (Glyph::Char(low), Tone::Plain),
    };
    Cell { glyph, tone, inverted: byte & TOP_BIT != 0 }
}
