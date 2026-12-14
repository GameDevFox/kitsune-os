//! The names of the files the Programs list shows, and the word editor's documents: a name,
//! then an ending that says which it is, shown without it, and numbered automatically when
//! new, until they can be renamed. Ordered as people count.

use core::cmp::Ordering;

/// What a file's name ends in to be a program.
pub const ENDING: &[u8] = b".prg";
/// What a file's name ends in to be a word editor's document, plain text.
pub const DOCUMENT_ENDING: &[u8] = b".txt";
/// Before a level's name, in the file of the learner's program for it, which the list
/// leaves out, as it's the level's.
pub const LEVEL_PREFIX: &[u8] = b"level-";
/// TaigaFS's longest name, ending included, which the kernel checks against `taigafs`.
pub const NAME_BYTES: usize = 24;
/// New ones are named this and a number, until they can be renamed.
const AUTOMATIC: &[u8] = b"program-";
const DOCUMENT_AUTOMATIC: &[u8] = b"document-";
const DECIMAL: u32 = 10;
/// Digits in the largest `u32`, the most an automatic name's number takes.
const NUMBER_DIGITS: usize = 10;

/// What a list holds: the assembly editor's programs, or the word editor's documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Program,
    Document,
}

impl Kind {
    pub fn ending(self) -> &'static [u8] {
        match self {
            Kind::Program => ENDING,
            Kind::Document => DOCUMENT_ENDING,
        }
    }

    /// What a new one is named, before its number.
    fn automatic(self) -> &'static [u8] {
        match self {
            Kind::Program => AUTOMATIC,
            Kind::Document => DOCUMENT_AUTOMATIC,
        }
    }

    /// The one `file` holds, if its name says it's one of these: something, then the ending.
    pub fn name(self, file: &[u8]) -> Option<Name> {
        let ending = self.ending();
        if file.len() <= ending.len() || file.len() > NAME_BYTES || !file.ends_with(ending) {
            return None;
        }
        let mut bytes = [0; NAME_BYTES];
        bytes[..file.len()].copy_from_slice(file);
        Some(Name { bytes, length: file.len() as u8, kind: self })
    }
}

/// A program's or document's file name, ending and all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    bytes: [u8; NAME_BYTES],
    length: u8,
    kind: Kind,
}

impl Name {
    /// The program `file` holds, if its name says it's one: something, then `.prg`.
    pub fn from_file(file: &[u8]) -> Option<Self> {
        Kind::Program.name(file)
    }

    /// No name, to fill a list's spare places.
    pub(crate) fn empty(kind: Kind) -> Self {
        Self { bytes: [0; NAME_BYTES], length: 0, kind }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The file of the learner's program for the level `level`, if the name fits.
    pub fn level(level: &str) -> Option<Self> {
        let mut file = [0; NAME_BYTES];
        let length = LEVEL_PREFIX.len() + level.len() + ENDING.len();
        let room = file.get_mut(..length)?;
        let (prefix, rest) = room.split_at_mut(LEVEL_PREFIX.len());
        prefix.copy_from_slice(LEVEL_PREFIX);
        let (name, ending) = rest.split_at_mut(level.len());
        name.copy_from_slice(level.as_bytes());
        ending.copy_from_slice(ENDING);
        Self::from_file(&file[..length])
    }

    /// `program-` and `number`, as a new program is named.
    pub fn automatic(number: u32) -> Self {
        Self::automatic_of(Kind::Program, number)
    }

    fn automatic_of(kind: Kind, number: u32) -> Self {
        Self::numbered_of(kind, kind.automatic(), Some(number)).unwrap_or(Self::empty(kind))
    }

    /// `start` and `.prg`, with a number between, after a `-` unless `start` ends in one,
    /// if that fits.
    pub fn numbered(start: &[u8], number: Option<u32>) -> Option<Self> {
        Self::numbered_of(Kind::Program, start, number)
    }

    fn numbered_of(kind: Kind, start: &[u8], number: Option<u32>) -> Option<Self> {
        let ending = kind.ending();
        let Some(number) = number else {
            let mut bytes = [0; NAME_BYTES];
            let length = start.len() + ending.len();
            bytes.get_mut(..start.len())?.copy_from_slice(start);
            bytes.get_mut(start.len()..length)?.copy_from_slice(ending);
            return kind.name(&bytes[..length]);
        };
        let mut digits = [0; NUMBER_DIGITS];
        let mut first = NUMBER_DIGITS;
        let mut value = number;
        loop {
            first -= 1;
            digits[first] = b'0' + (value % DECIMAL) as u8;
            value /= DECIMAL;
            if value == 0 {
                break;
            }
        }
        let dash: &[u8] = if start.ends_with(b"-") { b"" } else { b"-" };
        let mut bytes = [0; NAME_BYTES * 2];
        let mut length = 0;
        for piece in [start, dash, &digits[first..], ending] {
            bytes.get_mut(length..length + piece.len())?.copy_from_slice(piece);
            length += piece.len();
        }
        kind.name(&bytes[..length])
    }

    /// The file's name, for TaigaFS.
    pub fn file(&self) -> &[u8] {
        &self.bytes[..usize::from(self.length)]
    }

    /// The name without its ending, for showing.
    pub fn shown(&self) -> &[u8] {
        &self.file()[..self.file().len() - self.kind.ending().len()]
    }

    /// The number of an automatic name, `program-` and digits.
    fn number(&self) -> Option<u32> {
        let digits = self.shown().strip_prefix(self.kind.automatic())?;
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        digits.iter().try_fold(0u32, |total, digit| total.checked_mul(DECIMAL)?.checked_add(u32::from(digit - b'0')))
    }
}

/// The name for a new one of `kind`: one past the highest numbered automatic name, so it
/// never takes the name of one there.
pub fn next_name(kind: Kind, names: &[Name]) -> Name {
    let highest = names.iter().filter_map(Name::number).max().unwrap_or(0);
    Name::automatic_of(kind, highest.saturating_add(1))
}

/// Orders names as people count, so `program-10` comes after `program-9`: runs of digits
/// compare as numbers, and everything else byte by byte.
pub(crate) fn natural(a: &[u8], b: &[u8]) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        match (a.first(), b.first()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let a_digits = a.iter().take_while(|byte| byte.is_ascii_digit()).count();
                let b_digits = b.iter().take_while(|byte| byte.is_ascii_digit()).count();
                let (a_number, b_number) = (trim_zeros(&a[..a_digits]), trim_zeros(&b[..b_digits]));
                // More digits, past leading zeros, is a bigger number; the same count
                // compares digit by digit.
                let order = a_number.len().cmp(&b_number.len()).then(a_number.cmp(b_number));
                if order != Ordering::Equal {
                    return order;
                }
                (a, b) = (&a[a_digits..], &b[b_digits..]);
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                (a, b) = (&a[1..], &b[1..]);
            }
        }
    }
}

fn trim_zeros(digits: &[u8]) -> &[u8] {
    let zeros = digits.iter().take_while(|&&digit| digit == b'0').count();
    &digits[zeros..]
}
