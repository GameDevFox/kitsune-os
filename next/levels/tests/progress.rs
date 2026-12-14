//! The progress file, read and written.

use levels::progress::{Progress, Status, MOST_BYTES};

/// `add`'s place, which moves as levels are put before it.
fn add() -> usize {
    levels::place("add").unwrap()
}

#[test]
fn progress_comes_back_out_as_it_went_in() {
    let mut progress = Progress::default();
    progress.set(add(), Status::Passed);
    let mut file = [0; MOST_BYTES];
    let length = progress.write(&mut file);
    assert_eq!(&file[..length], b"add passed\n");
    assert_eq!(Progress::read(&file[..length]), progress);
}

#[test]
fn a_new_level_is_left_out_and_lines_naming_none_are_dropped() {
    let mut file = [0; MOST_BYTES];
    assert_eq!(Progress::default().write(&mut file), 0);
    let progress = Progress::read(b"gone passed\nadd known\nadd\nadd sideways\n");
    assert_eq!(progress.status(add()), Status::Known, "the last line that made sense");
    assert_eq!(Progress::read(b"").status(add()), Status::New);
}

#[test]
fn a_lesson_keeps_progress_as_a_level_does() {
    let hex = levels::place("hex").unwrap();
    let progress = Progress::read(b"hex passed\n");
    assert_eq!(progress.status(hex), Status::Passed);
    assert_eq!(progress.status(add()), Status::New);
}
