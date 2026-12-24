//! Shared building blocks for control modules.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::InteractiveElement as _;
use gpui_kit::base::input::InputState;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, IntoElement, MouseButton, MouseMoveEvent,
    ParentElement as _, Styled, Subscription, Window, anchored, deferred, div, point, px, relative,
};

use crate::metrics;
use crate::theme::{FONT_FAMILY, Scheme};

pub type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;
/// Pointer-move handler shared by a drag source and its capture overlay.
pub type DragMoveHandler = Rc<dyn Fn(&MouseMoveEvent, &mut Window, &mut App)>;
/// Open/close notification for popup-style controls.
pub type OpenChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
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

/// Full-window transparent overlay rendered while a drag is active.
/// GPUI has no pointer capture, so this is how Win32 `SetCapture`
/// semantics are reproduced: mouse-move keeps arriving after the
/// pointer leaves the control, and mouse-up anywhere ends the drag.
/// The overlay swallows the move/up events so controls underneath do
/// not also react.
pub fn drag_overlay(
    id: ElementId,
    window: &Window,
    on_move: DragMoveHandler,
    on_up: ClickHandler,
) -> AnyElement {
    let viewport = window.viewport_size();
    deferred(
        anchored().position(point(px(0.0), px(0.0))).child(
            div()
                .id(id)
                .w(viewport.width)
                .h(viewport.height)
                .on_mouse_move(move |event, window, cx| {
                    on_move(event, window, cx);
                    cx.stop_propagation();
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    on_up(window, cx);
                    cx.stop_propagation();
                }),
        ),
    )
    .with_priority(10)
    .into_any_element()
}

/// Shared state for [`esc_intercept`]: updated every render by the
/// owning control, read by the once-registered keystroke interceptor.
#[derive(Default)]
pub struct EscData {
    /// Whether Esc should currently act (dialog open, cell editing...).
    pub active: bool,
    /// Text inputs whose IME composition takes priority over Esc.
    pub inputs: Vec<Entity<InputState>>,
    /// Focus handle that must contain focus for Esc to act, when set.
    pub focus: Option<FocusHandle>,
    pub on_escape: Option<ClickHandler>,
    /// Set when Esc was left to cancel an IME composition; the bubble
    /// phase handler that would otherwise also cancel must consume
    /// and clear this instead of acting.
    pub suppress_bubble: bool,
}

/// Register (once per element id) a keystroke interceptor that makes
/// a single Esc press act even when a gpui-base `Input` has focus and
/// would otherwise consume the key first (multi-cursor collapse,
/// context menu, inline completion...). While an IME composition is
/// in progress the key is left alone so composition cancels first,
/// like Windows; `suppress_bubble` then stops the same press from
/// also reaching the dialog's bubble-phase Esc handler.
///
/// Returns the shared data cell; the caller refreshes its fields on
/// every render.
pub fn esc_intercept(id: &ElementId, window: &mut Window, cx: &mut App) -> Rc<RefCell<EscData>> {
    let data: Rc<RefCell<EscData>> = window
        .use_keyed_state((id.clone(), "esc-data"), cx, |_, _| {
            Rc::new(RefCell::new(EscData::default()))
        })
        .read(cx)
        .clone();
    let _subscription: Entity<Subscription> =
        window.use_keyed_state((id.clone(), "esc-keys"), cx, |_, cx| {
            let data = data.clone();
            cx.intercept_keystrokes(move |event, window, cx| {
                let ks = &event.keystroke;
                if ks.key != "escape"
                    || ks.modifiers.control
                    || ks.modifiers.alt
                    || ks.modifiers.platform
                {
                    return;
                }
                let (active, composing, focus_ok, handler) = {
                    let d = data.borrow();
                    let composing = d.inputs.iter().any(|i| i.read(cx).is_composing());
                    let focus_ok = d
                        .focus
                        .as_ref()
                        .is_none_or(|f| f.contains_focused(window, cx));
                    (d.active, composing, focus_ok, d.on_escape.clone())
                };
                if !active || !focus_ok {
                    return;
                }
                if composing {
                    // IME composition cancel wins this press.
                    data.borrow_mut().suppress_bubble = true;
                    return;
                }
                data.borrow_mut().suppress_bubble = false;
                if let Some(f) = handler {
                    f(window, cx);
                }
                cx.stop_propagation();
            })
        });
    data
}

/// Bubble-phase Esc check for handlers that sit above an input: if
/// the interceptor already yielded this press to IME composition,
/// consume it here. Returns true when the press must be ignored.
pub fn esc_suppressed(data: &Rc<RefCell<EscData>>) -> bool {
    let mut d = data.borrow_mut();
    if d.suppress_bubble {
        d.suppress_bubble = false;
        true
    } else {
        false
    }
}

/// A keyed gpui-base single-line input state for inline cell editing.
pub fn inline_input(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    window.use_keyed_state((id.clone(), "inline-input"), cx, |window, cx| {
        InputState::new(window, cx)
    })
}

/// Start editing `value` in `input`: replace the text, select it all
/// (Win32 inline-edit convention) and take keyboard focus, which
/// gives caret movement, selection, clipboard and IME composition.
pub fn begin_inline_edit(
    input: &Entity<InputState>,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let value = value.to_string();
    input.update(cx, |state, cx| {
        state.set_value(value, window, cx);
        state.select_all(window, cx);
        state.focus(window, cx);
    });
}

/// Latest-callback cell for once-registered subscriptions: controls
/// refresh it every render so subscriptions never call stale closures.
pub type CallbackCell<T> = Rc<RefCell<Option<T>>>;

pub fn callback_cell<T: 'static>(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> CallbackCell<T> {
    window
        .use_keyed_state((id.clone(), key), cx, |_, _| {
            Rc::new(RefCell::new(None::<T>))
        })
        .read(cx)
        .clone()
}

/// A keyed boolean flag cell shared between render and handlers.
pub fn flag_cell(
    id: &ElementId,
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Rc<Cell<bool>> {
    window
        .use_keyed_state((id.clone(), key), cx, |_, _| Rc::new(Cell::new(false)))
        .read(cx)
        .clone()
}
