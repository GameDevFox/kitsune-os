//! What the editor's own tests, in `digits.rs` and `jump.rs` there, can't reach.

use actions::number::{Number, Step};
use actions::Action;

#[test]
fn theres_always_room_for_a_digit() {
    let mut out = String::new();
    Number::new(0, false).write(&mut out).unwrap();
    assert_eq!(out, "0x_");
}

#[test]
fn only_a_digit_finishes_it_by_itself() {
    let below_zero = |value: Option<i64>| value.is_some_and(|value| value < 0);
    let mut number = Number::new(0xf, true);
    assert_eq!(number.act(Action::Char(b'f'), below_zero), Step::Changed);
    // Full, and now it fits, but the sign could still be changed back.
    assert_eq!(number.act(Action::Char(b'-'), below_zero), Step::Changed);
    assert_eq!(number.act(Action::Confirm, below_zero), Step::Finished);
    assert_eq!(number.value(), Some(-0xf));
}

/// A number with room for `largest`, after `actions`, as shown, and what the last one did.
fn after(largest: u64, signed: bool, actions: &[Action]) -> (String, Step) {
    let mut number = Number::new(largest, signed);
    let mut step = Step::Unchanged;
    for &action in actions {
        step = number.act(action, |_| true);
    }
    let mut out = String::new();
    number.write(&mut out).unwrap();
    (out, step)
}

const F: Action = Action::Char(b'f');
const ONE: Action = Action::Char(b'1');

/// Past 32 bits, as `adrp` reaches 4 GB, and a Pi's memory goes beyond.
#[test]
fn a_number_can_go_past_32_bits() {
    let zeros = [Action::Char(b'0'); 8];
    let entered: Vec<_> = [ONE].into_iter().chain(zeros).collect();
    assert_eq!(after(1 << 32, false, &entered), ("0x100000000".into(), Step::Finished));
}

#[test]
fn raising_and_lowering_carry() {
    assert_eq!(after(0xffff, false, &[ONE, Action::Up]), ("0x___2".into(), Step::Changed));
    assert_eq!(after(0xffff, false, &[F, Action::Up]), ("0x__10".into(), Step::Changed));
    // The digits entered stay, as 0x0f.
    assert_eq!(after(0xffff, false, &[ONE, Action::Char(b'0'), Action::Down]), ("0x__0f".into(), Step::Changed));
    // Into the last digit isn't finishing.
    assert_eq!(after(0xff, false, &[F, Action::Up]), ("0x10".into(), Step::Changed));
    // Past 32 bits.
    assert_eq!(after(1 << 32, false, &[F, F, F, F, F, F, F, F, Action::Up]), ("0x100000000".into(), Step::Changed));
}

#[test]
fn raising_and_lowering_stop_at_the_ends() {
    assert_eq!(after(0xffff, false, &[Action::Up]), ("0x____".into(), Step::Unchanged));
    assert_eq!(after(0xffff, false, &[Action::Char(b'0'), Action::Down]), ("0x___0".into(), Step::Unchanged));
    // Full, and kept open by not fitting.
    let mut full = Number::new(0xf, false);
    full.act(F, |_| false);
    assert_eq!((full.act(Action::Up, |_| false), full.value()), (Step::Unchanged, Some(0xf)));
}

#[test]
fn raising_and_lowering_go_through_zero_where_theres_a_sign() {
    let minus = Action::Char(b'-');
    assert_eq!(after(0xff, true, &[ONE, Action::Down, Action::Down]).0, "-0x_1");
    assert_eq!(after(0xff, true, &[Action::Char(b'4'), minus, Action::Up]).0, "-0x_3");
    assert_eq!(after(0xff, true, &[ONE, minus, Action::Up]).0, "0x_0");
}
