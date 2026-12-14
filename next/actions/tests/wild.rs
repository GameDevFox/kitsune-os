//! The wild menu on held RB: "The word editor" in `docs/vision.md`.

use std::collections::HashSet;

use actions::codes::{Codes, Offers, BUTTONS};
use actions::digits::Digits;
use actions::pad::PadActions;
use actions::wild::{code, PREFIX, THREE, TWO};
use actions::Action;
use gip::{Button, Buttons, Pad};

const EDITING: Offers = Offers { left: Codes::None, right: Codes::One(5), digits: Digits::Characters, follow_on: None };
const LESSON: Offers = Offers { digits: Digits::Letters, ..EDITING };

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

fn typed(tracker: &mut PadActions, buttons: &[Button], offers: &Offers) -> Vec<Action> {
    tracker.report(&holding(buttons), 0, offers).filter(|&action| action != Action::Unmapped).collect()
}

/// Every printable character but space, upper case and the wild itself, once each.
#[test]
fn every_character_has_one_code() {
    let all: Vec<u8> = TWO.iter().chain(THREE).copied().collect();
    let expected: HashSet<u8> = (b'!'..=b'~').filter(|byte| !byte.is_ascii_uppercase() && *byte != b'*').collect();
    assert_eq!(all.iter().copied().collect::<HashSet<_>>(), expected);
    assert_eq!(all.len(), expected.len(), "none twice");
    assert_eq!(code(b'a'), Some(([0, 0, 0], 2)));
    assert_eq!(code(b'b'), Some(([0, 1, 0], 2)), "in reading order, the user's");
    assert_eq!(code(b'|'), Some(([7, 7, 0], 3)));
    assert_eq!(code(b'\\'), Some(([7, 7, 4], 3)));
    assert_eq!((BUTTONS[PREFIX / 8], BUTTONS[PREFIX % 8]), (Button::Right, Button::Right));
    assert_eq!(code(b'A'), None);
}

#[test]
fn held_rb_types_each_code_and_letting_go_closes_it() {
    let mut tracker = PadActions::new();
    let rb = Button::RightBumper;
    assert_eq!(typed(&mut tracker, &[rb], &EDITING), [], "not the wild yet: it may be held");
    assert!(tracker.reported(&holding(&[rb])).wild.is_some());
    // k is the eleventh, index 10: B then X.
    assert_eq!(typed(&mut tracker, &[rb, Button::B], &EDITING), []);
    assert_eq!(tracker.reported(&holding(&[rb])).wild.unwrap().first, Some(1));
    assert_eq!(typed(&mut tracker, &[rb], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb, Button::X], &EDITING), [Action::Char(b'k')]);
    assert_eq!(typed(&mut tracker, &[rb], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb, Button::Right], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb, Button::Right, Button::Right], &EDITING), [], "the second Right, pressed again");
    assert_eq!(typed(&mut tracker, &[rb], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb, Button::Right], &EDITING), []);
    assert!(tracker.reported(&holding(&[rb])).wild.unwrap().third);
    assert_eq!(typed(&mut tracker, &[rb, Button::A], &EDITING), [Action::Char(b'|')]);
    assert_eq!(typed(&mut tracker, &[], &EDITING), [], "let go after typing: no wild");
    assert!(tracker.reported(&holding(&[])).wild.is_none());
    assert_eq!(typed(&mut tracker, &[Button::B], &EDITING), [Action::Char(b'e')], "a letter again");
}

#[test]
fn a_tap_is_still_the_wild() {
    let mut tracker = PadActions::new();
    assert_eq!(typed(&mut tracker, &[Button::RightBumper], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[], &EDITING), [Action::Char(b'*')]);
}

#[test]
fn letting_go_with_a_code_begun_types_nothing() {
    let mut tracker = PadActions::new();
    typed(&mut tracker, &[Button::RightBumper], &EDITING);
    typed(&mut tracker, &[Button::RightBumper, Button::A], &EDITING);
    assert_eq!(typed(&mut tracker, &[], &EDITING), []);
}

#[test]
fn a_lesson_has_no_wild_menu() {
    let mut tracker = PadActions::new();
    assert_eq!(typed(&mut tracker, &[Button::RightBumper], &LESSON), [Action::Char(b'*')]);
    assert!(tracker.reported(&holding(&[Button::RightBumper])).wild.is_none());
    assert_eq!(typed(&mut tracker, &[Button::RightBumper, Button::A], &LESSON), [Action::Char(b'a')]);
}

#[test]
fn a_code_with_no_character_types_nothing_and_keeps_what_was_typed() {
    let mut tracker = PadActions::new();
    let rb = Button::RightBumper;
    typed(&mut tracker, &[rb], &EDITING);
    assert_eq!(typed(&mut tracker, &[rb, Button::A], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[rb, Button::A], &EDITING), [Action::Char(b'a')]);
    // Right Left, the 63rd, has none.
    typed(&mut tracker, &[rb], &EDITING);
    typed(&mut tracker, &[rb, Button::Right], &EDITING);
    typed(&mut tracker, &[rb], &EDITING);
    assert_eq!(typed(&mut tracker, &[rb, Button::Left], &EDITING), []);
    assert_eq!(typed(&mut tracker, &[], &EDITING), [], "an a was typed: no wild");
}

#[test]
fn the_menu_stays_shut_while_rt_picks_a_word() {
    let mut tracker = PadActions::new();
    let rt = Pad { right_trigger: 1023, ..Pad::default() };
    let with = |buttons: &[Button]| Pad { buttons: holding(buttons).buttons, ..rt };
    tracker.report(&rt, 0, &EDITING).for_each(drop);
    tracker.report(&with(&[Button::RightBumper]), 0, &EDITING).for_each(drop);
    assert!(tracker.reported(&with(&[Button::RightBumper])).wild.is_none());
    let picked: Vec<Action> = tracker.report(&with(&[Button::RightBumper, Button::A]), 0, &EDITING).filter(|&action| action != Action::Unmapped).collect();
    assert_eq!(picked, [Action::Command(0)]);
}
