//! One operand's value: stepped up or down, or read from what was typed.

use aarch64::{address_unit, Operand, PSTATE_FIELDS};

use crate::INSTRUCTION_BYTES;

const HEX: u32 = 16;
const DECIMAL: u32 = 10;
/// What wraps around rather than stopping at its ends: registers, shift types, conditions.
const REGISTERS: i64 = 32;
const CONDITIONS: i64 = 16;

/// `value` moved one step up or down: registers, shift types and conditions wrap around,
/// and anything else moves by the smallest amount it can hold.
pub(crate) fn stepped(operand: Operand, value: i64, step: i64) -> i64 {
    let wrapping = |count: i64| (value + step).rem_euclid(count);
    match operand {
        Operand::Register { .. } => wrapping(REGISTERS),
        Operand::ShiftType { .. } => wrapping(operand.largest() as i64 + 1),
        Operand::Condition { .. } => wrapping(CONDITIONS),
        Operand::Unsigned { scale, .. } => value + step * (1 << scale),
        Operand::Steps { step: size, .. } => value + step * i64::from(size),
        Operand::Offset { .. } => value + step * INSTRUCTION_BYTES,
        Operand::Signed { scale, .. } => value + step * (1 << scale),
        Operand::Address { page, .. } => value + step * address_unit(page),
        Operand::TestBit { .. } => wrapping(operand.largest() as i64 + 1),
        // Most numbers aren't one, so a step may well be red.
        Operand::Bitmask { .. } => value + step,
        Operand::SystemRegister(_) => value + step,
        Operand::Barrier { .. } => wrapping(operand.largest() as i64 + 1),
        Operand::Pstate(_) => {
            let place = PSTATE_FIELDS.iter().position(|&(each, _)| each == value).unwrap_or(0) as i64;
            PSTATE_FIELDS[(place + step).rem_euclid(PSTATE_FIELDS.len() as i64) as usize].0
        }
    }
}

/// A number as typed: decimal, or hex after `0x`, either perhaps after a `-`.
pub(crate) fn parse(text: &[u8]) -> Option<i64> {
    let (negative, text) = match text.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (digits, radix) = match text.strip_prefix(b"0x") {
        Some(rest) => (rest, HEX),
        None => (text, DECIMAL),
    };
    let digits = core::str::from_utf8(digits).ok()?;
    // `from_str_radix` would take a sign too, and there's one already.
    digits.bytes().all(|digit| digit.is_ascii_hexdigit()).then_some(())?;
    let value = i64::from_str_radix(digits, radix).ok()?;
    Some(if negative { -value } else { value })
}
