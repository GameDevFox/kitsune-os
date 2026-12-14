//! Entering a number in decimal, by the totals on the buttons: "Decimal mode" in
//! `docs/vision.md`, with the user's own examples.

use actions::number::{write_decimal, Number, Range, Step};
use actions::Action;

const MORE: Action = Action::MoreDigits;
const FEWER: Action = Action::FewerDigits;

fn digit(value: u8) -> Action {
    Action::Char(b"0123456789abcdef"[usize::from(value)])
}

fn number(lowest: i64, highest: i64, step: i64) -> Number {
    let largest = lowest.unsigned_abs().max(highest.unsigned_abs());
    Number::new(largest, lowest < 0).within(Range { lowest, highest, step })
}

fn after(mut number: Number, actions: &[Action]) -> (Number, Step) {
    let mut step = Step::Unchanged;
    for &action in actions {
        step = number.act(action, |_| true);
    }
    (number, step)
}

fn shown(number: &Number) -> String {
    let mut out = String::new();
    number.write(&mut out).unwrap();
    out
}

/// The labels lit, for each digit, in order.
fn lit(number: &Number) -> Vec<i64> {
    (0..16).filter(|&each| number.possible(each)).map(|each| number.total_if(each)).collect()
}

#[test]
fn the_right_trigger_makes_room_from_two_digits_up_to_what_fits_and_the_left_takes_it_back() {
    let (movz, _) = after(number(0, 0xffff, 1), &[MORE]);
    assert!(movz.is_decimal());
    assert_eq!((shown(&movz), movz.reach()), ("0x__".into(), (0, 255)));
    let (most, step) = after(movz, &[MORE, MORE, MORE]);
    assert_eq!((shown(&most), step), ("0x____".into(), Step::Unchanged), "no more than it can hold");
    let (fewer, _) = after(most, &[FEWER]);
    assert_eq!(shown(&fewer), "0x___");
    let (back, _) = after(fewer, &[FEWER, FEWER]);
    assert!(!back.is_decimal(), "fewer than two is hex again");
}

#[test]
fn room_is_only_made_before_a_digit_and_where_one_digit_isnt_all_it_takes() {
    let (hex, step) = after(number(0, 0xffff, 1), &[digit(3), MORE]);
    assert_eq!((hex.is_decimal(), step), (false, Step::Unchanged));
    let (shift_type, step) = after(number(0, 3, 1), &[MORE]);
    assert_eq!((shift_type.is_decimal(), step), (false, Step::Unchanged));
    let (decimal, step) = after(number(0, 0xffff, 1), &[MORE, MORE, digit(3), MORE, FEWER]);
    assert_eq!((shown(&decimal), step), ("0x3__".into(), Step::Unchanged));
}

/// The user's example: 1000, by the biggest label that isn't past it, place after place.
#[test]
fn a_thousand_is_768_then_992_then_1000() {
    let (start, _) = after(number(0, 0xffff, 1), &[MORE, MORE]);
    assert_eq!(start.reach(), (0, 4095));
    assert_eq!(lit(&start), (0..16).map(|each| each * 256).collect::<Vec<_>>());
    let (second, _) = after(start, &[digit(3)]);
    assert_eq!((shown(&second), second.value()), ("0x3__".into(), Some(768)));
    assert_eq!(lit(&second), (0..16).map(|each| 768 + each * 16).collect::<Vec<_>>());
    let (last, _) = after(second, &[digit(0xe)]);
    assert_eq!(lit(&last), (992..1008).collect::<Vec<_>>());
    let (done, step) = after(last, &[digit(8)]);
    assert_eq!((shown(&done), done.value(), step), ("0x3e8".into(), Some(1000), Step::Finished));
}

/// A load's offset, multiples of 8 up to 32,760: only 992 and 1,000 are lit at the end, and
/// pressing another does nothing.
#[test]
fn what_isnt_a_multiple_is_greyed_and_refused() {
    let (last, _) = after(number(0, 32760, 8), &[MORE, MORE, digit(3), digit(0xe)]);
    assert_eq!(last.reach(), (0, 4088));
    assert_eq!(lit(&last), [992, 1000]);
    let (refused, step) = after(last, &[digit(9)]);
    assert_eq!((shown(&refused), step), ("0x3e_".into(), Step::Unchanged));
}

/// A shift of up to 63, in two digits: only 0, 16, 32 and 48 are lit at first.
#[test]
fn what_would_go_past_the_most_is_greyed() {
    let (start, _) = after(number(0, 63, 1), &[MORE]);
    assert_eq!(start.reach(), (0, 63));
    assert_eq!(lit(&start), [0, 16, 32, 48]);
    let (last, _) = after(start, &[digit(3)]);
    assert_eq!(lit(&last), (48..64).collect::<Vec<_>>());
}

/// A branch's distance: the labels follow the sign, and the ends differ by a step.
#[test]
fn below_zero_the_labels_are_too_and_each_end_is_its_own() {
    const LOWEST: i64 = -(1 << 27);
    const HIGHEST: i64 = (1 << 27) - 4;
    let (positive, _) = after(number(LOWEST, HIGHEST, 4), &[MORE, MORE, MORE, MORE, MORE, MORE]);
    assert_eq!(positive.reach(), (LOWEST, HIGHEST));
    assert_eq!(lit(&positive), (0..8).map(|each| each << 24).collect::<Vec<_>>());
    let (negative, _) = after(positive, &[Action::Char(b'-')]);
    assert_eq!(lit(&negative), (0..9).map(|each| -(each << 24)).collect::<Vec<_>>());
    let (done, _) = after(negative, &[digit(8), digit(0), digit(0), digit(0), digit(0), digit(0), digit(0)]);
    assert_eq!(done.value(), Some(LOWEST));
}

#[test]
fn erasing_takes_the_last_digit_from_the_left_then_gives_up() {
    let (two, _) = after(number(0, 0xffff, 1), &[MORE, MORE, digit(3), digit(0xe)]);
    let (one, step) = after(two, &[Action::Back]);
    assert_eq!((shown(&one), one.value(), step), ("0x3__".into(), Some(768), Step::Changed));
    let (_, step) = after(one, &[Action::Back, Action::Back]);
    assert_eq!(step, Step::GivenUp);
}

#[test]
fn decimal_numbers_have_commas_between_thousands() {
    for (value, expected) in [(0, "0"), (999, "999"), (1000, "1,000"), (-1_048_576, "-1,048,576"), (134_217_724, "134,217,724"), (1_000_005, "1,000,005")] {
        let mut out = String::new();
        write_decimal(value, &mut out).unwrap();
        assert_eq!(out, expected);
    }
}
