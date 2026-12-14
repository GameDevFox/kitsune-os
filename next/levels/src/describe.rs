//! A failed case, in a sentence of Aki's: what went in, what she wanted, and what she got.

use core::fmt::{self, Write};

use den::threads::{Kind, Schedule, THREADS};

use crate::check::{CaseResult, Ran};
use crate::{Level, DATA_ADDRESS, DATA_BYTES};

/// Writes a list of registers and their values, "x0 = 1 and x1 = 2", for `registers`.
fn registers(out: &mut dyn Write, registers: impl ExactSizeIterator<Item = (usize, u64)>) -> fmt::Result {
    let count = registers.len();
    for (place, (register, value)) in registers.enumerate() {
        let joiner = match (place, count - place) {
            (0, _) => "",
            (_, 1) => " and ",
            _ => ", ",
        };
        // An address reads better in hex, as the memory shown is.
        match value {
            _ if (DATA_ADDRESS..DATA_ADDRESS + DATA_BYTES as u64).contains(&value) => write!(out, "{joiner}x{register} = 0x{value:x}")?,
            _ => write!(out, "{joiner}x{register} = {value}")?,
        }
    }
    Ok(())
}

/// How the threads took turns, as "thread 0 stopped after 2 instructions, while thread 1
/// ran".
fn schedule(out: &mut dyn Write, schedule: Schedule) -> fmt::Result {
    let other = |thread: usize| (thread + 1) % THREADS;
    match schedule.kind() {
        Kind::Whole { first } => write!(out, "thread {first} going first, then thread {}", other(first)),
        Kind::Turns { every: 1 } => out.write_str("the threads taking turns an instruction at a time"),
        Kind::Turns { every } => write!(out, "the threads taking turns {every} instructions at a time"),
        Kind::Stopped { thread, after: 1 } => write!(out, "thread {thread} stopped after 1 instruction, while thread {} ran", other(thread)),
        Kind::Stopped { thread, after } => write!(out, "thread {thread} stopped after {after} instructions, while thread {} ran", other(thread)),
    }
}

/// What `case` of `level` went in with, and how it went wrong.
pub fn describe(level: &Level, case: &CaseResult, out: &mut dyn Write) -> fmt::Result {
    let count = level.input_count.min(case.inputs.len());
    if count > 0 || case.schedule.is_some() {
        out.write_str("With ")?;
        registers(out, case.inputs[..count].iter().copied().enumerate())?;
        if let Some(turns) = case.schedule {
            out.write_str(if count > 0 { ", and " } else { "" })?;
            schedule(out, turns)?;
        }
        out.write_str(", ")?;
    }
    out.write_str("I wanted ")?;
    let compared = level.compared.len();
    registers(out, level.compared.iter().copied().zip(case.expected.iter().copied()))?;
    let bytes_wanted = case.memory.is_some_and(|memory| memory.wanted.is_some());
    if bytes_wanted {
        out.write_str(if compared > 0 { " and the bytes at x0 as below" } else { "the bytes at x0 as below" })?;
    }
    if let Some(hardware) = level.hardware {
        out.write_str(if compared > 0 || bytes_wanted { " and " } else { "" })?;
        out.write_str(hardware.wanted)?;
    }
    let wrong_bytes = case.memory.map_or(0, |memory| memory.wrong());
    match (case.ran, case.got(level)) {
        (_, Some(got)) => {
            if got[..compared] != case.expected[..compared] {
                out.write_str(", but got ")?;
                registers(out, level.compared.iter().copied().zip(got.iter().copied()))?;
                if wrong_bytes > 0 {
                    write!(out, ", and {wrong_bytes} of the bytes came out different")?;
                }
            } else if wrong_bytes > 0 {
                write!(out, ", but {wrong_bytes} of them came out different")?;
            } else if let (Some(hardware), Some(gpio)) = (level.hardware, case.gpio.filter(|_| !case.hardware_passed(level))) {
                out.write_str(", but ")?;
                (hardware.got)(&gpio, out)?;
            }
            out.write_str(".")
        }
        (Ran::Crashed(stopped, _), None) => {
            out.write_str(", but it stopped partway. ")?;
            stopped.explain(&mut &mut *out)
        }
        (_, None) => out.write_str(", but it was still going when I stopped it."),
    }
}
