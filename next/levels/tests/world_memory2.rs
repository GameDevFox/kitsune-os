//! The second Memory world: copying, filling, the length of a string, and copies whose two
//! ranges overlap, one way, then the other, then either.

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

/// x0, x1 and x2 as a copy's source, destination and count, as places in the data.
fn copy_args(r: &Registers) -> (usize, usize, usize) {
    ((r.x[0] - DATA_ADDRESS) as usize, (r.x[1] - DATA_ADDRESS) as usize, r.x[2] as usize)
}

/// A byte at a time from the front, as a first copy loop does.
fn forwards(r: &mut Registers, data: &mut Data) {
    let (from, to, count) = copy_args(r);
    for i in 0..count {
        data[to + i] = data[from + i];
    }
}

/// A byte at a time from the back.
fn backwards(r: &mut Registers, data: &mut Data) {
    let (from, to, count) = copy_args(r);
    for i in (0..count).rev() {
        data[to + i] = data[from + i];
    }
}

/// As memmove does: whichever way doesn't overwrite bytes before they're read.
fn either(r: &mut Registers, data: &mut Data) {
    let (from, to, count) = copy_args(r);
    data.copy_within(from..from + count, to);
}

#[test]
fn copy_passes_either_way_and_knows_one_byte_short() {
    passes("copy", finished_with(forwards));
    passes("copy", finished_with(backwards));
    hints("copy", finished_with(|r, data| {
        let (from, to, count) = copy_args(r);
        data.copy_within(from..from + count - 1, to);
    }), "last byte");
}

#[test]
fn copying_ahead_of_itself_fails_from_the_front_and_passes_from_the_back() {
    passes("copy-ahead", finished_with(backwards));
    passes("copy-ahead", finished_with(either));
    hints("copy-ahead", finished_with(forwards), "the tail");
}

#[test]
fn copying_behind_itself_fails_from_the_back_and_passes_from_the_front() {
    passes("copy-behind", finished_with(forwards));
    hints("copy-behind", finished_with(backwards), "the head");
}

#[test]
fn copying_either_way_needs_to_look_which_way_it_overlaps() {
    passes("copy-either", finished_with(either));
    hints("copy-either", finished_with(forwards), "which way");
    hints("copy-either", finished_with(backwards), "which way");
}

#[test]
fn fill_passes_and_knows_one_short_and_past_the_end() {
    passes("fill", finished_with(|r, data| data[..r.x[1] as usize].fill(r.x[2] as u8)));
    hints("fill", finished_with(|r, data| data[..r.x[1] as usize - 1].fill(r.x[2] as u8)), "last byte");
    hints("fill", finished_with(|r, data| data[..r.x[1] as usize + 1].fill(r.x[2] as u8)), "past the end");
}

#[test]
fn string_length_passes_and_knows_counting_the_0() {
    passes("strlen", finished_with(|r, data| r.x[0] = data.iter().position(|&byte| byte == 0).unwrap() as u64));
    hints("strlen", finished_with(|r, data| r.x[0] = data.iter().position(|&byte| byte == 0).unwrap() as u64 + 1), "the 0");
}
