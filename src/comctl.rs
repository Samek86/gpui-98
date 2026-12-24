//! Common controls (comctl32): TreeView, ListView, Header, TrackBar,
//! UpDown, Rebar, HotKey, Animation, DateTimePicker, MonthCal,
//! IPAddress, Pager and ComboBoxEx.
//!
//! All are `RenderOnce` builders like [`crate::controls`]: selection /
//! value state is owned by the application (controlled components),
//! while expansion, scroll offsets, open popups and in-progress edits
//! live in keyed element state. Tree/List virtualize: only the rows
//! inside the viewport are turned into elements, so hundreds of items
//! stay cheap.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Popup;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, Bounds, ElementId, Entity, FocusHandle, IntoElement,
    Modifiers, MouseButton, ParentElement, Pixels, Point, RenderOnce, ScrollDelta, Styled, Task,
    Window, canvas, div, fill, point, px, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay, focus_rect_overlay};
use crate::common::{base_font, drag_overlay, focus_handle, keyed, scroll_start};
use crate::controls::{ScrollBar, Triangle};
use crate::icon::{IconKind, icon};
use crate::label::Label;
use crate::metrics;
use crate::theme::{Rgb, Scheme};

pub type TreeSelectHandler = Rc<dyn Fn(Vec<usize>, &mut Window, &mut App)>;
/// Drag source: (item index, pointer position, modifiers) on a plain
/// left press on a ListView item. The application decides the drag
/// threshold and owns the ghost; see `on_drop_hover` for targets.
pub type ItemDragHandler = Rc<dyn Fn(usize, Point<Pixels>, Modifiers, &mut Window, &mut App)>;
/// Drop target tracking while `drag_active`: the item under the
/// pointer (`None` over empty space / headers), with the pointer
/// position and modifiers so the application can move its drag
/// ghost and switch move/copy on Ctrl.
pub type ItemDropHoverHandler =
    Rc<dyn Fn(Option<usize>, Point<Pixels>, Modifiers, &mut Window, &mut App)>;
/// TreeView counterpart of [`ItemDropHoverHandler`]: node path under
/// the pointer, or `None` over empty space.
pub type TreeDropHoverHandler =
    Rc<dyn Fn(Option<Vec<usize>>, Point<Pixels>, Modifiers, &mut Window, &mut App)>;
/// (path, now_expanded) — fired after every expand/collapse so the
/// application can lazy-load children on first expansion.
pub type TreeExpandHandler = Rc<dyn Fn(Vec<usize>, bool, &mut Window, &mut App)>;
pub type DateHandler = Rc<dyn Fn((i32, u32, u32), &mut Window, &mut App)>;
type StringHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type IntHandler = Rc<dyn Fn(i64, &mut Window, &mut App)>;
pub type IpHandler = Rc<dyn Fn([u8; 4], &mut Window, &mut App)>;

// ------------------------------------------------------------- state glue

/// Keyed state shared with event handlers as `Rc<RefCell<T>>` (the same
/// pattern MenuBar uses for its data): render may reconcile the state
/// with incoming props, handlers mutate it and call [`notify`].
fn shared<T: Default + 'static>(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<Rc<RefCell<T>>>, Rc<RefCell<T>>) {
    let entity = keyed(id, key, window, cx, |_, _| {
        Rc::new(RefCell::new(T::default()))
    });
    let state = entity.read(cx).clone();
    (entity, state)
}

fn notify<T: 'static>(entity: &Entity<Rc<RefCell<T>>>, cx: &mut App) {
    entity.update(cx, |_, cx| cx.notify());
}

/// Rows to scroll for a wheel event; positive = towards the end.
fn wheel_rows(delta: ScrollDelta, row_h: f32) -> isize {
    let y = match delta {
        ScrollDelta::Lines(p) => p.y,
        ScrollDelta::Pixels(p) => f32::from(p.y) / row_h.max(1.0),
    };
    if y == 0.0 {
        0
    } else {
        // Wheel down reports negative y; one notch is at least a row.
        let rows = (-y).round() as isize;
        if rows == 0 {
            if y < 0.0 { 1 } else { -1 }
        } else {
            rows
        }
    }
}

/// Data labels are literal text: escape `&` so Label does not treat it
/// as an access-key marker.
fn literal(text: &str) -> String {
    text.replace('&', "&&")
}

fn data_label(text: &str, scheme: Scheme, color: Rgb, disabled: bool) -> Label {
    Label::new(literal(text), scheme)
        .color(color)
        .disabled(disabled)
}

/// Pixel triangle in an arbitrary color (headers / calendar need
/// white, disabled needs gray). Delegates to the shared triangle so
/// the snap-to-integer and filled left/right shapes apply everywhere.
fn tri(kind: Triangle, color: Rgb) -> AnyElement {
    crate::controls::triangle_colored(kind, color)
}

/// Small AltRaised arrow button face (spin / pager / dropdown buttons).
/// Caller adds handlers on the returned stateful div.
fn arrow_face(
    id: ElementId,
    scheme: Scheme,
    kind: Triangle,
    pressed: bool,
    disabled: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let off = if pressed && !disabled {
        metrics::PRESSED_OFFSET
    } else {
        0.0
    };
    div()
        .id(id)
        .relative()
        .overflow_hidden()
        .bg(scheme.control)
        .child(
            div()
                .absolute()
                .top(px(off))
                .left(px(off))
                .size_full()
                .when(disabled, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(1.0))
                            .left(px(1.0))
                            .size_full()
                            .child(tri(kind, scheme.control_light_light)),
                    )
                })
                .child(tri(
                    kind,
                    if disabled {
                        scheme.gray_text
                    } else {
                        scheme.control_text
                    },
                )),
        )
        .child(bevel_overlay(
            if pressed && !disabled {
                BevelStyle::AltPressed
            } else {
                BevelStyle::AltRaised
            },
            scheme,
        ))
}

/// Selection background: navy when focused, face gray when not
/// (TVS/LVS_SHOWSELALWAYS off, the Win98 default).
fn selection_bg(scheme: Scheme, focused: bool) -> Rgb {
    if focused {
        scheme.highlight
    } else {
        scheme.control
    }
}

fn selection_text(scheme: Scheme, focused: bool) -> Rgb {
    if focused {
        scheme.highlight_text
    } else {
        scheme.control_text
    }
}

// ------------------------------------------------------------ date math
// Proleptic Gregorian calendar, Howard Hinnant's civil algorithms.

pub(crate) fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub(crate) fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Days since 1970-01-01.
pub(crate) fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y } as i32, m, d)
}

/// 0 = Sunday .. 6 = Saturday. 1970-01-01 was a Thursday.
pub(crate) fn weekday(y: i32, m: u32, d: u32) -> u32 {
    (days_from_civil(y, m, d) + 4).rem_euclid(7) as u32
}

pub(crate) fn add_days(date: (i32, u32, u32), delta: i64) -> (i32, u32, u32) {
    civil_from_days(days_from_civil(date.0, date.1, date.2) + delta)
}

pub(crate) fn add_months(date: (i32, u32, u32), delta: i32) -> (i32, u32, u32) {
    let total = date.0 * 12 + (date.1 as i32 - 1) + delta;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let day = date.2.min(days_in_month(year, month));
    (year, month, day)
}

fn clamp_date(date: (i32, u32, u32)) -> (i32, u32, u32) {
    let month = date.1.clamp(1, 12);
    let day = date.2.clamp(1, days_in_month(date.0, month));
    (date.0, month, day)
}

/// Today in UTC (no timezone database in the kit; see report).
fn today_utc() -> (i32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(secs.div_euclid(86_400))
}

fn format_date(date: (i32, u32, u32)) -> String {
    format!("{:04}/{:02}/{:02}", date.0, date.1, date.2)
}

// ---------------------------------------------------------------- TreeView

#[derive(Clone, Debug)]
pub struct TreeNode {
    pub label: String,
    pub icon: Option<IconKind>,
    pub children: Vec<TreeNode>,
    /// Highlighted as the current drag-and-drop target (navy label,
    /// like the selection, even when not selected).
    pub drop_target: bool,
}

impl TreeNode {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            children: Vec::new(),
            drop_target: false,
        }
    }
    pub fn child(mut self, node: TreeNode) -> Self {
        self.children.push(node);
        self
    }
    pub fn icon(mut self, kind: IconKind) -> Self {
        self.icon = Some(kind);
        self
    }
    pub fn drop_target(mut self, drop_target: bool) -> Self {
        self.drop_target = drop_target;
        self
    }
}

#[derive(Default)]
struct TreeState {
    expanded: HashSet<Vec<usize>>,
    initialized: bool,
    scroll: usize,
    last_selected: Option<Vec<usize>>,
    scrolled_to_selection: bool,
    /// Horizontal scroll offset in px + measured viewport width.
    hscroll: f32,
    width: f32,
}

struct FlatRow {
    path: Vec<usize>,
    label: String,
    icon: Option<IconKind>,
    drop_target: bool,
    has_children: bool,
    expanded: bool,
    /// Per level (root..=own): is this the last sibling at that level?
    last_chain: Vec<bool>,
    first_chain: Vec<bool>,
}

fn flatten_tree(
    nodes: &[TreeNode],
    expanded: &HashSet<Vec<usize>>,
    prefix: &mut Vec<usize>,
    last_chain: &mut Vec<bool>,
    first_chain: &mut Vec<bool>,
    out: &mut Vec<FlatRow>,
) {
    let count = nodes.len();
    for (i, node) in nodes.iter().enumerate() {
        prefix.push(i);
        last_chain.push(i + 1 == count);
        first_chain.push(i == 0);
        let is_expanded = expanded.contains(prefix);
        out.push(FlatRow {
            path: prefix.clone(),
            label: node.label.clone(),
            icon: node.icon,
            drop_target: node.drop_target,
            has_children: !node.children.is_empty(),
            expanded: is_expanded,
            last_chain: last_chain.clone(),
            first_chain: first_chain.clone(),
        });
        if is_expanded {
            flatten_tree(
                &node.children,
                expanded,
                prefix,
                last_chain,
                first_chain,
                out,
            );
        }
        prefix.pop();
        last_chain.pop();
        first_chain.pop();
    }
}

