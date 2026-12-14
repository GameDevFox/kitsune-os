//! Finding the words a typed pattern could be, from a dictionary of one word a line,
//! commonest first: "Typing words with a controller" in `docs/vision.md`. A base letter must
//! be where it's typed, so a wild never stands for one; any other letter typed, shifted or
//! typed on a keyboard, must be there too. After the words it could be come longer ones it
//! could be the start of, the user's idea, so a word can be picked before it's all typed.
//! The word editor also has the user's own words, kept as they're picked from what's typed,
//! which come first: see `listed_with`.

use actions::codes::BUTTONS;
use actions::letters::{is_base, WILD};

/// The words to a page: one for each code of one button.
pub const SHOWN: usize = BUTTONS.len();

/// Whether `typed` could be `word`.
pub fn fits(typed: &[u8], word: &[u8]) -> bool {
    typed.len() == word.len() && typed.iter().zip(word).all(|(&typed, &letter)| if typed == WILD { !is_base(letter) } else { typed == letter })
}

fn lines(dictionary: &[u8]) -> impl Iterator<Item = &[u8]> {
    dictionary.split(|&byte| byte == b'\n').map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

/// The dictionary's words that `typed` could be, commonest first.
pub fn matching<'a>(dictionary: &'a [u8], typed: &'a [u8]) -> impl Iterator<Item = &'a [u8]> + 'a {
    lines(dictionary).filter(move |word| !typed.is_empty() && fits(typed, word))
}

/// The longer words `typed` could be the start of, commonest first.
pub fn completing<'a>(dictionary: &'a [u8], typed: &'a [u8]) -> impl Iterator<Item = &'a [u8]> + 'a {
    lines(dictionary).filter(move |word| !typed.is_empty() && word.len() > typed.len() && fits(typed, &word[..typed.len()]))
}

/// The words to list for `typed`: those it could be, then those it could be the start of,
/// each saying whether it's whole.
pub fn listed<'a>(dictionary: &'a [u8], typed: &'a [u8]) -> impl Iterator<Item = (&'a [u8], bool)> + 'a {
    matching(dictionary, typed).map(|word| (word, true)).chain(completing(dictionary, typed).map(|word| (word, false)))
}

/// As `listed`, with the user's own words, `user`, first of each kind: those it could be,
/// then the dictionary's, then the longer ones of each, the user's choice that theirs come
/// first, kept so a whole word is never behind one it starts.
pub fn listed_with<'a>(user: &'a [u8], dictionary: &'a [u8], typed: &'a [u8]) -> impl Iterator<Item = (&'a [u8], bool)> + 'a {
    let whole = matching(user, typed).chain(matching(dictionary, typed)).map(|word| (word, true));
    whole.chain(completing(user, typed).chain(completing(dictionary, typed)).map(|word| (word, false)))
}

/// `word` without the punctuation around it, the user's choice, for keeping it as one of
/// theirs; `None` if it has no letters, as "42" is no word.
pub fn stripped(word: &[u8]) -> Option<&[u8]> {
    let start = word.iter().position(u8::is_ascii_alphanumeric)?;
    let end = word.iter().rposition(u8::is_ascii_alphanumeric)? + 1;
    let word = &word[start..end];
    word.iter().any(u8::is_ascii_alphabetic).then_some(word)
}

/// Whether `dictionary` has `word`, just as it is.
pub fn known(dictionary: &[u8], word: &[u8]) -> bool {
    lines(dictionary).any(|line| line == word)
}
