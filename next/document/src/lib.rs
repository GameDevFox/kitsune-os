//! A document of the word editor, as "The word editor" in `docs/vision.md` describes: a
//! list of words, each its letters and a case, with the spaces between them added when it's
//! written. On the card it's plain text, the words with their case, one space between.
//! Loading splits on spaces, and keeps as written any word whose case isn't one of the
//! three, such as "iPhone", or that isn't ASCII, so a file edited elsewhere loses nothing
//! but runs of spaces. A line break is kept as a piece of its own, until paragraphs come.
//! Nothing here draws or touches a file, so it's tested on the host.
#![cfg_attr(not(test), no_std)]

pub mod case;
mod layout;
pub mod moving;

pub use layout::{lay_out, starts, Cell};

/// The longest file a document is loaded from or written to, and the most it holds.
pub const MAX_BYTES: usize = 32 * 1024;
/// The most pieces, words and line breaks, a document holds: one for every two bytes of
/// the largest, as a word and a space.
pub const MAX_PIECES: usize = MAX_BYTES / 2;

const SPACE: u8 = b' ';
const NEWLINE: u8 = b'\n';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Lower,
    /// Its first letter upper case, as at the start of a sentence or a name.
    Capitalized,
    Upper,
}

/// A piece of a document, as it's shown and written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Its letters, in lower case, and the case they're shown in. Anything else in it, such
    /// as punctuation or digits, is kept where it is.
    Word { letters: &'a [u8], case: Case },
    /// A word kept exactly as it was loaded, its case none of the three.
    Kept(&'a [u8]),
    Newline,
}

impl Piece<'_> {
    /// Its bytes as shown and written: a word in its case.
    pub fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        let (bytes, case): (&[u8], _) = match *self {
            Piece::Word { letters, case } => (letters, Some(case)),
            Piece::Kept(bytes) => (bytes, None),
            Piece::Newline => (&[NEWLINE], None),
        };
        let first = bytes.iter().position(u8::is_ascii_alphabetic);
        bytes.iter().enumerate().map(move |(at, &byte)| match case {
            Some(Case::Upper) => byte.to_ascii_uppercase(),
            Some(Case::Capitalized) if Some(at) == first => byte.to_ascii_uppercase(),
            _ => byte,
        })
    }
}

/// What an entry is, as a byte, so any bytes at all are a document, and one can be put
/// in RAM of its own and cleared there.
const LOWER: u8 = 0;
const CAPITALIZED: u8 = 1;
const UPPER: u8 = 2;
const KEPT: u8 = 3;
const NEWLINE_FORM: u8 = 4;

fn form(case: Case) -> u8 {
    match case {
        Case::Lower => LOWER,
        Case::Capitalized => CAPITALIZED,
        Case::Upper => UPPER,
    }
}

/// Where a piece's bytes are in `Document::text`, and what it is.
#[derive(Clone, Copy)]
#[repr(C)]
struct Entry {
    start: u16,
    length: u16,
    form: u8,
}

const _: () = assert!(MAX_BYTES <= u16::MAX as usize + 1);

/// Any bytes are one, as every field is plain numbers and `count` and `used` are checked
/// where they're read, so the kernel can keep one in RAM of its own, cleared first.
#[repr(C)]
pub struct Document {
    text: [u8; MAX_BYTES],
    used: usize,
    entries: [Entry; MAX_PIECES],
    count: usize,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// A word's case, if it's one of the three: its letters all lower case; the first upper
/// and the rest lower; or two or more, all upper. One with no letters, as "42", is lower.
fn case_of(word: &[u8]) -> Option<Case> {
    if !word.is_ascii() {
        return None;
    }
    let mut letters = word.iter().filter(|byte| byte.is_ascii_alphabetic());
    let first_upper = letters.next().is_some_and(u8::is_ascii_uppercase);
    let (mut upper, mut lower) = (0, 0);
    for letter in letters {
        if letter.is_ascii_uppercase() { upper += 1 } else { lower += 1 }
    }
    match (first_upper, upper, lower) {
        (false, 0, _) => Some(Case::Lower),
        (true, 0, _) => Some(Case::Capitalized),
        (true, _, 0) => Some(Case::Upper),
        _ => None,
    }
}

impl Document {
    pub const fn new() -> Self {
        Self { text: [0; MAX_BYTES], used: 0, entries: [Entry { start: 0, length: 0, form: LOWER }; MAX_PIECES], count: 0 }
    }

    /// Empties it.
    pub fn clear(&mut self) {
        self.used = 0;
        self.count = 0;
    }

    /// A document of `file`'s words, or `None` if it's more than one holds.
    pub fn load(file: &[u8]) -> Option<Self> {
        let mut document = Self::new();
        document.read(file).then_some(document)
    }

    /// Makes it `file`'s words, in place of what it held, returning whether they fit; if
    /// not, it's left empty.
    pub fn read(&mut self, file: &[u8]) -> bool {
        self.clear();
        let fits = file.len() <= MAX_BYTES && self.read_words(file).is_some();
        if !fits {
            self.clear();
        }
        fits
    }

