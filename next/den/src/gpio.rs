//! The GPIO, virtual, as a program in Den sees it at the BCM2711's own address: every access
//! traps, and is carried out here, so the UART and JTAG pins in the same registers are never
//! touched, as a wrong write to `GPFSEL1` would take serial away. Only the activity LED's pin reaches the hardware, through the kernel. Each
//! change of the LED is kept, so a level can check that it blinked rather than only how it
//! ended, and what was written, so a hint can say why it didn't light. Its registers are the
//! datasheet's, chapter 5, as Kitsune's own driver uses.

use crate::device::Access;
use crate::Registers;

const INSTRUCTION_BYTES: u64 = 4;
/// Where a program finds it, as it's at on the Pi 4, in its low peripheral mode.
pub const GPIO: u64 = 0xfe20_0000;
/// The registers a program can use, up to and including `GPLEV1`.
pub const GPIO_BYTES: u64 = 0x3c;
pub const GPFSEL0: u64 = 0x00;
pub const GPSET0: u64 = 0x1c;
pub const GPCLR0: u64 = 0x28;
pub const GPLEV0: u64 = 0x34;
const FUNCTION_WORDS: usize = 6;
const PIN_WORDS: usize = 2;
const WORD_BYTES: u64 = 4;
const PINS_PER_FUNCTION_WORD: u32 = 10;
const FUNCTION_BITS: u32 = 3;
const FUNCTION_MASK: u32 = 0b111;
const OUTPUT: u32 = 0b001;
const PINS_PER_WORD: u32 = 32;
/// The activity LED, as the Pi 4's device tree says, active high.
pub const LED_PIN: u32 = 42;
/// How many changes of the LED are kept: more than any level needs.
pub const MOST_CHANGES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gpio {
    /// Each pin's function, three bits each, ten pins a word, for its 58 pins: `GPFSEL5`'s top
    /// two pins' bits are there, but no pins.
    pub functions: [u32; FUNCTION_WORDS],
    /// Each pin's output latch, a bit each, which setting and clearing change whatever the
    /// pin's function: an output drives what's latched, so a pin set and then made an output
    /// goes high, as the datasheet says.
    pub latches: [u32; PIN_WORDS],
    /// Every bit written to `GPSET0` and `GPSET1`, and to `GPCLR0` and `GPCLR1`, or'd together.
    pub set_written: [u32; PIN_WORDS],
    pub clear_written: [u32; PIN_WORDS],
    /// Whether the LED was lit, after each change, oldest first.
    changes: [bool; MOST_CHANGES],
    changed: usize,
}

/// What a write did to the LED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Led {
    Unchanged,
    Lit(bool),
}

impl Gpio {
    /// As a program finds it: every pin an input, and low.
    pub const fn new() -> Self {
        Self { functions: [0; FUNCTION_WORDS], latches: [0; PIN_WORDS], set_written: [0; PIN_WORDS], clear_written: [0; PIN_WORDS], changes: [false; MOST_CHANGES], changed: 0 }
    }

    /// Whether `pin` is an output.
    pub fn is_output(&self, pin: u32) -> bool {
        let shift = pin % PINS_PER_FUNCTION_WORD * FUNCTION_BITS;
        self.functions.get((pin / PINS_PER_FUNCTION_WORD) as usize).is_some_and(|&function| function >> shift & FUNCTION_MASK == OUTPUT)
    }

    pub fn latched(&self, pin: u32) -> bool {
        self.latches[(pin / PINS_PER_WORD) as usize] >> (pin % PINS_PER_WORD) & 1 != 0
    }

    pub fn led(&self) -> bool {
        self.is_output(LED_PIN) && self.latched(LED_PIN)
    }

    /// Whether the LED was lit after each change, oldest first.
    pub fn changes(&self) -> &[bool] {
        &self.changes[..self.changed.min(MOST_CHANGES)]
    }

    /// The register at `offset` from `GPIO`, if it's one a program can read: a level reads
    /// as the pin is driven, and setting and clearing read as 0, as the datasheet has them.
    pub fn read(&self, offset: u64) -> Option<u32> {
        let word = |first, count| word_at(offset, first, count);
        if !offset.is_multiple_of(WORD_BYTES) {
            return None;
        }
        if let Some(word) = word(GPFSEL0, FUNCTION_WORDS) {
            return Some(self.functions[word]);
        }
        if word(GPSET0, PIN_WORDS).or(word(GPCLR0, PIN_WORDS)).is_some() {
            return Some(0);
        }
        // An input reads as low, as nothing's wired to drive one.
        word(GPLEV0, PIN_WORDS).map(|word| self.latches[word] & self.outputs(word))
    }

    /// Writes `value` to the register at `offset` from `GPIO`. `None` if there's no such
    /// register to write; otherwise what that did to the LED.
    pub fn write(&mut self, offset: u64, value: u32) -> Option<Led> {
        let before = self.led();
        let word = |first, count| word_at(offset, first, count);
        if !offset.is_multiple_of(WORD_BYTES) {
            return None;
        }
        if let Some(word) = word(GPFSEL0, FUNCTION_WORDS) {
            self.functions[word] = value;
        } else if let Some(word) = word(GPSET0, PIN_WORDS) {
            self.set_written[word] |= value;
            self.latches[word] |= value;
        } else if let Some(word) = word(GPCLR0, PIN_WORDS) {
            self.clear_written[word] |= value;
            self.latches[word] &= !value;
        } else {
            return None;
        }
        let after = self.led();
        if after == before {
            return Some(Led::Unchanged);
        }
        if self.changed < MOST_CHANGES {
            self.changes[self.changed] = after;
        }
        self.changed += 1;
        Some(Led::Lit(after))
    }

    /// The pins of level word `word` that are outputs, a bit each.
    fn outputs(&self, word: usize) -> u32 {
        (0..PINS_PER_WORD).filter(|bit| self.is_output(word as u32 * PINS_PER_WORD + bit)).fold(0, |mask, bit| mask | 1 << bit)
    }
}

/// Which of the `count` words from `first` `offset` is, if one.
fn word_at(offset: u64, first: u64, count: usize) -> Option<usize> {
    (first..first + count as u64 * WORD_BYTES).contains(&offset).then(|| ((offset - first) / WORD_BYTES) as usize)
}

/// Carries out the instruction `word`, which trapped on `address`, on `gpio`, and moves
/// `registers` past it. `None`, changing nothing, unless it's a load or store of one w
/// register at one of the GPIO's registers, as they're 32 bits wide.
pub fn carry_out(gpio: &mut Gpio, word: u32, address: u64, registers: &mut Registers) -> Option<Led> {
    let access = Access::decode(word, address).filter(|access| access.bytes == WORD_BYTES as usize)?;
    let offset = address.checked_sub(GPIO)?;
    let (loaded, led) = if access.write {
        (0, gpio.write(offset, access.stored(registers) as u32)?)
    } else {
        (u64::from(gpio.read(offset)?), Led::Unchanged)
    };
    access.finish(registers, loaded);
    registers.pc += INSTRUCTION_BYTES;
    Some(led)
}

impl Default for Gpio {
    fn default() -> Self {
        Self::new()
    }
}
