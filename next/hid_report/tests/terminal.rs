use hid_report::keyboard::Key;
use hid_report::terminal::Terminal;

/// Every key the bytes give, in order, then whatever a flush gives.
fn keys(bytes: &[u8]) -> Vec<Key> {
    let mut terminal = Terminal::new();
    let mut found: Vec<Key> = bytes.iter().flat_map(|&byte| terminal.push(byte)).flatten().collect();
    found.extend(terminal.flush());
    found
}

#[test]
fn plain_characters_pass_straight_through() {
    assert_eq!(keys(b"ab\r"), [Key::Char(b'a'), Key::Char(b'b'), Key::Enter]);
}

#[test]
fn arrows_are_read_in_both_of_a_terminals_modes() {
    assert_eq!(keys(b"\x1b[A\x1b[B\x1b[C\x1b[D"), [Key::Up, Key::Down, Key::Right, Key::Left]);
    assert_eq!(keys(b"\x1bOA\x1bOB\x1bOC\x1bOD"), [Key::Up, Key::Down, Key::Right, Key::Left]);
}

#[test]
fn home_end_and_numbered_keys() {
    assert_eq!(keys(b"\x1b[H\x1b[F\x1bOH\x1bOF"), [Key::Home, Key::End, Key::Home, Key::End]);
    assert_eq!(
        keys(b"\x1b[1~\x1b[3~\x1b[4~\x1b[5~\x1b[6~\x1b[7~\x1b[8~"),
        [Key::Home, Key::Delete, Key::End, Key::PageUp, Key::PageDown, Key::Home, Key::End]
    );
    assert_eq!(keys(b"\x1b[15~"), [Key::F5]);
    assert_eq!(keys(b"\x1b[2~"), [Key::Insert]);
    assert_eq!(keys(b"\x1bOQ\x1b[12~"), [Key::F2, Key::F2], "as xterm and as others send it");
    assert_eq!(keys(b"\x1bOR\x1b[13~"), [Key::F3, Key::F3]);
}

#[test]
fn a_lone_escape_is_the_escape_key_once_flushed() {
    let mut terminal = Terminal::new();
    assert_eq!(terminal.push(0x1b), [None, None]);
    assert!(terminal.waiting());
    assert_eq!(terminal.flush(), Some(Key::Escape));
    assert!(!terminal.waiting());
    assert_eq!(terminal.flush(), None);
}

#[test]
fn an_escape_followed_by_something_else_is_both_keys() {
    assert_eq!(keys(b"\x1bx"), [Key::Escape, Key::Char(b'x')]);
    assert_eq!(keys(b"\x1b\x1b[A"), [Key::Escape, Key::Up]);
}

#[test]
fn sequences_it_doesnt_know_are_dropped_and_what_follows_is_read() {
    // F6, a number too long, Ctrl and Up, a letter after a number, and an unknown letter.
    assert_eq!(keys(b"\x1b[17~a"), [Key::Char(b'a')]);
    assert_eq!(keys(b"\x1b[123~b"), [Key::Char(b'b')]);
    assert_eq!(keys(b"\x1b[1;5Ae"), [Key::Char(b'e')]);
    // Ctrl and Delete, and a number far too long for a byte.
    assert_eq!(keys(b"\x1b[3;5~f"), [Key::Char(b'f')]);
    assert_eq!(keys(b"\x1b[99999~g"), [Key::Char(b'g')]);
    assert_eq!(keys(b"\x1b[1Ac"), [Key::Char(b'c')]);
    assert_eq!(keys(b"\x1b[Zd"), [Key::Char(b'd')]);
}

#[test]
fn a_sequence_partway_is_still_waiting_to_be_flushed() {
    let mut terminal = Terminal::new();
    terminal.push(0x1b);
    terminal.push(b'[');
    terminal.push(b'3');
    assert!(terminal.waiting());
    assert_eq!(terminal.flush(), None);
    assert_eq!(terminal.push(b'h'), [Some(Key::Char(b'h')), None]);
}

#[test]
fn a_sequence_cut_short_by_a_flush_gives_nothing() {
    assert_eq!(keys(b"\x1b["), []);
    assert_eq!(keys(b"\x1b[3"), []);
}
