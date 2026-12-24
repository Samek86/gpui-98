//! gpui-98 Notepad sample: a working Windows 98 メモ帳 clone.
//!
//! Real file open/save through the classic file dialog (directory
//! listing read from disk), find/replace with direction and case
//! options, word-wrap toggle, status bar with line/column, font dialog
//! applied to the editor, date/time insert (F5), and an unsaved-changes
//! prompt. The editor is gpui-base's textarea in a sunken classic frame.
//!
//! Run: `cargo run --example notepad -- [file]`
//! Capture helper: `GPUI98_NOTEPAD_DEMO=1` loads sample text.

use std::path::PathBuf;

use gpui_98::kit::base::input::{Copy, Cut, InputEvent, Paste, Textarea, TextareaState, Undo};
use gpui_98::kit::{
    App, Bounds, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, Render, Styled, Subscription, WeakEntity, Window, div, point, px,
    size,
};
use gpui_98::prelude::*;
use gpui_98::{BevelStyle, IconKind, Scheme, bevel_overlay};

#[derive(Clone, PartialEq)]
enum Dialog {
    None,
    Open,
    SaveAs,
    Find,
    Replace,
    Font,
    About,
    /// Unsaved-changes prompt; the pending action runs on はい/いいえ.
    Confirm(Pending),
    Message(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Pending {
    New,
    Open,
    Exit,
}

struct Notepad {
    scheme: Scheme,
    editor: Entity<TextareaState>,
    path: Option<PathBuf>,
    dirty: bool,
    wrap: bool,
    show_status: bool,
    font: FontChoice,
    dialog: Dialog,
    /// Directory shown in the file dialog.
    browse_dir: PathBuf,
    _sub: Subscription,
}

impl Notepad {
    fn new(start: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| TextareaState::new(window, cx));
        let sub = cx.subscribe_in(&editor, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::Change) && !this.dirty {
                this.dirty = true;
                cx.notify();
            }
        });
        let mut this = Self {
            scheme: Scheme::CLASSIC,
            editor,
            path: None,
            dirty: false,
            wrap: true,
            show_status: true,
            font: FontChoice {
                family: "MS Gothic".to_string(),
                size: 12.0,
                bold: false,
                italic: false,
            },
            dialog: Dialog::None,
            browse_dir: home_dir(),
            _sub: sub,
        };
        if let Some(path) = start {
            this.load(path, window, cx);
        } else if std::env::var_os("GPUI98_NOTEPAD_DEMO").is_some() {
            let text = "メモ帳サンプル\r\n\
                \r\n\
                これは gpui-98 のメモ帳サンプルです。\r\n\
                ファイルの読み込み・保存、検索と置換、\r\n\
                右端で折り返す、フォントの変更ができます。\r\n\
                \r\n\
                The quick brown fox jumps over the lazy dog.\r\n\
                0123456789\r\n";
            this.editor.update(cx, |state, cx| {
                state.set_value(text, window, cx);
            });
            this.path = Some(PathBuf::from("サンプル.txt"));
        }
        this
    }

    fn title(&self) -> String {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "無題".to_string());
        format!("{name} - メモ帳")
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                self.editor.update(cx, |state, cx| {
                    state.set_value(text, window, cx);
                });
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    self.browse_dir = parent.to_path_buf();
                }
                self.path = Some(path);
                self.dirty = false;
            }
            Err(err) => {
                self.dialog =
                    Dialog::Message(format!("{} を開けませんでした。\n{err}", path.display()));
            }
        }
        cx.notify();
    }

    /// Save to `path`; returns false (and shows a message) on error.
    fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> bool {
        let text = self.editor.read(cx).value().to_string();
        match std::fs::write(&path, text) {
            Ok(()) => {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    self.browse_dir = parent.to_path_buf();
                }
                self.path = Some(path);
                self.dirty = false;
                cx.notify();
                true
            }
            Err(err) => {
                self.dialog = Dialog::Message(format!(
                    "{} に保存できませんでした。\n{err}",
                    path.display()
                ));
                cx.notify();
                false
            }
        }
    }

    fn new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        self.path = None;
        self.dirty = false;
        cx.notify();
    }

    /// Gate an action behind the unsaved-changes prompt.
    fn request(&mut self, pending: Pending, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty {
            self.dialog = Dialog::Confirm(pending);
            cx.notify();
        } else {
            self.perform(pending, window, cx);
        }
    }

    fn perform(&mut self, pending: Pending, window: &mut Window, cx: &mut Context<Self>) {
        match pending {
            Pending::New => self.new_document(window, cx),
            Pending::Open => {
                self.dialog = Dialog::Open;
                cx.notify();
            }
            Pending::Exit => window.remove_window(),
        }
    }

    fn find_next(&mut self, needle: &str, options: FindOptions, cx: &mut Context<Self>) {
        if needle.is_empty() {
            return;
        }
        let text = self.editor.read(cx).value().to_string();
        let (from, _) = {
            let range = self.editor.read(cx).selected_range();
            (range.start, range.end)
        };
        match find_in(&text, needle, from, &options) {
            Some(range) => {
                self.editor.update(cx, |state, cx| {
                    state.set_selected_range(range, cx);
                });
            }
            None => {
                self.dialog = Dialog::Message(format!("\"{needle}\" が見つかりませんでした。"));
            }
        }
        cx.notify();
    }

    fn replace_current(
        &mut self,
        needle: &str,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // If the selection is the needle, replace it, then find next.
        let selected = self.editor.read(cx).selected_value().to_string();
        if selected.eq_ignore_ascii_case(needle) && !needle.is_empty() {
            self.editor.update(cx, |state, cx| {
                state.replace(replacement.to_string(), window, cx);
            });
            self.dirty = true;
        }
        self.find_next(
            needle,
            FindOptions {
                direction_down: true,
                match_case: false,
                whole_word: false,
            },
            cx,
        );
    }

    fn replace_all(
        &mut self,
        needle: &str,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if needle.is_empty() {
            return;
        }
        let text = self.editor.read(cx).value().to_string();
        let count = text.matches(needle).count();
        if count == 0 {
            self.dialog = Dialog::Message(format!("\"{needle}\" が見つかりませんでした。"));
            cx.notify();
            return;
        }
        let replaced = text.replace(needle, replacement);
        self.editor.update(cx, |state, cx| {
            state.replace_all(replaced, window, cx);
        });
        self.dirty = true;
        self.dialog = Dialog::Message(format!("{count} 件を置換しました。"));
        cx.notify();
    }

    fn insert_datetime(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stamp = local_datetime_string();
        self.editor.update(cx, |state, cx| {
            state.replace(stamp, window, cx);
        });
        self.dirty = true;
        cx.notify();
    }

    fn set_wrap(&mut self, wrap: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.wrap = wrap;
        self.editor.update(cx, |state, cx| {
            state.set_soft_wrap(wrap, window, cx);
        });
        cx.notify();
    }

    /// Route an editor action (Undo/Cut/Copy/Paste) to the textarea
    /// through its focus handle, like the keybinding would.
    fn dispatch(
        &mut self,
        action: &dyn gpui_98::kit::Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = self.editor.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        handle.dispatch_action(action, window, cx);
        cx.notify();
    }

    fn on_menu(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "new" => self.request(Pending::New, window, cx),
            "open" => self.request(Pending::Open, window, cx),
            "save" => match self.path.clone() {
                Some(path) => {
                    self.save_to(path, cx);
                }
                None => {
                    self.dialog = Dialog::SaveAs;
                    cx.notify();
                }
            },
            "save-as" => {
                self.dialog = Dialog::SaveAs;
                cx.notify();
            }
            "exit" => self.request(Pending::Exit, window, cx),
            "undo" => self.dispatch(&Undo, window, cx),
            "cut" => self.dispatch(&Cut, window, cx),
            "copy" => self.dispatch(&Copy, window, cx),
            "paste" => self.dispatch(&Paste, window, cx),
            "select-all" => {
                self.editor.update(cx, |state, cx| {
                    state.select_all(window, cx);
                });
                cx.notify();
            }
            "datetime" => self.insert_datetime(window, cx),
            "find" => {
                self.dialog = Dialog::Find;
                cx.notify();
            }
            "replace" => {
                self.dialog = Dialog::Replace;
                cx.notify();
            }
            "wrap" => {
                let wrap = !self.wrap;
                self.set_wrap(wrap, window, cx);
            }
            "font" => {
                self.dialog = Dialog::Font;
                cx.notify();
            }
            "status" => {
                self.show_status = !self.show_status;
                cx.notify();
            }
            "about" => {
                self.dialog = Dialog::About;
                cx.notify();
            }
            _ => {}
        }
    }

    fn file_listing(&self) -> Vec<(String, String, bool)> {
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.browse_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir {
                    dirs.push((name, String::new(), true));
                } else {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    files.push((name, format!("{} KB", size.div_ceil(1024).max(1)), false));
                }
            }
        }
        dirs.sort();
        files.sort();
        dirs.into_iter().chain(files).collect()
    }

    fn dialog_overlay(&self, weak: &WeakEntity<Self>) -> Option<gpui_98::kit::AnyElement> {
        let scheme = self.scheme;
        let close = {
            let weak = weak.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    this.dialog = Dialog::None;
                    cx.notify();
                });
            }
        };
        let body: gpui_98::kit::AnyElement = match &self.dialog {
            Dialog::None => return None,
            Dialog::Open | Dialog::SaveAs => {
                let save = self.dialog == Dialog::SaveAs;
                FileDialog::new("filedlg", scheme)
                    .mode(if save {
                        FileDialogMode::Save
                    } else {
                        FileDialogMode::Open
                    })
                    .title(if save {
                        "名前を付けて保存"
                    } else {
                        "ファイルを開く"
                    })
                    .directory(self.browse_dir.to_string_lossy().into_owned())
                    .files(self.file_listing())
                    .file_types(vec![
                        "テキスト文書 (*.txt)".into(),
                        "すべてのファイル (*.*)".into(),
                    ])
                    .on_navigate({
                        let weak = weak.clone();
                        move |dir, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.browse_dir = PathBuf::from(dir);
                                cx.notify();
                            });
                        }
                    })
                    .on_ok({
                        let weak = weak.clone();
                        move |path, window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.dialog = Dialog::None;
                                if save {
                                    this.save_to(PathBuf::from(path), cx);
                                } else {
                                    this.load(PathBuf::from(path), window, cx);
                                }
                            });
                        }
                    })
                    .on_cancel(close)
                    .into_any_element()
            }
            Dialog::Find | Dialog::Replace => {
                let replace = self.dialog == Dialog::Replace;
                FindReplaceDialog::new("finddlg", scheme)
                    .replace(replace)
                    .on_find_options({
                        let weak = weak.clone();
                        move |needle, options, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.find_next(&needle, options, cx);
                            });
                        }
                    })
                    .on_replace({
                        let weak = weak.clone();
                        move |needle, replacement, window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.replace_current(&needle, &replacement, window, cx);
                            });
                        }
                    })
                    .on_replace_all({
                        let weak = weak.clone();
                        move |needle, replacement, window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.replace_all(&needle, &replacement, window, cx);
                            });
                        }
                    })
                    .on_close(close)
                    .into_any_element()
            }
            Dialog::Font => FontDialog::new("fontdlg", scheme)
                .value(self.font.clone())
                .on_change({
                    let weak = weak.clone();
                    move |choice, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.font = choice;
                            cx.notify();
                        });
                    }
                })
                .on_ok({
                    let weak = weak.clone();
                    move |choice, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.font = choice;
                            this.dialog = Dialog::None;
                            cx.notify();
                        });
                    }
                })
                .on_cancel(close)
                .into_any_element(),
            Dialog::About => AboutDialog::new(
                "about",
                "メモ帳",
                "gpui-98 サンプル",
                "Copyright (C) 2026 Samek86",
                scheme,
            )
            .on_ok(close)
            .into_any_element(),
            Dialog::Confirm(pending) => {
                let pending = *pending;
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "無題".to_string());
                MessageBox::new(
                    "confirm",
                    "メモ帳",
                    format!("{name} への変更を保存しますか？"),
                    scheme,
                )
                .icon(MessageBoxIcon::Warning)
                .buttons(vec![
                    "はい(&Y)".to_string(),
                    "いいえ(&N)".to_string(),
                    "キャンセル".to_string(),
                ])
                .on_button({
                    let weak = weak.clone();
                    move |button, window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.dialog = Dialog::None;
                            match button {
                                0 => {
                                    // はい: save first (dialog if unnamed).
                                    match this.path.clone() {
                                        Some(path) => {
                                            if this.save_to(path, cx) {
                                                this.perform(pending, window, cx);
                                            }
                                        }
                                        None => {
                                            this.dialog = Dialog::SaveAs;
                                            cx.notify();
                                        }
                                    }
                                }
                                1 => this.perform(pending, window, cx),
                                _ => cx.notify(),
                            }
                        });
                    }
                })
                .into_any_element()
            }
            Dialog::Message(text) => MessageBox::new("message", "メモ帳", text.clone(), scheme)
                .icon(MessageBoxIcon::Information)
                .buttons(vec!["OK".to_string()])
                .on_button(move |_, window, cx| close(window, cx))
                .into_any_element(),
        };
        Some(
            div()
                .id("dialog-overlay")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(body)
                .into_any_element(),
        )
    }
}

