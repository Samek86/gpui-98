//! The Win98 shell pieces (`shell` feature): MDI client/children, desktop
//! icons, taskbar with tray, and the start menu. All are `RenderOnce`
//! builders; transient state (drag offsets, menu highlight) lives in
//! keyed element state and results leave through callbacks. Giving
//! [`Taskbar`] start-menu items makes it own the menu: the start
//! button toggles it, it renders above the taskbar, and Esc / outside
//! click close it. [`StartMenu`] also remains usable standalone.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Entity, FontWeight, IntoElement, MouseButton,
    ParentElement, Pixels, Point, RenderOnce, Styled, Window, canvas, div, fill, linear_gradient,
    point, px, relative, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::access_key;
use crate::bevel::{BevelStyle, bevel_overlay, focus_rect_overlay};
use crate::common::StringHandler;
use crate::common::{ClickHandler, SelectHandler, base_font, focus_handle};
use crate::icon::{IconKind, icon};
use crate::label::Label;
use crate::metrics;
use crate::theme::{Rgb, Scheme};

fn update<T: 'static>(state: &Entity<T>, cx: &mut App, f: impl FnOnce(&mut T)) {
    state.update(cx, |s, cx| {
        f(s);
        cx.notify();
    });
}

// --------------------------------------------------------------------- MDI

/// Sunken app-workspace area that hosts `MdiChild` windows.
#[derive(IntoElement)]
pub struct MdiClient {
    id: ElementId,
    scheme: Scheme,
    children: Vec<AnyElement>,
}

impl MdiClient {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            children: Vec::new(),
        }
    }
}

