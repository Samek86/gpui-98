//! Classic controls. All are `RenderOnce` builders; internal pressed /
//! hover / open state lives in keyed element state, selection state is
//! owned by the application (controlled components).

use std::rc::Rc;

use gpui_kit::base::Popup;
use gpui_kit::base::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, ElementId, Entity, FocusHandle, IntoElement, MouseButton,
    ParentElement, RenderOnce, Styled, Window, canvas, div, fill, point, px, relative, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay, focus_rect_overlay, focus_rect_overlay_margins};
use crate::label::Label;
use crate::menu::{MenuItem, MenuPopup};
use crate::metrics;
use crate::theme::{Rgb, Scheme, classic_font};

type MultiSelectHandler = Rc<dyn Fn(Vec<usize>, &mut Window, &mut App)>;
pub type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;
pub type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type ChangeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

fn bool_state(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<bool> {
    window.use_keyed_state((id.clone(), key), cx, |_, _| false)
}

fn set_bool(state: &Entity<bool>, value: bool, cx: &mut App) {
    state.update(cx, |v, cx| {
        if *v != value {
            *v = value;
            cx.notify();
        }
    });
}

fn base_font(scheme: Scheme) -> gpui_kit::Div {
    div()
        .font(classic_font())
        .text_size(px(metrics::FONT_SIZE))
        .line_height(relative(1.0))
        .text_color(scheme.control_text)
}

// ---------------------------------------------------------------- Button

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: String,
    scheme: Scheme,
    default: bool,
    disabled: bool,
    min_width: f32,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            default: false,
            disabled: false,
            min_width: metrics::BUTTON_MIN_WIDTH,
            on_click: None,
        }
    }
    pub fn default(mut self, default: bool) -> Self {
        self.default = default;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let pressed_state = bool_state(&self.id, "pressed", window, cx);
        let pressed = *pressed_state.read(cx) && !self.disabled;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !self.disabled;
        let style = if pressed {
            BevelStyle::RaisedPressed
        } else if self.default {
            BevelStyle::RaisedFocused
        } else {
            BevelStyle::Raised
        };
        let on_click = self.on_click;
        let disabled = self.disabled;
        let down_state = pressed_state.clone();
        let up_state = pressed_state.clone();
        base_font(scheme)
            .id(self.id)
            .relative()
            .h(px(metrics::BUTTON_HEIGHT))
            .min_w(px(self.min_width))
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
            .child(
                div()
                    .when(pressed, |d| {
                        d.pl(px(metrics::PRESSED_OFFSET))
                            .pt(px(metrics::PRESSED_OFFSET))
                    })
                    .child(Label::new(self.label, scheme).disabled(disabled)),
            )
            .child(bevel_overlay(style, scheme))
            .when(focused, |d| {
                d.child(focus_rect_overlay(4.0, scheme.control_text))
            })
    }
}

// ------------------------------------------------------- CheckBox / Radio

fn check_mark(scheme: Scheme) -> AnyElement {
    // Shared 9x7 pixel check, offset (2,3) in the 13x13 box.
    crate::glyph::rows_glyph(crate::glyph::CHECK_ROWS, 2.0, 3.0, scheme.control_text)
}

macro_rules! toggle_control {
    ($name:ident, $field:ident, $setter:ident) => {
        #[derive(IntoElement)]
        pub struct $name {
            id: ElementId,
            label: String,
            scheme: Scheme,
            $field: bool,
            #[allow(dead_code)]
            check_state: CheckState,
            disabled: bool,
            on_click: Option<ClickHandler>,
        }

        impl $name {
            pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
                Self {
                    id: id.into(),
                    label: label.into(),
                    scheme,
                    $field: false,
                    check_state: CheckState::Unchecked,
                    disabled: false,
                    on_click: None,
                }
            }
            pub fn $setter(mut self, value: bool) -> Self {
                self.$field = value;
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
    };
}

/// Win98 three-state check box value (BS_AUTO3STATE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    Indeterminate,
}
impl CheckState {
    pub fn next(self, three_state: bool) -> Self {
        match (self, three_state) {
            (CheckState::Unchecked, _) => CheckState::Checked,
            (CheckState::Checked, true) => CheckState::Indeterminate,
            _ => CheckState::Unchecked,
        }
    }
}

toggle_control!(CheckBox, checked, checked);
toggle_control!(RadioButton, selected, selected);

impl CheckBox {
    pub fn state(mut self, state: CheckState) -> Self {
        self.check_state = state;
        self.checked = state == CheckState::Checked;
        self
    }
}
impl RenderOnce for CheckBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !self.disabled;
        let on_click = self.on_click;
        let disabled = self.disabled;
        base_font(scheme)
            .id(self.id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::CHECKBOX_GAP))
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
                    .w(px(metrics::CHECKBOX_SIZE))
                    .h(px(metrics::CHECKBOX_SIZE))
                    .bg(if self.check_state == CheckState::Indeterminate {
                        scheme.control
                    } else {
                        scheme.window
                    })
                    .when(
                        self.checked || self.check_state == CheckState::Indeterminate,
                        |d| d.child(check_mark(scheme)),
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

impl RenderOnce for RadioButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window) && !self.disabled;
        let on_click = self.on_click;
        let disabled = self.disabled;
        base_font(scheme)
            .id(self.id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(metrics::CHECKBOX_GAP))
            .py(px(2.0))
            .when(!disabled, |d| {
                d.track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_click {
                            f(window, cx);
                        }
                    })
            })
            .child(radio_circle(scheme, self.selected, disabled))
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

/// 12x12 sunken radio circle as explicit pixel rows. The old
/// `rounded_full` div antialiased into a gray blur with a single
/// border color; the classic control is a 2px sunken ring: dark
/// gray + black on the top-left, light + white on the bottom-right,
/// white interior, 4px dot with cut corners.
/// Map: d=control_dark k=control_dark_dark l=control_light
///      w=control_light_light .=transparent (face shows through)
fn radio_circle(scheme: Scheme, selected: bool, disabled: bool) -> AnyElement {
    const RING: &[&str] = &[
        "....dddd....",
        "..ddkkkkww..",
        ".dk      lw.",
        "dk        lw",
        "dk        lw",
        "dk        lw",
        "dk        lw",
        "dk        lw",
        "dk        lw",
        ".dk      lw.",
        "..llwwwwww..",
        "....wwww....",
    ];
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
            // Interior.
            quad(
                2.0,
                2.0,
                8.0,
                8.0,
                if disabled {
                    scheme.control
                } else {
                    scheme.window
                },
            );
            for (y, row) in RING.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let color = match ch {
                        'd' => scheme.control_dark,
                        'k' => scheme.control_dark_dark,
                        'l' => scheme.control_light,
                        'w' => scheme.control_light_light,
                        _ => continue,
                    };
                    quad(x as f32, y as f32, 1.0, 1.0, color);
                }
            }
            if selected {
                let dot = if disabled {
                    scheme.gray_text
                } else {
                    scheme.control_text
                };
                // 4x4 dot at (4,4) with the corners cut.
                quad(5.0, 4.0, 2.0, 1.0, dot);
                quad(4.0, 5.0, 4.0, 2.0, dot);
                quad(5.0, 7.0, 2.0, 1.0, dot);
            }
        },
    )
    .w(px(metrics::RADIO_SIZE))
    .h(px(metrics::RADIO_SIZE))
    .flex_none()
    .into_any_element()
}

