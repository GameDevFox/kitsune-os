#!/usr/bin/env python3
"""Draws the pictures of a controller's buttons that the kernel includes, as
`kernel/src/buttons/*.bin`: A, B, X and Y as coloured discs, the D-pad with one arm lit or none, the
bumpers and triggers labelled, the sticks, and the Menu and View buttons.
Each comes in one size, small enough for a line of text, the user's choice on 2026-12-11; a
larger one for accessibility can come later, as a setting.

They're drawn here rather than by hand, so run this after changing how they look. Pass a
directory to write PNGs there too, to look at, which needs ImageMagick.

The kernel's format has no blending, so edges are smoothed against the dark rim each picture
has, and only the rim's own edge is stepped, which hardly shows on a dark screen.
"""
import importlib.util
import struct
import subprocess
import sys
from pathlib import Path

NEXT = Path(__file__).resolve().parent.parent
OUTPUT = NEXT / "kernel/src/buttons"
FONT = NEXT / "kernel/src/font-16x30.bin"
GLYPH_WIDTH, GLYPH_HEIGHT = 16, 30
GLYPH_ROW_BYTES = 2
# Letters are drawn pixel-doubled, as the menu's are.
LETTER_SCALE = 2

# The shapes below are measured at twice the size they're drawn at, which is the kernel's
# `button_pictures::PIXELS`.
SIZE = 56
MIDDLE = SIZE / 2
DRAWN_SIZE = 28
# Samples across and down each pixel, to smooth edges.
SAMPLES = 4
INDEX_SIZE = 1
SKIPPED = 0

RIM = (12, 12, 12)
LETTER = (255, 255, 255)
# Each disc's colour, and its darker lower edge, for a raised look.
DISCS = {
    "a": ((62, 168, 68), (34, 108, 42)),
    "b": ((214, 52, 48), (142, 28, 28)),
    "x": ((44, 104, 214), (24, 62, 142)),
    "y": ((226, 160, 16), (152, 100, 4)),
}
RIM_RADIUS = 28
DISC_RADIUS = 25
# How much of the disc's lower edge shows.
DISC_LIFT = 3

PAD = (96, 96, 102)
PAD_EDGE = (58, 58, 62)
PAD_LIT = (251, 146, 60)
ARROW = (255, 255, 255)
# The D-pad's cross: how far its arms reach from the middle, and half their width.
ARM_REACH = 25
ARM_HALF = 9
RIM_WIDTH = 3
# The arrow on the lit arm: how far its point and its base are from the middle, and half its
# base's width.
ARROW_POINT, ARROW_BASE, ARROW_HALF = 22, 13, 6
# The bumpers, a wide rounded bar, and the triggers, rounded at the top, as a finger meets
# them: half their width and height, and how round their corners are.
BUMPER_HALF_WIDTH, BUMPER_HALF_HEIGHT, BUMPER_CORNER = 28, 20, 12
TRIGGER_HALF_WIDTH, TRIGGER_HALF_HEIGHT, TRIGGER_CORNER = 27, 28, 15
SHOULDER = (122, 122, 132)
# Two letters are drawn smaller than one, to fit side by side.
PAIR_SCALE = 1.45
PAIR_GAP = 1
# A stick: a grey disc with a ring round its letter, as its top is dished.
STICK_RING_OUTER, STICK_RING_INNER = 23, 20.5
STICK_LETTER_SCALE = 1.6
# The Menu button's three lines, and the View button's two overlapping windows.
MENU_LINES = (-9, 0, 9)
MENU_HALF_WIDTH, MENU_HALF_LINE = 12, 2
VIEW_WINDOWS = ((-4, -4), (4, 4))
VIEW_HALF, VIEW_LINE = 9, 2.5
SHOULDERS = {"lb": "bumper", "rb": "bumper", "lt": "trigger", "rt": "trigger"}
STICKS = {"ls": "L", "rs": "R"}
SMALL_BUTTONS = ["menu", "view"]
# Turns a point so the lit arm points up.
DIRECTIONS = {"up": lambda x, y: (x, y), "down": lambda x, y: (x, -y), "left": lambda x, y: (y, x), "right": lambda x, y: (y, -x)}

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("make_assets", NEXT / "scripts/make-assets.py")
make_assets = importlib.util.module_from_spec(spec)
spec.loader.exec_module(make_assets)


