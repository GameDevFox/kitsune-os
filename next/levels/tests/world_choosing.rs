//! The Choosing world's levels after `larger`: absolute value, clamping, and a number's sign.

use den::Registers;
use levels::{Ran, Verdict};

mod common;
use common::{check, finished, said};

fn passes(name: &str, program: impl Fn(&mut Registers) -> Ran) {
    let failed = check(name, program);
    assert_eq!(failed.verdict(), Some(Verdict::Passed), "{name}: {}", said(&failed));
}

fn hints(name: &str, program: impl Fn(&mut Registers) -> Ran, hint: &str) {
    let failed = check(name, program);
    assert!(said(&failed).contains(hint), "{name}, wanting {hint:?}: {:?}", said(&failed));
}

fn signed(value: u64) -> i64 {
    value as i64
}

#[test]
fn absolute_passes_and_knows_an_unsigned_compare_and_negating_everything() {
    passes("absolute", finished(|r| r.x[0] = signed(r.x[0]).wrapping_abs() as u64));
    // Unsigned, nothing is below 0, so nothing changes.
    hints("absolute", finished(|_| {}), "unsigned");
    hints("absolute", finished(|r| r.x[0] = r.x[0].wrapping_neg()), "positive");
}

#[test]
fn clamp_passes_and_knows_each_bound_missing_and_the_bounds_swapped() {
    passes("clamp", finished(|r| r.x[0] = r.x[0].clamp(r.x[1], r.x[2])));
    hints("clamp", finished(|r| r.x[0] = r.x[0].max(r.x[1])), "above");
    hints("clamp", finished(|r| r.x[0] = r.x[0].min(r.x[2])), "below");
    hints("clamp", finished(|r| r.x[0] = if r.x[0] < r.x[1] { r.x[2] } else if r.x[0] > r.x[2] { r.x[1] } else { r.x[0] }), "swapped");
}

#[test]
fn sign_passes_and_knows_an_unsigned_compare_and_a_signed_zero() {
    passes("sign", finished(|r| r.x[0] = signed(r.x[0]).signum() as u64));
    hints("sign", finished(|r| r.x[0] = u64::from(r.x[0] != 0)), "unsigned");
    hints("sign", finished(|r| r.x[0] = if signed(r.x[0]) < 0 { u64::MAX } else { 1 }), "0 has no sign");
}