// ---------------------------------------------------------------- GroupBox

#[derive(IntoElement)]
pub struct GroupBox {
    label: String,
    scheme: Scheme,
    children: Vec<AnyElement>,
}

impl GroupBox {
    pub fn new(label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            label: label.into(),
            scheme,
            children: Vec::new(),
        }
    }
}

impl ParentElement for GroupBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GroupBox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        base_font(scheme)
            .relative()
            .mt(px(7.0))
            .bg(scheme.control)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(metrics::GROUPBOX_PADDING))
                    .pt(px(metrics::GROUPBOX_PADDING + 4.0))
                    .pb(px(metrics::GROUPBOX_PADDING))
                    .children(self.children),
            )
            .child(bevel_overlay(BevelStyle::Etched, scheme))
            .child(
                div()
                    .absolute()
                    .top(px(-7.0))
                    .left(px(metrics::GROUPBOX_LABEL_INSET))
                    .bg(scheme.control)
                    .px(px(2.0))
                    .child(Label::new(self.label, scheme)),
            )
    }
}

// ---------------------------------------------------------------- TextBox

#[derive(IntoElement)]
pub struct TextBox {
    state: Option<Entity<InputState>>,
    textarea: Option<Entity<TextareaState>>,
    scheme: Scheme,
    height: f32,
    disabled: bool,
}