impl ParentElement for MdiClient {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for MdiClient {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        base_font(scheme)
            .id(self.id)
            .relative()
            .flex_1()
            .size_full()
            .bg(scheme.app_workspace)
            .overflow_hidden()
            .children(self.children)
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

struct MdiChildState {
    offset: (f32, f32),
    last_prop: (f32, f32),
    /// (mouse position, offset at grab) while the caption is dragged.
    drag: Option<(Point<Pixels>, (f32, f32))>,
}

pub type PositionHandler = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

/// One MDI child window: small caption (navy gradient when active, gray
/// when not), caption buttons, raised frame. Dragging the caption moves
/// it (offset kept in keyed state); clicking anywhere activates it.
#[derive(IntoElement)]
pub struct MdiChild {
    id: ElementId,
    title: String,
    scheme: Scheme,
    active: bool,
    position: (f32, f32),
    width: f32,
    height: f32,
    on_close: Option<ClickHandler>,
    on_activate: Option<ClickHandler>,
    on_minimize: Option<ClickHandler>,
    on_maximize: Option<ClickHandler>,
    on_position_change: Option<PositionHandler>,
    children: Vec<AnyElement>,
}

impl MdiChild {
    pub fn new(id: impl Into<ElementId>, title: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            scheme,
            active: false,
            position: (8.0, 8.0),
            width: 320.0,
            height: 200.0,
            on_close: None,
            on_activate: None,
            on_minimize: None,
            on_maximize: None,
            on_position_change: None,
            children: Vec::new(),
        }
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    /// Controlled offset inside the client area: external changes
    /// move the child, caption drags report through
    /// `on_position_change`.
    pub fn position(mut self, x: f32, y: f32) -> Self {
        self.position = (x, y);
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
    pub fn on_activate(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }
    pub fn on_minimize(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_minimize = Some(Rc::new(f));
        self
    }
    pub fn on_maximize(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_maximize = Some(Rc::new(f));
        self
    }
    pub fn on_position_change(
        mut self,
        f: impl Fn(f32, f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_position_change = Some(Rc::new(f));
        self
    }
}

impl ParentElement for MdiChild {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MdiGlyph {
    Minimize,
    Maximize,
    Close,
}

fn mdi_glyph(kind: MdiGlyph, scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let c = scheme.control_text;
            let mut quad = |dx: f32, dy: f32, w: f32, h: f32| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(dx), y + px(dy)), size(px(w), px(h))),
                    c,
                ));
            };
            match kind {
                MdiGlyph::Minimize => quad(4.0, 9.0, 6.0, 2.0),
                MdiGlyph::Maximize => {
                    quad(3.0, 2.0, 9.0, 2.0);
                    quad(3.0, 4.0, 1.0, 6.0);
                    quad(11.0, 4.0, 1.0, 6.0);
                    quad(3.0, 10.0, 9.0, 1.0);
                }
                MdiGlyph::Close => {
                    for i in 0..6 {
                        let f = i as f32;
                        quad(5.0 + f, 4.0 + f, 2.0, 1.0);
                        quad(10.0 - f, 4.0 + f, 2.0, 1.0);
                    }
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

fn mdi_caption_button(
    id: ElementId,
    kind: MdiGlyph,
    scheme: Scheme,
    handler: Option<ClickHandler>,
) -> AnyElement {
    div()
        .id(id)
        .relative()
        .w(px(metrics::CAPTION_BUTTON_WIDTH))
        .h(px(metrics::CAPTION_BUTTON_HEIGHT))
        .flex_none()
        .bg(scheme.control)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            if let Some(f) = &handler {
                f(window, cx);
            }
            cx.stop_propagation();
        })
        .child(mdi_glyph(kind, scheme))
        .child(bevel_overlay(BevelStyle::AltRaised, scheme))
        .into_any_element()
}

impl RenderOnce for MdiChild {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let initial = self.position;
        let state =
            window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| MdiChildState {
                offset: initial,
                last_prop: initial,
                drag: None,
            });
        // Controlled position: adopt external changes (not while the
        // user is dragging, when the prop is our own echo).
        if state.read(cx).last_prop != self.position && state.read(cx).drag.is_none() {
            let position = self.position;
            state.update(cx, |s, _| {
                s.offset = position;
                s.last_prop = position;
            });
        }
        let (offset, dragging) = {
            let s = state.read(cx);
            (s.offset, s.drag.is_some())
        };
        let (caption_from, caption_to, caption_text) = if self.active {
            (
                scheme.active_caption,
                scheme.gradient_active_caption,
                scheme.active_caption_text,
            )
        } else {
            (
                scheme.inactive_caption,
                scheme.gradient_inactive_caption,
                scheme.inactive_caption_text,
            )
        };
        let on_activate = self.on_activate;
        let active = self.active;
        let activate: ClickHandler = Rc::new(move |window: &mut Window, cx: &mut App| {
            if !active && let Some(f) = &on_activate {
                f(window, cx);
            }
        });
        let down_activate = activate.clone();
        let caption_activate = activate.clone();
        let down_state = state.clone();
        let on_position_change = self.on_position_change;
        // Shared with the capture overlay: caption dragging keeps
        // tracking outside the child and ends on mouse-up anywhere.
        let move_handler: crate::common::DragMoveHandler = {
            let move_state = state.clone();
            let move_handler_cb = on_position_change.clone();
            Rc::new(move |event, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let drag = move_state.read(cx).drag;
                if let Some((grab, start)) = drag {
                    let delta = event.position - grab;
                    let offset = (
                        (start.0 + f32::from(delta.x)).max(0.0),
                        (start.1 + f32::from(delta.y)).max(0.0),
                    );
                    update(&move_state, cx, |s| {
                        s.offset = offset;
                        s.last_prop = offset;
                    });
                    if let Some(f) = &move_handler_cb {
                        f(offset.0, offset.1, window, cx);
                    }
                }
            })
        };
        let up_handler: ClickHandler = {
            let up_state = state.clone();
            Rc::new(move |_, cx| update(&up_state, cx, |s| s.drag = None))
        };
        let overlay_move = move_handler.clone();
        let overlay_up = up_handler.clone();
        let child = base_font(scheme)
            .id(self.id.clone())
            .absolute()
            .left(px(offset.0))
            .top(px(offset.1))
            .w(px(self.width))
            .h(px(self.height))
            .bg(scheme.control)
            .p(px(metrics::WINDOW_FRAME))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                down_activate(window, cx);
            })
            .on_mouse_move(move |event, window, cx| move_handler(event, window, cx))
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                up_handler(window, cx)
            })
            .child(
                div()
                    .id((self.id.clone(), "caption"))
                    .h(px(metrics::MDI_CHILD_CAPTION_HEIGHT))
                    .bg(linear_gradient(
                        90.0,
                        gpui_kit::linear_color_stop(caption_from, 0.0),
                        gpui_kit::linear_color_stop(caption_to, 1.0),
                    ))
                    .flex()
                    .flex_row()
                    .items_center()
                    .pl(px(4.0))
                    .pr(px(2.0))
                    .gap(px(1.0))
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        caption_activate(window, cx);
                        let position = event.position;
                        update(&down_state, cx, |s| {
                            s.drag = Some((position, s.offset));
                        });
                    })
                    .child(
                        div().flex_1().overflow_hidden().child(
                            Label::new(self.title, scheme)
                                .bold(true)
                                .color(caption_text),
                        ),
                    )
                    .child(mdi_caption_button(
                        (self.id.clone(), "min").into(),
                        MdiGlyph::Minimize,
                        scheme,
                        self.on_minimize,
                    ))
                    .child(mdi_caption_button(
                        (self.id.clone(), "max").into(),
                        MdiGlyph::Maximize,
                        scheme,
                        self.on_maximize,
                    ))
                    .child(div().ml(px(metrics::CAPTION_BUTTON_GROUP_GAP)).child(
                        mdi_caption_button(
                            (self.id.clone(), "close").into(),
                            MdiGlyph::Close,
                            scheme,
                            self.on_close,
                        ),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .p(px(metrics::WINDOW_PADDING))
                    .children(self.children),
            )
            .child(bevel_overlay(BevelStyle::Raised, scheme))
            .when(dragging, |d| {
                d.child(crate::common::drag_overlay(
                    (self.id.clone(), "capture").into(),
                    window,
                    overlay_move,
                    overlay_up,
                ))
            });
        // The active child paints above its siblings.
        if active {
            gpui_kit::deferred(child).into_any_element()
        } else {
            child.into_any_element()
        }
    }
}

