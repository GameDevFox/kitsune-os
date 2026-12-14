//! The Loops world's levels after `bits`: powers, Euclid's greatest common divisor, Fibonacci
//! and Collatz.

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

fn power(base: u64, exponent: u64) -> u64 {
    base.wrapping_pow(exponent as u32)
}

#[test]
fn power_passes_and_knows_multiplying_once_a_power_of_0_and_rounds_off_by_one() {
    passes("power", finished(|r| r.x[0] = power(r.x[0], r.x[1])));
    hints("power", finished(|r| r.x[0] = r.x[0].wrapping_mul(r.x[1])), "multiplied them");
    hints("power", finished(|r| r.x[0] = power(r.x[0], r.x[1].max(1))), "to the power 0");
    hints("power", finished(|r| r.x[0] = power(r.x[0], r.x[1] + 1)), "too often");
    hints("power", finished(|r| r.x[0] = power(r.x[0], r.x[1].saturating_sub(1))), "too few");
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[test]
fn gcd_passes_and_knows_the_last_remainder_and_the_smaller_number() {
    passes("gcd", finished(|r| r.x[0] = gcd(r.x[0], r.x[1])));
    hints("gcd", finished(|r| r.x[0] = 0), "last remainder");
    hints("gcd", finished(|r| r.x[0] = r.x[0].min(r.x[1])), "smaller");
}

fn fibonacci(n: u64) -> u64 {
    let (mut a, mut b) = (0u64, 1u64);
    for _ in 0..n {
        (a, b) = (b, a.wrapping_add(b));
    }
    a
}

#[test]
fn fibonacci_passes_and_knows_one_place_off_and_0_never_ending() {
    passes("fibonacci", finished(|r| r.x[0] = fibonacci(r.x[0])));
    hints("fibonacci", finished(|r| r.x[0] = fibonacci(r.x[0] + 1)), "one place");
    hints("fibonacci", |r| if r.x[0] == 0 { Ran::TooLong } else { r.x[0] = fibonacci(r.x[0]); Ran::Finished(*r) }, "cbz");
}

fn collatz(mut n: u64) -> u64 {
    let mut steps = 0;
    while n != 1 {
        n = if n.is_multiple_of(2) { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

#[test]
fn collatz_passes_and_knows_a_step_too_many_and_1_going_round() {
    passes("collatz", finished(|r| r.x[0] = collatz(r.x[0])));
    hints("collatz", finished(|r| r.x[0] = collatz(r.x[0]) + 1), "one step too many");
    hints("collatz", finished(|r| r.x[0] = collatz(r.x[0]).saturating_sub(1)), "one step too few");
    // Checking for 1 only after a step goes 1, 4, 2, 1: three steps for 1.
    hints("collatz", finished(|r| r.x[0] = if r.x[0] == 1 { 3 } else { collatz(r.x[0]) }), "already 1");
}
