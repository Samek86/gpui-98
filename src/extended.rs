//! Modern controls in classic skin (batch C): split/dropdown buttons,
//! expander, toggle button/switch, autocomplete, splitter/split view,
//! carousel, data grid, color picker, dock panels, property grid, shapes
//! and a non-visual timer.
//!
//! Same rules as the rest of the kit: 1px pixel bevels, dotted focus
//! rectangles, embossed disabled text, Esc / outside-click dismissal for
//! popups, and real keyboard operation. Selection/value state is owned by
//! the application (controlled components) unless noted; transient state
//! (open, highlight, scroll, edit buffer) lives in keyed element state.
//!
//! Split/dropdown buttons use the shared [`crate::menu::MenuPopup`]
//! for their menus: Esc / outside click (consumed), arrows, Enter and
//! access keys behave exactly like the menu bar.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Popup;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, ElementId, Entity, IntoElement, MouseButton, ParentElement,
    RenderOnce, ScrollDelta, Styled, Window, canvas, div, fill, point, px, relative, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay, focus_rect_overlay};
use crate::common::{
    base_font, callback_cell, drag_overlay, focus_handle, inline_input, keyed, scroll_start,
};
use crate::controls::{ScrollBar, TextBox, Triangle, triangle};
use crate::label::Label;
use crate::menu::{MenuItem, MenuPopup};
use crate::metrics;
use crate::theme::{Rgb, Scheme};

type StringHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type BoolHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
pub type UsizeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;
pub type DeltaHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type ClickHandlerFn = dyn Fn(&mut Window, &mut App);
#[cfg(feature = "colorpicker")]
type RgbHandler = Rc<dyn Fn(Rgb, &mut Window, &mut App)>;
type PropertyEditHandler = Rc<dyn Fn(usize, String, &mut Window, &mut App)>;

fn bool_keyed(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<bool> {
    keyed(id, key, window, cx, |_, _| false)
}

fn set_bool(state: &Entity<bool>, value: bool, cx: &mut App) {
    state.update(cx, |v, cx| {
        if *v != value {
            *v = value;
            cx.notify();
        }
    });
}

/// Etched horizontal separator (dark line over light line), full width.
fn etched_line(scheme: Scheme) -> AnyElement {
    div()
        .relative()
        .h(px(2.0))
        .flex_1()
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
        )
        .into_any_element()
}

/// 9x9 tree-style +/- box: white face, etched border, pixel glyph.
fn plus_minus_box(expanded: bool, scheme: Scheme) -> AnyElement {
    let glyph = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            window.paint_quad(fill(
                Bounds::new(point(x + px(2.0), y + px(4.0)), size(px(5.0), px(1.0))),
                scheme.control_text,
            ));
            if !expanded {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(4.0), y + px(2.0)), size(px(1.0), px(5.0))),
                    scheme.control_text,
                ));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    div()
        .relative()
        .w(px(metrics::TREE_BOX_SIZE))
        .h(px(metrics::TREE_BOX_SIZE))
        .flex_none()
        .bg(scheme.window)
        .child(glyph)
        .child(bevel_overlay(BevelStyle::Etched, scheme))
        .into_any_element()
}

/// Checkerboard dither overlay (pressed toolbar/toggle face in Win98),
/// inset by the 2px bevel.
fn dither_overlay(scheme: Scheme) -> AnyElement {
    div()
        .absolute()
        .top(px(2.0))
        .left(px(2.0))
        .right(px(2.0))
        .bottom(px(2.0))
        .bg(gpui_kit::checkerboard(scheme.control_light_light, 1.0))
        .into_any_element()
}

/// Rows scrolled by a wheel event (positive = towards the end).
fn wheel_rows(delta: &ScrollDelta, row_h: f32) -> isize {
    match delta {
        ScrollDelta::Lines(p) => (-p.y * 3.0).round() as isize,
        ScrollDelta::Pixels(p) => (-f32::from(p.y) / row_h.max(1.0)).round() as isize,
    }
}

fn clamp_scroll(scroll: usize, count: usize, visible: usize) -> usize {
    scroll.min(count.saturating_sub(visible.max(1)))
}

// ------------------------------------------------------------- SplitButton

#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: String,
    scheme: Scheme,
    items: Vec<MenuItem>,
    disabled: bool,
    on_click: Option<ClickHandler>,
    on_menu: Option<StringHandler>,
}

impl SplitButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            items: Vec::new(),
            disabled: false,
            on_click: None,
            on_menu: None,
        }
    }
    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
    pub fn on_menu(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_menu = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let pressed_state = bool_keyed(&self.id, "pressed", window, cx);
        let pressed = *pressed_state.read(cx) && !disabled;
        let open_state = bool_keyed(&self.id, "menu-open", window, cx);
        let open = *open_state.read(cx) && !disabled;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_click = self.on_click;
        let on_menu = self.on_menu;
        let down_state = pressed_state.clone();
        let up_state = pressed_state.clone();
        let key_open = open_state.clone();
        let key_click = on_click.clone();
        let arrow_open = open_state.clone();
        let change_open = open_state.clone();

        let main = div()
            .id((self.id.clone(), "main"))
            .relative()
            .h_full()
            .min_w(px(
                metrics::BUTTON_MIN_WIDTH - metrics::SPLIT_BUTTON_ARROW_WIDTH
            ))
            .px(px(metrics::BUTTON_PADDING_X))
            .bg(scheme.control)
            .flex()
            .items_center()
            .justify_center()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        set_bool(&down_state, true, cx);
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        set_bool(&up_state, false, cx);
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_click {
                            f(window, cx);
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        // Win32 split button: Alt+Down (or F4) opens
                        // the menu, Space/Enter invoke the main part.
                        if (ks.key == "down" && ks.modifiers.alt) || ks.key == "f4" {
                            set_bool(&key_open, true, cx);
                            cx.stop_propagation();
                        } else if ks.key == "space" || ks.key == "enter" {
                            if !*key_open.read(cx)
                                && let Some(f) = &key_click
                            {
                                f(window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .when(disabled, |d| {
                d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(
                div()
                    .when(pressed, |d| {
                        d.pl(px(metrics::PRESSED_OFFSET))
                            .pt(px(metrics::PRESSED_OFFSET))
                    })
                    .child(Label::new(self.label, scheme).disabled(disabled)),
            )
            .child(bevel_overlay(
                if pressed {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ))
            .when(focused, |d| {
                d.child(focus_rect_overlay(4.0, scheme.control_text))
            });

        // Arrow segment: the whole 14px segment (triangle plus its
        // padding zone) is the click target; the triangle and bevel
        // are overlays without hitboxes of their own. The popup hangs
        // from the segment's bottom-left like a Win32 split button.
        let arrow = div()
            .id((self.id.clone(), "arrow"))
            .relative()
            .w(px(metrics::SPLIT_BUTTON_ARROW_WIDTH))
            .h_full()
            .flex_none()
            .bg(scheme.control)
            .flex()
            .items_center()
            .justify_center()
            .when(!disabled, |d| {
                d.on_click(move |_, _, cx| {
                    let next = !*arrow_open.read(cx);
                    set_bool(&arrow_open, next, cx);
                })
            })
            .child(triangle(Triangle::Down, scheme))
            .child(bevel_overlay(
                if open {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ));

        // The popup trigger is the whole button so the menu aligns
        // with the button's left edge, like Win32.
        let button = base_font(scheme)
            .id(self.id.clone())
            .h(px(metrics::BUTTON_HEIGHT))
            .flex()
            .flex_row()
            .child(main)
            .child(arrow);
        let mut popup = MenuPopup::new((self.id.clone(), "menu"), scheme)
            .items(self.items)
            .open(open)
            .on_open_change(move |value, _, cx| set_bool(&change_open, value, cx))
            .child(button);
        if let Some(f) = on_menu {
            popup = popup.on_select(move |id, window, cx| f(id, window, cx));
        }
        popup
    }
}

// ---------------------------------------------------------- DropDownButton

#[derive(IntoElement)]
pub struct DropDownButton {
    id: ElementId,
    label: String,
    scheme: Scheme,
    items: Vec<MenuItem>,
    disabled: bool,
    on_menu: Option<StringHandler>,
}

impl DropDownButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            items: Vec::new(),
            disabled: false,
            on_menu: None,
        }
    }
    pub fn items(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_menu(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_menu = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for DropDownButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let open_state = bool_keyed(&self.id, "menu-open", window, cx);
        let open = *open_state.read(cx) && !disabled;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_menu = self.on_menu;
        let click_open = open_state.clone();
        let key_open = open_state.clone();
        let change_open = open_state.clone();

        // The whole button, including the triangle padding zone on
        // the right, toggles the menu.
        let button = base_font(scheme)
            .id((self.id.clone(), "button"))
            .relative()
            .h(px(metrics::BUTTON_HEIGHT))
            .min_w(px(metrics::BUTTON_MIN_WIDTH))
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_click(move |_, _, cx| {
                        let next = !*click_open.read(cx);
                        set_bool(&click_open, next, cx);
                    })
                    .on_key_down(move |event, _, cx| {
                        let ks = &event.keystroke;
                        let opens = (ks.key == "down" && ks.modifiers.alt)
                            || ks.key == "f4"
                            || ks.key == "space"
                            || ks.key == "enter";
                        if opens && !*key_open.read(cx) {
                            set_bool(&key_open, true, cx);
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                div()
                    .flex_1()
                    .px(px(metrics::BUTTON_PADDING_X))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Label::new(self.label, scheme).disabled(disabled)),
            )
            .child(
                div()
                    .relative()
                    .w(px(metrics::SPLIT_BUTTON_ARROW_WIDTH))
                    .h_full()
                    .flex_none()
                    .child(triangle(Triangle::Down, scheme)),
            )
            .child(bevel_overlay(
                if open {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ))
            .when(focused, |d| {
                d.child(focus_rect_overlay(4.0, scheme.control_text))
            });

        let mut popup = MenuPopup::new((self.id.clone(), "menu"), scheme)
            .items(self.items)
            .open(open)
            .on_open_change(move |value, _, cx| set_bool(&change_open, value, cx))
            .child(button);
        if let Some(f) = on_menu {
            popup = popup.on_select(move |id, window, cx| f(id, window, cx));
        }
        popup
    }
}

// ---------------------------------------------------------------- Expander

struct ExpanderState {
    expanded: bool,
    last_prop: bool,
    initialized: bool,
}

#[derive(IntoElement)]
pub struct Expander {
    id: ElementId,
    label: String,
    scheme: Scheme,
    expanded: bool,
    disabled: bool,
    on_toggle: Option<BoolHandler>,
    children: Vec<AnyElement>,
}

impl Expander {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            expanded: false,
            disabled: false,
            on_toggle: None,
            children: Vec::new(),
        }
    }
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }
}

impl ParentElement for Expander {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Expander {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let state = keyed(&self.id, "state", window, cx, |_, _| ExpanderState {
            expanded: false,
            last_prop: false,
            initialized: false,
        });
        // Controlled prop wins when it changes; clicks toggle locally so
        // the control still works if the app does not echo the value back.
        let expanded = state.update(cx, |s, _| {
            if !s.initialized || s.last_prop != self.expanded {
                s.expanded = self.expanded;
                s.last_prop = self.expanded;
                s.initialized = true;
            }
            s.expanded
        });
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_toggle = self.on_toggle;
        let click_state = state.clone();

        let header = div()
            .id((self.id.clone(), "header"))
            .relative()
            .h(px(metrics::EXPANDER_HEADER_HEIGHT))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_click(move |_, window, cx| {
                        let next = click_state.update(cx, |s, cx| {
                            s.expanded = !s.expanded;
                            s.last_prop = s.expanded;
                            cx.notify();
                            s.expanded
                        });
                        if let Some(f) = &on_toggle {
                            f(next, window, cx);
                        }
                    })
            })
            .child(plus_minus_box(expanded, scheme))
            .child(
                div()
                    .relative()
                    .px(px(1.0))
                    .child(Label::new(self.label, scheme).disabled(disabled).bold(true))
                    .when(focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.control_text))
                    }),
            )
            .child(etched_line(scheme));

        base_font(scheme)
            .id(self.id)
            .flex()
            .flex_col()
            .child(header)
            .when(expanded, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .pl(px(metrics::TREE_INDENT - 2.0))
                        .py(px(4.0))
                        .children(self.children),
                )
            })
    }
}

