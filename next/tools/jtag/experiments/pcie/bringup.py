#!/usr/bin/env python3
"""Brings up the PCIe link to the USB chip over JTAG, then reads the chip's ID.

The steps follow Linux's `brcm_pcie_setup` and `brcm_pcie_start_link` in
`drivers/pci/controller/pcie-brcmstb.c`, cut down to what a config read needs: no memory
windows, inbound DMA windows or spread-spectrum clocking yet. The firmware leaves the
bridge and PERST# both held in reset (`RGR1_SW_INIT_1` reads 3), so this starts from there.
Core 0 is halted throughout, and resumed afterwards.
"""
import socket
import sys
import time

TCL = ("127.0.0.1", 6666)
PCIE = 0xFD500000

RGR1_SW_INIT_1 = 0x9210
PERST_ASSERTED = 1 << 0
BRIDGE_IN_RESET = 1 << 1

HARD_DEBUG = 0x4204
SERDES_POWERED_DOWN = 1 << 27
# CLKREQ debug, refclk override enable and output, and L1 substates: Linux clears all of
# these before releasing PERST#.
CLKREQ_BITS = (1 << 1) | (1 << 16) | (1 << 20) | (1 << 21)

MISC_CTRL = 0x4008
RCB_64B_MODE = 1 << 7
RCB_MPS_MODE = 1 << 10
SCB_ACCESS_EN = 1 << 12
CFG_READ_UR_MODE = 1 << 13
MAX_BURST_SIZE = 0b11 << 20
# 0 means 128 bytes, Linux's choice for the BCM2711.
BURST_128_BYTES = 0

PCIE_STATUS = 0x4068
PHY_LINK_UP = 1 << 4
DATA_LINK_ACTIVE = 1 << 5
ROOT_COMPLEX_MODE = 1 << 7
LINK_UP = PHY_LINK_UP | DATA_LINK_ACTIVE

# The root complex's own type 1 header: primary, secondary and subordinate bus numbers.
# Linux's generic PCI code sets these while scanning; until the secondary is 1, nothing
# routes a request for bus 1, and it reads as all ones.
ROOT_BUS_NUMBERS = 0x0018
PRIMARY_0_SECONDARY_1_SUBORDINATE_1 = 0x00010100

CONFIG_INDEX = 0x9000
CONFIG_DATA = 0x8000
# Bus 1, device 0, function 0: bus << 20 | device << 15 | function << 12.
USB_CHIP_INDEX = 1 << 20
VL805_ID = 0x34831106

# Linux waits 100-200 us after each reset step; this waits longer, as JTAG is slow anyway.
RESET_SETTLE_SECONDS = 0.001
# PCIe CEM: 100 ms after PERST# before the device must answer.
AFTER_PERST_SECONDS = 0.1
LINK_POLL_SECONDS = 0.005
LINK_POLL_LIMIT_SECONDS = 0.1

sock = socket.create_connection(TCL, timeout=20)


def command(text):
    sock.sendall(text.encode() + b"\x1a")
    data = b""
    while b"\x1a" not in data:
        chunk = sock.recv(65536)
        if not chunk:
            sys.exit("openocd closed the connection")
        data += chunk
    return data.split(b"\x1a")[0].decode(errors="replace").strip()


def read(offset):
    reply = command(f"mdw {PCIE + offset:#x} 1")
    try:
        return int(reply.split(":")[1].split()[0], 16)
    except (IndexError, ValueError):
        raise SystemExit(f"reading {PCIE + offset:#x} failed: {reply}")


def write(offset, value):
    reply = command(f"mww {PCIE + offset:#x} {value:#x}")
    if reply:
        raise SystemExit(f"writing {PCIE + offset:#x} failed: {reply}")


def step(text, offset, value):
    write(offset, value)
    print(f"{text}: {offset:#06x} <- {value:08x}, reads {read(offset):08x}")


command("targets bcm2711.cpu0")
was_running = command("bcm2711.cpu0 curstate") == "running"
command("halt 2000")
if command("bcm2711.cpu0 curstate") != "halted":
    sys.exit("core 0 did not halt")
try:
    init = read(RGR1_SW_INIT_1)
    print(f"start: reset register {init:08x}")
    step("hold bridge and PERST# in reset", RGR1_SW_INIT_1, init | BRIDGE_IN_RESET | PERST_ASSERTED)
    time.sleep(RESET_SETTLE_SECONDS)
    step("release the bridge, keep PERST#", RGR1_SW_INIT_1, PERST_ASSERTED)

    step("power up the SerDes", HARD_DEBUG, read(HARD_DEBUG) & ~SERDES_POWERED_DOWN)
    time.sleep(RESET_SETTLE_SECONDS)

    misc = read(MISC_CTRL) & ~MAX_BURST_SIZE
    misc |= SCB_ACCESS_EN | CFG_READ_UR_MODE | RCB_MPS_MODE | RCB_64B_MODE | (BURST_128_BYTES << 20)
    step("bus access, unsupported-request reads, 128-byte bursts", MISC_CTRL, misc)

    status = read(PCIE_STATUS)
    print(f"status before the link: {status:08x}, root complex mode {'yes' if status & ROOT_COMPLEX_MODE else 'NO'}")
    if not status & ROOT_COMPLEX_MODE:
        sys.exit("The bridge isn't in root complex mode, which Linux treats as misconfigured. Stopping.")

    step("clear CLKREQ bits", HARD_DEBUG, read(HARD_DEBUG) & ~CLKREQ_BITS)
    step("release PERST#", RGR1_SW_INIT_1, 0)
    released = time.monotonic()
    time.sleep(AFTER_PERST_SECONDS)
    while True:
        status = read(PCIE_STATUS)
        waited = time.monotonic() - released
        if status & LINK_UP == LINK_UP or waited > AFTER_PERST_SECONDS + LINK_POLL_LIMIT_SECONDS:
            break
        time.sleep(LINK_POLL_SECONDS)
    up = status & LINK_UP == LINK_UP
    print(f"link {'UP' if up else 'down'} after {waited * 1000:.0f} ms: status {status:08x}")
    if not up:
        sys.exit("No link, so the USB chip wasn't read.")

    step("route bus 1 through the root complex", ROOT_BUS_NUMBERS, PRIMARY_0_SECONDARY_1_SUBORDINATE_1)
    write(CONFIG_INDEX, USB_CHIP_INDEX)
    chip = read(CONFIG_DATA)
    verdict = "the VL805" if chip == VL805_ID else "not the expected VL805"
    print(f"USB chip, bus 1 device 0: {chip:08x}, {verdict}")
finally:
    if was_running:
        command("resume")
    print(f"core 0: {command('bcm2711.cpu0 curstate')}")