impl TextBox {
    pub fn new(state: Entity<InputState>, scheme: Scheme) -> Self {
        Self {
            state: Some(state),
            textarea: None,
            scheme,
            height: metrics::TEXTBOX_HEIGHT,
            disabled: false,
        }
    }
    /// Password edit: create the state with `InputState::new(..).masked(true)`;
    /// this constructor documents intent and keeps the classic height.
    pub fn password(state: Entity<InputState>, scheme: Scheme) -> Self {
        Self::new(state, scheme)
    }
    pub fn multiline(state: Entity<TextareaState>, scheme: Scheme) -> Self {
        Self {
            state: None,
            textarea: Some(state),
            scheme,
            height: 64.0,
            disabled: false,
        }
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

impl RenderOnce for TextBox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let multiline = self.textarea.is_some();
        base_font(scheme)
            .relative()
            .h(px(self.height))
            .bg(if self.disabled {
                scheme.control
            } else {
                scheme.window
            })
            .text_color(if self.disabled {
                scheme.gray_text
            } else {
                scheme.window_text
            })
            .px(px(metrics::TEXTBOX_PADDING_X))
            .when(multiline, |d| d.py(px(2.0)))
            .flex()
            .when(!multiline, |d| d.items_center())
            .child(
                div().flex_1().h_full().children(
                    self.state
                        .iter()
                        .map(|st| Input::new(st).into_any_element())
                        .chain(
                            self.textarea
                                .iter()
                                .map(|st| Textarea::new(st).into_any_element()),
                        ),
                ),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ---------------------------------------------------------------- helpers

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Triangle {
    Down,
    Up,
    Left,
    Right,
}

pub fn triangle(kind: Triangle, scheme: Scheme) -> AnyElement {
    triangle_colored(kind, scheme.control_text)
}

pub fn triangle_colored(kind: Triangle, color: Rgb) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // Snap the center to whole pixels: containers are often
            // odd-sized (combo button 16x21, header arrow slot 11x17,
            // toolbar dropdown zone 9x9), and a half-pixel origin
            // antialiased every arrow into a gray smear.
            let cx = bounds.origin.x + px((f32::from(bounds.size.width) / 2.0).floor());
            let cy = bounds.origin.y + px((f32::from(bounds.size.height) / 2.0).floor());
            // Filled 7x4 triangle (down/up) or 4x7 (left/right).
            // Left/right used to be a 1px chevron stroke, not a fill.
            let rows: &[(f32, f32, f32)] = match kind {
                Triangle::Down => &[
                    (-3.0, -2.0, 7.0),
                    (-2.0, -1.0, 5.0),
                    (-1.0, 0.0, 3.0),
                    (0.0, 1.0, 1.0),
                ],
                Triangle::Up => &[
                    (0.0, -2.0, 1.0),
                    (-1.0, -1.0, 3.0),
                    (-2.0, 0.0, 5.0),
                    (-3.0, 1.0, 7.0),
                ],
                Triangle::Right => &[
                    (-2.0, -3.0, 1.0),
                    (-2.0, -2.0, 2.0),
                    (-2.0, -1.0, 3.0),
                    (-2.0, 0.0, 4.0),
                    (-2.0, 1.0, 3.0),
                    (-2.0, 2.0, 2.0),
                    (-2.0, 3.0, 1.0),
                ],
                Triangle::Left => &[
                    (1.0, -3.0, 1.0),
                    (0.0, -2.0, 2.0),
                    (-1.0, -1.0, 3.0),
                    (-2.0, 0.0, 4.0),
                    (-1.0, 1.0, 3.0),
                    (0.0, 2.0, 2.0),
                    (1.0, 3.0, 1.0),
                ],
            };
            for (dx, dy, w) in rows {
                window.paint_quad(fill(
                    Bounds::new(point(cx + px(*dx), cy + px(*dy)), size(px(*w), px(1.0))),
                    color,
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

// ---------------------------------------------------------------- ListBox

#[derive(IntoElement)]
pub struct ListBox {
    id: ElementId,
    scheme: Scheme,
    items: Vec<String>,
    selected: Option<usize>,
    height: f32,
    on_select: Option<SelectHandler>,
    multi: bool,
    selected_set: Vec<usize>,
    on_select_multi: Option<MultiSelectHandler>,
    disabled: bool,
}

impl ListBox {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            selected: None,
            height: 86.0,
            on_select: None,
            multi: false,
            selected_set: Vec::new(),
            on_select_multi: None,
            disabled: false,
        }
    }
    pub fn items(mut self, items: Vec<String>) -> Self {
        self.items = items;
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
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn multi(mut self, multi: bool) -> Self {
        self.multi = multi;
        self
    }
    pub fn selected_set(mut self, set: Vec<usize>) -> Self {
        self.selected_set = set;
        self
    }
    pub fn on_select_multi(
        mut self,
        f: impl Fn(Vec<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select_multi = Some(Rc::new(f));
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ListBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let selected = self.selected;
        let count = self.items.len();
        let on_select = self.on_select;
        let key_select = on_select.clone();
        let multi = self.multi;
        let selected_set = self.selected_set.clone();
        let on_multi = self.on_select_multi.clone();
        let key_multi = on_multi.clone();
        let disabled = self.disabled;
        // Virtualized: only the visible window of rows is rendered; the
        // scroll offset follows the selection and the mouse wheel.
        let scroll_state = window.use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| 0usize);
        let visible_rows = (((self.height - metrics::LIST_PADDING * 2.0)
            / metrics::LIST_ITEM_HEIGHT)
            .floor() as usize)
            .max(1);
        let focus_row = selected.unwrap_or(0);
        let mut start = *scroll_state.read(cx);
        if focus_row < start {
            start = focus_row;
        }
        if focus_row >= start + visible_rows {
            start = focus_row + 1 - visible_rows;
        }
        start = start.min(count.saturating_sub(visible_rows));
        let wheel_state = scroll_state.clone();
        let rows: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .skip(start)
            .take(visible_rows)
            .map(|(i, item)| {
                let is_sel = if multi {
                    selected_set.contains(&i)
                } else {
                    selected == Some(i)
                };
                let handler = on_select.clone();
                let multi_handler = on_multi.clone();
                let set_snapshot = selected_set.clone();
                div()
                    .id((self.id.clone(), format!("item-{}", i)))
                    .relative()
                    .h(px(metrics::LIST_ITEM_HEIGHT))
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .when(is_sel, |d| d.bg(scheme.highlight))
                    .on_click(move |event, window, cx| {
                        if disabled {
                            return;
                        }
                        if multi {
                            let mut set = set_snapshot.clone();
                            if event.modifiers().control || event.modifiers().platform {
                                if let Some(pos) = set.iter().position(|&x| x == i) {
                                    set.remove(pos);
                                } else {
                                    set.push(i);
                                }
                            } else if event.modifiers().shift {
                                let anchor = set.first().copied().unwrap_or(i);
                                let (lo, hi) = if anchor <= i {
                                    (anchor, i)
                                } else {
                                    (i, anchor)
                                };
                                set = (lo..=hi).collect();
                            } else {
                                set = vec![i];
                            }
                            set.sort_unstable();
                            if let Some(f) = &multi_handler {
                                f(set, window, cx);
                            }
                        }
                        if let Some(f) = &handler {
                            f(i, window, cx);
                        }
                    })
                    .child(
                        Label::new(item, scheme)
                            .disabled(disabled)
                            .color(if is_sel {
                                scheme.highlight_text
                            } else {
                                scheme.window_text
                            }),
                    )
                    .when(is_sel && focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                    })
                    .into_any_element()
            })
            .collect();
        base_font(scheme)
            .id(self.id)
            .relative()
            .h(px(self.height))
            .bg(scheme.window)
            .p(px(metrics::LIST_PADDING))
            .flex()
            .flex_col()
            .overflow_hidden()
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .on_scroll(move |event, _, cx| {
                let dy = f32::from(event.delta.pixel_delta(px(15.0)).y);
                wheel_state.update(cx, |v, cx| {
                    let next = (*v as isize - (dy / 15.0) as isize)
                        .clamp(0, count.saturating_sub(1) as isize)
                        as usize;
                    if next != *v {
                        *v = next;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |event, window, cx| {
                if count == 0 || disabled {
                    return;
                }
                let cur = selected.unwrap_or(0);
                if multi && event.keystroke.key == "space" {
                    let mut set = selected_set.clone();
                    if let Some(pos) = set.iter().position(|&x| x == cur) {
                        set.remove(pos);
                    } else {
                        set.push(cur);
                    }
                    set.sort_unstable();
                    if let Some(f) = &key_multi {
                        f(set, window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                let next = match event.keystroke.key.as_str() {
                    "down" => Some((cur + 1).min(count - 1)),
                    "up" => Some(cur.saturating_sub(1)),
                    "home" => Some(0),
                    "end" => Some(count - 1),
                    _ => None,
                };
                if let (Some(i), Some(f)) = (next, &key_select) {
                    f(i, window, cx);
                }
            })
            .children(rows)
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ---------------------------------------------------------------- ComboBox

#[derive(Default)]
struct ComboState {
    open: bool,
    highlight: usize,
}

#[derive(IntoElement)]
pub struct ComboBox {
    id: ElementId,
    scheme: Scheme,
    items: Vec<String>,
    selected: usize,
    width: f32,
    on_select: Option<SelectHandler>,
}

impl ComboBox {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            items: Vec::new(),
            selected: 0,
            width: 160.0,
            on_select: None,
        }
    }
    pub fn items(mut self, items: Vec<String>) -> Self {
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
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ComboBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state =
            window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| ComboState::default());
        let (open, highlight) = {
            let s = state.read(cx);
            (s.open, s.highlight)
        };
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let current = self.items.get(self.selected).cloned().unwrap_or_default();
        let on_select = self.on_select;
        let selected = self.selected;
        let total_items = self.items.len();
        let toggle_state = state.clone();
        let toggle_focus = focus.clone();
        let key_state = state.clone();
        let key_select = on_select.clone();
        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .w(px(self.width))
            .h(px(metrics::COMBO_HEIGHT))
            .flex()
            .flex_row()
            .track_focus(&focus.tab_index(0).tab_stop(true))
            // Mouse-down, not click: GPUI synthesizes a click from
            // Enter/Space on the focused trigger, which would reopen
            // the dropdown right after Enter selected an item. Win98
            // combos also open on mouse-down.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                toggle_focus.focus(window, cx);
                toggle_state.update(cx, |s, cx| {
                    s.open = !s.open;
                    if s.open {
                        s.highlight = selected;
                    }
                    cx.notify();
                });
            })
            .on_key_down(move |event, window, cx| {
                if total_items == 0 {
                    return;
                }
                let ks = &event.keystroke;
                let (is_open, hl) = {
                    let s = key_state.read(cx);
                    (s.open, s.highlight)
                };
                let set = |open: bool, highlight: usize, cx: &mut App| {
                    key_state.update(cx, |s, cx| {
                        s.open = open;
                        s.highlight = highlight;
                        cx.notify();
                    });
                };
                match ks.key.as_str() {
                    "escape" if is_open => {
                        // Cancel: selection is unchanged.
                        set(false, selected, cx);
                        cx.stop_propagation();
                    }
                    "enter" | "space" if !is_open => {
                        set(true, selected, cx);
                        cx.stop_propagation();
                    }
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
                    "down" | "up" => {
                        let dir: isize = if ks.key == "down" { 1 } else { -1 };
                        if is_open {
                            let next =
                                (hl as isize + dir).clamp(0, total_items as isize - 1) as usize;
                            set(true, next, cx);
                        } else {
                            // Closed combo: arrows change the selection.
                            let next = (selected as isize + dir).clamp(0, total_items as isize - 1)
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
                        set(true, total_items - 1, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .bg(if focused && !open {
                        scheme.highlight
                    } else {
                        scheme.window
                    })
                    .px(px(3.0))
                    .flex()
                    .items_center()
                    .child(Label::new(current, scheme).color(if focused && !open {
                        scheme.highlight_text
                    } else {
                        scheme.window_text
                    }))
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                div()
                    .relative()
                    .w(px(metrics::COMBO_BUTTON_WIDTH))
                    .h_full()
                    .bg(scheme.control)
                    .child(triangle(Triangle::Down, scheme))
                    .child(bevel_overlay(
                        if open {
                            BevelStyle::AltPressed
                        } else {
                            BevelStyle::AltRaised
                        },
                        scheme,
                    )),
            );
        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::TopLeft);
        if open {
            // Classic combo dropdowns show a window of items with a
            // scrollbar; 9 rows fit below the field in typical dialogs.
            const VISIBLE: usize = 9;
            let total = self.items.len();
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
                .map(|(i, item)| {
                    let is_highlighted = i == highlight;
                    let handler = on_select.clone();
                    let close_state = state.clone();
                    let hover_state = state.clone();
                    div()
                        .id((self.id.clone(), format!("item-{i}")))
                        .h(px(metrics::LIST_ITEM_HEIGHT))
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .when(is_highlighted, |d| d.bg(scheme.highlight))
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
                            close_state.update(cx, |s, cx| {
                                s.open = false;
                                s.highlight = i;
                                cx.notify();
                            });
                            if let Some(f) = &handler {
                                f(i, window, cx);
                            }
                        })
                        .child(Label::new(item, scheme).color(if is_highlighted {
                            scheme.highlight_text
                        } else {
                            scheme.window_text
                        }))
                        .into_any_element()
                })
                .collect();
            let show_scrollbar = total > VISIBLE;
            let out_state = state.clone();
            popup = popup.content(
                base_font(scheme)
                    .id((self.id.clone(), "dropdown"))
                    .relative()
                    .w(px(self.width))
                    .bg(scheme.window)
                    .p(px(metrics::LIST_PADDING))
                    .flex()
                    .flex_row()
                    .on_mouse_down_out(move |_, _, cx| {
                        // Clicking elsewhere dismisses and is consumed,
                        // like a menu.
                        out_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .child(div().flex_1().flex().flex_col().children(rows))
                    .when(show_scrollbar, |d| {
                        d.child(
                            ScrollBar::new((self.id.clone(), "scroll"), scheme)
                                .vertical(true)
                                .value(if total > VISIBLE {
                                    start as f32 / (total - VISIBLE) as f32
                                } else {
                                    0.0
                                })
                                .thumb_fraction(VISIBLE as f32 / total as f32),
                        )
                    })
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            );
        }
        popup
    }
}

// ---------------------------------------------------------------- TabControl

#[derive(IntoElement)]
pub struct TabControl {
    id: ElementId,
    scheme: Scheme,
    tabs: Vec<String>,
    selected: usize,
    on_select: Option<SelectHandler>,
    children: Vec<AnyElement>,
    tabs_per_row: usize,
}

impl TabControl {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            tabs: Vec::new(),
            selected: 0,
            on_select: None,
            children: Vec::new(),
            tabs_per_row: usize::MAX,
        }
    }
    /// Multi-row property sheet: wrap after `per_row` tabs; the row
    /// containing the selected tab moves next to the page (Win98).
    pub fn tabs_per_row(mut self, per_row: usize) -> Self {
        self.tabs_per_row = per_row.max(1);
        self
    }
    pub fn tabs(mut self, tabs: Vec<String>) -> Self {
        self.tabs = tabs;
        self
    }
    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl ParentElement for TabControl {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// TabTop border (WPF Classic / Classic.Avalonia): outer radius 3,
/// inner radius 2, drawn as 1px staircase corners. Highlight top/left
/// (light_light outer, light inner), shadow right (dark inner,
/// dark_dark outer), no bottom edge — the page covers it.
fn tab_edges(scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            let ll = scheme.control_light_light;
            let l = scheme.control_light;
            let d = scheme.control_dark;
            let dd = scheme.control_dark_dark;
            let mut quad = |qx: f32, qy: f32, qw: f32, qh: f32, color| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(qx), y + px(qy)), size(px(qw), px(qh))),
                    color,
                ));
            };
            let wf = f32::from(w);
            let hf = f32::from(h);
            // Outer highlight: top row and left column, corner at (1,1).
            quad(2.0, 0.0, wf - 4.0, 1.0, ll);
            quad(1.0, 1.0, 1.0, 1.0, ll);
            quad(0.0, 2.0, 1.0, hf - 2.0, ll);
            // Inner highlight: top row inset 1, left column, corner (2,2).
            quad(3.0, 1.0, wf - 6.0, 1.0, l);
            quad(2.0, 2.0, 1.0, 1.0, l);
            quad(1.0, 3.0, 1.0, hf - 3.0, l);
            // Inner shadow: right column, corner at (w-3,2).
            quad(wf - 3.0, 2.0, 1.0, 1.0, d);
            quad(wf - 2.0, 3.0, 1.0, hf - 3.0, d);
            // Outer shadow: right column, corner at (w-2,1).
            quad(wf - 2.0, 1.0, 1.0, 1.0, dd);
            quad(wf - 1.0, 2.0, 1.0, hf - 2.0, dd);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Selected-tab merge strip: painted over the page's top bevel rows
/// below the selected tab so tab and page read as one body. Face fill
/// in the middle, side bevel columns continuing down.
fn tab_merge_strip(scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let wf = f32::from(bounds.size.width);
            let hf = f32::from(bounds.size.height);
            let mut quad = |qx: f32, qw: f32, color| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(qx), y), size(px(qw), px(hf))),
                    color,
                ));
            };
            quad(0.0, 1.0, scheme.control_light_light);
            quad(1.0, 1.0, scheme.control_light);
            quad(2.0, wf - 4.0, scheme.control);
            quad(wf - 2.0, 1.0, scheme.control_dark);
            quad(wf - 1.0, 1.0, scheme.control_dark_dark);
        },
    )
    .absolute()
    .left_0()
    .right_0()
    .bottom(px(-1.0))
    .h(px(1.0))
    .into_any_element()
}

impl RenderOnce for TabControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let on_select = self.on_select;
        let selected = self.selected;
        let count = self.tabs.len();
        let focus = focus_handle(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let key_select = on_select.clone();
        let tabs: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let is_sel = i == selected;
                let handler = on_select.clone();
                let click_focus = focus.clone();
                let expand = if is_sel {
                    metrics::TAB_SELECTED_EXPAND
                } else {
                    0.0
                };
                let tab = div()
                    .id((self.id.clone(), format!("item-{}", i)))
                    .relative()
                    .h(px(metrics::TAB_HEIGHT
                        + if is_sel {
                            metrics::TAB_SELECTED_EXTRA_HEIGHT
                        } else {
                            0.0
                        }))
                    .mt(px(-expand))
                    .ml(px(-expand))
                    .mr(px(-expand))
                    .px(px(metrics::TAB_PADDING_X + expand))
                    .bg(scheme.control)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(move |_, window, cx| {
                        click_focus.focus(window, cx);
                        if let Some(f) = &handler {
                            f(i, window, cx);
                        }
                    })
                    .child(Label::new(label, scheme))
                    .child(tab_edges(scheme))
                    .when(is_sel, |d| d.child(tab_merge_strip(scheme)))
                    .when(is_sel && focused, |d| {
                        d.child(focus_rect_overlay_margins(
                            metrics::TAB_FOCUS_MARGIN_X,
                            metrics::TAB_FOCUS_MARGIN_TOP,
                            metrics::TAB_FOCUS_MARGIN_X,
                            metrics::TAB_FOCUS_MARGIN_BOTTOM,
                            scheme.control_text,
                        ))
                    });
                if is_sel {
                    // ZIndex 1: selected tab paints over neighbours and
                    // over the page top edge it merges into.
                    gpui_kit::deferred(tab).into_any_element()
                } else {
                    tab.into_any_element()
                }
            })
            .collect();
        // Multi-row: chunk tabs; selected row renders last.
        let per_row = self.tabs_per_row;
        let row_count = if per_row == usize::MAX {
            1
        } else {
            count.div_ceil(per_row).max(1)
        };
        let selected_row = if per_row == usize::MAX {
            0
        } else {
            selected / per_row
        };
        let mut tab_iter = tabs.into_iter();
        let mut rows: Vec<Vec<AnyElement>> = (0..row_count)
            .map(|_| tab_iter.by_ref().take(per_row).collect())
            .collect();
        if row_count > 1 && selected_row + 1 < row_count {
            let sel = rows.remove(selected_row);
            rows.push(sel);
        }
        let strip_height = metrics::TAB_HEADER_MARGIN + metrics::TAB_HEIGHT * row_count as f32;
        base_font(scheme)
            .flex()
            .flex_col()
            .child(
                div()
                    .id((self.id.clone(), "strip"))
                    .relative()
                    .h(px(strip_height))
                    .pt(px(metrics::TAB_HEADER_MARGIN))
                    .pl(px(metrics::TAB_HEADER_MARGIN))
                    .pr(px(metrics::TAB_HEADER_MARGIN))
                    .flex()
                    .flex_col()
                    .items_start()
                    .track_focus(&focus.tab_index(0).tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        if count == 0 {
                            return;
                        }
                        let next = match event.keystroke.key.as_str() {
                            "right" => Some((selected + 1).min(count - 1)),
                            "left" => Some(selected.saturating_sub(1)),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            _ => None,
                        };
                        if let (Some(i), Some(f)) = (next, &key_select) {
                            f(i, window, cx);
                        }
                    })
                    .children(rows.into_iter().map(|row| {
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .h(px(metrics::TAB_HEIGHT))
                            .children(row)
                            .into_any_element()
                    })),
            )
            .child(
                div()
                    .relative()
                    .bg(scheme.control)
                    .p(px(metrics::TAB_PAGE_BORDER + metrics::TAB_PAGE_PADDING))
                    .children(self.children)
                    .child(bevel_overlay(BevelStyle::TabPage, scheme)),
            )
    }
}

