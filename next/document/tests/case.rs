//! Capitalization, the user's design: RB cycles the selected word's case in moving mode, and
//! a word put at a sentence's start is capitalized, as phones do.

use document::moving::{Entry, Moving, Outcome};
use document::{Document, MAX_BYTES};

const COLUMNS: usize = 40;
const ROWS: usize = 10;

fn document(text: &[u8]) -> Document {
    Document::load(text).unwrap()
}

fn written(document: &Document) -> String {
    let mut out = [0; MAX_BYTES];
    let length = document.write(&mut out).unwrap();
    String::from_utf8(out[..length].to_vec()).unwrap()
}

#[test]
fn rb_cycles_lower_capitalized_upper() {
    let mut text = document(b"one two");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    let mut seen = Vec::new();
    for _ in 0..3 {
        assert_eq!(moving.cycle_case(&mut text), Outcome::Edited);
        seen.push(written(&text));
    }
    assert_eq!(seen, ["One two", "ONE two", "one two"]);
}

#[test]
fn a_word_kept_as_it_was_goes_to_lower_case_first() {
    let mut text = document(b"iPhone");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    moving.cycle_case(&mut text);
    assert_eq!(written(&text), "iphone");
}

#[test]
fn a_word_of_one_letter_skips_upper_case_and_one_with_none_has_no_case() {
    let mut text = document(b"a 42");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    moving.cycle_case(&mut text);
    assert_eq!(written(&text), "A 42");
    moving.cycle_case(&mut text);
    assert_eq!(written(&text), "a 42", "A is already upper case");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    moving.act(&text, actions::Action::Right);
    assert_eq!(moving.cycle_case(&mut text), Outcome::Unchanged);
}

#[test]
fn an_empty_document_has_nothing_to_cycle() {
    let mut text = document(b"");
    assert_eq!(Moving::new(&text, COLUMNS, ROWS).cycle_case(&mut text), Outcome::Unchanged);
}

/// Each puts "word" somewhere in `text`, the cursor moved right `rights` times first.
fn put(text: &[u8], rights: usize, entry: Entry) -> String {
    let mut text = document(text);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    for _ in 0..rights {
        moving.act(&text, actions::Action::Right);
    }
    assert!(moving.put(&mut text, entry, b"word"));
    written(&text)
}

#[test]
fn a_word_starting_a_sentence_is_capitalized() {
    assert_eq!(put(b"", 0, Entry::After), "Word", "the first in the document");
    assert_eq!(put(b"one", 0, Entry::Before), "Word one");
    assert_eq!(put(b"end.", 0, Entry::After), "end. Word");
    assert_eq!(put(b"why? one", 0, Entry::After), "why? Word one");
    assert_eq!(put(b"yes!\none", 1, Entry::Before), "yes!\nWord one", "over a line break");
    assert_eq!(put(b"he said \"stop.\"", 2, Entry::After), "he said \"stop.\" Word", "past a closing quote");
}

#[test]
fn elsewhere_a_word_is_lower_case_and_a_replaced_one_keeps_its_case() {
    assert_eq!(put(b"one", 0, Entry::After), "one word");
    assert_eq!(put(b"one, two", 0, Entry::After), "one, word two");
    assert_eq!(put(b"one\ntwo", 1, Entry::Before), "one\nword two", "a line break alone isn't a sentence's end");
    assert_eq!(put(b"one TWO", 1, Entry::Replace), "one WORD");
    assert_eq!(put(b"end. two", 1, Entry::Replace), "end. word", "replacing keeps the case, even here");
}

#[test]
fn replacing_a_word_kept_as_it_was_follows_the_sentence() {
    assert_eq!(put(b"iPhone two", 0, Entry::Replace), "Word two");
    assert_eq!(put(b"one iPhone", 1, Entry::Replace), "one word");
    assert_eq!(put(b"", 0, Entry::Replace), "Word", "nothing to replace");
}

#[test]
fn a_kept_word_with_no_letters_to_case_stays_as_it_is() {
    let mut text = document("日本".as_bytes());
    assert_eq!(Moving::new(&text, COLUMNS, ROWS).cycle_case(&mut text), Outcome::Unchanged);
}

#[test]
fn a_line_break_has_no_case() {
    let mut text = document(b"a\nb");
    assert!(!text.set_case(1, document::Case::Upper));
    assert_eq!(written(&text), "a\nb");
}