// ------------------------------------------------------------ ToggleButton

#[derive(IntoElement)]
pub struct ToggleButton {
    id: ElementId,
    label: String,
    scheme: Scheme,
    toggled: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ToggleButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            toggled: false,
            disabled: false,
            on_click: None,
        }
    }
    pub fn toggled(mut self, toggled: bool) -> Self {
        self.toggled = toggled;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ToggleButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let pressed_state = bool_keyed(&self.id, "pressed", window, cx);
        let transient = *pressed_state.read(cx) && !disabled;
        let down = (self.toggled || transient) && !disabled;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_click = self.on_click;
        let down_state = pressed_state.clone();
        let up_state = pressed_state.clone();
        base_font(scheme)
            .id(self.id)
            .relative()
            .h(px(metrics::BUTTON_HEIGHT))
            .min_w(px(metrics::BUTTON_MIN_WIDTH))
            .px(px(metrics::BUTTON_PADDING_X))
            .bg(scheme.control)
            .flex()
            .items_center()
            .justify_center()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        set_bool(&down_state, true, cx);
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        set_bool(&up_state, false, cx);
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_click {
                            f(window, cx);
                        }
                    })
            })
            .when(disabled, |d| {
                d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when(self.toggled && !disabled, |d| {
                d.child(dither_overlay(scheme))
            })
            .child(
                div()
                    .when(down, |d| {
                        d.pl(px(metrics::PRESSED_OFFSET))
                            .pt(px(metrics::PRESSED_OFFSET))
                    })
                    .child(Label::new(self.label, scheme).disabled(disabled)),
            )
            .child(bevel_overlay(
                if down {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ))
            .when(focused, |d| {
                d.child(focus_rect_overlay(4.0, scheme.control_text))
            })
    }
}

// ------------------------------------------------------------ ToggleSwitch

#[derive(IntoElement)]
pub struct ToggleSwitch {
    id: ElementId,
    label: String,
    scheme: Scheme,
    on: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ToggleSwitch {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            on: false,
            disabled: false,
            on_click: None,
        }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ToggleSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_click = self.on_click;
        let thumb_w = metrics::TOGGLE_SWITCH_W / 2.0 - 2.0;
        let thumb_x = if self.on {
            metrics::TOGGLE_SWITCH_W - thumb_w - 2.0
        } else {
            2.0
        };
        let track_bg = if disabled {
            scheme.control
        } else if self.on {
            scheme.highlight
        } else {
            scheme.window
        };
        base_font(scheme)
            .id(self.id)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .py(px(2.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_click {
                            f(window, cx);
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .w(px(metrics::TOGGLE_SWITCH_W))
                    .h(px(metrics::TOGGLE_SWITCH_H))
                    .flex_none()
                    .bg(track_bg)
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .left(px(thumb_x))
                            .w(px(thumb_w))
                            .h(px(metrics::TOGGLE_SWITCH_H - 4.0))
                            .bg(scheme.control)
                            .child(bevel_overlay(BevelStyle::Raised, scheme)),
                    )
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                div()
                    .relative()
                    .px(px(1.0))
                    .child(Label::new(self.label, scheme).disabled(disabled))
                    .when(focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.control_text))
                    }),
            )
    }
}

// ----------------------------------------------------------- AutoCompleteBox

struct AutoCompleteState {
    last_prop: String,
    initialized: bool,
    open: bool,
    highlight: usize,
}

/// Case-insensitive substring filter; empty query matches everything.
/// Prefix matches sort first, original order kept within each group.
fn filter_items(items: &[String], query: &str) -> Vec<String> {
    let q = query.to_lowercase();
    if q.is_empty() {
        return items.to_vec();
    }
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for item in items {
        let lower = item.to_lowercase();
        if lower.starts_with(&q) {
            prefix.push(item.clone());
        } else if lower.contains(&q) {
            contains.push(item.clone());
        }
    }
    prefix.extend(contains);
    prefix
}

#[derive(IntoElement)]
pub struct AutoCompleteBox {
    id: ElementId,
    scheme: Scheme,
    items: Vec<String>,
    value: String,
    placeholder: String,
    width: f32,
    disabled: bool,
    on_change: Option<StringHandler>,
    on_select: Option<StringHandler>,
}

