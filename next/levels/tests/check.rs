//! Checking programs against `add`, with each program stood in for by a Rust function that
//! does to the registers what its instructions would.

use den::{Registers, Stopped, Why};
use levels::{by_name, Check, Ran, Results, Seeded, Verdict};

mod common;
use common::{check, finished, said};

#[test]
fn the_right_program_passes_every_case() {
    let check = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1])));
    assert_eq!(check.verdict(), Some(Verdict::Passed));
    assert_eq!(check.progress(), (14, 14), "4 edge cases, then 10 random ones");
}

#[test]
fn a_hard_coded_answer_fails_on_the_first_edge_case() {
    let check = check("add", finished(|r| r.x[0] = 12));
    assert!(matches!(check.verdict(), Some(Verdict::Failed { shown: 0, .. })));
    assert_eq!(check.result(0).unwrap().inputs[..2], [0, 0]);
}

#[test]
fn every_case_runs_even_after_a_failure() {
    let check = check("add", finished(|r| r.x[0] = 12));
    assert_eq!(check.progress(), (14, 14));
}

#[test]
fn adding_a_register_to_itself_is_its_own_pitfall() {
    let check = check("add", finished(|r| r.x[0] = r.x[1].wrapping_mul(2)));
    assert!(matches!(check.verdict(), Some(Verdict::Failed { shown: 1, .. })), "0 + 0 happens to pass");
    assert!(said(&check).contains("to itself"));
}

#[test]
fn the_answer_in_another_register_says_which() {
    let check = check("add", finished(|r| r.x[2] = r.x[0].wrapping_add(r.x[1])));
    assert_eq!(said(&check), "You've got the answer, but it's in x2. I'm looking in x0!");
}

#[test]
fn doing_nothing_says_x0_did_not_change() {
    let check = check("add", finished(|_| {}));
    assert!(said(&check).contains("didn't change"));
}

#[test]
fn off_by_one_every_time_says_so() {
    let over = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1]).wrapping_add(1)));
    assert!(said(&over).contains("one away"));
    let under = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1]).wrapping_sub(1)));
    assert!(said(&under).contains("one away"), "one under as well as one over");
}

#[test]
fn never_finishing_and_crashing_say_so() {
    assert!(said(&check("add", |_| Ran::TooLong)).contains("never finished"));
    let crash = Stopped { why: Why::Read { address: 0x10 }, row: Some(0) };
    assert!(said(&check("add", move |r| Ran::Crashed(crash, *r))).contains("stopped partway"));
}

#[test]
fn a_mistake_only_some_inputs_show_still_gets_its_hint() {
    // Off by one only when x1 is odd: every failure is still one away.
    let check = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1]).wrapping_add(r.x[1] & 1)));
    assert!(matches!(check.verdict(), Some(Verdict::Failed { .. })));
    assert!(said(&check).contains("one away"));
}

#[test]
fn a_wrong_answer_no_pitfall_explains_gets_none() {
    let check = check("add", finished(|r| r.x[0] = r.x[0].wrapping_mul(3).wrapping_add(5)));
    assert!(matches!(check.verdict(), Some(Verdict::Failed { pitfall: None, .. })));
}

#[test]
fn a_seeded_check_draws_the_same_cases_every_time() {
    let first = Check::new(by_name("add").unwrap(), &mut Seeded::new(7));
    let again = Check::new(by_name("add").unwrap(), &mut Seeded::new(7));
    assert_eq!(first.next(), again.next());
    let inputs = |check: &mut Check| (0..14).map(|_| { let i = check.next().unwrap(); check.record(Ran::TooLong); i }).collect::<Vec<_>>();
    let (mut a, mut b) = (first, again);
    assert_eq!(inputs(&mut a), inputs(&mut b));
}

/// A level's own pitfall that always applies, to see it beat a shared one.
static ALWAYS: levels::Level = levels::Level {
    name: "always",
    title: "",
    goal: "",
    lines: &[],
    input_count: 0,
    starting: &[],
    compared: &[0],
    edge_cases: &[[1, 2, 0, 0, 0, 0, 0, 0]],
    random_cases: 0,
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: None,
    inputs: |_| [0; levels::INPUT_REGISTERS],
    answer: |inputs| [inputs[0] + inputs[1], 0, 0, 0],
    pitfalls: &[levels::Pitfall { eyes: protocol::Eyes::Open, mouth: protocol::Mouth::Open, applies: |_| true, says: |_, out| out.write_str("the level's own") }],
};

#[test]
fn a_levels_own_pitfall_comes_before_a_shared_one() {
    let mut check = Check::new(&ALWAYS, &mut Seeded::new(1));
    let mut registers = Registers::start(1);
    registers.x[0] = 4; // 1 + 2, off by one, which a shared pitfall explains too
    check.next().unwrap();
    check.record(Ran::Finished(registers));
    assert_eq!(said(&check), "the level's own");
}

#[test]
fn with_no_failures_no_failure_test_holds() {
    let check = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1])));
    let cases: Vec<_> = (0..check.progress().0).map(|place| check.result(place).copied()).collect();
    assert!(!Results { level: check.level(), cases: &cases }.every_failure(|_| true));
}

fn described(check: &Check) -> String {
    let Some(Verdict::Failed { shown, .. }) = check.verdict() else { return String::new() };
    let mut text = String::new();
    levels::describe(check.level(), check.result(shown).unwrap(), &mut text).unwrap();
    text
}

#[test]
fn a_failed_case_says_what_went_in_and_what_came_out() {
    let ran = check("add", finished(|r| r.x[0] = r.x[0].wrapping_add(r.x[1]).wrapping_add(1)));
    assert_eq!(described(&ran), "With x0 = 0 and x1 = 0, I wanted x0 = 0, but got x0 = 1.");
    let ran = check("add", |_| Ran::TooLong);
    assert_eq!(described(&ran), "With x0 = 0 and x1 = 0, I wanted x0 = 0, but it was still going when I stopped it.");
    let ran = check("add", |r| Ran::Crashed(Stopped { why: Why::NotAllowed, row: Some(0) }, *r));
    assert_eq!(described(&ran), "With x0 = 0 and x1 = 0, I wanted x0 = 0, but it stopped partway. Programs can't use the instruction at 0000.");
}
