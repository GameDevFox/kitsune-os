use aarch64::{encode, FORMS};
use editor::branch::{landing, target, write_address};
use editor::{Action, Editor, Text};

fn word(name: &str, values: &[i64]) -> u32 {
    encode(FORMS.iter().find(|form| form.name == name).unwrap(), values).unwrap()
}

#[test]
fn a_branch_lands_its_offset_from_its_own_address() {
    assert_eq!(target(word("B_only_branch_imm", &[-12]), 3), Some(0));
    assert_eq!(target(word("B_only_branch_imm", &[0]), 3), Some(12));
    assert_eq!(target(word("B_only_branch_imm", &[-8]), 1), Some(-4));
    // Where the offset isn't the first operand.
    assert_eq!(target(word("B_only_condbranch", &[1, 8]), 2), Some(16));
    assert_eq!(target(word("CBZ_64_compbranch", &[5, 8]), 2), Some(16));
}

#[test]
fn adr_points_its_offset_from_itself_and_adrp_from_its_page() {
    assert_eq!(landing(word("ADR_only_pcreladdr", &[0, 6]), 0x8_0004), Some(0x8_000a));
    assert_eq!(landing(word("ADR_only_pcreladdr", &[0, -6]), 0x8_0004), Some(0x7_fffe));
    assert_eq!(landing(word("ADRP_only_pcreladdr", &[0, 0x2000]), 0x8_0ffc), Some(0x8_2000));
    assert_eq!(landing(word("ADRP_only_pcreladdr", &[0, -0x1000]), 0x8_0004), Some(0x7_f000));
    // Rows count from the program's start, which is on a page.
    assert_eq!(target(word("ADRP_only_pcreladdr", &[0, 0x1000]), 1025), Some(0x2000));
}

#[test]
fn anything_else_lands_nowhere() {
    assert_eq!(target(word("ADD_64_addsub_imm", &[0, 1, 4, 0]), 3), None);
    assert_eq!(target(word("RET_64R_branch_reg", &[30]), 3), None);
    assert_eq!(target(0, 3), None);
}

#[test]
fn addresses_are_written_as_the_address_column_does() {
    let written = |address| {
        let mut out = Text::<16>::new();
        write_address(address, &mut out).unwrap();
        String::from_utf8(out.as_bytes().to_vec()).unwrap()
    };
    assert_eq!(written(0), "0000");
    assert_eq!(written(0x24), "0024");
    assert_eq!(written(-4), "-0004");
}

#[test]
fn ret_starts_at_the_link_register_however_its_inserted() {
    let ret = word("RET_64R_branch_reg", &[30]);
    let mut editor = Editor::new();
    editor.insert_instruction("ret");
    assert_eq!(editor.words(), [ret]);
    let mut editor = Editor::new();
    for byte in *b"ret" {
        editor.act(Action::Char(byte));
    }
    editor.act(Action::Confirm);
    assert_eq!(editor.words(), [ret]);
}