/// Dotted connector lines for one 19x17 indent segment. The vertical
/// runs through x=7 (center of the 9px +/- box at x=3..12), the
/// horizontal stub at y=8 reaches from the vertical to the icon.
fn tree_lines(scheme: Scheme, v_top: bool, v_bottom: bool, horizontal: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            let color = scheme.control_dark;
            let mut dot = |x: f32, y: f32| {
                window.paint_quad(fill(
                    Bounds::new(point(ox + px(x), oy + px(y)), size(px(1.0), px(1.0))),
                    color,
                ));
            };
            if v_top {
                let mut y = 0.0;
                while y <= 7.0 {
                    dot(7.0, y);
                    y += 2.0;
                }
            }
            if v_bottom {
                let mut y = 9.0;
                while y <= 16.0 {
                    dot(7.0, y);
                    y += 2.0;
                }
            }
            if horizontal {
                // Intersection dot: without it the corner where the
                // stub meets the vertical was empty for leaf rows.
                dot(7.0, 8.0);
                let mut x = 9.0;
                while x <= 17.0 {
                    dot(x, 8.0);
                    x += 2.0;
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The 9x9 +/- box: white face, gray 1px border, black glyph.
fn tree_box(scheme: Scheme, expanded: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            let mut quad = |x: f32, y: f32, w: f32, h: f32, color: Rgb| {
                window.paint_quad(fill(
                    Bounds::new(point(ox + px(x), oy + px(y)), size(px(w), px(h))),
                    color,
                ));
            };
            quad(0.0, 0.0, 9.0, 9.0, scheme.window);
            let border = scheme.control_dark;
            quad(0.0, 0.0, 9.0, 1.0, border);
            quad(0.0, 8.0, 9.0, 1.0, border);
            quad(0.0, 0.0, 1.0, 9.0, border);
            quad(8.0, 0.0, 1.0, 9.0, border);
            // Minus bar; plus adds the vertical bar.
            quad(2.0, 4.0, 5.0, 1.0, scheme.control_text);
            if !expanded {
                quad(4.0, 2.0, 1.0, 5.0, scheme.control_text);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[derive(IntoElement)]
pub struct TreeView {
    id: ElementId,
    scheme: Scheme,
    nodes: Vec<TreeNode>,
    selected: Option<Vec<usize>>,
    height: f32,
    disabled: bool,
    show_selection_always: bool,
    always_scrollbars: bool,
    root_box: bool,
    drag_active: bool,
    on_select: Option<TreeSelectHandler>,
    on_expand: Option<TreeExpandHandler>,
    on_drop_hover: Option<TreeDropHoverHandler>,
}

impl TreeView {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            nodes: Vec::new(),
            selected: None,
            height: 160.0,
            disabled: false,
            show_selection_always: false,
            always_scrollbars: false,
            root_box: true,
            drag_active: false,
            on_select: None,
            on_expand: None,
            on_drop_hover: None,
        }
    }
    /// TVS_SHOWSELALWAYS: selection stays navy when unfocused
    /// (Explorer's folder tree).
    pub fn show_selection_always(mut self, always: bool) -> Self {
        self.show_selection_always = always;
        self
    }
    /// Both scrollbars always present (Explorer panes), horizontal
    /// scrolling included; inert bars show disabled arrows.
    pub fn always_scrollbars(mut self, always: bool) -> Self {
        self.always_scrollbars = always;
        self
    }
    /// `false`: the root row has no +/- box and no indent segment
    /// (Explorer's デスクトップ root).
    pub fn root_box(mut self, root_box: bool) -> Self {
        self.root_box = root_box;
        self
    }
    pub fn nodes(mut self, nodes: Vec<TreeNode>) -> Self {
        self.nodes = nodes;
        self
    }
    pub fn selected(mut self, selected: Option<Vec<usize>>) -> Self {
        self.selected = selected;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_select(mut self, f: impl Fn(Vec<usize>, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    /// Called after a node expands or collapses (box click,
    /// double-click, or keyboard). Use it to lazy-load children:
    /// give an unloaded node one placeholder child so the + box
    /// shows, then replace it when this fires with `expanded=true`.
    pub fn on_expand(
        mut self,
        f: impl Fn(Vec<usize>, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expand = Some(Rc::new(f));
        self
    }
    /// While true, pointer movement reports the node under the
    /// pointer through `on_drop_hover` (drag-and-drop target
    /// tracking); mark that node with [`TreeNode::drop_target`].
    pub fn drag_active(mut self, drag_active: bool) -> Self {
        self.drag_active = drag_active;
        self
    }
    pub fn on_drop_hover(
        mut self,
        f: impl Fn(Option<Vec<usize>>, Point<Pixels>, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drop_hover = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for TreeView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<TreeState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let selection_shown = focused || self.show_selection_always;
        let root_box = self.root_box;
        let always_scrollbars = self.always_scrollbars;

        // First render: roots expanded, ancestors of the selection open.
        {
            let mut s = state.borrow_mut();
            if !s.initialized {
                s.initialized = true;
                for (i, node) in self.nodes.iter().enumerate() {
                    if !node.children.is_empty() {
                        s.expanded.insert(vec![i]);
                    }
                }
                if let Some(path) = &self.selected {
                    for depth in 1..path.len() {
                        s.expanded.insert(path[..depth].to_vec());
                    }
                }
                s.last_selected = self.selected.clone();
            }
            // A selection set from outside (Explorer navigating)
            // must be visible: expand its ancestors before flattening.
            if s.last_selected != self.selected
                && let Some(path) = &self.selected
            {
                for len in 1..path.len() {
                    s.expanded.insert(path[..len].to_vec());
                }
            }
        }
        let expanded_snapshot = state.borrow().expanded.clone();
        let mut rows: Vec<FlatRow> = Vec::new();
        flatten_tree(
            &self.nodes,
            &expanded_snapshot,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut Vec::new(),
            &mut rows,
        );
        let total = rows.len();
        let hbar_h = if always_scrollbars {
            metrics::SCROLLBAR_SIZE
        } else {
            0.0
        };
        let visible = (((self.height - hbar_h - metrics::LIST_PADDING * 2.0)
            / metrics::TREE_ROW_HEIGHT)
            .floor() as usize)
            .max(1);
        // Estimated content width for the horizontal scrollbar:
        // indent + icon + label (6px ASCII, 11px wide chars).
        let content_w = rows
            .iter()
            .map(|r| {
                let label_w: f32 = r
                    .label
                    .chars()
                    .map(|c| if (c as u32) < 0x1100 { 6.0 } else { 11.0 })
                    .sum();
                (r.path.len() - 1) as f32 * metrics::TREE_INDENT + 24.0 + label_w + 8.0
            })
            .fold(0.0f32, f32::max);
        let (hscroll, viewport_w) = {
            let st = state.borrow();
            (st.hscroll, st.width)
        };
        let max_hscroll = (content_w - viewport_w).max(0.0);
        let hscroll = hscroll.min(max_hscroll);
        let selected_index = self
            .selected
            .as_ref()
            .and_then(|path| rows.iter().position(|r| &r.path == path));
        // Keep a freshly changed selection on screen without fighting
        // wheel scrolling afterwards.
        let scroll = {
            let mut s = state.borrow_mut();
            if !s.scrolled_to_selection {
                // First render with a deep selection (Explorer
                // opening on a nested folder): scroll it into view.
                s.scrolled_to_selection = true;
                if let Some(index) = selected_index
                    && index >= visible
                {
                    s.scroll = index + 1 - visible;
                }
            }
            if s.last_selected != self.selected {
                s.last_selected = self.selected.clone();
                if let Some(index) = selected_index {
                    if index < s.scroll {
                        s.scroll = index;
                    } else if index >= s.scroll + visible {
                        s.scroll = index + 1 - visible;
                    }
                }
            }
            s.scroll = s.scroll.min(total.saturating_sub(visible));
            s.scroll
        };
        let max_scroll = total.saturating_sub(visible);
        let on_select = self.on_select;
        let on_expand = self.on_expand;
        let drag_active = self.drag_active;
        let on_drop_hover = self.on_drop_hover;

        // Keyboard handler works off the flattened snapshot.
        let key_rows: Vec<(Vec<usize>, bool, bool)> = rows
            .iter()
            .map(|r| (r.path.clone(), r.has_children, r.expanded))
            .collect();
        let all_paths: Vec<Vec<usize>> = {
            fn collect(nodes: &[TreeNode], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
                for (i, node) in nodes.iter().enumerate() {
                    prefix.push(i);
                    if !node.children.is_empty() {
                        out.push(prefix.clone());
                        collect(&node.children, prefix, out);
                    }
                    prefix.pop();
                }
            }
            let mut out = Vec::new();
            collect(&self.nodes, &mut Vec::new(), &mut out);
            out
        };
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_select = on_select.clone();
        let key_expand = on_expand.clone();
        let key_selected = self.selected.clone();

        let row_elements: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .skip(scroll)
            .take(visible)
            .map(|(_index, row)| {
                let is_selected = self.selected.as_ref() == Some(&row.path);
                let depth = row.path.len() - 1;
                let mut segments: Vec<AnyElement> = Vec::new();
                for level in 0..=depth {
                    let own = level == depth;
                    let is_root_level = level == 0 && !root_box;
                    let (v_top, v_bottom, horizontal) = if is_root_level {
                        (false, false, false)
                    } else if own {
                        (
                            !row.first_chain[level] || depth > 0,
                            !row.last_chain[level],
                            true,
                        )
                    } else {
                        // Ancestor column: line continues only while
                        // that ancestor has later siblings.
                        (!row.last_chain[level], !row.last_chain[level], false)
                    };
                    let mut segment = div()
                        .relative()
                        .w(px(if is_root_level {
                            3.0
                        } else {
                            metrics::TREE_INDENT
                        }))
                        .h(px(metrics::TREE_ROW_HEIGHT))
                        .flex_none()
                        .child(tree_lines(scheme, v_top, v_bottom, horizontal));
                    if own && row.has_children && !is_root_level {
                        let toggle_state = state.clone();
                        let toggle_entity = entity.clone();
                        let toggle_focus = focus.clone();
                        let toggle_path = row.path.clone();
                        let toggle_expand = on_expand.clone();
                        segment = segment.child(
                            div()
                                .id((
                                    self.id.clone(),
                                    format!(
                                        "box-{}",
                                        row.path
                                            .iter()
                                            .map(|n| n.to_string())
                                            .collect::<Vec<_>>()
                                            .join("-")
                                    ),
                                ))
                                .absolute()
                                .left(px(3.0))
                                .top(px(4.0))
                                .w(px(metrics::TREE_BOX_SIZE))
                                .h(px(metrics::TREE_BOX_SIZE))
                                .when(!disabled, |d| {
                                    d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        toggle_focus.focus(window, cx);
                                        let now_expanded = {
                                            let mut s = toggle_state.borrow_mut();
                                            if s.expanded.remove(&toggle_path) {
                                                false
                                            } else {
                                                s.expanded.insert(toggle_path.clone());
                                                true
                                            }
                                        };
                                        notify(&toggle_entity, cx);
                                        if let Some(f) = &toggle_expand {
                                            f(toggle_path.clone(), now_expanded, window, cx);
                                        }
                                        cx.stop_propagation();
                                    })
                                })
                                .child(tree_box(scheme, row.expanded)),
                        );
                    }
                    segments.push(segment.into_any_element());
                }
                let click_state = state.clone();
                let click_entity = entity.clone();
                let click_focus = focus.clone();
                let click_select = on_select.clone();
                let click_expand = on_expand.clone();
                let click_path = row.path.clone();
                let click_has_children = row.has_children;
                let hover_handler = on_drop_hover.clone();
                let hover_path = row.path.clone();
                let highlighted = (is_selected || row.drop_target) && !disabled;
                let label_color = if highlighted {
                    selection_text(scheme, selection_shown || row.drop_target)
                } else {
                    scheme.window_text
                };
                div()
                    .id((
                        self.id.clone(),
                        format!(
                            "row-{}",
                            row.path
                                .iter()
                                .map(|n| n.to_string())
                                .collect::<Vec<_>>()
                                .join("-")
                        ),
                    ))
                    .h(px(metrics::TREE_ROW_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .when(drag_active && hover_handler.is_some(), |d| {
                        d.on_mouse_move(move |event, window, cx| {
                            if let Some(f) = &hover_handler {
                                f(
                                    Some(hover_path.clone()),
                                    event.position,
                                    event.modifiers,
                                    window,
                                    cx,
                                );
                            }
                            // The root handler reports None; do not
                            // let this same move reach it.
                            cx.stop_propagation();
                        })
                    })
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                            click_focus.focus(window, cx);
                            if event.click_count >= 2 && click_has_children {
                                let now_expanded = {
                                    let mut s = click_state.borrow_mut();
                                    if s.expanded.remove(&click_path) {
                                        false
                                    } else {
                                        s.expanded.insert(click_path.clone());
                                        true
                                    }
                                };
                                notify(&click_entity, cx);
                                if let Some(f) = &click_expand {
                                    f(click_path.clone(), now_expanded, window, cx);
                                }
                            }
                            if let Some(f) = &click_select {
                                f(click_path.clone(), window, cx);
                            }
                        })
                    })
                    .children(segments)
                    .when_some(row.icon, |d, kind| {
                        d.child(
                            div()
                                .w(px(metrics::ICON_SMALL))
                                .h(px(metrics::ICON_SMALL))
                                .flex_none()
                                .mr(px(2.0))
                                .child(icon(kind, metrics::ICON_SMALL, scheme, disabled)),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .px(px(2.0))
                            .h(px(metrics::TREE_ROW_HEIGHT))
                            .flex()
                            .items_center()
                            .when(highlighted, |d| {
                                d.bg(selection_bg(scheme, selection_shown || row.drop_target))
                            })
                            .child(data_label(&row.label, scheme, label_color, disabled))
                            .when(is_selected && focused, |d| {
                                d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                            }),
                    )
                    .into_any_element()
            })
            .collect();

        let wheel_state = state.clone();
        let wheel_entity = entity.clone();
        let scroll_handler_state = state.clone();
        let scroll_handler_entity = entity.clone();
        let hscroll_state = state.clone();
        let hscroll_entity = entity.clone();
        let bounds_state = state.clone();
        let bounds_entity = entity.clone();
        let show_vscroll = max_scroll > 0 || always_scrollbars;
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(self.height))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(drag_active && on_drop_hover.is_some(), |d| {
                let hover = on_drop_hover.clone();
                d.on_mouse_move(move |event, window, cx| {
                    if let Some(f) = &hover {
                        f(None, event.position, event.modifiers, window, cx);
                    }
                })
            })
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_scroll(move |event, _, cx| {
                        let delta = wheel_rows(event.delta, metrics::TREE_ROW_HEIGHT);
                        if delta != 0 {
                            let mut s = wheel_state.borrow_mut();
                            let next =
                                (s.scroll as isize + delta).clamp(0, max_scroll as isize) as usize;
                            if next != s.scroll {
                                s.scroll = next;
                                drop(s);
                                notify(&wheel_entity, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.control
                            || event.keystroke.modifiers.alt
                            || event.keystroke.modifiers.platform
                        {
                            return;
                        }
                        if key_rows.is_empty() {
                            return;
                        }
                        let cur = key_selected
                            .as_ref()
                            .and_then(|p| key_rows.iter().position(|r| &r.0 == p));
                        let key = event.keystroke.key.as_str();
                        let mut select: Option<Vec<usize>> = None;
                        let mut changed = false;
                        let mut expand_events: Vec<(Vec<usize>, bool)> = Vec::new();
                        {
                            let mut s = key_state.borrow_mut();
                            match key {
                                "down" => {
                                    let next = cur.map_or(0, |i| (i + 1).min(key_rows.len() - 1));
                                    select = Some(key_rows[next].0.clone());
                                }
                                "up" => {
                                    let next = cur.map_or(0, |i| i.saturating_sub(1));
                                    select = Some(key_rows[next].0.clone());
                                }
                                "pagedown" => {
                                    let next =
                                        cur.map_or(0, |i| (i + visible).min(key_rows.len() - 1));
                                    select = Some(key_rows[next].0.clone());
                                }
                                "pageup" => {
                                    let next = cur.map_or(0, |i| i.saturating_sub(visible));
                                    select = Some(key_rows[next].0.clone());
                                }
                                "home" => select = Some(key_rows[0].0.clone()),
                                "end" => {
                                    select = Some(key_rows[key_rows.len() - 1].0.clone());
                                }
                                "right" => {
                                    if let Some(i) = cur {
                                        let (path, has_children, expanded) = &key_rows[i];
                                        if *has_children && !*expanded {
                                            s.expanded.insert(path.clone());
                                            changed = true;
                                            expand_events.push((path.clone(), true));
                                        } else if *expanded && i + 1 < key_rows.len() {
                                            select = Some(key_rows[i + 1].0.clone());
                                        }
                                    }
                                }
                                "left" => {
                                    if let Some(i) = cur {
                                        let (path, _, expanded) = &key_rows[i];
                                        if *expanded {
                                            s.expanded.remove(path);
                                            changed = true;
                                            expand_events.push((path.clone(), false));
                                        } else if path.len() > 1 {
                                            select = Some(path[..path.len() - 1].to_vec());
                                        }
                                    }
                                }
                                "enter" | "space" => {
                                    if let Some(i) = cur {
                                        let (path, has_children, _) = &key_rows[i];
                                        if *has_children {
                                            let now = if s.expanded.remove(path) {
                                                false
                                            } else {
                                                s.expanded.insert(path.clone());
                                                true
                                            };
                                            changed = true;
                                            expand_events.push((path.clone(), now));
                                        }
                                    }
                                }
                                "+" => {
                                    if let Some(i) = cur
                                        && key_rows[i].1
                                    {
                                        s.expanded.insert(key_rows[i].0.clone());
                                        changed = true;
                                        expand_events.push((key_rows[i].0.clone(), true));
                                    }
                                }
                                "-" => {
                                    if let Some(i) = cur {
                                        s.expanded.remove(&key_rows[i].0);
                                        changed = true;
                                        expand_events.push((key_rows[i].0.clone(), false));
                                    }
                                }
                                "*" => {
                                    for path in &all_paths {
                                        if s.expanded.insert(path.clone()) {
                                            expand_events.push((path.clone(), true));
                                        }
                                    }
                                    changed = true;
                                }
                                _ => return,
                            }
                            if let Some(path) = &select
                                && let Some(index) = key_rows.iter().position(|r| &r.0 == path)
                            {
                                if index < s.scroll {
                                    s.scroll = index;
                                } else if index >= s.scroll + visible {
                                    s.scroll = index + 1 - visible;
                                }
                            }
                        }
                        if changed {
                            notify(&key_entity, cx);
                        }
                        if let Some(f) = &key_expand {
                            for (path, now) in expand_events {
                                f(path, now, window, cx);
                            }
                        }
                        if let (Some(path), Some(f)) = (select, &key_select) {
                            f(path, window, cx);
                        }
                        cx.stop_propagation();
                    })
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .overflow_hidden()
                            .child(
                                div()
                                    .absolute()
                                    .top(px(metrics::LIST_PADDING))
                                    .left(px(metrics::LIST_PADDING - hscroll))
                                    .w(px(content_w.max(1.0)))
                                    .flex()
                                    .flex_col()
                                    .children(row_elements),
                            )
                            .child(
                                canvas(
                                    move |bounds, _, cx| {
                                        let width = f32::from(bounds.size.width);
                                        let mut s = bounds_state.borrow_mut();
                                        if (s.width - width).abs() > 0.5 {
                                            s.width = width;
                                            drop(s);
                                            notify(&bounds_entity, cx);
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full(),
                            ),
                    )
                    .when(show_vscroll, |d| {
                        d.child(
                            ScrollBar::new((self.id.clone(), "scroll"), scheme)
                                .vertical(true)
                                .disabled(max_scroll == 0)
                                .value(if max_scroll > 0 {
                                    scroll as f32 / max_scroll as f32
                                } else {
                                    0.0
                                })
                                .thumb_fraction(visible as f32 / total.max(1) as f32)
                                .on_change(move |value, _, cx| {
                                    let mut s = scroll_handler_state.borrow_mut();
                                    s.scroll = (value * max_scroll as f32).round() as usize;
                                    drop(s);
                                    notify(&scroll_handler_entity, cx);
                                }),
                        )
                    }),
            )
            .when(always_scrollbars, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .child(
                            div().flex_1().child(
                                ScrollBar::new((self.id.clone(), "hscroll"), scheme)
                                    .vertical(false)
                                    .disabled(max_hscroll <= 0.0)
                                    .value(if max_hscroll > 0.0 {
                                        hscroll / max_hscroll
                                    } else {
                                        0.0
                                    })
                                    .thumb_fraction(if content_w > 0.0 {
                                        (viewport_w / content_w).clamp(0.05, 1.0)
                                    } else {
                                        1.0
                                    })
                                    .on_change(move |value, _, cx| {
                                        let mut s = hscroll_state.borrow_mut();
                                        s.hscroll = value * max_hscroll;
                                        drop(s);
                                        notify(&hscroll_entity, cx);
                                    }),
                            ),
                        )
                        .when(show_vscroll, |d| {
                            d.child(
                                div()
                                    .w(px(metrics::SCROLLBAR_SIZE))
                                    .h(px(metrics::SCROLLBAR_SIZE))
                                    .flex_none()
                                    .bg(scheme.control),
                            )
                        }),
                )
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ----------------------------------------------------------- HeaderControl

#[derive(Default)]
struct HeaderState {
    sort: Option<(usize, bool)>, // (column, ascending)
    pressed: Option<usize>,
}

#[derive(IntoElement)]
pub struct HeaderControl {
    id: ElementId,
    scheme: Scheme,
    columns: Vec<(String, f32)>,
    /// Per-column right alignment (Explorer's サイズ column).
    alignments: Vec<bool>,
    /// Controlled sort indicator; `None` = track clicks internally.
    sort: Option<(usize, bool)>,
    disabled: bool,
    on_sort: Option<crate::common::SelectHandler>,
}

impl HeaderControl {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            columns: Vec::new(),
            alignments: Vec::new(),
            sort: None,
            disabled: false,
            on_sort: None,
        }
    }
    pub fn columns(mut self, columns: Vec<(String, f32)>) -> Self {
        self.columns = columns;
        self
    }
    pub fn alignments(mut self, alignments: Vec<bool>) -> Self {
        self.alignments = alignments;
        self
    }
    /// Show this sort arrow (column, ascending) instead of tracking
    /// header clicks internally.
    pub fn sort(mut self, sort: Option<(usize, bool)>) -> Self {
        self.sort = sort;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_sort(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for HeaderControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<HeaderState>(&self.id, "state", window, cx);
        let (sort, pressed) = {
            let s = state.borrow();
            (self.sort.or(s.sort), s.pressed)
        };
        let alignments = self.alignments.clone();
        let on_sort = self.on_sort;
        base_font(scheme)
            .id(self.id.clone())
            .h(px(metrics::HEADER_HEIGHT))
            .bg(scheme.control)
            .flex()
            .flex_row()
            .overflow_hidden()
            .children(
                self.columns
                    .into_iter()
                    .enumerate()
                    .map(|(i, (title, width))| {
                        let is_pressed = pressed == Some(i) && !disabled;
                        let down_state = state.clone();
                        let down_entity = entity.clone();
                        let up_state = state.clone();
                        let up_entity = entity.clone();
                        let out_state = state.clone();
                        let out_entity = entity.clone();
                        let handler = on_sort.clone();
                        div()
                            .id((self.id.clone(), format!("col-{i}")))
                            .relative()
                            .w(px(width))
                            .h_full()
                            .flex_none()
                            .bg(scheme.control)
                            .flex()
                            .flex_row()
                            .items_center()
                            .overflow_hidden()
                            .when(!disabled, |d| {
                                d.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    down_state.borrow_mut().pressed = Some(i);
                                    notify(&down_entity, cx);
                                })
                                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                                    {
                                        let mut s = up_state.borrow_mut();
                                        if s.pressed == Some(i) {
                                            s.pressed = None;
                                            s.sort = Some(match s.sort {
                                                Some((col, asc)) if col == i => (i, !asc),
                                                _ => (i, true),
                                            });
                                        }
                                    }
                                    notify(&up_entity, cx);
                                    if let Some(f) = &handler {
                                        f(i, window, cx);
                                    }
                                })
                                .on_mouse_up_out(
                                    MouseButton::Left,
                                    move |_, _, cx| {
                                        let mut s = out_state.borrow_mut();
                                        if s.pressed == Some(i) {
                                            s.pressed = None;
                                            drop(s);
                                            notify(&out_entity, cx);
                                        }
                                    },
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .when(alignments.get(i).copied().unwrap_or(false), |d| {
                                        d.justify_end().pr(px(6.0))
                                    })
                                    .when(!alignments.get(i).copied().unwrap_or(false), |d| {
                                        d.pl(px(if is_pressed { 5.0 } else { 4.0 }))
                                    })
                                    .pt(px(if is_pressed { 1.0 } else { 0.0 }))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(data_label(
                                        &title,
                                        scheme,
                                        scheme.control_text,
                                        disabled,
                                    )),
                            )
                            .when(sort.map(|(col, _)| col) == Some(i), |d| {
                                let ascending = sort.map(|(_, asc)| asc).unwrap_or(true);
                                d.child(div().relative().w(px(11.0)).h_full().flex_none().child(
                                    tri(
                                        if ascending {
                                            Triangle::Up
                                        } else {
                                            Triangle::Down
                                        },
                                        if disabled {
                                            scheme.gray_text
                                        } else {
                                            scheme.control_text
                                        },
                                    ),
                                ))
                            })
                            .child(bevel_overlay(
                                if is_pressed {
                                    BevelStyle::AltPressed
                                } else {
                                    BevelStyle::AltRaised
                                },
                                scheme,
                            ))
                            .into_any_element()
                    }),
            )
    }
}

/// Wrap an icon-mode label to at most two lines of ~70px
/// (6px ASCII, 11px wide chars), ellipsis when longer, like
/// Explorer's large-icon labels.
fn wrap_icon_label(label: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut width = 0.0f32;
    for ch in label.chars() {
        let w = if (ch as u32) < 0x1100 { 6.0 } else { 11.0 };
        if width + w > 70.0 && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
            width = 0.0;
            if lines.len() == 2 {
                break;
            }
        }
        line.push(ch);
        width += w;
    }
    if lines.len() < 2 && !line.is_empty() {
        lines.push(line);
    }
    if lines.len() == 2 {
        let joined: String = lines.concat();
        if joined.chars().count() < label.chars().count() {
            let second = lines[1].clone();
            let trimmed: String = second
                .chars()
                .take(second.chars().count().saturating_sub(1))
                .collect();
            lines[1] = format!("{trimmed}…");
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

// ---------------------------------------------------------------- ListView

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListViewMode {
    Icon,
    SmallIcon,
    List,
    Details,
}

#[derive(Clone, Debug)]
pub struct ListViewItem {
    pub label: String,
    pub icon: Option<IconKind>,
    pub columns: Vec<String>,
    /// Rendered translucent (Explorer's cut-pending item).
    pub dimmed: bool,
    /// Highlighted as the current drag-and-drop target.
    pub drop_target: bool,
    /// Inline label editor (rename): when set, the label cell shows
    /// this input instead of the label text.
    pub edit_input: Option<Entity<InputState>>,
}

impl ListViewItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            columns: Vec::new(),
            dimmed: false,
            drop_target: false,
            edit_input: None,
        }
    }
    pub fn icon(mut self, kind: IconKind) -> Self {
        self.icon = Some(kind);
        self
    }
    pub fn column(mut self, text: impl Into<String>) -> Self {
        self.columns.push(text.into());
        self
    }
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }
    pub fn drop_target(mut self, drop_target: bool) -> Self {
        self.drop_target = drop_target;
        self
    }
    pub fn edit_input(mut self, input: Entity<InputState>) -> Self {
        self.edit_input = Some(input);
        self
    }
}

#[derive(Default)]
struct ListState {
    /// First visible row (Details) / grid row (Icon) / column
    /// (SmallIcon, List).
    scroll: usize,
    /// Captured viewport width for grid column math.
    width: f32,
    last_selected: Option<usize>,
    last_mode: Option<ListViewMode>,
    /// Details horizontal scroll offset in px.
    hscroll: f32,
}

#[derive(IntoElement)]
pub struct ListView {
    id: ElementId,
    scheme: Scheme,
    items: Vec<ListViewItem>,
    mode: ListViewMode,
    selected: Option<usize>,
    columns: Vec<(String, f32)>,
    column_alignments: Vec<bool>,
    sort: Option<(usize, bool)>,
    height: f32,
    disabled: bool,
    show_selection_always: bool,
    always_scrollbars: bool,
    drag_active: bool,
    focus: Option<FocusHandle>,
    on_select: Option<crate::common::SelectHandler>,
    on_sort: Option<crate::common::SelectHandler>,
    on_activate: Option<crate::common::SelectHandler>,
    on_drag_start: Option<ItemDragHandler>,
    on_drop_hover: Option<ItemDropHoverHandler>,
}

impl ListView {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            mode: ListViewMode::Details,
            selected: None,
            columns: Vec::new(),
            column_alignments: Vec::new(),
            sort: None,
            height: 160.0,
            disabled: false,
            show_selection_always: false,
            always_scrollbars: false,
            drag_active: false,
            focus: None,
            on_select: None,
            on_sort: None,
            on_activate: None,
            on_drag_start: None,
            on_drop_hover: None,
        }
    }
    /// Use an application-owned focus handle instead of the
    /// internal keyed one, so the application can return keyboard
    /// focus to the list (e.g. after an inline rename or a dialog
    /// closes and the previously focused element unmounts).
    pub fn focus_handle(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }
    /// Per-column right alignment (Explorer's サイズ column).
    pub fn column_alignments(mut self, alignments: Vec<bool>) -> Self {
        self.column_alignments = alignments;
        self
    }
    /// Current sort (column, ascending) shown in the header.
    pub fn sort(mut self, sort: Option<(usize, bool)>) -> Self {
        self.sort = sort;
        self
    }
    /// LVS_SHOWSELALWAYS: selection stays navy when unfocused.
    pub fn show_selection_always(mut self, always: bool) -> Self {
        self.show_selection_always = always;
        self
    }
    /// Both scrollbars always present (Explorer panes).
    pub fn always_scrollbars(mut self, always: bool) -> Self {
        self.always_scrollbars = always;
        self
    }
    pub fn items(mut self, items: Vec<ListViewItem>) -> Self {
        self.items = items;
        self
    }
    pub fn mode(mut self, mode: ListViewMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    pub fn columns(mut self, columns: Vec<(String, f32)>) -> Self {
        self.columns = columns;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_sort(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }
    /// Double-click or Enter on an item (Explorer's "open").
    pub fn on_activate(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }
    /// Plain left press on an item (after selection): the drag
    /// source hook. The application applies its own threshold.
    pub fn on_drag_start(
        mut self,
        f: impl Fn(usize, Point<Pixels>, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drag_start = Some(Rc::new(f));
        self
    }
    /// While true, pointer movement reports the item under the
    /// pointer through `on_drop_hover`.
    pub fn drag_active(mut self, drag_active: bool) -> Self {
        self.drag_active = drag_active;
        self
    }
    pub fn on_drop_hover(
        mut self,
        f: impl Fn(Option<usize>, Point<Pixels>, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drop_hover = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ListView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let mode = self.mode;
        let (entity, state) = shared::<ListState>(&self.id, "state", window, cx);
        let focus = self
            .focus
            .clone()
            .unwrap_or_else(|| focus_handle(&self.id, window, cx));
        let focused = focus.is_focused(window) && !disabled;
        let selection_shown = focused || self.show_selection_always;
        let always_scrollbars = self.always_scrollbars;
        let alignments = self.column_alignments.clone();
        let sort_prop = self.sort;
        let total = self.items.len();
        let selected = self.selected.filter(|i| *i < total);
        let on_select = self.on_select;

        // Geometry per mode. Column-flow modes (SmallIcon/List) fill a
        // column top-to-bottom, then move right, like Explorer.
        let header_h = if mode == ListViewMode::Details {
            metrics::HEADER_HEIGHT
        } else {
            0.0
        };
        let hbar_h = if always_scrollbars {
            metrics::SCROLLBAR_SIZE
        } else {
            0.0
        };
        let inner_h = (self.height - header_h - hbar_h - metrics::LIST_PADDING * 2.0).max(16.0);
        let (row_h, cell_w) = match mode {
            ListViewMode::Icon => (metrics::LISTVIEW_ICON_CELL_H, metrics::LISTVIEW_ICON_CELL_W),
            ListViewMode::SmallIcon => (metrics::LISTVIEW_SMALL_ROW_HEIGHT, 168.0),
            ListViewMode::List => (metrics::LISTVIEW_SMALL_ROW_HEIGHT, 140.0),
            ListViewMode::Details => (metrics::LISTVIEW_SMALL_ROW_HEIGHT, 0.0),
        };
        let rows_per_col = ((inner_h / row_h).floor() as usize).max(1);
        let viewport_w = {
            let s = state.borrow();
            if s.width > 0.0 { s.width } else { 320.0 }
        };
        let cols_visible = if cell_w > 0.0 {
            ((viewport_w / cell_w).floor() as usize).max(1)
        } else {
            1
        };
        // Scroll unit count: rows / grid rows / columns.
        let units = match mode {
            ListViewMode::Details => total,
            ListViewMode::Icon => total.div_ceil(cols_visible),
            ListViewMode::SmallIcon | ListViewMode::List => total.div_ceil(rows_per_col),
        };
        let units_visible = match mode {
            ListViewMode::Details | ListViewMode::Icon => rows_per_col,
            ListViewMode::SmallIcon | ListViewMode::List => cols_visible,
        };
        let unit_of = |index: usize| match mode {
            ListViewMode::Details => index,
            ListViewMode::Icon => index / cols_visible,
            ListViewMode::SmallIcon | ListViewMode::List => index / rows_per_col,
        };
        let scroll = {
            let mut s = state.borrow_mut();
            if s.last_mode != Some(mode) {
                s.last_mode = Some(mode);
                s.scroll = 0;
                s.last_selected = selected;
                if let Some(index) = selected {
                    s.scroll = scroll_start(units, 1.0, units_visible as f32, unit_of(index));
                }
            } else if s.last_selected != selected {
                s.last_selected = selected;
                if let Some(index) = selected {
                    let unit = unit_of(index);
                    if unit < s.scroll {
                        s.scroll = unit;
                    } else if unit >= s.scroll + units_visible {
                        s.scroll = unit + 1 - units_visible;
                    }
                }
            }
            s.scroll = s.scroll.min(units.saturating_sub(units_visible));
            s.scroll
        };
        let max_scroll = units.saturating_sub(units_visible);

        let columns = if self.columns.is_empty() {
            vec![("名前".to_string(), 200.0), ("サイズ".to_string(), 80.0)]
        } else {
            self.columns.clone()
        };
        let columns_w: f32 = columns.iter().map(|(_, w)| *w).sum();
        let max_hscroll = (columns_w + metrics::LIST_PADDING * 2.0 - viewport_w).max(0.0);
        let details_hscroll = state.borrow().hscroll.min(max_hscroll);

        // ---- item element builders
        let on_activate = self.on_activate;
        let drag_active = self.drag_active;
        let on_drag_start = self.on_drag_start;
        let on_drop_hover = self.on_drop_hover;
        let make_click = |index: usize| {
            let handler = on_select.clone();
            let activate = on_activate.clone();
            let drag_start = on_drag_start.clone();
            let click_focus = focus.clone();
            move |event: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
                click_focus.focus(window, cx);
                if let Some(f) = &handler {
                    f(index, window, cx);
                }
                if event.click_count >= 2 {
                    if let Some(f) = &activate {
                        f(index, window, cx);
                    }
                } else if let Some(f) = &drag_start {
                    f(index, event.position, event.modifiers, window, cx);
                }
            }
        };
        let make_hover = |index: usize| {
            let hover = on_drop_hover.clone();
            move |event: &gpui_kit::MouseMoveEvent, window: &mut Window, cx: &mut App| {
                if let Some(f) = &hover {
                    f(Some(index), event.position, event.modifiers, window, cx);
                }
                // The root handler reports None; do not let this
                // same move reach it.
                cx.stop_propagation();
            }
        };
        // Right-click selects first, so a context menu wrapped around
        // the list acts on the item under the pointer.
        let make_right_click = |index: usize| {
            let handler = on_select.clone();
            let click_focus = focus.clone();
            move |_: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
                click_focus.focus(window, cx);
                if let Some(f) = &handler {
                    f(index, window, cx);
                }
            }
        };

        let body: AnyElement = match mode {
            ListViewMode::Details => {
                let rows: Vec<AnyElement> = self
                    .items
                    .iter()
                    .enumerate()
                    .skip(scroll)
                    .take(rows_per_col)
                    .map(|(i, item)| {
                        let is_sel = selected == Some(i) && !disabled;
                        let highlighted = is_sel || (item.drop_target && !disabled);
                        // Explorer: navy behind the name text only;
                        // sub-columns stay black on white.
                        let text_color = if highlighted {
                            selection_text(scheme, selection_shown || item.drop_target)
                        } else {
                            scheme.window_text
                        };
                        let mut cells: Vec<AnyElement> = Vec::new();
                        for (ci, (_, width)) in columns.iter().enumerate() {
                            let cell = if ci == 0 {
                                div()
                                    .w(px(*width))
                                    .h_full()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .overflow_hidden()
                                    .when_some(item.icon, |d, kind| {
                                        d.child(
                                            div()
                                                .w(px(metrics::ICON_SMALL))
                                                .h(px(metrics::ICON_SMALL))
                                                .flex_none()
                                                .ml(px(2.0))
                                                .mr(px(2.0))
                                                .child(icon(
                                                    kind,
                                                    metrics::ICON_SMALL,
                                                    scheme,
                                                    disabled,
                                                )),
                                        )
                                    })
                                    .when_some(item.edit_input.clone(), |d, input| {
                                        d.child(
                                            div()
                                                .relative()
                                                .flex_1()
                                                .h_full()
                                                .bg(scheme.window)
                                                .child(Input::new(&input))
                                                .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                        )
                                    })
                                    .when(item.edit_input.is_none(), |d| {
                                        d.child(
                                            div()
                                                .relative()
                                                .px(px(2.0))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .when(highlighted, |d| {
                                                    d.bg(selection_bg(
                                                        scheme,
                                                        selection_shown || item.drop_target,
                                                    ))
                                                })
                                                .child(data_label(
                                                    &item.label,
                                                    scheme,
                                                    text_color,
                                                    disabled,
                                                ))
                                                .when(is_sel && focused, |d| {
                                                    d.child(focus_rect_overlay(
                                                        0.0,
                                                        scheme.highlight_text,
                                                    ))
                                                }),
                                        )
                                    })
                            } else {
                                let text =
                                    item.columns.get(ci - 1).map(|s| s.as_str()).unwrap_or("");
                                let right = alignments.get(ci).copied().unwrap_or(false);
                                div()
                                    .w(px(*width))
                                    .h_full()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .when(right, |d| d.justify_end())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .px(px(6.0))
                                    .child(data_label(text, scheme, scheme.window_text, disabled))
                            };
                            cells.push(cell.into_any_element());
                        }
                        div()
                            .id((self.id.clone(), format!("item-{i}")))
                            .h(px(row_h))
                            .flex()
                            .flex_row()
                            .overflow_hidden()
                            .when(item.dimmed, |d| d.opacity(0.45))
                            .when(drag_active && on_drop_hover.is_some(), |d| {
                                d.on_mouse_move(make_hover(i))
                            })
                            .when(!disabled, |d| {
                                d.on_mouse_down(MouseButton::Left, make_click(i))
                                    .on_mouse_down(MouseButton::Right, make_right_click(i))
                            })
                            .children(cells)
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex_1()
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top(px(metrics::LIST_PADDING))
                            .left(px(metrics::LIST_PADDING - details_hscroll))
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                    .into_any_element()
            }
            ListViewMode::Icon => {
                let start = scroll * cols_visible;
                let cells: Vec<AnyElement> = self
                    .items
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(rows_per_col * cols_visible)
                    .map(|(i, item)| {
                        let is_sel = selected == Some(i) && !disabled;
                        let highlighted = is_sel || (item.drop_target && !disabled);
                        div()
                            .id((self.id.clone(), format!("item-{i}")))
                            .w(px(metrics::LISTVIEW_ICON_CELL_W))
                            .h(px(metrics::LISTVIEW_ICON_CELL_H))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(4.0))
                            .overflow_hidden()
                            .when(item.dimmed, |d| d.opacity(0.45))
                            .when(drag_active && on_drop_hover.is_some(), |d| {
                                d.on_mouse_move(make_hover(i))
                            })
                            .when(!disabled, |d| {
                                d.on_mouse_down(MouseButton::Left, make_click(i))
                                    .on_mouse_down(MouseButton::Right, make_right_click(i))
                            })
                            .child(
                                div()
                                    .w(px(metrics::ICON_LARGE))
                                    .h(px(metrics::ICON_LARGE))
                                    .flex_none()
                                    .when_some(item.icon, |d, kind| {
                                        d.child(icon(kind, metrics::ICON_LARGE, scheme, disabled))
                                    }),
                            )
                            .when_some(item.edit_input.clone(), |d, input| {
                                d.child(
                                    div()
                                        .relative()
                                        .mt(px(2.0))
                                        .w(px(metrics::LISTVIEW_ICON_CELL_W - 4.0))
                                        .h(px(18.0))
                                        .flex_none()
                                        .bg(scheme.window)
                                        .child(Input::new(&input))
                                        .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                )
                            })
                            .when(item.edit_input.is_none(), |d| {
                                d.child(
                                    div()
                                        .relative()
                                        .mt(px(2.0))
                                        .px(px(2.0))
                                        .w(px(metrics::LISTVIEW_ICON_CELL_W - 4.0))
                                        .max_h(px(28.0))
                                        .overflow_hidden()
                                        .flex()
                                        .justify_center()
                                        .text_center()
                                        .when(highlighted, |d| {
                                            d.bg(selection_bg(
                                                scheme,
                                                selection_shown || item.drop_target,
                                            ))
                                        })
                                        .child(div().flex().flex_col().items_center().children(
                                            wrap_icon_label(&item.label).into_iter().map(|line| {
                                                data_label(
                                                    &line,
                                                    scheme,
                                                    if highlighted {
                                                        selection_text(
                                                            scheme,
                                                            selection_shown || item.drop_target,
                                                        )
                                                    } else {
                                                        scheme.window_text
                                                    },
                                                    disabled,
                                                )
                                                .into_any_element()
                                            }),
                                        ))
                                        .when(is_sel && focused, |d| {
                                            d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                                        }),
                                )
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex_1()
                    .p(px(metrics::LIST_PADDING))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .content_start()
                    .overflow_hidden()
                    .children(cells)
                    .into_any_element()
            }
            ListViewMode::SmallIcon | ListViewMode::List => {
                let start_col = scroll;
                let mut column_elements: Vec<AnyElement> = Vec::new();
                for col in start_col..(start_col + cols_visible) {
                    let mut cells: Vec<AnyElement> = Vec::new();
                    for row in 0..rows_per_col {
                        let i = col * rows_per_col + row;
                        let Some(item) = self.items.get(i) else {
                            break;
                        };
                        let is_sel = selected == Some(i) && !disabled;
                        let highlighted = is_sel || (item.drop_target && !disabled);
                        cells.push(
                            div()
                                .id((self.id.clone(), format!("item-{i}")))
                                .w(px(cell_w))
                                .h(px(row_h))
                                .flex_none()
                                .flex()
                                .flex_row()
                                .items_center()
                                .overflow_hidden()
                                .when(item.dimmed, |d| d.opacity(0.45))
                                .when(drag_active && on_drop_hover.is_some(), |d| {
                                    d.on_mouse_move(make_hover(i))
                                })
                                .when(!disabled, |d| {
                                    d.on_mouse_down(MouseButton::Left, make_click(i))
                                        .on_mouse_down(MouseButton::Right, make_right_click(i))
                                })
                                .when_some(item.icon, |d, kind| {
                                    d.child(
                                        div()
                                            .w(px(metrics::ICON_SMALL))
                                            .h(px(metrics::ICON_SMALL))
                                            .flex_none()
                                            .ml(px(2.0))
                                            .mr(px(2.0))
                                            .child(icon(
                                                kind,
                                                metrics::ICON_SMALL,
                                                scheme,
                                                disabled,
                                            )),
                                    )
                                })
                                .when_some(item.edit_input.clone(), |d, input| {
                                    d.child(
                                        div()
                                            .relative()
                                            .flex_1()
                                            .h_full()
                                            .bg(scheme.window)
                                            .child(Input::new(&input))
                                            .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                                    )
                                })
                                .when(item.edit_input.is_none(), |d| {
                                    d.child(
                                        div()
                                            .relative()
                                            .px(px(2.0))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .when(highlighted, |d| {
                                                d.bg(selection_bg(
                                                    scheme,
                                                    selection_shown || item.drop_target,
                                                ))
                                            })
                                            .child(data_label(
                                                &item.label,
                                                scheme,
                                                if highlighted {
                                                    selection_text(
                                                        scheme,
                                                        selection_shown || item.drop_target,
                                                    )
                                                } else {
                                                    scheme.window_text
                                                },
                                                disabled,
                                            ))
                                            .when(is_sel && focused, |d| {
                                                d.child(focus_rect_overlay(
                                                    0.0,
                                                    scheme.highlight_text,
                                                ))
                                            }),
                                    )
                                })
                                .into_any_element(),
                        );
                    }
                    if cells.is_empty() {
                        break;
                    }
                    column_elements
                        .push(div().flex().flex_col().children(cells).into_any_element());
                }
                div()
                    .flex_1()
                    .p(px(metrics::LIST_PADDING))
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .children(column_elements)
                    .into_any_element()
            }
        };

        // ---- keyboard / wheel
        let labels: Vec<String> = self.items.iter().map(|i| i.label.clone()).collect();
        let editing = self.items.iter().any(|i| i.edit_input.is_some());
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_select = on_select.clone();
        let key_activate = on_activate.clone();
        let wheel_state = state.clone();
        let wheel_entity = entity.clone();
        let scroll_handler_state = state.clone();
        let scroll_handler_entity = entity.clone();
        let hscroll_state = state.clone();
        let hscroll_entity = entity.clone();
        let bounds_state = state.clone();
        let bounds_entity = entity.clone();
        let on_sort = self.on_sort;
        let vscroll_active =
            max_scroll > 0 && matches!(mode, ListViewMode::Details | ListViewMode::Icon);
        let hscroll_active = (max_scroll > 0
            && matches!(mode, ListViewMode::SmallIcon | ListViewMode::List))
            || (mode == ListViewMode::Details && max_hscroll > 0.0);
        let show_vscroll = vscroll_active || always_scrollbars;
        let show_hscroll = hscroll_active && (always_scrollbars || mode != ListViewMode::Details)
            || always_scrollbars;

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(self.height))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(drag_active && on_drop_hover.is_some(), |d| {
                let hover = on_drop_hover.clone();
                d.on_mouse_move(move |event, window, cx| {
                    if let Some(f) = &hover {
                        f(None, event.position, event.modifiers, window, cx);
                    }
                })
            })
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_scroll(move |event, _, cx| {
                        let delta = wheel_rows(event.delta, row_h);
                        if delta != 0 {
                            let mut s = wheel_state.borrow_mut();
                            let next =
                                (s.scroll as isize + delta).clamp(0, max_scroll as isize) as usize;
                            if next != s.scroll {
                                s.scroll = next;
                                drop(s);
                                notify(&wheel_entity, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        // Ctrl/Alt chords belong to the application
                        // (copy/paste, menu access keys), not to
                        // type-ahead or cursor movement.
                        if event.keystroke.modifiers.control
                            || event.keystroke.modifiers.alt
                            || event.keystroke.modifiers.platform
                        {
                            return;
                        }
                        // An inline label editor owns the keyboard:
                        // Enter/arrows must not activate or move
                        // the selection underneath it.
                        if editing {
                            return;
                        }
                        if total == 0 {
                            return;
                        }
                        let cur = selected.unwrap_or(0);
                        let (down_step, right_step) = match mode {
                            ListViewMode::Details => (1isize, 0isize),
                            ListViewMode::Icon => (cols_visible as isize, 1isize),
                            ListViewMode::SmallIcon | ListViewMode::List => {
                                (1isize, rows_per_col as isize)
                            }
                        };
                        let key = event.keystroke.key.as_str();
                        if key == "enter" {
                            if let Some(f) = &key_activate {
                                f(cur, window, cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        let next: Option<usize> = match key {
                            "down" => {
                                Some((cur as isize + down_step).clamp(0, total as isize - 1)
                                    as usize)
                            }
                            "up" => {
                                Some((cur as isize - down_step).clamp(0, total as isize - 1)
                                    as usize)
                            }
                            "right" if right_step != 0 => {
                                Some((cur as isize + right_step).clamp(0, total as isize - 1)
                                    as usize)
                            }
                            "left" if right_step != 0 => {
                                Some((cur as isize - right_step).clamp(0, total as isize - 1)
                                    as usize)
                            }
                            "home" => Some(0),
                            "end" => Some(total - 1),
                            "pagedown" => {
                                Some((cur + rows_per_col * cols_visible.max(1)).min(total - 1))
                            }
                            "pageup" => {
                                Some(cur.saturating_sub(rows_per_col * cols_visible.max(1)))
                            }
                            _ => {
                                // Type-ahead: jump to the next label
                                // starting with the typed character.
                                let mut chars = key.chars();
                                match (chars.next(), chars.next()) {
                                    (Some(ch), None) if ch.is_alphanumeric() => {
                                        let needle = ch.to_lowercase().next().unwrap_or(ch);
                                        (1..=total).map(|offset| (cur + offset) % total).find(
                                            |&i| {
                                                labels[i]
                                                    .chars()
                                                    .next()
                                                    .map(|c| {
                                                        c.to_lowercase().next().unwrap_or(c)
                                                            == needle
                                                    })
                                                    .unwrap_or(false)
                                            },
                                        )
                                    }
                                    _ => None,
                                }
                            }
                        };
                        if let Some(index) = next {
                            {
                                let mut s = key_state.borrow_mut();
                                let unit = match mode {
                                    ListViewMode::Details => index,
                                    ListViewMode::Icon => index / cols_visible,
                                    ListViewMode::SmallIcon | ListViewMode::List => {
                                        index / rows_per_col
                                    }
                                };
                                if unit < s.scroll {
                                    s.scroll = unit;
                                } else if unit >= s.scroll + units_visible {
                                    s.scroll = unit + 1 - units_visible;
                                }
                            }
                            notify(&key_entity, cx);
                            if let Some(f) = &key_select {
                                f(index, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .when(mode == ListViewMode::Details, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .overflow_hidden()
                        .bg(scheme.control)
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .overflow_hidden()
                                .child(
                                    div().absolute().top_0().left(px(-details_hscroll)).child(
                                        HeaderControl::new((self.id.clone(), "header"), scheme)
                                            .columns(columns)
                                            .alignments(alignments.clone())
                                            .sort(sort_prop)
                                            .disabled(disabled)
                                            .on_sort(move |col, window, cx| {
                                                if let Some(f) = &on_sort {
                                                    f(col, window, cx);
                                                }
                                            }),
                                    ),
                                )
                                .child(div().h(px(metrics::HEADER_HEIGHT))),
                        )
                        .when(show_vscroll, |d| {
                            d.child(
                                div()
                                    .w(px(metrics::SCROLLBAR_SIZE))
                                    .flex_none()
                                    .bg(scheme.control),
                            )
                        }),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .child(
                        // Measure the body alone (not the scrollbar)
                        // for grid column math.
                        div()
                            .relative()
                            .flex_1()
                            .flex()
                            .overflow_hidden()
                            .child(body)
                            .child(
                                canvas(
                                    move |bounds, _, cx| {
                                        let width = f32::from(bounds.size.width);
                                        let mut s = bounds_state.borrow_mut();
                                        if (s.width - width).abs() > 0.5 {
                                            s.width = width;
                                            drop(s);
                                            notify(&bounds_entity, cx);
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full(),
                            ),
                    )
                    .when(show_vscroll, |d| {
                        d.child(
                            ScrollBar::new((self.id.clone(), "scroll"), scheme)
                                .vertical(true)
                                .disabled(!vscroll_active)
                                .value(if vscroll_active && max_scroll > 0 {
                                    scroll as f32 / max_scroll as f32
                                } else {
                                    0.0
                                })
                                .thumb_fraction(units_visible as f32 / units.max(1) as f32)
                                .on_change(move |value, _, cx| {
                                    let mut s = scroll_handler_state.borrow_mut();
                                    s.scroll = (value * max_scroll as f32).round() as usize;
                                    drop(s);
                                    notify(&scroll_handler_entity, cx);
                                }),
                        )
                    }),
            )
            .when(show_hscroll, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .child(
                            div().flex_1().child(
                                ScrollBar::new((self.id.clone(), "hscroll"), scheme)
                                    .vertical(false)
                                    .disabled(!hscroll_active)
                                    .value(if !hscroll_active {
                                        0.0
                                    } else if mode == ListViewMode::Details {
                                        if max_hscroll > 0.0 {
                                            details_hscroll / max_hscroll
                                        } else {
                                            0.0
                                        }
                                    } else if max_scroll > 0 {
                                        scroll as f32 / max_scroll as f32
                                    } else {
                                        0.0
                                    })
                                    .thumb_fraction(if mode == ListViewMode::Details {
                                        if columns_w > 0.0 {
                                            (viewport_w / columns_w).clamp(0.05, 1.0)
                                        } else {
                                            1.0
                                        }
                                    } else {
                                        units_visible as f32 / units.max(1) as f32
                                    })
                                    .on_change(move |value, _, cx| {
                                        let mut s = hscroll_state.borrow_mut();
                                        if mode == ListViewMode::Details {
                                            s.hscroll = value * max_hscroll;
                                        } else {
                                            s.scroll = (value * max_scroll as f32).round() as usize;
                                        }
                                        drop(s);
                                        notify(&hscroll_entity, cx);
                                    }),
                            ),
                        )
                        .when(show_vscroll, |d| {
                            d.child(
                                div()
                                    .w(px(metrics::SCROLLBAR_SIZE))
                                    .h(px(metrics::SCROLLBAR_SIZE))
                                    .flex_none()
                                    .bg(scheme.control),
                            )
                        }),
                )
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ---------------------------------------------------------------- TrackBar

#[derive(Default)]
struct TrackState {
    dragging: bool,
    bounds: Bounds<gpui_kit::Pixels>,
}

#[derive(IntoElement)]
pub struct TrackBar {
    id: ElementId,
    scheme: Scheme,
    value: f32,
    ticks: usize,
    disabled: bool,
    on_change: Option<crate::common::ChangeHandler>,
}

impl TrackBar {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: 0.0,
            ticks: 0,
            disabled: false,
            on_change: None,
        }
    }
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }
    /// Number of tick marks (0 or 1 = none). With ticks the thumb
    /// snaps to tick positions, like TBS_AUTOTICKS.
    pub fn ticks(mut self, ticks: usize) -> Self {
        self.ticks = ticks;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

fn snap_track(value: f32, ticks: usize) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if ticks >= 2 {
        let steps = (ticks - 1) as f32;
        (value * steps).round() / steps
    } else {
        value
    }
}

/// Channel groove, tick marks and the 11x21 pointer thumb, all quads.
/// Travel: thumb center runs x=6..w-6; channel spans the same range.
fn track_paint(scheme: Scheme, value: f32, ticks: usize, disabled: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            let w = f32::from(bounds.size.width);
            let mut quad = |x: f32, y: f32, qw: f32, qh: f32, color: Rgb| {
                if qw > 0.0 && qh > 0.0 {
                    window.paint_quad(fill(
                        Bounds::new(point(ox + px(x), oy + px(y)), size(px(qw), px(qh))),
                        color,
                    ));
                }
            };
            let travel = (w - 12.0).max(0.0);
            // Sunken channel: 4px groove at y=9..13.
            let (dark, darker, light, lighter) = if disabled {
                (
                    scheme.gray_text,
                    scheme.gray_text,
                    scheme.control_light_light,
                    scheme.control_light_light,
                )
            } else {
                (
                    scheme.control_dark,
                    scheme.control_dark_dark,
                    scheme.control_light,
                    scheme.control_light_light,
                )
            };
            quad(6.0, 9.0, travel, 1.0, dark);
            quad(6.0, 10.0, travel, 1.0, darker);
            quad(6.0, 11.0, travel, 1.0, light);
            quad(6.0, 12.0, travel, 1.0, lighter);
            // Tick marks below the channel.
            if ticks >= 2 {
                for i in 0..ticks {
                    let x = 6.0 + travel * i as f32 / (ticks - 1) as f32;
                    let x = x.round();
                    if disabled {
                        quad(
                            x + 1.0,
                            18.0,
                            1.0,
                            metrics::TRACKBAR_TICK_H,
                            scheme.control_light_light,
                        );
                        quad(x, 17.0, 1.0, metrics::TRACKBAR_TICK_H, scheme.gray_text);
                    } else {
                        quad(x, 17.0, 1.0, metrics::TRACKBAR_TICK_H, scheme.control_text);
                    }
                }
            }
            // Pointer thumb: 11 wide, body to y=15, then a taper to a
            // point at (5, 20). Left/top highlight, right/bottom shadow
            // following the taper, face fill inside.
            let tx = (6.0 + travel * value - metrics::TRACKBAR_THUMB_W / 2.0).round();
            let ty = 2.0;
            let face = scheme.control;
            let (hl, hl2, sh, sh2) = if disabled {
                (
                    scheme.control_light_light,
                    scheme.control_light,
                    scheme.gray_text,
                    scheme.gray_text,
                )
            } else {
                (
                    scheme.control_light_light,
                    scheme.control_light,
                    scheme.control_dark,
                    scheme.control_dark_dark,
                )
            };
            // Row spans (x offset, width) for y=0..21.
            let spans: [(f32, f32); 21] = [
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (0.0, 11.0),
                (1.0, 9.0),
                (2.0, 7.0),
                (3.0, 5.0),
                (4.0, 3.0),
                (5.0, 1.0),
            ];
            for (row, (sx, sw)) in spans.iter().enumerate() {
                let y = ty + row as f32;
                quad(tx + sx, y, *sw, 1.0, face);
                // Left edge highlight (two layers on the straight part).
                quad(tx + sx, y, 1.0, 1.0, hl);
                if row < 16 && *sw > 4.0 {
                    quad(tx + sx + 1.0, y, 1.0, 1.0, hl2);
                }
                // Right edge shadow.
                quad(tx + sx + sw - 1.0, y, 1.0, 1.0, sh2);
                if row < 16 && *sw > 4.0 {
                    quad(tx + sx + sw - 2.0, y, 1.0, 1.0, sh);
                }
            }
            // Top edge (shadow owns the top-right corner).
            quad(tx, ty, 10.0, 1.0, hl);
            quad(tx + 1.0, ty + 1.0, 8.0, 1.0, hl2);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

fn track_value_at(state: &Rc<RefCell<TrackState>>, x: f32, ticks: usize) -> f32 {
    let bounds = state.borrow().bounds;
    let origin = f32::from(bounds.origin.x);
    let width = f32::from(bounds.size.width);
    let travel = (width - 12.0).max(1.0);
    snap_track((x - origin - 6.0) / travel, ticks)
}

impl RenderOnce for TrackBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let value = snap_track(self.value, self.ticks);
        let ticks = self.ticks;
        let (entity, state) = shared::<TrackState>(&self.id, "state", window, cx);
        let dragging = state.borrow().dragging;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_change = self.on_change;

        let bounds_state = state.clone();
        let down_state = state.clone();
        let down_entity = entity.clone();
        let down_focus = focus.clone();
        let down_change = on_change.clone();
        let key_change = on_change.clone();
        // Shared with the capture overlay so dragging keeps tracking
        // outside the track (Win32 SetCapture semantics).
        let move_handler: crate::common::DragMoveHandler = {
            let move_state = state.clone();
            let move_change = on_change.clone();
            Rc::new(move |event, window, cx| {
                if move_state.borrow().dragging {
                    let next = track_value_at(&move_state, f32::from(event.position.x), ticks);
                    if let Some(f) = &move_change {
                        f(next, window, cx);
                    }
                }
            })
        };
        let up_handler: crate::common::ClickHandler = {
            let up_state = state.clone();
            let up_entity = entity.clone();
            Rc::new(move |_, cx| {
                up_state.borrow_mut().dragging = false;
                notify(&up_entity, cx);
            })
        };
        let overlay_move = move_handler.clone();
        let overlay_up = up_handler.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(metrics::TRACKBAR_HEIGHT))
            .min_w(px(60.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        down_focus.focus(window, cx);
                        down_state.borrow_mut().dragging = true;
                        notify(&down_entity, cx);
                        let next = track_value_at(&down_state, f32::from(event.position.x), ticks);
                        if let Some(f) = &down_change {
                            f(next, window, cx);
                        }
                    })
                    .on_mouse_move(move |event, window, cx| move_handler(event, window, cx))
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        up_handler(window, cx)
                    })
                    .on_key_down(move |event, window, cx| {
                        let step = if ticks >= 2 {
                            1.0 / (ticks - 1) as f32
                        } else {
                            0.01
                        };
                        let page = (step * 5.0).max(0.1);
                        let next = match event.keystroke.key.as_str() {
                            "right" | "up" => Some(value + step),
                            "left" | "down" => Some(value - step),
                            "pageup" => Some(value + page),
                            "pagedown" => Some(value - page),
                            "home" => Some(0.0),
                            "end" => Some(1.0),
                            _ => None,
                        };
                        if let Some(next) = next {
                            if let Some(f) = &key_change {
                                f(snap_track(next, ticks), window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        bounds_state.borrow_mut().bounds = bounds;
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(track_paint(scheme, value, ticks, disabled))
            .when(focused, |d| {
                d.child(focus_rect_overlay(0.0, scheme.control_text))
            })
            .when(dragging && !disabled, |d| {
                d.child(drag_overlay(
                    (self.id.clone(), "capture").into(),
                    window,
                    overlay_move,
                    overlay_up,
                ))
            })
    }
}

// ------------------------------------------------------------------ UpDown

#[derive(Default)]
struct UpDownState {
    /// In-progress typed text; `None` shows the controlled value.
    edit: Option<String>,
    fresh: bool,
    pressed: Option<i64>, // +1 / -1 while a spin button is held
}

#[derive(IntoElement)]
pub struct UpDown {
    id: ElementId,
    scheme: Scheme,
    value: i64,
    min: i64,
    max: i64,
    width: f32,
    disabled: bool,
    on_change: Option<IntHandler>,
}

impl UpDown {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: 0,
            min: 0,
            max: 100,
            width: 72.0,
            disabled: false,
            on_change: None,
        }
    }
    pub fn value(mut self, value: i64) -> Self {
        self.value = value;
        self
    }
    pub fn range(mut self, min: i64, max: i64) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, f: impl Fn(i64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for UpDown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (min, max) = (self.min, self.max);
        let value = self.value.clamp(min, max);
        let (entity, state) = shared::<UpDownState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let (edit, pressed) = {
            let s = state.borrow();
            (s.edit.clone(), s.pressed)
        };
        let display = edit.unwrap_or_else(|| value.to_string());
        let on_change = self.on_change;

        let spin_state = state.clone();
        let spin_entity = entity.clone();
        let spin_focus = focus.clone();
        let spin_change = on_change.clone();
        let spin = |delta: i64, kind: Triangle, name: &'static str| {
            let down_state = spin_state.clone();
            let down_entity = spin_entity.clone();
            let down_focus = spin_focus.clone();
            let down_change = spin_change.clone();
            let up_state = spin_state.clone();
            let up_entity = spin_entity.clone();
            let out_state = spin_state.clone();
            let out_entity = spin_entity.clone();
            arrow_face(
                (self.id.clone(), name).into(),
                scheme,
                kind,
                pressed == Some(delta),
                disabled,
            )
            .w(px(metrics::UPDOWN_BUTTON_WIDTH))
            .flex_1()
            .when(!disabled, |d| {
                d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    down_focus.focus(window, cx);
                    {
                        let mut s = down_state.borrow_mut();
                        s.pressed = Some(delta);
                        s.edit = None;
                        s.fresh = true;
                    }
                    notify(&down_entity, cx);
                    if let Some(f) = &down_change {
                        f((value + delta).clamp(min, max), window, cx);
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    up_state.borrow_mut().pressed = None;
                    notify(&up_entity, cx);
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    let mut s = out_state.borrow_mut();
                    if s.pressed.is_some() {
                        s.pressed = None;
                        drop(s);
                        notify(&out_entity, cx);
                    }
                })
            })
        };

        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_change = on_change.clone();
        let click_state = state.clone();
        let click_focus = focus.clone();
        base_font(scheme)
            .id(self.id.clone())
            .w(px(self.width))
            .h(px(metrics::TEXTBOX_HEIGHT))
            .flex()
            .flex_row()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        let key = event.keystroke.key.as_str();
                        let mut emit: Option<i64> = None;
                        let mut handled = true;
                        {
                            let mut s = key_state.borrow_mut();
                            match key {
                                "up" => {
                                    s.edit = None;
                                    emit = Some((value + 1).clamp(min, max));
                                }
                                "down" => {
                                    s.edit = None;
                                    emit = Some((value - 1).clamp(min, max));
                                }
                                "pageup" => {
                                    s.edit = None;
                                    emit = Some((value + 10).clamp(min, max));
                                }
                                "pagedown" => {
                                    s.edit = None;
                                    emit = Some((value - 10).clamp(min, max));
                                }
                                "home" => {
                                    s.edit = None;
                                    emit = Some(min);
                                }
                                "end" => {
                                    s.edit = None;
                                    emit = Some(max);
                                }
                                "backspace" => {
                                    let mut text = if s.fresh || s.edit.is_none() {
                                        value.to_string()
                                    } else {
                                        s.edit.clone().unwrap_or_default()
                                    };
                                    text.pop();
                                    s.fresh = false;
                                    if let Ok(parsed) = text.parse::<i64>() {
                                        emit = Some(parsed.clamp(min, max));
                                    }
                                    s.edit = Some(text);
                                }
                                "escape" => {
                                    s.edit = None;
                                    s.fresh = true;
                                }
                                "enter" => {
                                    if let Some(text) = &s.edit
                                        && let Ok(parsed) = text.parse::<i64>()
                                    {
                                        emit = Some(parsed.clamp(min, max));
                                    }
                                    s.edit = None;
                                    s.fresh = true;
                                }
                                "-" if min < 0 => {
                                    s.edit = Some("-".to_string());
                                    s.fresh = false;
                                }
                                _ => {
                                    let mut chars = key.chars();
                                    match (chars.next(), chars.next()) {
                                        (Some(ch), None) if ch.is_ascii_digit() => {
                                            let mut text = if s.fresh || s.edit.is_none() {
                                                String::new()
                                            } else {
                                                s.edit.clone().unwrap_or_default()
                                            };
                                            if text.len() < 12 {
                                                text.push(ch);
                                            }
                                            s.fresh = false;
                                            if let Ok(parsed) = text.parse::<i64>() {
                                                emit = Some(parsed.clamp(min, max));
                                            }
                                            s.edit = Some(text);
                                        }
                                        _ => handled = false,
                                    }
                                }
                            }
                        }
                        if handled {
                            notify(&key_entity, cx);
                            if let (Some(next), Some(f)) = (emit, &key_change) {
                                f(next, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .bg(if disabled {
                        scheme.control
                    } else {
                        scheme.window
                    })
                    .px(px(metrics::TEXTBOX_PADDING_X))
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            click_focus.focus(window, cx);
                            click_state.borrow_mut().fresh = true;
                        })
                    })
                    .child(data_label(&display, scheme, scheme.window_text, disabled))
                    .when(focused, |d| {
                        // Text caret after the digits.
                        d.child(
                            div()
                                .ml(px(1.0))
                                .w(px(1.0))
                                .h(px(12.0))
                                .bg(scheme.window_text),
                        )
                    })
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h_full()
                    .child(spin(1, Triangle::Up, "up"))
                    .child(spin(-1, Triangle::Down, "down")),
            )
    }
}

// ------------------------------------------------------------------- Rebar

/// Rebar container: raised face holding stacked [`RebarBand`] rows.
#[derive(IntoElement)]
pub struct Rebar {
    scheme: Scheme,
    children: Vec<AnyElement>,
}

impl Rebar {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            children: Vec::new(),
        }
    }
}

impl ParentElement for Rebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Rebar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        base_font(scheme)
            .relative()
            .bg(scheme.control)
            .flex()
            .flex_col()
            .children(self.children)
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}

#[derive(Default)]
struct RebarBandState {
    dragging: bool,
    start_y: f32,
    dy: f32,
}

/// One rebar band: gripper strip on the left, children (toolbar etc.)
/// after it, etched line underneath. Dragging the gripper moves the
/// band with the pointer (capture overlay, so it tracks outside the
/// band) and reports the cumulative vertical delta through
/// `on_drag`; `on_drop` receives the final delta so the caller can
/// reorder bands. The band snaps back when dropped.
#[derive(IntoElement)]
pub struct RebarBand {
    id: ElementId,
    scheme: Scheme,
    height: f32,
    on_drag: Option<crate::common::ChangeHandler>,
    on_drop: Option<crate::common::ChangeHandler>,
    children: Vec<AnyElement>,
}

impl RebarBand {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            height: metrics::REBAR_BAND_HEIGHT,
            on_drag: None,
            on_drop: None,
            children: Vec::new(),
        }
    }
    /// Band height (menu band 26 with emblem, toolbar band 48,
    /// address band 26 in Explorer).
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn on_drag(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag = Some(Rc::new(f));
        self
    }
    pub fn on_drop(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drop = Some(Rc::new(f));
        self
    }
}

impl ParentElement for RebarBand {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for RebarBand {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let (entity, state) = shared::<RebarBandState>(&self.id, "state", window, cx);
        let (dragging, dy) = {
            let s = state.borrow();
            (s.dragging, s.dy)
        };
        let on_drag = self.on_drag;
        let on_drop = self.on_drop;
        let down_state = state.clone();
        let down_entity = entity.clone();
        let move_handler: crate::common::DragMoveHandler = {
            let move_state = state.clone();
            let move_entity = entity.clone();
            let move_drag = on_drag.clone();
            Rc::new(move |event, window, cx| {
                let delta = {
                    let mut s = move_state.borrow_mut();
                    if !s.dragging {
                        return;
                    }
                    s.dy = f32::from(event.position.y) - s.start_y;
                    s.dy
                };
                notify(&move_entity, cx);
                if let Some(f) = &move_drag {
                    f(delta, window, cx);
                }
            })
        };
        let up_handler: crate::common::ClickHandler = {
            let up_state = state.clone();
            let up_entity = entity.clone();
            Rc::new(move |window, cx| {
                let delta = {
                    let mut s = up_state.borrow_mut();
                    if !s.dragging {
                        return;
                    }
                    s.dragging = false;
                    let dy = s.dy;
                    s.dy = 0.0;
                    dy
                };
                notify(&up_entity, cx);
                if let Some(f) = &on_drop {
                    f(delta, window, cx);
                }
            })
        };
        let overlay_move = move_handler.clone();
        let overlay_up = up_handler.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .when(dragging, |d| d.top(px(dy)))
            .h(px(self.height))
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .child(
                // Gripper: raised vertical bar with a dotted column,
                // inset from the band edges like IE4's rebar.
                div()
                    .id((self.id.clone(), "grip"))
                    .relative()
                    .w(px(metrics::REBAR_GRIP_WIDTH))
                    .h(px(self.height - 6.0))
                    .ml(px(2.0))
                    .mr(px(2.0))
                    .flex_none()
                    .cursor_row_resize()
                    .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        {
                            let mut s = down_state.borrow_mut();
                            s.dragging = true;
                            s.start_y = f32::from(event.position.y);
                            s.dy = 0.0;
                        }
                        notify(&down_entity, cx);
                        cx.stop_propagation();
                    })
                    .on_mouse_move(move |event, window, cx| move_handler(event, window, cx))
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        up_handler(window, cx)
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let ox = bounds.origin.x;
                                let oy = bounds.origin.y;
                                let h = f32::from(bounds.size.height);
                                let mut quad = |x: f32, y: f32, w: f32, qh: f32, color: Rgb| {
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(ox + px(x), oy + px(y)),
                                            size(px(w), px(qh)),
                                        ),
                                        color,
                                    ));
                                };
                                // Raised bar x1..6 with mitered ends:
                                // light owns top-left, dark owns
                                // top-right and bottom-left.
                                quad(1.0, 0.0, 4.0, 1.0, scheme.control_light_light);
                                quad(1.0, 1.0, 1.0, h - 2.0, scheme.control_light_light);
                                quad(2.0, 1.0, 1.0, h - 2.0, scheme.control_light);
                                quad(4.0, 1.0, 1.0, h - 2.0, scheme.control_dark);
                                quad(5.0, 0.0, 1.0, h, scheme.control_dark_dark);
                                quad(1.0, h - 1.0, 5.0, 1.0, scheme.control_dark_dark);
                                // Grip dots down the middle.
                                let mut y = 2.0;
                                while y < h - 2.0 {
                                    quad(3.0, y, 1.0, 1.0, scheme.control_dark);
                                    y += 3.0;
                                }
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    ),
            )
            .children(self.children)
            .child(
                // Etched separator under the band.
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let y = bounds.origin.y + bounds.size.height - px(2.0);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(bounds.origin.x, y),
                                size(bounds.size.width, px(1.0)),
                            ),
                            scheme.control_dark,
                        ));
                        window.paint_quad(fill(
                            Bounds::new(
                                point(bounds.origin.x, y + px(1.0)),
                                size(bounds.size.width, px(1.0)),
                            ),
                            scheme.control_light_light,
                        ));
                    },
                )
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(px(2.0)),
            )
            .when(dragging, |d| {
                d.child(drag_overlay(
                    (self.id.clone(), "capture").into(),
                    window,
                    overlay_move,
                    overlay_up,
                ))
            })
    }
}

// ------------------------------------------------------------------ HotKey

#[derive(Default)]
struct HotKeyState {
    shown: String,
    last_prop: String,
    initialized: bool,
}

#[derive(IntoElement)]
pub struct HotKey {
    id: ElementId,
    scheme: Scheme,
    value: String,
    width: f32,
    disabled: bool,
    on_change: Option<StringHandler>,
}

impl HotKey {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: String::new(),
            width: 160.0,
            disabled: false,
            on_change: None,
        }
    }
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// "Ctrl+Alt+K" style name for a captured keystroke, or `None` for a
/// bare modifier / navigation key the control should not capture.
fn hotkey_name(key: &str, control: bool, alt: bool, shift: bool, platform: bool) -> Option<String> {
    let named = match key {
        "control" | "alt" | "shift" | "platform" | "meta" | "command" | "function" => {
            return None;
        }
        "space" => "Space".to_string(),
        "enter" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" | "delete" | "escape" => return None,
        "up" => "Up".to_string(),
        "down" => "Down".to_string(),
        "left" => "Left".to_string(),
        "right" => "Right".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "insert" => "Insert".to_string(),
        _ => {
            if (key.len() >= 2
                && key.starts_with('f')
                && key[1..].chars().all(|c| c.is_ascii_digit()))
                || key.chars().count() == 1
            {
                key.to_uppercase()
            } else {
                return None;
            }
        }
    };
    let is_function_key = named.len() >= 2
        && named.starts_with('F')
        && named[1..].chars().all(|c| c.is_ascii_digit());
    let mut parts: Vec<&str> = Vec::new();
    if control {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if platform {
        parts.push("Win");
    }
    if parts.is_empty() && !is_function_key {
        // The classic control forces a modifier rule (Ctrl+Alt).
        parts.push("Ctrl");
        parts.push("Alt");
    }
    if parts.is_empty() {
        Some(named)
    } else {
        Some(format!("{}+{}", parts.join("+"), named))
    }
}

impl RenderOnce for HotKey {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<HotKeyState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let shown = {
            let mut s = state.borrow_mut();
            if !s.initialized || s.last_prop != self.value {
                s.initialized = true;
                s.last_prop = self.value.clone();
                s.shown = self.value.clone();
            }
            s.shown.clone()
        };
        let on_change = self.on_change;
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_change = on_change.clone();
        let click_focus = focus.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .w(px(self.width))
            .h(px(metrics::TEXTBOX_HEIGHT))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .px(px(metrics::TEXTBOX_PADDING_X))
            .flex()
            .flex_row()
            .items_center()
            .overflow_hidden()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        click_focus.focus(window, cx);
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let key = ks.key.as_str();
                        // Plain Tab keeps moving focus.
                        if key == "tab" && !ks.modifiers.control && !ks.modifiers.alt {
                            return;
                        }
                        let next = if matches!(key, "escape" | "backspace" | "delete") {
                            Some(String::new())
                        } else {
                            hotkey_name(
                                key,
                                ks.modifiers.control,
                                ks.modifiers.alt,
                                ks.modifiers.shift,
                                ks.modifiers.platform,
                            )
                        };
                        if let Some(next) = next {
                            key_state.borrow_mut().shown = next.clone();
                            notify(&key_entity, cx);
                            if let Some(f) = &key_change {
                                f(next, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(if shown.is_empty() {
                data_label("なし", scheme, scheme.gray_text, disabled)
            } else {
                data_label(&shown, scheme, scheme.window_text, disabled)
            })
            .when(focused, |d| {
                d.child(
                    div()
                        .ml(px(1.0))
                        .w(px(1.0))
                        .h(px(12.0))
                        .bg(scheme.window_text),
                )
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// --------------------------------------------------------------- Animation

const ANIMATION_FRAMES: usize = 8;

#[derive(Default)]
struct AnimationState {
    frame: usize,
    playing: Option<bool>,
    last_prop: bool,
    initialized: bool,
    task: Option<Task<()>>,
}

#[derive(IntoElement)]
pub struct Animation {
    id: ElementId,
    scheme: Scheme,
    playing: bool,
    width: f32,
    height: f32,
    disabled: bool,
}

impl Animation {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            playing: true,
            width: 220.0,
            height: 60.0,
            disabled: false,
        }
    }
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Own pixel artwork: a folder, paper sheets flying to a second
/// folder, and a magnifier sweeping across. 8 frames, drawn in a
/// 176x48 design space and centered.
fn animation_paint(scheme: Scheme, frame: usize, disabled: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = bounds.origin.x + px((((w - 176.0) / 2.0).max(0.0)).floor());
            let oy = bounds.origin.y + px((((h - 48.0) / 2.0).max(0.0)).floor());
            let mut quad = |x: f32, y: f32, qw: f32, qh: f32, color: Rgb| {
                if qw > 0.0 && qh > 0.0 {
                    window.paint_quad(fill(
                        Bounds::new(point(ox + px(x), oy + px(y)), size(px(qw), px(qh))),
                        color,
                    ));
                }
            };
            let folder = if disabled {
                Rgb(0xc0c0c0)
            } else {
                Rgb(0xffd24d)
            };
            let folder_dark = if disabled {
                Rgb(0x808080)
            } else {
                Rgb(0xc89200)
            };
            let outline = if disabled {
                scheme.gray_text
            } else {
                Rgb(0x404040)
            };
            let paper = if disabled {
                Rgb(0xe8e8e8)
            } else {
                Rgb(0xffffff)
            };
            let paper_line = if disabled {
                Rgb(0xb0b0b0)
            } else {
                Rgb(0x8080c0)
            };

            let draw_folder =
                |quad: &mut dyn FnMut(f32, f32, f32, f32, Rgb), x: f32, open: bool| {
                    // Back panel + tab.
                    quad(x + 2.0, 14.0, 14.0, 4.0, folder_dark);
                    quad(x, 17.0, 40.0, 24.0, folder_dark);
                    quad(x + 1.0, 18.0, 38.0, 22.0, folder);
                    if open {
                        // Front flap folded down.
                        quad(x - 2.0, 32.0, 44.0, 10.0, folder);
                        quad(x - 2.0, 32.0, 44.0, 1.0, outline);
                        quad(x - 2.0, 41.0, 44.0, 1.0, folder_dark);
                    } else {
                        quad(x + 1.0, 18.0, 38.0, 1.0, outline);
                    }
                };

            // Flying sheets: three papers on an arc between folders.
            for sheet in 0..3 {
                let phase = (frame + sheet * 3) % ANIMATION_FRAMES;
                let t = phase as f32 / (ANIMATION_FRAMES - 1) as f32;
                // Snap to whole pixels: fractional sheet positions
                // antialiased the paper edges every frame.
                let x = (34.0 + t * 96.0).round();
                let y = (26.0 - (t * std::f32::consts::PI).sin() * 18.0).round();
                quad(x, y, 16.0, 20.0, outline);
                quad(x + 1.0, y + 1.0, 14.0, 18.0, paper);
                for line in 0..4 {
                    quad(x + 3.0, y + 4.0 + line as f32 * 4.0, 10.0, 1.0, paper_line);
                }
                // Folded corner.
                quad(x + 12.0, y + 1.0, 3.0, 3.0, paper_line);
            }
            draw_folder(&mut quad, 6.0, true);
            draw_folder(&mut quad, 130.0, frame >= 6);

            // Magnifier sweeping left to right and back.
            let sweep = if frame < 4 { frame } else { 7 - frame } as f32;
            let mx = 52.0 + sweep * 18.0;
            let my = 30.0;
            let glass = if disabled {
                Rgb(0xd8d8d8)
            } else {
                Rgb(0xcfe8ff)
            };
            // Ring as stacked rows.
            let ring: [(f32, f32, f32); 7] = [
                (4.0, 0.0, 10.0),
                (2.0, 2.0, 14.0),
                (0.0, 4.0, 18.0),
                (0.0, 8.0, 18.0),
                (0.0, 12.0, 18.0),
                (2.0, 14.0, 14.0),
                (4.0, 16.0, 10.0),
            ];
            for (rx, ry, rw) in ring {
                quad(
                    mx + rx,
                    my + ry,
                    rw,
                    if ry == 8.0 { 4.0 } else { 2.0 },
                    outline,
                );
            }
            quad(mx + 3.0, my + 3.0, 12.0, 12.0, glass);
            quad(mx + 5.0, my + 5.0, 4.0, 2.0, paper);
            // Handle.
            for step in 0..7 {
                quad(
                    mx + 15.0 + step as f32,
                    my + 15.0 + step as f32,
                    3.0,
                    3.0,
                    outline,
                );
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

impl RenderOnce for Animation {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<AnimationState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let (frame, playing) = {
            let mut s = state.borrow_mut();
            if !s.initialized || s.last_prop != self.playing {
                s.initialized = true;
                s.last_prop = self.playing;
                s.playing = None;
            }
            (s.frame, s.playing.unwrap_or(self.playing) && !disabled)
        };
        // Frame timer: spawned once, kept in state so dropping the
        // control cancels it. Advances only while playing.
        if state.borrow().task.is_none() {
            let weak = entity.downgrade();
            let task = cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(180))
                        .await;
                    let Some(entity) = weak.upgrade() else {
                        break;
                    };
                    let advanced = cx.update_entity(&entity, |shared, cx| {
                        let mut s = shared.borrow_mut();
                        if s.playing.unwrap_or(s.last_prop) {
                            s.frame = (s.frame + 1) % ANIMATION_FRAMES;
                            drop(s);
                            cx.notify();
                            true
                        } else {
                            false
                        }
                    });
                    let _ = advanced;
                }
            });
            state.borrow_mut().task = Some(task);
        }
        let click_state = state.clone();
        let click_entity = entity.clone();
        let click_focus = focus.clone();
        let key_state = state.clone();
        let key_entity = entity.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .w(px(self.width))
            .h(px(self.height))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .overflow_hidden()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_click(move |_, window, cx| {
                        click_focus.focus(window, cx);
                        {
                            let mut s = click_state.borrow_mut();
                            let now = s.playing.unwrap_or(s.last_prop);
                            s.playing = Some(!now);
                            if now {
                                // Pausing click still steps one frame,
                                // so a paused control can be scrubbed.
                                s.frame = (s.frame + 1) % ANIMATION_FRAMES;
                            }
                        }
                        notify(&click_entity, cx);
                    })
                    .on_key_down(move |event, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                            let mut s = key_state.borrow_mut();
                            let now = s.playing.unwrap_or(s.last_prop);
                            s.playing = Some(!now);
                            drop(s);
                            notify(&key_entity, cx);
                            cx.stop_propagation();
                        }
                    })
            })
            .child(animation_paint(scheme, frame, disabled))
            .when(!playing && !disabled, |d| {
                // Paused marker, bottom-right, like a VCR OSD.
                d.child(
                    div()
                        .absolute()
                        .right(px(4.0))
                        .bottom(px(3.0))
                        .child(Label::new("||", scheme).color(scheme.gray_text)),
                )
            })
            .when(focused, |d| {
                d.child(focus_rect_overlay(2.0, scheme.control_text))
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ---------------------------------------------------------------- MonthCal

#[derive(Default)]
struct CalState {
    cursor: (i32, u32, u32),
    display: (i32, u32),
    last_prop: (i32, u32, u32),
    initialized: bool,
}

/// Shared calendar body. `on_navigate` fires when the cursor moves
/// (arrows / paging), `on_commit` on click / Enter. Standalone
/// MonthCal wires both to on_select; DateTimePicker navigates its
/// pending date and commits (closing) only on click / Enter.
#[allow(clippy::too_many_arguments)]
fn month_cal_element(
    id: ElementId,
    scheme: Scheme,
    date: (i32, u32, u32),
    disabled: bool,
    on_navigate: Option<DateHandler>,
    on_commit: Option<DateHandler>,
    on_escape: Option<crate::common::ClickHandler>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let date = clamp_date(date);
    let (entity, state) = shared::<CalState>(&id, "state", window, cx);
    let focus = focus_handle(&id, window, cx);
    let focused = focus.is_focused(window) && !disabled;
    let (cursor, display) = {
        let mut s = state.borrow_mut();
        if !s.initialized || s.last_prop != date {
            s.initialized = true;
            s.last_prop = date;
            s.cursor = date;
            s.display = (date.0, date.1);
        }
        (s.cursor, s.display)
    };
    let today = today_utc();
    let (year, month) = display;
    let first_cell = add_days((year, month, 1), -(weekday(year, month, 1) as i64));
    let width = metrics::CALENDAR_CELL_W * 7.0 + 8.0;

    let nav_button = |kind: Triangle, delta: i32, name: &'static str| {
        let btn_state = state.clone();
        let btn_entity = entity.clone();
        div()
            .id((id.clone(), name))
            .relative()
            .w(px(16.0))
            .h_full()
            .flex_none()
            .when(!disabled, |d| {
                d.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    {
                        let mut s = btn_state.borrow_mut();
                        let (y, m, _) = add_months((s.display.0, s.display.1, 1), delta);
                        s.display = (y, m);
                    }
                    notify(&btn_entity, cx);
                    cx.stop_propagation();
                })
            })
            .child(tri(kind, scheme.active_caption_text))
    };

    let weekdays = ["日", "月", "火", "水", "木", "金", "土"];
    let weekday_row = div()
        .flex()
        .flex_row()
        .children(weekdays.iter().enumerate().map(|(i, name)| {
            let color = match i {
                0 => Rgb(0xc00000),
                6 => Rgb(0x0000c0),
                _ => scheme.window_text,
            };
            div()
                .w(px(metrics::CALENDAR_CELL_W))
                .h(px(metrics::CALENDAR_CELL_H))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(data_label(name, scheme, color, disabled))
                .into_any_element()
        }));

    let mut weeks: Vec<AnyElement> = Vec::new();
    for week in 0..6 {
        let mut cells: Vec<AnyElement> = Vec::new();
        for dow in 0..7 {
            let cell_date = add_days(first_cell, (week * 7 + dow) as i64);
            let in_month = cell_date.0 == year && cell_date.1 == month;
            let is_cursor = cell_date == cursor && !disabled;
            let is_today = cell_date == today;
            let text_color = if is_cursor {
                scheme.highlight_text
            } else if !in_month {
                scheme.gray_text
            } else if dow == 0 {
                Rgb(0xc00000)
            } else if dow == 6 {
                Rgb(0x0000c0)
            } else {
                scheme.window_text
            };
            let click_state = state.clone();
            let click_entity = entity.clone();
            let click_focus = focus.clone();
            let click_commit = on_commit.clone();
            cells.push(
                div()
                    .id((id.clone(), format!("day-{}-{}", week, dow)))
                    .relative()
                    .w(px(metrics::CALENDAR_CELL_W))
                    .h(px(metrics::CALENDAR_CELL_H))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_cursor, |d| d.bg(scheme.highlight))
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            click_focus.focus(window, cx);
                            {
                                let mut s = click_state.borrow_mut();
                                s.cursor = cell_date;
                                s.display = (cell_date.0, cell_date.1);
                                s.last_prop = cell_date;
                            }
                            notify(&click_entity, cx);
                            if let Some(f) = &click_commit {
                                f(cell_date, window, cx);
                            }
                        })
                    })
                    .child(data_label(
                        &cell_date.2.to_string(),
                        scheme,
                        text_color,
                        disabled,
                    ))
                    .when(is_today && !disabled, |d| {
                        d.child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    // Red ellipse-ish outline around today.
                                    let ox = bounds.origin.x;
                                    let oy = bounds.origin.y;
                                    let red = Rgb(0xc00000);
                                    let mut quad = |x: f32, y: f32, w: f32| {
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                point(ox + px(x), oy + px(y)),
                                                size(px(w), px(1.0)),
                                            ),
                                            red,
                                        ));
                                    };
                                    // Continuous ellipse outline (the
                                    // old one had gaps down both sides).
                                    quad(7.0, 1.0, 10.0);
                                    quad(5.0, 2.0, 2.0);
                                    quad(17.0, 2.0, 2.0);
                                    for y in 3..13 {
                                        quad(4.0, y as f32, 1.0);
                                        quad(19.0, y as f32, 1.0);
                                    }
                                    quad(5.0, 13.0, 2.0);
                                    quad(17.0, 13.0, 2.0);
                                    quad(7.0, 14.0, 10.0);
                                },
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                        )
                    })
                    .when(is_cursor && focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                    })
                    .into_any_element(),
            );
        }
        weeks.push(div().flex().flex_row().children(cells).into_any_element());
    }

    let key_state = state.clone();
    let key_entity = entity.clone();
    let key_navigate = on_navigate;
    let key_commit = on_commit;
    let key_escape = on_escape;
    base_font(scheme)
        .id(id.clone())
        .relative()
        .w(px(width))
        .bg(if disabled {
            scheme.control
        } else {
            scheme.window
        })
        .p(px(4.0))
        .flex()
        .flex_col()
        .when(!disabled, |d| {
            d.track_focus(&focus.tab_index(0).tab_stop(true))
                .on_key_down(move |event, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if key == "escape" {
                        if let Some(f) = &key_escape {
                            f(window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    if matches!(key, "enter" | "space") {
                        let cursor = key_state.borrow().cursor;
                        if let Some(f) = &key_commit {
                            f(cursor, window, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    let next = {
                        let s = key_state.borrow();
                        match key {
                            "left" => Some(add_days(s.cursor, -1)),
                            "right" => Some(add_days(s.cursor, 1)),
                            "up" => Some(add_days(s.cursor, -7)),
                            "down" => Some(add_days(s.cursor, 7)),
                            "pageup" => Some(add_months(s.cursor, -1)),
                            "pagedown" => Some(add_months(s.cursor, 1)),
                            "home" => Some((s.cursor.0, s.cursor.1, 1)),
                            "end" => Some((
                                s.cursor.0,
                                s.cursor.1,
                                days_in_month(s.cursor.0, s.cursor.1),
                            )),
                            _ => None,
                        }
                    };
                    if let Some(next) = next {
                        {
                            let mut s = key_state.borrow_mut();
                            s.cursor = next;
                            s.display = (next.0, next.1);
                            s.last_prop = next;
                        }
                        notify(&key_entity, cx);
                        if let Some(f) = &key_navigate {
                            f(next, window, cx);
                        }
                        cx.stop_propagation();
                    }
                })
        })
        .child(
            div()
                .h(px(metrics::CALENDAR_HEADER_HEIGHT))
                .bg(scheme.active_caption)
                .flex()
                .flex_row()
                .items_center()
                .child(nav_button(Triangle::Left, -1, "prev"))
                .child(
                    div().flex_1().flex().justify_center().child(
                        Label::new(format!("{}年{}月", year, month), scheme)
                            .color(scheme.active_caption_text)
                            .bold(true),
                    ),
                )
                .child(nav_button(Triangle::Right, 1, "next")),
        )
        .child(weekday_row)
        .child(
            div()
                .relative()
                .h(px(2.0))
                .mx(px(2.0))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(1.0))
                        .bg(scheme.control_dark),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left_0()
                        .w_full()
                        .h(px(1.0))
                        .bg(scheme.control_light_light),
                ),
        )
        .children(weeks)
        .child(
            div()
                .h(px(metrics::CALENDAR_CELL_H))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .pl(px(4.0))
                .child(
                    div().relative().w(px(14.0)).h(px(12.0)).flex_none().child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let ox = bounds.origin.x;
                                let oy = bounds.origin.y;
                                let red = Rgb(0xc00000);
                                let mut quad = |x: f32, y: f32, w: f32| {
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(ox + px(x), oy + px(y)),
                                            size(px(w), px(1.0)),
                                        ),
                                        red,
                                    ));
                                };
                                quad(4.0, 0.0, 6.0);
                                quad(2.0, 1.0, 2.0);
                                quad(10.0, 1.0, 2.0);
                                quad(1.0, 3.0, 1.0);
                                quad(12.0, 3.0, 1.0);
                                quad(1.0, 8.0, 1.0);
                                quad(12.0, 8.0, 1.0);
                                quad(2.0, 10.0, 2.0);
                                quad(10.0, 10.0, 2.0);
                                quad(4.0, 11.0, 6.0);
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    ),
                )
                .child(data_label(
                    &format!("今日: {}", format_date(today)),
                    scheme,
                    scheme.window_text,
                    disabled,
                )),
        )
        .child(bevel_overlay(BevelStyle::Sunken, scheme))
        .into_any_element()
}

