#!/usr/bin/env python3
"""Makes the browser tab's icon for both pages, the one `cargo server` serves (`web/`) and
the one the Pi serves itself (`web/pi/`), from the logo in `kernel/image/logo.png`, which the
kernel's own logo and the menu's pointer are made from too. Needs ImageMagick.

The logo is taller than wide, and an icon is square, so it's centred on a clear square.
"""
import subprocess
from pathlib import Path

NEXT = Path(__file__).resolve().parent.parent
SOURCE = NEXT.parent / "kernel/image/logo.png"
OUTPUTS = [NEXT / "web/favicon.png", NEXT / "web/pi/favicon.png"]
# Browsers scale it down for a tab, and up to this for a bookmark or a home screen.
SIZE_PIXELS = 128


def main():
    for output in OUTPUTS:
        square = f"{SIZE_PIXELS}x{SIZE_PIXELS}"
        subprocess.run(
            ["magick", SOURCE, "-resize", square, "-background", "none", "-gravity", "center", "-extent", square, "-strip", output],
            check=True,
        )
        print(f"make-favicon: wrote {output.relative_to(NEXT)}")


main()
