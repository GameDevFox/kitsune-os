#!/usr/bin/env python3
"""Makes Aki's face layers, her eyes, mouths and ears, and her other poses, from the
Godot scene's art.

Usage: make-face.py AKI_DIRECTORY

AKI_DIRECTORY is the Godot project's `aki` folder, with `aki.tscn`, `eyes/`, `mouths/` and
`poses/` in it, which isn't in this repo.

The sprites in its `eyes` and `mouths` are slightly see-through, and the
glasses, `aki_glasses.png`, are a see-through overlay, so none can be drawn as it is: the
kernel skips any pixel that isn't solid. So each layer here is her base image with those
composited on top, cut out to one box for all the eyes and another for all the mouths, so
any of a kind can replace any other. The eyes come with and without glasses. The base
already shows open eyes, so that layer is the base itself, and matches the rest of her.

Positions come from `aki.tscn`, where sprites are centered, less where the repo's base was
cropped from the pose, (116, 47). The Godot scene chooses eyes and mouth independently, and
so does the kernel.
"""
import subprocess
import sys
from pathlib import Path

NEXT = Path(__file__).resolve().parent.parent
# The base is the frozen C project's, which this only reads. The layers are this one's own.
BASE = NEXT.parent / "kernel/image/aki/base.png"
AKI = NEXT / "images/aki"

# The eye sprites' top left in the repo's base: the Eyes node at (420, 180), less the crop.
EYES_LEFT, EYES_TOP = 304, 133
EYES_WIDTH, EYES_HEIGHT = 160, 80
# The mouth sprites': the Mouths node at (482, 262), less the crop.
MOUTH_LEFT, MOUTH_TOP = 366, 215
MOUTH_WIDTH, MOUTH_HEIGHT = 40, 34
# The glasses' top left: centered at (498, 239) and 300x300, less the crop.
GLASSES_LEFT, GLASSES_TOP = 232, 42
# The cat ears' sprite: centered at (490, 95) and 400x400, less the crop, so it starts well
# above the base, and the part of it they cover, which reaches 21 rows above.
EARS_SPRITE_LEFT, EARS_SPRITE_TOP = 174, -152
EARS_LEFT, EARS_TOP = 269, -21
EARS_WIDTH, EARS_HEIGHT = 218, 112

# Each layer's name, and its Godot sprite, or None to keep the base's own.
EYES = [
    ("open", None),
    ("half", "semi_open.png"),
    ("closed", "closed.png"),
    ("happy", "happy.png"),
    ("sparkle", "sparkle.png"),
    ("embarrassed", "embarrassed.png"),
    ("angry", "angry.png"),
]
MOUTHS = [
    ("closed", "closed.png"),
    ("half", "semi_open.png"),
    ("open", "open.png"),
    ("smile", "smile.png"),
    ("large-smile", "large_smile.png"),
    ("grin", "grin.png"),
    ("pout", "pout.png"),
    ("angry", "angry.png"),
]


def write(output, overlays, box):
    """Writes the base with `overlays`, each a sprite and its top left, on top, cut to `box`."""
    left, top, width, height = box
    command = ["magick", str(BASE)]
    for sprite, (x, y) in overlays:
        command += [str(sprite), "-geometry", f"+{x}+{y}", "-composite"]
    # No timestamps, so making the same layer again gives the same file.
    command += ["-crop", f"{width}x{height}+{left}+{top}", "+repage", "-alpha", "off", "-define", "png:exclude-chunks=date,time", str(output)]
    subprocess.run(command, check=True)
    print(f"wrote {output.relative_to(NEXT)}")


