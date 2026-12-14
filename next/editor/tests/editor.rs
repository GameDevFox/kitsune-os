use aarch64::{decode, FORMS};
use editor::{write_word, Editor, Mode, Outcome, Text, MAX_FILE_BYTES, MAX_ROWS};
use editor::Action;

fn press(editor: &mut Editor, actions: &[Action]) {
    for &action in actions {
        editor.act(action);
    }
}

fn typed(editor: &mut Editor, text: &str) {
    for byte in text.bytes() {
        editor.act(Action::Char(byte));
    }
}

fn text(word: u32) -> String {
    let mut out = Text::<64>::new();
    write_word(word, &mut out).unwrap();
    String::from_utf8(out.as_bytes().to_vec()).unwrap()
}

fn rows(editor: &Editor) -> Vec<String> {
    editor.words().iter().map(|&word| text(word)).collect()
}

/// Inserts the first form whose mnemonic starts with `filter`, leaving its operands alone.
fn insert(editor: &mut Editor, filter: &str) {
    typed(editor, filter);
    press(editor, &[Action::Confirm, Action::Back]);
}

#[test]
fn every_form_inserted_reads_back_as_itself() {
    // A new instruction is its form's fixed bits, so this must hold for picking to work, for
    // every form offered for writing.
    for form in FORMS.iter().filter(|form| editor::reference::for_form(form.name).is_some()) {
        let (decoded, _) = decode(form.bits).unwrap_or_else(|| panic!("{} doesn't decode", form.name));
        assert_eq!(decoded.name, form.name);
    }
}

#[test]
fn typing_a_letter_opens_the_list_and_enter_inserts_below_moving_to_its_form() {
    let mut editor = Editor::new();
    typed(&mut editor, "a");
    assert_eq!(editor.mode(), Mode::Picking { chosen: 0 });
    assert!(editor.matches().all(|form| form.mnemonic.starts_with('a')));
    assert_eq!(editor.act(Action::Confirm), Outcome::Changed);
    assert_eq!(rows(&editor), ["add x0, x0, #0"]);
    assert_eq!(editor.mode(), Mode::Form, "it has more than one");
    assert!(editor.unsaved());

    // Below the selected row, which the new one becomes.
    press(&mut editor, &[Action::Back]);
    insert(&mut editor, "nop");
    press(&mut editor, &[Action::Up]);
    insert(&mut editor, "ret");
    assert_eq!(rows(&editor), ["add x0, x0, #0", "ret x30", "nop"]);
    assert_eq!(editor.selected(), 1);
}

#[test]
fn an_instruction_without_operands_stays_on_the_program() {
    let mut editor = Editor::new();
    typed(&mut editor, "nop");
    editor.act(Action::Confirm);
    assert_eq!(editor.mode(), Mode::Program);
    assert_eq!(editor.act(Action::Confirm), Outcome::Unchanged);
}

#[test]
fn the_list_narrows_as_you_type_and_closes_when_emptied() {
    let mut editor = Editor::new();
    typed(&mut editor, "s");
    let some = editor.matches().count();
    typed(&mut editor, "ub");
    let fewer = editor.matches().count();
    assert!(fewer < some && fewer > 0);
    assert!(editor.matches().all(|form| form.mnemonic.starts_with("sub")));
    // Down stops at the last.
    for _ in 0..fewer + 3 {
        editor.act(Action::Down);
    }
    assert_eq!(editor.mode(), Mode::Picking { chosen: fewer - 1 });
    press(&mut editor, &[Action::Back, Action::Back]);
    assert_eq!(editor.filter(), b"s");
    editor.act(Action::Back);
    assert_eq!(editor.mode(), Mode::Program);

    typed(&mut editor, "q");
    assert_eq!(editor.matches().count(), 0);
    assert_eq!(editor.act(Action::Confirm), Outcome::Unchanged);
    assert!(editor.words().is_empty());
}

#[test]
fn registers_cycle_with_left_and_right_and_wrap_around() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Right]);
    assert_eq!(rows(&editor), ["add x1, x0, #0"]);
    press(&mut editor, &[Action::Left, Action::Left]);
    // Register 31 is the stack pointer for add.
    assert_eq!(rows(&editor), ["add sp, x0, #0"]);
    press(&mut editor, &[Action::Down, Action::Left]);
    assert_eq!(rows(&editor), ["add sp, sp, #0"]);
}