impl Render for Notepad {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let weak: WeakEntity<Self> = cx.entity().downgrade();

        let menus = vec![
            Menu::new(
                "ファイル(&F)",
                vec![
                    MenuItem::new("new", "新規作成(&N)\tCtrl+N"),
                    MenuItem::new("open", "開く(&O)...\tCtrl+O"),
                    MenuItem::new("save", "上書き保存(&S)\tCtrl+S"),
                    MenuItem::new("save-as", "名前を付けて保存(&A)..."),
                    MenuItem::separator(),
                    MenuItem::new("exit", "メモ帳の終了(&X)"),
                ],
            ),
            Menu::new(
                "編集(&E)",
                vec![
                    MenuItem::new("undo", "元に戻す(&U)\tCtrl+Z"),
                    MenuItem::separator(),
                    MenuItem::new("cut", "切り取り(&T)\tCtrl+X"),
                    MenuItem::new("copy", "コピー(&C)\tCtrl+C"),
                    MenuItem::new("paste", "貼り付け(&P)\tCtrl+V"),
                    MenuItem::separator(),
                    MenuItem::new("find", "検索(&F)...\tCtrl+F"),
                    MenuItem::new("replace", "置換(&R)...\tCtrl+H"),
                    MenuItem::separator(),
                    MenuItem::new("select-all", "すべて選択(&A)\tCtrl+A"),
                    MenuItem::new("datetime", "日付と時刻(&D)\tF5"),
                ],
            ),
            Menu::new(
                "書式(&O)",
                vec![
                    MenuItem::new("wrap", "右端で折り返す(&W)").checked(self.wrap),
                    MenuItem::new("font", "フォント(&F)..."),
                ],
            ),
            Menu::new(
                "表示(&V)",
                vec![MenuItem::new("status", "ステータス バー(&S)").checked(self.show_status)],
            ),
            Menu::new(
                "ヘルプ(&H)",
                vec![MenuItem::new("about", "バージョン情報(&A)")],
            ),
        ];
        let menu_bar = MenuBar::new("menubar", scheme).menus(menus).on_select({
            let weak = weak.clone();
            move |id, window, cx| {
                let _ = weak.update(cx, |this, cx| this.on_menu(&id, window, cx));
            }
        });

