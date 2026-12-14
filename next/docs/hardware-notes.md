# Hardware notes: Raspberry Pi 4

What we've measured on the real board, and what we've only read about. Everything marked measured was done on 2026-11-05 with a J-Link V12, jumper wires and the 2022 firmware on the SD card. It's one board and small samples, so treat the numbers as a guide. The scripts are in `tools/jtag/experiments/`.

## This board

Asked through the firmware's mailbox with `tools/jtag/experiments/framebuffer.py`.

| | |
| --- | --- |
| Revision | `0xc03112`, which decodes as a Pi 4B with 4 GB, revision 1.2 |
| CPU's share of RAM | `0x00000000`-`0x3b400000`, 948 MiB |
| GPU's share of RAM | `0x3b400000`-`0x40000000`, 76 MiB |
| Display | 1920x1080 at 32 bits per pixel |

These cover only the first GB. The rest of the 4 GB sits higher, and isn't in the mailbox's answer.

**The framebuffer is ordinary RAM.** The old kernel's `0x3e3cf000` falls inside the GPU's share of it. There's no separate video memory: the display hardware reads that RAM by itself, so a write needs no further step to appear. Stripes painted there over JTAG showed up straight, at the expected rows of a 1920-pixel-wide display, even under a kernel that never asked for a framebuffer. That address isn't guaranteed, so the kernel should ask the firmware.

The HDMI capture card is an MCT J5 (`0711:0a04`), which does 1080p Motion-JPEG at up to 60 fps. Through the server at 30 fps, it uses about 2 MB/s per viewer. It shows everything one pixel right of where it was drawn, leaving a dark line down the left edge. That threw off exact matching until `tools/screen_text.py` allowed for it. Its colors aren't exact either: pure white reads about 210, black about 17, and bright red about 219. So use QEMU for exact pixels. It also compresses to JPEG, so zooming in shows blurred edges and blocky noise that aren't in the kernel's framebuffer: the 4-color logo seems to gain grays and tints.

**Don't draw for long between serial checks, with the MMU off.** The UART's buffer overflows after about 1.4 ms at 115200 baud, by our estimate. A character takes much less than that, but clearing a text row in one go, about 58,000 writes, lost bytes: that's why rows are cleared a scanline at a time.

The mailbox works over JTAG with the core halted, with a physical address and no `0xC0000000` bus alias. Pixels are stored as blue, green, red, alpha.

## Transfer speed

Measured with 256 KiB of random data, written to RAM and read back intact, except at 20 MHz.

| JTAG clock | Write | Read |
| --- | --- | --- |
| 1 MHz | 66 KiB/s | 58 KiB/s |
| 2 MHz | 120 KiB/s | 94 KiB/s |
| 4 MHz | 199 KiB/s | 141 KiB/s |
| 8 MHz (our setting) | 313 KiB/s | 187 KiB/s |
| 12 MHz | 350 KiB/s | 204 KiB/s |
| 20 MHz | Failed, and left JTAG needing a power cycle | |

For comparison, UART at 115200 baud is about 11 KiB/s by calculation, as each byte takes 10 bits.

Measured through the server, with the kernel echoing each byte it polls: 65,536 random bytes came back intact in 6.6 s, about 10 KiB/s. So echoing keeps up with the line. A kernel doing slower work between polls could still lose bytes.

`cargo pi` takes about 0.45 s with no code change and 0.8 s with a recompile, for an 11 KB kernel.

### JTAG, serial and Ethernet compared

Measured 2026-11-08 with `tools/jtag/experiments/transfer_speed.py`, loading the same 126,592-byte kernel image into the upload memory at `0x11000000` each way. Every run was identical to within a few milliseconds.

| Path | Time | Rate | How |
| --- | --- | --- | --- |
| JTAG, writing | 0.40 s | 309 KiB/s | OpenOCD's `load_image` at 8 MHz, with the core halted |
| JTAG, reading back | 0.70 s | 176 KiB/s | `dump_image`, which `cargo pi` does to verify |
| Ethernet, transfer | 0.004 s | 28.7 MiB/s | `cargo upload scratch` straight to the Pi, since 2026-11-09: 1 MiB took 0.035 s |
| Ethernet, through the server | 0.512 s | 242 KiB/s | `cargo upload scratch --serial` through `cargo server --network` |
| Serial | 13.47 s | 9.2 KiB/s | `cargo upload scratch --serial` through `cargo server` |

- **Serial is near its limit:** 115200 baud carries at most 11.25 KiB/s, and packet framing and waiting for each chunk's reply take the rest.
- **Through the server, Ethernet was held back by the upload protocol, not the link.** Each 240-byte chunk is its own HTTP request to the server, then waits for the kernel's reply to come back through the viewer connection, about 0.97 ms a round trip for 528 chunks.
- **A transfer straight to the Pi is 120 times faster,** as `network::transfer` describes: 1440-byte chunks, 128 at a time between asks, with only lost ones resent. Three runs of 1 MiB each took 34 ms by the Pi's own count, with nothing resent and the CRC-32 right. The Pi spends that copying chunks and checking the CRC, one bit at a time, so that's where any more speed would come from, not the link.
- **JTAG halts the kernel to load,** and needs the J-Link, so it's for development. The other two work while the kernel runs.
- **The whole image region, 5,697,112 bytes, arrived in 190 ms,** with `cargo upload images`, and the kernel copied it in and redrew Aki in 10 ms. A copy whose table pointed the original Aki at the x4 version's data drew the x4 version on key `1`, so what arrives really is what's drawn. Over JTAG, `tools/write_images.py` takes about 18 s for the same, plus writing the card.
- **The image area past 6 MB was blank too, to 9.5 MB at least,** as the kernel checked before saving the images with the poses, 9,956,952 bytes, which took 3.3 s to write and read back. After a watchdog reboot, a kernel that didn't recognise the card's table drew from the images left in RAM, whose table looked whole, and every one failed to draw, so something during a reboot seems to disturb that RAM. The card comes first, so it doesn't matter, but don't count on images surviving in RAM.
- **Saving them to the card's image area took 1.06 to 1.7 s,** writing 1 MB a command and reading back, with `cargo upload images --keep`. Images saved that way, with the original Aki's entry pointing at the x4 version, drew the x4 version at startup after a real reboot, and the real ones afterward drew the original again.
- Writing the card afterwards, which `cargo upload` does and these times leave out, takes about 4 s for this file, so it's now nearly all of an upload's time.

## OpenOCD on this chip

- `verify_image` always fails, as it needs a checksum routine this target doesn't have. Use `dump_image` and compare the file.
- `read_memory` with a width of 8 runs at about 0.4 KiB/s. Width 32 reaches about 180 KiB/s.
- `load_image` reports success in its reply. `verify_image` and failures can reply with an empty string, so an empty reply doesn't mean success.
- `target/bcm2711.cfg` sets its own adapter speed, so a speed set before sourcing it is ignored.
- After GDB detaches, the core stays halted unless the config resumes it on `gdb-detach`. Ours does.
- A running OpenOCD reconnects by itself after a normal reboot or power cycle. After the debug path wedged (see "What a bad address can do"), it stayed stuck even once the Pi had been power-cycled, until OpenOCD itself was restarted.
- **It doesn't recover from the J-Link being unplugged,** even once it's back: it logs `LIBUSB_ERROR_NO_DEVICE` forever, and `halt` silently leaves the core running, so memory reads fail with "not halted". Restart OpenOCD. Seen 2026-11-07, after the user rewired.
- Over the TCL port, `mdw` replies with an empty string, as it prints to the log. `read_memory` returns the values.
- 32-bit kernels can be debugged too: it reads their registers and memory correctly, and GDB switches to ARM once given the 32-bit symbol file.

## Restarting the Pi

| | Runs firmware | Resets CPU state | Resets timers | Clears RAM |
| --- | --- | --- | --- | --- |
| `cargo pi` | No | No | No | No |
| Watchdog over JTAG | Yes | Yes | Yes | **No** |
| Power cycle | Yes | Yes | Not measured | Not measured |

### The watchdog reset

With core 0 halted, using `mww`:

```
mww 0xfe100024 0x5a00000a    # PM_WDOG: password + 10 ticks of about 16 us
mww 0xfe10001c 0x5a000020    # PM_RSTC: password + full reset
```

The values come from Linux's watchdog driver, as Broadcom doesn't publicly document this block. The card's kernel prints about 7 seconds later.

For several seconds after that, halting works but memory access over JTAG returns nothing. It then starts working, about 16 seconds after the reset in one run. The cause isn't known, so retry.

### What survives it

Measured by planting values, resetting once, and comparing.

| What | Result |
| --- | --- |
| RAM at `0x200000`, `0x8000000`, `0x10000000`, `0x20000000`, `0x30000000` | Survived, 16/16 words each |
| RAM at `0x1000000` | Overwritten during boot, by something unknown |
| System timer count | Restarted |
| System timer compare 1 and 3 | Read 0 |
| ARM timer load and reload | Read 0 |

The registers that read 0 may have been cleared by either the reset or the firmware. The test can't tell which.

**So never assume memory is zero, even after a reboot.** A forgotten initialization can quietly see the previous boot's data, and such a bug would disappear after a power cycle. The upside is that a kernel could leave a crash log in RAM to read after a reboot, as Linux's `pstore` does.

### What a bad address can do

Wild writes aren't only a kernel problem. A test build wrote pixels to `0xFE3CF000`, in the peripheral range, and that wedged the whole debug path: OpenOCD reported `Invalid ACK (0)`, core 0 wouldn't halt, and so neither `cargo pi` nor the watchdog could reach it. **Only a power cycle recovers from this**, as the watchdog reset needs JTAG, and OpenOCD must then be restarted too. It's the one case that needs hands or a remote power plug. Be careful with any mutation or test that changes an address or a stride, as it can do the same.

## What the firmware leaves us

- **Entry:** a 64-bit kernel is loaded at `0x80000` with `arm_64bit=1`. The entry exception level hasn't been read on hardware; we expect EL2. We reach EL1 either way.
- **UART:** with `enable_uart=1` and `dtoverlay=disable-bt`, the PL011 is on GPIO 14 and 15 at 115200 baud. The baud divisors read 26 and 3, which fit a 48 MHz clock. Our kernel doesn't set them.
- **JTAG:** `enable_jtag_gpio=1` puts GPIO 22 to 27 into Alt4. See the Raspberry Pi `config.txt` docs for the pin table.
- **Device tree:** it passes a pointer in `x0`, `0x2EFF2E00`, the same place the old 32-bit kernel found it in `r2`. Read on 2026-11-07 from a real boot: 53,684 bytes, version 17. `boot.s` saves a non-zero `x0` at `0x14000000`, which `link.ld` names `__device_tree_slot`, and `cargo pi` starts the kernel with `x0` at 0, so a JTAG run finds the tree the last real boot saved. Before any real boot of this kernel, the slot held leftovers, `0x3eb99318deecbb99`, which the kernel rejects by checking the range and the tree's magic number. QEMU starts the kernel with `x0` at `0x100`, which isn't a tree.
  - The tree agrees with what the kernel has by hand: memory `0x0` to `0x3B400000`, where the CPU's share ends, then `0x40000000` to `0xFC000000`, so this Pi has 4 GB and the kernel uses less than 1 GB of it. The GIC-400 is at `0x40041000` on `/soc`, whose `ranges` put it at `0xFF841000` for the CPU, the old project's `GIC_BASE`. `/soc`'s `dma-ranges` give `0xC0000000` as the DMA's view of RAM, as the sound's DMA uses.
  - Key `9` prints the whole tree over serial in `dtc`'s source form: 2,637 lines, about 65 KB, identical to `dtc -I dtb -O dts` on a copy dumped over JTAG, apart from the labels `dtc` rebuilds from `/__symbols__`.
  - The label `gicv2` is in `/__symbols__`, not `/aliases`, which holds others such as `serial0`.
- **Framebuffer:** the old kernel's hardcoded `0x3e3cf000` works on this firmware and display.
- **Power-up noise:** the UART shows a few stray bytes at power-on and power-off, such as `\x00\x00`. Anything parsing the line must tolerate them.

## Real hardware compared with QEMU

| | QEMU `raspi4b` | Real Pi 4 |
| --- | --- | --- |
| Entry level | EL3 | Expected EL2, unconfirmed |
| Registers at fault | Mostly zeros | Random-looking values in `x18`-`x29` |
| Alignment fault with the MMU off | Yes, same code `0x96000021` | Yes |
| Boot time to first output | Immediate | About 7 s |

## How fast memory is, with and without the MMU

Time to fill 1920x1080 at 32 bits, 8.3 MB, best of 3. From `tools/jtag/experiments/fill/run.py`.

