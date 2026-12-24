//! gpui-98 Explorer sample: a read-only Windows 98 Explorer clone.
//!
//! Real filesystem browsing: virtual Desktop / My Computer roots in
//! the folder tree (like the original), ListView in four modes,
//! editable address combo with history and a Go button, back/forward
//! navigation with history dropdowns, context menu, properties and
//! About dialogs. Mutating operations (delete / rename / paste /
//! undo) are disabled on purpose: a sample must never touch the
//! user's files. Fidelity notes: `docs/explorer-fidelity.md`.
//!
//! Run: `cargo run --example explorer -- [start-dir]`
//! Capture helpers: `GPUI98_EXPLORER_MODE=icon|small|list|details`,
//! `GPUI98_EXPLORER_SELECT=<index>`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_98::kit::base::input::{InputEvent, InputState};
use gpui_98::kit::{
    App, Bounds, Context, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement,
    Render, StatefulInteractiveElement as _, Styled, Subscription, WeakEntity, Window, canvas, div,
    fill, point, prelude::FluentBuilder as _, px, size,
};
use gpui_98::prelude::*;
use gpui_98::{IconKind, Label, Scheme, metrics};

// ------------------------------------------------------------ locations

#[derive(Clone, PartialEq, Eq)]
enum Location {
    Desktop,
    MyComputer,
    Folder(PathBuf),
}

impl Location {
    fn display_name(&self) -> String {
        match self {
            Location::Desktop => "デスクトップ".to_string(),
            Location::MyComputer => "マイ コンピュータ".to_string(),
            Location::Folder(path) => folder_display_name(path),
        }
    }
    fn address_text(&self) -> String {
        match self {
            Location::Folder(path) => display_path(path),
            other => other.display_name(),
        }
    }
    fn icon(&self) -> IconKind {
        match self {
            Location::Desktop => IconKind::Desktop,
            Location::MyComputer => IconKind::Computer,
            Location::Folder(path) => {
                if path.parent().is_none() {
                    IconKind::Drive
                } else {
                    IconKind::FolderOpen
                }
            }
        }
    }
}

/// "Windows 98 (C:)" style for drive roots (volume label is not read,
/// so just "(C:)"); plain folder name otherwise.
fn folder_display_name(path: &Path) -> String {
    if path.parent().is_none() {
        let text = display_path(path);
        let trimmed = text.trim_end_matches(['\\', '/']);
        if trimmed.is_empty() {
            "/".to_string()
        } else {
            format!("({trimmed})")
        }
    } else {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| display_path(path))
    }
}

/// Drives for My Computer: A:..Z: on Windows, the filesystem root
/// elsewhere.
fn drives() -> Vec<(String, PathBuf, IconKind)> {
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        for letter in b'A'..=b'Z' {
            let root = PathBuf::from(format!("{}:\\", letter as char));
            if root.exists() {
                let (name, icon) = if letter <= b'B' {
                    (
                        format!("3.5 インチ FD ({}:)", letter as char),
                        IconKind::Floppy,
                    )
                } else {
                    (format!("({}:)", letter as char), IconKind::Drive)
                };
                out.push((name, root, icon));
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        vec![("/".to_string(), PathBuf::from("/"), IconKind::Drive)]
    }
}

fn documents_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    let docs = home.join("Documents");
    if docs.is_dir() {
        Some(docs)
    } else {
        Some(home)
    }
}

// ------------------------------------------------------------ fs model

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
    /// Virtual entries (Desktop / My Computer items) navigate here
    /// instead of opening `path`.
    target: Option<Location>,
    icon_override: Option<IconKind>,
    kind_override: Option<&'static str>,
}