#[derive(IntoElement)]
pub struct MonthCal {
    id: ElementId,
    scheme: Scheme,
    date: (i32, u32, u32),
    disabled: bool,
    on_select: Option<DateHandler>,
}

impl MonthCal {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            date: (1998, 1, 1),
            disabled: false,
            on_select: None,
        }
    }
    pub fn date(mut self, date: (i32, u32, u32)) -> Self {
        self.date = date;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_select(
        mut self,
        f: impl Fn((i32, u32, u32), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for MonthCal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        month_cal_element(
            self.id,
            self.scheme,
            self.date,
            self.disabled,
            self.on_select.clone(),
            self.on_select,
            None,
            window,
            cx,
        )
    }
}

// ---------------------------------------------------------- DateTimePicker

#[derive(Default)]
struct DateTimeState {
    open: bool,
    shown: (i32, u32, u32),
    last_prop: (i32, u32, u32),
    initialized: bool,
}

#[derive(IntoElement)]
pub struct DateTimePicker {
    id: ElementId,
    scheme: Scheme,
    date: (i32, u32, u32),
    width: f32,
    disabled: bool,
    on_change: Option<DateHandler>,
}

impl DateTimePicker {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            date: (1998, 1, 1),
            width: 140.0,
            disabled: false,
            on_change: None,
        }
    }
    pub fn date(mut self, date: (i32, u32, u32)) -> Self {
        self.date = date;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(
        mut self,
        f: impl Fn((i32, u32, u32), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for DateTimePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let date = clamp_date(self.date);
        let (entity, state) = shared::<DateTimeState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let cal_id: ElementId = (self.id.clone(), "cal").into();
        let cal_focus = focus_handle(&cal_id, window, cx);
        let (open, shown) = {
            let mut s = state.borrow_mut();
            if !s.initialized || (s.last_prop != date && !s.open) {
                s.initialized = true;
                s.last_prop = date;
                s.shown = date;
            }
            (s.open, s.shown)
        };
        let on_change = self.on_change;

        let toggle_state = state.clone();
        let toggle_entity = entity.clone();
        let toggle_focus = focus.clone();
        let toggle_cal_focus = cal_focus.clone();
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_cal_focus = cal_focus.clone();
        let key_change = on_change.clone();
        let field_focus = focus.clone();

        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .w(px(self.width))
            .h(px(metrics::TEXTBOX_HEIGHT))
            .flex()
            .flex_row()
            .when(!disabled, |d| {
                d.track_focus(&focus.clone().tab_index(0).tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let is_open = key_state.borrow().open;
                        let mut emit: Option<(i32, u32, u32)> = None;
                        let handled = match ks.key.as_str() {
                            "escape" if is_open => {
                                let mut s = key_state.borrow_mut();
                                s.open = false;
                                s.shown = s.last_prop;
                                true
                            }
                            "f4" | "space" | "enter" => {
                                let mut s = key_state.borrow_mut();
                                s.open = !s.open;
                                if s.open {
                                    s.shown = s.last_prop;
                                    drop(s);
                                    key_cal_focus.focus(window, cx);
                                }
                                true
                            }
                            "down" if ks.modifiers.alt => {
                                let mut s = key_state.borrow_mut();
                                s.open = true;
                                s.shown = s.last_prop;
                                drop(s);
                                key_cal_focus.focus(window, cx);
                                true
                            }
                            "down" if !is_open => {
                                emit = Some(add_days(date, 1));
                                true
                            }
                            "up" if !is_open => {
                                emit = Some(add_days(date, -1));
                                true
                            }
                            "right" if !is_open => {
                                emit = Some(add_days(date, 1));
                                true
                            }
                            "left" if !is_open => {
                                emit = Some(add_days(date, -1));
                                true
                            }
                            "pagedown" if !is_open => {
                                emit = Some(add_months(date, 1));
                                true
                            }
                            "pageup" if !is_open => {
                                emit = Some(add_months(date, -1));
                                true
                            }
                            _ => false,
                        };
                        if handled {
                            notify(&key_entity, cx);
                            if let (Some(next), Some(f)) = (emit, &key_change) {
                                f(next, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .bg(if disabled {
                        scheme.control
                    } else {
                        scheme.window
                    })
                    .px(px(metrics::TEXTBOX_PADDING_X))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            field_focus.focus(window, cx);
                        })
                    })
                    .child(data_label(
                        &format_date(shown),
                        scheme,
                        scheme.window_text,
                        disabled,
                    ))
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                arrow_face(
                    (self.id.clone(), "button").into(),
                    scheme,
                    Triangle::Down,
                    open,
                    disabled,
                )
                .w(px(metrics::COMBO_BUTTON_WIDTH))
                .h_full()
                .flex_none()
                .when(!disabled, |d| {
                    d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        toggle_focus.focus(window, cx);
                        let now_open = {
                            let mut s = toggle_state.borrow_mut();
                            s.open = !s.open;
                            s.shown = s.last_prop;
                            s.open
                        };
                        notify(&toggle_entity, cx);
                        if now_open {
                            toggle_cal_focus.focus(window, cx);
                        }
                    })
                }),
            );

        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::TopLeft);
        if open && !disabled {
            let nav_state = state.clone();
            let nav_entity = entity.clone();
            let commit_state = state.clone();
            let commit_entity = entity.clone();
            let commit_focus = focus.clone();
            let commit_change = on_change.clone();
            let escape_state = state.clone();
            let escape_entity = entity.clone();
            let escape_focus = focus.clone();
            let out_state = state.clone();
            let out_entity = entity.clone();
            let calendar = month_cal_element(
                cal_id,
                scheme,
                shown,
                false,
                Some(Rc::new(move |next, _, cx| {
                    nav_state.borrow_mut().shown = next;
                    notify(&nav_entity, cx);
                })),
                Some(Rc::new(move |next, window, cx| {
                    {
                        let mut s = commit_state.borrow_mut();
                        s.open = false;
                        s.shown = next;
                        s.last_prop = next;
                    }
                    notify(&commit_entity, cx);
                    commit_focus.focus(window, cx);
                    if let Some(f) = &commit_change {
                        f(next, window, cx);
                    }
                })),
                Some(Rc::new(move |window, cx| {
                    {
                        let mut s = escape_state.borrow_mut();
                        s.open = false;
                        s.shown = s.last_prop;
                    }
                    notify(&escape_entity, cx);
                    escape_focus.focus(window, cx);
                })),
                window,
                cx,
            );
            popup = popup.content(
                div()
                    .id((self.id.clone(), "dropdown"))
                    .relative()
                    .bg(scheme.control)
                    .p(px(2.0))
                    .on_mouse_down_out(move |_, _, cx| {
                        {
                            let mut s = out_state.borrow_mut();
                            s.open = false;
                            s.shown = s.last_prop;
                        }
                        notify(&out_entity, cx);
                        cx.stop_propagation();
                    })
                    .child(calendar)
                    .child(bevel_overlay(BevelStyle::Raised, scheme)),
            );
        }
        popup
    }
}

