//! Classic window chrome: gradient caption, caption buttons, frame.
//!
//! Platform behaviour notes (learned from GPUI's Windows backend):
//! - `Window::zoom_window` on Windows only ever maximizes
//!   (`SW_MAXIMIZE`); it never restores.
//! - `Window::start_window_move` on Windows is a no-op.
//!
//! The working route on Windows is `window_control_area`: the caption
//! becomes `HTCAPTION` and the buttons `HTMINBUTTON`/`HTMAXBUTTON`/
//! `HTCLOSE`, so `DefWindowProc` handles drag, double-click zoom toggle,
//! maximize/restore, minimize and close. On other platforms the app
//! handles the same gestures itself: drag after a small slop via
//! `start_window_move`, double-click and the maximize button toggle
//! `zoom_window` (which does toggle on X11/Wayland/macOS).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, IntoElement, MouseButton, ParentElement, Point, RenderOnce, Styled,
    Window, WindowControlArea, canvas, div, fill, linear_gradient, point, px, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay};
use crate::icon::IconKind;
use crate::label::Label;
use crate::metrics;
use crate::theme::Scheme;

/// True when the platform owns caption gestures (Windows: HTCAPTION).
fn platform_owns_caption() -> bool {
    cfg!(target_os = "windows")
}

#[derive(IntoElement)]
pub struct ClassicWindow {
    title: String,
    scheme: Scheme,
    active: bool,
    icon: Option<IconKind>,
    children: Vec<AnyElement>,
}

impl ClassicWindow {
    pub fn new(title: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            title: title.into(),
            scheme,
            active: true,
            icon: None,
            children: Vec::new(),
        }
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    /// 16px caption icon left of the title (the window's own icon,
    /// like Explorer's folder-with-magnifier).
    pub fn icon(mut self, kind: IconKind) -> Self {
        self.icon = Some(kind);
        self
    }
}

