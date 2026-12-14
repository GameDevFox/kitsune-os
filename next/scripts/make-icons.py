#!/usr/bin/env python3
"""Draws the Levels list's icons that the kernel includes, as `kernel/src/icons/*.bin`, the
user's choices on 2026-12-12 from mock-ups: what kind each is, a lesson as Aki's speech
bubble and a coding level as a terminal's prompt, and how far the learner's got with it, a
dim dot for new, an orange star for passed, and a blue outlined check for one they said they
already know. Then a tile for each set a level can count toward, the user's choice on 2026-12-13:
a white symbol on the set's colour, raised as the buttons are, shown on the right of a level's
row and beside its world's name. Their lettered symbols are drawn in DejaVu Sans Mono Bold.

They're drawn here rather than by hand, so run this after changing how they look. Pass a
directory to write PNGs there too, to look at. Drawn with Pillow, four times over and scaled
down, then put in `make-buttons.py`'s format: the kernel's has no blending, so edges are
smoothed against the dark rim, as the buttons' are.
"""
import importlib.util
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

NEXT = Path(__file__).resolve().parent.parent
OUTPUT = NEXT / "kernel/src/icons"

# Twice the button pictures' 28, to sit beside the list's text, which is drawn at twice size.
SIZE = 56
# Drawn this many times over, then scaled down, to smooth edges.
SUPERSAMPLE = 4
CANVAS = SIZE * SUPERSAMPLE
# A pixel at least this covered is drawn, its colour mixed with the rim's for the rest.
COVERED = 0.5
# Most colours a picture's palette holds, as its indexes are a byte and 0 is skipped.
MOST_COLOURS = 255
# Red, green, blue and coverage, a byte each.
CHANNELS = 4

RIM = (12, 12, 12)
ORANGE = (251, 146, 60)
ORANGE_DARK = (180, 90, 30)
CREAM = (240, 228, 205)
GREY_DARK = (70, 70, 76)
BLUE = (96, 165, 250)
PANEL = (44, 44, 50)
WHITE = (255, 255, 255)

MONO = "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf"
# Each set's colour, by the name its file takes: `kernel/src/scene/level_icons.rs` includes them.
SETS = {
    "getting-around": (120, 120, 132),
    "numbers": (56, 132, 220),
    "arithmetic": (46, 160, 96),
    "bits": (150, 90, 210),
    "choosing": (226, 160, 16),
    "loops": (20, 170, 170),
    "memory": (214, 80, 64),
    "memory-2": (214, 80, 64),
    "functions": (220, 90, 160),
    "races": (232, 110, 40),
    "hardware": (60, 160, 90),
}
# A tile's lower edge, darker for a raised look, keeps this much of its colour, in tenths.
TILE_SHADE_TENTHS = 6
# The size of a tile's lettered symbol, on the icon's 56 grid.
LETTERS_SIZE = 26
# Three letters, so smaller.
CALL_SIZE = 20
# The crossing paths' width.
RACE_WIDTH = 5
# The LED's legs' width.
LEG_WIDTH = 4
STROKE = 5

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("make_buttons", NEXT / "scripts/make-buttons.py")
make_buttons = importlib.util.module_from_spec(spec)
spec.loader.exec_module(make_buttons)


def at(*values):
    """Points measured on the icon's own 56 grid, on the larger canvas."""
    return [value * SUPERSAMPLE for value in values]


def canvas():
    image = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    return image, ImageDraw.Draw(image)


def bubble(draw):
    """Aki's speech bubble, its tail down to the left, with three dots: a lesson."""
    draw.rounded_rectangle(at(2, 6, 54, 42), radius=12 * SUPERSAMPLE, fill=RIM)
    draw.polygon(at(12, 38, 12, 54, 28, 38), fill=RIM)
    draw.rounded_rectangle(at(5, 9, 51, 39), radius=10 * SUPERSAMPLE, fill=CREAM)
    draw.polygon(at(15, 36, 15, 49, 26, 36), fill=CREAM)
    for middle in (17, 28, 39):
        draw.ellipse(at(middle - 4, 20, middle + 4, 28), fill=ORANGE)


def prompt(draw):
    """A terminal's prompt, `>_`: a level with code."""
    draw.rounded_rectangle(at(1, 6, 55, 50), radius=8 * SUPERSAMPLE, fill=RIM)
    draw.rounded_rectangle(at(4, 9, 52, 47), radius=6 * SUPERSAMPLE, fill=PANEL)
    draw.line(at(12, 19, 22, 28, 12, 37), fill=ORANGE, width=5 * SUPERSAMPLE, joint="curve")
    draw.line(at(27, 38, 43, 38), fill=WHITE, width=5 * SUPERSAMPLE)


