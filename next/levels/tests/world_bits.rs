//! The Bits world's levels: shifts, masks, and swapping with eor.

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
fn shifts_passes_shifting_left_3_and_right_2() {
    passes("shifts", finished(|r| (r.x[0], r.x[1]) = (r.x[0] << 3, r.x[1] >> 2)));
}

#[test]
fn shifts_knows_the_wrong_way_shifting_by_the_number_and_a_signed_shift() {
    hints("shifts", finished(|r| (r.x[0], r.x[1]) = (r.x[0] >> 3, r.x[1] << 2)), "wrong way");
    hints("shifts", finished(|r| (r.x[0], r.x[1]) = (r.x[0] << 8, r.x[1] >> 4)), "doublings");
    hints("shifts", finished(|r| (r.x[0], r.x[1]) = (r.x[0] << 3, ((r.x[1] as i64) >> 2) as u64)), "asr");
}

#[test]
fn masks_passes_with_and_then_orr() {
    passes("masks", finished(|r| (r.x[0], r.x[1]) = (r.x[0] & 0xf, r.x[1] | 1)));
}

#[test]
fn masks_knows_the_digit_cleared_a_byte_kept_and_adding_1() {
    hints("masks", finished(|r| (r.x[0], r.x[1]) = (r.x[0] & !0xf, r.x[1] | 1)), "cleared");
    hints("masks", finished(|r| (r.x[0], r.x[1]) = (r.x[0] & 0xff, r.x[1] | 1)), "byte");
    hints("masks", finished(|r| (r.x[0], r.x[1]) = (r.x[0] & 0xf, r.x[1] + 1)), "carries");
}

#[test]
fn swap_passes_and_knows_one_copy_writing_over_the_other() {
    passes("swap", finished(|r| r.x.swap(0, 1)));
    hints("swap", finished(|r| r.x[0] = r.x[1]), "wrote over");
}