        // Editor with the chosen font, in a sunken classic frame.
        let font = gpui_98::kit::Font {
            family: self.font.family.clone().into(),
            features: gpui_98::kit::FontFeatures::default(),
            fallbacks: Some(gpui_98::kit::FontFallbacks::from_fonts(vec![
                "MS UI Gothic".to_string(),
                "Gulim".to_string(),
                "sans-serif".to_string(),
            ])),
            weight: if self.font.bold {
                gpui_98::kit::FontWeight::BOLD
            } else {
                gpui_98::kit::FontWeight::NORMAL
            },
            style: if self.font.italic {
                gpui_98::kit::FontStyle::Italic
            } else {
                gpui_98::kit::FontStyle::Normal
            },
        };
        // ClassicWindow sizes to content, so the editor height comes
        // from the viewport minus chrome (frame, caption, menu,
        // padding, status bar).
        let editor_h = (f32::from(window.viewport_size().height)
            - if self.show_status { 72.0 } else { 50.0 })
        .max(60.0);
        let editor = div()
            .relative()
            .h(px(editor_h))
            .flex_none()
            .bg(scheme.window)
            .text_color(scheme.window_text)
            .font(font)
            .text_size(px(self.font.size.max(8.0)))
            .line_height(gpui_98::kit::relative(1.25))
            .px(px(3.0))
            .py(px(2.0))
            .child(div().size_full().child(Textarea::new(&self.editor)))
            .child(bevel_overlay(BevelStyle::Sunken, scheme));

