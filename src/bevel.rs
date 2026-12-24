//! Pixel bevel painting: the heart of the classic look.
//!
//! Every edge is a 1px filled quad, painted with a GPUI `canvas` overlay so
//! colors can differ per side (GPUI borders have a single color). No blur,
//! no rounded corners except tabs/radio, which are drawn elsewhere.
//!
//! Edge order follows the WPF Classic theme's ClassicBorderDecorator
//! (MIT, .NET Foundation), as ported by Classic.Avalonia.

use gpui_kit::{Bounds, Pixels, Styled, canvas, fill, point, px, size};

use crate::theme::{Rgb, Scheme};

/// Border styles, named after WPF Classic / Classic.Avalonia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BevelStyle {
    None,
    /// Normal button / window frame.
    Raised,
    /// Pressed button.
    RaisedPressed,
    /// Default button: raised with an extra black outer frame.
    RaisedFocused,
    /// TextBox, ListBox, CheckBox box, status panel.
    Sunken,
    /// GroupBox etched line.
    Etched,
    /// Menu/toolbar item hover.
    ThinRaised,
    /// Menu/toolbar item pressed or open.
    ThinPressed,
    /// Scrollbar / caption button.
    AltRaised,
    /// Pressed scrollbar / caption button.
    AltPressed,
    /// Tab page body (raised, but the top edge is covered by the tab strip).
    TabPage,
    /// Horizontal separator (etched line).
    HorizontalLine,
    /// Vertical separator (etched line).
    VerticalLine,
}

/// The four edge colors of one bevel layer, in paint order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeColors {
    pub top: Rgb,
    pub left: Rgb,
    pub bottom: Rgb,
    pub right: Rgb,
}

impl EdgeColors {
    const fn tl_br(tl: Rgb, br: Rgb) -> Self {
        Self {
            top: tl,
            left: tl,
            bottom: br,
            right: br,
        }
    }
}

/// Outer and inner edge layers for a style. `None` inner = single layer.
pub fn edge_layers(style: BevelStyle, s: &Scheme) -> (Option<EdgeColors>, Option<EdgeColors>) {
    let ll = s.control_light_light;
    let l = s.control_light;
    let d = s.control_dark;
    let dd = s.control_dark_dark;
    let face = s.control;
    match style {
        BevelStyle::None => (None, None),
        BevelStyle::Raised | BevelStyle::TabPage => (
            Some(EdgeColors::tl_br(ll, dd)),
            Some(EdgeColors::tl_br(l, d)),
        ),
        BevelStyle::RaisedPressed => (
            Some(EdgeColors::tl_br(dd, ll)),
            Some(EdgeColors::tl_br(d, l)),
        ),
        BevelStyle::RaisedFocused => (
            Some(EdgeColors::tl_br(s.window_frame, s.window_frame)),
            Some(EdgeColors::tl_br(ll, d)),
        ),
        BevelStyle::Sunken => (
            Some(EdgeColors::tl_br(d, ll)),
            Some(EdgeColors::tl_br(dd, l)),
        ),
        BevelStyle::Etched => (Some(EdgeColors::tl_br(d, ll)), None),
        BevelStyle::ThinRaised => (Some(EdgeColors::tl_br(ll, d)), None),
        BevelStyle::ThinPressed => (Some(EdgeColors::tl_br(d, ll)), None),
        BevelStyle::AltRaised => (
            Some(EdgeColors::tl_br(ll, dd)),
            Some(EdgeColors::tl_br(face, d)),
        ),
        BevelStyle::AltPressed => (Some(EdgeColors::tl_br(d, ll)), None),
        BevelStyle::HorizontalLine | BevelStyle::VerticalLine => {
            (Some(EdgeColors::tl_br(d, ll)), None)
        }
    }
}

/// Total thickness the style occupies on each side.
pub fn thickness(style: BevelStyle) -> f32 {
    match style {
        BevelStyle::None => 0.0,
        BevelStyle::Etched
        | BevelStyle::ThinRaised
        | BevelStyle::ThinPressed
        | BevelStyle::AltPressed
        | BevelStyle::HorizontalLine
        | BevelStyle::VerticalLine => 1.0,
        _ => 2.0,
    }
}

fn paint_layer(
    bounds: Bounds<Pixels>,
    inset: f32,
    colors: EdgeColors,
    window: &mut gpui_kit::Window,
) {
    let x = bounds.origin.x + px(inset);
    let y = bounds.origin.y + px(inset);
    let w = bounds.size.width - px(inset * 2.0);
    let h = bounds.size.height - px(inset * 2.0);
    if w <= px(0.0) || h <= px(0.0) {
        return;
    }
    let one = px(1.0);
    // Mitered corners: the bottom/right (shadow) edges own the
    // top-right and bottom-left corner pixels, the top/left (light)
    // edges own only the top-left corner. Letting the light edges run
    // full length left a white notch at the top-right and bottom-left
    // of every raised button — most visible where caption buttons
    // touch each other.
    window.paint_quad(fill(
        Bounds::new(point(x, y), size(w - one, one)),
        colors.top,
    ));
    window.paint_quad(fill(
        Bounds::new(point(x, y + one), size(one, h - one * 2.0)),
        colors.left,
    ));
    window.paint_quad(fill(
        Bounds::new(point(x, y + h - one), size(w, one)),
        colors.bottom,
    ));
    window.paint_quad(fill(
        Bounds::new(point(x + w - one, y), size(one, h - one)),
        colors.right,
    ));
}

