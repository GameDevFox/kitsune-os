use std::cell::Cell;

use memview::snapshot::{Snapshot, Writes};
use memview::{Kind, Memory};

/// Memory whose every byte is `value`, counting reads, so a test can change it underneath.
struct Changing {
    value: Cell<u8>,
    reads: Cell<usize>,
}

impl Memory for Changing {
    fn kind(&self, _: u64) -> Kind {
        Kind::Ram
    }
    fn read(&self, _: u64) -> Option<u8> {
        self.reads.set(self.reads.get() + 1);
        Some(self.value.get())
    }
    fn write(&mut self, _: u64, value: u8) -> bool {
        self.value.set(value);
        true
    }
}

const END: u64 = 0x100;

fn memory(value: u8) -> Changing {
    Changing { value: Cell::new(value), reads: Cell::new(0) }
}

#[test]
fn bytes_already_shown_keep_their_value_until_read_again() {
    let memory = memory(1);
    let mut snapshot = Snapshot::<16>::new();
    assert!(snapshot.update(0x10, 8, END, false, &memory), "the first look reads");
    memory.value.set(2);
    assert!(!snapshot.update(0x10, 8, END, false, &memory), "moving about reads nothing");
    assert_eq!(snapshot.bytes(), [Some(1); 8]);
    assert!(snapshot.update(0x10, 8, END, true, &memory), "a refresh reads it all");
    assert_eq!(snapshot.bytes(), [Some(2); 8]);
    assert!(snapshot.update(0x10, 4, END, false, &memory), "fewer showing is a change, with nothing read");
}

#[test]
fn scrolling_reads_only_the_bytes_coming_on() {
    let memory = memory(1);
    let mut snapshot = Snapshot::<16>::new();
    snapshot.update(0x10, 8, END, false, &memory);
    memory.value.set(2);
    memory.reads.set(0);
    assert!(snapshot.update(0x14, 8, END, false, &memory));
    assert_eq!(snapshot.bytes(), [Some(1), Some(1), Some(1), Some(1), Some(2), Some(2), Some(2), Some(2)]);
    assert_eq!(memory.reads.get(), 4);
    snapshot.update(0x10, 8, END, false, &memory);
    assert_eq!(snapshot.bytes()[..4], [Some(2); 4], "back up, the ones gone were forgotten");
    assert_eq!(snapshot.bytes()[4..], [Some(1), Some(1), Some(1), Some(1)]);
}

#[test]
fn past_the_end_is_nothing() {
    let memory = memory(1);
    let mut snapshot = Snapshot::<16>::new();
    snapshot.update(END - 2, 4, END, false, &memory);
    assert_eq!(snapshot.bytes(), [Some(1), Some(1), None, None]);
}

#[test]
fn a_byte_written_shows_its_new_value() {
    let mut memory = memory(1);
    let mut snapshot = Snapshot::<16>::new();
    snapshot.update(0x10, 8, END, false, &memory);
    let mut writes = Writes { memory: &mut memory, snapshot: &mut snapshot };
    assert!(writes.write(0x12, 9));
    assert_eq!(snapshot.bytes()[2], Some(9));
    assert_eq!(snapshot.bytes()[3], Some(1), "and only that one is read again");
}
