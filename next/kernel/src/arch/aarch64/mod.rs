use core::arch::{asm, global_asm};

pub mod cycles;
mod exception;
mod mmu;
pub mod timer;
mod user;

pub use exception::set_interrupt_handler;
pub use mmu::{enable as enable_mmu, UserAccess, UserMemory};
pub use user::{prepare as prepare_user, publish_code, run as run_user, Go, Trap};

global_asm!(include_str!("boot.s"));
global_asm!(include_str!("vectors.s"));
global_asm!(include_str!("user.s"));

pub fn halt() -> ! {
    loop {
        // SAFETY: wfe only pauses this core until the next event.
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}

/// Lets IRQs in. Set the handler first, with `set_interrupt_handler`.
pub fn enable_interrupts() {
    // SAFETY: clears only the IRQ mask bit; the handler is set before this is called.
    unsafe { asm!("msr daifclr, #{}", const IRQ_MASK_BIT, options(nomem, nostack)) };
}

/// The IRQ bit, in the immediate `daifclr` and `daifset` take: debug, SError, IRQ, FIQ.
const IRQ_MASK_BIT: u32 = 0b0010;

/// Waits until every earlier memory access is complete, so that what the CPU wrote to
/// shared memory is visible to a device before a later write, such as a doorbell, tells
/// the device to look.
pub fn barrier() {
    // SAFETY: a barrier changes no state.
    unsafe { asm!("dsb sy", options(nostack)) };
}

/// The A72's data cache line, for maintenance by address.
const CACHE_LINE_BYTES: usize = 64;

/// Writes any cached changes to `bytes` from `start` out to RAM and drops them from the
/// cache, so a later read through the cache comes from RAM.
pub fn clean_and_invalidate_data_cache(start: usize, bytes: usize) {
    for line in (start & !(CACHE_LINE_BYTES - 1)..start + bytes).step_by(CACHE_LINE_BYTES) {
        // SAFETY: anything changed is written back before it's dropped.
        unsafe { asm!("dc civac, {}", in(reg) line, options(nostack)) };
    }
    barrier();
}

/// Raises a breakpoint exception, which the handler resumes from.
pub fn trigger_breakpoint() {
    // SAFETY: the exception handler steps over the BRK and restores all registers.
    unsafe { asm!("brk #0") };
}
