//! Splitting a line of text into prose and `code`, where backticks mark code and aren't drawn.

use text_layout::code::{spans, Span};

fn split(line: &str, in_code: bool) -> (Vec<(String, bool)>, bool) {
    let mut spans = spans(line.as_bytes(), in_code);
    let pieces = spans.by_ref().map(|Span { text, code }| (String::from_utf8(text.to_vec()).unwrap(), code)).collect();
    (pieces, spans.in_code())
}

fn piece(text: &str, code: bool) -> (String, bool) {
    (text.to_string(), code)
}

#[test]
fn backticks_mark_code_and_are_dropped() {
    let (pieces, after) = split("so `add sp, sp, #16` gives back", false);
    assert_eq!(pieces, [piece("so ", false), piece("add sp, sp, #16", true), piece(" gives back", false)]);
    assert!(!after);
}

#[test]
fn code_running_past_the_end_of_a_line_carries_on_to_the_next() {
    let (pieces, after) = split("too: `add x0, x1, x2, lsl", false);
    assert_eq!(pieces, [piece("too: ", false), piece("add x0, x1, x2, lsl", true)]);
    assert!(after);
    let (pieces, after) = split("#3` adds x2 times 8.", true);
    assert_eq!(pieces, [piece("#3", true), piece(" adds x2 times 8.", false)]);
    assert!(!after);
}

#[test]
fn a_line_without_backticks_is_one_piece() {
    assert_eq!(split("plain", false).0, [piece("plain", false)]);
    assert_eq!(split("", false).0, Vec::<(String, bool)>::new());
}

#[test]
fn a_backtick_at_either_end_leaves_no_empty_piece() {
    let (pieces, after) = split("`movz x0, #42`", false);
    assert_eq!(pieces, [piece("movz x0, #42", true)]);
    assert!(!after);
}
