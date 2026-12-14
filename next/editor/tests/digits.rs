use actions::digits::Digits;
use editor::{write_word, Action, Editor, Mode};

/// An editor on `operand` of one new instruction, past its form, which it starts on.
fn on(mnemonic: &str, operand: usize) -> Editor {
    let mut editor = Editor::new();
    editor.insert_instruction(mnemonic);
    if editor.mode() == Mode::Form {
        editor.act(Action::Down);
    }
    (0..operand).for_each(|_| {
        editor.act(Action::Down);
    });
    editor
}

fn entering(mnemonic: &str, operand: usize, digits: &str) -> Editor {
    let mut editor = on(mnemonic, operand);
    editor.act(Action::EnterNumber);
    enter(&mut editor, digits);
    editor
}

fn enter(editor: &mut Editor, digits: &str) {
    for digit in digits.bytes() {
        editor.act(Action::Char(digit));
    }
}

fn row(editor: &Editor) -> String {
    let mut out = String::new();
    write_word(editor.words()[0], &mut out).unwrap();
    out
}

/// The number as shown, and whether it fits, while one's being entered.
fn shown(editor: &Editor) -> Option<(String, bool)> {
    let Mode::Digits(entry) = editor.mode() else { return None };
    let mut out = String::new();
    entry.number.write(&mut out).unwrap();
    Some((out, entry.number.fits()))
}

fn some(text: &str, fits: bool) -> Option<(String, bool)> {
    Some((text.to_string(), fits))
}

#[test]
fn digits_come_in_from_the_right_and_the_last_one_finishes() {
    let mut editor = entering("movz", 1, "");
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #0".into(), some("0x____", true)));
    enter(&mut editor, "f");
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #15".into(), some("0x___f", true)));
    enter(&mut editor, "e2");
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #4066".into(), some("0x_fe2", true)));
    enter(&mut editor, "0");
    assert_eq!((row(&editor), editor.mode()), ("movz x0, #65056".into(), Mode::Instruction { operand: 1 }));
}

#[test]
fn leading_zeros_count_as_digits() {
    let editor = entering("movz", 1, "00");
    assert_eq!(shown(&editor), some("0x__00", true));
}

#[test]
fn finishing_early_keeps_the_number_so_far() {
    let mut editor = entering("movz", 1, "24");
    editor.act(Action::Confirm);
    assert_eq!((row(&editor), editor.mode()), ("movz x0, #36".into(), Mode::Instruction { operand: 1 }));
    assert!(editor.unsaved());
}

#[test]
fn erasing_goes_back_to_the_old_number_then_out() {
    let mut editor = entering("movz", 1, "1234");
    editor.act(Action::EnterNumber);
    enter(&mut editor, "ab");
    editor.act(Action::Back);
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #10".into(), some("0x___a", true)));
    editor.act(Action::Back);
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #4660".into(), some("0x____", true)));
    editor.act(Action::Back);
    assert_eq!((row(&editor), editor.mode()), ("movz x0, #4660".into(), Mode::Instruction { operand: 1 }));
}

#[test]
fn finishing_with_nothing_entered_changes_nothing() {
    let mut editor = entering("movz", 1, "1234");
    editor.act(Action::EnterNumber);
    editor.act(Action::Confirm);
    assert_eq!((row(&editor), editor.mode()), ("movz x0, #4660".into(), Mode::Instruction { operand: 1 }));
}

#[test]
fn a_number_that_doesnt_fit_stays_open_to_be_put_right() {
    // Multiples of 8, up to 0x7ff8.
    let mut editor = entering("ldr", 2, "7");
    assert_eq!((row(&editor), shown(&editor)), ("ldr x0, [x0, #0]".into(), some("0x___7", false)));
    editor.act(Action::Confirm);
    assert_eq!(shown(&editor), some("0x___7", false));
    enter(&mut editor, "ff9");
    assert_eq!((row(&editor), shown(&editor)), ("ldr x0, [x0, #0]".into(), some("0x7ff9", false)));
    // There's no room for more.
    enter(&mut editor, "1");
    assert_eq!(shown(&editor), some("0x7ff9", false));
    editor.act(Action::Back);
    enter(&mut editor, "8");
    assert_eq!((row(&editor), editor.mode()), ("ldr x0, [x0, #32760]".into(), Mode::Instruction { operand: 2 }));
}

