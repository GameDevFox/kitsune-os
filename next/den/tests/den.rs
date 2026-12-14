use den::{end, Registers, Stopped, Why, LINK_REGISTER, MEMORY, MEMORY_END, PROGRAM_BYTES, WINDOW_END};

const ROWS: usize = 4;
const FULL: usize = PROGRAM_BYTES / 4;

/// `ESR_EL1` for a class, with a 32-bit instruction, as they all are, and its details.
fn cause(class: u64, details: u64) -> u64 {
    class << 26 | 1 << 25 | details
}

fn explained(stopped: Stopped) -> String {
    let mut text = String::new();
    stopped.explain(&mut text).unwrap();
    text
}

#[test]
fn a_program_starts_at_its_first_row_with_everything_0_but_the_stack_and_the_way_out() {
    let start = Registers::start(ROWS);
    assert_eq!((start.pc, start.sp), (0, 0xC000));
    assert_eq!(start.sp % 16, 0, "as the stack pointer must be");
    for (number, value) in start.x.into_iter().enumerate() {
        assert_eq!(value, if number == LINK_REGISTER { 0x10 } else { 0 });
    }
    // User mode, EL0, is mode 0, with only IRQs let in, and no flags.
    assert_eq!(start.status, 0x340);
    assert_eq!(start.flags(), [(b'N', false), (b'Z', false), (b'C', false), (b'V', false)]);
}

#[test]
fn flags_are_read_from_the_top_bits() {
    let registers = Registers { status: 0x340 | 0b0110 << 28, ..Registers::start(ROWS) };
    assert_eq!(registers.flags(), [(b'N', false), (b'Z', true), (b'C', true), (b'V', false)]);
}

#[test]
fn a_programs_memory_is_apart_from_it_and_inside_its_window() {
    const { assert!(PROGRAM_BYTES as u64 <= MEMORY) };
    const { assert!(MEMORY_END <= WINDOW_END) };
    const { assert!(MEMORY <= 0xFFFF, "one movz makes it") };
}

#[test]
fn running_past_the_last_row_finishes() {
    // 0 isn't an instruction, and past a full page there's nothing.
    for (class, rows) in [(0x00, ROWS), (0x20, FULL), (0x00, 0)] {
        let stopped = Stopped::from_exception(cause(class, 0), 0, end(rows), rows);
        assert_eq!(stopped, Stopped { why: Why::ReachedEnd, row: None });
        assert!(!stopped.failed());
        assert_eq!((stopped.heading(), explained(stopped).as_str()), ("Finished", "It got to the end."));
    }
}

#[test]
fn a_call_finishes_on_its_own_row_though_the_cpu_has_moved_on() {
    let stopped = Stopped::from_exception(cause(0x15, 7), 0, 0xC, ROWS);
    assert_eq!(stopped, Stopped { why: Why::Call(7), row: Some(2) });
    assert!(!stopped.failed());
    assert_eq!(explained(stopped), "It got to svc #7 at 0008.");
    // The last row's leaves it at the end, which isn't why it stopped.
    assert_eq!(Stopped::from_exception(cause(0x15, 0xFFFF), 0, end(ROWS), ROWS), Stopped { why: Why::Call(0xFFFF), row: Some(3) });
}

#[test]
fn touching_memory_it_does_not_have_says_where_and_how() {
    let read = Stopped::from_exception(cause(0x24, 0x07), 0x12_3456, 4, ROWS);
    assert_eq!(read, Stopped { why: Why::Read { address: 0x12_3456 }, row: Some(1) });
    assert!(read.failed());
    assert_eq!((read.heading(), explained(read).as_str()), ("It couldn't go on", "It read 0x123456 at 0004, but its memory is 0x8000 to 0xbfff."));
    let wrote = Stopped::from_exception(cause(0x24, 0x47), 0xC000, 4, ROWS);
    assert_eq!(wrote, Stopped { why: Why::Wrote { address: 0xC000 }, row: Some(1) });
    assert_eq!(explained(wrote), "It wrote to 0xc000 at 0004, but its memory is 0x8000 to 0xbfff.");
}

#[test]
fn writing_to_the_program_itself_says_so() {
    let at = |address| explained(Stopped::from_exception(cause(0x24, 0x4F), address, 0, ROWS));
    assert_eq!(at(0), "It wrote to 0x0 at 0000, in the program itself, but its memory is 0x8000 to 0xbfff.");
    assert_eq!(at(0x1000), "It wrote to 0x1000 at 0000, but its memory is 0x8000 to 0xbfff.");
}

#[test]
fn going_anywhere_but_its_rows_says_where() {
    // Off in space, past the end but in its page, into its own memory, and half way into a row.
    for (class, pc) in [(0x20, 0x12_3450), (0x00, end(ROWS) + 4), (0x20, MEMORY), (0x22, 6)] {
        let stopped = Stopped::from_exception(cause(class, 0), pc, pc, ROWS);
        assert_eq!(stopped, Stopped { why: Why::WentTo { address: pc }, row: None });
        assert_eq!(explained(stopped), format!("It went to {pc:#x}, which isn't one of its rows."));
    }
}

#[test]
fn instructions_for_the_kernel_are_not_allowed() {
    for class in [0x00, 0x01, 0x07, 0x18] {
        let stopped = Stopped::from_exception(cause(class, 0), 0, 8, ROWS);
        assert_eq!(stopped, Stopped { why: Why::NotAllowed, row: Some(2) });
        assert_eq!(explained(stopped), "Programs can't use the instruction at 0008.");
    }
}

#[test]
fn anything_else_gives_the_cpus_number() {
    let stopped = Stopped::from_exception(cause(0x3C, 0), 0, 0, ROWS);
    assert_eq!(stopped, Stopped { why: Why::Other { class: 0x3C }, row: Some(0) });
    assert_eq!(explained(stopped), "The CPU stopped it at 0000, for reason 0x3c.");
}

#[test]
fn being_asked_to_stop_says_where_it_had_got_to() {
    let stopped = Stopped::asked(8, ROWS);
    assert_eq!(stopped, Stopped { why: Why::Asked, row: Some(2) });
    assert!(!stopped.failed());
    assert_eq!((stopped.heading(), explained(stopped).as_str()), ("You stopped it", "It was about to run 0008."));
    assert_eq!(explained(Stopped::asked(0x9000, ROWS)), "It was between rows.");
}

const SOFTWARE_STEP: u64 = 0x32;

#[test]
fn a_step_onto_a_row_goes_on() {
    assert_eq!(Stopped::after_step(cause(SOFTWARE_STEP, 0), 0, end(1), ROWS), None);
    assert_eq!(Stopped::after_step(cause(SOFTWARE_STEP, 0), 0, 0, ROWS), None, "back to the first row, by a branch");
}

#[test]
fn a_step_onto_the_end_finishes() {
    assert_eq!(Stopped::after_step(cause(SOFTWARE_STEP, 0), 0, end(ROWS), ROWS), Some(Stopped { why: Why::ReachedEnd, row: None }));
}

#[test]
fn a_step_whose_instruction_stopped_it_says_why() {
    let read = Stopped::after_step(cause(0x24, 0), 0x10, end(2), ROWS);
    assert_eq!(read, Some(Stopped { why: Why::Read { address: 0x10 }, row: Some(2) }));
}
