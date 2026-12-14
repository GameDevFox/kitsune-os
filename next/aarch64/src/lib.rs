//! AArch64 instructions as data, for the assembly structure editor in `docs/vision.md`: each
//! form's fixed bits and its operands' fields, from which an instruction word is built from
//! operand values, read back into them, and written as assembly text. No text is parsed.
//!
//! The forms are a subset, growing with the levels, in `forms.rs`, which
//! `scripts/make-aarch64.py` writes from Arm's Machine Readable Specification. An operand's
//! value is what it means rather than how it's stored: a load's offset in bytes, a branch's
//! distance in bytes, a register's number.
#![cfg_attr(not(test), no_std)]

use core::fmt::{self, Write};

mod bitmask;
mod forms;
mod names;
mod recognized;
mod recognized_table;
mod system_registers;
mod writing;
pub use forms::{ALIASES, FORMS};
pub use names::{system_register_name, BARRIER_OPTIONS, PSTATE_FIELDS};
pub use recognized::{recognize, Encoding};
pub use system_registers::SYSTEM_REGISTERS;
pub use writing::{alias, write, write_preferred, Alias, Derived, Piece, Rule};

/// The most operands any form has.
pub const MAX_OPERANDS: usize = 5;
/// A branch's distance is stored in whole instructions, of 4 bytes.
const INSTRUCTION_BYTES: i64 = 4;
const CONDITIONS: [&str; 16] = ["eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv"];
const SHIFT_TYPES: [&str; 4] = ["lsl", "lsr", "asr", "ror"];
/// A system register's `op0` is 2 or 3, stored as the one bit `o0`.
const SYSTEM_OP0_BASE: i64 = 2;
/// How a system register's parts pack into its value, `op0:op1:CRn:CRm:op2`, as LLVM's
/// encoding of one does: each part's width.
const SYSTEM_PARTS: [u32; 5] = [2, 3, 4, 4, 3];
const REGISTER_31: i64 = 31;
/// The shift type that rotates, the last.
const ROTATE: u32 = 3;
/// A PSTATE field's `op2`, below its `op1`; each is 3 bits.
const PSTATE_OP2_BITS: u32 = 3;
/// `adrp` counts in pages of 2^this bytes.
pub const PAGE_BITS: u8 = 12;

/// Bits of an instruction word: `width` of them from bit `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub start: u8,
    pub width: u8,
}

impl Field {
    /// Whether bit `bit` of a word is in this field.
    pub fn holds(self, bit: u8) -> bool {
        (self.start..self.start + self.width).contains(&bit)
    }

    fn most(self) -> u32 {
        ((1u64 << self.width) - 1) as u32
    }

    fn get(self, word: u32) -> u32 {
        word >> self.start & self.most()
    }

    fn put(self, word: u32, value: u32) -> u32 {
        word & !(self.most() << self.start) | (value & self.most()) << self.start
    }
}

/// What register 31 means where a register is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Stack,
    Zero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    /// A general register, 0 to 31, 64 bits wide or 32.
    Register { field: Field, wide: bool, at_31: Special },
    /// A number stored divided by 2^`scale`, which must divide it, up to `most` stored.
    Unsigned { field: Field, scale: u8, most: u32 },
    /// A multiple of `step`, stored divided by it, such as a shift of 0 or 12.
    Steps { field: Field, step: u8 },
    /// A branch's distance in bytes, signed, a multiple of 4.
    Offset { field: Field },
    /// A number that can be below 0, stored divided by 2^`scale` in two's complement, such
    /// as a pair's offset in whole registers.
    Signed { field: Field, scale: u8 },
    /// 0 to 3: shift left, shift right, arithmetic shift right, rotate right, which
    /// arithmetic doesn't have, so `rotate` says whether 3 is allowed.
    ShiftType { field: Field, rotate: bool },
    /// A condition, 0 to 15, in `CONDITIONS`' order.
    Condition { field: Field },
    /// A system register, as `op0:op1:CRn:CRm:op2`, its fields in that order.
    SystemRegister([Field; 5]),
    /// A barrier's option, 0 to 15, by `BARRIER_OPTIONS`, or only "sy" where not `named`.
    Barrier { field: Field, named: bool },
    /// How far from the instruction an address is, as `adr` and `adrp` make: signed, its low
    /// bits in `low` and the rest in `high`, in bytes, or in pages of 2^`PAGE_BITS` bytes where
    /// `page`, which count from the instruction's own page.
    Address { low: Field, high: Field, page: bool },
    /// A PSTATE field an immediate `msr` sets, as `op1 << 3 | op2`, its fields in that order:
    /// only those `PSTATE_FIELDS` names.
    Pstate([Field; 2]),
    /// A logical operation's number, a repeated pattern of ones, as `bitmask` explains, for a
    /// register 64 bits wide or 32, where `n` is fixed at 0. Held as its bits, so a 64-bit one
    /// with its top bit set is below 0.
    Bitmask { n: Field, immr: Field, imms: Field, wide: bool },
    /// The bit `tbz` tests, 0 to 63: its top bit in `high` and the rest in `low`.
    TestBit { low: Field, high: Field },
}