// ---------------------------------------------------------------- ProgressBar

#[derive(IntoElement)]
pub struct ProgressBar {
    scheme: Scheme,
    value: f32,
    smooth: bool,
}

impl ProgressBar {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            value: 0.0,
            smooth: false,
        }
    }
    pub fn smooth(mut self, smooth: bool) -> Self {
        self.smooth = smooth;
        self
    }
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let value = self.value;
        let smooth = self.smooth;
        div()
            .relative()
            .h(px(metrics::PROGRESS_HEIGHT))
            .bg(scheme.control)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let inset = 2.0;
                        let inner_w = f32::from(bounds.size.width) - inset * 2.0;
                        let inner_h = f32::from(bounds.size.height) - inset * 2.0;
                        let pitch = metrics::PROGRESS_BLOCK_WIDTH + metrics::PROGRESS_BLOCK_GAP;
                        let max_blocks = ((inner_w + metrics::PROGRESS_BLOCK_GAP) / pitch)
                            .floor()
                            .max(0.0) as usize;
                        if smooth {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(bounds.origin.x + px(inset), bounds.origin.y + px(inset)),
                                    size(px(inner_w * value), px(inner_h)),
                                ),
                                scheme.highlight,
                            ));
                            return;
                        }
                        let filled = (value * max_blocks as f32).floor() as usize;
                        for i in 0..filled.min(max_blocks) {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(
                                        bounds.origin.x + px(inset + i as f32 * pitch),
                                        bounds.origin.y + px(inset),
                                    ),
                                    size(px(metrics::PROGRESS_BLOCK_WIDTH), px(inner_h)),
                                ),
                                scheme.highlight,
                            ));
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
    }
}

