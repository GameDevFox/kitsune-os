//! Batch d: conditional selects and compares, `tbz`, bitfields and shifts, multiplies and
//! divides, byte reversal, and logical operations with a number: each as LLVM writes it,
//! aliases included, from words LLVM's assembler made.

use aarch64::{decode, encode, write_preferred, Error, FORMS};

fn read(word: u32) -> String {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let mut out = String::new();
    write_preferred(form, &values[..form.operands.len()], &mut out).unwrap();
    out
}

#[test]
fn each_reads_as_llvm_writes_it() {
    let cases: [(u32, &str); 55] = [
        (0x9a82_0020, "csel x0, x1, x2, eq"),
        (0x1a85_a483, "csinc w3, w4, w5, ge"),
        (0x1a9f_07e0, "cset w0, ne"),
        (0x9a81_a420, "cinc x0, x1, lt"),
        (0xda9f_93e0, "csetm x0, hi"),
        (0x5a83_1062, "cinv w2, w3, eq"),
        (0x5a81_5420, "cneg w0, w1, mi"),
        (0xda82_e420, "csneg x0, x1, x2, al"),
        (0xfa42_1024, "ccmp x1, x2, #4, ne"),
        (0x3a45_0820, "ccmn w1, #5, #0, eq"),
        (0x3618_0040, "tbz w0, #3, #0x8"),
        (0xb747_ff85, "tbnz x5, #40, #-0x10"),
        (0xd37d_f020, "lsl x0, x1, #3"),
        (0x5304_7c20, "lsr w0, w1, #4"),
        (0x937f_fc20, "asr x0, x1, #63"),
        (0xd344_2c20, "ubfx x0, x1, #4, #8"),
        (0x1301_0c20, "sbfx w0, w1, #1, #3"),
        (0xd37e_1020, "ubfiz x0, x1, #2, #5"),
        (0x9344_0420, "sbfiz x0, x1, #60, #2"),
        (0x3318_0c20, "bfi w0, w1, #8, #4"),
        (0xb340_3c20, "bfxil x0, x1, #0, #16"),
        (0x5300_1c20, "uxtb w0, w1"),
        (0x5300_3c20, "uxth w0, w1"),
        (0x9340_1c20, "sxtb x0, w1"),
        (0x1300_3c20, "sxth w0, w1"),
        (0x9340_7c20, "sxtw x0, w1"),
        (0x93c1_3020, "ror x0, x1, #12"),
        (0x93c2_3020, "extr x0, x1, x2, #12"),
        (0x9b02_7c20, "mul x0, x1, x2"),
        (0x1b02_0c20, "madd w0, w1, w2, w3"),
        (0x9b02_8c20, "msub x0, x1, x2, x3"),
        (0x1b02_fc20, "mneg w0, w1, w2"),
        (0x9b22_7c20, "smull x0, w1, w2"),
        (0x9ba2_7c20, "umull x0, w1, w2"),
        (0x9ba2_0c20, "umaddl x0, w1, w2, x3"),
        (0x9b42_7c20, "smulh x0, x1, x2"),
        (0x9bc2_7c20, "umulh x0, x1, x2"),
        (0x1ac2_0820, "udiv w0, w1, w2"),
        (0x9ac2_0c20, "sdiv x0, x1, x2"),
        (0x9ac2_2020, "lsl x0, x1, x2"),
        (0x1ac2_2c20, "ror w0, w1, w2"),
        (0x9ac5_2883, "asr x3, x4, x5"),
        (0xdac0_0c20, "rev x0, x1"),
        (0x5ac0_0820, "rev w0, w1"),
        (0x5ac0_0420, "rev16 w0, w1"),
        (0xdac0_0820, "rev32 x0, x1"),
        (0xdac0_0020, "rbit x0, x1"),
        (0xdac0_1020, "clz x0, x1"),
        (0x5ac0_1420, "cls w0, w1"),
        (0x9240_1c20, "and x0, x1, #0xff"),
        (0x3200_f020, "orr w0, w1, #0x55555555"),
        (0xd210_3c20, "eor x0, x1, #0xffff0000ffff0000"),
        (0x7201_0420, "ands w0, w1, #0x80000001"),
        (0xf27f_f43f, "tst x1, #0x7ffffffffffffffe"),
        (0x9278_1c3f, "and sp, x1, #0xff00"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}

#[test]
fn a_logical_number_is_a_rotated_run_of_ones_repeated() {
    let and = FORMS.iter().find(|form| form.name == "AND_64_log_imm").unwrap();
    assert_eq!(encode(and, &[0, 1, 0xff]), Ok(0x9240_1c20));
    assert_eq!(encode(and, &[0, 1, 0xffff_0000_ffff_0000_u64 as i64]).map(read), Ok("and x0, x1, #0xffff0000ffff0000".into()));
    for never in [0, -1, 0x123, 0x5] {
        assert_eq!(encode(and, &[0, 1, never]), Err(Error::Unencodable { operand: 2 }), "{never:#x}");
    }
    let and = FORMS.iter().find(|form| form.name == "AND_32_log_imm").unwrap();
    assert_eq!(encode(and, &[0, 1, 0xff]).map(read), Ok("and w0, w1, #0xff".into()));
    // Past a 32-bit register, though its low half would do.
    assert_eq!(encode(and, &[0, 1, 0x1_0000_00ff]), Err(Error::Unencodable { operand: 2 }));
    assert_eq!(encode(and, &[0, 1, 0xffff_ffff]), Err(Error::Unencodable { operand: 2 }));
}

#[test]
fn a_reserved_bit_pattern_isnt_read() {
    // `and x0, x1, #...` with every bit of its element set, which Arm reserves.
    assert!(decode(0x9240_fc20).is_none());
}

#[test]
fn tbz_tests_bits_0_to_63_and_names_the_register_by_which_half() {
    let tbz = FORMS.iter().find(|form| form.name == "TBZ_only_testbranch").unwrap();
    assert_eq!(encode(tbz, &[0, 31, 8]).map(read), Ok("tbz w0, #31, #0x8".into()));
    assert_eq!(encode(tbz, &[0, 32, 8]).map(read), Ok("tbz x0, #32, #0x8".into()));
    assert_eq!(encode(tbz, &[0, 64, 8]), Err(Error::Unencodable { operand: 1 }));
}
