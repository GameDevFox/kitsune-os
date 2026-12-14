//! The GPIO's registers that the LED's levels use, from the datasheet's chapter 5, at the
//! Pi 4's low peripheral address. More can follow as levels need them.

use crate::{Access, Device, Fields, Register};

/// The pins a `GPSET1`, `GPCLR1` or `GPLEV1` covers: 32 to 57, as there are 58.
const SECOND_PINS: u32 = 26;
const FIRST_OF_SECOND: u32 = 32;
const FUNCTION_BITS: u32 = 3;
const PINS_PER_FUNCTION_REGISTER: u32 = 10;
const FIRST_OF_FSEL4: u32 = 40;

const fn pins(name: &'static str, about: &'static str) -> [Fields; 1] {
    [Fields { name, lowest: 0, width: 1, count: SECOND_PINS, first: FIRST_OF_SECOND, about }]
}

static FSEL4: [Fields; 1] = [Fields { name: "FSEL", lowest: 0, width: FUNCTION_BITS, count: PINS_PER_FUNCTION_REGISTER, first: FIRST_OF_FSEL4, about: "pin {}'s function: 000 is an input, 001 an output" }];
static SET1: [Fields; 1] = pins("SET", "writing a 1 sets pin {}: it goes high, once it's an output");
static CLR1: [Fields; 1] = pins("CLR", "writing a 1 clears pin {}: it goes low, once it's an output");
static LEV1: [Fields; 1] = pins("LEV", "pin {}'s level: 1 is high");

pub static GPIO: Device = Device {
    name: "GPIO",
    base: 0xfe20_0000,
    registers: &[
        Register { name: "GPFSEL4", offset: 0x10, access: Access::ReadWrite, about: "pins 40 to 49's functions, 3 bits each", fields: &FSEL4 },
        Register { name: "GPSET1", offset: 0x20, access: Access::WriteOnly, about: "sets pins 32 to 57", fields: &SET1 },
        Register { name: "GPCLR1", offset: 0x2c, access: Access::WriteOnly, about: "clears pins 32 to 57", fields: &CLR1 },
        Register { name: "GPLEV1", offset: 0x38, access: Access::ReadOnly, about: "pins 32 to 57's levels", fields: &LEV1 },
    ],
};