#[test]
fn numbers_are_typed_and_only_go_in_when_they_fit() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down]);
    typed(&mut editor, "40");
    assert_eq!(rows(&editor), ["add x0, x0, #40"]);
    assert_eq!(editor.number(), Some((&b"40"[..], true)));
    // 12 bits at most, so 4095 goes in and 40950 doesn't.
    press(&mut editor, &[Action::Back, Action::Back]);
    typed(&mut editor, "4095");
    typed(&mut editor, "0");
    assert_eq!(editor.number(), Some((&b"40950"[..], false)));
    assert_eq!(rows(&editor), ["add x0, x0, #4095"]);
    editor.act(Action::Back);
    assert_eq!(editor.number(), Some((&b"4095"[..], true)));
    // Hex, and moving on drops what was typed.
    press(&mut editor, &[Action::Back, Action::Back, Action::Back, Action::Back]);
    typed(&mut editor, "0x3f");
    assert_eq!(rows(&editor), ["add x0, x0, #63"]);
    editor.act(Action::Down);
    assert_eq!(editor.number(), None);
}

#[test]
fn a_branch_takes_whole_instructions_either_way() {
    let mut editor = Editor::new();
    typed(&mut editor, "b");
    let chosen = editor.matches().position(|form| form.mnemonic == "b").unwrap();
    for _ in 0..chosen {
        editor.act(Action::Down);
    }
    editor.act(Action::Confirm);
    typed(&mut editor, "-8");
    assert_eq!(rows(&editor), ["b #-0x8"]);
    // Not a whole instruction.
    editor.act(Action::Back);
    typed(&mut editor, "6");
    assert_eq!(editor.number(), Some((&b"-6"[..], false)));
    assert_eq!(rows(&editor), ["b #-0x8"]);
    // Right moves on by an instruction.
    editor.act(Action::Right);
    assert_eq!(rows(&editor), ["b #-0x4"]);
}

#[test]
fn a_number_past_its_end_stays_put_on_right() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down]);
    typed(&mut editor, "4095");
    editor.act(Action::Right);
    assert_eq!(rows(&editor), ["add x0, x0, #4095"]);
    editor.act(Action::Left);
    assert_eq!(rows(&editor), ["add x0, x0, #4094"]);
}

#[test]
fn operands_stop_at_either_end_and_back_returns_to_the_program() {
    // `smulh x0, x1, x2`, which has one form, so nothing's above its first operand.
    let mut editor = Editor::with_program(&[0x9b42_7c20]);
    editor.act(Action::Confirm);
    editor.act(Action::Up);
    assert_eq!(editor.mode(), Mode::Instruction { operand: 0 });
    let operands = editor.selected_form().unwrap().0.operands.len();
    for _ in 0..operands + 2 {
        editor.act(Action::Down);
    }
    assert_eq!(editor.mode(), Mode::Instruction { operand: operands - 1 });
    assert_eq!(editor.act(Action::Back), Outcome::Changed);
    assert_eq!(editor.mode(), Mode::Program);
    assert_eq!(editor.act(Action::Back), Outcome::Unchanged);
}

#[test]
fn deleting_removes_the_row_and_keeps_a_row_selected() {
    let mut editor = Editor::new();
    assert_eq!(editor.act(Action::Delete), Outcome::Unchanged);
    for name in ["nop", "ret", "svc"] {
        insert(&mut editor, name);
    }
    editor.act(Action::Up);
    editor.act(Action::Delete);
    assert_eq!(rows(&editor), ["nop", "svc #0"]);
    assert_eq!(editor.selected(), 1);
    // The last row, so the selection moves up.
    editor.act(Action::Delete);
    assert_eq!(rows(&editor), ["nop"]);
    assert_eq!(editor.selected(), 0);
}