def glyph(letter):
    """The letter's lit pixels, as (x, y), moved so its ink is centred on (0, 0) once scaled."""
    font = FONT.read_bytes()
    start = ord(letter) * GLYPH_HEIGHT * GLYPH_ROW_BYTES
    rows = [int.from_bytes(font[start + y * GLYPH_ROW_BYTES:][:GLYPH_ROW_BYTES], "big") for y in range(GLYPH_HEIGHT)]
    lit = [(x, y) for y, bits in enumerate(rows) for x in range(GLYPH_WIDTH) if bits >> (GLYPH_WIDTH - 1 - x) & 1]
    xs, ys = [x for x, _ in lit], [y for _, y in lit]
    return set(lit), (min(xs) + max(xs) + 1) / 2, (min(ys) + max(ys) + 1) / 2


def disc(name):
    face, edge = DISCS[name]
    lit, across, down = glyph(name.upper())

    def color(x, y):
        if x * x + y * y > RIM_RADIUS ** 2:
            return None
        face_y = y + DISC_LIFT / 2
        if (int(x / LETTER_SCALE + across), int(face_y / LETTER_SCALE + down)) in lit:
            return LETTER
        if x * x + (y + DISC_LIFT) ** 2 <= DISC_RADIUS ** 2 and x * x + y * y <= DISC_RADIUS ** 2:
            return face
        return edge if x * x + y * y <= DISC_RADIUS ** 2 else RIM
    return color


def label(text, scale):
    """Whether a point is lit in `text`, drawn at `scale` with its ink centred on (0, 0)."""
    glyphs = [glyph(letter) for letter in text]
    font = FONT.read_bytes()
    spans = []
    for letter in text:
        lit, _, _ = glyph(letter)
        xs = [x for x, _ in lit]
        spans.append((min(xs), max(xs) + 1))
    widths = [high - low for low, high in spans]
    total = sum(widths) + PAIR_GAP * (len(text) - 1)
    down = sum(each[2] for each in glyphs) / len(glyphs)

    def lit(x, y):
        column, row = x / scale + total / 2, y / scale + down
        for (pixels, _, _), (low, _), width in zip(glyphs, spans, widths):
            if 0 <= column < width:
                return (int(column + low), int(row)) in pixels
            column -= width + PAIR_GAP
        return False
    return lit


def in_rounded(x, y, half_width, half_height, corner, grow=0):
    """Inside a rectangle with rounded corners, grown by `grow`."""
    half_width, half_height, corner = half_width + grow, half_height + grow, corner + grow
    x, y = abs(x), abs(y)
    if x > half_width or y > half_height:
        return False
    inner_x, inner_y = half_width - corner, half_height - corner
    return x <= inner_x or y <= inner_y or (x - inner_x) ** 2 + (y - inner_y) ** 2 <= corner ** 2


def in_trigger(x, y, grow=0):
    """A trigger: rounded at the top, square at the bottom."""
    half_width, half_height, corner = TRIGGER_HALF_WIDTH + grow, TRIGGER_HALF_HEIGHT + grow, TRIGGER_CORNER + grow
    if abs(x) > half_width or abs(y) > half_height:
        return False
    if y >= 0:
        return True
    inner_x, inner_y = half_width - corner, half_height - corner
    return abs(x) <= inner_x or -y <= inner_y or (abs(x) - inner_x) ** 2 + (-y - inner_y) ** 2 <= corner ** 2


def shoulder(name):
    shape = SHOULDERS[name]
    inside = (lambda x, y, grow=0: in_rounded(x, y, BUMPER_HALF_WIDTH - RIM_WIDTH, BUMPER_HALF_HEIGHT - RIM_WIDTH, BUMPER_CORNER, grow)) if shape == "bumper" else (lambda x, y, grow=0: in_trigger(x, y, grow - RIM_WIDTH))
    letters = label(name.upper(), PAIR_SCALE)

    def color(x, y):
        if not inside(x, y):
            return RIM if inside(x, y, RIM_WIDTH) else None
        if letters(x, y):
            return LETTER
        return SHOULDER if inside(x, y, -2) else PAD_EDGE
    return color


def round_button(face):
    """A grey disc with a rim, and `face(x, y)` saying where it's lit."""
    def color(x, y):
        if x * x + y * y > RIM_RADIUS ** 2:
            return None
        if x * x + y * y > DISC_RADIUS ** 2:
            return RIM
        return LETTER if face(x, y) else PAD
    return color