| MMU | Memory type | Target | Method | Time | Rate | Fills per second |
| --- | --- | --- | --- | --- | --- | --- |
| Off | Device | Framebuffer | 4 bytes per write | 244.0 ms | 33 MB/s | 4 |
| Off | Device | Framebuffer | 16 bytes per write | 61.4 ms | 135 MB/s | 16 |
| Off | Device | Plain RAM | 4 bytes per write | 244.2 ms | 33 MB/s | 4 |
| Off | Device | Plain RAM | 16 bytes per write | 120.9 ms | 68 MB/s | 8 |
| On | Non-cacheable | Framebuffer | 4 bytes per write | 7.9 ms | 1,048 MB/s | 126 |
| On | Non-cacheable | Framebuffer | 16 bytes per write | 6.2 ms | 1,343 MB/s | 162 |
| On | Write-back | Plain RAM | 16 bytes per write | 6.3 ms | 1,324 MB/s | 160 |
| On | Write-back | Plain RAM | `dc zva` by line | 6.6 ms | 1,259 MB/s | 152 |
| On | Write-back + clean | Framebuffer | 16 bytes per write | 7.0 ms | 1,178 MB/s | 142 |
| On | Write-back + clean | Framebuffer | `dc zva` + clean | 7.1 ms | 1,168 MB/s | 141 |

**The MMU being off is what makes the kernel slow, not memory bandwidth.** With it off, all memory is treated as device memory: each write is sent on its own, with no combining or caching. Turning it on made the same write about 31 times faster, even with the framebuffer non-cacheable.

The write-back fill does reach the screen: the color it painted showed up in the capture. The kernel still runs with the MMU off, so every memory access it makes pays this cost. The odd gap between the two 16-byte device rows, 135 and 68 MB/s, is unexplained.

### Store shapes, and why write-back doesn't help a fill

Measured on 2026-11-05 with `tools/jtag/experiments/stores/run.py`: filling the 8.3 MB framebuffer, 5 runs per case, 3 full runs, median speeds. Every run used the 54 MHz generic timer, which matched the system timer. AArch64 has no `STM`, so "11 regs" and "13 regs" are 32-bit `STP W` and `STR W` stores with those chunk sizes, the nearest thing.

| Stores | Chunk | Device (MMU off) | Device, misaligned | Non-cacheable, fastest | Write-back |
| --- | --- | --- | --- | --- | --- |
| `STR W` | 4 | 33 MB/s | | 1,041 to 1,048 MB/s | 1,067 MB/s |
| `STR X` | 8 | 67 MB/s | | About 1,325 MB/s | 1,325 MB/s |
| `STP X` | 32 | 131 MB/s | 126 at +8 | About 1,325 MB/s | About 1,300 MB/s |
| "11 regs" | 44 | 133 MB/s | 129 at +4 | About 1,325 MB/s | 1,325 MB/s |
| `STP X` | 48 | 196 MB/s | 160 at +8 | About 1,200 MB/s | 1,325 MB/s |
| "13 regs" | 52 | 150 MB/s | 142 at +4 | About 1,325 MB/s | 1,325 MB/s |
| `STP X` | 64 | 251 MB/s | 185 at +8 | About 1,300 MB/s | 1,199 MB/s |
| `STP Q` | 64 | 250 MB/s | Faults at +8 | About 1,300 MB/s | About 1,275 MB/s |
| `DC ZVA` | 64 | Faults | | 1,325 MB/s at best | About 1,300 MB/s |

- **Only device memory cares about store shape.** It gave the same speeds to within 1 MB/s on every run. A 64-byte aligned chunk is fastest, and being 8 bytes off costs about a quarter of that. An `STP X` faults at an offset of 4, as device memory requires alignment to the store's size.
- **With the MMU on, nearly everything hits about 1.3 GB/s.** Chunk size and misalignment stop mattering. Only single 32-bit stores are slower. The small differences between other rows aren't meaningful.
- **Non-cacheable runs flip between about 1,325 and 641 MB/s,** in the same case from one full run to the next, so it isn't caused by the store shape. The cause is unknown. Plain RAM and the framebuffer both reached the same top speed.
- **The cache works, but fills don't get its benefit.** On a 16 KB buffer, non-cacheable against write-back reads were 367 and 4,757 MB/s, and writes of one word per line were 160 and 1,161 MB/s. `SMPEN` is on. But repeatedly filling that same 16 KB in write-back reached only 1,450 MB/s, and 256 KB about 1,530 MB/s.
- **A fill seems to leave nothing dirty.** Cleaning the whole buffer costs 46,662 ticks (0.86 ms) with nothing written and 46,702 after a fill, when writing out dirty lines would take far longer. The likely explanation is the A72's write streaming, where whole-line writes skip allocating in the cache, but we haven't proved that. One outlier may be related: "13 regs" at +4 on 16 KB gave about 1,900 MB/s on both runs that measured it.
- **So the clean to hand a frame to the GPU is cheap.** All of these numbers are at the firmware's default 600 MHz, as the next section explains.

### The CPU clock

**The firmware leaves the CPU at 600 MHz, and it can run at 1,500 MHz.** Reading the rate and asking for the firmware's maximum over the mailbox is all it takes, with no `config.txt` change. Measured on 2026-11-05 with `tools/jtag/experiments/clock/run.py`: one run, going low, high, then low again, where both low phases agreed. Its tags are `0x00030047` for the measured rate, `0x00030004` for the maximum, and `0x00038002` to set a rate.

| Test | 600 MHz | 1,500 MHz | Gain |
| --- | --- | --- | --- |
| Measured core clock | 200 MHz | 500 MHz | The firmware raises it too |
| Spin loop, MMU on | 300 M/s | 750 M/s | 2.5x |
| Fill 8.3 MB, 64-byte chunks, write-back | 1,325 MB/s | 3,128 MB/s | 2.4x |
| Fill 8.3 MB, "13 regs", write-back | 1,325 MB/s | 3,128 MB/s | 2.4x |
| Fill 8.3 MB, `STR W`, write-back | 1,070 MB/s | 2,708 MB/s | 2.5x |
| Fill 8.3 MB, 64-byte chunks, device | 251 MB/s | 339 MB/s | 1.35x |
| Fill 8.3 MB, "13 regs", device | 142 MB/s | 184 MB/s | 1.3x |
| Fill 8.3 MB, `STR W`, device | 33 MB/s | 53 MB/s | 1.6x |
| Fill 16 KB, already read into the cache | 4,755 MB/s | 11,888 MB/s | 2.5x |
| Read 16 KB, write-back | 4,757 MB/s | 11,894 MB/s | 2.5x |
| Read 16 KB, non-cacheable | 367 MB/s | 628 MB/s | 1.7x |
| Write one word per line, non-cacheable | 160 MB/s | 173 MB/s | 1.1x |
| Clean 8.3 MB, write-back | 9,595 MB/s | 23,967 MB/s | 2.5x |

- **A full-screen write-back fill takes about 2.7 ms at 1,500 MHz,** which is about 370 fills per second, against 6.3 ms at 600 MHz.
- **We can't say whether the CPU or the core clock set the old limit,** as they rose together.
- **The earlier 1.3 GB/s wall was the clock, not memory.** SDRAM's rate wasn't reported: the tag we tried returned 0.
- **Reading a buffer first makes filling it 3.3 times faster.** Filling 16 KB gave about 1,450 MB/s when it hadn't been read, and 4,755 MB/s when it had, both at 600 MHz. That fits write streaming: whole-line writes skip the cache only if the lines aren't already in it. It still isn't direct proof.
- **Non-cacheable fills still drop to a slow mode,** which hardly changes with the clock: about 641 MB/s at 600 MHz and 691 MB/s at 1,500 MHz, against 3,127 MB/s at its best. Write-back never showed it. So far that favors write-back plus a clean for the framebuffer.
- **Temperature went from 51 to 54 C, with no throttling flags,** but this was seconds of load. Sustained load and cooling aren't tested, and neither is HDMI at the raised core clock, as nothing checked the screen during the high phases.

**The spin loop may matter more than any of this.** With the MMU off, it ran at 8 M/s at 600 MHz and 14 M/s at 1,500 MHz, against 300 and 750 M/s with the MMU on. The kernel runs with SCTLR's instruction cache bit clear, so each fetch may be going to memory. The architecture allows the instruction cache on with the MMU off, which would be a one-bit test, not yet tried.

### The clocks the firmware reports

`c` prints every clock the firmware knows, as set (`0x00030002`) and as measured (`0x00030047`). On 2026-11-08, after the kernel raised the CPU:

| Clock | Set | Measured |
| --- | --- | --- |
| EMMC | 250 MHz | 250 MHz |
| UART | 48 MHz | 48.001 MHz |
| ARM | 1,500 MHz | 1,500.345 MHz |
| CORE | 200 MHz | 500 MHz |
| V3D | 500 MHz | 500 MHz |
| H264, ISP | 250 MHz | 0 |
| SDRAM | 400 MHz | 0 |
| PIXEL | 0 | 81 MHz |
| PWM | stopped | stopped |
| HEVC | 250 MHz | 500 MHz |
| EMMC2 | 100 MHz | 99.997 MHz |
| M2MC | 0 | 150.002 MHz |
| PIXEL_BVB, VEC, DISP | stopped | stopped |

- **The set rate isn't always the real one.** CORE says 200 MHz while running at 500, raised with the CPU as above. PIXEL and M2MC say 0 while running.
- **A measured 0 means the firmware can't see it,** or it's gated: H264, ISP and SDRAM.
- **The firmware doesn't know about clocks the kernel sets itself.** Its PWM clock reads stopped while sound plays, as `clock_manager.rs` runs that one directly.

### How long drawing Aki takes

Measured on 2026-11-05 with `tools/jtag/experiments/draw/run.py`, on the real Pi, with the MMU off as in the real kernel: median of 5 draws of her body and mouth onto a cleared screen, going low, high, then low again, where both low phases agreed to within 1 ms.

| Version | Stored size | 600 MHz | 1,500 MHz | Gain |
| --- | --- | --- | --- | --- |
| Original, full color | 1,486 KB | 508 ms | 312 ms | 1.6x |
| x1 | 427 KB | 371 ms | 233 ms | 1.6x |
| x2 | 384 KB | 363 ms | 228 ms | 1.6x |
| x3 | 339 KB | 342 ms | 214 ms | 1.6x |
| Clearing the screen | | 244 ms | 155 ms | 1.6x |

**Stored size barely affects the time.** x3 is 21% smaller than x1 but only 8% faster, and the original holds 3.5 times the data of x1 but takes 37% longer. See the next section for how the time divides between decoding and writing.

## Speeding up the kernel

One change at a time, simplest first, each measured on the real Pi with `tools/jtag/experiments/draw/run.py`, which copies the current kernel, so it measures whatever that kernel does. Each row adds to the one above. The user confirmed on 2026-11-05 that the PC-98 images and keys work on the real Pi.

| Step | Clear | Original | x1 | x2 | x3 |
| --- | --- | --- | --- | --- | --- |
| Baseline: 600 MHz, MMU and caches off | 244 ms | 508 ms | 371 ms | 363 ms | 342 ms |
| Kernel raises the clock to 1,500 MHz at boot | 155 ms | 290 ms | 212 ms | 204 ms | 191 ms |
| Instruction cache on, measured by switching it in one boot | 48 ms | 183 ms | 148 ms | 129 ms | 114 ms |
| Instruction cache on in the real kernel, from `boot.s` | 48 ms | 184 ms | 155 ms | 135 ms | 119 ms |
| MMU on, data cache off | 3 ms | 42 ms | 70 ms | 59 ms | 52 ms |
| Data cache on, framebuffer and mailbox uncached | 3 ms | 5 ms | 4 ms | 4 ms | 4 ms |

The last row is confirmed from a real boot, with the images correct on the capture. Its numbers are near the 1 ms resolution of this test, so differences between them mean little. Clearing didn't change, as the framebuffer is uncached. The screen's memory is reached at `0x7E3CF000`, its normal address plus `0x40000000`.

**With the MMU on, the original became the fastest to draw,** and x1 the slowest, the reverse of before. We didn't look into why. x1's dithering leaves few runs, so most of its pixels are raw indexes, each decoded and drawn on its own, but that isn't measured. The experiments `stores` and `clock` were written for a kernel that starts with the MMU off, so their MMU-off results no longer apply if rerun.

The switching rows are from `tools/jtag/experiments/icache/run.py`, in one boot going off, on, then off, where both off phases agreed to within 3 ms. The last row is from `draw/run.py`, whose three phases agreed to within 1 ms. It differs slightly from the row above, for reasons we didn't look into. Two oddities:

- **Clearing with the cache off was bimodal,** with a fastest time of 155 ms but a median of 308 ms in both off phases. The table uses the fastest. It was a steady 155 ms in the earlier draw test, and the cause is unknown.
- **The same draws with the cache off differ between the two experiments,** such as x1 at 212 ms here and 233 ms in the draw test. The cause is unknown, though the two kernels have different code layouts.

Decoding measured by drawing past the screen's right edge, which does all of the decoding and writes nothing, at 1,500 MHz:

