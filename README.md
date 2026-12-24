# gpui-98

「あの頃のウィンドウを、そのまま Rust で。」

A Windows 98 UI kit for [GPUI](https://gpui.rs): pixel bevels, classic
controls, and the original system-color schemes, so Rust desktop apps
can be built in that exact look — easily.

GPUI Kit gives you a polished modern design system. gpui-98 is the
opposite: silver `#c0c0c0`, navy title gradients, 1px bevels, dotted
focus rectangles, segmented progress bars, and no hover glow anywhere.
It builds on GPUI Kit's unstyled `gpui-base` primitives and owns the
whole presentation itself.

## Status

0.1 MVP in progress. The full control inventory — every classic
control, with implementation and pixel-verification status — is in
[docs/controls.md](docs/controls.md). Metrics and their sources are in
[docs/metrics.md](docs/metrics.md); font fidelity findings (including
what cannot be identical, and why) are in
[docs/font.md](docs/font.md).

Implemented in the MVP slice: window chrome, menu bar, toolbar,
button, checkbox, radio, group box, text box, combo box, list box,
tab control, progress bar, status bar, scrollbar, and all 14 classic
color schemes (Classic, Standard, Brick, Marine, Eggplant, …).

## Usage

```toml
[dependencies]
gpui-98 = "0.1"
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

Run the gallery:

```sh
cargo run --example gallery --features aliased-text
```

The `aliased-text` feature renders text the Windows 98 way: 1-bit
glyph masks, no antialiasing, including typed input text. It needs a
small patch to GPUI (`patches/gpui-aliased-text.patch`, vendored for
this repository's builds); downstream apps add the same
`[patch.crates-io]` entry to their workspace. See `docs/font.md`.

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

GPUI has no antialiasing-off text mode, so glyph edges are
grayscale-softened instead of aliased, and Microsoft fonts (MS Sans
Serif, MS UI Gothic, Gulim) are referenced by name, never bundled.
See [docs/font.md](docs/font.md) for the full analysis.

## Credits

Inspired by [Classic.Avalonia](https://github.com/BAndysc/Classic.Avalonia)
and [AvaloniaVisualBasic6](https://github.com/BAndysc/AvaloniaVisualBasic6)
by BAndysc (MIT); scheme values and the border-style inventory are
ported from there. Bevel edge order follows the WPF Classic theme
(MIT, .NET Foundation). Not affiliated with Microsoft; no Microsoft
assets are included.

## License

MIT OR Apache-2.0.
