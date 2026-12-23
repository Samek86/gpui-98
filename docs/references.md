# gpui-98 reference notes (2026-12-24)

User-supplied references, shallow-cloned and inspected 2026-12-24:
- BAndysc/Classic.Avalonia @ b150bad (2026-11-09), MIT
- BAndysc/AvaloniaVisualBasic6 @ 750942e (2024-11-17), MIT code;
  VB name/icons/graphics remain Microsoft's — do not copy assets.

## Classic.Avalonia — the main blueprint

Approach: a theme over Avalonia's standard controls (140 .axaml style files,
~23k lines with C#) plus a separate CommonControls assembly for controls
Avalonia lacks. DataGrid / ColorPicker / Dock themes are separate packages.
GPUI equivalent: core tokens+bevel+controls on gpui-base, extras behind
feature flags.

Adopt:
- Semantic color tokens named exactly like Win32 SystemColors
  (ActiveCaption, GradientActiveCaption, Control, ControlDarkDark,
  Highlight, Info, GrayText, ...). Scheme = one struct of these.
- 14 shipped schemes: Standard (Win2000, face #d4d0c8, caption #0a246a→
  #a6caf0), Classic (Win98, face silver #c0c0c0, caption navy→#1084d0),
  Brick, Wheat, Marine, Sprouce, Plum, Rose, Storm, Desert, Eggplant,
  StarsAndStripes, Pumpkin. Port the values, keep the names.
- Metrics: scrollbar 16px, caption height 18, menu bar 18, font 11
  (small 9 / large 13), Tahoma with antialiasing disabled.
- ClassicBorderDecorator border-style enum (~20 kinds) as the spec for our
  Bevel element: Raised, RaisedPressed, RaisedFocused, Sunken, Etched
  (groupbox), Horizontal/VerticalLine, TabTop/Right/Left/Bottom,
  ThinRaised/ThinPressed (menu & toolbar hover — push buttons have no
  hover, toolbar/menu items do), AltRaised/AltPressed (scrollbar buttons),
  RadioButton, RaiseReversed, Thin*. Origin: dotnet/wpf Classic theme,
  MIT — keep attribution if the drawing logic is ported.
- Custom controls inventory: ClassicWindow chrome (also avoids Win11
  rounded corners), MessageBox (+classic sounds), ToolBar (16/24px icons,
  text down/right/none, toggle, grayscale disabled icons), ListView
  (Icon/SmallIcon/List), StatusBar, Rebar grip, AboutDialog, FontDialog,
  InputBox. Styled standard controls also include TreeView, TabControl,
  ComboBox, Slider, ProgressBar, Calendar/DatePicker, NumericUpDown,
  SplitButton, Expander, ToolTip, ContextMenu, ScrollBar.
- Samples as proof/marketing: Explorer clone, Notepad, VB6 IDE, demo
  gallery. gpui-98 should ship gallery + Notepad + Explorer-like samples.

Font gap: Classic.Avalonia disables AA; GPUI 0.3 TextRenderingMode only
offers PlatformDefault/Subpixel/Grayscale — no AA-off. Spike needed:
grayscale Tahoma 11px may be close enough; bitmap-font label rendering is
the fallback for exactness. Do not bundle MS fonts; VB6 sample embeds a
FontStruct MS Sans Serif recreation (license unclear for redistribution).

## AvaloniaVisualBasic6 — shell/MDI/designer reference

A VB6 IDE recreation built on Classic.Avalonia. Useful for the later
`shell` feature and control semantics, not for core styling:
- MDI child windows inside a parent frame, toolbox, properties grid,
  form designer with snap grid + resize adorner.
- VB control set/semantics: CommandButton (default/cancel), Frame,
  OptionButton, PictureBox, Shape, Timer, H/VScrollBar, Label, TextBox,
  ListBox, ComboBox, CheckBox.
- Property grid is a classic control missing from the first gpui-98 list;
  add it to 0.2 alongside TreeView/ListView.
