//! How forms are written as assembly text, by their own syntax or an alias's.

use core::fmt::{self, Write};

use crate::{Form, Operand, ALIASES};

/// How a form is written after its mnemonic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(&'static str),
    Operand(usize),
    /// Some text and an operand, written only when the operand isn't 0.
    IfNotZero(&'static str, usize),
    /// A register's shift, its type then its amount, as `, lsr #4`, unless it's none at all.
    Shift(usize, usize),
    /// A 64-bit register written 32 bits wide, as `sxtb x0, w1` writes what it extends.
    Narrow(usize),
    /// `tbz`'s register, then the bit it tests: an x register for a bit in the top half,
    /// and a w register for one in the bottom.
    Tested(usize, usize),
    /// A number an alias works out from the real form's operands.
    Derived(Derived),
}

/// What an alias writes in place of an operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Derived {
    /// A condition the other way round, as `cset w0, ne` is `csinc w0, wzr, wzr, eq`.
    Inverted(usize),
    /// `width - value`, as a bitfield move stores a shift left in its rotation: the operand,
    /// and the register's width. Never written for a rotation of 0, which shifts nothing.
    Opposite(usize, u8),
    /// One more, as a bitfield's width is one more than its last bit.
    Next(usize),
    /// The first operand less the second, plus one: the width from one bit to another.
    Span(usize, usize),
}

/// What an alias needs of the real form's operands, besides values `fixed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// These two are the same, as `cinc x0, x1, lt` is `csinc x0, x1, x1, ge`.
    Same(usize, usize),
    /// This one is below the number, as conditions `cset` can invert are below `al`.
    Below(usize, i64),
    /// The first is below the second.
    Before(usize, usize),
    /// The first plus one is the second.
    Next(usize, usize),
}

impl Rule {
    fn holds(self, values: &[i64]) -> bool {
        match self {
            Rule::Same(first, second) => values[first] == values[second],
            Rule::Below(index, number) => values[index] < number,
            Rule::Before(first, second) => values[first] < values[second],
            Rule::Next(first, second) => values[first] + 1 == values[second],
        }
    }
}

/// Another name for some of a form's words, which people read in its place: `cmp x1, x2` for
/// `subs xzr, x1, x2`. The CPU has no `cmp`; see "Aliases, both" in `docs/vision.md`.
#[derive(Debug, PartialEq, Eq)]
pub struct Alias {
    /// Arm's name for the real form.
    pub form: &'static str,
    pub mnemonic: &'static str,
    /// The operands, by their place in the real form, that must have these values.
    pub fixed: &'static [(usize, i64)],
    pub rules: &'static [Rule],
    /// How it's written after its mnemonic, naming the real form's operands.
    pub syntax: &'static [Piece],
}

/// Writes `form` with `values` as assembly text, as an assembler reads it.
pub fn write(form: &Form, values: &[i64], out: &mut impl Write) -> fmt::Result {
    write_pieces(form, form.mnemonic, form.syntax, values, out)
}

/// The alias `form` with `values` is read as, if it has one.
pub fn alias(form: &Form, values: &[i64]) -> Option<&'static Alias> {
    ALIASES.iter().find(|alias| {
        alias.form == form.name && alias.fixed.iter().all(|&(index, value)| values.get(index) == Some(&value)) && alias.rules.iter().all(|rule| rule.holds(values))
    })
}

/// Writes `form` with `values` as people read it: as its alias, if it has one, or else as
/// itself.
pub fn write_preferred(form: &Form, values: &[i64], out: &mut impl Write) -> fmt::Result {
    match alias(form, values) {
        Some(alias) => write_pieces(form, alias.mnemonic, alias.syntax, values, out),
        None => write(form, values, out),
    }
}

fn write_pieces(form: &Form, mnemonic: &str, syntax: &[Piece], values: &[i64], out: &mut impl Write) -> fmt::Result {
    out.write_str(mnemonic)?;
    for piece in syntax {
        match *piece {
            Piece::Text(text) => out.write_str(text)?,
            Piece::Operand(index) => form.operands[index].write(values[index], out)?,
            Piece::IfNotZero(text, index) if values[index] != 0 => {
                out.write_str(text)?;
                form.operands[index].write(values[index], out)?;
            }
            Piece::IfNotZero(..) => {}
            Piece::Shift(kind, amount) if values[kind] != 0 || values[amount] != 0 => {
                out.write_str(", ")?;
                form.operands[kind].write(values[kind], out)?;
                write!(out, " #{}", values[amount])?;
            }
            Piece::Shift(..) => {}
            Piece::Narrow(index) => narrowed(form.operands[index]).write(values[index], out)?,
            Piece::Tested(register, bit) => {
                let top_half = matches!(form.operands[bit], Operand::TestBit { low, .. } if values[bit] >> low.width != 0);
                let operand = form.operands[register];
                if top_half { operand.write(values[register], out)? } else { narrowed(operand).write(values[register], out)? }
            }
            Piece::Derived(Derived::Inverted(index)) => form.operands[index].write(values[index] ^ 1, out)?,
            Piece::Derived(Derived::Opposite(index, width)) => write!(out, "{}", i64::from(width) - values[index])?,
            Piece::Derived(Derived::Next(index)) => write!(out, "{}", values[index] + 1)?,
            Piece::Derived(Derived::Span(last, first)) => write!(out, "{}", values[last] - values[first] + 1)?,
        }
    }
    Ok(())
}

/// `operand`, if it's a register, as a 32-bit one.
fn narrowed(operand: Operand) -> Operand {
    match operand {
        Operand::Register { field, at_31, .. } => Operand::Register { field, wide: false, at_31 },
        other => other,
    }
}
