//! Levels with memory: each case's bytes at `DATA_ADDRESS`, handed to the program and read
//! back, checked against what they should end as, and shown when a case fails.

use den::Registers;
use levels::{Data, Ran, Verdict, DATA_ADDRESS};

mod common;
use common::{check_memory, finished_with, said};

fn passes(name: &str, program: impl Fn(&mut Registers, &mut Data) -> Ran) {
    let failed = check_memory(name, program);
    assert_eq!(failed.verdict(), Some(Verdict::Passed), "{name}: {}", said(&failed));
}

fn hints(name: &str, program: impl Fn(&mut Registers, &mut Data) -> Ran, hint: &str) {
    let failed = check_memory(name, program);
    assert!(said(&failed).contains(hint), "{name}, wanting {hint:?}: {:?}", said(&failed));
}

/// The list's length, from x1, as the levels give it.
fn length(registers: &Registers) -> usize {
    registers.x[1] as usize
}

#[test]
fn every_case_points_x0_at_its_bytes() {
    let check = check_memory("reverse", finished_with(|_, _| {}));
    for place in 0..check.progress().1 {
        assert_eq!(check.result(place).unwrap().inputs[0], DATA_ADDRESS);
    }
}

#[test]
fn reverse_passes_reversing_the_bytes_and_nothing_else() {
    passes("reverse", finished_with(|r, data| data[..length(r)].reverse()));
}

#[test]
fn reverse_knows_touching_bytes_past_the_list() {
    hints("reverse", finished_with(|r, data| data[..length(r) + 1].reverse()), "past the end");
}

#[test]
fn a_failed_case_keeps_its_bytes_as_they_went_in_should_be_and_came_out() {
    let failed = check_memory("reverse", finished_with(|_, _| {}));
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    let case = failed.result(shown).unwrap();
    let memory = case.memory.expect("memory");
    assert_eq!(memory.started, memory.ended, "doing nothing changes nothing");
    let wanted = memory.wanted.expect("reverse writes memory");
    let n = case.inputs[1] as usize;
    assert!(wanted[..n].iter().eq(memory.started[..n].iter().rev()));
}

#[test]
fn reverse_knows_writing_over_the_front_before_saving_it() {
    // Copying each back byte to the front, then each front byte to the back, as the mock-up's
    // program did, loses the front half.
    hints(
        "reverse",
        finished_with(|r, data| {
            let n = length(r);
            for i in 0..n {
                data[i] = data[n - 1 - i];
            }
        }),
        "Save",
    );
}

#[test]
fn reverse_says_how_many_bytes_came_out_wrong() {
    let failed = check_memory("reverse", finished_with(|r, data| data[..length(r)].reverse()));
    assert_eq!(failed.verdict(), Some(Verdict::Passed));
    let failed = check_memory("reverse", finished_with(|_, data| data[0] ^= 1));
    let mut text = String::new();
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    levels::describe(failed.level(), failed.result(shown).unwrap(), &mut text).unwrap();
    assert!(text.contains("came out different"), "{text}");
}

#[test]
fn sum_list_passes_adding_the_bytes_and_shows_them_but_wants_nothing_of_them() {
    passes("sum-list", finished_with(|r, data| r.x[0] = data[..length(r)].iter().map(|&byte| u64::from(byte)).sum()));
    let failed = check_memory("sum-list", finished_with(|_, _| {}));
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    let memory = failed.result(shown).unwrap().memory.expect("its list");
    assert_eq!(memory.wanted, None);
}

#[test]
fn sum_list_knows_one_byte_too_few_and_adding_the_address() {
    hints("sum-list", finished_with(|r, data| r.x[0] = data[..length(r).saturating_sub(1)].iter().map(|&byte| u64::from(byte)).sum()), "last byte");
    hints("sum-list", finished_with(|r, data| r.x[0] = data[..length(r)].iter().map(|&byte| u64::from(byte)).sum::<u64>() + DATA_ADDRESS), "address");
}

#[test]
fn an_edge_case_starts_with_its_own_bytes() {
    let check = check_memory("reverse", finished_with(|_, _| {}));
    let first = check.result(0).unwrap().memory.unwrap().started;
    assert_eq!(first[..8], [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(Some(first), check.level().first_case().unwrap().data, "stepping through starts the same");
}

#[test]
fn the_address_is_described_in_hex() {
    let failed = check_memory("reverse", finished_with(|_, _| {}));
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    let mut text = String::new();
    levels::describe(failed.level(), failed.result(shown).unwrap(), &mut text).unwrap();
    assert!(text.contains("x0 = 0x8000"), "{text}");
}
