//! gpui-98 Desktop sample: a Windows 98 shell demo in one window.
//!
//! Teal desktop with icons (マイ コンピュータ / ごみ箱 / エクスプローラ /
//! メモ帳 / マインスイーパ), taskbar with start menu and a live clock,
//! and draggable in-demo windows: double-click an icon (or pick from
//! the start menu) to open it, click a taskbar button to focus or
//! minimize, close from the caption button. The mini Explorer browses
//! the real home directory read-only; the mini Notepad edits text;
//! Minesweeper is a small playable board. Icons are the kit's own
//! pixel art; no Microsoft assets.
//!
//! Run: `cargo run --example desktop`
//! Capture helper: `GPUI98_DESKTOP_DEMO=1` opens Explorer + Notepad
//! windows up front; `GPUI98_DESKTOP_START=1` also opens the start menu.

use std::path::PathBuf;

use gpui_98::kit::base::input::{Textarea, TextareaState};
use gpui_98::kit::{
    App, Bounds, Context, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement,
    Render, Styled, WeakEntity, Window, canvas, div, fill, point, px, size,
};
use gpui_98::prelude::*;
use gpui_98::{BevelStyle, IconKind, Label, Rgb, Scheme, bevel_overlay, icon};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppKind {
    Computer,
    Trash,
    Explorer,
    Notepad,
    Mines,
}

impl AppKind {
    fn title(self) -> &'static str {
        match self {
            AppKind::Computer => "マイ コンピュータ",
            AppKind::Trash => "ごみ箱",
            AppKind::Explorer => "エクスプローラ",
            AppKind::Notepad => "メモ帳",
            AppKind::Mines => "マインスイーパ",
        }
    }
    fn icon(self) -> IconKind {
        match self {
            AppKind::Computer => IconKind::Computer,
            AppKind::Trash => IconKind::Trash,
            AppKind::Explorer => IconKind::FolderOpen,
            AppKind::Notepad => IconKind::Document,
            AppKind::Mines => IconKind::Star,
        }
    }
}

const APPS: [AppKind; 5] = [
    AppKind::Computer,
    AppKind::Trash,
    AppKind::Explorer,
    AppKind::Notepad,
    AppKind::Mines,
];

struct MiniWindow {
    kind: AppKind,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    minimized: bool,
}

struct DesktopDemo {
    scheme: Scheme,
    windows: Vec<MiniWindow>,
    /// Index into `windows` of the active (topmost) window.
    active: Option<usize>,
    selected_icon: Option<usize>,
    start_open: bool,
    clock: String,
    /// Drag state: (window index, grab offset x, grab offset y).
    drag: Option<(usize, f32, f32)>,
    notepad: Entity<TextareaState>,
    explorer_entries: Vec<(String, bool)>,
    mines: MiniMines,
    show_about: bool,
    cascade: usize,
}

/// Tiny 8x8/10 mines board for the demo window (full game:
/// `examples/minesweeper.rs`).
struct MiniMines {
    mine: [bool; 64],
    open: [bool; 64],
    flag: [bool; 64],
    started: bool,
    dead: bool,
    seed: u64,
}

impl MiniMines {
    fn new() -> Self {
        Self {
            mine: [false; 64],
            open: [false; 64],
            flag: [false; 64],
            started: false,
            dead: false,
            seed: 0x2545_f491,
        }
    }
    fn reset(&mut self) {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        *self = MiniMines::new();
        self.seed = self
            .seed
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
    }
    fn neighbors(i: usize) -> Vec<usize> {
        let (x, y) = ((i % 8) as isize, (i / 8) as isize);
        let mut out = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if (0..8).contains(&nx) && (0..8).contains(&ny) {
                    out.push((ny * 8 + nx) as usize);
                }
            }
        }
        out
    }
    fn around(&self, i: usize) -> usize {
        Self::neighbors(i).iter().filter(|&&n| self.mine[n]).count()
    }
    fn click(&mut self, i: usize) {
        if self.dead || self.open[i] || self.flag[i] {
            return;
        }
        if !self.started {
            self.started = true;
            let mut banned = vec![i];
            banned.extend(Self::neighbors(i));
            let mut s = self.seed | 1;
            let mut placed = 0;
            while placed < 10 {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                let pos = (s % 64) as usize;
                if !self.mine[pos] && !banned.contains(&pos) {
                    self.mine[pos] = true;
                    placed += 1;
                }
            }
        }
        if self.mine[i] {
            self.open[i] = true;
            self.dead = true;
            return;
        }
        let mut stack = vec![i];
        while let Some(c) = stack.pop() {
            if self.open[c] || self.flag[c] {
                continue;
            }
            self.open[c] = true;
            if self.around(c) == 0 {
                stack.extend(Self::neighbors(c));
            }
        }
    }
}