/// An absolutely-positioned canvas that paints only the bevel edges.
/// Put it as the last child of a `relative` container to draw over the
/// background but under nothing else; content should be padded by
/// [`thickness`].
pub fn bevel_overlay(style: BevelStyle, scheme: Scheme) -> impl gpui_kit::IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (outer, inner) = edge_layers(style, &scheme);
            if let Some(colors) = outer {
                paint_layer(bounds, 0.0, colors, window);
            }
            if let Some(colors) = inner {
                paint_layer(bounds, 1.0, colors, window);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Dotted focus rectangle, inset by `inset` px: 1px dots on a 2px pitch,
/// alternating starting with a dot at the top-left corner.
pub fn focus_rect_overlay(inset: f32, color: Rgb) -> impl gpui_kit::IntoElement {
    focus_rect_overlay_margins(inset, inset, inset, inset, color)
}

/// Dotted focus rectangle with per-side margins (left, top, right, bottom),
/// e.g. the tab focus adorner margin 4,4,4,2.
pub fn focus_rect_overlay_margins(
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    color: Rgb,
) -> impl gpui_kit::IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // Checker phase like GDI's DrawFocusRect: a perimeter pixel
            // is inked when (x + y) is even, so the dot phase on the
            // bottom/right edges follows the rectangle's parity instead
            // of restarting (which doubled or dropped corner dots).
            let x0 = (f32::from(bounds.origin.x) + left).round() as i32;
            let y0 = (f32::from(bounds.origin.y) + top).round() as i32;
            let x1 = (f32::from(bounds.origin.x + bounds.size.width) - right - 1.0).round() as i32;
            let y1 =
                (f32::from(bounds.origin.y + bounds.size.height) - bottom - 1.0).round() as i32;
            if x1 < x0 || y1 < y0 {
                return;
            }
            let mut dot = |x: i32, y: i32| {
                if (x + y) % 2 == 0 {
                    window.paint_quad(fill(
                        Bounds::new(point(px(x as f32), px(y as f32)), size(px(1.0), px(1.0))),
                        color,
                    ));
                }
            };
            for x in x0..=x1 {
                dot(x, y0);
                dot(x, y1);
            }
            for y in (y0 + 1)..y1 {
                dot(x0, y);
                dot(x1, y);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raised_edge_order() {
        let (outer, inner) = edge_layers(BevelStyle::Raised, &Scheme::CLASSIC);
        let outer = outer.unwrap();
        assert_eq!(outer.top, Rgb(0xffffff));
        assert_eq!(outer.left, Rgb(0xffffff));
        assert_eq!(outer.bottom, Rgb(0x000000));
        assert_eq!(outer.right, Rgb(0x000000));
        let inner = inner.unwrap();
        assert_eq!(inner.top, Rgb(0xdfdfdf));
        assert_eq!(inner.bottom, Rgb(0x808080));
    }

    #[test]
    fn sunken_is_raised_reversed() {
        let (outer, inner) = edge_layers(BevelStyle::Sunken, &Scheme::CLASSIC);
        assert_eq!(outer.unwrap().top, Rgb(0x808080));
        assert_eq!(outer.unwrap().bottom, Rgb(0xffffff));
        assert_eq!(inner.unwrap().top, Rgb(0x000000));
        assert_eq!(inner.unwrap().bottom, Rgb(0xdfdfdf));
    }

    #[test]
    fn pressed_swaps_light_and_dark() {
        let (outer, inner) = edge_layers(BevelStyle::RaisedPressed, &Scheme::CLASSIC);
        assert_eq!(outer.unwrap().top, Rgb(0x000000));
        assert_eq!(outer.unwrap().bottom, Rgb(0xffffff));
        assert_eq!(inner.unwrap().top, Rgb(0x808080));
        assert_eq!(inner.unwrap().bottom, Rgb(0xdfdfdf));
    }

    #[test]
    fn default_button_has_black_frame() {
        let (outer, inner) = edge_layers(BevelStyle::RaisedFocused, &Scheme::CLASSIC);
        let outer = outer.unwrap();
        assert_eq!(outer.top, Rgb(0x000000));
        assert_eq!(outer.bottom, Rgb(0x000000));
        assert_eq!(inner.unwrap().top, Rgb(0xffffff));
        assert_eq!(inner.unwrap().bottom, Rgb(0x808080));
    }

    #[test]
    fn thin_styles_are_single_layer() {
        for style in [
            BevelStyle::ThinRaised,
            BevelStyle::ThinPressed,
            BevelStyle::Etched,
        ] {
            let (outer, inner) = edge_layers(style, &Scheme::CLASSIC);
            assert!(outer.is_some());
            assert!(inner.is_none());
            assert_eq!(thickness(style), 1.0);
        }
        assert_eq!(thickness(BevelStyle::Raised), 2.0);
    }
}
