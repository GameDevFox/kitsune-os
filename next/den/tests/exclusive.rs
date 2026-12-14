//! Exclusive loads and stores carried out by Kitsune, against the encodings `as` gives.

use den::exclusive::{emulate, Outcome, Reservation};
use den::{Registers, Why, MEMORY, MEMORY_BYTES};

// From `aarch64-linux-gnu-as`.
const LDXR_X1_X0: u32 = 0xc85f_7c01;
const STXR_W2_X1_X0: u32 = 0xc802_7c01;
const LDAXR_W1_X0: u32 = 0x885f_fc01;
const STLXR_W2_W1_X0: u32 = 0x8802_fc01;
const LDXRB_W1_X0: u32 = 0x085f_7c01;
const STXRB_W2_W1_X0: u32 = 0x0802_7c01;
const LDXR_X1_SP: u32 = 0xc85f_7fe1;
const ADD_X0_X0_1: u32 = 0x9100_0400;
const LDXP_X1_X2_X0: u32 = 0xc87f_0801;

fn at(address: u64) -> Registers {
    let mut registers = Registers::start(4);
    registers.x[0] = address;
    registers
}

fn memory() -> Vec<u8> {
    let mut own = vec![0; MEMORY_BYTES];
    own[..8].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
    own
}

#[test]
fn a_load_then_a_store_succeeds_and_writes() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    assert_eq!(emulate(LDXR_X1_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Ran));
    assert_eq!((registers.x[1], registers.pc), (0x1122_3344_5566_7788, 4));
    registers.x[1] += 1;
    assert_eq!(emulate(STXR_W2_X1_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Ran));
    assert_eq!((registers.x[2], registers.pc), (0, 8), "0 is success");
    assert_eq!(own[..8], 0x1122_3344_5566_7789u64.to_le_bytes());
    assert_eq!(reservation, None, "a store uses it up");
}

#[test]
fn a_store_without_a_load_fails_and_writes_nothing() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    registers.x[1] = 7;
    emulate(STXR_W2_X1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[2], 1);
    assert_eq!(own, memory());
}

#[test]
fn a_store_elsewhere_or_of_another_size_fails() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    emulate(LDXR_X1_X0, &mut registers, &mut own, &mut reservation);
    registers.x[0] = MEMORY + 8;
    emulate(STXR_W2_X1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[2], 1, "another address");
    registers.x[0] = MEMORY;
    emulate(LDXR_X1_X0, &mut registers, &mut own, &mut reservation);
    emulate(STXRB_W2_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[2], 1, "another size");
}

#[test]
fn bytes_and_words_take_only_their_size() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    registers.x[1] = u64::MAX;
    emulate(LDXRB_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[1], 0x88, "zero-extended");
    registers.x[1] = 0xab;
    emulate(STXRB_W2_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!((registers.x[2], own[0], own[1]), (0, 0xab, 0x77));
    emulate(LDAXR_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[1], 0x5566_77ab);
    registers.x[1] = 0xdead_beef_0000_0001;
    emulate(STLXR_W2_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!((registers.x[2], own[..4].to_vec(), own[4]), (0, vec![1, 0, 0, 0], 0x44), "only the low 4 bytes");
}

#[test]
fn register_31_as_the_base_is_sp() {
    let (mut registers, mut own, mut reservation) = (at(0), memory(), Reservation::None);
    registers.sp = MEMORY;
    emulate(LDXR_X1_SP, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x[1], 0x1122_3344_5566_7788);
}

#[test]
fn outside_its_memory_or_misaligned_stops_as_the_cpu_would() {
    let (mut own, mut reservation) = (memory(), Reservation::None);
    let mut registers = at(0x100);
    assert_eq!(emulate(LDXR_X1_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Stopped(Why::Read { address: 0x100 })));
    assert_eq!(registers.pc, 0, "it doesn't move on");
    let mut registers = at(MEMORY + 4);
    assert_eq!(emulate(STXR_W2_X1_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Stopped(Why::Wrote { address: MEMORY + 4 })));
    let mut registers = at(MEMORY + MEMORY_BYTES as u64);
    assert!(matches!(emulate(LDXRB_W1_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Stopped(_))), "just past the end");
}

#[test]
fn anything_else_is_left_to_the_cpu() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    for word in [ADD_X0_X0_1, LDXP_X1_X2_X0, 0] {
        assert_eq!(emulate(word, &mut registers, &mut own, &mut reservation), None, "{word:#x}");
    }
    assert_eq!(registers, at(MEMORY));
}

#[test]
fn register_31_otherwise_is_the_zero_register() {
    const LDXR_XZR_X0: u32 = 0xc85f_7c1f;
    const STXR_WZR_XZR_X0: u32 = 0xc81f_7c1f;
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    emulate(LDXR_XZR_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(registers.x, at(MEMORY).x, "loading into it changes nothing");
    assert_eq!(emulate(STXR_WZR_XZR_X0, &mut registers, &mut own, &mut reservation), Some(Outcome::Ran));
    assert_eq!(own[..8], [0; 8], "it stores zeros");
}

#[test]
fn what_a_reservation_watches_is_read_back() {
    let (mut registers, mut own, mut reservation) = (at(MEMORY), memory(), Reservation::None);
    assert_eq!(den::exclusive::watched(&own, &reservation), None);
    emulate(LDXRB_W1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(den::exclusive::watched(&own, &reservation), Some([0x88, 0, 0, 0, 0, 0, 0, 0]), "only its size");
    emulate(LDXR_X1_X0, &mut registers, &mut own, &mut reservation);
    assert_eq!(den::exclusive::watched(&own, &reservation), Some(0x1122_3344_5566_7788u64.to_le_bytes()));
}
