//! The system category's entries: see `mod.rs`.

use super::{form, Entry};

pub const ENTRIES: &[Entry] = &[
    Entry {
        mnemonic: "svc",
        forms: &[
            form("SVC_EX_exception", "number", "svc #0", "0 to 65535, which the kernel can read from ESR_EL1."),
        ],
        alias: false,
        short: "Ask the kernel for something",
        long: "\
A supervisor call: stops the program and hands control to the kernel, at a higher \
exception level, which can do what the program isn't allowed to, then come back after it.

The number, 0 to 65535, is kept for the kernel to read, but each kernel decides what its \
numbers mean, and most pass what they want in registers instead. Linux reads x8 for which \
call, and x0 to x5 for what it's given.

For now, any supervisor call finishes a program you run from the editor.",
    },
    Entry {
        mnemonic: "nop",
        forms: &[
            form("NOP_HI_hints", "on its own", "nop", ""),
        ],
        alias: false,
        short: "Do nothing",
        long: "\
Does nothing, and goes on to the next instruction. It takes 4 bytes like any other.

It's useful for keeping a place for an instruction to come, for lining something up on an \
address, and for a very short wait, though how long one takes depends on the processor.",
    },
    Entry {
        mnemonic: "mrs",
        forms: &[
            form("MRS_RS_systemmove", "x, sys register", "mrs x0, midr_el1", "Its name ends in the lowest level that can read it, as _el1."),
        ],
        alias: false,
        short: "Read a system register",
        long: "\
Copies a system register into an ordinary one. System registers hold the processor's own \
settings and facts: which exception level it's at, how memory's set up, which processor it \
is.

Each has a name, such as MIDR_EL1, which says what processor this is, or CNTPCT_EL0, a \
counter that ticks up at a steady rate. Underneath, the bits hold five numbered parts: \
MIDR_EL1 is s3_0_c0_c0_0, and one without a name is shown that way. For now you choose one \
by its number.

Most can only be read at a high enough exception level. Reading one from too low an \
exception level is an error the kernel gets told about.",
    },
    Entry {
        mnemonic: "msr",
        forms: &[
            form("MSR_SR_systemmove", "sys register, x", "msr vbar_el1, x0", "Some take effect only after an isb."),
        ],
        alias: false,
        short: "Write a system register",
        long: "\
Copies an ordinary register into a system register, changing how the processor behaves: \
where exceptions go, whether the MMU is on, when the timer fires.

The register is shown by its name, as for mrs. Most can only be written at a high \
enough exception level, and a wrong value can stop everything, which is what makes them \
interesting.",
    },
    Entry {
        mnemonic: "wfi",
        forms: &[
            form("WFI_HI_hints", "on its own", "wfi", "An interrupt wakes it even while interrupts are masked."),
        ],
        alias: false,
        short: "Wait for an interrupt",
        long: "\
Pauses the processor until an interrupt, such as a timer's, needs it. A loop that checks \
something over and over keeps the processor busy; waiting this way lets it rest.

A program run from the editor is in user mode, where Kitsune doesn't allow waiting, so \
there it stops the program as not allowed.",
    },
    Entry {
        mnemonic: "wfe",
        forms: &[
            form("WFE_HI_hints", "on its own", "wfe", ""),
        ],
        alias: false,
        short: "Wait for an event",
        long: "\
Pauses the processor until an event: an interrupt, or another core running sev. It's how a \
core waits for another to finish with something. On the Pi, the three cores Kitsune \
doesn't use wait in a loop of wfe, and Kitsune's own boot code ends in one, in case the \
kernel ever returns.

In a program run from the editor it stops the program as not allowed, as wfi does.",
    },
    Entry {
        mnemonic: "dmb",
        forms: &[
            form("DMB_BO_barriers", "which", "dmb ish", "ish is all the cores, sy the whole system; ishld and ishst, loads or stores only."),
        ],
        alias: false,
        short: "Order memory accesses",
        long: "\
A data memory barrier: every load and store before it is seen by everything else, such as \
the Pi's other cores or a device, before any after it. Without one, the processor may let \
them happen in a different order, which only one core on its own can't notice.

Its option says who and what: `dmb ish` for the cores sharing memory, `dmb sy` for the \
whole system, and ld or st in the option to order only loads or only stores.",
    },
    Entry {
        mnemonic: "dsb",
        forms: &[
            form("DSB_BO_barriers", "which", "dsb sy", "As for dmb: sy is the whole system, ish all the cores."),
        ],
        alias: false,
        short: "Wait for memory accesses to finish",
        long: "\
A data synchronization barrier: waits until every load and store before it, and every \
cache and TLB maintenance, has finished, before any later instruction runs at all. It's \
stronger than dmb, which only keeps their order.

It comes after changing page tables or caches, before an isb, and before wfi. Its option \
is as for dmb's.",
    },
    Entry {
        mnemonic: "isb",
        forms: &[
            form("ISB_BI_barriers", "on its own", "isb", "Its only option is sy, which goes without saying."),
        ],
        alias: false,
        short: "Start the following instructions afresh",
        long: "\
An instruction synchronization barrier: throws away the instructions the processor had \
already fetched after it, and fetches them again, so they see everything before it. The \
processor reads ahead, so without one an instruction just after an msr may still run under \
the old setting.

It comes after changing a system register such as the MMU's, and after writing code into \
memory, with ic and dsb, before running it.",
    },
    Entry {
        mnemonic: "sev",
        forms: &[
            form("SEV_HI_hints", "on its own", "sev", ""),
        ],
        alias: false,
        short: "Wake cores waiting for an event",
        long: "\
Sends an event to every core, waking any that are waiting in wfe. A core waiting for a \
lock to be free uses wfe, and the core that frees it uses sev, so neither spins.",
    },
    Entry {
        mnemonic: "sevl",
        forms: &[
            form("SEVL_HI_hints", "on its own", "sevl", ""),
        ],
        alias: false,
        short: "Send an event to this core only",
        long: "\
Sets this core's own event, so its next wfe doesn't wait but goes straight on. It's used \
before a loop that starts with wfe, so the first time round checks without waiting.",
    },
    Entry {
        mnemonic: "yield",
        forms: &[
            form("YIELD_HI_hints", "on its own", "yield", ""),
        ],
        alias: false,
        short: "Hint that this is a spinning loop",
        long: "\
Tells the processor this code is only spinning, waiting for something, so a processor \
running more than one thread on a core could run another. The Pi 4's cores run one thread \
each, so to them it's the same as nop.",
    },
    Entry {
        mnemonic: "brk",
        forms: &[
            form("BRK_EX_exception", "number", "brk #0", "0 to 65535, for the debugger to read."),
        ],
        alias: false,
        short: "Stop for a debugger",
        long: "\
A breakpoint: stops the program with an exception for a debugger to handle, the number, 0 \
to 65535, kept for it to read. A debugger puts one in place of an instruction to stop \
there.

A program run from the editor stops at it, with reason 0x3c, the processor's number for a \
breakpoint.",
    },
    Entry {
        mnemonic: "hvc",
        forms: &[
            form("HVC_EX_exception", "number", "hvc #0", "0 to 65535, for the hypervisor to read."),
        ],
        alias: false,
        short: "Ask the hypervisor for something",
        long: "\
A hypervisor call: as svc asks the kernel at exception level 1, this asks the hypervisor, \
at exception level 2, which runs kernels as guests, as a virtual machine does. Only a \
kernel can use it.

A program run from the editor isn't allowed to use it, and stops there.",
    },
    Entry {
        mnemonic: "smc",
        forms: &[
            form("SMC_EX_exception", "number", "smc #0", "0 to 65535, for the secure monitor to read."),
        ],
        alias: false,
        short: "Ask the secure monitor for something",
        long: "\
A secure monitor call: asks the firmware at exception level 3, the highest, for something \
only it can do, such as turning a core on or off. Only a kernel or a hypervisor can use \
it.

A program run from the editor isn't allowed to use it, and stops there.",
    },
    Entry {
        mnemonic: "eret",
        forms: &[
            form("ERET_64E_branch_reg", "on its own", "eret", "Goes to ELR's address, with SPSR's state."),
        ],
        alias: false,
        short: "Return from an exception",
        long: "\
How a kernel goes back to what an exception interrupted: it jumps to the address in \
ELR_EL1, and restores the exception level and flags kept in SPSR_EL1 as they were. It's \
also how a kernel starts a program in user mode in the first place, with those two set to \
the program's start.

A program run from the editor isn't allowed to use it, and stops there.",
    },
    Entry {
        mnemonic: "dc",
        forms: &[
            form("SYS_CR_systeminstrs", "what, address", "dc civac, x0", "civac cleans and clears a line, cvac only cleans it, ivac only clears it."),
        ],
        alias: true,
        short: "Clean or clear the data cache",
        long: "\
Looks after the data cache for an address: `dc civac, x0` writes the line of cache holding \
x0's address back to memory, if it's changed, and drops it, so a device reading the memory \
sees what was written. `dc zva, x0` writes a whole block of zeros.

It's sys with a name for each operation, and the editor puts it in as that. A program run \
from the editor isn't allowed to use it, and stops there.",
    },
    Entry {
        mnemonic: "ic",
        forms: &[
            form("SYS_CR_systeminstrs", "what", "ic iallu", "iallu clears all of this core's; ivau takes an address."),
        ],
        alias: true,
        short: "Clear the instruction cache",
        long: "\
Drops instructions the instruction cache holds, so the processor reads them afresh from \
memory: `ic iallu` drops them all. Code written into memory as data needs it, after a dc \
and a dsb, and before an isb, to run as written.

It's sys with a name for each operation. A program run from the editor isn't allowed to \
use it, and stops there.",
    },
    Entry {
        mnemonic: "tlbi",
        forms: &[
            form("SYS_CR_systeminstrs", "what", "tlbi vmalle1", "vmalle1 forgets all of EL1's; vae1 takes an address."),
        ],
        alias: true,
        short: "Forget cached address translations",
        long: "\
Drops translations the TLB keeps, the processor's cache of the page tables, so that a \
change to the page tables takes effect: `tlbi vmalle1` drops all of exception level 1's. \
It's followed by dsb and isb.

It's sys with a name for each operation. A program run from the editor isn't allowed to \
use it, and stops there.",
    },
    Entry {
        mnemonic: "sys",
        forms: &[
            form("SYS_CR_systeminstrs", "numbers", "sys #0, c7, c5, #0", "op1, Cn, Cm and op2: this one is `ic iallu`."),
        ],
        alias: false,
        short: "A system instruction, by number",
        long: "\
The instruction dc, ic, tlbi and at are all names for: an operation chosen by four \
numbers, op1, Cn, Cm and op2, with a register to give it. One with no name is shown by its \
numbers, as `sys #0, C7, C5, #0`.

A program run from the editor isn't allowed to use it, and stops there.",
    },
];
