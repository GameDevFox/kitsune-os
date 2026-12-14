//! Loads and stores of bytes, halfwords and pairs, with offsets that can be below 0, and
//! writeback before or after: how the kernel moves most of its data.

use aarch64::{decode, encode, write, Error, FORMS};

fn read(word: u32) -> String {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let mut out = String::new();
    write(form, &values[..form.operands.len()], &mut out).unwrap();
    out
}

#[test]
fn bytes_halfwords_and_sign_extending_loads() {
    let cases: [(u32, &str); 6] = [
        (0x397f_fc20, "ldrb w0, [x1, #4095]"),
        (0x3900_07e2, "strb w2, [sp, #1]"),
        (0x797f_fc20, "ldrh w0, [x1, #8190]"),
        (0x7900_0420, "strh w0, [x1, #2]"),
        (0x3980_0c20, "ldrsb x0, [x1, #3]"),
        (0xb980_0820, "ldrsw x0, [x1, #8]"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}

#[test]
fn pairs_with_an_offset_before_after_or_in_place() {
    let cases: [(u32, &str); 5] = [
        (0xa9bf_7bfd, "stp x29, x30, [sp, #-16]!"),
        (0xa8c1_7bfd, "ldp x29, x30, [sp], #16"),
        (0xa901_53f3, "stp x19, x20, [sp, #16]"),
        (0x2960_0440, "ldp w0, w1, [x2, #-256]"),
        (0x6940_8440, "ldpsw x0, x1, [x2, #4]"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}

#[test]
fn writeback_and_unscaled_offsets() {
    let cases: [(u32, &str); 7] = [
        (0xf840_8c20, "ldr x0, [x1, #8]!"),
        (0xf81f_8c20, "str x0, [x1, #-8]!"),
        (0xb81f_c420, "str w0, [x1], #-4"),
        (0x3840_1420, "ldrb w0, [x1], #1"),
        (0xf85f_8020, "ldur x0, [x1, #-8]"),
        (0x380f_f020, "sturb w0, [x1, #255]"),
        (0xb890_0020, "ldursw x0, [x1, #-256]"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}

#[test]
fn a_pairs_offset_is_whole_registers_within_its_7_bits() {
    let stp = FORMS.iter().find(|form| form.name == "STP_64_ldstpair_pre").unwrap();
    assert!(encode(stp, &[29, 30, 31, -512]).is_ok());
    assert!(encode(stp, &[29, 30, 31, 504]).is_ok());
    assert_eq!(encode(stp, &[29, 30, 31, -520]), Err(Error::Unencodable { operand: 3 }));
    assert_eq!(encode(stp, &[29, 30, 31, 512]), Err(Error::Unencodable { operand: 3 }));
    assert_eq!(encode(stp, &[29, 30, 31, 4]), Err(Error::Unencodable { operand: 3 }), "not a whole register");
}