#[test]
fn moving_stops_at_the_ends_and_pages_jump() {
    let mut editor = Editor::new();
    for _ in 0..40 {
        insert(&mut editor, "nop");
    }
    press(&mut editor, &[Action::Home]);
    assert_eq!(editor.act(Action::Up), Outcome::Unchanged);
    editor.act(Action::PageDown);
    assert_eq!(editor.selected(), editor::PAGE_ROWS);
    editor.act(Action::End);
    assert_eq!(editor.selected(), 39);
    assert_eq!(editor.act(Action::Down), Outcome::Unchanged);
    editor.act(Action::PageUp);
    assert_eq!(editor.selected(), 39 - editor::PAGE_ROWS);
}

#[test]
fn a_full_program_takes_no_more() {
    let mut editor = Editor::new();
    for _ in 0..MAX_ROWS + 2 {
        insert(&mut editor, "nop");
    }
    assert_eq!(editor.words().len(), MAX_ROWS);
    assert_eq!(editor.mode(), Mode::Program);
}

#[test]
fn a_saved_program_loads_back_the_same_and_unchanged() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    editor.act(Action::Confirm);
    typed(&mut editor, "7");
    press(&mut editor, &[Action::Confirm]);
    insert(&mut editor, "ret");
    let mut file = [0; MAX_FILE_BYTES];
    let length = editor.save(&mut file);
    assert_eq!(length, 16 + 2 * 4);
    let loaded = Editor::load(&file[..length]).unwrap();
    assert_eq!(loaded.words(), editor.words());
    assert!(!loaded.unsaved());
    assert_eq!(loaded.mode(), Mode::Program);
}

#[test]
fn only_a_program_file_of_the_right_length_loads() {
    let mut editor = Editor::new();
    insert(&mut editor, "nop");
    let mut file = [0; MAX_FILE_BYTES];
    let length = editor.save(&mut file);
    assert!(Editor::load(&file[..length - 1]).is_none());
    assert!(Editor::load(&file[..length + 4]).is_none());
    let mut wrong = file;
    wrong[0] = b'X';
    assert!(Editor::load(&wrong[..length]).is_none());
    let mut version = file;
    version[8] = 2;
    assert!(Editor::load(&version[..length]).is_none());
    let mut too_many = file;
    too_many[12..16].copy_from_slice(&(MAX_ROWS as u32 + 1).to_le_bytes());
    assert!(Editor::load(&too_many[..length]).is_none());
    assert!(Editor::load(b"").is_none());
}

#[test]
fn a_word_no_form_knows_is_written_as_a_word() {
    assert_eq!(text(0), ".word 0x00000000");
    assert_eq!(text(0xd503201f), "nop");
}

#[test]
fn back_goes_back_a_step_but_never_leaves() {
    let mut editor = Editor::new();
    typed(&mut editor, "a");
    assert_eq!(editor.act(Action::Back), Outcome::Changed);
    assert_eq!(editor.mode(), Mode::Program);
    typed(&mut editor, "add");
    editor.act(Action::Confirm);
    assert_eq!(editor.mode(), Mode::Form);
    assert_eq!(editor.act(Action::Back), Outcome::Changed);
    assert_eq!(editor.mode(), Mode::Program);
    assert_eq!(editor.act(Action::Back), Outcome::Unchanged);
    // Leaving is the scene's, so the editor itself does nothing on it.
    assert_eq!(editor.act(Action::Leave), Outcome::Unchanged);
}

#[test]
fn look_up_names_the_instruction_in_view_in_every_mode() {
    let mut editor = Editor::new();
    assert_eq!(editor.act(Action::LookUp), Outcome::Unchanged);
    insert(&mut editor, "add");
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("add"));
    editor.act(Action::Confirm);
    assert_eq!(editor.mode(), Mode::Form);
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("add"));
    editor.act(Action::Down);
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("add"));
    editor.act(Action::Back);
    // In the list, the highlighted one, not the selected row's.
    typed(&mut editor, "subs");
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("subs"));
    assert!(matches!(editor.mode(), Mode::Picking { .. }));
}

/// A row read as an alias with a page of its own looks up that page, as the row shows it;
/// one that isn't an alias looks up its real instruction.
#[test]
fn a_row_read_as_an_alias_looks_up_the_alias() {
    // `cmp x0, #10`, `mov x0, x1`, and `subs x0, x1, #1`.
    let mut editor = Editor::with_program(&[0xf100_281f, 0xaa01_03e0, 0xf100_0420]);
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("cmp"));
    editor.act(Action::Down);
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("mov"));
    editor.act(Action::Down);
    assert_eq!(editor.act(Action::LookUp), Outcome::LookUp("subs"));
}

