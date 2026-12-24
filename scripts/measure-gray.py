#!/usr/bin/env python3
"""Count intermediate-gray (AA fringe) pixels in label regions.

Aliased 1-bit text on a flat background produces only the background
and foreground colors in a label region; grayscale AA adds blended
intermediate values. Usage:

  measure-gray.py IMAGE name:x,y,w,h [name:x,y,w,h ...]

A pixel counts as intermediate when it is neutral (r==g==b) and its
value is not one of the classic palette grays (#000000, #808080,
#c0c0c0, #dfdfdf, #ffffff), which legitimately appear as text,
bevels, and backgrounds.
"""
import sys
from collections import Counter

from PIL import Image

PALETTE_GRAYS = {0x00, 0x80, 0xC0, 0xDF, 0xFF}


def measure(img, box):
    x, y, w, h = box
    colors = Counter()
    for yy in range(y, y + h):
        for xx in range(x, x + w):
            colors[img.getpixel((xx, yy))[:3]] += 1
    neutral = {c[0]: n for c, n in colors.items() if c[0] == c[1] == c[2]}
    fringe = {v: n for v, n in neutral.items() if v not in PALETTE_GRAYS}
    return colors, sum(fringe.values()), sorted(fringe.items())


def main():
    path, specs = sys.argv[1], sys.argv[2:]
    img = Image.open(path).convert("RGB")
    print(f"{path} {img.size[0]}x{img.size[1]}")
    total = 0
    for spec in specs:
        name, coords = spec.split(":")
        box = tuple(int(v) for v in coords.split(","))
        colors, fringe, values = measure(img, box)
        total += fringe
        top = ", ".join(
            "#%02x%02x%02x:%d" % (*c, n) for c, n in colors.most_common(4)
        )
        print(f"  {name} {box}: fringe={fringe} distinct={len(colors)} [{top}]")
        if values:
            print(f"    intermediate values: {values}")
    print(f"  TOTAL fringe: {total}")


if __name__ == "__main__":
    main()
