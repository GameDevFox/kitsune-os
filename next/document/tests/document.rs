//! Loading a document's plain text into words with a case, and writing it back.

use document::{Case, Document, Piece, MAX_BYTES, MAX_PIECES};

fn written(document: &Document) -> String {
    let mut out = [0; MAX_BYTES];
    let length = document.write(&mut out).unwrap();
    String::from_utf8(out[..length].to_vec()).unwrap()
}

fn round_trip(text: &str) -> String {
    written(&Document::load(text.as_bytes()).unwrap())
}

#[test]
fn each_word_is_its_letters_and_a_case() {
    let document = Document::load(b"the Fox SAYS hi").unwrap();
    let pieces: Vec<Piece> = document.pieces().collect();
    assert_eq!(
        pieces,
        [
            Piece::Word { letters: b"the", case: Case::Lower },
            Piece::Word { letters: b"fox", case: Case::Capitalized },
            Piece::Word { letters: b"says", case: Case::Upper },
            Piece::Word { letters: b"hi", case: Case::Lower },
        ]
    );
}

#[test]
fn punctuation_and_digits_stay_where_they_are() {
    let document = Document::load(b"(Hello, world!) 42 I").unwrap();
    let pieces: Vec<Piece> = document.pieces().collect();
    assert_eq!(pieces[0], Piece::Word { letters: b"(hello,", case: Case::Capitalized }, "the first letter, not the first byte");
    assert_eq!(pieces[2], Piece::Word { letters: b"42", case: Case::Lower }, "no letters is lower");
    assert_eq!(pieces[3], Piece::Word { letters: b"i", case: Case::Capitalized }, "one capital is capitalized, not upper");
    assert_eq!(written(&document), "(Hello, world!) 42 I");
}

#[test]
fn a_word_in_no_case_of_the_three_is_kept_as_it_is() {
    let document = Document::load("iPhone McDonald café".as_bytes()).unwrap();
    let pieces: Vec<Piece> = document.pieces().collect();
    assert_eq!(pieces, [Piece::Kept(b"iPhone"), Piece::Kept(b"McDonald"), Piece::Kept("café".as_bytes())]);
    assert_eq!(written(&document), "iPhone McDonald café");
}

#[test]
fn spaces_between_words_become_one_and_line_breaks_are_kept() {
    assert_eq!(round_trip("  one\t two   three  "), "one two three");
    assert_eq!(round_trip("one two\nthree\n\nfour \r\n"), "one two\nthree\n\nfour\n");
    assert_eq!(round_trip(""), "");
}

#[test]
fn what_doesnt_fit_isnt_loaded_or_written() {
    assert!(Document::load(&vec![b'a'; MAX_BYTES + 1]).is_none());
    assert!(Document::load(&b"a ".repeat(MAX_BYTES / 2)).is_some(), "a word for every two bytes fits");
    assert!(Document::load(&b"\n".repeat(MAX_PIECES)).is_some());
    assert!(Document::load(&b"\n".repeat(MAX_PIECES + 1)).is_none(), "a line break takes no text, but a piece");
    let document = Document::load(b"one two").unwrap();
    assert_eq!(document.write(&mut [0; 7]), Some(7));
    assert_eq!(document.write(&mut [0; 6]), None);
}

#[test]
fn reading_replaces_what_it_held_or_leaves_it_empty() {
    let mut document = Document::load(b"old words").unwrap();
    assert!(document.read(b"new"));
    assert_eq!(written(&document), "new");
    assert!(!document.read(&b"\n".repeat(MAX_PIECES + 1)));
    assert!(document.is_empty(), "not half a file");
}

#[test]
fn a_word_goes_in_where_its_put_and_comes_out_again() {
    let mut document = Document::load(b"one three").unwrap();
    assert!(document.insert(1, b"two", Case::Upper));
    assert!(document.insert(0, b"zero", Case::Capitalized));
    assert!(document.insert(4, b"four", Case::Lower), "at the end");
    assert!(!document.insert(6, b"six", Case::Lower), "past the end");
    assert_eq!(written(&document), "Zero one TWO three four");
    document.remove(2);
    document.remove(0);
    assert_eq!(written(&document), "one three four");
    assert!(document.is_word(0) && !document.is_word(3));
}

/// Removed words' text is reclaimed when the room's needed, and the words still there,
/// in an order unlike their text's, come through whole.
#[test]
fn room_left_by_removed_words_is_used_again() {
    let word = [b'a'; 1000];
    let mut document = Document::load(b"").unwrap();
    for _ in 0..MAX_BYTES / word.len() {
        assert!(document.insert(0, &word, Case::Lower));
    }
    assert!(document.insert(0, b"first", Case::Lower));
    for _ in 0..4 {
        document.remove(1);
    }
    assert!(document.insert(1, &[b'b'; 3000], Case::Lower), "fits once what was removed is reclaimed");
    let pieces: Vec<Piece> = document.pieces().collect();
    assert_eq!(pieces[0], Piece::Word { letters: b"first", case: Case::Lower });
    assert_eq!(pieces[1], Piece::Word { letters: &[b'b'; 3000][..], case: Case::Lower });
    assert!(pieces[2..].iter().all(|piece| *piece == Piece::Word { letters: &word[..], case: Case::Lower }));
    assert!(!document.insert(0, &[b'c'; MAX_BYTES], Case::Lower), "too big even so");
}

#[test]
fn its_written_length_counts_the_spaces_and_line_breaks() {
    for text in ["", "one", "one two", "one\ntwo three\n\n", "\none"] {
        assert_eq!(Document::load(text.as_bytes()).unwrap().written_length(), round_trip(text).len(), "{text:?}");
    }
}

/// Or it couldn't be loaded again.
#[test]
fn a_word_that_would_make_it_too_long_written_isnt_put_in() {
    let mut document = Document::load(&b"a ".repeat(MAX_BYTES / 2 - 2)).unwrap();
    assert_eq!(document.written_length(), MAX_BYTES - 5);
    assert!(document.insert(0, b"bcd", Case::Lower), "exactly full, written");
    assert_eq!(document.written_length(), MAX_BYTES - 1);
    assert!(!document.insert(0, b"e", Case::Lower));
}
