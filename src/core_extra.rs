//! Batch A extras: editable combo box and tooltip.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Popup;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, ElementId, Entity, IntoElement, MouseButton, ParentElement,
    RenderOnce, Styled, Window, div, px,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay};
use crate::common::{SelectHandler, base_font, focus_handle};
use crate::controls::{ScrollBar, Triangle, triangle};
use crate::label::Label;
use crate::metrics;
use crate::theme::Scheme;

// ---------------------------------------------------------- EditableComboBox

#[derive(Default)]
struct EditComboState {
    open: bool,
    highlight: usize,
}

/// CBS_DROPDOWN: editable text field + dropdown list.
#[derive(IntoElement)]
pub struct EditableComboBox {
    id: ElementId,
    scheme: Scheme,
    input: Entity<InputState>,
    items: Vec<String>,
    width: f32,
    on_select: Option<SelectHandler>,
}

impl EditableComboBox {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            input,
            items: Vec::new(),
            width: 200.0,
            on_select: None,
        }
    }
    pub fn items(mut self, items: Vec<String>) -> Self {
        self.items = items;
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

impl RenderOnce for EditableComboBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| {
            EditComboState::default()
        });
        let (open, highlight) = {
            let s = state.read(cx);
            (s.open, s.highlight)
        };
        let focus = focus_handle(&self.id, window, cx);
        let total = self.items.len();
        let on_select = self.on_select;
        let toggle_state = state.clone();
        let key_state = state.clone();
        let key_select = on_select.clone();
        let trigger = base_font(scheme)
            .id((self.id.clone(), "trigger"))
            .w(px(self.width))
            .h(px(metrics::COMBO_HEIGHT))
            .flex()
            .flex_row()
            .track_focus(&focus.tab_index(0).tab_stop(true))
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
                    "f4" => {
                        key_state.update(cx, |s, cx| {
                            s.open = !s.open;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "down" if ks.modifiers.alt => {
                        key_state.update(cx, |s, cx| {
                            s.open = true;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "down" | "up" if is_open && total > 0 => {
                        let dir: isize = if ks.key == "down" { 1 } else { -1 };
                        let next = (hl as isize + dir).clamp(0, total as isize - 1) as usize;
                        key_state.update(cx, |s, cx| {
                            s.highlight = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "enter" if is_open => {
                        key_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                        if let Some(f) = &key_select {
                            f(hl, window, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .bg(scheme.window)
                    .px(px(metrics::TEXTBOX_PADDING_X))
                    .flex()
                    .items_center()
                    .child(div().flex_1().child(Input::new(&self.input)))
                    .child(bevel_overlay(BevelStyle::Sunken, scheme)),
            )
            .child(
                div()
                    .id((self.id.clone(), "button"))
                    .relative()
                    .w(px(metrics::COMBO_BUTTON_WIDTH))
                    .h_full()
                    .bg(scheme.control)
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        toggle_state.update(cx, |s, cx| {
                            s.open = !s.open;
                            cx.notify();
                        });
                    })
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
                        out_state.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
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

// ------------------------------------------------------------------ ToolTip

#[derive(Default)]
struct TipState {
    hovered: bool,
    shown: bool,
    generation: u64,
}

/// Pale-yellow tooltip (#ffffe1) after a hover delay, Win98 style.
#[derive(IntoElement)]
pub struct ToolTip {
    id: ElementId,
    scheme: Scheme,
    text: String,
    children: Vec<AnyElement>,
}

impl ToolTip {
    pub fn new(id: impl Into<ElementId>, text: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            text: text.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for ToolTip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToolTip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state =
            window.use_keyed_state((self.id.clone(), "tip"), cx, |_, _| TipState::default());
        let shown = state.read(cx).shown;
        let hover_state = state.clone();
        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .on_hover(move |hovered, _, cx| {
                let hovered = *hovered;
                let generation = hover_state.update(cx, |s, cx| {
                    s.hovered = hovered;
                    if !hovered {
                        s.shown = false;
                    }
                    s.generation += 1;
                    cx.notify();
                    s.generation
                });
                if hovered {
                    let state = hover_state.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(500))
                            .await;
                        state.update(cx, |s, cx| {
                            if s.hovered && s.generation == generation {
                                s.shown = true;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
            })
            .children(self.children);
        let mut popup = Popup::new((self.id.clone(), "popup"), trigger).anchor(Anchor::BottomLeft);
        if shown {
            popup = popup.content(
                base_font(scheme)
                    .relative()
                    .bg(scheme.info)
                    .text_color(scheme.info_text)
                    .px(px(metrics::TOOLTIP_PADDING_X))
                    .py(px(metrics::TOOLTIP_PADDING_Y))
                    .border_1()
                    .border_color(scheme.window_frame)
                    .child(Label::new(self.text, scheme).color(scheme.info_text)),
            );
        }
        popup
    }
}
