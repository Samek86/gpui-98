//! Shared pixel glyphs: caption buttons, check marks, plus/minus.
//!
//! Every glyph is an explicit row bitmap (`#` = ink) painted as 1px
//! quads on integer coordinates, so nothing antialiases or lands on a
//! half pixel. Shapes are our own, in the proportions of the classic
//! 16x14 caption button: a thick bar low in the button for minimize, a
//! square with a thick top edge for maximize, two overlapping squares
//! for restore, and a symmetric heavy cross for close.

use gpui_kit::{AnyElement, Bounds, IntoElement, Styled, canvas, fill, point, px, size};

use crate::theme::{Rgb, Scheme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionGlyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Close cross: 8x7, centered in the 16x14 button (4px side margins,
/// 4px top / 3px bottom). Symmetric on both axes; the arms are 2px
/// thick with notched ends instead of the old 7x6 diagonal steps,
/// which merged into a 3px blob at the center.
pub const CLOSE_ROWS: &[&str] = &[
    "##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##",
];

/// Check mark: 9x7. The long arm rises to the top right, the short
/// arm drops to a 2px point at the bottom. Used by the check box
/// (in its 13x13 box) and the menu check column.
pub const CHECK_ROWS: &[&str] = &[
    "......##.",
    ".....##..",
    "....##...",
    "#..##....",
    "##.##....",
    ".####....",
    "..##.....",
];

fn paint_rows(
    window: &mut gpui_kit::Window,
    ox: gpui_kit::Pixels,
    oy: gpui_kit::Pixels,
    rows: &[&str],
    color: Rgb,
) {
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '#' {
                window.paint_quad(fill(
                    Bounds::new(
                        point(ox + px(x as f32), oy + px(y as f32)),
                        size(px(1.0), px(1.0)),
                    ),
                    color,
                ));
            }
        }
    }
}

/// A row-bitmap glyph element filling its parent, inked in `color`,
/// with the bitmap's top-left at (`dx`, `dy`) from the parent origin.
pub fn rows_glyph(rows: &'static [&'static str], dx: f32, dy: f32, color: Rgb) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            paint_rows(
                window,
                bounds.origin.x + px(dx),
                bounds.origin.y + px(dy),
                rows,
                color,
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Check mark centered in its parent (menu check column, 16x18):
/// bitmap 9x7 at ((16-9)/2, (18-7)/2) rounded to whole pixels.
pub fn check_glyph(color: Rgb) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let dx = ((f32::from(bounds.size.width) - 9.0) / 2.0).floor();
            let dy = ((f32::from(bounds.size.height) - 7.0) / 2.0).floor();
            paint_rows(
                window,
                bounds.origin.x + px(dx),
                bounds.origin.y + px(dy),
                CHECK_ROWS,
                color,
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Plus / minus for small collapse buttons (16x14): 7px bars, 1px
/// thick, centered (the old text label rendered at font weight and
/// baseline, never centered on the pixel grid).
pub fn plus_minus_glyph(plus: bool, scheme: Scheme) -> AnyElement {
    let color = scheme.control_text;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ox = bounds.origin.x;
            let oy = bounds.origin.y;
            let mut quad = |dx: f32, dy: f32, w: f32, h: f32| {
                window.paint_quad(fill(
                    Bounds::new(point(ox + px(dx), oy + px(dy)), size(px(w), px(h))),
                    color,
                ));
            };
            quad(4.0, 6.0, 7.0, 1.0);
            if plus {
                quad(7.0, 3.0, 1.0, 7.0);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Caption glyph for a 16x14 button, filling the button.
pub fn caption_glyph(kind: CaptionGlyph, scheme: Scheme) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let c = scheme.control_text;
            let mut quad = |dx: f32, dy: f32, w: f32, h: f32, color: Rgb| {
                window.paint_quad(fill(
                    Bounds::new(point(x + px(dx), y + px(dy)), size(px(w), px(h))),
                    color,
                ));
            };
            // Outlined window glyph: thick (2px) top bar, 1px sides
            // and bottom.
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
                // 6x2 bar low in the button, left of center like the
                // original (a minimized window resting on the taskbar).
                CaptionGlyph::Minimize => quad(4.0, 9.0, 6.0, 2.0, c),
                // 9x9 square: margins 3/4 horizontally, 2/3 vertically.
                CaptionGlyph::Maximize => window_outline!(3.0, 2.0, 9.0, 9.0),
                CaptionGlyph::Restore => {
                    // Back window, then front window overlapping it
                    // with the button face filled in between. The pair
                    // spans x3..13, y2..12: centered in the button.
                    window_outline!(6.0, 2.0, 7.0, 7.0);
                    quad(3.0, 5.0, 7.0, 7.0, scheme.control);
                    window_outline!(3.0, 5.0, 7.0, 7.0);
                }
                CaptionGlyph::Close => {
                    paint_rows(window, x + px(4.0), y + px(4.0), CLOSE_ROWS, c);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(rows: &[&str]) -> usize {
        rows.iter()
            .flat_map(|r| r.chars())
            .filter(|c| *c == '#')
            .count()
    }

    #[test]
    fn close_cross_is_symmetric() {
        assert_eq!(CLOSE_ROWS.len(), 7);
        for row in CLOSE_ROWS {
            assert_eq!(row.len(), 8);
            // Mirror-symmetric left/right.
            let rev: String = row.chars().rev().collect();
            assert_eq!(*row, rev);
        }
        // Mirror-symmetric top/bottom.
        for i in 0..3 {
            assert_eq!(CLOSE_ROWS[i], CLOSE_ROWS[6 - i]);
        }
        assert_eq!(ink(CLOSE_ROWS), 26);
    }

    #[test]
    fn check_mark_shape() {
        assert_eq!(CHECK_ROWS.len(), 7);
        assert!(CHECK_ROWS.iter().all(|r| r.len() == 9));
        // Long arm reaches the top row at the right, point at bottom.
        assert!(CHECK_ROWS[0].ends_with("##."));
        assert_eq!(CHECK_ROWS[6], "..##.....");
    }
}
