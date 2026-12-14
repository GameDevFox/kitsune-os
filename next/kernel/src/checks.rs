//! The drivers' proofs of concept, run on request rather than at boot, as together they
//! take about 1.6 s, and quick reloads matter more. Each prints its own result.

use crate::{arch, clocks, display, net, interrupts, pcie, random, temperature, time, watchdog, wifi};

/// Needs interrupts started and the CPU clock raised, as at boot, for the cycle count to
/// mean anything.
pub fn run_all() {
    println!("Running the checks.");
    // Exercises the exception path; remove once something else depends on it.
    arch::trigger_breakpoint();
    println!("Still running after a breakpoint.");
    interrupts::check_rate();
    time::check();
    time::check_cycles();
    temperature::check();
    clocks::report();
    random::check();
    watchdog::check();
    net::check();
    wifi::check();
    display::check();
    // Already run at boot; again here it restarts USB from a reset.
    pcie::check();
    println!("Checks done.");
}
