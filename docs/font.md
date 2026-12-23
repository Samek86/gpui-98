# Font identity spike (2026-12-24)

Requirement: the inner font must be identical to Windows 98. Honest
result: **full identity is not achievable today**; below is what is
identical, what is close, and the paths to close the gap.

## What Windows 98 actually used

- Latin UI: MS Sans Serif 8pt (11px), a bitmap font, no antialiasing.
  Bold variant for captions.
- Japanese UI: MS UI Gothic 9pt. Korean UI: Gulim 9pt.
- These are Microsoft fonts; they cannot be bundled or redistributed.

## GPUI limitation

`TextRenderingMode` offers only PlatformDefault / Subpixel / Grayscale.
There is no aliased (AA-off) mode, so even with the right font file,
GPUI softens glyph edges. Classic.Avalonia disables AA in Avalonia and
uses Tahoma; we cannot do the equivalent through GPUI's public API.

## Candidate Latin fonts

| Font | License | Coverage | Finding |
|---|---|---|---|
| W95FA (Alina Sava) | SIL OFL 1.1 | Latin, 167 chars, no bold | Outline recreation; designed on a larger grid. At 11px with alpha thresholding glyphs break up (see captures/font-spike.png); at 16px thresholded it looks right but is too big for 11px UI. With AA at 11px it is close in shape but soft. |
| "MS Sans Serif" by lou (98.css) | CC BY-SA 3.0 | Latin, regular+bold | Drawn on an 11px grid, so thresholding works; this is what 98.css ships. Share-alike applies to the font files: bundling is possible as a separate attributed asset, but it is not MIT/Apache-clean for a crate. |
| Tahoma (system) | Microsoft, not bundled | full | Present on Windows/macOS, absent on Linux. Classic.Avalonia's choice. Shape differs from MS Sans Serif (it is the XP-era font). |
| MS UI Gothic / Gulim (system) | Microsoft, not bundled | JP / KR | **The actual Win98 JP/KR UI fonts**, present on Windows by name. On Windows, Japanese/Korean text can be the real font; only AA softening differs. |

## Rendering paths compared

1. **System font by name + Grayscale (MVP choice).** On Windows:
   MS UI Gothic for Japanese, Gulim for Korean, Tahoma for Latin.
   Glyph shapes for JP/KR are the genuine article; edges are
   grayscale-softened instead of aliased. On Linux all fall back to
   system sans (capture machine has no Tahoma), so Linux captures
   cannot verify font identity.
2. **Custom glyph rasterizer (ab_glyph/fontdue + alpha threshold)**
   for static labels/buttons, painting glyph quads from an atlas.
   Works only with an 11px-grid font (lou's, CC BY-SA) — W95FA breaks
   at 11px as measured. Conflicts: gpui-base `Input` editing uses
   GPUI's text system, so typed text would render soft while labels
   render aliased; caret/selection metrics would diverge. Viable as
   an opt-in `bitmap-font` feature for static text later.
3. **DirectWrite aliased mode on Windows.** GPUI's Windows backend
   could request `D2D1_TEXT_ANTIALIAS_MODE_ALIASED`, but
   `TextRenderingMode` has no such variant; needs a GPUI patch or
   upstream PR. This is the only path to truly identical rendering
   with system fonts, Windows-only.

## What we claim, and what we do not

- Identical: JP/KR glyph shapes on Windows (real system fonts),
  sizes/metrics, bevel geometry.
- Close: Latin shapes via Tahoma; softness from grayscale AA.
- Not identical: Latin glyph shapes (no MS Sans Serif), aliased
  pixel edges anywhere, anything font-related on Linux captures.

Next step candidates: (a) GPUI patch/PR for aliased text mode,
(b) opt-in bitmap-label feature with lou's font under CC BY-SA
attribution, (c) draw our own 11px Latin bitmap font (large effort,
derivative-work questions). Decision needed before 0.2.