// ---------------------------------------------------------------- StatusBar

#[derive(IntoElement)]
pub struct StatusBar {
    scheme: Scheme,
    panels: Vec<(String, Option<f32>, Option<crate::icon::IconKind>)>,
    size_grip: bool,
}

impl StatusBar {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            panels: Vec::new(),
            size_grip: false,
        }
    }
    pub fn size_grip(mut self, grip: bool) -> Self {
        self.size_grip = grip;
        self
    }
    pub fn panel(mut self, text: impl Into<String>, width: Option<f32>) -> Self {
        self.panels.push((text.into(), width, None));
        self
    }
    /// Panel with a 16px icon before the text (Explorer's zone panel:
    /// computer icon + マイ コンピュータ).
    pub fn panel_icon(
        mut self,
        text: impl Into<String>,
        width: Option<f32>,
        icon: crate::icon::IconKind,
    ) -> Self {
        self.panels.push((text.into(), width, Some(icon)));
        self
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let grip = self.size_grip;
        base_font(scheme)
            .relative()
            .flex()
            .flex_row()
            .gap(px(metrics::STATUS_PANEL_GAP))
            .children(self.panels.into_iter().map(|(text, width, icon)| {
                div()
                    .relative()
                    .h(px(metrics::STATUS_PANEL_HEIGHT))
                    .px(px(metrics::STATUS_PANEL_PADDING_X))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .overflow_hidden()
                    .when_some(width, |d, w| d.w(px(w)))
                    .when(width.is_none(), |d| d.flex_1())
                    .when_some(icon, |d, kind| {
                        d.child(crate::icon::icon(kind, 16.0, scheme, false))
                    })
                    .child(Label::new(text, scheme))
                    .child(bevel_overlay(BevelStyle::Etched, scheme))
                    .into_any_element()
            }))
            .when(grip, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            // Classic size grip: three diagonal ridges
                            // in the 13x13 bottom-right corner, each
                            // ridge a 2px shadow line with a 1px
                            // highlight below-right of it, running
                            // NE-SW (from the right edge down to the
                            // bottom edge) so the triangle fills the
                            // corner. The old dotted version had the
                            // triangle mirrored (apex at top-left).
                            let right =
                                (f32::from(bounds.origin.x + bounds.size.width)).round() as i32;
                            let bottom =
                                (f32::from(bounds.origin.y + bounds.size.height)).round() as i32;
                            let mut dot = |dx: i32, dy: i32, color: Rgb| {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(
                                            px((right - 1 - dx) as f32),
                                            px((bottom - 1 - dy) as f32),
                                        ),
                                        size(px(1.0), px(1.0)),
                                    ),
                                    color,
                                ));
                            };
                            // Face triangle first: erases the last
                            // panel's etched corner under the grip.
                            for dy in 0..13 {
                                for dx in 0..(13 - dy) {
                                    dot(dx, dy, scheme.control);
                                }
                            }
                            // Diagonals dx+dy = d. Shadow pairs at
                            // d = 1,2 / 5,6 / 9,10, highlight at
                            // d = 3 / 7 / 11 (4px pitch).
                            for d in 0..13 {
                                let color = if [1, 2, 5, 6, 9, 10].contains(&d) {
                                    Some(scheme.control_dark)
                                } else if [3, 7, 11].contains(&d) {
                                    Some(scheme.control_light_light)
                                } else {
                                    None
                                };
                                if let Some(color) = color {
                                    for dx in 0..=d {
                                        dot(dx, d - dx, color);
                                    }
                                }
                            }
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
            })
    }
}

