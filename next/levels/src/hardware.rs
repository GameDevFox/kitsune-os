//! The first hardware: the green activity LED, GPIO 42, through the GPIO's registers, which
//! Den carries out on a virtual GPIO, passing only the LED on to the real one. Light it, then
//! blink it, on, off and on again: by hand in the register explorer, then in code.

use core::fmt::{self, Write};

use den::gpio::{Gpio, LED_PIN};
use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::pitfalls::Pitfall;
use registers::gpio::GPIO;
use registers::Register;

use crate::{Answer, Hardware, HandsOn, Inputs, Level, Line, Random, INPUT_REGISTERS, MOST_COMPARED};

const PINS_PER_FUNCTION_WORD: u32 = 10;
const FUNCTION_BITS: u32 = 3;
const FUNCTION_MASK: u32 = 0b111;
const OUTPUT: u32 = 0b001;
const PINS_PER_WORD: u32 = 32;
const LED_WORD: usize = (LED_PIN / PINS_PER_WORD) as usize;
const LED_BIT: u32 = 1 << (LED_PIN % PINS_PER_WORD);
/// The blink she wants, on, off, then on again: the LED's changes alternate, from off, so
/// it's the first three.
const BLINK_CHANGES: usize = 3;

fn led_function(gpio: &Gpio) -> u32 {
    gpio.functions[(LED_PIN / PINS_PER_FUNCTION_WORD) as usize] >> (LED_PIN % PINS_PER_FUNCTION_WORD * FUNCTION_BITS) & FUNCTION_MASK
}

fn no_inputs(_: &mut dyn Random) -> Inputs {
    [0; INPUT_REGISTERS]
}

fn no_answer(_: &Inputs) -> Answer {
    [0; MOST_COMPARED]
}

/// The GPIO a case finished with, for a pitfall about what it wrote.
fn finished(case: &CaseResult) -> Option<Gpio> {
    matches!(case.ran, Ran::Finished(_)).then_some(case.gpio?)
}

/// The LED's changes, as "it went on, off", or "it never lit".
fn changes(gpio: &Gpio, out: &mut dyn Write) -> fmt::Result {
    if gpio.changes().is_empty() {
        return out.write_str("it never lit");
    }
    out.write_str("it went ")?;
    for (place, &lit) in gpio.changes().iter().enumerate() {
        out.write_str(if place > 0 { ", " } else { "" })?;
        out.write_str(if lit { "on" } else { "off" })?;
    }
    Ok(())
}

/// A load or store the virtual GPIO couldn't carry out, as one of an x register.
const WIDTH: Pitfall = Pitfall {
    eyes: Eyes::Open,
    mouth: Mouth::Open,
    applies: |results| {
        results.every_failure(|case| match case.ran {
            Ran::Crashed(stopped, _) => matches!(stopped.why, den::Why::Read { address } | den::Why::Wrote { address } if (den::gpio::GPIO..den::gpio::GPIO + den::gpio::GPIO_BYTES).contains(&address)),
            _ => false,
        })
    },
    says: |_, out| out.write_str("The GPIO's registers are 32 bits wide, so they take a w register, loaded or stored one at a time: str w1, [x0, #0x20], not str x1 or stp. Some registers, such as GPLEV1, can only be read."),
};

/// Pin 42 never became an output.
const STILL_INPUT: Pitfall = Pitfall {
    eyes: Eyes::Open,
    mouth: Mouth::Open,
    applies: |results| results.every_failure(|case| finished(case).is_some_and(|gpio| led_function(&gpio) != OUTPUT)),
    says: |results, out| match results.first_failure().and_then(finished).map(|gpio| led_function(&gpio)) {
        Some(0) => out.write_str("Pin 42 is still an input, so setting it does nothing. Make it an output first: 001 in bits 6 to 8 of GPFSEL4, at 0xfe200010, which is 1 << 6."),
        Some(function) => write!(out, "Pin 42's function bits, 6 to 8 of GPFSEL4, are {function:03b}, but an output is 001: 1 << 6."),
        None => Ok(()),
    },
};

/// It's an output, but its bit in `GPSET1` was never written.
const NEVER_SET: Pitfall = Pitfall {
    eyes: Eyes::Open,
    mouth: Mouth::Smile,
    applies: |results| results.every_failure(|case| finished(case).is_some_and(|gpio| led_function(&gpio) == OUTPUT && gpio.set_written[LED_WORD] & LED_BIT == 0)),
    says: |results, out| {
        let Some(gpio) = results.first_failure().and_then(finished) else { return Ok(()) };
        let wrong = gpio.set_written.iter().enumerate().find(|(_, written)| **written != 0);
        match wrong {
            Some((word, written)) => {
                let bit = written.trailing_zeros();
                write!(out, "You set bit {bit} of GPSET{word}, which is pin {}. Pin 42 is bit 10 of GPSET1, at 0xfe200020, as 42 - 32 = 10.", word as u32 * PINS_PER_WORD + bit)
            }
            None => out.write_str("Pin 42's an output now, but low. Set it: 1 << 10 in GPSET1, at 0xfe200020."),
        }
    },
};

