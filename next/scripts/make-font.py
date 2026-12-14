#!/usr/bin/env python3
"""Packs the old project's font sheet into the 1-bit file the kernel includes.

Only needs running if the source image changes. Needs ImageMagick.
"""
import subprocess
from pathlib import Path

NEXT = Path(__file__).resolve().parent.parent
SHEET = NEXT.parent / "kernel/image/character-sheet-micro.png"
OUTPUT = NEXT / "kernel/src/font-16x30.bin"

SHEET_WIDTH, SHEET_HEIGHT = 256, 240
GLYPH_WIDTH, GLYPH_HEIGHT = 16, 30
COLUMNS, ROWS = 16, 8

alpha = subprocess.run(
    ["magick", str(SHEET), "-alpha", "extract", "gray:-"], capture_output=True, check=True
).stdout
assert len(alpha) == SHEET_WIDTH * SHEET_HEIGHT, len(alpha)

# Each glyph is 30 rows of 16 bits, most significant bit leftmost, in ASCII order.
packed = bytearray()
for code in range(COLUMNS * ROWS):
    left = (code % COLUMNS) * GLYPH_WIDTH
    top = (code // COLUMNS) * GLYPH_HEIGHT
    for y in range(GLYPH_HEIGHT):
        bits = 0
        for x in range(GLYPH_WIDTH):
            bits = bits << 1 | (alpha[(top + y) * SHEET_WIDTH + left + x] != 0)
        packed += bits.to_bytes(2, "big")

# Glyphs redrawn here rather than on the sheet, which belongs to the frozen project: a
# slashed zero, so 0 and O differ in Kit64 and hex, and an @ with strokes as thick as the
# rest, as Kit64 uses it for 62. See "Kit64" in docs/vision.md.
FIRST_ROW = 5
OVERRIDES = {
    "@": [
        ".....######.....",
        "...##########...",
        "..###......###..",
        ".###........###.",
        ".##....####..##.",
        ".##...#####..##.",
        ".##..###.##..##.",
        ".##..##..##..##.",
        ".##..##..##..##.",
        ".##..##..##..##.",
        ".##..###.##.###.",
        ".##...########..",
        ".##....###.###..",
        ".###............",
        "..###......##...",
        "...##########...",
        ".....######.....",
    ],
    "0": [
        ".....######.....",
        "....########....",
        "...##########...",
        "..####....####..",
        "..####...#####..",
        "..###....#####..",
        "..###...######..",
        "..###..###.###..",
        "..###..###.###..",
        "..###.###..###..",
        "..######...###..",
        "..#####....###..",
        "..#####...####..",
        "..####....####..",
        "...##########...",
        "....########....",
        ".....######.....",
    ],
}
BYTES_PER_GLYPH = GLYPH_HEIGHT * 2
for char, rows in OVERRIDES.items():
    start = ord(char) * BYTES_PER_GLYPH
    glyph = bytearray(BYTES_PER_GLYPH)
    for y, row in enumerate(rows):
        assert len(row) == GLYPH_WIDTH, (char, y)
        glyph[(FIRST_ROW + y) * 2 : (FIRST_ROW + y) * 2 + 2] = int(row.replace(".", "0").replace("#", "1"), 2).to_bytes(2, "big")
    packed[start : start + BYTES_PER_GLYPH] = glyph

OUTPUT.write_bytes(packed)
print(f"wrote {OUTPUT}: {len(packed)} bytes")
