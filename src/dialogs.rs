//! Classic common dialogs, data-driven: no filesystem or printer access,
//! every result leaves through a callback and the caller decides what to
//! do with it. All dialogs are `RenderOnce` builders whose internal state
//! (selection, toggles, text) lives in keyed element state, so they can be
//! dropped into a conditional render and removed by the caller's callback.
//!
//! Keyboard contract shared by every dialog: Esc cancels/closes, Enter
//! activates the default button, and the underlined access keys work with
//! Alt. Labels are Korean, matching the Win98 Korean common dialogs.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::base::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Entity, FontWeight, IntoElement, ParentElement, RenderOnce,
    Styled, Window, canvas, div, fill, linear_gradient, point, px, relative, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay, focus_rect_overlay};
use crate::common::{ClickHandler, base_font, focus_handle, scroll_start};
use crate::controls::{
    Button, CheckBox, ComboBox, GroupBox, ListBox, RadioButton, TextBox, Triangle, triangle,
};
use crate::icon::{IconKind, icon};
use crate::label::Label;
use crate::metrics;
use crate::theme::{Rgb, Scheme};

type StringHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
type PairHandler = Rc<dyn Fn(String, String, &mut Window, &mut App)>;
type IntHandler = Rc<dyn Fn(i64, &mut Window, &mut App)>;
type KeyHandler = Rc<dyn Fn(&gpui_kit::KeyDownEvent, &mut Window, &mut App)>;

fn update<T: 'static>(state: &Entity<T>, cx: &mut App, f: impl FnOnce(&mut T)) {
    state.update(cx, |s, cx| {
        f(s);
        cx.notify();
    });
}

/// A gpui-base single-line input state created once per dialog id and
/// seeded with `initial`. Controlled dialogs reconcile later builder
/// values into it themselves (see InputBox).
fn input_state(
    id: &ElementId,
    key: &'static str,
    initial: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let initial = initial.to_string();
    window.use_keyed_state((id.clone(), key), cx, move |window, cx| {
        let mut state = InputState::new(window, cx);
        if !initial.is_empty() {
            state.set_value(initial, window, cx);
        }
        state
    })
}

fn input_value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

fn set_input(state: &Entity<InputState>, value: String, window: &mut Window, cx: &mut App) {
    state.update(cx, |s, cx| s.set_value(value, window, cx));
}

fn is_alt_key(event: &gpui_kit::KeyDownEvent, ch: &str) -> bool {
    event.keystroke.modifiers.alt && event.keystroke.key == ch
}

fn is_enter(event: &gpui_kit::KeyDownEvent) -> bool {
    event.keystroke.key == "enter" && !event.keystroke.modifiers.alt
}

