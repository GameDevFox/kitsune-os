//! The logic category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "and",
        forms: &[
            form("AND_64_log_shift", "x, register", "and x0, x1, x2", "The second can be shifted first: `and x0, x1, x2, lsl #4`."),
            form("AND_64_log_imm", "x, number", "and x0, x1, #0xff", "A repeating run of ones: 0xff and 0xf0f0f0f0f0f0f0f0 can be, 0x12 can't. Register 31 is sp."),
            form("AND_32_log_imm", "w, number", "and w0, w1, #0xff", "The low 32 bits, with a repeating run of ones as for x."),
            form("AND_32_log_shift", "w, register", "and w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Bitwise AND",
        long: "\
Sets each bit of the result only where both have it set: `and x0, x1, x2`. ANDing with a \
mask keeps the bits you want and clears the rest: `and x0, x0, #0xff` keeps the lowest \
byte.

The number form takes only certain patterns: a run of set bits, rotated, and repeated \
across the register, such as 0xff or 0x0f0f0f0f. The editor shows one it can't make in \
red. The register form can shift its second register first, as for orr.",
    },
    Entry {
        mnemonic: "orr",
        forms: &[
            form("ORR_64_log_shift", "x, register", "orr x0, x1, x2", "The second can be shifted first: `orr x0, x1, x2, lsl #4`."),
            form("ORR_64_log_imm", "x, number", "orr x0, x1, #0x80", "A repeating run of ones: 0xff and 0xf0f0f0f0f0f0f0f0 can be, 0x12 can't. Register 31 is sp."),
            form("ORR_32_log_imm", "w, number", "orr w0, w1, #0x80", "The low 32 bits, with a repeating run of ones as for x."),
            form("ORR_32_log_shift", "w, register", "orr w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Bitwise OR of two registers",
        long: "\
Sets each bit of the result if that bit is set in either of two registers. \
`orr x0, x1, x2, lsl #0` puts x1 OR x2 in x0.

The second register can be shifted first: lsl moves its bits left, lsr right, asr right \
keeping the sign, and ror rotates them round. The amount is 0 to 63, or 0 to 31 in w \
registers.

Register 31 is the zero register here, and OR with zero changes nothing, so \
`orr x0, xzr, x1, lsl #0` copies x1 into x0. That's how `mov x0, x1` is made: assemblers \
write it for exactly these bits, and the editor shows it that way.

There's a form with a number in place of the second register, which takes the same \
patterns as and's: `orr x0, x0, #0x80` sets bit 7.",
    },
    Entry {
        mnemonic: "eor",
        forms: &[
            form("EOR_64_log_shift", "x, register", "eor x0, x1, x2", "The second can be shifted first: `eor x0, x1, x2, lsl #4`."),
            form("EOR_64_log_imm", "x, number", "eor x0, x1, #0x1", "A repeating run of ones: 0xff and 0xf0f0f0f0f0f0f0f0 can be, 0x12 can't. Register 31 is sp."),
            form("EOR_32_log_imm", "w, number", "eor w0, w1, #0x1", "The low 32 bits, with a repeating run of ones as for x."),
            form("EOR_32_log_shift", "w, register", "eor w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Bitwise exclusive OR",
        long: "\
Sets each bit where exactly one of the two has it set: `eor x0, x1, x2`. EORing with a \
mask flips those bits and leaves the rest, so `eor x0, x0, #1` toggles bit 0, and anything \
EORed with itself is zero.

The number form takes the same patterns as and's.",
    },
    Entry {
        mnemonic: "mvn",
        forms: &[
            form("ORN_64_log_shift", "x registers", "mvn x0, x1", "The register can be shifted first: `mvn x0, x1, lsl #4`."),
            form("ORN_32_log_shift", "w registers", "mvn w0, w1", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Flip every bit of a register",
        long: "\
Puts the opposite of each bit of a register in a register: `mvn x0, x1` sets x0 to NOT x1, \
so 0 becomes all ones.

It's orn, OR with the inverse, from the zero register: `orn x0, xzr, x1`, and the bit \
panel shows that.",
    },
    Entry {
        mnemonic: "ands",
        forms: &[
            form("ANDS_64_log_shift", "x, register", "ands x0, x1, x2", "Sets N and Z from the result, and clears C and V."),
            form("ANDS_64S_log_imm", "x, number", "ands x0, x1, #0xff", "A repeating run of ones: 0xff and 0xf0f0f0f0f0f0f0f0 can be, 0x12 can't."),
            form("ANDS_32S_log_imm", "w, number", "ands w0, w1, #0xff", "Flags from the low 32 bits: N is bit 31."),
            form("ANDS_32_log_shift", "w, register", "ands w0, w1, w2", "Flags from the low 32 bits: N is bit 31."),
        ],
        alias: false,
        short: "And, and set the flags",
        long: "\
Does what and does, and sets the flags from the result: Z if it's zero and N from its top \
bit, while C and V are cleared. `ands x0, x0, #1` then b.ne branches if x0 was odd.

tst is it with the result thrown away.",
    },
    Entry {
        mnemonic: "bic",
        forms: &[
            form("BIC_64_log_shift", "x registers", "bic x0, x1, x2", "Clears in x1 the bits that are set in x2."),
            form("BIC_32_log_shift", "w registers", "bic w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Clear the bits set in another",
        long: "\
Bit clear: `bic x0, x1, x2` sets x0 to x1 with every bit that's set in x2 cleared. It's \
and with the second's bits flipped first, the usual way to turn some bits off and leave \
the rest: in a GPIO register, or in a set of flags.

The second register can be shifted first, as for and.",
    },
    Entry {
        mnemonic: "bics",
        forms: &[
            form("BICS_64_log_shift", "x registers", "bics x0, x1, x2", "Sets N and Z from the result, and clears C and V."),
            form("BICS_32_log_shift", "w registers", "bics w0, w1, w2", "Flags from the low 32 bits: N is bit 31."),
        ],
        alias: false,
        short: "Clear bits, and set the flags",
        long: "\
Does what bic does, and sets the flags from the result as ands does.",
    },
    Entry {
        mnemonic: "orn",
        forms: &[
            form("ORN_64_log_shift", "x registers", "orn x0, x1, x2", "x1 OR the bits of x2 flipped."),
            form("ORN_32_log_shift", "w registers", "orn w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Or with another's bits flipped",
        long: "\
Or not: `orn x0, x1, x2` sets x0 to x1 or'ed with x2's bits flipped. mvn is it with the \
zero register first.",
    },
    Entry {
        mnemonic: "eon",
        forms: &[
            form("EON_64_log_shift", "x registers", "eon x0, x1, x2", "x1 XOR the bits of x2 flipped."),
            form("EON_32_log_shift", "w registers", "eon w0, w1, w2", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Exclusive or, bits flipped",
        long: "\
Exclusive or not: `eon x0, x1, x2` sets x0 to x1 exclusive-or'ed with x2's bits flipped: \
each bit of x0 is set where x1's and x2's are the same.",
    },
];
