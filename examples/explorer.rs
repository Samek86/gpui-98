//! gpui-98 Explorer sample: a read-only Windows 98 Explorer clone.
//!
//! Real filesystem browsing: lazy folder tree on the left, ListView
//! in four modes on the right, editable address combo with history,
//! back/forward navigation, context menu, properties and About
//! dialogs. Mutating operations (delete / rename / paste) are
//! disabled on purpose: a sample must never touch the user's files.
//!
//! Run: `cargo run --example explorer -- [start-dir]`

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_98::kit::base::input::{InputEvent, InputState};
use gpui_98::kit::{
    App, Bounds, Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render,
    Styled, Subscription, WeakEntity, Window, div, point, prelude::FluentBuilder as _, px, size,
};
use gpui_98::prelude::*;
use gpui_98::{IconKind, Label, Scheme, metrics};

// ------------------------------------------------------------ fs model

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
}

impl Entry {
    fn kind_label(&self) -> String {
        if self.is_dir {
            return "ファイル フォルダ".to_string();
        }
        match extension(&self.name).as_deref() {
            Some("txt" | "md" | "log") => "テキスト ドキュメント",
            Some("png" | "jpg" | "jpeg" | "gif" | "bmp" | "ico" | "webp") => "イメージ",
            Some("exe" | "bat" | "cmd" | "com") => "アプリケーション",
            Some("mp3" | "wav" | "mid") => "サウンド",
            Some("zip" | "lzh" | "cab") => "圧縮フォルダ",
            Some("dll" | "sys") => "システム ファイル",
            Some("rs") => "Rust ソース",
            Some("toml") => "TOML ファイル",
            _ => "ファイル",
        }
        .to_string()
    }
    fn icon(&self) -> IconKind {
        if self.is_dir {
            return IconKind::Folder;
        }
        match extension(&self.name).as_deref() {
            Some("txt" | "md" | "log" | "rs" | "toml" | "json" | "html" | "css") => {
                IconKind::Document
            }
            Some("png" | "jpg" | "jpeg" | "gif" | "bmp" | "ico" | "webp") => IconKind::Image,
            Some("exe" | "bat" | "cmd" | "com" | "dll") => IconKind::Settings,
            Some("mp3" | "wav" | "mid") => IconKind::Music,
            Some("zip" | "lzh" | "cab") => IconKind::Disk,
            _ => IconKind::File,
        }
    }
}

fn extension(name: &str) -> Option<String> {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
}

/// Path for display: strip the Windows verbatim prefix that
/// canonicalize adds (`\\?\C:\...` reads as `C:\...`).
fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text
    }
}

