//! Typing a word with the controller: "Typing words with a controller" in `docs/vision.md`.

use actions::codes::{Codes, Offers};
use actions::digits::Digits;
use actions::pad::PadActions;
use actions::Action;
use gip::{Button, Buttons, Pad, Stick};

const TYPING: Offers = Offers { left: Codes::One(5), right: Codes::One(5), digits: Digits::Letters, follow_on: None };
const PULLED: u16 = 1023;

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

fn typed(tracker: &mut PadActions, pad: Pad) -> Vec<Action> {
    tracker.report(&pad, 0, &TYPING).filter(|&action| action != Action::Unmapped).collect()
}

const ORDER: [Button; 8] = [Button::A, Button::B, Button::X, Button::Y, Button::Down, Button::Right, Button::Left, Button::Up];

/// Pinned, the user's choice: the vowels on A, B, X, Y, and the consonants on down, right,
/// left, up.
#[test]
fn each_button_is_a_base_letter_and_with_the_left_trigger_a_shifted_one() {
    for (place, button) in ORDER.into_iter().enumerate() {
        let mut tracker = PadActions::new();
        assert_eq!(typed(&mut tracker, holding(&[button])), [Action::Char(b"aeionrst"[place])]);
        let mut tracker = PadActions::new();
        let shifted = Pad { left_trigger: PULLED, ..Pad::default() };
        assert_eq!(typed(&mut tracker, shifted), []);
        assert_eq!(typed(&mut tracker, Pad { left_trigger: PULLED, ..holding(&[button]) }), [Action::Char(b"bcdgklmp"[place])]);
    }
}

#[test]
/// The user's choice: the bumpers grow and shrink the word.
fn the_right_bumper_is_the_wild_and_the_left_erases() {
    let mut tracker = PadActions::new();
    assert_eq!(typed(&mut tracker, holding(&[Button::RightBumper])), [Action::Char(b'*')]);
    assert_eq!(typed(&mut tracker, holding(&[Button::RightBumper])), [], "held, it's one wild");
    assert_eq!(typed(&mut tracker, holding(&[Button::LeftBumper])), [Action::Back]);
    assert_eq!(tracker.reported(&Pad { left_trigger: PULLED, ..Pad::default() }).codes, None, "the left trigger shifts, rather than giving codes");
}

#[test]
/// The user's choice: holding the right trigger shows a code for each word, as select mode
/// does, and a button pressed meanwhile is a code rather than a letter.
fn holding_the_right_trigger_picks_a_word_by_its_code() {
    let mut tracker = PadActions::new();
    let held = Pad { right_trigger: PULLED, ..Pad::default() };
    assert_eq!(typed(&mut tracker, held), []);
    assert!(tracker.reported(&held).codes.is_some(), "its codes show");
    assert_eq!(typed(&mut tracker, Pad { right_trigger: PULLED, ..holding(&[Button::B]) }), [Action::Command(1)]);
    assert_eq!(typed(&mut tracker, Pad::default()), []);
    assert_eq!(typed(&mut tracker, holding(&[Button::B])), [Action::Char(b'e')], "let go, it's a letter again");
}

#[test]
/// The user's choice: the right stick pages through the words, RT held or not.
fn the_right_stick_pages_the_words_with_the_right_trigger_held_or_not() {
    let up = Stick { x: 0, y: i16::MAX };
    let mut tracker = PadActions::new();
    assert_eq!(typed(&mut tracker, Pad { right: up, ..Pad::default() }), [Action::PageUp]);
    assert_eq!(typed(&mut tracker, Pad::default()), []);
    let held = Pad { right_trigger: PULLED, ..Pad::default() };
    assert_eq!(typed(&mut tracker, held), []);
    assert_eq!(typed(&mut tracker, Pad { right: up, ..held }), [Action::PageUp]);
    assert!(tracker.reported(&held).codes.is_some(), "paging leaves the codes open");
}

#[test]
fn letters_are_typed_only_while_a_word_is() {
    let mut tracker = PadActions::new();
    let actions: Vec<Action> = tracker.report(&holding(&[Button::X]), 0, &Offers::NONE).collect();
    assert!(!actions.contains(&Action::Char(b'h')));
}

#[test]
/// The word editor's way out of word entry, the user's call, as Menu is the one button free.
fn the_menu_button_still_runs_while_typing() {
    let mut tracker = PadActions::new();
    assert_eq!(typed(&mut tracker, holding(&[Button::Menu])), [Action::Run]);
    assert_eq!(typed(&mut tracker, holding(&[Button::X])), [Action::Char(b'i')], "and no other button does");
}