| Version | Whole draw, cache off | Decoding, cache off | Whole draw, cache on | Decoding, cache on |
| --- | --- | --- | --- | --- |
| Original | 290 ms | 186 ms | 183 ms | 90 ms |
| x1 | 212 ms | 133 ms | 148 ms | 75 ms |
| x2 | 204 ms | 124 ms | 129 ms | 68 ms |
| x3 | 191 ms | 112 ms | 114 ms | 60 ms |

- **Decoding is the larger part, not pixel writes.** It's about 60% of a draw with the cache off, and about 50% with it on, for x1 through x3. That's a correction to our earlier guess. These times include the mouth for a whole draw but not for decoding, which is a small difference.
- **The cache helps code more than it helps drawing.** A spin loop went from 14 to 187 M/s, 13 times faster, and clearing from 155 to 48 ms, as that loop's own instructions were being fetched from memory. A whole draw gained 1.4 to 1.7 times.
- **The spin loop still has room:** 187 M/s against 750 M/s with the MMU on, for reasons not yet known.
- **1,500 MHz held up.** After two minutes of constant drawing, the temperature rose from 50 to 56 C with no throttling flags, and HDMI stayed up.

### Stale code after `cargo pi`

**With the instruction cache on, `cargo pi` runs the previous kernel's code unless the caches are cleaned first.** JTAG writes go through core 0's data cache but not its instruction cache, which keeps the old code. `tools/jtag/experiments/stale/run.py` loads two kernels that differ by one number in their code, back and forth. With the cleaning at the start of `boot.s`, all 6 loads printed the right number. Without it, all 3 switches to the other kernel printed the previous number, and the kernel crashed when old and new code got mixed.

The cleaning flushes the kernel's memory with `dc civac`, for L2's sake, then uses `ic iallu`. It reads no literals, as a stale copy would look for them in the wrong place. A stale copy of it still works, as any version clears the same memory, but a kernel without it can't protect the next one: loads after a kernel built without the cleaning printed nothing at all until a reboot. We didn't test whether L2 really holds stale code, or whether `ic iallu` alone would do.

**OpenOCD's writes land in the data cache, not RAM.** On 2026-12-08 an `mww` to a word of `.rodata`, with core 0 halted, showed to the CPU at once while RAM kept the old value, as `integrity.rs` reported, and `mww` through the uncached view at `0x40000000` up changed RAM only. `load_image` writes the same way. So a load can't be overwritten by the old kernel's dirty lines, as they're overwritten in the cache first, which `tools/jtag/experiments/dirty/run.py` found: 14 loads, none changed.

`boot.s` also turns the MMU and data cache off first, as zeroing `.bss` erases the page tables, then cleans every data cache by set and way, as dirty lines from the old kernel could overwrite the new one when evicted. Results with the data cache on:

| Removed from `boot.s` | Right |
| --- | --- |
| Nothing | 6 of 6 |
| All of it | 0 of 6, each crashing |
| Cleaning by address only | 6 of 6 |
| Turning the MMU off, and cleaning by set and way | 6 of 6 |

Each half is enough alone in this test, as each ends with its own `ic iallu`. So nothing here shows that turning the MMU off, or cleaning by set and way, is needed: the first probably survives because the TLB keeps translations alive while the tables are zeroed, and dirty lines would only cause trouble at some later eviction, which this test wouldn't see. Both are kept, as the alternative relies on what the TLB and cache happen to hold.

### A cube drawn by the CPU

Key `5` spins a 400x400 cube in `kernel/src/cube.rs`, with fixed-point math, drawing into a cached buffer and copying that to the uncached screen. On the Pi, with the MMU and caches on, at 1.5 GHz, one frame took 1,269 us on average over 546 frames, covering the clear, drawing and copy. That's room for about 790 frames per second, though it runs at 60. It's the baseline for the GPU.

## The GPU

**The V3D 3D core works from bare metal, with no firmware or Linux involved beyond what's already running.** On 2026-11-06 it drew a 400x400 triangle in 194 us, on the first run, and then the cube below. `kernel/src/board/raspi4/gpu/` has the code, and its `CREDITS` the license. Broadcom publishes no manual, so this comes from [a bare-metal example](https://github.com/Random06457/rpi4-gpu-bare-metal-examples) (MIT), Linux's `drivers/gpu/drm/v3d`, and Mesa's `src/broadcom`. OpenGL and Vulkan aren't available, as they're Mesa's work on top of Linux's driver, so everything is control lists and shader code.

- **Power:** set bit 6 of `PM_GRAFX` (`0xFE10010C`, with the password), then let the two bridges at `0xFEC1100C` and `0xFEC11008` run. Don't read GPU registers before that, as it could hang the bus.
- **Identity:** the hub reads `0x42554856` (`VHUB`), and the core `0x04443356` (`V3D` and version 4).
- **Memory:** the GPU uses physical addresses, with its own MMU left off, and can't see into the CPU's cache. So its buffers sit at `0x10000000`, and the CPU only reaches them through the uncached view.
- **Jobs:** binning runs a list by writing its start and end to `0x160` and `0x168` in the core's registers, with the tile memory set first, and rendering uses `0x164` and `0x16C`. The counters at `0x134` and `0x138` move when each finishes.
- **Shaders:** currently compiled shader code from that example, as there's no assembler here.
- **Screen:** it renders straight into the framebuffer, as a raster image at the framebuffer's stride with red and blue swapped. Though it works in whole 64-pixel tiles, it wrote nothing past the 400x400 image.
- **Depth:** the depth buffer only exists in the tile buffer, so it needs no memory or a store. Turning the test off on a copy of the kernel clearly broke the picture, with back faces over front ones, so it's really working.

| Key `5` and `6` cube, 400x400, at 1.5 GHz | Time per frame |
| --- | --- |
| CPU, drawing to a cached buffer, then copying | 1,269 us |
| GPU, with the CPU only transforming 36 vertices | 229 us |

These are each frame's whole cost, over 546 and 594 frames. There's no vsync, so tearing is possible. A longer run of the GPU cube, 14,418 frames over 4 minutes at 60 per second, gave the same 229 us with no timeouts.

## Stepping clears the exclusive monitor

Measured on 2026-12-13: `ldxr x1, [x0]` then `stxr w2, x1, [x0]` stores, with w2 = 0, at full speed in Den, but stepped one instruction at a time the `stxr` always fails, with w2 = 1. Each step is an exception and a return from it, and on the A72 one of them clears the exclusive monitor. So an atomic retry loop never ends under single step, as is known from GDB, which steps over such a sequence whole. Den carries out exclusive loads and stores itself when stepping, with its own monitor: `den/src/exclusive.rs`.

## Interrupts

Since 2026-11-07 the kernel takes interrupts, through the GIC-400 (`kernel/src/gic.rs`), with the core's virtual timer ticking 100 times a second as the only source so far (`kernel/src/interrupts.rs`). At boot it counts the ticks over one second.

- **Both came from the device tree:** the GIC's distributor at `0xFF841000` and CPU interface at `0xFF842000`, through the label `gicv2` and `/soc`'s `ranges`, and the virtual timer's interrupt, 27, the third entry in `/timer`'s `interrupts` (PPI 11, plus 16). The board's constants are only the fallback, which QEMU uses, as it passes no tree.
- **It counted exactly 100 ticks in 1 s,** after `cargo pi`, in five reloads in a row over a kernel already ticking, and after a real boot from the card through the EL2 path. QEMU counted 99, with its timer at 62.5 MHz; the Pi's runs at 54 MHz, though `/timer` says `arm,cpu-registers-not-fw-configured`.
- **The firmware already puts every interrupt in group 1,** so the kernel, running non-secure, only enables that group, and sets nothing else: priority mask, then each interrupt's priority and enable bit.
- **The virtual timer, not the physical one,** as EL1 can always use it, while the physical one needs EL2's permission, which `boot.s` doesn't give.
- **A reload is the dangerous moment.** A running kernel's `cpsr` read `0x80000345`, with IRQs on, and a tick taken between `cargo pi`'s resume and `_start` masking them would jump through the old vectors into new code. So `cargo pi` writes `cpsr` with all four mask bits set first, which reads back as written, and `boot.s` masks them and stops the virtual timer as its first instructions.
- **Sound, serial uploads and the reboot command all still worked with the tick running,** and so did every QEMU image check.
- **Drivers register their own handlers,** by interrupt number, in `interrupts::register`, so the dispatcher knows nothing about them.

### Timers

Since 2026-11-07, `kernel/src/time.rs` gives uptime from the ARM generic counter, and alarms from the system timer's compare channels (`board/raspi4/system_timer.rs`), whose address and interrupts come from the device tree's `system_timer` label: shared interrupts 64 to 67, numbered 96 to 99 by the GIC.

- **A shared interrupt must be sent to a core.** The alarm's match bit set, and the GIC showed interrupt 97 enabled and pending, but its target byte (`GICD_ITARGETSR`) was `0x00`, so it went nowhere. Private interrupts, like the timer tick, have read-only targets. `Gic::enable` now targets a shared interrupt at the core enabling it, read from the first target byte, which gives a core its own bit. The old project's `route_irq_to_cpus` did the same.
- **The alarm then arrived 0 us after it was due,** at the system timer's 1 us resolution, after `cargo pi` and after a real boot.
- **The ARM counter starts when the ARM cores do, not at reset.** It ran 6,965,125 us behind the system timer in one run and 6,965,126 us in another, so the two agree in rate. After a real boot they read about 1.05 s and 8.0 s. That gap is the firmware's time before starting the kernel.
- **The GPU uses system timer channels 0 and 2,** as far as we know from other code; the datasheet doesn't say. The kernel uses channel 1.
- **QEMU never delivers the alarm:** its match bit sets, but no interrupt arrives, even with the target set. The tick works there.
- **A JTAG reload keeps the old kernel's GIC and devices running.** After the heartbeat existed, a reloaded kernel hung just after raising the clock: the old heartbeat's alarm on channel 3 was still enabled in the GIC, so it arrived the moment interrupts were let in, before anything had registered for it. With nothing to clear the timer's match, it arrived again forever. `Gic::start` now disables and clears every line, and an interrupt with no handler is disabled rather than ended and left to repeat. Three reloads in a row over a running heartbeat then booted cleanly.

### Small devices

Proofs of concept from 2026-11-07, each using only the device tree and its own registers. They're optional, so without a tree, as in QEMU, they're skipped rather than given fallback addresses.

- **Cycle counter** (`arch/aarch64/cycles.rs`): 14,998,654 cycles in 10 ms against the ARM counter, so 1,499 MHz, where the firmware set 1,500. QEMU's reads 999 MHz.
- **Temperature** (`board/raspi4/thermal.rs`, `temperature.rs`): the sensor at offset `0x200` of the AVS monitor (`avs_monitor`, `0xFD5D2000` for the CPU), with the conversion from `/thermal-zones/cpu-thermal`'s `coefficients`, a slope of -487 and an offset of 410,040 thousandths of a degree. It read 56.478 C against the firmware's 56.442 C, and 55.017 C against 54.981 C after a reboot. QEMU has no sensor, and reading where it would be is a data abort.
- **Random numbers** (`board/raspi4/rng.rs`, `random.rs`): the RNG200 at `0xFE104000`, set up as Linux's `bcm2711_rng200` does. 1,024 words took about 62 ms, about 530 kbit/s, with 49.3% to 50.2% of bits set across runs and no repeated words.
- **Activity LED** (`board/raspi4/gpio.rs`, `heartbeat.rs`): GPIO 42, active high, from `/leds/led-act`. It blinks once a second from system timer channel 3's alarm, which it owns, so it doesn't depend on the tick. Read over JTAG with the core halted, its level alternated, and the alarm moved on by 500,000 us each time. Making it an output changes only its own bits in `GPFSEL4`, which also holds the sound's pins 40 and 41.
- **Watchdog** (`board/raspi4/watchdog.rs`, `watchdog.rs`): in the power manager (`watchdog`, `0xFE100000`), with the registers in "The watchdog reset" above. Its countdown is 20 bits at 65,536 ticks a second, so at most about 16 s, and it keeps counting while JTAG has the core halted, so nothing leaves it armed. The check arms 100 ms and feeds every 20 ms for 300 ms: it never fell below 80 ms, and cancelled. A copy that stopped feeding reset the board within the check, and the card's kernel booted 7 s later. Reboots are essential, for `cargo upload reboot`, so they keep a fallback address, but the check needs the tree: **QEMU resets the moment it's armed**, ignoring the countdown, so it rebooted forever. **The firmware clears `PM_RSTS`**: it read 0 after both a reboot and a starved countdown, so its "had a watchdog reset" bit (`0x40` in Linux) can't tell the kernel why it restarted.
- **Reading memory over JTAG needs the core halted.** Unhalted reads fail, and a script that parses their output can mistake the failure for a value.

## An unexplained crash after a watchdog reboot

