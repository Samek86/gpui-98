# Explorer sample fidelity vs. real Windows 98 Explorer

Reference screenshots (not committed; Microsoft artwork is never copied,
icons are our own pixel art in the same shapes):

- `det1.png` 756x427, Explorer details view (main reference)
  <https://www.znanje.org/knjige/computer/windows_va/win_expl_02/windows_explorer_parts.htm>
- `en0.png` 512x386, Windows 98 SE Explorer, large icons
  <https://museo.hardlimit.com/biblioteca/archivo.php?id=399&publicacion=Windows98SecondEdition>
- `ja2.png` 640x480, Japanese Windows 98 desktop with Explorer window
  <https://www.winhistory.de/more/bilder/win98jap.jpg>
- `det5.png` 1024x768, toolbar / address bar close reference

Fonts are out of scope (grayscale similar-font stack, see `docs/font.md`).

## Measured bands (det1.png, image pixels; palette is quantized, ±1px)

| Band | det1 y-range | Height | Ours before | Ours after |
|---|---|---|---|---|
| Caption | 5..24 | 20 (incl. frame bevel) | 18 + 3 frame | 18 + 3 frame |
| Menu band | 28..52 | 25 (emblem box) | 18 | 26 rebar band |
| Toolbar band | 55..100 | 46 | ~39 | 48 rebar band, 42 buttons |
| Address band | 103..127 | 25 | 29 | 26 rebar band, 21 combo |
| Folders header / list header | 130..154 / 134..154 | ~20 / ~17 | 18 / 18 | 20 / 17 |
| Details row pitch | ~17 | 17 | 18 | 17 |
| Tree row pitch / indent | ~17 / ~19 | 17 / 19 | 16 / 16 | 17 / 19 |
| Status panels | 403..421 | ~19 | 18 + 2 pad | 19 + 1 pad |
| Toolbar separators x | 232, 422, 490, 619 | after Up / Paste / Undo / Properties | none | same groups |
| Caption buttons | 16x14 | 16x14 | 16x14 | 16x14 (already right) |
| Scrollbar | 16 wide, both panes, both axes | 16 | vertical only, only on overflow | both axes, always (Explorer style) |
| Splitter | plain face-gray ~4 | ~4 | 6, raised bevel + grip dots (black lines) | 4, plain |

## Differences