/// The numbers an operand can hold, as `Operand::range` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub lowest: i64,
    pub highest: i64,
    pub step: i64,
}

/// One form of an instruction: what's always so of it, and its operands.
#[derive(Debug, PartialEq, Eq)]
pub struct Form {
    /// Arm's name for it.
    pub name: &'static str,
    pub mnemonic: &'static str,
    /// The bits that make a word this form, and what they are.
    pub mask: u32,
    pub bits: u32,
    pub operands: &'static [Operand],
    pub syntax: &'static [Piece],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not one value for each of the form's operands.
    WrongCount,
    /// A value the operand can't hold: too big, negative, or not a multiple it must be.
    Unencodable { operand: usize },
}

/// `word` with `value` put in `field` as a signed count of `unit`s, if it's a whole number of
/// them and fits.
fn signed_put(field: Field, word: u32, value: i64, unit: i64) -> Option<u32> {
    (value % unit == 0).then_some(())?;
    let count = value / unit;
    let half = 1i64 << (field.width - 1);
    (-half..half).contains(&count).then_some(())?;
    Some(field.put(word, count as u32))
}

/// The bytes an address operand counts in.
pub fn address_unit(page: bool) -> i64 {
    if page { 1 << PAGE_BITS } else { 1 }
}

/// The signed count `field` holds in `word`.
fn signed_get(field: Field, word: u32) -> i64 {
    let unused = 32 - u32::from(field.width);
    i64::from(((field.get(word) << unused) as i32) >> unused)
}

fn fits(value: i64, most: u32) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value <= most)
}

impl Operand {
    /// `word` with this operand's value put in, or `None` if it can't hold it.
    fn put(&self, word: u32, value: i64) -> Option<u32> {
        match *self {
            Operand::ShiftType { field, rotate } => Some(field.put(word, fits(value, if rotate { field.most() } else { ROTATE - 1 })?)),
            Operand::Register { field, .. } | Operand::Condition { field } | Operand::Barrier { field, .. } => Some(field.put(word, fits(value, field.most())?)),
            Operand::Pstate([op1, op2]) => {
                names::pstate_field(value)?;
                Some(op2.put(op1.put(word, (value >> PSTATE_OP2_BITS) as u32), value as u32 & op2.most()))
            }
            Operand::Unsigned { field, scale, most } => {
                let unit = 1i64 << scale;
                (value % unit == 0).then_some(())?;
                Some(field.put(word, fits(value / unit, most)?))
            }
            Operand::Steps { field, step } => {
                (value % i64::from(step) == 0).then_some(())?;
                Some(field.put(word, fits(value / i64::from(step), field.most())?))
            }
            Operand::Offset { field } => signed_put(field, word, value, INSTRUCTION_BYTES),
            Operand::Signed { field, scale } => signed_put(field, word, value, 1 << scale),
            Operand::Address { low, high, page } => {
                let whole = Field { start: 0, width: low.width + high.width };
                let count = signed_put(whole, 0, value, address_unit(page))?;
                Some(high.put(low.put(word, count & low.most()), count >> low.width))
            }
            Operand::Bitmask { n, immr, imms, wide } => {
                let bits = if wide { value as u64 } else { u64::from(u32::try_from(value).ok()?) };
                let (n_value, immr_value, imms_value) = bitmask::encode(bits, wide)?;
                Some(imms.put(immr.put(n.put(word, n_value), immr_value), imms_value))
            }
            Operand::TestBit { low, high } => {
                let bit = fits(value, (1 << (low.width + high.width)) - 1)?;
                Some(high.put(low.put(word, bit), bit >> low.width))
            }
            Operand::SystemRegister(fields) => {
                let mut parts = [0i64; 5];
                let mut rest = u32::try_from(value).ok().filter(|value| *value < 1 << SYSTEM_PARTS.iter().sum::<u32>())?;
                for (part, width) in parts.iter_mut().zip(SYSTEM_PARTS).rev() {
                    *part = i64::from(rest & ((1 << width) - 1));
                    rest >>= width;
                }
                parts[0] -= SYSTEM_OP0_BASE;
                fields.iter().zip(parts).try_fold(word, |word, (field, part)| Some(field.put(word, fits(part, field.most())?)))
            }
        }
    }

