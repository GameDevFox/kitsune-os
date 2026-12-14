//! Where a document's words go on the screen.

use document::{lay_out, starts, Cell, Document};

/// The lines, as text, `columns` wide.
fn lines(text: &str, columns: usize) -> Vec<String> {
    let document = Document::load(text.as_bytes()).unwrap();
    let mut grid: Vec<Vec<u8>> = Vec::new();
    let count = lay_out(&document, columns, |Cell { line, column, byte, .. }| {
        grid.resize(grid.len().max(line + 1), Vec::new());
        let row = &mut grid[line];
        row.resize(row.len().max(column + 1), b' ');
        row[column] = byte;
    });
    grid.resize(count, Vec::new());
    grid.into_iter().map(|row| String::from_utf8(row).unwrap()).collect()
}

#[test]
fn words_go_on_a_line_with_a_space_between_until_one_wont_fit() {
    assert_eq!(lines("the quick brown fox", 10), ["the quick", "brown fox"]);
    assert_eq!(lines("the quick", 9), ["the quick"], "exactly full");
    assert_eq!(lines("one", 10), ["one"]);
}

#[test]
fn a_word_longer_than_a_line_breaks_at_the_edge() {
    assert_eq!(lines("a abcdefgh", 4), ["a", "abcd", "efgh"]);
    assert_eq!(lines("abcd", 4), ["abcd"], "a word as wide as a line, starting one, stays on it");
}

#[test]
fn a_line_break_starts_a_line_and_an_empty_document_takes_one() {
    assert_eq!(lines("one\n\ntwo", 10), ["one", "", "two"]);
    assert_eq!(lines("", 10), [""]);
}

#[test]
fn words_show_in_their_case() {
    assert_eq!(lines("The FOX", 10), ["The FOX"]);
}

#[test]
fn each_word_starts_where_its_first_letter_goes() {
    let document = Document::load(b"one two\nthree").unwrap();
    let mut found = Vec::new();
    let lines = starts(&document, 10, |piece, line, column| found.push((piece, line, column)));
    assert_eq!(found, [(0, 0, 0), (1, 0, 4), (3, 1, 0)], "the line break is piece 2");
    assert_eq!(lines, 2);
}
