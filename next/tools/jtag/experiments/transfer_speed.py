#!/usr/bin/env python3
"""Times loading the same file into the Pi's RAM over JTAG, serial or Ethernet.

    transfer_speed.py jtag [FILE] [--runs N]    through the OpenOCD in the `openocd` window
    transfer_speed.py upload [FILE] [--runs N]  through `cargo upload scratch`: straight over
                                                the network if the Pi answers there, otherwise
                                                over whichever line `cargo server` is using

JTAG writes the file into the upload memory, which nothing uses between uploads, then
reads it back and checks it, with the core halted throughout, then resumes it. An
upload goes in 240-byte chunks, each waiting for the kernel's reply, and is timed to the
end of sending, as the upload tool reports it: writing the card afterwards is left out.
Both land the file in the same RAM, so the times compare.
"""
import argparse
import hashlib
import re
import socket
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

# This file is in next/tools/jtag/experiments.
NEXT = Path(__file__).resolve().parents[3]
DEFAULT_FILE = NEXT / "target/kernel-only.img"
SCRATCH = Path(tempfile.gettempdir())
TCL = ("127.0.0.1", 6666)
END = b"\x1a"
# `UPLOAD_BASE` in kernel/src/board/raspi4/mod.rs.
UPLOAD_ADDRESS = 0x1100_0000
HALT_TIMEOUT_MS = 2000
COMMAND_TIMEOUT = 120
KIB = 1024


def command(sock, text):
    sock.sendall(text.encode() + END)
    data = b""
    while END not in data:
        chunk = sock.recv(65536)
        if not chunk:
            raise RuntimeError("openocd closed the connection")
        data += chunk
    return data.split(END)[0].decode(errors="replace").strip()


def jtag_run(path, readback):
    """Returns the seconds to write and to read back, after checking the data."""
    with socket.create_connection(TCL, timeout=COMMAND_TIMEOUT) as sock:
        command(sock, "targets bcm2711.cpu0")
        command(sock, f"halt {HALT_TIMEOUT_MS}")
        if command(sock, "bcm2711.cpu0 curstate") != "halted":
            raise RuntimeError("core 0 didn't halt")
        try:
            start = time.monotonic()
            result = command(sock, f"load_image {{{path}}} {UPLOAD_ADDRESS:#x} bin")
            write_seconds = time.monotonic() - start
            if "downloaded" not in result:
                raise RuntimeError(f"load failed: {result[:100]}")
            readback.unlink(missing_ok=True)
            start = time.monotonic()
            command(sock, f"dump_image {{{readback}}} {UPLOAD_ADDRESS:#x} {path.stat().st_size}")
            read_seconds = time.monotonic() - start
        finally:
            command(sock, "resume")
    if not readback.exists() or hashlib.sha256(readback.read_bytes()).digest() != hashlib.sha256(path.read_bytes()).digest():
        raise RuntimeError("what was read back doesn't match")
    return write_seconds, read_seconds


def upload_run(path):
    """Returns the seconds to send, as the upload tool reports them, and its resends."""
    result = subprocess.run(["cargo", "upload", "scratch", str(path)], cwd=NEXT, capture_output=True, text=True)
    output = result.stdout + result.stderr
    if result.returncode != 0:
        raise RuntimeError(f"upload failed: {output.strip()[-300:]}")
    sent = re.search(r"sent (\d+) bytes in ([\d.]+) s.*?with (\d+) resends", output)
    if not sent:
        raise RuntimeError(f"no timing in: {output.strip()[-300:]}")
    return float(sent.group(2)), int(sent.group(3))


def rate(size, seconds):
    return f"{size / KIB / seconds:8.1f} KiB/s"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("path", choices=["jtag", "upload"])
    parser.add_argument("file", nargs="?", type=Path, default=DEFAULT_FILE)
    parser.add_argument("--runs", type=int, default=3)
    arguments = parser.parse_args()
    size = arguments.file.stat().st_size
    print(f"{arguments.path}: {size} bytes from {arguments.file}, {arguments.runs} runs")
    if arguments.path == "jtag":
        readback = SCRATCH / f"transfer-speed-{time.time_ns()}.bin"
        writes, reads = [], []
        for _ in range(arguments.runs):
            write_seconds, read_seconds = jtag_run(arguments.file, readback)
            writes.append(write_seconds)
            reads.append(read_seconds)
            print(f"  write {write_seconds:6.3f} s {rate(size, write_seconds)}   read back {read_seconds:6.3f} s {rate(size, read_seconds)}   data matches", flush=True)
        readback.unlink(missing_ok=True)
        print(f"median: write {rate(size, statistics.median(writes))}, read back {rate(size, statistics.median(reads))}")
    else:
        times = []
        for _ in range(arguments.runs):
            seconds, resends = upload_run(arguments.file)
            times.append(seconds)
            print(f"  sent in {seconds:6.3f} s {rate(size, seconds)}, {resends} resends", flush=True)
        print(f"median: {rate(size, statistics.median(times))}")


if __name__ == "__main__":
    main()
