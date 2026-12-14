//! The backplane's window: the chip's ID a byte at a time, and reads and writes by CMD53,
//! split where the window must move.

#[path = "../../sdio/tests/common/mod.rs"]
mod common;

use broadcom::backplane::{self, chip, pieces, read_word, Chip};
use common::{writes, Moved, Script, Step};
use sdio::direct_argument;
use sdio::extended::{argument, Chunk};

fn data(argument: u32, bytes: Vec<u8>, block_bytes: usize, blocks: u32) -> Step {
    Step { index: 53, argument, answer: Ok(0x1000), data: Some(Moved { bytes, block_bytes, blocks }) }
}

#[test]
fn reads_the_chip_through_the_backplane_window() {
    let mut steps = writes(1, &[(0x1_000a, 0x00), (0x1_000b, 0x00), (0x1_000c, 0x18)]);
    // The 43455's: ID 0x4345, revision 6, package 1, lowest byte first.
    steps.extend([0x45, 0x43, 0x16, 0x10].iter().enumerate().map(|(at, &byte)| (52, direct_argument(1, at as u32, None), Ok(byte))));
    let mut bus = Script::new(&steps);
    assert_eq!(chip(&mut bus), Ok(Chip { id: 0x4345, revision: 6, package: 1 }));
    assert_eq!(Chip::from_word(u32::MAX), Chip { id: 0xffff, revision: 0xf, package: 0xf }, "each field all 4 bits wide");
    assert!(bus.steps.is_empty());
    // A word further on is read at its offset in the window.
    let mut bus = Script::new(&(0..4).map(|at| (52, direct_argument(1, 0x10fc + at, None), Ok(0))).collect::<Vec<_>>());
    assert_eq!(read_word(&mut bus, 0x1801_10fc), Ok(0));
}

#[test]
fn backplane_pieces_never_cross_a_window() {
    assert_eq!(pieces(0x1800_0000, 4).collect::<Vec<_>>(), [(0x1800_0000, 0..4)]);
    assert_eq!(pieces(0x7ffc, 8).collect::<Vec<_>>(), [(0x7ffc, 0..4), (0x8000, 4..8)]);
    assert_eq!(pieces(0x8000, 0x10000).count(), 2, "exactly two windows");
    assert_eq!(pieces(0, 0).count(), 0);
}

#[test]
fn backplane_reads_are_32_bits_at_a_time() {
    let mut steps: Vec<Step> = Script::new(&writes(1, &[(0x1_000a, 0), (0x1_000b, 0), (0x1_000c, 0x18)])).steps.into();
    steps.push(data(argument(1, 0x00fc | 0x8000, false, Chunk { blocks: false, count: 4, bytes: 4 }, true), vec![0, 0xa0, 0x10, 0x18], 4, 1));
    let mut bus = Script::of(steps);
    let mut word = [0; 4];
    assert_eq!(backplane::read(&mut bus, 0x1800_00fc, &mut word), Ok(()));
    assert_eq!(u32::from_le_bytes(word), 0x1810_a000);
}

#[test]
fn backplane_writes_move_the_window_between_pieces() {
    let written = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut steps: Vec<Step> = Script::new(&writes(1, &[(0x1_000a, 0x7f), (0x1_000b, 0), (0x1_000c, 0)])).steps.into();
    steps.push(data(argument(1, 0x7ffc | 0x8000, true, Chunk { blocks: false, count: 4, bytes: 4 }, true), written[..4].to_vec(), 4, 1));
    steps.extend(Script::new(&writes(1, &[(0x1_000a, 0x80), (0x1_000b, 0), (0x1_000c, 0)])).steps);
    steps.push(data(argument(1, 0x8000, true, Chunk { blocks: false, count: 4, bytes: 4 }, true), written[4..].to_vec(), 4, 1));
    let mut bus = Script::of(steps);
    assert_eq!(backplane::write(&mut bus, 0x7ffc, &written), Ok(()));
    assert!(bus.steps.is_empty());
}