/// It lit, then went off again.
const CLEARED: Pitfall = Pitfall {
    eyes: Eyes::Happy,
    mouth: Mouth::Smile,
    applies: |results| results.every_failure(|case| finished(case).is_some_and(|gpio| !gpio.changes().is_empty() && !gpio.led())),
    says: |_, out| out.write_str("It lit! But it was off again by the end. Leave it on."),
};

/// It didn't get as far as on again.
const NOT_AGAIN: Pitfall = Pitfall {
    eyes: Eyes::Happy,
    mouth: Mouth::Smile,
    applies: |results| results.every_failure(|case| finished(case).is_some_and(|gpio| !gpio.changes().is_empty() && gpio.changes().len() < BLINK_CHANGES)),
    says: |_, out| out.write_str("That's a start! I wanted on, off, then on again. 1 << 10 in GPCLR1, at 0xfe20002c, turns it off."),
};

static LIT: Hardware = Hardware { wanted: "the LED lit", passed: Gpio::led, got: |gpio, out| out.write_str(if gpio.changes().is_empty() { "it never lit" } else { "it was off at the end" }) };

static BLINKED: Hardware = Hardware { wanted: "the LED on, off, then on again", passed: blinked, got: changes };

const ONE_CASE: &[Inputs] = &[[0; INPUT_REGISTERS]];

fn blinked(gpio: &Gpio) -> bool {
    gpio.changes().len() >= BLINK_CHANGES
}

/// The registers that drive the LED, as the explorer shows them.
static LED_REGISTERS: [&Register; 4] = [&GPIO.registers[0], &GPIO.registers[1], &GPIO.registers[2], &GPIO.registers[3]];

pub static LIGHT_BY_HAND: HandsOn = HandsOn {
    name: "light-by-hand",
    title: "Light it by hand",
    goal: "Light the LED, GPIO 42, by flipping its registers' bits.",
    lines: &[
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Real hardware! The Pi's green LED,", b"by the red one, is pin 42 of its", b"GPIO. Let's light it by hand first."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"A pin is an input until it's made an", b"output: 3 bits a pin, 10 pins a", b"register. Pin 42's are bits 6 to 8 of", b"GPFSEL4, and 001 makes it an output."] },
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Then a 1 in its bit of GPSET1 sets", b"it. Pin 42 is bit 10 there, as", b"42 - 32 = 10. GPLEV1 shows each", b"pin's level."] },
    ],
    registers: &LED_REGISTERS,
    passed: Gpio::led,
    done: "It's lit! That's the real LED, by the red one. Next, the same in code.",
};

pub static BLINK_BY_HAND: HandsOn = HandsOn {
    name: "blink-by-hand",
    title: "Blink it by hand",
    goal: "Light the LED, turn it off, then light it again.",
    lines: &[Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now blink it: on, off, then on", b"again. GPCLR1 clears a pin, as GPSET1", b"sets it."] }],
    registers: &LED_REGISTERS,
    passed: blinked,
    done: "On, off and on again: a blink, by hand! Now let's write both in code.",
};

pub static LIGHT: Level = Level {
    name: "light",
    title: "Light the LED",
    goal: "Light the LED, GPIO 42: make it an output, then set it.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now light it in code. The GPIO's", b"registers start at 0xfe200000:", b"GPFSEL4 is at 0xfe200010, and GPSET1", b"at 0xfe200020."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Store what you flipped by hand: 001", b"in GPFSEL4's bits 6 to 8, which is", b"1 << 6, then 1 << 10 in GPSET1."] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: movz x0, #0xfe20, lsl #16 makes", b"the address. The registers are 32", b"bits, so store w registers."] },
    ],
    input_count: 0,
    starting: &[],
    compared: &[],
    edge_cases: ONE_CASE,
    random_cases: 0,
    inputs: no_inputs,
    answer: no_answer,
    pitfalls: &[WIDTH, STILL_INPUT, NEVER_SET, CLEARED],
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: Some(&LIT),
};

pub static BLINK_LEVEL: Level = Level {
    name: "blink",
    title: "Blink it",
    goal: "Light the LED, turn it off, then light it again.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Now blink it in code: on, off, then", b"on again. GPCLR1 is at 0xfe20002c."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"It's over too quickly to see, for", b"now: waiting in between needs a timer,", b"which comes later."] },
    ],
    input_count: 0,
    starting: &[],
    compared: &[],
    edge_cases: ONE_CASE,
    random_cases: 0,
    inputs: no_inputs,
    answer: no_answer,
    pitfalls: &[WIDTH, STILL_INPUT, NEVER_SET, NOT_AGAIN],
    memory: None,
    most_rows: None,
    threads: 1,
    hardware: Some(&BLINKED),
};
