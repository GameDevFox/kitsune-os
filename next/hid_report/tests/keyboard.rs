//! Which keys a boot keyboard report presses, and what they type.

use hid_report::keyboard::{ascii, key, pressed, Key, REPORT_BYTES};

const NONE: [u8; REPORT_BYTES] = [0; REPORT_BYTES];
const LEFT_SHIFT: u8 = 0x02;
const RIGHT_SHIFT: u8 = 0x20;
const LEFT_CONTROL: u8 = 0x01;

fn report(modifiers: u8, keys: &[u8]) -> [u8; REPORT_BYTES] {
    let mut report = [0; REPORT_BYTES];
    report[0] = modifiers;
    report[2..2 + keys.len()].copy_from_slice(keys);
    report
}

fn pressed_in(previous: &[u8; REPORT_BYTES], now: &[u8; REPORT_BYTES]) -> Vec<u8> {
    pressed(previous, now).collect()
}

#[test]
fn a_key_is_pressed_once_however_long_it_is_held() {
    let a = report(0, &[0x04]);
    assert_eq!(pressed_in(&NONE, &a), [0x04]);
    assert_eq!(pressed_in(&a, &a), []);
    assert_eq!(pressed_in(&a, &NONE), []);
}

#[test]
fn a_second_key_while_the_first_is_held_is_pressed_alone() {
    let a = report(0, &[0x04]);
    let a_and_b = report(0, &[0x04, 0x05]);
    assert_eq!(pressed_in(&a, &a_and_b), [0x05]);
    // Letting go of the first moves the second into the first slot, which isn't a press.
    assert_eq!(pressed_in(&a_and_b, &report(0, &[0x05])), []);
}

#[test]
fn too_many_keys_held_presses_nothing() {
    assert_eq!(pressed_in(&NONE, &report(0, &[0x01; 6])), []);
}

#[test]
fn letters_with_and_without_either_shift() {
    assert_eq!(ascii(0x04, 0), Some(b'a'));
    assert_eq!(ascii(0x1D, 0), Some(b'z'));
    assert_eq!(ascii(0x04, LEFT_SHIFT), Some(b'A'));
    assert_eq!(ascii(0x1D, RIGHT_SHIFT), Some(b'Z'));
    assert_eq!(ascii(0x04, LEFT_CONTROL), Some(b'a'));
}

#[test]
fn the_digit_row() {
    assert_eq!(ascii(0x1E, 0), Some(b'1'));
    assert_eq!(ascii(0x26, 0), Some(b'9'));
    assert_eq!(ascii(0x27, 0), Some(b'0'));
    assert_eq!(ascii(0x1E, LEFT_SHIFT), Some(b'!'));
    assert_eq!(ascii(0x27, LEFT_SHIFT), Some(b')'));
}

#[test]
fn punctuation_as_seen_on_the_dongles() {
    // The keys typed on 2026-12-01 that printed only as usages.
    assert_eq!(ascii(0x2F, 0), Some(b'['));
    assert_eq!(ascii(0x30, 0), Some(b']'));
    assert_eq!(ascii(0x33, 0), Some(b';'));
    assert_eq!(ascii(0x34, 0), Some(b'\''));
    assert_eq!(ascii(0x37, 0), Some(b'.'));
    assert_eq!(ascii(0x38, 0), Some(b'/'));
    assert_eq!(ascii(0x2D, LEFT_SHIFT), Some(b'_'));
    assert_eq!(ascii(0x38, LEFT_SHIFT), Some(b'?'));
    assert_eq!(ascii(0x34, LEFT_SHIFT), Some(b'"'));
}

#[test]
fn space_enter_tab_and_backspace() {
    assert_eq!(ascii(0x2C, 0), Some(b' '));
    assert_eq!(ascii(0x28, 0), Some(b'\n'));
    assert_eq!(ascii(0x2B, 0), Some(b'\t'));
    assert_eq!(ascii(0x2A, 0), Some(0x08));
}

#[test]
fn keys_that_type_nothing() {
    // Escape, the non-US hash, Caps Lock, an arrow, and past the end of the table.
    for usage in [0x29, 0x32, 0x39, 0x4F, 0x03, 0x39] {
        assert_eq!(ascii(usage, 0), None, "usage {usage:#04x}");
    }
}

#[test]
fn letting_go_of_one_of_six_keys_presses_nothing() {
    let six = report(0, &[0x04, 0x05, 0x06, 0x07, 0x08, 0x09]);
    let five = report(0, &[0x04, 0x05, 0x06, 0x07, 0x08]);
    assert_eq!(pressed_in(&six, &five), []);
}

#[test]
fn keys_that_do_something_are_told_apart_from_typing() {
    let cases = [
        (0x28, Key::Enter),
        (0x29, Key::Escape),
        (0x2A, Key::Backspace),
        (0x2B, Key::Tab),
        (0x4C, Key::Delete),
        (0x52, Key::Up),
        (0x51, Key::Down),
        (0x50, Key::Left),
        (0x4F, Key::Right),
        (0x4B, Key::PageUp),
        (0x4E, Key::PageDown),
        (0x4A, Key::Home),
        (0x4D, Key::End),
        (0x3E, Key::F5),
        (0x49, Key::Insert),
        (0x3B, Key::F2),
        (0x3C, Key::F3),
    ];
    for (usage, expected) in cases {
        assert_eq!(key(usage, 0), Some(expected), "usage {usage:#04x}");
    }
}

#[test]
fn keys_that_type_are_characters_with_shift_taken_into_account() {
    assert_eq!(key(0x04, 0), Some(Key::Char(b'a')));
    assert_eq!(key(0x04, LEFT_SHIFT), Some(Key::Char(b'A')));
    assert_eq!(key(0x2C, 0), Some(Key::Char(b' ')));
    // Caps Lock and F1 are neither.
    assert_eq!(key(0x39, 0), None);
    assert_eq!(key(0x3A, 0), None);
}

#[test]
fn bytes_typed_over_serial_are_keys_too() {
    assert_eq!(Key::from_byte(b'\r'), Some(Key::Enter));
    assert_eq!(Key::from_byte(b'\n'), Some(Key::Enter));
    assert_eq!(Key::from_byte(0x1B), Some(Key::Escape));
    assert_eq!(Key::from_byte(0x08), Some(Key::Backspace));
    assert_eq!(Key::from_byte(0x7F), Some(Key::Backspace));
    assert_eq!(Key::from_byte(b'\t'), Some(Key::Tab));
    assert_eq!(Key::from_byte(b' '), Some(Key::Char(b' ')));
    assert_eq!(Key::from_byte(b'~'), Some(Key::Char(b'~')));
    assert_eq!(Key::from_byte(0x00), None);
    assert_eq!(Key::from_byte(0x80), None);
}
