# Control inventory

Goal: reproduce **every** classic control, with margins, to the pixel.
This is the complete checklist. Status: `todo` / `impl` (implemented) /
`pixel` (implemented and pixel-measured against docs/metrics.md).

As of 2026-12-24 (batches A-F) every item below is `impl`: gallery pages
A/B/B2/C/D/E/F in `examples/gallery.rs` (`GPUI98_PAGE=0..7`), captures in
`captures/batch-*.png`, unit tests 34 passing, clippy/fmt clean. Known
limitations are listed per row and in the batch notes at the end; nothing
is marked `pixel` yet except the scheme colors (batch F).

Sources: Classic.Avalonia Styles folder (83 files) + CommonControls +
DataGrid/ColorPicker/Dock packages, AvaloniaVisualBasic6, Win32 USER and
Common Controls (comctl32) of the Windows 98 era, and the Win98 shell.

## Standard controls (USER)

| Control | Status | Notes |
|---|---|---|
| Button (push, default, disabled) | impl | focus dotted rect, & access key |
| CheckBox (incl. tri-state) | impl | CheckState::Indeterminate, grayed check on face |
| RadioButton / group | impl | |
| GroupBox (Frame) | impl | etched border, label notch |
| Static / Label | impl | disabled embossing |
| Edit / TextBox (single-line) | impl | gpui-base Input |
| Edit (multiline, password) | impl | TextBox::multiline (TextareaState), ::password (masked InputState) |
| ListBox (single/multi, keyboard) | impl | multi: Ctrl/Shift click, Space toggle, virtualized rows + wheel |
| ComboBox (dropdown list) | impl | editable: EditableComboBox; Esc/outside-click dismiss, F4/Alt+Down, arrows/Home/End, Enter/Space select |
| ScrollBar (H/V, arrows, dithered track) | impl | |
| Menu bar + dropdown menus | impl | Alt+access key, arrows, Enter, Esc/outside-click dismiss (click consumed), hover switch |
| ContextMenu | impl | right-click / Shift+F10, same popup behavior as Menu |
| Window chrome (caption, buttons, frame) | impl | Windows: window_control_area (HTCAPTION/HT*BUTTON) drag, dblclick + button max/restore toggle, restore glyph, no frame bevel when maximized; other platforms: slop drag + zoom toggle |
| Dialog frame (fixed, no max) | impl | DialogFrame, caption + close only, Esc |
| MDI client + child windows | impl | MdiClient/MdiChild, caption drag with pointer capture, controlled position + on_position_change, activation; minimize/maximize callbacks only (no icon strip) |
| Separator (etched line) | impl | via BevelStyle |
| ToolTip (pale yellow #ffffe1) | impl | 500ms hover delay |
| Icon / PictureBox | impl | 32 own pixel icons, grayscale variant, PictureBox sunken frame |

## Common Controls (comctl32)

| Control | Status | Notes |
|---|---|---|
| ToolBar (thin hover, toggle, separators) | impl | icon+text Below/Right/None, 16/24 icons, ToolSeparator, fixed width, dropdown_menu split arrow, disabled emboss |
| StatusBar (panels, size grip) | impl | size_grip diagonal ridges (13x13 corner), panel_icon zone panel |
| TabControl (property sheet) | impl | multi-row via tabs_per_row, selected row next to page |
| ProgressBar (segmented blocks) | impl | smooth style via .smooth(true) |
| TreeView (dotted lines, +/- boxes) | impl | keyboard, icons, virtualized rows, wheel+scrollbar, show_selection_always, always_scrollbars (h-scroll), root_box(false), drag drop-target highlight + on_drop_hover |
| ListView (icon/small/list/details) | impl | 4 modes, header sort callback + controlled sort, column_alignments, label-only selection, show_selection_always, always_scrollbars, type-ahead, virtualized, on_drag_start/on_drop_hover, dimmed/drop_target/edit_input items |
| Header control | impl | standalone, sort arrow, pressed bevel; no column drag-resize |
| TrackBar / Slider (ticks) | impl | pointer thumb, tick snap, drag with pointer capture + keyboard |
| UpDown / SpinBox (NumericUpDown, ButtonSpinner) | impl | type-to-edit, spin buttons; no press-and-hold repeat |
| Rebar (band grip) | impl | bands with gripper + etched separator; gripper drag (capture) reports delta, drop reorders |
| HotKey control | impl | combination capture, Esc/Backspace clears |
| Animation control | impl | own 8-frame pixel artwork, 180ms timer, click/Space toggle |
| DateTimePicker | impl | MonthCal popup, Esc/outside-click cancel restores; no direct digit entry |
| MonthCal / Calendar | impl | 6-week grid, today marker (UTC date), keyboard; date math unit-tested |
| IPAddress control | impl | 4 fields, 255 clamp, auto-advance |
| Pager control | impl | scroll buttons + wheel, ends disable |
| ComboBoxEx (icons in combo) | impl | same popup behavior as ComboBox |
| SplitButton / DropDownButton | impl | shared MenuPopup, whole triangle zone clickable, Alt+Down/F4 (DropDown also Space/Enter), Esc/outside-click dismiss |
| Expander / HeaderedContentControl | impl | classic header, keyboard toggle |
| ToggleButton / ToggleSwitch (classic rendering) | impl | sunken toggle / classic switch track |
| AutoCompleteBox | impl | gpui-base Input editing (caret/selection/clipboard/IME), filter popup over 300 candidates, keyboard |
| GridSplitter / SplitView | impl | drag ratio with pointer capture, keyboard, plain 4px splitter |
| Carousel / TransitioningContentControl | impl | classic skin, dots, arrows, keyboard |
| DataGrid | impl | `datagrid` feature; virtualized 300 rows, sort, inline Input edit (select-all, Enter/blur commit, Esc cancel) |
| ColorPicker | impl | `colorpicker` feature; palette popup + RGB steppers + HEX input (invalid reverts) |
| Dock panels | impl | `dock` feature; tabs, collapse, split; no drag redocking |
| Property grid | impl | virtualized, inline Input edit (select-all, Enter/blur commit, Esc cancel), category rows |
| Shape (VB6: rect/circle/line) | impl | rect/rounded/circle/oval/line/triangle, fill+stroke |
| Timer (VB6, non-visual) | impl | real interval ticks; removing the element stops the loop (weak state) |

## Dialogs

| Dialog | Status | Notes |
|---|---|---|
| MessageBox (icons, buttons) | impl | sounds later |
| InputBox | impl | prompt + edit, controlled value + on_change, Enter/Esc (one Esc even with input focus; IME cancel first) |
| AboutDialog | impl | app/version/copyright, system info lines |
| FontDialog | impl | family/style/size lists, preview, effects, controlled value + on_change |
| ColorDialog | impl | basic + custom colors, RGB fields, preview |
| Open/Save file dialog (classic) | impl | data-driven (no direct FS access), navigate callback, type filter |
| Find/Replace dialog | impl | direction/match-case/whole-word options |
| Print / PageSetup dialog | impl | printer/range/copies; paper/orientation/margins |
| Folder browser (tree) | impl | folder tree, controlled selected + on_select, new-folder callback |

## Shell (`shell` feature, later)

| Piece | Status | Notes |
|---|---|---|
| Desktop (teal, icons, selection) | impl | selection, double-click open, keyboard; column wrap from measured container height |
| Taskbar (Start button, task buttons) | impl | own Start flag artwork, pressed active task; start_menu items make it own the start menu (toggle, placement, Esc/outside close) |
| Start menu | impl | banner, items, keyboard, Esc/outside-click dismiss; via Taskbar or standalone |
| Tray + clock | impl | sunken tray, icons + clock text |
| Desktop icon label (transparent, selected navy) | impl | transparent label, navy when selected |

## Schemes

14 color schemes (Classic, Standard, Brick, Wheat, Marine, Sprouce, Plum,
Rose, Storm, Desert, Eggplant, StarsAndStripes, Pumpkin, Maple): values
ported, see `src/theme.rs`. Pixel verification: done 2026-12-24 on
`captures/batch-f-schemes.png` — for all 14 schemes the sampled face
(`control`) and `highlight` pixels match `src/theme.rs` exactly, and the
caption gradient start matches `active_caption` within gradient
interpolation (±2 per channel).
