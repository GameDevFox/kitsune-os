# More than one core

The Pi 4 has four Cortex-A72 cores, and the kernel uses one. This is the plan for using the others, written on 2026-11-09 before any of it was built, so treat what it says about the hardware as expectations until a run on the board confirms them. The steps to get started are in `TODO.md`, under "More than one core".

## Why it needs care

On one core with interrupts masked, nothing runs between the kernel's own instructions, so a global can be changed in several steps without anyone seeing it half-done. Another core breaks that. Five things change:

1. **Two cores really run at once.** Another core can touch shared memory between any two instructions, and masking interrupts does nothing to stop it.
2. **The cores see each other's writes out of order.** ARM lets a core's writes become visible to the others in a different order from the one they were made in, so core 1 can see "message ready" before the message. Data passed between cores needs atomics with acquire and release ordering, or barriers, at the point where it's handed over.
3. **Atomics only work on the right memory.** The exclusive load and store instructions behind them need memory the MMU maps as normal, cacheable and shareable, on cores whose caches are kept coherent. Core 0 already maps normal memory inner shareable (`arch/aarch64/mmu.rs`), so another core using the same tables and settings fits. The A72 also needs `SMPEN` set in `CPUECTLR_EL1` before its caches join the others. We expect the firmware's stub to set it, but nothing has checked.
4. **Locks bring their own failures.** Deadlock is one. Another is an interrupt handler wanting a lock its own core holds, which waits on itself forever: interrupts must stay masked while such a lock is held. Printing is where this shows first, as every core will want the console.
5. **Each core needs its own everything.** That means a stack, exception vectors, MMU and cache setup, its own GIC CPU interface, and its own timer. A panic on one core has to stop or tell the others.

## What the kernel assumes today

These places are sound only because one core runs the kernel. Each says so in its `SAFETY` comment:

| Where | What it shares |
| --- | --- |
| `console.rs` | The console's state: receivers, the screen, input waiting to be drawn |
| `net.rs` | The network: the controller, the DHCP client, the console's listener |
| `upload.rs` | An upload in progress |
| `board/raspi4/mod.rs` | The board's devices |
| `spin.rs` | The logo's turn |
| `den.rs` | A learner's program, its memory and its registers |

`grep -rn "one core" kernel/src` finds them. A second core that runs any of this code turns each into a data race, with nothing to warn at compile time.

## How the Pi 4 starts the other cores

- **The firmware parks cores 1 to 3, not our kernel.** Its stub at the bottom of RAM starts only core 0 at the kernel, and leaves the others waiting for an address to jump to. So the `park` loop in `boot.s` is for machines that start every core at once, and on the Pi it shouldn't be reached.
- **Each core waits on its own release address,** from the tree's `cpu-release-addr`, with `enable-method = "spin-table"`. The stock tree in `../kernel/dts/bcm2711-rpi-4-b.dtb` gives `0xd8` for core 0, then `0xe0`, `0xe8` and `0xf0`. To start a core, write its entry address there, clean it from the cache to RAM, and send an event (`sev`). It then jumps there, at the level the firmware gave core 0, which we expect is EL2, so `boot.s`'s descent to EL1 fits. The firmware's own tree has to confirm all of this, which `9` prints. We believe QEMU's `raspi4b` uses the same addresses.
- **The boot stack grows down toward that stub.** It starts at `0x80000`, just below the kernel. Since 2026-12-10 it's fenced: the addresses below `0x10000` are a learner's program's, with nothing mapped from `0xc000`, so a stack that deep faults rather than overwriting the stub. The fault can't be reported, as that needs the stack too, so it would look like a hang. The release addresses are now only reachable through the uncached view, at `0x40000000` up.
- **A JTAG reload is dangerous with other cores running.** `cargo pi` halts only core 0 and then overwrites the kernel. A core still running the old code would run whatever lands under it. So once cores run, `cargo pi` must halt them all and park them, or the kernel must have a way to call them back first. OpenOCD already has them as `bcm2711.cpu1` to `cpu3`, with GDB on ports 3334 to 3336.
- **Interrupts are per core where it matters.** Each core has its own banked GIC registers for its private interrupts, such as its timer tick, and its own CPU interface, which it has to start itself. Shared interrupts go to whichever cores their target byte names. `Gic::enable` already sends one to the core enabling it.

## The plan: share nothing first

This follows the kernel's rule for drivers, in `design.md`: start isolated, and design how systems work together afterward, deliberately.

1. **A core that shares nothing.** Core 1 wakes with its own stack and its own job, uses no global core 0 uses, and takes none of core 0's interrupts. Then every single-core assumption above stays true, as long as only core 0 runs that code. The comments get changed to say "only core 0" so that stays visible.
2. **One narrow channel between them.** A single-producer, single-consumer ring of messages in shared memory, with one index written by each side, published with release ordering and read with acquire. It's the same shape as the Ethernet DMA rings, and like the `network` crate, it can live in a crate of its own and be tested on the host, including with real threads.
3. **A first job that suits a core of its own.** Something that's slow or wants steady timing, and needs little from core 0, such as topping up a looping sound buffer, or working out frames of an animation ahead of time. That's for the user to choose.
4. **Sharing on purpose, later.** Only once the above works, and only where something truly needs sharing, such as printing from any core. That's where locks and the rules for interrupts come in, designed then, not grown now.

## Rules once a second core runs

- Code that only core 0 runs says so in its `SAFETY` comment, and nothing on another core calls it.
- Memory passed between cores goes through the channel, or another design written down here, never through an ordinary global.
- A core masks interrupts while it holds anything an interrupt handler also takes.
- Shared memory is normal, cacheable, inner shareable memory, never the uncached view, which atomics may not work on.
- Every core sets up its MMU and caches the same way before touching shared memory.