        let pos = self.editor.read(cx).cursor_position();
        let status = self.show_status.then(|| {
            StatusBar::new(scheme)
                .panel(
                    if self.dirty {
                        "変更あり".to_string()
                    } else {
                        "準備完了".to_string()
                    },
                    None,
                )
                .panel(
                    format!("{} 行、{} 列", pos.line + 1, pos.character + 1),
                    Some(120.0),
                )
                .size_grip(true)
        });

        div()
            .relative()
            .size_full()
            .child(
                ClassicWindow::new(self.title(), scheme)
                    .icon(IconKind::Document)
                    .child(menu_bar)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .p(px(2.0))
                            .gap(px(2.0))
                            .child(editor)
                            .children(status),
                    ),
            )
            .children(self.dialog_overlay(&weak))
    }
}

// ------------------------------------------------------------ helpers

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p: &PathBuf| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Find `needle` from byte offset `from` (wrapping), honoring options.
/// Returns a byte range. Whole-word checks ASCII word boundaries.
fn find_in(
    text: &str,
    needle: &str,
    from: usize,
    options: &FindOptions,
) -> Option<std::ops::Range<usize>> {
    if needle.is_empty() || text.is_empty() {
        return None;
    }
    let hay = if options.match_case {
        text.to_string()
    } else {
        text.to_lowercase()
    };
    let pin = if options.match_case {
        needle.to_string()
    } else {
        needle.to_lowercase()
    };
    let word_ok = |start: usize, end: usize| {
        if !options.whole_word {
            return true;
        }
        let before = hay[..start].chars().next_back();
        let after = hay[end..].chars().next();
        let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        boundary(before) && boundary(after)
    };
    if options.direction_down {
        let start_at = (from + 1).min(hay.len());
        // Search from cursor+1, then wrap to the beginning.
        for base in [start_at, 0] {
            let mut offset = base;
            while let Some(found) = hay[offset..].find(&pin) {
                let start = offset + found;
                let end = start + pin.len();
                if word_ok(start, end) && (base == 0 || start >= start_at) {
                    // Map back: lowercasing can change byte lengths for
                    // some scripts; clamp to char boundaries of text.
                    return Some(clamp_range(text, start, end));
                }
                offset = start + 1;
                if offset >= hay.len() {
                    break;
                }
            }
            if base == 0 {
                break;
            }
        }
        None
    } else {
        let limit = from.min(hay.len());
        let mut best = None;
        let mut offset = 0;
        while let Some(found) = hay[offset..].find(&pin) {
            let start = offset + found;
            let end = start + pin.len();
            if start < limit && word_ok(start, end) {
                best = Some(clamp_range(text, start, end));
            }
            offset = start + 1;
            if offset >= hay.len() {
                break;
            }
        }
        best.or_else(|| {
            // Wrap: last match overall.
            hay.rfind(&pin)
                .map(|start| clamp_range(text, start, start + pin.len()))
        })
    }
}

