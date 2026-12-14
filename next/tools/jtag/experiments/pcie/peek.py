#!/usr/bin/env python3
"""Shows the state the firmware left the PCIe bridge in, and the USB chip's ID if the link
is up. Changes nothing but the config index register, which only picks what a config read
returns.

Register offsets and bits are from Linux's `drivers/pci/controller/pcie-brcmstb.c`. Order
matters: the reset register comes first, as touching the rest of a block held in reset can
hang the bus, and the USB chip is only read with the link up, as Linux warns a config access
without a link causes a CPU abort.
"""
import socket
import sys

TCL = ("127.0.0.1", 6666)
# The device tree's `pcie@7d500000`, seen from the CPU in low peripheral mode.
PCIE = 0xFD500000

RGR1_SW_INIT_1 = 0x9210
BRIDGE_IN_RESET = 1 << 1
PERST_ASSERTED = 1 << 0

MISC_CTRL = 0x4008
# With this, a config read that nothing answers returns all ones rather than aborting.
CFG_READ_UR_MODE = 1 << 13
SCB_ACCESS_EN = 1 << 12

PCIE_STATUS = 0x4068
STATUS_BITS = {4: "phy link up", 5: "data link active", 6: "link in L2/L3", 7: "root complex mode"}
LINK_UP = (1 << 4) | (1 << 5)

HARD_DEBUG = 0x4204
HARD_DEBUG_BITS = {1: "clkreq debug", 3: "perst assert", 16: "refclk override", 21: "L1SS", 27: "serdes powered down"}

BRIDGE_REGISTERS = {
    0x0000: "root complex: device << 16 | vendor",
    0x0018: "root complex: secondary latency | subordinate | secondary | primary bus",
    0x043C: "root complex: class code (ID_VAL3)",
    MISC_CTRL: "misc control",
    0x4064: "pcie control",
    PCIE_STATUS: "pcie status",
    0x406C: "revision",
    HARD_DEBUG: "hard debug",
    0x9000: "config index",
}

CONFIG_INDEX = 0x9000
CONFIG_DATA = 0x8000
# Bus 1, device 0, function 0: bus << 20 | device << 15 | function << 12.
USB_CHIP_INDEX = 1 << 20
VL805_ID = 0x34831106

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


def bits(value, names):
    return ", ".join(name for bit, name in names.items() if value & (1 << bit))


def show(offset, name, value, names=None):
    print(f"{offset:#06x}   {value:08x}  {name}")
    if names and bits(value, names):
        print(f"         {bits(value, names)}")


command("targets bcm2711.cpu0")
was_running = command("bcm2711.cpu0 curstate") == "running"
command("halt 2000")
if command("bcm2711.cpu0 curstate") != "halted":
    sys.exit("core 0 did not halt")
try:
    init = read(RGR1_SW_INIT_1)
    show(RGR1_SW_INIT_1, "reset (RGR1_SW_INIT_1)", init, {0: "PERST# asserted", 1: "bridge in reset"})
    if init & BRIDGE_IN_RESET:
        sys.exit("The bridge is held in reset, so nothing else was read.")

    values = {offset: read(offset) for offset in BRIDGE_REGISTERS}
    for offset, name in BRIDGE_REGISTERS.items():
        names = {PCIE_STATUS: STATUS_BITS, HARD_DEBUG: HARD_DEBUG_BITS}.get(offset)
        show(offset, name, values[offset], names)
    print(f"         misc control: unsupported-request reads {'on' if values[MISC_CTRL] & CFG_READ_UR_MODE else 'off'}, "
          f"bus access {'on' if values[MISC_CTRL] & SCB_ACCESS_EN else 'off'}")

    status = values[PCIE_STATUS]
    if status & LINK_UP != LINK_UP:
        sys.exit("The link is down, so the USB chip wasn't read.")
    if not values[MISC_CTRL] & CFG_READ_UR_MODE:
        sys.exit("The link is up, but unsupported-request reads are off, so the USB chip wasn't read.")

    command(f"mww {PCIE + CONFIG_INDEX:#x} {USB_CHIP_INDEX:#x}")
    chip = read(CONFIG_DATA)
    command(f"mww {PCIE + CONFIG_INDEX:#x} {values[CONFIG_INDEX]:#x}")
    verdict = "the VL805" if chip == VL805_ID else "not the expected VL805"
    print(f"USB chip, bus 1 device 0: {chip:08x}, {verdict}")
finally:
    if was_running:
        command("resume")
    print(f"core 0: {command('bcm2711.cpu0 curstate')}")