impl DesktopDemo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let notepad = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx);
            state.set_value(
                "メモ帳（デモ）\r\n\r\nここに文字を入力できます。\r\n本物は examples/notepad.rs です。",
                window,
                cx,
            );
            state
        });
        let mut this = Self {
            scheme: Scheme::CLASSIC,
            windows: Vec::new(),
            active: None,
            selected_icon: None,
            start_open: std::env::var_os("GPUI98_DESKTOP_START").is_some(),
            clock: clock_string(),
            drag: None,
            notepad,
            explorer_entries: home_listing(),
            mines: MiniMines::new(),
            show_about: false,
            cascade: 0,
        };
        if std::env::var_os("GPUI98_DESKTOP_DEMO").is_some() {
            this.open_app(AppKind::Explorer);
            this.open_app(AppKind::Notepad);
        }
        this
    }

    fn open_app(&mut self, kind: AppKind) {
        if let Some(i) = self.windows.iter().position(|w| w.kind == kind) {
            self.windows[i].minimized = false;
            self.focus(i);
            return;
        }
        let (w, h) = match kind {
            AppKind::Explorer | AppKind::Computer => (380.0, 260.0),
            AppKind::Notepad => (340.0, 240.0),
            AppKind::Mines => (172.0, 232.0),
            AppKind::Trash => (300.0, 200.0),
        };
        let offset = (self.cascade % 5) as f32 * 24.0;
        self.cascade += 1;
        self.windows.push(MiniWindow {
            kind,
            x: 120.0 + offset,
            y: 40.0 + offset,
            w,
            h,
            minimized: false,
        });
        let i = self.windows.len() - 1;
        self.focus(i);
    }

    /// Bring window `i` to the top and make it active.
    fn focus(&mut self, i: usize) {
        let win = self.windows.remove(i);
        self.windows.push(win);
        self.active = Some(self.windows.len() - 1);
    }

    fn close(&mut self, i: usize) {
        self.windows.remove(i);
        self.active = if self.windows.is_empty() {
            None
        } else {
            Some(self.windows.len() - 1)
        };
    }
}

