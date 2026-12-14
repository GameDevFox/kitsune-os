//! The register forms of arithmetic and logic, and aliases: what people read in place of the
//! real instruction, `cmp` for a `subs` that throws its answer away.

use aarch64::{alias, decode, write, write_preferred, Form};

fn real(word: u32) -> String {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let mut out = String::new();
    write(form, &values[..form.operands.len()], &mut out).unwrap();
    out
}

fn preferred(word: u32) -> String {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let mut out = String::new();
    write_preferred(form, &values[..form.operands.len()], &mut out).unwrap();
    out
}

fn form_of(word: u32) -> &'static Form {
    decode(word).unwrap().0
}

#[test]
fn a_shift_of_nothing_is_left_out_and_any_other_is_written() {
    assert_eq!(real(0x8b02_0022), "add x2, x1, x2");
    assert_eq!(real(0x8b42_1022), "add x2, x1, x2, lsr #4");
    assert_eq!(real(0x8a02_0022), "and x2, x1, x2");
    assert_eq!(real(0xaa01_03e0), "orr x0, xzr, x1");
}

#[test]
fn a_reserved_shift_or_amount_is_no_instruction() {
    // `add` has no rotate: shift 3 is reserved.
    assert!(decode(0x8b02_0022 | 3 << 22).is_none());
    // A 32-bit shift of 32 or more is reserved.
    assert!(decode(0x0b02_0022 | 32 << 10).is_none());
    assert!(decode(0x0b02_0022 | 31 << 10).is_some());
}

#[test]
fn an_alias_is_read_where_its_fixed_operands_are_so() {
    let cases: [(u32, &str, &str); 8] = [
        (0xeb02_003f, "cmp x1, x2", "subs xzr, x1, x2"),
        (0xf100_043f, "cmp x1, #1", "subs xzr, x1, #1"),
        (0xab02_003f, "cmn x1, x2", "adds xzr, x1, x2"),
        (0xea02_003f, "tst x1, x2", "ands xzr, x1, x2"),
        (0xaa01_03e0, "mov x0, x1", "orr x0, xzr, x1"),
        (0xaa22_03e0, "mvn x0, x2", "orn x0, xzr, x2"),
        (0xcb02_03e0, "neg x0, x2", "sub x0, xzr, x2"),
        (0x6b02_003f, "cmp w1, w2", "subs wzr, w1, w2"),
    ];
    for (word, alias_text, real_text) in cases {
        assert_eq!((preferred(word).as_str(), real(word).as_str()), (alias_text, real_text), "{word:#010x}");
    }
}

#[test]
fn without_its_fixed_operands_it_is_the_real_instruction() {
    // `orr x0, xzr, x1, lsl #1` is no plain move.
    assert_eq!(preferred(0xaa01_07e0), "orr x0, xzr, x1, lsl #1");
    assert_eq!(preferred(0xeb02_0020), "subs x0, x1, x2");
    let (form, values) = decode(0xeb02_0020).unwrap();
    assert!(alias(form, &values[..form.operands.len()]).is_none());
    assert_eq!(form_of(0xeb02_003f).name, "SUBS_64_addsub_shift", "the form is still the real one");
}