// ---------------------------------------------------------------- ToolBar

#[derive(IntoElement)]
pub struct ToolBar {
    scheme: Scheme,
    etched_line: bool,
    children: Vec<AnyElement>,
}

impl ToolBar {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            etched_line: true,
            children: Vec::new(),
        }
    }
    /// Etched line under the toolbar (off when a RebarBand already
    /// draws it).
    pub fn etched_line(mut self, etched: bool) -> Self {
        self.etched_line = etched;
        self
    }
}

impl ParentElement for ToolBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToolBar {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        base_font(scheme)
            .relative()
            .bg(scheme.control)
            .px(px(2.0))
            .py(px(1.0))
            .flex()
            .flex_row()
            .items_center()
            .children(self.children)
            .when(self.etched_line, |d| {
                d.child(
                    // Etched line under the band (rebar style).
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
            })
    }
}

/// Vertical etched separator between toolbar button groups
/// (after 上へ, after 貼り付け, after 元に戻す in Explorer).
#[derive(IntoElement)]
pub struct ToolSeparator {
    scheme: Scheme,
}

impl ToolSeparator {
    pub fn new(scheme: Scheme) -> Self {
        Self { scheme }
    }
}

impl RenderOnce for ToolSeparator {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        div()
            .relative()
            .w(px(7.0))
            .self_stretch()
            .flex_none()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let x = bounds.origin.x + px(3.0);
                        let y = bounds.origin.y + px(2.0);
                        let h = bounds.size.height - px(4.0);
                        window.paint_quad(fill(
                            Bounds::new(point(x, y), size(px(1.0), h)),
                            scheme.control_dark,
                        ));
                        window.paint_quad(fill(
                            Bounds::new(point(x + px(1.0), y), size(px(1.0), h)),
                            scheme.control_light_light,
                        ));
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolTextLayout {
    Below,
    Right,
    None,
}

#[derive(IntoElement)]
pub struct ToolButton {
    id: ElementId,
    label: String,
    scheme: Scheme,
    toggled: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    icon: Option<crate::icon::IconKind>,
    layout: ToolTextLayout,
    large_icon: bool,
    width: Option<f32>,
    dropdown: Option<(Vec<MenuItem>, SelectHandler)>,
}

impl ToolButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scheme,
            toggled: false,
            disabled: false,
            on_click: None,
            icon: None,
            layout: ToolTextLayout::Right,
            large_icon: false,
            width: None,
            dropdown: None,
        }
    }
    pub fn icon(mut self, kind: crate::icon::IconKind) -> Self {
        self.icon = Some(kind);
        self
    }
    pub fn layout(mut self, layout: ToolTextLayout) -> Self {
        self.layout = layout;
        self
    }
    pub fn large_icon(mut self, large: bool) -> Self {
        self.large_icon = large;
        self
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
    /// Fixed button width (Explorer's large buttons are ~48-64 wide
    /// regardless of label).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// Small ▾ zone on the right edge opening a menu (戻る/進む history,
    /// 表示 modes). The main area still fires `on_click`.
    pub fn dropdown_menu(
        mut self,
        items: Vec<MenuItem>,
        f: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.dropdown = Some((items, Rc::new(f)));
        self
    }
}