/// The caption close glyph: a 2px-stroke X, own pixel coordinates.
fn close_glyph(scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            for i in 0..6 {
                let f = i as f32;
                window.paint_quad(fill(
                    Bounds::new(
                        point(x + px(5.0 + f), y + px(4.0 + f)),
                        size(px(2.0), px(1.0)),
                    ),
                    scheme.control_text,
                ));
                window.paint_quad(fill(
                    Bounds::new(
                        point(x + px(10.0 - f), y + px(4.0 + f)),
                        size(px(2.0), px(1.0)),
                    ),
                    scheme.control_text,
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

fn caption_close_button(
    id: ElementId,
    scheme: Scheme,
    on_close: Option<ClickHandler>,
) -> AnyElement {
    div()
        .id(id)
        .relative()
        .w(px(metrics::CAPTION_BUTTON_WIDTH))
        .h(px(metrics::CAPTION_BUTTON_HEIGHT))
        .flex_none()
        .bg(scheme.control)
        .on_click(move |_, window, cx| {
            if let Some(f) = &on_close {
                f(window, cx);
            }
        })
        .child(close_glyph(scheme))
        .child(bevel_overlay(BevelStyle::AltRaised, scheme))
        .into_any_element()
}

fn button_row(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .justify_end()
        .gap(px(metrics::DIALOG_BUTTON_GAP))
        .children(children)
        .into_any_element()
}

/// OK/취소 pair (or 확인/취소, 열기/취소...) right-aligned, default first.
fn ok_cancel_row(
    id: &ElementId,
    scheme: Scheme,
    ok_label: &str,
    on_ok: Option<ClickHandler>,
    on_cancel: Option<ClickHandler>,
) -> AnyElement {
    button_row(vec![
        Button::new((id.clone(), "ok"), ok_label.to_string(), scheme)
            .default(true)
            .on_click(move |window, cx| {
                if let Some(f) = &on_ok {
                    f(window, cx);
                }
            })
            .into_any_element(),
        Button::new((id.clone(), "cancel"), "キャンセル(&C)", scheme)
            .on_click(move |window, cx| {
                if let Some(f) = &on_cancel {
                    f(window, cx);
                }
            })
            .into_any_element(),
    ])
}

fn etched_hline(scheme: Scheme) -> AnyElement {
    div()
        .relative()
        .h(px(2.0))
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

/// Own numeric field (the RGB / margin / copies fields): focusable sunken
/// box, digits (and one '.' when `decimal`), Backspace/Delete, caret shown
/// as a 1px bar while focused. The value string is owned by the dialog.
#[allow(clippy::too_many_arguments)]
fn numeric_field(
    id: ElementId,
    scheme: Scheme,
    value: String,
    width: f32,
    decimal: bool,
    on_change: StringHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = focus_handle(&id, window, cx);
    let focused = focus.is_focused(window);
    let click_focus = focus.clone();
    base_font(scheme)
        .id(id)
        .relative()
        .w(px(width))
        .h(px(metrics::TEXTBOX_HEIGHT))
        .bg(scheme.window)
        .text_color(scheme.window_text)
        .px(px(metrics::TEXTBOX_PADDING_X))
        .flex()
        .flex_row()
        .items_center()
        .track_focus(&focus.tab_index(0).tab_stop(true))
        .on_click(move |_, window, cx| click_focus.focus(window, cx))
        .on_key_down({
            let value = value.clone();
            move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let mut next = value.clone();
                match key {
                    "backspace" => {
                        next.pop();
                    }
                    "delete" => next.clear(),
                    "." if decimal && !next.contains('.') => next.push('.'),
                    "-" if next.is_empty() => next.push('-'),
                    k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => {
                        if next.trim_start_matches('-').len() < 6 {
                            next.push_str(k);
                        }
                    }
                    _ => return,
                }
                on_change(next, window, cx);
                cx.stop_propagation();
            }
        })
        .child(Label::new(value, scheme).color(scheme.window_text))
        .when(focused, |d| {
            d.child(
                div()
                    .ml(px(1.0))
                    .w(px(1.0))
                    .h(px(13.0))
                    .bg(scheme.window_text),
            )
        })
        .child(bevel_overlay(BevelStyle::Sunken, scheme))
        .into_any_element()
}

/// Numeric field with the classic stacked up/down spin buttons.
#[allow(clippy::too_many_arguments)]
fn spin_field(
    id: ElementId,
    scheme: Scheme,
    value: i64,
    min: i64,
    max: i64,
    width: f32,
    on_change: IntHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text_change = on_change.clone();
    let field = numeric_field(
        (id.clone(), "field").into(),
        scheme,
        value.to_string(),
        width,
        false,
        Rc::new(move |s: String, window: &mut Window, cx: &mut App| {
            if let Ok(v) = s.parse::<i64>() {
                text_change(v.clamp(min, max), window, cx);
            }
        }),
        window,
        cx,
    );
    let spin_button = |key: &'static str, kind: Triangle, delta: i64| {
        let handler = on_change.clone();
        div()
            .id((id.clone(), key))
            .relative()
            .w(px(metrics::UPDOWN_BUTTON_WIDTH))
            .h(px(metrics::TEXTBOX_HEIGHT / 2.0))
            .bg(scheme.control)
            .on_click(move |_, window, cx| {
                handler((value + delta).clamp(min, max), window, cx);
            })
            .child(triangle(kind, scheme))
            .child(bevel_overlay(BevelStyle::AltRaised, scheme))
            .into_any_element()
    };
    div()
        .flex()
        .flex_row()
        .child(field)
        .child(
            div()
                .flex()
                .flex_col()
                .child(spin_button("up", Triangle::Up, 1))
                .child(spin_button("down", Triangle::Down, -1)),
        )
        .into_any_element()
}

// ------------------------------------------------------------ DialogFrame

/// Fixed dialog frame: gradient caption with only a close button (no
/// maximize), raised frame, Esc closes. Children are padded by
/// `DIALOG_PADDING`.
#[derive(IntoElement)]
pub struct DialogFrame {
    id: ElementId,
    title: String,
    scheme: Scheme,
    width: Option<f32>,
    on_close: Option<ClickHandler>,
    inputs: Vec<Entity<InputState>>,
    children: Vec<AnyElement>,
}

impl DialogFrame {
    pub fn new(id: impl Into<ElementId>, title: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            scheme,
            width: None,
            on_close: None,
            inputs: Vec::new(),
            children: Vec::new(),
        }
    }
    /// Text inputs inside the dialog. One Esc press closes the
    /// dialog even while an input has focus, except that cancelling
    /// an IME composition takes priority, like Windows.
    pub fn inputs(mut self, inputs: Vec<Entity<InputState>>) -> Self {
        self.inputs = inputs;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl ParentElement for DialogFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DialogFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let focus = focus_handle(&self.id, window, cx);
        let on_close = self.on_close;
        let key_close = on_close.clone();
        // Esc interceptor: a single press closes the dialog even
        // when a text input would consume it first; IME composition
        // cancel wins the press instead (suppress flag then stops
        // the bubble handler below from also closing).
        let esc = crate::common::esc_intercept(&self.id, window, cx);
        {
            let mut d = esc.borrow_mut();
            d.active = on_close.is_some();
            d.inputs = self.inputs.clone();
            d.focus = Some(focus.clone());
            d.on_escape = on_close.clone();
        }
        let esc_bubble = esc.clone();
        base_font(scheme)
            .id(self.id.clone())
            .relative()
            .bg(scheme.control)
            .p(px(metrics::WINDOW_FRAME))
            .flex()
            .flex_col()
            .when_some(self.width, |d, w| d.w(px(w)))
            .track_focus(&focus.tab_index(0).tab_stop(false))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    if crate::common::esc_suppressed(&esc_bubble) {
                        // This press cancelled IME composition only.
                        cx.stop_propagation();
                        return;
                    }
                    if let Some(f) = &key_close {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .h(px(metrics::DIALOG_TITLE_HEIGHT))
                    .bg(linear_gradient(
                        90.0,
                        gpui_kit::linear_color_stop(scheme.active_caption, 0.0),
                        gpui_kit::linear_color_stop(scheme.gradient_active_caption, 1.0),
                    ))
                    .flex()
                    .flex_row()
                    .items_center()
                    .pl(px(6.0))
                    .pr(px(2.0))
                    .gap(px(4.0))
                    .child(
                        div().flex_1().overflow_hidden().child(
                            Label::new(self.title, scheme)
                                .bold(true)
                                .color(scheme.active_caption_text),
                        ),
                    )
                    .child(caption_close_button(
                        (self.id.clone(), "close").into(),
                        scheme,
                        on_close,
                    )),
            )
            .child(
                div()
                    .p(px(metrics::DIALOG_PADDING))
                    .flex()
                    .flex_col()
                    .gap(px(metrics::FIELD_ROW_GAP + 2.0))
                    .children(self.children),
            )
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}

/// Root wrapper giving a dialog its Enter / Alt+access-key / Esc handling
/// even when focus sits on the dialog itself rather than a child control.
fn dialog_root(id: &ElementId, on_key: KeyHandler, frame: DialogFrame) -> AnyElement {
    div()
        .id((id.clone(), "root"))
        .on_key_down(move |event, window, cx| on_key(event, window, cx))
        .child(frame)
        .into_any_element()
}

// --------------------------------------------------------------- InputBox

#[derive(IntoElement)]
pub struct InputBox {
    id: ElementId,
    title: String,
    prompt: String,
    scheme: Scheme,
    value: String,
    on_ok: Option<StringHandler>,
    on_cancel: Option<ClickHandler>,
    on_change: Option<StringHandler>,
}

impl InputBox {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<String>,
        prompt: impl Into<String>,
        scheme: Scheme,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            prompt: prompt.into(),
            scheme,
            value: String::new(),
            on_ok: None,
            on_cancel: None,
            on_change: None,
        }
    }
    /// Controlled value: external changes rewrite the field (without
    /// disturbing the caret when the parent echoes typing back), and
    /// edits report through `on_change`.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    pub fn on_change(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
    pub fn on_ok(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for InputBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let input = input_state(&self.id, "input", &self.value, window, cx);
        // Controlled sync + change reporting.
        let sync = window.use_keyed_state((self.id.clone(), "value-sync"), cx, |_, _| {
            (String::new(), false)
        });
        let prop_changed = sync.update(cx, |s, _| {
            let changed = !s.1 || s.0 != self.value;
            if changed {
                s.0 = self.value.clone();
                s.1 = true;
            }
            changed
        });
        if prop_changed && input_value(&input, cx) != self.value {
            set_input(&input, self.value.clone(), window, cx);
        }
        let change_cell = crate::common::callback_cell::<Option<StringHandler>>(
            &self.id,
            "change-callback",
            window,
            cx,
        );
        *change_cell.borrow_mut() = Some(self.on_change.clone());
        let _change_subscription = window.use_keyed_state(
            (self.id.clone(), "change-subscription"),
            cx,
            |window, cx| {
                let cell = change_cell.clone();
                let sync = sync.clone();
                let input = input.clone();
                cx.subscribe_in(&input.clone(), window, move |_, _, event, window, cx| {
                    use gpui_kit::base::input::InputEvent;
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    let value = input_value(&input, cx);
                    sync.update(cx, |s, _| s.0 = value.clone());
                    if let Some(Some(f)) = cell.borrow().clone() {
                        f(value, window, cx);
                    }
                })
            },
        );
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let input = input.clone();
            let on_ok = on_ok.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(input_value(&input, cx), window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();
        let frame = DialogFrame::new(self.id.clone(), self.title, scheme)
            .width(320.0)
            .inputs(vec![input.clone()])
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(Label::new(self.prompt, scheme))
            .child(TextBox::new(input, scheme))
            .child(ok_cancel_row(
                &self.id,
                scheme,
                "OK",
                Some(ok_click),
                on_cancel,
            ));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------------ AboutDialog

/// Own pixel artwork for the About box: a little classic window with a
/// teal desktop and a sun, drawn from 1px quads (no Microsoft artwork).
fn about_icon(scheme: Scheme) -> AnyElement {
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
            // Window body + frame.
            quad(2.0, 6.0, 44.0, 36.0, scheme.control);
            quad(2.0, 6.0, 44.0, 1.0, scheme.control_light_light);
            quad(2.0, 6.0, 1.0, 36.0, scheme.control_light_light);
            quad(45.0, 6.0, 1.0, 36.0, scheme.control_dark_dark);
            quad(2.0, 41.0, 44.0, 1.0, scheme.control_dark_dark);
            // Caption gradient in three bands.
            quad(5.0, 9.0, 14.0, 6.0, scheme.active_caption);
            quad(19.0, 9.0, 14.0, 6.0, Rgb(0x0858a8));
            quad(33.0, 9.0, 10.0, 6.0, scheme.gradient_active_caption);
            quad(37.0, 10.0, 5.0, 4.0, scheme.control);
            // Client area: teal desktop, sun, hills.
            quad(5.0, 17.0, 38.0, 22.0, scheme.desktop);
            for (dx, dy, w) in [
                (30.0, 20.0, 6.0),
                (29.0, 21.0, 8.0),
                (29.0, 24.0, 8.0),
                (30.0, 26.0, 6.0),
            ] {
                quad(dx, dy, w, 2.0, Rgb(0xffe080));
            }
            for i in 0..8 {
                quad(5.0, 38.0 - i as f32, 14.0 - i as f32, 1.0, Rgb(0x008000));
                quad(
                    24.0 + i as f32,
                    38.0 - i as f32,
                    19.0 - i as f32,
                    1.0,
                    Rgb(0x00a000),
                );
            }
            quad(5.0, 38.0, 38.0, 1.0, Rgb(0x008000));
        },
    )
    .w(px(48.0))
    .h(px(48.0))
    .flex_none()
    .into_any_element()
}

#[derive(IntoElement)]
pub struct AboutDialog {
    id: ElementId,
    app_name: String,
    version: String,
    copyright: String,
    scheme: Scheme,
    on_ok: Option<ClickHandler>,
}

impl AboutDialog {
    pub fn new(
        id: impl Into<ElementId>,
        app_name: impl Into<String>,
        version: impl Into<String>,
        copyright: impl Into<String>,
        scheme: Scheme,
    ) -> Self {
        Self {
            id: id.into(),
            app_name: app_name.into(),
            version: version.into(),
            copyright: copyright.into(),
            scheme,
            on_ok: None,
        }
    }
    pub fn on_ok(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for AboutDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let _ = (window, cx);
        let scheme = self.scheme;
        let on_ok = self.on_ok;
        let key_ok = on_ok.clone();
        let title = format!("{} のバージョン情報", self.app_name);
        let info_line = |label: &str, value: String| {
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(96.0))
                        .flex_none()
                        .child(Label::new(label.to_string(), scheme)),
                )
                .child(Label::new(value, scheme))
                .into_any_element()
        };
        let frame = DialogFrame::new(self.id.clone(), title, scheme)
            .width(380.0)
            .on_close({
                let on_ok = on_ok.clone();
                move |window, cx| {
                    if let Some(f) = &on_ok {
                        f(window, cx);
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(14.0))
                    .child(about_icon(scheme))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                Label::new(self.app_name.clone(), scheme)
                                    .bold(true)
                                    .size(metrics::FONT_SIZE_LARGE),
                            )
                            .child(Label::new(format!("バージョン {}", self.version), scheme))
                            .child(Label::new(self.copyright.clone(), scheme)),
                    ),
            )
            .child(etched_hline(scheme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(info_line("製品名:", self.app_name.clone()))
                    .child(info_line("バージョン:", self.version.clone()))
                    .child(info_line("配色:", scheme.name.to_string()))
                    .child(info_line(
                        "UI キット:",
                        "gpui-98 (GPUI Kit 1.0)".to_string(),
                    )),
            )
            .child(button_row(vec![
                Button::new((self.id.clone(), "ok"), "OK", scheme)
                    .default(true)
                    .on_click(move |window, cx| {
                        if let Some(f) = &on_ok {
                            f(window, cx);
                        }
                    })
                    .into_any_element(),
            ]));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || event.keystroke.key == "escape" {
                    if let Some(f) = &key_ok {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------------- FontDialog

#[derive(Clone, Debug, PartialEq)]
pub struct FontChoice {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
}

impl Default for FontChoice {
    fn default() -> Self {
        Self {
            family: "Tahoma".to_string(),
            size: 11.0,
            bold: false,
            italic: false,
        }
    }
}

/// Family names offered by the dialog. Names only: rendering uses the
/// system font of that name when present and falls back otherwise; no
/// font is bundled.
const FONT_FAMILIES: &[&str] = &[
    "Tahoma",
    "MS UI Gothic",
    "MS Gothic",
    "MS Mincho",
    "굴림",
    "굴림체",
    "돋움",
    "바탕",
    "맑은 고딕",
    "Arial",
    "Courier New",
    "Times New Roman",
    "Verdana",
    "Georgia",
];

const FONT_STYLES: &[&str] = &["標準", "斜体", "太字", "太字 斜体"];
const FONT_SIZES: &[f32] = &[
    8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0,
];

struct FontState {
    family: usize,
    style: usize,
    size: usize,
    strike: bool,
    underline: bool,
    last_prop: Option<FontChoice>,
}

fn font_choice_of(state: &FontState) -> FontChoice {
    FontChoice {
        family: FONT_FAMILIES[state.family.min(FONT_FAMILIES.len() - 1)].to_string(),
        size: FONT_SIZES[state.size.min(FONT_SIZES.len() - 1)],
        bold: state.style >= 2,
        italic: state.style % 2 == 1,
    }
}

fn apply_font_choice(state: &mut FontState, choice: &FontChoice) {
    state.family = FONT_FAMILIES
        .iter()
        .position(|f| *f == choice.family)
        .unwrap_or(0);
    state.style = match (choice.bold, choice.italic) {
        (false, false) => 0,
        (false, true) => 1,
        (true, false) => 2,
        (true, true) => 3,
    };
    state.size = FONT_SIZES
        .iter()
        .position(|s| *s == choice.size)
        .unwrap_or(3);
}

#[derive(IntoElement)]
#[allow(clippy::type_complexity)]
pub struct FontDialog {
    id: ElementId,
    scheme: Scheme,
    value: FontChoice,
    on_ok: Option<Rc<dyn Fn(FontChoice, &mut Window, &mut App)>>,
    on_cancel: Option<ClickHandler>,
    on_change: Option<Rc<dyn Fn(FontChoice, &mut Window, &mut App)>>,
}

impl FontDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: FontChoice::default(),
            on_ok: None,
            on_cancel: None,
            on_change: None,
        }
    }
    /// Controlled selection: external changes move the lists, and
    /// picking in the dialog reports through `on_change`.
    pub fn value(mut self, value: FontChoice) -> Self {
        self.value = value;
        self
    }
    pub fn on_change(mut self, f: impl Fn(FontChoice, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
    pub fn on_ok(mut self, f: impl Fn(FontChoice, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for FontDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let initial = self.value.clone();
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| {
            let mut state = FontState {
                family: 0,
                style: 0,
                size: 3,
                strike: false,
                underline: false,
                last_prop: None,
            };
            apply_font_choice(&mut state, &initial);
            state
        });
        // Controlled sync: adopt external value changes.
        if state.read(cx).last_prop.as_ref() != Some(&self.value) {
            let value = self.value.clone();
            state.update(cx, |s, _| {
                apply_font_choice(s, &value);
                s.last_prop = Some(value);
            });
        }
        let on_change = self.on_change.clone();
        let notify_change = {
            let state = state.clone();
            let on_change = on_change.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let choice = font_choice_of(state.read(cx));
                state.update(cx, |s, _| s.last_prop = Some(choice.clone()));
                if let Some(f) = &on_change {
                    f(choice, window, cx);
                }
            }) as ClickHandler
        };
        let (family, style, size_idx, strike, underline) = {
            let s = state.read(cx);
            (s.family, s.style, s.size, s.strike, s.underline)
        };
        let family_name = FONT_FAMILIES[family.min(FONT_FAMILIES.len() - 1)].to_string();
        let font_size = FONT_SIZES[size_idx.min(FONT_SIZES.len() - 1)];
        let bold = style >= 2;
        let italic = style % 2 == 1;
        let choice = FontChoice {
            family: family_name.clone(),
            size: font_size,
            bold,
            italic,
        };
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let on_ok = on_ok.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(choice.clone(), window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();

        let column = |label: &str, list: AnyElement, width: Option<f32>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .when_some(width, |d, w| d.w(px(w)).flex_none())
                .when(width.is_none(), |d| d.flex_1())
                .child(Label::new(label.to_string(), scheme))
                .child(list)
                .into_any_element()
        };
        let family_list = {
            let state = state.clone();
            ListBox::new((self.id.clone(), "family"), scheme)
                .items(FONT_FAMILIES.iter().map(|f| f.to_string()).collect())
                .selected(Some(family))
                .height(132.0)
                .on_select({
                    let notify = notify_change.clone();
                    move |i, window, cx| {
                        update(&state, cx, |s| s.family = i);
                        notify(window, cx);
                    }
                })
                .into_any_element()
        };
        let style_list = {
            let state = state.clone();
            ListBox::new((self.id.clone(), "style"), scheme)
                .items(FONT_STYLES.iter().map(|f| f.to_string()).collect())
                .selected(Some(style))
                .height(66.0)
                .on_select({
                    let notify = notify_change.clone();
                    move |i, window, cx| {
                        update(&state, cx, |s| s.style = i);
                        notify(window, cx);
                    }
                })
                .into_any_element()
        };
        let size_list = {
            let state = state.clone();
            ListBox::new((self.id.clone(), "size"), scheme)
                .items(
                    FONT_SIZES
                        .iter()
                        .map(|s| format!("{}", *s as i64))
                        .collect(),
                )
                .selected(Some(size_idx))
                .height(132.0)
                .on_select({
                    let notify = notify_change.clone();
                    move |i, window, cx| {
                        update(&state, cx, |s| s.size = i);
                        notify(window, cx);
                    }
                })
                .into_any_element()
        };
        let preview = div()
            .relative()
            .h(px(64.0))
            .bg(scheme.window)
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(
                div()
                    .font_family(family_name)
                    .text_size(px(font_size))
                    .line_height(relative(1.0))
                    .text_color(scheme.window_text)
                    .when(bold, |d| d.font_weight(FontWeight::BOLD))
                    .when(italic, |d| d.italic())
                    .when(underline, |d| d.underline())
                    .when(strike, |d| d.line_through())
                    .child("AaBbYyZz 123"),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
            .into_any_element();
        let effects = {
            let strike_state = state.clone();
            let underline_state = state.clone();
            GroupBox::new("文字飾り", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            CheckBox::new((self.id.clone(), "strike"), "取り消し線(&K)", scheme)
                                .checked(strike)
                                .on_click(move |_, cx| {
                                    update(&strike_state, cx, |s| s.strike = !s.strike)
                                }),
                        )
                        .child(
                            CheckBox::new((self.id.clone(), "underline"), "下線(&U)", scheme)
                                .checked(underline)
                                .on_click(move |_, cx| {
                                    update(&underline_state, cx, |s| s.underline = !s.underline)
                                }),
                        ),
                )
                .into_any_element()
        };
        let frame = DialogFrame::new(self.id.clone(), "フォント", scheme)
            .width(440.0)
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .child(column("フォント名(&F):", family_list, None))
                    .child(column("スタイル(&Y):", style_list, Some(132.0)))
                    .child(column("サイズ(&S):", size_list, Some(64.0))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .items_start()
                    .child(div().w(px(132.0)).flex_none().child(effects))
                    .child(
                        div()
                            .flex_1()
                            .child(GroupBox::new("サンプル(&P)", scheme).child(preview)),
                    ),
            )
            .child(ok_cancel_row(
                &self.id,
                scheme,
                "OK(&O)",
                Some(ok_click),
                on_cancel,
            ));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------------ ColorDialog

/// The 48 basic colors of the classic color dialog, 8 columns x 6 rows.
const BASIC_COLORS: [u32; 48] = [
    0xff8080, 0xffff80, 0x80ff80, 0x00ff80, 0x80ffff, 0x0080ff, 0xff80c0, 0xff80ff, 0xff0000,
    0xffff00, 0x80ff00, 0x00ff40, 0x00ffff, 0x0080c0, 0x8080c0, 0xff00ff, 0x804040, 0xff8040,
    0x00ff00, 0x008080, 0x004080, 0x8080ff, 0x800040, 0xff0080, 0x800000, 0xff8000, 0x008000,
    0x008040, 0x0000ff, 0x0000a0, 0x800080, 0x8000ff, 0x400000, 0x804000, 0x004000, 0x004040,
    0x000080, 0x000040, 0x400040, 0x400080, 0x000000, 0x808000, 0x808040, 0x808080, 0x408080,
    0xc0c0c0, 0x400040, 0xffffff,
];

struct ColorState {
    current: Rgb,
    custom: Vec<Rgb>,
    custom_selected: Option<usize>,
}

#[derive(IntoElement)]
#[allow(clippy::type_complexity)]
pub struct ColorDialog {
    id: ElementId,
    scheme: Scheme,
    value: Rgb,
    on_ok: Option<Rc<dyn Fn(Rgb, &mut Window, &mut App)>>,
    on_cancel: Option<ClickHandler>,
}

impl ColorDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            value: Rgb(0x000000),
            on_ok: None,
            on_cancel: None,
        }
    }
    /// Initial color; also shown as the "original" half of the preview.
    pub fn value(mut self, value: Rgb) -> Self {
        self.value = value;
        self
    }
    pub fn on_ok(mut self, f: impl Fn(Rgb, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

fn swatch(
    id: ElementId,
    scheme: Scheme,
    color: Rgb,
    selected: bool,
    on_click: ClickHandler,
) -> AnyElement {
    div()
        .id(id)
        .relative()
        .w(px(21.0))
        .h(px(17.0))
        .flex_none()
        .bg(color)
        .on_click(move |_, window, cx| on_click(window, cx))
        .when(selected, |d| {
            d.border_2()
                .border_color(scheme.window_frame)
                .child(focus_rect_overlay(2.0, scheme.highlight_text))
        })
        .when(!selected, |d| {
            d.child(bevel_overlay(BevelStyle::Sunken, scheme))
        })
        .into_any_element()
}

impl RenderOnce for ColorDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let original = self.value;
        let state =
            window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| ColorState {
                current: original,
                custom: vec![Rgb(0xffffff); 16],
                custom_selected: None,
            });
        let (current, custom, custom_selected) = {
            let s = state.read(cx);
            (s.current, s.custom.clone(), s.custom_selected)
        };
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let on_ok = on_ok.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(current, window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();

        // Basic grid: focusable, arrows move the selection by 1 / 8.
        let grid_focus = focus_handle(&(self.id.clone(), "grid").into(), window, cx);
        let basic: Vec<AnyElement> = BASIC_COLORS
            .iter()
            .enumerate()
            .map(|(i, hex)| {
                let color = Rgb(*hex);
                let state = state.clone();
                swatch(
                    (self.id.clone(), format!("basic-{i}")).into(),
                    scheme,
                    color,
                    current == color && custom_selected.is_none(),
                    Rc::new(move |_, cx| {
                        update(&state, cx, |s| {
                            s.current = color;
                            s.custom_selected = None;
                        })
                    }),
                )
            })
            .collect();
        let basic_grid = {
            let state = state.clone();
            div()
                .id((self.id.clone(), "grid"))
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(3.0))
                .w(px(8.0 * 21.0 + 7.0 * 3.0))
                .track_focus(&grid_focus.tab_index(0).tab_stop(true))
                .on_key_down(move |event, _, cx| {
                    let delta: isize = match event.keystroke.key.as_str() {
                        "right" => 1,
                        "left" => -1,
                        "down" => 8,
                        "up" => -8,
                        _ => return,
                    };
                    update(&state, cx, |s| {
                        let pos = BASIC_COLORS
                            .iter()
                            .position(|hex| Rgb(*hex) == s.current)
                            .unwrap_or(0) as isize;
                        let next = (pos + delta).clamp(0, 47) as usize;
                        s.current = Rgb(BASIC_COLORS[next]);
                        s.custom_selected = None;
                    });
                    cx.stop_propagation();
                })
                .children(basic)
                .into_any_element()
        };
        let custom_grid: Vec<AnyElement> = custom
            .iter()
            .enumerate()
            .map(|(i, color)| {
                let color = *color;
                let state = state.clone();
                swatch(
                    (self.id.clone(), format!("custom-{i}")).into(),
                    scheme,
                    color,
                    custom_selected == Some(i),
                    Rc::new(move |_, cx| {
                        update(&state, cx, |s| {
                            s.current = color;
                            s.custom_selected = Some(i);
                        })
                    }),
                )
            })
            .collect();

        let mut channel = |label: &str, key: &'static str, shift: u32, value: u8| {
            let state = state.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .w(px(52.0))
                        .flex_none()
                        .child(Label::new(label.to_string(), scheme)),
                )
                .child(numeric_field(
                    (self.id.clone(), key).into(),
                    scheme,
                    value.to_string(),
                    48.0,
                    false,
                    Rc::new(move |s: String, _: &mut Window, cx: &mut App| {
                        let v: u32 = s.parse::<u32>().unwrap_or(0).min(255);
                        update(&state, cx, |st| {
                            let mask = !(0xffu32 << shift);
                            st.current = Rgb((st.current.0 & mask) | (v << shift));
                        });
                    }),
                    window,
                    cx,
                ))
                .into_any_element()
        };
        let preview_half = |label: &str, color: Rgb| {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(Label::new(label.to_string(), scheme))
                .child(
                    div()
                        .relative()
                        .w(px(72.0))
                        .h(px(30.0))
                        .bg(color)
                        .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                )
                .into_any_element()
        };
        let add_custom = {
            let state = state.clone();
            Button::new((self.id.clone(), "add-custom"), "色の追加(&A)", scheme)
                .min_width(168.0)
                .on_click(move |_, cx| {
                    update(&state, cx, |s| {
                        let slot = s
                            .custom_selected
                            .or_else(|| s.custom.iter().position(|c| *c == Rgb(0xffffff)))
                            .unwrap_or(0);
                        s.custom[slot] = s.current;
                        s.custom_selected = Some(slot);
                    });
                })
                .into_any_element()
        };
        let frame = DialogFrame::new(self.id.clone(), "色の設定", scheme)
            .width(460.0)
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(14.0))
                    .items_start()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(Label::new("基本色(&B):", scheme))
                            .child(basic_grid)
                            .child(Label::new("作成した色(&C):", scheme))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(3.0))
                                    .w(px(8.0 * 21.0 + 7.0 * 3.0))
                                    .children(custom_grid),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(preview_half("現在の色", current))
                                    .child(preview_half("元の色", original)),
                            )
                            .child(channel("赤(&R):", "r", 16, current.r()))
                            .child(channel("緑(&G):", "g", 8, current.g()))
                            .child(channel("青(&U):", "b", 0, current.b()))
                            .child(add_custom),
                    ),
            )
            .child(ok_cancel_row(
                &self.id,
                scheme,
                "OK(&O)",
                Some(ok_click),
                on_cancel,
            ));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------------- FileDialog

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialogMode {
    Open,
    Save,
}

