//! Aki's coaching, from the number as it stands: the lesson "Entering numbers".

use actions::number::Number;
use actions::Action;
use levels::coach::{coach, write_button, write_coaching, Coaching, Mode, Wrong};

const FIELD: u64 = 0xffff;

fn after(presses: &[Action]) -> Number {
    let mut number = Number::new(FIELD, false);
    for &press in presses {
        number.act(press, |_| true);
    }
    number
}

fn digit(value: u8) -> Action {
    Action::Char(b"0123456789abcdef"[usize::from(value)])
}

const MORE: Action = Action::MoreDigits;

#[test]
fn hex_is_coached_a_digit_at_a_time_then_rb() {
    let target = 0x2a;
    assert_eq!(coach(target, Mode::Hex, &after(&[])), Coaching::Digit(2));
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(2)])), Coaching::Digit(0xa));
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(2), digit(0xa)])), Coaching::Finish);
}

#[test]
fn a_one_digit_target_is_one_press() {
    assert_eq!(coach(7, Mode::Hex, &after(&[])), Coaching::Digit(7));
    assert_eq!(coach(7, Mode::Hex, &after(&[digit(7)])), Coaching::Finish);
}

#[test]
fn a_wrong_hex_digit_is_erased_and_then_coaching_goes_on() {
    let target = 0x3f7;
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(3), digit(0xe)])), Coaching::Erase(Wrong::Digit));
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(0)])), Coaching::Erase(Wrong::Digit), "a leading 0 isn't the target's");
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(3), digit(0xe), Action::Back])), Coaching::Digit(0xf));
    assert_eq!(coach(target, Mode::Hex, &after(&[digit(3), digit(0xf), digit(7), digit(1)])), Coaching::Erase(Wrong::Digit), "one too many");
}

#[test]
fn the_other_mode_is_undone() {
    assert_eq!(coach(0x2a, Mode::Hex, &after(&[MORE])), Coaching::LessRoom);
    assert_eq!(coach(0x2a, Mode::Hex, &after(&[MORE, digit(2)])), Coaching::Erase(Wrong::Mode));
    assert_eq!(coach(42, Mode::Decimal, &after(&[])), Coaching::MoreRoom);
    assert_eq!(coach(42, Mode::Decimal, &after(&[digit(2)])), Coaching::Erase(Wrong::Mode));
}

/// The user's example: 1,000 is 768, then 992, then 1,000, in three places.
#[test]
fn decimal_makes_room_then_takes_the_biggest_that_isnt_past() {
    let target = 1000;
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE])), Coaching::MoreRoom);
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE, MORE])), Coaching::LessRoom);
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE])), Coaching::Digit(3));
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE, digit(3)])), Coaching::Digit(0xe));
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE, digit(3), digit(0xe)])), Coaching::Digit(8));
    assert_eq!(coach(42, Mode::Decimal, &after(&[MORE])), Coaching::Digit(2), "two places at least");
}

#[test]
fn a_decimal_digit_past_or_short_is_erased() {
    let target = 1000;
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE, digit(4)])), Coaching::Erase(Wrong::Past));
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, MORE, digit(2)])), Coaching::Erase(Wrong::Short));
    assert_eq!(coach(target, Mode::Decimal, &after(&[MORE, digit(3)])), Coaching::Erase(Wrong::Room));
}

/// Under 16 still takes the two places decimal starts with, rather than one too many.
#[test]
fn a_small_decimal_target_takes_two_places() {
    assert_eq!(coach(7, Mode::Decimal, &after(&[MORE])), Coaching::Digit(0));
}

/// 768 is all in after one press, in three places: the zeros needn't be pressed.
#[test]
fn a_decimal_target_reached_early_can_be_finished() {
    assert_eq!(coach(0x300, Mode::Decimal, &after(&[MORE, MORE, digit(3)])), Coaching::Finish);
}

/// The coaching names the very button that gives each digit.
#[test]
fn each_digits_button_is_named_as_the_chart_has_it() {
    let named: Vec<String> = (0..16)
        .map(|value| {
            let mut out = String::new();
            write_button(value, &mut out).unwrap();
            out
        })
        .collect();
    let expected = [
        "press {A}", "press {B}", "press {X}", "press {Y}", "press {Down}", "press {Right}", "press {Left}", "press {Up}", "flick {RS} down", "flick {RS} right", "flick {RS} left", "flick {RS} up", "flick {LS} down", "flick {LS} right", "flick {LS} left", "flick {LS} up",
    ];
    assert_eq!(named, expected);
}

#[test]
fn she_says_the_totals_and_the_numbers_as_entered() {
    let say = |target, mode, number: &Number| {
        let mut out = String::new();
        write_coaching(coach(target, mode, number), target, mode, number, &mut out).unwrap();
        out
    };
    assert_eq!(say(1000, Mode::Decimal, &after(&[MORE, MORE])), "The biggest that isn't past 1,000 is 768: press {Y}.");
    assert_eq!(say(0x2a, Mode::Hex, &after(&[digit(2), digit(0xb)])), "Oops, that's 0x2b. {LB} erases the last digit.");
    assert_eq!(say(0x2a, Mode::Hex, &after(&[])), "First, 2: press {X}.");
    assert_eq!(say(1000, Mode::Decimal, &after(&[MORE])), "1,000 needs 3 places: {RT} makes one more.");
}