| # | Item | Real Win98 | Before | Action | Verification |
|---|---|---|---|---|---|
| 1 | Title format | `エクスプローラ - Windows 98 (C:)` / `Exploring - Hurricane (C:)` | `explorer-demo - エクスプローラ` (reversed) | `エクスプローラ - <name>`, drive root `<name> (C:)` | capture |
| 2 | Caption icon | 16px Explorer icon left of title | none | `ClassicWindow::icon()` + own `IconKind::Explorer` (folder + magnifier) | capture |
| 3 | Menus | ファイル 編集 表示 移動 お気に入り ツール ヘルプ (7) | 4 menus | all 7; working items work incl. cut/copy/paste/delete/rename/new folder | click test / capture |
| 4 | Menu-band right box | IE logo box (MS asset) | none | own emblem only: dark sunken box with our Explorer folder+magnifier icon, no MS artwork | capture |
| 5 | Rebar bands | menu / toolbar / address are bands with left gripper + etched line under | flat rows, toolbar top white line | `RebarBand` (height builder) around each; toolbar etched bottom | capture |
| 6 | Toolbar size | large icons ~24, label below, button ~48-64 wide, ~42 high | 16px icons, ~32 high | `large_icon(true)`, width builder, 42 high | capture + measure |
| 7 | Toolbar order/groups | 戻る 進む 上へ \| 切り取り コピー 貼り付け \| 元に戻す \| 削除 プロパティ 表示▾ | no 元に戻す, no separators | exact order, `ToolSeparator` etched vertical lines | capture |
| 8 | Toolbar dropdowns | small ▾ on 戻る / 進む / 表示 | none | `ToolButton::dropdown_menu` (history / view modes), arrow zone opens menu | click test |
| 9 | Disabled toolbar icons | gray silhouette + white offset emboss | washed-out grayscale | icon painter emboss pass (white offset, then gray) | capture |
| 10 | Toolbar icon shapes | gray chunky Back/Forward, folder+arrow Up, scissors, clipboard, curved Undo, X Delete, list Views | green arrows, red X, 4-square Views | redrawn own pixel art; new `Undo` kind | capture |
| 11 | Address label | `アドレス(D)` underlined D, no colon | `アドレス:` | `アドレス(&D)` | capture |
| 12 | Address combo | folder/drive icon inside, band ~26, gripper left | icon inside (already), band 29, no gripper | rebar band 26; icon follows location (drive/folder/desktop) | capture |
| 13 | Go button | 移動 (Go) button right of combo (en0) | none | flat 移動 button, green arrow, navigates typed path | click test |
| 14 | Tree header | `フォルダ` bar + X close button right | `すべてのフォルダ` text only | フォルダ bar h20, X hides pane; 表示 menu reopens (checked item) | click test |
| 15 | Tree roots | デスクトップ > マイ コンピュータ > drives > folders (+ マイ ドキュメント etc. under Desktop) | `/` root only | virtual Desktop / My Computer / drives (Windows) or `/` (Linux), Desktop children | capture |
| 16 | Tree selection | navy bg + white text, stays navy when list focused | gray when unfocused | `TreeView::show_selection_always` (TVS_SHOWSELALWAYS) | capture |
| 17 | Tree geometry | indent ~19, row ~17, +/- box 9, dotted lines, root has no box | indent 16, row 16, box 9, root boxed | metrics 19/17; `TreeView::root_box(false)` | capture + measure |
| 18 | Splitter | thin plain gray bar | black bevel lines + grip dots | `SplitView::plain_splitter` 4px face-gray | capture |
| 19 | Details header | h~17, サイズ right-aligned, sort arrow | h18, left-aligned, arrow only after click | header 17, `column_alignments`, controlled `sort` shown initially | capture |
| 20 | Details rows | row ~17, サイズ right-aligned | row 18, left-aligned | row 17, right-aligned size cells | capture + measure |
| 21 | Details selection | navy behind name text only, other columns black on white | navy whole row, white text everywhere | label-only selection bg; sub-columns keep window text | capture (click) |
| 22 | Status bar | 3 sunken panels: count / size(+free) / マイ コンピュータ + icon, h~20 | 2 panels, path on right | 3 panels via `StatusBar::panel_icon`; middle = total/selected size (free space unavailable without platform API, omitted) | capture |
| 23 | Scrollbars | both panes vertical + horizontal, always present | vertical only, only when overflowing | `always_scrollbars` on Tree/List (h-scroll offset implemented, corner square, disabled arrows when no overflow) | capture |
| 24 | Pane borders | sunken 2px bevel both panes, small gray margin | sunken (already), black splitter line dominated | kept; plain splitter; content padding 2 | capture |
| 25 | Folder icon | yellow folder, tab top-left, light front | pale, strong white stripe | warmer yellow, tab + front flap shading | capture |
| 26 | Large-icon view | 32px icons, label wraps under, cell ~76 | nowrap clipped label | wrapped centered label | icons capture |
| 27 | My Computer / Desktop right pane | drives / desktop items shown as objects | n/a (folder only) | virtual locations list drives / desktop items, address + title follow | click test |
| 28 | Caption buttons | 16x14, 2px gap before close | same | unchanged | measure |
| 29 | Window frame | raised 3px bevel, gradient caption navy→blue | same | unchanged | capture |

## Known remaining differences

- Fonts (out of scope by instruction).
- Status-bar middle panel omits "(空き容量: …)": no std-only free-space API;
  adding a platform dependency for one panel was judged not worth it.
- Drive volume labels (e.g. `Windows 98 (C:)`) are not read; title shows
  `(C:)` only on Windows drive roots.
- The menu-band emblem is our own Explorer icon on a dark box, deliberately not the IE logo.
- Sort arrow: det1 shows none on the Name header (Win98 header control);
  we keep a small arrow for the current sort because it communicates state
  and later Windows shows it. Flagged here as a deliberate deviation.
