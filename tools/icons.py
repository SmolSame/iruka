"""Makes the packaged icons from assets/icon/: assets/logo.png (the README, notifications),
assets/icon/<size>.png (Linux menus) and assets/streamtube.ico (Windows).

    python tools/icons.py        (needs Pillow and rsvg-convert)

Up to 32 pixels the small drawing is used: a bigger eye, a wider pale side, no shadow.
"""
import io
import subprocess
from pathlib import Path
from PIL import Image

ASSETS = Path(__file__).resolve().parent.parent / "assets"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def draw(size):
    svg = ASSETS / "icon" / ("day-small.svg" if size <= 32 else "day.svg")
    png = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(svg)], capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


images = [draw(s) for s in SIZES]
images[-1].save(ASSETS / "logo.png", optimize=True)
for size in (32, 48, 64, 128):
    images[SIZES.index(size)].save(ASSETS / "icon" / f"{size}.png", optimize=True)
images[-1].save(ASSETS / "streamtube.ico", sizes=[(s, s) for s in SIZES], append_images=images[:-1])