impl Render for DesktopDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let weak: WeakEntity<Self> = cx.entity().downgrade();

        let desktop = Desktop::new("desktop", scheme)
            .icons(
                APPS.iter()
                    .map(|app| DesktopIcon::new(app.title(), app.icon()))
                    .collect(),
            )
            .selected(self.selected_icon)
            .on_select({
                let weak = weak.clone();
                move |i, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.selected_icon = Some(i);
                        cx.notify();
                    });
                }
            })
            .on_open({
                let weak = weak.clone();
                move |i, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.open_app(APPS[i]);
                        cx.notify();
                    });
                }
            });

        // Mini windows, bottom to top.
        let mut window_els = Vec::new();
        for (i, win) in self.windows.iter().enumerate() {
            if win.minimized {
                continue;
            }
            let is_active = self.active == Some(i);
            let body = self.window_body(win.kind, win.h, &weak);
            let caption = div()
                .id(("caption", i))
                .h(px(18.0))
                .flex_none()
                .bg(if is_active {
                    scheme.active_caption
                } else {
                    scheme.inactive_caption
                })
                .flex()
                .flex_row()
                .items_center()
                .pl(px(2.0))
                .pr(px(2.0))
                .on_mouse_down(MouseButton::Left, {
                    let weak = weak.clone();
                    move |event, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.focus(i);
                            let top = this.windows.len() - 1;
                            let w = &this.windows[top];
                            this.drag = Some((
                                top,
                                f32::from(event.position.x) - w.x,
                                f32::from(event.position.y) - w.y,
                            ));
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .flex_none()
                        .mr(px(4.0))
                        .child(icon(win.kind.icon(), 16.0, scheme, false)),
                )
                .child(
                    div().flex_1().overflow_hidden().child(
                        Label::new(win.kind.title(), scheme)
                            .bold(true)
                            .color(if is_active {
                                scheme.active_caption_text
                            } else {
                                scheme.inactive_caption_text
                            }),
                    ),
                )
                .child(caption_button("_", scheme, {
                    let weak = weak.clone();
                    move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if i < this.windows.len() {
                                this.windows[i].minimized = true;
                                this.active = (0..this.windows.len())
                                    .rev()
                                    .find(|&j| !this.windows[j].minimized);
                            }
                            cx.notify();
                        });
                    }
                }))
                .child(caption_button("×", scheme, {
                    let weak = weak.clone();
                    move |_, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if i < this.windows.len() {
                                this.close(i);
                            }
                            cx.notify();
                        });
                    }
                }));
            window_els.push(
                div()
                    .id(("mini-window", i))
                    .absolute()
                    .left(px(win.x))
                    .top(px(win.y))
                    .w(px(win.w))
                    .h(px(win.h))
                    .bg(scheme.control)
                    .p(px(3.0))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, {
                        let weak = weak.clone();
                        move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                if i < this.windows.len() && this.active != Some(i) {
                                    this.focus(i);
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .child(caption)
                    .child(body)
                    .child(bevel_overlay(BevelStyle::Raised, scheme))
                    .into_any_element(),
            );
        }

        let tasks: Vec<TaskItem> = self
            .windows
            .iter()
            .map(|w| TaskItem::new(w.kind.title()).icon(w.kind.icon()))
            .collect();
        let taskbar = Taskbar::new("taskbar", scheme)
            .tasks(tasks)
            .active_task(self.active.filter(|&i| !self.windows[i].minimized))
            .clock(self.clock.clone())
            .tray_icons(vec![IconKind::Clock])
            .start_open(self.start_open)
            .start_banner("gpui-98")
            .start_menu(vec![
                StartMenuItem::new("explorer", "エクスプローラ", IconKind::FolderOpen),
                StartMenuItem::new("notepad", "メモ帳", IconKind::Document),
                StartMenuItem::new("mines", "マインスイーパ", IconKind::Star),
                StartMenuItem::separator(),
                StartMenuItem::new("about", "gpui-98 について", IconKind::Info),
                StartMenuItem::new("exit", "終了", IconKind::Key),
            ])
            .on_start({
                let weak = weak.clone();
                move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.start_open = !this.start_open;
                        cx.notify();
                    });
                }
            })
            .on_start_select({
                let weak = weak.clone();
                move |id, window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.start_open = false;
                        match id.as_str() {
                            "explorer" => this.open_app(AppKind::Explorer),
                            "notepad" => this.open_app(AppKind::Notepad),
                            "mines" => this.open_app(AppKind::Mines),
                            "about" => this.show_about = true,
                            "exit" => window.remove_window(),
                            _ => {}
                        }
                        cx.notify();
                    });
                }
            })
            .on_task({
                let weak = weak.clone();
                move |i, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if i >= this.windows.len() {
                            return;
                        }
                        if this.active == Some(i) && !this.windows[i].minimized {
                            this.windows[i].minimized = true;
                            this.active = (0..this.windows.len())
                                .rev()
                                .find(|&j| !this.windows[j].minimized);
                        } else {
                            this.windows[i].minimized = false;
                            this.focus(i);
                        }
                        cx.notify();
                    });
                }
            });

        // 1s clock tick (only notifies when the minute changes).
        let timer = Timer::new("desktop-clock")
            .interval_ms(1000)
            .running(true)
            .on_tick({
                let weak = weak.clone();
                move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        let now = clock_string();
                        if now != this.clock {
                            this.clock = now;
                            cx.notify();
                        }
                    });
                }
            });

        let about = self.show_about.then(|| {
            div()
                .id("about-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    AboutDialog::new(
                        "about",
                        "gpui-98 デスクトップ",
                        "シェル デモ",
                        "Copyright (C) 2026 Samek86",
                        scheme,
                    )
                    .on_ok({
                        let weak = weak.clone();
                        move |_, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.show_about = false;
                                cx.notify();
                            });
                        }
                    }),
                )
        });

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .on_mouse_move({
                let weak = weak.clone();
                move |event, _, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let _ = weak.update(cx, |this, cx| {
                        if let Some((i, grab_x, grab_y)) = this.drag
                            && i < this.windows.len()
                        {
                            this.windows[i].x = (f32::from(event.position.x) - grab_x).max(0.0);
                            this.windows[i].y = (f32::from(event.position.y) - grab_y).max(0.0);
                            cx.notify();
                        }
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let weak = weak.clone();
                move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.drag = None;
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(desktop)
                    .children(window_els),
            )
            .child(taskbar)
            .child(timer)
            .children(about)
    }
}

impl DesktopDemo {
    fn window_body(
        &self,
        kind: AppKind,
        win_h: f32,
        weak: &WeakEntity<Self>,
    ) -> gpui_98::kit::AnyElement {
        let scheme = self.scheme;
        match kind {
            AppKind::Explorer | AppKind::Computer => {
                let items: Vec<ListViewItem> = self
                    .explorer_entries
                    .iter()
                    .map(|(name, is_dir)| {
                        ListViewItem::new(name.clone()).icon(if *is_dir {
                            IconKind::Folder
                        } else {
                            IconKind::File
                        })
                    })
                    .collect();
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(px(4.0))
                            .child(Label::new(
                                if kind == AppKind::Computer {
                                    "マイ コンピュータ（ホーム フォルダ）"
                                } else {
                                    "ホーム フォルダ（読み取り専用デモ）"
                                },
                                scheme,
                            )),
                    )
                    .child(
                        div().flex_1().min_h(px(0.0)).child(
                            ListView::new("mini-explorer", scheme)
                                .mode(ListViewMode::SmallIcon)
                                // caption 18 + header 18 + frame padding 6
                                .height((win_h - 42.0).max(60.0))
                                .items(items),
                        ),
                    )
                    .into_any_element()
            }
            AppKind::Notepad => div()
                .flex_1()
                .min_h(px(0.0))
                .relative()
                .bg(scheme.window)
                .text_color(scheme.window_text)
                .text_size(px(12.0))
                .px(px(3.0))
                .py(px(2.0))
                .child(div().size_full().child(Textarea::new(&self.notepad)))
                .child(bevel_overlay(BevelStyle::Sunken, scheme))
                .into_any_element(),
            AppKind::Trash => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(icon(IconKind::Trash, 32.0, scheme, false))
                .child(Label::new("ごみ箱は空です。", scheme))
                .into_any_element(),
            AppKind::Mines => {
                let mut rows = Vec::new();
                for y in 0..8 {
                    let mut cells = Vec::new();
                    for x in 0..8 {
                        let i = y * 8 + x;
                        let mut cell = div()
                            .id(("mini-cell", i))
                            .relative()
                            .w(px(16.0))
                            .h(px(16.0))
                            .flex_none()
                            .bg(scheme.control)
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_mouse_down(MouseButton::Left, {
                                let weak = weak.clone();
                                move |_, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.mines.click(i);
                                        cx.notify();
                                    });
                                }
                            })
                            .on_mouse_down(MouseButton::Right, {
                                let weak = weak.clone();
                                move |_, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        if !this.mines.open[i] {
                                            this.mines.flag[i] = !this.mines.flag[i];
                                        }
                                        cx.notify();
                                    });
                                }
                            });
                        if self.mines.open[i] {
                            if self.mines.mine[i] {
                                cell = cell.bg(Rgb(0xff0000)).child(mine_glyph());
                            } else {
                                let n = self.mines.around(i);
                                if n > 0 {
                                    cell = cell.child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(gpui_98::kit::FontWeight::BOLD)
                                            .text_color(NUMBER_COLORS[n])
                                            .child(n.to_string()),
                                    );
                                }
                            }
                        } else {
                            if self.mines.flag[i] {
                                cell = cell.child(flag_glyph());
                            }
                            cell = cell.child(bevel_overlay(BevelStyle::Raised, scheme));
                        }
                        cells.push(cell);
                    }
                    rows.push(div().flex().flex_row().children(cells));
                }
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .pt(px(6.0))
                    .child(
                        Button::new("mini-mines-reset", "リセット", scheme)
                            .min_width(75.0)
                            .on_click({
                                let weak = weak.clone();
                                move |_, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.mines.reset();
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .children(rows)
                            .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                    )
                    .child(Label::new(
                        if self.mines.dead {
                            "爆発しました。リセットしてください。"
                        } else {
                            "左クリックで開く / 右クリックで旗"
                        },
                        scheme,
                    ))
                    .into_any_element()
            }
        }
    }
}

