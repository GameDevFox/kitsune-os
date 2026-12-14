//! The arithmetic category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "add",
        forms: &[
            form("ADD_64_addsub_imm", "x, number", "add x0, x1, #4", "0 to 4095, or that times 4096 with `lsl #12`: `add x0, x0, #1, lsl #12` adds 4096. Register 31 is sp."),
            form("ADD_64_addsub_shift", "x, register", "add x0, x1, x2", "The second can be shifted first: `add x0, x1, x2, lsl #3` adds x2 times 8. Register 31 is xzr."),
            form("ADD_32_addsub_shift", "w, register", "add w0, w1, w2", "The low 32 bits, and the result's top 32 are set to zero."),
            form("ADD_32_addsub_imm", "w, number", "add w0, w1, #4", "The low 32 bits, with a number as for x."),
        ],
        alias: false,
        short: "Add a register or a number to a register",
        long: "\
Adds a register, or a number, to a register and puts the result in a register, which can be \
the same one: `add x0, x1, x2` sets x0 to x1 plus x2. Which it takes is its form, on the row \
above its operands.

With a number, register 31 means the stack pointer, sp, so `add sp, sp, #16` gives back 16 \
bytes of stack; with registers, it's the zero register. A number too big for it takes two \
adds, or a movz into a register first. It doesn't change the flags; adds is the one that does.",
    },
    Entry {
        mnemonic: "adds",
        forms: &[
            form("ADDS_64S_addsub_imm", "x, number", "adds x0, x1, #4", "0 to 4095, or that times 4096 with `lsl #12`."),
            form("ADDS_64_addsub_shift", "x, register", "adds x0, x1, x2", "The second can be shifted first, as for add."),
            form("ADDS_32_addsub_shift", "w, register", "adds w0, w1, w2", "Flags from the low 32 bits: N is bit 31."),
            form("ADDS_32S_addsub_imm", "w, number", "adds w0, w1, #4", "Flags from the low 32 bits."),
        ],
        alias: false,
        short: "Add, and set the flags",
        long: "\
Adds like add, a register or a number, and also sets the four flags from the result, for a \
conditional branch to look at afterwards: N if it's negative, Z if it's zero, C if it carried \
out of the top bit, and V if it overflowed as a signed number.

The destination's register 31 is the zero register, xzr, which throws the result away and \
keeps only the flags. That's how `cmn`, compare negative, is made: `adds xzr, x0, #5` asks \
whether x0 is -5.

The source's register 31 is still the stack pointer.",
    },
    Entry {
        mnemonic: "sub",
        forms: &[
            form("SUB_64_addsub_imm", "x, number", "sub x0, x1, #1", "0 to 4095, or that times 4096 with `lsl #12`. Register 31 is sp: `sub sp, sp, #16` makes 16 bytes of room on the stack."),
            form("SUB_64_addsub_shift", "x, register", "sub x0, x1, x2", "The second can be shifted first, as for add. Register 31 is xzr."),
            form("SUB_32_addsub_shift", "w, register", "sub w0, w1, w2", "The low 32 bits, and the result's top 32 are set to zero."),
            form("SUB_32_addsub_imm", "w, number", "sub w0, w1, #1", "The low 32 bits, with a number as for x."),
        ],
        alias: false,
        short: "Subtract a register or a number",
        long: "\
Subtracts a register, or a number, from a register and puts the result in a register: `sub x0, \
x1, x2` sets x0 to x1 minus x2. The order matters: the second is taken from the first. Which \
it takes is its form, on the row above its operands.

A result below zero wraps around: 3 minus 5 is 0xfffffffffffffffe, which is -2 read as a \
signed number. The flags don't change; subs is the one that sets them.",
    },
    Entry {
        mnemonic: "subs",
        forms: &[
            form("SUBS_64S_addsub_imm", "x, number", "subs x0, x1, #10", "0 to 4095, or that times 4096 with `lsl #12`."),
            form("SUBS_64_addsub_shift", "x, register", "subs x0, x1, x2", "The second can be shifted first, as for add."),
            form("SUBS_32_addsub_shift", "w, register", "subs w0, w1, w2", "Compares the low 32 bits."),
            form("SUBS_32S_addsub_imm", "w, number", "subs w0, w1, #10", "Compares the low 32 bits with a number."),
        ],
        alias: false,
        short: "Subtract, and set the flags: compare",
        long: "\
Subtracts like sub, a register or a number, and sets the flags from the result, which is how \
two values are compared: after `subs xzr, x0, #10`, Z is set if x0 was 10, and the conditions \
ge, lt, hi and the others say how x0 and 10 compare.

With the zero register, xzr, as the destination, the result is thrown away and only the flags \
are kept. That's `cmp`: assemblers write `cmp x0, #10` for exactly these bits. A conditional \
branch, b.cond, usually comes straight after.

Subtracting 1 with subs, then branching on ne, counts a loop down to zero.",
    },
    Entry {
        mnemonic: "mul",
        forms: &[
            form("MADD_64A_dp_3src", "x registers", "mul x0, x1, x2", "Keeps the low 64 bits of the product."),
            form("MADD_32A_dp_3src", "w registers", "mul w0, w1, w2", "Keeps the low 32 bits; smull keeps all 64."),
        ],
        alias: true,
        short: "Multiply two registers",
        long: "\
Multiplies two registers and puts the low half of the product in a register: `mul x0, x1, x2` \
sets x0 to x1 times x2. Whatever doesn't fit is lost.

There's no mul instruction underneath: it's madd, multiply and add, adding the zero register, \
`madd x0, x1, x2, xzr`. The editor shows those bits as mul, and the bit panel shows the madd \
they are. The flags don't change.",
    },
    Entry {
        mnemonic: "neg",
        forms: &[
            form("SUB_64_addsub_shift", "x registers", "neg x0, x1", "The register can be shifted first: `neg x0, x1, lsl #2` is minus x1 times 4."),
            form("SUB_32_addsub_shift", "w registers", "neg w0, w1", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Negate a register",
        long: "\
Puts minus a register's value in a register: `neg x0, x1` sets x0 to 0 minus x1. In two's \
complement that turns 5 into -5, and -5 back into 5.

It's sub from the zero register, `sub x0, xzr, x1`, and the bit panel shows that. The flags \
don't change.",
    },
    Entry {
        mnemonic: "udiv",
        forms: &[
            form("UDIV_64_dp_2src", "x registers", "udiv x0, x1, x2", "0 to 18446744073709551615."),
            form("UDIV_32_dp_2src", "w registers", "udiv w0, w1, w2", "The low 32 bits, 0 to 4294967295."),
        ],
        alias: false,
        short: "Divide, unsigned",
        long: "\
Divides one register by another as unsigned numbers, and throws the remainder away: `udiv \
x0, x1, x2` sets x0 to x1 divided by x2, rounded down.

Dividing by zero isn't an error on Arm: the answer is just 0. For the remainder, multiply \
the answer back and subtract it from what was divided.

It takes several times as long as an add. Dividing by a power of two is quicker as a shift \
right, lsr.",
    },
    Entry {
        mnemonic: "sdiv",
        forms: &[
            form("SDIV_64_dp_2src", "x registers", "sdiv x0, x1, x2", "The most negative is -9223372036854775808."),
            form("SDIV_32_dp_2src", "w registers", "sdiv w0, w1, w2", "The low 32 bits, as signed: down to -2147483648."),
        ],
        alias: false,
        short: "Divide, signed",
        long: "\
Divides like udiv, but as signed numbers, rounding towards zero: -7 divided by 2 is -3.

Dividing by zero gives 0. One case overflows: the most negative number divided by -1, \
whose answer doesn't fit, gives the most negative number back.",
    },
    Entry {
        mnemonic: "madd",
        forms: &[
            form("MADD_64A_dp_3src", "x registers", "madd x0, x1, x2, x3", "Keeps the low 64 bits of the product."),
            form("MADD_32A_dp_3src", "w registers", "madd w0, w1, w2, w3", "Keeps the low 32 bits; smaddl keeps all 64."),
        ],
        alias: false,
        short: "Multiply, then add",
        long: "\
Multiplies two registers and adds a third: `madd x0, x1, x2, x3` sets x0 to x3 plus x1 times \
x2, in one instruction.

mul is madd with the zero register to add.",
    },
    Entry {
        mnemonic: "msub",
        forms: &[
            form("MSUB_64A_dp_3src", "x registers", "msub x0, x1, x2, x3", ""),
            form("MSUB_32A_dp_3src", "w registers", "msub w0, w1, w2, w3", "The low 32 bits."),
        ],
        alias: false,
        short: "Multiply, then subtract from",
        long: "\
Multiplies two registers and subtracts the product from a third: `msub x0, x1, x2, x3` \
sets x0 to x3 minus x1 times x2.

There's no instruction for a remainder, and this is how it's made: after `udiv x2, x0, \
x1`, `msub x3, x2, x1, x0` leaves x0 minus x2 times x1 in x3, which is what was left over.",
    },
    Entry {
        mnemonic: "mneg",
        forms: &[
            form("MSUB_64A_dp_3src", "x registers", "mneg x0, x1, x2", ""),
            form("MSUB_32A_dp_3src", "w registers", "mneg w0, w1, w2", "The low 32 bits."),
        ],
        alias: true,
        short: "Multiply, then negate",
        long: "\
Multiplies two registers and negates the product: `mneg x0, x1, x2` sets x0 to minus x1 \
times x2.

It's msub with the zero register to subtract from, and the editor puts it in as that.",
    },
    Entry {
        mnemonic: "smull",
        forms: &[
            form("SMADDL_64WA_dp_3src", "x from two w", "smull x0, w1, w2", ""),
        ],
        alias: true,
        short: "Multiply two signed 32 bits into 64",
        long: "\
Multiplies two w registers as signed numbers, and keeps the whole 64-bit product in an x \
register: `smull x0, w1, w2`. Multiplying two 32-bit numbers needs up to 64 bits, which \
`mul w0, w1, w2` would cut off.

It's smaddl with the zero register to add. umull is the same for unsigned numbers.",
    },
    Entry {
        mnemonic: "umull",
        forms: &[
            form("UMADDL_64WA_dp_3src", "x from two w", "umull x0, w1, w2", ""),
        ],
        alias: true,
        short: "Multiply two unsigned 32 bits into 64",
        long: "\
Multiplies two w registers as unsigned numbers, 0 to 4294967295, and keeps the whole \
64-bit product in an x register: `umull x0, w1, w2`.

It's umaddl with the zero register to add. smull is the same for signed numbers.",
    },
    Entry {
        mnemonic: "smulh",
        forms: &[
            form("SMULH_64_dp_3src", "x registers", "smulh x0, x1, x2", ""),
        ],
        alias: false,
        short: "High 64 bits of a signed multiply",
        long: "\
Multiplies two x registers as signed numbers and keeps the top 64 bits of the 128-bit \
product, which mul throws away: `smulh x0, x1, x2`. Together with mul, which gives the low \
64, it has the whole product.

Compilers use it to divide by a constant without a division, multiplying by a magic number \
and keeping the top half, and to check whether a multiply overflowed.",
    },
    Entry {
        mnemonic: "umulh",
        forms: &[
            form("UMULH_64_dp_3src", "x registers", "umulh x0, x1, x2", ""),
        ],
        alias: false,
        short: "High 64 bits of an unsigned multiply",
        long: "\
Multiplies two x registers as unsigned numbers and keeps the top 64 bits of the 128-bit \
product, as smulh does for signed ones.",
    },
    Entry {
        mnemonic: "negs",
        forms: &[
            form("SUBS_64_addsub_shift", "x registers", "negs x0, x1", "The register can be shifted first, as for neg."),
            form("SUBS_32_addsub_shift", "w registers", "negs w0, w1", "Flags from the low 32 bits."),
        ],
        alias: true,
        short: "Negate, and set the flags",
        long: "\
Sets a register to minus another, as neg does, and sets the flags from the result, as subs \
does: `negs x0, x1`, then b.eq if it was zero, or b.mi if the result is negative.

It's subs from the zero register, and the editor puts it in as that.",
    },
    Entry {
        mnemonic: "smaddl",
        forms: &[
            form("SMADDL_64WA_dp_3src", "x from two w", "smaddl x0, w1, w2, x3", ""),
        ],
        alias: false,
        short: "Signed 32-bit multiply, add to 64",
        long: "\
Multiplies two w registers as signed numbers, and adds the 64-bit product to an x \
register: `smaddl x0, w1, w2, x3` sets x0 to x3 plus w1 times w2, with nothing cut off.

smull is it with nothing to add.",
    },
    Entry {
        mnemonic: "umaddl",
        forms: &[
            form("UMADDL_64WA_dp_3src", "x from two w", "umaddl x0, w1, w2, x3", ""),
        ],
        alias: false,
        short: "Unsigned 32-bit multiply, add to 64",
        long: "\
Multiplies two w registers as unsigned numbers, and adds the 64-bit product to an x \
register, as smaddl does for signed ones. umull is it with nothing to add.",
    },
    Entry {
        mnemonic: "smsubl",
        forms: &[
            form("SMSUBL_64WA_dp_3src", "x from two w", "smsubl x0, w1, w2, x3", ""),
        ],
        alias: false,
        short: "Signed 32-bit multiply, take from 64",
        long: "\
Multiplies two w registers as signed numbers, and subtracts the 64-bit product from an x \
register: `smsubl x0, w1, w2, x3` sets x0 to x3 minus w1 times w2.",
    },
    Entry {
        mnemonic: "umsubl",
        forms: &[
            form("UMSUBL_64WA_dp_3src", "x from two w", "umsubl x0, w1, w2, x3", ""),
        ],
        alias: false,
        short: "Unsigned 32-bit multiply, take from 64",
        long: "\
Multiplies two w registers as unsigned numbers, and subtracts the 64-bit product from an x \
register, as smsubl does for signed ones.",
    },
    Entry {
        mnemonic: "smnegl",
        forms: &[
            form("SMSUBL_64WA_dp_3src", "x from two w", "smnegl x0, w1, w2", ""),
        ],
        alias: true,
        short: "Signed 32-bit multiply, negated",
        long: "\
Multiplies two w registers as signed numbers, and negates the 64-bit product: `smnegl x0, \
w1, w2`. It's smsubl from the zero register.",
    },
    Entry {
        mnemonic: "umnegl",
        forms: &[
            form("UMSUBL_64WA_dp_3src", "x from two w", "umnegl x0, w1, w2", ""),
        ],
        alias: true,
        short: "Unsigned 32-bit multiply, negated",
        long: "\
Multiplies two w registers as unsigned numbers, and negates the 64-bit product. It's \
umsubl from the zero register.",
    },
];
