//! Moving mode: the selected word, and where the D-pad, LT's codes, and A, X, Y and LB take it.

use actions::codes::{two, Codes, BUTTONS};
use actions::system::Trigger;
use actions::Action;
use document::moving::{word_buttons, word_codes, Entry, Moving, Outcome};
use document::{Document, MAX_BYTES};
use gip::Button;

/// Wide enough for "one two three" a line, as in `TEXT`.
const COLUMNS: usize = 13;
const ROWS: usize = 10;
/// Line 0: one two three; 1: four five; 2 is blank; 3: six ten eight.
const TEXT: &[u8] = b"one two three four five\n\nsix ten eight";

fn document(text: &[u8]) -> Document {
    Document::load(text).unwrap()
}

fn written(document: &Document) -> String {
    let mut out = [0; MAX_BYTES];
    let length = document.write(&mut out).unwrap();
    String::from_utf8(out[..length].to_vec()).unwrap()
}

/// The selected word, as text.
fn selected(moving: &Moving, document: &Document) -> String {
    let index = moving.selected(document).expect("a word is selected");
    String::from_utf8(document.piece(index).unwrap().bytes().collect()).unwrap()
}

/// `moving` after each of `actions`.
fn after(document: &Document, actions: &[Action]) -> Moving {
    let mut moving = Moving::new(document, COLUMNS, ROWS);
    for &action in actions {
        moving.act(document, action);
    }
    moving
}

fn code(first: Button, second: Button) -> Action {
    let place = |button| BUTTONS.iter().position(|&each| each == button).unwrap();
    Action::Trigger(two(place(first), place(second)))
}

#[test]
fn left_and_right_go_by_word_past_line_breaks_and_stop_at_the_ends() {
    let text = document(TEXT);
    assert_eq!(selected(&after(&text, &[]), &text), "one");
    assert_eq!(selected(&after(&text, &[Action::Right, Action::Right, Action::Right]), &text), "four");
    assert_eq!(selected(&after(&text, &[Action::Right; 5]), &text), "six", "over the blank line");
    assert_eq!(selected(&after(&text, &[Action::Left]), &text), "one");
    assert_eq!(selected(&after(&text, &[Action::Right; 20]), &text), "eight");
}

#[test]
fn up_and_down_go_to_the_nearest_word_on_a_line_with_any() {
    let text = document(TEXT);
    // "three" starts at column 8; "five", the last before it on the next line, at 5.
    assert_eq!(selected(&after(&text, &[Action::Right, Action::Right, Action::Down]), &text), "five");
    assert_eq!(selected(&after(&text, &[Action::Down]), &text), "four", "the same column");
    let aligned = document(b"aaa bbb\nccc ddd");
    assert_eq!(selected(&after(&aligned, &[Action::Right, Action::Down]), &aligned), "ddd", "starting in the same column, not first");
    assert_eq!(selected(&after(&text, &[Action::Down, Action::Down]), &text), "six", "over the blank line");
    assert_eq!(selected(&after(&text, &[Action::Right, Action::Down, Action::Down, Action::Up]), &text), "four");
    let moving = after(&text, &[Action::Up]);
    assert_eq!(selected(&moving, &text), "one", "nowhere further up");
    assert_eq!(after(&text, &[Action::Up]).act(&text, Action::Up), Outcome::Unchanged);
}

#[test]
fn the_screen_follows_the_selected_word() {
    let text = document(b"a\nb\nc\nd\ne");
    let mut moving = Moving::new(&text, COLUMNS, 2);
    for _ in 0..3 {
        moving.act(&text, Action::Down);
    }
    assert_eq!((selected(&moving, &text).as_str(), moving.top()), ("d", 2));
    moving.act(&text, Action::Up);
    moving.act(&text, Action::Up);
    assert_eq!(moving.top(), 1);
    moving.resize(&text, 1);
    assert_eq!(moving.top(), 1, "b, on line 1, still shows");
}