const NUMBER_COLORS: [Rgb; 9] = [
    Rgb(0xc0c0c0),
    Rgb(0x0000ff),
    Rgb(0x007b00),
    Rgb(0xff0000),
    Rgb(0x00007b),
    Rgb(0x7b0000),
    Rgb(0x007b7b),
    Rgb(0x000000),
    Rgb(0x7b7b7b),
];

fn caption_button(
    glyph: &'static str,
    scheme: Scheme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(glyph)
        .relative()
        .w(px(16.0))
        .h(px(14.0))
        .flex_none()
        .ml(px(2.0))
        .bg(scheme.control)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(gpui_98::kit::FontWeight::BOLD)
                .text_color(scheme.control_text)
                .child(glyph),
        )
        .child(bevel_overlay(BevelStyle::AltRaised, scheme))
}

fn mine_glyph() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let black = Rgb(0x000000);
            for (dx, dy, w, h) in [
                (7.0, 1.0, 2.0, 14.0),
                (1.0, 7.0, 14.0, 2.0),
                (5.0, 5.0, 6.0, 6.0),
            ] {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + dx), px(oy + dy)), size(px(w), px(h))),
                    black,
                ));
            }
            window.paint_quad(fill(
                Bounds::new(point(px(ox + 6.0), px(oy + 6.0)), size(px(2.0), px(2.0))),
                Rgb(0xffffff),
            ));
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .flex_none()
}

