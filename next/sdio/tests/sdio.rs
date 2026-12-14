//! Commands as SDHCI takes them, the clock divider, and bringing a card up and reading its
//! identity through a scripted bus.

mod common;

use common::{reads, writes, Script};
use sdio::cis::{identity, Identity};
use sdio::{bring_up, direct_argument, divider, divider_bits, read_byte, Card, Command, Error, GO_IDLE_STATE, IO_RW_DIRECT, IO_SEND_OP_COND, SELECT_CARD, SEND_RELATIVE_ADDR, VOLTAGE_WINDOW};

/// A card's R4: one function, ready or not.
fn conditions(ready: bool) -> u32 {
    (u32::from(ready) << 31) | 1 << 28 | 0xff8000
}

#[test]
fn command_words_are_as_sdhci_and_the_card_driver_have_them() {
    assert_eq!(GO_IDLE_STATE.word(), 0);
    assert_eq!(IO_SEND_OP_COND.word(), 0x0502_0000, "R4 has no CRC to check");
    assert_eq!(SEND_RELATIVE_ADDR.word(), 0x031a_0000);
    assert_eq!(SELECT_CARD.word(), 0x071b_0000);
    assert_eq!(IO_RW_DIRECT.word(), 0x341a_0000);
    // The card driver's CMD17 is this, with data present and a read's transfer mode.
    let read_one = Command { index: 17, response: sdio::Response::Short { checked: true } };
    assert_eq!(read_one.word() | 1 << 21 | 1 << 4, 0x113a_0010);
    assert_eq!(Command { index: 2, response: sdio::Response::Long }.word(), 0x0209_0000);
}

#[test]
fn the_divider_never_runs_the_clock_too_fast() {
    // The Wi-Fi controller's 250 MHz, down to 400 kHz to start.
    assert_eq!(divider(250_000_000, 400_000), (313, 399_361));
    assert_eq!(divider(250_000_000, 25_000_000), (5, 25_000_000));
    assert_eq!(divider(100_000_000, 200_000_000), (0, 100_000_000), "the base clock itself");
    assert_eq!(divider(100_000_000, 100_000_000), (0, 100_000_000), "not half of it");
    assert_eq!(divider(250_000_000, 1).0, 1023, "as slow as it goes");
    assert_eq!(divider_bits(313), 0x39 << 8 | 1 << 6);
}

#[test]
fn brings_a_card_up_once_its_ready() {
    let mut bus = Script::new(&[
        (0, 0, Ok(0)),
        (5, 0, Ok(conditions(false))),
        (5, VOLTAGE_WINDOW, Ok(conditions(false))),
        (5, VOLTAGE_WINDOW, Ok(conditions(true))),
        (3, 0, Ok(0x0001_0000)),
        (7, 0x0001_0000, Ok(0)),
    ]);
    assert_eq!(bring_up(&mut bus), Ok(Card { rca: 1, functions: 1 }));
    assert!(bus.steps.is_empty());
    assert!(bus.waited > 0, "it waits between asking");
}

#[test]
fn a_card_that_never_gets_ready_is_given_up_on() {
    let mut steps = vec![(0, 0, Ok(0)), (5, 0, Ok(conditions(false)))];
    steps.extend(std::iter::repeat_n((5, VOLTAGE_WINDOW, Ok(conditions(false))), 100));
    let mut bus = Script::new(&steps);
    assert_eq!(bring_up(&mut bus), Err(Error::NeverReady(conditions(false))));
    assert!(bus.steps.is_empty(), "asked exactly as many times as it's allowed");
}

#[test]
fn counts_all_seven_functions_a_card_can_have() {
    let seven = 1 << 31 | 7 << 28;
    let mut bus = Script::new(&[(0, 0, Ok(0)), (5, 0, Ok(seven)), (3, 0, Ok(0x0002_0000)), (7, 0x0002_0000, Ok(0))]);
    assert_eq!(bring_up(&mut bus), Ok(Card { rca: 2, functions: 7 }));
}

