use actions::digits::Digits;
use editor::{Action, Editor, Mode, Outcome};

/// Where each test starts, which none of them jump to.
const START: usize = 2;

/// A program of `rows`, with an address being entered.
fn jumping(rows: usize, digits: &str) -> Editor {
    let mut editor = Editor::new();
    for _ in 0..rows {
        editor.insert_instruction("nop");
    }
    editor.saved();
    editor.go_to(START);
    editor.jump();
    for digit in digits.bytes() {
        editor.act(Action::Char(digit));
    }
    editor
}

fn shown(editor: &Editor) -> Option<(String, bool)> {
    let Mode::Jumping(number) = editor.mode() else { return None };
    let mut out = String::new();
    number.write(&mut out).unwrap();
    Some((out, number.fits()))
}

#[test]
fn the_last_digit_goes_there() {
    let mut editor = jumping(100, "0");
    assert_eq!((editor.selected(), editor.digits(), shown(&editor)), (START, Digits::Open, Some(("0x__0".into(), true))));
    editor.act(Action::Char(b'6'));
    assert_eq!(editor.selected(), START);
    editor.act(Action::Char(b'4'));
    assert_eq!((editor.selected(), editor.mode()), (0x64 / 4, Mode::Program));
    assert!(!editor.unsaved());
}

#[test]
fn finishing_early_goes_there_too() {
    for (digits, row) in [("64", 0x64 / 4), ("0", 0)] {
        let mut editor = jumping(100, digits);
        editor.act(Action::Confirm);
        assert_eq!((editor.selected(), editor.mode()), (row, Mode::Program));
    }
}

#[test]
fn any_byte_of_an_instruction_finds_it_up_to_the_last() {
    assert_eq!(jumping(100, "067").selected(), 0x64 / 4);
    // 64 rows end at 0xff, so two digits do, and 65 need three.
    assert_eq!((jumping(64, "04").selected(), jumping(64, "ff").selected()), (1, 63));
    assert_eq!(shown(&jumping(65, "04")), Some(("0x_04".into(), true)));
}

#[test]
fn past_the_end_stays_open_to_be_put_right() {
    let mut editor = jumping(100, "190");
    assert_eq!(shown(&editor), Some(("0x190".into(), false)));
    editor.act(Action::Confirm);
    assert_eq!(shown(&editor), Some(("0x190".into(), false)));
    editor.act(Action::Back);
    editor.act(Action::Char(b'-'));
    assert_eq!(shown(&editor), Some(("0x_19".into(), true)));
    assert_eq!(jumping(100, "18f").selected(), 99);
}

#[test]
fn giving_up_or_entering_nothing_stays_put() {
    for action in [Action::Back, Action::Confirm] {
        let mut editor = jumping(100, "");
        editor.act(action);
        assert_eq!((editor.selected(), editor.mode()), (START, Mode::Program));
    }
}

#[test]
fn it_leaves_whatever_was_open_and_needs_a_program() {
    let mut editor = jumping(3, "");
    editor.act(Action::Back);
    editor.act(Action::Char(b's'));
    editor.jump();
    assert_eq!((editor.filter(), shown(&editor)), (&b""[..], Some(("0x_".into(), true))));
    assert_eq!(Editor::new().jump(), Outcome::Unchanged);
}
