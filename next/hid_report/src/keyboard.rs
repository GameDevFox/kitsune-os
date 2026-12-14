//! A boot keyboard's reports, HID 1.11 appendix B.1: which keys were just pressed, and what
//! they type on a US layout, from the HID Usage Tables' keyboard page.

/// A report: modifiers, a reserved byte, then up to six keys held, by usage.
pub const REPORT_BYTES: usize = 8;
const KEYS_AT: usize = 2;
/// Either Shift, left or right, in the modifier byte.
const SHIFT: u8 = 0x02 | 0x20;
/// What a keyboard reports in every slot when too many keys are held to tell which.
const ROLLOVER_ERROR: u8 = 0x01;
const NO_KEY: u8 = 0x00;

const FIRST_LETTER: u8 = 0x04;
const LAST_LETTER: u8 = 0x1D;
const FIRST_DIGIT: u8 = 0x1E;
const ENTER: u8 = 0x28;
const BACKSPACE: u8 = 0x2A;
const TAB: u8 = 0x2B;
const SPACE: u8 = 0x2C;
const ASCII_BACKSPACE: u8 = 0x08;

/// The digit row, 1 to 0, and what Shift makes of it.
const DIGITS: &[u8; 10] = b"1234567890";
const SHIFTED_DIGITS: &[u8; 10] = b"!@#$%^&*()";
/// Usages 0x2D to 0x38, unshifted and shifted. 0x32 is the non-US `#`, which a US
/// keyboard doesn't have.
const FIRST_SYMBOL: u8 = 0x2D;
const SYMBOLS: &[u8; 12] = b"-=[]\\\0;'`,./";
const SHIFTED_SYMBOLS: &[u8; 12] = b"_+{}|\0:\"~<>?";

/// The keys held in `report` that weren't in `previous`, in the order reported. Nothing,
/// if the keyboard couldn't tell which keys are held.
pub fn pressed<'a>(previous: &'a [u8; REPORT_BYTES], report: &'a [u8; REPORT_BYTES]) -> impl Iterator<Item = u8> + 'a {
    let rolled_over = report[KEYS_AT..].contains(&ROLLOVER_ERROR);
    report[KEYS_AT..]
        .iter()
        .copied()
        .filter(move |&usage| !rolled_over && usage != NO_KEY && !previous[KEYS_AT..].contains(&usage))
}

/// The keys in `previous` that aren't held in `report`: those let go.
pub fn released<'a>(previous: &'a [u8; REPORT_BYTES], report: &'a [u8; REPORT_BYTES]) -> impl Iterator<Item = u8> + 'a {
    pressed(report, previous)
}

/// The ASCII a key types with `modifiers` held, if it types any: letters, digits,
/// punctuation, Space, Tab, Enter as a newline, and Backspace.
pub fn ascii(usage: u8, modifiers: u8) -> Option<u8> {
    let shifted = modifiers & SHIFT != 0;
    let byte = match usage {
        FIRST_LETTER..=LAST_LETTER => {
            let letter = b'a' + (usage - FIRST_LETTER);
            if shifted { letter.to_ascii_uppercase() } else { letter }
        }
        _ if (FIRST_DIGIT..FIRST_DIGIT + DIGITS.len() as u8).contains(&usage) => {
            let row = if shifted { SHIFTED_DIGITS } else { DIGITS };
            row[usize::from(usage - FIRST_DIGIT)]
        }
        ENTER => b'\n',
        BACKSPACE => ASCII_BACKSPACE,
        TAB => b'\t',
        SPACE => b' ',
        _ if (FIRST_SYMBOL..FIRST_SYMBOL + SYMBOLS.len() as u8).contains(&usage) => {
            let row = if shifted { SHIFTED_SYMBOLS } else { SYMBOLS };
            row[usize::from(usage - FIRST_SYMBOL)]
        }
        _ => return None,
    };
    (byte != 0).then_some(byte)
}

/// The modifier byte of a report.
/// A key as a scene sees it: one that types a character, or one that does something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(u8),
    Enter,
    Escape,
    Backspace,
    Tab,
    Delete,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    F5,
    Insert,
    F2,
    F3,
}

// Keys that don't type, by their usage on HID's keyboard page.
const ESCAPE: u8 = 0x29;
const F5: u8 = 0x3E;
const F2: u8 = 0x3B;
const F3: u8 = 0x3C;
const INSERT: u8 = 0x49;
const HOME: u8 = 0x4A;
const PAGE_UP: u8 = 0x4B;
const DELETE: u8 = 0x4C;
const END: u8 = 0x4D;
const PAGE_DOWN: u8 = 0x4E;
const RIGHT: u8 = 0x4F;
const LEFT: u8 = 0x50;
const DOWN: u8 = 0x51;
const UP: u8 = 0x52;
const ASCII_ESCAPE: u8 = 0x1B;
const ASCII_DELETE: u8 = 0x7F;

/// The key a keyboard's `usage` is, with `modifiers` held, or `None` for one this doesn't
/// know, such as most function keys.
pub fn key(usage: u8, modifiers: u8) -> Option<Key> {
    Some(match usage {
        ENTER => Key::Enter,
        ESCAPE => Key::Escape,
        BACKSPACE => Key::Backspace,
        TAB => Key::Tab,
        DELETE => Key::Delete,
        UP => Key::Up,
        DOWN => Key::Down,
        LEFT => Key::Left,
        RIGHT => Key::Right,
        PAGE_UP => Key::PageUp,
        PAGE_DOWN => Key::PageDown,
        HOME => Key::Home,
        END => Key::End,
        F5 => Key::F5,
        INSERT => Key::Insert,
        F2 => Key::F2,
        F3 => Key::F3,
        _ => Key::Char(ascii(usage, modifiers)?),
    })
}

impl Key {
    /// The key a byte typed over serial or the network stands for: a terminal sends Enter
    /// as either line ending, and Backspace as either of two bytes. Other control bytes
    /// stand for nothing.
    pub fn from_byte(byte: u8) -> Option<Key> {
        Some(match byte {
            b'\r' | b'\n' => Key::Enter,
            ASCII_ESCAPE => Key::Escape,
            ASCII_BACKSPACE | ASCII_DELETE => Key::Backspace,
            b'\t' => Key::Tab,
            b' ' => Key::Char(byte),
            _ if byte.is_ascii_graphic() => Key::Char(byte),
            _ => return None,
        })
    }
}

pub fn modifiers(report: &[u8; REPORT_BYTES]) -> u8 {
    report[0]
}
