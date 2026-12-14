//! Running a program in user mode, EL0, a little at a time. An exception from it comes back
//! here, rather than to `exception.rs`: `user.s` saves its registers and returns to `run`.

use core::arch::asm;
use core::mem::offset_of;

use den::Registers;

use super::exception::{read_esr, read_far};
use super::timer;

// Where `user.s` has them.
const _: () = assert!(offset_of!(Registers, x) == 0 && offset_of!(Registers, sp) == 248 && offset_of!(Registers, pc) == 256 && offset_of!(Registers, status) == 264);

/// `vectors.s`'s number for a synchronous exception from user mode. The other that gets here
/// is an IRQ.
const KIND_SYNCHRONOUS: u64 = 8;

/// `CPACR_EL1`: floating point and SIMD trap in user mode, as their registers aren't saved.
const NO_FLOATING_POINT: u64 = 0b01 << 20;
/// `MDSCR_EL1`'s software step, which with `SPSR_EL1`'s, below, runs one instruction and
/// then takes an exception.
const MDSCR_SOFTWARE_STEP: u64 = 1 << 0;
const SPSR_SOFTWARE_STEP: u64 = 1 << 21;
/// `CNTKCTL_EL1`: user mode can read the virtual counter, and can't touch any timer, such as
/// the one that takes the core back from it.
const READ_VIRTUAL_COUNTER: u64 = 1 << 1;

extern "C" {
    fn enter_user(registers: *mut Registers) -> u64;
}

/// Why a program gave the core back.
pub enum Trap {
    /// Time was up, or something else interrupted it. It can carry on.
    Interrupt,
    /// It did something that needs the kernel: `ESR_EL1` and `FAR_EL1`.
    Exception { cause: u64, address: u64 },
}

/// Settles what user mode can use, beyond what `SCTLR_EL1` already keeps from it, as a reset
/// leaves these unknown.
pub fn prepare() {
    // SAFETY: the kernel is built without floating point, and these change nothing else for it.
    unsafe {
        asm!(
            "msr cpacr_el1, {floating_point}",
            "msr cntkctl_el1, {counter}",
            "msr pmuserenr_el0, xzr",
            // The OS lock and double lock, which a reset can leave set, hold back debug
            // exceptions, single step among them; and no step until one's asked for.
            "msr oslar_el1, xzr",
            "msr osdlr_el1, xzr",
            "msr mdscr_el1, xzr",
            "isb",
            floating_point = in(reg) NO_FLOATING_POINT,
            counter = in(reg) READ_VIRTUAL_COUNTER,
            options(nomem, nostack),
        );
    }
}

/// Makes instructions just written to `bytes` from `start` the ones that run.
pub fn publish_code(start: usize, bytes: usize) {
    super::clean_and_invalidate_data_cache(start, bytes);
    // SAFETY: instructions are fetched again from memory, which changes nothing else.
    unsafe { asm!("ic iallu", "dsb sy", "isb", options(nostack)) };
}

/// How far to let a program go.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// For up to this many counts of the timer's counter.
    For(u64),
    /// One instruction, after which it takes a software step exception, unless the
    /// instruction took one of its own, or an interrupt came first and it ran nothing.
    Step,
}

fn set_step(on: bool) {
    let value = if on { MDSCR_SOFTWARE_STEP } else { 0 };
    // SAFETY: only single step, which only acts on a return to user mode.
    unsafe { asm!("msr mdscr_el1, {}", "isb", in(reg) value, options(nomem, nostack)) };
}

/// Runs from `registers` as `go` says, leaving in them where it got to. An interrupt can end
/// a step's turn too; the tick's timer ends the turn either way.
pub fn run(registers: &mut Registers, go: Go) -> Trap {
    let (counts, step) = match go {
        Go::For(counts) => (counts, false),
        Go::Step => (timer::frequency(), true),
    };
    set_step(step);
    registers.status = if step { registers.status | SPSR_SOFTWARE_STEP } else { registers.status & !SPSR_SOFTWARE_STEP };
    let masks: u64;
    // SAFETY: only masks IRQs, until they're put back as they were, below.
    unsafe { asm!("mrs {}, daif", "msr daifset, #{}", out(reg) masks, const super::IRQ_MASK_BIT, options(nomem, nostack)) };
    // The tick's timer also ends the program's turn. Its own deadline goes back before IRQs
    // are let in, so the tick neither moves nor counts extra.
    let tick = timer::deadline();
    timer::set_deadline(tick.min(timer::counter() + counts));
    // SAFETY: IRQs are masked, `registers` is laid out as `user.s` expects, and user mode can
    // only reach the memory `mmu.rs` gives it.
    let kind = unsafe { enter_user(registers) };
    let trap = if kind == KIND_SYNCHRONOUS { Trap::Exception { cause: read_esr(), address: read_far() } } else { Trap::Interrupt };
    timer::set_deadline(tick);
    set_step(false);
    registers.status &= !SPSR_SOFTWARE_STEP;
    // SAFETY: as they were. Whatever interrupted the program is then handled as usual.
    unsafe { asm!("msr daif, {}", in(reg) masks, options(nomem, nostack)) };
    trap
}
