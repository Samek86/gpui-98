//! Own pixel-art icons (16px grid, integer-scaled). No Microsoft artwork:
//! every glyph is drawn from 1px quads in code, in the Win98 palette.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, IntoElement, ParentElement, Styled, canvas, fill, point, px, size,
};

use crate::theme::{Rgb, Scheme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKind {
    Folder,
    FolderOpen,
    File,
    Computer,
    Drive,
    Trash,
    Network,
    Document,
    Image,
    Music,
    Help,
    Warning,
    Error,
    Info,
    Question,
    Printer,
    Search,
    Settings,
    User,
    Clock,
    Calendar,
    Star,
    Heart,
    Disk,
    Cd,
    Globe,
    Mail,
    Key,
    Lock,
    Play,
    Pause,
    Stop,
    Back,
    Forward,
    Up,
    Cut,
    Copy,
    Paste,
    Delete,
    Properties,
    Views,
}

struct Painter {
    ox: f32,
    oy: f32,
    unit: f32,
    gray: bool,
}

impl Painter {
    fn c(&self, color: Rgb) -> Rgb {
        if !self.gray {
            return color;
        }
        let v = (color.r() as u32 * 3 + color.g() as u32 * 6 + color.b() as u32) / 10;
        Rgb((v << 16) | (v << 8) | v)
    }
    fn rect(&self, w: &mut gpui_kit::Window, x: f32, y: f32, rw: f32, rh: f32, color: Rgb) {
        w.paint_quad(fill(
            Bounds::new(
                point(px(self.ox + x * self.unit), px(self.oy + y * self.unit)),
                size(px(rw * self.unit), px(rh * self.unit)),
            ),
            self.c(color),
        ));
    }
    fn frame(&self, w: &mut gpui_kit::Window, x: f32, y: f32, rw: f32, rh: f32, color: Rgb) {
        self.rect(w, x, y, rw, 1.0, color);
        self.rect(w, x, y + rh - 1.0, rw, 1.0, color);
        self.rect(w, x, y, 1.0, rh, color);
        self.rect(w, x + rw - 1.0, y, 1.0, rh, color);
    }
    fn disc(&self, w: &mut gpui_kit::Window, cx: f32, cy: f32, r: f32, color: Rgb) {
        let mut y = -r;
        while y <= r {
            let half = (r * r - y * y).sqrt().floor();
            self.rect(w, cx - half, cy + y, half * 2.0 + 1.0, 1.0, color);
            y += 1.0;
        }
    }
}

const BLACK: Rgb = Rgb(0x000000);
const WHITE: Rgb = Rgb(0xffffff);
const NAVY: Rgb = Rgb(0x000080);
const BLUE: Rgb = Rgb(0x1084d0);
const TEAL: Rgb = Rgb(0x008080);
const YELLOW: Rgb = Rgb(0xffe080);
const YELLOW_D: Rgb = Rgb(0xd8a820);
const RED: Rgb = Rgb(0xc00000);
const GREEN: Rgb = Rgb(0x008000);
const GRAY: Rgb = Rgb(0x808080);
const LGRAY: Rgb = Rgb(0xc0c0c0);
const PINK: Rgb = Rgb(0xffc0c0);
const BROWN: Rgb = Rgb(0x804000);

fn draw(kind: IconKind, p: &Painter, w: &mut gpui_kit::Window, scheme: Scheme) {
    match kind {
        IconKind::Folder | IconKind::FolderOpen => {
            p.rect(w, 1.0, 4.0, 6.0, 2.0, YELLOW_D);
            p.frame(w, 1.0, 3.0, 7.0, 3.0, BLACK);
            if kind == IconKind::FolderOpen {
                p.rect(w, 2.0, 6.0, 12.0, 2.0, WHITE);
                p.frame(w, 1.0, 6.0, 14.0, 3.0, BLACK);
                for i in 0..5 {
                    p.rect(
                        w,
                        1.0 + i as f32 * 0.4,
                        9.0 + i as f32,
                        14.0 - i as f32 * 0.4,
                        1.0,
                        YELLOW,
                    );
                }
                p.frame(w, 1.0, 9.0, 14.0, 5.0, BLACK);
            } else {
                p.rect(w, 1.0, 6.0, 14.0, 8.0, YELLOW);
                p.frame(w, 1.0, 6.0, 14.0, 8.0, BLACK);
                p.rect(w, 2.0, 7.0, 12.0, 1.0, WHITE);
            }
        }
        IconKind::File | IconKind::Document => {
            p.rect(w, 3.0, 1.0, 9.0, 14.0, WHITE);
            p.frame(w, 3.0, 1.0, 9.0, 14.0, BLACK);
            p.rect(w, 9.0, 1.0, 3.0, 3.0, LGRAY);
            p.frame(w, 9.0, 1.0, 3.0, 3.0, BLACK);
            for i in 0..4 {
                p.rect(w, 5.0, 6.0 + i as f32 * 2.0, 6.0, 1.0, NAVY);
            }
            if kind == IconKind::Document {
                p.rect(w, 5.0, 3.0, 3.0, 1.0, RED);
            }
        }
        IconKind::Computer => {
            p.rect(w, 2.0, 2.0, 12.0, 9.0, LGRAY);
            p.frame(w, 2.0, 2.0, 12.0, 9.0, BLACK);
            p.rect(w, 3.0, 3.0, 10.0, 7.0, TEAL);
            p.rect(w, 4.0, 4.0, 4.0, 1.0, WHITE);
            p.rect(w, 6.0, 11.0, 4.0, 2.0, LGRAY);
            p.frame(w, 6.0, 11.0, 4.0, 2.0, BLACK);
            p.rect(w, 3.0, 13.0, 10.0, 2.0, LGRAY);
            p.frame(w, 3.0, 13.0, 10.0, 2.0, BLACK);
        }
        IconKind::Drive | IconKind::Disk => {
            p.rect(w, 1.0, 5.0, 14.0, 7.0, LGRAY);
            p.frame(w, 1.0, 5.0, 14.0, 7.0, BLACK);
            p.rect(w, 3.0, 7.0, 8.0, 2.0, GRAY);
            p.rect(w, 12.0, 9.0, 2.0, 1.0, GREEN);
            if kind == IconKind::Disk {
                p.rect(w, 4.0, 1.0, 8.0, 4.0, NAVY);
                p.frame(w, 4.0, 1.0, 8.0, 4.0, BLACK);
                p.rect(w, 6.0, 2.0, 4.0, 2.0, WHITE);
            }
        }
        IconKind::Trash => {
            p.rect(w, 4.0, 3.0, 8.0, 2.0, GRAY);
            p.frame(w, 4.0, 3.0, 8.0, 2.0, BLACK);
            p.rect(w, 6.0, 1.0, 4.0, 2.0, GRAY);
            for i in 0..9 {
                let inset = if i > 6 { 1.0 } else { 0.0 };
                p.rect(
                    w,
                    4.0 + inset,
                    5.0 + i as f32,
                    8.0 - inset * 2.0,
                    1.0,
                    LGRAY,
                );
            }
            p.frame(w, 4.0, 5.0, 8.0, 9.0, BLACK);
            for x in [6.0, 8.0, 10.0] {
                p.rect(w, x, 6.0, 1.0, 6.0, GRAY);
            }
        }
        IconKind::Network | IconKind::Globe => {
            p.disc(w, 7.5, 7.5, 6.0, BLUE);
            p.rect(w, 1.0, 7.0, 14.0, 1.0, WHITE);
            p.rect(w, 7.0, 1.0, 1.0, 14.0, WHITE);
            p.rect(w, 3.0, 3.0, 3.0, 1.0, WHITE);
            p.rect(w, 10.0, 11.0, 3.0, 1.0, WHITE);
            if kind == IconKind::Network {
                p.rect(w, 11.0, 11.0, 4.0, 4.0, LGRAY);
                p.frame(w, 11.0, 11.0, 4.0, 4.0, BLACK);
            }
        }
        IconKind::Image => {
            p.rect(w, 1.0, 2.0, 14.0, 12.0, WHITE);
            p.frame(w, 1.0, 2.0, 14.0, 12.0, BLACK);
            p.disc(w, 5.0, 5.0, 2.0, YELLOW_D);
            for i in 0..5 {
                p.rect(w, 2.0 + i as f32, 12.0 - i as f32, 6.0, 1.0, GREEN);
                p.rect(w, 8.0 + i as f32, 9.0 + i as f32 * 0.6, 5.0, 1.0, TEAL);
            }
        }
        IconKind::Music => {
            p.rect(w, 9.0, 2.0, 2.0, 9.0, BLACK);
            p.rect(w, 9.0, 2.0, 5.0, 3.0, BLACK);
            p.disc(w, 7.0, 12.0, 3.0, BLACK);
            p.rect(w, 4.0, 5.0, 2.0, 7.0, NAVY);
            p.disc(w, 3.0, 13.0, 2.0, NAVY);
        }
        IconKind::Help | IconKind::Question => {
            p.disc(w, 7.5, 7.5, 7.0, NAVY);
            for (x, y) in [
                (6.0, 4.0),
                (7.0, 3.0),
                (8.0, 3.0),
                (9.0, 4.0),
                (9.0, 5.0),
                (8.0, 6.0),
                (7.0, 7.0),
                (7.0, 8.0),
                (7.0, 11.0),
            ] {
                p.rect(w, x, y, 1.0, 1.0, WHITE);
            }
        }
        IconKind::Warning => {
            for i in 0..12 {
                let half = i as f32 / 2.0;
                p.rect(w, 7.5 - half, 2.0 + i as f32, half * 2.0 + 1.0, 1.0, YELLOW);
            }
            p.rect(w, 7.0, 6.0, 2.0, 5.0, BLACK);
            p.rect(w, 7.0, 12.0, 2.0, 2.0, BLACK);
        }
        IconKind::Error => {
            p.disc(w, 7.5, 7.5, 7.0, RED);
            for i in 0..7 {
                p.rect(w, 4.0 + i as f32, 4.0 + i as f32, 2.0, 1.0, WHITE);
                p.rect(w, 10.0 - i as f32, 4.0 + i as f32, 2.0, 1.0, WHITE);
            }
        }
        IconKind::Info => {
            p.disc(w, 7.5, 7.5, 7.0, BLUE);
            p.rect(w, 7.0, 4.0, 2.0, 2.0, WHITE);
            p.rect(w, 7.0, 7.0, 2.0, 5.0, WHITE);
        }
        IconKind::Printer => {
            p.rect(w, 4.0, 1.0, 8.0, 5.0, WHITE);
            p.frame(w, 4.0, 1.0, 8.0, 5.0, BLACK);
            p.rect(w, 1.0, 6.0, 14.0, 5.0, LGRAY);
            p.frame(w, 1.0, 6.0, 14.0, 5.0, BLACK);
            p.rect(w, 12.0, 8.0, 1.0, 1.0, GREEN);
            p.rect(w, 4.0, 10.0, 8.0, 5.0, WHITE);
            p.frame(w, 4.0, 10.0, 8.0, 5.0, BLACK);
            p.rect(w, 5.0, 12.0, 6.0, 1.0, NAVY);
        }
        IconKind::Search => {
            p.disc(w, 6.5, 6.5, 5.0, BLUE);
            p.disc(w, 6.5, 6.5, 3.0, WHITE);
            for i in 0..5 {
                p.rect(w, 10.0 + i as f32, 10.0 + i as f32, 2.0, 2.0, BROWN);
            }
        }
        IconKind::Settings => {
            p.disc(w, 7.5, 7.5, 5.0, GRAY);
            for (x, y) in [
                (7.0, 0.0),
                (7.0, 13.0),
                (0.0, 7.0),
                (13.0, 7.0),
                (2.0, 2.0),
                (11.0, 2.0),
                (2.0, 11.0),
                (11.0, 11.0),
            ] {
                p.rect(w, x, y, 2.0, 2.0, GRAY);
            }
            p.disc(w, 7.5, 7.5, 2.0, WHITE);
        }
        IconKind::User => {
            p.disc(w, 7.5, 5.0, 3.0, PINK);
            p.rect(w, 3.0, 10.0, 10.0, 5.0, NAVY);
            p.rect(w, 7.0, 10.0, 2.0, 5.0, WHITE);
        }
        IconKind::Clock => {
            p.disc(w, 7.5, 7.5, 7.0, BLACK);
            p.disc(w, 7.5, 7.5, 5.0, WHITE);
            p.rect(w, 7.0, 3.0, 1.0, 5.0, BLACK);
            p.rect(w, 7.0, 7.0, 4.0, 1.0, BLACK);
        }
        IconKind::Calendar => {
            p.rect(w, 1.0, 2.0, 14.0, 12.0, WHITE);
            p.frame(w, 1.0, 2.0, 14.0, 12.0, BLACK);
            p.rect(w, 1.0, 2.0, 14.0, 3.0, NAVY);
            for x in [4.0, 11.0] {
                p.rect(w, x, 1.0, 1.0, 3.0, GRAY);
            }
            for r in 0..3 {
                for c in 0..4 {
                    p.rect(
                        w,
                        3.0 + c as f32 * 3.0,
                        7.0 + r as f32 * 2.0,
                        2.0,
                        1.0,
                        GRAY,
                    );
                }
            }
            p.rect(w, 9.0, 9.0, 2.0, 1.0, RED);
        }
        IconKind::Star => {
            for (x, y, rw) in [
                (7.0, 1.0, 2.0),
                (6.0, 3.0, 4.0),
                (1.0, 6.0, 14.0),
                (4.0, 8.0, 8.0),
                (5.0, 10.0, 6.0),
                (3.0, 12.0, 4.0),
                (9.0, 12.0, 4.0),
            ] {
                p.rect(w, x, y, rw, 2.0, YELLOW_D);
            }
        }
        IconKind::Heart => {
            p.disc(w, 4.5, 5.0, 3.0, RED);
            p.disc(w, 10.5, 5.0, 3.0, RED);
            for i in 0..7 {
                p.rect(
                    w,
                    2.0 + i as f32,
                    7.0 + i as f32,
                    12.0 - i as f32 * 2.0,
                    1.0,
                    RED,
                );
            }
        }
        IconKind::Cd => {
            p.disc(w, 7.5, 7.5, 7.0, LGRAY);
            p.disc(w, 7.5, 7.5, 2.0, WHITE);
            p.rect(w, 3.0, 3.0, 4.0, 2.0, BLUE);
            p.rect(w, 10.0, 11.0, 3.0, 2.0, PINK);
        }
        IconKind::Mail => {
            p.rect(w, 1.0, 3.0, 14.0, 10.0, WHITE);
            p.frame(w, 1.0, 3.0, 14.0, 10.0, BLACK);
            for i in 0..7 {
                p.rect(w, 1.0 + i as f32, 3.0 + i as f32 * 0.7, 1.0, 1.0, NAVY);
                p.rect(w, 14.0 - i as f32, 3.0 + i as f32 * 0.7, 1.0, 1.0, NAVY);
            }
        }
        IconKind::Key => {
            p.disc(w, 5.0, 10.0, 4.0, YELLOW_D);
            p.disc(w, 5.0, 10.0, 2.0, scheme.control);
            for i in 0..7 {
                p.rect(w, 7.0 + i as f32, 8.0 - i as f32, 2.0, 2.0, YELLOW_D);
            }
            p.rect(w, 12.0, 3.0, 3.0, 2.0, YELLOW_D);
            p.rect(w, 10.0, 5.0, 2.0, 3.0, YELLOW_D);
        }
        IconKind::Lock => {
            p.rect(w, 3.0, 7.0, 10.0, 8.0, YELLOW_D);
            p.frame(w, 3.0, 7.0, 10.0, 8.0, BLACK);
            p.frame(w, 5.0, 2.0, 6.0, 6.0, GRAY);
            p.rect(w, 7.0, 9.0, 2.0, 3.0, BLACK);
        }
        IconKind::Play => {
            for i in 0..10 {
                let inset = (i as f32 - 4.5).abs();
                p.rect(w, 4.0, 3.0 + i as f32, 9.0 - inset * 1.6, 1.0, GREEN);
            }
        }
        IconKind::Pause => {
            p.rect(w, 3.0, 2.0, 4.0, 12.0, NAVY);
            p.rect(w, 9.0, 2.0, 4.0, 12.0, NAVY);
        }
        IconKind::Stop => {
            p.rect(w, 3.0, 3.0, 10.0, 10.0, RED);
            p.frame(w, 3.0, 3.0, 10.0, 10.0, BLACK);
        }
        IconKind::Back | IconKind::Forward | IconKind::Up => {
            // Chunky green navigation arrow (IE4 toolbar style).
            for i in 0..7 {
                let inset = (i as f32 - 3.0).abs();
                match kind {
                    IconKind::Back => p.rect(
                        w,
                        2.0 + inset,
                        3.0 + i as f32 * 1.4,
                        6.0 - inset,
                        1.4,
                        GREEN,
                    ),
                    IconKind::Forward => {
                        p.rect(w, 8.0, 3.0 + i as f32 * 1.4, 6.0 - inset, 1.4, GREEN)
                    }
                    _ => p.rect(
                        w,
                        5.0 + inset * 0.7,
                        2.0 + i as f32,
                        6.0 - inset * 1.4,
                        1.0,
                        GREEN,
                    ),
                }
            }
            match kind {
                IconKind::Back => p.rect(w, 8.0, 6.0, 6.0, 4.0, GREEN),
                IconKind::Forward => p.rect(w, 2.0, 6.0, 6.0, 4.0, GREEN),
                _ => p.rect(w, 6.0, 9.0, 4.0, 5.0, GREEN),
            }
        }
        IconKind::Cut => {
            p.disc(w, 4.0, 12.0, 2.0, GRAY);
            p.disc(w, 4.0, 4.0, 2.0, GRAY);
            for i in 0..9 {
                p.rect(w, 5.0 + i as f32, 11.0 - i as f32, 2.0, 1.0, NAVY);
                p.rect(w, 5.0 + i as f32, 4.0 + i as f32, 2.0, 1.0, NAVY);
            }
        }
        IconKind::Copy => {
            p.rect(w, 5.0, 1.0, 9.0, 12.0, WHITE);
            p.frame(w, 5.0, 1.0, 9.0, 12.0, BLACK);
            p.rect(w, 2.0, 4.0, 9.0, 12.0, WHITE);
            p.frame(w, 2.0, 4.0, 9.0, 12.0, BLACK);
            for i in 0..3 {
                p.rect(w, 4.0, 7.0 + i as f32 * 2.0, 5.0, 1.0, NAVY);
            }
        }
        IconKind::Paste => {
            p.rect(w, 3.0, 2.0, 10.0, 13.0, YELLOW);
            p.frame(w, 3.0, 2.0, 10.0, 13.0, BLACK);
            p.rect(w, 5.0, 0.0, 6.0, 3.0, GRAY);
            p.frame(w, 5.0, 0.0, 6.0, 3.0, BLACK);
            p.rect(w, 5.0, 6.0, 6.0, 7.0, WHITE);
            p.frame(w, 5.0, 6.0, 6.0, 7.0, BLACK);
        }
        IconKind::Delete => {
            for i in 0..10 {
                p.rect(w, 3.0 + i as f32, 3.0 + i as f32, 2.0, 1.0, RED);
                p.rect(w, 12.0 - i as f32, 3.0 + i as f32, 2.0, 1.0, RED);
            }
        }
        IconKind::Properties => {
            p.rect(w, 3.0, 1.0, 9.0, 14.0, WHITE);
            p.frame(w, 3.0, 1.0, 9.0, 14.0, BLACK);
            for i in 0..3 {
                p.rect(w, 5.0, 4.0 + i as f32 * 3.0, 1.0, 1.0, RED);
                p.rect(w, 7.0, 4.0 + i as f32 * 3.0, 3.0, 1.0, NAVY);
            }
        }
        IconKind::Views => {
            for (x, y) in [(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] {
                p.rect(w, x, y, 5.0, 5.0, WHITE);
                p.frame(w, x, y, 5.0, 5.0, BLACK);
                p.rect(w, x + 1.0, y + 1.0, 3.0, 1.0, BLUE);
            }
        }
    }
}

/// Draw an icon at `size` px (16 = 1x grid, 32 = 2x). `grayscale` renders
/// the disabled-toolbar variant.
pub fn icon(kind: IconKind, size: f32, scheme: Scheme, grayscale: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let unit = f32::from(bounds.size.width) / 16.0;
            let p = Painter {
                ox: f32::from(bounds.origin.x),
                oy: f32::from(bounds.origin.y),
                unit,
                gray: grayscale,
            };
            draw(kind, &p, window, scheme);
        },
    )
    .w(px(size))
    .h(px(size))
    .flex_none()
    .into_any_element()
}

