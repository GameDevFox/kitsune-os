//! Checking programs against the levels after `add`: each one's right answer passes, and its
//! foreseen mistakes fail with their own hints. Programs are stood in for by Rust functions,
//! as in `common`.

use den::Registers;
use levels::{Ran, Verdict};

mod common;
use common::{check, finished, said};

fn passes(name: &str, program: impl Fn(&mut Registers) -> Ran) {
    let failed = check(name, program);
    assert_eq!(failed.verdict(), Some(Verdict::Passed), "{name}: {}", said(&failed));
}

#[test]
fn sub_passes_with_the_registers_in_order_and_wraps_below_zero() {
    passes("sub", finished(|r| r.x[0] = r.x[0].wrapping_sub(r.x[1])));
    let failed = check("sub", finished(|r| r.x[0] = r.x[1].wrapping_sub(r.x[0])));
    assert!(said(&failed).contains("wrong way round"), "{}", said(&failed));
    let failed = check("sub", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1])));
    assert!(said(&failed).contains("added"), "{}", said(&failed));
}

#[test]
fn sub_with_saturation_fails_on_the_case_below_zero() {
    // Stopping at 0 is a reasonable guess the edge case is there to catch.
    let failed = check("sub", finished(|r| r.x[0] = r.x[0].saturating_sub(r.x[1])));
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    assert_eq!(failed.result(shown).unwrap().inputs[..2], [3, 5]);
}

#[test]
fn mul_passes_and_knows_adding_and_squaring() {
    passes("mul", finished(|r| r.x[0] = r.x[0].wrapping_mul(r.x[1])));
    let failed = check("mul", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1])));
    assert!(said(&failed).contains("added, not multiplied"), "{}", said(&failed));
    let failed = check("mul", finished(|r| r.x[0] = r.x[1].wrapping_mul(r.x[1])));
    assert!(said(&failed).contains("by itself"), "{}", said(&failed));
}

#[test]
fn larger_passes_unsigned_and_catches_a_signed_compare() {
    passes("larger", finished(|r| r.x[0] = r.x[0].max(r.x[1])));
    let failed = check("larger", finished(|r| r.x[0] = (r.x[0] as i64).max(r.x[1] as i64) as u64));
    assert!(said(&failed).contains("signed"), "{}", said(&failed));
    let failed = check("larger", finished(|r| r.x[0] = r.x[0].min(r.x[1])));
    assert!(said(&failed).contains("smaller"), "{}", said(&failed));
}

/// A loop as a learner might write it: `checks_first` is whether it tests for 0 before going
/// round, and `extra` how many more or fewer rounds than x0 it goes, as a mistake would.
fn summing(checks_first: bool, extra: i64) -> impl Fn(&mut Registers) -> Ran {
    move |r| {
        let rounds = (r.x[0] as i64 + extra).max(0) as u64;
        if r.x[0] == 0 && !checks_first {
            return Ran::TooLong;
        }
        r.x[0] = (1..=rounds).sum();
        Ran::Finished(*r)
    }
}

#[test]
fn sum_passes_checking_first_and_catches_a_loop_that_never_ends_on_0() {
    passes("sum", summing(true, 0));
    let failed = check("sum", summing(false, 0));
    assert!(said(&failed).contains("cbz"), "{}", said(&failed));
}

#[test]
fn a_loop_that_never_ends_whatever_x0_is_gets_the_shared_hint_not_the_one_for_0() {
    let failed = check("sum", |_| Ran::TooLong);
    assert!(said(&failed).contains("never finished"), "{}", said(&failed));
}

#[test]
fn sum_knows_one_round_short_or_over() {
    let failed = check("sum", summing(true, -1));
    assert!(said(&failed).contains("too soon"), "{}", said(&failed));
    let failed = check("sum", summing(true, 1));
    assert!(said(&failed).contains("too often"), "{}", said(&failed));
}

#[test]
fn bits_passes_and_knows_zeros_and_a_missed_top_bit() {
    passes("bits", finished(|r| r.x[0] = u64::from(r.x[0].count_ones())));
    let failed = check("bits", finished(|r| r.x[0] = u64::from(r.x[0].count_zeros())));
    assert!(said(&failed).contains("are 0"), "{}", said(&failed));
    let failed = check("bits", finished(|r| r.x[0] = u64::from((r.x[0] & !(1 << 63)).count_ones())));
    assert!(said(&failed).contains("bit 63"), "{}", said(&failed));
}

#[test]
fn every_title_fits_before_the_sets() {
    for level in levels::LEVELS {
        assert!(level.title().len() <= levels::TITLE_COLUMNS, "{} is {} columns", level.title(), level.title().len());
    }
}

#[test]
fn every_goal_fits_beside_the_program() {
    for level in levels::LEVELS {
        let levels::Activity::Code(code) = level else { continue };
        assert!(code.goal.len() <= levels::GOAL_COLUMNS, "{}'s goal is {} columns", code.name, code.goal.len());
    }
}

#[test]
fn every_level_fails_doing_nothing() {
    for level in levels::LEVELS {
        let levels::Activity::Code(code) = level else { continue };
        let failed = check(code.name, finished(|_| {}));
        assert!(matches!(failed.verdict(), Some(Verdict::Failed { .. })), "{} passes doing nothing", code.name);
    }
}
