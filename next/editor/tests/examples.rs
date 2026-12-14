use std::collections::HashSet;

use editor::examples::{at, buttons, code, codes, copy_name, first, Codes, Spot, EXAMPLES, MOST};
use editor::programs::{Column, List, ListOutcome, Name};
use editor::{write_word, Action, Editor, Text};
use gip::Button;

fn listing(words: &[u32]) -> Vec<String> {
    words
        .iter()
        .map(|&word| {
            let mut text = Text::<64>::new();
            write_word(word, &mut text).unwrap();
            String::from_utf8(text.as_bytes().to_vec()).unwrap()
        })
        .collect()
}

fn name(shown: &str) -> Name {
    Name::from_file(format!("{shown}.prg").as_bytes()).unwrap()
}

#[test]
fn every_example_is_what_it_says() {
    let expected: [(&str, &[&str]); 10] = [
        ("add", &["movz x0, #40", "add x0, x0, #2"]),
        ("copy", &["movz x0, #7", "mov x1, x0"]),
        ("big-number", &["movz x0, #48879", "movk x0, #57005, lsl #16"]),
        ("memory", &["movz x1, #32768", "movz x0, #7", "str x0, [x1, #0]", "ldr x2, [x1, #0]"]),
        ("count-up", &["movz x0, #0", "add x0, x0, #1", "subs x1, x0, #10", "b.ne #-0x8"]),
        ("count-down", &["movz x0, #10", "subs x0, x0, #1", "b.ne #-0x4"]),
        ("call", &["movz x0, #5", "bl #0xc", "bl #0x8", "svc #0", "add x0, x0, #10", "ret x30"]),
        ("stack", &["sub sp, sp, #16", "str x30, [sp, #0]", "movz x0, #1", "bl #0x10", "ldr x30, [sp, #0]", "add sp, sp, #16", "ret x30", "add x0, x0, #1", "ret x30"]),
        ("forever", &["add x0, x0, #1", "b #-0x4"]),
        ("off-limits", &["movz x1, #8, lsl #16", "ldr x0, [x1, #0]"]),
    ];
    for (example, (name, lines)) in EXAMPLES.iter().zip(expected) {
        assert_eq!(example.name, name);
        assert_eq!(listing(example.words), lines, "{name}");
        // A copy can take its name, with room for a number.
        assert!(Name::numbered(example.name.as_bytes(), Some(99)).is_some(), "{name}");
        assert!(!example.about.is_empty());
    }
    assert_eq!(EXAMPLES.iter().map(|example| example.name).collect::<HashSet<_>>().len(), EXAMPLES.len());
}

#[test]
fn a_copy_takes_the_examples_name_or_the_first_number_free() {
    let add = &EXAMPLES[0];
    assert_eq!(copy_name(add, &[]).unwrap().file(), b"add.prg");
    assert_eq!(copy_name(add, &[name("add"), name("add-3")]).unwrap().file(), b"add-2.prg");
    assert_eq!(copy_name(add, &[name("add"), name("add-2"), name("copy")]).unwrap().file(), b"add-3.prg");
}

#[test]
fn a_numbered_name_must_fit() {
    assert_eq!(Name::numbered(b"program-", Some(7)).unwrap().file(), b"program-7.prg");
    assert_eq!(Name::automatic(12), name("program-12"));
    assert!(Name::numbered(b"twenty-bytes-long-xx", None).is_some());
    assert!(Name::numbered(b"twenty-bytes-long-xx", Some(1)).is_none());
}

#[test]
fn an_example_opens_as_an_unsaved_program_of_its_words() {
    let editor = Editor::with_program(EXAMPLES[6].words);
    assert_eq!(editor.words(), EXAMPLES[6].words);
    assert!(editor.unsaved());
}

#[test]
fn programs_have_action_buttons_second_and_examples_directions() {
    assert_eq!(buttons(Spot::Line(0)), [Button::A, Button::A]);
    assert_eq!(buttons(Spot::Line(5)), [Button::B, Button::B]);
    assert_eq!(buttons(Spot::Example(0)), [Button::A, Button::Up]);
    assert_eq!(buttons(Spot::Example(9)), [Button::X, Button::Down]);
    let spots = (0..MOST).map(Spot::Line).chain((0..EXAMPLES.len()).map(Spot::Example));
    let mut seen = HashSet::new();
    for spot in spots {
        assert_eq!(at(code(spot)), Some(spot));
        assert_eq!(first(spot), code(spot) as usize / 8);
        assert!(seen.insert(code(spot)), "{spot:?}");
    }
    // Past the examples, a direction second is nothing.
    assert_eq!(at(code(Spot::Example(9)) + 1), None);
}

#[test]
fn only_what_shows_is_offered() {
    let Codes::Two(seconds) = codes(3, true) else { panic!() };
    // A's seconds: the first three rows, and the first four examples.
    assert_eq!(seconds[0], 0b1111_0111);
    assert_eq!(seconds[2], 0b0011_0000);
    assert_eq!(seconds[3], 0);
    let count = |showing| match codes(showing, true) {
        Codes::Two(seconds) => seconds.iter().map(|byte| byte.count_ones() as usize).sum::<usize>(),
        _ => 0,
    };
    assert_eq!(count(0), EXAMPLES.len());
    assert_eq!(count(MOST), MOST + EXAMPLES.len());
}