/// PictureBox: sunken frame holding an icon (or empty), classic style.
#[derive(gpui_kit::IntoElement)]
pub struct PictureBox {
    scheme: Scheme,
    kind: Option<IconKind>,
    width: f32,
    height: f32,
    sunken: bool,
}

impl PictureBox {
    pub fn new(scheme: Scheme) -> Self {
        Self {
            scheme,
            kind: None,
            width: 64.0,
            height: 64.0,
            sunken: true,
        }
    }
    pub fn icon(mut self, kind: IconKind) -> Self {
        self.kind = Some(kind);
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn sunken(mut self, sunken: bool) -> Self {
        self.sunken = sunken;
        self
    }
}

impl gpui_kit::RenderOnce for PictureBox {
    fn render(self, _window: &mut gpui_kit::Window, _cx: &mut gpui_kit::App) -> impl IntoElement {
        let scheme = self.scheme;
        let icon_size = (self.width.min(self.height) - 8.0).max(16.0);
        gpui_kit::div()
            .relative()
            .w(px(self.width))
            .h(px(self.height))
            .bg(scheme.window)
            .flex()
            .items_center()
            .justify_center()
            .when_some(self.kind, |d, kind| {
                d.child(icon(kind, icon_size, scheme, false))
            })
            .when(self.sunken, |d| {
                d.child(crate::bevel::bevel_overlay(
                    crate::bevel::BevelStyle::Sunken,
                    scheme,
                ))
            })
    }
}
