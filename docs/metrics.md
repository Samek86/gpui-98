# Metrics table

All values are logical pixels at 96 DPI (100%). Code constants live in
`src/metrics.rs` only. Sources: [CA] Classic.Avalonia .axaml values,
[WPF] WPF Classic theme, [98] 98.css, [W32] Win32 system metrics
(SM_CX* / NONCLIENTMETRICS defaults), [guess] unverified estimate to be
replaced by measurement.

Scaling rule: integer UI scale only (1x/2x/3x). Non-integer display
scaling rounds down, so 1px bevel lines are never blurred.

## Global

| Item | px | Source |
|---|---|---|
| Font size (normal / small / large) | 11 / 9 / 13 | [CA] FontSizeNormal etc. |
| Bevel thickness (raised/sunken) | 2 (1+1) | [WPF] ClassicBorderDecorator |
| Bevel thickness (thin/etched) | 1 | [WPF] |
| Focus dotted rect inset (button) | 4 | [98] outline-offset -4px |
| Focus dot pitch | 2 (1px dot + 1px gap) | [W32] |
| Field row gap | 6 | [98] .field-row margin |
| Dialog padding | 10 | [guess] |

## Window

| Item | px | Source |
|---|---|---|
| Caption height | 18 | [CA] WindowCaptionHeight, [W32] SM_CYCAPTION=18+frame |
| Window frame (sizing border) | 3 | [98] .window padding 3px, [W32] SM_CXSIZEFRAME=3 |
| Title text left inset | 3 | [98] title-bar padding 3px 2px 3px 3px |
| Caption button | 16x14 | measured vs real Win98 screenshots; min/max adjacent, 2px gap before close, 2px right/top inset in the 18px caption |
| Caption button group gap | 2 | [W32] |
| Menu bar height | 18 | [CA] MenuBarHeight |
| Menu item padding x | 16 (check column) | [CA] MenuItem check width 16 |
| Menu item height | 18 | [guess] from 11px font + padding |

## Controls

| Item | px | Source |
|---|---|---|
| Button min width / height | 75 / 23 | [98] |
| Button padding x | 12 | [98] |
| Button pressed content offset | 1 | [W32] |
| CheckBox box | 13x13 | [W32]/[98]; [CA] check glyph 7x7 |
| CheckBox label gap | 5 | [guess] |
| RadioButton circle | 12, dot 4 | [CA] 13 box, 4 dot |
| TextBox height | 21 | [98] input height |
| TextBox padding x | 3 | [98] |
| ComboBox height / button width | 21 / 16 | [98], [CA] scrollbar width |
| ListBox item height | 15 | [guess] 11px font + 2+2 |
| ListBox padding | 2 | [98] tree-view padding 6 is for tree |
| Tab height / padding x / border | 18 / 6 / 2 | [CA] TabItem Padding 6,0,6,0, BorderThickness 2, TabTop |
| Selected tab expansion | margin -2,-2,-2,-1 (h 21) | [CA] TabItem:selected |
| Tab header panel margin | 2,2,2,0 | [CA] TabControl ItemsPresenter |
| Tab page border / padding | 3 / 2 | [CA] TabControl BorderThickness 3, Padding 2, Raised |
| Tab focus dotted rect margin | 4,4,4,2 | [CA] TabItemFocusVisual |
| GroupBox padding | 10 | [guess] |
| GroupBox label inset | 8 | [guess] |
| ToolBar button height / padding x | 22 / 6 | [guess]; [CA] ToolBar 16/24 icons |
| ToolBar padding | 2 | [guess] |
| StatusBar panel height / padding x / gap | 18 / 5 / 2 | [98] status-bar-field padding 2px 3px (approx) |
| ProgressBar height | 16 | [guess] |
| Progress block width / gap | 10 / 2 | [98] segmented blocks |
| ScrollBar width / button height | 16 / 16 | [CA] SystemParameters |
| ScrollBar thumb min | 16 | [CA] |

## Verification

Gallery captures at 100% are measured by `scripts/measure.py` (pixel
color sampling along scan lines) and compared against this table.
Deviations are listed in the capture report, not eyeballed.

### Measured 2026-12-24 (captures/gallery.png, 760x470, Linux Xvfb 100%)

- Desktop `#008080`, face `#c0c0c0`, list selection `#000080`: exact.
- Window frame bevel order measured at top-left corner:
  `#ffffff` (outer) -> `#dfdfdf` (inner) -> `#c0c0c0` padding.
- Caption band 18px (y27..44), gradient `#000080` at left edge to
  `#0e6ec9` near right (target `#1084d0` at the very edge).
- Menu bar 18px, tab page/list/combo/progress bands match the table
  (list item 15, combo 21, progress 16 measured on scan lines).
- Interaction captures: `gallery-menu.png` (dropdown + OK counter),
  `gallery-combo.png` (9-row dropdown + scrollbar),
  `gallery-standard.png` (scheme switch recolors whole scene).

Known deviations from the approved mockup:

