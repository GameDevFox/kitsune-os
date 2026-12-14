//! Checking programs against `movz`, "Put 42 in x0", which has one case: x0 starts at a fixed
//! value that isn't 42, so doing nothing fails.

use levels::Verdict;

mod common;
use common::{check, finished, said};

const ANSWER: u64 = 42;
/// 42 read as hex, which `#0x42` gives.
const AS_HEX: u64 = 0x42;
const HALFWORD_BITS: u32 = 16;

#[test]
fn putting_42_in_x0_passes_its_one_case() {
    let check = check("movz", finished(|r| r.x[0] = ANSWER));
    assert_eq!(check.verdict(), Some(Verdict::Passed));
    assert_eq!(check.progress(), (1, 1));
}

#[test]
fn doing_nothing_fails() {
    let check = check("movz", finished(|_| {}));
    assert!(matches!(check.verdict(), Some(Verdict::Failed { .. })));
}

#[test]
fn hex_0x42_is_the_hex_slip() {
    let check = check("movz", finished(|r| r.x[0] = AS_HEX));
    assert!(said(&check).contains("0x"), "{}", said(&check));
}

#[test]
fn a_shifted_42_says_by_how_much() {
    for shifts in 1..4 {
        let by = HALFWORD_BITS * shifts;
        let check = check("movz", finished(move |r| r.x[0] = ANSWER << by));
        assert!(said(&check).contains(&format!("{by} bits")), "{by}: {}", said(&check));
    }
}

#[test]
fn the_answer_in_another_register_says_which_from_one_case() {
    let check = check("movz", finished(|r| r.x[3] = ANSWER));
    assert_eq!(said(&check), "You've got the answer, but it's in x3. I'm looking in x0!");
}

#[test]
fn it_comes_first_of_the_code_before_add_and_after_the_lessons() {
    let names: Vec<_> = levels::LEVELS.iter().map(|level| level.name()).collect();
    assert_eq!(names[..7], ["hex", "numbers", "words", "binary", "negative", "movz", "add"]);
}
