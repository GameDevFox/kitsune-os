//! The move category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "movz",
        forms: &[
            form("MOVZ_64_movewide", "x, number", "movz x0, #42", "Shifted by 0, 16, 32 or 48: `movz x0, #1, lsl #32` is 0x100000000."),
            form("MOVZ_32_movewide", "w, number", "movz w0, #42", "Shifted by 0 or 16 only, and the top 32 bits are set to zero."),
        ],
        alias: false,
        short: "Put a 16-bit number in a register",
        long: "\
Puts a number from 0 to 65535 in a register, setting every other bit to zero. \
`movz x0, #42` sets x0 to 42.

The number can be shifted left by 16, 32 or 48 first, in a w register by 16 only, to put \
it in a higher part: `movz x0, #0x3f20, lsl #16` sets x0 to 0x3f200000.

Every instruction is 4 bytes, so a bigger number doesn't fit in one. Build it a piece at a \
time: movz for one 16-bit piece, then movk for each of the others.",
    },
    Entry {
        mnemonic: "movk",
        forms: &[
            form("MOVK_64_movewide", "x, number", "movk x0, #0x1000", "Shifted by 0, 16, 32 or 48, to pick which 16 bits."),
            form("MOVK_32_movewide", "w, number", "movk w0, #0xfe20, lsl #16", "Shifted by 0 or 16 only, and the top 32 bits are set to zero."),
        ],
        alias: false,
        short: "Replace 16 bits of a register",
        long: "\
Puts a 16-bit number into one part of a register, and keeps every other bit as it was. \
That's what the k is for: keep.

It's movz's partner for building numbers too big for one instruction. 0xfe201000, the Pi \
4's serial port, is `movz x0, #0xfe20, lsl #16` then `movk x0, #0x1000`; a 64-bit address \
can take up to four.

The shift picks the part: 0 for bits 0 to 15, 16 for bits 16 to 31, and 32 and 48 for the \
top two, in x registers only.",
    },
    Entry {
        mnemonic: "mov",
        forms: &[
            form("ORR_64_log_shift", "x registers", "mov x0, x1", ""),
            form("ORR_32_log_shift", "w registers", "mov w0, w1", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Copy a register",
        long: "\
Copies one register into another: `mov x0, x1` sets x0 to x1.

There's no mov instruction underneath: it's orr with the zero register, `orr x0, xzr, x1`, \
as OR with zero changes nothing. The editor shows those bits as mov, and the bit panel \
shows the orr they are.

Assemblers write mov for other things too: for a number, meaning movz, and for copying to \
or from the stack pointer, meaning add with 0.",
    },
    Entry {
        mnemonic: "adr",
        forms: &[
            form("ADR_only_pcreladdr", "x, distance", "adr x0, #0x40", "Up to 1 MB either way, in bytes."),
        ],
        alias: false,
        short: "Get the address of something nearby",
        long: "\
Puts an address in a register, worked out from where this instruction is: `adr x0, #0x40` \
sets x0 to this instruction's own address plus 0x40, and the editor shows that address \
after it.

It reaches up to 1 MB either way, in bytes. Being relative, it finds the program's own \
data wherever the program is loaded, which is how code points at a table or a string \
beside it.",
    },
    Entry {
        mnemonic: "adrp",
        forms: &[
            form("ADRP_only_pcreladdr", "x, pages", "adrp x0, #0x2000", "A multiple of 4096, up to 4 GB either way."),
        ],
        alias: false,
        short: "Get the address of a 4 KB page",
        long: "\
Like adr, but in 4 KB pages: it takes this instruction's address with its low 12 bits \
cleared, and adds the offset, a multiple of 4096. `adrp x0, #0x2000` gives the start of \
the page two pages on.

It reaches 4 GB either way. With an add of the low 12 bits after it, it makes any address \
in that range in two instructions, which is how compiled code, the kernel's own included, \
finds its data.",
    },
    Entry {
        mnemonic: "sxtb",
        forms: &[
            form("SBFM_64M_bitfield", "x from w", "sxtb x0, w1", "Extends the sign through all 64 bits."),
            form("SBFM_32M_bitfield", "w registers", "sxtb w0, w1", "Extends it through 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Widen a signed byte",
        long: "\
Takes the lowest byte of a register as a signed number and extends its sign through the \
rest: `sxtb x0, w1` turns a byte of 0xff in w1 into -1 in all of x0. The sx is for sign \
extend, and the b for byte.

It's what ldrsb does as it loads, for a byte that's already in a register. It's sbfm \
underneath, and the editor puts it in as that.",
    },
    Entry {
        mnemonic: "sxth",
        forms: &[
            form("SBFM_64M_bitfield", "x from w", "sxth x0, w1", "Extends the sign through all 64 bits."),
            form("SBFM_32M_bitfield", "w registers", "sxth w0, w1", "Extends it through 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Widen a signed 16 bits",
        long: "\
Takes the lowest 2 bytes of a register as a signed number and extends its sign through the \
rest, as sxtb does for a byte: `sxth x0, w1`.",
    },
    Entry {
        mnemonic: "sxtw",
        forms: &[
            form("SBFM_64M_bitfield", "x from w", "sxtw x0, w1", ""),
        ],
        alias: true,
        short: "Widen a signed 32 bits to 64",
        long: "\
Takes a w register as a signed number and extends its sign through all 64 bits of an x \
register: `sxtw x0, w1`. It's how a 32-bit int becomes a 64-bit one with the same value.

There's no uxtw, as `mov w0, w1` already does that: writing a w register always sets the \
top 32 bits to zero.",
    },
    Entry {
        mnemonic: "uxtb",
        forms: &[
            form("UBFM_32M_bitfield", "w registers", "uxtb w0, w1", "The x register's top 32 bits are set to zero too."),
        ],
        alias: true,
        short: "Keep only the lowest byte",
        long: "\
Keeps the lowest byte of a register and sets the rest to zero: `uxtb w0, w1`, which is the \
same as `and w0, w1, #0xff`. The ux is for unsigned extend.

It only has a w form, since writing a w register sets the top 32 bits of the x register to \
zero anyway.",
    },
    Entry {
        mnemonic: "uxth",
        forms: &[
            form("UBFM_32M_bitfield", "w registers", "uxth w0, w1", "The x register's top 32 bits are set to zero too."),
        ],
        alias: true,
        short: "Keep only the lowest 16 bits",
        long: "\
Keeps the lowest 2 bytes of a register and sets the rest to zero: `uxth w0, w1`, as uxtb \
does for a byte.",
    },
];
