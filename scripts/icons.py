#!/usr/bin/env python3
"""Makes every icon of Talx from src-tauri/icons/source-logo.png.

    pip install pillow && python3 scripts/icons.py      (on a Mac, for the .icns)
"""

import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "src-tauri" / "icons"
SMOOTH = Image.Resampling.LANCZOS

LIVE = (0xC0, 0x36, 0x2C)  # --dye in tokens.css
PAPER = (0xFF, 0xFF, 0xFF)  # --lift
COPPER = (0xC0, 0x7A, 0x34)  # the logo, a little deeper so it holds at this size
BLACK = (0, 0, 0)


def tile(size: int, radius: float) -> Image.Image:
    """A rounded square, as a mask."""
    big = Image.new("L", (size * 4, size * 4), 0)
    ImageDraw.Draw(big).rounded_rectangle([0, 0, size * 4 - 1, size * 4 - 1], radius * 4, fill=255)
    return big.resize((size, size), SMOOTH)


def app_icon(source: Image.Image, content: int) -> Image.Image:
    """The logo on its white tile. macOS wants a margin around it (824 of 1024), Windows none."""
    face = source.resize((content, content), SMOOTH).convert("RGBA")
    face.putalpha(tile(content, content * 0.181))
    canvas = Image.new("RGBA", (1024, 1024))
    canvas.paste(face, ((1024 - content) // 2,) * 2, face)
    return canvas


def mark(source: Image.Image) -> Image.Image:
    """Only the copper line, as a mask cut to its edges: white paper has no saturation."""
    ink = source.convert("HSV").getchannel("S").point(lambda s: min(255, max(0, (s - 40) * 3)))
    return ink.crop(ink.point(lambda v: 255 if v > 128 else 0).getbbox())


def fitted(line: Image.Image, size: int, height: float, weight: int = 0) -> Image.Image:
    """The mark in the middle of a square. `weight` thickens it, for sizes where it would fade."""
    room = 4 * weight
    wide = Image.new("L", (line.width + room, line.height + room), 0)
    wide.paste(line, (room // 2, room // 2))
    if weight:
        wide = wide.filter(ImageFilter.MaxFilter(weight * 2 + 1))
    h = round(size * height)
    small = wide.resize((round(h * wide.width / wide.height), h), SMOOTH)
    square = Image.new("L", (size, size), 0)
    square.paste(small, ((size - small.width) // 2, (size - h) // 2))
    return square


def painted(shape: Image.Image, colour: tuple[int, int, int]) -> Image.Image:
    image = Image.new("RGBA", shape.size, colour)
    image.putalpha(shape)
    return image


def main() -> None:
    source = Image.open(ICONS / "source-logo.png").convert("RGB")

    mac, windows = app_icon(source, 824), app_icon(source, 1024)
    for name, size in [("icon", 1024), ("128x128@2x", 256), ("128x128", 128), ("32x32", 32)]:
        mac.resize((size, size), SMOOTH).save(ICONS / f"{name}.png")
    sizes = [(s, s) for s in (16, 24, 32, 48, 64, 128, 256)]
    windows.save(ICONS / "icon.ico", sizes=sizes)
    with tempfile.TemporaryDirectory() as folder:
        iconset = Path(folder) / "icon.iconset"
        iconset.mkdir()
        for size in (16, 32, 128, 256, 512):
            mac.resize((size, size), SMOOTH).save(iconset / f"icon_{size}x{size}.png")
            mac.resize((size * 2, size * 2), SMOOTH).save(iconset / f"icon_{size}x{size}@2x.png")
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", ICONS / "icon.icns"], check=True)

    line = mark(source)
    # Next to the name in the sidebar.
    painted(fitted(line, 96, 1), COPPER).save(ROOT / "src" / "app" / "mark.png")

    # macOS colours a template itself, so only its shape counts. Recording is the same mark cut out of
    # a full tile, which can be told apart without colour.
    tray = ICONS / "tray"
    painted(fitted(line, 36, 0.94, 5), BLACK).save(tray / "idle-template.png")
    full = Image.new("L", (36, 36), 0)
    full.paste(tile(34, 8), (1, 1))
    cut = ImageChops.subtract(full, fitted(line, 36, 0.78, 6))
    painted(cut, BLACK).save(tray / "recording-template.png")
    for name, ground, ink in [("idle", PAPER, COPPER), ("recording", LIVE, PAPER)]:
        icon = painted(tile(32, 7), ground)
        icon.alpha_composite(painted(fitted(line, 32, 0.8, 6), ink))
        icon.save(tray / f"{name}.png")


if __name__ == "__main__":
    main()
