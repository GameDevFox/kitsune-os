//! Just enough WebSocket, RFC 6455, for the control page: accepting a connection's upgrade,
//! framing what the server sends, and reading what a browser sends, which is always masked.
//! Every frame is whole: nothing here sends or expects one split into continuations.

use core::fmt::Write;
use core::ops::Range;

use base64::Engine;

/// What RFC 6455 has a server add to the browser's key before hashing it.
const GUID: &[u8] = b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/// A SHA-1 digest's 20 bytes, in Base64.
pub const ACCEPT_BYTES: usize = 28;
/// The longest header a frame from the server can have: 2 bytes, then an 8-byte length.
pub const MAX_HEADER_BYTES: usize = 10;

pub const TEXT: u8 = 0x1;
pub const BINARY: u8 = 0x2;
pub const CLOSE: u8 = 0x8;
pub const PING: u8 = 0x9;
pub const PONG: u8 = 0xA;

const FINAL: u8 = 0x80;
const RESERVED: u8 = 0x70;
const OPCODE: u8 = 0x0F;
const MASKED: u8 = 0x80;
const LENGTH: u8 = 0x7F;
/// Lengths up to this fit the first length byte; 126 means two more follow, and 127 eight.
const SHORT_LENGTH: usize = 125;
const TWO_BYTE_LENGTH: u8 = 126;
const EIGHT_BYTE_LENGTH: u8 = 127;
const MASK_BYTES: usize = 4;

/// `Sec-WebSocket-Accept` for a browser's `Sec-WebSocket-Key`, trimmed, as `http::header`
/// gives it.
pub fn accept_key(key: &str) -> [u8; ACCEPT_BYTES] {
    let mut hash = sha1_smol::Sha1::new();
    hash.update(key.as_bytes());
    hash.update(GUID);
    let mut accept = [0; ACCEPT_BYTES];
    base64::engine::general_purpose::STANDARD.encode_slice(hash.digest().bytes(), &mut accept).expect("20 bytes take 28 in Base64");
    accept
}

/// Writes into a slice, failing once it's full.
struct Into<'a> {
    buffer: &'a mut [u8],
    length: usize,
}

impl Write for Into<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        self.buffer.get_mut(self.length..end).ok_or(core::fmt::Error)?.copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

/// Writes the response that accepts an upgrade with `key` into `out`, and returns its length,
/// or `None` if it doesn't fit.
pub fn upgrade_response(key: &str, out: &mut [u8]) -> Option<usize> {
    let accept = accept_key(key);
    let accept = core::str::from_utf8(&accept).expect("Base64 is ASCII");
    let mut into = Into { buffer: out, length: 0 };
    write!(into, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").ok()?;
    Some(into.length)
}

/// Writes the header of a whole, unmasked frame from the server, of `length` bytes, into `out`,
/// and returns how much of it was used.
pub fn frame_header(opcode: u8, length: usize, out: &mut [u8; MAX_HEADER_BYTES]) -> usize {
    out[0] = FINAL | opcode;
    if length <= SHORT_LENGTH {
        out[1] = length as u8;
        2
    } else if let Ok(length) = u16::try_from(length) {
        out[1] = TWO_BYTE_LENGTH;
        out[2..4].copy_from_slice(&length.to_be_bytes());
        4
    } else {
        out[1] = EIGHT_BYTE_LENGTH;
        out[2..10].copy_from_slice(&(length as u64).to_be_bytes());
        10
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Received {
    /// Not all of a frame has arrived yet.
    Incomplete,
    /// A whole frame, its payload now unmasked in place: the frame took `consumed` bytes.
    Frame { opcode: u8, payload: Range<usize>, consumed: usize },
    /// Longer than `limit`, so it can never be taken in whole.
    TooLong,
    /// Not a frame a browser would send: unmasked, split into pieces, or with reserved bits.
    Bad,
}

/// Reads the frame at the start of `bytes`, everything received and not yet consumed, from
/// a browser. A frame of more than `limit` bytes in all is refused.
pub fn receive(bytes: &mut [u8], limit: usize) -> Received {
    let (Some(&first), Some(&second)) = (bytes.first(), bytes.get(1)) else { return Received::Incomplete };
    if first & FINAL == 0 || first & RESERVED != 0 || second & MASKED == 0 {
        return Received::Bad;
    }
    let (length, mut at) = match second & LENGTH {
        TWO_BYTE_LENGTH => match bytes.get(2..4) {
            Some(length) => (u64::from(u16::from_be_bytes([length[0], length[1]])), 4),
            None => return Received::Incomplete,
        },
        EIGHT_BYTE_LENGTH => match bytes.get(2..10) {
            Some(length) => (u64::from_be_bytes(length.try_into().expect("8 bytes")), 10),
            None => return Received::Incomplete,
        },
        short => (u64::from(short), 2),
    };
    let total = at as u64 + MASK_BYTES as u64 + length;
    if total > limit as u64 {
        return Received::TooLong;
    }
    let (total, length) = (total as usize, length as usize);
    if bytes.len() < total {
        return Received::Incomplete;
    }
    let mask: [u8; MASK_BYTES] = bytes[at..at + MASK_BYTES].try_into().expect("4 bytes");
    at += MASK_BYTES;
    for (index, byte) in bytes[at..at + length].iter_mut().enumerate() {
        *byte ^= mask[index % MASK_BYTES];
    }
    Received::Frame { opcode: first & OPCODE, payload: at..at + length, consumed: total }
}
