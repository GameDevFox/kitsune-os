//! Names for operands that are a choice of a few: barrier options and PSTATE fields, as Arm's
//! assembler writes them. System registers' names are Arm's, in `system_registers.rs`.

/// A barrier's option, by its 4-bit value: which accesses it orders, and how widely.
/// Unnamed values are written as numbers.
pub const BARRIER_OPTIONS: [Option<&str>; 16] = [
    None,
    Some("oshld"),
    Some("oshst"),
    Some("osh"),
    None,
    Some("nshld"),
    Some("nshst"),
    Some("nsh"),
    None,
    Some("ishld"),
    Some("ishst"),
    Some("ish"),
    None,
    Some("ld"),
    Some("st"),
    Some("sy"),
];

/// The full system barrier, the only option `isb` has a name for.
pub const FULL_SYSTEM: i64 = 15;

/// PSTATE fields an immediate `msr` can set, by `op1 << 3 | op2`.
pub const PSTATE_FIELDS: [(i64, &str); 8] = [
    (0b000_011, "UAO"),
    (0b000_100, "PAN"),
    (0b000_101, "SPSel"),
    (0b011_001, "SSBS"),
    (0b011_010, "DIT"),
    (0b011_100, "TCO"),
    (0b011_110, "DAIFSet"),
    (0b011_111, "DAIFClr"),
];

pub fn pstate_field(value: i64) -> Option<&'static str> {
    PSTATE_FIELDS.iter().find(|&&(each, _)| each == value).map(|&(_, name)| name)
}

/// Arm's name for the system register `value`, as `op0:op1:CRn:CRm:op2`, if it has one.
pub fn system_register_name(value: i64) -> Option<&'static str> {
    let value = u16::try_from(value).ok()?;
    let at = crate::SYSTEM_REGISTERS.binary_search_by_key(&value, |&(each, _)| each).ok()?;
    Some(crate::SYSTEM_REGISTERS[at].1)
}