On 2026-11-05 the card's kernel crashed twice during experiment runs, each time just after a watchdog reset: a data abort on a store to `0x49a` at `0x81738`, in `fill_rect` drawing the square, inlined into `animation::run`. Both crashes showed the same registers, apart from `x0` and `x1`, including the same row and column, so the same frame. The register holding the pitch, `x22`, was 1 rather than 7680, which made the address garbage.

A third crash came a little later, 25 s after a reboot, just after one JTAG halt, read and resume: an unrecognized exception at `0x200`, `ESR` `0x2000000`. OpenOCD's own log reported `pc: 0x200` at that halt. Its scrollback showed 3 of 190 halts at that address, and all the rest in the kernel.

**Still unexplained.** JTAG halting is the main suspect, because every crash came just after a halt and resume, and the first two match the steady 13.1 s at which `tools/jtag/experiments/reset.py` resumes. But it's rare: `tools/jtag/experiments/crash/run.py` then found 0 crashes in 12 rounds, 4 each with no JTAG after the reboot, with the reset script's pattern, and with a late halt. So those rounds don't separate the cases, and they can't clear the kernel. `0x200` is also the exact offset of the synchronous exception vector, which may or may not mean anything. None of the crashes touched the experiment kernels that ran after them.

A fourth came soon after, in the card's kernel, just after `draw/run.py`'s closing watchdog reset: an unrecognized exception at `0x83e90`, which is past that build's code. So it's less rare than those 12 rounds suggested. The card's kernel is older than the instruction cache change, and leaves the cache off. Crashes in test kernels with the cache cleaning removed don't count, as those are expected.

Two more came later in the card's kernel with the instruction cache on, so that isn't the difference: at `0x83a9c` accessing `0xd2867fe0d51ce07f`, with a second exception landing while the first printed, and at `0x825e4` accessing `0x91`. Both came just after the reboot that follows the `stale` test's round with the cleaning removed, but a later run of that round was followed by a clean reboot, so that may be a coincidence.

Later on 2026-11-06, a build with the MMU and caches on crashed the same way, on a store from the same square-drawing loop to `0x2F3097E63AA`, again just after `reset.py`'s closing resume. **The row in `x21` and `x11` was 758, and `x8` was `0x31E`, in this build and the first two crashes, so the same frame in very different kernels.** Nothing in a kernel ties it to that frame, but `reset.py` resuming about 13.1 s after a reset does. The pitch's register was wrong each time, so JTAG's halt and resume corrupting registers is now the leading explanation. It's still not proven.

## How Linux's console scrolls so smoothly

From reading the Raspberry Pi Linux tree, not from measuring it. The main reason is the MMU and caches, but it also avoids work:

- **It only draws characters that changed.** `fbcon_redraw` (`drivers/video/fbdev/core/fbcon.c`) keeps the screen as text, compares each cell with the one scrolling into its place, and draws only the ones that differ. Most of a console row is blank, so a scroll touches far less than the whole screen.
- **It can draw in cached memory.** `drm_fbdev_dma.c` can use a cached shadow buffer and copy over only the damaged area, later, from a worker (`drm_fb_helper_damage_work`). Several scrolls can be merged into one copy. Whether vc4 on a given setup takes this path depends on the framebuffer having a `dirty` function.
- **It scrolls whole rows,** so it isn't really smooth pixel-by-pixel motion.

## Flipping buffers and syncing with the display

### What we measured

On 2026-11-05, with `tools/jtag/experiments/vsync/run.py`, resetting before each test. The screen was sampled through the capture card at about 18 frames per second.

| Test | Result |
| --- | --- |
| HVS line counter, channel 1 | **Works.** Status `0xFE400058`, low 12 bits count 0-1080, wrapping every 16,664-16,668 us. Read-only |
| `SET_VSYNC`, `0x0004800e` | **Doesn't work here.** No reply within 1 s, and a late reply can confuse the next mailbox call |
| SMI interrupt | **Not seen** in 0.5 s. `SMICS` stayed `0x54000000` |
| One flip with virtual offset | Accepted every time, in about 180 us, and the offset reads back correctly |
| Time for a flip to appear | **About 1.3 s** after the call, in each of 6 flips |
| Flips every 250 ms, synced or not | The color changed only about every 1.25 s. No lost signal in 20 s |
| Flips every 20 ms, 60 in a row | 32 of 60 calls reported failure, for an unknown reason |
| Flips every 27 ms, unsynced | **HDMI signal lost** after about 6 s |
| Flips every frame, synced to the line counter | **HDMI signal lost** after about 8 s |

**So don't use virtual offset for animation.** It's far too slow to appear, and sustained flipping kills the HDMI signal until a reset. Syncing doesn't prevent that. `cargo pi` can't restore the signal, but the watchdog reset does (`tools/jtag/experiments/reset.py`).

The card appears to show lost signal as pure black (about 0 in every channel, and a 41,109-byte JPEG both times we checked its size), whereas real black reads about `0x11`.

We never captured a torn frame. With flips this slow to take effect that means little, and the 18 fps sampling could miss one anyway. The 1.25 s pattern is measured, but its cause is a guess: it looks as though the firmware only picks up the offset occasionally.

### From reading the Linux source

From the Raspberry Pi Linux tree, branch `rpi-6.12.y`.

| Way to sync | What Linux shows | Where |
| --- | --- | --- |
| Mailbox tag `SET_VSYNC`, `0x0004800e` | `FBIO_WAITFORVSYNC` sends this with a dummy word and waits for the reply, so the call presumably blocks until vsync. It isn't in the firmware's published tag list. | `drivers/video/fbdev/bcm2708_fb.c`, `include/soc/bcm2835/raspberrypi-firmware.h` |
| SMI interrupt, GIC SPI 112 | The firmware delivers vblank through the otherwise unrelated SMI block at bus address `0x7e600000`, normally `0xfe600000` for the CPU. Pending in `SMICS` bits 9-11, cleared by writing 0. Newer firmware marks `SMIDSW0` with `0xabcd0000` and sets bit 0 for display 0. Whether it fires without the firmware KMS driver's setup is unknown. | `drivers/gpu/drm/vc4/vc4_firmware_kms.c`, `arch/arm/boot/dts/broadcom/bcm2711-rpi-ds.dtsi` |
| HVS status | `SCALER_DISPSTATX` has a line counter (bits 0-11), so the scan position may be readable directly. | `drivers/gpu/drm/vc4/vc4_regs.h` |

Flipping:

- **Virtual offset,** tag `0x00048009`, is how the legacy framebuffer driver pans. It sends the whole configuration again each time, including `ALLOCATE`, rather than just the offset. Nothing there says when the offset takes effect.
- **Changing the buffer pointer takes effect mid-frame in native vc4.** `vc4_plane_async_set_fb` says it applies "immediately (well, once the FIFO needs refilling)". That's for programming the HVS directly, a different path from the firmware's virtual offset.

The vc4 drivers program the HVS directly, which the firmware otherwise owns on our setup. Treat its registers as read-only apart from switching display lists, as below, which the user agreed to on 2026-12-08.

### The firmware's display list

Read over JTAG on 2026-12-08, after Linux's full KMS driver turned out to double-buffer by writing the HVS itself: it builds a display list, points `SCALER_DISPLISTX` at it, and the HVS switches lists at the start of the next frame, which `SCALER_DISPLACTX` then shows (`vc4_hvs.c`, `vc4_crtc_handle_page_flip` in `vc4_crtc.c`). Vertical blank comes from the pixel valve's `PV_INT_VFP_START` interrupt.

- Only channel 1 runs: `SCALER_DISPCTRL1` (`0xFE400050`) reads `0x87800438`, enabled at 1920x1080. `SCALER_DISPLIST1` (`0xFE400024`) and `SCALER_DISPLACT1` (`0xFE400034`) both hold `0x994`.
- **On the Pi 4 the lists start at `0x4000` from the HVS (`SCALER5_DLIST_START`), not `0x2000`,** so the list is at `0xFE406650`. At `0x2000` there's a table of coefficients.
- It's one plane of 8 words, then `0x80000000` to end the list: `4800d807` (control: valid, 8 words), `00000000` (x and y), `4000fff0` (opaque), `04380780` (1080 by 1920), `01390000`, **`fe3cf000` (the framebuffer, which the kernel sees at `0x7e3cf000`)**, `fe61bc00`, `00001e00` (the pitch, 7,680 bytes). Words 4 and 6 are context the HVS writes as it scans; Linux starts them at `0xc0c0c0c0` (`vc4_plane.c`), and the firmware at `0abcdef0` and `0abcdef1`.
- **The firmware keeps five list slots, `0x330` words apart, from word 4:** `0x4`, `0x334`, `0x664`, `0x994` and `0xcc4`, each ending in `0x80000000`, and writes a changed list into the next slot. The rest of the 4,096 words held leftover data. Words `0xff4` to `0xfff`, past the last slot, are never used by it.
- **A new framebuffer from the mailbox shows up in the list about 290 ms after the call returns,** so anything that reads the list must wait until its pointer word holds the new buffer.

### Flipping display lists ourselves

**It works: tear-free, every frame, with HDMI staying up.** Tested on 2026-12-08 with `tools/jtag/experiments/hvs_flip/run.py`, from a clean reboot. The kernel asked for a double-height framebuffer, painted the top half blue and the bottom red, copied the firmware's list to word `0xff4` with the pointer moved to the red half and both context words set to `0xc0c0c0c0`, and flipped by writing that list's word to `SCALER_DISPLIST1`, or the firmware's back.

| Test | Result |
| --- | --- |
| Twice a second, 15 s, 30 flips | Clean alternating blue and red runs in the capture |
| Every frame, written at line 540, mid-frame, 40 s, 1,202 flips | **828 captured frames, all whole: 413 blue, 415 red, none torn, no lost signal** |
| When each flip took, by `SCALER_DISPLACT1` | **Always at line 0**, the start of the next frame, within 16,667 us. None late |
| The firmware's list, and `SCALER_DISPLIST1` between flips | Untouched, apart from the context words |

The kernel does this in `display.rs` since then, and the `c` checks flip 20 times: on a real boot, every flip took by line 0 of the next frame, within 16,667 us.

### The frame loop flips

Since 2026-12-08 every frame of the animation draws on the hidden buffer and flips to it (`kernel/src/display.rs`). `put_row` and `fill_rect` note what they draw, and after the flip has taken, those areas are copied into the buffer now hidden, so the next frame starts from what's shown. The console's text is drawn at any time rather than a frame at a time, so it writes both buffers, and the GPU cube is pointed at the hidden buffer before each frame. A frame that drew something waits for its flip, which keeps it in time with the display; one that drew nothing waits for the 60 Hz timer.

- **After a `cargo pi`, the firmware puts its own list back once,** in another of its slots, after the kernel has already flipped: on one run from `0x994` to `0x664`. The kernel then counts the first buffer as shown and makes its lists again on the next frame. Without that, it went on expecting its own list and copied every frame instead of flipping, 1,176 in a row. From a real boot it didn't happen at all.
- **A slide frame draws on about 3,200 KB,** and copying it across after the flip took at most 2.75 ms, so with drawing's 11 ms a frame fits in its 16.7 ms.
- **The `c` checks must not copy a whole screen between the buffers any more:** the hidden one holds what's been drawn since the last flip, such as the cursor and square erased for a command, and copying over it brought old squares back, which stayed.

### Drawing through the cache

For flipping, whatever a frame changed has to be copied from the buffer just shown to the other, and copying uncached is slow, as reading uncached memory is. Measured on 2026-12-08 with the `c` checks, on a 1920x1080 screen of 8,100 KB:

| | Uncached | Through the cache |
| --- | --- | --- |
| Fill | 3.1 ms, 2,673 MB/s | 3.4 ms with writing it out to RAM (`dc cvac`, 0.35 ms), 2,441 MB/s |
| Copy | 29.7 ms, 279 MB/s | 4.0 ms with writing it out, 2,055 MB/s, and checked to have reached RAM |
| Copy, reading through the cache and writing uncached | | 4.1 ms with dropping the cache's copy first (`dc civac`, 0.35 ms), 2,046 MB/s |

**But drawing through the cache made Aki's slide about four times slower:** its longest frame went from 8 to 13 ms uncached to 44 ms, writing each row out after. She's drawn a pixel at a time, skipping the transparent ones, so most cache lines are only partly written and have to be read from RAM first, the slow path; a fill writes whole lines in order, which the A72 streams straight to RAM, so it hid that. So drawing stays uncached, and only reading goes through the cache, after dropping whatever it holds of the area. As nothing writes the screen through the cache, nothing in it can be newer than RAM, so dropping it loses nothing.

Written mid-frame, a pointer that took at once would have left a seam in every frame, so the capture's lack of one agrees with the line-0 measurement. The first run copied the firmware's list before it had caught up with the new framebuffer, and so flipped between two stale pictures; the HVS side behaved the same.

## Reading the SD card

