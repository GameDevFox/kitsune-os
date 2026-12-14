//! `adr` and `adrp`, which make an address near the instruction: `adr` in bytes, `adrp` in
//! 4 KB pages, its offset split across two fields.

use aarch64::{decode, encode, write, Error, FORMS};

fn read(word: u32) -> String {
    let (form, values) = decode(word).unwrap_or_else(|| panic!("{word:#010x} doesn't decode"));
    let mut out = String::new();
    write(form, &values[..form.operands.len()], &mut out).unwrap();
    out
}

#[test]
fn an_offset_is_read_whole_from_its_two_fields() {
    let cases: [(u32, &str); 6] = [
        (0x1000_0080, "adr x0, #0x10"),
        (0x10ff_ffe1, "adr x1, #-0x4"),
        (0x707f_ffe0, "adr x0, #0xfffff"),
        (0xb000_0002, "adrp x2, #0x1000"),
        (0xd0ff_ffe3, "adrp x3, #-0x2000"),
        (0x9080_0000, "adrp x0, #-0x100000000"),
    ];
    for (word, text) in cases {
        assert_eq!(read(word), text, "{word:#010x}");
    }
}

#[test]
fn adrp_takes_only_whole_pages_within_its_reach() {
    let adrp = FORMS.iter().find(|form| form.name == "ADRP_only_pcreladdr").unwrap();
    assert_eq!(encode(adrp, &[2, 0x1000]), Ok(0xb000_0002));
    assert_eq!(encode(adrp, &[2, 0x1004]), Err(Error::Unencodable { operand: 1 }));
    assert_eq!(encode(adrp, &[2, 1 << 32]), Err(Error::Unencodable { operand: 1 }));
    let adr = FORMS.iter().find(|form| form.name == "ADR_only_pcreladdr").unwrap();
    assert_eq!(encode(adr, &[1, -4]), Ok(0x10ff_ffe1));
    assert_eq!(encode(adr, &[1, 1 << 20]), Err(Error::Unencodable { operand: 1 }));
}