// ----------------------------------------------------------------- Desktop

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopIcon {
    pub label: String,
    pub icon: IconKind,
}

impl DesktopIcon {
    pub fn new(label: impl Into<String>, icon: IconKind) -> Self {
        Self {
            label: label.into(),
            icon,
        }
    }
}

struct DesktopState {
    selected: Option<usize>,
    prop_selected: Option<usize>,
}

/// Teal desktop with 76x72 icon cells in columns. Click selects,
/// double-click (or Enter) opens, arrow keys move the selection.
#[derive(IntoElement)]
pub struct Desktop {
    id: ElementId,
    scheme: Scheme,
    icons: Vec<DesktopIcon>,
    selected: Option<usize>,
    height: f32,
    on_select: Option<SelectHandler>,
    on_open: Option<SelectHandler>,
}

impl Desktop {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            icons: Vec::new(),
            selected: None,
            height: 480.0,
            on_select: None,
            on_open: None,
        }
    }
    pub fn icons(mut self, icons: Vec<DesktopIcon>) -> Self {
        self.icons = icons;
        self
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }
    /// Fallback column height for the first frame; once laid out,
    /// the actual container height governs wrapping and key steps.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_open(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Desktop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let prop_selected = self.selected;
        let state =
            window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| DesktopState {
                selected: prop_selected,
                prop_selected,
            });
        if state.read(cx).prop_selected != self.selected {
            let selected = self.selected;
            state.update(cx, |s, _| {
                s.selected = selected;
                s.prop_selected = selected;
            });
        }
        let selected = state.read(cx).selected;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let count = self.icons.len();
        // Rows per column from the measured container height (the
        // height prop is only the first-frame fallback).
        let bounds_state =
            window.use_keyed_state((self.id.clone(), "bounds"), cx, |_, _| Bounds::default());
        let measured_h = f32::from(bounds_state.read(cx).size.height);
        let column_h = if measured_h > 0.0 {
            (measured_h - 8.0).max(metrics::DESKTOP_ICON_CELL_H)
        } else {
            self.height
        };
        let rows = ((column_h / metrics::DESKTOP_ICON_CELL_H).floor() as usize).max(1);
        let capture_bounds = bounds_state.clone();
        let on_select = self.on_select;
        let on_open = self.on_open;
        let cells: Vec<AnyElement> = self
            .icons
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let is_sel = selected == Some(i);
                let state = state.clone();
                let on_select = on_select.clone();
                let on_open = on_open.clone();
                div()
                    .id((self.id.clone(), format!("icon-{i}")))
                    .w(px(metrics::DESKTOP_ICON_CELL_W))
                    .h(px(metrics::DESKTOP_ICON_CELL_H))
                    .flex_none()
                    .pt(px(6.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .on_click(move |event, window, cx| {
                        update(&state, cx, |s| s.selected = Some(i));
                        if let Some(f) = &on_select {
                            f(i, window, cx);
                        }
                        if event.click_count() >= 2
                            && let Some(f) = &on_open
                        {
                            f(i, window, cx);
                        }
                    })
                    .child(icon(item.icon, metrics::ICON_LARGE, scheme, false))
                    .child(
                        div()
                            .relative()
                            .max_w(px(metrics::DESKTOP_ICON_CELL_W - 4.0))
                            .px(px(2.0))
                            .text_center()
                            .when(is_sel, |d| d.bg(scheme.highlight))
                            .child(Label::new(item.label, scheme).color(if is_sel {
                                scheme.highlight_text
                            } else {
                                scheme.active_caption_text
                            }))
                            .when(is_sel && focused, |d| {
                                d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                            }),
                    )
                    .into_any_element()
            })
            .collect();
        let key_state = state.clone();
        let key_select = on_select.clone();
        let key_open = on_open.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .flex_1()
            .size_full()
            .bg(scheme.desktop)
            .p(px(4.0))
            .flex()
            .flex_col()
            .flex_wrap()
            .content_start()
            .overflow_hidden()
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let changed = {
                            let old = *capture_bounds.read(cx);
                            (f32::from(old.size.height) - f32::from(bounds.size.height)).abs() > 0.5
                        };
                        if changed {
                            capture_bounds.update(cx, |b, cx| {
                                *b = bounds;
                                cx.notify();
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_key_down(move |event, window, cx| {
                if count == 0 {
                    return;
                }
                let cur = key_state.read(cx).selected.unwrap_or(0);
                let next = match event.keystroke.key.as_str() {
                    "down" => Some((cur + 1).min(count - 1)),
                    "up" => Some(cur.saturating_sub(1)),
                    "right" => Some((cur + rows).min(count - 1)),
                    "left" => Some(cur.saturating_sub(rows)),
                    "home" => Some(0),
                    "end" => Some(count - 1),
                    "enter" => {
                        if let Some(f) = &key_open {
                            f(cur, window, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    _ => None,
                };
                if let Some(i) = next {
                    update(&key_state, cx, |s| s.selected = Some(i));
                    if let Some(f) = &key_select {
                        f(i, window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .children(cells)
    }
}

// -------------------------------------------------------------------- Tray

/// Sunken tray area with small icons and the clock. Usable standalone
/// or as the right end of the taskbar.
#[derive(IntoElement)]
pub struct Tray {
    scheme: Scheme,
    icons: Vec<IconKind>,
    clock: String,
}

impl Tray {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            icons: Vec::new(),
            clock: String::new(),
        }
    }
    pub fn icons(mut self, icons: Vec<IconKind>) -> Self {
        self.icons = icons;
        self
    }
    pub fn clock(mut self, clock: impl Into<String>) -> Self {
        self.clock = clock.into();
        self
    }
}

impl RenderOnce for Tray {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        base_font(scheme)
            .relative()
            .h(px(24.0))
            .px(px(8.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
            .children(
                self.icons
                    .into_iter()
                    .map(|kind| icon(kind, metrics::ICON_SMALL, scheme, false)),
            )
            .when(!self.clock.is_empty(), |d| {
                d.child(Label::new(self.clock, scheme))
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ----------------------------------------------------------------- Taskbar

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskItem {
    pub label: String,
    pub icon: Option<IconKind>,
}

impl TaskItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }
    pub fn icon(mut self, icon: IconKind) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Own waving-flag pixel art for the start button: a pole with four
/// skewed panes. Not the Microsoft logo.
fn flag_art() -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let mut quad = |dx: f32, dy: f32, w: f32, h: f32, color: Rgb| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(dx), y + px(dy)), size(px(w), px(h))),
                    color,
                ));
            };
            // Pole.
            quad(1.0, 1.0, 2.0, 15.0, Rgb(0x404040));
            quad(0.0, 0.0, 4.0, 2.0, Rgb(0xd8a820));
            // Four panes, each row shifted to suggest a wave.
            let panes = [
                (Rgb(0xc00000), Rgb(0x008000)),
                (Rgb(0x000080), Rgb(0xd8a820)),
            ];
            for (row, (left, right)) in panes.iter().enumerate() {
                for i in 0..5 {
                    let shift = (i as f32 - 2.0).abs() * -0.5;
                    let dy = 2.0 + row as f32 * 6.0 + i as f32;
                    quad(3.0 + shift.max(0.0), dy, 6.0, 1.0, *left);
                    quad(10.0 + shift.max(0.0), dy - 1.0, 6.0, 1.0, *right);
                }
            }
        },
    )
    .w(px(18.0))
    .h(px(16.0))
    .flex_none()
    .into_any_element()
}

struct TaskbarState {
    start_open: bool,
    last_prop_open: bool,
    initialized: bool,
}

/// Taskbar with start button, task buttons and tray. When
/// `start_menu` items are given, the taskbar owns the start menu:
/// the start button toggles it, it renders anchored above the
/// taskbar's left edge, Esc / outside click close it, and choosing
/// an item closes it and reports through `on_start_select`.
/// `start_open` then acts as a controlled override (external changes
/// open/close it); without items it only drives the pressed look and
/// `on_start` is the caller's cue to render a menu itself.
#[derive(IntoElement)]
pub struct Taskbar {
    id: ElementId,
    scheme: Scheme,
    tasks: Vec<TaskItem>,
    active_task: Option<usize>,
    clock: String,
    tray_icons: Vec<IconKind>,
    start_open: bool,
    start_menu: Vec<StartMenuItem>,
    start_banner: String,
    on_start: Option<ClickHandler>,
    on_start_select: Option<StringHandler>,
    on_task: Option<SelectHandler>,
}

impl Taskbar {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            tasks: Vec::new(),
            active_task: None,
            clock: String::new(),
            tray_icons: Vec::new(),
            start_open: false,
            start_menu: Vec::new(),
            start_banner: "gpui-98".to_string(),
            on_start: None,
            on_start_select: None,
            on_task: None,
        }
    }
    pub fn tasks(mut self, tasks: Vec<TaskItem>) -> Self {
        self.tasks = tasks;
        self
    }
    pub fn active_task(mut self, active_task: Option<usize>) -> Self {
        self.active_task = active_task;
        self
    }
    pub fn clock(mut self, clock: impl Into<String>) -> Self {
        self.clock = clock.into();
        self
    }
    pub fn tray_icons(mut self, icons: Vec<IconKind>) -> Self {
        self.tray_icons = icons;
        self
    }
    /// Start button pressed state while the start menu is open.
    /// With `start_menu` items set, external changes also open or
    /// close the built-in menu.
    pub fn start_open(mut self, start_open: bool) -> Self {
        self.start_open = start_open;
        self
    }
    /// Items for the built-in start menu (empty = no built-in menu).
    pub fn start_menu(mut self, items: Vec<StartMenuItem>) -> Self {
        self.start_menu = items;
        self
    }
    pub fn start_banner(mut self, banner: impl Into<String>) -> Self {
        self.start_banner = banner.into();
        self
    }
    pub fn on_start(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_start = Some(Rc::new(f));
        self
    }
    pub fn on_start_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_start_select = Some(Rc::new(f));
        self
    }
    pub fn on_task(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_task = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Taskbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let has_menu = !self.start_menu.is_empty();
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| TaskbarState {
            start_open: false,
            last_prop_open: false,
            initialized: false,
        });
        if has_menu {
            let prop = self.start_open;
            state.update(cx, |s, _| {
                if !s.initialized || s.last_prop_open != prop {
                    s.start_open = prop;
                    s.last_prop_open = prop;
                    s.initialized = true;
                }
            });
        }
        let menu_open = has_menu && state.read(cx).start_open;
        let start_pressed = if has_menu { menu_open } else { self.start_open };
        let on_start = self.on_start;
        let on_task = self.on_task;
        let toggle_state = state.clone();
        let start_button = div()
            .id((self.id.clone(), "start"))
            .relative()
            .w(px(metrics::START_BUTTON_WIDTH))
            .h(px(24.0))
            .flex_none()
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .pl(px(6.0))
            .on_click(move |_, window, cx| {
                if has_menu {
                    // last_prop_open tracks the prop only; internal
                    // toggles must not look like external changes.
                    update(&toggle_state, cx, |s| {
                        s.start_open = !s.start_open;
                    });
                }
                if let Some(f) = &on_start {
                    f(window, cx);
                }
            })
            .child(
                div()
                    .when(start_pressed, |d| {
                        d.pl(px(metrics::PRESSED_OFFSET))
                            .pt(px(metrics::PRESSED_OFFSET))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(flag_art())
                    .child(Label::new("スタート", scheme).bold(true)),
            )
            .child(bevel_overlay(
                if start_pressed {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ))
            .into_any_element();
        let task_buttons: Vec<AnyElement> = self
            .tasks
            .into_iter()
            .enumerate()
            .map(|(i, task)| {
                let is_active = self.active_task == Some(i);
                let on_task = on_task.clone();
                div()
                    .id((self.id.clone(), format!("task-{i}")))
                    .relative()
                    .flex_1()
                    .max_w(px(metrics::TASK_BUTTON_WIDTH))
                    .h(px(24.0))
                    .bg(scheme.control)
                    .when(is_active, |d| {
                        d.bg(gpui_kit::checkerboard(scheme.control, 1.0))
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(6.0))
                    .overflow_hidden()
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_task {
                            f(i, window, cx);
                        }
                    })
                    .when_some(task.icon, |d, kind| {
                        d.child(icon(kind, metrics::ICON_SMALL, scheme, false))
                    })
                    .child(
                        div()
                            .when(is_active, |d| {
                                d.pl(px(metrics::PRESSED_OFFSET))
                                    .pt(px(metrics::PRESSED_OFFSET))
                            })
                            .child(Label::new(task.label, scheme).bold(is_active)),
                    )
                    .child(bevel_overlay(
                        if is_active {
                            BevelStyle::RaisedPressed
                        } else {
                            BevelStyle::Raised
                        },
                        scheme,
                    ))
                    .into_any_element()
            })
            .collect();
        let start_menu = if menu_open {
            let close_state = state.clone();
            let select_state = state.clone();
            let on_start_select = self.on_start_select.clone();
            Some(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(metrics::TASKBAR_HEIGHT))
                    .child(
                        StartMenu::new((self.id.clone(), "start-menu"), scheme)
                            .items(self.start_menu.clone())
                            .banner(self.start_banner.clone())
                            .on_close(move |_, cx| {
                                update(&close_state, cx, |s| {
                                    s.start_open = false;
                                });
                            })
                            .on_select(move |id, window, cx| {
                                update(&select_state, cx, |s| {
                                    s.start_open = false;
                                });
                                if let Some(f) = &on_start_select {
                                    f(id, window, cx);
                                }
                            }),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(metrics::TASKBAR_HEIGHT))
            .w_full()
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .px(px(4.0))
            .child(
                // White top edge, then the light line under it.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(1.0))
                    .bg(scheme.control_light_light),
            )
            .child(
                div()
                    .absolute()
                    .top(px(1.0))
                    .left_0()
                    .w_full()
                    .h(px(1.0))
                    .bg(scheme.control_light),
            )
            .child(start_button)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .gap(px(4.0))
                    .children(task_buttons),
            )
            .child(Tray::new(scheme).icons(self.tray_icons).clock(self.clock))
            .children(start_menu)
    }
}

// --------------------------------------------------------------- StartMenu

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartMenuItem {
    pub id: String,
    pub label: String,
    pub icon: Option<IconKind>,
    pub separator: bool,
}

impl StartMenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: IconKind) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: Some(icon),
            separator: false,
        }
    }
    pub fn separator() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            icon: None,
            separator: true,
        }
    }
    fn selectable(&self) -> bool {
        !self.separator
    }
}

