# Control inventory

Goal: reproduce **every** classic control, with margins, to the pixel.
This is the complete checklist. The MVP (0.1) is the first slice only —
marked **impl** below (MVP slice, done 2026-12-24). Status: `todo` / `impl` (implemented) /
`pixel` (implemented and pixel-measured against docs/metrics.md).

Sources: Classic.Avalonia Styles folder (83 files) + CommonControls +
DataGrid/ColorPicker/Dock packages, AvaloniaVisualBasic6, Win32 USER and
Common Controls (comctl32) of the Windows 98 era, and the Win98 shell.

## Standard controls (USER)

| Control | Status | Notes |
|---|---|---|
| Button (push, default, disabled) | impl | focus dotted rect, & access key |
| CheckBox (incl. tri-state) | impl | tri-state later |
| RadioButton / group | impl | |
| GroupBox (Frame) | impl | etched border, label notch |
| Static / Label | impl | disabled embossing |
| Edit / TextBox (single-line) | impl | gpui-base Input; multiline later |
| Edit (multiline, password) | todo | |
| ListBox (single/multi, keyboard) | impl | multi-select later |
| ComboBox (dropdown list) | impl | editable combo later; Esc/outside-click dismiss, F4/Alt+Down, arrows/Home/End, Enter/Space select |
| ScrollBar (H/V, arrows, dithered track) | impl | |
| Menu bar + dropdown menus | impl | Alt+access key, arrows, Enter, Esc/outside-click dismiss (click consumed), hover switch |
| ContextMenu | todo | same popup as Menu |
| Window chrome (caption, buttons, frame) | impl | Windows: window_control_area (HTCAPTION/HT*BUTTON) drag, dblclick + button max/restore toggle, restore glyph, no frame bevel when maximized; other platforms: slop drag + zoom toggle |
| Dialog frame (fixed, no max) | todo | |
| MDI client + child windows | todo | VB6 reference |
| Separator (etched line) | impl | via BevelStyle |
| ToolTip (pale yellow #ffffe1) | todo | |
| Icon / PictureBox | todo | 16/32px pixel icons, own artwork |

## Common Controls (comctl32)

| Control | Status | Notes |
|---|---|---|
| ToolBar (thin hover, toggle, separators) | impl | icon+text layouts later |
| StatusBar (panels, size grip) | impl | size grip later |
| TabControl (property sheet) | impl | multi-row later |
| ProgressBar (segmented blocks) | impl | smooth style later |
| TreeView (dotted lines, +/- boxes) | todo | 0.2 |
| ListView (icon/small/list/details) | todo | 0.2, header buttons |
| Header control | todo | with ListView details |
| TrackBar / Slider (ticks) | todo | |
| UpDown / SpinBox (NumericUpDown, ButtonSpinner) | todo | |
| Rebar (band grip) | todo | |
| HotKey control | todo | |
| Animation control | todo | |
| DateTimePicker | todo | |
| MonthCal / Calendar | todo | |
| IPAddress control | todo | |
| Pager control | todo | |
| ComboBoxEx (icons in combo) | todo | |
| SplitButton / DropDownButton | todo | |
| Expander / HeaderedContentControl | todo | |
| ToggleButton / ToggleSwitch (classic rendering) | todo | |
| AutoCompleteBox | todo | |
| GridSplitter / SplitView | todo | |
| Carousel / TransitioningContentControl | todo | modern control, classic skin |
| DataGrid | todo | separate feature, like Classic.Avalonia |
| ColorPicker | todo | separate feature |
| Dock panels | todo | separate feature |
| Property grid | todo | VB6 reference |
| Shape (VB6: rect/circle/line) | todo | |
| Timer (VB6, non-visual) | todo | |

## Dialogs

| Dialog | Status | Notes |
|---|---|---|
| MessageBox (icons, buttons) | impl | sounds later |
| InputBox | todo | |
| AboutDialog | todo | |
| FontDialog | todo | |
| ColorDialog | todo | |
| Open/Save file dialog (classic) | todo | |
| Find/Replace dialog | todo | |
| Print / PageSetup dialog | todo | |
| Folder browser (tree) | todo | |

## Shell (`shell` feature, later)

| Piece | Status | Notes |
|---|---|---|
| Desktop (teal, icons, selection) | todo | |
| Taskbar (Start button, task buttons) | todo | |
| Start menu | todo | |
| Tray + clock | todo | |
| Desktop icon label (transparent, selected navy) | todo | |

## Schemes

14 color schemes (Classic, Standard, Brick, Wheat, Marine, Sprouce, Plum,
Rose, Storm, Desert, Eggplant, StarsAndStripes, Pumpkin, Maple): values
ported, see `src/theme.rs`. Pixel verification per scheme: todo.
