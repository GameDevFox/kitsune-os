//! Reading a load or store from its instruction, for a virtual device to carry out. The
//! words are from `aarch64-linux-gnu-as`.

use den::device::Access;
use den::Registers;

const AT: u64 = 0xfe20_001c;

fn access(write: bool, register: usize, bytes: usize) -> Access {
    Access { write, register, bytes, sign_extends: false, wide: false, writeback: None }
}

#[test]
fn reads_the_plain_forms() {
    // str w1, [x0, #28]
    assert_eq!(Access::decode(0xb900_1c01, AT), Some(access(true, 1, 4)));
    // ldr w2, [x0, #16]
    assert_eq!(Access::decode(0xb940_1002, AT), Some(access(false, 2, 4)));
    // stur w1, [x0, #-4]
    assert_eq!(Access::decode(0xb81f_c001, AT), Some(access(true, 1, 4)));
    // str w1, [x0, x2]
    assert_eq!(Access::decode(0xb822_6801, AT), Some(access(true, 1, 4)));
    // strb w1, [x0]
    assert_eq!(Access::decode(0x3900_0001, AT), Some(access(true, 1, 1)));
    // str x1, [x0]
    assert_eq!(Access::decode(0xf900_0001, AT), Some(Access { wide: true, ..access(true, 1, 8) }));
}

#[test]
fn moves_the_base_on_for_the_indexed_forms() {
    // str w1, [x0, #32]!: the access is at the new base.
    assert_eq!(Access::decode(0xb802_0c01, AT).unwrap().writeback, Some((0, AT)));
    // str w1, [x0], #-4: at the old base, which then moves back.
    assert_eq!(Access::decode(0xb81f_c401, AT).unwrap().writeback, Some((0, AT - 4)));
    // str w1, [sp, #-16]!
    let mut registers = Registers::start(1);
    Access::decode(0xb81f_0fe1, 0x8000).unwrap().finish(&mut registers, 0);
    assert_eq!(registers.sp, 0x8000);
}

#[test]
fn leaves_out_what_isnt_one_register_loaded_or_stored() {
    // stp, ldxr, ldadd, prfm, ldtr.
    for word in [0x2900_0801, 0x885f_7c01, 0xb821_0002, 0xf980_0000, 0xb840_0801] {
        assert_eq!(Access::decode(word, AT), None, "{word:#x}");
    }
}

#[test]
fn a_load_extends_as_its_form_says() {
    let mut registers = Registers::start(1);
    registers.x[3] = u64::MAX;
    // ldrsb x3, [x0]
    Access::decode(0x3980_0003, AT).unwrap().finish(&mut registers, 0x80);
    assert_eq!(registers.x[3], 0xffff_ffff_ffff_ff80);
    // ldrsh w3, [x0]: sign-extended to 32 bits, and the top half cleared.
    Access::decode(0x79c0_0003, AT).unwrap().finish(&mut registers, 0x8000);
    assert_eq!(registers.x[3], 0xffff_8000);
    // ldrsw x3, [x0]
    Access::decode(0xb980_0003, AT).unwrap().finish(&mut registers, 0x8000_0000);
    assert_eq!(registers.x[3], 0xffff_ffff_8000_0000);
    // ldr w2, [x0, #16]: only the bytes it reads.
    Access::decode(0xb940_1002, AT).unwrap().finish(&mut registers, 0x1_2345_6789);
    assert_eq!(registers.x[2], 0x2345_6789);
}

#[test]
fn a_store_takes_its_register_as_wide_as_it_says() {
    let mut registers = Registers::start(1);
    registers.x[1] = 0x1234_5678_9abc;
    assert_eq!(Access::decode(0xb900_1c01, AT).unwrap().stored(&registers), 0x5678_9abc);
    assert_eq!(Access::decode(0x3900_0001, AT).unwrap().stored(&registers), 0xbc);
    // str wzr, [x0, #40]
    registers.x[31 - 1] = 7;
    assert_eq!(Access::decode(0xb900_281f, AT).unwrap().stored(&registers), 0);
}
