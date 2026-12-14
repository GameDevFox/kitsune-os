//! What an instruction is when it's first inserted, before its operands are changed: zeros,
//! mostly, but chosen where zeros would read as something else.

use aarch64::{encode, Alias, Form, MAX_OPERANDS};

/// x30, where a call leaves the way back.
const LINK_REGISTER: i64 = 30;
const RETURN: &str = "RET_64R_branch_reg";

/// Forms that, with the same source register twice, read as an alias, as `csinc x0, x0, x0,
/// eq` is `cinc x0, x0, ne`, and `extr x0, x0, x0, #0` is `ror`.
const TWO_SOURCES_WITH_ALIASES: [&str; 4] = ["CSINC_", "CSINV_", "CSNEG_", "EXTR_"];
/// Their operands to start with, a destination, two sources and one more: the second source
/// register x1, so it's itself.
const SECOND_SOURCE_X1: [i64; 4] = [0, 0, 1, 0];
/// The bitfield aliases with nothing fixed, which with all zeros read as their siblings, as
/// `ubfiz` would be `ubfx`. They start with a field at bit 4, 8 bits wide, in an x register.
const FIELD_INSERTS: [&str; 3] = ["ubfiz", "sbfiz", "bfi"];
const FIELD_PLACE: i64 = 4;
const FIELD_WIDTH: i64 = 8;
const X_BITS: i64 = 64;
/// As their real form has them: a destination, a source, then immr and imms, which for an
/// insert are the register's size less the place, and the width less one.
const FIELD_INSERT_START: [i64; 4] = [0, 0, X_BITS - FIELD_PLACE, FIELD_WIDTH - 1];

/// What `form` is when it's inserted: its operands' fields all zero, but for a return, which
/// is almost always to where a call came from, and those that would read as their aliases.
pub fn starting_word(form: &Form) -> u32 {
    let values: &[i64] = if form.name == RETURN {
        &[LINK_REGISTER]
    } else if TWO_SOURCES_WITH_ALIASES.iter().any(|prefix| form.name.starts_with(prefix)) {
        &SECOND_SOURCE_X1
    } else {
        &[]
    };
    encode(form, values).unwrap_or(form.bits)
}

/// What an alias is when it's inserted: its real form with the alias's fixed operands, and
/// every other one zero, but for the bitfield inserts, which start with a field.
pub fn alias_word(form: &Form, alias: &Alias) -> u32 {
    let mut values = [0; MAX_OPERANDS];
    if FIELD_INSERTS.contains(&alias.mnemonic) {
        values[..FIELD_INSERT_START.len()].copy_from_slice(&FIELD_INSERT_START);
    }
    for &(index, value) in alias.fixed {
        values[index] = value;
    }
    encode(form, &values[..form.operands.len()]).unwrap_or(form.bits)
}
