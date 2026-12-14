"""Runs OpenOCD for the Pi, and starts it again whenever the J-Link comes back.

Usage: python3 tools/jtag/openocd.py [OPENOCD ARGUMENTS...]

With no arguments it runs `openocd -f tools/jtag/pi4.cfg`, from `next/`, as the `openocd`
window does. OpenOCD reconnects by itself after the Pi reboots or loses power, but never
after the J-Link is unplugged: it goes on polling, printing LIBUSB_ERROR_NO_DEVICE, and
`halt` quietly does nothing. So this stops it when that error appears, waits for the J-Link
to be on USB again, and starts it afresh. If OpenOCD exits by itself, as when the J-Link is
plugged in but not ready, it's started again after a pause.

`--command CMD` runs CMD in place of OpenOCD, through the shell, for testing this.
"""
import shlex
import subprocess
import sys
import time

# SEGGER's USB vendor id, which every J-Link has.
J_LINK = "1366:"
# What OpenOCD prints once the J-Link has gone from USB.
GONE = "LIBUSB_ERROR_NO_DEVICE"
POLL_SECONDS = 1
# Before starting again after OpenOCD exited by itself, so a failing start doesn't spin.
RETRY_SECONDS = 3
DEFAULT = ["openocd", "-f", "tools/jtag/pi4.cfg"]


def say(message):
    print(f"openocd.py: {message}", flush=True)


def j_link_present():
    return subprocess.run(["lsusb", "-d", J_LINK], stdout=subprocess.DEVNULL).returncode == 0


def wait_for_j_link():
    if j_link_present():
        return
    say("waiting for the J-Link on USB")
    while not j_link_present():
        time.sleep(POLL_SECONDS)
    say("the J-Link is back")


def run_once(command):
    """Runs `command` until it exits or the J-Link goes, returning whether it went."""
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1)
    try:
        for line in process.stdout:
            print(line, end="", flush=True)
            if GONE in line:
                process.terminate()
                process.wait()
                return True
        return False
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait()


def main(arguments):
    if arguments[:1] == ["--command"]:
        command = ["sh", "-c", " ".join(arguments[1:])]
    else:
        command = arguments or DEFAULT
    say(f"running {shlex.join(command)}")
    while True:
        wait_for_j_link()
        if run_once(command):
            say("lost the J-Link; starting again once it's back")
        else:
            say(f"it exited; starting again in {RETRY_SECONDS} s")
            time.sleep(RETRY_SECONDS)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except KeyboardInterrupt:
        pass
