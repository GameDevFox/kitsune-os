//! The memory category's exclusive loads and stores, in a file of their own for its size:
//! `memory.rs` lists them. The pair an atomic change is made of, as "Race conditions" in
//! `docs/vision.md` teaches.

use super::{form, Entry};

pub const LDXR: Entry = Entry {
    mnemonic: "ldxr",
    forms: &[
        form("LDXR_LR64_ldstexclr", "x", "ldxr x1, [x0]", "8 bytes, at an address that's a multiple of 8."),
        form("LDXR_LR32_ldstexclr", "w", "ldxr w1, [x0]", "4 bytes, at a multiple of 4. The top 32 bits are set to zero."),
    ],
    alias: false,
    short: "Load, and watch the address",
    long: "\
Reads memory as ldr does, with no offset, and has the CPU watch that address: the first half \
of changing memory so that nothing else can change it in between. `ldxr x1, [x0]` reads the \
8 bytes at x0 into x1.

Then work out the new value, and store it with stxr, which only writes if nothing else wrote \
to the address since, and says whether it did. If it didn't, go back and load again: a loop \
that always ends with the change made once, whole.

The address must be a multiple of the size read.",
};

pub const STXR: Entry = Entry {
    mnemonic: "stxr",
    forms: &[
        form("STXR_SR64_ldstexclr", "x", "stxr w2, x1, [x0]", "Writes x1's 8 bytes; w2 says whether it did."),
        form("STXR_SR32_ldstexclr", "w", "stxr w2, w1, [x0]", "Writes w1's 4 bytes; w2 says whether it did."),
    ],
    alias: false,
    short: "Store, if nothing else did",
    long: "\
Writes a register to memory, but only if this is still the address ldxr last loaded from and \
nothing has written there since; then the first register is set to 0. Otherwise nothing is \
written, and it's set to 1.

`stxr w2, x1, [x0]` writes x1 at x0 if it can, and w2 says whether it did. Follow it with \
`cbnz w2` back to the ldxr, to try again until it does.

Each ldxr allows one stxr: a second store needs a new load.",
};

pub const LDAXR: Entry = Entry {
    mnemonic: "ldaxr",
    forms: &[
        form("LDAXR_LR64_ldstexclr", "x", "ldaxr x1, [x0]", "8 bytes, at a multiple of 8."),
        form("LDAXR_LR32_ldstexclr", "w", "ldaxr w1, [x0]", "4 bytes, at a multiple of 4."),
    ],
    alias: false,
    short: "Load, watch, and order after",
    long: "\
As ldxr, and also an acquire: no later load or store in the program can be seen by other cores \
before it. Used to take a lock, so what the lock protects isn't read before it's held.

On one core, as in Den, it does what ldxr does.",
};

pub const STLXR: Entry = Entry {
    mnemonic: "stlxr",
    forms: &[
        form("STLXR_SR64_ldstexclr", "x", "stlxr w2, x1, [x0]", "Writes x1's 8 bytes; w2 says whether it did."),
        form("STLXR_SR32_ldstexclr", "w", "stlxr w2, w1, [x0]", "Writes w1's 4 bytes; w2 says whether it did."),
    ],
    alias: false,
    short: "Store if nothing else did, in order",
    long: "\
As stxr, and also a release: every earlier load and store in the program is seen by other \
cores before it. Used to let go of a lock, so everything done while holding it is seen first.

On one core, as in Den, it does what stxr does.",
};

pub const LDXRB: Entry = Entry {
    mnemonic: "ldxrb",
    forms: &[form("LDXRB_LR32_ldstexclr", "w", "ldxrb w1, [x0]", "One byte, at any address.")],
    alias: false,
    short: "Load a byte, and watch it",
    long: "\
As ldxr, for one byte, into a w register with the rest set to zero. A byte is enough for a \
flag or a small lock.",
};

pub const STXRB: Entry = Entry {
    mnemonic: "stxrb",
    forms: &[form("STXRB_SR32_ldstexclr", "w", "stxrb w2, w1, [x0]", "Writes w1's lowest byte; w2 says whether it did.")],
    alias: false,
    short: "Store a byte, if nothing else did",
    long: "\
As stxr, for one byte: w1's lowest. The first register is 0 if it was written, 1 if not.",
};