#[test]
fn a_card_with_no_functions_isnt_sdio() {
    let mut bus = Script::new(&[(0, 0, Ok(0)), (5, 0, Ok(1 << 31))]);
    assert_eq!(bring_up(&mut bus), Err(Error::NoFunctions));
}

#[test]
fn a_controller_error_stops_it() {
    let mut bus = Script::new(&[(0, 0, Ok(0)), (5, 0, Err(Error::TimedOut(0x8001)))]);
    assert_eq!(bring_up(&mut bus), Err(Error::TimedOut(0x8001)));
}

#[test]
fn cmd52_reads_and_writes_a_byte() {
    assert_eq!(direct_argument(0, 0x09, None), 0x09 << 9);
    assert_eq!(direct_argument(0, 1 << 17 | 0x09, None), 0x09 << 9, "an address is 17 bits, kept off the function's");
    assert_eq!(direct_argument(1, 0x1_000a, Some(0x5a)), 1 << 31 | 1 << 28 | 0x1_000a << 9 | 0x5a);
    let mut bus = Script::new(&[(52, 0x09 << 9, Ok(0x1000 | 0x42)), (52, 0x0a << 9, Ok(0x4000))]);
    assert_eq!(read_byte(&mut bus, 0, 0x09), Ok(0x42), "an idle card's state flags aren't errors");
    assert_eq!(read_byte(&mut bus, 0, 0x0a), Err(Error::Flags(0x40)), "an illegal command is");
}


#[test]
fn finds_the_manufacturer_past_other_tuples() {
    // The CIS at 0x1000: a null tuple, one of 2 bytes, then the manufacturer's.
    let mut bus = Script::new(&reads(&[(0x09, 0x00), (0x0a, 0x10), (0x0b, 0x00), (0x1000, 0x00), (0x1001, 0x21), (0x1002, 2), (0x1005, 0x20), (0x1006, 4), (0x1007, 0xd0), (0x1008, 0x02), (0x1009, 0x45), (0x100a, 0x43)]));
    assert_eq!(identity(&mut bus), Ok(Some(Identity { manufacturer: 0x02d0, card: 0x4345 })));
}

#[test]
fn a_cis_without_one_ends() {
    let mut bus = Script::new(&reads(&[(0x09, 0x00), (0x0a, 0x10), (0x0b, 0x00), (0x1000, 0x21), (0x1001, 0), (0x1002, 0xff)]));
    assert_eq!(identity(&mut bus), Ok(None));
    // Nor does one that never ends go on forever.
    let mut steps = reads(&[(0x09, 0x00), (0x0a, 0x10), (0x0b, 0x00)]);
    steps.extend((0..64).map(|tuple| (52, (0x1000 + 2 * tuple) << 9, Ok(0x21))).flat_map(|code| [code, (52, (((code.1 >> 9) + 1) << 9), Ok(0))]));
    let mut bus = Script::new(&steps);
    assert_eq!(identity(&mut bus), Ok(None));
}


#[test]
fn enables_a_function_and_waits_for_it() {
    let mut steps = reads(&[(0x02, 0b100)]);
    steps.extend(writes(0, &[(0x02, 0b110)]));
    steps.extend(reads(&[(0x03, 0b100), (0x03, 0b110)]));
    let mut bus = Script::new(&steps);
    assert_eq!(sdio::enable_function(&mut bus, 1), Ok(()), "keeping function 2 enabled");
    assert!(bus.steps.is_empty());
    assert!(bus.waited > 0);
}

#[test]
fn a_function_that_never_gets_ready_is_given_up_on() {
    let mut steps = reads(&[(0x02, 0)]);
    steps.extend(writes(0, &[(0x02, 0b10)]));
    steps.extend(reads(&[(0x03, 0b100); 100]));
    let mut bus = Script::new(&steps);
    assert_eq!(sdio::enable_function(&mut bus, 1), Err(Error::NotReady(1)));
    assert!(bus.steps.is_empty(), "asked exactly as many times as it's allowed");
}
