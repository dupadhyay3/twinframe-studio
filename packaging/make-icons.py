#!/usr/bin/env python3
"""Draws the icon of the app: a wide and a tall frame on violet. Needs Pillow.

The results are in Git, so this only runs again when the drawing changes.
"""

import struct
from pathlib import Path

from PIL import Image, ImageDraw

FOLDER = Path(__file__).parent
SIZE = 1024
SCALE = 4  # Drawn larger, for smooth edges.
TOP, BOTTOM = (124, 115, 255), (74, 58, 214)
WHITE = (255, 255, 255, 255)


def draw(margin: int, simple: bool = False) -> Image.Image:
    """`margin` is the empty border. A `simple` one has thicker lines."""
    full = SIZE * SCALE
    gradient = Image.new("RGBA", (1, full))
    for y in range(full):
        part = y / (full - 1)
        colour = tuple(round(a + (b - a) * part) for a, b in zip(TOP, BOTTOM))
        gradient.putpixel((0, y), (*colour, 255))
    gradient = gradient.resize((full, full))

    inner = SIZE - 2 * margin

    def box(left: float, top: float, right: float, bottom: float) -> list[float]:
        return [(margin + inner * side) * SCALE for side in (left, top, right, bottom)]

    def length(part: float) -> int:
        return round(inner * part * SCALE)

    mask = Image.new("L", (full, full), 0)
    ImageDraw.Draw(mask).rounded_rectangle(box(0, 0, 1, 1), length(0.225), fill=255)
    icon = Image.new("RGBA", (full, full), (0, 0, 0, 0))
    icon.paste(gradient, mask=mask)

    line = 0.085 if simple else 0.055
    pen = ImageDraw.Draw(icon)
    pen.rounded_rectangle(
        box(0.14, 0.25, 0.80, 0.63), length(0.07), outline=WHITE, width=length(line)
    )
    # The tall frame is in front, with a gap around it.
    gap = Image.new("L", (full, full), 0)
    ImageDraw.Draw(gap).rounded_rectangle(
        box(0.535, 0.315, 0.905, 0.855), length(0.10), fill=255
    )
    icon.paste(gradient, mask=gap)
    pen.rounded_rectangle(box(0.585, 0.365, 0.855, 0.805), length(0.06), fill=WHITE)
    return icon.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def windows_icon(pictures: list[Image.Image]) -> bytes:
    """Plain bitmaps, which every resource compiler reads. Pillow leaves out
    the mask that must follow each bitmap."""
    bitmaps = []
    for picture in pictures:
        size = picture.width
        header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
        colours = picture.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA")
        # The colours hold the transparency, so the mask hides nothing.
        mask = bytes((size + 31) // 32 * 4 * size)
        bitmaps.append(header + colours + mask)
    entries = b""
    offset = 6 + 16 * len(bitmaps)
    for picture, bitmap in zip(pictures, bitmaps):
        size = picture.width % 256  # 0 means 256.
        entries += struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(bitmap), offset)
        offset += len(bitmap)
    return struct.pack("<HHH", 0, 1, len(bitmaps)) + entries + b"".join(bitmaps)


def main() -> None:
    # macOS icons have an empty border, Windows icons do not.
    draw(100).save(FOLDER / "icon.icns")
    normal, small = draw(0), draw(0, simple=True)
    sizes = [256, 64, 48, 32, 24, 16]
    pictures = [
        (small if size <= 32 else normal).resize((size, size), Image.Resampling.LANCZOS)
        for size in sizes
    ]
    (FOLDER / "icon.ico").write_bytes(windows_icon(pictures))
    pictures[0].save(FOLDER / "icon.png", optimize=True)


if __name__ == "__main__":
    main()