fn path_separator(dir: &str) -> char {
    if dir.contains('\\') { '\\' } else { '/' }
}

fn join_path(dir: &str, name: &str) -> String {
    if name.starts_with('/') || name.contains(":\\") || name.contains(":/") {
        return name.to_string();
    }
    if dir.is_empty() {
        return name.to_string();
    }
    let sep = path_separator(dir);
    if dir.ends_with(sep) {
        format!("{dir}{name}")
    } else {
        format!("{dir}{sep}{name}")
    }
}

fn parent_path(dir: &str) -> Option<String> {
    let sep = path_separator(dir);
    let trimmed = dir.trim_end_matches(sep);
    if trimmed.is_empty() || trimmed.ends_with(':') {
        return None;
    }
    match trimmed.rfind(sep) {
        Some(0) => Some(sep.to_string()),
        Some(i) => {
            let parent = &trimmed[..i];
            if parent.ends_with(':') {
                Some(format!("{parent}{sep}"))
            } else {
                Some(parent.to_string())
            }
        }
        None => None,
    }
}

/// Ancestor chain from the root down to `dir` itself, for the 위치 combo.
fn ancestors(dir: &str) -> Vec<String> {
    let sep = path_separator(dir);
    let mut out = Vec::new();
    let mut current = Some(dir.to_string());
    while let Some(path) = current {
        current = parent_path(&path);
        out.push(path);
    }
    out.reverse();
    if out.is_empty() {
        out.push(sep.to_string());
    }
    out
}

