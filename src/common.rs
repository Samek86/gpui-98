//! Shared building blocks for control modules.

use std::rc::Rc;

use gpui_kit::{App, ElementId, Entity, FocusHandle, Styled, Window, div, px, relative};

use crate::metrics;
use crate::theme::{FONT_FAMILY, Scheme};

pub type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;
pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type StringHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type ChangeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

pub fn base_font(scheme: Scheme) -> gpui_kit::Div {
    div()
        .font_family(FONT_FAMILY)
        .text_size(px(metrics::FONT_SIZE))
        .line_height(relative(1.0))
        .text_color(scheme.control_text)
}

pub fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

pub fn keyed<T: 'static>(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
    init: impl FnOnce(&mut Window, &mut gpui_kit::Context<T>) -> T,
) -> Entity<T> {
    window.use_keyed_state((id.clone(), key), cx, init)
}

/// Visible window `[start, end)` of `count` rows of `row_h` in a viewport
/// of `viewport_h`, keeping `focus` visible. Returns start row.
pub fn scroll_start(count: usize, row_h: f32, viewport_h: f32, focus: usize) -> usize {
    if count == 0 || row_h <= 0.0 {
        return 0;
    }
    let visible = ((viewport_h / row_h).floor() as usize).max(1);
    if count <= visible {
        return 0;
    }
    focus.saturating_sub(visible / 2).min(count - visible)
}
