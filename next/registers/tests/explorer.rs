//! Moving the explorer's cursor, and what flipping a bit writes.

use registers::explorer::{Explorer, Move, Write};
use registers::gpio::GPIO;
use registers::{Field, Register};

static SHOWN: [&Register; 4] = [&GPIO.registers[0], &GPIO.registers[1], &GPIO.registers[2], &GPIO.registers[3]];

#[test]
fn moves_and_stops_at_the_edges() {
    let mut explorer = Explorer::new(&SHOWN);
    explorer.moved(Move::Up);
    explorer.moved(Move::Right);
    assert_eq!((explorer.chosen, explorer.bit), (0, 0));
    explorer.moved(Move::Left);
    explorer.moved(Move::Down);
    assert_eq!((explorer.chosen, explorer.bit), (1, 1), "left goes up the bits, as 31 is drawn leftmost");
    for _ in 0..40 {
        explorer.moved(Move::Left);
        explorer.moved(Move::Down);
    }
    assert_eq!((explorer.chosen, explorer.bit), (3, 31));
}

#[test]
fn flipping_a_bit_writes_as_its_register_takes_it() {
    let mut explorer = Explorer::new(&SHOWN);
    explorer.bit = 6;
    assert_eq!(explorer.flip(0b1000_0001), Some(Write { offset: 0x10, value: 0b1100_0001 }), "the rest kept");
    assert_eq!(explorer.flip(0b0100_0000), Some(Write { offset: 0x10, value: 0 }), "and back");
    explorer.chosen = 1;
    explorer.bit = 10;
    assert_eq!(explorer.flip(0), Some(Write { offset: 0x20, value: 1 << 10 }), "a set register's bit alone");
    assert_eq!(explorer.flip(u32::MAX), Some(Write { offset: 0x20, value: 1 << 10 }), "whatever it reads");
    explorer.chosen = 3;
    assert_eq!(explorer.flip(1 << 10), None, "a level can only be read");
}

#[test]
fn a_reserved_bit_writes_nothing() {
    let mut explorer = Explorer::new(&SHOWN);
    explorer.bit = 30;
    assert_eq!(explorer.flip(0), None, "GPFSEL4's top two bits");
    explorer.chosen = 1;
    explorer.bit = 26;
    assert_eq!(explorer.flip(0), None, "past pin 57");
    explorer.bit = 25;
    assert!(explorer.flip(0).is_some(), "pin 57");
}

#[test]
fn fields_are_found_and_numbered_by_their_bits() {
    let fsel = GPIO.register("GPFSEL4").unwrap();
    let led = fsel.field_at(8).unwrap();
    assert_eq!(led, Field { run: 0, index: 2 });
    assert_eq!(fsel.number_of(led), Some(42));
    assert_eq!(fsel.bits_of(led), (6, 3));
    assert_eq!(fsel.value_of(led, 0b111 << 9 | 0b001 << 6 | 0b111 << 3), 0b001);
    assert_eq!(fsel.field_at(29).and_then(|field| fsel.number_of(field)), Some(49));
    let set = GPIO.register("GPSET1").unwrap();
    assert_eq!(set.field_at(10).and_then(|field| set.number_of(field)), Some(42));
}

#[test]
fn a_field_alone_has_no_number() {
    static ALONE: [registers::Fields; 1] = [registers::Fields { name: "ENABLE", lowest: 0, width: 1, count: 1, first: 0, about: "on" }];
    let register = Register { name: "CONTROL", offset: 0, access: registers::Access::ReadWrite, about: "", fields: &ALONE };
    assert_eq!(register.number_of(register.field_at(0).unwrap()), None);
}

#[test]
fn the_gpio_described_is_dens() {
    assert_eq!(GPIO.base, den::gpio::GPIO);
    let gpio = den::gpio::Gpio::new();
    for register in GPIO.registers {
        assert!(gpio.read(register.offset).is_some(), "{} reads", register.name);
    }
    for (name, offset) in [("GPFSEL4", den::gpio::GPFSEL0 + 0x10), ("GPSET1", den::gpio::GPSET0 + 4), ("GPCLR1", den::gpio::GPCLR0 + 4), ("GPLEV1", den::gpio::GPLEV0 + 4)] {
        assert_eq!(GPIO.register(name).unwrap().offset, offset, "{name}");
    }
    let set = GPIO.register("GPSET1").unwrap();
    assert_eq!(set.field_at(den::gpio::LED_PIN - 32).and_then(|field| set.number_of(field)), Some(den::gpio::LED_PIN));
}