struct FileState {
    selected: Option<usize>,
    dir: String,
    prop_dir: String,
    type_idx: usize,
}

/// Classic open/save dialog, fully data-driven: the caller supplies the
/// directory listing and receives navigation requests through
/// `on_navigate` (then re-renders with the new `directory`/`files`, or
/// simply lets the dialog track the path internally). No filesystem is
/// touched here.
#[derive(IntoElement)]
pub struct FileDialog {
    id: ElementId,
    scheme: Scheme,
    mode: FileDialogMode,
    title: Option<String>,
    directory: String,
    files: Vec<(String, String, bool)>,
    file_types: Vec<String>,
    on_ok: Option<StringHandler>,
    on_cancel: Option<ClickHandler>,
    on_navigate: Option<StringHandler>,
    on_new_folder: Option<StringHandler>,
}

impl FileDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            mode: FileDialogMode::Open,
            title: None,
            directory: String::new(),
            files: Vec::new(),
            file_types: vec!["すべてのファイル (*.*)".to_string()],
            on_ok: None,
            on_cancel: None,
            on_navigate: None,
            on_new_folder: None,
        }
    }
    pub fn mode(mut self, mode: FileDialogMode) -> Self {
        self.mode = mode;
        self
    }
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn directory(mut self, directory: impl Into<String>) -> Self {
        self.directory = directory.into();
        self
    }
    /// `(name, kind, is_dir)` rows for the current directory.
    pub fn files(mut self, files: Vec<(String, String, bool)>) -> Self {
        self.files = files;
        self
    }
    pub fn file_types(mut self, file_types: Vec<String>) -> Self {
        self.file_types = file_types;
        self
    }
    /// Receives the chosen full path.
    pub fn on_ok(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
    /// Receives the directory the user navigated to; supply its listing
    /// via `directory`/`files` on the next render.
    pub fn on_navigate(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }
    /// 새 폴더 button: receives the current directory.
    pub fn on_new_folder(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_new_folder = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for FileDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let prop_dir = self.directory.clone();
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| FileState {
            selected: None,
            dir: prop_dir.clone(),
            prop_dir,
            type_idx: 0,
        });
        // Adopt a new directory supplied by the caller (the answer to an
        // on_navigate), without fighting internal navigation when the
        // caller leaves the prop unchanged.
        if state.read(cx).prop_dir != self.directory {
            let dir = self.directory.clone();
            state.update(cx, |s, _| {
                s.dir = dir.clone();
                s.prop_dir = dir;
                s.selected = None;
            });
        }
        let (selected, dir, type_idx) = {
            let s = state.read(cx);
            (s.selected, s.dir.clone(), s.type_idx)
        };
        let name_input = input_state(&self.id, "filename", "", window, cx);
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let on_navigate = self.on_navigate;
        let files = self.files;

        let navigate: StringHandler = {
            let state = state.clone();
            let on_navigate = on_navigate.clone();
            Rc::new(move |target: String, window: &mut Window, cx: &mut App| {
                update(&state, cx, |s| {
                    s.dir = target.clone();
                    s.selected = None;
                });
                if let Some(f) = &on_navigate {
                    f(target, window, cx);
                }
            })
        };
        let choose: ClickHandler = {
            let name_input = name_input.clone();
            let on_ok = on_ok.clone();
            let navigate = navigate.clone();
            let selected_entry = selected.and_then(|i| files.get(i).cloned());
            let dir = dir.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let typed = input_value(&name_input, cx);
                let name = if typed.trim().is_empty() {
                    match &selected_entry {
                        Some((name, _, _)) => name.clone(),
                        None => return,
                    }
                } else {
                    typed.trim().to_string()
                };
                // Opening a selected folder with an empty name field
                // navigates into it, like the original.
                if typed.trim().is_empty()
                    && let Some((_, _, true)) = &selected_entry
                {
                    navigate(join_path(&dir, &name), window, cx);
                    return;
                }
                if let Some(f) = &on_ok {
                    f(join_path(&dir, &name), window, cx);
                }
            })
        };
        let key_choose = choose.clone();
        let key_cancel = on_cancel.clone();

        // Top row: 위치 combo + 상위 폴더 / 새 폴더.
        let chain = ancestors(&dir);
        let location = {
            let navigate = navigate.clone();
            let chain = chain.clone();
            ComboBox::new((self.id.clone(), "location"), scheme)
                .items(chain.clone())
                .selected(chain.len() - 1)
                .width(236.0)
                .on_select(move |i, window, cx| {
                    if let Some(target) = chain.get(i) {
                        navigate(target.clone(), window, cx);
                    }
                })
                .into_any_element()
        };
        let up_button = {
            let navigate = navigate.clone();
            let parent = parent_path(&dir);
            Button::new((self.id.clone(), "up"), "上のフォルダへ(&U)", scheme)
                .min_width(80.0)
                .disabled(parent.is_none())
                .on_click(move |window, cx| {
                    if let Some(parent) = &parent {
                        navigate(parent.clone(), window, cx);
                    }
                })
                .into_any_element()
        };
        let new_folder_button = {
            let on_new_folder = self.on_new_folder.clone();
            let dir = dir.clone();
            Button::new(
                (self.id.clone(), "new-folder"),
                "新しいフォルダ(&N)",
                scheme,
            )
            .min_width(80.0)
            .on_click(move |window, cx| {
                if let Some(f) = &on_new_folder {
                    f(dir.clone(), window, cx);
                }
            })
            .into_any_element()
        };

        // File list (details rows: icon + name + kind).
        let list_focus = focus_handle(&(self.id.clone(), "list").into(), window, cx);
        let list_focused = list_focus.is_focused(window);
        let count = files.len();
        let start = scroll_start(
            count,
            metrics::FILE_DIALOG_ROW_HEIGHT,
            176.0,
            selected.unwrap_or(0),
        );
        let rows: Vec<AnyElement> = files
            .iter()
            .enumerate()
            .skip(start)
            .take(11)
            .map(|(i, (name, kind, is_dir))| {
                let is_sel = selected == Some(i);
                let state = state.clone();
                let name_input = name_input.clone();
                let navigate = navigate.clone();
                let on_ok = on_ok.clone();
                let dir = dir.clone();
                let entry_name = name.clone();
                let entry_is_dir = *is_dir;
                div()
                    .id((self.id.clone(), format!("file-{i}")))
                    .relative()
                    .h(px(metrics::FILE_DIALOG_ROW_HEIGHT))
                    .px(px(3.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .when(is_sel, |d| d.bg(scheme.highlight))
                    .on_click(move |event, window, cx| {
                        update(&state, cx, |s| s.selected = Some(i));
                        if !entry_is_dir {
                            set_input(&name_input, entry_name.clone(), window, cx);
                        }
                        if event.click_count() >= 2 {
                            let path = join_path(&dir, &entry_name);
                            if entry_is_dir {
                                navigate(path, window, cx);
                            } else if let Some(f) = &on_ok {
                                f(path, window, cx);
                            }
                        }
                    })
                    .child(icon(
                        if *is_dir {
                            IconKind::Folder
                        } else {
                            IconKind::Document
                        },
                        metrics::ICON_SMALL,
                        scheme,
                        false,
                    ))
                    .child(div().flex_1().overflow_hidden().child(
                        Label::new(name.clone(), scheme).color(if is_sel {
                            scheme.highlight_text
                        } else {
                            scheme.window_text
                        }),
                    ))
                    .child(div().w(px(130.0)).flex_none().overflow_hidden().child(
                        Label::new(kind.clone(), scheme).color(if is_sel {
                            scheme.highlight_text
                        } else {
                            scheme.window_text
                        }),
                    ))
                    .when(is_sel && list_focused, |d| {
                        d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                    })
                    .into_any_element()
            })
            .collect();
        let header_cell = |label: &str, width: Option<f32>| {
            div()
                .relative()
                .h(px(metrics::HEADER_HEIGHT))
                .px(px(5.0))
                .flex()
                .items_center()
                .bg(scheme.control)
                .when_some(width, |d, w| d.w(px(w)).flex_none())
                .when(width.is_none(), |d| d.flex_1())
                .child(Label::new(label.to_string(), scheme))
                .child(bevel_overlay(BevelStyle::AltRaised, scheme))
                .into_any_element()
        };
        let list = {
            let state = state.clone();
            let navigate = navigate.clone();
            let choose = choose.clone();
            let files = files.clone();
            let dir = dir.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .child(header_cell("名前", None))
                        .child(header_cell("種類", Some(136.0))),
                )
                .child(
                    div()
                        .id((self.id.clone(), "list"))
                        .relative()
                        .h(px(176.0))
                        .bg(scheme.window)
                        .p(px(2.0))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .track_focus(&list_focus.tab_index(0).tab_stop(true))
                        .on_key_down(move |event, window, cx| {
                            if count == 0 {
                                return;
                            }
                            let cur = state.read(cx).selected.unwrap_or(0);
                            match event.keystroke.key.as_str() {
                                "down" => {
                                    update(&state, cx, |s| {
                                        s.selected = Some((cur + 1).min(count - 1))
                                    });
                                }
                                "up" => {
                                    update(&state, cx, |s| {
                                        s.selected = Some(cur.saturating_sub(1))
                                    });
                                }
                                "home" => update(&state, cx, |s| s.selected = Some(0)),
                                "end" => update(&state, cx, |s| s.selected = Some(count - 1)),
                                "enter" => {
                                    if let Some((name, _, true)) = files.get(cur) {
                                        navigate(join_path(&dir, name), window, cx);
                                    } else {
                                        choose(window, cx);
                                    }
                                }
                                "backspace" => {
                                    if let Some(parent) = parent_path(&dir) {
                                        navigate(parent, window, cx);
                                    }
                                }
                                _ => return,
                            }
                            cx.stop_propagation();
                        })
                        .children(rows)
                        .child(bevel_overlay(BevelStyle::Sunken, scheme)),
                )
                .into_any_element()
        };

        let type_combo = {
            let state = state.clone();
            ComboBox::new((self.id.clone(), "type"), scheme)
                .items(self.file_types.clone())
                .selected(type_idx.min(self.file_types.len().saturating_sub(1)))
                .width(292.0)
                .on_select(move |i, _, cx| update(&state, cx, |s| s.type_idx = i))
                .into_any_element()
        };
        let field_row = |label: &str, control: AnyElement| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(76.0))
                        .flex_none()
                        .child(Label::new(label.to_string(), scheme)),
                )
                .child(control)
                .into_any_element()
        };
        let ok_label = match self.mode {
            FileDialogMode::Open => "開く(&O)",
            FileDialogMode::Save => "保存(&S)",
        };
        let title = self.title.clone().unwrap_or_else(|| match self.mode {
            FileDialogMode::Open => "開く".to_string(),
            FileDialogMode::Save => "名前を付けて保存".to_string(),
        });
        let frame = DialogFrame::new(self.id.clone(), title, scheme)
            .width(500.0)
            .inputs(vec![name_input.clone()])
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(Label::new("場所(&I):", scheme))
                    .child(location)
                    .child(up_button)
                    .child(new_folder_button),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(field_row(
                                "ファイル名(&N):",
                                div()
                                    .flex_1()
                                    .child(TextBox::new(name_input, scheme))
                                    .into_any_element(),
                            ))
                            .child(field_row("ファイルの種類(&T):", type_combo)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(metrics::DIALOG_BUTTON_GAP))
                            .child(
                                Button::new((self.id.clone(), "ok"), ok_label, scheme)
                                    .default(true)
                                    .on_click(move |window, cx| choose(window, cx)),
                            )
                            .child(
                                Button::new((self.id.clone(), "cancel"), "キャンセル(&C)", scheme)
                                    .on_click({
                                        let on_cancel = on_cancel.clone();
                                        move |window, cx| {
                                            if let Some(f) = &on_cancel {
                                                f(window, cx);
                                            }
                                        }
                                    }),
                            ),
                    ),
            );
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") || is_alt_key(event, "s") {
                    key_choose(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------- FindReplaceDialog

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindOptions {
    pub direction_down: bool,
    pub match_case: bool,
    pub whole_word: bool,
}

struct FindState {
    direction: usize, // 0 = 아래로, 1 = 위로
    match_case: bool,
    whole_word: bool,
}

#[derive(IntoElement)]
#[allow(clippy::type_complexity)]
pub struct FindReplaceDialog {
    id: ElementId,
    scheme: Scheme,
    replace: bool,
    on_find: Option<StringHandler>,
    on_replace: Option<PairHandler>,
    on_replace_all: Option<PairHandler>,
    on_find_options: Option<Rc<dyn Fn(String, FindOptions, &mut Window, &mut App)>>,
    on_close: Option<ClickHandler>,
}

impl FindReplaceDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            replace: false,
            on_find: None,
            on_replace: None,
            on_replace_all: None,
            on_find_options: None,
            on_close: None,
        }
    }
    /// Show the 바꿀 내용 field and the replace buttons.
    pub fn replace(mut self, replace: bool) -> Self {
        self.replace = replace;
        self
    }
    pub fn on_find(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_find = Some(Rc::new(f));
        self
    }
    /// Direction / case / whole-word aware variant of `on_find`.
    pub fn on_find_options(
        mut self,
        f: impl Fn(String, FindOptions, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_find_options = Some(Rc::new(f));
        self
    }
    pub fn on_replace(
        mut self,
        f: impl Fn(String, String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_replace = Some(Rc::new(f));
        self
    }
    /// 모두 바꾸기; falls back to `on_replace` when unset.
    pub fn on_replace_all(
        mut self,
        f: impl Fn(String, String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_replace_all = Some(Rc::new(f));
        self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for FindReplaceDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| FindState {
            direction: 0,
            match_case: false,
            whole_word: false,
        });
        let (direction, match_case, whole_word) = {
            let s = state.read(cx);
            (s.direction, s.match_case, s.whole_word)
        };
        let options = FindOptions {
            direction_down: direction == 0,
            match_case,
            whole_word,
        };
        let find_input = input_state(&self.id, "find", "", window, cx);
        let replace_input = input_state(&self.id, "replace", "", window, cx);
        let on_close = self.on_close;
        let find_click: ClickHandler = {
            let find_input = find_input.clone();
            let on_find = self.on_find.clone();
            let on_find_options = self.on_find_options.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let text = input_value(&find_input, cx);
                if let Some(f) = &on_find_options {
                    f(text.clone(), options, window, cx);
                }
                if let Some(f) = &on_find {
                    f(text, window, cx);
                }
            })
        };
        let replace_find_input = find_input.clone();
        let replace_replace_input = replace_input.clone();
        let on_replace = self.on_replace.clone();
        let on_replace_all = self.on_replace_all.clone();
        let replace_click = move |all: bool| -> ClickHandler {
            let find_input = replace_find_input.clone();
            let replace_input = replace_replace_input.clone();
            let handler = if all {
                on_replace_all.clone().or_else(|| on_replace.clone())
            } else {
                on_replace.clone()
            };
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &handler {
                    f(
                        input_value(&find_input, cx),
                        input_value(&replace_input, cx),
                        window,
                        cx,
                    );
                }
            })
        };
        let key_find = find_click.clone();
        let key_close = on_close.clone();
        let field_row = |label: &str, input: Entity<InputState>| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(84.0))
                        .flex_none()
                        .child(Label::new(label.to_string(), scheme)),
                )
                .child(div().flex_1().child(TextBox::new(input, scheme)))
                .into_any_element()
        };
        let side_button = |key: &'static str, label: &str, default: bool, handler: ClickHandler| {
            Button::new((self.id.clone(), key), label.to_string(), scheme)
                .min_width(104.0)
                .default(default)
                .on_click(move |window, cx| handler(window, cx))
                .into_any_element()
        };
        let close_click: ClickHandler = {
            let on_close = on_close.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_close {
                    f(window, cx);
                }
            })
        };
        let direction_group = {
            let down_state = state.clone();
            let up_state = state.clone();
            GroupBox::new("方向", scheme)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(14.0))
                        .child(
                            RadioButton::new((self.id.clone(), "dir-down"), "下へ(&D)", scheme)
                                .selected(direction == 0)
                                .on_click(move |_, cx| {
                                    update(&down_state, cx, |s| s.direction = 0)
                                }),
                        )
                        .child(
                            RadioButton::new((self.id.clone(), "dir-up"), "上へ(&U)", scheme)
                                .selected(direction == 1)
                                .on_click(move |_, cx| update(&up_state, cx, |s| s.direction = 1)),
                        ),
                )
                .into_any_element()
        };
        let options_group = {
            let case_state = state.clone();
            let word_state = state.clone();
            GroupBox::new("オプション", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            CheckBox::new(
                                (self.id.clone(), "case"),
                                "大文字と小文字を区別する(&C)",
                                scheme,
                            )
                            .checked(match_case)
                            .on_click(move |_, cx| {
                                update(&case_state, cx, |s| s.match_case = !s.match_case)
                            }),
                        )
                        .child(
                            CheckBox::new((self.id.clone(), "word"), "単語単位で探す(&W)", scheme)
                                .checked(whole_word)
                                .on_click(move |_, cx| {
                                    update(&word_state, cx, |s| s.whole_word = !s.whole_word)
                                }),
                        ),
                )
                .into_any_element()
        };
        let frame = DialogFrame::new(
            self.id.clone(),
            if self.replace {
                "検索と置換"
            } else {
                "検索"
            },
            scheme,
        )
        .width(420.0)
        .inputs(vec![find_input.clone(), replace_input.clone()])
        .on_close({
            let on_close = on_close.clone();
            move |window, cx| {
                if let Some(f) = &on_close {
                    f(window, cx);
                }
            }
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.0))
                .items_start()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(field_row("検索する文字列(&N):", find_input))
                        .when(self.replace, |d| {
                            d.child(field_row("置換後の文字列(&P):", replace_input))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .items_start()
                                .child(div().flex_1().child(direction_group))
                                .child(div().flex_1().child(options_group)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(metrics::DIALOG_BUTTON_GAP))
                        .child(side_button("find-next", "次を検索(&F)", true, find_click))
                        .when(self.replace, |d| {
                            d.child(side_button(
                                "replace",
                                "置換(&R)",
                                false,
                                replace_click(false),
                            ))
                            .child(side_button(
                                "replace-all",
                                "すべて置換(&A)",
                                false,
                                replace_click(true),
                            ))
                        })
                        .child(side_button("close", "閉じる(&L)", false, close_click)),
                ),
        );
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "f") {
                    key_find(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" {
                    if let Some(f) = &key_close {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------------ PrintDialog

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintChoice {
    pub printer: String,
    pub copies: u32,
    /// 인쇄 범위 label: 모두 / 선택 영역 / 현재 페이지 / 페이지 지정.
    pub range: String,
}

const PRINT_RANGES: &[&str] = &["すべて", "選択した部分", "現在のページ", "ページ指定"];

struct PrintState {
    printer: usize,
    range: usize,
    copies: i64,
    collate: bool,
}

#[derive(IntoElement)]
#[allow(clippy::type_complexity)]
pub struct PrintDialog {
    id: ElementId,
    scheme: Scheme,
    printers: Vec<String>,
    on_ok: Option<Rc<dyn Fn(PrintChoice, &mut Window, &mut App)>>,
    on_cancel: Option<ClickHandler>,
}

impl PrintDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            printers: Vec::new(),
            on_ok: None,
            on_cancel: None,
        }
    }
    pub fn printers(mut self, printers: Vec<String>) -> Self {
        self.printers = printers;
        self
    }
    pub fn on_ok(mut self, f: impl Fn(PrintChoice, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PrintDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let printers = if self.printers.is_empty() {
            vec!["通常使うプリンタ".to_string()]
        } else {
            self.printers.clone()
        };
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| PrintState {
            printer: 0,
            range: 0,
            copies: 1,
            collate: true,
        });
        let (printer, range, copies, collate) = {
            let s = state.read(cx);
            (s.printer, s.range, s.copies, s.collate)
        };
        let choice = PrintChoice {
            printer: printers
                .get(printer)
                .cloned()
                .unwrap_or_else(|| printers[0].clone()),
            copies: copies.clamp(1, 999) as u32,
            range: PRINT_RANGES[range.min(PRINT_RANGES.len() - 1)].to_string(),
        };
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let on_ok = on_ok.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(choice.clone(), window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();
        let printer_group = {
            let state = state.clone();
            GroupBox::new("プリンタ", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(Label::new("名前(&N):", scheme))
                                .child(icon(IconKind::Printer, metrics::ICON_SMALL, scheme, false))
                                .child(
                                    ComboBox::new((self.id.clone(), "printer"), scheme)
                                        .items(printers)
                                        .selected(printer)
                                        .width(264.0)
                                        .on_select(move |i, _, cx| {
                                            update(&state, cx, |s| s.printer = i)
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .flex_none()
                                        .child(Label::new("状態:", scheme)),
                                )
                                .child(Label::new("準備完了", scheme)),
                        ),
                )
                .into_any_element()
        };
        let range_group = {
            let radios: Vec<AnyElement> = [
                "すべて(&A)",
                "選択した部分(&S)",
                "現在のページ(&E)",
                "ページ指定(&G)",
            ]
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let state = state.clone();
                RadioButton::new((self.id.clone(), format!("range-{i}")), *label, scheme)
                    .selected(range == i)
                    .on_click(move |_, cx| update(&state, cx, |s| s.range = i))
                    .into_any_element()
            })
            .collect();
            GroupBox::new("印刷範囲", scheme)
                .child(div().flex().flex_col().gap(px(2.0)).children(radios))
                .into_any_element()
        };
        let copies_group = {
            let spin_state = state.clone();
            let collate_state = state.clone();
            GroupBox::new("部数", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(Label::new("部数(&C):", scheme))
                                .child(spin_field(
                                    (self.id.clone(), "copies").into(),
                                    scheme,
                                    copies,
                                    1,
                                    999,
                                    52.0,
                                    Rc::new(move |v: i64, _: &mut Window, cx: &mut App| {
                                        update(&spin_state, cx, |s| s.copies = v);
                                    }),
                                    window,
                                    cx,
                                )),
                        )
                        .child(
                            CheckBox::new((self.id.clone(), "collate"), "部単位で印刷(&L)", scheme)
                                .checked(collate)
                                .on_click(move |_, cx| {
                                    update(&collate_state, cx, |s| s.collate = !s.collate)
                                }),
                        ),
                )
                .into_any_element()
        };
        let frame = DialogFrame::new(self.id.clone(), "印刷", scheme)
            .width(440.0)
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(printer_group)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    .items_start()
                    .child(div().flex_1().child(range_group))
                    .child(div().w(px(168.0)).flex_none().child(copies_group)),
            )
            .child(ok_cancel_row(
                &self.id,
                scheme,
                "OK(&O)",
                Some(ok_click),
                on_cancel,
            ));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// -------------------------------------------------------- PageSetupDialog

