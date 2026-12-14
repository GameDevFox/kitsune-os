use editor::Text;
use memview::instruction::{word_at, write, Tier};

const RET: [u8; 4] = 0xd65f_03c0_u32.to_le_bytes();
/// `b` forward two instructions.
const B_8: [u8; 4] = 0x1400_0002_u32.to_le_bytes();

fn shown(first: u64, bytes: &[u8]) -> impl Fn(u64) -> Option<u8> + '_ {
    move |address| address.checked_sub(first).and_then(|at| bytes.get(at as usize)).copied()
}

#[test]
fn the_word_is_the_aligned_four_bytes_the_cursor_is_in() {
    let bytes = [0, 0, 0, 0, RET[0], RET[1], RET[2], RET[3]];
    for cursor in 0x1004..0x1008 {
        assert_eq!(word_at(cursor, shown(0x1000, &bytes)), Some((0x1004, 0xd65f_03c0)));
    }
    assert_eq!(word_at(0x1000, shown(0x1000, &bytes)), Some((0x1000, 0)));
}

#[test]
fn a_byte_not_shown_means_no_word() {
    assert_eq!(word_at(0x1002, shown(0x1001, &[1, 2, 3])), None, "its first byte isn't shown");
    assert_eq!(word_at(0x1000, shown(0x1000, &[1, 2, 3])), None, "nor its last");
}

/// `fmadd s0, s1, s2, s3`, which Kitsune recognizes but can't read.
const FMADD: u32 = 0x1f02_0c20;
/// `ldadd w0, w1, [x2]`, from Armv8.1, which the Pi hasn't.
const LDADD: u32 = 0xb820_0041;

#[test]
fn an_instruction_kitsune_reads_is_written_whole() {
    let mut text = Text::<48>::new();
    assert_eq!(write(0xd65f_03c0, 0x1004, &mut text), Tier::Read);
    assert_eq!(text.as_bytes(), b"ret x30");
}

#[test]
fn one_it_only_recognizes_is_written_as_its_mnemonic() {
    let mut text = Text::<48>::new();
    assert_eq!(write(FMADD, 0x1000, &mut text), Tier::Recognized);
    assert_eq!(text.as_bytes(), b"fmadd ...");
}

#[test]
fn a_word_that_isnt_an_instruction_on_the_pi_writes_nothing() {
    let mut text = Text::<48>::new();
    assert_eq!(write(LDADD, 0x1000, &mut text), Tier::Not);
    assert!(text.as_bytes().is_empty());
}

#[test]
fn a_branch_says_where_it_lands() {
    let mut text = Text::<48>::new();
    assert_eq!(write(u32::from_le_bytes(B_8), 0x8_0010, &mut text), Tier::Read);
    assert_eq!(text.as_bytes(), b"b #0x8 -> 0x80018");
}

#[test]
fn adrp_says_the_address_it_makes() {
    // `adrp x2, #0x1000`.
    let mut text = Text::<48>::new();
    assert_eq!(write(0xb000_0002, 0x8_0ffc, &mut text), Tier::Read);
    assert_eq!(text.as_bytes(), b"adrp x2, #0x1000 -> 0x81000");
}
