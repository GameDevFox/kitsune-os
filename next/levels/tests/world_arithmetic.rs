//! The Arithmetic world's levels after `mul`: dividing with a remainder, and negating.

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

#[test]
fn divide_passes_with_the_quotient_in_x0_and_the_remainder_in_x1() {
    passes("divide", finished(|r| (r.x[0], r.x[1]) = (r.x[0] / r.x[1], r.x[0] % r.x[1])));
}

#[test]
fn divide_knows_the_two_answers_swapped() {
    hints("divide", finished(|r| (r.x[0], r.x[1]) = (r.x[0] % r.x[1], r.x[0] / r.x[1])), "swapped");
}

#[test]
fn divide_knows_msub_the_wrong_way_round() {
    // msub's last register is the one taken from: this takes x0 from the product instead.
    hints("divide", finished(|r| (r.x[0], r.x[1]) = (r.x[0] / r.x[1], (r.x[0] / r.x[1] * r.x[1]).wrapping_sub(r.x[0]))), "msub");
}

#[test]
fn divide_without_the_remainder_is_told_it_needs_one() {
    hints("divide", finished(|r| r.x[0] /= r.x[1]), "remainder");
}

#[test]
fn negate_passes_and_knows_mvn() {
    passes("negate", finished(|r| r.x[0] = r.x[0].wrapping_neg()));
    hints("negate", finished(|r| r.x[0] = !r.x[0]), "mvn");
}
