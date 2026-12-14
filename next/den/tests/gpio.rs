//! The virtual GPIO a program in Den drives the LED through.

use den::device::data_abort;
use den::gpio::{carry_out, Gpio, Led, GPCLR0, GPFSEL0, GPIO, GPLEV0, GPSET0, LED_PIN};
use den::Registers;

const STR_W1: u32 = 0xb900_0001;
const LDR_W2: u32 = 0xb940_0002;
const STR_X1: u32 = 0xf900_0001;
const STRB_W1: u32 = 0x3900_0001;
/// The LED's function bits in `GPFSEL4`, and its bit in `GPSET1` and `GPCLR1`.
const FUNCTION_WORD: u64 = GPFSEL0 + 4 * 4;
const OUTPUT: u32 = 1 << 6;
const SECOND_WORD: u64 = 4;
const LED_BIT: u32 = 1 << (LED_PIN - 32);

fn write(gpio: &mut Gpio, offset: u64, value: u32) -> Option<Led> {
    let mut registers = Registers::start(1);
    registers.x[1] = value.into();
    carry_out(gpio, STR_W1, GPIO + offset, &mut registers)
}

#[test]
fn lights_once_an_output_and_set() {
    let mut gpio = Gpio::new();
    assert_eq!(write(&mut gpio, FUNCTION_WORD, OUTPUT), Some(Led::Unchanged), "an output, but low");
    assert_eq!(write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT), Some(Led::Lit(true)));
    assert_eq!(write(&mut gpio, GPCLR0 + SECOND_WORD, LED_BIT), Some(Led::Lit(false)));
    assert_eq!(write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT), Some(Led::Lit(true)));
    assert_eq!(gpio.changes(), [true, false, true]);
    assert_eq!(gpio.set_written[1], LED_BIT);
    assert_eq!(gpio.clear_written[1], LED_BIT);
}

#[test]
fn an_input_set_goes_high_once_its_an_output() {
    let mut gpio = Gpio::new();
    assert_eq!(write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT), Some(Led::Unchanged), "an input still");
    assert_eq!(write(&mut gpio, FUNCTION_WORD, OUTPUT), Some(Led::Lit(true)));
    // And one cleared while an input stays low.
    let mut gpio = Gpio::new();
    write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT);
    write(&mut gpio, GPCLR0 + SECOND_WORD, LED_BIT);
    assert_eq!(write(&mut gpio, FUNCTION_WORD, OUTPUT), Some(Led::Unchanged));
}

#[test]
fn an_input_reads_as_low() {
    let mut gpio = Gpio::new();
    write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT);
    assert_eq!(gpio.read(GPLEV0 + SECOND_WORD), Some(0));
}

#[test]
fn setting_another_pin_leaves_the_led_alone() {
    let mut gpio = Gpio::new();
    write(&mut gpio, FUNCTION_WORD, OUTPUT);
    assert_eq!(write(&mut gpio, GPSET0, LED_BIT), Some(Led::Unchanged), "pin 10, in the first word");
    assert!(!gpio.led());
    assert_eq!(gpio.set_written, [LED_BIT, 0]);
}

#[test]
fn reads_back_functions_and_levels() {
    let mut gpio = Gpio::new();
    write(&mut gpio, FUNCTION_WORD, OUTPUT);
    write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT);
    let mut registers = Registers::start(1);
    let read = |gpio: &mut Gpio, registers: &mut Registers, offset| {
        assert_eq!(carry_out(gpio, LDR_W2, GPIO + offset, registers), Some(Led::Unchanged));
        registers.x[2]
    };
    assert_eq!(read(&mut gpio, &mut registers, FUNCTION_WORD), OUTPUT.into());
    assert_eq!(read(&mut gpio, &mut registers, GPLEV0 + SECOND_WORD), LED_BIT.into());
    assert_eq!(read(&mut gpio, &mut registers, GPSET0 + SECOND_WORD), 0, "setting reads as 0");
    assert_eq!(registers.pc, 3 * 4, "moved past each");
}

#[test]
fn refuses_what_a_32_bit_register_cant_take() {
    let mut gpio = Gpio::new();
    let mut registers = Registers::start(1);
    for (word, offset) in [(STR_X1, FUNCTION_WORD), (STRB_W1, FUNCTION_WORD), (STR_W1, FUNCTION_WORD + 1), (STR_W1, GPLEV0), (STR_W1, 0x3c), (STR_W1, 0x100)] {
        assert_eq!(carry_out(&mut gpio, word, GPIO + offset, &mut registers), None, "{word:#x} at {offset:#x}");
    }
    assert_eq!(carry_out(&mut gpio, STR_W1, GPIO - 4, &mut registers), None, "below it");
    assert_eq!(registers.pc, 0, "nothing ran");
    assert_eq!(gpio, Gpio::new());
}

#[test]
fn only_a_data_abort_is_an_access() {
    // A data abort from user mode, writing; then a supervisor call.
    assert!(data_abort(0x9200_0046));
    assert!(!data_abort(0x5600_0000));
}

#[test]
fn keeps_the_first_changes_once_there_are_too_many() {
    let mut gpio = Gpio::new();
    write(&mut gpio, FUNCTION_WORD, OUTPUT);
    for _ in 0..den::gpio::MOST_CHANGES {
        write(&mut gpio, GPSET0 + SECOND_WORD, LED_BIT);
        write(&mut gpio, GPCLR0 + SECOND_WORD, LED_BIT);
    }
    assert_eq!(gpio.changes().len(), den::gpio::MOST_CHANGES);
    assert_eq!(gpio.changes()[..2], [true, false]);
}