#[test]
fn a_lines_code_selects_its_first_word_then_each_word_has_one() {
    let text = document(TEXT);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.act(&text, code(Button::A, Button::Y)), Outcome::Moved, "the fourth line, 3");
    assert_eq!((selected(&moving, &text).as_str(), moving.stage()), ("six", Some(3)));
    let offers = moving.offers(&text);
    assert_eq!((offers.left, offers.follow_on), (Codes::One(3), Some(Trigger::Left)));
    moving.act(&text, Action::Trigger(2));
    assert_eq!((selected(&moving, &text).as_str(), moving.stage()), ("eight", None));
}

#[test]
fn a_blank_lines_code_does_nothing() {
    let text = document(TEXT);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.act(&text, code(Button::A, Button::X)), Outcome::Unchanged);
    assert_eq!(moving.stage(), None);
}

#[test]
fn letting_go_of_lt_ends_the_words_codes() {
    let text = document(TEXT);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    moving.act(&text, code(Button::A, Button::A));
    assert!(!moving.triggers_held(true));
    assert!(moving.triggers_held(false));
    assert_eq!(moving.stage(), None);
    assert!(!moving.triggers_held(false), "nothing more to end");
}

#[test]
fn up_up_and_down_down_go_to_the_first_and_last_word_and_right_right_is_offered_no_more() {
    let text = document(TEXT);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    moving.act(&text, code(Button::Down, Button::Down));
    assert_eq!(selected(&moving, &text), "eight");
    moving.act(&text, code(Button::Up, Button::Up));
    assert_eq!(selected(&moving, &text), "one");
    let Codes::Two(firsts) = moving.offers(&text).left else { panic!() };
    let right = BUTTONS.iter().position(|&each| each == Button::Right).unwrap();
    assert_eq!(firsts[right] & 1 << right, 0);
    assert_eq!(moving.act(&text, code(Button::Right, Button::Right)), Outcome::Unchanged);
}

#[test]
fn only_lines_on_the_screen_have_codes() {
    let text = document(TEXT);
    let moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.showing(&text), 4);
    assert_eq!(Moving::new(&text, COLUMNS, 2).showing(&text), 2, "no more than fit");
    let Codes::Two(firsts) = moving.offers(&text).left else { panic!() };
    assert_eq!(firsts[0] & 0b1111, 0b1111, "A A to A Y, four lines");
    assert_eq!(firsts[1] & 0b1111, 0, "nothing on B");
}

#[test]
fn a_lines_many_words_get_two_button_codes() {
    assert_eq!(word_codes(3), Codes::One(3));
    let Codes::Two(firsts) = word_codes(10) else { panic!() };
    assert_eq!((firsts[0], firsts[1], firsts[2]), (0xff, 0b11, 0));
    assert_eq!(word_buttons(3, 2), ([Button::X, Button::X], 1));
    assert_eq!(word_buttons(10, 9), ([Button::B, Button::B], 2));
}

#[test]
fn a_x_and_y_open_entry_after_before_and_in_place_and_b_leaves() {
    let text = document(TEXT);
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.act(&text, Action::Confirm), Outcome::Enter(Entry::After));
    assert_eq!(moving.act(&text, Action::Delete), Outcome::Enter(Entry::Before));
    assert_eq!(moving.act(&text, Action::LookUp), Outcome::Enter(Entry::Replace));
    assert_eq!(moving.act(&text, Action::Back), Outcome::Leave);
    let empty = document(b"");
    let mut moving = Moving::new(&empty, COLUMNS, ROWS);
    assert_eq!(moving.act(&empty, Action::LookUp), Outcome::Unchanged, "nothing to replace");
    assert_eq!(moving.act(&empty, Action::Confirm), Outcome::Enter(Entry::After));
}

#[test]
fn a_picked_word_goes_where_entry_was_opened_and_is_selected() {
    let mut text = document(b"one Three");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert!(moving.put(&mut text, Entry::After, b"two"));
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("one two Three", "two"));
    assert!(moving.put(&mut text, Entry::Before, b"and"));
    assert_eq!(written(&text), "one and two Three");
    moving.act(&text, Action::Right);
    moving.act(&text, Action::Right);
    assert!(moving.put(&mut text, Entry::Replace, b"four"));
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("one and two Four", "Four"), "in the replaced word's case");
    let mut empty = document(b"");
    let mut moving = Moving::new(&empty, COLUMNS, ROWS);
    assert!(moving.put(&mut empty, Entry::After, b"first"));
    assert_eq!(selected(&moving, &empty), "First", "the document's first word starts a sentence");
}

