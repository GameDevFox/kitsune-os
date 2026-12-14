//! What the level tests share: running a check with each program stood in for by a Rust
//! function that does to the registers what its instructions would.
#![allow(dead_code)]

use den::Registers;
use levels::{by_name, Check, Ran, Seeded, Verdict};

/// Runs every case of `level` through `program`, as the kernel would through Den.
pub fn check(name: &str, program: impl Fn(&mut Registers) -> Ran) -> Check {
    let level = by_name(name).unwrap();
    let mut check = Check::new(level, &mut Seeded::new(1));
    while let Some(inputs) = check.next() {
        let mut registers = Registers::start(1);
        registers.x[..inputs.len()].copy_from_slice(&inputs);
        let ran = program(&mut registers);
        check.record(ran);
    }
    check
}

pub fn finished(change: impl Fn(&mut Registers)) -> impl Fn(&mut Registers) -> Ran {
    move |registers| {
        change(registers);
        Ran::Finished(*registers)
    }
}

/// What the pitfall that applies says.
pub fn said(check: &Check) -> String {
    let Some(Verdict::Failed { pitfall: Some(pitfall), .. }) = check.verdict() else { return String::new() };
    let mut text = String::new();
    (pitfall.says)(&check.results(), &mut text).unwrap();
    text
}

/// Runs every case of a level with memory through `program`, which gets the registers and the
/// case's bytes at `levels::DATA_ADDRESS`, as Den would.
pub fn check_memory(name: &str, program: impl Fn(&mut Registers, &mut levels::Data) -> Ran) -> Check {
    let level = by_name(name).unwrap();
    let mut check = Check::new(level, &mut Seeded::new(1));
    while let Some(inputs) = check.next() {
        let mut registers = Registers::start(1);
        registers.x[..inputs.len()].copy_from_slice(&inputs);
        let mut data = check.data().expect("a level with memory");
        let ran = program(&mut registers, &mut data);
        check.record_with_data(ran, data);
    }
    check
}

/// A program that finishes, changing the registers and memory as `change` does.
pub fn finished_with(change: impl Fn(&mut Registers, &mut levels::Data)) -> impl Fn(&mut Registers, &mut levels::Data) -> Ran {
    move |registers, data| {
        change(registers, data);
        Ran::Finished(*registers)
    }
}