    fn read_words(&mut self, file: &[u8]) -> Option<()> {
        for (index, line) in file.split(|&byte| byte == NEWLINE).enumerate() {
            if index > 0 {
                self.push(NEWLINE_FORM, &[])?;
            }
            for word in line.split(|byte| byte.is_ascii_whitespace()).filter(|word| !word.is_empty()) {
                self.push(case_of(word).map_or(KEPT, form), word)?;
            }
        }
        Some(())
    }

    fn push(&mut self, form: u8, bytes: &[u8]) -> Option<()> {
        if self.count >= MAX_PIECES {
            return None;
        }
        let room = self.text.get_mut(self.used..self.used + bytes.len())?;
        room.copy_from_slice(bytes);
        if form <= UPPER {
            room.make_ascii_lowercase();
        }
        self.entries[self.count] = Entry { start: self.used as u16, length: bytes.len() as u16, form };
        self.used += bytes.len();
        self.count += 1;
        Some(())
    }

    pub fn len(&self) -> usize {
        self.count.min(MAX_PIECES)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn piece(&self, index: usize) -> Option<Piece<'_>> {
        let entry = self.entries[..self.len()].get(index)?;
        let bytes = self.text.get(usize::from(entry.start)..usize::from(entry.start) + usize::from(entry.length))?;
        Some(match entry.form {
            LOWER => Piece::Word { letters: bytes, case: Case::Lower },
            CAPITALIZED => Piece::Word { letters: bytes, case: Case::Capitalized },
            UPPER => Piece::Word { letters: bytes, case: Case::Upper },
            KEPT => Piece::Kept(bytes),
            _ => Piece::Newline,
        })
    }

    /// Whether the piece at `index` is a word, kept or not, rather than a line break.
    pub fn is_word(&self, index: usize) -> bool {
        self.piece(index).is_some_and(|piece| piece != Piece::Newline)
    }

    /// Puts the word `letters` in `case` at `index`, moving what was there on, returning
    /// whether it fit. Its letters are kept in lower case.
    /// It won't make the document longer, written, than one can be loaded from.
    pub fn insert(&mut self, index: usize, letters: &[u8], case: Case) -> bool {
        if index > self.len() || self.len() >= MAX_PIECES || self.written_length() + 1 + letters.len() > MAX_BYTES {
            return false;
        }
        if self.used + letters.len() > MAX_BYTES {
            self.compact();
        }
        let count = self.len();
        if self.push(form(case), letters).is_none() {
            return false;
        }
        // `push` put it last: move it into place.
        let entry = self.entries[count];
        self.entries.copy_within(index..count, index + 1);
        self.entries[index] = entry;
        true
    }

    /// Shows the word at `index` in `case`, returning whether there's a word there. One kept
    /// as it was loaded goes to lower case first.
    pub fn set_case(&mut self, index: usize, case: Case) -> bool {
        if !self.is_word(index) {
            return false;
        }
        let entry = &mut self.entries[index];
        let (start, length) = (usize::from(entry.start), usize::from(entry.length));
        self.text[start..start + length].make_ascii_lowercase();
        entry.form = form(case);
        true
    }

    /// Takes out the piece at `index`. Its text stays until there's need of the room.
    pub fn remove(&mut self, index: usize) {
        let count = self.len();
        if index < count {
            self.entries.copy_within(index + 1..count, index);
            self.count = count - 1;
        }
    }

    /// Packs every piece's text together, in order, dropping what removed pieces left
    /// behind. Through a copy, as inserting leaves the text out of the pieces' order.
    fn compact(&mut self) {
        let mut packed = [0; MAX_BYTES];
        let mut used = 0;
        for index in 0..self.len() {
            let entry = &mut self.entries[index];
            let (start, length) = (usize::from(entry.start), usize::from(entry.length));
            packed[used..used + length].copy_from_slice(&self.text[start..start + length]);
            entry.start = used as u16;
            used += length;
        }
        self.text[..used].copy_from_slice(&packed[..used]);
        self.used = used;
    }

    pub fn pieces(&self) -> impl Iterator<Item = Piece<'_>> {
        (0..self.len()).filter_map(|index| self.piece(index))
    }

    /// How long it is written: each word, a space between two, and each line break.
    pub fn written_length(&self) -> usize {
        let mut length = 0;
        let mut after_word = false;
        for index in 0..self.len() {
            let entry = &self.entries[index];
            let word = entry.form != NEWLINE_FORM;
            length += if word { usize::from(entry.length) + usize::from(after_word) } else { 1 };
            after_word = word;
        }
        length
    }

    /// Writes it as plain text into `out`, returning how long it is, or `None` if it doesn't
    /// fit: one space between words, and none either side of a line break.
    pub fn write(&self, out: &mut [u8]) -> Option<usize> {
        let mut length = 0;
        let mut after_word = false;
        for piece in self.pieces() {
            let word = piece != Piece::Newline;
            if word && after_word {
                *out.get_mut(length)? = SPACE;
                length += 1;
            }
            for byte in piece.bytes() {
                *out.get_mut(length)? = byte;
                length += 1;
            }
            after_word = word;
        }
        Some(length)
    }
}