#[test]
fn back_erases_a_typed_digit_before_it_ends_the_edit() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down]);
    typed(&mut editor, "12");
    editor.act(Action::Back);
    assert_eq!(editor.number(), Some((&b"1"[..], true)));
    editor.act(Action::Back);
    assert_eq!(editor.mode(), Mode::Instruction { operand: 2 });
    editor.act(Action::Back);
    assert_eq!(editor.mode(), Mode::Program);
}

#[test]
fn the_list_offers_only_forms_meant_for_writing() {
    let mut editor = Editor::new();
    typed(&mut editor, "add");
    let offered: Vec<&str> = editor.matches().map(|form| form.name).collect();
    assert_eq!(offered, ["ADD_64_addsub_imm", "ADD_32_addsub_imm", "ADDS_64S_addsub_imm", "ADDS_32S_addsub_imm", "ADD_64_addsub_shift", "ADD_32_addsub_shift", "ADDS_64_addsub_shift", "ADDS_32_addsub_shift"], "both entries' register forms, through their entries");
    press(&mut editor, &[Action::Back, Action::Back, Action::Back]);
    typed(&mut editor, "sub");
    let offered: Vec<&str> = editor.matches().map(|form| form.name).collect();
    assert!(offered.contains(&"SUB_64_addsub_shift") && offered.contains(&"SUBS_64_addsub_shift"), "{offered:?}");
    press(&mut editor, &[Action::Back, Action::Back, Action::Back]);
    typed(&mut editor, "bic");
    assert_eq!(editor.matches().count(), 0, "it has a page, for the catalogue, but isn't in the table");
}

#[test]
fn a_shift_type_steps_only_through_those_its_form_allows() {
    // `add x2, x1, x2`, a register form, which has no rotate.
    let mut editor = Editor::with_program(&[0x8b02_0022]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down, Action::Down, Action::Left]);
    assert_eq!(rows(&editor), ["add x2, x1, x2, asr #0"], "round from lsl to asr, past ror");
    // `orr` has one, the last.
    let mut editor = Editor::with_program(&[0xaa02_0020]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down, Action::Down, Action::Left]);
    assert_eq!(rows(&editor), ["orr x0, x1, x2, ror #0"]);
}

#[test]
fn a_pstate_field_steps_through_the_named_ones() {
    // `msr DAIFSet, #3`, then on to DAIFClr, the last, and round to UAO, the first.
    let mut editor = Editor::with_program(&[0xd503_43df]);
    press(&mut editor, &[Action::Confirm, Action::Right]);
    assert_eq!(rows(&editor), ["msr DAIFClr, #3"]);
    editor.act(Action::Right);
    assert_eq!(rows(&editor), ["msr UAO, #3"]);
}

#[test]
fn a_pairs_offset_steps_a_whole_register_at_a_time() {
    // `ldp x29, x30, [sp], #16`.
    let mut editor = Editor::with_program(&[0xa8c1_7bfd]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down, Action::Down, Action::Right]);
    assert_eq!(rows(&editor), ["ldp x29, x30, [sp], #24"]);
}

#[test]
fn adrps_offset_steps_a_page_at_a_time() {
    // `adrp x2, #0x1000`.
    let mut editor = Editor::with_program(&[0xb000_0002]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Right]);
    assert_eq!(rows(&editor), ["adrp x2, #0x2000"]);
}

#[test]
fn tbzs_bit_steps_into_the_top_half_and_its_register_widens() {
    // `tbz w0, #31, #0x8`.
    let mut editor = Editor::with_program(&[0x36f8_0040]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Right]);
    assert_eq!(rows(&editor), ["tbz x0, #32, #0x8"]);
}

#[test]
fn a_logical_number_steps_by_one_though_few_are_patterns() {
    // `and x0, x1, #0xff`.
    let mut editor = Editor::with_program(&[0x9240_1c20]);
    press(&mut editor, &[Action::Confirm, Action::Down, Action::Down, Action::Down, Action::Right]);
    assert_eq!(rows(&editor), ["and x0, x1, #0x100"]);
}
