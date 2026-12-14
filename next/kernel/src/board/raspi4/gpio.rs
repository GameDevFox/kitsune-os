//! The BCM2711's GPIO pins: each pin's function, and setting its level.
//! Register layout from the datasheet's chapter 5.

use core::ptr::{read_volatile, write_volatile};

const GPFSEL0: usize = 0x00;
const GPSET0: usize = 0x1C;
const GPCLR0: usize = 0x28;
const PINS_PER_FUNCTION_WORD: u32 = 10;
const FUNCTION_BITS: u32 = 3;
const FUNCTION_MASK: u32 = 0b111;
const FUNCTION_OUTPUT: u32 = 0b001;
/// The function field's value for each alternate function, as the datasheet numbers them.
const ALTERNATES: [u32; 6] = [0b100, 0b101, 0b110, 0b111, 0b011, 0b010];
/// The BCM2711's pull registers, 2 bits a pin, in place of the older chips' timed sequence.
const PULL_CONTROL0: usize = 0xE4;
const PINS_PER_PULL_WORD: u32 = 16;
const PULL_BITS: u32 = 2;
const PULL_MASK: u32 = 0b11;
const PINS_PER_WORD: u32 = 32;
const WORD_BYTES: usize = 4;

/// A pin's pull resistor, with the BCM2711's values for it. Down, `0b10`, waits for a use.
#[derive(Clone, Copy)]
pub enum Pull {
    None = 0b00,
    Up = 0b01,
}

#[derive(Clone, Copy)]
pub struct Gpio {
    base: usize,
}

impl Gpio {
    /// `base` must be the GPIO's registers, in device memory.
    pub const fn new(base: usize) -> Self {
        Self { base }
    }

    fn register(&self, first: usize, pin: u32, pins_per_word: u32) -> *mut u32 {
        (self.base + first + (pin / pins_per_word) as usize * WORD_BYTES) as *mut u32
    }

    /// Makes `pin` an output. Only its own bits change: a register holds ten pins'
    /// functions, such as 40 and 41's, which give the headphone jack to the PWM.
    pub fn make_output(&self, pin: u32) {
        self.set_function(pin, FUNCTION_OUTPUT);
    }

    /// Gives `pin` its alternate function `alternate`, 0 to 5, changing only its own bits,
    /// as `make_output` does.
    pub fn set_alternate(&self, pin: u32, alternate: usize) {
        self.set_function(pin, ALTERNATES[alternate]);
    }

    fn set_function(&self, pin: u32, function: u32) {
        let register = self.register(GPFSEL0, pin, PINS_PER_FUNCTION_WORD);
        let shift = pin % PINS_PER_FUNCTION_WORD * FUNCTION_BITS;
        // SAFETY: the caller of `new` vouched for these registers. Nothing else changes
        // this register while the kernel runs on one core.
        unsafe {
            let value = read_volatile(register);
            write_volatile(register, value & !(FUNCTION_MASK << shift) | function << shift);
        }
    }

    /// Sets `pin`'s pull resistor, changing only its own bits.
    pub fn set_pull(&self, pin: u32, pull: Pull) {
        let register = self.register(PULL_CONTROL0, pin, PINS_PER_PULL_WORD);
        let shift = pin % PINS_PER_PULL_WORD * PULL_BITS;
        // SAFETY: as in `set_function`.
        unsafe {
            let value = read_volatile(register);
            write_volatile(register, value & !(PULL_MASK << shift) | (pull as u32) << shift);
        }
    }

    /// Drives an output pin high or low. Setting and clearing touch only this pin, so
    /// it's safe from an interrupt handler.
    pub fn set(&self, pin: u32, high: bool) {
        let register = self.register(if high { GPSET0 } else { GPCLR0 }, pin, PINS_PER_WORD);
        // SAFETY: as in `set_function`.
        unsafe { write_volatile(register, 1 << (pin % PINS_PER_WORD)) };
    }
}
