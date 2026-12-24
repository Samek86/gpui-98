# Font: similar glyphs by default, aliased texture opt-in (2026-12-24)

The original requirement was an inner font identical to Windows 98,
including the bitmap texture — 1-bit glyph edges, no antialiasing.
That texture was achieved and pixel-measured (below), but on seeing
it the user judged the thresholded 11px glyphs too broken-up
("글자가 너무 깨지는데? 그냥 비슷한 폰트로 바꿔줘") and chose similar
fonts instead. So the **default is now grayscale antialiasing over
the classic font stack** — Tahoma for Latin, MS UI Gothic for
Japanese, Gulim for Korean, 11px, no subpixel color fringe — and the
1-bit aliased rendering is kept as an explicit opt-in
(`aliased-text` feature + `gpui_98::init_aliased`, gallery:
`GPUI98_ALIASED=1`).

What "identical" still claims, and what it no longer does:

- Identical: sizes/metrics, and on Windows the Japanese/Korean glyph
  shapes (the real MS UI Gothic / Gulim, by name from the system).
- Similar, not identical: Latin glyph shapes (Tahoma, not MS Sans
  Serif) and, in the default rendering, glyph edges — smooth
  grayscale instead of the original 1-bit bitmap texture.
- The opt-in aliased mode restores the measured 1-bit texture for
  anyone who wants it, broken-up stems and all.

## What Windows 98 actually used

- Latin UI: MS Sans Serif 8pt (11px), a bitmap font, no antialiasing.
  Bold variant for captions.
- Japanese UI: MS UI Gothic 9pt. Korean UI: Gulim 9pt.
- These are Microsoft fonts; they cannot be bundled or redistributed.

## The adopted path: patch GPUI's glyph rasterizer

Stock GPUI's `TextRenderingMode` offers only PlatformDefault /
Subpixel / Grayscale — no AA-off mode. But every platform backend
(DirectWrite on Windows, cosmic-text/swash on Linux, CoreText on
macOS) returns a coverage alpha mask through one common point,
`TextSystem::rasterize_glyph_with_bounds` in the `gpui` crate.
`patches/gpui-aliased-text.patch` (149 lines, 3 files) adds:

- `TextRenderingMode::Aliased` (`src/platform.rs`)
- an `aliased` flag on `RenderGlyphParams`, part of the atlas cache
  key so mode switches never reuse a grayscale tile, and thresholding
  of the coverage mask at 50% (`>= 128` → 255, else 0) at the common
  rasterize point, emoji and subpixel excluded
  (`src/text_system.rs`)
- integer glyph-origin snapping and dilation off in aliased mode
  (`src/window.rs`, `paint_glyph`)

Because the threshold sits below GPUI's whole text system, **typed
text in gpui-base `Input` is aliased too** — labels and editing share
one texture, which no label-only renderer can do.

Enable it with the `aliased-text` cargo feature and call
`gpui_98::init_aliased` instead of `gpui_98::init` (which always
selects grayscale). The feature requires the
patch: this repository vendors a trimmed, patched gpui 0.3.0 under
`vendor/gpui` (Apache-2.0, see `vendor/README.md`) and points
`[patch.crates-io]` at it, so repository builds work as-is.

### The crates.io caveat (documented opt-in)

A `[patch]` section does not propagate to dependents. If gpui-98 is
published to crates.io, consumers who enable `aliased-text` must add
the patch to their own workspace:

```toml
[patch.crates-io]
gpui = { path = "vendor/gpui" }  # or a git fork carrying the patch
```

Without the patch the feature fails to compile (the `Aliased`
variant does not exist) — deliberately loud, never silently
grayscale. The default feature set does not include `aliased-text`,
so the crate stays publishable and builds stock; the gallery example
runs grayscale by default and only goes aliased with
`--features aliased-text` plus `GPUI98_ALIASED=1`. If upstream GPUI
gains an aliased mode, the vendor copy and patch entry are deleted.

