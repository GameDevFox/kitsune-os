//! Pictures in a line of text, as a game shows the button to press: `{B} back` draws B's
//! picture, then " back". A code names a picture in braces; `{{` and `}}` are a brace
//! itself; and anything else in braces, a code with no picture, is drawn as it's written,
//! so a mistake shows rather than vanishing. The user's choice on 2026-12-11, over Unicode
//! emoji, which would need UTF-8 and a colour font for the same few symbols.

/// How many character cells a picture takes in a line, as a small picture is 28 pixels wide
/// and a cell 16.
pub const PICTURE_COLUMNS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    A,
    B,
    X,
    Y,
    Up,
    Down,
    Left,
    Right,
    /// The D-pad, for moving in any direction.
    Pad,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    LeftStick,
    RightStick,
    Menu,
    View,
}

/// Each picture's code, as written between the braces.
pub const CODES: [(&[u8], Picture); 17] = [
    (b"A", Picture::A),
    (b"B", Picture::B),
    (b"X", Picture::X),
    (b"Y", Picture::Y),
    (b"Up", Picture::Up),
    (b"Down", Picture::Down),
    (b"Left", Picture::Left),
    (b"Right", Picture::Right),
    (b"Pad", Picture::Pad),
    (b"LB", Picture::LeftBumper),
    (b"RB", Picture::RightBumper),
    (b"LT", Picture::LeftTrigger),
    (b"RT", Picture::RightTrigger),
    (b"LS", Picture::LeftStick),
    (b"RS", Picture::RightStick),
    (b"Menu", Picture::Menu),
    (b"View", Picture::View),
];

/// A run of text, or a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(&'a [u8]),
    Picture(Picture),
}

pub struct Pieces<'a> {
    rest: &'a [u8],
}

/// `text` as runs of text and pictures, in order.
pub fn pieces(text: &[u8]) -> Pieces<'_> {
    Pieces { rest: text }
}

fn picture(code: &[u8]) -> Option<Picture> {
    CODES.iter().find(|(name, _)| *name == code).map(|&(_, picture)| picture)
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        let rest = self.rest;
        let (&first, after) = rest.split_first()?;
        // A doubled brace is one brace.
        if (first == b'{' || first == b'}') && after.first() == Some(&first) {
            self.rest = &after[1..];
            return Some(Piece::Text(&rest[..1]));
        }
        if first == b'{' {
            if let Some(end) = after.iter().position(|&byte| byte == b'}') {
                if let Some(found) = picture(&after[..end]) {
                    self.rest = &after[end + 1..];
                    return Some(Piece::Picture(found));
                }
            }
        }
        // Text up to the next brace, the brace that ended no code included.
        let length = 1 + after.iter().position(|&byte| byte == b'{' || byte == b'}').unwrap_or(after.len());
        self.rest = &rest[length..];
        Some(Piece::Text(&rest[..length]))
    }
}

/// How many character cells `text` takes, its pictures included.
pub fn columns(text: &[u8]) -> usize {
    pieces(text).map(|piece| match piece {
        Piece::Text(text) => text.len(),
        Piece::Picture(_) => PICTURE_COLUMNS,
    }).sum()
}

/// The codes in `text` that name no picture, such as a misspelt one, which would be drawn
/// as written.
pub fn unknown_codes(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = text;
    core::iter::from_fn(move || loop {
        let start = rest.iter().position(|&byte| byte == b'{')?;
        if rest.get(start + 1) == Some(&b'{') {
            rest = &rest[start + 2..];
            continue;
        }
        let after = &rest[start + 1..];
        let end = after.iter().position(|&byte| byte == b'}')?;
        let code = &after[..end];
        rest = &after[end + 1..];
        if picture(code).is_none() {
            return Some(code);
        }
    })
}
