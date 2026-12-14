//! The table of instructions, "The table" in `docs/vision.md`: with the right trigger held,
//! two buttons insert one, the first for its group and the second for it. This is which
//! instruction is where, with nothing drawn; the `actions` crate's `codes` takes the presses.
//!
//! **An instruction's code never changes once given,** as they become muscle memory: a new
//! one goes in a gap.

use actions::codes::{Codes, BUTTONS};

use crate::wheel::{group, Group};

/// The groups by their first button, in `BUTTONS`' order, A, B, X, Y, then up, down, left and
/// right on the D-pad, and each one's instructions by their second, the user's choice on
/// 2026-12-09: A is for arithmetic and B for branch. Filled out on 2026-12-11, with no code
/// moved: opposites face each other, as `ldrb` and `strb` do on up and down, `orr` is in
/// move as well as logic, where it was first, and commands such as undoing go in the run
/// group, which left needed for logic.
pub const GROUPS: [Option<Group>; BUTTONS.len()] = [
    group("arithmetic", [Some("add"), Some("sub"), Some("adds"), Some("subs"), Some("mul"), Some("udiv"), Some("neg"), Some("sdiv")]),
    group("branch", [Some("bl"), Some("b"), Some("b.cond"), Some("ret"), None, None, None, None]),
    group("move", [Some("movz"), Some("movk"), Some("orr"), Some("mov"), Some("adr"), Some("adrp"), None, None]),
    group("memory", [Some("ldr"), Some("str"), Some("ldp"), Some("stp"), Some("ldrb"), Some("strb"), Some("ldrh"), Some("strh")]),
    group("system", [Some("mrs"), Some("msr"), Some("svc"), Some("nop"), Some("wfi"), Some("wfe"), None, None]),
    group("test", [Some("cbz"), Some("cbnz"), Some("tbz"), Some("tbnz"), Some("cmp"), Some("cmn"), Some("tst"), Some("cset")]),
    group("logic & shifts", [Some("and"), Some("orr"), Some("eor"), Some("mvn"), Some("lsl"), Some("lsr"), Some("asr"), Some("ror")]),
    None,
];

/// What isn't an instruction, in the right group: Right A runs the program, and Right Down
/// runs it into memory, then shows that. Right Up starts it paused, to step through. Right
/// Right opens the catalogue, and is never anything else, the user's choice on 2026-12-11,
/// when running moved from it to A. See "Conventions that have formed" in `docs/vision.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Run,
    RunIntoMemory,
    StepThrough,
    Catalogue,
}

/// The run group's first button, D-pad right, by its place in `BUTTONS`.
pub const RUN_GROUP: usize = 7;
pub const RUN_GROUP_NAME: &str = "run";
/// The run group's commands by their second button, with what each does.
pub const COMMANDS: [Option<(Command, &str)>; BUTTONS.len()] = [
    Some((Command::Run, "runs it")),
    None,
    None,
    None,
    Some((Command::StepThrough, "steps through it")),
    Some((Command::RunIntoMemory, "runs it, shows its memory")),
    None,
    Some((Command::Catalogue, "every instruction")),
];

/// What a code does: inserts an instruction, by its mnemonic, or runs the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Instruction(&'static str),
    Command(Command),
}

// The run group goes where there's no instruction group.
const _: () = assert!(GROUPS[RUN_GROUP].is_none());

/// Every code there is.
pub fn codes() -> Codes {
    let seconds = |group: &Group| group.items.iter().enumerate().filter(|(_, item)| item.is_some()).fold(0, |bits, (place, _)| bits | 1 << place);
    let commands = COMMANDS.iter().enumerate().filter(|(_, command)| command.is_some()).fold(0, |bits, (place, _)| bits | 1 << place);
    Codes::Two(core::array::from_fn(|first| if first == RUN_GROUP { commands } else { GROUPS[first].as_ref().map_or(0, seconds) }))
}

/// The instruction a code inserts, by its mnemonic.
pub fn at(code: u8) -> Option<&'static str> {
    let code = usize::from(code);
    *GROUPS.get(code / BUTTONS.len())?.as_ref()?.items.get(code % BUTTONS.len())?
}

/// Whether the table has the instruction with this mnemonic.
pub fn holds(mnemonic: &str) -> bool {
    GROUPS.iter().flatten().any(|group| group.items.contains(&Some(mnemonic)))
}

/// What a code does, if anything.
pub fn entry(code: u8) -> Option<Entry> {
    let (first, second) = (usize::from(code) / BUTTONS.len(), usize::from(code) % BUTTONS.len());
    if first == RUN_GROUP {
        return COMMANDS[second].map(|(command, _)| Entry::Command(command));
    }
    at(code).map(Entry::Instruction)
}
