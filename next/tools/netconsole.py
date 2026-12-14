#!/usr/bin/env python3
"""The kernel's console over the network: prints its output, and sends it input.

The kernel sends each line it prints as a UDP datagram, and takes datagrams sent to
its input port as if they'd come over serial. It broadcasts until a host sends it
input, and then sends only to that host, so once this hears it from an address, it
sends an empty datagram there, as `cargo server --network` does. Only the last of them
to do that gets the output. None of it needs special permissions. A machine on the
network twice, such as by cable and Wi-Fi, hears each broadcast once on each, so each
datagram of output starts with the boot's number and its own, as
`network/src/console.rs` describes, and copies are dropped.

Usage: netconsole.py [--seconds N] [--send TEXT]
"""
import argparse
import socket
import struct
import sys
import time

# The kernel's ports, `OUTPUT_PORT` and `INPUT_PORT` in network/src/console.rs.
OUTPUT_PORT = 0x4B49
INPUT_PORT = 0x4B4A
BROADCAST = "255.255.255.255"
# The sender of a kernel's broadcasts before it has an address.
UNSPECIFIED = "0.0.0.0"
LARGEST_DATAGRAM = 65535
# Each datagram of output starts with the boot's number, then its own, little-endian.
HEADER = struct.Struct("<HH")
HALF_RANGE = 1 << 15
SEQUENCE_RANGE = 1 << 16
# How long each wait for output lasts, so `--seconds` is kept to.
POLL_SECONDS = 0.1


class Deduplicator:
    """Tells new datagrams from copies, as `Deduplicator` in network/src/console.rs does."""

    def __init__(self):
        self.expected = None

    def lost_before(self, boot, sequence):
        """How many datagrams were lost before this one, or None if it's a copy."""
        lost = 0
        if self.expected is not None and self.expected[0] == boot:
            lost = (sequence - self.expected[1]) % SEQUENCE_RANGE
            if lost >= HALF_RANGE:
                return None
        self.expected = (boot, (sequence + 1) % SEQUENCE_RANGE)
        return lost


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seconds", type=float, help="stop after this long; otherwise runs until Ctrl-C")
    parser.add_argument("--send", help="text to send as input once listening, such as a line to echo")
    arguments = parser.parse_args()

    listener = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind(("0.0.0.0", OUTPUT_PORT))
    listener.settimeout(POLL_SECONDS)
    print(f"netconsole: listening on UDP port {OUTPUT_PORT}", file=sys.stderr, flush=True)

    sender = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sender.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    if arguments.send is not None:
        sender.sendto(arguments.send.encode(), (BROADCAST, INPUT_PORT))
    # The kernel's boot and address when it was last greeted.
    greeted = None

    deadline = None if arguments.seconds is None else time.monotonic() + arguments.seconds
    deduplicator = Deduplicator()
    lines = 0
    try:
        while deadline is None or time.monotonic() < deadline:
            try:
                datagram, (address, _) = listener.recvfrom(LARGEST_DATAGRAM)
            except TimeoutError:
                continue
            if len(datagram) < HEADER.size:
                continue
            boot, sequence = HEADER.unpack_from(datagram)
            lost = deduplicator.lost_before(boot, sequence)
            if lost is None:
                continue
            if lost:
                print(f"\nnetconsole: {lost} datagrams lost", file=sys.stderr, flush=True)
            # Again after a reboot or a move, as the kernel then forgets who it was sending to.
            if address != UNSPECIFIED and greeted != (boot, address):
                sender.sendto(b"", (address, INPUT_PORT))
                greeted = (boot, address)
                print(f"netconsole: the kernel is at {address}, so asked for its output", file=sys.stderr, flush=True)
            lines += 1
            sys.stdout.buffer.write(datagram[HEADER.size :])
            sys.stdout.flush()
    except KeyboardInterrupt:
        pass
    print(f"netconsole: received {lines} datagrams", file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