One upstream-visible break: `RenderGlyphParams` gains a field, so
the one test in `gpui_renderer_wgpu` that constructs it literally
needs `aliased: false` added. Normal dependency builds are
unaffected (dependency test code is not compiled).

## Measured result (Linux Xvfb, same scene, same binary)

Gallery page 0 captured in the then-default aliased rendering and
with the grayscale toggle of the time, measured with
`scripts/measure-gray.py` — intermediate neutral pixels that are not
classic palette grays (#000000/#808080/#c0c0c0/#dfdfdf/#ffffff):

| Region | Grayscale fringe | Aliased fringe |
|---|---|---|
| Menu bar labels | 400 | **0** |
| Tab labels | 428 | **0** |
| Check/radio labels | 1247 | **0** |
| List items (incl. navy selection) | 678 | **0** |
| TextBox input text | 566 | **0** |
| OK button | 78 | **0** |
| Status bar | 255 | **0** |

Captures: `captures/font-gray-before.png`,
`captures/font-aliased-after.png`, 4x zooms
`captures/font-*-zoom4x.png`. Glyph shapes stay intact at 11px (no
W95FA-style breakup) because the system font's own hinted outlines
are thresholded, not a redrawn recreation. The only remaining
intermediate grays in the scene are the radio-button circles (120px),
which are shape rendering, not text.

Windows home-PC verification (real Tahoma + MS UI Gothic, same
scene and regions, `captures/font-gray-windows.png` →
`captures/font-aliased-windows.png`, 4x zooms alongside): fringe
287/249/748/455/408/45/136 (menu/tabs/check-labels/list/input/OK/
status, total 2328) → **0 in every region**. `cargo test --lib
--features aliased-text` 36 passed on Windows; the patch also
applies cleanly with `git apply` to a pristine registry copy of
gpui 0.3.0 there.

## Paths not adopted

- **Own bitmap label renderer** (ab_glyph/fontdue over runtime system
  font files, thresholded glyph quads): static text passes through
  the central `Label` (106 call sites), but list/tree/grid/dialog
  text is rendered in ~15 other places, and gpui-base `Input` text
  would stay grayscale — two textures in one window, plus caret and
  selection metrics to reimplement. Strictly worse than patching the
  common rasterize point.
- **lou's "MS Sans Serif" recreation** (98.css): drawn on an 11px
  grid and thresholds cleanly, but CC BY-SA 3.0 share-alike is not
  MIT/Apache-clean to bundle in the crate.
- **W95FA** (OFL 1.1): outline recreation on a larger grid; glyphs
  break up when thresholded at 11px (measured in the spike,
  `captures/font-spike.png`).
- **Drawing our own 11px Latin bitmap font**: large effort and
  derivative-work questions; not pursued, and the default no longer
  needs a bitmap font at all.

## What is identical, what is not

Identical:

- Japanese/Korean glyph shapes on Windows: MS UI Gothic / Gulim are
  the actual Win98 UI fonts, used by name from the system, wired as
  the fallback stack behind Tahoma.
- Sizes and metrics (11px UI font, caption/menu 18px, etc.).
- In the opt-in aliased mode only: 1-bit glyph texture everywhere
  text renders, labels and inputs, integer glyph origins — measured
  0 intermediate-gray pixels in label regions.

Similar, not identical (the default rendering):

- Glyph edges are grayscale-antialiased, not the original 1-bit
  bitmap texture. This is deliberate: thresholded 11px outlines
  looked broken-up, so similar-and-smooth won over exact-and-jagged.
- Latin glyph *shapes* are Tahoma (XP-era), not MS Sans Serif.
  Classic.Avalonia makes the same choice; the real font cannot be
  bundled, and no clean-license 11px recreation exists.
- In aliased mode, thresholded outlines are not hand-tuned bitmap
  strikes: at 11px some stems land one pixel heavier or lighter
  than the original bitmap font would draw them.
- On Linux/macOS without Tahoma/MS UI Gothic/Gulim installed, glyph
  shapes are whatever the fallback font provides.
- Radio-button circles still antialias (shape quads, not text).
- Emoji stay color/antialiased by design.
