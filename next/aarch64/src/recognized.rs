//! The recognized tier: every encoding the Pi 4's processor has, generated from Arm's data
//! by `scripts/make-recognized.py`, for words the forms can't read. It knows which
//! encoding a word is, its mnemonic and where its fields are, under Arm's names, but not
//! what they mean, so a recognized word has no operands. A word that matches none isn't
//! an instruction on this processor at all. Arm's fine print reserves some field values
//! that the table doesn't know about, so a few words it recognizes would still be
//! undefined: show them as less certain than read ones.

use crate::recognized_table::{ENCODINGS, EXCLUDED, FIELDS, FIELD_NAMES, MNEMONICS, NAMES};
use crate::Field;

/// An encoding, packed: indexes and counts into the table's shared lists.
pub struct Encoding {
    pub(crate) mask: u32,
    pub(crate) bits: u32,
    /// Its name's start in `NAMES`, and its length.
    pub(crate) name: (u16, u8),
    pub(crate) mnemonic: u16,
    /// Its first field in `FIELDS`, and how many.
    pub(crate) fields: (u16, u8),
    /// Its first pattern in `EXCLUDED`, and how many.
    pub(crate) excluded: (u16, u8),
}

fn span(at: (u16, u8)) -> core::ops::Range<usize> {
    let start = usize::from(at.0);
    start..start + usize::from(at.1)
}

impl Encoding {
    /// Arm's name for it, such as `FMADD_S_floatdp3`.
    pub fn name(&self) -> &'static str {
        &NAMES[span(self.name)]
    }

    /// Its mnemonic as Arm writes it, lowercase: `fmadd`, `addhn{2}`, `b.<cond>`.
    pub fn mnemonic(&self) -> &'static str {
        MNEMONICS[usize::from(self.mnemonic)]
    }

    /// Its fields that aren't fixed, from the highest, under Arm's names: `Rd`, `imm12`.
    pub fn fields(&self) -> impl Iterator<Item = (&'static str, Field)> {
        FIELDS[span(self.fields)].iter().map(|&(name, start, width)| (FIELD_NAMES[usize::from(name)], Field { start, width }))
    }

    fn matches(&self, word: u32) -> bool {
        word & self.mask == self.bits && !EXCLUDED[span(self.excluded)].iter().any(|&(mask, value)| word & mask == value)
    }
}

/// The encoding `word` is, if it's an instruction on the Pi 4's processor. The table runs
/// from the most specific, so where two match, as `nop` and `hint` do, the first is meant.
pub fn recognize(word: u32) -> Option<&'static Encoding> {
    ENCODINGS.iter().find(|encoding| encoding.matches(word))
}