def make(rouge):
    glasses = (rouge / "aki_glasses.png", (GLASSES_LEFT, GLASSES_TOP))
    eyes_box = (EYES_LEFT, EYES_TOP, EYES_WIDTH, EYES_HEIGHT)
    for name, sprite in EYES:
        overlays = [(rouge / "eyes" / sprite, (EYES_LEFT, EYES_TOP))] if sprite else []
        write(AKI / f"eyes-{name}.png", overlays, eyes_box)
        write(AKI / f"eyes-{name}-glasses.png", overlays + [glasses], eyes_box)
    for name, sprite in MOUTHS:
        write(AKI / f"mouth-{name}.png", [(rouge / "mouths" / sprite, (MOUTH_LEFT, MOUTH_TOP))], (MOUTH_LEFT, MOUTH_TOP, MOUTH_WIDTH, MOUTH_HEIGHT))


# Her other poses, as the Godot scene names them, and the repo's names. The base is the
# gesture pose, cropped at (116, 47); the others fit the same crop.
POSES = [("pointing", "pointing.png"), ("joined-hands", "joined_hands.png"), ("relaxed-hands", "relaxed_hands.png")]
POSE_CROP = (116, 47)


def make_poses(rouge):
    """Her other poses, cropped as the base was. Their faces match the base's, but for a few
    pixels in the mouth's box, so the base's are copied there, and every face layer fits."""
    width, height = (int(value) for value in subprocess.run(["magick", "identify", "-format", "%w %h", str(BASE)], capture_output=True, text=True, check=True).stdout.split())
    left, top = POSE_CROP
    for name, sprite in POSES:
        output = AKI / f"pose-{name}.png"
        subprocess.run([
            "magick", str(rouge / "poses" / sprite), "-crop", f"{width}x{height}+{left}+{top}", "+repage",
            "(", str(BASE), "-crop", f"{MOUTH_WIDTH}x{MOUTH_HEIGHT}+{MOUTH_LEFT}+{MOUTH_TOP}", "+repage", ")",
            "-geometry", f"+{MOUTH_LEFT}+{MOUTH_TOP}", "-compose", "Copy", "-composite",
            "-define", "png:exclude-chunks=date,time", str(output),
        ], check=True)
        print(f"wrote {output.relative_to(NEXT)}")


def make_ears(rouge):
    """The ears over her base, cut to the part they cover. Above and beside her, where the
    base has nothing, their soft edges are blended with black, the screen behind her, so
    they stay smooth, and what's neither ear nor Aki is left out, so nothing is covered."""
    above = -EARS_TOP
    base_width = int(subprocess.run(["magick", "identify", "-format", "%w", str(BASE)], capture_output=True, text=True, check=True).stdout)
    base_height = int(subprocess.run(["magick", "identify", "-format", "%h", str(BASE)], capture_output=True, text=True, check=True).stdout)
    output = AKI / "ears.png"
    composited = subprocess.run([
        "magick", "-size", f"{base_width}x{base_height + above}", "xc:none",
        str(BASE), "-geometry", f"+0+{above}", "-composite",
        str(rouge / "cat_ears.png"), "-geometry", f"+{EARS_SPRITE_LEFT}{EARS_SPRITE_TOP + above:+d}", "-composite",
        "-crop", f"{EARS_WIDTH}x{EARS_HEIGHT}+{EARS_LEFT}+0", "+repage", "-depth", "8", "rgba:-",
    ], capture_output=True, check=True).stdout
    pixels = bytearray()
    for at in range(0, len(composited), 4):
        red, green, blue, alpha = composited[at:at + 4]
        # Onto black, and solid, wherever anything is there; otherwise left out.
        pixels += bytes([red * alpha // 255, green * alpha // 255, blue * alpha // 255, 255]) if alpha else bytes(4)
    subprocess.run(
        ["magick", "-size", f"{EARS_WIDTH}x{EARS_HEIGHT}", "-depth", "8", "rgba:-", "-define", "png:exclude-chunks=date,time", str(output)],
        input=bytes(pixels), check=True,
    )
    print(f"wrote {output.relative_to(NEXT)}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    rouge = Path(sys.argv[1])
    make(rouge)
    make_ears(rouge)
    make_poses(rouge)
