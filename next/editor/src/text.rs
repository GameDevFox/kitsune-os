//! Short text with no allocator: what's typed, and an instruction written out.

use core::fmt::{self, Write};

/// Up to `N` bytes, filled from the start. What doesn't fit is dropped.
#[derive(Clone, Copy)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    length: usize,
}

impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Text<N> {
    pub const fn new() -> Self {
        Self { bytes: [0; N], length: 0 }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn clear(&mut self) {
        self.length = 0;
    }

    pub fn push(&mut self, byte: u8) {
        if self.length < N {
            self.bytes[self.length] = byte;
            self.length += 1;
        }
    }

    pub fn pop(&mut self) {
        self.length = self.length.saturating_sub(1);
    }
}

impl<const N: usize> Write for Text<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for &byte in text.as_bytes() {
            self.push(byte);
        }
        Ok(())
    }
}

/// Writes `word` as assembly text as people read it, an alias where it has one, or as
/// `.word` and its hex if it isn't a form the `aarch64` crate knows.
pub fn write_word(word: u32, out: &mut impl Write) -> fmt::Result {
    match aarch64::decode(word) {
        Some((form, values)) => aarch64::write_preferred(form, &values[..form.operands.len()], out),
        None => write!(out, ".word {word:#010x}"),
    }
}
