//! The firmware's settings, its "NVRAM": a text file of `name=value` lines, which the chip
//! takes condensed, each line ending in a NUL, comments and blank lines gone, at the very
//! top of its RAM, followed by a word giving its length. As Plan 9's `condense` and
//! `fwload`.

const COMMENT: u8 = b'#';
const WORD_BYTES: usize = 4;
const LOW_HALF: u32 = 0xffff;
const HIGH_HALF_SHIFT: u32 = 16;

/// Writes `text` condensed into `out`, padded with NULs to whole words and ending in an
/// empty line, returning how long it is, or `None` if `out` is too short.
pub fn condense(text: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut length = 0;
    let mut line_start = 0;
    let mut in_comment = false;
    let mut push = |byte: u8, length: &mut usize| -> Option<()> {
        *out.get_mut(*length)? = byte;
        *length += 1;
        Some(())
    };
    for &byte in text {
        match byte {
            COMMENT => in_comment = true,
            b'\0' | b'\n' => {
                in_comment = false;
                if length != line_start {
                    push(0, &mut length)?;
                    line_start = length;
                }
            }
            b'\r' => {}
            _ if !in_comment => push(byte, &mut length)?,
            _ => {}
        }
    }
    // A last line with no newline still ends, even in a comment, where Plan 9's doesn't.
    if length != line_start {
        push(0, &mut length)?;
    }
    push(0, &mut length)?;
    while length % WORD_BYTES != 0 {
        push(0, &mut length)?;
    }
    Some(length)
}

/// The word after the settings: their length in words, and its complement above it, so
/// the firmware can tell it from anything else.
pub fn length_word(bytes: usize) -> u32 {
    let words = (bytes / WORD_BYTES) as u32;
    words & LOW_HALF | !words << HIGH_HALF_SHIFT
}