Measured on 2026-11-05, from a watchdog reboot, with the MMU off. `tools/jtag/experiments/sd/` holds the code: `peek.py` shows the controller's state, `read_block.py` reads over JTAG, and `run.py` runs `experiment.rs` from the CPU. All of it only sends read commands.

**The firmware leaves everything ready, so reading a block needs no setup.** Its last command was CMD12, ending a multi-block read. The clock is on, the bus is 4-bit and high speed, and the card is selected and idle. Sending CMD17 straight away worked on the first try, over JTAG and from the CPU. The result was checked against the card's real volume ID, found by following its partition table to block 8192.

To read a block, all through 32-bit accesses at `EMMC2` (`0xFE340000`), as Linux only uses those on this chip:

1. Write all ones to `0x30` to clear the interrupt status.
2. Write `count << 16 | 512` to `0x04`, the block number to `0x08`, and the command to `0x0C`.
3. Wait for bit 0 of `0x30`. Then, for each block, wait for bit 5 and read 128 words from `0x20`. Finally wait for bit 1. Bit 15 means an error. Write a bit back to `0x30` to clear it.

| Commands (`0x0C`) | Speed |
| --- | --- |
| One block at a time, `0x113A0010` (CMD17) | About 1 MB/s, as each command costs about 1 ms |
| Many at once, `0x123A0036` (CMD18 with automatic CMD12) | 8.5 to 11.7 MB/s |

Repeated reads of 1 MB and 16 MB gave identical hashes, and both commands agreed. A second 16 MB read was faster than the first; a cache in the card might explain that, but we didn't check. The speed fits a 25 MHz clock on 4 data lines, a limit of 12.5 MB/s, assuming the capabilities register's 100 MHz base clock and the divider of 4 are right. Aki at 427 KB would take about 50 ms.

`kernel/src/board/raspi4/sd.rs` has this as `read_blocks`, using the single-block command for one block and the multi-block one otherwise.

**This has limits:**

- **It only works after the real firmware.** In QEMU the same code times out on the first command, with a fake card attached, so testing there needs a real initialization (CMD0, CMD8, ACMD41, CMD2, CMD3, CMD7).
- **Block numbers assume an SDHC or larger card.** Older cards address by byte. This card uses blocks, and we didn't read the type from it.
- **Not tested:** recovering from an error, which needs a controller reset, and whether the firmware ever touches the card after boot. Only a watchdog reboot was tested, not a power cycle.

### Writing

**Writing works with no setup too.** `tools/jtag/experiments/sd_write/run.py`, on 2026-11-05, wrote a pattern to block 8000, in the unused gap before the first partition, read it back correctly, then restored the block's original zeros and read those back correctly. It uses CMD24 (`0x183A0000` in `0x0C`), waits for bit 4 of `0x30`, writes 128 words to `0x20`, then waits for bit 1.

Speeds from `tools/jtag/experiments/sd_speed/run.py`, in the same gap, with the MMU and data cache on: median of 5, with the same area rewritten each time. Multi-block writes use CMD25 with automatic CMD12 (`0x193A0026`).

| Operation | Median | Speed |
| --- | --- | --- |
| Write 1 block | 2.3 ms | 218 KiB/s |
| Write 8 blocks | 2.6 ms | 1.5 MiB/s |
| Write 64 blocks | 5.0 ms | 6.5 MiB/s |
| Write 1 MB | 112 ms, once 217 ms | 9.1 MiB/s |
| Read 1 MB | 88 ms | 11.6 MiB/s |

The 1 MB read back correctly, and the area was restored and checked. The very first write in the earlier test took 105 ms, so a card can pause now and then. These repeat a small area of a card that has plenty free, so a nearly full card or a long write could be slower. A read straight after a write could come from the card's own buffer, so this doesn't show data surviving a power cycle.

### Writing through the filesystem

`card::overwrite` replaces a file's contents through the `fat` crate, and only for the files in its `WRITABLE_FILES`. `tools/jtag/experiments/sd_overwrite/run.py`, on 2026-11-06, wrote 300 KB to the 512 KB `update-test.bin` on the real card and read all of it back in 4,036 ms, with `kitsune.img` and `config.txt` refused. After a watchdog reboot, a separate kernel found the same contents. A watchdog reboot leaves the card powered, so a power cycle hasn't tested this yet, and neither has reading the file on a PC.

**Since 2026-11-09 it writes and reads back in runs,** with CMD25 and CMD18, up to 64 KB at once, and keeps the FAT block it last read while following a file's clusters, rather than reading it again for each. Overwriting the 512 KB `update-test.bin` went from 3.9 s to 0.65 to 0.71 s, and `kitsune-try.img` took 0.51 s. **The files are scattered:** timing each command showed `update-test.bin`'s 1,024 blocks went in 129 writes and `kitsune-try.img`'s in 127, about one 4 KB cluster each, as their clusters aren't next to each other on the card. A write that small costs the card about 4 ms, so that, not the code, is the limit now. Most of the time is writing: 543 ms of it, against 149 ms reading back and 19 ms finding the file.

### Uploads over serial

Tested on 2026-11-06 on `update-test.bin`, with a 72 KB file: 7.7 s to send, about 9 KB/s, and 12 s in all with the write and read back. With every 5th chunk damaged it took 49 s, with 74 resends, and with every 7th dropped 37 s, with 49, each ending correct. A 600 KB file was refused, and a wrong CRC left the kernel saying it hadn't touched the card, which still needs checking on a PC. The animation stops during an upload, as serial's FIFO overflows in about 3 ms at this rate.

### Installing a kernel without touching the card

`cargo pi --install` loads a kernel into RAM over JTAG, with a second copy in the upload memory, starts it, then sends one packet asking it to check that copy's CRC and write it to `kitsune-next.img`. On 2026-11-06, the whole thing took 7.8 s, with about 1.7 s to load, 1.5 s for the new kernel to start, and 3.9 s to write and read back, plus any compiling. It needs no cache handling, as booting cleans every cache, and the CRC would catch it if not. A kernel with a marker installed this way showed it after a real reboot from the card, and the normal one, installed the same way, took it away.

`cargo upload kernel` does the same over serial, in about 13 s for this size, for when JTAG isn't connected. `cargo upload reboot` has the kernel restart itself, in about 7 s, with no JTAG.

**Trial boots work on this Pi.** With the firmware's one-shot flag set, using tag `0x00038064` with value 1, then `0x00030048`, and then the watchdog, it boots what `tryboot.txt` names. The next reboot goes back to `config.txt`'s kernel. A marker kernel confirmed both directions. A deliberately broken one hasn't been tried, as an occasional card swap to recover is fine.

The self-reboots gave no crashes in 8 tries. That's more evidence against JTAG's halt and resume, but not proof, as the crash was intermittent.

### What else is on the card

**The card holds old data outside its partition table, so don't assume free space is blank.** Since 2026-12-01 it's a 32 GB card, reused from an old Linux install: its one partition is 256 MiB of FAT32 at block 8192, like the card before it, and past that the old install's data is still there, unpartitioned. Only the 12 MB image area at 5 GiB, block 10485760, was written, with the images and then zeros. That block came from the first card, whose survey of 6 MB at each whole GiB from 2 to 7 found only 5 and 7 GiB blank, and it stays put since the kernel hardcodes it.

**Since 2026-12-08 the card has a second partition, TaigaFS's,** type `0x7F`, 30,990,336 blocks from block 31,531,008 to the card's end, at 62,521,344 blocks. Its table before, bytes 446 to 511 of block 0: `00 00 01 04 0c 3f 60 03 00 20 00 00 00 00 08 00`, then zeros, then `55 aa`; zeroing bytes 462 to 477 puts it back. The firmware boots as before with it there. The images now live in it, so the raw image area is only a fallback for a card without it.

**The boot filesystem needs at least 65,525 clusters.** FAT's type comes from its cluster count, not its header. With 4 KB clusters, 256 MiB has about 65,400, which Linux mounted happily as FAT32, but the firmware hung on its rainbow splash, never reaching `enable_jtag_gpio`. 2 KB clusters, 130,554 of them, boot. The kernel's `fat` crate reads the cluster size from the header, so it's indifferent.

### Loading images from raw blocks

The raw area holds the same bytes as the image region in RAM, with the same table and offsets, so `Assets::get` copies an image's blocks to its offset in RAM the first time it's asked for, and hands it out from there afterward. If the card has no valid table, the kernel uses what's in RAM, which is how QEMU works, as it can't read the card. The card comes first, as a watchdog reboot doesn't clear RAM, so old images could look loaded.

`tools/jtag/experiments/sd_images/run.py` copied the images to the card in 1.38 s for 5.3 MB, read them back correctly, then booted a kernel that first zeroed the image region. All the images drew correctly on the capture, by shape, and 46 ms covers the first draw of everything at boot. First reads took 37 ms for x1's 427 KB, 34 ms for x2's 384 KB, 30 ms for x3's 339 KB, and 129 ms for the original's 1,486 KB. Pressing a key again read nothing. The raw area isn't kept up to date by anything, so it has to be rewritten when images change.

**Rewriting it, from 2026-11-07, is `tools/write_images.py`,** as the card now boots the kernel without images, so a reboot no longer puts them in RAM for the copier. It loads `target/assets.bin` into RAM over JTAG with core 0 halted, in 17 s, and reads it back, in 30 s. It then runs the copier, which wrote 5.3 MB in 0.5 to 1.1 s, and reads RAM back again, as its own check only compares the card with RAM. **The copier mustn't look up images at startup:** the card comes first, so that would read the card's old images into RAM over the new ones. On a blank area, as in the first run, it couldn't happen. The first rewrite replaced x3 with x4, and both checks matched.

### How long booting takes

From a watchdog reset to the card's kernel first printing, with no JTAG involved, took 8.16 s in all 3 runs of `tools/jtag/experiments/boot_time.py`, with a 7 MB `kitsune-next.img`. The kernel takes under 30 ms of it, so the rest is the firmware. The kernel now prints the timer when it starts, which measures this directly on a real boot.

**Shrinking that file to 37 KB, with images read from raw blocks, took it to 6.89 s,** and 6.97 s until the kernel is ready for input, against 8.19 s. The kernel's own timer agreed, at 6,883 to 6,906 ms. So the firmware spent about 1.27 s on the extra 7 MB, about 5.5 MB/s, half the speed of the kernel's polled reads, and the kernel's first draw now costs 46 ms rather than 4 ms. The other 6.9 s is firmware work we haven't looked into.

## Audio from the headphone jack

The jack's audio comes from PWM1, on GPIO 40 and 41, and the firmware already sets those pins to it (`GPFSEL4` read `0x64`). Linux doesn't drive it directly: its `bcm2835-audio` driver asks the GPU firmware through VCHIQ, which we avoid. Here the PWM is written directly.

**A square wave needs no code at all,** only register writes, as the PWM repeats a pulse by itself. `tools/jtag/experiments/tone.py` does it over JTAG and records this PC's line-in:

1. Stop the PWM clock: `CM_PWMCTL` (`0xFE1010A0`) = `0x5A000001`, oscillator as source. Its divisor may only change while it's stopped and not busy.
2. `CM_PWMDIV` (`0xFE1010A4`) = `0x5A000000 | 1000 << 12`, so 54 MHz / 1000 = 54 kHz.
3. `CM_PWMCTL` = `0x5A000011` to enable it.
4. For each channel, a range in `RNG1` or `RNG2` (`0xFE20C810`, `0xFE20C820`), half of it in `DAT1` or `DAT2`, then `CTL` (`0xFE20C800`) = `0x8181`: both channels on, in mark-space mode.

Measured 2026-11-07, with a 3.5 mm cable into the line-in of the PC's onboard USB audio:

- **The pitch was exact:** a range of 123 gave 439.0 Hz, which also confirms the oscillator is 54 MHz. The third harmonic at 1,317 Hz showed it's a square wave.
- **Channel 1, on GPIO 40, is the right side,** and channel 2, on GPIO 41, the left. Each channel's pitch was 71 dB above the other's, so they're cleanly separate.
- **The level was −3.5 dBFS,** peaking at 80% of full scale, so it doesn't clip at the PC's current line-in gain. Silence was −61 dBFS, mostly mains hum at 30 to 90 Hz.
- Turning `CTL` back to 0 silenced it.

The clock-manager registers for the PWM aren't in the BCM2711 datasheet; their addresses and password come from other code.

### Samples from the kernel

Key `7` plays a test tone through the PWM's FIFO, in `kernel/src/sound.rs` and `board/raspi4/audio.rs`: a 27 MHz clock (54 MHz / 2) and a range of 562 give 48,042.7 samples per second, which the kernel calls 48,042, with about 9 bits per sample. The channels take turns reading the shared FIFO, channel 1 (the right side) first. This section's measurements were made with the CPU polling until the FIFO had room, which paused the screen; sound now goes through DMA, below. `tools/check_tone.py` presses the key and checks the recording. Measured 2026-11-07:

