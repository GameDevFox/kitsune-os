//! CMD53's commands, arguments and chunks, and the settings it needs.

mod common;

use common::{reads, writes, Moved, Script, Step};
use sdio::extended::{argument, chunk, set_block_size, transfer, use_four_bits, Chunk, IO_RW_EXTENDED};
use sdio::{Data, Error};

#[test]
fn a_data_command_says_which_way_and_how_many_blocks() {
    assert_eq!(IO_RW_EXTENDED.data_word(true, 1), 0x353a_0010, "a read of one block");
    assert_eq!(IO_RW_EXTENDED.data_word(false, 1), 0x353a_0000);
    assert_eq!(IO_RW_EXTENDED.data_word(true, 2), 0x353a_0032, "more than one, counted");
}

#[test]
fn chunks_are_blocks_then_bytes() {
    assert_eq!(chunk(4, 64), Chunk { blocks: false, count: 4, bytes: 4 });
    assert_eq!(chunk(64, 64), Chunk { blocks: false, count: 64, bytes: 64 }, "one block's worth is bytes");
    assert_eq!(chunk(200, 64), Chunk { blocks: true, count: 3, bytes: 192 });
    assert_eq!(chunk(100_000, 64), Chunk { blocks: true, count: 511, bytes: 511 * 64 }, "511 at most");
}

#[test]
fn arguments_carry_everything() {
    let bytes = Chunk { blocks: false, count: 512, bytes: 512 };
    assert_eq!(argument(1, 0x8000, false, bytes, true), 1 << 28 | 1 << 26 | 0x8000 << 9, "512 bytes is a count of 0");
    let blocks = Chunk { blocks: true, count: 3, bytes: 192 };
    assert_eq!(argument(2, 0x1_ffff, true, blocks, false), 1 << 31 | 2 << 28 | 1 << 27 | 0x1_ffff << 9 | 3);
    assert_eq!(argument(1, 0x2_0004, false, bytes, false), 1 << 28 | 4 << 9, "17 bits of address");
}

fn data(argument: u32, bytes: Vec<u8>, block_bytes: usize, blocks: u32) -> Step {
    Step { index: 53, argument, answer: Ok(0x1000), data: Some(Moved { bytes, block_bytes, blocks }) }
}

#[test]
fn a_transfer_goes_in_as_few_commands_as_it_can() {
    let written: Vec<u8> = (0..200).map(|byte| byte as u8).collect();
    let blocks = Chunk { blocks: true, count: 3, bytes: 192 };
    let rest = Chunk { blocks: false, count: 8, bytes: 8 };
    let mut bus = Script::of(vec![data(argument(1, 0x100, true, blocks, true), written[..192].to_vec(), 64, 3), data(argument(1, 0x100 + 192, true, rest, true), written[192..].to_vec(), 8, 1)]);
    assert_eq!(transfer(&mut bus, 1, 0x100, Data::Write(&written), 64, true), Ok(()));
    assert!(bus.steps.is_empty());
    // A FIFO's address stays put.
    let mut bus = Script::of(vec![data(argument(2, 0x8, false, blocks, false), vec![7; 192], 64, 3), data(argument(2, 0x8, false, rest, false), vec![9; 8], 8, 1)]);
    let mut read = [0; 200];
    assert_eq!(transfer(&mut bus, 2, 0x8, Data::Read(&mut read), 64, false), Ok(()));
    assert_eq!((read[191], read[192]), (7, 9));
}

#[test]
fn a_transfer_stops_at_an_error_flag() {
    let mut step = data(argument(1, 0, false, Chunk { blocks: false, count: 4, bytes: 4 }, true), vec![0; 4], 4, 1);
    step.answer = Ok(0x4000);
    let mut bus = Script::of(vec![step]);
    assert_eq!(transfer(&mut bus, 1, 0, Data::Read(&mut [0; 4]), 64, true), Err(Error::Flags(0x40)));
}

#[test]
fn sets_block_size_and_width() {
    let mut bus = Script::new(&writes(0, &[(0x110, 64), (0x111, 0)]));
    assert_eq!(set_block_size(&mut bus, 1, 64), Ok(()));
    let mut bus = Script::new(&writes(0, &[(0x210, 0x00), (0x211, 0x02)]));
    assert_eq!(set_block_size(&mut bus, 2, 512), Ok(()));
    let mut steps = reads(&[(0x07, 0b1000_0001)]);
    steps.extend(writes(0, &[(0x07, 0b1000_0010)]));
    let mut bus = Script::new(&steps);
    assert_eq!(use_four_bits(&mut bus), Ok(()), "keeping the other bits");
    assert!(bus.steps.is_empty());
}