def switch(draw):
    """A switch, turned on: a level done by hand."""
    draw.rounded_rectangle(at(2, 13, 54, 43), radius=15 * SUPERSAMPLE, fill=RIM)
    draw.rounded_rectangle(at(5, 16, 51, 40), radius=12 * SUPERSAMPLE, fill=ORANGE)
    draw.ellipse(at(24, 13, 54, 43), fill=RIM)
    draw.ellipse(at(27, 16, 51, 40), fill=CREAM)


def dot(draw):
    """Not done yet: barely there, but holding the star's place."""
    draw.ellipse(at(23, 23, 33, 33), fill=GREY_DARK)


def star_points(outer, inner):
    points = []
    for point in range(10):
        angle = -math.pi / 2 + point * math.pi / 5
        radius = outer if point % 2 == 0 else inner
        points += [28 + radius * math.cos(angle), 29 + radius * math.sin(angle)]
    return at(*points)


def star(draw):
    """Passed: the emblem's orange, its lower edges darker for a raised look."""
    draw.polygon(star_points(28, 13), fill=RIM)
    draw.polygon(star_points(24, 10.5), fill=ORANGE_DARK)
    lifted = [value - (2 * SUPERSAMPLE if index % 2 else 0) for index, value in enumerate(star_points(24, 10.5))]
    draw.polygon(lifted, fill=ORANGE)


def check(draw):
    """Already known, so not played: an outlined check, done another way."""
    draw.ellipse(at(0, 0, 56, 56), fill=RIM)
    draw.ellipse(at(3, 3, 53, 53), fill=BLUE)
    draw.ellipse(at(7, 7, 49, 49), fill=RIM)
    draw.line(at(16, 29, 24, 37, 40, 19), fill=BLUE, width=5 * SUPERSAMPLE, joint="curve")


def letters(draw, text, size):
    font = ImageFont.truetype(MONO, size * SUPERSAMPLE)
    draw.text((28 * SUPERSAMPLE, 29 * SUPERSAMPLE), text, font=font, fill=WHITE, anchor="mm")


def getting_around(draw, colour):
    """A controller, its D-pad and a button cut out in the tile's colour."""
    draw.rounded_rectangle(at(10, 20, 46, 40), radius=9 * SUPERSAMPLE, fill=WHITE)
    draw.ellipse(at(13, 28, 27, 44), fill=WHITE)
    draw.ellipse(at(29, 28, 43, 44), fill=WHITE)
    draw.line(at(16, 29, 22, 29), fill=colour, width=2 * SUPERSAMPLE)
    draw.line(at(19, 26, 19, 32), fill=colour, width=2 * SUPERSAMPLE)
    draw.ellipse(at(34, 26, 38, 30), fill=colour)


def arithmetic(draw, _colour):
    """A plus, a slash and a minus."""
    width = STROKE * SUPERSAMPLE
    draw.line(at(12, 22, 24, 22), fill=WHITE, width=width)
    draw.line(at(18, 16, 18, 28), fill=WHITE, width=width)
    draw.line(at(32, 36, 44, 36), fill=WHITE, width=width)
    draw.line(at(36, 14, 22, 44), fill=WHITE, width=3 * SUPERSAMPLE)


def choosing(draw, _colour):
    """A path forking two ways."""
    width = STROKE * SUPERSAMPLE
    draw.line(at(28, 46, 28, 30), fill=WHITE, width=width)
    draw.line(at(28, 30, 16, 16), fill=WHITE, width=width)
    draw.line(at(28, 30, 40, 16), fill=WHITE, width=width)
    draw.polygon(at(10, 10, 21, 12, 13, 20), fill=WHITE)
    draw.polygon(at(46, 10, 35, 12, 43, 20), fill=WHITE)


def loops(draw, _colour):
    """An arrow going round."""
    draw.arc(at(13, 13, 43, 43), start=-60, end=250, fill=WHITE, width=STROKE * SUPERSAMPLE)
    draw.polygon(at(36, 9, 46, 19, 33, 21), fill=WHITE)


# A chip's pins, down each side, on the 56 grid.
PINS = (18, 25, 32, 38)
PIN_WIDTH = 2


def hardware(draw, _):
    """An LED: its dome, its rim, and its two legs, the longer for the anode."""
    draw.ellipse(at(17, 8, 39, 30), fill=WHITE)
    draw.rectangle(at(17, 19, 39, 36), fill=WHITE)
    draw.rectangle(at(13, 34, 43, 39), fill=WHITE)
    draw.line(at(23, 39, 23, 50), fill=WHITE, width=LEG_WIDTH * SUPERSAMPLE)
    draw.line(at(33, 39, 33, 46), fill=WHITE, width=LEG_WIDTH * SUPERSAMPLE)


