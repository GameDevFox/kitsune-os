//! The shifts & bits category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "lsl",
        forms: &[
            form("LSLV_64_dp_2src", "x registers", "lsl x0, x1, x2", "Only the amount's low 6 bits count: 0 to 63."),
            form("LSLV_32_dp_2src", "w registers", "lsl w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: true,
        short: "Shift left",
        long: "\
Moves a register's bits left, filling with zeros, which multiplies by a power of two: `lsl \
x0, x1, x2` shifts x1 left by the number in x2. Bits shifted past the top are lost.

The amount can be a number instead, as in `lsl x0, x1, #4`, which is x1 times 16. Neither \
is an instruction of its own: with a register it's lslv, and with a number ubfm, and the \
bit panel shows which. The editor inserts the register form, as yet.",
    },
    Entry {
        mnemonic: "lsr",
        forms: &[
            form("LSRV_64_dp_2src", "x registers", "lsr x0, x1, x2", "Only the amount's low 6 bits count: 0 to 63."),
            form("LSRV_32_dp_2src", "w registers", "lsr w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: true,
        short: "Shift right",
        long: "\
Moves bits right, filling with zeros: unsigned division by a power of two, rounding down. \
`lsr x0, x1, #8` drops the lowest byte.

With a register for the amount it's lsrv, and with a number ubfm. The editor inserts the \
register form, as yet.",
    },
    Entry {
        mnemonic: "asr",
        forms: &[
            form("ASRV_64_dp_2src", "x registers", "asr x0, x1, x2", "Fills with copies of the sign bit. The amount's low 6 bits count."),
            form("ASRV_32_dp_2src", "w registers", "asr w0, w1, w2", "Bit 31 is the sign. The amount's low 5 bits count."),
        ],
        alias: true,
        short: "Shift right, keeping the sign",
        long: "\
Moves bits right, copying the top bit into the gap, so a negative number stays negative: \
signed division by a power of two, rounding down, so -7 shifted right by 1 is -4.

With a register for the amount it's asrv, and with a number sbfm. The editor inserts the \
register form, as yet.",
    },
    Entry {
        mnemonic: "ror",
        forms: &[
            form("RORV_64_dp_2src", "x registers", "ror x0, x1, x2", "Bits off the bottom come back in at the top."),
            form("RORV_32_dp_2src", "w registers", "ror w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: true,
        short: "Rotate right",
        long: "\
Moves bits right, and those that fall off the bottom come back in at the top, so none are \
lost: `ror x0, x1, #8` moves the lowest byte to the top.

With a register for the amount it's rorv, and with a number extr, with the same register \
twice. The editor inserts the register form, as yet.",
    },
    Entry {
        mnemonic: "ubfx",
        forms: &[
            form("UBFM_64M_bitfield", "x, start, width", "ubfx x0, x1, #4, #8", "Start and width fit in 64 bits."),
            form("UBFM_32M_bitfield", "w, start, width", "ubfx w0, w1, #4, #8", "They fit in 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Take out some bits",
        long: "\
Unsigned bitfield extract: `ubfx x0, x1, #4, #8` takes the 8 bits of x1 starting at bit 4, \
and puts them at the bottom of x0, with zeros above: x1 shifted right 4 and anded with \
0xff, in one instruction. It's how a field is read out of a register, such as one of a \
device's settings.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see ubfm.",
    },
    Entry {
        mnemonic: "sbfx",
        forms: &[
            form("SBFM_64M_bitfield", "x, start, width", "sbfx x0, x1, #4, #8", "The field's top bit is extended through the rest."),
            form("SBFM_32M_bitfield", "w, start, width", "sbfx w0, w1, #4, #8", "Extended through 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Take out some bits, signed",
        long: "\
Signed bitfield extract: as ubfx, but the bits taken are a signed number, and their top \
bit is copied through the rest of the register.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see sbfm.",
    },
    Entry {
        mnemonic: "ubfiz",
        forms: &[
            form("UBFM_64M_bitfield", "x, start, width", "ubfiz x0, x1, #4, #8", "Puts x1's low 8 bits at bit 4, with zeros around them."),
            form("UBFM_32M_bitfield", "w, start, width", "ubfiz w0, w1, #4, #8", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Put low bits at a place",
        long: "\
Unsigned bitfield insert in zeros: `ubfiz x0, x1, #4, #8` takes the low 8 bits of x1 and \
puts them at bit 4 of x0, with zeros everywhere else: x1 anded with 0xff, then shifted \
left 4. It's ubfx the other way round, making a field to write.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see ubfm.",
    },
    Entry {
        mnemonic: "sbfiz",
        forms: &[
            form("SBFM_64M_bitfield", "x, start, width", "sbfiz x0, x1, #4, #8", "As ubfiz, with the field's sign extended above it."),
            form("SBFM_32M_bitfield", "w, start, width", "sbfiz w0, w1, #4, #8", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Put low bits at a place, signed",
        long: "\
Signed bitfield insert in zeros: as ubfiz, but the bits are a signed number, and their top \
bit is copied through everything above them.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see sbfm.",
    },
    Entry {
        mnemonic: "bfi",
        forms: &[
            form("BFM_64M_bitfield", "x, start, width", "bfi x0, x1, #4, #8", "Puts x1's low 8 bits at bit 4 of x0, and keeps x0's other bits."),
            form("BFM_32M_bitfield", "w, start, width", "bfi w0, w1, #4, #8", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Put low bits into a register",
        long: "\
Bitfield insert: `bfi x0, x1, #4, #8` puts the low 8 bits of x1 into x0 at bit 4, and \
leaves the rest of x0 as it was. It's how one field of a register is changed without \
touching the others.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see bfm.",
    },
    Entry {
        mnemonic: "bfxil",
        forms: &[
            form("BFM_64M_bitfield", "x, start, width", "bfxil x0, x1, #4, #8", "Puts x1's 8 bits from bit 4 at the bottom of x0, and keeps the rest."),
            form("BFM_32M_bitfield", "w, start, width", "bfxil w0, w1, #4, #8", "The low 32 bits, and the top 32 are set to zero."),
        ],
        alias: true,
        short: "Copy some bits to the bottom",
        long: "\
Bitfield extract and insert low: `bfxil x0, x1, #4, #8` takes the 8 bits of x1 starting at \
bit 4, and puts them in the low 8 bits of x0, leaving the rest of x0 as it was.

For now, the editor changes its two numbers as the instruction underneath has them, immr \
and imms, rather than as the place and width it shows: see bfm.",
    },
    Entry {
        mnemonic: "extr",
        forms: &[
            form("EXTR_64_extract", "x, from bit", "extr x0, x1, x2, #16", "64 bits from bit 16 of x2, with x1 above: with x1 and x2 the same, a rotate."),
            form("EXTR_32_extract", "w, from bit", "extr w0, w1, w2, #16", "The same in 32 bits, from bit 0 to 31."),
        ],
        alias: false,
        short: "Take bits across two registers",
        long: "\
Extract: puts two registers end to end, the first above the second, and takes a register's \
worth of bits from the middle: `extr x0, x1, x2, #16` takes x2's top 48 bits as x0's \
bottom 48, and x1's low 16 bits above them.

With the same register twice it's a rotate, which is how `ror x0, x1, #16` is written.",
    },
    Entry {
        mnemonic: "clz",
        forms: &[
            form("CLZ_64_dp_1src", "x registers", "clz x0, x1", "64 for zero."),
            form("CLZ_32_dp_1src", "w registers", "clz w0, w1", "Counts in the low 32 bits: 32 for zero."),
        ],
        alias: false,
        short: "Count the zeros at the top",
        long: "\
Count leading zeros: how many bits are clear above the highest one that's set. For 1 it's \
63, for 0x8000000000000000 it's 0, and for 0 it's 64.

63 minus it is the place of the highest set bit, which is how many bits a number needs, \
and the whole number part of its logarithm in base 2.",
    },
    Entry {
        mnemonic: "cls",
        forms: &[
            form("CLS_64_dp_1src", "x registers", "cls x0, x1", "Counts the bits below the top one that match it: 63 for 0 or -1."),
            form("CLS_32_dp_1src", "w registers", "cls w0, w1", "Counts in the low 32 bits: 31 for 0 or -1."),
        ],
        alias: false,
        short: "Count the sign bits at the top",
        long: "\
Count leading sign bits: how many bits just below the top one are the same as it. For 0 \
and for -1 it's 63, and for 1 it's 62. It says how far a signed number could be shifted \
left without changing its sign.",
    },
    Entry {
        mnemonic: "rbit",
        forms: &[
            form("RBIT_64_dp_1src", "x registers", "rbit x0, x1", "Bit 0 swaps with bit 63, bit 1 with 62, and so on."),
            form("RBIT_32_dp_1src", "w registers", "rbit w0, w1", "Bit 0 swaps with bit 31, and so on, in the low 32 bits."),
        ],
        alias: false,
        short: "Reverse the order of the bits",
        long: "\
Reverse bits: bit 0 swaps with bit 63, bit 1 with 62, and so on. Then clz counts zeros \
from the bottom instead, which finds the lowest set bit.",
    },
    Entry {
        mnemonic: "rev",
        forms: &[
            form("REV_64_dp_1src", "x registers", "rev x0, x1", "All 8 bytes, end to end: little endian to big."),
            form("REV_32_dp_1src", "w registers", "rev w0, w1", "The low 4 bytes, end to end."),
        ],
        alias: false,
        short: "Reverse the order of the bytes",
        long: "\
Reverse bytes: the lowest byte swaps with the highest, and so on, so 0x11223344 in a w \
register becomes 0x44332211. It turns a little-endian number into a big-endian one, the \
order networks and many file formats use, and back.",
    },
    Entry {
        mnemonic: "rev16",
        forms: &[
            form("REV16_64_dp_1src", "x registers", "rev16 x0, x1", "Swaps the 2 bytes in each 16 bits, all four of them."),
            form("REV16_32_dp_1src", "w registers", "rev16 w0, w1", "Swaps the 2 bytes in each of the low two 16 bits."),
        ],
        alias: false,
        short: "Swap the bytes in each 16 bits",
        long: "\
Reverses the 2 bytes of each 16-bit half on its own: 0x11223344 becomes 0x22114433. It \
converts a list of 16-bit numbers between little- and big-endian at once.",
    },
    Entry {
        mnemonic: "rev32",
        forms: &[
            form("REV32_64_dp_1src", "x registers", "rev32 x0, x1", "Reverses the 4 bytes in each 32 bits."),
        ],
        alias: false,
        short: "Reverse the bytes in each 32 bits",
        long: "\
Reverses the 4 bytes of each 32-bit half of an x register on its own, as rev does for a w \
register. It converts two 32-bit numbers between little- and big-endian at once.",
    },
    Entry {
        mnemonic: "lslv",
        forms: &[
            form("LSLV_64_dp_2src", "x registers", "lslv x0, x1, x2", "Only the amount's low 6 bits count: 0 to 63."),
            form("LSLV_32_dp_2src", "w registers", "lslv w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: false,
        short: "Shift left by a register",
        long: "\
The instruction underneath lsl with a register for the amount: `lslv x0, x1, x2` is always \
written `lsl x0, x1, x2`, so it's shown by that name.

Only the bottom 6 bits of the amount are used, or 5 for w registers, so shifting by 64 is \
the same as by 0.",
    },
    Entry {
        mnemonic: "lsrv",
        forms: &[
            form("LSRV_64_dp_2src", "x registers", "lsrv x0, x1, x2", "Only the amount's low 6 bits count: 0 to 63."),
            form("LSRV_32_dp_2src", "w registers", "lsrv w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: false,
        short: "Shift right by a register",
        long: "\
The instruction underneath lsr with a register for the amount, always written as lsr. As \
for lslv, only the bottom 6 bits of the amount are used, or 5 for w registers.",
    },
    Entry {
        mnemonic: "asrv",
        forms: &[
            form("ASRV_64_dp_2src", "x registers", "asrv x0, x1, x2", "Fills with copies of the sign bit. The amount's low 6 bits count."),
            form("ASRV_32_dp_2src", "w registers", "asrv w0, w1, w2", "Bit 31 is the sign. The amount's low 5 bits count."),
        ],
        alias: false,
        short: "Shift right signed, by a register",
        long: "\
The instruction underneath asr with a register for the amount, always written as asr. As \
for lslv, only the bottom 6 bits of the amount are used, or 5 for w registers.",
    },
    Entry {
        mnemonic: "rorv",
        forms: &[
            form("RORV_64_dp_2src", "x registers", "rorv x0, x1, x2", "Bits off the bottom come back in at the top."),
            form("RORV_32_dp_2src", "w registers", "rorv w0, w1, w2", "Only the amount's low 5 bits count: 0 to 31."),
        ],
        alias: false,
        short: "Rotate by a register",
        long: "\
The instruction underneath ror with a register for the amount, always written as ror. As \
for lslv, only the bottom 6 bits of the amount are used, or 5 for w registers.",
    },
    Entry {
        mnemonic: "ubfm",
        forms: &[
            form("UBFM_64M_bitfield", "x, immr, imms", "ubfm x0, x1, #4, #11", "This one is `ubfx x0, x1, #4, #8`."),
            form("UBFM_32M_bitfield", "w, immr, imms", "ubfm w0, w1, #4, #11", "This one is `ubfx w0, w1, #4, #8`."),
        ],
        alias: false,
        short: "Unsigned bitfield move",
        long: "\
The instruction underneath lsl and lsr by a number, ubfx, ubfiz, uxtb and uxth, which is \
always shown as one of them. Its two numbers, immr and imms, say which bits: when imms is \
at least immr, bits immr to imms go to the bottom, as ubfx does; otherwise bits 0 to imms \
go up to the place 64 minus immr, or 32 for w registers, as ubfiz does. Everything else is \
zero.

`lsr x0, x1, #4` is immr 4 and imms 63, and `lsl x0, x1, #4` is immr 60 and imms 59.",
    },
    Entry {
        mnemonic: "sbfm",
        forms: &[
            form("SBFM_64M_bitfield", "x, immr, imms", "sbfm x0, x1, #0, #7", "This one is `sxtb x0, w1`."),
            form("SBFM_32M_bitfield", "w, immr, imms", "sbfm w0, w1, #0, #7", "This one is `sxtb w0, w1`."),
        ],
        alias: false,
        short: "Signed bitfield move",
        long: "\
The instruction underneath asr by a number, sbfx, sbfiz, sxtb, sxth and sxtw, which is \
always shown as one of them. Its immr and imms choose bits as ubfm's do, and the top bit \
of those chosen is copied through everything above them.",
    },
    Entry {
        mnemonic: "bfm",
        forms: &[
            form("BFM_64M_bitfield", "x, immr, imms", "bfm x0, x1, #60, #7", "This one is `bfi x0, x1, #4, #8`."),
            form("BFM_32M_bitfield", "w, immr, imms", "bfm w0, w1, #28, #7", "This one is `bfi w0, w1, #4, #8`."),
        ],
        alias: false,
        short: "Bitfield move",
        long: "\
The instruction underneath bfi and bfxil, which is always shown as one of them. Its immr \
and imms choose bits as ubfm's do, but the rest of the register it writes to is left as it \
was.",
    },
];
