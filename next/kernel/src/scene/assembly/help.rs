//! The editor's instructions: the help line for each mode, for whichever device was last
//! used, and what an empty program says.

use actions::codes::Open;
use actions::device::ByDevice;
use actions::system::Trigger;
use editor::Mode;

use super::run::Run;

/// The wheel is only ever a controller's: on a keyboard, typing a letter inserts.
pub const WHEEL: &[u8] = b"{LS} group   {RS} instruction   release {LB} or press {RB} inserts   {Y} explains   {B} cancels";

pub const EMPTY: [ByDevice<&[u8]>; 2] = [
    ByDevice { controller: b"Nothing yet. Hold {RT} to add", keyboard: b"Nothing yet. Type a letter to add" },
    ByDevice { controller: b"an instruction.", keyboard: b"an instruction." },
];

const PROGRAM: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} move   {RS} jumps   {A} edits   {LT} picks a row   {RT} or {LB} adds   {X} removes   {Y} explains   {Menu} runs it",
    keyboard: b"Up/Down move   PgUp/PgDn jump   Enter edits   a letter adds   Del removes   ? explains   F5 runs it",
};
/// In a level, where running checks it, and stepping steps through its first case.
pub const LEVEL: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} move   {A} edits   {RT} or {LB} adds   {X} removes   {Y} explains   {Menu} checks it",
    keyboard: b"Up/Down move   Enter edits   a letter adds   Del removes   ? explains   F5 checks it",
};
const CHECKING: ByDevice<&[u8]> = ByDevice { controller: b"{B} stops checking", keyboard: b"Backspace stops checking" };
const RUNNING: ByDevice<&[u8]> = ByDevice { controller: b"{B} stops it", keyboard: b"Backspace stops it" };
const PAUSED: ByDevice<&[u8]> = ByDevice { controller: b"{A} steps   {Menu} carries on   {B} stops it", keyboard: b"Enter steps   F5 carries on   Backspace stops it" };
const RAN: ByDevice<&[u8]> = ByDevice {
    controller: b"{Menu} runs it again   {Up}{Down} move   {A} edits   {B} back",
    keyboard: b"F5 runs it again   Up/Down move   Enter edits   Backspace back",
};
const FORM: ByDevice<&[u8]> = ByDevice {
    controller: b"{Left}{Right} form   {Down} operands   {A} done   {B} back   {Y} explains",
    keyboard: b"Left/Right form   Down operands   Enter done   Backspace back   ? explains",
};
const INSTRUCTION: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} operand   {Left}{Right} change   {X} enters it in hex   {A} done   {B} back   {Y} explains",
    keyboard: b"Up/Down operand   Left/Right change   type a number   Enter done   Backspace back   ? explains",
};
/// Entering one is only ever a controller's: a keyboard types it.
const DIGITS: &[u8] = b"press the number's digits   {LB} erases   {RB} finishes";
const DIGITS_SIGNED: &[u8] = b"press the number's digits   click {LS} or {RS} for minus   {LB} erases   {RB} finishes";
/// Many that fit don't until their last digit, such as 0x10 where only multiples of 16 do.
const DIGITS_UNFIT_YET: &[u8] = b"doesn't fit as it is: keep going   {LB} erases";
const DIGITS_UNFIT: &[u8] = b"that number doesn't fit here   {LB} erases";
const JUMPING: &[u8] = b"press the address's digits   {LB} erases   {RB} goes there";
const JUMPING_UNFIT: &[u8] = b"that's past the program's end   {LB} erases";
const PICKING: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} choose   {A} inserts   {B} back   {Y} explains",
    keyboard: b"type to narrow   Up/Down choose   Enter inserts   Backspace back   ? explains",
};

/// While a trigger's codes show, a controller's too.
pub fn codes(open: Open) -> &'static [u8] {
    match (open.trigger, open.first) {
        (Trigger::Left, None) => b"press two buttons to go there   let go of {LT} to cancel",
        (Trigger::Left, Some(_)) => b"now the second button   let go of {LT} to cancel",
        (Trigger::Right, None) => b"press an instruction's two buttons   let go of {RT} to cancel",
        (Trigger::Right, Some(_)) => b"now the second button   let go of {RT} to cancel",
    }
}

/// While the catalogue's open.
pub fn catalogue(open: Open) -> &'static [u8] {
    match open.first {
        None => b"a category, then an instruction   {Right}{Right} next page   {Left}{Left} back   let go of {RT} to cancel",
        Some(_) => b"now the second button   let go of {RT} to cancel",
    }
}

pub fn for_run(run: Run) -> ByDevice<&'static [u8]> {
    match run {
        Run::Going => RUNNING,
        Run::Checking => CHECKING,
        Run::Paused { .. } => PAUSED,
        Run::Over { .. } => RAN,
    }
}

pub fn for_mode(mode: Mode) -> ByDevice<&'static [u8]> {
    let both = |text| ByDevice { controller: text, keyboard: text };
    match mode {
        Mode::Program => PROGRAM,
        Mode::Instruction { .. } => INSTRUCTION,
        Mode::Form => FORM,
        Mode::Digits(entry) => both(match (entry.number.fits(), entry.number.signed()) {
            (true, false) => DIGITS,
            (true, true) => DIGITS_SIGNED,
            (false, _) if entry.number.has_room() => DIGITS_UNFIT_YET,
            (false, _) => DIGITS_UNFIT,
        }),
        Mode::Jumping(number) => both(if number.fits() { JUMPING } else { JUMPING_UNFIT }),
        Mode::Picking { .. } => PICKING,
    }
}