impl RenderOnce for ToolButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let hover_state = bool_state(&self.id, "hover", window, cx);
        let pressed_state = bool_state(&self.id, "pressed", window, cx);
        let menu_open_state = bool_state(&self.id, "menu-open", window, cx);
        let hovered = *hover_state.read(cx);
        let menu_open = *menu_open_state.read(cx);
        let pressed = (*pressed_state.read(cx) || self.toggled || menu_open) && !self.disabled;
        let on_click = self.on_click;
        let disabled = self.disabled;
        let hover_set = hover_state.clone();
        let down_state = pressed_state.clone();
        let up_state = pressed_state.clone();
        let layout = self.layout;
        let icon_kind = self.icon;
        let icon_size = if self.large_icon {
            metrics::TOOLBAR_ICON_LARGE
        } else {
            metrics::TOOLBAR_ICON_SMALL
        };
        // Large icon + label below = Explorer's 42px button.
        let height = match layout {
            ToolTextLayout::Below if self.large_icon => 42.0,
            ToolTextLayout::Below => icon_size + 16.0,
            _ => metrics::TOOLBAR_BUTTON_HEIGHT.max(icon_size + 6.0),
        };
        let has_dropdown = self.dropdown.is_some();
        // Split layout: main area + 12px arrow zone beside it, one
        // bevel around both (overlay arrows do not hit-test over
        // the button in GPUI).
        let main_width = self.width.map(|w| if has_dropdown { w - 12.0 } else { w });
        let button = base_font(scheme)
            .id(self.id.clone())
            .relative()
            .h(px(height))
            .when_some(main_width, |d, w| d.w(px(w)).flex_none())
            .when(main_width.is_none(), |d| {
                d.px(px(metrics::TOOLBAR_BUTTON_PADDING_X))
            })
            .bg(scheme.control)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .when(!disabled, |d| {
                d.on_hover(move |hovered, _, cx| set_bool(&hover_set, *hovered, cx))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        set_bool(&down_state, true, cx)
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        set_bool(&up_state, false, cx)
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_click {
                            f(window, cx);
                        }
                    })
            })
            .child(
                div()
                    .flex()
                    .when(layout == ToolTextLayout::Below, |d| d.flex_col())
                    .when(layout != ToolTextLayout::Below, |d| d.flex_row())
                    .items_center()
                    .gap(px(if layout == ToolTextLayout::Below {
                        2.0
                    } else {
                        3.0
                    }))
                    .when(pressed, |d| {
                        d.pl(px(metrics::PRESSED_OFFSET))
                            .pt(px(metrics::PRESSED_OFFSET))
                    })
                    .when_some(icon_kind, |d, kind| {
                        d.child(crate::icon::icon(kind, icon_size, scheme, disabled))
                    })
                    .when(layout != ToolTextLayout::None, |d| {
                        d.child(Label::new(self.label.clone(), scheme).disabled(disabled))
                    }),
            )
            .when(pressed && !has_dropdown, |d| {
                d.child(bevel_overlay(BevelStyle::ThinPressed, scheme))
            })
            .when(hovered && !pressed && !disabled && !has_dropdown, |d| {
                d.child(bevel_overlay(BevelStyle::ThinRaised, scheme))
            });
        match self.dropdown {
            None => button.into_any_element(),
            Some((items, handler)) => {
                let open_set = menu_open_state.clone();
                let arrow_hover = hover_state.clone();
                let arrow = div()
                    .id((self.id.clone(), "dropdown-arrow"))
                    .relative()
                    .w(px(12.0))
                    .h(px(height))
                    .flex_none()
                    .bg(scheme.control)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!disabled, |d| {
                        d.on_hover(move |hovered, _, cx| set_bool(&arrow_hover, *hovered, cx))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let now = !*open_set.read(cx);
                                set_bool(&open_set, now, cx);
                                cx.stop_propagation();
                            })
                    })
                    .child(
                        div()
                            .relative()
                            .w(px(9.0))
                            .h(px(9.0))
                            .child(triangle(Triangle::Down, scheme)),
                    );
                let close_set = menu_open_state.clone();
                let select_set = menu_open_state.clone();
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .child(button)
                    .child(
                        MenuPopup::new((self.id.clone(), "dropdown"), scheme)
                            .items(items)
                            .open(menu_open && !disabled)
                            .on_open_change(move |open, _, cx| set_bool(&close_set, open, cx))
                            .on_select(move |id, window, cx| {
                                set_bool(&select_set, false, cx);
                                if let Ok(index) = id.parse::<usize>() {
                                    handler(index, window, cx);
                                }
                            })
                            .child(arrow),
                    )
                    .when(pressed, |d| {
                        d.child(bevel_overlay(BevelStyle::ThinPressed, scheme))
                    })
                    .when(hovered && !pressed && !disabled, |d| {
                        d.child(bevel_overlay(BevelStyle::ThinRaised, scheme))
                    })
                    .into_any_element()
            }
        }
    }
}

// ---------------------------------------------------------------- ScrollBar