fn step_selectable(items: &[StartMenuItem], current: Option<usize>, dir: isize) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let Some(start) = current else {
        return if dir >= 0 {
            items.iter().position(|i| i.selectable())
        } else {
            items.iter().rposition(|i| i.selectable())
        };
    };
    let n = items.len() as isize;
    let mut i = start as isize;
    for _ in 0..items.len() {
        i = (i + dir).rem_euclid(n);
        if items[i as usize].selectable() {
            return Some(i as usize);
        }
    }
    None
}

struct StartMenuState {
    highlight: Option<usize>,
}

/// The start menu popup. Prefer [`Taskbar::start_menu`], which owns
/// toggling, placement above the taskbar and closing; standalone use
/// renders it conditionally and removes it when `on_select` or
/// `on_close` fires. Esc and outside clicks call `on_close`; arrow
/// keys move the highlight, Enter chooses, access keys choose
/// directly.
#[derive(IntoElement)]
pub struct StartMenu {
    id: ElementId,
    scheme: Scheme,
    items: Vec<StartMenuItem>,
    banner: String,
    on_select: Option<StringHandler>,
    on_close: Option<ClickHandler>,
}

impl StartMenu {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            banner: "gpui-98".to_string(),
            on_select: None,
            on_close: None,
        }
    }
    pub fn items(mut self, items: Vec<StartMenuItem>) -> Self {
        self.items = items;
        self
    }
    /// Vertical banner text along the left edge.
    pub fn banner(mut self, banner: impl Into<String>) -> Self {
        self.banner = banner.into();
        self
    }
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for StartMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| StartMenuState {
            highlight: None,
        });
        let highlight = state.read(cx).highlight;
        let focus = focus_handle(&self.id, window, cx);
        // Take keyboard focus once when the menu appears (keyed state is
        // dropped when the caller stops rendering it, so reopening
        // focuses again).
        let focused_once = window.use_keyed_state((self.id.clone(), "autofocus"), cx, |_, _| false);
        if !*focused_once.read(cx) {
            focused_once.update(cx, |v, _| *v = true);
            focus.focus(window, cx);
        }
        let on_select = self.on_select;
        let on_close = self.on_close;
        let items = self.items;
        let rows: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                if item.separator {
                    return div()
                        .relative()
                        .h(px(7.0))
                        .mx(px(2.0))
                        .child(
                            div()
                                .absolute()
                                .top(px(3.0))
                                .left_0()
                                .w_full()
                                .h(px(1.0))
                                .bg(scheme.control_dark),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(px(4.0))
                                .left_0()
                                .w_full()
                                .h(px(1.0))
                                .bg(scheme.control_light_light),
                        )
                        .into_any_element();
                }
                let is_highlighted = highlight == Some(i);
                let hover_state = state.clone();
                let on_select = on_select.clone();
                let item_id = item.id.clone();
                div()
                    .id((self.id.clone(), format!("item-{i}")))
                    .h(px(metrics::START_MENU_ITEM_HEIGHT))
                    .px(px(6.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .when(is_highlighted, |d| d.bg(scheme.menu_highlight))
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            update(&hover_state, cx, |s| s.highlight = Some(i));
                        }
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_select {
                            f(item_id.clone(), window, cx);
                        }
                    })
                    .when_some(item.icon, |d, kind| {
                        d.child(icon(kind, 24.0, scheme, false))
                    })
                    .when(item.icon.is_none(), |d| {
                        d.child(div().w(px(24.0)).flex_none())
                    })
                    .child(
                        Label::new(item.label.clone(), scheme).color(if is_highlighted {
                            scheme.highlight_text
                        } else {
                            scheme.menu_text
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        // Vertical banner: gradient strip with the text stacked bottom-up.
        let banner_chars: Vec<AnyElement> = self
            .banner
            .chars()
            .rev()
            .map(|ch| {
                div()
                    .text_size(px(metrics::FONT_SIZE_LARGE))
                    .line_height(relative(1.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(scheme.active_caption_text)
                    .child(ch.to_string())
                    .into_any_element()
            })
            .collect();
        let key_state = state.clone();
        let key_items = items.clone();
        let key_select = on_select.clone();
        let key_close = on_close.clone();
        let out_close = on_close.clone();
        base_font(scheme)
            .id(self.id)
            .relative()
            .w(px(metrics::START_MENU_WIDTH))
            .bg(scheme.menu)
            .p(px(2.0))
            .flex()
            .flex_row()
            .track_focus(&focus.tab_index(0).tab_stop(false))
            .on_mouse_down_out(move |_, window, cx| {
                if let Some(f) = &out_close {
                    f(window, cx);
                }
                cx.stop_propagation();
            })
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                match key {
                    "escape" => {
                        if let Some(f) = &key_close {
                            f(window, cx);
                        }
                        cx.stop_propagation();
                    }
                    "down" | "up" => {
                        let dir = if key == "down" { 1 } else { -1 };
                        let next = step_selectable(&key_items, key_state.read(cx).highlight, dir);
                        update(&key_state, cx, |s| s.highlight = next);
                        cx.stop_propagation();
                    }
                    "home" | "end" => {
                        let next = if key == "home" {
                            key_items.iter().position(|i| i.selectable())
                        } else {
                            key_items.iter().rposition(|i| i.selectable())
                        };
                        update(&key_state, cx, |s| s.highlight = next);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        if let Some(i) = key_state.read(cx).highlight
                            && let Some(item) = key_items.get(i)
                            && let Some(f) = &key_select
                        {
                            f(item.id.clone(), window, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {
                        // Access key chooses immediately.
                        let Some(ch) = key.chars().next().filter(|_| key.chars().count() == 1)
                        else {
                            return;
                        };
                        let ch = ch.to_lowercase().next().unwrap_or(ch);
                        if let Some(item) = key_items.iter().find(|item| {
                            item.selectable() && access_key::parse(&item.label).key == Some(ch)
                        }) && let Some(f) = &key_select
                        {
                            f(item.id.clone(), window, cx);
                            cx.stop_propagation();
                        }
                    }
                }
            })
            .child(
                div()
                    .w(px(24.0))
                    .flex_none()
                    .bg(linear_gradient(
                        0.0,
                        gpui_kit::linear_color_stop(scheme.active_caption, 0.0),
                        gpui_kit::linear_color_stop(scheme.gradient_active_caption, 1.0),
                    ))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .pb(px(8.0))
                    .gap(px(1.0))
                    .children(banner_chars),
            )
            .child(div().flex_1().flex().flex_col().children(rows))
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_menu_step_skips_separators() {
        let items = vec![
            StartMenuItem::new("programs", "プログラム(&P)", IconKind::Folder),
            StartMenuItem::separator(),
            StartMenuItem::new("shutdown", "終了(&U)", IconKind::Stop),
        ];
        assert_eq!(step_selectable(&items, None, 1), Some(0));
        assert_eq!(step_selectable(&items, Some(0), 1), Some(2));
        assert_eq!(step_selectable(&items, Some(2), 1), Some(0));
        assert_eq!(step_selectable(&items, Some(0), -1), Some(2));
    }
}