fn clamp_range(text: &str, start: usize, end: usize) -> std::ops::Range<usize> {
    let mut start = start.min(text.len());
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = end.min(text.len());
    while end < text.len() && !text.is_char_boundary(end) {
        end += 1;
    }
    start..end
}

/// "14:05 2026/12/24" like Win98 Notepad's F5. Local time via the
/// system clock offset is not in std; use UTC+9 (Japan) conversion from
/// the Unix timestamp so no date crate is needed.
fn local_datetime_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_jst(secs)
}

fn format_jst(unix_secs: i64) -> String {
    let jst = unix_secs + 9 * 3600;
    let days = jst.div_euclid(86400);
    let tod = jst.rem_euclid(86400);
    let (hour, minute) = (tod / 3600, tod % 3600 / 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{hour}:{minute:02} {year}/{month:02}/{day:02}")
}

fn main() {
    let start = std::env::args().nth(1).map(PathBuf::from);
    gpui_98::application().run(move |cx| {
        gpui_98::init(cx);
        let bounds = Bounds::new(point(px(70.0), px(50.0)), size(px(560.0), px(420.0)));
        let options = gpui_98::kit::WindowOptions {
            window_bounds: Some(gpui_98::kit::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_98::kit::TitlebarOptions {
                title: Some("メモ帳".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(gpui_98::kit::WindowDecorations::Client),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_98::kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Notepad::new(start.clone(), window, cx))
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(down: bool, case: bool, word: bool) -> FindOptions {
        FindOptions {
            direction_down: down,
            match_case: case,
            whole_word: word,
        }
    }

    #[test]
    fn find_wraps_and_respects_case() {
        let text = "Fox fox FOX";
        assert_eq!(
            find_in(text, "fox", 0, &opts(true, false, false)),
            Some(4..7)
        );
        assert_eq!(
            find_in(text, "fox", 4, &opts(true, false, false)),
            Some(8..11)
        );
        // Wrap around to the first match.
        assert_eq!(
            find_in(text, "fox", 8, &opts(true, false, false)),
            Some(0..3)
        );
        assert_eq!(
            find_in(text, "fox", 0, &opts(true, true, false)),
            Some(4..7)
        );
        assert_eq!(find_in(text, "missing", 0, &opts(true, false, false)), None);
    }

    #[test]
    fn find_up_and_whole_word() {
        let text = "cat scatter cat";
        assert_eq!(
            find_in(text, "cat", 15, &opts(false, false, true)),
            Some(12..15)
        );
        assert_eq!(
            find_in(text, "cat", 12, &opts(false, false, true)),
            Some(0..3)
        );
        assert_eq!(
            find_in(text, "cat", 0, &opts(true, false, true)),
            Some(12..15)
        );
    }

    #[test]
    fn jst_format() {
        // 2026-12-24 12:08:52 JST = 03:08:52 UTC.
        let unix = 1798081732; // verified below via known epoch math
        let text = format_jst(unix);
        assert!(text.ends_with("2026/12/24"), "{text}");
        assert_eq!(format_jst(0), "9:00 1970/01/01");
    }
}
