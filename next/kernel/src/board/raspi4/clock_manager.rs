//! The clock manager, which makes the peripherals' clocks: the one place they're set.
//! Its registers aren't in the BCM2711 datasheet. These come from Linux's
//! `drivers/clk/bcm/clk-bcm2835.c`, and every write needs the password.

use core::ptr::{read_volatile, write_volatile};

use super::PERIPHERAL_BASE;

const CLOCK_MANAGER_BASE: usize = PERIPHERAL_BASE + 0x10_1000;
const PASSWORD: u32 = 0x5A00_0000;
const SOURCE_OSCILLATOR: u32 = 1;
const ENABLE: u32 = 1 << 4;
const BUSY: u32 = 1 << 7;
/// The divisor's whole part sits above 12 bits of fraction, which nothing uses yet.
const DIVISOR_SHIFT: u32 = 12;
const MAX_DIVISOR: u32 = 0xFFF;
/// Each clock's divisor register follows its control register.
const DIVISOR_OFFSET: usize = 4;

/// The crystal, which every clock here runs from.
pub const OSCILLATOR_HZ: u32 = 54_000_000;

/// The clocks a driver sets. Others join as drivers need them.
#[derive(Clone, Copy)]
pub enum Clock {
    Pwm,
}

impl Clock {
    fn control(self) -> *mut u32 {
        let offset = match self {
            Clock::Pwm => 0xA0,
        };
        (CLOCK_MANAGER_BASE + offset) as *mut u32
    }

    fn divisor(self) -> *mut u32 {
        (self.control() as usize + DIVISOR_OFFSET) as *mut u32
    }
}

/// The rate `start` gives a clock with this divisor.
pub const fn rate(divisor: u32) -> u32 {
    OSCILLATOR_HZ / divisor
}

/// Runs a clock from the oscillator, divided by a whole number, and returns once it's
/// running. A peripheral can't take register writes until then: the PWM sets its bus
/// error flag.
pub fn start(clock: Clock, divisor: u32) {
    assert!((1..=MAX_DIVISOR).contains(&divisor), "a clock divisor must fit in 12 bits");
    // SAFETY: this board's clock manager registers for this clock, which nothing else
    // in the kernel writes.
    unsafe {
        // The divisor may only change while the clock is stopped and no longer busy.
        stop(clock);
        while read_volatile(clock.control()) & BUSY != 0 {}
        write_volatile(clock.divisor(), PASSWORD | divisor << DIVISOR_SHIFT);
        write_volatile(clock.control(), PASSWORD | SOURCE_OSCILLATOR | ENABLE);
        while read_volatile(clock.control()) & BUSY == 0 {}
    }
}

/// Stops a clock. It's still busy for a moment after this returns.
pub fn stop(clock: Clock) {
    // SAFETY: as in `start`.
    unsafe { write_volatile(clock.control(), PASSWORD | SOURCE_OSCILLATOR) };
}
