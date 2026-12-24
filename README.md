# gpui-98

**English** | [日本語](README.ja.md) | [한국어](README.ko.md)

「あの頃のウィンドウを、そのまま Rust で。」

A Windows 98 UI kit for [GPUI](https://gpui.rs): pixel bevels, classic
controls, and the original system-color schemes, so Rust desktop apps
can be built in that exact look — easily.

![Explorer sample on Windows](captures/explorer-details-windows.png)

GPUI Kit gives you a polished modern design system. gpui-98 is the
opposite: silver `#c0c0c0`, navy title gradients, 1px bevels, dotted
focus rectangles, segmented progress bars, and no hover glow anywhere.
It builds on GPUI Kit's unstyled `gpui-base` primitives and owns the
whole presentation itself. No Microsoft assets are included; every
icon is original pixel art drawn in the same shapes.

![Component gallery on Windows](captures/gallery-windows.png)

## Status

Early (0.1), but the control inventory is complete: every classic
control below is implemented, with per-control notes and known
limitations in [docs/controls.md](docs/controls.md). Metrics and their
sources are in [docs/metrics.md](docs/metrics.md); the Explorer
sample's fidelity audit against real Windows 98 Explorer is in
[docs/explorer-fidelity.md](docs/explorer-fidelity.md); font fidelity
findings (including what cannot be identical, and why) are in
[docs/font.md](docs/font.md).

- **Standard controls**: window chrome, menu bar + context menus,
  toolbar, button, checkbox (incl. tri-state), radio, group box, label,
  text box (single/multiline/password), editable combo box, list box,
  tab control, progress bar (segmented/smooth), status bar, scrollbar,
  tooltip, icons / picture box.
- **Common controls (comctl32)**: TreeView, ListView (icon/small/list/
  details) + header, TrackBar, UpDown, Rebar, HotKey, Animation,
  DateTimePicker, MonthCal, IPAddress, Pager, ComboBoxEx.
- **Extended**: SplitButton / DropDownButton, Expander, ToggleButton /
  ToggleSwitch, AutoCompleteBox, SplitView / GridSplitter, Carousel,
  DataGrid, ColorPicker, Dock panels, PropertyGrid, Shape, Timer.
- **Dialogs**: MessageBox, InputBox, About, Font, Color, Open/Save
  file, Find/Replace, Print, PageSetup, Folder browser.
- **Shell** (`shell` feature): Desktop, Taskbar, Start menu, Tray +
  clock, MDI client/children.
- **Color schemes**: all 14 classic schemes — Classic, Standard, Brick,
  Wheat, Marine, Sprouce, Plum, Rose, Storm, Desert, Eggplant,
  StarsAndStripes, Pumpkin, Maple — with Win32 `SystemColors` token
  names, pixel-verified against the scheme tables.

![All 14 color schemes](captures/batch-f-schemes.png)

## Usage

Not on crates.io yet; depend on it from git:

```toml
[dependencies]
gpui-98 = { git = "https://github.com/Samek86/gpui-98" }
```

```rust
use gpui_98::prelude::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = Scheme::CLASSIC;
        ClassicWindow::new("メモ帳", scheme)
            .child(Button::new("ok", "&OK", scheme).default(true))
    }
}

fn main() {
    gpui_98::application().run(|cx| {
        gpui_98::init(cx);
        gpui_98::open_window("メモ帳", cx, |_, cx| cx.new(|_| Hello)).detach();
    });
}
```

Labels use Win32 access-key syntax: `"&File"` and `"ファイル(&F)"`
underline the key automatically.

### Samples

```sh
cargo run --example gallery                  # every control, paged
cargo run --example explorer -- [start-dir]  # working Explorer clone
cargo run --example minesweeper              # playable Minesweeper
cargo run --example notepad -- [file]        # working Notepad
cargo run --example desktop                  # desktop shell demo
```

The gallery pages through the whole inventory (core, comctl32,
extended, dialogs, shell, schemes, date controls); the Explorer sample
is a working file browser with tree, four view modes, address bar,
history, and context menus: copy/cut/paste (Ctrl+C/X/V), inline
rename (F2), new folder, delete to the recycle bin/trash after
confirmation, and drag-and-drop onto tree or list folders (move,
Ctrl for copy) all operate on real files. Minesweeper is fully
playable (LED counters, smiley, three difficulties, flag/question
marks, both-buttons chord, first click always safe); Notepad opens
and saves real files through the classic file dialog, with
find/replace, word wrap, a line/column status bar, and the font
dialog applied to the editor; the desktop demo puts the shell
pieces together — teal desktop icons, taskbar with start menu and
clock, and draggable mini windows. The sample UI is in Japanese,
as in the screenshots above.

![Desktop shell demo](captures/desktop.png)

![Minesweeper sample](captures/minesweeper.png)

### Text rendering

By default text renders grayscale-antialiased over the classic font
stack (Tahoma, then MS UI Gothic / Gulim, 11px): similar glyphs, smooth
edges, no subpixel fringe. That is a *similar-font* approximation, not
the original bitmap texture — Latin glyphs are Tahoma rather than
MS Sans Serif, and Microsoft fonts are referenced by name, never
bundled.

The exact 1-bit aliased bitmap texture is an explicit opt-in: the
`aliased-text` feature plus `gpui_98::init_aliased` (gallery:
`--features aliased-text` and `GPUI98_ALIASED=1`). It needs a small
patch to GPUI (`patches/gpui-aliased-text.patch`, vendored under
`vendor/gpui` for this repository's own builds). A patch declared here
does not propagate to downstream crates, so applications using
`aliased-text` must add the same `[patch.crates-io]` entry to their own
workspace `Cargo.toml`; without the patch the feature does not compile,
by design. See [docs/font.md](docs/font.md) for the full analysis and
the downstream snippet.

## Design rules

- Bevels are 1px filled quads, painted per side. No blur, no rounded
  corners (tabs and radio buttons excepted), no shadows.
- Push buttons have no hover state. Toolbar and menu items get the
  thin raised bevel on hover, exactly like the original.
- Integer UI scaling only (1x/2x/3x), so 1px lines never blur on
  HiDPI displays.
- Color tokens keep their Win32 `SystemColors` names; a scheme is the
  same table Windows used.

## Limitations

- Fonts are similar, not identical, by default (above); the 1-bit
  texture is opt-in and needs the GPUI patch in your workspace.
- Some controls are deliberately partial (e.g. no column drag-resize in
  Header, no drag redocking in Dock, MDI minimize/maximize are
  callbacks only); each is listed in
  [docs/controls.md](docs/controls.md).
- The Explorer sample performs real file operations (above), but has
  no undo, no multi-selection, and no shortcut creation. Its file
  clipboard is internal-first: files copied in the OS file manager
  paste in where GPUI supports reading them (Windows CF_HDROP read
  works), but GPUI's Windows clipboard ignores file paths on write,
  so copying from the sample *to* Explorer does not work on Windows
  yet.

## Credits

Inspired by [Classic.Avalonia](https://github.com/BAndysc/Classic.Avalonia)
and [AvaloniaVisualBasic6](https://github.com/BAndysc/AvaloniaVisualBasic6)
by BAndysc (MIT) — thank you; scheme values and the border-style
inventory are ported from there. Bevel edge order follows the WPF
Classic theme (MIT, .NET Foundation). `vendor/gpui` is a trimmed,
patched copy of the gpui 0.3.0 crate (Zed Industries, Apache-2.0; see
`vendor/README.md`). Not affiliated with Microsoft.

## License

MIT OR Apache-2.0 (see `LICENSE-MIT` / `LICENSE-APACHE`).
`vendor/gpui` remains Apache-2.0 under its own license file.
