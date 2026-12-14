#!/usr/bin/env python3
"""Builds the image region, and the full image for the SD card.

Usage: make-assets.py KERNEL_IMAGE OUTPUT_IMAGE

Images live at a fixed place in RAM, after the kernel, so `cargo pi` can replace
the kernel without touching them. Each image has a fixed slot with spare room, so
a slightly bigger version doesn't move the others. Slot order must match the
indexes in `kernel/src/assets.rs`.

Region layout, little-endian:
  8 bytes   the magic bytes below
  4 bytes   number of slots
  per slot  4 bytes offset from the region's start, 4 bytes length

After the images, a slot holds a sound clip rather than an image, in `tools/voice.py`'s
form, empty on a machine with no `voice.local.json`. The last holds the page the Pi serves
itself, `web/pi/`, as a bundle of files in the form `network/src/bundle.rs` describes.

Each image:
  2 bytes width, 2 bytes height
  1 byte index size: 0 for full-color pixels, or 1 or 2 for palette indexes
  2 bytes palette count, then count x 3 bytes of red, green, blue
  run-length packets of "symbols", a symbol being one pixel or one index:
    1-254, symbol                    A run of identical symbols
    0xFF, length (0 means 256), ...  That many raw symbols
A full-color pixel is 4 bytes: red, green, blue, alpha, and is skipped unless fully
solid. Index 0 means skip this pixel, and index N means palette entry N - 1.
"""
import importlib.util
import struct
import subprocess
import sys
from collections import Counter, namedtuple
from pathlib import Path

# `check_images.py` loads this file by its path, which doesn't make its neighbors importable.
SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import pc98

NEXT = SCRIPTS.parent
# The frozen C project's images, which this only reads. A source that's a full path, as
# `OWN_IMAGES` gives, is taken from there instead.
IMAGES = NEXT.parent / "kernel/image"
OWN_IMAGES = NEXT / "images"
CACHE = NEXT / "target/assets.bin"