- **Both sides were right:** 880.1 Hz on the left and 659.8 Hz on the right, each 47 to 55 dB above the other's pitch, at about a fifth of full scale, as set.
- **About 510 ms of steady tone, with no gaps,** for a 500 ms tone, in 10 ms steps.
- **The tone became a sine wave later on 2026-11-07,** middle C (261.63 Hz) on the right and the G above it (392 Hz) on the left, from the same fixed-point cosine table as the turning logo (`kernel/src/trig.rs`), faded in and out over 20 ms. It measured 261.9 and 392.0 Hz, 61 to 66 dB apart, and each side's third harmonic was 58 to 59 dB below its note, where the square wave's was 9 to 10 dB, so the jack's filter adds little distortion. `tools/check_tone.py` checks that too, with a 30 dB bar.
- **Switching the PWM on and off pops,** as the output jumps between 0 V and the middle level that is silence. Without easing, the start clipped the PC's input at 32,745 of 32,767. A 50 ms ramp each way brought the start down to about 7,700 and the end from 21,906 to about 9,300. The line-in's own filter still drifts for a few hundred ms after a tone.
- **QEMU has no PWM:** writing to it is a data abort that stops the kernel. The kernel only plays if the firmware connected GPIO 40 and 41 to the PWM, which QEMU doesn't, and `tools/check_images.py qemu` presses `7` to check that.

### A recorded clip

Key `8` plays a clip from RAM at `0x12000000`, which `tools/voice.py` cuts from one of Momo's voice lines and loads over JTAG, or, if RAM holds none, the clip in the images' last slot, which comes off the card: her 187 KB line read in 17 ms, measured 2026-11-07, and played at 0.997 with no clip in RAM. Clips are signed 16-bit mono at the kernel's 48,042 samples per second, scaled on both sides to full scale either side of silence. Measured 2026-11-07 with `tools/check_voice.py` on "Okay, let's do this!", 2.0 s:

- **It matched the original at 0.998 on each side,** lined up and compared between 300 and 3,000 Hz. The speed was exact: the clip's last third landed 0 samples from where it should.
- **Compared across all frequencies, it only reached 0.34,** as the start-up pop and the line-in settling after it are far louder below 300 Hz than the voice. So the check uses the speech band.
- **The recording was quiet,** peaking at 11% of full scale, which would leave her voice about 6 of the PWM's 9 bits. `voice.py` now scales each clip to peak at 90%.
- **The check can fail:** pressing a key that plays nothing gave 0.057, and expecting the clip 2% faster gave 0.361.
- The kernel's rate is 27 MHz / 562 = 48,042.7, rounded down. A clip at 48,043 was refused, as the kernel checks the rate.

### Through DMA, in the background

Since 2026-11-07, the kernel writes a whole sound, ramps included, into a buffer at `0x13000000`, through the uncached view, as right and left words in turn. DMA channel 5 then copies it into PWM1's FIFO, paced by DREQ 1, and the kernel returns at once. Each frame, `Player::poll` checks whether it's done and turns the PWM off. There are no interrupts. The DMA uses the datasheet's legacy addresses: RAM through the window at `0xC0000000`, and the FIFO at `0x7E20C818`.

- **It played correctly:** Momo's line matched at 0.997 to 0.998, and the tone passed. `tools/check_voice.py` now also watches the screen: the orbiting square was in 8 different places in 8 frames while she spoke. A kernel that waited for the sound to finish froze it, in 2 places, and failed.
- **Preparing a 2 s clip took 583 us,** writing about 790 KB uncached.
- **DREQ 1 is shared between DSI0 and PWM1,** chosen by `DMA_CNTRL_MUX` in `PACTL_CS` (`0x7E204E00`), whose bits the datasheet doesn't give. The firmware leaves it reading `0x08800000`, and DREQ 1 paced the PWM without touching it, as in rpi4-osdev's part 11, which also plays PWM sound by DMA.
- **Linux's device tree leaves DMA channels 0, 2 and 4 to 10 to the ARM** (`brcm,dma-channel-mask = <0x07f5>`), so channel 5 avoids the firmware's. All 15 were enabled after boot (`0xFE007FF0` read `0x7FFF`).
- **The PWM needs time between setup steps.** Written back to back, its enable didn't take: the control register read `0x2121`, but the channels stayed idle, the DMA stopped after 10 words, and it started as soon as the register was written again by hand. Writing PWM registers before its clock ran set its bus error flag (`STA` bit 8). So the kernel waits for the clock's busy bit, then 2 ms after each step, as rpi4-osdev does. Polling had worked without this, perhaps because the enable was rewritten often enough by accident; not looked into.
- **Every sound ends with the PWM's gap flags set** (`STA` `0x32`), as the FIFO runs dry after the last sample, so they aren't reported as problems.
- **A trap while experimenting:** the kernel kept running between JTAG halts, and its `poll` turned the PWM's clock off, which made later hand-written tests fail in misleading ways. Keep the core halted for the whole of a hand-run test.

Longer or mixed sounds need a looping buffer that the kernel keeps topping up.

**The capture card has an audio input too,** so HDMI audio could be checked from this PC the same way.

## Ethernet

Since 2026-11-08, the console runs over Ethernet as well as serial, as UDP, broadcast until a host asks for it: see "How the console works" in `design.md`. The first step, a single broadcast, worked on the first try, from `cargo pi` and after a real boot.

- **The controller is a GENET v5** at `0xFD580000`: the tree's `/scb` bus puts its `0x7D580000` there. Broadcom publishes nothing on it, so `board/raspi4/ethernet/` follows U-Boot's `drivers/net/bcmgenet.c`, a polling driver of about 700 lines written for the Pi 4, and Linux's `bcmgenet.c` where they differ.
- **Its DMA sees RAM at the CPU's addresses,** as `/scb`'s `dma-ranges` map it one to one. That's unlike the older DMA engine the sound uses, which sees RAM at `0xC0000000`. A frame to send is written through the uncached view at `0x14100000`, just past the device tree slot, and received ones arrive in 256 buffers of 2 KB from `0x14200000`, read through it too.
- **Its 256 descriptors each way are registers,** receive at `+0x2000` and transmit at `+0x4000`, not structures in RAM. All go to the default queue, 16. The index the DMA moves can't be reset, so the kernel's side starts from wherever the last run left it. The two directions swap some register offsets: the producer index is at `+0x08` of the queue's registers for receiving, and the consumer index for sending.
- **Received frames start 2 bytes into their buffer,** as `RBUF_ALIGN_2B` asks, and their length counts those 2 bytes. Broadcasts arrived without touching the MAC's address filter, which U-Boot leaves alone too. About 16 frames of other traffic arrived in a few seconds of normal use, which the kernel counts and drops.
- **The MAC address comes from the tree,** where the firmware writes it into `local-mac-address`: on this Pi, one beginning `dc:a6:32`, the Raspberry Pi Foundation's prefix. The PHY is at MDIO address 1, which the tree gives through `phy-handle`, and its ID reads `0x600d84a2`, a BCM54213PE.
- **The PHY needs nothing written.** It negotiates from power-on, and had a link at 1000 Mbit/s full duplex whenever the kernel looked, so the kernel only waits for one and reads what was agreed. The tree's `rgmii-rxid` asks for receive delays in the PHY, and its defaults worked as they are.
- **Restarting negotiation drops the link for 3.9 s, and the router then drops frames for about 3 s more.** In a test that restarted it and then sent a numbered hello every second, numbers 0 to 2 were lost, and from 3 on every one arrived. So anything that brings the link up should wait before relying on it.
- **The link stays up through a watchdog reboot,** so a real boot's log after `Ethernet:` all arrived, none lost to the router's wait. The log before that only goes to serial.
- **This PC hears each broadcast twice:** it's on the network by cable (`enp38s0`) and Wi-Fi (`wlo1`), and the router sends a broadcast to both. The Wi-Fi copy is sometimes missing, as Wi-Fi doesn't resend broadcasts. So each datagram of output carries a boot number and a sequence number, which drop the copy and show anything lost.
- **The router hands out addresses by DHCP:** the Pi got `192.168.50.41` from `192.168.50.1`, for 24 hours, with mask `255.255.255.0` and `192.168.50.1` as the router, and the same again after a real boot. The router only answers a discover that asks for a broadcast reply, as the kernel's does, in broadcasts. `dnsmasq` in the test waits about 3 s before offering, as it pings the address first.
- **It answers ARP and pings at that address,** since 2026-11-09. From this PC, `ping 192.168.50.41` took 0.04 ms a round trip, and 0.15 ms at the largest size, `-s 1472`, with none lost, and the kernel's count of what it answered matched: 8 pings and the 1 ARP request Linux sent first. Frames to the Pi's own MAC arrived with nothing set in the MAC's filter, as broadcasts did.
- **Once greeted, the console's output arrives once, not twice:** in a run of the `c` checks, each of 29 datagrams arrived here exactly once, from `192.168.50.41`, as a frame to the cable's MAC doesn't reach the Wi-Fi. After a real boot, the server heard the new boot's broadcasts and greeted it again by itself.
- **Uploads are 27 times faster over the network.** `cargo upload scratch` sent 126,592 bytes in 0.5 s, against 13.5 s over serial, with no resends either way. Writing and reading back the card takes about 4 s on top, either way.
- **Before it has an address, the sender is `0.0.0.0`, to `255.255.255.255`,** as a DHCP request is, so the Pi needs no address. Linux delivers these to an ordinary UDP socket, so watching needs no root. This PC has no `tcpdump`.

## PCIe and the USB chip

