#!/usr/bin/env python3
"""Pixel-measure a gallery capture against docs/metrics.md expectations.

Samples scan lines / points and reports exact colors and edge positions.
Usage: measure.py captures/gallery.png [--scale 1]
"""
import sys
from PIL import Image

def hexof(px):
    return "#%02x%02x%02x" % px[:3]

def runs(img, y, x0=0, x1=None):
    """Color runs along a horizontal scan line."""
    w, _ = img.size
    x1 = w if x1 is None else x1
    out, start, prev = [], x0, None
    for x in range(x0, x1):
        c = hexof(img.getpixel((x, y)))
        if prev is None:
            start, prev = x, c
        elif c != prev:
            out.append((start, x - 1, prev))
            start, prev = x, c
    out.append((start, x1 - 1, prev))
    return [(a, b, c) for a, b, c in out if b - a >= 0]

def vruns(img, x, y0=0, y1=None):
    h = img.size[1] if y1 is None else y1
    out, start, prev = [], y0, None
    for y in range(y0, h):
        c = hexof(img.getpixel((x, y)))
        if prev is None:
            start, prev = y, c
        elif c != prev:
            out.append((start, y - 1, prev))
            start, prev = y, c
    out.append((start, h - 1, prev))
    return out

def main():
    path = sys.argv[1]
    img = Image.open(path).convert("RGB")
    print(f"size: {img.size[0]}x{img.size[1]}")
    # Corner / desktop / frame colors
    for name, (x, y) in {
        "top-left": (0, 0), "top-right": (img.size[0] - 1, 0),
        "bottom-left": (0, img.size[1] - 1),
    }.items():
        print(f"{name} ({x},{y}): {hexof(img.getpixel((x, y)))}")
    # Vertical scan through the middle: report long runs (bands)
    x = img.size[0] // 2
    print(f"vertical runs at x={x} (runs >=3px):")
    for a, b, c in vruns(img, x):
        if b - a + 1 >= 3:
            print(f"  y {a}..{b} ({b-a+1}px) {c}")
    # Horizontal scan near top (title bar area guesses)
    for y in (4, 8, 12, 20, 30, 40):
        if y < img.size[1]:
            long = [(a, b, c) for a, b, c in runs(img, y) if b - a + 1 >= 8]
            print(f"horizontal runs y={y}: " +
                  ", ".join(f"x{a}..{b} {c}" for a, b, c in long[:8]))

if __name__ == "__main__":
    main()
