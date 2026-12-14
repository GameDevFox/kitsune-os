//! A program saved as a file: `MAGIC`, a version, how many instructions, then their words,
//! all little-endian. Later versions will add what's only for people, names, notes and
//! links, after the words.

use crate::{Editor, MAX_ROWS};

pub const MAGIC: [u8; 8] = *b"KITSPRG\0";
const VERSION: u32 = 1;
const VERSION_AT: usize = 8;
const ROWS_AT: usize = 12;
const WORDS_AT: usize = 16;
const WORD: usize = 4;
pub const MAX_FILE_BYTES: usize = WORDS_AT + MAX_ROWS * WORD;

impl Editor {
    /// Writes the program into the start of `out`, returning how long it is.
    pub fn save(&self, out: &mut [u8; MAX_FILE_BYTES]) -> usize {
        out[..MAGIC.len()].copy_from_slice(&MAGIC);
        out[VERSION_AT..VERSION_AT + WORD].copy_from_slice(&VERSION.to_le_bytes());
        out[ROWS_AT..ROWS_AT + WORD].copy_from_slice(&(self.rows as u32).to_le_bytes());
        for (word, bytes) in self.words().iter().zip(out[WORDS_AT..].chunks_exact_mut(WORD)) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        WORDS_AT + self.rows * WORD
    }

    /// A program read from what `save` wrote, or `None` if it isn't one this understands.
    pub fn load(bytes: &[u8]) -> Option<Self> {
        let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + WORD)?.try_into().ok()?));
        if bytes.get(..MAGIC.len())? != MAGIC || word(VERSION_AT)? != VERSION {
            return None;
        }
        let rows = word(ROWS_AT)? as usize;
        if rows > MAX_ROWS || bytes.len() != WORDS_AT + rows * WORD {
            return None;
        }
        let mut words = [0; MAX_ROWS];
        for (index, slot) in words[..rows].iter_mut().enumerate() {
            *slot = word(WORDS_AT + index * WORD)?;
        }
        Some(Self::with_words(words, rows))
    }
}
