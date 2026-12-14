//! The dictionary words are typed from: the TaigaFS file `words`, one word a line,
//! commonest first, read into its own RAM the first time it's wanted. It isn't in the repo:
//! `tools/experiments/make_words.py` makes it, and `cargo upload file` puts it on the card.
//! The user's own words are beside it in `user-words`, the same, in the order they were
//! added: each word picked in the word editor that neither has, without the punctuation
//! around it. Only the user takes one out, through a list of them that's still to come.

use core::cell::UnsafeCell;

use levels::typing::{known, stripped};

use crate::{board, taiga};

pub const FILE: &[u8] = b"words";

struct Read(UnsafeCell<Option<usize>>);

// SAFETY: only the main loop uses this, on one core, and interrupt handlers never do.
unsafe impl Sync for Read {}

/// How long the file read was, once it's been read.
static READ: Read = Read(UnsafeCell::new(None));

/// The dictionary, or `None` if the card hasn't one.
pub fn words() -> Option<&'static [u8]> {
    // SAFETY: see `Read`.
    let read = unsafe { &mut *READ.0.get() };
    if read.is_none() {
        *read = taiga::read(FILE, board::words_memory());
    }
    read.map(|length| &board::words_memory()[..length])
}

pub const USER_FILE: &[u8] = b"user-words";
/// Between one word and the next.
const NEWLINE: u8 = b'\n';

struct UserRead(UnsafeCell<Option<Option<usize>>>);

// SAFETY: as for `Read`.
unsafe impl Sync for UserRead {}

/// How long the user's words are, once they've been read, or `Some(None)` if they're on the
/// card but couldn't be read, so they're never saved over.
static USER_READ: UserRead = UserRead(UnsafeCell::new(None));

fn user_length() -> Option<usize> {
    // SAFETY: see `Read`.
    let read = unsafe { &mut *USER_READ.0.get() };
    *read.get_or_insert_with(|| match taiga::read(USER_FILE, board::user_words_memory()) {
        Some(length) => Some(length),
        None if taiga::find(USER_FILE).is_some() => {
            println!("Dictionary: the user's words are too many to read.");
            None
        }
        None => Some(0),
    })
}

/// The user's own words, none if there are none yet.
pub fn user_words() -> &'static [u8] {
    user_length().map_or(&[], |length| &board::user_words_memory()[..length])
}

/// Keeps `word`, picked in the word editor, as one of the user's own, unless it's known
/// already or has no letters, without the punctuation around it.
pub fn remember(word: &[u8]) {
    let Some(word) = stripped(word) else { return };
    if words().is_some_and(|words| known(words, word)) || known(user_words(), word) {
        return;
    }
    let Some(length) = user_length() else { return };
    let memory = board::user_words_memory();
    let end = length + word.len() + 1;
    if end > memory.len() {
        println!("Dictionary: no room for more of the user's words.");
        return;
    }
    memory[length..end - 1].copy_from_slice(word);
    memory[end - 1] = NEWLINE;
    if let Err(error) = taiga::save(USER_FILE, &memory[..end]) {
        println!("Dictionary: couldn't save the user's words: {error:?}");
        return;
    }
    // SAFETY: see `Read`.
    unsafe { *USER_READ.0.get() = Some(Some(end)) };
}