#[test]
fn the_rest_of_the_instruction_stays() {
    let mut editor = on("add", 0);
    editor.act(Action::Right);
    editor.act(Action::Down);
    editor.act(Action::Down);
    editor.act(Action::EnterNumber);
    enter(&mut editor, "fff");
    assert_eq!((row(&editor), editor.mode()), ("add x1, x0, #4095".into(), Mode::Instruction { operand: 2 }));
}

#[test]
fn its_open_only_while_entering_and_needs_an_operand() {
    assert_eq!(on("movz", 1).digits(), Digits::Ready);
    assert_eq!(entering("movz", 1, "1").digits(), Digits::Open);
    assert_eq!(entering("movz", 1, "1234").digits(), Digits::Ready);
    let mut editor = on("nop", 0);
    assert_eq!(editor.digits(), Digits::None);
    editor.act(Action::EnterNumber);
    assert_eq!(editor.mode(), Mode::Program);
}

/// Each with as many digits as it takes, so it closes by itself.
#[test]
fn every_kind_of_operand_takes_digits() {
    for (mnemonic, operand, digits, expected) in [
        ("movz", 0, "1e", "movz x30, #0"),
        ("movz", 2, "30", "movz x0, #0, lsl #48"),
        ("add", 3, "c", "add x0, x0, #0, lsl #12"),
        ("b.cond", 0, "b", "b.lt #0x0"),
        ("mrs", 1, "c000", "mrs x0, MIDR_EL1"),
        ("b", 0, "0000010", "b #0x10"),
    ] {
        let editor = entering(mnemonic, operand, digits);
        assert_eq!((row(&editor).as_str(), editor.mode()), (expected, Mode::Instruction { operand }));
    }
}

#[test]
fn a_minus_flips_the_sign_at_any_point() {
    let mut editor = entering("b", 0, "-");
    assert_eq!((row(&editor), shown(&editor)), ("b #0x0".into(), some("-0x_______", true)));
    enter(&mut editor, "4c");
    assert_eq!((row(&editor), shown(&editor)), ("b #-0x4c".into(), some("-0x_____4c", true)));
    enter(&mut editor, "-");
    assert_eq!((row(&editor), shown(&editor)), ("b #0x4c".into(), some("0x_____4c", true)));
    enter(&mut editor, "-");
    editor.act(Action::Confirm);
    assert_eq!((row(&editor), editor.mode()), ("b #-0x4c".into(), Mode::Instruction { operand: 0 }));
    // The furthest back there is, which has no match forwards.
    assert_eq!(row(&entering("b", 0, "-8000000")), "b #-0x8000000");
    assert_eq!(shown(&entering("b", 0, "8000000")), some("0x8000000", false));
}

#[test]
fn a_minus_does_nothing_where_numbers_have_no_sign() {
    assert_eq!(shown(&entering("movz", 1, "1-2")), some("0x__12", true));
}

#[test]
fn starting_drops_a_number_being_typed() {
    let mut editor = on("movz", 1);
    enter(&mut editor, "12");
    editor.act(Action::EnterNumber);
    assert_eq!(editor.number(), None);
    editor.act(Action::Back);
    assert_eq!(row(&editor), "movz x0, #12");
}

#[test]
fn giving_up_on_a_number_saved_part_way_needs_saving_again() {
    let mut editor = entering("movz", 1, "1");
    editor.saved();
    editor.act(Action::Back);
    assert_eq!(row(&editor), "movz x0, #0");
    assert!(editor.unsaved());
}

/// Decimal entry, through the editor: the triggers make room, the digits go in from the left,
/// and the operand's range greys what can't go in, a load's offset being multiples of 8.
#[test]
fn a_number_entered_in_decimal_follows_its_operands_range() {
    let mut editor = on("movz", 1);
    editor.act(Action::EnterNumber);
    editor.act(Action::MoreDigits);
    editor.act(Action::MoreDigits);
    enter(&mut editor, "3e");
    assert_eq!((row(&editor), shown(&editor)), ("movz x0, #992".into(), some("0x3e_", true)));
    enter(&mut editor, "8");
    assert_eq!((row(&editor), editor.mode()), ("movz x0, #1000".into(), Mode::Instruction { operand: 1 }));

    let mut load = on("ldr", 2);
    load.act(Action::EnterNumber);
    load.act(Action::MoreDigits);
    load.act(Action::MoreDigits);
    enter(&mut load, "3e");
    let Mode::Digits(entry) = load.mode() else { panic!("still entering") };
    let lit: Vec<i64> = (0..16).filter(|&digit| entry.number.possible(digit)).map(|digit| entry.number.total_if(digit)).collect();
    assert_eq!(lit, [992, 1000]);
}