// --------------------------------------------------------------- IPAddress

#[derive(Default)]
struct IpState {
    fields: [String; 4],
    active: usize,
    fresh: bool,
    last_prop: [u8; 4],
    initialized: bool,
}

impl IpState {
    fn values(&self) -> [u8; 4] {
        let mut out = [0u8; 4];
        for (i, field) in self.fields.iter().enumerate() {
            out[i] = field.parse::<u32>().unwrap_or(0).min(255) as u8;
        }
        out
    }
}

#[derive(IntoElement)]
pub struct IPAddress {
    id: ElementId,
    scheme: Scheme,
    value: [u8; 4],
    disabled: bool,
    on_change: Option<IpHandler>,
}

impl IPAddress {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: [0, 0, 0, 0],
            disabled: false,
            on_change: None,
        }
    }
    pub fn value(mut self, value: [u8; 4]) -> Self {
        self.value = value;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, f: impl Fn([u8; 4], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for IPAddress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<IpState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let (fields, active) = {
            let mut s = state.borrow_mut();
            if !s.initialized {
                s.initialized = true;
                s.last_prop = self.value;
                s.fields = self.value.map(|v| v.to_string());
            } else if s.last_prop != self.value {
                // External change (not our own echo): adopt it.
                if s.values() != self.value {
                    s.fields = self.value.map(|v| v.to_string());
                }
                s.last_prop = self.value;
            }
            (s.fields.clone(), s.active)
        };
        let on_change = self.on_change;
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_change = on_change.clone();

        let mut parts: Vec<AnyElement> = Vec::new();
        for (i, field) in fields.iter().enumerate() {
            if i > 0 {
                parts.push(
                    div()
                        .w(px(6.0))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(data_label(".", scheme, scheme.window_text, disabled))
                        .into_any_element(),
                );
            }
            let is_active = focused && active == i;
            let click_state = state.clone();
            let click_entity = entity.clone();
            let click_focus = focus.clone();
            parts.push(
                div()
                    .id((self.id.clone(), format!("field-{i}")))
                    .w(px(metrics::IP_FIELD_WIDTH))
                    .h_full()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_active, |d| d.bg(scheme.highlight))
                    .when(!disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            click_focus.focus(window, cx);
                            {
                                let mut s = click_state.borrow_mut();
                                s.active = i;
                                s.fresh = true;
                            }
                            notify(&click_entity, cx);
                        })
                    })
                    .child(data_label(
                        field,
                        scheme,
                        if is_active {
                            scheme.highlight_text
                        } else {
                            scheme.window_text
                        },
                        disabled,
                    ))
                    .into_any_element(),
            );
        }

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .w(px(metrics::IP_FIELD_WIDTH * 4.0 + 18.0 + 4.0))
            .h(px(metrics::TEXTBOX_HEIGHT))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .px(px(2.0))
            .flex()
            .flex_row()
            .items_center()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let key = ks.key.as_str();
                        let mut handled = true;
                        let mut emit = false;
                        {
                            let mut s = key_state.borrow_mut();
                            let active = s.active;
                            match key {
                                "tab" => {
                                    if ks.modifiers.shift {
                                        if active > 0 {
                                            s.active -= 1;
                                            s.fresh = true;
                                        } else {
                                            handled = false;
                                        }
                                    } else if active < 3 {
                                        s.active += 1;
                                        s.fresh = true;
                                    } else {
                                        handled = false;
                                    }
                                }
                                "." | "space" => {
                                    if active < 3 {
                                        s.active += 1;
                                        s.fresh = true;
                                    }
                                }
                                "right" => {
                                    if active < 3 {
                                        s.active += 1;
                                        s.fresh = true;
                                    }
                                }
                                "left" => {
                                    if active > 0 {
                                        s.active -= 1;
                                        s.fresh = true;
                                    }
                                }
                                "home" => {
                                    s.active = 0;
                                    s.fresh = true;
                                }
                                "end" => {
                                    s.active = 3;
                                    s.fresh = true;
                                }
                                "up" | "down" => {
                                    let current = s.fields[active].parse::<i32>().unwrap_or(0);
                                    let next = if key == "up" {
                                        (current + 1).min(255)
                                    } else {
                                        (current - 1).max(0)
                                    };
                                    s.fields[active] = next.to_string();
                                    s.fresh = true;
                                    emit = true;
                                }
                                "backspace" => {
                                    if s.fresh {
                                        s.fields[active] = String::new();
                                        s.fresh = false;
                                    } else if s.fields[active].pop().is_none() && active > 0 {
                                        s.active -= 1;
                                        s.fresh = true;
                                    }
                                    emit = true;
                                }
                                "delete" => {
                                    s.fields[active] = String::new();
                                    s.fresh = false;
                                    emit = true;
                                }
                                _ => {
                                    let mut chars = key.chars();
                                    match (chars.next(), chars.next()) {
                                        (Some(ch), None) if ch.is_ascii_digit() => {
                                            let mut text = if s.fresh {
                                                String::new()
                                            } else {
                                                s.fields[active].clone()
                                            };
                                            if text.len() < 3 {
                                                text.push(ch);
                                            }
                                            // Clamp to 255 like the real control.
                                            if let Ok(parsed) = text.parse::<u32>()
                                                && parsed > 255
                                            {
                                                text = "255".to_string();
                                            }
                                            let full = text.len() >= 3;
                                            s.fields[active] = text;
                                            s.fresh = false;
                                            emit = true;
                                            if full && active < 3 {
                                                s.active += 1;
                                                s.fresh = true;
                                            }
                                        }
                                        _ => handled = false,
                                    }
                                }
                            }
                        }
                        if handled {
                            notify(&key_entity, cx);
                            if emit && let Some(f) = &key_change {
                                f(key_state.borrow().values(), window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .children(parts)
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ------------------------------------------------------------------- Pager

#[derive(Default)]
struct PagerState {
    offset: f32,
    content: f32,
    viewport: f32,
    pressed: Option<usize>,
}

/// Pager: arrow buttons at both ends scroll the child strip.
#[derive(IntoElement)]
pub struct Pager {
    id: ElementId,
    scheme: Scheme,
    vertical: bool,
    disabled: bool,
    children: Vec<AnyElement>,
}

impl Pager {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            vertical: false,
            disabled: false,
            children: Vec::new(),
        }
    }
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for Pager {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Pager {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let vertical = self.vertical;
        let disabled = self.disabled;
        let (entity, state) = shared::<PagerState>(&self.id, "state", window, cx);
        let (offset, content, viewport, pressed) = {
            let s = state.borrow();
            (s.offset, s.content, s.viewport, s.pressed)
        };
        let max_offset = (content - viewport).max(0.0);
        let offset = offset.min(max_offset);
        let step = if viewport > 0.0 { viewport * 0.8 } else { 64.0 };

        let button = |index: usize, kind: Triangle, delta: f32, name: &'static str| {
            let at_end = if delta < 0.0 {
                offset <= 0.0
            } else {
                offset >= max_offset
            };
            let btn_disabled = disabled || at_end;
            let down_state = state.clone();
            let down_entity = entity.clone();
            let up_state = state.clone();
            let up_entity = entity.clone();
            let out_state = state.clone();
            let out_entity = entity.clone();
            arrow_face(
                (self.id.clone(), name).into(),
                scheme,
                kind,
                pressed == Some(index),
                btn_disabled,
            )
            .when(vertical, |d| d.w_full().h(px(metrics::PAGER_BUTTON_WIDTH)))
            .when(!vertical, |d| d.h_full().w(px(metrics::PAGER_BUTTON_WIDTH)))
            .flex_none()
            .when(!btn_disabled, |d| {
                d.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    {
                        let mut s = down_state.borrow_mut();
                        s.pressed = Some(index);
                        let max = (s.content - s.viewport).max(0.0);
                        s.offset = (s.offset + delta * step).clamp(0.0, max);
                    }
                    notify(&down_entity, cx);
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    up_state.borrow_mut().pressed = None;
                    notify(&up_entity, cx);
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    let mut s = out_state.borrow_mut();
                    if s.pressed.is_some() {
                        s.pressed = None;
                        drop(s);
                        notify(&out_entity, cx);
                    }
                })
            })
        };

        let viewport_state = state.clone();
        let viewport_entity = entity.clone();
        let content_state = state.clone();
        let content_entity = entity.clone();
        let wheel_state = state.clone();
        let wheel_entity = entity.clone();
        let (first, second) = if vertical {
            (Triangle::Up, Triangle::Down)
        } else {
            (Triangle::Left, Triangle::Right)
        };
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .bg(scheme.control)
            .flex()
            .when(vertical, |d| d.flex_col().h_full())
            .when(!vertical, |d| d.flex_row().w_full())
            .child(button(0, first, -1.0, "prev"))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .overflow_hidden()
                    .when(!disabled, |d| {
                        d.on_scroll(move |event, _, cx| {
                            let delta = wheel_rows(event.delta, 16.0) as f32 * 16.0;
                            if delta != 0.0 {
                                let mut s = wheel_state.borrow_mut();
                                let max = (s.content - s.viewport).max(0.0);
                                let next = (s.offset + delta).clamp(0.0, max);
                                if next != s.offset {
                                    s.offset = next;
                                    drop(s);
                                    notify(&wheel_entity, cx);
                                }
                                cx.stop_propagation();
                            }
                        })
                    })
                    .child(
                        div()
                            .relative()
                            .flex()
                            .when(vertical, |d| d.flex_col().mt(px(-offset)))
                            .when(!vertical, |d| d.flex_row().ml(px(-offset)))
                            .children(self.children)
                            .child(
                                canvas(
                                    move |bounds, _, cx| {
                                        let len = if vertical {
                                            f32::from(bounds.size.height)
                                        } else {
                                            f32::from(bounds.size.width)
                                        };
                                        let mut s = content_state.borrow_mut();
                                        if (s.content - len).abs() > 0.5 {
                                            s.content = len;
                                            drop(s);
                                            notify(&content_entity, cx);
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full(),
                            ),
                    )
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                let len = if vertical {
                                    f32::from(bounds.size.height)
                                } else {
                                    f32::from(bounds.size.width)
                                };
                                let mut s = viewport_state.borrow_mut();
                                if (s.viewport - len).abs() > 0.5 {
                                    s.viewport = len;
                                    drop(s);
                                    notify(&viewport_entity, cx);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    ),
            )
            .child(button(1, second, 1.0, "next"))
    }
}

// -------------------------------------------------------------- ComboBoxEx

#[derive(Default)]
struct ComboExState {
    open: bool,
    highlight: usize,
    measured_width: f32,
}

/// ComboBox with a 16px icon in the field and in every dropdown row.
/// Keyboard / Esc / outside-click behavior matches ComboBox. With
/// [`ComboBoxEx::editable`] the field is a real text input (the
/// Explorer address bar); `width(0.0)` stretches to the container.
#[derive(IntoElement)]
pub struct ComboBoxEx {
    id: ElementId,
    scheme: Scheme,
    items: Vec<(String, IconKind)>,
    selected: usize,
    width: f32,
    disabled: bool,
    on_select: Option<crate::common::SelectHandler>,
    input: Option<Entity<InputState>>,
}

impl ComboBoxEx {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            selected: 0,
            width: 180.0,
            disabled: false,
            on_select: None,
            input: None,
        }
    }
    /// Editable field backed by this input state; typing and Enter
    /// are the application's (subscribe to the state), the dropdown
    /// still reports through `on_select`.
    pub fn editable(mut self, input: Entity<InputState>) -> Self {
        self.input = Some(input);
        self
    }
    pub fn items(mut self, items: Vec<(String, IconKind)>) -> Self {
        self.items = items;
        self
    }
    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ComboBoxEx {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let (entity, state) = shared::<ComboExState>(&self.id, "state", window, cx);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let (open, highlight, measured_width) = {
            let s = state.borrow();
            (s.open && !disabled, s.highlight, s.measured_width)
        };
        let editable = self.input.is_some();
        let field_width = if self.width > 0.0 {
            self.width
        } else if measured_width > 0.0 {
            measured_width
        } else {
            320.0
        };
        let selected = self.selected.min(self.items.len().saturating_sub(1));
        let current = self.items.get(selected).cloned();
        let total = self.items.len();
        let on_select = self.on_select;

        let toggle_state = state.clone();
        let toggle_entity = entity.clone();
        let toggle_focus = focus.clone();
        let key_state = state.clone();
        let key_entity = entity.clone();
        let key_select = on_select.clone();

        let bounds_state = state.clone();
        let bounds_entity = entity.clone();
        let button_toggle_state = state.clone();
        let button_toggle_entity = entity.clone();
        let button_focus = focus.clone();
        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .when(self.width > 0.0, |d| d.w(px(self.width)))
            .when(self.width <= 0.0, |d| d.flex_1())
            .h(px(metrics::COMBO_HEIGHT))
            .flex()
            .flex_row()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    // Mouse-down, not click, for the same reason as
                    // ComboBox: Enter/Space must not reopen the list.
                    // Editable: the field belongs to the text input,
                    // only the arrow button toggles (below).
                    .when(!editable, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            toggle_focus.focus(window, cx);
                            {
                                let mut s = toggle_state.borrow_mut();
                                s.open = !s.open;
                                if s.open {
                                    s.highlight = selected;
                                }
                            }
                            notify(&toggle_entity, cx);
                        })
                    })
                    .on_key_down(move |event, window, cx| {
                        if total == 0 {
                            return;
                        }
                        let ks = &event.keystroke;
                        let (is_open, hl) = {
                            let s = key_state.borrow();
                            (s.open, s.highlight)
                        };
                        let set = |open: bool, highlight: usize, cx: &mut App| {
                            {
                                let mut s = key_state.borrow_mut();
                                s.open = open;
                                s.highlight = highlight;
                            }
                            notify(&key_entity, cx);
                        };
                        match ks.key.as_str() {
                            "escape" if is_open => {
                                set(false, selected, cx);
                                cx.stop_propagation();
                            }
                            "enter" | "space" if !is_open && !editable => {
                                set(true, selected, cx);
                                cx.stop_propagation();
                            }
                            // Editable + closed: Enter/Space belong
                            // to the text input (address navigation).
                            "enter" | "space" if is_open => {
                                set(false, hl, cx);
                                if let Some(f) = &key_select {
                                    f(hl, window, cx);
                                }
                                cx.stop_propagation();
                            }
                            "f4" => {
                                set(!is_open, selected, cx);
                                cx.stop_propagation();
                            }
                            "down" if ks.modifiers.alt => {
                                set(true, selected, cx);
                                cx.stop_propagation();
                            }
                            "down" | "up" if is_open || !editable => {
                                let dir: isize = if ks.key == "down" { 1 } else { -1 };
                                if is_open {
                                    let next =
                                        (hl as isize + dir).clamp(0, total as isize - 1) as usize;
                                    set(true, next, cx);
                                } else {
                                    let next = (selected as isize + dir)
                                        .clamp(0, total as isize - 1)
                                        as usize;
                                    if next != selected
                                        && let Some(f) = &key_select
                                    {
                                        f(next, window, cx);
                                    }
                                }
                                cx.stop_propagation();
                            }
                            "home" if is_open => {
                                set(true, 0, cx);
                                cx.stop_propagation();
                            }
                            "end" if is_open => {
                                set(true, total - 1, cx);
                                cx.stop_propagation();
                            }
                            _ => {}
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .bg(if disabled {
                        scheme.control
                    } else if focused && !open {
                        scheme.highlight
                    } else {
                        scheme.window
                    })
                    .px(px(2.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .when_some(current.clone(), |d, (label, kind)| {
                        d.child(
                            div()
                                .w(px(metrics::ICON_SMALL))
                                .h(px(metrics::ICON_SMALL))
                                .flex_none()
                                .mr(px(3.0))
                                .child(icon(kind, metrics::ICON_SMALL, scheme, disabled)),
                        )
                        .when(!editable, |d| {
                            d.child(data_label(
                                &label,
                                scheme,
                                if focused && !open {
                                    scheme.highlight_text
                                } else {
                                    scheme.window_text
                                },
                                disabled,
                            ))
                        })
                    })
                    .when_some(self.input.clone(), |d, input| {
                        d.child(div().flex_1().h_full().child(Input::new(&input)))
                    })
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                div()
                    .id((self.id.clone(), "button-wrap"))
                    .flex_none()
                    .when(editable && !disabled, |d| {
                        d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            button_focus.focus(window, cx);
                            {
                                let mut s = button_toggle_state.borrow_mut();
                                s.open = !s.open;
                                if s.open {
                                    s.highlight = selected;
                                }
                            }
                            notify(&button_toggle_entity, cx);
                            cx.stop_propagation();
                        })
                    })
                    .child(
                        arrow_face(
                            (self.id.clone(), "button").into(),
                            scheme,
                            Triangle::Down,
                            open,
                            disabled,
                        )
                        .w(px(metrics::COMBO_BUTTON_WIDTH))
                        .h(px(metrics::COMBO_HEIGHT))
                        .flex_none(),
                    ),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let width = f32::from(bounds.size.width);
                        let mut s = bounds_state.borrow_mut();
                        if (s.measured_width - width).abs() > 0.5 {
                            s.measured_width = width;
                            drop(s);
                            notify(&bounds_entity, cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );

        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::TopLeft);
        if open {
            const VISIBLE: usize = 9;
            let start = if total > VISIBLE {
                highlight.saturating_sub(4).min(total - VISIBLE)
            } else {
                0
            };
            let rows: Vec<AnyElement> = self
                .items
                .into_iter()
                .enumerate()
                .skip(start)
                .take(VISIBLE)
                .map(|(i, (label, kind))| {
                    let is_highlighted = i == highlight;
                    let handler = on_select.clone();
                    let close_state = state.clone();
                    let close_entity = entity.clone();
                    let hover_state = state.clone();
                    let hover_entity = entity.clone();
                    div()
                        .id((self.id.clone(), format!("item-{i}")))
                        .h(px(metrics::LISTVIEW_SMALL_ROW_HEIGHT))
                        .px(px(2.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .when(is_highlighted, |d| d.bg(scheme.highlight))
                        .on_hover(move |hovered, _, cx| {
                            if *hovered {
                                let mut s = hover_state.borrow_mut();
                                if s.highlight != i {
                                    s.highlight = i;
                                    drop(s);
                                    notify(&hover_entity, cx);
                                }
                            }
                        })
                        .on_click(move |_, window, cx| {
                            {
                                let mut s = close_state.borrow_mut();
                                s.open = false;
                                s.highlight = i;
                            }
                            notify(&close_entity, cx);
                            if let Some(f) = &handler {
                                f(i, window, cx);
                            }
                        })
                        .child(
                            div()
                                .w(px(metrics::ICON_SMALL))
                                .h(px(metrics::ICON_SMALL))
                                .flex_none()
                                .mr(px(3.0))
                                .child(icon(kind, metrics::ICON_SMALL, scheme, false)),
                        )
                        .child(data_label(
                            &label,
                            scheme,
                            if is_highlighted {
                                scheme.highlight_text
                            } else {
                                scheme.window_text
                            },
                            false,
                        ))
                        .into_any_element()
                })
                .collect();
            let out_state = state.clone();
            let out_entity = entity.clone();
            popup = popup.content(
                base_font(scheme)
                    .id((self.id.clone(), "dropdown"))
                    .relative()
                    .w(px(field_width))
                    .bg(scheme.window)
                    .p(px(metrics::LIST_PADDING))
                    .flex()
                    .flex_row()
                    .on_mouse_down_out(move |_, _, cx| {
                        out_state.borrow_mut().open = false;
                        notify(&out_entity, cx);
                        cx.stop_propagation();
                    })
                    .child(div().flex_1().flex().flex_col().children(rows))
                    .when(total > VISIBLE, |d| {
                        d.child(
                            ScrollBar::new((self.id.clone(), "scroll"), scheme)
                                .vertical(true)
                                .value(start as f32 / (total - VISIBLE) as f32)
                                .thumb_fraction(VISIBLE as f32 / total as f32),
                        )
                    })
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            );
        }
        popup
    }
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_years() {
        assert!(is_leap(2000));
        assert!(!is_leap(1900));
        assert!(is_leap(2024));
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(1998, 12), 31);
        assert_eq!(days_in_month(1998, 4), 30);
    }

    #[test]
    fn civil_roundtrip() {
        for date in [
            (1970, 1, 1),
            (1998, 12, 24),
            (2000, 2, 29),
            (1900, 3, 1),
            (2026, 12, 24),
            (1601, 1, 1),
        ] {
            assert_eq!(
                civil_from_days(days_from_civil(date.0, date.1, date.2)),
                date
            );
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
    }

    #[test]
    fn weekdays() {
        assert_eq!(weekday(1970, 1, 1), 4); // Thursday
        assert_eq!(weekday(1998, 12, 24), 4); // Thursday
        assert_eq!(weekday(2000, 1, 1), 6); // Saturday
        assert_eq!(weekday(2026, 12, 24), 4); // Thursday
    }

    #[test]
    fn add_days_crosses_months_and_years() {
        assert_eq!(add_days((1998, 12, 31), 1), (1999, 1, 1));
        assert_eq!(add_days((2000, 2, 28), 1), (2000, 2, 29));
        assert_eq!(add_days((1900, 2, 28), 1), (1900, 3, 1));
        assert_eq!(add_days((1999, 1, 1), -1), (1998, 12, 31));
        assert_eq!(add_days((1998, 12, 24), 7), (1998, 12, 31));
    }

    #[test]
    fn add_months_clamps_day() {
        assert_eq!(add_months((1998, 1, 31), 1), (1998, 2, 28));
        assert_eq!(add_months((2000, 1, 31), 1), (2000, 2, 29));
        assert_eq!(add_months((1998, 12, 15), 1), (1999, 1, 15));
        assert_eq!(add_months((1999, 1, 15), -1), (1998, 12, 15));
        assert_eq!(add_months((1998, 6, 15), -6), (1997, 12, 15));
    }

    #[test]
    fn track_snapping() {
        assert_eq!(snap_track(0.0, 11), 0.0);
        assert_eq!(snap_track(1.0, 11), 1.0);
        assert_eq!(snap_track(0.26, 11), 0.3);
        assert_eq!(snap_track(0.5, 0), 0.5);
        assert_eq!(snap_track(1.5, 0), 1.0);
    }

    #[test]
    fn hotkey_names() {
        assert_eq!(
            hotkey_name("k", true, true, false, false).as_deref(),
            Some("Ctrl+Alt+K")
        );
        assert_eq!(
            hotkey_name("k", false, false, false, false).as_deref(),
            Some("Ctrl+Alt+K")
        );
        assert_eq!(
            hotkey_name("f5", false, false, false, false).as_deref(),
            Some("F5")
        );
        assert_eq!(
            hotkey_name("space", true, false, true, false).as_deref(),
            Some("Ctrl+Shift+Space")
        );
        assert_eq!(hotkey_name("control", true, false, false, false), None);
        assert_eq!(hotkey_name("escape", false, false, false, false), None);
    }
}