    /// This operand's value in `word`.
    fn get(&self, word: u32) -> i64 {
        match *self {
            Operand::Register { field, .. } | Operand::ShiftType { field, .. } | Operand::Condition { field } | Operand::Barrier { field, .. } => i64::from(field.get(word)),
            Operand::Pstate([op1, op2]) => i64::from(op1.get(word) << PSTATE_OP2_BITS | op2.get(word)),
            Operand::Unsigned { field, scale, .. } => i64::from(field.get(word)) << scale,
            Operand::Steps { field, step } => i64::from(field.get(word)) * i64::from(step),
            Operand::Offset { field } => signed_get(field, word) * INSTRUCTION_BYTES,
            Operand::Signed { field, scale } => signed_get(field, word) << scale,
            Operand::Address { low, high, page } => {
                let whole = Field { start: 0, width: low.width + high.width };
                signed_get(whole, high.get(word) << low.width | low.get(word)) * address_unit(page)
            }
            Operand::Bitmask { n, immr, imms, wide } => bitmask::decode(n.get(word), immr.get(word), imms.get(word), wide).map_or(0, |bits| bits as i64),
            Operand::TestBit { low, high } => i64::from(high.get(word) << low.width | low.get(word)),
            Operand::SystemRegister(fields) => {
                let parts = fields.map(|field| i64::from(field.get(word)));
                let op0 = parts[0] + SYSTEM_OP0_BASE;
                [op0, parts[1], parts[2], parts[3], parts[4]].iter().zip(SYSTEM_PARTS).fold(0, |value, (part, width)| value << width | part)
            }
        }
    }

    /// The largest number it holds, or for a branch's distance, which is signed, the largest
    /// below 0, without its sign.
    pub fn largest(&self) -> u64 {
        match *self {
            Operand::ShiftType { rotate: false, .. } => u64::from(ROTATE - 1),
            Operand::Register { field, .. } | Operand::ShiftType { field, .. } | Operand::Condition { field } | Operand::Barrier { field, .. } => u64::from(field.most()),
            // The largest that names a field.
            Operand::Pstate(_) => PSTATE_FIELDS.iter().map(|&(value, _)| value as u64).max().unwrap_or(0),
            Operand::Unsigned { scale, most, .. } => u64::from(most) << scale,
            Operand::Steps { field, step } => u64::from(field.most()) * u64::from(step),
            Operand::Offset { field } => (1 << (field.width - 1)) * INSTRUCTION_BYTES.unsigned_abs(),
            Operand::Signed { field, scale } => (1 << (field.width - 1)) << scale,
            Operand::Address { low, high, page } => (1 << (low.width + high.width - 1)) * address_unit(page).unsigned_abs(),
            Operand::SystemRegister(_) => (1 << SYSTEM_PARTS.iter().sum::<u32>()) - 1,
            // Room for its digits: not every number up to it is one.
            Operand::Bitmask { wide: true, .. } => u64::MAX,
            Operand::Bitmask { wide: false, .. } => u32::MAX.into(),
            Operand::TestBit { low, high } => (1 << (low.width + high.width)) - 1,
        }
    }

    /// Every number it holds lies between `lowest` and `highest`, a multiple of `step`, for
    /// a number entered in decimal to grey what can't go in. Some it can't hold lie between too,
    /// as a logical number, a PSTATE field or a reserved shift: `encode` has the last word.
    pub fn range(&self) -> Range {
        let below = |width: u8, unit: i64| Range { lowest: -(1 << (width - 1)) * unit, highest: ((1 << (width - 1)) - 1) * unit, step: unit };
        match *self {
            Operand::Unsigned { scale, most, .. } => Range { lowest: 0, highest: i64::from(most) << scale, step: 1 << scale },
            Operand::Steps { field, step } => Range { lowest: 0, highest: i64::from(field.most()) * i64::from(step), step: step.into() },
            Operand::Offset { field } => below(field.width, INSTRUCTION_BYTES),
            Operand::Signed { field, scale } => below(field.width, 1 << scale),
            Operand::Address { low, high, page } => below(low.width + high.width, address_unit(page)),
            _ => Range { lowest: 0, highest: i64::try_from(self.largest()).unwrap_or(i64::MAX), step: 1 },
        }
    }

