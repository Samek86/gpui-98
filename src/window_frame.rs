//! Classic window chrome: gradient caption, caption buttons, frame.

use gpui_kit::{
    AnyElement, App, Bounds, IntoElement, MouseButton, ParentElement, RenderOnce, Styled, Window,
    canvas, div, fill, linear_gradient, point, px, size,
};
use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _};

use crate::bevel::{BevelStyle, bevel_overlay};
use crate::label::Label;
use crate::metrics;
use crate::theme::Scheme;

#[derive(IntoElement)]
pub struct ClassicWindow {
    title: String,
    scheme: Scheme,
    active: bool,
    children: Vec<AnyElement>,
}

impl ClassicWindow {
    pub fn new(title: impl Into<String>, scheme: Scheme) -> Self {
        Self {
            title: title.into(),
            scheme,
            active: true,
            children: Vec::new(),
        }
    }
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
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
    Close,
}

fn caption_glyph(kind: CaptionGlyph, scheme: Scheme) -> AnyElement {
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
                // 16x14 button; glyphs positioned like the originals.
                CaptionGlyph::Minimize => quad(4.0, 9.0, 6.0, 2.0),
                CaptionGlyph::Maximize => {
                    quad(3.0, 2.0, 9.0, 2.0);
                    quad(3.0, 4.0, 1.0, 7.0);
                    quad(11.0, 4.0, 1.0, 7.0);
                    quad(3.0, 10.0, 9.0, 1.0);
                }
                CaptionGlyph::Close => {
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

fn caption_button(kind: CaptionGlyph, scheme: Scheme, action: fn(&mut Window)) -> AnyElement {
    let id = match kind {
        CaptionGlyph::Minimize => "caption-min",
        CaptionGlyph::Maximize => "caption-max",
        CaptionGlyph::Close => "caption-close",
    };
    div()
        .id(id)
        .relative()
        .w(px(metrics::CAPTION_BUTTON_WIDTH))
        .h(px(metrics::CAPTION_BUTTON_HEIGHT))
        .bg(scheme.control)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, _| action(window))
        .child(caption_glyph(kind, scheme))
        .child(bevel_overlay(BevelStyle::AltRaised, scheme))
        .into_any_element()
}

impl RenderOnce for ClassicWindow {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let scheme = self.scheme;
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
        div()
            .relative()
            .bg(scheme.control)
            .p(px(metrics::WINDOW_FRAME))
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
                    .pl(px(6.0))
                    .pr(px(2.0))
                    .on_mouse_down(MouseButton::Left, |event, window, _| {
                        if event.click_count == 2 {
                            window.zoom_window();
                        } else {
                            window.start_window_move();
                        }
                    })
                    .child(
                        div().flex_1().overflow_hidden().child(
                            Label::new(self.title, scheme)
                                .bold(true)
                                .color(caption_text),
                        ),
                    )
                    .child(caption_button(CaptionGlyph::Minimize, scheme, |w| {
                        w.minimize_window()
                    }))
                    .child(caption_button(CaptionGlyph::Maximize, scheme, |w| {
                        w.zoom_window()
                    }))
                    .child(
                        div()
                            .ml(px(metrics::CAPTION_BUTTON_GROUP_GAP))
                            .child(caption_button(CaptionGlyph::Close, scheme, |w| {
                                w.remove_window()
                            })),
                    ),
            )
            .children(self.children)
            .child(bevel_overlay(BevelStyle::Raised, scheme))
    }
}
