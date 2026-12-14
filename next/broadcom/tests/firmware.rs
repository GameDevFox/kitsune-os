//! The firmware load's own decisions: the settings condensed, their length word, the RAM's
//! banks, the cores it needs, and a piece checked as it's written.

#[path = "../../sdio/tests/common/mod.rs"]
mod common;

use broadcom::cores::{ARM_CR4, RADIO, SDIO};
use broadcom::firmware::{bank_bytes, banks, write_piece, Chip, Ram};
use broadcom::settings::{condense, length_word};
use broadcom::Error;
use common::{writes, Moved, Script, Step};
use sdio::extended::{argument, Chunk};

#[test]
fn settings_lose_comments_blank_lines_and_returns() {
    let text = b"# A comment\nvendid=0x14e4\r\n\nmacaddr=b8:27 # the board's\n#all comment\nxtalfreq=37400";
    let mut out = [0xff; 64];
    let length = condense(text, &mut out).unwrap();
    assert_eq!(&out[..length], b"vendid=0x14e4\0macaddr=b8:27 \0xtalfreq=37400\0\0\0\0\0");
    assert_eq!(length % 4, 0, "whole words");
    // A line already ended still gets the empty line after, padded.
    let length = condense(b"a=1\n", &mut out).unwrap();
    assert_eq!(&out[..length], b"a=1\0\0\0\0\0");
    assert_eq!(condense(b"", &mut out), Some(4), "just the empty line");
    assert_eq!(condense(b"#only\n# comments", &mut out), Some(4));
    let length = condense(b"a=1# no newline", &mut out).unwrap();
    assert_eq!(&out[..length], b"a=1\0\0\0\0\0", "the line still ends, then the empty one");
    assert_eq!(condense(b"a=1\n", &mut [0; 7]), None, "too short for it");
}

#[test]
fn the_length_word_carries_its_complement() {
    assert_eq!(length_word(2048), 0xfdff_0200);
    assert_eq!(length_word(4), 0xfffe_0001);
    assert_eq!(length_word(4 * 0x1_0001), 0xfffe_0001, "the length's own top half dropped");
}

#[test]
fn ram_banks_are_counted_and_sized() {
    assert_eq!(banks(0x0000_0023), 5, "both kinds");
    assert_eq!(banks(0xffff_ff00), 0);
    assert_eq!(bank_bytes(0), 8192);
    assert_eq!(bank_bytes(0xffff_ffcf), 16 * 8192, "only the low 6 bits");
}

#[test]
fn finds_the_cores_it_needs() {
    let word = |core: u16, revision: u8| [0x4bf0_0001 | u32::from(core) << 8, 1 | u32::from(revision) << 24];
    let mut words = Vec::new();
    for (core, registers, wrapper) in [(ARM_CR4, 0x1800_2000, 0x1810_2005), (RADIO, 0x1800_1000, 0x1810_1005), (SDIO, 0x1800_4000, 0x1810_4005)] {
        words.extend(word(core, 1));
        words.extend([registers | 5, wrapper | 0x80]);
    }
    words.push(0xf);
    let rom: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    assert_eq!(Chip::find(&rom), Some(Chip { arm_registers: 0x1800_2000, arm_wrapper: 0x1810_2000, radio_wrapper: 0x1810_1000, sdio_core: 0x1800_4000 }));
    assert_eq!(Chip::find(&rom[..rom.len() - 16]), None, "no SDIO core");
}

/// The window pointed at RAM offset `at`'s 32 KB, then a 4-byte CMD53 there.
fn piece(at: u32, write: bool, bytes: Vec<u8>) -> Vec<Step> {
    let mut steps: Vec<Step> = Script::new(&writes(1, &[(0x1_000a, (at >> 8) as u8 & 0x80), (0x1_000b, (at >> 16) as u8), (0x1_000c, (at >> 24) as u8)])).steps.into();
    let chunk = Chunk { blocks: false, count: 4, bytes: 4 };
    steps.push(Step { index: 53, argument: argument(1, (at % 0x8000) | 0x8000, write, chunk, true), answer: Ok(0x1000), data: Some(Moved { bytes, block_bytes: 4, blocks: 1 }) });
    steps
}

#[test]
fn a_piece_is_read_back_and_checked() {
    let ram = Ram { base: 0x19_8000, bytes: 0x8_0000 };
    let mut steps = piece(0x19_8010, true, vec![1, 2, 3, 4]);
    steps.extend(piece(0x19_8010, false, vec![1, 2, 3, 4]));
    let mut bus = Script::of(steps);
    assert_eq!(write_piece(&mut bus, &ram, 0x10, &[1, 2, 3, 4], &mut [0; 8]), Ok(()));
    let mut steps = piece(0x19_8010, true, vec![1, 2, 3, 4]);
    steps.extend(piece(0x19_8010, false, vec![1, 2, 9, 4]));
    let mut bus = Script::of(steps);
    assert_eq!(write_piece(&mut bus, &ram, 0x10, &[1, 2, 3, 4], &mut [0; 8]), Err(Error::Mismatch(0x12)), "where it first differs");
    let mut bus = Script::of(Vec::new());
    assert_eq!(write_piece(&mut bus, &ram, 0x8_0000 - 2, &[1, 2, 3, 4], &mut [0; 8]), Err(Error::TooBig), "past the RAM's end, and nothing written");
    assert_eq!(write_piece(&mut bus, &ram, 0, &[1, 2, 3, 4], &mut [0; 2]), Err(Error::TooBig), "no room to read it back");
}