    /// Whether `word` holds a value it can: not a reserved one, such as a rotate where
    /// arithmetic has none, or a shift past a 32-bit register's width.
    fn valid(&self, word: u32) -> bool {
        match *self {
            Operand::ShiftType { field, rotate: false } => field.get(word) < ROTATE,
            Operand::Unsigned { field, most, .. } => field.get(word) <= most,
            Operand::Pstate(_) => names::pstate_field(self.get(word)).is_some(),
            Operand::Bitmask { n, immr, imms, wide } => bitmask::decode(n.get(word), immr.get(word), imms.get(word), wide).is_some(),
            _ => true,
        }
    }

    /// Whether it can be below 0.
    pub fn signed(&self) -> bool {
        matches!(self, Operand::Offset { .. } | Operand::Signed { .. } | Operand::Address { .. })
    }

    /// Writes `value` as this operand is written in assembly text, such as `x0` or `lsl`.
    pub fn write(&self, value: i64, out: &mut impl Write) -> fmt::Result {
        match *self {
            Operand::Register { wide, at_31, .. } => match (value, at_31, wide) {
                (REGISTER_31, Special::Stack, true) => out.write_str("sp"),
                (REGISTER_31, Special::Stack, false) => out.write_str("wsp"),
                (REGISTER_31, Special::Zero, true) => out.write_str("xzr"),
                (REGISTER_31, Special::Zero, false) => out.write_str("wzr"),
                (number, _, wide) => write!(out, "{}{number}", if wide { 'x' } else { 'w' }),
            },
            Operand::ShiftType { .. } => out.write_str(SHIFT_TYPES[value as usize & 3]),
            Operand::Condition { .. } => out.write_str(CONDITIONS[value as usize & 15]),
            Operand::Barrier { named, .. } => match BARRIER_OPTIONS.get(value as usize).copied().flatten() {
                Some(name) if named || value == names::FULL_SYSTEM => out.write_str(name),
                _ => write!(out, "#{value}"),
            },
            Operand::Pstate(_) => out.write_str(names::pstate_field(value).unwrap_or("?")),
            // By Arm's name where it has one, else by its parts, which assemblers also read.
            Operand::SystemRegister(_) => match system_register_name(value) {
                Some(name) => out.write_str(name),
                None => {
                    let part = |index: usize| value >> SYSTEM_PARTS[index + 1..].iter().sum::<u32>() & ((1 << SYSTEM_PARTS[index]) - 1);
                    write!(out, "s{}_{}_c{}_c{}_{}", part(0), part(1), part(2), part(3), part(4))
                }
            },
            Operand::Unsigned { .. } | Operand::Steps { .. } | Operand::Signed { .. } | Operand::TestBit { .. } => write!(out, "{value}"),
            Operand::Bitmask { .. } => write!(out, "{:#x}", value as u64),
            // Hex, as addresses are, so the two can be added by eye.
            Operand::Offset { .. } | Operand::Address { .. } => write!(out, "{}{:#x}", if value < 0 { "-" } else { "" }, value.unsigned_abs()),
        }
    }
}

/// The word for `form` with `values`, one for each of its operands.
pub fn encode(form: &Form, values: &[i64]) -> Result<u32, Error> {
    if values.len() != form.operands.len() {
        return Err(Error::WrongCount);
    }
    form.operands.iter().zip(values).enumerate().try_fold(form.bits, |word, (operand, (kind, &value))| kind.put(word, value).ok_or(Error::Unencodable { operand }))
}

/// The form a word is, and its operands' values, the rest 0, or `None` if it isn't one of
/// `FORMS`, or holds a value one of its operands reserves.
pub fn decode(word: u32) -> Option<(&'static Form, [i64; MAX_OPERANDS])> {
    let form = FORMS.iter().find(|form| word & form.mask == form.bits && form.operands.iter().all(|operand| operand.valid(word)))?;
    let mut values = [0; MAX_OPERANDS];
    for (value, operand) in values.iter_mut().zip(form.operands) {
        *value = operand.get(word);
    }
    Some((form, values))
}
