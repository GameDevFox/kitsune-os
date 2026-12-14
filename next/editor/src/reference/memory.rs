//! The memory category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "ldr",
        forms: &[
            form("LDR_64_ldst_pos", "x, offset", "ldr x0, [x1, #8]", "A multiple of 8, 0 to 32760. The base can be sp."),
            form("LDR_32_ldst_pos", "w, offset", "ldr w0, [x1, #4]", "4 bytes: a multiple of 4, 0 to 16380. The top 32 bits are set to zero."),
        ],
        alias: false,
        short: "Load a register from memory",
        long: "\
Reads memory into a register: `ldr x0, [x1, #8]` reads the 8 bytes at the address in x1 \
plus 8 into x0. A w register reads 4 bytes, and the top 32 bits are set to zero.

The address is always in an x register, since addresses are 64 bits, and its register 31 \
is the stack pointer. The offset is in bytes, and must be a multiple of what's read: 0 to \
32760 in steps of 8 for x, 0 to 16380 in steps of 4 for w.

Memory is little-endian: the lowest byte comes from the lowest address. On the Pi, a load \
from a device's address asks that device: that's how the kernel reads the UART.",
    },
    Entry {
        mnemonic: "str",
        forms: &[
            form("STR_64_ldst_pos", "x, offset", "str x0, [sp, #16]", "A multiple of 8, 0 to 32760. The base can be sp."),
            form("STR_32_ldst_pos", "w, offset", "str w0, [x1, #4]", "The low 4 bytes: a multiple of 4, 0 to 16380."),
        ],
        alias: false,
        short: "Store a register to memory",
        long: "\
Writes a register into memory: `str x0, [x1, #8]` writes the 8 bytes of x0 at the address \
in x1 plus 8. A w register writes only its low 4 bytes.

The address and offset work as for ldr: an x register, with register 31 the stack pointer, \
and a positive offset in steps of what's written.

As the first register, register 31 is the zero register, so `str xzr, [x1, #0]` writes \
zeros. A store to a device's address tells it something: that's how a character is sent to \
the UART, or a GPIO pin is switched.

A program you run from the editor has memory of its own to use, from 0x8000 to 0xbfff, and \
the stack pointer starts just past the end of it.",
    },
    Entry {
        mnemonic: "ldp",
        forms: &[
            form("LDP_64_ldstpair_off", "x, offset", "ldp x0, x1, [sp, #16]", "A multiple of 8, -512 to 504. The base doesn't change."),
            form("LDP_64_ldstpair_pre", "x, before", "ldp x0, x1, [x2, #16]!", "Adds the offset to the base first and keeps it, then loads from there."),
            form("LDP_64_ldstpair_post", "x, after", "ldp x29, x30, [sp], #16", "Loads from the base, then adds the offset to it: how a pair is popped."),
            form("LDP_32_ldstpair_post", "w, after", "ldp w0, w1, [x2], #8", "As for x, with 4 bytes each and an offset a multiple of 4, -256 to 252."),
            form("LDP_32_ldstpair_pre", "w, before", "ldp w0, w1, [x2, #8]!", "As for x, with 4 bytes each and an offset a multiple of 4, -256 to 252."),
            form("LDP_32_ldstpair_off", "w, offset", "ldp w0, w1, [x2, #8]", "4 bytes each: a multiple of 4, -256 to 252."),
        ],
        alias: false,
        short: "Load two registers from memory",
        long: "\
Reads two registers from memory side by side: `ldp x0, x1, [sp, #16]` reads x0 from the \
address in sp plus 16, and x1 from the 8 bytes after it.

The offset is -512 to 504 in steps of 8 for x registers, and -256 to 252 in steps of 4 for \
w. Two more forms change the address register too: `[sp, #16]!` adds to it before reading, \
and `[sp], #16` after, which is how a function takes its saved registers back off the \
stack.",
    },
    Entry {
        mnemonic: "stp",
        forms: &[
            form("STP_64_ldstpair_off", "x, offset", "stp x0, x1, [sp, #16]", "A multiple of 8, -512 to 504. The base doesn't change."),
            form("STP_64_ldstpair_pre", "x, before", "stp x29, x30, [sp, #-16]!", "Adds the offset to the base first and keeps it, then stores there: how a pair is pushed."),
            form("STP_64_ldstpair_post", "x, after", "stp x0, x1, [x2], #16", "Stores at the base, then adds the offset to it."),
            form("STP_32_ldstpair_post", "w, after", "stp w0, w1, [x2], #8", "As for x, with 4 bytes each and an offset a multiple of 4, -256 to 252."),
            form("STP_32_ldstpair_pre", "w, before", "stp w0, w1, [x2, #-8]!", "As for x, with 4 bytes each and an offset a multiple of 4, -256 to 252."),
            form("STP_32_ldstpair_off", "w, offset", "stp w0, w1, [x2, #8]", "4 bytes each: a multiple of 4, -256 to 252."),
        ],
        alias: false,
        short: "Store two registers to memory",
        long: "\
Writes two registers to memory side by side, as ldp reads them. A function usually starts \
with `stp x29, x30, [sp, #-16]!`, which makes 16 bytes of room on the stack and saves the \
frame pointer and the link register there, and ends with `ldp x29, x30, [sp], #16` before \
its ret.

The offsets are as for ldp. Keeping the stack pointer a multiple of 16 is the convention.",
    },
    Entry {
        mnemonic: "ldrb",
        forms: &[
            form("LDRB_32_ldst_pos", "w, offset", "ldrb w0, [x1, #3]", "0 to 4095, any byte. The rest of the register is set to zero."),
        ],
        alias: false,
        short: "Load a byte from memory",
        long: "\
Reads one byte into a w register, and sets the rest of it to zero: `ldrb w0, [x1, #3]` \
reads the byte at the address in x1 plus 3, as an unsigned number, 0 to 255.

The offset is 0 to 4095, in bytes, as a byte needs no lining up. Text is bytes, so this is \
how a string is read a character at a time.",
    },
    Entry {
        mnemonic: "strb",
        forms: &[
            form("STRB_32_ldst_pos", "w, offset", "strb w0, [x1, #3]", "Stores w's lowest byte, at 0 to 4095 bytes on."),
        ],
        alias: false,
        short: "Store a byte to memory",
        long: "\
Writes the lowest byte of a w register into memory, leaving the bytes around it alone: \
`strb w0, [x1, #0]` writes w0's low 8 bits at the address in x1.

The offset is 0 to 4095, in bytes. A string is built in memory a character at a time this \
way.",
    },
    Entry {
        mnemonic: "ldrh",
        forms: &[
            form("LDRH_32_ldst_pos", "w, offset", "ldrh w0, [x1, #2]", "An even offset, 0 to 8190. The rest of the register is set to zero."),
        ],
        alias: false,
        short: "Load 16 bits from memory",
        long: "\
Reads two bytes, a halfword, into a w register, and sets the rest of it to zero: `ldrh w0, \
[x1, #2]`.

The offset is 0 to 8190, in steps of 2. Memory is little-endian, so the byte at the lower \
address is the low one.",
    },
    Entry {
        mnemonic: "strh",
        forms: &[
            form("STRH_32_ldst_pos", "w, offset", "strh w0, [x1, #2]", "Stores w's low 16 bits, at an even offset, 0 to 8190."),
        ],
        alias: false,
        short: "Store 16 bits to memory",
        long: "\
Writes a w register's low two bytes into memory, leaving everything around them alone: \
`strh w0, [x1, #2]`.

The offset is 0 to 8190, in steps of 2.",
    },
    Entry {
        mnemonic: "ldrsb",
        forms: &[
            form("LDRSB_64_ldst_pos", "x, offset", "ldrsb x0, [x1, #1]", "Its sign is extended through all 64 bits. 0 to 4095."),
            form("LDRSB_64_ldst_immpre", "x, before", "ldrsb x0, [x1, #1]!", "Adds -256 to 255 to the base first and keeps it, then loads from there."),
            form("LDRSB_64_ldst_immpost", "x, after", "ldrsb x0, [x1], #1", "Loads from the base, then adds -256 to 255 to it: a step along a string."),
            form("LDRSB_32_ldst_immpost", "w, after", "ldrsb w0, [x1], #1", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
            form("LDRSB_32_ldst_immpre", "w, before", "ldrsb w0, [x1, #1]!", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
            form("LDRSB_32_ldst_pos", "w, offset", "ldrsb w0, [x1, #1]", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Load a signed byte from memory",
        long: "\
Reads one byte as a signed number, -128 to 127, and fills the rest of the register with \
copies of its top bit, so a negative byte stays negative: `ldrsb x0, [x1, #0]` reads 0xff \
as -1, where ldrb would read it as 255. That filling is called sign extension.

The register can be x or w. The offset is 0 to 4095, as for ldrb. Two more forms change \
the address register too: `[x1, #1]!` adds to it before reading, and `[x1], #1` after, \
which is how a loop walks through bytes one at a time. Their offset is -256 to 255.",
    },
    Entry {
        mnemonic: "ldrsh",
        forms: &[
            form("LDRSH_64_ldst_pos", "x, offset", "ldrsh x0, [x1, #2]", "Its sign is extended through all 64 bits. An even offset, 0 to 8190."),
            form("LDRSH_64_ldst_immpre", "x, before", "ldrsh x0, [x1, #2]!", "Adds -256 to 255 to the base first and keeps it, then loads from there."),
            form("LDRSH_64_ldst_immpost", "x, after", "ldrsh x0, [x1], #2", "Loads from the base, then adds -256 to 255 to it."),
            form("LDRSH_32_ldst_immpost", "w, after", "ldrsh w0, [x1], #2", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
            form("LDRSH_32_ldst_immpre", "w, before", "ldrsh w0, [x1, #2]!", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
            form("LDRSH_32_ldst_pos", "w, offset", "ldrsh w0, [x1, #2]", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Load a signed 16 bits from memory",
        long: "\
Reads 2 bytes as a signed number, -32768 to 32767, and extends its sign through the rest \
of the register, as ldrsb does for a byte.

The register can be x or w. The offset is 0 to 8190 in steps of 2, or -256 to 255 in the \
forms that change the address register, `[x1, #2]!` before reading and `[x1], #2` after.",
    },
    Entry {
        mnemonic: "ldrsw",
        forms: &[
            form("LDRSW_64_ldst_pos", "x, offset", "ldrsw x0, [x1, #4]", "A multiple of 4, 0 to 16380."),
            form("LDRSW_64_ldst_immpre", "x, before", "ldrsw x0, [x1, #4]!", "Adds -256 to 255 to the base first and keeps it, then loads from there."),
            form("LDRSW_64_ldst_immpost", "x, after", "ldrsw x0, [x1], #4", "Loads from the base, then adds -256 to 255 to it."),
        ],
        alias: false,
        short: "Load a signed 32 bits into x",
        long: "\
Reads 4 bytes as a signed number and extends its sign through all 64 bits of an x \
register. It's how a 32-bit int from C becomes a 64-bit one without changing its value: \
`ldr w0` would read the same bytes, but always as positive.

The register is always x, as a w register is already 32 bits. The offset is 0 to 16380 in \
steps of 4, or -256 to 255 in the forms that change the address register.",
    },
    Entry {
        mnemonic: "ldpsw",
        forms: &[
            form("LDPSW_64_ldstpair_off", "x, offset", "ldpsw x0, x1, [x2, #8]", "A multiple of 4, -256 to 252. The base doesn't change."),
            form("LDPSW_64_ldstpair_pre", "x, before", "ldpsw x0, x1, [x2, #8]!", "Adds the offset to the base first and keeps it, then loads from there."),
            form("LDPSW_64_ldstpair_post", "x, after", "ldpsw x0, x1, [x2], #8", "Loads from the base, then adds the offset to it."),
        ],
        alias: false,
        short: "Load two signed 32 bits into x",
        long: "\
Reads two 4-byte numbers side by side and extends each one's sign into a whole x \
register, as ldrsw does: ldp for signed 32-bit numbers.

The offset is -256 to 252 in steps of 4, and the same three forms as ldp change the address \
register before, after, or not at all.",
    },
    Entry {
        mnemonic: "ldur",
        forms: &[
            form("LDUR_64_ldst_unscaled", "x, offset", "ldur x0, [x1, #-8]", "Any offset from -256 to 255, not only multiples of 8."),
            form("LDUR_32_ldst_unscaled", "w, offset", "ldur w0, [x1, #3]", "4 bytes, from -256 to 255. The top 32 bits are set to zero."),
        ],
        alias: false,
        short: "Load a register, any byte offset",
        long: "\
Reads memory into a register as ldr does, but its offset can be any number of bytes from \
-256 to 255, not only a positive multiple of what's read: `ldur x0, [x1, #-8]` reads the 8 \
bytes just before the address in x1.

The u is for unscaled: ldr's offset is stored divided by the size, which reaches further, \
and this one is stored as it is, which reaches anywhere close by. Assemblers choose it for \
you when you write ldr with an offset ldr can't hold.

The ldur family has one for each of ldr's sizes: ldurb and ldurh, ldursb, ldursh and \
ldursw, and stur, sturb and sturh for storing.",
    },
    Entry {
        mnemonic: "stur",
        forms: &[
            form("STUR_64_ldst_unscaled", "x, offset", "stur x0, [x1, #-8]", "Any offset from -256 to 255, not only multiples of 8."),
            form("STUR_32_ldst_unscaled", "w, offset", "stur w0, [x1, #3]", "The low 4 bytes, at -256 to 255."),
        ],
        alias: false,
        short: "Store a register, any byte offset",
        long: "\
Writes a register into memory as str does, with an offset of any number of bytes from -256 \
to 255: `stur x0, [x29, #-8]` keeps a value just below the frame pointer, where a function \
often keeps its local variables.

See ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "ldurb",
        forms: &[
            form("LDURB_32_ldst_unscaled", "w, offset", "ldurb w0, [x1, #-1]", "-256 to 255. The rest of the register is set to zero."),
        ],
        alias: false,
        short: "Load a byte, any byte offset",
        long: "\
Reads one byte into a w register as ldrb does, setting the rest to zero, with an offset \
from -256 to 255. See ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "sturb",
        forms: &[
            form("STURB_32_ldst_unscaled", "w, offset", "sturb w0, [x1, #-1]", "Stores w's lowest byte, at -256 to 255."),
        ],
        alias: false,
        short: "Store a byte, any byte offset",
        long: "\
Writes the low byte of a w register as strb does, with an offset from -256 to 255. See \
ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "ldurh",
        forms: &[
            form("LDURH_32_ldst_unscaled", "w, offset", "ldurh w0, [x1, #-2]", "Any offset from -256 to 255, odd ones too."),
        ],
        alias: false,
        short: "Load 16 bits, any byte offset",
        long: "\
Reads 2 bytes into a w register as ldrh does, setting the rest to zero, with an offset from \
-256 to 255, which needn't be even. See ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "sturh",
        forms: &[
            form("STURH_32_ldst_unscaled", "w, offset", "sturh w0, [x1, #-2]", "Stores w's low 16 bits, at -256 to 255."),
        ],
        alias: false,
        short: "Store 16 bits, any byte offset",
        long: "\
Writes the low 2 bytes of a w register as strh does, with an offset from -256 to 255. See \
ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "ldursb",
        forms: &[
            form("LDURSB_64_ldst_unscaled", "x, offset", "ldursb x0, [x1, #-1]", "Its sign is extended through all 64 bits."),
            form("LDURSB_32_ldst_unscaled", "w, offset", "ldursb w0, [x1, #-1]", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Load a signed byte, any offset",
        long: "\
Reads one byte as a signed number and extends its sign, as ldrsb does, with an offset from \
-256 to 255. See ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "ldursh",
        forms: &[
            form("LDURSH_64_ldst_unscaled", "x, offset", "ldursh x0, [x1, #-2]", "Its sign is extended through all 64 bits."),
            form("LDURSH_32_ldst_unscaled", "w, offset", "ldursh w0, [x1, #-2]", "Its sign is extended through 32 bits, and the top 32 are set to zero."),
        ],
        alias: false,
        short: "Load a signed 16 bits, any offset",
        long: "\
Reads 2 bytes as a signed number and extends its sign, as ldrsh does, with an offset from \
-256 to 255. See ldur for why there are two kinds of offset.",
    },
    Entry {
        mnemonic: "ldursw",
        forms: &[
            form("LDURSW_64_ldst_unscaled", "x, offset", "ldursw x0, [x1, #-4]", "Any offset from -256 to 255, not only multiples of 4."),
        ],
        alias: false,
        short: "Load a signed 32 bits, any offset",
        long: "\
Reads 4 bytes as a signed number into all 64 bits of an x register, as ldrsw does, with an \
offset from -256 to 255. See ldur for why there are two kinds of offset.",
    },
    super::exclusive::LDXR,
    super::exclusive::STXR,
    super::exclusive::LDAXR,
    super::exclusive::STLXR,
    super::exclusive::LDXRB,
    super::exclusive::STXRB,
];