The USB-A ports belong to a VL805 xHCI chip, which sits on PCIe behind the bridge at `0xFD500000` (the device tree's `pcie@7d500000`). Offsets and bits are from Linux's `drivers/pci/controller/pcie-brcmstb.c`. The Pi 4's tree gives the bridge no reset controllers or clocks, so Linux takes the plain register path, and so can we.

**The firmware leaves the bridge off.** `RGR1_SW_INIT_1` (`0x9210`) read `3` after a boot from the card: bit 1 holds the bridge in reset, and bit 0 holds PERST#, the USB chip's reset. The bootloader brings USB up to look for boot devices, and shuts it down again. Don't read the rest of the block while bit 1 is set.

**`tools/jtag/experiments/pcie/bringup.py` brings the link up and reads the chip's ID, `0x34831106` (VIA `0x1106`, VL805 `0x3483`),** on 2026-12-01, with core 0 halted and the kernel carrying on afterwards. Its steps, from Linux's `brcm_pcie_setup` and `brcm_pcie_start_link`:

1. Release the bridge, keeping PERST#: `0x9210` = 1.
2. Power the SerDes: clear bit 27 of `HARD_DEBUG` (`0x4204`), which read `0x08200000`.
3. `MISC_CTRL` (`0x4008`) = `0x3480`: bus access, unsupported-request reads, both RCB modes, 128-byte bursts. **Unsupported-request reads matter:** without them, a config read nothing answers aborts, rather than giving all ones.
4. Clear the CLKREQ bits of `HARD_DEBUG`, release PERST# (`0x9210` = 0), wait 100 ms, and poll `PCIE_STATUS` (`0x4068`) for bits 4 and 5, PHY link up and data link active. It read `0xb0` at 109 ms, bit 7 being root complex mode.
5. **Set the root complex's bus numbers**, at `0x18` in its own config space, to primary 0, secondary 1, subordinate 1 (`0x00010100`). Linux's generic scan does this, not the Broadcom driver. Without it, the link was up but the chip read as `ffffffff`: nothing routes a request for bus 1.
6. Write `bus << 20 | device << 15 | function << 12` to the config index (`0x9000`), here `0x100000`, and read the config data window (`0x8000`).

The root complex's own config space is at the start of the block: it reads `0x271114e4` (Broadcom `0x14e4`, `0x2711`), class `060400`, and `MISC_REVISION` is `0x304`. Not done yet: the outbound memory window, which is where the chip's registers will appear, at CPU `0x6_0000_0000` per the tree's `ranges`, which the kernel doesn't map; inbound windows for DMA; and spread-spectrum clocking, which the tree asks for.

**The kernel does the same, in `board/raspi4/pcie.rs`, as a check that `c` runs,** since 2026-12-01, as the link costs 100 ms. After a real boot from the card, it printed `link up in 100 ms, root complex 14e4:2711, and bus 1 has 1106:3483, class 0c0330, an xHCI USB controller`, and the same on a second run. Each run starts from reset, so repeating it is safe.

**The USB chip's firmware request is handled.** After each reset, Linux's `reset-raspberrypi.c` sends mailbox tag `0x00030058` with the chip's config address, `0x100000`, and waits up to 1 ms; its comment says the chip loads its firmware from its own EEPROM if it has one, and otherwise the GPU loads it. The check does the same, in `notify_xhci_reset`, and the firmware set the tag's handled bit, 31 of its response word, on 2026-12-01. A made-up tag got the message's overall success with that bit clear, so check the bit. Whether this board needed it shows only once the controller's registers are read.

**The USB controller's registers read, since 2026-12-01.** Its first BAR is 64-bit and 4 KB, put at PCIe `0xC000_0000`, which window 0 maps from CPU `0x6_0000_0000`: `0x400c` = `0xC0000000`, `0x4070` = `0x3FF00000` (base and limit in megabytes, low 12 bits each) and `0x4080` = `0x4084` = 6 (the high bits). As Linux's generic PCI code does, the root complex's memory window, `0x20` in its config space, has to cover the BAR, with memory space and bus mastering on in its command register: **without them every read gave `0xdeaddead`**. The chip's own command register needs memory space too. The check printed version 1.00, 32 slots, 4 interrupters and 5 ports, halted and ready, with port 1 connected at high speed and ports 2 to 5 powered and empty. Port 1 should be the hub inside the VL805 that all USB 2 devices are behind, so two keyboard dongles in the USB ports didn't show on the controller's own ports.

**Resetting the controller takes about 134 us,** as Linux's `xhci_reset` does it: only while halted, set `HCRST` in `USBCMD`, then wait for it to clear and for `USBSTS`'s controller-not-ready bit to clear. Afterwards port 1 reads `0x400202e1`: connected, not enabled, link state 7 (polling), connect change set, and bit 30, not removable, as a hub on the board would be. Its speed reads 0 until the port itself is reset, which is what enables a USB 2 port. The bootloader's screen shows the same value, `USB2[1] 400202e1 connected`, after its own reset. Before ours, the port read `0x40200e03`, enabled at high speed, as the bootloader left it. `USBSTS` reads `0x11`: halted, with port change detected.

**The controller runs and answers commands over DMA, since 2026-12-01.** `xhci/rings.rs` sets it up as the spec's section 4.2 lays out, in 1 MB of RAM at `0x1440_0000` reached through the uncached view: 32 slots, the device context array, the 31 scratchpad pages of 4 KB it asks for, a command ring and an event ring of one 4 KB segment each, every segment followed by 4 KB of nothing for the VL805's overfetch. Started, it reported port 1's pending connect change as an event, and a No Op command completed with code 1, success, 26 ms after the doorbell the first time and 4.9 ms the second. It needed three things on the PCIe side, each seen failing:

- **Bus mastering in the USB chip's own command register,** as Linux's `pci_set_master` does. Without it the controller started and ran, but no event ever arrived.
- **The inbound window,** BAR2 at `0x4034`, as Linux's `set_inbound_win_registers` does for the BCM2711: the PCIe address in the high bits and log2 of the size minus 15 in the low 5, here 17 for 4 GB, with BAR1 and BAR3 zeroed and `MISC_CTRL`'s SCB0 size, bits 31 to 27, set to the same 17. Without it the controller never started running: halted with a host system error, `USBSTS` `0x15`, as it reaches into RAM when it starts.
- **The window from the live device tree.** The firmware edits the bridge's `dma-ranges` at boot. The `.dtb` file on the card says PCIe 0 is RAM 0, and the copy in `kernel/dts` says `0x4_0000_0000`; the tree the kernel is handed says `0x4_0000_0000`, for 3 GB. So DMA addresses are above 4 GB, which the controller allows, as `HCCPARAMS1` bit 0 says it takes 64-bit addresses.

**Reset ports only with the controller running,** as Linux does. A reset while it's halted works as far as `PORTSC` shows, taking 10 ms and leaving port 1 at `0x40020e03`, enabled, link in U0, high speed, but a halted controller sends no start-of-frame packets, so the device suspends after 3 ms of silence. Address Device then failed with completion code 19, Context State Error, after 608 ms, with every context correct in memory. Reset after the run bit, it answered in 260 us. **Write `PORTSC` from its neutral value**, the read-only and read-write bits as read and the rest zero, as Linux's `xhci_port_state_to_neutral` does, plus the bit wanted. Its enable bit and change bits clear when written with a 1, so clearing the reset's change bit by writing back what was read disabled the port again, `0x40000ee1`, and lost the connect change too.

**The hub inside the VL805 has an address and answers control transfers, since 2026-12-01.** `xhci/slots.rs` does what Linux's `xhci_setup_device` does: Enable Slot, answered in about 20 us, then an output context in the context array and an input context adding the slot and endpoint 0, with contexts of 32 bytes as `HCCPARAMS1` bit 2 is clear, then Address Device. A control transfer on endpoint 0 holds its setup TRB back with the wrong cycle bit until the data and status TRBs are written, as Linux's `giveback_first_trb` does. The device descriptor read `2109:3431`, VIA Labs' USB 2.0 hub, USB 2.10, class 9, protocol 1, a single transaction translator, release 4.21, 64-byte packets on endpoint 0, one configuration.

**The hub's ports, with the two keyboard dongles in, since 2026-12-01.** `xhci/hub.rs` uses USB 2.0 chapter 11's requests on endpoint 0, with no status-change endpoint yet: SET_CONFIGURATION with the configuration descriptor's value, 1; the hub descriptor, class request `0xA0` with type `0x29`, which says 4 ports, characteristics `0x00E0` (ganged power, a transaction translator think time of 3, port indicators), and power good 100 ms after switching on; SET_FEATURE(PORT_POWER) on each port, then that 100 ms and USB's 100 ms debounce; GET_STATUS on each port; and SET_FEATURE(PORT_RESET) on the connected ones, waiting for the reset change, then clearing it and the connection change. Ports 1 and 3 had something connected, and after the reset read `0x0103`, enabled at full speed; 2 and 4 read `0x0100`, powered and empty.

**The dongles behind the hub have addresses, since 2026-12-01.** First the controller is told the device on port 1 is a hub, as Linux's `xhci_update_hub_device` does: Configure Endpoint, answered in 108 us, with an input context adding only the slot, copied from the output context, with the hub bit (word 0 bit 26), 4 ports (word 1 bits 31 to 24), think time 3 from the hub descriptor's characteristics (word 2 bits 17 and 16), a single translator, as the hub's protocol is 1, and the state word zeroed. A full-speed device behind it then gets a slot context with the hub port as its route string, speed 1, root port 1, and the hub's slot and port as its transaction translator (word 2), and endpoint 0 at 8 bytes, until the device descriptor's first 8 bytes say otherwise, when Evaluate Context changes it, as Linux's `xhci_check_maxpacket` does. Both dongles have a boot keyboard and a boot mouse interface, each with an interrupt IN endpoint:

| Hub port | Device | Endpoint 0 | Boot keyboard | Boot mouse | Other |
| --- | --- | --- | --- | --- | --- |
| 1 | `1997:2433`, USB 1.10 | 32 bytes | interface 0, endpoint 1, 32 bytes, every 8 ms | interface 1, endpoint 2, 32 bytes, every 1 ms | |
| 3 | `046d:c52b`, Logitech Unifying Receiver, USB 2.00 | 8 bytes | interface 0, endpoint 1, 8 bytes, every 8 ms | interface 1, endpoint 2, 8 bytes, every 2 ms | interface 2, HID without boot protocol, endpoint 3: Logitech's own channel |

**Keys and touchpad movement arrive from the Logitech dongle, since 2026-12-01.** `xhci/hid.rs` sends SET_PROTOCOL(boot) and SET_IDLE(0) to each boot interface, then `xhci/endpoints.rs` adds both interrupt IN endpoints in one Configure Endpoint, answered in about 250 us: endpoint type 7, the interval as an exponent of 125 us, `log2(bInterval * 8)` clamped to 3 to 10 for full speed as Linux's `xhci_parse_frame_interval` does, and the packet size as both the largest payload per interval and the average TRB length. One Normal TRB into a buffer, interrupting on completion and on a short packet, is kept queued on each; its transfer event gives the length from the residue in its status word. Typed letters, Shift, digits, Space, Enter and Backspace came through from both dongles, and touchpad movement every few milliseconds while moving. A key pressed before the listening starts, about 2 s after the checks begin, is lost, as the keyboard is only asked once a transfer is queued.

**The `1997:2433` dongle accepts SET_PROTOCOL(boot), and even answers GET_PROTOCOL with 0, but goes on sending its report-protocol mouse reports:** `[01, buttons, X, Y, wheel, 0, 0, 0]`, 8 bytes, report 1 of its descriptor, which also has a report 2 (system control) and 3 (consumer control) on the same endpoint. Read as boot reports, the report number looked like button 1 held, and X like Y. The Logitech does switch, and sends `[buttons, X, Y, wheel]`, though its descriptor numbers its mouse report 2 with 12-bit X and Y, so a descriptor alone can't say which a device is sending. So mice are left in report protocol, SET_PROTOCOL(1), and read by their report descriptor, as Linux's `usbhid` does, through the `hid_report` crate. Linux's boot-only `usbmouse` driver would misread this dongle the same way. Keyboards stay in boot protocol: both obey it.

**Typing reaches the console, and the touchpads move the cursor, since 2026-12-02.** The controller now stays running after the checks, and `usb.rs` polls it each pass of the main loop's wait between frames. Running the checks again stops it first, as they reset the bridge and reuse its memory, and it came back cleanly. A report can arrive while setup waits for another device's command: once, the Logitech's arrived during the hub's next port, and was printed and dropped, which left that endpoint never asked for another. Events that arrive during a wait are now kept for the next poll, in `xhci/set_aside.rs`. Later the same day it moved to boot, before the kernel says it's ready, and worked from a real boot off the card: ready went from 242 ms to 951 ms, of which the PCIe link is 100 ms.

**A port's reset is followed by 50 ms for the device to recover,** as USB 2.0 asks for 10 ms (TRSTRCY) and Linux's `hub_port_reset` waits 50; before 2026-12-08 nothing waited. Ready went from about 900 ms to 1171 ms, as each connected port waits. It was added when the Xbox Series controller (`045e:0b12`, on hub port 4) failed Address Device with completion code 4, a transaction error, and was then addressed on six boots in a row. **That doesn't show the wait was the cause:** the user turned the controller on with its Xbox button during those boots. Later the same day, with the wait in place and the controller presumably off again, it failed the same way, so **a switched-off Xbox controller fails Address Device with a transaction error,** and can't be found until it's turned on. Untested: whether it's found without the wait once on.

**A reboot switches the controller off**, as the Pi's USB power drops: it rumbles when power returns, and is off again by the time the kernel looks, about a second later, too soon for anyone to press its button. Checked 2026-12-08. **Pressing its button then sets the hub port's connection-change bit,** so the kernel now watches a hub's empty and unanswering ports once a second (`kernel/src/xhci/hub_ports.rs`) and starts what changes. On the first test, one change also came about a second after boot with nobody pressing, and that try failed the same way; the press after it was addressed and started.

**It sends nothing until its audio interface is set to alternate setting 0,** as `xpad` does with SET_INTERFACE on interface 1 before its power-on packet. Without it, on real boots, it was configured and sent the power-on packet and never sent a byte back; it had only woken after `cargo pi`, keeping state from an earlier run. With it, the first packet is its status, command 0x03.

**If the power-on comes before it's ready, it announces itself and blinks forever,** sending command 0x02 and nothing after, as on 2026-12-08 when it was started about a second after boot with nobody pressing. Its light blinks until a host wakes it, and goes solid once one has. The kernel now answers an announce with another power-on, which it then answered with its status, and its light went solid.

**Switched on during boot, it can be connected but not answering,** seen 2026-12-08 with the button pressed after the power-on rumble and before the Title screen: Address Device failed with code 4 at boot, as for a switched-off one. On one boot it then dropped off its port about a second after the kernel was ready, came back, and was addressed and woke; on an earlier one the port reported a change with no drop, and that retry failed the same way, and nothing more happened. So the watcher now also retries a connected port that hasn't answered, every 2 s, 5 times, without waiting for a change, and a failed Address Device gives its slot back with Disable Slot, which answered in 49 us and whose slot the next try reused. The retries keep their memory, about 10 KB each, as USB's never comes back. Not yet seen: a retry without a change succeeding.

**On other boots it was addressed and set up, and then said nothing at all,** blinking until it switched itself off. Neither a power-on sent again every second, 20 times, nor `xpad`'s `xboxone_s_init` (`05 20 seq 0f 06`, which Linux sends the One S and Elite 2 "previously used in Bluetooth mode") with each, got an answer; both were tried 2026-12-08 and taken out. With the power-ons repeating it blinked on rather than switching off, once. Cutting one port's power, a real unplug, isn't possible here: the VL805's hub reports characteristics `0x00e0`, whose low two bits, 0, mean its ports' power is switched only all together. The user's own fix is unplugging the cable and plugging it in again, as on Windows, and **that now works:** the watcher looks at every port, including those with a device, and on a disconnect drops the device's listeners and gives its slot back (Disable Slot answered in 152 us), so the replug starts afresh. On the first try the controller was addressed, announced itself, was woken by the answer to that, and came up without its button being pressed. Pressing its button only after the Title screen shows avoids all this.

**The VL805's firmware is version `0x0138C0`,** from config space `0x50`, as Linux reads it. That's exactly where Linux stops applying `XHCI_VLI_HUB_TT_QUIRK`, so it doesn't apply here. Its other VL805 quirks, in `xhci-pci.c`, will matter for the rings: `XHCI_TRB_OVERFETCH`, `XHCI_AVOID_DQ_ON_LINK`, `XHCI_EP_CTX_BROKEN_DCS`, `XHCI_VLI_SS_BULK_OUT_BUG` and `XHCI_LPM_SUPPORT`.

**This board's VL805 loads its own firmware.** Without the mailbox request, from a fresh reboot, the registers read the same, so it has the EEPROM Linux's comment mentions. The request stays, for boards without one.

**The MMU needed 36-bit physical addresses for the window.** `TCR_EL1.IPS` was 0, 32 bits, and every block had been under 4 GB, so the first read at 24 GB was an address size fault at level 1, `ESR 0x96000001`, even though the block was mapped.

**The bus numbers survive the bridge's reset.** Only a chip reset clears them: they read 0 after a reboot. So a kernel without the bus-number step still found the chip when an earlier kernel had set them, and only failed, with `nothing answers on bus 1`, when it was the first to touch PCIe after a reboot. Test anything here from a fresh reboot, not after an earlier run.

## The Wi-Fi chip

Found on 2026-12-13, from `tools/jtag/experiments/wifi/peek.py`, which only reads, and `wifi::check` in the `c` checks.

**The firmware leaves the Wi-Fi side untouched, unlike the card's.** Its log says `arasan: arasan_emmc_open` during boot, but after it the controller, `mmcnr` at `0xFE300000`, read as reset: no clock, no power, every interrupt enable 0, and pins 34 to 39 inputs rather than Alt3. Its capabilities registers read 0, so its base clock comes from the firmware's EMMC clock, which the `c` checks read as 250 MHz, set and measured. Its version word is `0x99020000`: SDHCI 3.0, so the 10-bit clock divider.

**Bringing the chip up works, first time:**

1. Pins 34 to 39 to Alt3, with pull-ups on all but 34, the clock, as the device tree's `sdio_pins` has them.
2. Its power, `WL_ON`, line 1 of the firmware's GPIO expander, through mailbox tags `0x00030041` and `0x00038041` with the line numbered from 128. The firmware answers success by writing 0 over the line's number. It was already on; the check turns it off for 10 ms and on for 150 ms, Plan 9's delays, to start from a reset.
3. The controller reset, bus power at 3.3 V, and the clock divided by 313 to 399,361 Hz. This Arasan can lose a write within two SD clock cycles of the one before, as Linux's `bcm2835-mmc` says, so each write waits 6 us at that rate.
4. CMD0, CMD5 until ready, CMD3, CMD7, as `sdio::bring_up` does: the chip answered at address 1, with 3 I/O functions.
5. CMD52 reads: CCCR revision `0x32`, and the CIS's manufacturer tuple, `0x02d0`, Broadcom's, with card ID `0xa9a6`. Linux's `sdio_ids.h` names that ID the 43430's, though this board has a 43455, so the CIS's card ID can't be trusted to say which chip it is.
6. Function 1 enabled, through the CCCR's `0x02`, ready at once. Its window onto the chip's backplane, pointed at ChipCommon, `0x18000000`, by function 1's `0x1000a` to `0x1000c`, gives the chip's own ID as `0x4345` revision 6, package 1: the 43455. Plan 9 reads this word by CMD53, but four CMD52 byte reads work as well, before any of the chip's clocks are set up.

7. The clock raised to 25 MHz, the SD default speed, by stopping it, changing the divider and starting it again: the chip answers as before.
8. CMD53, the controller moving each block through its data port (`0x20`) a word at a time, polled. With function 1's block size at 64 bytes, the chip's ID word reads the same as by CMD52, and the enumeration ROM's address is ChipCommon's word at `0xfc`: `0x1810a000`. Its first entry is `0x4bf80001`, Broadcom's designer code `0x4bf` with core `0x800`, ChipCommon. 256 bytes of it, 4 blocks, read the same on 4 data lines, set in the CCCR's `0x07` and the host control register's bit 1, as on 1.

9. The whole enumeration ROM, 512 bytes, read as Plan 9's `corescan` reads it (`broadcom::cores`), lists 38 regions. The ones that matter:

| Core | ID | Revision | Registers | Wrapper |
| --- | --- | --- | --- | --- |
| ChipCommon | `0x800` | 51 | `0x18000000` (and `0x1c000000`) | `0x18100000` |
| Radio, 802.11 | `0x812` | 54 | `0x18001000` | `0x18101000` |
| ARM Cortex-R4 | `0x83e` | 9 | `0x18002000`, `0x18005000`; memory at `0x0`, `0x180000`, `0x200000` | `0x18102000`, `0x18105000` |
| `0x83c` | `0x83c` | 14 | `0x18003000`, `0x08000000` | `0x18103000`, `0x18106000` |
| SDIO device | `0x829` | 21 | `0x18004000` | `0x18104000` |

The rest are the backplane's own: `0x135` wrappers over each core's registers, `0x240`, `0x366` (the ROM itself, `0x1810a000`), `0x367`, `0x301`, and `0xfff` entries. There's no separate RAM core (`0x80e`): on a Cortex-R4 chip its RAM is the ARM's, which Plan 9 sizes from the ARM's own bank registers.

10. The firmware, loaded and running, first time, in 645 ms (`broadcom::firmware` and `kernel/src/wifi/firmware.rs`), in Plan 9's order: the ARM halted and the radio reset through their wrappers; the RAM sized from the Cortex-R4's bank registers, 800 KB, as `brcmfmac` has it (`0xc8000`), with the firmware at `0x198000`; the chip on its slow clock, ALP; the firmware streamed from the card 4 KB at a time, each piece read back; the settings condensed at the RAM's top, with their length word last; the firmware's first word at address 0 as the ARM's reset vector; the ARM released. The fast clock, HT, then comes, which only running firmware turns on, and function 2, the packets', says it's ready.

**The firmware files aren't in this repo,** as they're Broadcom's, not ours to license. They're Raspberry Pi OS's own, from [`RPi-Distro/firmware-nonfree`](https://github.com/RPi-Distro/firmware-nonfree), branch `trixie`, under `debian/added-firmware`, where the Pi 4's names link to them. They go on the card under shorter names:

```bash
B=https://raw.githubusercontent.com/RPi-Distro/firmware-nonfree/trixie/debian/added-firmware
curl -sfLO $B/cypress/cyfmac43455-sdio-minimal.bin    # 548,728 bytes: see below
curl -sfLO $B/brcm/brcmfmac43455-sdio.txt             # 2,074
curl -sfLO $B/cypress/cyfmac43455-sdio.clm_blob       # 2,676, not used yet
cargo upload file cyfmac43455-sdio-minimal.bin wifi-firmware.bin
cargo upload file brcmfmac43455-sdio.txt wifi-settings.txt
cargo upload file cyfmac43455-sdio.clm_blob wifi-regulatory.clm
```

11. Talking to the running firmware, first time (`broadcom::control` and `broadcom::link`, `kernel/src/wifi/talk.rs`): BCDC commands in SDPCM frames over function 2, at its address 0, as through a FIFO, with 512-byte blocks. A frame's header is read alone first, and a length of 0 means nothing's waiting; between empty reads the SDIO core's interrupts are cleared and its mailbox acknowledged. The regulatory data goes in two `clmload` pieces, and `clmload_status` says 0. `cur_etheraddr` gives the board's own MAC address, with Raspberry Pi's `dc:a6:32` prefix, not the settings file's placeholder. `ver` says `wl0: Aug 29 2023 01:47:08 version 7.45.265 (28bca26 CY) FWID 01-b677b91b`.

12. A scan, first time (`broadcom::events` and `broadcom::scan`, `kernel/src/wifi/scan.rs`): `bus:txglom` 0, `event_msgs` with all but Plan 9's six unwanted events, power saving off (command `0x56`), UP (2), an active scan (49 with 0), then `escan` with Plan 9's parameters over channels 1 to 14. Results come as event 69 on the event channel, status 8 for each network, a last one with no network when done. It found 15 networks in 2.7 seconds, all WPA2, from -14 to -80 dBm, some of them on 5 GHz (channels 40 to 155) though only 2.4 GHz channels were asked for. A network's channel is its chanspec's low 8 bits: Plan 9's low 4 can't hold those.

13. **Joining needs the "minimal" firmware, not the "standard" one Raspberry Pi OS uses by default.** Only "minimal" (7.45.241, 2021) was built with `idsup`, the firmware's own WPA supplicant, and `idauth`: its build string lists them. "Standard" (7.45.265, 2023) and `linux-firmware`'s (7.45.286, 2024) have `extsae` instead, leaving the handshake to the host, as `wpa_supplicant` does it on Linux; `bsscfg:sup_wpa` fails there with -23, unsupported. `cap` doesn't list `idsup` even on "minimal", only `idauth`, but `sup_wpa` works. The join is the `cyw43` crate's (`broadcom::join`): AES, the supplicant on, the passphrase (command 268), infrastructure, open authentication, `mfp`, WPA2-PSK, then the network's name (command 26), ending at event 46 with status 6. A network that isn't there ends at event 0 with status 3, after 2.65 s, as tried, and a wrong passphrase, on a 5 GHz network, at event 46 with another status, after 6.1 s; and on 2026-12-13 the user joined their own 5 GHz network from the Wi-Fi screen, typing the passphrase on the Pi, which saved it. The chip is dual-band, one band at a time, and a join looks on every channel for the name.

14. **Scans cover both bands** since the escan's channel list was left empty, as `brcmfmac` leaves it, rather than Plan 9's channels 1 to 14: 20 networks, in the same 2.7 s. A wide 5 GHz network's channel is its centre, as its chanspec has it: 42 for an 80 MHz one on 36 to 48, where a phone says 36. Doing the handshake ourselves instead would need SHA-1, PBKDF2, AES key unwrap and the data path.

15. **Network frames go over the chip** since 2026-12-13 (`broadcom::data`, `Link::send` and `receive`): an Ethernet frame on SDPCM's data channel, 2, behind a 4-byte BDC header whose first byte is `0x20`, version 2, as Plan 9's `transmit` sends them; one received skips its BDC header's extra words, its fourth byte. Commands and data share one sequence number, and a data frame waits for the firmware's window, the header's tenth byte, and for bit 2 of its flow control, the ninth, to be clear; it's dropped otherwise, for TCP to resend. Nothing had to be set up for data to flow once joined. With the cable out, the network moved to Wi-Fi within a second, got its own address by DHCP, as the chip's MAC isn't the cable's, and answered pings in about 15 ms; a 1.2 MB upload went at 4.7 MiB/s with no resends. The link's loss, a link event without its up flag, marks the network no longer joined.

**Not tried yet:** the high-speed clock, and events other than a scan's, a join's and a link's. Events that come while a command waits for its answer are kept, four at most.

## Which peripheral next

Our own rough judgment, for orientation. We haven't built any of these. The details are from memory unless linked or marked, so check them before starting one.

| | SD card | Ethernet | USB |
| --- | --- | --- | --- |
| Difficulty | **Lowest** | Middle | **By far the highest** |
| Hardware | EMMC2, SDHCI-style controller | GENET MAC plus BCM54213 PHY | VL805 xHCI chip behind PCIe |
| Public docs | SD and SDHCI specs | Little from Broadcom; read the Linux and U-Boot drivers | xHCI and USB specs, nothing for the Pi's PCIe glue |
| Needs DMA | No, polled reads work | Yes, descriptor rings | Yes, and many structures |
| Firmware has already set it up | Yes, it read the card to boot | The PHY has a link by itself; the controller needs setting up | No, and needs a firmware request for the VL805 |
| In this QEMU build | Yes (`generic-sdhci`, `sd-card`) | Not visible | Not this path; only `dwc2-usb` |
| First useful result | Read one block | Send and receive a raw frame | Find a device on a hub |
| Then still needs | A FAT filesystem | ARP, IP and UDP, such as the `smoltcp` crate | Enumeration, hubs and class drivers |
| Risk | Writing can corrupt the boot card, so start read-only | Low | Low |

The USB-C port is a separate DWC2 controller, which QEMU does emulate, and may be simpler than the VL805 path, but it isn't what the USB-A ports use. As far as we know, DWC2 has little public documentation.

The latest QEMU docs list GENET and PCIe for `raspi4b`, but `info qtree` on the installed 11.1.1 shows neither. A newer build may help with those.

Sources: [QEMU Raspberry Pi docs](https://www.qemu.org/docs/master/system/arm/raspi.html), [FreeBSD's BCM2838 xHCI driver](https://src.rcs.uwaterloo.ca/xref/freebsd-src/sys/arm/broadcom/bcm2835/bcm2838_xhci.c), [Linux patch for the VL805 firmware load](https://lkml.iu.edu/hypermail/linux/kernel/2005.0/04848.html).
