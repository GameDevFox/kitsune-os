//! Capitalization: what RB cycles a word through, and where a sentence starts, for a word
//! put there to be capitalized, as phones do. See "The word editor" in `docs/vision.md`.

use crate::{Case, Document, Piece};

/// Ends a sentence, as a word's last.
const ENDS: &[u8] = b".?!";
/// Closes a quote or an aside, and can come after a sentence's end: `"Stop."`.
const CLOSERS: &[u8] = b"\"')]}";

/// The case after `case`, for a word of `letters`: lower, Capitalized, UPPER, and round; a
/// word of one letter has no upper case apart from its capital. `None` for one with no
/// letters, such as "42", as none would show.
pub fn next(case: Case, letters: &[u8]) -> Option<Case> {
    match letters.iter().filter(|byte| byte.is_ascii_alphabetic()).count() {
        0 => None,
        1 => Some(if case == Case::Lower { Case::Capitalized } else { Case::Lower }),
        _ => Some(match case {
            Case::Lower => Case::Capitalized,
            Case::Capitalized => Case::Upper,
            Case::Upper => Case::Lower,
        }),
    }
}

/// Whether a word put at `index` would start a sentence: it'd be the first, or the word
/// before it ends with `.`, `?` or `!`, closing quotes after that aside.
pub fn starts_sentence(document: &Document, index: usize) -> bool {
    let before = (0..index).rev().find_map(|at| match document.piece(at)? {
        Piece::Newline => None,
        Piece::Word { letters, .. } | Piece::Kept(letters) => Some(letters),
    });
    before.is_none_or(|word| {
        let unquoted = word.iter().rposition(|byte| !CLOSERS.contains(byte));
        unquoted.is_some_and(|last| ENDS.contains(&word[last]))
    })
}