/// Read one directory. Folders first, then files, name order within
/// each group (the Explorer default before any header sort).
fn read_dir(path: &Path) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(path).map_err(|e| format!("{e}"))?;
    let mut entries: Vec<Entry> = Vec::new();
    for item in rd.flatten() {
        let meta = item.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        entries.push(Entry {
            name: item.file_name().to_string_lossy().into_owned(),
            path: item.path(),
            is_dir,
            size: meta.as_ref().map_or(0, |m| m.len()),
            modified: meta.and_then(|m| m.modified().ok()),
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn has_subdir(path: &Path) -> bool {
    std::fs::read_dir(path)
        .map(|rd| rd.flatten().any(|e| e.metadata().is_ok_and(|m| m.is_dir())))
        .unwrap_or(false)
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} バイト")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// "98/06/25 15:24" style, from a Unix timestamp, no date crate.
fn format_time(time: Option<SystemTime>) -> String {
    let Some(secs) = time
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
    else {
        return String::new();
    };
    // Local offset is not available without a crate; UTC is close
    // enough for a sample and the column still sorts correctly.
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:02}/{:02}/{:02} {:02}:{:02}",
        y.rem_euclid(100),
        m,
        d,
        tod / 3600,
        (tod % 3600) / 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ------------------------------------------------------------ tree model

struct DirNode {
    name: String,
    path: PathBuf,
    /// None = not loaded yet (lazy); the + box shows when
    /// `has_sub` and a placeholder child stands in.
    children: Option<Vec<DirNode>>,
    has_sub: bool,
}

impl DirNode {
    fn new(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| display_path(&path));
        let has_sub = has_subdir(&path);
        Self {
            name,
            path,
            children: None,
            has_sub,
        }
    }
    fn load(&mut self) {
        if self.children.is_some() {
            return;
        }
        let mut dirs: Vec<DirNode> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.path) {
            for item in rd.flatten() {
                if item.metadata().is_ok_and(|m| m.is_dir()) {
                    dirs.push(DirNode::new(item.path()));
                }
            }
        }
        dirs.sort_by_key(|a| a.name.to_lowercase());
        self.has_sub = !dirs.is_empty();
        self.children = Some(dirs);
    }
    fn to_tree_node(&self) -> TreeNode {
        let mut node = TreeNode::new(self.name.clone()).icon(IconKind::Folder);
        match &self.children {
            Some(children) => {
                for child in children {
                    node = node.child(child.to_tree_node());
                }
            }
            None if self.has_sub => {
                // Placeholder so the + box renders before loading.
                node = node.child(TreeNode::new(""));
            }
            None => {}
        }
        node
    }
    fn node_at_mut(&mut self, path: &[usize]) -> Option<&mut DirNode> {
        if path.is_empty() {
            return Some(self);
        }
        self.load();
        self.children
            .as_mut()?
            .get_mut(path[0])?
            .node_at_mut(&path[1..])
    }
    fn path_at(&self, path: &[usize]) -> Option<PathBuf> {
        if path.is_empty() {
            return Some(self.path.clone());
        }
        self.children.as_ref()?.get(path[0])?.path_at(&path[1..])
    }
    /// Index path of `target` if it is this node or a loaded
    /// descendant; loads levels along the way when asked.
    fn find_path(&mut self, target: &Path) -> Option<Vec<usize>> {
        if self.path == target {
            return Some(Vec::new());
        }
        if !target.starts_with(&self.path) {
            return None;
        }
        self.load();
        let children = self.children.as_mut()?;
        for (i, child) in children.iter_mut().enumerate() {
            if let Some(mut rest) = child.find_path(target) {
                let mut out = vec![i];
                out.append(&mut rest);
                return Some(out);
            }
        }
        None
    }
}

// ------------------------------------------------------------ app state

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Size,
    Kind,
    Modified,
}

enum Dialog {
    None,
    About,
    Properties(Entry),
    Message { title: String, body: String },
}

struct Explorer {
    scheme: Scheme,
    cwd: PathBuf,
    entries: Vec<Entry>,
    selected: Option<usize>,
    mode: ListViewMode,
    sort: (SortKey, bool), // (key, ascending)
    back_stack: Vec<PathBuf>,
    forward_stack: Vec<PathBuf>,
    address_history: Vec<PathBuf>,
    address: Entity<InputState>,
    tree_root: DirNode,
    tree_selected: Option<Vec<usize>>,
    split_ratio: f32,
    show_toolbar: bool,
    show_statusbar: bool,
    dialog: Dialog,
    _address_sub: Subscription,
}

