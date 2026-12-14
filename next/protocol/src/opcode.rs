//! Every message starts with an opcode, saying what it is, and the opcode decides what
//! arguments follow. An opcode's first byte below 128 is the whole opcode. One with its top
//! bit set gives, in its low 7 bits, how many bytes the opcode takes after it, which
//! leaves room for far more opcodes, in groups, without changing the format. Lengths 0
//! and 1 are reserved: 1 would only spell an opcode that already has a short form, and
//! every opcode must have exactly one spelling. UTF-8's overlong encodings show why.

/// A first byte from here up starts a long opcode.
const LONG: u8 = 0x80;
const LENGTH_MASK: u8 = 0x7F;
/// The shortest long opcode allowed. Shorter lengths are reserved.
const MIN_LONG_BYTES: usize = 2;

/// The first byte of an opcode in a group: long, with two bytes to it, the group, which is
/// the part of the kernel it's for, then which message of that group's it is.
pub(crate) const GROUPED: u8 = LONG | 2;
/// Virtual input, in `input.rs`.
pub(crate) const GROUP_INPUT: u8 = 1;
/// Going to a scene, in `scene.rs`.
pub(crate) const GROUP_SCENE: u8 = 2;
/// TaigaFS's files, in `file.rs`.
pub(crate) const GROUP_FILE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opcode<'a> {
    Short(u8),
    /// The bytes after the length, which name the opcode between them.
    Long(&'a [u8]),
}

/// Splits a message into its opcode and its arguments, or returns `None` if it doesn't
/// start with a whole, allowed opcode.
pub fn split(message: &[u8]) -> Option<(Opcode<'_>, &[u8])> {
    let (&first, rest) = message.split_first()?;
    if first < LONG {
        return Some((Opcode::Short(first), rest));
    }
    let length = usize::from(first & LENGTH_MASK);
    if length < MIN_LONG_BYTES {
        return None;
    }
    let (opcode, arguments) = rest.split_at_checked(length)?;
    Some((Opcode::Long(opcode), arguments))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_below_128_is_the_whole_opcode() {
        assert_eq!(split(&[0x0C, 2]), Some((Opcode::Short(0x0C), &[2][..])));
        assert_eq!(split(&[0x7F]), Some((Opcode::Short(0x7F), &[][..])));
    }

    #[test]
    fn a_top_bit_gives_the_length_of_a_long_opcode() {
        assert_eq!(split(&[0x82, 1, 2, 9]), Some((Opcode::Long(&[1, 2]), &[9][..])));
        let mut longest = vec![0xFF];
        longest.extend([7; 127]);
        assert_eq!(split(&longest), Some((Opcode::Long(&[7; 127]), &[][..])));
    }

    #[test]
    fn lengths_0_and_1_are_reserved() {
        assert_eq!(split(&[0x80, 1, 2]), None);
        assert_eq!(split(&[0x81, 5]), None, "a second spelling of opcode 5");
    }

    #[test]
    fn a_long_opcode_cut_short_or_nothing_at_all_is_refused() {
        assert_eq!(split(&[0x83, 1, 2]), None);
        assert_eq!(split(&[]), None);
    }
}
