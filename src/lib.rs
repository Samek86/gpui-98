//! gpui-98: a Windows 98 UI kit for GPUI.
//!
//! 「あの頃のウィンドウを、そのまま Rust で。」
//!
//! Classic controls with pixel bevels, Win32 system-color schemes, and
//! access-key labels, built on GPUI Kit's unstyled `gpui-base` primitives.
//! The styled `gpui-component` layer is not used: this crate owns the
//! whole presentation, so no rounded corners, hover glows, or shadows
//! leak in from a modern design system.
//!
//! ```no_run
//! use gpui_98::prelude::*;
//!
//! struct Hello;
//! impl Render for Hello {
//!     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let scheme = Scheme::CLASSIC;
//!         ClassicWindow::new("メモ帳", scheme)
//!             .child(Button::new("ok", "&OK", scheme).default(true))
//!     }
//! }
//!
//! fn main() {
//!     gpui_98::application().run(|cx| {
//!         gpui_98::init(cx);
//!         gpui_98::open_window("メモ帳", cx, |_, cx| cx.new(|_| Hello)).detach();
//!     });
//! }
//! ```

pub mod access_key;
pub mod bevel;
pub mod comctl;
pub mod common;
pub mod controls;
pub mod core_extra;
pub mod dialogs;
pub mod extended;
pub mod glyph;
pub mod icon;
pub mod label;
pub mod menu;
pub mod metrics;
#[cfg(feature = "shell")]
pub mod shell;
pub mod theme;
pub mod window_frame;

/// The underlying GPUI Kit facade, re-exported so applications need only
/// this crate as a dependency.
pub use gpui_kit as kit;
pub use gpui_kit::base;

pub use bevel::{BevelStyle, bevel_overlay, focus_rect_overlay};
pub use comctl::{
    Animation, ComboBoxEx, DateTimePicker, HeaderControl, HotKey, IPAddress, ListView,
    ListViewItem, ListViewMode, MonthCal, Pager, Rebar, RebarBand, TrackBar, TreeNode, TreeView,
    UpDown,
};
pub use controls::{
    Button, CheckBox, CheckState, ComboBox, GroupBox, ListBox, ProgressBar, RadioButton, ScrollBar,
    StatusBar, TabControl, TextBox, ToolBar, ToolButton, ToolSeparator, ToolTextLayout,
};
pub use core_extra::{EditableComboBox, ToolTip};
pub use dialogs::{
    AboutDialog, ColorDialog, DialogFrame, FileDialog, FileDialogMode, FindOptions,
    FindReplaceDialog, FolderBrowserDialog, FolderNode, FontChoice, FontDialog, InputBox,
    PageSetupChoice, PageSetupDialog, PrintChoice, PrintDialog,
};
#[cfg(feature = "colorpicker")]
pub use extended::ColorPicker;
#[cfg(feature = "datagrid")]
pub use extended::DataGrid;
pub use extended::{
    AutoCompleteBox, Carousel, DropDownButton, Expander, GridSplitter, PropertyGrid, Shape,
    ShapeKind, SplitButton, SplitView, Timer, ToggleButton, ToggleSwitch,
};
#[cfg(feature = "dock")]
pub use extended::{DockPane, DockPanel};
pub use glyph::CaptionGlyph;
pub use icon::{IconKind, PictureBox, icon};
pub use label::Label;
pub use menu::{ContextMenu, Menu, MenuBar, MenuItem, MenuPopup};
pub use metrics::UiScale;
#[cfg(feature = "shell")]
pub use shell::{
    Desktop, DesktopIcon, MdiChild, MdiClient, PositionHandler, StartMenu, StartMenuItem, TaskItem,
    Taskbar, Tray,
};
pub use theme::{Rgb, Scheme};
pub use window_frame::ClassicWindow;

pub mod prelude {
    pub use crate::comctl::*;
    pub use crate::controls::*;
    pub use crate::core_extra::{EditableComboBox, ToolTip};
    pub use crate::dialogs::*;
    pub use crate::extended::*;
    pub use crate::icon::{IconKind, PictureBox, icon};
    pub use crate::menu::{ContextMenu, Menu, MenuBar, MenuItem, MenuPopup};
    #[cfg(feature = "shell")]
    pub use crate::shell::*;
    pub use crate::window_frame::ClassicWindow;
    pub use crate::{BevelStyle, Label, Rgb, Scheme, UiScale};
    pub use gpui_kit::AppContext as _;
    pub use gpui_kit::{
        App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
        div, px,
    };
}

/// Create the GPUI application (platform chosen by gpui-kit).
pub fn application() -> gpui_kit::Application {
    gpui_kit::application()
}

/// Initialize gpui-base infrastructure and classic text rendering.
///
/// The default is grayscale antialiasing over the classic font stack
/// (Tahoma, then MS UI Gothic / Gulim; see `docs/font.md`): similar
/// glyphs, smooth edges, no subpixel color fringe. The 1-bit aliased
/// bitmap texture is available as an explicit opt-in through
/// `init_aliased` with the `aliased-text` feature.
pub fn init(cx: &mut gpui_kit::App) {
    gpui_kit::base::init(cx);
    cx.set_text_rendering_mode(gpui_kit::TextRenderingMode::Grayscale);
}

/// Initialize like [`init`], but render text aliased: 1-bit glyph
/// masks on integer origins, the Windows 98 bitmap-font texture,
/// including text typed into inputs.
///
/// Requires the `aliased-text` feature and the gpui patch it depends
/// on (see `docs/font.md`). Opt-in only: at 11px the thresholded
/// outlines read as broken-up, so this is not the default.
#[cfg(feature = "aliased-text")]
pub fn init_aliased(cx: &mut gpui_kit::App) {
    gpui_kit::base::init(cx);
    cx.set_text_rendering_mode(gpui_kit::TextRenderingMode::Aliased);
}

/// Open a window with client-side classic chrome: no native title bar,
/// square corners where the platform allows it.
pub fn open_window<V: gpui_kit::Render>(
    title: &str,
    cx: &mut gpui_kit::App,
    build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::Entity<V> + 'static,
) -> gpui_kit::Task<gpui_kit::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<V>)>> {
    let options = gpui_kit::WindowOptions {
        titlebar: Some(gpui_kit::TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_decorations: Some(gpui_kit::WindowDecorations::Client),
        app_owns_titlebar_drag: true,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, build)
}