- File operations are real (copy/cut/paste, inline rename, new folder,
  recycle-bin/trash delete after confirmation, drag-and-drop move with
  Ctrl-copy); undo, multi-selection and shortcut creation stay absent.
  The file clipboard is internal-first; OS file-clipboard read works
  where GPUI supports it (Windows CF_HDROP), write of file paths is a
  no-op in GPUI's Windows clipboard.

## Verification (2026-12-24, Linux Xvfb captures + xdotool clicks)

- `captures/explorer-details.png` / `explorer-icons.png` re-shot with a
  Japanese-named demo folder (24 items, one row selected in details).
- Measured on the new details capture: caption y3..20, menu band
  y21..46 (26), toolbar band y47..94 (48, buttons 42), address band
  y95..120 (26), フォルダ header y121..140 (20), list header 17,
  details/tree rows 17, status panels 19.
- Click-verified: 表示 menu (checked フォルダバー / 詳細), 戻る dropdown
  (history), 表示 dropdown (view modes, 詳細 checked), フォルダ X closes
  the tree pane (list goes full width), tree scrolled to top shows
  デスクトップ > マイ コンピュータ > / with navy selection staying navy,
  Back navigates to デスクトップ (desktop objects in the right pane,
  address/title follow), details selection is navy behind the name
  label only.
- Dropdown arrows are a split layout (main area + 12px arrow zone):
  an overlay arrow did not hit-test over the button in GPUI.
- Gallery main page re-shot: no regression from the toolbar/status
  changes (text toolbar, status panels unchanged).
- `cargo test` 37 passed, `cargo clippy --lib --examples` clean,
  `cargo fmt` applied.

## Second detail pass (2026-12-24, user critique)

User: caption-button spacing around maximize looked wrong, every
button's inner icon was rough/unclean, the bottom-right size grip
pointed the wrong way, and more besides. Re-measured against real
Win98 screenshots (shapes/dimensions only; all artwork remains our
own pixel art) and enlarged captures of our own build.