impl AutoCompleteBox {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            value: String::new(),
            placeholder: String::new(),
            width: 180.0,
            disabled: false,
            on_change: None,
            on_select: None,
        }
    }
    pub fn items(mut self, items: Vec<String>) -> Self {
        self.items = items;
        self
    }
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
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
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for AutoCompleteBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let state = keyed(&self.id, "state", window, cx, |_, _| AutoCompleteState {
            last_prop: String::new(),
            initialized: false,
            open: false,
            highlight: 0,
        });
        // Real text editing via gpui-base Input: caret, selection,
        // clipboard and IME composition all come from the input.
        let input = inline_input(&self.id, window, cx);
        let prop_changed = state.update(cx, |s, _| {
            let changed = !s.initialized || s.last_prop != self.value;
            if changed {
                s.last_prop = self.value.clone();
                s.initialized = true;
            }
            changed
        });
        if prop_changed && input.read(cx).value().as_ref() != self.value {
            let value = self.value.clone();
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        let text = input.read(cx).value().to_string();
        let (open, highlight) = {
            let s = state.read(cx);
            (s.open && !disabled, s.highlight)
        };
        let filtered = filter_items(&self.items, &text);
        let highlight = highlight.min(filtered.len().saturating_sub(1));
        let on_change = self.on_change;
        let on_select = self.on_select;

        // Latest callbacks/items for the once-registered subscription.
        let cell = callback_cell::<(Vec<String>, Option<StringHandler>, Option<StringHandler>)>(
            &self.id,
            "ac-callback",
            window,
            cx,
        );
        *cell.borrow_mut() = Some((self.items.clone(), on_change.clone(), on_select.clone()));
        let _subscription =
            window.use_keyed_state((self.id.clone(), "ac-subscription"), cx, |window, cx| {
                let cell = cell.clone();
                let state = state.clone();
                let input = input.clone();
                cx.subscribe_in(&input.clone(), window, move |_, _, event, window, cx| {
                    use gpui_kit::base::input::InputEvent;
                    let Some((items, on_change, on_select)) = cell.borrow().clone() else {
                        return;
                    };
                    match event {
                        InputEvent::Change => {
                            let value = input.read(cx).value().to_string();
                            state.update(cx, |s, cx| {
                                s.last_prop = value.clone();
                                s.open = true;
                                s.highlight = 0;
                                cx.notify();
                            });
                            if let Some(f) = on_change {
                                f(value, window, cx);
                            }
                        }
                        InputEvent::PressEnter { .. } => {
                            let value = input.read(cx).value().to_string();
                            let candidates = filter_items(&items, &value);
                            let (is_open, hl) = {
                                let s = state.read(cx);
                                (s.open, s.highlight)
                            };
                            if is_open && !candidates.is_empty() {
                                let pick = candidates[hl.min(candidates.len() - 1)].clone();
                                if input.read(cx).value().as_ref() != pick {
                                    input.update(cx, |state, cx| {
                                        state.set_value(pick.clone(), window, cx)
                                    });
                                }
                                state.update(cx, |s, cx| {
                                    s.last_prop = pick.clone();
                                    s.open = false;
                                    cx.notify();
                                });
                                if let Some(f) = &on_change {
                                    f(pick.clone(), window, cx);
                                }
                                if let Some(f) = &on_select {
                                    f(pick, window, cx);
                                }
                            } else {
                                state.update(cx, |s, cx| {
                                    s.open = false;
                                    cx.notify();
                                });
                            }
                        }
                        InputEvent::Blur => {
                            state.update(cx, |s, cx| {
                                if s.open {
                                    s.open = false;
                                    cx.notify();
                                }
                            });
                        }
                        InputEvent::Focus => {}
                    }
                })
            });
        // One Esc closes the dropdown even though the input has
        // focus; IME composition cancel keeps priority.
        let esc = crate::common::esc_intercept(&self.id, window, cx);
        {
            let close_state = state.clone();
            let mut d = esc.borrow_mut();
            d.active = open;
            d.inputs = vec![input.clone()];
            d.focus = None;
            d.on_escape = Some(Rc::new(move |_, cx| {
                close_state.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }));
        }

        let key_state = state.clone();
        let key_items = self.items.clone();
        let key_input = input.clone();
        let down_state = state.clone();
        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .relative()
            .w(px(self.width))
            .h(px(metrics::TEXTBOX_HEIGHT))
            .bg(if disabled {
                scheme.control
            } else {
                scheme.window
            })
            .text_color(scheme.window_text)
            .px(px(metrics::TEXTBOX_PADDING_X + 2.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .when(!disabled, |d| {
                d.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    down_state.update(cx, |s, cx| {
                        if !s.open {
                            s.open = true;
                            s.highlight = 0;
                            cx.notify();
                        }
                    });
                })
                .on_key_down(move |event, _, cx| {
                    // Arrow keys move the candidate highlight; every
                    // other key belongs to the text input.
                    let ks = &event.keystroke;
                    if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
                        return;
                    }
                    if ks.key != "down" && ks.key != "up" {
                        return;
                    }
                    let value = key_input.read(cx).value().to_string();
                    let candidates = filter_items(&key_items, &value);
                    if candidates.is_empty() {
                        return;
                    }
                    let cur = key_state.read(cx).highlight;
                    let dir: isize = if ks.key == "down" { 1 } else { -1 };
                    let next =
                        (cur as isize + dir).clamp(0, candidates.len() as isize - 1) as usize;
                    key_state.update(cx, |s, cx| {
                        s.open = true;
                        s.highlight = next;
                        cx.notify();
                    });
                    cx.stop_propagation();
                })
            })
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .child(gpui_kit::base::input::Input::new(&input)),
            )
            .when(!self.placeholder.is_empty() && text.is_empty(), |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(metrics::TEXTBOX_PADDING_X + 4.0))
                        .child(
                            Label::new(self.placeholder.clone(), scheme).color(scheme.gray_text),
                        ),
                )
            })
            .child(bevel_overlay(BevelStyle::Sunken, scheme));

        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::TopLeft);
        if open && !filtered.is_empty() {
            const VISIBLE: usize = 8;
            let total = filtered.len();
            let start = scroll_start(
                total,
                metrics::LIST_ITEM_HEIGHT,
                VISIBLE as f32 * metrics::LIST_ITEM_HEIGHT,
                highlight,
            );
            let rows: Vec<AnyElement> = filtered
                .into_iter()
                .enumerate()
                .skip(start)
                .take(VISIBLE)
                .map(|(i, item)| {
                    let is_hl = i == highlight;
                    let click_state = state.clone();
                    let hover_state = state.clone();
                    let change = on_change.clone();
                    let select = on_select.clone();
                    let value = item.clone();
                    let row_input = input.clone();
                    div()
                        .id((self.id.clone(), format!("item-{i}")))
                        .h(px(metrics::LIST_ITEM_HEIGHT))
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .when(is_hl, |d| d.bg(scheme.highlight))
                        .on_hover(move |hovered, _, cx| {
                            if *hovered {
                                hover_state.update(cx, |s, cx| {
                                    if s.highlight != i {
                                        s.highlight = i;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        // Mouse-down, not click: the input's deferred
                        // Blur would close the popup before a click
                        // (down+up) could land on the row.
                        .on_mouse_down(gpui_kit::MouseButton::Left, move |_, window, cx| {
                            if row_input.read(cx).value().as_ref() != value {
                                row_input.update(cx, |state, cx| {
                                    state.set_value(value.clone(), window, cx)
                                });
                            }
                            click_state.update(cx, |s, cx| {
                                s.last_prop = value.clone();
                                s.open = false;
                                cx.notify();
                            });
                            if let Some(f) = &change {
                                f(value.clone(), window, cx);
                            }
                            if let Some(f) = &select {
                                f(value.clone(), window, cx);
                            }
                            cx.stop_propagation();
                        })
                        .child(Label::new(item, scheme).color(if is_hl {
                            scheme.highlight_text
                        } else {
                            scheme.window_text
                        }))
                        .into_any_element()
                })
                .collect();
            let out_state = state.clone();
            popup = popup.content(
                base_font(scheme)
                    .id((self.id.clone(), "dropdown"))
                    .relative()
                    .w(px(self.width))
                    .bg(scheme.window)
                    .p(px(metrics::LIST_PADDING))
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(move |_, _, cx| {
                        out_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .children(rows)
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            );
        }
        popup
    }
}

// ------------------------------------------------------------ GridSplitter

struct SplitterState {
    dragging: bool,
    hovered: bool,
    last_pos: f32,
}

#[derive(IntoElement)]
pub struct GridSplitter {
    id: ElementId,
    scheme: Scheme,
    vertical: bool,
    disabled: bool,
    plain: bool,
    on_drag: Option<DeltaHandler>,
}

impl GridSplitter {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            vertical: true,
            disabled: false,
            plain: false,
            on_drag: None,
        }
    }
    /// `true`: vertical bar (divides left/right, drags horizontally).
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    /// Plain face-gray bar with no bevel or grip dots, 4px wide
    /// (Explorer's pane splitter).
    pub fn plain(mut self, plain: bool) -> Self {
        self.plain = plain;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_drag(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for GridSplitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let vertical = self.vertical;
        let disabled = self.disabled;
        let plain = self.plain;
        let state = keyed(&self.id, "state", window, cx, |_, _| SplitterState {
            dragging: false,
            hovered: false,
            last_pos: 0.0,
        });
        let (dragging, hovered) = {
            let s = state.read(cx);
            (s.dragging, s.hovered)
        };
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_drag = self.on_drag;
        let down_state = state.clone();
        let down_focus = focus.clone();
        let hover_state = state.clone();
        let key_drag = on_drag.clone();
        // Shared move/up handlers: attached to the bar itself and to
        // the full-window capture overlay shown while dragging, so
        // the drag keeps tracking outside the bar (SetCapture).
        let move_handler: crate::common::DragMoveHandler = {
            let move_state = state.clone();
            let move_drag = on_drag.clone();
            Rc::new(move |event, window, cx| {
                let delta = move_state.update(cx, |s, _| {
                    if !s.dragging {
                        return 0.0;
                    }
                    let pos = if vertical {
                        f32::from(event.position.x)
                    } else {
                        f32::from(event.position.y)
                    };
                    let delta = pos - s.last_pos;
                    s.last_pos = pos;
                    delta
                });
                if delta != 0.0
                    && let Some(f) = &move_drag
                {
                    f(delta, window, cx);
                }
            })
        };
        let up_handler: crate::common::ClickHandler = {
            let up_state = state.clone();
            Rc::new(move |_, cx| {
                up_state.update(cx, |s, cx| {
                    s.dragging = false;
                    cx.notify();
                });
            })
        };
        let overlay_move = move_handler.clone();
        let overlay_up = up_handler.clone();

        // Grip dots down the centre of the bar.
        let grip = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let cx0 = bounds.origin.x + px((f32::from(bounds.size.width) / 2.0).floor());
                let cy0 = bounds.origin.y + px((f32::from(bounds.size.height) / 2.0).floor());
                for step in [-8.0_f32, 0.0, 8.0] {
                    let (x, y) = if vertical {
                        (cx0 - px(1.0), cy0 + px(step - 1.0))
                    } else {
                        (cx0 + px(step - 1.0), cy0 - px(1.0))
                    };
                    // Emboss: white copy offset (+1,+1) behind the
                    // dark dot (the old order ate the dot's SE pixel).
                    window.paint_quad(fill(
                        Bounds::new(point(x + px(1.0), y + px(1.0)), size(px(2.0), px(2.0))),
                        scheme.control_light_light,
                    ));
                    window.paint_quad(fill(
                        Bounds::new(point(x, y), size(px(2.0), px(2.0))),
                        scheme.control_dark,
                    ));
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .flex_none()
            .bg(scheme.control)
            .when(vertical, |d| {
                d.w(px(if plain { 4.0 } else { metrics::SPLITTER_SIZE }))
                    .self_stretch()
                    .cursor_col_resize()
            })
            .when(!vertical, |d| {
                d.h(px(if plain { 4.0 } else { metrics::SPLITTER_SIZE }))
                    .self_stretch()
                    .cursor_row_resize()
            })
            .when((hovered || dragging) && !disabled, |d| {
                d.bg(gpui_kit::checkerboard(scheme.control_light, 1.0))
            })
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_hover(move |is_hovered, _, cx| {
                        hover_state.update(cx, |s, cx| {
                            if s.hovered != *is_hovered {
                                s.hovered = *is_hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        down_focus.focus(window, cx);
                        let pos = if vertical {
                            f32::from(event.position.x)
                        } else {
                            f32::from(event.position.y)
                        };
                        down_state.update(cx, |s, cx| {
                            s.dragging = true;
                            s.last_pos = pos;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .on_mouse_move(move |event, window, cx| move_handler(event, window, cx))
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        up_handler(window, cx)
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let step = if ks.modifiers.shift { 10.0 } else { 1.0 };
                        let delta = match (vertical, ks.key.as_str()) {
                            (true, "left") | (false, "up") => Some(-step),
                            (true, "right") | (false, "down") => Some(step),
                            _ => None,
                        };
                        if let Some(delta) = delta {
                            if let Some(f) = &key_drag {
                                f(delta, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .when(!plain, |d| {
                d.child(grip).child(bevel_overlay(
                    if dragging {
                        BevelStyle::ThinPressed
                    } else {
                        BevelStyle::ThinRaised
                    },
                    scheme,
                ))
            })
            .when(focused, |d| {
                d.child(focus_rect_overlay(1.0, scheme.control_text))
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

// --------------------------------------------------------------- SplitView

struct SplitViewState {
    ratio: f32,
    last_prop: f32,
    initialized: bool,
}

#[derive(IntoElement)]
pub struct SplitView {
    id: ElementId,
    scheme: Scheme,
    vertical: bool,
    ratio: f32,
    disabled: bool,
    plain_splitter: bool,
    first: Option<AnyElement>,
    second: Option<AnyElement>,
    on_ratio: Option<DeltaHandler>,
}

impl SplitView {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            vertical: true,
            ratio: 0.5,
            disabled: false,
            plain_splitter: false,
            first: None,
            second: None,
            on_ratio: None,
        }
    }
    /// `true`: side-by-side panes with a vertical splitter.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio.clamp(0.05, 0.95);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Plain 4px face-gray splitter (Explorer panes).
    pub fn plain_splitter(mut self, plain: bool) -> Self {
        self.plain_splitter = plain;
        self
    }
    pub fn first(mut self, element: impl IntoElement) -> Self {
        self.first = Some(element.into_any_element());
        self
    }
    pub fn second(mut self, element: impl IntoElement) -> Self {
        self.second = Some(element.into_any_element());
        self
    }
    pub fn on_ratio(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_ratio = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SplitView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let vertical = self.vertical;
        let state = keyed(&self.id, "state", window, cx, |_, _| SplitViewState {
            ratio: 0.5,
            last_prop: 0.5,
            initialized: false,
        });
        let ratio = state.update(cx, |s, _| {
            if !s.initialized || (s.last_prop - self.ratio).abs() > f32::EPSILON {
                s.ratio = self.ratio;
                s.last_prop = self.ratio;
                s.initialized = true;
            }
            s.ratio
        });
        // Container bounds captured in prepaint for drag math.
        let bounds_state = keyed(&self.id, "bounds", window, cx, |_, _| Bounds::default());
        let capture = bounds_state.clone();
        let drag_state = state.clone();
        let drag_bounds = bounds_state.clone();
        let on_ratio = self.on_ratio;

        let first_pane = div()
            .relative()
            .flex_none()
            .overflow_hidden()
            .when(vertical, |d| d.w(relative(ratio)))
            .when(!vertical, |d| d.h(relative(ratio)))
            .children(self.first);
        let second_pane = div()
            .relative()
            .flex_1()
            .overflow_hidden()
            .children(self.second);

        // No h_full/w_full on the cross axis: in a flex column that
        // collapses the container (and the splitter) to zero height.
        // The panes size the cross axis; stretch gives the splitter
        // its full length.
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .flex()
            .when(vertical, |d| d.flex_row().w_full())
            .when(!vertical, |d| d.flex_col().h_full())
            .child(
                canvas(
                    move |bounds, _, cx| {
                        capture.update(cx, |b, _| *b = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(first_pane)
            .child(
                GridSplitter::new((self.id.clone(), "splitter"), scheme)
                    .vertical(vertical)
                    .plain(self.plain_splitter)
                    .disabled(self.disabled)
                    .on_drag(move |delta, window, cx| {
                        let bounds = *drag_bounds.read(cx);
                        let total = if vertical {
                            f32::from(bounds.size.width)
                        } else {
                            f32::from(bounds.size.height)
                        };
                        if total <= 0.0 {
                            return;
                        }
                        let next = drag_state.update(cx, |s, cx| {
                            s.ratio = (s.ratio + delta / total).clamp(0.05, 0.95);
                            s.last_prop = s.ratio;
                            cx.notify();
                            s.ratio
                        });
                        if let Some(f) = &on_ratio {
                            f(next, window, cx);
                        }
                    }),
            )
            .child(second_pane)
    }
}

// ---------------------------------------------------------------- Carousel

struct CarouselState {
    selected: usize,
    last_prop: usize,
    initialized: bool,
}

fn wrap_index(current: usize, delta: isize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (current as isize + delta).rem_euclid(count as isize) as usize
}

/// Pixel-art slide: banded sky gradient, square sun, stepped hills, stars.
/// Palette rotates by slide index so slides are visibly distinct.
fn slide_art(index: usize) -> AnyElement {
    const SKIES: [(u32, u32, u32); 6] = [
        (0x1084d0, 0x87ceeb, 0x008080),
        (0x000080, 0x3f48cc, 0x00401d),
        (0x800000, 0xed7d31, 0x420000),
        (0x008080, 0x99d9ea, 0x213f21),
        (0x484060, 0xa349a4, 0x2c2c54),
        (0x808000, 0xdedea0, 0x599764),
    ];
    let (top, bottom, ground) = SKIES[index % SKIES.len()];
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let lerp = |a: u32, b: u32, t: f32| -> Rgb {
                let ch = |shift: u32| -> u32 {
                    let av = ((a >> shift) & 0xff) as f32;
                    let bv = ((b >> shift) & 0xff) as f32;
                    (av + (bv - av) * t).round() as u32
                };
                Rgb((ch(16) << 16) | (ch(8) << 8) | ch(0))
            };
            let horizon = (h * 0.72).round();
            let bands = 12.0;
            for i in 0..bands as usize {
                let t = i as f32 / (bands - 1.0);
                let by = (horizon * i as f32 / bands).round();
                let bh = (horizon * (i as f32 + 1.0) / bands).round() - by;
                window.paint_quad(fill(
                    Bounds::new(point(x, y + px(by)), size(px(w), px(bh))),
                    lerp(top, bottom, t),
                ));
            }
            // Stars / sparkle pixels, deterministic per slide.
            let mut seed = (index as u32).wrapping_mul(2654435761).wrapping_add(97);
            for _ in 0..40 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let sx = (seed >> 8) as f32 % w.max(1.0);
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let sy = (seed >> 8) as f32 % horizon.max(1.0);
                window.paint_quad(fill(
                    Bounds::new(point(x + px(sx), y + px(sy)), size(px(1.0), px(1.0))),
                    Rgb(0xffffff),
                ));
            }
            // Square sun with a 1px darker rim.
            let sun = (h * 0.22).round().max(8.0);
            let sun_x = (w * 0.68).round();
            let sun_y = (h * 0.14).round();
            window.paint_quad(fill(
                Bounds::new(point(x + px(sun_x), y + px(sun_y)), size(px(sun), px(sun))),
                Rgb(0xfff200),
            ));
            window.paint_quad(fill(
                Bounds::new(
                    point(x + px(sun_x), y + px(sun_y + sun - 1.0)),
                    size(px(sun), px(1.0)),
                ),
                Rgb(0xffc90e),
            ));
            // Stepped hills down to the ground band.
            let steps = 16usize;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let hill_y = (horizon
                    - (1.0 - (t * std::f32::consts::PI).sin()) * h * 0.10
                    - ((i * 7 + index * 3) % 5) as f32)
                    .round();
                let col_w = (w / steps as f32).ceil();
                window.paint_quad(fill(
                    Bounds::new(
                        point(x + px((t * w).round()), y + px(hill_y)),
                        size(px(col_w), px(h - hill_y)),
                    ),
                    Rgb(ground),
                ));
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
pub struct Carousel {
    id: ElementId,
    scheme: Scheme,
    slides: Vec<String>,
    selected: usize,
    width: f32,
    height: f32,
    disabled: bool,
    on_select: Option<UsizeHandler>,
}

impl Carousel {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            slides: Vec::new(),
            selected: 0,
            width: 260.0,
            height: 160.0,
            disabled: false,
            on_select: None,
        }
    }
    pub fn slides(mut self, slides: Vec<String>) -> Self {
        self.slides = slides;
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
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let count = self.slides.len();
        let state = keyed(&self.id, "state", window, cx, |_, _| CarouselState {
            selected: 0,
            last_prop: 0,
            initialized: false,
        });
        let selected = state.update(cx, |s, _| {
            if !s.initialized || s.last_prop != self.selected {
                s.selected = self.selected;
                s.last_prop = self.selected;
                s.initialized = true;
            }
            if count == 0 {
                0
            } else {
                s.selected.min(count - 1)
            }
        });
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_select = self.on_select;
        let label = self.slides.get(selected).cloned().unwrap_or_default();

        let go = |state: Entity<CarouselState>,
                  handler: Option<UsizeHandler>,
                  target: usize|
         -> Box<ClickHandlerFn> {
            Box::new(move |window, cx| {
                state.update(cx, |s, cx| {
                    s.selected = target;
                    s.last_prop = target;
                    cx.notify();
                });
                if let Some(f) = &handler {
                    f(target, window, cx);
                }
            })
        };

        let nav_button = |id: (ElementId, &'static str),
                          kind: Triangle,
                          target: usize,
                          state: Entity<CarouselState>,
                          handler: Option<UsizeHandler>| {
            let action = go(state, handler, target);
            div()
                .id(id)
                .relative()
                .w(px(metrics::BUTTON_HEIGHT))
                .h(px(metrics::BUTTON_HEIGHT))
                .flex_none()
                .bg(scheme.control)
                .when(!disabled && count > 1, |d| {
                    d.on_click(move |_, window, cx| action(window, cx))
                })
                .child(triangle(kind, scheme))
                .child(bevel_overlay(BevelStyle::Raised, scheme))
        };

        let key_state = state.clone();
        let key_select = on_select.clone();
        let indicators: Vec<AnyElement> = (0..count)
            .map(|i| {
                let action = go(state.clone(), on_select.clone(), i);
                div()
                    .id((self.id.clone(), format!("dot-{i}")))
                    .relative()
                    .w(px(9.0))
                    .h(px(9.0))
                    .flex_none()
                    .bg(if i == selected {
                        scheme.highlight
                    } else {
                        scheme.window
                    })
                    .when(!disabled, |d| {
                        d.on_click(move |_, window, cx| action(window, cx))
                    })
                    .child(bevel_overlay(BevelStyle::Etched, scheme))
                    .into_any_element()
            })
            .collect();

        base_font(scheme)
            .id(self.id.clone())
            .w(px(self.width))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        if count == 0 {
                            return;
                        }
                        let target = match event.keystroke.key.as_str() {
                            "left" => Some(wrap_index(selected, -1, count)),
                            "right" => Some(wrap_index(selected, 1, count)),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            _ => None,
                        };
                        if let Some(target) = target {
                            key_state.update(cx, |s, cx| {
                                s.selected = target;
                                s.last_prop = target;
                                cx.notify();
                            });
                            if let Some(f) = &key_select {
                                f(target, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .h(px(self.height))
                    .bg(scheme.window)
                    .overflow_hidden()
                    .when(count > 0, |d| d.child(slide_art(selected)))
                    .when(count == 0, |d| {
                        d.flex()
                            .items_center()
                            .justify_center()
                            .child(Label::new("(no slides)", scheme).disabled(true))
                    })
                    .when(count > 0, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(6.0))
                                .bottom(px(6.0))
                                .relative()
                                .bg(scheme.control)
                                .px(px(6.0))
                                .py(px(2.0))
                                .child(Label::new(label, scheme).bold(true))
                                .child(bevel_overlay(BevelStyle::ThinRaised, scheme)),
                        )
                    })
                    .child(bevel_overlay(BevelStyle::Sunken, scheme))
                    .when(focused, |d| {
                        d.child(focus_rect_overlay(3.0, scheme.control_text))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(nav_button(
                        (self.id.clone(), "prev"),
                        Triangle::Left,
                        wrap_index(selected, -1, count),
                        state.clone(),
                        on_select.clone(),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .children(indicators),
                    )
                    .child(nav_button(
                        (self.id.clone(), "next"),
                        Triangle::Right,
                        wrap_index(selected, 1, count),
                        state.clone(),
                        on_select.clone(),
                    )),
            )
    }
}

// ---------------------------------------------------------------- DataGrid

#[cfg(feature = "datagrid")]
struct DataGridState {
    scroll: usize,
    sort_col: Option<usize>,
    sort_asc: bool,
    /// (display row, column) currently being edited in the inline
    /// gpui-base input; the text itself lives in that input.
    edit: Option<(usize, usize)>,
}

/// Display order of row indices after applying the header sort.
#[cfg(feature = "datagrid")]
fn sorted_indices(rows: &[Vec<String>], sort_col: Option<usize>, asc: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len()).collect();
    if let Some(col) = sort_col {
        order.sort_by(|&a, &b| {
            let av = rows[a].get(col).map(String::as_str).unwrap_or("");
            let bv = rows[b].get(col).map(String::as_str).unwrap_or("");
            // Numeric-aware so "2" sorts before "10".
            let ord = match (av.parse::<f64>(), bv.parse::<f64>()) {
                (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                _ => av.cmp(bv),
            };
            if asc { ord } else { ord.reverse() }
        });
    }
    order
}

#[cfg(feature = "datagrid")]
pub type EditHandler = Rc<dyn Fn(usize, usize, String, &mut Window, &mut App)>;

#[cfg(feature = "datagrid")]
#[derive(IntoElement)]
pub struct DataGrid {
    id: ElementId,
    scheme: Scheme,
    columns: Vec<(String, f32)>,
    rows: Vec<Vec<String>>,
    selected: Option<usize>,
    height: f32,
    disabled: bool,
    on_select: Option<UsizeHandler>,
    on_sort: Option<UsizeHandler>,
    on_edit: Option<EditHandler>,
}

#[cfg(feature = "datagrid")]
impl DataGrid {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            columns: Vec::new(),
            rows: Vec::new(),
            selected: None,
            height: 180.0,
            disabled: false,
            on_select: None,
            on_sort: None,
            on_edit: None,
        }
    }
    pub fn columns(mut self, columns: Vec<(String, f32)>) -> Self {
        self.columns = columns;
        self
    }
    pub fn rows(mut self, rows: Vec<Vec<String>>) -> Self {
        self.rows = rows;
        self
    }
    pub fn selected(mut self, selected: Option<usize>) -> Self {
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
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_sort(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }
    pub fn on_edit(
        mut self,
        f: impl Fn(usize, usize, String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(f));
        self
    }
}

#[cfg(feature = "datagrid")]
impl RenderOnce for DataGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let state = keyed(&self.id, "state", window, cx, |_, _| DataGridState {
            scroll: 0,
            sort_col: None,
            sort_asc: true,
            edit: None,
        });
        let count = self.rows.len();
        let body_h = (self.height - metrics::HEADER_HEIGHT - 4.0).max(metrics::DATAGRID_ROW_HEIGHT);
        let visible = ((body_h / metrics::DATAGRID_ROW_HEIGHT).floor() as usize).max(1);
        let (scroll, sort_col, sort_asc, edit) = {
            let s = state.read(cx);
            (
                clamp_scroll(s.scroll, count, visible),
                s.sort_col,
                s.sort_asc,
                s.edit,
            )
        };
        let order = sorted_indices(&self.rows, sort_col, sort_asc);
        // Selection is a display-row index.
        let selected = self.selected.filter(|&i| i < count);
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_select = self.on_select;
        let on_sort = self.on_sort;
        let on_edit = self.on_edit;
        let total_w: f32 = self.columns.iter().map(|(_, w)| *w).sum();
        // Inline editor: a real gpui-base input (caret, selection,
        // clipboard, IME). Enter and focus loss commit, Esc cancels.
        let edit_input = inline_input(&self.id, window, cx);
        let edit_cell = callback_cell::<(Option<EditHandler>, gpui_kit::FocusHandle)>(
            &self.id,
            "edit-callback",
            window,
            cx,
        );
        *edit_cell.borrow_mut() = Some((on_edit.clone(), focus.clone()));
        let _edit_subscription =
            window.use_keyed_state((self.id.clone(), "edit-subscription"), cx, |window, cx| {
                let cell = edit_cell.clone();
                let state = state.clone();
                let input = edit_input.clone();
                cx.subscribe_in(
                    &edit_input.clone(),
                    window,
                    move |_, _, event, window, cx| {
                        use gpui_kit::base::input::InputEvent;
                        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                            return;
                        }
                        // Take the edit so Enter-then-blur commits once.
                        let taken = state.update(cx, |s, cx| {
                            let taken = s.edit.take();
                            if taken.is_some() {
                                cx.notify();
                            }
                            taken
                        });
                        if let Some((row, col)) = taken {
                            let value = input.read(cx).value().to_string();
                            if let Some((handler, grid_focus)) = cell.borrow().clone() {
                                grid_focus.focus(window, cx);
                                if let Some(f) = handler {
                                    f(row, col, value, window, cx);
                                }
                            }
                        }
                    },
                )
            });
        let esc = crate::common::esc_intercept(&self.id, window, cx);
        {
            let cancel_state = state.clone();
            let grid_focus = focus.clone();
            let mut d = esc.borrow_mut();
            d.active = edit.is_some();
            d.inputs = vec![edit_input.clone()];
            d.focus = None;
            d.on_escape = Some(Rc::new(move |window, cx| {
                cancel_state.update(cx, |s, cx| {
                    s.edit = None;
                    cx.notify();
                });
                grid_focus.focus(window, cx);
            }));
        }

        // Header: one raised button per column, click toggles sort.
        let header_cells: Vec<AnyElement> = self
            .columns
            .iter()
            .enumerate()
            .map(|(col, (title, width))| {
                let click_state = state.clone();
                let handler = on_sort.clone();
                let sort_arrow = if sort_col == Some(col) {
                    Some(if sort_asc {
                        Triangle::Up
                    } else {
                        Triangle::Down
                    })
                } else {
                    None
                };
                div()
                    .id((self.id.clone(), format!("head-{col}")))
                    .relative()
                    .w(px(*width))
                    .h(px(metrics::HEADER_HEIGHT))
                    .flex_none()
                    .bg(scheme.control)
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .when(!disabled, |d| {
                        d.on_click(move |_, window, cx| {
                            click_state.update(cx, |s, cx| {
                                if s.sort_col == Some(col) {
                                    s.sort_asc = !s.sort_asc;
                                } else {
                                    s.sort_col = Some(col);
                                    s.sort_asc = true;
                                }
                                cx.notify();
                            });
                            if let Some(f) = &handler {
                                f(col, window, cx);
                            }
                        })
                    })
                    .child(Label::new(title.clone(), scheme).disabled(disabled))
                    .when_some(sort_arrow, |d, kind| {
                        d.child(div().relative().w(px(11.0)).h_full().flex_none().child(
                            crate::controls::triangle_colored(
                                kind,
                                if disabled {
                                    scheme.gray_text
                                } else {
                                    scheme.control_text
                                },
                            ),
                        ))
                    })
                    .child(bevel_overlay(BevelStyle::AltRaised, scheme))
                    .into_any_element()
            })
            .collect();

        // Body: only the visible window of rows is built (virtualized).
        let row_elements: Vec<AnyElement> = (scroll..(scroll + visible).min(count))
            .map(|display_row| {
                let data_row = order[display_row];
                let is_sel = selected == Some(display_row);
                let cells: Vec<AnyElement> = self
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(col, (_, width))| {
                        let value = self
                            .rows
                            .get(data_row)
                            .and_then(|r| r.get(col))
                            .cloned()
                            .unwrap_or_default();
                        let editing = edit.is_some_and(|(r, c)| r == display_row && c == col);
                        let click_state = state.clone();
                        let click_input = edit_input.clone();
                        let click_value = value.clone();
                        let select_handler = on_select.clone();
                        div()
                            .id((self.id.clone(), format!("cell-{display_row}-{col}")))
                            .relative()
                            .w(px(*width))
                            .h_full()
                            .flex_none()
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .when(editing, |d| d.bg(scheme.window))
                            .when(!disabled && !editing, |d| {
                                d.on_click(move |event, window, cx| {
                                    if event.click_count() >= 2 {
                                        click_state.update(cx, |s, cx| {
                                            s.edit = Some((display_row, col));
                                            cx.notify();
                                        });
                                        crate::common::begin_inline_edit(
                                            &click_input,
                                            &click_value,
                                            window,
                                            cx,
                                        );
                                    } else if let Some(f) = &select_handler {
                                        f(display_row, window, cx);
                                    }
                                })
                            })
                            .when(editing, |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .h_full()
                                        .child(gpui_kit::base::input::Input::new(&edit_input)),
                                )
                            })
                            .when(!editing, |d| {
                                d.child(Label::new(value.clone(), scheme).disabled(disabled).color(
                                    if is_sel {
                                        scheme.highlight_text
                                    } else {
                                        scheme.window_text
                                    },
                                ))
                            })
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .right_0()
                                    .w(px(1.0))
                                    .h_full()
                                    .bg(scheme.control_light),
                            )
                            .when(editing, |d| {
                                d.child(bevel_overlay(BevelStyle::Sunken, scheme))
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id((self.id.clone(), format!("row-{display_row}")))
                    .relative()
                    .w(px(total_w))
                    .h(px(metrics::DATAGRID_ROW_HEIGHT))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .when(is_sel, |d| d.bg(scheme.highlight))
                    .children(cells)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .bottom_0()
                            .w_full()
                            .h(px(1.0))
                            .bg(scheme.control_light),
                    )
                    .when(is_sel && focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                    })
                    .into_any_element()
            })
            .collect();

        let key_state = state.clone();
        let key_select = on_select.clone();
        let key_rows = self.rows.clone();
        let key_order = order.clone();
        let key_input = edit_input.clone();
        let wheel_state = state.clone();
        let scroll_state = state.clone();
        let max_scroll = count.saturating_sub(visible);

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(self.height))
            .bg(scheme.window)
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_scroll(move |event, _, cx| {
                        let rows = wheel_rows(&event.delta, metrics::DATAGRID_ROW_HEIGHT);
                        if rows != 0 {
                            wheel_state.update(cx, |s, cx| {
                                s.scroll = clamp_scroll(
                                    (s.scroll as isize + rows).max(0) as usize,
                                    count,
                                    visible,
                                );
                                cx.notify();
                            });
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
                            return;
                        }
                        // While editing, keys belong to the inline
                        // input (Esc is intercepted separately).
                        if key_state.read(cx).edit.is_some() {
                            return;
                        }
                        if count == 0 {
                            return;
                        }
                        let cur = selected.unwrap_or(0);
                        if ks.key == "enter" || ks.key == "f2" {
                            // Edit the first column of the selected row.
                            if let Some(value) = key_rows
                                .get(key_order.get(cur).copied().unwrap_or(cur))
                                .and_then(|r| r.first())
                                .cloned()
                            {
                                key_state.update(cx, |s, cx| {
                                    s.edit = Some((cur, 0));
                                    cx.notify();
                                });
                                crate::common::begin_inline_edit(&key_input, &value, window, cx);
                                cx.stop_propagation();
                            }
                            return;
                        }
                        let next = match ks.key.as_str() {
                            "down" => Some((cur + 1).min(count - 1)),
                            "up" => Some(cur.saturating_sub(1)),
                            "pagedown" => Some((cur + visible).min(count - 1)),
                            "pageup" => Some(cur.saturating_sub(visible)),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            _ => None,
                        };
                        if let Some(next) = next {
                            key_state.update(cx, |s, cx| {
                                if next < s.scroll {
                                    s.scroll = next;
                                } else if next >= s.scroll + visible {
                                    s.scroll = next + 1 - visible;
                                }
                                s.scroll = clamp_scroll(s.scroll, count, visible);
                                cx.notify();
                            });
                            if let Some(f) = &key_select {
                                f(next, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .overflow_hidden()
                            .children(header_cells),
                    )
                    .child(
                        div()
                            .w(px(metrics::SCROLLBAR_SIZE))
                            .flex_none()
                            .bg(scheme.control),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .children(row_elements)
                            .when(count == 0, |d| {
                                d.child(
                                    div()
                                        .p(px(6.0))
                                        .child(Label::new("(no rows)", scheme).disabled(true)),
                                )
                            }),
                    )
                    .child(
                        ScrollBar::new((self.id.clone(), "scroll"), scheme)
                            .vertical(true)
                            .value(if max_scroll > 0 {
                                scroll as f32 / max_scroll as f32
                            } else {
                                0.0
                            })
                            .thumb_fraction(if count > 0 {
                                visible as f32 / count as f32
                            } else {
                                1.0
                            })
                            .on_change(move |value, _, cx| {
                                scroll_state.update(cx, |s, cx| {
                                    s.scroll = (value * max_scroll as f32).round() as usize;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ------------------------------------------------------------- ColorPicker

#[cfg(feature = "colorpicker")]
struct ColorPickerState {
    open: bool,
    highlight: usize,
    last_prop: Option<Rgb>,
}

/// Parse `#RRGGBB` (the `#` is optional). Anything else is rejected
/// so the caller can revert the field to the current color.
#[cfg(feature = "colorpicker")]
fn parse_hex_color(text: &str) -> Option<Rgb> {
    let digits = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(Rgb)
}

/// 48-color classic palette (8 columns x 6 rows), MS Paint / Win98 style.
#[cfg(feature = "colorpicker")]
const PALETTE: [u32; 48] = [
    0x000000, 0x800000, 0x808000, 0x008000, 0x008080, 0x000080, 0x800080, 0x808080, 0xc0c0c0,
    0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xffffff, 0x7f7f7f, 0x880015,
    0xed1c24, 0xff7f27, 0xfff200, 0x22b14c, 0x00a2e8, 0x3f48cc, 0xa349a4, 0xc3c3c3, 0xb97a57,
    0xffaec9, 0xffc90e, 0xefe4b0, 0xb5e61d, 0x99d9ea, 0x7092be, 0xc8bfe7, 0x420000, 0x800040,
    0x804000, 0x004040, 0x004080, 0x400080, 0x804040, 0x808040, 0x408040, 0x408080, 0x406080,
    0x604080, 0x606060, 0xa0a0a0,
];

#[cfg(feature = "colorpicker")]
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    scheme: Scheme,
    value: Rgb,
    disabled: bool,
    on_change: Option<RgbHandler>,
}

#[cfg(feature = "colorpicker")]
impl ColorPicker {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: Rgb(0x000000),
            disabled: false,
            on_change: None,
        }
    }
    pub fn value(mut self, value: Rgb) -> Self {
        self.value = value;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_change(mut self, f: impl Fn(Rgb, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

#[cfg(feature = "colorpicker")]
impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let value = self.value;
        let state = keyed(&self.id, "state", window, cx, |_, _| ColorPickerState {
            open: false,
            highlight: 0,
            last_prop: None,
        });
        // HEX field: a real gpui-base input. Enter / focus loss
        // commits a valid #RRGGBB; invalid text reverts to the
        // current color. External value changes rewrite the field.
        let hex_input = inline_input(&self.id, window, cx);
        let hex_cell =
            callback_cell::<(Option<RgbHandler>, Rgb)>(&self.id, "hex-callback", window, cx);
        *hex_cell.borrow_mut() = Some((self.on_change.clone(), value));
        let _hex_subscription =
            window.use_keyed_state((self.id.clone(), "hex-subscription"), cx, |window, cx| {
                let cell = hex_cell.clone();
                let input = hex_input.clone();
                cx.subscribe_in(
                    &hex_input.clone(),
                    window,
                    move |_, _, event, window, cx| {
                        use gpui_kit::base::input::InputEvent;
                        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                            return;
                        }
                        let Some((handler, current)) = cell.borrow().clone() else {
                            return;
                        };
                        let text = input.read(cx).value().to_string();
                        match parse_hex_color(&text) {
                            Some(color) => {
                                if let Some(f) = handler {
                                    f(color, window, cx);
                                }
                            }
                            None => {
                                // Revert to the current color.
                                let revert = format!("#{:06X}", current.0);
                                input.update(cx, |state, cx| state.set_value(revert, window, cx));
                            }
                        }
                    },
                )
            });
        let prop_changed = state.update(cx, |s, _| {
            let changed = s.last_prop != Some(value);
            s.last_prop = Some(value);
            changed
        });
        if prop_changed {
            let text = format!("#{:06X}", value.0);
            if hex_input.read(cx).value().as_ref() != text {
                hex_input.update(cx, |state, cx| state.set_value(text, window, cx));
            }
        }
        let (open, highlight) = {
            let s = state.read(cx);
            (s.open && !disabled, s.highlight.min(PALETTE.len() - 1))
        };
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_change = self.on_change;

        let down_state = state.clone();
        let down_focus = focus.clone();
        let key_state = state.clone();
        let key_change = on_change.clone();
        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .relative()
            .flex_none()
            .h(px(metrics::BUTTON_HEIGHT))
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .pl(px(4.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        down_focus.focus(window, cx);
                        down_state.update(cx, |s, cx| {
                            s.open = !s.open;
                            if s.open
                                && let Some(i) = PALETTE.iter().position(|&c| Rgb(c) == value)
                            {
                                s.highlight = i;
                            }
                            cx.notify();
                        });
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        let (is_open, hl) = {
                            let s = key_state.read(cx);
                            (s.open, s.highlight)
                        };
                        match ks.key.as_str() {
                            "escape" if is_open => {
                                key_state.update(cx, |s, cx| {
                                    s.open = false;
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }
                            "enter" | "space" => {
                                if is_open {
                                    let picked = Rgb(PALETTE[hl.min(PALETTE.len() - 1)]);
                                    key_state.update(cx, |s, cx| {
                                        s.open = false;
                                        cx.notify();
                                    });
                                    if let Some(f) = &key_change {
                                        f(picked, window, cx);
                                    }
                                } else {
                                    key_state.update(cx, |s, cx| {
                                        s.open = true;
                                        cx.notify();
                                    });
                                }
                                cx.stop_propagation();
                            }
                            "left" | "right" | "up" | "down" if is_open => {
                                let delta: isize = match ks.key.as_str() {
                                    "left" => -1,
                                    "right" => 1,
                                    "up" => -8,
                                    _ => 8,
                                };
                                let next = (hl as isize + delta)
                                    .clamp(0, PALETTE.len() as isize - 1)
                                    as usize;
                                key_state.update(cx, |s, cx| {
                                    s.highlight = next;
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }
                            _ => {}
                        }
                    })
            })
            .child(
                div()
                    .relative()
                    .w(px(28.0))
                    .h(px(14.0))
                    .flex_none()
                    .bg(value)
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(Label::new(format!("#{:06X}", value.0), scheme).disabled(disabled))
            .child(
                div()
                    .relative()
                    .w(px(metrics::SPLIT_BUTTON_ARROW_WIDTH))
                    .h_full()
                    .flex_none()
                    .child(triangle(Triangle::Down, scheme)),
            )
            .child(bevel_overlay(
                if open {
                    BevelStyle::RaisedPressed
                } else {
                    BevelStyle::Raised
                },
                scheme,
            ))
            .when(focused, |d| {
                d.child(focus_rect_overlay(4.0, scheme.control_text))
            });

        let mut popup = Popup::new((self.id.clone(), "popup"), trigger)
            .anchor(Anchor::TopLeft)
            .flex_none();
        if open {
            let cells: Vec<AnyElement> = PALETTE
                .iter()
                .enumerate()
                .map(|(i, &color)| {
                    let click_state = state.clone();
                    let hover_state = state.clone();
                    let handler = on_change.clone();
                    div()
                        .id((self.id.clone(), format!("swatch-{i}")))
                        .relative()
                        .w(px(18.0))
                        .h(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(i == highlight, |d| d.bg(scheme.highlight))
                        .on_hover(move |hovered, _, cx| {
                            if *hovered {
                                hover_state.update(cx, |s, cx| {
                                    if s.highlight != i {
                                        s.highlight = i;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .on_click(move |_, window, cx| {
                            click_state.update(cx, |s, cx| {
                                s.open = false;
                                s.highlight = i;
                                cx.notify();
                            });
                            if let Some(f) = &handler {
                                f(Rgb(color), window, cx);
                            }
                        })
                        .child(
                            div()
                                .relative()
                                .w(px(14.0))
                                .h(px(14.0))
                                .bg(Rgb(color))
                                .child(bevel_overlay(BevelStyle::Etched, scheme)),
                        )
                        .into_any_element()
                })
                .collect();
            let mut cells = cells.into_iter();
            let rows: Vec<AnyElement> = (0..6)
                .map(|_| {
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(2.0))
                        .children(cells.by_ref().take(8).collect::<Vec<_>>())
                        .into_any_element()
                })
                .collect();

            // Custom color: R/G/B steppers adjusting the current value.
            let channels: [(&str, u8); 3] = [("R", value.r()), ("G", value.g()), ("B", value.b())];
            let custom_rows: Vec<AnyElement> = channels
                .into_iter()
                .enumerate()
                .map(|(ch, (name, amount))| {
                    let step_button = |label: &'static str, delta: i32| {
                        let handler = on_change.clone();
                        div()
                            .id((self.id.clone(), format!("ch{ch}-{label}")))
                            .relative()
                            .w(px(16.0))
                            .h(px(16.0))
                            .flex_none()
                            .bg(scheme.control)
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, window, cx| {
                                let adjust = |v: u8| (v as i32 + delta).clamp(0, 255) as u32;
                                let next = match ch {
                                    0 => Rgb((adjust(value.r()) << 16)
                                        | ((value.g() as u32) << 8)
                                        | value.b() as u32),
                                    1 => Rgb(((value.r() as u32) << 16)
                                        | (adjust(value.g()) << 8)
                                        | value.b() as u32),
                                    _ => Rgb(((value.r() as u32) << 16)
                                        | ((value.g() as u32) << 8)
                                        | adjust(value.b())),
                                };
                                if let Some(f) = &handler {
                                    f(next, window, cx);
                                }
                            })
                            .child(crate::glyph::plus_minus_glyph(label == "+", scheme))
                            .child(bevel_overlay(BevelStyle::AltRaised, scheme))
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(div().w(px(12.0)).child(Label::new(name, scheme)))
                        .child(step_button("-", -8))
                        .child(
                            div()
                                .relative()
                                .w(px(36.0))
                                .h(px(16.0))
                                .bg(scheme.window)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Label::new(format!("{amount}"), scheme))
                                .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                        )
                        .child(step_button("+", 8))
                        .into_any_element()
                })
                .collect();

            let out_state = state.clone();
            popup = popup.content(
                base_font(scheme)
                    .id((self.id.clone(), "panel"))
                    .relative()
                    .bg(scheme.control)
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .on_mouse_down_out(move |_, _, cx| {
                        out_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .children(rows)
                    .child(etched_line(scheme))
                    .child(Label::new("カスタム カラー", scheme).bold(true))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .relative()
                                    .w(px(40.0))
                                    .h(px(52.0))
                                    .flex_none()
                                    .bg(value)
                                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                            )
                            .child(div().flex().flex_col().gap(px(2.0)).children(custom_rows)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().w(px(36.0)).child(Label::new("HEX:", scheme)))
                            .child(
                                div()
                                    .w(px(84.0))
                                    .child(TextBox::new(hex_input.clone(), scheme)),
                            ),
                    )
                    .child(bevel_overlay(BevelStyle::Raised, scheme)),
            );
        }
        popup
    }
}

// --------------------------------------------------------------- DockPanel
//
// Scope: tab switching, collapse, and a two-pane split with a draggable
// splitter all work. Drag-to-dock rearrangement (tear-off / drop targets)
// is out of scope for this batch.

#[cfg(feature = "dock")]
struct DockPanelState {
    selected: usize,
    collapsed: bool,
    split: bool,
    ratio: f32,
}

#[cfg(feature = "dock")]
#[derive(IntoElement)]
pub struct DockPanel {
    id: ElementId,
    scheme: Scheme,
    titles: Vec<String>,
    children: Vec<AnyElement>,
}

#[cfg(feature = "dock")]
impl DockPanel {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            titles: Vec::new(),
            children: Vec::new(),
        }
    }
    /// Tab titles, in child order. Children are opaque elements, so the
    /// panel cannot read a `DockPane`'s title back; without this, tabs are
    /// numbered.
    pub fn titles(mut self, titles: Vec<String>) -> Self {
        self.titles = titles;
        self
    }
}

#[cfg(feature = "dock")]
impl ParentElement for DockPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[cfg(feature = "dock")]
impl RenderOnce for DockPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let count = self.children.len();
        let state = keyed(&self.id, "state", window, cx, |_, _| DockPanelState {
            selected: 0,
            collapsed: false,
            split: false,
            ratio: 0.5,
        });
        let (selected, collapsed, split, ratio) = {
            let s = state.read(cx);
            (
                if count == 0 {
                    0
                } else {
                    s.selected.min(count - 1)
                },
                s.collapsed,
                s.split && count >= 2,
                s.ratio,
            )
        };

        let tabs: Vec<AnyElement> = (0..count)
            .map(|i| {
                let click_state = state.clone();
                let title = self
                    .titles
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("ペイン {}", i + 1));
                let active = i == selected;
                div()
                    .id((self.id.clone(), format!("tab-{i}")))
                    .relative()
                    .h(px(metrics::TAB_HEIGHT))
                    .px(px(metrics::TAB_PADDING_X + 2.0))
                    .flex()
                    .items_center()
                    .bg(if active {
                        scheme.active_caption
                    } else {
                        scheme.control
                    })
                    .on_click(move |_, _, cx| {
                        click_state.update(cx, |s, cx| {
                            s.selected = i;
                            cx.notify();
                        });
                    })
                    .child(Label::new(title, scheme).bold(active).color(if active {
                        scheme.active_caption_text
                    } else {
                        scheme.control_text
                    }))
                    .child(bevel_overlay(
                        if active {
                            BevelStyle::ThinPressed
                        } else {
                            BevelStyle::ThinRaised
                        },
                        scheme,
                    ))
                    .into_any_element()
            })
            .collect();

        let header_button =
            |id: (ElementId, &'static str), glyph: &'static str, action: Box<dyn Fn(&mut App)>| {
                div()
                    .id(id)
                    .relative()
                    .w(px(16.0))
                    .h(px(16.0))
                    .flex_none()
                    .bg(scheme.control)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, _, cx| action(cx))
                    .child(Label::new(glyph, scheme))
                    .child(bevel_overlay(BevelStyle::Raised, scheme))
            };
        let split_state = state.clone();
        let collapse_state = state.clone();

        let mut children = self.children.into_iter();
        let body: AnyElement = if collapsed || count == 0 {
            div().into_any_element()
        } else if split {
            let second_index = (selected + 1) % count;
            let mut first = None;
            let mut second = None;
            for (i, child) in children.by_ref().enumerate() {
                if i == selected {
                    first = Some(child);
                } else if i == second_index {
                    second = Some(child);
                }
            }
            let ratio_state = state.clone();
            SplitView::new((self.id.clone(), "split"), scheme)
                .vertical(true)
                .ratio(ratio)
                .first(div().size_full().children(first))
                .second(div().size_full().children(second))
                .on_ratio(move |next, _, cx| {
                    ratio_state.update(cx, |s, cx| {
                        s.ratio = next;
                        cx.notify();
                    });
                })
                .into_any_element()
        } else {
            div()
                .size_full()
                .children(children.nth(selected))
                .into_any_element()
        };

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .bg(scheme.control)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .p(px(2.0))
                    .children(tabs)
                    .child(div().flex_1())
                    .child(header_button(
                        (self.id.clone(), "split-btn"),
                        "▦",
                        Box::new(move |cx| {
                            split_state.update(cx, |s, cx| {
                                s.split = !s.split;
                                cx.notify();
                            });
                        }),
                    ))
                    .child(header_button(
                        (self.id.clone(), "collapse-btn"),
                        if collapsed { "+" } else { "–" },
                        Box::new(move |cx| {
                            collapse_state.update(cx, |s, cx| {
                                s.collapsed = !s.collapsed;
                                cx.notify();
                            });
                        }),
                    )),
            )
            .when(!collapsed, |d| {
                d.child(div().flex_1().p(px(2.0)).child(body))
            })
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}

#[cfg(feature = "dock")]
struct DockPaneState {
    collapsed: bool,
    last_prop: bool,
    initialized: bool,
}

#[cfg(feature = "dock")]
#[derive(IntoElement)]
pub struct DockPane {
    id: ElementId,
    title: String,
    scheme: Scheme,
    collapsed: bool,
    on_collapse: Option<BoolHandler>,
    children: Vec<AnyElement>,
}

#[cfg(feature = "dock")]
impl DockPane {
    pub fn new(id: impl Into<ElementId>, title: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            scheme,
            collapsed: false,
            on_collapse: None,
            children: Vec::new(),
        }
    }
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
    pub fn on_collapse(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_collapse = Some(Rc::new(f));
        self
    }
}

#[cfg(feature = "dock")]
impl ParentElement for DockPane {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[cfg(feature = "dock")]
impl RenderOnce for DockPane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = keyed(&self.id, "state", window, cx, |_, _| DockPaneState {
            collapsed: false,
            last_prop: false,
            initialized: false,
        });
        let collapsed = state.update(cx, |s, _| {
            if !s.initialized || s.last_prop != self.collapsed {
                s.collapsed = self.collapsed;
                s.last_prop = self.collapsed;
                s.initialized = true;
            }
            s.collapsed
        });
        let on_collapse = self.on_collapse;
        let click_state = state.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .bg(scheme.control)
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(metrics::CAPTION_HEIGHT))
                    .pl(px(4.0))
                    .pr(px(2.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .bg(scheme.active_caption)
                    .child(
                        div().flex_1().overflow_hidden().child(
                            Label::new(self.title, scheme)
                                .bold(true)
                                .color(scheme.active_caption_text),
                        ),
                    )
                    .child(
                        div()
                            .id((self.id.clone(), "collapse"))
                            .relative()
                            .w(px(metrics::CAPTION_BUTTON_WIDTH))
                            .h(px(metrics::CAPTION_BUTTON_HEIGHT))
                            .flex_none()
                            .bg(scheme.control)
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, window, cx| {
                                let next = click_state.update(cx, |s, cx| {
                                    s.collapsed = !s.collapsed;
                                    s.last_prop = s.collapsed;
                                    cx.notify();
                                    s.collapsed
                                });
                                if let Some(f) = &on_collapse {
                                    f(next, window, cx);
                                }
                            })
                            .child(crate::glyph::plus_minus_glyph(collapsed, scheme))
                            .child(bevel_overlay(BevelStyle::AltRaised, scheme)),
                    ),
            )
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .flex_1()
                        .p(px(4.0))
                        .flex()
                        .flex_col()
                        .children(self.children),
                )
            })
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}

// ------------------------------------------------------------ PropertyGrid

struct PropertyGridState {
    scroll: usize,
    cursor: usize,
    collapsed: HashSet<usize>,
    /// Row currently being edited in the inline gpui-base input.
    edit: Option<usize>,
}

/// Indices of rows visible given collapsed category rows.
fn visible_property_rows(
    rows: &[(String, String, bool)],
    collapsed: &HashSet<usize>,
) -> Vec<usize> {
    let mut visible = Vec::new();
    let mut hidden = false;
    for (i, (_, _, is_category)) in rows.iter().enumerate() {
        if *is_category {
            hidden = collapsed.contains(&i);
            visible.push(i);
        } else if !hidden {
            visible.push(i);
        }
    }
    visible
}

#[derive(IntoElement)]
pub struct PropertyGrid {
    id: ElementId,
    scheme: Scheme,
    rows: Vec<(String, String, bool)>,
    height: f32,
    name_width: f32,
    disabled: bool,
    on_edit: Option<PropertyEditHandler>,
}

impl PropertyGrid {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            rows: Vec::new(),
            height: 180.0,
            name_width: 140.0,
            disabled: false,
            on_edit: None,
        }
    }
    /// `(name, value, is_category)` rows.
    pub fn rows(mut self, rows: Vec<(String, String, bool)>) -> Self {
        self.rows = rows;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    pub fn name_width(mut self, width: f32) -> Self {
        self.name_width = width;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn on_edit(mut self, f: impl Fn(usize, String, &mut Window, &mut App) + 'static) -> Self {
        self.on_edit = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PropertyGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let disabled = self.disabled;
        let state = keyed(&self.id, "state", window, cx, |_, _| PropertyGridState {
            scroll: 0,
            cursor: 0,
            collapsed: HashSet::new(),
            edit: None,
        });
        let visible_rows = {
            let s = state.read(cx);
            visible_property_rows(&self.rows, &s.collapsed)
        };
        let count = visible_rows.len();
        let body_h = (self.height - 4.0).max(metrics::PROPERTY_ROW_HEIGHT);
        let visible = ((body_h / metrics::PROPERTY_ROW_HEIGHT).floor() as usize).max(1);
        let (scroll, cursor, edit) = {
            let s = state.read(cx);
            (
                clamp_scroll(s.scroll, count, visible),
                if count == 0 {
                    0
                } else {
                    s.cursor.min(count - 1)
                },
                s.edit,
            )
        };
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !disabled;
        let on_edit = self.on_edit;
        // Inline editor: real gpui-base input (caret, selection,
        // clipboard, IME). Enter / focus loss commit, Esc cancels.
        let edit_input = inline_input(&self.id, window, cx);
        let edit_cell = callback_cell::<(Option<PropertyEditHandler>, gpui_kit::FocusHandle)>(
            &self.id,
            "edit-callback",
            window,
            cx,
        );
        *edit_cell.borrow_mut() = Some((on_edit.clone(), focus.clone()));
        let _edit_subscription =
            window.use_keyed_state((self.id.clone(), "edit-subscription"), cx, |window, cx| {
                let cell = edit_cell.clone();
                let state = state.clone();
                let input = edit_input.clone();
                cx.subscribe_in(
                    &edit_input.clone(),
                    window,
                    move |_, _, event, window, cx| {
                        use gpui_kit::base::input::InputEvent;
                        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                            return;
                        }
                        let taken = state.update(cx, |s, cx| {
                            let taken = s.edit.take();
                            if taken.is_some() {
                                cx.notify();
                            }
                            taken
                        });
                        if let Some(row) = taken {
                            let value = input.read(cx).value().to_string();
                            if let Some((handler, grid_focus)) = cell.borrow().clone() {
                                grid_focus.focus(window, cx);
                                if let Some(f) = handler {
                                    f(row, value, window, cx);
                                }
                            }
                        }
                    },
                )
            });
        let esc = crate::common::esc_intercept(&self.id, window, cx);
        {
            let cancel_state = state.clone();
            let grid_focus = focus.clone();
            let mut d = esc.borrow_mut();
            d.active = edit.is_some();
            d.inputs = vec![edit_input.clone()];
            d.focus = None;
            d.on_escape = Some(Rc::new(move |window, cx| {
                cancel_state.update(cx, |s, cx| {
                    s.edit = None;
                    cx.notify();
                });
                grid_focus.focus(window, cx);
            }));
        }

        let row_elements: Vec<AnyElement> = (scroll..(scroll + visible).min(count))
            .map(|display_row| {
                let row_index = visible_rows[display_row];
                let (name, value, is_category) = &self.rows[row_index];
                let is_cursor = display_row == cursor;
                if *is_category {
                    let is_collapsed = state.read(cx).collapsed.contains(&row_index);
                    let click_state = state.clone();
                    return div()
                        .id((self.id.clone(), format!("row-{display_row}")))
                        .relative()
                        .h(px(metrics::PROPERTY_ROW_HEIGHT))
                        .flex_none()
                        .bg(scheme.control)
                        .px(px(4.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .when(!disabled, |d| {
                            d.on_click(move |_, _, cx| {
                                click_state.update(cx, |s, cx| {
                                    s.cursor = display_row;
                                    if !s.collapsed.remove(&row_index) {
                                        s.collapsed.insert(row_index);
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child(plus_minus_box(!is_collapsed, scheme))
                        .child(
                            Label::new(name.clone(), scheme)
                                .bold(true)
                                .disabled(disabled),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .bottom_0()
                                .w_full()
                                .h(px(1.0))
                                .bg(scheme.control_dark),
                        )
                        .when(is_cursor && focused, |d| {
                            d.child(focus_rect_overlay(0.0, scheme.control_text))
                        })
                        .into_any_element();
                }
                let editing = edit == Some(row_index);
                let name_state = state.clone();
                let value_state = state.clone();
                let value_input = edit_input.clone();
                let value_clone = value.clone();
                div()
                    .id((self.id.clone(), format!("row-{display_row}")))
                    .relative()
                    .h(px(metrics::PROPERTY_ROW_HEIGHT))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .id((self.id.clone(), format!("name-{display_row}")))
                            .relative()
                            .w(px(self.name_width))
                            .h_full()
                            .flex_none()
                            .pl(px(metrics::TREE_INDENT))
                            .pr(px(4.0))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .when(is_cursor, |d| d.bg(scheme.highlight))
                            .when(!disabled, |d| {
                                d.on_click(move |_, _, cx| {
                                    name_state.update(cx, |s, cx| {
                                        s.cursor = display_row;
                                        cx.notify();
                                    });
                                })
                            })
                            .child(Label::new(name.clone(), scheme).disabled(disabled).color(
                                if is_cursor {
                                    scheme.highlight_text
                                } else {
                                    scheme.window_text
                                },
                            ))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .right_0()
                                    .w(px(1.0))
                                    .h_full()
                                    .bg(scheme.control_light),
                            ),
                    )
                    .child(
                        div()
                            .id((self.id.clone(), format!("value-{display_row}")))
                            .relative()
                            .flex_1()
                            .h_full()
                            .px(px(4.0))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .when(!disabled && !editing, |d| {
                                d.on_click(move |_, window, cx| {
                                    value_state.update(cx, |s, cx| {
                                        s.cursor = display_row;
                                        s.edit = Some(row_index);
                                        cx.notify();
                                    });
                                    crate::common::begin_inline_edit(
                                        &value_input,
                                        &value_clone,
                                        window,
                                        cx,
                                    );
                                })
                            })
                            .when(editing, |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .h_full()
                                        .child(gpui_kit::base::input::Input::new(&edit_input)),
                                )
                            })
                            .when(!editing, |d| {
                                d.child(
                                    Label::new(value.clone(), scheme)
                                        .disabled(disabled)
                                        .color(scheme.window_text),
                                )
                            })
                            .when(editing, |d| {
                                d.child(bevel_overlay(BevelStyle::Sunken, scheme))
                            }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .bottom_0()
                            .w_full()
                            .h(px(1.0))
                            .bg(scheme.control_light),
                    )
                    .into_any_element()
            })
            .collect();

        let key_state = state.clone();
        let key_rows = self.rows.clone();
        let key_visible = visible_rows.clone();
        let key_input = edit_input.clone();
        let wheel_state = state.clone();
        let scroll_state = state.clone();
        let max_scroll = count.saturating_sub(visible);

        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(self.height))
            .bg(scheme.window)
            .flex()
            .flex_row()
            .overflow_hidden()
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_scroll(move |event, _, cx| {
                        let rows = wheel_rows(&event.delta, metrics::PROPERTY_ROW_HEIGHT);
                        if rows != 0 {
                            wheel_state.update(cx, |s, cx| {
                                s.scroll = clamp_scroll(
                                    (s.scroll as isize + rows).max(0) as usize,
                                    count,
                                    visible,
                                );
                                cx.notify();
                            });
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let ks = &event.keystroke;
                        if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
                            return;
                        }
                        // While editing, keys belong to the inline
                        // input (Esc is intercepted separately).
                        if key_state.read(cx).edit.is_some() {
                            return;
                        }
                        if count == 0 {
                            return;
                        }
                        let cur = key_state.read(cx).cursor.min(count - 1);
                        let row_index = key_visible[cur];
                        let is_category = key_rows[row_index].2;
                        match ks.key.as_str() {
                            "down" | "up" | "pagedown" | "pageup" | "home" | "end" => {
                                let next = match ks.key.as_str() {
                                    "down" => (cur + 1).min(count - 1),
                                    "up" => cur.saturating_sub(1),
                                    "pagedown" => (cur + visible).min(count - 1),
                                    "pageup" => cur.saturating_sub(visible),
                                    "home" => 0,
                                    _ => count - 1,
                                };
                                key_state.update(cx, |s, cx| {
                                    s.cursor = next;
                                    if next < s.scroll {
                                        s.scroll = next;
                                    } else if next >= s.scroll + visible {
                                        s.scroll = next + 1 - visible;
                                    }
                                    s.scroll = clamp_scroll(s.scroll, count, visible);
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }
                            "enter" | "f2" | "space" => {
                                if is_category {
                                    key_state.update(cx, |s, cx| {
                                        if !s.collapsed.remove(&row_index) {
                                            s.collapsed.insert(row_index);
                                        }
                                        cx.notify();
                                    });
                                } else {
                                    let value = key_rows[row_index].1.clone();
                                    key_state.update(cx, |s, cx| {
                                        s.edit = Some(row_index);
                                        cx.notify();
                                    });
                                    crate::common::begin_inline_edit(
                                        &key_input, &value, window, cx,
                                    );
                                }
                                cx.stop_propagation();
                            }
                            "left" if is_category => {
                                key_state.update(cx, |s, cx| {
                                    s.collapsed.insert(row_index);
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }
                            "right" if is_category => {
                                key_state.update(cx, |s, cx| {
                                    s.collapsed.remove(&row_index);
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }
                            _ => {}
                        }
                    })
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .children(row_elements)
                    .when(count == 0, |d| {
                        d.child(
                            div()
                                .p(px(6.0))
                                .child(Label::new("(no properties)", scheme).disabled(true)),
                        )
                    }),
            )
            .child(
                ScrollBar::new((self.id.clone(), "scroll"), scheme)
                    .vertical(true)
                    .value(if max_scroll > 0 {
                        scroll as f32 / max_scroll as f32
                    } else {
                        0.0
                    })
                    .thumb_fraction(if count > 0 {
                        visible as f32 / count as f32
                    } else {
                        1.0
                    })
                    .on_change(move |value, _, cx| {
                        scroll_state.update(cx, |s, cx| {
                            s.scroll = (value * max_scroll as f32).round() as usize;
                            cx.notify();
                        });
                    }),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ------------------------------------------------------------------- Shape

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Rectangle,
    RoundedRectangle,
    Circle,
    Oval,
    Line,
    Triangle,
}

/// Horizontal span `[x0, x1)` of `kind` on scanline `y` within a `w`x`h`
/// box, or `None` if the row is outside the shape.
fn shape_span(kind: ShapeKind, w: f32, h: f32, y: f32) -> Option<(f32, f32)> {
    if w <= 0.0 || h <= 0.0 || y < 0.0 || y >= h {
        return None;
    }
    match kind {
        ShapeKind::Rectangle | ShapeKind::Line => Some((0.0, w)),
        ShapeKind::RoundedRectangle => {
            let r = (w.min(h) / 4.0).min(8.0);
            let dy = if y < r {
                r - y - 0.5
            } else if y >= h - r {
                y - (h - r) + 0.5
            } else {
                return Some((0.0, w));
            };
            let inset = r - (r * r - dy * dy).max(0.0).sqrt();
            Some((inset.floor(), w - inset.floor()))
        }
        ShapeKind::Circle | ShapeKind::Oval => {
            let (rx, ry) = if kind == ShapeKind::Circle {
                let r = w.min(h) / 2.0;
                (r, r)
            } else {
                (w / 2.0, h / 2.0)
            };
            let cx0 = w / 2.0;
            let cy0 = h / 2.0;
            let t = (y + 0.5 - cy0) / ry;
            if t.abs() >= 1.0 {
                return None;
            }
            let half = rx * (1.0 - t * t).sqrt();
            Some(((cx0 - half).floor(), (cx0 + half).ceil()))
        }
        ShapeKind::Triangle => {
            let t = (y + 0.5) / h;
            let half = (w / 2.0) * t;
            Some(((w / 2.0 - half).floor(), (w / 2.0 + half).ceil()))
        }
    }
}

fn paint_shape(
    kind: ShapeKind,
    bounds: Bounds<gpui_kit::Pixels>,
    inset: f32,
    color: Rgb,
    window: &mut Window,
) {
    let x = bounds.origin.x + px(inset);
    let y = bounds.origin.y + px(inset);
    let w = f32::from(bounds.size.width) - inset * 2.0;
    let h = f32::from(bounds.size.height) - inset * 2.0;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if kind == ShapeKind::Line {
        // Diagonal from top-left to bottom-right, square brush.
        let steps = w.max(h).ceil() as usize;
        let brush = (inset * 2.0).max(1.0);
        for i in 0..=steps {
            let t = if steps == 0 {
                0.0
            } else {
                i as f32 / steps as f32
            };
            window.paint_quad(fill(
                Bounds::new(
                    point(
                        bounds.origin.x + px((t * (w - brush).max(0.0)).round()),
                        bounds.origin.y + px((t * (h - brush).max(0.0)).round()),
                    ),
                    size(px(brush), px(brush)),
                ),
                color,
            ));
        }
        return;
    }
    let rows = h.ceil() as usize;
    for row in 0..rows {
        if let Some((x0, x1)) = shape_span(kind, w, h, row as f32)
            && x1 > x0
        {
            window.paint_quad(fill(
                Bounds::new(
                    point(x + px(x0), y + px(row as f32)),
                    size(px(x1 - x0), px(1.0)),
                ),
                color,
            ));
        }
    }
}

#[derive(IntoElement)]
pub struct Shape {
    kind: ShapeKind,
    scheme: Scheme,
    fill_color: Option<Rgb>,
    stroke_color: Option<Rgb>,
    width: f32,
    height: f32,
    stroke_width: f32,
}

impl Shape {
    pub fn new(kind: ShapeKind, scheme: Scheme) -> Self {
        Self {
            kind,
            scheme,
            fill_color: None,
            stroke_color: None,
            width: 48.0,
            height: 48.0,
            stroke_width: 1.0,
        }
    }
    pub fn fill(mut self, color: Rgb) -> Self {
        self.fill_color = Some(color);
        self
    }
    pub fn stroke(mut self, color: Rgb) -> Self {
        self.stroke_color = Some(color);
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.max(1.0);
        self
    }
}

impl RenderOnce for Shape {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let kind = self.kind;
        let fill_color = self.fill_color.unwrap_or(scheme.highlight);
        let stroke_color = self.stroke_color.unwrap_or(scheme.control_dark_dark);
        let stroke_width = self.stroke_width;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if kind == ShapeKind::Line {
                    paint_shape(kind, bounds, stroke_width / 2.0, stroke_color, window);
                    return;
                }
                // Stroke first at full size, fill inset by the stroke
                // width: a crisp pixel outline with no antialiasing.
                paint_shape(kind, bounds, 0.0, stroke_color, window);
                paint_shape(kind, bounds, stroke_width, fill_color, window);
            },
        )
        .w(px(self.width))
        .h(px(self.height))
        .flex_none()
    }
}

// ------------------------------------------------------------------- Timer

struct TimerState {
    started: bool,
    interval_ms: u64,
    running: bool,
    on_tick: Option<ClickHandler>,
}

/// Whether the timer loop may fire another tick: the element must
/// still be in the tree (its keyed state entity alive) and running.
fn timer_may_tick(state_alive: bool, running: bool) -> bool {
    state_alive && running
}

/// Non-visual periodic timer. The first render spawns one background
/// loop (keyed state prevents duplicates); later renders update the
/// interval, running flag and handler the loop reads each tick.
///
/// Removing the element from the tree stops the loop automatically:
/// the loop holds only a weak reference to the keyed state entity,
/// which GPUI drops once the element leaves the tree, and the next
/// wake-up finds it gone and exits without firing. No
/// `running(false)` is needed before removal. The loop also ends
/// when its window closes.
#[derive(IntoElement)]
pub struct Timer {
    id: ElementId,
    interval_ms: u64,
    running: bool,
    on_tick: Option<ClickHandler>,
}

impl Timer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            interval_ms: 1000,
            running: true,
            on_tick: None,
        }
    }
    pub fn interval_ms(mut self, interval_ms: u64) -> Self {
        self.interval_ms = interval_ms.max(1);
        self
    }
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
    pub fn on_tick(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_tick = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Timer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = keyed(&self.id, "state", window, cx, |_, _| TimerState {
            started: false,
            interval_ms: 1000,
            running: true,
            on_tick: None,
        });
        let should_start = state.update(cx, |s, _| {
            s.interval_ms = self.interval_ms;
            s.running = self.running;
            s.on_tick = self.on_tick.clone();
            if s.started {
                false
            } else {
                s.started = true;
                true
            }
        });
        if should_start {
            // Weak only: a strong reference would keep the state (and
            // thus the loop) alive after the element is removed.
            let loop_state = state.downgrade();
            window
                .spawn(cx, async move |cx| {
                    loop {
                        let interval = match cx.update(|_, app| {
                            loop_state
                                .upgrade()
                                .map(|state| state.read(app).interval_ms)
                        }) {
                            Ok(Some(interval)) => interval,
                            // Element removed or window closed.
                            _ => break,
                        };
                        cx.background_executor()
                            .timer(Duration::from_millis(interval.max(1)))
                            .await;
                        let tick = cx.update(|window, app| {
                            let Some(state) = loop_state.upgrade() else {
                                return false;
                            };
                            let (running, handler) = {
                                let s = state.read(app);
                                (s.running, s.on_tick.clone())
                            };
                            if timer_may_tick(true, running)
                                && let Some(f) = handler
                            {
                                f(window, app);
                            }
                            true
                        });
                        if !matches!(tick, Ok(true)) {
                            break;
                        }
                    }
                })
                .detach();
        }
        div().id(self.id).w(px(0.0)).h(px(0.0)).flex_none()
    }
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_prefix_first() {
        let items = vec![
            "apple".to_string(),
            "pineapple".to_string(),
            "apricot".to_string(),
            "banana".to_string(),
        ];
        assert_eq!(
            filter_items(&items, "ap"),
            vec!["apple", "apricot", "pineapple"]
        );
        assert_eq!(filter_items(&items, "").len(), 4);
        assert!(filter_items(&items, "zzz").is_empty());
    }

    #[test]
    fn carousel_wraps() {
        assert_eq!(wrap_index(0, -1, 3), 2);
        assert_eq!(wrap_index(2, 1, 3), 0);
        assert_eq!(wrap_index(0, 1, 0), 0);
    }

    #[cfg(feature = "datagrid")]
    #[test]
    fn datagrid_sort_numeric_aware() {
        let rows = vec![
            vec!["10".to_string()],
            vec!["2".to_string()],
            vec!["1".to_string()],
        ];
        assert_eq!(sorted_indices(&rows, Some(0), true), vec![2, 1, 0]);
        assert_eq!(sorted_indices(&rows, Some(0), false), vec![0, 1, 2]);
        assert_eq!(sorted_indices(&rows, None, true), vec![0, 1, 2]);
    }

    #[cfg(feature = "colorpicker")]
    #[test]
    fn palette_has_48_colors() {
        assert_eq!(PALETTE.len(), 48);
    }

    #[cfg(feature = "colorpicker")]
    #[test]
    fn hex_color_parsing() {
        assert_eq!(parse_hex_color("#FF8000"), Some(Rgb(0xff8000)));
        assert_eq!(parse_hex_color("00ff00"), Some(Rgb(0x00ff00)));
        assert_eq!(parse_hex_color(" #000080 "), Some(Rgb(0x000080)));
        assert_eq!(parse_hex_color("#fff"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
        assert_eq!(parse_hex_color(""), None);
        assert_eq!(parse_hex_color("#1234567"), None);
        assert_eq!(parse_hex_color("red"), None);
    }

    #[test]
    fn property_rows_collapse() {
        let rows = vec![
            ("A".to_string(), String::new(), true),
            ("a1".to_string(), "1".to_string(), false),
            ("B".to_string(), String::new(), true),
            ("b1".to_string(), "2".to_string(), false),
        ];
        let collapsed: HashSet<usize> = [0].into_iter().collect();
        assert_eq!(visible_property_rows(&rows, &collapsed), vec![0, 2, 3]);
        assert_eq!(
            visible_property_rows(&rows, &HashSet::new()),
            vec![0, 1, 2, 3]
        );
    }

    #[test]
    fn shape_spans() {
        assert_eq!(
            shape_span(ShapeKind::Rectangle, 10.0, 10.0, 0.0),
            Some((0.0, 10.0))
        );
        assert_eq!(shape_span(ShapeKind::Rectangle, 10.0, 10.0, 10.0), None);
        let (x0, x1) = shape_span(ShapeKind::Triangle, 10.0, 10.0, 9.0).unwrap();
        assert!(x1 - x0 > 8.0);
        let (x0, x1) = shape_span(ShapeKind::Oval, 20.0, 10.0, 5.0).unwrap();
        assert!(x1 - x0 > 18.0);
        let (x0, x1) = shape_span(ShapeKind::Oval, 20.0, 10.0, 0.0).unwrap();
        assert!(x1 - x0 < 12.0);
    }

    #[test]
    fn timer_stops_when_removed() {
        // Element in tree + running: ticks.
        assert!(timer_may_tick(true, true));
        // Removed from tree (weak state gone): never ticks again,
        // even though running was left true.
        assert!(!timer_may_tick(false, true));
        assert!(!timer_may_tick(true, false));
        assert!(!timer_may_tick(false, false));
    }

    #[test]
    fn wheel_direction() {
        let down = ScrollDelta::Lines(gpui_kit::point(0.0, -1.0));
        assert_eq!(wheel_rows(&down, 18.0), 3);
        let up = ScrollDelta::Lines(gpui_kit::point(0.0, 1.0));
        assert_eq!(wheel_rows(&up, 18.0), -3);
    }
}
