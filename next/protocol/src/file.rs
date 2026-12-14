//! TaigaFS's files: the third group of long opcodes. A file's contents go into the upload
//! memory first, as images do, so these only say what to do with them.

/// The longest name TaigaFS has room for.
pub const FILE_NAME_BYTES: usize = 24;

const KIND_SAVE_NEW: u8 = 1;
/// The same, replacing any file of that name.
const KIND_REPLACE: u8 = 2;
/// The size and the CRC-32, which the name follows.
const NUMBERS_BYTES: usize = 8;

/// A file's name: 1 to 24 characters of printable ASCII.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileName {
    bytes: [u8; FILE_NAME_BYTES],
    length: usize,
}

impl FileName {
    pub fn new(name: &[u8]) -> Option<Self> {
        let allowed = (1..=FILE_NAME_BYTES).contains(&name.len()) && name.iter().all(u8::is_ascii_graphic);
        allowed.then(|| {
            let mut bytes = [0; FILE_NAME_BYTES];
            bytes[..name.len()].copy_from_slice(name);
            Self { bytes, length: name.len() }
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// What's in the upload memory, to be saved as a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewFile {
    pub name: FileName,
    pub size: u32,
    pub crc32: u32,
    /// Whether to replace a file of that name, if there's one; otherwise it's left alone.
    pub replace: bool,
}

impl NewFile {
    /// Writes the kind, then its arguments, returning their length.
    pub(crate) fn to_bytes(self, output: &mut [u8]) -> usize {
        output[0] = if self.replace { KIND_REPLACE } else { KIND_SAVE_NEW };
        output[1..5].copy_from_slice(&self.size.to_le_bytes());
        output[5..=NUMBERS_BYTES].copy_from_slice(&self.crc32.to_le_bytes());
        let end = 1 + NUMBERS_BYTES + self.name.length;
        output[1 + NUMBERS_BYTES..end].copy_from_slice(self.name.as_bytes());
        end
    }

    pub(crate) fn from_bytes(kind: u8, arguments: &[u8]) -> Option<Self> {
        let (&[s0, s1, s2, s3, c0, c1, c2, c3], name) = arguments.split_first_chunk::<NUMBERS_BYTES>()?;
        let name = FileName::new(name)?;
        let replace = match kind {
            KIND_SAVE_NEW => false,
            KIND_REPLACE => true,
            _ => return None,
        };
        Some(Self { name, size: u32::from_le_bytes([s0, s1, s2, s3]), crc32: u32::from_le_bytes([c0, c1, c2, c3]), replace })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_packet, Message, MAX_MESSAGE_BYTES, MAX_PACKET_BYTES};

    fn new(name: &[u8]) -> Message {
        Message::SaveFile(NewFile { name: FileName::new(name).unwrap(), size: 0x0102_0304, crc32: 0xA1B2_C3D4, replace: false })
    }

    #[test]
    fn replacing_comes_back_out_as_replacing() {
        for replace in [false, true] {
            let message = Message::SaveFile(NewFile { name: FileName::new(b"words").unwrap(), size: 1, crc32: 2, replace });
            let mut packet = [0; MAX_PACKET_BYTES];
            let end = message.encode(&mut packet);
            assert_eq!(decode_packet(&packet[1..end - 1]), Some(message));
        }
    }

    #[test]
    fn names_of_every_length_come_back_out() {
        for length in 1..=FILE_NAME_BYTES {
            let message = new(&b"abcdefghijklmnopqrst.prg"[..length]);
            let mut packet = [0; MAX_PACKET_BYTES];
            let end = message.encode(&mut packet);
            assert_eq!(decode_packet(&packet[1..end - 1]), Some(message));
        }
    }

    #[test]
    fn the_wire_has_this_exact_form() {
        let mut output = [0; MAX_MESSAGE_BYTES];
        let length = new(b"a.b").to_bytes(&mut output);
        assert_eq!(output[..length], [0x82, 3, 1, 4, 3, 2, 1, 0xD4, 0xC3, 0xB2, 0xA1, b'a', b'.', b'b']);
    }

    #[test]
    fn names_there_cant_be_and_other_kinds_are_dropped() {
        for name in [&b""[..], b"a b", b"a\0", b"a\n", b"\xFF", b"twenty-five-characters-ab"] {
            assert_eq!(FileName::new(name), None, "{name:?}");
        }
        assert_eq!(NewFile::from_bytes(KIND_SAVE_NEW, &[0; NUMBERS_BYTES]), None);
        assert_eq!(NewFile::from_bytes(KIND_SAVE_NEW, &[0; 3]), None);
        assert_eq!(NewFile::from_bytes(3, b"12345678a"), None);
    }
}
