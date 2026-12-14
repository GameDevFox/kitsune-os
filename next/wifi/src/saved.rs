//! The network remembered on the card, as text: its name as it is, and its passphrase
//! XORed with a fixed key and written in hex, the user's choice. That only keeps it from
//! being read and remembered at a glance: anyone who wants it can undo it.
//!
//! ```text
//! network=Den
//! passphrase=1b0e1a07040b1c
//! ```

pub const FILE: &[u8] = b"wifi-network";
pub const MOST_SSID_BYTES: usize = 32;
pub const MOST_PASSPHRASE_BYTES: usize = 64;
const NETWORK: &[u8] = b"network=";
const PASSPHRASE: &[u8] = b"passphrase=";
/// Both lines at their longest, the passphrase two hex digits a byte.
pub const MOST_FILE_BYTES: usize = NETWORK.len() + MOST_SSID_BYTES + 1 + PASSPHRASE.len() + 2 * MOST_PASSPHRASE_BYTES + 1;
/// The key the passphrase is XORed with, over and over.
const KEY: &[u8] = b"kitsune-os wifi";
const HEX: &[u8; 16] = b"0123456789abcdef";
const NIBBLE_BITS: u32 = 4;
const NIBBLE_MASK: u8 = 0xf;
const DECIMAL_DIGITS: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saved {
    ssid: [u8; MOST_SSID_BYTES],
    ssid_length: usize,
    passphrase: [u8; MOST_PASSPHRASE_BYTES],
    passphrase_length: usize,
}

/// XORs `bytes` with the key, which undoes itself.
fn obscure(bytes: &mut [u8]) {
    for (byte, key) in bytes.iter_mut().zip(KEY.iter().cycle()) {
        *byte ^= key;
    }
}

fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + DECIMAL_DIGITS),
        _ => None,
    }
}

impl Saved {
    /// A network to remember: `None` if its name is empty, longer than 32 bytes, or has a
    /// line break in it, or its passphrase is longer than 64.
    pub fn new(ssid: &[u8], passphrase: &[u8]) -> Option<Self> {
        if ssid.is_empty() || ssid.len() > MOST_SSID_BYTES || ssid.contains(&b'\n') || passphrase.len() > MOST_PASSPHRASE_BYTES {
            return None;
        }
        let mut saved = Self { ssid: [0; MOST_SSID_BYTES], ssid_length: ssid.len(), passphrase: [0; MOST_PASSPHRASE_BYTES], passphrase_length: passphrase.len() };
        saved.ssid[..ssid.len()].copy_from_slice(ssid);
        saved.passphrase[..passphrase.len()].copy_from_slice(passphrase);
        Some(saved)
    }

    pub fn ssid(&self) -> &[u8] {
        &self.ssid[..self.ssid_length]
    }

    pub fn passphrase(&self) -> &[u8] {
        &self.passphrase[..self.passphrase_length]
    }

    /// The file's text, written into `out`, returning its length.
    pub fn write(&self, out: &mut [u8; MOST_FILE_BYTES]) -> usize {
        let mut length = 0;
        let mut put = |bytes: &[u8]| {
            out[length..length + bytes.len()].copy_from_slice(bytes);
            length += bytes.len();
        };
        put(NETWORK);
        put(self.ssid());
        put(b"\n");
        put(PASSPHRASE);
        let mut hidden = self.passphrase;
        obscure(&mut hidden[..self.passphrase_length]);
        for byte in &hidden[..self.passphrase_length] {
            put(&[HEX[usize::from(byte >> NIBBLE_BITS)], HEX[usize::from(byte & NIBBLE_MASK)]]);
        }
        put(b"\n");
        length
    }

    /// The network in a file's `text`, or `None` if it isn't one.
    pub fn read(text: &[u8]) -> Option<Self> {
        let mut lines = text.split(|&byte| byte == b'\n');
        let ssid = lines.next()?.strip_prefix(NETWORK)?;
        let hex = lines.next()?.strip_prefix(PASSPHRASE)?;
        if hex.len() % 2 != 0 || hex.len() / 2 > MOST_PASSPHRASE_BYTES {
            return None;
        }
        let mut passphrase = [0; MOST_PASSPHRASE_BYTES];
        for (byte, pair) in passphrase.iter_mut().zip(hex.chunks(2)) {
            *byte = digit(pair[0])? << NIBBLE_BITS | digit(pair[1])?;
        }
        obscure(&mut passphrase[..hex.len() / 2]);
        Self::new(ssid, &passphrase[..hex.len() / 2])
    }
}