def races(draw, _):
    """Two paths crossing, each ending in an arrowhead: two threads at once."""
    draw.line(at(12, 14, 44, 42), fill=WHITE, width=RACE_WIDTH * SUPERSAMPLE)
    draw.line(at(12, 42, 44, 14), fill=WHITE, width=RACE_WIDTH * SUPERSAMPLE)
    draw.polygon(at(46, 44, 36, 43, 45, 34), fill=WHITE)
    draw.polygon(at(46, 12, 36, 13, 45, 22), fill=WHITE)


def memory(draw, colour, dots=1):
    """A chip, with pins down each side and a dot on it in the tile's colour, or two for the
    second memory set."""
    draw.rounded_rectangle(at(16, 14, 40, 42), radius=3 * SUPERSAMPLE, fill=WHITE)
    for y in PINS:
        draw.line(at(10, y, 16, y), fill=WHITE, width=PIN_WIDTH * SUPERSAMPLE)
        draw.line(at(40, y, 46, y), fill=WHITE, width=PIN_WIDTH * SUPERSAMPLE)
    for dot in range(dots):
        middle = 28 if dots == 1 else 23 + dot * 10
        draw.ellipse(at(middle - 3, 25, middle + 3, 31), fill=colour)


SYMBOLS = {
    "getting-around": getting_around,
    "numbers": lambda draw, _: letters(draw, "0x", LETTERS_SIZE),
    "arithmetic": arithmetic,
    "bits": lambda draw, _: letters(draw, "01", LETTERS_SIZE),
    "choosing": choosing,
    "loops": loops,
    "memory": memory,
    "memory-2": lambda draw, colour: memory(draw, colour, dots=2),
    "functions": lambda draw, _: letters(draw, "f()", CALL_SIZE),
    "races": races,
    "hardware": hardware,
}
assert SYMBOLS.keys() == SETS.keys()


def tile(name):
    """A set's tile: its colour, raised, with its symbol in white."""
    colour = SETS[name]
    shade = tuple(channel * TILE_SHADE_TENTHS // 10 for channel in colour)

    def draw_tile(draw):
        draw.rounded_rectangle(at(2, 2, 54, 54), radius=12 * SUPERSAMPLE, fill=RIM)
        draw.rounded_rectangle(at(5, 5, 51, 51), radius=10 * SUPERSAMPLE, fill=shade)
        draw.rounded_rectangle(at(5, 5, 51, 48), radius=10 * SUPERSAMPLE, fill=colour)
        SYMBOLS[name](draw, colour)
    return draw_tile


ICONS = {"lesson": bubble, "coding": prompt, "hands": switch, "new": dot, "passed": star, "known": check, **{f"set-{name}": tile(name) for name in SETS}}


def pixels(drawer):
    """The icon's pixels, each a colour, or None where there's nothing."""
    image, draw = canvas()
    drawer(draw)
    small = image.resize((SIZE, SIZE), Image.BOX)
    found = []
    data = small.tobytes()
    for start in range(0, len(data), CHANNELS):
        red, green, blue, alpha = data[start:start + CHANNELS]
        cover = alpha / 255
        if cover < COVERED:
            found.append(None)
            continue
        found.append(tuple(round(channel * cover + rim * (1 - cover)) for channel, rim in zip((red, green, blue), RIM)))
    return fewer_colours(found)


def fewer_colours(found):
    """The same, with at most `MOST_COLOURS` colours, merging the closest."""
    if len({pixel for pixel in found if pixel}) <= MOST_COLOURS:
        return found
    drawn = [pixel or RIM for pixel in found]
    image = Image.new("RGB", (SIZE, SIZE))
    image.putdata(drawn)
    reduced = image.quantize(colors=MOST_COLOURS).convert("RGB").tobytes()
    return [tuple(reduced[place * 3:place * 3 + 3]) if old else None for place, old in enumerate(found)]


def main():
    OUTPUT.mkdir(exist_ok=True)
    for name, drawer in ICONS.items():
        found = pixels(drawer)
        data = make_buttons.encode(found, SIZE)
        (OUTPUT / f"{name}.bin").write_bytes(data)
        print(f"{name}.bin: {len(data)} bytes")
        for directory in sys.argv[1:]:
            image = Image.new("RGBA", (SIZE, SIZE))
            image.putdata([pixel + (255,) if pixel else (0, 0, 0, 0) for pixel in found])
            image.save(f"{directory}/{name}.png")


if __name__ == "__main__":
    main()