| # | Item | Real Win98 | Before | After |
|---|---|---|---|---|
| 1 | Caption buttons | 16x14, min/max adjacent (0 gap), 2px gap before close, 2px top/right inset in 18px caption | main window already 16x14/0/2/2, but MDI child caption had a 1px flex gap: min-max 1px, max-close 3px | MDI gap removed: 0 / 2 everywhere (main, MDI, dialog, dock pane right margin 4 -> 2); buttons `flex_none` so they cannot shrink |
| 2 | Close glyph | symmetric heavy cross, centered | 7x6 diagonal steps at x5..12, merged into a 3px center blob, off-center | 8x7 row bitmap at (4,4), 2px arms, notched ends, symmetric both axes (`src/glyph.rs`, shared by main/MDI/dialog/folders-close) |
| 3 | Min/max/restore glyphs | bar 6x2 low-left; square 9x9 thick top; restore pair spans 10x10 centered | same geometry but duplicated in 3 files with drift | one shared implementation, geometry kept (measured correct) |
| 4 | Size grip | 13x13 corner, 3 diagonal ridges NE-SW at 4px pitch, 2px shadow + 1px highlight, triangle fills the corner | 2px dots in a mirrored triangle (apex top-left), white/dark order eating the corner | diagonal ridges dx+dy = 1,2/5,6/9,10 shadow, 3/7/11 highlight, face triangle erases the panel corner |
| 5 | Toolbar icons 24px | native 24px bitmaps | 16px grid scaled 1.5x: every 1px detail snapped to alternating 1/2px steps | native 24px artwork for Back/Forward/Go/Up/Cut/Copy/Paste/Undo/Delete/Properties/Views/Folder/Document/Settings/Search/Help/Play/Stop/Computer |
| 6 | Up arrow | green arrow pointing up on the folder | head widened upward: a funnel pointing down | tip at top, head widening down, shaft below (16 and 24) |
| 7 | Back/Forward, Cut, Undo, Paste, Delete, Properties, Views (16px) | clean chunky shapes | fractional slopes (1.6x steps) snapped irregularly; scissors handles filled discs; paste read as a trash can; delete X ragged | explicit integer row spans / row bitmaps for each |
| 8 | Round icons (Help/Error/Info/Clock/CD/globe/search/settings...) | pixel circles | sqrt scan from a half-integer center (7.5,7.5): uneven row heights, pointy top/bottom; text glyphs in MessageBox | explicit disc row-width tables per diameter; MessageBox uses the 32px pixel icons, no text glyph |
| 9 | Scrollbar / combo / header / toolbar-dropdown arrows | filled 7x4 (or 4x7) triangles on whole pixels | left/right were 1px chevron strokes; center at half pixels in odd-sized slots (combo 16x21, header 11x17, dropdown 9x9) antialiased into smears | filled triangles, center snapped to whole pixels, one shared implementation |
| 10 | Bevel corners | shadow edges own top-right and bottom-left corner pixels | light edges ran full length: white notch at TR/BL of every raised button, worst where caption buttons touch | mitered corners in `paint_layer` (all bevel styles) |
| 11 | Radio button | 12px sunken ring, dark TL / white BR, 4px dot | `rounded_full` div: AA gray blur, single border color, AA dot | explicit 12x12 pixel ring map, dot with cut corners |
| 12 | Check mark / menu check | pixel check | checkbox check blunt/asymmetric; menu check was a font "✓" at fallback weight/baseline | shared 9x7 pixel check (checkbox at (2,3), menu column centered) |
| 13 | Dock collapse +/-, DataGrid sort arrow | pixel glyphs | text "+"/"–" and "▲"/"▼" font glyphs | pixel plus/minus (7px bars), pixel triangle in an 11px slot; DataGrid header bevel AltRaised like HeaderControl |
| 14 | Focus rectangle | GDI checker phase (x+y even) | phase restarted per edge: doubled/dropped corner dots depending on size parity | checker-phase perimeter |
| 15 | Tree connector lines | dotted lines meet at the stub corner | intersection pixel empty on leaf rows | corner dot added |
| 16 | Rebar gripper ends | mitered raised bar | light/dark columns ran into the ends unevenly | mitered top/bottom rows |
| 17 | Splitter grip dots | embossed dots on whole pixels | half-pixel center in odd heights; white ate the dark dot's SE pixel | snapped center, white offset behind dark |
| 18 | Scrollbar thumb | AltRaised like the arrow buttons | Raised (different inner edge colors) | AltRaised |
| 19 | PictureBox / menu emblem icon size | whole-pixel grid multiples | 56px icon in a 64px box (3.5x), emblem icon 20px (1.25x): uneven details | snapped to multiples of 16; emblem 16px |
| 20 | TrackBar thumb top, calendar today ellipse, animation sheets, shape line, start flag | whole pixels, continuous outlines | white TR corner on thumb; ellipse sides had gaps; fractional sheet/line positions; flag wave shift clamped to zero; About icon frame corners; page-setup preview fractional border; folder-tree dotted midline at half pixels; carousel slide bands/sun/hills fractional | mitered corners; continuous ellipse; positions rounded; integer 1px flag wave |

Verification (2026-12-24): enlarged crops committed as
`captures/detail-caption-4x.png`, `captures/detail-size-grip-4x.png`,
`captures/detail-toolbar-2x.png`, `captures/detail-list-icons-2x.png`
(cropped from the refreshed `captures/explorer-details.png`, demo data
only). Pixel-measured on the new capture: caption button faces at
x727-742 / 743-758 / 761-776 (16px wide, 0px min-max gap, 2px before
close); size-grip shadow pixels form three NE-SW diagonals in the
13x13 bottom-right corner. Gallery and batch captures refreshed
(`gallery.png`, `batch-a-core.png`, `batch-b-comctl.png`,
`batch-c-extended.png`, `batch-e-shell.png`, `explorer-icons.png`).
`cargo test` 38+1 passed, `cargo clippy --all-targets -- -D warnings`
clean, `cargo fmt --all` applied. Not verified: real Windows run and
IME composition (Linux Xvfb captures only).