- ToolBar buttons are flat until hover (authentic Win98 Explorer
  behavior); the mockup drew them raised.
- ComboBox shows the scheme name ("Classic"), not "Windows 98",
  because it is the scheme switcher.
- No window icon or Start flag (Microsoft artwork is not copied).
- Linux capture font is the Noto/DejaVu fallback, not Tahoma /
  MS UI Gothic; font identity is unverified on Linux (see font.md).

### Tab rework measured 2026-12-24 (captures/gallery.png + gallery-tabs-zoom.png)

User flagged the tabs as awkward; reworked to the Classic.Avalonia
values above. Pixel-measured on the 100% capture: selected tab
x53..90, y99..119 (38x21), unselected tabs x91..122 / x123..156,
y101..118 (32x18, adjacent, no gap, no bottom line), page top bevel
y119 (white) / y120 (#dfdfdf), interrupted under the selected tab
(face fill + side columns continuing through both rows), selected
right edge #808080 x89 + #000000 x90 adjacent to the next tab's
white left edge x91. Tab click switching, Right-arrow keyboard
switching and the focus dotted rect (margin 4,4,4,2) verified by
Xvfb input injection captures.

### Windows real-machine measured 2026-12-24 (captures/gallery-windows.png)

Home PC (Windows 10, 2560x1440, DPI 96): `cargo test --lib` and
`cargo build --example gallery` pass (debug exe 43,326,464 bytes in
the shared CARGO_TARGET). Capture cropped to the 760x470 scene:
desktop `#008080`, selection `#000080`, caption gradient band 18px
(y23..40, `#000080`-ish dithered left to `#1084d0`-ish right), tab
geometry identical to Linux (selected x53..90 y95..115 38x21,
unselected 32x18 y97..114, page top bevel y115/y116 interrupted
under the selected tab). Fonts are the real system Tahoma /
MS UI Gothic (tahoma.ttf, msgothic.ttc, gulim.ttc present) and read
much closer to Win98 than the Linux fallback; intermediate-gray AA
pixels in the tab text region: 246 (Windows) vs 389 (Linux) of 2625,
so still anti-aliased, not bitmap-identical.
Verified by synthetic input: tab click + focus dotted rect, menu
dropdown, combo dropdown + scheme switch to Standard, OK counter,
TextBox typing (ASCII and Japanese unicode insertion), caption
maximize/minimize/close. Not verified / defects: IME composition
(candidate conversion) — SendKeys bypasses IME; caption drag did
not move the window under synthetic mouse input; menu does not
close on Esc or outside click (closes by clicking the menu title
again); maximize restore via caption button/double-click did not
toggle back (restored via ShowWindow).

## Batch A-F additions

| Item | px | Source |
|---|---|---|
| ToolTip padding x/y, height | 4 / 2, 18 | [98] tooltip padding; height [guess] |
| Icon small / large | 16 / 32 | [W32] SM_CXSMICON / SM_CXICON |
| ToolBar icon small / large | 16 / 24 | [CA] ToolBarButton SmallIcon/LargeIcon |
| StatusBar size grip | 13x13 corner, diagonal ridges at 4px pitch (2px shadow + 1px highlight, NE-SW) | measured vs real Win98 screenshots |
| TreeView row / indent / +/- box | 17 / 19 / 9 | measured vs real Explorer screenshots (docs/explorer-fidelity.md) |
| ListView icon cell | 76x64 | [guess] Win98 Explorer large-icon spacing |
| ListView small row / Header height | 17 / 17 | measured vs real Explorer screenshots |
| TrackBar height / thumb / tick | 28 / 11x21 / 4 | [CA] Slider approx [guess] |
| UpDown button width | 16 | [CA] scrollbar width |
| Rebar grip / band height | 7 / 26 (menu/address), 48 toolbar | measured vs real Explorer screenshots |
| MonthCal cell / header | 24x16 / 18 | [guess] |
| IPAddress field width | 28 | [guess] 3 digits + padding |
| Pager button width | 14 | [guess] |
| SplitButton arrow width | 14 | [guess] |
| Expander header height | 18 | [guess] |
| ToggleSwitch | 36x18 | [guess] classic rendering |
| Splitter size | 6 | [CA] GridSplitter approx |
| DataGrid / PropertyGrid row | 18 / 18 | [guess] |
| File dialog row | 16 | [guess] 16px icon row |
| Desktop icon cell | 76x72 | [W32] icon spacing approx |
| Taskbar height / Start / task button | 30 / 84 / 190 | measured from mockup scene |
| Start menu width / item height | 190 / 24 | [guess] Win98 start menu |
| MDI child caption | 18 | [CA] WindowCaptionHeight |

## Explorer fidelity pass (2026-12-24)

Measured against real Windows 98 Explorer screenshots; full table in
`docs/explorer-fidelity.md`. Toolbar large button 42 high (24 icon +
label below), widths 48-72; status panel 19; plain pane splitter 4;
Folders header bar 20; details サイズ column right-aligned.