impl Explorer {
    fn new(start: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(display_path(&start), window, cx);
            state
        });
        let sub = cx.subscribe_in(&address, window, |this, input, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.navigate_typed(text, window, cx);
            }
        });
        // Tree root: the filesystem root (or drive root on Windows)
        // so the whole disk is browsable from the tree.
        let root_path = start
            .ancestors()
            .last()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| start.clone());
        let mut tree_root = DirNode::new(root_path);
        tree_root.load();
        let entries = read_dir(&start).unwrap_or_default();
        let tree_selected = tree_root
            .find_path(&start)
            .map(|mut p| {
                p.insert(0, 0);
                p
            })
            .or(Some(vec![0]));
        Self {
            scheme: Scheme::CLASSIC,
            cwd: start.clone(),
            entries,
            selected: None,
            mode: ListViewMode::Details,
            sort: (SortKey::Name, true),
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            address_history: vec![start],
            address,
            tree_root,
            tree_selected,
            split_ratio: 0.32,
            show_toolbar: true,
            show_statusbar: true,
            dialog: Dialog::None,
            _address_sub: sub,
        }
    }

    fn sync_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = display_path(&self.cwd);
        self.address
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// Navigate, recording history. Errors become a MessageBox and
    /// the current folder stays put.
    fn navigate(&mut self, target: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if target == self.cwd {
            self.refresh(window, cx);
            return;
        }
        match read_dir(&target) {
            Ok(entries) => {
                self.back_stack.push(self.cwd.clone());
                self.forward_stack.clear();
                self.apply(target, entries, window, cx);
            }
            Err(e) => {
                self.dialog = Dialog::Message {
                    title: "エクスプローラ".to_string(),
                    body: format!("{} にアクセスできません。\n\n{e}", target.to_string_lossy()),
                };
                self.sync_address(window, cx);
                cx.notify();
            }
        }
    }

    fn apply(
        &mut self,
        target: PathBuf,
        mut entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        sort_entries(&mut entries, self.sort);
        self.cwd = target;
        self.entries = entries;
        self.selected = None;
        if self.address_history.first() != Some(&self.cwd) {
            self.address_history.retain(|p| p != &self.cwd);
            self.address_history.insert(0, self.cwd.clone());
            self.address_history.truncate(12);
        }
        self.tree_selected = self
            .tree_root
            .find_path(&self.cwd)
            .map(|mut p| {
                p.insert(0, 0);
                p
            })
            .or(self.tree_selected.clone());
        self.sync_address(window, cx);
        cx.notify();
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match read_dir(&self.cwd) {
            Ok(mut entries) => {
                sort_entries(&mut entries, self.sort);
                self.entries = entries;
                self.selected = None;
                // Reload the tree level for the current folder too.
                if let Some(path) = self.tree_selected.clone()
                    && path.len() > 1
                    && let Some(node) = self.tree_root.node_at_mut(&path[1..])
                {
                    node.children = None;
                    node.load();
                }
                self.sync_address(window, cx);
            }
            Err(e) => {
                self.dialog = Dialog::Message {
                    title: "エクスプローラ".to_string(),
                    body: format!("更新できませんでした。\n\n{e}"),
                };
            }
        }
        cx.notify();
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.back_stack.pop() {
            match read_dir(&prev) {
                Ok(entries) => {
                    self.forward_stack.push(self.cwd.clone());
                    self.apply(prev, entries, window, cx);
                }
                Err(_) => self.refresh(window, cx),
            }
        }
    }

    fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.forward_stack.pop() {
            match read_dir(&next) {
                Ok(entries) => {
                    self.back_stack.push(self.cwd.clone());
                    self.apply(next, entries, window, cx);
                }
                Err(_) => self.refresh(window, cx),
            }
        }
    }

    fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.cwd.parent().map(Path::to_path_buf) {
            self.navigate(parent, window, cx);
        }
    }

    fn navigate_typed(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.trim().trim_matches('"').to_string();
        if text.is_empty() {
            self.sync_address(window, cx);
            return;
        }
        let mut target = PathBuf::from(&text);
        if !target.is_absolute() {
            target = self.cwd.join(target);
        }
        // Normalize "." and ".." without touching the filesystem.
        let mut normalized = PathBuf::new();
        for part in target.components() {
            use std::path::Component;
            match part {
                Component::ParentDir => {
                    normalized.pop();
                }
                Component::CurDir => {}
                other => normalized.push(other.as_os_str()),
            }
        }
        if normalized.is_dir() {
            self.navigate(normalized, window, cx);
        } else if normalized.exists() {
            self.dialog = Dialog::Message {
                title: "エクスプローラ".to_string(),
                body: "サンプルではファイルを開きません。フォルダのパスを入力してください。"
                    .to_string(),
            };
            self.sync_address(window, cx);
            cx.notify();
        } else {
            self.dialog = Dialog::Message {
                title: "エクスプローラ".to_string(),
                body: format!("{text} が見つかりません。"),
            };
            self.sync_address(window, cx);
            cx.notify();
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        if entry.is_dir {
            self.navigate(entry.path, window, cx);
        } else {
            self.dialog = Dialog::Message {
                title: "エクスプローラ".to_string(),
                body: format!(
                    "{} はサンプルでは開きません。\n（読み取り専用エクスプローラです）",
                    entry.name
                ),
            };
            cx.notify();
        }
    }

    fn read_only_notice(&mut self, cx: &mut Context<Self>) {
        self.dialog = Dialog::Message {
            title: "エクスプローラ".to_string(),
            body: "サンプルでは実行されません。\n（読み取り専用エクスプローラです）".to_string(),
        };
        cx.notify();
    }

    fn set_sort(&mut self, column: usize, cx: &mut Context<Self>) {
        let key = [
            SortKey::Name,
            SortKey::Size,
            SortKey::Kind,
            SortKey::Modified,
        ][column.min(3)];
        if self.sort.0 == key {
            self.sort.1 = !self.sort.1;
        } else {
            self.sort = (key, true);
        }
        sort_entries(&mut self.entries, self.sort);
        self.selected = None;
        cx.notify();
    }

    fn status_text(&self) -> String {
        match self.selected.and_then(|i| self.entries.get(i)) {
            Some(entry) => {
                if entry.is_dir {
                    "1 個のオブジェクトを選択".to_string()
                } else {
                    format!("1 個のオブジェクトを選択  {}", format_size(entry.size))
                }
            }
            None => format!("{} 個のオブジェクト", self.entries.len()),
        }
    }
}