#[test]
fn a_replacement_that_doesnt_fit_keeps_the_word() {
    let mut text = document(b"keep");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert!(!moving.put(&mut text, Entry::Replace, &[b'x'; MAX_BYTES]));
    assert_eq!(written(&text), "keep");
}

#[test]
fn lb_deletes_the_word_selecting_the_one_before_or_after_if_it_was_first() {
    let mut text = document(b"one two three");
    let mut moving = after(&text, &[Action::Right]);
    assert_eq!(moving.delete(&mut text), Outcome::Edited);
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("one three", "one"));
    assert_eq!(moving.delete(&mut text), Outcome::Edited);
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("three", "three"));
    assert_eq!(moving.delete(&mut text), Outcome::Edited);
    assert_eq!(moving.delete(&mut text), Outcome::Unchanged, "nothing left");
}

/// Word entry stays open, each word going after the last, so LB there with nothing typed
/// takes back the word before.
#[test]
fn erasing_in_entry_takes_the_word_before_where_the_next_goes() {
    let mut text = document(b"one two three");
    let mut moving = after(&text, &[Action::Right]);
    assert_eq!(moving.erase_before(&mut text, Entry::After), (Outcome::Edited, Entry::After));
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("one three", "one"));
    assert_eq!(moving.erase_before(&mut text, Entry::After), (Outcome::Edited, Entry::Before), "the first: the next goes before three");
    assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("three", "three"));
    assert_eq!(moving.erase_before(&mut text, Entry::Before), (Outcome::Unchanged, Entry::Before), "nothing before three");

    let mut text = document(b"\none two");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.erase_before(&mut text, Entry::After), (Outcome::Edited, Entry::Before), "first, though a line break comes before it");
}

#[test]
fn before_or_in_place_of_a_word_the_one_before_it_is_erased() {
    for entry in [Entry::Before, Entry::Replace] {
        let mut text = document(b"one two\nthree");
        let mut moving = after(&text, &[Action::Right, Action::Right]);
        assert_eq!(moving.erase_before(&mut text, entry), (Outcome::Edited, entry));
        assert_eq!((written(&text).as_str(), selected(&moving, &text).as_str()), ("one\nthree", "three"), "over the line break");
    }
}

#[test]
fn erasing_in_an_empty_document_does_nothing() {
    let mut empty = document(b"");
    let mut moving = Moving::new(&empty, COLUMNS, ROWS);
    assert_eq!(moving.erase_before(&mut empty, Entry::After), (Outcome::Unchanged, Entry::After));
}

/// A keyboard's ways, the same from a controller's right stick where it has them.
#[test]
fn page_keys_go_a_screen_and_home_and_end_to_the_ends() {
    let text = document(b"a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.act(&text, Action::PageDown), Outcome::Moved);
    assert_eq!(selected(&moving, &text), "k", "ten lines down");
    moving.act(&text, Action::PageDown);
    assert_eq!(selected(&moving, &text), "m", "as far as there are");
    moving.act(&text, Action::PageUp);
    assert_eq!(selected(&moving, &text), "c");
    moving.act(&text, Action::Home);
    assert_eq!(selected(&moving, &text), "a");
    assert_eq!(moving.act(&text, Action::Home), Outcome::Unchanged);
    moving.act(&text, Action::End);
    assert_eq!(selected(&moving, &text), "m");
}

#[test]
fn insert_and_f2_open_entry_before_and_in_place() {
    let text = document(b"one");
    let mut moving = Moving::new(&text, COLUMNS, ROWS);
    assert_eq!(moving.act(&text, Action::Insert), Outcome::Enter(Entry::Before));
    assert_eq!(moving.act(&text, Action::Edit), Outcome::Enter(Entry::Replace));
    let empty = document(b"");
    assert_eq!(Moving::new(&empty, COLUMNS, ROWS).act(&empty, Action::Edit), Outcome::Unchanged, "nothing to replace");
}
