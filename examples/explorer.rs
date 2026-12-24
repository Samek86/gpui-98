//! gpui-98 Explorer sample: a working Windows 98 Explorer clone.
//!
//! Real filesystem browsing and file operations: virtual Desktop /
//! My Computer roots in the folder tree (like the original),
//! ListView in four modes, editable address combo with history and
//! a Go button, back/forward navigation with history dropdowns,
//! context menu, properties and About dialogs. Copy / cut / paste
//! (Ctrl+C/X/V, toolbar, menus), inline rename (F2), new folder,
//! delete to the recycle bin / trash after confirmation, and
//! drag-and-drop from the list onto tree or list folders (move,
//! Ctrl for copy, Esc cancels) all operate on real files; every
//! destructive step asks first. Undo and shortcut creation stay
//! disabled. Fidelity notes: `docs/explorer-fidelity.md`.
//!
//! Clipboard: an internal file clipboard is authoritative; the OS
//! clipboard is also written as file paths and read back on paste,
//! so files copied in the OS file manager paste here where GPUI
//! supports it (Windows: CF_HDROP read works, write is a no-op in
//! GPUI's Windows clipboard, so copying *to* Explorer does not
//! work there yet).
//!
//! Run: `cargo run --example explorer -- [start-dir]`
//! Capture helpers: `GPUI98_EXPLORER_MODE=icon|small|list|details`,
//! `GPUI98_EXPLORER_SELECT=<index>`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_98::kit::base::input::{InputEvent, InputState};
use gpui_98::kit::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement as _, Styled, Subscription, WeakEntity, Window, div, point,
    prelude::FluentBuilder as _, px, size,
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
    /// `path` is this node's TreeView index path (root is `[0]`);
    /// `drop_target` is the path currently highlighted for a drag.
    fn to_tree_node(&self, path: &[usize], drop_target: Option<&[usize]>) -> TreeNode {
        let mut node = TreeNode::new(self.name.clone())
            .icon(self.icon)
            .drop_target(drop_target == Some(path));
        match &self.children {
            Some(children) => {
                for (i, child) in children.iter().enumerate() {
                    let mut child_path = path.to_vec();
                    child_path.push(i);
                    node = node.child(child.to_tree_node(&child_path, drop_target));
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
    /// Reload the loaded node for folder `dir` (after a file
    /// operation changed its children), wherever it sits in the
    /// tree. Unloaded subtrees are left alone.
    fn reload_folder(&mut self, dir: &Path) {
        if let NodeKind::Folder(path) = &self.kind
            && path == dir
        {
            self.children = None;
            self.load();
            return;
        }
        if let Some(children) = &mut self.children {
            for child in children {
                child.reload_folder(dir);
            }
        }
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

// ------------------------------------------------------------ file ops

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipMode {
    Copy,
    /// Cut-paste and drag-move.
    Move,
}

/// "コピー ～ name", then "コピー (2) ～ name", ... (Win98 naming
/// for pasting a copy into the same folder).
fn unique_copy_name(dir: &Path, name: &str) -> String {
    let first = format!("コピー ～ {name}");
    if !dir.join(&first).exists() {
        return first;
    }
    for n in 2.. {
        let candidate = format!("コピー ({n}) ～ {name}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

/// "新しいフォルダ", then "新しいフォルダ (2)", ...
fn unique_new_folder_name(dir: &Path) -> String {
    if !dir.join("新しいフォルダ").exists() {
        return "新しいフォルダ".to_string();
    }
    for n in 2.. {
        let candidate = format!("新しいフォルダ ({n})");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

/// A name the user typed in the rename editor, or why it is invalid.
fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("名前を入力してください。".to_string());
    }
    if name == "." || name == ".." || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
    {
        return Err("ファイル名に次の文字は使えません:\n\\ / : * ? \" < > |".to_string());
    }
    Ok(name)
}

/// Recursive copy; an existing destination directory is merged
/// into (Explorer's overwrite behaviour), files are replaced.
fn copy_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(src).map_err(|e| format!("{}: {e}", display_path(src)))?;
    if meta.is_dir() {
        std::fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", display_path(dst)))?;
        let rd = std::fs::read_dir(src).map_err(|e| format!("{}: {e}", display_path(src)))?;
        for item in rd {
            let item = item.map_err(|e| format!("{e}"))?;
            copy_recursive(&item.path(), &dst.join(item.file_name()))?;
        }
        Ok(())
    } else {
        if dst.is_dir() {
            return Err(format!(
                "{} はフォルダなので上書きできません。",
                display_path(dst)
            ));
        }
        std::fs::copy(src, dst)
            .map(|_| ())
            .map_err(|e| format!("{}: {e}", display_path(src)))
    }
}

fn remove_path(path: &Path) -> Result<(), String> {
    let result = if path.is_dir() && !path.is_symlink() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    result.map_err(|e| format!("{}: {e}", display_path(path)))
}

/// Move `src` to `dst` (overwrite already confirmed by the caller):
/// rename when possible, copy+delete across filesystems, merge
/// when both sides are folders.
fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.exists() {
        if src.is_dir() && dst.is_dir() {
            copy_recursive(src, dst)?;
            return remove_path(src);
        }
        remove_path(dst)?;
    }
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_recursive(src, dst)?;
            remove_path(src)
        }
    }
}

/// Move `path` into a freedesktop-style trash directory
/// (`files/` + `info/*.trashinfo`), picking a free name.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn trash_into(trash_dir: &Path, path: &Path) -> Result<(), String> {
    let files = trash_dir.join("files");
    let info = trash_dir.join("info");
    std::fs::create_dir_all(&files).map_err(|e| format!("{e}"))?;
    std::fs::create_dir_all(&info).map_err(|e| format!("{e}"))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let mut candidate = name.clone();
    for n in 2.. {
        if !files.join(&candidate).exists() && !info.join(format!("{candidate}.trashinfo")).exists()
        {
            break;
        }
        candidate = format!("{name} ({n})");
    }
    let absolute = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let encoded: String = absolute
        .to_string_lossy()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let tod = secs.rem_euclid(86_400);
    let info_text = format!(
        "[Trash Info]\nPath={encoded}\nDeletionDate={y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}\n",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    );
    std::fs::write(info.join(format!("{candidate}.trashinfo")), info_text)
        .map_err(|e| format!("{e}"))?;
    move_path(path, &files.join(&candidate))
}

/// Send `path` to the recycle bin / trash. Never falls back to a
/// permanent delete: failure is an error the caller shows.
fn recycle(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        // No unsafe FFI in this crate (SHFileOperation is out), so
        // ask .NET's FileSystem API through PowerShell; the path
        // travels in an environment variable, never in the script
        // text, so quoting cannot break out.
        use std::os::windows::process::CommandExt as _;
        let script = "Add-Type -AssemblyName Microsoft.VisualBasic; \
            $p = $env:GPUI98_RECYCLE_PATH; \
            if ([IO.Directory]::Exists($p)) { \
                [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($p, 'OnlyErrorDialogs', 'SendToRecycleBin') \
            } else { \
                [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($p, 'OnlyErrorDialogs', 'SendToRecycleBin') \
            }";
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("GPUI98_RECYCLE_PATH", path)
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status()
            .map_err(|e| format!("ごみ箱へ移動できませんでした: {e}"))?;
        if status.success() && !path.exists() {
            Ok(())
        } else {
            Err("ごみ箱へ移動できませんでした。".to_string())
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or("HOME が分かりません。")?;
        let trash = PathBuf::from(home).join(".Trash");
        std::fs::create_dir_all(&trash).map_err(|e| format!("{e}"))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string());
        let mut candidate = name.clone();
        for n in 2.. {
            if !trash.join(&candidate).exists() {
                break;
            }
            candidate = format!("{name} ({n})");
        }
        move_path(path, &trash.join(candidate))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or("ごみ箱の場所が分かりません。")?;
        trash_into(&data_home.join("Trash"), path)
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
    Message {
        title: String,
        body: String,
    },
    /// Delete confirmation (recycle bin); はい performs it.
    ConfirmDelete(Entry),
    /// Overwrite confirmation for a paste / drop transfer.
    ConfirmOverwrite {
        sources: Vec<PathBuf>,
        dest: PathBuf,
        mode: ClipMode,
        names: Vec<String>,
    },
}

/// Internal file clipboard. `os_snapshot` is what the OS clipboard
/// held when we copied, so paste can tell "still ours" apart from
/// "the user copied something else in the OS file manager since".
struct FileClip {
    paths: Vec<PathBuf>,
    mode: ClipMode,
    os_snapshot: Vec<PathBuf>,
}

/// In-progress drag from the list. `active` once the pointer moved
/// past the threshold; before that it is just a click.
struct DragState {
    index: usize,
    start: (f32, f32),
    pos: (f32, f32),
    active: bool,
    copy: bool,
    target_list: Option<usize>,
    target_tree: Option<Vec<usize>>,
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
    clipboard: Option<FileClip>,
    drag: Option<DragState>,
    renaming: Option<usize>,
    rename_input: Entity<InputState>,
    /// Keyboard focus for the file list, owned here so it can be
    /// restored after rename/dialogs unmount the focused element.
    list_focus: FocusHandle,
    /// Previous render's dialog/rename state, for focus restore.
    was_modal: bool,
    /// Cached OS-clipboard file paths (paste enable state), with
    /// the time they were read; reading every render is wasteful
    /// and, on X11, a round-trip to the selection owner.
    os_clip_cache: (Instant, Vec<PathBuf>),
    _address_sub: Subscription,
    _rename_sub: Subscription,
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
        let rename_input = cx.new(|cx| InputState::new(window, cx));
        let rename_sub =
            cx.subscribe_in(&rename_input, window, |this, _input, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.commit_rename(window, cx);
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
            clipboard: None,
            drag: None,
            renaming: None,
            rename_input,
            list_focus: cx.focus_handle(),
            was_modal: false,
            os_clip_cache: (
                Instant::now() - std::time::Duration::from_secs(10),
                Vec::new(),
            ),
            _address_sub: sub,
            _rename_sub: rename_sub,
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
        self.renaming = None;
        self.drag = None;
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
        if self.renaming.is_some() {
            return;
        }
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
                body: format!("{} はサンプルでは開きません。", entry.name),
            };
            cx.notify();
        }
    }

    // ---------------------------------------------------- file operations

    fn current_dir(&self) -> Option<PathBuf> {
        match &self.location {
            Location::Folder(path) => Some(path.clone()),
            _ => None,
        }
    }

    /// The selected entry when it is a real file/folder that file
    /// operations may touch (not a virtual Desktop/My Computer
    /// object).
    fn selected_real(&self) -> Option<Entry> {
        let entry = self.selected.and_then(|i| self.entries.get(i).cloned())?;
        if entry.target.is_none()
            && !entry.path.as_os_str().is_empty()
            && matches!(self.location, Location::Folder(_))
        {
            Some(entry)
        } else {
            None
        }
    }

    fn error_dialog(&mut self, body: String, cx: &mut Context<Self>) {
        self.dialog = Dialog::Message {
            title: "エクスプローラ".to_string(),
            body,
        };
        cx.notify();
    }

    /// File paths currently on the OS clipboard, if any.
    fn os_clip_paths(cx: &App) -> Vec<PathBuf> {
        let Some(item) = cx.read_from_clipboard() else {
            return Vec::new();
        };
        for entry in item.entries() {
            if let ClipboardEntry::ExternalPaths(paths) = entry {
                return paths.paths().to_vec();
            }
        }
        Vec::new()
    }

    /// Paste would do something: internal clipboard, or files on
    /// the OS clipboard (cached; see `os_clip_cache`).
    fn can_paste(&mut self, cx: &App) -> bool {
        if self.current_dir().is_none() {
            return false;
        }
        if self.clipboard.is_some() {
            return true;
        }
        if self.drag.is_none() && self.os_clip_cache.0.elapsed().as_millis() > 800 {
            self.os_clip_cache = (Instant::now(), Self::os_clip_paths(cx));
        }
        !self.os_clip_cache.1.is_empty()
    }

    fn copy_selected(&mut self, mode: ClipMode, cx: &mut Context<Self>) {
        let Some(entry) = self.selected_real() else {
            return;
        };
        let os_snapshot = Self::os_clip_paths(cx);
        // Best effort: GPUI's Windows clipboard ignores file-path
        // entries on write (CF_HDROP read works), other platforms
        // may accept them. The internal clipboard is authoritative.
        cx.write_to_clipboard(ClipboardItem {
            entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
                [entry.path.clone()].into_iter().collect(),
            ))],
        });
        self.clipboard = Some(FileClip {
            paths: vec![entry.path],
            mode,
            os_snapshot,
        });
        cx.notify();
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dest) = self.current_dir() else {
            return;
        };
        let os_paths = Self::os_clip_paths(cx);
        let (sources, mode) = match &self.clipboard {
            // Still our copy (OS clipboard unchanged, or it holds
            // exactly our paths): honour copy vs cut.
            Some(clip)
                if os_paths.is_empty()
                    || os_paths == clip.paths
                    || os_paths == clip.os_snapshot =>
            {
                (clip.paths.clone(), clip.mode)
            }
            // The user copied files in the OS file manager since.
            _ if !os_paths.is_empty() => (os_paths, ClipMode::Copy),
            Some(clip) => (clip.paths.clone(), clip.mode),
            None => return,
        };
        self.transfer(sources, dest, mode, window, cx);
    }

    /// Copy/move `sources` into `dest`, asking before overwriting.
    fn transfer(
        &mut self,
        sources: Vec<PathBuf>,
        dest: PathBuf,
        mode: ClipMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Cut-paste / drop onto the sources' own folder: a no-op
        // that keeps the cut pending, like Explorer.
        if mode == ClipMode::Move
            && sources
                .iter()
                .all(|src| src.parent() == Some(dest.as_path()))
        {
            cx.notify();
            return;
        }
        let mut conflicts: Vec<String> = Vec::new();
        for src in &sources {
            let Some(name) = src.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            if !src.exists() {
                self.error_dialog(format!("{} が見つかりません。", display_path(src)), cx);
                return;
            }
            if src.is_dir() && dest.starts_with(src) {
                self.error_dialog(
                    format!(
                        "{} は自分自身の中には{}できません。",
                        name,
                        if mode == ClipMode::Copy {
                            "コピー"
                        } else {
                            "移動"
                        }
                    ),
                    cx,
                );
                return;
            }
            let same_folder = src.parent() == Some(dest.as_path());
            if same_folder && mode == ClipMode::Move {
                continue; // dropping/pasting onto its own folder
            }
            if !same_folder && dest.join(&name).exists() {
                conflicts.push(name);
            }
        }
        if !conflicts.is_empty() {
            self.dialog = Dialog::ConfirmOverwrite {
                sources,
                dest,
                mode,
                names: conflicts,
            };
            cx.notify();
            return;
        }
        self.perform_transfer(sources, dest, mode, window, cx);
    }

    fn perform_transfer(
        &mut self,
        sources: Vec<PathBuf>,
        dest: PathBuf,
        mode: ClipMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut first_target: Option<PathBuf> = None;
        let mut errors: Vec<String> = Vec::new();
        let mut touched: Vec<PathBuf> = vec![dest.clone()];
        for src in &sources {
            let Some(name) = src.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            if let Some(parent) = src.parent() {
                touched.push(parent.to_path_buf());
            }
            let same_folder = src.parent() == Some(dest.as_path());
            if same_folder && mode == ClipMode::Move {
                continue;
            }
            let target_name = if same_folder {
                unique_copy_name(&dest, &name)
            } else {
                name
            };
            let target = dest.join(&target_name);
            let result = match mode {
                ClipMode::Copy => copy_recursive(src, &target),
                ClipMode::Move => move_path(src, &target),
            };
            match result {
                Ok(()) => {
                    if first_target.is_none() {
                        first_target = Some(target);
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        if mode == ClipMode::Move {
            // A cut is spent once pasted/dropped, even on partial
            // failure: the sources that moved are gone.
            self.clipboard = None;
        }
        for dir in touched {
            self.tree_root.reload_folder(&dir);
        }
        self.refresh_select(first_target.as_deref(), window, cx);
        if !errors.is_empty() {
            self.error_dialog(errors.join("\n"), cx);
        }
    }

    /// Refresh the listing, keeping `select` (a path in the current
    /// folder) selected when given.
    fn refresh_select(
        &mut self,
        select: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh(window, cx);
        if let Some(path) = select {
            self.selected = self.entries.iter().position(|e| e.path == path);
            cx.notify();
        }
    }

    fn new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.current_dir() else {
            return;
        };
        let path = dir.join(unique_new_folder_name(&dir));
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.tree_root.reload_folder(&dir);
                self.refresh_select(Some(&path), window, cx);
                if let Some(index) = self.selected {
                    self.begin_rename(index, window, cx);
                }
            }
            Err(e) => self.error_dialog(format!("フォルダを作成できませんでした。\n\n{e}"), cx),
        }
    }

    fn begin_rename(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.dialog, Dialog::None) {
            return;
        }
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        if entry.target.is_some() || entry.path.as_os_str().is_empty() {
            return;
        }
        self.selected = Some(index);
        self.renaming = Some(index);
        // Select the stem only, extension excluded (files); folders
        // and dotfiles select the whole name.
        let stem_len = if entry.is_dir {
            entry.name.len()
        } else {
            Path::new(&entry.name)
                .file_stem()
                .map(|s| s.to_string_lossy().len())
                .filter(|len| *len > 0)
                .unwrap_or(entry.name.len())
        };
        let name = entry.name.clone();
        self.rename_input.update(cx, |state, cx| {
            state.set_value(name, window, cx);
            state.set_selected_range(0..stem_len, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.dialog, Dialog::None) {
            return;
        }
        let Some(index) = self.renaming else {
            return;
        };
        let Some(entry) = self.entries.get(index).cloned() else {
            self.renaming = None;
            cx.notify();
            return;
        };
        let typed = self.rename_input.read(cx).value().to_string();
        let name = match validate_name(&typed) {
            Ok(name) => name,
            Err(e) => {
                // Stay in edit mode behind the message, like Explorer.
                self.error_dialog(e, cx);
                return;
            }
        };
        if name == entry.name {
            self.renaming = None;
            cx.notify();
            return;
        }
        let target = entry
            .path
            .parent()
            .map(|parent| parent.join(&name))
            .unwrap_or_else(|| PathBuf::from(&name));
        if target.exists() {
            self.error_dialog(
                format!("{name} は既に存在します。別の名前を指定してください。"),
                cx,
            );
            return;
        }
        match std::fs::rename(&entry.path, &target) {
            Ok(()) => {
                self.renaming = None;
                if entry.is_dir
                    && let Some(parent) = entry.path.parent()
                {
                    self.tree_root.reload_folder(parent);
                }
                self.refresh_select(Some(&target), window, cx);
            }
            Err(e) => self.error_dialog(format!("名前を変更できませんでした。\n\n{e}"), cx),
        }
    }

    fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        if self.renaming.take().is_some() {
            cx.notify();
        }
    }

    fn request_delete(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.selected_real() {
            self.dialog = Dialog::ConfirmDelete(entry);
            cx.notify();
        }
    }

    fn perform_delete(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        match recycle(&entry.path) {
            Ok(()) => {
                if let Some(parent) = entry.path.parent() {
                    self.tree_root.reload_folder(parent);
                }
                self.refresh(window, cx);
            }
            Err(e) => self.error_dialog(e, cx),
        }
    }

    fn finish_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if !drag.active {
            cx.notify();
            return;
        }
        let dest = self.drop_dest_for(&drag);
        let Some(entry) = self.entries.get(drag.index).cloned() else {
            cx.notify();
            return;
        };
        match dest {
            Some(dest) if entry.target.is_none() && !entry.path.as_os_str().is_empty() => {
                let mode = if drag.copy {
                    ClipMode::Copy
                } else {
                    ClipMode::Move
                };
                self.transfer(vec![entry.path], dest, mode, window, cx);
            }
            _ => cx.notify(),
        }
    }

    fn drop_dest_for(&self, drag: &DragState) -> Option<PathBuf> {
        if let Some(path) = &drag.target_tree
            && path.len() > 1
            && let Some(Location::Folder(dir)) = self.tree_root.location_at(&path[1..])
        {
            return Some(dir);
        }
        if let Some(index) = drag.target_list
            && index != drag.index
            && let Some(entry) = self.entries.get(index)
            && entry.is_dir
            && entry.target.is_none()
            && !entry.path.as_os_str().is_empty()
        {
            return Some(entry.path.clone());
        }
        None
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
            Dialog::ConfirmDelete(entry) => {
                let entry = entry.clone();
                let weak = weak.clone();
                MessageBox::new(
                    "confirm-delete",
                    "ファイルの削除の確認",
                    format!("{} をごみ箱に移しますか？", entry.name),
                    scheme,
                )
                .icon(MessageBoxIcon::Question)
                .buttons(vec!["はい(&Y)".to_string(), "いいえ(&N)".to_string()])
                .on_button(move |button, window, cx| {
                    let entry = entry.clone();
                    let _ = weak.update(cx, |this, cx| {
                        this.dialog = Dialog::None;
                        if button == 0 {
                            this.perform_delete(entry, window, cx);
                        } else {
                            cx.notify();
                        }
                    });
                })
                .into_any_element()
            }
            Dialog::ConfirmOverwrite {
                sources,
                dest,
                mode,
                names,
            } => {
                let (sources, dest, mode) = (sources.clone(), dest.clone(), *mode);
                let weak = weak.clone();
                MessageBox::new(
                    "confirm-overwrite",
                    "ファイルの上書きの確認",
                    format!(
                        "このフォルダには既に {} が存在します。\n上書きしますか？",
                        names.join(", ")
                    ),
                    scheme,
                )
                .icon(MessageBoxIcon::Warning)
                .buttons(vec!["はい(&Y)".to_string(), "いいえ(&N)".to_string()])
                .on_button(move |button, window, cx| {
                    let (sources, dest) = (sources.clone(), dest.clone());
                    let _ = weak.update(cx, |this, cx| {
                        this.dialog = Dialog::None;
                        if button == 0 {
                            this.perform_transfer(sources, dest, mode, window, cx);
                        } else {
                            cx.notify();
                        }
                    });
                })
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

impl Explorer {
    /// Translucent icon + name following the pointer during a drag,
    /// with a + badge when Ctrl makes it a copy.
    fn drag_ghost(&self) -> Option<gpui_98::kit::AnyElement> {
        let drag = self.drag.as_ref().filter(|d| d.active)?;
        let entry = self.entries.get(drag.index)?;
        Some(
            div()
                .absolute()
                .left(px(drag.pos.0 + 14.0))
                .top(px(drag.pos.1 + 10.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .opacity(0.65)
                .child(gpui_98::icon(entry.icon(), 16.0, self.scheme, false))
                .child(Label::new(entry.name.clone(), self.scheme))
                .when(drag.copy, |d| {
                    d.child(
                        div()
                            .w(px(11.0))
                            .h(px(11.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(self.scheme.highlight)
                            .text_color(self.scheme.highlight_text)
                            .child("+"),
                    )
                })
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
        .child(gpui_98::icon(IconKind::Explorer, 16.0, scheme, false))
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
        let has_real_selection = self.selected_real().is_some();
        let in_folder = self.current_dir().is_some();
        let can_paste = self.can_paste(cx);
        let drag_active = self.drag.as_ref().is_some_and(|d| d.active);
        // When a dialog closes or a rename ends, the focused
        // element unmounts and keyboard focus would be lost;
        // return it to the file list so F2/Delete/Ctrl+C keep
        // working without a click.
        let modal = !matches!(self.dialog, Dialog::None) || self.renaming.is_some();
        if self.was_modal && !modal {
            self.list_focus.focus(window, cx);
        }
        self.was_modal = modal;

        // One Esc cancels the topmost thing: dialog, then rename,
        // then drag -- even while the rename input has focus (IME
        // composition still wins its Esc, per esc_intercept).
        {
            let esc_id: gpui_98::kit::ElementId = "explorer-esc".into();
            let esc = gpui_98::common::esc_intercept(&esc_id, window, cx);
            let weak_esc = weak.clone();
            let mut data = esc.borrow_mut();
            data.active =
                !matches!(self.dialog, Dialog::None) || self.renaming.is_some() || drag_active;
            data.inputs = vec![self.rename_input.clone()];
            data.focus = None;
            data.on_escape = Some(Rc::new(move |_, cx| {
                let _ = weak_esc.update(cx, |this, cx| {
                    if !matches!(this.dialog, Dialog::None) {
                        this.dialog = Dialog::None;
                        cx.notify();
                    } else if this.renaming.is_some() {
                        this.cancel_rename(cx);
                    } else if this.drag.take().is_some() {
                        cx.notify();
                    }
                });
            }));
        }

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
                    MenuItem::new("new-folder", "新しいフォルダ(&N)").disabled(!in_folder),
                    MenuItem::separator(),
                    MenuItem::new("shortcut", "ショートカットの作成(&S)").disabled(true),
                    MenuItem::new("delete", "削除(&D)").disabled(!has_real_selection),
                    MenuItem::new("rename", "名前の変更(&M)").disabled(!has_real_selection),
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
                    MenuItem::new("cut", "切り取り(&T)").disabled(!has_real_selection),
                    MenuItem::new("copy", "コピー(&C)").disabled(!has_real_selection),
                    MenuItem::new("paste", "貼り付け(&P)").disabled(!can_paste),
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

        let cut_paths: Vec<PathBuf> = match &self.clipboard {
            Some(clip) if clip.mode == ClipMode::Move => clip.paths.clone(),
            _ => Vec::new(),
        };
        let drop_list_index = self.drag.as_ref().filter(|d| d.active).and_then(|d| {
            let index = d.target_list?;
            let entry = self.entries.get(index)?;
            (index != d.index
                && entry.is_dir
                && entry.target.is_none()
                && !entry.path.as_os_str().is_empty())
            .then_some(index)
        });
        let drop_tree_path = self.drag.as_ref().filter(|d| d.active).and_then(|d| {
            let path = d.target_tree.clone()?;
            (path.len() > 1
                && matches!(
                    self.tree_root.location_at(&path[1..]),
                    Some(Location::Folder(_))
                ))
            .then_some(path)
        });
        let items: Vec<ListViewItem> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut item = ListViewItem::new(e.name.clone())
                    .icon(e.icon())
                    .column(if e.is_dir {
                        String::new()
                    } else {
                        format_size(e.size)
                    })
                    .column(e.kind_label())
                    .column(format_time(e.modified))
                    .dimmed(cut_paths.contains(&e.path))
                    .drop_target(drop_list_index == Some(i));
                if self.renaming == Some(i) {
                    item = item.edit_input(self.rename_input.clone());
                }
                item
            })
            .collect();

        let tree_nodes = vec![self.tree_root.to_tree_node(&[0], drop_tree_path.as_deref())];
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
        let weak_drag_start = weak.clone();
        let weak_list_hover = weak.clone();
        let weak_tree_hover = weak.clone();
        let weak_root_move = weak.clone();
        let weak_root_up = weak.clone();

        let list_view = ContextMenu::new("ctx", scheme)
            .items(vec![
                MenuItem::new("open", "開く(&O)").disabled(!has_selection),
                MenuItem::separator(),
                MenuItem::new("cut", "切り取り(&T)").disabled(!has_real_selection),
                MenuItem::new("copy", "コピー(&C)").disabled(!has_real_selection),
                MenuItem::new("paste", "貼り付け(&P)").disabled(!can_paste),
                MenuItem::separator(),
                MenuItem::new("rename", "名前の変更(&M)").disabled(!has_real_selection),
                MenuItem::new("delete", "削除(&D)").disabled(!has_real_selection),
                MenuItem::separator(),
                MenuItem::new("new-folder", "新しいフォルダ(&N)").disabled(!in_folder),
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
                    "cut" => this.copy_selected(ClipMode::Move, cx),
                    "copy" => this.copy_selected(ClipMode::Copy, cx),
                    "paste" => this.paste(window, cx),
                    "rename" => {
                        if let Some(i) = this.selected {
                            this.begin_rename(i, window, cx);
                        }
                    }
                    "delete" => this.request_delete(cx),
                    "new-folder" => this.new_folder(window, cx),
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
                    .focus_handle(self.list_focus.clone())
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
                    .drag_active(drag_active)
                    .on_drag_start(move |i, position, modifiers, _, cx| {
                        let _ = weak_drag_start.update(cx, |this, cx| {
                            let real = this.entries.get(i).is_some_and(|e| {
                                e.target.is_none() && !e.path.as_os_str().is_empty()
                            }) && matches!(this.location, Location::Folder(_));
                            if real
                                && this.renaming.is_none()
                                && matches!(this.dialog, Dialog::None)
                            {
                                let pos = (f32::from(position.x), f32::from(position.y));
                                this.drag = Some(DragState {
                                    index: i,
                                    start: pos,
                                    pos,
                                    active: false,
                                    copy: modifiers.control,
                                    target_list: None,
                                    target_tree: None,
                                });
                                cx.notify();
                            }
                        });
                    })
                    .on_drop_hover(move |index, position, modifiers, _, cx| {
                        let _ = weak_list_hover.update(cx, |this, cx| {
                            if let Some(drag) = &mut this.drag {
                                drag.pos = (f32::from(position.x), f32::from(position.y));
                                drag.copy = modifiers.control;
                                drag.target_list = index;
                                drag.target_tree = None;
                                cx.notify();
                            }
                        });
                    })
                    .on_select(move |i, window, cx| {
                        let _ = weak_list.update(cx, |this, cx| {
                            // Clicking another item commits a rename
                            // in progress, like Explorer.
                            if this.renaming.is_some_and(|r| r != i) {
                                this.commit_rename(window, cx);
                            }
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
                                                .child(gpui_98::glyph::caption_glyph(
                                                    gpui_98::CaptionGlyph::Close,
                                                    scheme,
                                                )),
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
                                        .drag_active(drag_active)
                                        .on_drop_hover(move |path, position, modifiers, _, cx| {
                                            let _ = weak_tree_hover.update(cx, |this, cx| {
                                                if let Some(drag) = &mut this.drag {
                                                    drag.pos = (
                                                        f32::from(position.x),
                                                        f32::from(position.y),
                                                    );
                                                    drag.copy = modifiers.control;
                                                    drag.target_tree = path;
                                                    drag.target_list = None;
                                                    cx.notify();
                                                }
                                            });
                                        })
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
                                    "new-folder" => this.new_folder(window, cx),
                                    "delete" => this.request_delete(cx),
                                    "rename" => {
                                        if let Some(i) = this.selected {
                                            this.begin_rename(i, window, cx);
                                        }
                                    }
                                    "cut" => this.copy_selected(ClipMode::Move, cx),
                                    "copy" => this.copy_selected(ClipMode::Copy, cx),
                                    "paste" => this.paste(window, cx),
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
                                            body: "フォルダをダブルクリックで開きます。\nアドレスバーにパスを入力して Enter でも移動できます。\n\nCtrl+C/X/V: コピー/切り取り/貼り付け\nF2: 名前の変更、Delete: ごみ箱へ移動\nドラッグ: 移動 (Ctrl でコピー、Esc で取消)"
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
                                !has_real_selection,
                                |this, _, cx| this.copy_selected(ClipMode::Move, cx),
                            ))
                            .child(self.tool_button(
                                &weak,
                                "tb-copy",
                                "コピー",
                                IconKind::Copy,
                                48.0,
                                !has_real_selection,
                                |this, _, cx| this.copy_selected(ClipMode::Copy, cx),
                            ))
                            .child(self.tool_button(
                                &weak,
                                "tb-paste",
                                "貼り付け",
                                IconKind::Paste,
                                56.0,
                                !can_paste,
                                |this, window, cx| this.paste(window, cx),
                            ))
                            .child(ToolSeparator::new(scheme))
                            .child(self.tool_button(
                                &weak,
                                "tb-undo",
                                "元に戻す",
                                IconKind::Undo,
                                64.0,
                                true,
                                |_, _, _| {},
                            ))
                            .child(ToolSeparator::new(scheme))
                            .child(self.tool_button(
                                &weak,
                                "tb-delete",
                                "削除",
                                IconKind::Delete,
                                48.0,
                                !has_real_selection,
                                |this, _, cx| this.request_delete(cx),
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
                        let key = ks.key.clone();
                        let (ctrl, alt) = (ks.modifiers.control, ks.modifiers.alt);
                        let handled = weak_keys
                            .update(cx, |this, cx| {
                                // A dialog is up: Enter confirms it,
                                // Esc (intercept) cancels; other keys
                                // must not reach file operations.
                                if !matches!(this.dialog, Dialog::None) {
                                    if key == "enter" {
                                        match std::mem::replace(
                                            &mut this.dialog,
                                            Dialog::None,
                                        ) {
                                            Dialog::ConfirmDelete(entry) => {
                                                this.perform_delete(entry, window, cx)
                                            }
                                            Dialog::ConfirmOverwrite {
                                                sources,
                                                dest,
                                                mode,
                                                ..
                                            } => this.perform_transfer(
                                                sources, dest, mode, window, cx,
                                            ),
                                            _ => cx.notify(),
                                        }
                                        return true;
                                    }
                                    return false;
                                }
                                // The rename editor owns its keys.
                                if this.renaming.is_some() {
                                    return false;
                                }
                                match (key.as_str(), ctrl, alt) {
                                    ("c", true, _) => {
                                        this.copy_selected(ClipMode::Copy, cx)
                                    }
                                    ("x", true, _) => {
                                        this.copy_selected(ClipMode::Move, cx)
                                    }
                                    ("v", true, _) => this.paste(window, cx),
                                    ("a", true, _) => {
                                        this.selected =
                                            (!this.entries.is_empty()).then_some(0);
                                        cx.notify();
                                    }
                                    ("f2", false, false) => {
                                        if let Some(i) = this.selected {
                                            this.begin_rename(i, window, cx);
                                        }
                                    }
                                    ("delete", false, false) => this.request_delete(cx),
                                    ("escape", false, false) => {
                                        if this.drag.take().is_some() {
                                            cx.notify();
                                        } else if matches!(
                                            &this.clipboard,
                                            Some(clip) if clip.mode == ClipMode::Move
                                        ) {
                                            this.clipboard = None;
                                            cx.notify();
                                        } else {
                                            return false;
                                        }
                                    }
                                    ("f5", false, false) => this.refresh(window, cx),
                                    ("backspace", false, false) => {
                                        this.go_back_steps(1, window, cx)
                                    }
                                    ("left", _, true) => this.go_back_steps(1, window, cx),
                                    _ => return false,
                                }
                                true
                            })
                            .unwrap_or(false);
                        if handled {
                            cx.stop_propagation();
                        }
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
            .on_mouse_move(move |event, _, cx| {
                let _ = weak_root_move.update(cx, |this, cx| {
                    if let Some(drag) = &mut this.drag {
                        drag.pos = (f32::from(event.position.x), f32::from(event.position.y));
                        drag.copy = event.modifiers.control;
                        if !drag.active {
                            let dx = drag.pos.0 - drag.start.0;
                            let dy = drag.pos.1 - drag.start.1;
                            if dx * dx + dy * dy > 16.0 {
                                drag.active = true;
                            }
                        } else {
                            // Over neither list nor tree item (those
                            // report through on_drop_hover and stop
                            // propagation): no drop target here.
                            drag.target_list = None;
                            drag.target_tree = None;
                        }
                        if drag.active {
                            cx.notify();
                        }
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                let _ = weak_root_up.update(cx, |this, cx| {
                    if this.drag.is_some() {
                        this.finish_drag(window, cx);
                    }
                });
            })
            .child(root)
            .children(self.drag_ghost())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gpui98-explorer-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unique_names_follow_win98() {
        let dir = temp_dir("names");
        assert_eq!(unique_copy_name(&dir, "a.txt"), "コピー ～ a.txt");
        std::fs::write(dir.join("コピー ～ a.txt"), b"x").unwrap();
        assert_eq!(unique_copy_name(&dir, "a.txt"), "コピー (2) ～ a.txt");
        assert_eq!(unique_new_folder_name(&dir), "新しいフォルダ");
        std::fs::create_dir(dir.join("新しいフォルダ")).unwrap();
        assert_eq!(unique_new_folder_name(&dir), "新しいフォルダ (2)");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn validate_name_rejects_separators() {
        assert!(validate_name("  report.txt ").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("a\\b").is_err());
        assert!(validate_name("a:b").is_err());
    }

    #[test]
    fn copy_and_move_recursive() {
        let dir = temp_dir("copy");
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("sub/file.txt"), b"hello").unwrap();
        let dst = dir.join("dst");
        copy_recursive(&src, &dst).unwrap();
        assert_eq!(std::fs::read(dst.join("sub/file.txt")).unwrap(), b"hello");
        // Merge into an existing folder, replacing files.
        std::fs::write(src.join("sub/file.txt"), b"world").unwrap();
        copy_recursive(&src, &dst).unwrap();
        assert_eq!(std::fs::read(dst.join("sub/file.txt")).unwrap(), b"world");
        let moved = dir.join("moved");
        move_path(&dst, &moved).unwrap();
        assert!(!dst.exists());
        assert!(moved.join("sub/file.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn trash_into_writes_info_and_moves() {
        let dir = temp_dir("trash");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, b"bye").unwrap();
        let trash = dir.join("Trash");
        trash_into(&trash, &victim).unwrap();
        assert!(!victim.exists());
        assert!(trash.join("files/victim.txt").exists());
        let info = std::fs::read_to_string(trash.join("info/victim.txt.trashinfo")).unwrap();
        assert!(info.contains("Path="));
        assert!(info.contains("DeletionDate="));
        // A second file with the same name gets a free slot.
        std::fs::write(&victim, b"bye2").unwrap();
        trash_into(&trash, &victim).unwrap();
        assert!(trash.join("files/victim.txt (2)").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