#[derive(Clone, Debug, PartialEq)]
pub struct PageSetupChoice {
    pub paper: String,
    pub landscape: bool,
    /// 위, 아래, 왼쪽, 오른쪽 (mm).
    pub margins: [f32; 4],
}

/// (label, width mm, height mm)
const PAPER_SIZES: &[(&str, f32, f32)] = &[
    ("A4 (210 x 297 mm)", 210.0, 297.0),
    ("A5 (148 x 210 mm)", 148.0, 210.0),
    ("B5 (182 x 257 mm)", 182.0, 257.0),
    ("Letter (216 x 279 mm)", 216.0, 279.0),
    ("Legal (216 x 356 mm)", 216.0, 356.0),
];

struct PageSetupState {
    paper: usize,
    landscape: bool,
    margins: [String; 4],
}

#[derive(IntoElement)]
#[allow(clippy::type_complexity)]
pub struct PageSetupDialog {
    id: ElementId,
    scheme: Scheme,
    on_ok: Option<Rc<dyn Fn(PageSetupChoice, &mut Window, &mut App)>>,
    on_cancel: Option<ClickHandler>,
}

impl PageSetupDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            on_ok: None,
            on_cancel: None,
        }
    }
    pub fn on_ok(mut self, f: impl Fn(PageSetupChoice, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PageSetupDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| PageSetupState {
            paper: 0,
            landscape: false,
            margins: [
                "20".to_string(),
                "20".to_string(),
                "20".to_string(),
                "20".to_string(),
            ],
        });
        let (paper, landscape, margins) = {
            let s = state.read(cx);
            (s.paper, s.landscape, s.margins.clone())
        };
        let (paper_label, paper_w, paper_h) = PAPER_SIZES[paper.min(PAPER_SIZES.len() - 1)];
        let margin_values: [f32; 4] =
            std::array::from_fn(|i| margins[i].parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0));
        let choice = PageSetupChoice {
            paper: paper_label.to_string(),
            landscape,
            margins: margin_values,
        };
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let on_ok = on_ok.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(choice.clone(), window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();

        // Preview page, rotated for landscape, margin inset to scale.
        let (page_mm_w, page_mm_h) = if landscape {
            (paper_h, paper_w)
        } else {
            (paper_w, paper_h)
        };
        let scale = (120.0 / page_mm_w).min(132.0 / page_mm_h);
        let page_w = page_mm_w * scale;
        let page_h = page_mm_h * scale;
        let inset = |mm: f32, limit: f32| (mm * scale).clamp(2.0, limit / 2.0 - 4.0);
        let preview = div()
            .relative()
            .h(px(148.0))
            .bg(scheme.control)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .relative()
                    .w(px(page_w))
                    .h(px(page_h))
                    .bg(scheme.window)
                    .border_1()
                    .border_color(scheme.control_dark_dark)
                    .child(
                        div()
                            .absolute()
                            .top(px(inset(margin_values[0], page_h)))
                            .bottom(px(inset(margin_values[1], page_h)))
                            .left(px(inset(margin_values[2], page_w)))
                            .right(px(inset(margin_values[3], page_w)))
                            .border_1()
                            .border_color(scheme.control_dark),
                    ),
            )
            .child(bevel_overlay(BevelStyle::Sunken, scheme))
            .into_any_element();
        let paper_group = {
            let state = state.clone();
            GroupBox::new("用紙", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(Label::new("サイズ(&S):", scheme))
                        .child(
                            ComboBox::new((self.id.clone(), "paper"), scheme)
                                .items(PAPER_SIZES.iter().map(|(l, _, _)| l.to_string()).collect())
                                .selected(paper)
                                .width(196.0)
                                .on_select(move |i, _, cx| update(&state, cx, |s| s.paper = i)),
                        ),
                )
                .into_any_element()
        };
        let orientation_group = {
            let portrait_state = state.clone();
            let landscape_state = state.clone();
            GroupBox::new("方向", scheme)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            RadioButton::new((self.id.clone(), "portrait"), "縦(&P)", scheme)
                                .selected(!landscape)
                                .on_click(move |_, cx| {
                                    update(&portrait_state, cx, |s| s.landscape = false)
                                }),
                        )
                        .child(
                            RadioButton::new((self.id.clone(), "landscape"), "横(&L)", scheme)
                                .selected(landscape)
                                .on_click(move |_, cx| {
                                    update(&landscape_state, cx, |s| s.landscape = true)
                                }),
                        ),
                )
                .into_any_element()
        };
        let mut margin_field = |label: &str, key: &'static str, index: usize, value: String| {
            let state = state.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .w(px(44.0))
                        .flex_none()
                        .child(Label::new(label.to_string(), scheme)),
                )
                .child(numeric_field(
                    (self.id.clone(), key).into(),
                    scheme,
                    value,
                    48.0,
                    true,
                    Rc::new(move |s: String, _: &mut Window, cx: &mut App| {
                        update(&state, cx, |st| st.margins[index] = s);
                    }),
                    window,
                    cx,
                ))
                .child(Label::new("mm", scheme))
                .into_any_element()
        };
        let margins_group = GroupBox::new("余白", scheme)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(margin_field("上(&T):", "m-top", 0, margins[0].clone()))
                            .child(margin_field("下(&B):", "m-bottom", 1, margins[1].clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(margin_field("左(&L):", "m-left", 2, margins[2].clone()))
                            .child(margin_field("右(&R):", "m-right", 3, margins[3].clone())),
                    ),
            )
            .into_any_element();
        let frame = DialogFrame::new(self.id.clone(), "ページ設定", scheme)
            .width(440.0)
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .items_start()
                    .child(div().w(px(180.0)).flex_none().child(preview))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(paper_group)
                            .child(orientation_group),
                    ),
            )
            .child(margins_group)
            .child(ok_cancel_row(
                &self.id,
                scheme,
                "OK(&O)",
                Some(ok_click),
                on_cancel,
            ));
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_enter(event) || is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

