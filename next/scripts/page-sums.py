#!/usr/bin/env python3
"""Writes each page's sum of the kernel's code and constants into its table, in the image.

Usage: page-sums.py KERNEL_ELF KERNEL_IMAGE

`kernel/src/integrity.rs` checks the running kernel against these, so a change made while
it was loaded or booting shows too, which sums taken at boot would accept as normal. The
sum must match `integrity::sum`: FNV-1a over 64-bit little-endian words.
"""
import struct
import subprocess
import sys

PAGE_BYTES = 4096
WORD_BYTES = 8
SUM_BYTES = 8
UNFILLED = 2**64 - 1
FNV_OFFSET_BASIS = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3
WORD_MASK = 2**64 - 1
TABLE = "KERNEL_PAGE_SUMS"


def page_sum(data):
    value = FNV_OFFSET_BASIS
    for (word,) in struct.iter_unpack("<Q", data):
        value = ((value ^ word) * FNV_PRIME) & WORD_MASK
    return value


def symbols(elf):
    """Each symbol's address, and its size where it has one."""
    listing = subprocess.run(["rust-nm", "-S", elf], capture_output=True, text=True, check=True).stdout
    found = {}
    for line in listing.splitlines():
        fields = line.split()
        if len(fields) == 4:
            found[fields[3]] = (int(fields[0], 16), int(fields[1], 16))
        elif len(fields) == 3:
            found[fields[2]] = (int(fields[0], 16), 0)
    return found


def main():
    elf, image_path = sys.argv[1:]
    found = symbols(elf)
    start, end = found["__text_start"][0], found["__rodata_end"][0]
    table, table_bytes = found[TABLE]
    image = bytearray(open(image_path, "rb").read())
    pages = -(-(end - start) // PAGE_BYTES)
    if (end - start) % WORD_BYTES or pages * SUM_BYTES > table_bytes or table < end:
        sys.exit(f"page-sums: {end - start:#x} bytes from {start:#x} don't fit {TABLE}, {table_bytes} bytes at {table:#x}")
    at = table - start
    slots = struct.unpack_from(f"<{pages}Q", image, at)
    # Anything else there means the symbol and the image disagree.
    if any(slot != UNFILLED for slot in slots):
        sys.exit(f"page-sums: {TABLE} at {table:#x} isn't the empty table in {image_path}")
    sums = [page_sum(image[page * PAGE_BYTES:min((page + 1) * PAGE_BYTES, end - start)]) for page in range(pages)]
    struct.pack_into(f"<{pages}Q", image, at, *sums)
    open(image_path, "wb").write(image)
    print(f"page-sums: {pages} pages from {start:#x} to {end:#x}")


main()
