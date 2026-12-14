use memview::cells::{cells, Cell, Glyph, Tone};
use memview::settings::View;

fn one(view: View, byte: u8) -> Cell {
    cells(view, Some(byte)).0[0]
}

fn plain(glyph: Glyph, tone: Tone) -> Cell {
    Cell { glyph, tone, inverted: false }
}

#[test]
fn hex_is_two_digits_with_zero_dimmed() {
    let (cells_2a, width) = cells(View::Hex, Some(0x2a));
    assert_eq!(width, 2);
    assert_eq!(cells_2a, [plain(Glyph::Char(b'2'), Tone::Plain), plain(Glyph::Char(b'a'), Tone::Plain)]);
    assert_eq!(cells(View::Hex, Some(0)).0, [plain(Glyph::Char(b'0'), Tone::Dim); 2]);
    assert_eq!(cells(View::Hex, Some(0xf0)).0[1].tone, Tone::Plain, "only a whole zero is dim");
}

#[test]
fn kit64_is_a_symbol_for_the_low_six_bits_coloured_by_the_top_two() {
    assert_eq!(one(View::Kit64, 1), plain(Glyph::Char(b'1'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0), plain(Glyph::Char(b'0'), Tone::Dim));
    assert_eq!(one(View::Kit64, 0x0a), plain(Glyph::Char(b'a'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0x10), plain(Glyph::Char(b'g'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0x24), plain(Glyph::Char(b'A'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0x3e), plain(Glyph::Char(b'@'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0x3f), plain(Glyph::Char(b'!'), Tone::Plain));
    assert_eq!(one(View::Kit64, 0x40), plain(Glyph::Char(b'0'), Tone::Gold), "only 00 itself is dim");
    assert_eq!(one(View::Kit64, 0x80), plain(Glyph::Char(b'0'), Tone::Blue));
    assert_eq!(one(View::Kit64, 0xff), plain(Glyph::Char(b'!'), Tone::Purple));
}

#[test]
fn ascii_shows_every_byte() {
    assert_eq!(one(View::Ascii, b'A'), plain(Glyph::Char(b'A'), Tone::Plain));
    assert_eq!(one(View::Ascii, 0), plain(Glyph::Blank, Tone::Plain));
    assert_eq!(one(View::Ascii, 0xff), plain(Glyph::Solid, Tone::Plain));
    assert_eq!(one(View::Ascii, b' '), plain(Glyph::Space, Tone::Plain));
    assert_eq!(one(View::Ascii, 0xc1), Cell { glyph: Glyph::Char(b'A'), tone: Tone::Plain, inverted: true });
    assert_eq!(one(View::Ascii, 0xa0), Cell { glyph: Glyph::Space, tone: Tone::Plain, inverted: true });
    assert_eq!(one(View::Ascii, 0x01), plain(Glyph::Char(b'A'), Tone::Control), "ctrl-A");
    assert_eq!(one(View::Ascii, 0x0a), plain(Glyph::Char(b'J'), Tone::Control), "a line feed is ^J");
    assert_eq!(one(View::Ascii, 0x1b), plain(Glyph::Char(b'['), Tone::Control), "escape is ^[");
    assert_eq!(one(View::Ascii, 0x7f), plain(Glyph::Char(b'?'), Tone::Control), "delete is ^?");
    assert_eq!(one(View::Ascii, 0x80), Cell { glyph: Glyph::Char(b'@'), tone: Tone::Control, inverted: true }, "not a box, as ff is");
    assert_eq!(one(View::Ascii, 0x8a), Cell { glyph: Glyph::Char(b'J'), tone: Tone::Control, inverted: true });
}

#[test]
fn what_cannot_be_read_is_a_faint_dot_as_wide_as_the_view() {
    for view in View::ALL {
        let (cells, width) = cells(view, None);
        assert_eq!(width, view.width());
        assert!(cells[..width].iter().all(|cell| *cell == plain(Glyph::Missing, Tone::Nothing)));
    }
}