// ------------------------------------------------------ FolderBrowserDialog

/// One node of the folder tree. `path` is what `on_ok` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderNode {
    pub label: String,
    pub path: String,
    pub icon: IconKind,
    pub children: Vec<FolderNode>,
}

impl FolderNode {
    pub fn new(label: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            path: path.into(),
            icon: IconKind::Folder,
            children: Vec::new(),
        }
    }
    pub fn icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }
    pub fn children(mut self, children: Vec<FolderNode>) -> Self {
        self.children = children;
        self
    }
}

fn default_folder_tree() -> Vec<FolderNode> {
    vec![
        FolderNode::new("デスクトップ", "C:\\WINDOWS\\Desktop")
            .icon(IconKind::Computer)
            .children(vec![
                FolderNode::new("マイ コンピュータ", "C:\\")
                    .icon(IconKind::Computer)
                    .children(vec![
                        FolderNode::new("C:", "C:\\").icon(IconKind::Drive),
                        FolderNode::new("D:", "D:\\").icon(IconKind::Drive),
                    ]),
                FolderNode::new("マイ ドキュメント", "C:\\My Documents"),
                FolderNode::new("ごみ箱", "C:\\RECYCLED").icon(IconKind::Trash),
            ]),
    ]
}

struct TreeRow {
    label: String,
    path: String,
    icon: IconKind,
    depth: usize,
    has_children: bool,
    expanded: bool,
    /// For each ancestor level, whether that ancestor is the last of its
    /// siblings (its vertical dotted line stops).
    ancestor_last: Vec<bool>,
    is_last: bool,
}