fn sort_entries(entries: &mut [Entry], sort: (SortKey, bool)) {
    let (key, ascending) = sort;
    entries.sort_by(|a, b| {
        // Folders stay first in both directions, like Explorer.
        let group = b.is_dir.cmp(&a.is_dir);
        if group != std::cmp::Ordering::Equal {
            return group;
        }
        let ord = match key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Kind => a
                .kind_label()
                .cmp(&b.kind_label())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortKey::Modified => a.modified.cmp(&b.modified),
        };
        if ascending { ord } else { ord.reverse() }
    });
}

// ------------------------------------------------------------ rendering

impl Explorer {
    fn tool_button(
        &self,
        weak: &WeakEntity<Self>,
        id: &'static str,
        label: &'static str,
        icon: IconKind,
        disabled: bool,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> ToolButton {
        let weak = weak.clone();
        ToolButton::new(id, label, self.scheme)
            .icon(icon)
            .layout(ToolTextLayout::Below)
            .disabled(disabled)
            .on_click(move |window, cx| {
                let _ = weak.update(cx, |this, cx| action(this, window, cx));
            })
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
            Dialog::About => AboutDialog::new(
                "about",
                "gpui-98 エクスプローラ",
                "バージョン 0.1.0 (サンプル)",
                "Copyright (C) 2026 Samek86",
                scheme,
            )
            .on_ok(close)
            .into_any_element(),
            Dialog::Message { title, body } => {
                MessageBox::new("message", title.clone(), body.clone(), scheme)
                    .icon(MessageBoxIcon::Information)
                    .buttons(vec!["OK".to_string()])
                    .on_button(move |_, window, cx| close(window, cx))
                    .into_any_element()
            }
            Dialog::Properties(entry) => {
                let row = |label: &'static str, value: String| {
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(72.0))
                                .flex_none()
                                .child(Label::new(label, scheme)),
                        )
                        .child(Label::new(value, scheme))
                        .into_any_element()
                };
                let ok = close.clone();
                DialogFrame::new("properties", format!("{} のプロパティ", entry.name), scheme)
                    .width(340.0)
                    .on_close(close)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(gpui_98::icon(entry.icon(), 32.0, scheme, false))
                            .child(Label::new(entry.name.clone(), scheme).bold(true)),
                    )
                    .child(row("種類:", entry.kind_label()))
                    .child(row(
                        "場所:",
                        entry
                            .path
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    ))
                    .child(row(
                        "サイズ:",
                        if entry.is_dir {
                            "—".to_string()
                        } else {
                            format!("{} ({} バイト)", format_size(entry.size), entry.size)
                        },
                    ))
                    .child(row("更新日時:", format_time(entry.modified)))
                    .child(
                        div().flex().flex_row().justify_end().child(
                            Button::new("props-ok", "&OK", scheme)
                                .default(true)
                                .on_click(move |window, cx| ok(window, cx)),
                        ),
                    )
                    .into_any_element()
            }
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
                .on_mouse_down(gpui_98::kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(body)
                .into_any_element(),
        )
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let weak = cx.weak_entity();
        let win_h = f32::from(window.bounds().size.height);
        let win_w = f32::from(window.bounds().size.width);
        let toolbar_h = if self.show_toolbar { 44.0 } else { 0.0 };
        let status_h = if self.show_statusbar { 24.0 } else { 0.0 };
        // frame + caption + menu + toolbar + address + status + gaps
        let content_h =
            (win_h - metrics::WINDOW_FRAME * 2.0 - 18.0 - 18.0 - toolbar_h - 29.0 - status_h - 4.0)
                .max(120.0);

        let menus = vec![
            Menu::new(
                "ファイル(&F)",
                vec![
                    MenuItem::new("open", "開く(&O)").disabled(self.selected.is_none()),
                    MenuItem::separator(),
                    MenuItem::new("close", "閉じる(&C)"),
                ],
            ),
            Menu::new(
                "編集(&E)",
                vec![
                    MenuItem::new("undo", "元に戻す(&U)").disabled(true),
                    MenuItem::separator(),
                    MenuItem::new("cut", "切り取り(&T)").disabled(true),
                    MenuItem::new("copy", "コピー(&C)").disabled(true),
                    MenuItem::new("paste", "貼り付け(&P)").disabled(true),
                    MenuItem::separator(),
                    MenuItem::new("select-all", "すべて選択(&A)"),
                ],
            ),
            Menu::new(
                "表示(&V)",
                vec![
                    MenuItem::new("toolbar", "ツールバー(&T)").checked(self.show_toolbar),
                    MenuItem::new("statusbar", "ステータスバー(&S)").checked(self.show_statusbar),
                    MenuItem::separator(),
                    MenuItem::new("view-icon", "大きいアイコン(&G)")
                        .checked(self.mode == ListViewMode::Icon),
                    MenuItem::new("view-small", "小さいアイコン(&M)")
                        .checked(self.mode == ListViewMode::SmallIcon),
                    MenuItem::new("view-list", "一覧(&L)").checked(self.mode == ListViewMode::List),
                    MenuItem::new("view-details", "詳細(&D)")
                        .checked(self.mode == ListViewMode::Details),
                    MenuItem::separator(),
                    MenuItem::new("arrange", "アイコンの整列(&I)"),
                    MenuItem::new("refresh", "最新の情報に更新(&R)"),
                ],
            ),
            Menu::new(
                "ヘルプ(&H)",
                vec![MenuItem::new("about", "バージョン情報(&A)")],
            ),
        ];

        let items: Vec<ListViewItem> = self
            .entries
            .iter()
            .map(|e| {
                ListViewItem::new(e.name.clone())
                    .icon(e.icon())
                    .column(if e.is_dir {
                        String::new()
                    } else {
                        format_size(e.size)
                    })
                    .column(e.kind_label())
                    .column(format_time(e.modified))
            })
            .collect();

        let tree_nodes = vec![self.tree_root.to_tree_node()];
        let address_items: Vec<(String, IconKind)> = self
            .address_history
            .iter()
            .map(|p| (display_path(p), IconKind::FolderOpen))
            .collect();
        let title = format!(
            "{} - エクスプローラ",
            self.cwd
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| display_path(&self.cwd))
        );
        let can_back = !self.back_stack.is_empty();
        let can_forward = !self.forward_stack.is_empty();
        let can_up = self.cwd.parent().is_some();
        let has_selection = self.selected.is_some();

        let weak_menu = weak.clone();
        let weak_tree = weak.clone();
        let weak_tree_expand = weak.clone();
        let weak_list = weak.clone();
        let weak_activate = weak.clone();
        let weak_sort = weak.clone();
        let weak_ctx = weak.clone();
        let weak_addr = weak.clone();
        let weak_split = weak.clone();
        let weak_keys = weak.clone();

        let root = ClassicWindow::new(title, scheme)
            .child(
                MenuBar::new("menu", scheme)
                    .menus(menus)
                    .on_select(move |id, window, cx| {
                        if id == "close" {
                            window.remove_window();
                            return;
                        }
                        let _ = weak_menu.update(cx, |this, cx| match id.as_str() {
                            "open" => {
                                if let Some(i) = this.selected {
                                    this.activate(i, window, cx);
                                }
                            }
                            "select-all" => {
                                this.selected = if this.entries.is_empty() {
                                    None
                                } else {
                                    Some(0)
                                };
                                cx.notify();
                            }
                            "toolbar" => {
                                this.show_toolbar = !this.show_toolbar;
                                cx.notify();
                            }
                            "statusbar" => {
                                this.show_statusbar = !this.show_statusbar;
                                cx.notify();
                            }
                            "view-icon" => {
                                this.mode = ListViewMode::Icon;
                                cx.notify();
                            }
                            "view-small" => {
                                this.mode = ListViewMode::SmallIcon;
                                cx.notify();
                            }
                            "view-list" => {
                                this.mode = ListViewMode::List;
                                cx.notify();
                            }
                            "view-details" => {
                                this.mode = ListViewMode::Details;
                                cx.notify();
                            }
                            "arrange" => {
                                this.sort = (SortKey::Name, true);
                                sort_entries(&mut this.entries, this.sort);
                                cx.notify();
                            }
                            "refresh" => this.refresh(window, cx),
                            "about" => {
                                this.dialog = Dialog::About;
                                cx.notify();
                            }
                            _ => {}
                        });
                    }),
            )
            .when(self.show_toolbar, |d| {
                d.child(
                    ToolBar::new(scheme)
                        .child(self.tool_button(
                            &weak,
                            "tb-back",
                            "戻る",
                            IconKind::Back,
                            !can_back,
                            |this, window, cx| this.go_back(window, cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-forward",
                            "進む",
                            IconKind::Forward,
                            !can_forward,
                            |this, window, cx| this.go_forward(window, cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-up",
                            "上へ",
                            IconKind::Up,
                            !can_up,
                            |this, window, cx| this.go_up(window, cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-cut",
                            "切り取り",
                            IconKind::Cut,
                            true,
                            |this, _, cx| this.read_only_notice(cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-copy",
                            "コピー",
                            IconKind::Copy,
                            true,
                            |this, _, cx| this.read_only_notice(cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-paste",
                            "貼り付け",
                            IconKind::Paste,
                            true,
                            |this, _, cx| this.read_only_notice(cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-delete",
                            "削除",
                            IconKind::Delete,
                            !has_selection,
                            |this, _, cx| this.read_only_notice(cx),
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-props",
                            "プロパティ",
                            IconKind::Properties,
                            !has_selection,
                            |this, _, cx| {
                                if let Some(entry) =
                                    this.selected.and_then(|i| this.entries.get(i).cloned())
                                {
                                    this.dialog = Dialog::Properties(entry);
                                    cx.notify();
                                }
                            },
                        ))
                        .child(self.tool_button(
                            &weak,
                            "tb-views",
                            "表示",
                            IconKind::Views,
                            false,
                            |this, _, cx| {
                                this.mode = match this.mode {
                                    ListViewMode::Details => ListViewMode::Icon,
                                    ListViewMode::Icon => ListViewMode::SmallIcon,
                                    ListViewMode::SmallIcon => ListViewMode::List,
                                    ListViewMode::List => ListViewMode::Details,
                                };
                                cx.notify();
                            },
                        )),
                )
            })
            .child(
                div()
                    .h(px(29.0))
                    .px(px(4.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(Label::new("アドレス:", scheme))
                    .child(
                        ComboBoxEx::new("address", scheme)
                            .editable(self.address.clone())
                            .items(address_items)
                            .selected(0)
                            .width((win_w - 92.0).max(200.0))
                            .on_select(move |i, window, cx| {
                                let _ = weak_addr.update(cx, |this, cx| {
                                    if let Some(path) = this.address_history.get(i).cloned() {
                                        this.navigate(path, window, cx);
                                    }
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .id("content")
                    .h(px(content_h))
                    .px(px(2.0))
                    .pb(px(2.0))
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let key = ks.key.as_str();
                        let handled = (key == "backspace" && !ks.modifiers.control)
                            || (key == "left" && ks.modifiers.alt)
                            || key == "f5";
                        if !handled {
                            return;
                        }
                        let _ = weak_keys.update(cx, |this, cx| {
                            if key == "f5" {
                                this.refresh(window, cx);
                            } else {
                                this.go_back(window, cx);
                            }
                        });
                        cx.stop_propagation();
                    })
                    .child(
                        SplitView::new("split", scheme)
                            .vertical(true)
                            .ratio(self.split_ratio)
                            .on_ratio(move |ratio, _, cx| {
                                let _ = weak_split.update(cx, |this, cx| {
                                    this.split_ratio = ratio;
                                    cx.notify();
                                });
                            })
                            .first(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .h(px(18.0))
                                            .px(px(4.0))
                                            .flex()
                                            .items_center()
                                            .child(Label::new("すべてのフォルダ", scheme)),
                                    )
                                    .child(
                                        TreeView::new("tree", scheme)
                                            .nodes(tree_nodes)
                                            .selected(self.tree_selected.clone())
                                            .height(content_h - 20.0)
                                            .on_select(move |path, window, cx| {
                                                let _ = weak_tree.update(cx, |this, cx| {
                                                    this.tree_selected = Some(path.clone());
                                                    let target = if path.len() <= 1 {
                                                        Some(this.tree_root.path.clone())
                                                    } else {
                                                        this.tree_root.path_at(&path[1..])
                                                    };
                                                    if let Some(target) = target {
                                                        this.navigate(target, window, cx);
                                                    } else {
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                            .on_expand(move |path, expanded, _, cx| {
                                                if !expanded || path.len() <= 1 {
                                                    return;
                                                }
                                                let _ = weak_tree_expand.update(cx, |this, cx| {
                                                    if let Some(node) =
                                                        this.tree_root.node_at_mut(&path[1..])
                                                    {
                                                        node.load();
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            )
                            .second(
                                ContextMenu::new("ctx", scheme)
                                    .items(vec![
                                        MenuItem::new("open", "開く(&O)").disabled(!has_selection),
                                        MenuItem::separator(),
                                        MenuItem::new("rename", "名前の変更(&M)").disabled(true),
                                        MenuItem::new("delete", "削除(&D)")
                                            .disabled(!has_selection),
                                        MenuItem::separator(),
                                        MenuItem::new("properties", "プロパティ(&R)")
                                            .disabled(!has_selection),
                                    ])
                                    .on_select(move |id, window, cx| {
                                        let _ = weak_ctx.update(cx, |this, cx| match id.as_str() {
                                            "open" => {
                                                if let Some(i) = this.selected {
                                                    this.activate(i, window, cx);
                                                }
                                            }
                                            "delete" => this.read_only_notice(cx),
                                            "properties" => {
                                                if let Some(entry) = this
                                                    .selected
                                                    .and_then(|i| this.entries.get(i).cloned())
                                                {
                                                    this.dialog = Dialog::Properties(entry);
                                                    cx.notify();
                                                }
                                            }
                                            _ => {}
                                        });
                                    })
                                    .child(
                                        ListView::new("files", scheme)
                                            .items(items)
                                            .mode(self.mode)
                                            .selected(self.selected)
                                            .columns(vec![
                                                ("名前".to_string(), 190.0),
                                                ("サイズ".to_string(), 80.0),
                                                ("種類".to_string(), 120.0),
                                                ("更新日時".to_string(), 105.0),
                                            ])
                                            .height(content_h - 2.0)
                                            .on_select(move |i, _, cx| {
                                                let _ = weak_list.update(cx, |this, cx| {
                                                    this.selected = Some(i);
                                                    cx.notify();
                                                });
                                            })
                                            .on_activate(move |i, window, cx| {
                                                let _ = weak_activate.update(cx, |this, cx| {
                                                    this.selected = Some(i);
                                                    this.activate(i, window, cx);
                                                });
                                            })
                                            .on_sort(move |column, _, cx| {
                                                let _ = weak_sort.update(cx, |this, cx| {
                                                    this.set_sort(column, cx);
                                                });
                                            }),
                                    ),
                            ),
                    ),
            )
            .when(self.show_statusbar, |d| {
                d.child(
                    div().px(px(2.0)).pb(px(2.0)).child(
                        StatusBar::new(scheme)
                            .size_grip(true)
                            .panel(self.status_text(), None)
                            .panel(display_path(&self.cwd), Some(240.0)),
                    ),
                )
            });

        div()
            .relative()
            .size_full()
            .child(root)
            .children(self.dialog_overlay(&weak))
    }
}

fn main() {
    let start = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let start = std::fs::canonicalize(&start).unwrap_or(start);
    gpui_98::application().run(move |cx| {
        gpui_98::init(cx);
        let bounds = Bounds::new(point(px(60.0), px(40.0)), size(px(780.0), px(540.0)));
        let options = gpui_98::kit::WindowOptions {
            window_bounds: Some(gpui_98::kit::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_98::kit::TitlebarOptions {
                title: Some("エクスプローラ".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(gpui_98::kit::WindowDecorations::Client),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        gpui_98::kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Explorer::new(start.clone(), window, cx))
        })
        .detach();
    });
}