#[derive(IntoElement)]
pub struct ScrollBar {
    id: ElementId,
    scheme: Scheme,
    vertical: bool,
    value: f32,
    thumb_fraction: f32,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl ScrollBar {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            vertical: true,
            value: 0.0,
            thumb_fraction: 0.3,
            disabled: false,
            on_change: None,
        }
    }
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }
    pub fn thumb_fraction(mut self, fraction: f32) -> Self {
        self.thumb_fraction = fraction.clamp(0.05, 1.0);
        self
    }
    pub fn on_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
    /// Always-present but inert (Explorer panes keep both scrollbars;
    /// arrows emboss and the thumb fills the track when nothing
    /// overflows).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ScrollBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let vertical = self.vertical;
        let value = if self.disabled { 0.0 } else { self.value };
        let fraction = if self.disabled {
            1.0
        } else {
            self.thumb_fraction
        };
        let disabled = self.disabled;
        // Track bounds captured during prepaint for drag math.
        let bounds_state =
            window.use_keyed_state((self.id.clone(), "bounds"), cx, |_, _| Bounds::default());
        let dragging = bool_state(&self.id, "dragging", window, cx);
        let on_change = self.on_change;

        let arrow = |id: (ElementId, &'static str), kind: Triangle, delta: f32| {
            let handler = on_change.clone();
            div()
                .id(id)
                .relative()
                .w(px(metrics::SCROLLBAR_SIZE))
                .h(px(metrics::SCROLLBAR_SIZE))
                .flex_none()
                .bg(scheme.control)
                .on_click(move |_, window, cx| {
                    if let Some(f) = &handler {
                        f((value + delta).clamp(0.0, 1.0), window, cx);
                    }
                })
                .when(disabled, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(1.0))
                            .left(px(1.0))
                            .size_full()
                            .child(triangle_colored(kind, scheme.control_light_light)),
                    )
                })
                .child(triangle_colored(
                    kind,
                    if disabled {
                        scheme.gray_text
                    } else {
                        scheme.control_text
                    },
                ))
                .child(bevel_overlay(BevelStyle::AltRaised, scheme))
        };

        let track_bounds = bounds_state.clone();
        let down_bounds = bounds_state.clone();
        let drag_state = dragging.clone();
        let track_change = on_change.clone();
        let is_dragging = *dragging.read(cx);
        // Shared with the capture overlay: thumb dragging keeps
        // tracking outside the track and ends on mouse-up anywhere.
        let move_handler: crate::common::DragMoveHandler = {
            let move_state = dragging.clone();
            let move_bounds = bounds_state.clone();
            let thumb_change = on_change.clone();
            Rc::new(move |event, window, cx| {
                if !*move_state.read(cx) {
                    return;
                }
                let bounds = *move_bounds.read(cx);
                let (pos, start, len) = if vertical {
                    (
                        f32::from(event.position.y),
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.height),
                    )
                } else {
                    (
                        f32::from(event.position.x),
                        f32::from(bounds.origin.x),
                        f32::from(bounds.size.width),
                    )
                };
                if len <= 0.0 || fraction >= 1.0 {
                    return;
                }
                let rel = ((pos - start) / len - fraction / 2.0) / (1.0 - fraction);
                if let Some(f) = &thumb_change {
                    f(rel.clamp(0.0, 1.0), window, cx);
                }
            })
        };
        let up_handler: crate::common::ClickHandler = {
            let up_state = dragging.clone();
            Rc::new(move |_, cx| set_bool(&up_state, false, cx))
        };
        let overlay_move = move_handler.clone();
        let overlay_up = up_handler.clone();
        let track = div()
            .id((self.id.clone(), "track"))
            .relative()
            .flex_1()
            .bg(scheme.window)
            .bg(gpui_kit::checkerboard(scheme.control, 1.0))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        track_bounds.update(cx, |b, _| *b = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                // Page toward the click if it lands outside the thumb.
                let bounds = *down_bounds.read(cx);
                let (pos, start, len) = if vertical {
                    (
                        f32::from(event.position.y),
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.height),
                    )
                } else {
                    (
                        f32::from(event.position.x),
                        f32::from(bounds.origin.x),
                        f32::from(bounds.size.width),
                    )
                };
                if len <= 0.0 {
                    return;
                }
                let rel = (pos - start) / len;
                let thumb_start = value * (1.0 - fraction);
                if rel < thumb_start || rel > thumb_start + fraction {
                    let delta = if rel < thumb_start {
                        -fraction
                    } else {
                        fraction
                    };
                    if let Some(f) = &track_change {
                        f((value + delta).clamp(0.0, 1.0), window, cx);
                    }
                }
            })
            .child(
                div()
                    .id((self.id.clone(), "thumb"))
                    .absolute()
                    .bg(scheme.control)
                    .when(vertical, |d| {
                        d.left_0()
                            .w_full()
                            .top(relative(value * (1.0 - fraction)))
                            .h(relative(fraction))
                            .min_h(px(metrics::SCROLLBAR_SIZE))
                    })
                    .when(!vertical, |d| {
                        d.top_0()
                            .h_full()
                            .left(relative(value * (1.0 - fraction)))
                            .w(relative(fraction))
                            .min_w(px(metrics::SCROLLBAR_SIZE))
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        set_bool(&drag_state, true, cx);
                        cx.stop_propagation();
                    })
                    .on_mouse_move(move |event, window, cx| move_handler(event, window, cx))
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        up_handler(window, cx)
                    })
                    .child(bevel_overlay(BevelStyle::AltRaised, scheme)),
            );

        let (first, second) = if vertical {
            (Triangle::Up, Triangle::Down)
        } else {
            (Triangle::Left, Triangle::Right)
        };
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .flex()
            .when(vertical, |d| d.flex_col().w(px(metrics::SCROLLBAR_SIZE)))
            .when(!vertical, |d| d.flex_row().h(px(metrics::SCROLLBAR_SIZE)))
            .child(arrow((self.id.clone(), "a1"), first, -0.1))
            .child(track)
            .child(arrow((self.id.clone(), "a2"), second, 0.1))
            .when(is_dragging, |d| {
                d.child(crate::common::drag_overlay(
                    (self.id.clone(), "capture").into(),
                    window,
                    overlay_move,
                    overlay_up,
                ))
            })
    }
}

// ---------------------------------------------------------------- MessageBox

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MessageBoxIcon {
    Information,
    Warning,
    Error,
    Question,
}

#[derive(IntoElement)]
pub struct MessageBox {
    id: ElementId,
    title: String,
    message: String,
    scheme: Scheme,
    icon: MessageBoxIcon,
    buttons: Vec<String>,
    on_button: Option<SelectHandler>,
}

impl MessageBox {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<String>,
        message: impl Into<String>,
        scheme: Scheme,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            message: message.into(),
            scheme,
            icon: MessageBoxIcon::Information,
            buttons: vec!["OK".to_string()],
            on_button: None,
        }
    }
    pub fn icon(mut self, icon: MessageBoxIcon) -> Self {
        self.icon = icon;
        self
    }
    pub fn buttons(mut self, buttons: Vec<String>) -> Self {
        self.buttons = buttons;
        self
    }
    pub fn on_button(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_button = Some(Rc::new(f));
        self
    }
}

fn message_icon(icon: MessageBoxIcon, scheme: Scheme) -> AnyElement {
    // 32px pixel icon (2x the 16 grid). The old version was a rough
    // disc with a 20px bold text glyph ("i" / "!" / "x" / "?") on top.
    let kind = match icon {
        MessageBoxIcon::Information => crate::icon::IconKind::Info,
        MessageBoxIcon::Warning => crate::icon::IconKind::Warning,
        MessageBoxIcon::Error => crate::icon::IconKind::Error,
        MessageBoxIcon::Question => crate::icon::IconKind::Question,
    };
    crate::icon::icon(kind, 32.0, scheme, false)
}

impl RenderOnce for MessageBox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let on_button = self.on_button;
        crate::window_frame::ClassicWindow::new(self.title, scheme)
            .child(
                div()
                    .p(px(12.0))
                    .flex()
                    .flex_row()
                    .gap(px(14.0))
                    .child(
                        div()
                            .relative()
                            .w(px(32.0))
                            .h(px(32.0))
                            .flex_none()
                            .child(message_icon(self.icon, scheme)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .pt(px(6.0))
                            .child(Label::new(self.message, scheme)),
                    ),
            )
            .child(
                div()
                    .pb(px(12.0))
                    .flex()
                    .flex_row()
                    .justify_center()
                    .gap(px(metrics::DIALOG_BUTTON_GAP))
                    .children(self.buttons.into_iter().enumerate().map(|(i, label)| {
                        let handler = on_button.clone();
                        Button::new((self.id.clone(), format!("item-{}", i)), label, scheme)
                            .default(i == 0)
                            .on_click(move |window, cx| {
                                if let Some(f) = &handler {
                                    f(i, window, cx);
                                }
                            })
                            .into_any_element()
                    })),
            )
    }
}
