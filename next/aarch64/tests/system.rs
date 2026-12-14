//! Barriers, hints, exceptions and the system instructions: what the boot code is made of.

use aarch64::{decode, write, write_preferred};

fn both(word: u32) -> (String, String) {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let values = &values[..form.operands.len()];
    let (mut preferred, mut real) = (String::new(), String::new());
    write_preferred(form, values, &mut preferred).unwrap();
    write(form, values, &mut real).unwrap();
    (preferred, real)
}

fn read(word: u32) -> String {
    both(word).0
}

#[test]
fn barriers_name_their_options() {
    assert_eq!(both(0xd503_3fdf), ("isb".into(), "isb sy".into()), "isb's only name is sy, which goes unwritten");
    assert_eq!(read(0xd503_33df), "isb #3");
    assert_eq!(read(0xd503_3f9f), "dsb sy");
    assert_eq!(read(0xd503_3bbf), "dmb ish");
    assert_eq!(read(0xd503_359f), "dsb nshld");
}

#[test]
fn system_registers_go_by_name_where_arm_gives_one() {
    assert_eq!(read(0xd538_1001), "mrs x1, SCTLR_EL1");
    assert_eq!(read(0xd518_c002), "msr VBAR_EL1, x2");
}

#[test]
fn cache_and_tlb_maintenance_are_aliases_of_sys() {
    assert_eq!(both(0xd50b_7e21), ("dc civac, x1".into(), "sys #3, c7, c14, #1, x1".into()));
    assert_eq!(both(0xd508_751f), ("ic iallu".into(), "sys #0, c7, c5, #0, xzr".into()));
    assert_eq!(read(0xd508_871f), "tlbi vmalle1");
}

#[test]
fn pstate_fields_go_by_name_and_only_named_ones_are_instructions() {
    assert_eq!(read(0xd503_43df), "msr DAIFSet, #3");
    assert_eq!(read(0xd503_42ff), "msr DAIFClr, #2");
    assert_eq!(read(0xd500_41bf), "msr SPSel, #1");
    // op1 1, op2 0 names no field.
    assert!(decode(0xd500_401f | 1 << 16).is_none());
}

#[test]
fn hints_and_exceptions() {
    let cases: [(u32, &str); 9] = [
        (0xd69f_03e0, "eret"),
        (0xd503_205f, "wfe"),
        (0xd503_207f, "wfi"),
        (0xd503_209f, "sev"),
        (0xd503_20bf, "sevl"),
        (0xd503_203f, "yield"),
        (0xd420_0020, "brk #1"),
        (0xd400_0002, "hvc #0"),
        (0xd400_0023, "smc #1"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}
