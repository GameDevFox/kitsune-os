//! Keys typed in a terminal and sent as bytes, over serial or the network: most are a byte
//! each, as `Key::from_byte` reads them, but arrows and the keys around them arrive as
//! escape sequences, as xterm and the VT100 before it send them: Escape, then `[` or `O`,
//! then a letter, or digits and `~`. A lone Escape is the Escape key, which can only be
//! told apart by nothing following it soon, so `flush` hands it on once the caller has
//! waited long enough.

use crate::keyboard::Key;

const ESCAPE: u8 = 0x1B;
/// Control Sequence Introducer and Single Shift 3: `ESC [` and `ESC O`.
const CSI: u8 = b'[';
const SS3: u8 = b'O';
/// Ends a sequence with a number, such as `ESC [ 3 ~` for Delete.
const TILDE: u8 = b'~';
/// More digits than any key's number has means it isn't one.
const MOST_DIGITS: u8 = 2;
/// A sequence's parameters, such as digits and `;`, as ECMA-48 section 5.4 lays them out.
/// Any other byte ends it: a final byte, `@` to `~`, or something that cuts it short, which
/// is no key either.
const PARAMETERS: core::ops::RangeInclusive<u8> = 0x30..=0x3F;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    /// An Escape, which may start a sequence.
    Escape,
    /// Inside a sequence, with the number so far, or `None` once its parameters are more
    /// than one short number, which no key here has.
    Sequence { number: Option<u8>, digits: u8 },
}

/// Reads keys from bytes as a terminal sends them.
#[derive(Clone, Copy, Debug)]
pub struct Terminal {
    state: State,
}

/// Up to two keys from one byte: an Escape that turned out not to start a sequence, then
/// the byte's own key.
pub type Keys = [Option<Key>; 2];

fn letter(byte: u8) -> Option<Key> {
    Some(match byte {
        b'A' => Key::Up,
        b'B' => Key::Down,
        b'C' => Key::Right,
        b'D' => Key::Left,
        b'H' => Key::Home,
        b'F' => Key::End,
        // `ESC O Q` and `ESC O R`, as xterm sends them.
        b'Q' => Key::F2,
        b'R' => Key::F3,
        _ => return None,
    })
}

/// The key `ESC [ number ~` stands for.
fn numbered(number: u8) -> Option<Key> {
    Some(match number {
        1 | 7 => Key::Home,
        2 => Key::Insert,
        3 => Key::Delete,
        4 | 8 => Key::End,
        5 => Key::PageUp,
        6 => Key::PageDown,
        12 => Key::F2,
        13 => Key::F3,
        15 => Key::F5,
        _ => return None,
    })
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    pub const fn new() -> Self {
        Self { state: State::Idle }
    }

    /// Whether an Escape is waiting to see if a sequence follows.
    pub fn waiting(&self) -> bool {
        self.state != State::Idle
    }

    /// Reads one byte. Bytes inside a sequence give nothing until it ends; one that isn't
    /// a key it knows gives nothing at all.
    pub fn push(&mut self, byte: u8) -> Keys {
        match self.state {
            State::Idle if byte == ESCAPE => {
                self.state = State::Escape;
                [None, None]
            }
            State::Idle => [Key::from_byte(byte), None],
            State::Escape if byte == CSI || byte == SS3 => {
                self.state = State::Sequence { number: Some(0), digits: 0 };
                [None, None]
            }
            // Not a sequence: the Escape was a key of its own, and so is this byte.
            State::Escape => {
                self.state = State::Idle;
                let [own, _] = self.push(byte);
                [Some(Key::Escape), own]
            }
            State::Sequence { number, digits } if PARAMETERS.contains(&byte) => {
                let more = number.filter(|_| byte.is_ascii_digit() && digits < MOST_DIGITS);
                self.state = State::Sequence { number: more.map(|number| number * 10 + (byte - b'0')), digits: digits + 1 };
                [None, None]
            }
            State::Sequence { number, digits } => {
                self.state = State::Idle;
                let key = match (byte, number) {
                    (TILDE, Some(number)) => numbered(number),
                    (_, Some(_)) if digits == 0 => letter(byte),
                    _ => None,
                };
                [key, None]
            }
        }
    }

    /// Gives up waiting for a sequence: an Escape alone is the Escape key, and a sequence
    /// cut short is dropped.
    pub fn flush(&mut self) -> Option<Key> {
        let state = core::mem::replace(&mut self.state, State::Idle);
        (state == State::Escape).then_some(Key::Escape)
    }
}