fn flatten_tree(
    nodes: &[FolderNode],
    depth: usize,
    expanded: &HashSet<String>,
    ancestor_last: &mut Vec<bool>,
    out: &mut Vec<TreeRow>,
) {
    for (i, node) in nodes.iter().enumerate() {
        let is_last = i + 1 == nodes.len();
        let is_expanded = expanded.contains(&node.path);
        out.push(TreeRow {
            label: node.label.clone(),
            path: node.path.clone(),
            icon: node.icon,
            depth,
            has_children: !node.children.is_empty(),
            expanded: is_expanded,
            ancestor_last: ancestor_last.clone(),
            is_last,
        });
        if is_expanded && !node.children.is_empty() {
            ancestor_last.push(is_last);
            flatten_tree(&node.children, depth + 1, expanded, ancestor_last, out);
            ancestor_last.pop();
        }
    }
}

/// Dotted tree lines for one row: verticals through the ancestor levels
/// that continue below, plus the horizontal stub to this row's box.
fn tree_lines(row: &TreeRow, scheme: Scheme) -> AnyElement {
    let depth = row.depth;
    let ancestor_last = row.ancestor_last.clone();
    let is_last = row.is_last;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let h = f32::from(bounds.size.height);
            let mut dot = |dx: f32, dy: f32| {
                window.paint_quad(fill(
                    Bounds::new(point(x0 + px(dx), y0 + px(dy)), size(px(1.0), px(1.0))),
                    scheme.gray_text,
                ));
            };
            let center = |level: usize| level as f32 * metrics::TREE_INDENT + 7.0;
            for (level, last) in ancestor_last.iter().enumerate() {
                if !last {
                    let mut y = 0.0;
                    while y < h {
                        dot(center(level), y);
                        y += 2.0;
                    }
                }
            }
            if depth > 0 {
                // Vertical from the parent level down to this row's
                // middle, stopping there when this is the last sibling.
                let parent_x = center(depth - 1);
                let mid = h / 2.0;
                let end = if is_last { mid } else { h };
                let mut y = 0.0;
                while y < end {
                    dot(parent_x, y);
                    y += 2.0;
                }
                let mut x = parent_x;
                while x < center(depth) + 9.0 {
                    dot(x, mid);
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

struct FolderState {
    expanded: HashSet<String>,
    selected: String,
    last_prop: Option<Option<String>>,
}

#[derive(IntoElement)]
pub struct FolderBrowserDialog {
    id: ElementId,
    scheme: Scheme,
    folders: Vec<FolderNode>,
    selected: Option<String>,
    on_ok: Option<StringHandler>,
    on_cancel: Option<ClickHandler>,
    on_new_folder: Option<StringHandler>,
    on_select: Option<StringHandler>,
}

impl FolderBrowserDialog {
    pub fn new(id: impl Into<ElementId>, scheme: Scheme) -> Self {
        Self {
            id: id.into(),
            scheme,
            folders: Vec::new(),
            selected: None,
            on_ok: None,
            on_cancel: None,
            on_new_folder: None,
            on_select: None,
        }
    }
    /// The tree to browse; a small sample tree is used when unset.
    pub fn folders(mut self, folders: Vec<FolderNode>) -> Self {
        self.folders = folders;
        self
    }
    /// Controlled selected path: external changes move the
    /// selection (expanding ancestors), and picking in the tree
    /// reports through `on_select`.
    pub fn selected(mut self, path: impl Into<String>) -> Self {
        self.selected = Some(path.into());
        self
    }
    pub fn on_select(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    pub fn on_ok(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
    /// 새 폴더 button: receives the selected folder path.
    pub fn on_new_folder(mut self, f: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_new_folder = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for FolderBrowserDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let tree = if self.folders.is_empty() {
            default_folder_tree()
        } else {
            self.folders.clone()
        };
        let initial_selected = self
            .selected
            .clone()
            .unwrap_or_else(|| tree.first().map(|n| n.path.clone()).unwrap_or_default());
        let root_paths: Vec<String> = tree.iter().map(|n| n.path.clone()).collect();
        let state =
            window.use_keyed_state((self.id.clone(), "state"), cx, move |_, _| FolderState {
                expanded: root_paths.into_iter().collect(),
                selected: initial_selected,
                last_prop: None,
            });
        // Controlled sync: adopt external selection changes.
        if state.read(cx).last_prop.as_ref() != Some(&self.selected) {
            let prop = self.selected.clone();
            state.update(cx, |s, _| {
                if let Some(path) = &prop {
                    s.selected = path.clone();
                    for ancestor in ancestors(path) {
                        s.expanded.insert(ancestor);
                    }
                }
                s.last_prop = Some(prop);
            });
        }
        let on_select = self.on_select.clone();
        let report_select = {
            let state = state.clone();
            let on_select = on_select.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let selected = state.read(cx).selected.clone();
                state.update(cx, |s, _| s.last_prop = Some(Some(selected.clone())));
                if let Some(f) = &on_select {
                    f(selected, window, cx);
                }
            }) as ClickHandler
        };
        let (expanded, selected) = {
            let s = state.read(cx);
            (s.expanded.clone(), s.selected.clone())
        };
        let mut rows = Vec::new();
        flatten_tree(&tree, 0, &expanded, &mut Vec::new(), &mut rows);
        let focus_index = rows.iter().position(|r| r.path == selected).unwrap_or(0);
        let on_ok = self.on_ok;
        let on_cancel = self.on_cancel;
        let ok_click: ClickHandler = {
            let on_ok = on_ok.clone();
            let selected = selected.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(f) = &on_ok {
                    f(selected.clone(), window, cx);
                }
            })
        };
        let key_ok = ok_click.clone();
        let key_cancel = on_cancel.clone();

        let tree_focus = focus_handle(&(self.id.clone(), "tree").into(), window, cx);
        let tree_focused = tree_focus.is_focused(window);
        let start = scroll_start(rows.len(), metrics::TREE_ROW_HEIGHT, 208.0, focus_index);
        let row_elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .skip(start)
            .take(13)
            .map(|(i, row)| {
                let is_sel = row.path == selected;
                let click_state = state.clone();
                let click_report = report_select.clone();
                let box_state = state.clone();
                let path = row.path.clone();
                let box_path = row.path.clone();
                let has_children = row.has_children;
                let row_icon = if row.expanded && row.icon == IconKind::Folder {
                    IconKind::FolderOpen
                } else {
                    row.icon
                };
                div()
                    .id((self.id.clone(), format!("node-{i}")))
                    .relative()
                    .h(px(metrics::TREE_ROW_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .on_click(move |event, window, cx| {
                        let double = event.click_count() >= 2;
                        update(&click_state, cx, |s| {
                            s.selected = path.clone();
                            if double && has_children && !s.expanded.remove(&path) {
                                s.expanded.insert(path.clone());
                            }
                        });
                        click_report(window, cx);
                    })
                    .child(tree_lines(row, scheme))
                    .child(
                        div()
                            .w(px(row.depth as f32 * metrics::TREE_INDENT))
                            .flex_none(),
                    )
                    .when(row.has_children, |d| {
                        d.child(
                            div()
                                .id((self.id.clone(), format!("box-{i}")))
                                .relative()
                                .w(px(metrics::TREE_BOX_SIZE))
                                .h(px(metrics::TREE_BOX_SIZE))
                                .flex_none()
                                .bg(scheme.window)
                                .border_1()
                                .border_color(scheme.control_dark)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(9.0))
                                .line_height(relative(1.0))
                                .text_color(scheme.control_text)
                                .on_click(move |_, _, cx| {
                                    update(&box_state, cx, |s| {
                                        if !s.expanded.remove(&box_path) {
                                            s.expanded.insert(box_path.clone());
                                        }
                                    });
                                    cx.stop_propagation();
                                })
                                .child(if row.expanded { "-" } else { "+" }),
                        )
                    })
                    .when(!row.has_children, |d| {
                        d.child(div().w(px(metrics::TREE_BOX_SIZE)).flex_none())
                    })
                    .child(div().w(px(3.0)).flex_none())
                    .child(icon(row_icon, metrics::ICON_SMALL, scheme, false))
                    .child(
                        div()
                            .relative()
                            .ml(px(3.0))
                            .px(px(2.0))
                            .when(is_sel, |d| d.bg(scheme.highlight))
                            .child(Label::new(row.label.clone(), scheme).color(if is_sel {
                                scheme.highlight_text
                            } else {
                                scheme.window_text
                            }))
                            .when(is_sel && tree_focused, |d| {
                                d.child(focus_rect_overlay(0.0, scheme.highlight_text))
                            }),
                    )
                    .into_any_element()
            })
            .collect();
        let tree_view = {
            let state = state.clone();
            let paths: Vec<(String, bool, bool, usize)> = rows
                .iter()
                .map(|r| (r.path.clone(), r.has_children, r.expanded, r.depth))
                .collect();
            let ok_click = ok_click.clone();
            let key_report = report_select.clone();
            div()
                .id((self.id.clone(), "tree"))
                .relative()
                .h(px(208.0))
                .bg(scheme.window)
                .p(px(2.0))
                .flex()
                .flex_col()
                .overflow_hidden()
                .track_focus(&tree_focus.tab_index(0).tab_stop(true))
                .on_key_down(move |event, window, cx| {
                    if paths.is_empty() {
                        return;
                    }
                    let cur = paths
                        .iter()
                        .position(|(p, _, _, _)| *p == state.read(cx).selected)
                        .unwrap_or(0);
                    match event.keystroke.key.as_str() {
                        "down" => {
                            let next = (cur + 1).min(paths.len() - 1);
                            update(&state, cx, |s| s.selected = paths[next].0.clone());
                        }
                        "up" => {
                            let next = cur.saturating_sub(1);
                            update(&state, cx, |s| s.selected = paths[next].0.clone());
                        }
                        "home" => update(&state, cx, |s| s.selected = paths[0].0.clone()),
                        "end" => {
                            let last = paths.len() - 1;
                            update(&state, cx, |s| s.selected = paths[last].0.clone());
                        }
                        "right" => {
                            let (path, has_children, expanded, _) = &paths[cur];
                            if *has_children && !expanded {
                                let path = path.clone();
                                update(&state, cx, |s| {
                                    s.expanded.insert(path);
                                });
                            } else if cur + 1 < paths.len() {
                                update(&state, cx, |s| s.selected = paths[cur + 1].0.clone());
                            }
                        }
                        "left" => {
                            let (path, has_children, expanded, depth) = &paths[cur];
                            if *has_children && *expanded {
                                let path = path.clone();
                                update(&state, cx, |s| {
                                    s.expanded.remove(&path);
                                });
                            } else if *depth > 0 {
                                // Move to the parent row.
                                let parent =
                                    (0..cur).rev().find(|&j| paths[j].3 < *depth).unwrap_or(cur);
                                update(&state, cx, |s| s.selected = paths[parent].0.clone());
                            }
                        }
                        "enter" => {
                            ok_click(window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        _ => return,
                    }
                    key_report(window, cx);
                    cx.stop_propagation();
                })
                .children(row_elements)
                .child(bevel_overlay(BevelStyle::Sunken, scheme))
                .into_any_element()
        };
        let new_folder_button = {
            let on_new_folder = self.on_new_folder.clone();
            let selected = selected.clone();
            Button::new(
                (self.id.clone(), "new-folder"),
                "新しいフォルダ(&N)",
                scheme,
            )
            .min_width(80.0)
            .on_click(move |window, cx| {
                if let Some(f) = &on_new_folder {
                    f(selected.clone(), window, cx);
                }
            })
            .into_any_element()
        };
        let frame = DialogFrame::new(self.id.clone(), "フォルダの参照", scheme)
            .width(380.0)
            .on_close({
                let on_cancel = on_cancel.clone();
                move |window, cx| {
                    if let Some(f) = &on_cancel {
                        f(window, cx);
                    }
                }
            })
            .child(Label::new("フォルダを選択してください:", scheme))
            .child(tree_view)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(new_folder_button)
                    .child(div().flex_1())
                    .child(ok_cancel_row(
                        &self.id,
                        scheme,
                        "OK(&O)",
                        Some(ok_click),
                        on_cancel,
                    )),
            );
        dialog_root(
            &self.id,
            Rc::new(move |event, window, cx| {
                if is_alt_key(event, "o") {
                    key_ok(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" || is_alt_key(event, "c") {
                    if let Some(f) = &key_cancel {
                        f(window, cx);
                    }
                    cx.stop_propagation();
                }
            }),
            frame,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_helpers() {
        assert_eq!(join_path("C:\\WINDOWS", "a.txt"), "C:\\WINDOWS\\a.txt");
        assert_eq!(join_path("C:\\", "a.txt"), "C:\\a.txt");
        assert_eq!(join_path("/home/user", "a.txt"), "/home/user/a.txt");
        assert_eq!(join_path("/home", "/etc/passwd"), "/etc/passwd");
        assert_eq!(
            parent_path("C:\\WINDOWS\\Desktop").as_deref(),
            Some("C:\\WINDOWS")
        );
        assert_eq!(parent_path("C:\\WINDOWS").as_deref(), Some("C:\\"));
        assert_eq!(parent_path("C:\\"), None);
        assert_eq!(parent_path("/home/user").as_deref(), Some("/home"));
        assert_eq!(parent_path("/home").as_deref(), Some("/"));
        assert_eq!(parent_path("/"), None);
        assert_eq!(
            ancestors("C:\\WINDOWS\\Desktop"),
            vec!["C:\\", "C:\\WINDOWS", "C:\\WINDOWS\\Desktop"]
        );
    }

    #[test]
    fn basic_palette_is_48() {
        assert_eq!(BASIC_COLORS.len(), 48);
    }

    #[test]
    fn tree_flatten_respects_expansion() {
        let tree = default_folder_tree();
        let mut rows = Vec::new();
        flatten_tree(&tree, 0, &HashSet::new(), &mut Vec::new(), &mut rows);
        assert_eq!(rows.len(), 1);
        let expanded: HashSet<String> = ["C:\\WINDOWS\\Desktop".to_string()].into_iter().collect();
        let mut rows = Vec::new();
        flatten_tree(&tree, 0, &expanded, &mut Vec::new(), &mut rows);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].label, "マイ コンピュータ");
        assert_eq!(rows[1].depth, 1);
    }
}
