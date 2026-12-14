#!/usr/bin/env python3
"""Checks whether `cargo pi` lets the old kernel's dirty cache lines overwrite the new one.

Usage: run.py SCRATCH_DIR [load|reset]

Kernel A is the current one. Kernel B is the same with padding at the end of its code, so
its `.text` and `.rodata` sit where A keeps its variables. Each round loads A, lets it run
and dirty its caches, loads B, then halts B once it has booted and reads its `.text` and
`.rodata` back from RAM. Nothing writes those, so any difference from B's image is
corruption from outside.

Rounds run first with `boot.s` as it is, whose first loop cleans the kernel's range with
`dc civac`, then with that changed to `dc ivac` in both kernels, which drops the old
kernel's lines without writing them. Puts the current kernel back at the end.

With `reset`, each round instead reboots the Pi through the watchdog, so A is the card's
kernel, which must be the current one, and only `boot.s` as it is gets tested.

Results on 2026-12-08: no corruption in 4 rounds of each in `load` mode, or 6 in
`reset` mode. Exits 1 then, as it was written to show `civac` failing, which it didn't.
"""
import re
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

SP = Path(sys.argv[1])
MODE = sys.argv[2] if len(sys.argv) > 2 else "load"
assert MODE in ("load", "reset"), "the mode is load or reset"
HERE = Path(__file__).resolve().parent
SRC = HERE.parents[3]
ROOT = SP / "dirty-copy"
OPENOCD = ("127.0.0.1", 6666)
OPENOCD_END = b"\x1a"
TARGET = "bcm2711.cpu0"
LOAD_ADDRESS = 0x80000
# Enough to move B's `.rodata` onto A's `.bss`, which starts about 0x31000 past its
# `.rodata` in a release build.
PADDING = 0x30000
ROUNDS = 4
# Each takes a reboot, about 13 s, and the reports were only now and then.
RESET_ROUNDS = 6
# Long enough for A to reach its main loop and take a DHCP lease, as in the reports.
A_RUN_SECONDS = 12
B_RUN_SECONDS = 4
WORD = 4
SHOWN_WORDS = 12
BOOT = "kernel/src/arch/aarch64/boot.s"
LINK = "kernel/src/board/raspi4/link.ld"
CLEAN = "    dc      civac, x1\n"
DROP = "    dc      ivac, x1\n"
CODE_END = "        *(.text .text.*)\n"


def edit(path, old, new):
    text = path.read_text()
    assert text.count(old) == 1, f"{old!r} in {path}"
    assert text.count(new) == 0
    path.write_text(text.replace(old, new))


def prepare(name, padded, dropping):
    work = ROOT / name / "next"
    shutil.copytree(SRC, work, ignore=shutil.ignore_patterns("target"))
    shutil.copytree(SRC.parent / "kernel/image", ROOT / name / "kernel/image")
    if padded:
        edit(work / LINK, CODE_END, CODE_END + f"        . += {PADDING:#x};\n")
    if dropping:
        edit(work / BOOT, CLEAN, DROP)
    (work / "target").mkdir()
    shutil.copy2(SRC / "target/assets.bin", work / "target/assets.bin")
    built = subprocess.run(["scripts/build-image"], cwd=work, capture_output=True, text=True)
    if built.returncode:
        sys.exit(built.stdout + built.stderr)
    return work


def section_end(work, name):
    elf = work / "target/aarch64-unknown-none-softfloat/release/kernel"
    listing = subprocess.run(["llvm-readelf", "-S", str(elf)], capture_output=True, text=True, check=True).stdout
    for line in listing.splitlines():
        fields = line.split()
        if name in fields:
            at = fields.index(name)
            return int(fields[at + 2], 16) + int(fields[at + 4], 16)
    sys.exit(f"no {name} in {elf}")


def send(openocd, command):
    openocd.sendall(command.encode() + OPENOCD_END)
    reply = b""
    while not reply.endswith(OPENOCD_END):
        chunk = openocd.recv(65536)
        if not chunk:
            sys.exit(f"OpenOCD closed during {command}")
        reply += chunk
    return reply[:-1].decode(errors="replace")


def load(work):
    deployed = subprocess.run(["cargo", "pi"], cwd=work, capture_output=True, text=True)
    if deployed.returncode:
        sys.exit(f"cargo pi failed: {(deployed.stdout + deployed.stderr).strip()[-200:]}")


def read_back(work, end):
    """B's code and constants as RAM holds them, read with the core halted."""
    dump = work / "target/dirty-readback"
    dump.unlink(missing_ok=True)
    with socket.create_connection(OPENOCD, timeout=60) as openocd:
        send(openocd, f"targets {TARGET}")
        send(openocd, "halt 2000")
        send(openocd, f"dump_image {{{dump}}} {LOAD_ADDRESS:#x} {end - LOAD_ADDRESS}")
        send(openocd, "resume")
    return dump.read_bytes()


def differences(expected, actual):
    count = len(expected) // WORD
    return [
        (LOAD_ADDRESS + index * WORD, expected[index * WORD:(index + 1) * WORD], actual[index * WORD:(index + 1) * WORD])
        for index in range(count)
        if expected[index * WORD:(index + 1) * WORD] != actual[index * WORD:(index + 1) * WORD]
    ]


def reboot():
    result = subprocess.run([sys.executable, str(HERE.parent / "reset.py")], capture_output=True, text=True)
    if result.returncode:
        sys.exit(f"reboot failed: {(result.stdout + result.stderr).strip()[-200:]}")


def rounds(name, dropping, resetting):
    print(f"--- {name}", flush=True)
    a = prepare(f"{name}-a", False, dropping)
    b = prepare(f"{name}-b", True, dropping)
    end = section_end(b, ".rodata")
    image = (b / "target/kernel-only.img").read_bytes()[:end - LOAD_ADDRESS]
    print(f"B's .text and .rodata: {LOAD_ADDRESS:#x} to {end:#x}", flush=True)
    corrupted = 0
    count = RESET_ROUNDS if resetting else ROUNDS
    for number in range(count):
        if resetting:
            reboot()
        else:
            load(a)
        time.sleep(A_RUN_SECONDS)
        load(b)
        time.sleep(B_RUN_SECONDS)
        changed = differences(image, read_back(b, end))
        corrupted += bool(changed)
        if changed:
            span = f"{changed[0][0]:#x} to {changed[-1][0]:#x}"
            shown = ", ".join(f"{at:#x}: {old.hex()}->{new.hex()}" for at, old, new in changed[:SHOWN_WORDS])
            print(f"round {number + 1}: {len(changed)} words changed, {span}: {shown}", flush=True)
        else:
            print(f"round {number + 1}: intact", flush=True)
    print(f"{corrupted} of {count} rounds corrupted", flush=True)
    return corrupted


shutil.rmtree(ROOT, ignore_errors=True)
if MODE == "reset":
    cleaning, dropping = rounds("civac after a reset", False, True), 0
else:
    cleaning, dropping = rounds("civac", False, False), rounds("ivac", True, False)
shutil.rmtree(ROOT, ignore_errors=True)
restore = subprocess.run(["cargo", "pi"], cwd=SRC, capture_output=True, text=True)
print("restored:", (restore.stdout + restore.stderr).strip().splitlines()[-1], "exit", restore.returncode, flush=True)
sys.exit(0 if cleaning > 0 and dropping == 0 and restore.returncode == 0 else 1)