fn flag_glyph() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            for (dx, dy, w, h, color) in [
                (7.0, 2.0, 1.0, 9.0, Rgb(0x000000)),
                (3.0, 2.0, 4.0, 1.0, Rgb(0xff0000)),
                (3.0, 3.0, 5.0, 2.0, Rgb(0xff0000)),
                (4.0, 5.0, 4.0, 1.0, Rgb(0xff0000)),
                (5.0, 11.0, 5.0, 1.0, Rgb(0x000000)),
                (4.0, 12.0, 7.0, 2.0, Rgb(0x000000)),
            ] {
                window.paint_quad(fill(
                    Bounds::new(point(px(ox + dx), px(oy + dy)), size(px(w), px(h))),
                    color,
                ));
            }
        },
    )
    .w(px(16.0))
    .h(px(16.0))
    .flex_none()
}

fn home_listing() -> Vec<(String, bool)> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&home) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                dirs.push((name, true));
            } else {
                files.push((name, false));
            }
        }
    }
    dirs.sort();
    files.sort();
    dirs.into_iter().chain(files).take(60).collect()
}

/// "14:05" in Japan time (UTC+9) from the Unix clock; no date crate.
fn clock_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let tod = (secs + 9 * 3600).rem_euclid(86400);
    format!("{}:{:02}", tod / 3600, tod % 3600 / 60)
}

fn main() {
    gpui_98::application().run(move |cx| {
        gpui_98::init(cx);
        let bounds = Bounds::new(point(px(30.0), px(20.0)), size(px(800.0), px(600.0)));
        let options = gpui_98::kit::WindowOptions {
            window_bounds: Some(gpui_98::kit::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_98::kit::TitlebarOptions {
                title: Some("gpui-98 デスクトップ".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(gpui_98::kit::WindowDecorations::Client),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_98::kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| DesktopDemo::new(window, cx))
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_mines_first_click_safe() {
        let mut mines = MiniMines::new();
        mines.click(27);
        assert!(!mines.dead);
        assert_eq!(mines.mine.iter().filter(|&&m| m).count(), 10);
        assert!(mines.open[27]);
    }

    #[test]
    fn clock_format() {
        // clock_string uses the real clock; just check shape.
        let text = clock_string();
        assert!(text.contains(':'), "{text}");
    }
}
