//! The branch category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "b",
        forms: &[
            form("B_only_branch_imm", "distance", "b #0x8", "Up to 128 MB either way, in steps of 4."),
        ],
        alias: false,
        short: "Jump to another instruction",
        long: "\
Carries on from somewhere else, always. `b #-0x8` goes back two instructions; `b #0x0` jumps to \
itself, forever, which is how a program that's finished can stop.

The distance is in bytes from this instruction, in hex as addresses are, and the editor \
shows the address it lands on after it. It's a multiple of 4 since every instruction is \
4 bytes, and up to 128 MB either way. Inserting or deleting rows between a branch and where \
it goes changes the distance it needs.",
    },
    Entry {
        mnemonic: "b.cond",
        forms: &[
            form("B_only_condbranch", "if, distance", "b.ne #-0x8", "The condition is in its name: b.eq, b.lt and so on."),
        ],
        alias: false,
        short: "Jump if the flags say so",
        long: "\
Jumps if a condition on the flags holds, and otherwise carries on to the next instruction. \
The flags come from the last instruction that set them, such as subs or adds.

After comparing a with b, as `subs xzr, a, b`: eq is equal, ne not equal; for signed \
numbers ge, gt, le and lt are greater or equal, greater, less or equal, and less; for \
unsigned ones hs, hi, ls and lo say the same. hs and lo are also called cs and cc, carry set \
and carry clear, which is how the editor shows them. mi and pl \
are negative and positive or zero, vs and vc overflow and no overflow. al is always.

The distance is in bytes, a multiple of 4, up to 1 MB either way.",
    },
    Entry {
        mnemonic: "bl",
        forms: &[
            form("BL_only_branch_imm", "distance", "bl #0x40", "The way back goes in x30. Up to 128 MB either way."),
        ],
        alias: false,
        short: "Call: jump, and remember where from",
        long: "\
Jumps like b, and first puts the address of the instruction after it in x30, the link \
register. The code it jumps to can then come back with ret, and carry on after the bl: \
that's a function call.

A function that calls another loses its own way back, as x30 is overwritten, so it saves \
x30 somewhere first, usually on the stack with str, and loads it back before its ret.",
    },
    Entry {
        mnemonic: "ret",
        forms: &[
            form("RET_64R_branch_reg", "register", "ret", "Plain `ret` is `ret x30`; another register can be named."),
        ],
        alias: false,
        short: "Return to where a call came from",
        long: "\
Jumps to the address in a register: almost always x30, where bl left the way back, which \
returns from a function. Assemblers write plain `ret` for `ret x30`.

It's like jumping to a register's address with br, but tells the processor it's a return, \
which helps it guess where the program goes next.",
    },
    Entry {
        mnemonic: "cbz",
        forms: &[
            form("CBZ_64_compbranch", "x, distance", "cbz x0, #0xc", "Jumps if all 64 bits are zero."),
            form("CBZ_32_compbranch", "w, distance", "cbz w0, #0xc", "Looks at the low 32 bits only."),
        ],
        alias: false,
        short: "Jump if a register is zero",
        long: "\
Jumps if a register is zero, and otherwise carries on. `cbz x0, #12` skips the next two \
instructions when x0 is 0.

It doesn't use or change the flags, so it's one instruction where a compare and a b.eq \
would be two. The distance is in bytes, a multiple of 4, up to 1 MB either way.",
    },
    Entry {
        mnemonic: "cbnz",
        forms: &[
            form("CBNZ_64_compbranch", "x, distance", "cbnz x0, #-0x4", "Jumps if any of the 64 bits is set."),
            form("CBNZ_32_compbranch", "w, distance", "cbnz w0, #-0x4", "Looks at the low 32 bits only."),
        ],
        alias: false,
        short: "Jump if a register isn't zero",
        long: "\
Jumps if a register is anything but zero, and otherwise carries on: cbz's opposite. \
`sub x0, x0, #1` then `cbnz x0, #-0x4` goes back to the sub until x0 reaches zero, which is a \
simple way to wait.

The flags aren't used or changed. The distance is in bytes, a multiple of 4, up to 1 MB \
either way.",
    },
    Entry {
        mnemonic: "tbz",
        forms: &[
            form("TBZ_only_testbranch", "bit, distance", "tbz x0, #3, #0x10", "Bits 32 to 63 need an x register. Up to 32 KB either way."),
        ],
        alias: false,
        short: "Jump if one bit is zero",
        long: "\
Tests one bit of a register, and jumps if it's 0: `tbz x0, #3, #0x10` jumps 16 bytes on \
when bit 3 of x0 is clear, and otherwise carries on.

The bit is 0 to 63, or 0 to 31 in a w register. Like cbz, it leaves the flags alone. Its \
reach is shorter than other branches': up to 32 KB either way, in steps of 4.",
    },
    Entry {
        mnemonic: "tbnz",
        forms: &[
            form("TBNZ_only_testbranch", "bit, distance", "tbnz x0, #0, #-0x8", "Bits 32 to 63 need an x register. Up to 32 KB either way."),
        ],
        alias: false,
        short: "Jump if one bit is set",
        long: "\
Tests one bit like tbz, and jumps if it's 1. A device's status register often has a bit \
for ready or busy, and waiting on it is a load, then a tbz or tbnz back to the load.

The flags aren't used or changed. Its reach is up to 32 KB either way.",
    },
];
