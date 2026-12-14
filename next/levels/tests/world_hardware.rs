//! World 10, Hardware: the LED, through the virtual GPIO, each program a list of stores
//! carried out by `den::gpio` as Den carries them out.

mod common;

use common::said;
use den::gpio::{carry_out, Gpio, GPIO};
use den::{Registers, Stopped, Why};
use levels::{by_name, Check, Ran, Seeded, Verdict};

/// `str w1, [x0]`.
const STR_W1: u32 = 0xb900_0001;
const GPFSEL4: u64 = 0x10;
const GPSET1: u64 = 0x20;
const GPCLR1: u64 = 0x2c;
const OUTPUT: u32 = 1 << 6;
const LED: u32 = 1 << 10;

/// The GPIO after storing each value at each register in turn.
fn stored(stores: &[(u64, u32)]) -> Gpio {
    let mut gpio = Gpio::new();
    for &(offset, value) in stores {
        let mut registers = Registers::start(1);
        registers.x[1] = value.into();
        carry_out(&mut gpio, STR_W1, GPIO + offset, &mut registers).expect("a GPIO register");
    }
    gpio
}

fn check(name: &str, ran: Ran, gpio: Gpio) -> Check {
    let mut check = Check::new(by_name(name).unwrap(), &mut Seeded::new(1));
    while check.next().is_some() {
        check.record_with_devices(ran, [0; levels::DATA_BYTES], gpio);
    }
    check
}

fn finishing(name: &str, stores: &[(u64, u32)]) -> Check {
    check(name, Ran::Finished(Registers::start(1)), stored(stores))
}

fn described(check: &Check) -> String {
    let Some(Verdict::Failed { shown, .. }) = check.verdict() else { return String::new() };
    let mut text = String::new();
    levels::describe(check.level(), check.result(shown).unwrap(), &mut text).unwrap();
    text
}

#[test]
fn lighting_it_takes_an_output_then_setting_it() {
    assert_eq!(finishing("light", &[(GPFSEL4, OUTPUT), (GPSET1, LED)]).verdict(), Some(Verdict::Passed));
    let unlit = finishing("light", &[]);
    assert_eq!(described(&unlit), "I wanted the LED lit, but it never lit.");
}

#[test]
fn setting_an_input_says_to_make_it_an_output() {
    let check = finishing("light", &[(GPSET1, LED)]);
    assert!(said(&check).starts_with("Pin 42 is still an input"), "{}", said(&check));
    assert_eq!(described(&check), "I wanted the LED lit, but it never lit.");
    let check = finishing("light", &[(GPFSEL4, 0b100 << 6), (GPSET1, LED)]);
    assert!(said(&check).contains("are 100, but an output is 001"), "{}", said(&check));
}

#[test]
fn setting_the_wrong_pin_says_which_it_was() {
    let check = finishing("light", &[(GPFSEL4, OUTPUT), (0x1c, LED)]);
    assert!(said(&check).starts_with("You set bit 10 of GPSET0, which is pin 10."), "{}", said(&check));
    let check = finishing("light", &[(GPFSEL4, OUTPUT)]);
    assert!(said(&check).contains("an output now, but low"), "{}", said(&check));
}

#[test]
fn clearing_it_after_lighting_it_fails() {
    let check = finishing("light", &[(GPFSEL4, OUTPUT), (GPSET1, LED), (GPCLR1, LED)]);
    assert!(said(&check).starts_with("It lit!"), "{}", said(&check));
    assert_eq!(described(&check), "I wanted the LED lit, but it was off at the end.");
    // Set and cleared while an input, it never lit, so that's not it.
    let check = finishing("light", &[(GPSET1, LED), (GPCLR1, LED), (GPFSEL4, OUTPUT)]);
    assert_eq!(check.verdict(), Some(Verdict::Failed { shown: 0, pitfall: None }));
}

#[test]
fn setting_it_before_its_an_output_lights_it_too() {
    assert_eq!(finishing("light", &[(GPSET1, LED), (GPFSEL4, OUTPUT)]).verdict(), Some(Verdict::Passed));
}

#[test]
fn a_wide_store_says_the_registers_are_32_bits() {
    let crashed = Ran::Crashed(Stopped { why: Why::Wrote { address: GPIO + GPSET1 }, row: Some(1) }, Registers::start(1));
    assert!(said(&check("light", crashed, Gpio::new())).starts_with("The GPIO's registers are 32 bits"));
    // Elsewhere, it's the shared pitfall's to explain.
    let elsewhere = Ran::Crashed(Stopped { why: Why::Wrote { address: 0x20 }, row: Some(1) }, Registers::start(1));
    assert!(!said(&check("light", elsewhere, Gpio::new())).starts_with("The GPIO's"));
}

#[test]
fn blinking_is_on_off_and_on_again() {
    let on = (GPSET1, LED);
    let off = (GPCLR1, LED);
    assert_eq!(finishing("blink", &[(GPFSEL4, OUTPUT), on, off, on]).verdict(), Some(Verdict::Passed));
    let once = finishing("blink", &[(GPFSEL4, OUTPUT), on, off]);
    assert!(said(&once).starts_with("That's a start!"), "{}", said(&once));
    assert_eq!(described(&once), "I wanted the LED on, off, then on again, but it went on, off.");
    // Setting it twice in a row is one change.
    assert_ne!(finishing("blink", &[(GPFSEL4, OUTPUT), on, on, off]).verdict(), Some(Verdict::Passed));
}

fn by_hand(name: &str) -> &'static levels::HandsOn {
    levels::LEVELS.iter().find_map(|activity| match activity {
        levels::Activity::Hands(hands) if hands.name == name => Some(*hands),
        _ => None,
    }).unwrap()
}

#[test]
fn by_hand_the_led_lit_and_blinked_are_the_goals() {
    let output = (GPFSEL4, OUTPUT);
    let (on, off) = ((GPSET1, LED), (GPCLR1, LED));
    let light = by_hand("light-by-hand");
    assert!((light.passed)(&stored(&[output, on])));
    assert!(!(light.passed)(&stored(&[output])));
    let blink = by_hand("blink-by-hand");
    assert!(!(blink.passed)(&stored(&[output, on])), "lit isn't a blink");
    assert!(!(blink.passed)(&stored(&[output, on, off])));
    assert!((blink.passed)(&stored(&[output, on, off, on])));
}
