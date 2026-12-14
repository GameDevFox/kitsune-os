use actions::codes::{two, Codes, BUTTONS};
use editor::reference::find;
use editor::{write_word, Editor, Mode, Text};
use editor::table::{at, codes, entry, Command, Entry, GROUPS};
use gip::Button;

fn insert(first: Button, second: Button) -> Option<&'static str> {
    let place = |button| BUTTONS.iter().position(|&code| code == button).unwrap();
    at(two(place(first), place(second)))
}

#[test]
fn every_instruction_has_one_code() {
    let placed: Vec<&str> = GROUPS.iter().flatten().flat_map(|group| group.items.iter().flatten().copied()).collect();
    // Every page is in the catalogue, but only the hand-picked are in the table.
    for &each in &placed {
        // `orr` was in move before logic had a group, and its code there is kept.
        let expected = if each == "orr" { 2 } else { 1 };
        assert_eq!(placed.iter().filter(|&&mnemonic| mnemonic == each).count(), expected, "{each}");
    }
    assert!(placed.iter().all(|mnemonic| find(mnemonic).is_some()));
}

/// Pinned, as fingers learn them.
#[test]
fn codes_stay_as_the_user_chose_them() {
    use Button::{Down, Left, Right, Up, A, B, X, Y};
    let chosen = [(A, A, "add"), (A, B, "sub"), (A, X, "adds"), (A, Y, "subs"), (B, A, "bl"), (B, B, "b"), (B, X, "b.cond"), (B, Y, "ret"), (X, A, "movz"), (X, B, "movk"), (X, X, "orr"), (Y, A, "ldr"), (Y, B, "str"), (Up, A, "mrs"), (Up, B, "msr"), (Up, X, "svc"), (Up, Y, "nop"), (Down, A, "cbz"), (Down, B, "cbnz")];
    // Those added on 2026-12-11, the user's choice of Claude's proposal.
    let added = [
        (A, Up, "mul"), (A, Down, "udiv"), (A, Left, "neg"), (A, Right, "sdiv"),
        (X, Y, "mov"), (X, Up, "adr"), (X, Down, "adrp"),
        (Y, X, "ldp"), (Y, Y, "stp"), (Y, Up, "ldrb"), (Y, Down, "strb"), (Y, Left, "ldrh"), (Y, Right, "strh"),
        (Up, Up, "wfi"), (Up, Down, "wfe"),
        (Down, X, "tbz"), (Down, Y, "tbnz"), (Down, Up, "cmp"), (Down, Down, "cmn"), (Down, Left, "tst"), (Down, Right, "cset"),
        (Left, A, "and"), (Left, B, "orr"), (Left, X, "eor"), (Left, Y, "mvn"), (Left, Up, "lsl"), (Left, Down, "lsr"), (Left, Left, "asr"), (Left, Right, "ror"),
    ];
    for (first, second, mnemonic) in chosen.into_iter().chain(added) {
        assert_eq!(insert(first, second), Some(mnemonic));
    }
    assert_eq!(insert(B, Up), None);
    assert_eq!(insert(X, Left), None);
    assert_eq!(at(u8::MAX), None);
}

#[test]
fn only_codes_with_an_instruction_are_offered() {
    let Codes::Two(seconds) = codes() else { panic!("two buttons each") };
    for (first, bits) in seconds.into_iter().enumerate() {
        for second in 0..BUTTONS.len() {
            assert_eq!(bits & 1 << second != 0, entry(two(first, second)).is_some(), "{first} {second}");
        }
    }
}

#[test]
fn right_a_runs_right_down_runs_into_memory_right_up_steps_and_right_right_opens_the_catalogue() {
    let place = |button| BUTTONS.iter().position(|&code| code == button).unwrap();
    let code = |second| two(place(Button::Right), place(second));
    assert_eq!(entry(code(Button::A)), Some(Entry::Command(Command::Run)));
    assert_eq!(entry(code(Button::Right)), Some(Entry::Command(Command::Catalogue)));
    assert_eq!(entry(code(Button::Down)), Some(Entry::Command(Command::RunIntoMemory)));
    assert_eq!(entry(code(Button::Up)), Some(Entry::Command(Command::StepThrough)));
    assert_eq!(at(code(Button::Right)), None, "not an instruction");
    assert_eq!(entry(two(place(Button::A), place(Button::A))), Some(Entry::Instruction("add")));
}

fn text(word: u32) -> String {
    let mut out = Text::<64>::new();
    write_word(word, &mut out).unwrap();
    String::from_utf8(out.as_bytes().to_vec()).unwrap()
}

/// What each instruction in the table inserts reads back as that instruction, an alias by its
/// own name, as `cmp x0, x0` rather than `subs xzr, x0, x0`.
#[test]
fn every_instruction_in_the_table_inserts_as_itself() {
    for &mnemonic in GROUPS.iter().flatten().flat_map(|group| group.items.iter().flatten()) {
        let mut editor = Editor::new();
        editor.insert_instruction(mnemonic);
        let row = text(editor.words()[0]);
        let written = mnemonic.split('.').next().unwrap();
        assert!(row.split(' ').next().unwrap().split('.').next() == Some(written), "{mnemonic} inserts {row}");
    }
}

/// An alias starts on the first operand it leaves free: `cmp`'s first, not the zero register
/// `subs` writes to.
#[test]
fn an_alias_starts_on_its_first_free_operand() {
    let mut editor = Editor::new();
    editor.insert_instruction("cmp");
    assert_eq!(text(editor.words()[0]), "cmp x0, x0");
    assert_eq!(editor.mode(), Mode::Instruction { operand: 1 });
    let mut editor = Editor::new();
    editor.insert_instruction("mov");
    assert_eq!(text(editor.words()[0]), "mov x0, x0");
    assert_eq!(editor.mode(), Mode::Instruction { operand: 0 });
}
