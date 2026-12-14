//! Switching an instruction between its forms while it's edited: the forms its reference
//! entry lists, on a row of their own above the operands, which Left and Right step through.
//! `add`'s go x number, x register, w register, w number, so each step changes one thing.

use editor::{write_word, Action, Editor, Mode, Text};

fn press(editor: &mut Editor, actions: &[Action]) {
    for &action in actions {
        editor.act(action);
    }
}

fn row(editor: &Editor) -> String {
    let mut out = Text::<64>::new();
    write_word(editor.words()[editor.selected()], &mut out).unwrap();
    String::from_utf8(out.as_bytes().to_vec()).unwrap()
}

fn form(editor: &Editor) -> &'static str {
    editor.selected_form().unwrap().0.name
}

/// `add x0, x1, #5`, edited on its first operand, past its form.
fn editing_add() -> Editor {
    let mut editor = Editor::with_program(&[0x9100_1420]);
    press(&mut editor, &[Action::Confirm, Action::Down]);
    assert_eq!(row(&editor), "add x0, x1, #5");
    editor
}

#[test]
fn up_from_the_first_operand_reaches_the_form_and_down_comes_back() {
    let mut editor = editing_add();
    press(&mut editor, &[Action::Up]);
    assert_eq!(editor.mode(), Mode::Form);
    assert_eq!(editor.forms(), Some((0, 4)));
    press(&mut editor, &[Action::Down]);
    assert_eq!(editor.mode(), Mode::Instruction { operand: 0 });
}

#[test]
fn right_goes_to_the_register_form_keeping_the_registers() {
    let mut editor = editing_add();
    press(&mut editor, &[Action::Up, Action::Right]);
    assert_eq!(form(&editor), "ADD_64_addsub_shift");
    assert_eq!(editor.forms(), Some((1, 4)));
    assert_eq!(row(&editor), "add x0, x1, x0", "the number isn't a register, so that starts afresh");
    assert_eq!(editor.mode(), Mode::Form, "still on the form");
}

#[test]
fn the_forms_wrap_around_either_way() {
    let mut editor = editing_add();
    press(&mut editor, &[Action::Up, Action::Left]);
    assert_eq!(editor.forms(), Some((3, 4)));
    assert_eq!(form(&editor), "ADD_32_addsub_imm");
    assert_eq!(row(&editor), "add w0, w1, #5");
    press(&mut editor, &[Action::Right]);
    assert_eq!(row(&editor), "add x0, x1, #5", "and back, as it was");
}

#[test]
fn a_value_the_new_form_cannot_hold_starts_afresh() {
    // `add x0, x1, x2, lsl #40`: 32-bit forms shift by 31 at most.
    let mut editor = Editor::with_program(&[0x8b02_a020]);
    press(&mut editor, &[Action::Confirm, Action::Up, Action::Right]);
    assert_eq!(form(&editor), "ADD_32_addsub_shift");
    assert_eq!(row(&editor), "add w0, w1, w2");
}

#[test]
fn switching_marks_the_program_changed() {
    let mut editor = editing_add();
    editor.saved();
    press(&mut editor, &[Action::Up, Action::Right]);
    assert!(editor.unsaved());
}

#[test]
fn an_instruction_with_one_form_has_no_form_row() {
    // `smulh x0, x1, x2`
    let mut editor = Editor::with_program(&[0x9b42_7c20]);
    assert_eq!(editor.forms(), None);
    press(&mut editor, &[Action::Confirm, Action::Up]);
    assert_eq!(editor.mode(), Mode::Instruction { operand: 0 });
}

#[test]
fn done_and_back_leave_the_form_row_for_the_program() {
    for leave in [Action::Confirm, Action::Back] {
        let mut editor = editing_add();
        press(&mut editor, &[Action::Up, leave]);
        assert_eq!(editor.mode(), Mode::Program);
    }
}
