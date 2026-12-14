//! The compare & select category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "cmp",
        forms: &[
            form("SUBS_64_addsub_shift", "x registers", "cmp x0, x1", "The second can be shifted first: `cmp x0, x1, lsl #2`."),
            form("SUBS_32_addsub_shift", "w registers", "cmp w0, w1", "Compares the low 32 bits: N is bit 31."),
        ],
        alias: true,
        short: "Compare two registers",
        long: "\
Subtracts one register from another to set the flags, and throws the answer away: after \
`cmp x0, x1`, a b.cond such as b.lt jumps if x0 was less than x1.

It's subs with the zero register as its destination, `subs xzr, x0, x1`, and the bit panel \
shows that. The editor shows a comparison with a number, subs's number form with xzr, as \
cmp too: `cmp x0, #10`.",
    },
    Entry {
        mnemonic: "cmn",
        forms: &[
            form("ADDS_64_addsub_shift", "x registers", "cmn x0, x1", "Sets the flags for x0 plus x1."),
            form("ADDS_32_addsub_shift", "w registers", "cmn w0, w1", "The low 32 bits."),
        ],
        alias: true,
        short: "Compare with a negative",
        long: "\
Adds two registers to set the flags, and throws the answer away: `cmn x0, x1` compares x0 \
with minus x1. It's adds with the zero register as its destination.

Its usual use is comparing with a small negative number, which cmp can't take: after `cmn \
x0, #1`, eq means x0 was -1.",
    },
    Entry {
        mnemonic: "tst",
        forms: &[
            form("ANDS_64_log_shift", "x registers", "tst x0, x1", "The second can be shifted first."),
            form("ANDS_32_log_shift", "w registers", "tst w0, w1", "Tests the low 32 bits: N is bit 31."),
        ],
        alias: true,
        short: "Test bits: AND, and set the flags",
        long: "\
ANDs two registers to set the flags, and throws the answer away: after `tst x0, x1`, b.eq \
jumps if they have no set bit in common, and b.ne if they have at least one.

With a mask in the second register it asks whether any of those bits are set. It's ands \
with the zero register as its destination.",
    },
    Entry {
        mnemonic: "cset",
        forms: &[
            form("CSINC_64_condsel", "x, condition", "cset x0, eq", ""),
            form("CSINC_32_condsel", "w, condition", "cset w0, eq", "The top 32 bits are set to zero."),
        ],
        alias: true,
        short: "Set to 1 if a condition holds, else 0",
        long: "\
Sets a register to 1 if a condition on the flags holds, and to 0 if not: after `cmp x0, \
x1`, `cset x2, lt` makes x2 1 if x0 was less than x1. It turns a comparison into a number, \
with no branch.

It's csinc with the zero register twice and the opposite condition, `csinc x2, xzr, xzr, \
ge`: when ge holds that gives zero, and otherwise zero plus one.",
    },
    Entry {
        mnemonic: "csel",
        forms: &[
            form("CSEL_64_condsel", "x registers", "csel x0, x1, x2, lt", "x0 is x1 if lt holds, and x2 if not."),
            form("CSEL_32_condsel", "w registers", "csel w0, w1, w2, lt", "The low 32 bits."),
        ],
        alias: false,
        short: "Choose a register by the flags",
        long: "\
Conditional select: `csel x0, x1, x2, lt` sets x0 to x1 if the last comparison found less \
than, and to x2 otherwise. It chooses without a branch, which is quicker than jumping over \
an instruction when the condition's hard to guess.

`cmp x1, x2` then `csel x0, x1, x2, lt` is the smaller of two numbers. The conditions are \
those of b.cond.",
    },
    Entry {
        mnemonic: "csinc",
        forms: &[
            form("CSINC_64_condsel", "x registers", "csinc x0, x1, x2, ne", "x1 if ne holds, and x2 plus 1 if not."),
            form("CSINC_32_condsel", "w registers", "csinc w0, w1, w2, ne", "The low 32 bits."),
        ],
        alias: false,
        short: "Choose, or the other plus one",
        long: "\
Conditional select increment: `csinc x0, x1, x2, eq` sets x0 to x1 if the condition holds, \
and to x2 plus 1 otherwise.

cset and cinc are both it, with registers fixed.",
    },
    Entry {
        mnemonic: "csinv",
        forms: &[
            form("CSINV_64_condsel", "x registers", "csinv x0, x1, x2, ne", "x1 if ne holds, and x2 with its bits flipped if not."),
            form("CSINV_32_condsel", "w registers", "csinv w0, w1, w2, ne", "The low 32 bits."),
        ],
        alias: false,
        short: "Choose, or the other's bits flipped",
        long: "\
Conditional select invert: `csinv x0, x1, x2, eq` sets x0 to x1 if the condition holds, \
and to x2 with every bit flipped otherwise.

csetm and cinv are both it, with registers fixed.",
    },
    Entry {
        mnemonic: "csneg",
        forms: &[
            form("CSNEG_64_condsel", "x registers", "csneg x0, x1, x2, ne", "x1 if ne holds, and minus x2 if not."),
            form("CSNEG_32_condsel", "w registers", "csneg w0, w1, w2, ne", "The low 32 bits."),
        ],
        alias: false,
        short: "Choose, or the other negated",
        long: "\
Conditional select negate: `csneg x0, x1, x2, eq` sets x0 to x1 if the condition holds, \
and to minus x2 otherwise. cneg is it, with registers fixed.",
    },
    Entry {
        mnemonic: "cinc",
        forms: &[
            form("CSINC_64_condsel", "x registers", "cinc x0, x1, eq", "x1 plus 1 if eq holds, and x1 if not."),
            form("CSINC_32_condsel", "w registers", "cinc w0, w1, eq", "The low 32 bits."),
        ],
        alias: true,
        short: "Add one if a condition holds",
        long: "\
Conditional increment: `cinc x0, x1, eq` sets x0 to x1 plus 1 if the last comparison was \
equal, and to x1 otherwise. It counts without a branch.

It's csinc with the condition the other way round, and the editor puts it in as that.",
    },
    Entry {
        mnemonic: "cinv",
        forms: &[
            form("CSINV_64_condsel", "x registers", "cinv x0, x1, eq", "x1 with its bits flipped if eq holds, and x1 if not."),
            form("CSINV_32_condsel", "w registers", "cinv w0, w1, eq", "The low 32 bits."),
        ],
        alias: true,
        short: "Flip the bits if a condition holds",
        long: "\
Conditional invert: `cinv x0, x1, eq` sets x0 to x1 with every bit flipped if the \
condition holds, and to x1 otherwise. It's csinv underneath.",
    },
    Entry {
        mnemonic: "cneg",
        forms: &[
            form("CSNEG_64_condsel", "x registers", "cneg x0, x1, mi", "After `cmp x1, #0`, x0 is x1 without its sign: its absolute value."),
            form("CSNEG_32_condsel", "w registers", "cneg w0, w1, mi", "The low 32 bits."),
        ],
        alias: true,
        short: "Negate if a condition holds",
        long: "\
Conditional negate: `cneg x0, x1, lt` sets x0 to minus x1 if the condition holds, and to \
x1 otherwise. `cmp x0, #0` then `cneg x0, x0, lt` makes x0 its absolute value. It's csneg \
underneath.",
    },
    Entry {
        mnemonic: "csetm",
        forms: &[
            form("CSINV_64_condsel", "x, condition", "csetm x0, ne", "All 64 bits set if ne holds, and 0 if not."),
            form("CSINV_32_condsel", "w, condition", "csetm w0, ne", "The low 32 bits set, and the top 32 always zero."),
        ],
        alias: true,
        short: "All ones if a condition holds",
        long: "\
Conditional set mask: `csetm x0, eq` sets x0 to all ones, -1, if the condition holds, and \
to 0 otherwise, where cset gives 1. All ones is a mask, to and with something to keep it \
or clear it. It's csinv underneath.",
    },
    Entry {
        mnemonic: "ccmp",
        forms: &[
            form("CCMP_64_condcmp_reg", "x registers", "ccmp x0, x1, #0, ne", "If ne holds, the flags compare x0 with x1; if not, they're #0's NZCV bits."),
            form("CCMP_64_condcmp_imm", "x, number", "ccmp x0, #4, #0, ne", "A number from 0 to 31 in place of the second register."),
            form("CCMP_32_condcmp_imm", "w, number", "ccmp w0, #4, #0, ne", "The low 32 bits, with a number from 0 to 31."),
            form("CCMP_32_condcmp_reg", "w registers", "ccmp w0, w1, #0, ne", "The low 32 bits."),
        ],
        alias: false,
        short: "Compare, if a condition holds",
        long: "\
Conditional compare: if the condition holds, compares two registers as cmp does; otherwise \
sets the flags to the number given, 0 to 15, each bit a flag, N, Z, C and V from the top.

It joins comparisons without branches: `cmp x0, #1`, then `ccmp x1, #2, #0, eq`, then b.eq \
branches if x0 is 1 and x1 is 2, as the 0 leaves Z clear when x0 wasn't 1. The second can \
be a number, 0 to 31, instead of a register.",
    },
    Entry {
        mnemonic: "ccmn",
        forms: &[
            form("CCMN_64_condcmp_reg", "x registers", "ccmn x0, x1, #0, ne", "If ne holds, the flags are for x0 plus x1; if not, they're #0's NZCV bits."),
            form("CCMN_64_condcmp_imm", "x, number", "ccmn x0, #4, #0, ne", "A number from 0 to 31 in place of the second register."),
            form("CCMN_32_condcmp_imm", "w, number", "ccmn w0, #4, #0, ne", "The low 32 bits, with a number from 0 to 31."),
            form("CCMN_32_condcmp_reg", "w registers", "ccmn w0, w1, #0, ne", "The low 32 bits."),
        ],
        alias: false,
        short: "Compare negated, if a condition holds",
        long: "\
Conditional compare negative: as ccmp, but comparing as cmn does, with the second negated, \
which compares with a negative number: `ccmn x0, #1, #0, eq` checks x0 against -1.",
    },
];
