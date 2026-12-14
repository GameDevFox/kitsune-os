#!/usr/bin/env python3
"""Flips between two buffers by switching the HVS's display list, on the real Pi, using a
throwaway copy of the kernel. See experiment.rs here.

Usage: run.py SCRATCH_DIR

From a clean reboot: flips twice a second for a while, then every frame, written mid-frame
on purpose. The kernel reports how long each flip took to take and where the scan was; the
capture card shows whether the screen stayed up, and whether any frame was torn, half blue
and half red. Reboots and puts the current kernel back at the end.
"""
import shutil
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

SP = Path(sys.argv[1])
HERE = Path(__file__).resolve().parent
SRC = HERE.parents[3]
WORK = SP / "hvs-flip" / "next"
BASE = "http://localhost:8766"
SERIAL = ("localhost", 8765)
WIDTH, HEIGHT = 1920, 1080
# Right of the text, which the kernel prints over the top-left of the first buffer.
COLUMN = 1700
ROW_STEP = 4
NO_SIGNAL_LEVEL = 4
MIN_FRACTION = 0.03
SLOW_SECONDS = 15
EVERY_FRAME_SECONDS = 40
SERIAL_WAIT_SECONDS = 4

EDITS = {
    "kernel/src/board/raspi4/mailbox.rs": [
        # Twice the screen's height, for two buffers.
        ("TAG_SET_VIRTUAL_SIZE, 8, 0, width, height,", "TAG_SET_VIRTUAL_SIZE, 8, 0, width, height * 2,"),
    ],
    "kernel/src/main.rs": [
        ("mod animation;\n", "mod animation;\nmod experiment;\n"),
        ("    animation::run(&animation_framebuffer, logo_drawn, &mut assets)\n",
         "    let _ = (logo_drawn, &mut assets);\n    experiment::run(&animation_framebuffer)\n"),
    ],
}


def send(payload):
    request = urllib.request.Request(BASE + "/send", data=payload, method="POST", headers={"Content-Type": "application/octet-stream"})
    with urllib.request.urlopen(request, timeout=5) as response:
        assert response.status == 200


def letter():
    """B or R for a screen of that color, M for both (a torn frame), K for no signal."""
    with urllib.request.urlopen(BASE + "/frame.jpg", timeout=5) as response:
        jpeg = response.read()
    raw = subprocess.run(
        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "mjpeg", "-i", "-",
         "-vf", f"crop=2:{HEIGHT}:{COLUMN}:0", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        input=jpeg, capture_output=True, check=True,
    ).stdout
    rows = [(raw[y * 6], raw[y * 6 + 2]) for y in range(0, HEIGHT, ROW_STEP)]
    red = sum(r > b + 8 for r, b in rows) / len(rows)
    blue = sum(b > r + 8 for r, b in rows) / len(rows)
    if sum(r + b for r, b in rows) / len(rows) / 2 < NO_SIGNAL_LEVEL:
        return "K", jpeg
    if red > MIN_FRACTION and blue > MIN_FRACTION:
        return "M", jpeg
    return ("R" if red > blue else "B") if max(red, blue) > MIN_FRACTION else "?", jpeg


def timeline(seconds, name):
    letters = ""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        code, jpeg = letter()
        if code == "M" and "M" not in letters:
            (SP / f"torn-{name}.jpg").write_bytes(jpeg)
        letters += code
    return letters


def open_viewer():
    viewer = socket.create_connection(SERIAL, timeout=5)
    viewer.settimeout(0.1)
    header = b""
    while not header.endswith(b"\n"):
        header += viewer.recv(1)
    left = int(header.split(b"=")[1])
    while left > 0:
        left -= len(viewer.recv(min(left, 65536)))
    return viewer


def serial_text(viewer, seconds):
    data = b""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            data += viewer.recv(65536)
        except TimeoutError:
            pass
    return data.decode(errors="replace").replace("\r", "")


def reboot():
    reset = subprocess.run([sys.executable, str(HERE.parent / "reset.py")], capture_output=True, text=True)
    if reset.returncode:
        sys.exit(f"reset failed: {reset.stdout}{reset.stderr}")


def lines_with(text, *words):
    return "\n".join(line for line in text.splitlines() if any(word in line for word in words))


def run_mode(viewer, name, command, seconds):
    print(f"=== {name}", flush=True)
    send(command)
    letters = timeline(seconds, name)
    print(letters[:160], flush=True)
    print({code: letters.count(code) for code in "BRMK?"}, flush=True)
    send(b"h")
    print(lines_with(serial_text(viewer, SERIAL_WAIT_SECONDS), "flips=", "unchanged", "our list now"), flush=True)
    print("after stopping:", timeline(2, f"{name}-after")[-20:], flush=True)


shutil.rmtree(WORK.parent, ignore_errors=True)
shutil.copytree(SRC, WORK, ignore=shutil.ignore_patterns("target"))
shutil.copytree(SRC.parent / "kernel/image", WORK.parent / "kernel/image")
(WORK / "target").mkdir()
shutil.copy2(SRC / "target/assets.bin", WORK / "target/assets.bin")
for path, edits in EDITS.items():
    file = WORK / path
    text = file.read_text()
    for old, new in edits:
        assert text.count(old) == 1, f"{path}: {old!r}: {text.count(old)}"
        text = text.replace(old, new)
    file.write_text(text)
shutil.copy(HERE / "experiment.rs", WORK / "kernel/src/experiment.rs")

viewer = open_viewer()
reboot()
deploy = subprocess.run(["cargo", "pi"], cwd=WORK, capture_output=True, text=True)
if deploy.returncode:
    sys.exit(f"deploy failed: {deploy.stdout}{deploy.stderr}")
started = serial_text(viewer, SERIAL_WAIT_SECONDS)
print(lines_with(started, "list at", "READY", "NO LIST", "Framebuffer", "new buffer after"), flush=True)
if "READY" not in started:
    sys.exit("never reached READY")
print("before:", timeline(1, "before"), flush=True)
run_mode(viewer, "twice a second", b"s", SLOW_SECONDS)
run_mode(viewer, "every frame, written mid-frame", b"e", EVERY_FRAME_SECONDS)

shutil.rmtree(WORK.parent, ignore_errors=True)
reboot()
restore = subprocess.run(["cargo", "pi"], cwd=SRC, capture_output=True, text=True)
print("restored:", (restore.stdout + restore.stderr).strip().splitlines()[-1], flush=True)
