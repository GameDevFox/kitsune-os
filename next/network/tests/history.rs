use network::history::{History, Since};

#[test]
fn a_reader_gets_what_was_written_since_its_position() {
    let mut history = History::<8>::new();
    history.write(b"abc");
    let start = history.total();
    history.write(b"de");
    assert_eq!(history.since(start), Since { skipped: 0, first: b"de", second: b"" });
    assert_eq!(history.since(0), Since { skipped: 0, first: b"abcde", second: b"" });
}

#[test]
fn what_wraps_round_the_end_comes_in_two_pieces() {
    let mut history = History::<8>::new();
    history.write(b"abcdef");
    let start = history.total();
    history.write(b"ghij");
    assert_eq!(history.since(start), Since { skipped: 0, first: b"gh", second: b"ij" });
}

#[test]
fn a_reader_left_behind_skips_what_was_overwritten() {
    let mut history = History::<8>::new();
    history.write(b"0123456789");
    assert_eq!(history.since(0), Since { skipped: 2, first: b"234567", second: b"89" });
}

#[test]
fn a_write_longer_than_the_history_keeps_its_end() {
    let mut history = History::<4>::new();
    history.write(b"abcdefg");
    assert_eq!(history.total(), 7);
    assert_eq!(history.since(3), Since { skipped: 0, first: b"d", second: b"efg" });
}

#[test]
fn a_reader_up_to_date_gets_nothing() {
    let mut history = History::<8>::new();
    history.write(b"abc");
    assert_eq!(history.since(3), Since { skipped: 0, first: b"", second: b"" });
    assert_eq!(history.since(10), Since { skipped: 0, first: b"", second: b"" });
}