def load_voice():
    spec = importlib.util.spec_from_file_location("voice", NEXT / "tools/voice.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


voice = load_voice()

# Change this when the format changes, so a kernel can't misread older images.
MAGIC = b"KITSASS2"
KILOBYTE = 1024
MEGABYTE = 1024 * KILOBYTE

# Must match the kernel's link address, and ASSETS_BASE and ASSETS_SIZE in `board/raspi4/mod.rs`.
KERNEL_ADDRESS = 0x80000
ASSETS_ADDRESS = 0x400000
# The region must stay below 0x1000000, which something overwrites during boot.
ASSETS_LIMIT = 12 * MEGABYTE

# Slots start on 4 KB boundaries: whole blocks of the card, as the kernel reads them.
SLOT_ALIGNMENT = 4 * KILOBYTE
TABLE_SPACE = 64 * KILOBYTE

# Aki's look, given the picture's position in her base image, and how many pixels
# wide each dot is. A dot wider than 1 is stored as that many ordinary pixels, which
# costs storage but needs nothing from the decoder.
Pc98 = namedtuple("Pc98", "left top scale", defaults=(1,))
AKI_BASE = "aki/base.png"
BIG_DOT_ROOM = 512 * KILOBYTE

# Where her layers go in her base image: the mouth's top left, and the eyes', which
# `scripts/make-face.py` cuts out.
MOUTH = (366, 215)
EYES = (304, 133)
# The ears reach above her base image.
EARS = (269, -21)
# Her mouths and eyes, in the order the kernel numbers them: `MOUTH_` and `EYES_` in
# `kernel/src/pictures.rs`. The first three of each are her usual face, talking and
# blinking, and the rest are expressions.
MOUTH_LAYERS = ["closed", "half", "open", "smile", "large-smile", "grin", "pout", "angry"]
EYE_LAYERS = ["open", "half", "closed", "happy", "sparkle", "embarrassed", "angry"]
USUAL = 3
# Each version's layers, in the order the kernel numbers them from the version's own slot,
# `MOUTHS`, `EYES` and `EARS` in `kernel/src/assets.rs`: the layer's name, its picture,
# where it goes, and whether it's an extra, an expression or the ears, which only some
# versions have.
AKI_LAYERS = [
    *[(f"mouth-{name}", OWN_IMAGES / f"aki/mouth-{name}.png", MOUTH, index >= USUAL) for index, name in enumerate(MOUTH_LAYERS)],
    *[(f"eyes-{name}", OWN_IMAGES / f"aki/eyes-{name}.png", EYES, index >= USUAL) for index, name in enumerate(EYE_LAYERS)],
    *[(f"eyes-{name}-glasses", OWN_IMAGES / f"aki/eyes-{name}-glasses.png", EYES, index >= USUAL) for index, name in enumerate(EYE_LAYERS)],
    ("ears", OWN_IMAGES / "aki/ears.png", EARS, True),
]
# Her other poses, whole bodies, after her layers: `POSES` in `kernel/src/assets.rs`, in
# this order. Only the original has them, the user's choice, as each is about 1.5 MB.
POSE_LAYERS = ["pointing", "joined-hands", "relaxed-hands"]


def aki_version(name, room, scale, extras, poses):
    """A version of Aki's slots: her body, then her layers, then her other poses, all in
    one look. A scale of None is the original, in full color. Without `extras` or `poses`,
    their slots are empty, so every version is numbered alike. Layers and poses take only
    the room they need."""
    def look(left, top):
        return None if scale is None else Pc98(left, top, scale)
    slots = [(name, AKI_BASE, room, look(0, 0))]
    for layer, source, place, extra in AKI_LAYERS:
        slots.append((f"{name}-{layer}", source if extras or not extra else None, None, look(*place)))
    for pose in POSE_LAYERS:
        slots.append((f"{name}-pose-{pose}", OWN_IMAGES / f"aki/pose-{pose}.png" if poses else None, None, look(0, 0)))
    return slots


# Name, source, room to reserve, and how to reduce its colors: palette sizes to go
# through in order, Pc98, or None for full color. The room leaves space for later versions,
# or None takes just what's needed. A source of None is an empty slot.
SLOTS = [
    ("logo", "logo.png", 128 * KILOBYTE, (16, 4)),
    *aki_version("aki", 1 * MEGABYTE, 1, extras=True, poses=False),
    *aki_version("aki-x2", BIG_DOT_ROOM, 2, extras=False, poses=False),
    *aki_version("aki-x4", BIG_DOT_ROOM, 4, extras=False, poses=False),
    *aki_version("aki-original", 1600 * KILOBYTE, None, extras=True, poses=True),
]

# After the images, a sound clip in `tools/voice.py`'s form: the line `voice.local.json`
# names, so it's on the card, or nothing if this machine has no such file. Its slot is
# `VOICE` in `kernel/src/assets.rs`. This much is over 5 s.
VOICE_SLOT = len(SLOTS)
VOICE_ROOM = 512 * KILOBYTE
# Then the page the kernel serves over HTTP, every file under `web/pi/`, bundled as
# `network/src/bundle.rs` describes. Its slot is `WEB` in `kernel/src/assets.rs`.
WEB_SLOT = VOICE_SLOT + 1
WEB_ROOM = 512 * KILOBYTE
WEB_PAGE = NEXT / "web/pi"
# Then the menu's pointer: the logo at a quarter of its width and height, 42x64, the
# user's choice on 2026-12-08 after half, made here rather than kept as a second file. It's flattened onto black, the
# menu's background, so its thin white outline survives the shrinking, then reduced to
# the logo's colors. Its slot is `POINTER` in `kernel/src/assets.rs`.
POINTER_SLOT = WEB_SLOT + 1
POINTER_SCALE = "25%"
POINTER_REDUCTION = (16, 4)
BUNDLE_MAGIC = b"KITFILES"
# The table's words, and where a slot's length sits in its entry.
WORD_BYTES = 4
ENTRY_BYTES = 2 * WORD_BYTES
LENGTH_AT = WORD_BYTES

ESCAPE = 0xFF
MAX_RUN = 254
MAX_RAW = 256
PIXEL_BYTES = 4
FULL_COLOR = 0
SOLID = 255
# Pixels this opaque or more are made solid, in their own color, and the rest clear, as
# `aki/base.png`'s edges already are: the poses' outlines are drawn half-transparent, so
# skipping those left gaps where her lines should be. 8 of 255, which is what base.png's
# own edges were cut at.
SOLID_FROM = ["-channel", "A", "-threshold", "3%", "+channel"]
# The bytes a run costs when it interrupts raw data: its count, plus a new raw header.
RUN_OVERHEAD = 3


def worth_a_run(length, symbol_size):
    """Whether a repeat is smaller as a run than left inside raw data."""
    return length * symbol_size > symbol_size + RUN_OVERHEAD


def encode_symbols(pixels):
    """Run-length encodes a list of equally sized symbols."""
    symbol_size = len(pixels[0])
    output = bytearray()
    pending = []

    def flush():
        for start in range(0, len(pending), MAX_RAW):
            chunk = pending[start:start + MAX_RAW]
            output.append(ESCAPE)
            output.append(len(chunk) % MAX_RAW)
            output.extend(b"".join(chunk))
        pending.clear()

    index = 0
    while index < len(pixels):
        pixel = pixels[index]
        end = index + 1
        while end < len(pixels) and end - index < MAX_RUN and pixels[end] == pixel:
            end += 1
        length = end - index
        if worth_a_run(length, symbol_size):
            flush()
            output.append(length)
            output.extend(pixel)
        else:
            pending.extend([pixel] * length)
        index = end
    flush()
    return bytes(output)


def decode_symbols(data, symbol_size):
    """Reverses `encode_symbols`, so that the encoder can be checked."""
    output = bytearray()
    index = 0
    while index < len(data):
        first = data[index]
        if first == ESCAPE:
            length = data[index + 1] or MAX_RAW
            end = index + 2 + length * symbol_size
            output += data[index + 2:end]
            index = end
        else:
            output += data[index + 1:index + 1 + symbol_size] * first
            index += 1 + symbol_size
    return bytes(output)


def load_rgba(path, changes=()):
    """An image's width, height and RGBA bytes, after any of ImageMagick's `changes`."""
    size = subprocess.run(["magick", str(path), *changes, "-format", "%w %h", "info:"], capture_output=True, text=True, check=True)
    width, height = (int(value) for value in size.stdout.split())
    raw = subprocess.run(["magick", str(path), *changes, "-depth", "8", "rgba:-"], capture_output=True, check=True).stdout
    assert len(raw) == width * height * PIXEL_BYTES, path
    return width, height, raw


def nearest(color, choices):
    return min(choices, key=lambda choice: sum((a - b) ** 2 for a, b in zip(choice, color)))


def reduce_colors(raw, steps):
    """Returns the RGB color to draw for each pixel, or None to skip it.

    Reduces through each palette size in turn, keeping the image's most common
    colors. Going straight to 4 colors turned mid-gray edge pixels into orange,
    because in raw RGB math a mid-gray can be closer to a bright color than to
    black or white. Stepping through 16 colors first avoids that on the logo. It
    relies on what's in the top 16, so another image may need something better.
    """
    pixels = [raw[i:i + PIXEL_BYTES] for i in range(0, len(raw), PIXEL_BYTES)]
    solid = Counter(pixel[:3] for pixel in pixels if pixel[3] == SOLID)
    table = {color: color for color in solid}
    for size in steps:
        palette = [color for color, _ in solid.most_common(size)]
        table = {color: nearest(reduced, palette) for color, reduced in table.items()}
    return [table[pixel[:3]] if pixel[3] == SOLID else None for pixel in pixels]


def placed_colors(width, height, raw, reduction):
    """Returns a slot's left and top relative to its base, its width and height, and
    the RGB color to draw for each pixel, or None to skip it."""
    if reduction is None:
        pixels = (raw[i:i + PIXEL_BYTES] for i in range(0, len(raw), PIXEL_BYTES))
        return (0, 0, width, height), [pixel[:3] if pixel[3] == SOLID else None for pixel in pixels]
    if not isinstance(reduction, Pc98):
        return (0, 0, width, height), reduce_colors(raw, reduction)
    left, top, scale = reduction
    if scale == 1:
        return (left, top, width, height), pc98.render(width, height, raw, left, top)
    return pc98.render_blocks(load_rgba(IMAGES / AKI_BASE), (width, height, raw), left, top, scale)


def encode_image(width, height, raw, reduction):
    """Returns the image's bytes and size, checking that they decode back correctly."""
    if reduction is None:
        pixels = [raw[i:i + PIXEL_BYTES] for i in range(0, len(raw), PIXEL_BYTES)]
        encoded = encode_symbols(pixels)
        if decode_symbols(encoded, PIXEL_BYTES) != raw:
            raise SystemExit("encoding doesn't decode back to the original")
        return struct.pack("<HHBH", width, height, FULL_COLOR, 0) + encoded, width, height

    (_, _, width, height), colors = placed_colors(width, height, raw, reduction)
    palette = [color for color, _ in Counter(c for c in colors if c is not None).most_common()]
    index_of = {color: number + 1 for number, color in enumerate(palette)}
    index_of[None] = 0
    index_size = 1 if len(palette) < 256 else 2
    symbols = [index_of[color].to_bytes(index_size, "little") for color in colors]
    encoded = encode_symbols(symbols)
    if decode_symbols(encoded, index_size) != b"".join(symbols):
        raise SystemExit("encoding doesn't decode back to the original")
    header = struct.pack("<HHBH", width, height, index_size, len(palette))
    return header + b"".join(palette) + encoded, width, height


def bundle(directory):
    """Every file under `directory`, by its path from there, as `network/src/bundle.rs` reads."""
    files = sorted(path for path in directory.rglob("*") if path.is_file())
    names = ["/" + path.relative_to(directory).as_posix() for path in files]
    contents = [path.read_bytes() for path in files]
    table = sum(2 + len(name.encode()) + 2 * WORD_BYTES for name in names)
    out = BUNDLE_MAGIC + struct.pack("<I", len(files))
    offset = len(out) + table
    for name, data in zip(names, contents):
        out += struct.pack("<H", len(name.encode())) + name.encode() + struct.pack("<II", offset, len(data))
        offset += len(data)
    return out + b"".join(contents), len(files)


def align(value):
    return (value + SLOT_ALIGNMENT - 1) // SLOT_ALIGNMENT * SLOT_ALIGNMENT


def build_region():
    region = bytearray(TABLE_SPACE)
    entries = []
    offset = TABLE_SPACE

    def place(name, blob, room, size):
        nonlocal offset
        room = len(blob) if room is None else room
        if len(blob) > room:
            raise SystemExit(f"{name}: {len(blob)} bytes doesn't fit its {room}-byte slot")
        print(f"  {name:16} {size:9} {len(blob) // KILOBYTE:>5} KB of {room // KILOBYTE} KB, at {ASSETS_ADDRESS + offset:#x}")
        entries.append((offset, len(blob)))
        region.extend(bytes(offset - len(region)))
        region.extend(blob)
        offset = align(offset + room)

    for name, source, room, reduction in SLOTS:
        if source is None:
            place(name, b"", 0, "empty")
            continue
        width, height, raw = load_rgba(IMAGES / source, SOLID_FROM)
        blob, width, height = encode_image(width, height, raw, reduction)
        place(name, blob, room, f"{width:>4}x{height:<4}")
    line, clip, _ = voice.card_clip()
    seconds = (len(clip) - voice.HEADER_BYTES) / voice.SAMPLE_BYTES / voice.SAMPLE_RATE if clip else 0
    place("voice", clip, VOICE_ROOM, f"{seconds:4.2f} s" if clip else "none")
    if line:
        print(f"  (the voice is {line}, from {voice.SETTINGS.name})")
    page, files = bundle(WEB_PAGE)
    place("web page", page, WEB_ROOM, f"{files:>4} files")
    assert len(entries) == POINTER_SLOT, "the pointer's slot moved: change POINTER in kernel/src/assets.rs too"
    width, height, raw = load_rgba(IMAGES / "logo.png", ["-background", "black", "-alpha", "remove", "-resize", POINTER_SCALE])
    blob, width, height = encode_image(width, height, raw, POINTER_REDUCTION)
    place("pointer", blob, None, f"{width:>4}x{height:<4}")

    table = MAGIC + struct.pack("<I", len(entries))
    for entry in entries:
        table += struct.pack("<II", *entry)
    assert len(table) <= TABLE_SPACE
    region[:len(table)] = table

    if ASSETS_ADDRESS + offset > ASSETS_ADDRESS + ASSETS_LIMIT:
        raise SystemExit(f"slots need {offset} bytes, past the {ASSETS_LIMIT}-byte limit")
    return bytes(region)


def cached_voice_bytes():
    cache = CACHE.read_bytes()
    entry = len(MAGIC) + WORD_BYTES + VOICE_SLOT * ENTRY_BYTES + LENGTH_AT
    if cache[:len(MAGIC)] != MAGIC or len(cache) < entry + WORD_BYTES:
        return None
    return struct.unpack_from("<I", cache, entry)[0]


def cached_web_files():
    cache = CACHE.read_bytes()
    entry = len(MAGIC) + WORD_BYTES + WEB_SLOT * ENTRY_BYTES
    if len(cache) < entry + ENTRY_BYTES:
        return None
    offset, length = struct.unpack_from("<II", cache, entry)
    page = cache[offset:offset + length]
    if page[:len(BUNDLE_MAGIC)] != BUNDLE_MAGIC:
        return None
    return struct.unpack_from("<I", page, len(BUNDLE_MAGIC))[0]


def sources_changed():
    if not CACHE.exists():
        return True
    built = CACHE.stat().st_mtime
    sources = [Path(__file__), SCRIPTS / "pc98.py", NEXT / "tools/voice.py"]
    sources += [IMAGES / slot[1] for slot in SLOTS if slot[1] is not None]
    page_files = [path for path in WEB_PAGE.rglob("*") if path.is_file()]
    sources += page_files
    # A file taken away changes nothing's time, so compare how many were bundled.
    if cached_web_files() != len(page_files):
        return True
    if voice.SETTINGS.exists():
        sources += voice.sources(voice.settings())
    # Making or removing the settings changes nothing's time, so compare what was built.
    cached = cached_voice_bytes()
    if cached is None or (cached > 0) != voice.SETTINGS.exists():
        return True
    return any(path.stat().st_mtime > built for path in sources)


def main():
    kernel_path, output_path = Path(sys.argv[1]), Path(sys.argv[2])
    if sources_changed():
        print("encoding images:")
        CACHE.write_bytes(build_region())

    kernel = kernel_path.read_bytes()
    room = ASSETS_ADDRESS - KERNEL_ADDRESS
    if len(kernel) > room:
        raise SystemExit(f"the kernel is {len(kernel)} bytes, but only {room} fit before the images")
    output_path.write_bytes(kernel + bytes(room - len(kernel)) + CACHE.read_bytes())


if __name__ == "__main__":
    main()
