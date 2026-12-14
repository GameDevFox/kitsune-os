//! Devices' registers described as data, for the register explorer in "Poking hardware live"
//! in `docs/vision.md`: after Arm's CMSIS-SVD, its device, register and field, and its
//! `dim`, which writes a run of alike fields, as `FSEL40` to `FSEL49`, once. Written by hand
//! from Broadcom's *BCM2711 ARM Peripherals*, as there's no SVD for it. `explorer` says what
//! moving and flipping a bit do, so the kernel's scene only draws and carries out.
#![cfg_attr(not(test), no_std)]

pub mod explorer;
pub mod gpio;

/// What a program can do with a register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadWrite,
    ReadOnly,
    /// It reads as 0, and writing a 1 to a bit acts, as setting a pin does; a 0 does nothing.
    WriteOnly,
}

/// A run of `count` alike fields, each `width` bits, the first from bit `lowest`. With a
/// count above 1, each is numbered, from `first`, after its name, as `FSEL42`.
#[derive(Clone, Copy, Debug)]
pub struct Fields {
    pub name: &'static str,
    pub lowest: u32,
    pub width: u32,
    pub count: u32,
    pub first: u32,
    /// What one is, as Aki says it, with `{}` for its number: "pin {}'s function".
    pub about: &'static str,
}

#[derive(Debug)]
pub struct Register {
    pub name: &'static str,
    /// From its device's base.
    pub offset: u64,
    pub access: Access,
    pub about: &'static str,
    /// Its fields, lowest first; any bit in none is reserved.
    pub fields: &'static [Fields],
}

/// One field of a register: which run, and which in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub run: usize,
    pub index: u32,
}

impl Register {
    /// The field `bit` is in, if it's in one.
    pub fn field_at(&self, bit: u32) -> Option<Field> {
        self.fields.iter().enumerate().find_map(|(run, fields)| {
            let end = fields.lowest + fields.width * fields.count;
            (fields.lowest..end).contains(&bit).then(|| Field { run, index: (bit - fields.lowest) / fields.width })
        })
    }

    /// A field's lowest bit and its width.
    pub fn bits_of(&self, field: Field) -> (u32, u32) {
        let fields = &self.fields[field.run];
        (fields.lowest + field.index * fields.width, fields.width)
    }

    /// A field's number, for a run of more than one.
    pub fn number_of(&self, field: Field) -> Option<u32> {
        let fields = &self.fields[field.run];
        (fields.count > 1).then_some(fields.first + field.index)
    }

    /// A field's value in `value`.
    pub fn value_of(&self, field: Field, value: u32) -> u32 {
        let (lowest, width) = self.bits_of(field);
        value >> lowest & ((1 << width) - 1)
    }
}

pub struct Device {
    pub name: &'static str,
    pub base: u64,
    pub registers: &'static [Register],
}

impl Device {
    pub fn register(&self, name: &str) -> Option<&'static Register> {
        self.registers.iter().find(|register| register.name == name)
    }
}
