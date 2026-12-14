use actions::codes::{two, Codes, BUTTONS};
use editor::rows::{at, buttons, codes, Place, FURTHER, MOST};
use editor::{Action, Editor, Mode};
use gip::Button::{self, Down, Left, Right, Up, A, B, X, Y};

fn row(first: Button, second: Button) -> Option<usize> {
    match place(first, second) {
        Some(Place::Line(line)) => Some(line),
        _ => None,
    }
}

fn place(first: Button, second: Button) -> Option<Place> {
    let place = |button| BUTTONS.iter().position(|&code| code == button).unwrap();
    at(two(place(first), place(second)))
}

/// Pinned, as fingers learn them: four rows to a first button, A, B, X, Y down the screen.
#[test]
fn codes_go_down_the_screen() {
    for (line, (first, second)) in [(A, A), (A, B), (A, X), (A, Y), (B, A)].into_iter().enumerate() {
        assert_eq!(row(first, second), Some(line));
    }
    assert_eq!(row(Down, B), Some(21));
    assert_eq!(row(Right, Y), Some(31));
    // A row's second button is never the D-pad.
    assert_eq!(place(A, Down), None);
    // No first button is that far along.
    assert_eq!(at(two(BUTTONS.len(), 0)), None);
}

/// Pinned too, the user's choice.
#[test]
fn a_direction_twice_goes_further() {
    assert_eq!(place(Up, Up), Some(Place::Start));
    assert_eq!(place(Down, Down), Some(Place::End));
    assert_eq!(place(Right, Right), Some(Place::Address));
    assert_eq!((place(Left, Left), place(Up, Down), place(Down, Up)), (None, None, None));
    for (twice, expected) in FURTHER {
        assert_eq!(place(BUTTONS[twice], BUTTONS[twice]), Some(expected));
    }
}

#[test]
fn each_row_shows_the_code_that_picks_it() {
    for line in 0..MOST {
        let [first, second] = buttons(line);
        assert_eq!(row(first, second), Some(line));
    }
}

#[test]
fn only_rows_showing_have_codes() {
    assert_eq!(codes(0), Codes::None);
    assert_eq!(codes(1), Codes::Two([0b1, 0, 0, 0, 1 << 4, 1 << 5, 0, 1 << 7]));
    assert_eq!(codes(6), Codes::Two([0b1111, 0b11, 0, 0, 1 << 4, 1 << 5, 0, 1 << 7]));
    assert_eq!(codes(MOST), Codes::Two([0xf, 0xf, 0xf, 0xf, 0x1f, 0x2f, 0xf, 0x8f]));
    // A longer program shows no more than fit.
    assert_eq!(codes(MOST + 9), codes(MOST));
}

#[test]
fn going_to_a_row_leaves_whatever_was_open() {
    let mut editor = Editor::new();
    for mnemonic in ["add", "nop", "sub"] {
        editor.insert_instruction(mnemonic);
    }
    let words = editor.words().to_vec();
    editor.act(Action::Down);
    assert_eq!(editor.mode(), Mode::Instruction { operand: 0 });
    editor.act(Action::Char(b'-'));
    editor.go_to(1);
    assert_eq!((editor.selected(), editor.mode(), editor.number()), (1, Mode::Program, None));
    editor.act(Action::Char(b's'));
    editor.go_to(0);
    assert_eq!((editor.selected(), editor.mode(), editor.filter()), (0, Mode::Program, &b""[..]));
    // There's no such row.
    editor.go_to(3);
    assert_eq!(editor.selected(), 0);
    assert_eq!(editor.words(), words);
}