impl ParentElement for ClassicWindow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptionGlyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn caption_glyph(kind: CaptionGlyph, scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let c = scheme.control_text;
            let mut quad = |dx: f32, dy: f32, w: f32, h: f32, color| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(dx), y + px(dy)), size(px(w), px(h))),
                    color,
                ));
            };
            // Outlined window glyph: thick top bar, thin sides/bottom.
            macro_rules! window_outline {
                ($dx:expr, $dy:expr, $w:expr, $h:expr) => {{
                    let (dx, dy, w, h) = ($dx, $dy, $w, $h);
                    quad(dx, dy, w, 2.0, c);
                    quad(dx, dy + 2.0, 1.0, h - 3.0, c);
                    quad(dx + w - 1.0, dy + 2.0, 1.0, h - 3.0, c);
                    quad(dx, dy + h - 1.0, w, 1.0, c);
                }};
            }
            match kind {
                // 16x14 button; glyphs positioned like the originals.
                CaptionGlyph::Minimize => quad(4.0, 9.0, 6.0, 2.0, c),
                CaptionGlyph::Maximize => window_outline!(3.0, 2.0, 9.0, 9.0),
                CaptionGlyph::Restore => {
                    // Back window, then front window overlapping it with
                    // the button face filled in between.
                    window_outline!(6.0, 2.0, 7.0, 7.0);
                    quad(3.0, 5.0, 7.0, 7.0, scheme.control);
                    window_outline!(3.0, 5.0, 7.0, 7.0);
                }
                CaptionGlyph::Close => {
                    for i in 0..6 {
                        let f = i as f32;
                        quad(5.0 + f, 4.0 + f, 2.0, 1.0, c);
                        quad(10.0 - f, 4.0 + f, 2.0, 1.0, c);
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

fn caption_button(
    kind: CaptionGlyph,
    scheme: Scheme,
    area: WindowControlArea,
    action: fn(&mut Window),
) -> AnyElement {
    let id = match kind {
        CaptionGlyph::Minimize => "caption-min",
        CaptionGlyph::Maximize | CaptionGlyph::Restore => "caption-max",
        CaptionGlyph::Close => "caption-close",
    };
    div()
        .id(id)
        .relative()
        .w(px(metrics::CAPTION_BUTTON_WIDTH))
        .h(px(metrics::CAPTION_BUTTON_HEIGHT))
        .bg(scheme.control)
        .window_control_area(area)
        // No stop_propagation on mouse-down: on Windows that marks the
        // NC button press as handled and GPUI never records it, so the
        // maximize/minimize/close action on mouse-up never fires.
        .on_click(move |_, window, _| {
            // On Windows the platform already handled the click via the
            // NC button hit test; running the action again would toggle
            // maximize twice or close an already-closing window.
            if !platform_owns_caption() {
                action(window);
            }
        })
        .child(caption_glyph(kind, scheme))
        .child(bevel_overlay(BevelStyle::AltRaised, scheme))
        .into_any_element()
}

impl RenderOnce for ClassicWindow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
        let maximized = window.is_maximized();
        // Drag-arm origin for platforms where the app owns caption drag.
        let drag_origin = window.use_keyed_state("classic-window-drag", cx, |_, _| {
            None::<Point<gpui_kit::Pixels>>
        });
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
        let down_origin = drag_origin.clone();
        let move_origin = drag_origin.clone();
        div()
            .relative()
            .bg(scheme.control)
            // Maximized windows have no frame bevel or resize border.
            .when(!maximized, |d| d.p(px(metrics::WINDOW_FRAME)))
            .when(maximized, |d| d.h_full())
            .flex()
            .flex_col()
            .child(
                div()
                    .id("caption")
                    .h(px(metrics::CAPTION_HEIGHT))
                    .bg(linear_gradient(
                        90.0,
                        gpui_kit::linear_color_stop(caption_from, 0.0),
                        gpui_kit::linear_color_stop(caption_to, 1.0),
                    ))
                    .flex()
                    .flex_row()
                    .items_center()
                    .pl(px(if self.icon.is_some() { 2.0 } else { 6.0 }))
                    .pr(px(2.0))
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        if platform_owns_caption() {
                            // DefWindowProc handles move + double-click zoom.
                            return;
                        }
                        if event.click_count >= 2 {
                            down_origin.update(cx, |v, _| *v = None);
                            window.zoom_window();
                            cx.stop_propagation();
                        } else {
                            let position = event.position;
                            down_origin.update(cx, |v, _| *v = Some(position));
                        }
                    })
                    .on_mouse_move(move |event, window, cx| {
                        if platform_owns_caption()
                            || event.pressed_button != Some(MouseButton::Left)
                        {
                            return;
                        }
                        let origin = *move_origin.read(cx);
                        let Some(origin) = origin else {
                            return;
                        };
                        let delta = event.position - origin;
                        if delta.x.abs() > px(4.0) || delta.y.abs() > px(4.0) {
                            move_origin.update(cx, |v, _| *v = None);
                            window.start_window_move();
                        }
                    })
                    .when_some(self.icon, |d, kind| {
                        d.child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .flex_none()
                                .mr(px(4.0))
                                .window_control_area(WindowControlArea::Drag)
                                .child(crate::icon::icon(kind, 16.0, scheme, false)),
                        )
                    })
                    .child(
                        // Drag area is the title strip only, not the whole
                        // caption: GPUI returns the first matching
                        // window-control hitbox, so a caption-wide Drag
                        // area would shadow the Min/Max/Close buttons.
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .window_control_area(WindowControlArea::Drag)
                            .child(
                                Label::new(self.title, scheme)
                                    .bold(true)
                                    .color(caption_text),
                            ),
                    )
                    .child(caption_button(
                        CaptionGlyph::Minimize,
                        scheme,
                        WindowControlArea::Min,
                        |w| w.minimize_window(),
                    ))
                    .child(caption_button(
                        if maximized {
                            CaptionGlyph::Restore
                        } else {
                            CaptionGlyph::Maximize
                        },
                        scheme,
                        WindowControlArea::Max,
                        |w| w.zoom_window(),
                    ))
                    .child(
                        div()
                            .ml(px(metrics::CAPTION_BUTTON_GROUP_GAP))
                            .child(caption_button(
                                CaptionGlyph::Close,
                                scheme,
                                WindowControlArea::Close,
                                |w| w.remove_window(),
                            )),
                    ),
            )
            .children(self.children)
            .when(!maximized, |d| {
                d.child(bevel_overlay(BevelStyle::Raised, scheme))
            })
    }
}