fn list(files: &[&str]) -> List {
    let mut list = List::new();
    for file in files {
        list.add_file(file.as_bytes());
    }
    list
}

#[test]
fn right_and_left_move_between_the_columns_each_keeping_its_place() {
    let mut list = list(&["a.prg", "b.prg"]);
    assert_eq!(list.act(Action::Down), ListOutcome::Changed);
    assert_eq!(list.act(Action::Right), ListOutcome::Changed);
    assert_eq!(list.column(), Column::Examples);
    assert_eq!(list.act(Action::Down), ListOutcome::Changed);
    assert_eq!(list.act(Action::Down), ListOutcome::Changed);
    assert_eq!(list.act(Action::Up), ListOutcome::Changed);
    assert_eq!(list.example(), 1);
    assert_eq!(list.act(Action::Confirm), ListOutcome::Example(1));
    assert_eq!(list.act(Action::Right), ListOutcome::Unchanged);
    assert_eq!(list.act(Action::Left), ListOutcome::Changed);
    assert_eq!((list.column(), list.selected()), (Column::Programs, 1));
    assert_eq!(list.act(Action::Confirm), ListOutcome::Open(name("a")));
}

#[test]
fn the_examples_column_moves_within_itself_and_deletes_nothing() {
    let mut list = list(&["a.prg"]);
    list.act(Action::Right);
    assert_eq!(list.act(Action::Up), ListOutcome::Unchanged);
    assert_eq!(list.act(Action::End), ListOutcome::Changed);
    assert_eq!(list.example(), EXAMPLES.len() - 1);
    assert_eq!(list.act(Action::Down), ListOutcome::Unchanged);
    assert_eq!(list.act(Action::PageUp), ListOutcome::Changed);
    assert_eq!(list.act(Action::Home), ListOutcome::Unchanged);
    assert_eq!(list.act(Action::PageDown), ListOutcome::Changed);
    assert_eq!(list.act(Action::Delete), ListOutcome::Unchanged);
    assert_eq!(list.asking(), None);
    assert_eq!(list.act(Action::Back), ListOutcome::Back);
}

#[test]
fn a_code_opens_the_row_on_the_screen_or_an_example() {
    let files: Vec<String> = (1..=40).map(|number| format!("p{number:02}.prg")).collect();
    let mut list = list(&files.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(0)))), ListOutcome::New);
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(2)))), ListOutcome::Open(name("p02")));
    // Scrolled down, the same code is whatever's on that line now.
    list.act(Action::End);
    assert_eq!(list.scroll(32), 9);
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(2)))), ListOutcome::Open(name("p11")));
    assert_eq!(list.selected(), 11);
    assert_eq!(list.act(Action::Trigger(code(Spot::Example(4)))), ListOutcome::Example(4));
    assert_eq!((list.column(), list.example()), (Column::Examples, 4));
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(1)))), ListOutcome::Open(name("p10")));
    assert_eq!(list.column(), Column::Programs);
}

#[test]
fn a_code_for_a_line_with_nothing_on_it_does_nothing() {
    let mut list = list(&["a.prg"]);
    list.scroll(32);
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(2)))), ListOutcome::Unchanged);
    assert_eq!(list.selected(), 0);
    // Nor one for a line below the screen's.
    list.scroll(1);
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(1)))), ListOutcome::Unchanged);
}

#[test]
fn a_code_while_asking_to_delete_keeps_the_program() {
    let mut list = list(&["a.prg"]);
    list.act(Action::Down);
    list.act(Action::Delete);
    assert_eq!(list.act(Action::Trigger(code(Spot::Line(1)))), ListOutcome::Changed);
    assert_eq!(list.asking(), None);
}

#[test]
fn coming_back_from_editing_a_copy_selects_it_among_the_programs() {
    let mut list = list(&["a.prg", "add.prg"]);
    list.act(Action::Right);
    list.select(name("add"));
    assert_eq!((list.column(), list.selected()), (Column::Programs, 2));
}

#[test]
fn the_list_offers_a_code_for_each_row_on_the_screen_and_no_more() {
    let offered = |list: &List| match list.codes() {
        Codes::Two(seconds) => seconds.iter().map(|byte| (byte & 0x0F).count_ones() as usize).sum::<usize>(),
        _ => 0,
    };
    let mut short = list(&["a.prg", "b.prg"]);
    short.scroll(32);
    assert_eq!(offered(&short), 3);
    let files: Vec<String> = (1..=40).map(|number| format!("p{number:02}.prg")).collect();
    let mut long = list(&files.iter().map(String::as_str).collect::<Vec<_>>());
    long.scroll(5);
    assert_eq!(offered(&long), 5);
    long.act(Action::End);
    assert_eq!(long.scroll(5), 36);
    assert_eq!(offered(&long), 5);
}
