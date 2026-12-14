//! The Memory world's levels besides Add up a list and Reverse a list: loading, storing,
//! picking out a byte, and the largest in a list.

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

/// The 8 bytes at `place`, little-endian, as ldr reads them.
fn word(data: &Data, place: usize) -> u64 {
    u64::from_le_bytes(data[place..place + 8].try_into().unwrap())
}

#[test]
fn load_passes_and_knows_the_address_and_one_byte() {
    passes("load", finished_with(|r, data| r.x[0] = word(data, 0)));
    hints("load", finished_with(|_, _| {}), "address");
    hints("load", finished_with(|r, data| r.x[0] = u64::from(data[0])), "one byte");
}

#[test]
fn store_passes_and_knows_one_byte_and_the_address() {
    passes("store", finished_with(|r, data| data[..8].copy_from_slice(&r.x[1].to_le_bytes())));
    hints("store", finished_with(|r, data| data[0] = r.x[1] as u8), "one byte");
    hints("store", finished_with(|_, data| data[..8].copy_from_slice(&DATA_ADDRESS.to_le_bytes())), "address");
}

#[test]
fn pick_byte_passes_and_knows_8_bytes_and_the_byte_at_x0() {
    passes("pick-byte", finished_with(|r, data| r.x[0] = u64::from(data[5])));
    hints("pick-byte", finished_with(|r, data| r.x[0] = word(data, 5)), "8 bytes");
    hints("pick-byte", finished_with(|r, data| r.x[0] = u64::from(data[0])), "at x0 itself");
}

fn largest(data: &Data, count: usize) -> u64 {
    data[..count].iter().copied().max().map_or(0, u64::from)
}

#[test]
fn largest_passes_and_knows_the_smallest_and_the_last_byte_missed() {
    passes("largest", finished_with(|r, data| r.x[0] = largest(data, r.x[1] as usize)));
    hints("largest", finished_with(|r, data| r.x[0] = data[..r.x[1] as usize].iter().copied().min().map_or(0, u64::from)), "smallest");
    hints("largest", finished_with(|r, data| r.x[0] = largest(data, (r.x[1] as usize).max(2) - 1)), "last byte");
}
