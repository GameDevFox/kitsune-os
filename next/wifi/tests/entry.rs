//! The passphrase typed with two-button codes, capitals, erasing, and a keyboard.

use gip::Button;
use wifi::entry::{Entry, MOST_BYTES};

fn press(entry: &mut Entry, buttons: &[Button]) {
    for &button in buttons {
        entry.press(button);
    }
}

#[test]
fn codes_type_their_characters() {
    let mut entry = Entry::new();
    // a is A A, b A B; 0 is the 27th, Y X.
    press(&mut entry, &[Button::A, Button::A, Button::A, Button::B, Button::Y, Button::X]);
    assert_eq!(entry.passphrase(), b"ab0");
    // Right Right, then a third button: the rarest.
    press(&mut entry, &[Button::Right, Button::Right, Button::A]);
    assert_eq!(entry.passphrase(), b"ab0|");
    // Others aren't codes' buttons.
    press(&mut entry, &[Button::Menu, Button::RightBumper, Button::A]);
    assert_eq!(entry.shown().first, Some(0), "A begins a code, the others nothing");
}

#[test]
fn capitals_change_letters_only_and_toggle() {
    let mut entry = Entry::new();
    entry.toggle_capitals();
    assert!(entry.capitals());
    press(&mut entry, &[Button::A, Button::A, Button::Y, Button::X]);
    entry.toggle_capitals();
    press(&mut entry, &[Button::A, Button::A]);
    assert_eq!(entry.passphrase(), b"A0a");
}

#[test]
fn erasing_takes_a_code_begun_then_characters() {
    let mut entry = Entry::new();
    press(&mut entry, &[Button::A, Button::A, Button::A, Button::B, Button::A]);
    entry.erase();
    assert_eq!(entry.passphrase(), b"ab", "the code begun went first");
    assert_eq!(entry.shown().first, None);
    press(&mut entry, &[Button::A, Button::A]);
    assert_eq!(entry.passphrase(), b"aba", "and the next code starts afresh");
    press(&mut entry, &[Button::Right, Button::Right]);
    entry.erase();
    assert!(!entry.shown().third);
    assert_eq!(entry.passphrase(), b"aba");
    for _ in 0..4 {
        entry.erase();
    }
    assert_eq!(entry.passphrase(), b"");
}

#[test]
fn a_keyboard_types_as_it_is_up_to_64() {
    let mut entry = Entry::new();
    for &character in b"Pass word!\n\x7f" {
        entry.typed(character);
    }
    assert_eq!(entry.passphrase(), b"Pass word!");
    assert!(entry.complete());
    entry.erase();
    entry.erase();
    entry.erase();
    assert!(!entry.complete(), "7 is too short");
    entry.typed(b'!');
    assert!(entry.complete(), "8 will do");
    for _ in 0..MOST_BYTES {
        entry.typed(b'x');
    }
    assert_eq!(entry.passphrase().len(), MOST_BYTES);
}