def stick(name):
    letter = label(STICKS[name], STICK_LETTER_SCALE)
    return round_button(lambda x, y: letter(x, y) or STICK_RING_INNER ** 2 <= x * x + y * y <= STICK_RING_OUTER ** 2)


def small_button(name):
    if name == "menu":
        return round_button(lambda x, y: abs(x) <= MENU_HALF_WIDTH and any(abs(y - line) <= MENU_HALF_LINE for line in MENU_LINES))

    def window(x, y):
        return any(VIEW_HALF - VIEW_LINE <= max(abs(x - across), abs(y - down)) <= VIEW_HALF for across, down in VIEW_WINDOWS)
    return round_button(window)


def in_cross(x, y, grow=0):
    x, y = abs(x), abs(y)
    reach, half = ARM_REACH + grow, ARM_HALF + grow
    return (x <= half and y <= reach) or (y <= half and x <= reach)


def direction(name):
    turn = DIRECTIONS[name]

    def color(x, y):
        along, up = turn(x, y)
        if not in_cross(x, y):
            return RIM if in_cross(x, y, RIM_WIDTH) else None
        if -ARROW_POINT <= up <= -ARROW_BASE and abs(along) <= ARROW_HALF * (ARROW_POINT + up) / (ARROW_POINT - ARROW_BASE):
            return ARROW
        if up < -ARM_HALF:
            return PAD_LIT
        return PAD if in_cross(x, y, -2) else PAD_EDGE
    return color


def pad(_name):
    """The D-pad with no arm lit, for moving in any direction."""
    def color(x, y):
        if not in_cross(x, y):
            return RIM if in_cross(x, y, RIM_WIDTH) else None
        return PAD if in_cross(x, y, -2) else PAD_EDGE
    return color


def render(color, size):
    """The picture's pixels, each a colour, or None where there's nothing."""
    pixels = []
    scale = SIZE / size
    for row in range(size):
        for column in range(size):
            points = [((column + (i + 0.5) / SAMPLES) * scale - MIDDLE, (row + (j + 0.5) / SAMPLES) * scale - MIDDLE) for j in range(SAMPLES) for i in range(SAMPLES)]
            samples = [color(x, y) for x, y in points]
            solid = [sample or RIM for sample in samples]
            covered = sum(sample is not None for sample in samples) * 2 >= len(samples)
            pixels.append(tuple(round(sum(channel) / len(solid)) for channel in zip(*solid)) if covered else None)
    return pixels


def encode(pixels, size):
    palette = sorted({pixel for pixel in pixels if pixel is not None})
    index_of = {pixel: number + 1 for number, pixel in enumerate(palette)}
    index_of[None] = SKIPPED
    if len(palette) > 255:
        raise SystemExit(f"{len(palette)} colors don't fit in a byte")
    symbols = [bytes([index_of[pixel]]) for pixel in pixels]
    encoded = make_assets.encode_symbols(symbols)
    if make_assets.decode_symbols(encoded, INDEX_SIZE) != b"".join(symbols):
        raise SystemExit("a button doesn't decode back to what was encoded")
    return struct.pack("<HHBH", size, size, INDEX_SIZE, len(palette)) + b"".join(map(bytes, palette)) + encoded


def main():
    OUTPUT.mkdir(exist_ok=True)
    drawers = {**{name: disc for name in DISCS}, **{name: direction for name in DIRECTIONS}, **{name: shoulder for name in SHOULDERS}, **{name: stick for name in STICKS}, **{name: small_button for name in SMALL_BUTTONS}, "pad": pad}
    for name, drawer in drawers.items():
        pixels = render(drawer(name), DRAWN_SIZE)
        data = encode(pixels, DRAWN_SIZE)
        (OUTPUT / f"{name}.bin").write_bytes(data)
        print(f"{name}.bin: {len(data)} bytes")
        for directory in sys.argv[1:]:
            raw = b"".join(bytes(pixel) + b"\xff" if pixel else bytes(4) for pixel in pixels)
            subprocess.run(["magick", "-size", f"{DRAWN_SIZE}x{DRAWN_SIZE}", "-depth", "8", "rgba:-", f"{directory}/{name}.png"], input=raw, check=True)


if __name__ == "__main__":
    main()