impl Entry {
    fn kind_label(&self) -> String {
        if let Some(kind) = self.kind_override {
            return kind.to_string();
        }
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
        if let Some(icon) = self.icon_override {
            return icon;
        }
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
            target: None,
            icon_override: None,
            kind_override: None,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn entries_for(location: &Location) -> Result<Vec<Entry>, String> {
    match location {
        Location::Folder(path) => read_dir(path),
        Location::Desktop => {
            let mut out = vec![Entry {
                name: "マイ コンピュータ".to_string(),
                path: PathBuf::new(),
                is_dir: true,
                size: 0,
                modified: None,
                target: Some(Location::MyComputer),
                icon_override: Some(IconKind::Computer),
                kind_override: Some("システム フォルダ"),
            }];
            if let Some(docs) = documents_dir() {
                out.push(Entry {
                    name: "マイ ドキュメント".to_string(),
                    path: docs.clone(),
                    is_dir: true,
                    size: 0,
                    modified: None,
                    target: Some(Location::Folder(docs)),
                    icon_override: Some(IconKind::Folder),
                    kind_override: Some("システム フォルダ"),
                });
            }
            for (name, icon) in [
                ("Internet Explorer", IconKind::Globe),
                ("ネットワーク コンピュータ", IconKind::Network),
                ("ごみ箱", IconKind::Trash),
            ] {
                out.push(Entry {
                    name: name.to_string(),
                    path: PathBuf::new(),
                    is_dir: true,
                    size: 0,
                    modified: None,
                    target: None,
                    icon_override: Some(icon),
                    kind_override: Some("システム フォルダ"),
                });
            }
            Ok(out)
        }
        Location::MyComputer => Ok(drives()
            .into_iter()
            .map(|(name, path, icon)| Entry {
                name,
                target: Some(Location::Folder(path.clone())),
                path,
                is_dir: true,
                size: 0,
                modified: None,
                icon_override: Some(icon),
                kind_override: Some("ローカル ディスク"),
            })
            .collect()),
    }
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

#[derive(Clone, PartialEq, Eq)]
enum NodeKind {
    Desktop,
    MyComputer,
    Folder(PathBuf),
    /// Shown in the tree but not navigable (ごみ箱 etc.).
    Virtual,
}

struct DirNode {
    name: String,
    icon: IconKind,
    kind: NodeKind,
    /// None = not loaded yet (lazy); the + box shows when
    /// `has_sub` and a placeholder child stands in.
    children: Option<Vec<DirNode>>,
    has_sub: bool,
}

impl DirNode {
    fn folder(path: PathBuf) -> Self {
        let name = folder_display_name(&path);
        let has_sub = has_subdir(&path);
        let icon = if path.parent().is_none() {
            IconKind::Drive
        } else {
            IconKind::Folder
        };
        Self {
            name,
            icon,
            kind: NodeKind::Folder(path),
            children: None,
            has_sub,
        }
    }
    fn desktop() -> Self {
        Self {
            name: "デスクトップ".to_string(),
            icon: IconKind::Desktop,
            kind: NodeKind::Desktop,
            children: None,
            has_sub: true,
        }
    }
    fn location(&self) -> Option<Location> {
        match &self.kind {
            NodeKind::Desktop => Some(Location::Desktop),
            NodeKind::MyComputer => Some(Location::MyComputer),
            NodeKind::Folder(path) => Some(Location::Folder(path.clone())),
            NodeKind::Virtual => None,
        }
    }
    fn load(&mut self) {
        if self.children.is_some() {
            return;
        }
        let children = match &self.kind {
            NodeKind::Desktop => {
                let mut out = vec![DirNode {
                    name: "マイ コンピュータ".to_string(),
                    icon: IconKind::Computer,
                    kind: NodeKind::MyComputer,
                    children: None,
                    has_sub: true,
                }];
                if let Some(docs) = documents_dir() {
                    let mut node = DirNode::folder(docs);
                    node.name = "マイ ドキュメント".to_string();
                    out.push(node);
                }
                for (name, icon) in [
                    ("Internet Explorer", IconKind::Globe),
                    ("ネットワーク コンピュータ", IconKind::Network),
                    ("ごみ箱", IconKind::Trash),
                ] {
                    out.push(DirNode {
                        name: name.to_string(),
                        icon,
                        kind: NodeKind::Virtual,
                        children: Some(Vec::new()),
                        has_sub: false,
                    });
                }
                out
            }
            NodeKind::MyComputer => drives()
                .into_iter()
                .map(|(name, path, icon)| {
                    let mut node = DirNode::folder(path);
                    node.name = name;
                    node.icon = icon;
                    node
                })
                .collect(),
            NodeKind::Folder(path) => {
                let mut dirs: Vec<DirNode> = Vec::new();
                if let Ok(rd) = std::fs::read_dir(path) {
                    for item in rd.flatten() {
                        if item.metadata().is_ok_and(|m| m.is_dir()) {
                            dirs.push(DirNode::folder(item.path()));
                        }
                    }
                }
                dirs.sort_by_key(|a| a.name.to_lowercase());
                dirs
            }
            NodeKind::Virtual => Vec::new(),
        };
        self.has_sub = !children.is_empty();
        self.children = Some(children);
    }
    fn to_tree_node(&self) -> TreeNode {
        let mut node = TreeNode::new(self.name.clone()).icon(self.icon);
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
    fn location_at(&self, path: &[usize]) -> Option<Location> {
        if path.is_empty() {
            return self.location();
        }
        self.children
            .as_ref()?
            .get(path[0])?
            .location_at(&path[1..])
    }
    /// Index path of `target` if it is this node or a loaded
    /// descendant; loads levels along the way.
    fn find_path(&mut self, target: &Location) -> Option<Vec<usize>> {
        if self.location().as_ref() == Some(target) {
            return Some(Vec::new());
        }
        // Prune folder subtrees that cannot contain the target.
        if let (NodeKind::Folder(here), Location::Folder(want)) = (&self.kind, target)
            && !want.starts_with(here)
        {
            return None;
        }
        if matches!(self.kind, NodeKind::Virtual) {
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
    location: Location,
    entries: Vec<Entry>,
    selected: Option<usize>,
    mode: ListViewMode,
    sort: (SortKey, bool), // (key, ascending)
    back_stack: Vec<Location>,
    forward_stack: Vec<Location>,
    address_history: Vec<Location>,
    favorites: Vec<Location>,
    address: Entity<InputState>,
    tree_root: DirNode,
    tree_selected: Option<Vec<usize>>,
    split_ratio: f32,
    show_toolbar: bool,
    show_statusbar: bool,
    show_folders: bool,
    dialog: Dialog,
    _address_sub: Subscription,
}

impl Explorer {
    fn new(start: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let location = Location::Folder(start);
        let address = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(location.address_text(), window, cx);
            state
        });
        let sub = cx.subscribe_in(&address, window, |this, input, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.navigate_typed(text, window, cx);
            }
        });
        let mut tree_root = DirNode::desktop();
        tree_root.load();
        let entries = entries_for(&location).unwrap_or_default();
        let tree_selected = tree_root
            .find_path(&location)
            .map(|mut p| {
                p.insert(0, 0);
                p
            })
            .or(Some(vec![0]));
        let mode = match std::env::var("GPUI98_EXPLORER_MODE").as_deref() {
            Ok("icon") => ListViewMode::Icon,
            Ok("small") => ListViewMode::SmallIcon,
            Ok("list") => ListViewMode::List,
            _ => ListViewMode::Details,
        };
        let selected = std::env::var("GPUI98_EXPLORER_SELECT")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|i| *i < entries.len());
        Self {
            scheme: Scheme::CLASSIC,
            location: location.clone(),
            entries,
            selected,
            mode,
            sort: (SortKey::Name, true),
            // Capture helper: seed history so 戻る is enabled like a
            // real session that navigated here.
            back_stack: if std::env::var_os("GPUI98_EXPLORER_HISTORY").is_some() {
                vec![Location::MyComputer, Location::Desktop]
            } else {
                Vec::new()
            },
            forward_stack: Vec::new(),
            address_history: vec![location],
            favorites: Vec::new(),
            address,
            tree_root,
            tree_selected,
            split_ratio: 0.30,
            show_toolbar: true,
            show_statusbar: true,
            show_folders: true,
            dialog: Dialog::None,
            _address_sub: sub,
        }
    }

    fn sync_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.location.address_text();
        self.address
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// Navigate, recording history. Errors become a MessageBox and
    /// the current folder stays put.
    fn navigate(&mut self, target: Location, window: &mut Window, cx: &mut Context<Self>) {
        if target == self.location {
            self.refresh(window, cx);
            return;
        }
        match entries_for(&target) {
            Ok(entries) => {
                self.back_stack.push(self.location.clone());
                self.forward_stack.clear();
                self.apply(target, entries, window, cx);
            }
            Err(e) => {
                self.dialog = Dialog::Message {
                    title: "エクスプローラ".to_string(),
                    body: format!("{} にアクセスできません。\n\n{e}", target.address_text()),
                };
                self.sync_address(window, cx);
                cx.notify();
            }
        }
    }

    fn apply(
        &mut self,
        target: Location,
        mut entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Virtual locations keep their fixed object order.
        if matches!(target, Location::Folder(_)) {
            sort_entries(&mut entries, self.sort);
        }
        self.location = target;
        self.entries = entries;
        self.selected = None;
        if self.address_history.first() != Some(&self.location) {
            self.address_history.retain(|p| p != &self.location);
            self.address_history.insert(0, self.location.clone());
            self.address_history.truncate(12);
        }
        self.tree_selected = self
            .tree_root
            .find_path(&self.location)
            .map(|mut p| {
                p.insert(0, 0);
                p
            })
            .or(self.tree_selected.clone());
        self.sync_address(window, cx);
        cx.notify();
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match entries_for(&self.location) {
            Ok(mut entries) => {
                if matches!(self.location, Location::Folder(_)) {
                    sort_entries(&mut entries, self.sort);
                }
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

    fn go_back_steps(&mut self, steps: usize, window: &mut Window, cx: &mut Context<Self>) {
        for _ in 0..steps {
            let Some(prev) = self.back_stack.pop() else {
                break;
            };
            match entries_for(&prev) {
                Ok(entries) => {
                    self.forward_stack.push(self.location.clone());
                    self.apply(prev, entries, window, cx);
                }
                Err(_) => {
                    self.refresh(window, cx);
                    break;
                }
            }
        }
    }

    fn go_forward_steps(&mut self, steps: usize, window: &mut Window, cx: &mut Context<Self>) {
        for _ in 0..steps {
            let Some(next) = self.forward_stack.pop() else {
                break;
            };
            match entries_for(&next) {
                Ok(entries) => {
                    self.back_stack.push(self.location.clone());
                    self.apply(next, entries, window, cx);
                }
                Err(_) => {
                    self.refresh(window, cx);
                    break;
                }
            }
        }
    }

    fn parent_location(&self) -> Option<Location> {
        match &self.location {
            Location::Desktop => None,
            Location::MyComputer => Some(Location::Desktop),
            Location::Folder(path) => match path.parent() {
                Some(parent) => Some(Location::Folder(parent.to_path_buf())),
                None => Some(Location::MyComputer),
            },
        }
    }

    fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.parent_location() {
            self.navigate(parent, window, cx);
        }
    }

    fn navigate_typed(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.trim().trim_matches('"').to_string();
        if text.is_empty() {
            self.sync_address(window, cx);
            return;
        }
        match text.as_str() {
            "デスクトップ" => return self.navigate(Location::Desktop, window, cx),
            "マイ コンピュータ" | "マイコンピュータ" => {
                return self.navigate(Location::MyComputer, window, cx);
            }
            _ => {}
        }
        let mut target = PathBuf::from(&text);
        if !target.is_absolute()
            && let Location::Folder(cwd) = &self.location
        {
            target = cwd.join(target);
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
            self.navigate(Location::Folder(normalized), window, cx);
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
        if let Some(target) = entry.target.clone() {
            self.navigate(target, window, cx);
        } else if entry.is_dir && !entry.path.as_os_str().is_empty() {
            self.navigate(Location::Folder(entry.path), window, cx);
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

    fn sort_column(&self) -> usize {
        match self.sort.0 {
            SortKey::Name => 0,
            SortKey::Size => 1,
            SortKey::Kind => 2,
            SortKey::Modified => 3,
        }
    }

    /// Status bar left panel: object count / selection.
    fn status_count(&self) -> String {
        match self.selected {
            Some(_) => "1 個のオブジェクトを選択".to_string(),
            None => format!("{} 個のオブジェクト", self.entries.len()),
        }
    }

    /// Status bar middle panel: selected size, else total file size
    /// (the original appends free disk space; no std-only API).
    fn status_size(&self) -> String {
        match self.selected.and_then(|i| self.entries.get(i)) {
            Some(entry) if !entry.is_dir => format_size(entry.size),
            Some(_) => String::new(),
            None => {
                let total: u64 = self
                    .entries
                    .iter()
                    .filter(|e| !e.is_dir)
                    .map(|e| e.size)
                    .sum();
                if total > 0 {
                    format_size(total)
                } else {
                    String::new()
                }
            }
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
    #[allow(clippy::too_many_arguments)]
    fn tool_button(
        &self,
        weak: &WeakEntity<Self>,
        id: &'static str,
        label: &'static str,
        icon: IconKind,
        width: f32,
        disabled: bool,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> ToolButton {
        let weak = weak.clone();
        ToolButton::new(id, label, self.scheme)
            .icon(icon)
            .layout(ToolTextLayout::Below)
            .large_icon(true)
            .width(width)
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
                            .map(display_path)
                            .unwrap_or_else(|| self.location.display_name()),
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
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(body)
                .into_any_element(),
        )
    }
}

/// Own emblem for the menu band's right box (the original holds the
/// IE logo, a Microsoft asset we do not copy): dark sunken box with
/// an abstract four-pane mark.
fn menu_emblem(scheme: Scheme) -> gpui_98::kit::AnyElement {
    div()
        .relative()
        .w(px(38.0))
        .h(px(22.0))
        .flex_none()
        .bg(gpui_98::Rgb(0x000000))
        .flex()
        .items_center()
        .justify_center()
        .child(gpui_98::icon(IconKind::Explorer, 20.0, scheme, false))
        .child(gpui_98::bevel_overlay(gpui_98::BevelStyle::Sunken, scheme))
        .into_any_element()
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = self.scheme;
        let weak = cx.weak_entity();
        let win_h = f32::from(window.bounds().size.height);
        let win_w = f32::from(window.bounds().size.width);
        let toolbar_h = if self.show_toolbar { 48.0 } else { 0.0 };
        let status_h = if self.show_statusbar { 21.0 } else { 0.0 };
        // frame + caption + menu band + toolbar band + address band
        // + content bottom padding + status
        let content_h = (win_h
            - metrics::WINDOW_FRAME * 2.0
            - metrics::CAPTION_HEIGHT
            - 26.0
            - toolbar_h
            - 26.0
            - status_h
            - 2.0)
            .max(120.0);

        let can_back = !self.back_stack.is_empty();
        let can_forward = !self.forward_stack.is_empty();
        let can_up = self.parent_location().is_some();
        let has_selection = self.selected.is_some();

        let mut favorite_items = vec![
            MenuItem::new("fav-add", "お気に入りに追加(&A)"),
            MenuItem::new("fav-organize", "お気に入りの整理(&O)").disabled(true),
        ];
        if !self.favorites.is_empty() {
            favorite_items.push(MenuItem::separator());
            for (i, fav) in self.favorites.iter().enumerate() {
                favorite_items.push(MenuItem::new(format!("fav-{i}"), fav.display_name()));
            }
        }

        let menus = vec![
            Menu::new(
                "ファイル(&F)",
                vec![
                    MenuItem::new("open", "開く(&O)").disabled(!has_selection),
                    MenuItem::separator(),
                    MenuItem::new("shortcut", "ショートカットの作成(&S)").disabled(true),
                    MenuItem::new("delete", "削除(&D)").disabled(true),
                    MenuItem::new("rename", "名前の変更(&M)").disabled(true),
                    MenuItem::new("properties", "プロパティ(&R)").disabled(!has_selection),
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
                    MenuItem::new("invert", "選択の切り替え(&I)"),
                ],
            ),
            Menu::new(
                "表示(&V)",
                vec![
                    MenuItem::new("toolbar", "ツールバー(&T)").checked(self.show_toolbar),
                    MenuItem::new("statusbar", "ステータスバー(&S)").checked(self.show_statusbar),
                    MenuItem::new("folders", "フォルダバー(&F)").checked(self.show_folders),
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
                "移動(&G)",
                vec![
                    MenuItem::new("back", "戻る(&B)").disabled(!can_back),
                    MenuItem::new("forward", "進む(&F)").disabled(!can_forward),
                    MenuItem::separator(),
                    MenuItem::new("up", "1つ上のフォルダ(&U)").disabled(!can_up),
                ],
            ),
            Menu::new("お気に入り(&A)", favorite_items),
            Menu::new(
                "ツール(&T)",
                vec![
                    MenuItem::new("map-drive", "ネットワーク ドライブの割り当て(&M)")
                        .disabled(true),
                    MenuItem::new("unmap-drive", "ネットワーク ドライブの切断(&D)").disabled(true),
                    MenuItem::separator(),
                    MenuItem::new("folder-options", "フォルダ オプション(&O)"),
                ],
            ),
            Menu::new(
                "ヘルプ(&H)",
                vec![
                    MenuItem::new("help-topics", "ヘルプ トピック(&H)"),
                    MenuItem::separator(),
                    MenuItem::new("about", "バージョン情報(&A)"),
                ],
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
            .map(|loc| (loc.address_text(), loc.icon()))
            .collect();
        let title = format!("エクスプローラ - {}", self.location.display_name());

        // History dropdowns: most recent first, ids are step counts.
        let back_items: Vec<MenuItem> = self
            .back_stack
            .iter()
            .rev()
            .enumerate()
            .map(|(i, loc)| MenuItem::new(i.to_string(), loc.display_name()))
            .collect();
        let forward_items: Vec<MenuItem> = self
            .forward_stack
            .iter()
            .rev()
            .enumerate()
            .map(|(i, loc)| MenuItem::new(i.to_string(), loc.display_name()))
            .collect();
        let view_items: Vec<MenuItem> = [
            ("大きいアイコン", ListViewMode::Icon),
            ("小さいアイコン", ListViewMode::SmallIcon),
            ("一覧", ListViewMode::List),
            ("詳細", ListViewMode::Details),
        ]
        .iter()
        .enumerate()
        .map(|(i, (label, mode))| MenuItem::new(i.to_string(), *label).checked(self.mode == *mode))
        .collect();

        let weak_menu = weak.clone();
        let weak_tree = weak.clone();
        let weak_tree_expand = weak.clone();
        let weak_tree_close = weak.clone();
        let weak_list = weak.clone();
        let weak_activate = weak.clone();
        let weak_sort = weak.clone();
        let weak_ctx = weak.clone();
        let weak_addr = weak.clone();
        let weak_go = weak.clone();
        let weak_split = weak.clone();
        let weak_keys = weak.clone();
        let weak_back_menu = weak.clone();
        let weak_forward_menu = weak.clone();
        let weak_view_menu = weak.clone();

        let list_view = ContextMenu::new("ctx", scheme)
            .items(vec![
                MenuItem::new("open", "開く(&O)").disabled(!has_selection),
                MenuItem::separator(),
                MenuItem::new("rename", "名前の変更(&M)").disabled(true),
                MenuItem::new("delete", "削除(&D)").disabled(!has_selection),
                MenuItem::separator(),
                MenuItem::new("refresh", "最新の情報に更新(&E)"),
                MenuItem::new("properties", "プロパティ(&R)").disabled(!has_selection),
            ])
            .on_select(move |id, window, cx| {
                let _ = weak_ctx.update(cx, |this, cx| match id.as_str() {
                    "open" => {
                        if let Some(i) = this.selected {
                            this.activate(i, window, cx);
                        }
                    }
                    "delete" => this.read_only_notice(cx),
                    "refresh" => this.refresh(window, cx),
                    "properties" => {
                        if let Some(entry) =
                            this.selected.and_then(|i| this.entries.get(i).cloned())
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
                        ("名前".to_string(), 200.0),
                        ("サイズ".to_string(), 75.0),
                        ("種類".to_string(), 150.0),
                        ("更新日時".to_string(), 120.0),
                    ])
                    .column_alignments(vec![false, true, false, false])
                    .sort(Some((self.sort_column(), self.sort.1)))
                    .show_selection_always(true)
                    .always_scrollbars(true)
                    .height(content_h)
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
            );

        let content = if self.show_folders {
            div()
                .child(
                    SplitView::new("split", scheme)
                        .vertical(true)
                        .plain_splitter(true)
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
                                    // フォルダ header bar with X close.
                                    div()
                                        .h(px(20.0))
                                        .pl(px(6.0))
                                        .pr(px(2.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .child(div().flex_1().child(Label::new("フォルダ", scheme)))
                                        .child(
                                            div()
                                                .id("folders-close")
                                                .relative()
                                                .w(px(16.0))
                                                .h(px(14.0))
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_click(move |_, _, cx| {
                                                    let _ =
                                                        weak_tree_close.update(cx, |this, cx| {
                                                            this.show_folders = false;
                                                            cx.notify();
                                                        });
                                                })
                                                .child(
                                                    canvas(
                                                        |_, _, _| {},
                                                        move |bounds, _, window, _| {
                                                            let ox = bounds.origin.x;
                                                            let oy = bounds.origin.y;
                                                            for i in 0..6 {
                                                                let f = i as f32;
                                                                for (x, y) in [
                                                                    (5.0 + f, 4.0 + f),
                                                                    (10.0 - f, 4.0 + f),
                                                                ] {
                                                                    window.paint_quad(fill(
                                                                        Bounds::new(
                                                                            point(
                                                                                ox + px(x),
                                                                                oy + px(y),
                                                                            ),
                                                                            size(px(2.0), px(1.0)),
                                                                        ),
                                                                        scheme.control_text,
                                                                    ));
                                                                }
                                                            }
                                                        },
                                                    )
                                                    .absolute()
                                                    .top_0()
                                                    .left_0()
                                                    .size_full(),
                                                ),
                                        ),
                                )
                                .child(
                                    TreeView::new("tree", scheme)
                                        .nodes(tree_nodes)
                                        .selected(self.tree_selected.clone())
                                        .root_box(false)
                                        .show_selection_always(true)
                                        .always_scrollbars(true)
                                        .height(content_h - 20.0)
                                        .on_select(move |path, window, cx| {
                                            let _ = weak_tree.update(cx, |this, cx| {
                                                this.tree_selected = Some(path.clone());
                                                let target = if path.len() <= 1 {
                                                    Some(Location::Desktop)
                                                } else {
                                                    this.tree_root.location_at(&path[1..])
                                                };
                                                match target {
                                                    Some(target) => {
                                                        this.navigate(target, window, cx)
                                                    }
                                                    None => cx.notify(),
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
                        .second(list_view),
                )
                .into_any_element()
        } else {
            div().child(list_view).into_any_element()
        };

        let root = ClassicWindow::new(title, scheme)
            .icon(IconKind::Explorer)
            .child(
                RebarBand::new("menu-band", scheme)
                    .height(26.0)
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
                                    "properties" => {
                                        if let Some(entry) = this
                                            .selected
                                            .and_then(|i| this.entries.get(i).cloned())
                                        {
                                            this.dialog = Dialog::Properties(entry);
                                            cx.notify();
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
                                    "invert" => {
                                        this.selected = match this.selected {
                                            Some(_) => None,
                                            None if !this.entries.is_empty() => Some(0),
                                            None => None,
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
                                    "folders" => {
                                        this.show_folders = !this.show_folders;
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
                                    "back" => this.go_back_steps(1, window, cx),
                                    "forward" => this.go_forward_steps(1, window, cx),
                                    "up" => this.go_up(window, cx),
                                    "fav-add" => {
                                        if !this.favorites.contains(&this.location) {
                                            this.favorites.push(this.location.clone());
                                        }
                                        cx.notify();
                                    }
                                    "folder-options" => {
                                        this.dialog = Dialog::Message {
                                            title: "フォルダ オプション".to_string(),
                                            body: "サンプルでは設定を変更できません。"
                                                .to_string(),
                                        };
                                        cx.notify();
                                    }
                                    "help-topics" => {
                                        this.dialog = Dialog::Message {
                                            title: "ヘルプ".to_string(),
                                            body: "フォルダをダブルクリックで開きます。\nアドレスバーにパスを入力して Enter でも移動できます。"
                                                .to_string(),
                                        };
                                        cx.notify();
                                    }
                                    "about" => {
                                        this.dialog = Dialog::About;
                                        cx.notify();
                                    }
                                    other => {
                                        if let Some(index) = other
                                            .strip_prefix("fav-")
                                            .and_then(|n| n.parse::<usize>().ok())
                                            && let Some(target) =
                                                this.favorites.get(index).cloned()
                                        {
                                            this.navigate(target, window, cx);
                                        }
                                    }
                                });
                            }),
                    )
                    .child(div().flex_1())
                    .child(menu_emblem(scheme)),
            )
            .when(self.show_toolbar, |d| {
                d.child(
                    RebarBand::new("toolbar-band", scheme).height(48.0).child(
                        ToolBar::new(scheme)
                            .etched_line(false)
                            .child(
                                self.tool_button(
                                    &weak,
                                    "tb-back",
                                    "戻る",
                                    IconKind::Back,
                                    56.0,
                                    !can_back,
                                    |this, window, cx| this.go_back_steps(1, window, cx),
                                )
                                .dropdown_menu(back_items, move |i, window, cx| {
                                    let _ = weak_back_menu.update(cx, |this, cx| {
                                        this.go_back_steps(i + 1, window, cx)
                                    });
                                }),
                            )
                            .child(
                                self.tool_button(
                                    &weak,
                                    "tb-forward",
                                    "進む",
                                    IconKind::Forward,
                                    56.0,
                                    !can_forward,
                                    |this, window, cx| this.go_forward_steps(1, window, cx),
                                )
                                .dropdown_menu(forward_items, move |i, window, cx| {
                                    let _ = weak_forward_menu.update(cx, |this, cx| {
                                        this.go_forward_steps(i + 1, window, cx)
                                    });
                                }),
                            )
                            .child(self.tool_button(
                                &weak,
                                "tb-up",
                                "上へ",
                                IconKind::Up,
                                48.0,
                                !can_up,
                                |this, window, cx| this.go_up(window, cx),
                            ))
                            .child(ToolSeparator::new(scheme))
                            .child(self.tool_button(
                                &weak,
                                "tb-cut",
                                "切り取り",
                                IconKind::Cut,
                                56.0,
                                true,
                                |this, _, cx| this.read_only_notice(cx),
                            ))
                            .child(self.tool_button(
                                &weak,
                                "tb-copy",
                                "コピー",
                                IconKind::Copy,
                                48.0,
                                true,
                                |this, _, cx| this.read_only_notice(cx),
                            ))
                            .child(self.tool_button(
                                &weak,
                                "tb-paste",
                                "貼り付け",
                                IconKind::Paste,
                                56.0,
                                true,
                                |this, _, cx| this.read_only_notice(cx),
                            ))
                            .child(ToolSeparator::new(scheme))
                            .child(self.tool_button(
                                &weak,
                                "tb-undo",
                                "元に戻す",
                                IconKind::Undo,
                                64.0,
                                true,
                                |this, _, cx| this.read_only_notice(cx),
                            ))
                            .child(ToolSeparator::new(scheme))
                            .child(self.tool_button(
                                &weak,
                                "tb-delete",
                                "削除",
                                IconKind::Delete,
                                48.0,
                                !has_selection,
                                |this, _, cx| this.read_only_notice(cx),
                            ))
                            .child(self.tool_button(
                                &weak,
                                "tb-props",
                                "プロパティ",
                                IconKind::Properties,
                                72.0,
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
                            .child(
                                self.tool_button(
                                    &weak,
                                    "tb-views",
                                    "表示",
                                    IconKind::Views,
                                    56.0,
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
                                )
                                .dropdown_menu(view_items, move |i, _, cx| {
                                    let _ = weak_view_menu.update(cx, |this, cx| {
                                        this.mode = [
                                            ListViewMode::Icon,
                                            ListViewMode::SmallIcon,
                                            ListViewMode::List,
                                            ListViewMode::Details,
                                        ][i.min(3)];
                                        cx.notify();
                                    });
                                }),
                            ),
                    ),
                )
            })
            .child(
                RebarBand::new("address-band", scheme)
                    .height(26.0)
                    .child(Label::new("アドレス(&D)", scheme))
                    .child(
                        div().ml(px(4.0)).child(
                            ComboBoxEx::new("address", scheme)
                                .editable(self.address.clone())
                                .items(address_items)
                                .selected(0)
                                .width((win_w - 164.0).max(180.0))
                                .on_select(move |i, window, cx| {
                                    let _ = weak_addr.update(cx, |this, cx| {
                                        if let Some(target) =
                                            this.address_history.get(i).cloned()
                                        {
                                            this.navigate(target, window, cx);
                                        }
                                    });
                                }),
                        ),
                    )
                    .child(
                        div().ml(px(2.0)).child(
                            ToolButton::new("go", "移動", scheme)
                                .icon(IconKind::Go)
                                .layout(ToolTextLayout::Right)
                                .width(52.0)
                                .on_click(move |window, cx| {
                                    let _ = weak_go.update(cx, |this, cx| {
                                        let text =
                                            this.address.read(cx).value().to_string();
                                        this.navigate_typed(text, window, cx);
                                    });
                                }),
                        ),
                    ),
            )
            .child(
                div()
                    .id("content")
                    .h(px(content_h + 2.0))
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
                                this.go_back_steps(1, window, cx);
                            }
                        });
                        cx.stop_propagation();
                    })
                    .child(content),
            )
            .when(self.show_statusbar, |d| {
                d.child(
                    div().px(px(2.0)).pb(px(2.0)).child(
                        StatusBar::new(scheme)
                            .size_grip(true)
                            .panel(self.status_count(), None)
                            .panel(self.status_size(), Some(190.0))
                            .panel_icon(
                                "マイ コンピュータ",
                                Some(150.0),
                                IconKind::Computer,
                            ),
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
